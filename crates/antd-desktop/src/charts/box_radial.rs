//! Statistical [`BoxPlot`] (Min / Q1 / Median / Q3 / Max five-number summary + outliers) and
//! concentric [`RadialBarChart`] (Jade-disk / `circular_arc` 4× RGSS rings with automatic CPU
//! fallback). Strict `0-FPS` idle.

use std::collections::HashSet;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::rc::Rc;

use antd_primitives::circular_arc::{ArcCap, CircularArcSpec, build_circular_arc_ctx};
use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use rune::{Color, El, LineCap, PointerEvent, PointerHandler, Shape, TextStyle, col, el, row, text};

use super::common::{
    ChartLegendEntry, ChartTooltipRow, LegendMarkerKind, build_interactive_legend,
    build_tooltip_card, paint_disc, paint_ring_stroke, place_tooltip_x, update_hover_series,
};
use super::theme::{
    chart_palette_10, chart_surface, compute_nice_bounds, ensure_chart_aa_contrast,
    format_chart_number,
};
use crate::locale::DesktopLocale;

/// Five-number summary datum for [`BoxPlot`].
#[derive(Clone, Debug)]
pub struct BoxDatum {
    pub label: String,
    pub min: f64,
    pub q1: f64,
    pub median: f64,
    pub q3: f64,
    pub max: f64,
    pub outliers: Vec<f64>,
    pub color: Option<Color>,
}

impl BoxDatum {
    pub fn new(
        label: impl Into<String>,
        min: f64,
        q1: f64,
        median: f64,
        q3: f64,
        max: f64,
    ) -> Self {
        Self {
            label: label.into(),
            min,
            q1,
            median,
            q3,
            max,
            outliers: Vec::new(),
            color: None,
        }
    }

    pub fn outliers(mut self, outliers: Vec<f64>) -> Self {
        self.outliers = outliers;
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

#[derive(Clone, Copy, Debug)]
struct BoxUiState {
    hover_idx: Option<usize>,
    measured_w: f32,
}

impl Default for BoxUiState {
    fn default() -> Self {
        Self {
            hover_idx: None,
            measured_w: 500.0,
        }
    }
}

/// Semantic sub-parts exposed by [`BoxPlot`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BoxPlotPart {
    Root,
    Header,
    Plot,
    Tooltip,
}

/// Five-number summary box-and-whisker chart (`@ant-design/plots` `Box`).
pub struct BoxPlot {
    key: String,
    title: Option<String>,
    data: Vec<BoxDatum>,
    height: f32,
    unit: String,
    decimals: usize,
    parts: PartModifiers<BoxPlotPart>,
}

impl BoxPlot {
    pub fn new(key: impl Into<String>, data: Vec<BoxDatum>) -> Self {
        Self {
            key: key.into(),
            title: None,
            data,
            height: 230.0,
            unit: String::new(),
            decimals: 1,
            parts: PartModifiers::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(140.0);
        self
    }

    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = unit.into();
        self
    }

    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals.min(2);
        self
    }

    pub fn parts(mut self, parts: PartModifiers<BoxPlotPart>) -> Self {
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
            .get::<BoxUiState>(&scope, &self.key)
            .unwrap_or_default();

        let bg = chart_surface(theme);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);

        let (mut d_min, mut d_max) = (f64::INFINITY, f64::NEG_INFINITY);
        for b in &self.data {
            d_min = d_min.min(b.min);
            d_max = d_max.max(b.max);
            for &o in &b.outliers {
                d_min = d_min.min(o);
                d_max = d_max.max(o);
            }
        }
        if !d_min.is_finite() {
            d_min = 0.0;
            d_max = 100.0;
        }
        let (y_lo, y_hi, y_step) = compute_nice_bounds(d_min, d_max, false, 4);
        let y_span = (y_hi - y_lo).max(1e-6);

        let plot_w = if ui.measured_w > 80.0 {
            ui.measured_w
        } else {
            500.0
        };
        let plot_h = self.height;
        let pad_t = 14.0_f32;
        let pad_b = 10.0_f32;
        let inner_h = (plot_h - pad_t - pad_b).max(24.0);
        let to_y = |v: f64| pad_t + inner_h * (1.0 - ((v - y_lo) / y_span).clamp(0.0, 1.0) as f32);

        let n = self.data.len().max(1);
        let slot_w = plot_w / n as f32;
        let box_w = (slot_w * 0.44).clamp(14.0, 44.0);
        let cap_w = box_w * 0.56;
        let hover_idx = ui.hover_idx.filter(|&i| i < self.data.len());

