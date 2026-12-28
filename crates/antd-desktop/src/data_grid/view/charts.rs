//! Integrated static chart renderers (Bar, StackedBar, Line, Area, Scatter, Pie) supporting
//! negative Y-axis values with a unified `PlotFrame` and zero-FPS idle rendering.

use rune::{Align, Color, El, Shape, col, el, row, text};

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::{CircularArc, CircularArcCap};
use antd_tokens::theme::AntTheme;

use crate::data_grid::model::pivot::GridPivotResult;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GridChartKind { #[default] Bar, Line, StackedBar, Pie, Area, Scatter, Combo }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GridChartSeries { pub name: String, pub values: Vec<f64> }

impl GridChartSeries {
    pub fn new(name: impl Into<String>, values: impl IntoIterator<Item = f64>) -> Self {
        Self { name: name.into(), values: values.into_iter().collect() }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct GridChartModel {
    pub title: String, pub categories: Vec<String>, pub series: Vec<GridChartSeries>, pub width: f32, pub height: f32,
}

impl GridChartModel {
    pub fn new(title: impl Into<String>) -> Self {
        Self { title: title.into(), categories: Vec::new(), series: Vec::new(), width: 520.0, height: 200.0 }
    }
    pub fn categories(mut self, categories: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.categories = categories.into_iter().map(Into::into).collect(); self
    }
    pub fn series(mut self, name: impl Into<String>, values: impl IntoIterator<Item = f64>) -> Self {
        self.series.push(GridChartSeries::new(name, values)); self
    }
    pub fn width(mut self, width: f32) -> Self { if width.is_finite() && width > 200.0 { self.width = width; } self }
    pub fn height(mut self, height: f32) -> Self { if height.is_finite() && height >= 100.0 { self.height = height; } self }

    pub fn from_pivot(result: &GridPivotResult, title: impl Into<String>) -> Self {
        let mut model = Self::new(title);
        for r in result.rows.iter().filter(|r| !r.is_total_row) {
            model.categories.push(if r.row_values.is_empty() { r.id.clone() } else { r.row_values.join(" / ") });
        }
        for col_id in &result.value_columns {
            let name = result.columns.iter().find(|c| &c.id == col_id).and_then(|c| c.title.search_text()).unwrap_or(col_id).to_owned();
            let values = result.rows.iter().filter(|r| !r.is_total_row).map(|r| r.values.get(col_id).copied().unwrap_or(0.0)).collect();
            model.series.push(GridChartSeries { name, values });
        }
        model
    }
    pub fn max_value(&self) -> f64 { self.series.iter().flat_map(|s| s.values.iter().copied()).filter(|v| v.is_finite()).fold(0.0, f64::max) }
    pub fn min_value(&self) -> f64 { self.series.iter().flat_map(|s| s.values.iter().copied()).filter(|v| v.is_finite()).fold(0.0, f64::min) }
    fn is_empty(&self) -> bool { self.categories.is_empty() || self.series.is_empty() }
}

const SERIES_COLORS: [u32; 6] = [0x1677FF, 0x52C41A, 0xFAAD14, 0xF5222D, 0x722ED1, 0x13C2C2];
fn series_color(index: usize) -> Color { Color::srgb(SERIES_COLORS[index % SERIES_COLORS.len()]) }
fn fmt_axis(v: f64) -> String { if (v - v.round()).abs() < 1e-6 { format!("{}", v.round() as i64) } else { format!("{v:.1}") } }

struct PlotFrame { w: f32, h: f32, pad: f32, min_v: f64, max_v: f64, span: f64, n_cats: usize }
impl PlotFrame {
    fn new(w: f32, h: f32, pad: f32, min_v: f64, max_v: f64, n_cats: usize) -> Self {
        let min_v = min_v.min(0.0);
        let max_v = if min_v < 0.0 { max_v.max(0.0) } else { max_v.max(0.001) };
        Self { w: w.max(120.0), h: h.max(60.0), pad, min_v, max_v, span: (max_v - min_v).max(0.001), n_cats: n_cats.max(1) }
    }
    fn x_at(&self, ci: usize) -> f32 {
        if self.n_cats <= 1 { self.w * 0.5 } else { self.pad + (self.w - 2.0 * self.pad) * ci as f32 / (self.n_cats - 1) as f32 }
    }
    fn y_at(&self, val: f64) -> f32 {
        let v = if val.is_finite() { val } else { 0.0 };
        self.pad + ((self.max_v - v) / self.span) as f32 * (self.h - 2.0 * self.pad)
    }
    fn canvas(&self, key: &str, theme: &AntTheme) -> El {
        el().key(format!("{key}-plot")).w(self.w).h(self.h).clip_x().radius(theme.border_radius_sm).fill(theme.color_fill_quaternary)
    }
    fn y_axis(&self, key: &str, theme: &AntTheme) -> El {
        col().key(format!("{key}-yaxis")).w(42.0).h(self.h).justify_between().items_end()
            .child(text(fmt_axis(self.max_v)).font(theme.font_sm()).color(theme.color_text_tertiary))
            .child(text(fmt_axis((self.max_v + self.min_v) * 0.5)).font(theme.font_sm()).color(theme.color_text_tertiary))
            .child(text(fmt_axis(self.min_v)).font(theme.font_sm()).color(theme.color_text_tertiary))
    }
}

fn chart_body(key: &str, y_axis: El, plot: El, model: &GridChartModel, theme: &AntTheme, gap: f32) -> El {
    let mut labels = row().grow(1.0).min_w(0.0).gap(gap);
    for cat in &model.categories {
        labels = labels.child(text(cat.clone()).font(theme.font_sm()).color(theme.color_text_secondary).align(Align::Center).truncate().grow(1.0).min_w(0.0));
    }
    col().key(format!("{key}-body")).w_full().gap(4.0)
        .child(row().w_full().gap(6.0).items_end().child(y_axis).child(plot))
        .child(row().w_full().gap(6.0).child(el().w(42.0).shrink_by(0.0)).child(labels))
}

fn legend_item(key: String, color: Color, label: String, theme: &AntTheme) -> El {
    row().key(key).gap(4.0).center_y()
        .child(el().w(10.0).h(10.0).radius(2.0).fill(color))
        .child(text(label).font(theme.font_sm()).color(theme.color_text_secondary))
}

fn build_bar_body(model: &GridChartModel, theme: &AntTheme, key: &str, pf: &PlotFrame, stacked: bool) -> El {
    let bar_h = (pf.h - 4.0).max(20.0);
    let zero_y = ((pf.max_v - 0.0) / pf.span) as f32 * bar_h;
    let mut plot = pf.canvas(key, theme).child(
        el().pin(Some(0.0), Some(zero_y.clamp(0.0, pf.h - 1.0)), Some(0.0), None).h(1.0).fill(theme.color_border_secondary).inert(),
    );
    let cat_w = pf.w / pf.n_cats as f32;
    let tip = |si: usize, ci: usize, v: f64| format!("{} · {}: {}", model.series[si].name, model.categories[ci], fmt_axis(v));
    for ci in 0..model.categories.len() {
        let cx0 = ci as f32 * cat_w;
        if stacked {
            let bw = (cat_w * 0.6).clamp(8.0, 28.0);
            let bx = cx0 + (cat_w - bw) * 0.5;
            let (mut pos_y, mut neg_y) = (zero_y, zero_y);
            let mut stack_el = el().key(format!("{key}-stack-{ci}")).w(bw).h(bar_h).pin(Some(bx), Some(0.0), None, None).inert();
            for (si, s) in model.series.iter().enumerate() {
                let v = s.values.get(ci).copied().unwrap_or(0.0);
                if !v.is_finite() || v == 0.0 { continue; }
                let h = ((v.abs() / pf.span) as f32 * bar_h).max(1.5);
                let top = if v > 0.0 { pos_y -= h; pos_y } else { let t = neg_y; neg_y += h; t };
                stack_el = stack_el.child(el().key(format!("{key}-stack-bar-{si}-{ci}")).w(bw).h(h).fill(series_color(si)).pin(Some(0.0), Some(top), None, None).help(tip(si, ci, v)).inert());
            }
            plot = plot.child(stack_el);
        } else {
            let n_s = model.series.len().max(1) as f32;
            let bw = (cat_w / n_s - 2.0).clamp(4.0, 18.0);
            let group_w = n_s * bw + (n_s - 1.0) * 2.0;
            let start_x = cx0 + (cat_w - group_w) * 0.5;
            for (si, s) in model.series.iter().enumerate() {
                let v = s.values.get(ci).copied().unwrap_or(0.0);
                if !v.is_finite() || v == 0.0 { continue; }
                let h = ((v.abs() / pf.span) as f32 * bar_h).max(2.0);
                let top = if v > 0.0 { zero_y - h } else { zero_y };
                let bx = start_x + si as f32 * (bw + 2.0);
                plot = plot.child(el().key(format!("{key}-bar-{si}-{ci}")).w(bw).h(h).radius(2.0).fill(series_color(si)).pin(Some(bx), Some(top), None, None).help(tip(si, ci, v)).inert());
            }
        }
    }
    chart_body(key, pf.y_axis(key, theme), plot, model, theme, 6.0)
}

fn build_pie_body(cx: &UiCtx, model: &GridChartModel, theme: &AntTheme, key: &str, plot_h: f32, empty_label: &str) -> El {
    let values: Vec<f64> = (0..model.categories.len()).map(|ci| model.series[0].values.get(ci).copied().filter(|v| v.is_finite() && *v > 0.0).unwrap_or(0.0)).collect();
    let total: f64 = values.iter().sum();
    if total <= 0.0 {
        return text(empty_label.to_owned()).key(format!("{key}-empty")).h(plot_h).font(theme.font_sm()).color(theme.color_text_tertiary);
    }
    let size = (plot_h - 8.0).clamp(96.0, 180.0);
    let (mut canvas, mut acc) = (el().key(format!("{key}-pie")).w(size).h(size), 0.0_f64);
    for (ci, &value) in values.iter().enumerate().filter(|(_, v)| **v > 0.0) {
        let start = -std::f32::consts::FRAC_PI_2 + (acc / total) as f32 * std::f32::consts::TAU;
        let sweep = ((value / total) as f32 * std::f32::consts::TAU).max(0.01);
        canvas = canvas.child(
            CircularArc::new(size, 1.0).key(format!("{key}-pie-arc-{ci}")).stroke_width((size * 0.28).clamp(18.0, 44.0))
                .start_rad(start).sweep_rad(sweep).cap(CircularArcCap::Butt).active_color(series_color(ci)).trail_color(series_color(ci))
                .build_ctx(cx).pin(Some(0.0), Some(0.0), None, None).help(format!("{}: {}", model.categories[ci], fmt_axis(value))),
        );
        acc += value;
    }
    let mut legend = row().key(format!("{key}-pie-legend")).grow(1.0).min_w(0.0).flex_wrap().gap(10.0).center_y();
    for (ci, cat) in model.categories.iter().enumerate() {
        legend = legend.child(legend_item(format!("{key}-pie-legend-{ci}"), series_color(ci), format!("{cat} · {}", fmt_axis(values[ci])), theme));
    }
    col().key(format!("{key}-pie-body")).w_full().gap(8.0).child(row().w_full().gap(16.0).items_center().child(canvas).child(legend))
}

pub fn render_grid_chart(cx: &UiCtx, key: &str, model: &GridChartModel, kind: GridChartKind) -> El {
    let theme = cx.theme();
    let empty_label = &cx.locale_ext::<crate::locale::DesktopLocale>().data_grid.no_chart_data;
    let (root_w, plot_h) = (model.width.max(240.0), (model.height - 60.0).max(80.0));
    let mut root = col().key(key.to_owned()).role("img").label(model.title.clone()).w(root_w).gap(8.0).px(12.0).py(12.0)
        .radius(theme.border_radius).border(1.0, theme.color_border_secondary).fill(theme.color_bg_container);
    if !model.title.is_empty() { root = root.child(text(model.title.clone()).key(format!("{key}-title")).font(theme.font_strong()).color(theme.color_text)); }
    if model.is_empty() {
        return root.child(text(empty_label.clone()).key(format!("{key}-empty")).h(plot_h).font(theme.font_sm()).color(theme.color_text_tertiary));
    }
    if kind == GridChartKind::Pie { return root.child(build_pie_body(cx, model, theme, key, plot_h, empty_label)); }

    let mut legend = row().key(format!("{key}-legend")).gap(12.0).center_y();
    for (si, s) in model.series.iter().enumerate() { legend = legend.child(legend_item(format!("{key}-legend-{si}"), series_color(si), s.name.clone(), theme)); }
    root = root.child(legend);

    let (min_v, max_v) = if kind == GridChartKind::StackedBar {
        (0..model.categories.len()).fold((0.0_f64, 0.0_f64), |(lo, hi), ci| {
            let (neg, pos) = model.series.iter().filter_map(|s| s.values.get(ci).copied().filter(|v| v.is_finite()))
                .fold((0.0, 0.0), |(n, p), v| if v < 0.0 { (n + v, p) } else { (n, p + v) });
            (lo.min(neg), hi.max(pos))
        })
    } else {
        (model.min_value(), model.max_value())
    };
    let pf = PlotFrame::new((root_w - 78.0).max(120.0), plot_h, if kind == GridChartKind::Scatter { 10.0 } else { 8.0 }, min_v, max_v, model.categories.len());
    let body = match kind {
        GridChartKind::Bar => build_bar_body(model, theme, key, &pf, false),
        GridChartKind::StackedBar => build_bar_body(model, theme, key, &pf, true),
        GridChartKind::Combo => {
            let bar_h = (pf.h - 4.0).max(20.0);
            let zero_y = ((pf.max_v - 0.0) / pf.span) as f32 * bar_h;
            let mut canvas = pf.canvas(key, theme).child(
                el().pin(Some(0.0), Some(zero_y.clamp(0.0, pf.h - 1.0)), Some(0.0), None).h(1.0).fill(theme.color_border_secondary).inert(),
            );
            let cat_w = pf.w / pf.n_cats as f32;
            let bar_series_end = if model.series.len() >= 2 { model.series.len() - 1 } else { 1 };
            let n_bars = bar_series_end.max(1) as f32;
            let bw = (cat_w / n_bars - 4.0).clamp(6.0, 22.0);
            let group_w = n_bars * bw + (n_bars - 1.0) * 4.0;
            for ci in 0..model.categories.len() {
                let start_x = ci as f32 * cat_w + (cat_w - group_w) * 0.5;
                for (si, s) in model.series.iter().take(bar_series_end).enumerate() {
                    let v = s.values.get(ci).copied().unwrap_or(0.0);
                    if !v.is_finite() || v == 0.0 { continue; }
                    let h = ((v.abs() / pf.span) as f32 * bar_h).max(2.0);
                    let top = if v > 0.0 { zero_y - h } else { zero_y };
                    let bx = start_x + si as f32 * (bw + 4.0);
                    canvas = canvas.child(el().key(format!("{key}-combo-bar-{si}-{ci}")).w(bw).h(h).radius(2.0).fill(series_color(si)).pin(Some(bx), Some(top), None, None).help(format!("{} · {}: {}", s.name, model.categories[ci], fmt_axis(v))).inert());
                }
            }
            let line_si = model.series.len() - 1;
            let ls = &model.series[line_si];
            let lcolor = if model.series.len() >= 2 { series_color(line_si) } else { series_color(1) };
            let mut prev = None::<(f32, f32)>;
            for (ci, cat) in model.categories.iter().enumerate() {
                let v = ls.values.get(ci).copied().unwrap_or(0.0);
                let (x, y) = (ci as f32 * cat_w + cat_w * 0.5, pf.y_at(v));
                if let Some((px, py)) = prev {
                    let (dx, dy) = (x - px, y - py);
                    let len = (dx * dx + dy * dy).sqrt().max(1.0);
                    canvas = canvas.child(el().key(format!("{key}-combo-line-{ci}")).w(len).h(2.0).radius(1.0).fill(lcolor).pin(Some(px + dx * 0.5 - len * 0.5), Some(py + dy * 0.5 - 1.0), None, None).rotate(dy.atan2(dx)).inert());
                }
                prev = Some((x, y));
                canvas = canvas.child(el().key(format!("{key}-combo-dot-{ci}")).w(7.0).h(7.0).radius(3.5).fill(lcolor).pin(Some(x - 3.5), Some(y - 3.5), None, None).help(format!("{} · {cat}: {}", ls.name, fmt_axis(v))).inert());
            }
            chart_body(key, pf.y_axis(key, theme), canvas, model, theme, 6.0)
        }
        GridChartKind::Area => {
            let (base_y, mut canvas) = (pf.y_at(0.0), pf.canvas(key, theme));
            for (si, s) in model.series.iter().enumerate() {
                let color = series_color(si);
                let line: Vec<[f32; 2]> = (0..model.categories.len()).map(|ci| [pf.x_at(ci), pf.y_at(s.values.get(ci).copied().unwrap_or(0.0))]).collect();
                if line.len() >= 2 {
                    let mut poly = line.clone();
                    poly.push([line[line.len() - 1][0], base_y]);
                    poly.push([line[0][0], base_y]);
                    canvas = canvas.child(el().w(pf.w).h(pf.h).pin(Some(0.0), Some(0.0), None, None).inert().shape(Shape::with_capacity(2).view_box(pf.w, pf.h).fill(poly, color.alpha(0.24)).stroke(line, 2.0, color)));
                }
            }
            chart_body(key, pf.y_axis(key, theme), canvas, model, theme, 0.0)
        }
        GridChartKind::Scatter => {
            let mut canvas = pf.canvas(key, theme);
            for (si, s) in model.series.iter().enumerate() {
                for (ci, cat) in model.categories.iter().enumerate() {
                    let v = s.values.get(ci).copied().filter(|x| x.is_finite()).unwrap_or(0.0);
                    canvas = canvas.child(
                        el().key(format!("{key}-sc-{si}-{ci}")).w(8.0).h(8.0).radius(4.0).fill(series_color(si).alpha(0.85))
                            .border(1.0, theme.color_bg_container).pin(Some(pf.x_at(ci) - 4.0), Some(pf.y_at(v) - 4.0), None, None)
                            .help(format!("{} · {cat}: {}", s.name, fmt_axis(v))).inert(),
                    );
                }
            }
            chart_body(key, pf.y_axis(key, theme), canvas, model, theme, 0.0)
        }
        _ => {
            let mut canvas = pf.canvas(key, theme);
            for (si, s) in model.series.iter().enumerate() {
                let (color, mut prev) = (series_color(si), None::<(f32, f32)>);
                for (ci, cat) in model.categories.iter().enumerate() {
                    let v = s.values.get(ci).copied().unwrap_or(0.0);
                    let (x, y) = (pf.x_at(ci), pf.y_at(v));
                    if let Some((px, py)) = prev {
                        let (dx, dy) = (x - px, y - py);
                        let len = (dx * dx + dy * dy).sqrt().max(1.0);
                        canvas = canvas.child(
                            el().key(format!("{key}-line-{si}-{ci}")).w(len).h(2.0).radius(1.0).fill(color)
                                .pin(Some(px + dx * 0.5 - len * 0.5), Some(py + dy * 0.5 - 1.0), None, None).rotate(dy.atan2(dx)).inert(),
                        );
                    }
                    prev = Some((x, y));
                    canvas = canvas.child(
                        el().key(format!("{key}-dot-{si}-{ci}")).w(7.0).h(7.0).radius(3.5).fill(color)
                            .pin(Some(x - 3.5), Some(y - 3.5), None, None).help(format!("{} · {cat}: {}", s.name, fmt_axis(v))).inert(),
                    );
                }
            }
            chart_body(key, pf.y_axis(key, theme), canvas, model, theme, 0.0)
        }
    };
    root.child(body)
}