        let mut sh = Shape::with_capacity(self.data.len() * 6 + 6).view_box(plot_w, plot_h);
        let mut gv = y_lo;
        let mut guard = 0usize;
        while gv <= y_hi + y_step * 0.01 && guard < 12 {
            let py = to_y(gv);
            sh = sh.segment([0.0, py], [plot_w, py], 1.0, LineCap::Butt, theme.color_split);
            gv += y_step;
            guard += 1;
        }

        for (i, b) in self.data.iter().enumerate() {
            let cx_b = (i as f32 + 0.5) * slot_w;
            let c = b.color.unwrap_or(palette[i % palette.len()]);
            let alpha = if hover_idx.is_some() && hover_idx != Some(i) {
                0.38
            } else {
                1.0
            };
            let y_min = to_y(b.min);
            let y_q1 = to_y(b.q1);
            let y_med = to_y(b.median);
            let y_q3 = to_y(b.q3);
            let y_max = to_y(b.max);

            // Whisker stem & end caps
            sh = sh.segment([cx_b, y_max], [cx_b, y_q3], 1.5, LineCap::Butt, c.alpha(alpha));
            sh = sh.segment([cx_b, y_q1], [cx_b, y_min], 1.5, LineCap::Butt, c.alpha(alpha));
            sh = sh.segment([cx_b - cap_w * 0.5, y_max], [cx_b + cap_w * 0.5, y_max], 1.6, LineCap::Round, c.alpha(alpha));
            sh = sh.segment([cx_b - cap_w * 0.5, y_min], [cx_b + cap_w * 0.5, y_min], 1.6, LineCap::Round, c.alpha(alpha));
            // IQR box
            let box_top = y_q3.min(y_q1);
            let box_h = (y_q1 - y_q3).abs().max(2.0);
            sh = sh.rounded_rect([cx_b - box_w * 0.5, box_top, box_w, box_h], 3.0, c.alpha(0.32 * alpha));
            sh = sh.stroke_with(
                vec![
                    [cx_b - box_w * 0.5, box_top],
                    [cx_b + box_w * 0.5, box_top],
                    [cx_b + box_w * 0.5, box_top + box_h],
                    [cx_b - box_w * 0.5, box_top + box_h],
                ],
                true,
                1.6,
                LineCap::Butt,
                c.alpha(alpha),
            );
            // Median bar
            sh = sh.segment(
                [cx_b - box_w * 0.5, y_med],
                [cx_b + box_w * 0.5, y_med],
                2.5,
                LineCap::Butt,
                theme.color_text.alpha(alpha),
            );
            // Outliers
            for &ov in &b.outliers {
                let oy = to_y(ov);
                sh = paint_disc(sh, cx_b, oy, 3.5, bg);
                sh = paint_ring_stroke(sh, cx_b, oy, 3.5, 1.4, c.alpha(alpha));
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

        let mut plot = el()
            .key(format!("{}/plot", self.key))
            .grow(1.0)
            .min_w(120.0)
            .h(plot_h)
            .clip_x()
            .on_layout_any(move |rect, _| {
                let prev = st_lay
                    .get::<BoxUiState>(&sc_lay, &k_lay)
                    .unwrap_or_default()
                    .measured_w;
                if rect[2] > 80.0 && (rect[2] - prev).abs() > 1.5 {
                    st_lay.update(&sc_lay, &k_lay, BoxUiState::default, |u| u.measured_w = rect[2]);
                }
            })
            .on_pointer_move_local_handler(PointerHandler::from_erased(
                move |_, ev: PointerEvent, _| {
                    if n == 0 {
                        return;
                    }
                    let idx = ((ev.x / ev.w.max(1.0)) * n as f32)
                        .floor()
                        .clamp(0.0, (n - 1) as f32) as usize;
                    let cur = st_mv
                        .get::<BoxUiState>(&sc_mv, &k_mv)
                        .unwrap_or_default()
                        .hover_idx;
                    if cur != Some(idx) {
                        st_mv.update(&sc_mv, &k_mv, BoxUiState::default, |u| u.hover_idx = Some(idx));
                    }
                },
            ))
            .on_hover_change_any(move |inside, _| {
                if !inside {
                    let cur = st_ex
                        .get::<BoxUiState>(&sc_ex, &k_ex)
                        .unwrap_or_default()
                        .hover_idx;
                    if cur.is_some() {
                        st_ex.update(&sc_ex, &k_ex, BoxUiState::default, |u| u.hover_idx = None);
                    }
                }
            })
            .child(el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).inert().shape(sh));

        if let Some(hi) = hover_idx
            && let Some(b) = self.data.get(hi)
        {
            let c = b.color.unwrap_or(palette[hi % palette.len()]);
            let tip = build_tooltip_card(
                format!("{}/tooltip", self.key),
                b.label.clone(),
                vec![
                    ChartTooltipRow::new("Max", format!("{}{}", format_chart_number(b.max, self.decimals), self.unit), Some(c)),
                    ChartTooltipRow::new("Q3", format!("{}{}", format_chart_number(b.q3, self.decimals), self.unit), None),
                    ChartTooltipRow::new(loc.median.clone(), format!("{}{}", format_chart_number(b.median, self.decimals), self.unit), None),
                    ChartTooltipRow::new("Q1", format!("{}{}", format_chart_number(b.q1, self.decimals), self.unit), None),
                    ChartTooltipRow::new("Min", format!("{}{}", format_chart_number(b.min, self.decimals), self.unit), None),
                ],
                theme,
            );
            let tx_px = place_tooltip_x((hi as f32 + 0.5) * slot_w, plot_w, 140.0);
            let tip = self.parts.apply_part(BoxPlotPart::Tooltip, tip, theme);
            plot = plot.child(tip.pin(Some(tx_px), Some(8.0), None, None));
        }

        let plot = self.parts.apply_part(BoxPlotPart::Plot, plot, theme);

        let mut y_col = col()
            .w(44.0)
            .h(plot_h)
            .pt(pad_t - 4.0)
            .pb(pad_b - 2.0)
            .pr(6.0)
            .shrink_by(0.0)
            .justify_between()
            .items_end();
        let mut ticks = Vec::new();
        let mut cur = y_lo;
        guard = 0;
        while cur <= y_hi + y_step * 0.01 && guard < 12 {
            ticks.push(cur);
            cur += y_step;
            guard += 1;
        }
        for tv in ticks.into_iter().rev() {
            y_col = y_col.child(
                text(format_chart_number(tv, if y_step < 1.0 { 1 } else { 0 }))
                    .font(theme.font_tabular(10.0).lh(13.0))
                    .color(sec_fg),
            );
        }

        let x_cats = row().w_full().pl(44.0).children(self.data.iter().map(|b| {
            el().grow(1.0).min_w(0.0).center().child(
                text(b.label.clone())
                    .font(TextStyle::new(10.5, 400.0).lh(14.0))
                    .color(sec_fg)
                    .truncate(),
            )
        }));

        let mut root = col()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .padding(14.0)
            .gap(8.0)
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary);

        if let Some(t) = self.title {
            let hdr = row().w_full().justify_between().center_y().child(
                text(t).font(theme.font_strong()).color(theme.color_text).truncate(),
            );
            root = root.child(self.parts.apply_part(BoxPlotPart::Header, hdr, theme));
        }

        root = root
            .child(row().w_full().min_w(0.0).child(y_col).child(plot))
            .child(x_cats);
        self.parts.apply_root(root, theme)
    }
}

/// One concentric bar entry inside [`RadialBarChart`].
#[derive(Clone, Debug)]
pub struct RadialBarItem {
    pub id: String,
    pub label: String,
    pub value: f64,
    pub color: Option<Color>,
}

impl RadialBarItem {
    pub fn new(id: impl Into<String>, label: impl Into<String>, value: f64) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value: value.max(0.0),
            color: None,
        }
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

#[derive(Clone, Debug, Default)]
struct RadialBarUiState {
    hidden_ids: HashSet<String>,
    hovered_id: Option<String>,
}

/// Semantic sub-parts exposed by [`RadialBarChart`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RadialBarPart {
    Root,
    Header,
    Rings,
    Legend,
}

/// Concentric radial bar ("Jade / 玉珏图") chart reusing `circular_arc::build_circular_arc_ctx`
/// with automatic `Pending/Failed` CPU fallback. Strict `0-FPS` idle.
pub struct RadialBarChart {
    key: String,
    title: Option<String>,
    items: Vec<RadialBarItem>,
    max_value: Option<f64>,
    size: f32,
    decimals: usize,
    show_legend: bool,
    parts: PartModifiers<RadialBarPart>,
}

impl RadialBarChart {
    pub fn new(key: impl Into<String>, items: Vec<RadialBarItem>) -> Self {
        Self {
            key: key.into(),
            title: None,
            items,
            max_value: None,
            size: 210.0,
            decimals: 0,
            show_legend: true,
            parts: PartModifiers::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn max_value(mut self, max: f64) -> Self {
        self.max_value = Some(max.max(1e-6));
        self
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size.clamp(140.0, 340.0);
        self
    }

    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals.min(2);
        self
    }

    pub fn show_legend(mut self, show: bool) -> Self {
        self.show_legend = show;
        self
    }

    pub fn parts(mut self, parts: PartModifiers<RadialBarPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let palette = chart_palette_10(theme);
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let ui = store
            .get::<RadialBarUiState>(&scope, &self.key)
            .unwrap_or_default();

        let bg = chart_surface(theme);
        let focused = ui.hovered_id.as_deref();
        let vis_items: Vec<(usize, &RadialBarItem, Color)> = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, it)| !ui.hidden_ids.contains(&it.id))
            .map(|(i, it)| (i, it, it.color.unwrap_or(palette[i % palette.len()])))
            .collect();

        let max_v = self.max_value.unwrap_or_else(|| {
            vis_items
                .iter()
                .map(|(_, it, _)| it.value)
                .fold(0.0_f64, f64::max)
                .max(1.0)
        });

        let sz = self.size;
        let count = vis_items.len().max(1);
        let step_px = ((sz * 0.34) / count as f32).clamp(9.0, 18.0);
        let stroke_w = (step_px * 0.66).max(5.0);
        let sweep_rad = TAU * 0.78;
        let start_rad = -FRAC_PI_2;

        let mut rings = el()
            .key(format!("{}/rings", self.key))
            .size(sz, sz)
            .shrink_by(0.0)
            .role("img")
            .label(self.title.clone().unwrap_or_else(|| self.key.clone()));

        for (rank, &(_, item, c)) in vis_items.iter().enumerate() {
            let ring_sz = (sz - rank as f32 * step_px * 2.0).max(32.0);
            let offset = (sz - ring_sz) * 0.5;
            let frac = (item.value / max_v).clamp(0.0, 1.0) as f32;
            let alpha = if focused.is_some() && focused != Some(item.id.as_str()) {
                0.24
            } else {
                1.0
            };
            let arc = build_circular_arc_ctx(
                cx,
                CircularArcSpec {
                    size: ring_sz,
                    stroke_width: stroke_w.min(ring_sz * 0.25),
                    start_rad,
                    sweep_rad,
                    frac,
                    success_frac: None,
                    cap: ArcCap::Round,
                    steps: None,
                    trail_color: theme.color_fill_tertiary,
                    active_color: c.alpha(alpha),
                    success_color: theme.success.base,
                    gradient_stops: None,
                },
            );
            rings = rings.child(
                el().key(format!("{}/arc-{}", self.key, item.id))
                    .pin(Some(offset), Some(offset), None, None)
                    .size(ring_sz, ring_sz)
                    .inert()
                    .child(arc),
            );
        }
        let rings = self.parts.apply_part(RadialBarPart::Rings, rings, theme);

        let mut root = col()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .padding(14.0)
            .gap(10.0)
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary);

        if let Some(t) = self.title {
            let hdr = row().w_full().justify_between().center_y().child(
                text(t).font(theme.font_strong()).color(theme.color_text).truncate(),
            );
            root = root.child(self.parts.apply_part(RadialBarPart::Header, hdr, theme));
        }

        root = root.child(row().w_full().center().child(rings));

        if self.show_legend && !self.items.is_empty() {
            let entries: Vec<ChartLegendEntry> = self
                .items
                .iter()
                .enumerate()
                .map(|(i, it)| ChartLegendEntry {
                    id: it.id.clone(),
                    label: it.label.clone(),
                    color: it.color.unwrap_or(palette[i % palette.len()]),
                    visible: !ui.hidden_ids.contains(&it.id),
                    focused: focused == Some(it.id.as_str()),
                    dimmed: focused.is_some() && focused != Some(it.id.as_str()),
                    suffix: Some(format_chart_number(it.value, self.decimals)),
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
                    st_t.update(&sc_t, &k_t, RadialBarUiState::default, |u| {
                        if next_vis {
                            u.hidden_ids.remove(&id);
                        } else {
                            u.hidden_ids.insert(id);
                        }
                    });
                }),
                Rc::new(move |next_hov| {
                    update_hover_series::<RadialBarUiState>(
                        &st_h,
                        &sc_h,
                        &k_h,
                        next_hov,
                        |u| &u.hovered_id,
                        |u, v| u.hovered_id = v,
                    );
                }),
            );
            root = root.child(self.parts.apply_part(RadialBarPart::Legend, legend, theme));
        }

        self.parts.apply_root(root, theme)
    }
}
