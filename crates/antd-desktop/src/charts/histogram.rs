//! Statistical [`HistogramChart`] (`@ant-design/plots` `Histogram`) with pure-Rust sample
//! binning (`AutoSturges`, `AutoFreedmanDiaconis`, `Count`, `Width`), Frequency / Probability
//! Density toggle, optional Gaussian KDE curve overlay, mean indicator line, declarative
//! [`ChartAnnotation`]s, crosshair capsule badges, collision-free data labels, element selection
//! callbacks, and hover tooltips. Rendered via `canvas_with` with strict `0-FPS` idle.

use std::collections::HashSet;
use std::f64::consts::PI;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::locale::is_zh_cn_tag;
use antd_tokens::types::mix;
use rune::{
    Color, Drag, DragHandler, El, LineCap, Phase, PointerEvent, PointerHandler, Shape, Tx,
    TxHandler, canvas_with, col, el, row, text,
};

use super::common::{
    ChartTooltipRow, build_chip_button, build_tooltip_card, paint_dashed_segment, place_tooltip_x,
    rounded_corners_poly, smooth_monotone_points,
};
use super::plot_kit::{
    AnnotationLayout, ChartAnnotation, ChartInteraction, ChartLegendPosition, ChartSelectEvent,
    ChartSelectFn, CrosshairMode, CrosshairSpec, DataLabelPlacement, LabelCandidate,
    chart_select_cb, estimate_label_size, paint_annotations, paint_axis_crosshair,
    place_non_overlapping_labels, render_annotation_badges, render_placed_labels,
    resolve_element_state, toggle_selection_key,
};
use super::theme::{
    chart_hover_band, chart_palette_10, chart_surface, compute_nice_bounds,
    ensure_chart_aa_contrast, format_chart_number,
};

/// Binning strategy used by [`HistogramChart`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum HistogramBinning {
    #[default]
    AutoSturges,
    AutoFreedmanDiaconis,
    Count(usize),
    Width(f64),
}

/// Y-axis metric mode for [`HistogramChart`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum HistogramMode {
    #[default]
    Frequency,
    Density,
}

/// One computed histogram interval bin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HistogramBin {
    pub start: f64,
    pub end: f64,
    pub count: usize,
    pub share: f64,
    pub density: f64,
}

#[derive(Clone, Debug)]
struct HistogramUiState {
    mode_override: Option<HistogramMode>,
    curve_override: Option<bool>,
    selected_keys: HashSet<String>,
    hover_idx: Option<usize>,
    hover_y: Option<f32>,
    measured_w: f32,
}

impl Default for HistogramUiState {
    fn default() -> Self {
        Self {
            mode_override: None,
            curve_override: None,
            selected_keys: HashSet::new(),
            hover_idx: None,
            hover_y: None,
            measured_w: 520.0,
        }
    }
}

/// Semantic sub-parts exposed by [`HistogramChart`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HistogramPart {
    Root,
    Header,
    Plot,
    Tooltip,
}

fn quantile_sorted(sorted: &[f64], p: f64) -> f64 {
    if sorted.len() == 1 {
        return sorted[0];
    }
    let idx = p.clamp(0.0, 1.0) * (sorted.len() - 1) as f64;
    let lo = idx.floor() as usize;
    let hi = (lo + 1).min(sorted.len() - 1);
    let t = idx - lo as f64;
    sorted[lo] * (1.0 - t) + sorted[hi] * t
}

fn sturges_count(n: usize) -> usize {
    if n <= 1 {
        1
    } else {
        ((n as f64).log2() + 1.0).ceil().clamp(1.0, 64.0) as usize
    }
}

fn filter_sorted(samples: &[f64]) -> Vec<f64> {
    let mut out: Vec<f64> = samples.iter().copied().filter(|v| v.is_finite()).collect();
    out.sort_by(f64::total_cmp);
    out
}

/// Bins finite samples into contiguous `[start, end)` intervals according to `binning`.
/// Returns an empty vector if no finite sample exists.
pub fn compute_histogram_bins(samples: &[f64], binning: HistogramBinning) -> Vec<HistogramBin> {
    let sorted = filter_sorted(samples);
    compute_bins_from_sorted(&sorted, binning)
}

fn compute_bins_from_sorted(sorted: &[f64], binning: HistogramBinning) -> Vec<HistogramBin> {
    let n = sorted.len();
    if n == 0 {
        return Vec::new();
    }
    let min_v = sorted[0];
    let max_v = sorted[n - 1];
    let span = max_v - min_v;
    if !span.is_finite() || span <= 1e-12 {
        return vec![HistogramBin {
            start: min_v - 0.5,
            end: min_v + 0.5,
            count: n,
            share: 1.0,
            density: 1.0,
        }];
    }

    let (lo, bin_w, count) = match binning {
        HistogramBinning::AutoSturges => {
            let k = sturges_count(n);
            (min_v, span / k as f64, k)
        }
        HistogramBinning::AutoFreedmanDiaconis => {
            let iqr = quantile_sorted(sorted, 0.75) - quantile_sorted(sorted, 0.25);
            if iqr > 1e-12 && n >= 2 {
                let h = 2.0 * iqr * (n as f64).powf(-1.0 / 3.0);
                if h.is_finite() && h > 1e-12 {
                    let k = (span / h).ceil().clamp(1.0, 64.0) as usize;
                    (min_v, span / k as f64, k)
                } else {
                    let k = sturges_count(n);
                    (min_v, span / k as f64, k)
                }
            } else {
                let k = sturges_count(n);
                (min_v, span / k as f64, k)
            }
        }
        HistogramBinning::Count(raw_k) => {
            let k = raw_k.clamp(1, 128);
            (min_v, span / k as f64, k)
        }
        HistogramBinning::Width(raw_w) => {
            if raw_w.is_finite() && raw_w > 1e-12 {
                let lo_a = (min_v / raw_w).floor() * raw_w;
                let hi_a = (max_v / raw_w).ceil() * raw_w;
                let est = ((hi_a - lo_a) / raw_w).round();
                if est.is_finite() && (1.0..=128.0).contains(&est) {
                    let k = (est as usize).max(1);
                    let w = if lo_a + raw_w * k as f64 >= max_v {
                        raw_w
                    } else {
                        ((max_v - lo_a) / k as f64).max(raw_w)
                    };
                    (lo_a, w, k)
                } else {
                    (min_v, span / 128.0, 128)
                }
            } else {
                let k = sturges_count(n);
                (min_v, span / k as f64, k)
            }
        }
    };

    let safe_w = bin_w.max(1e-12);
    let mut counts = vec![0usize; count];
    for &v in sorted {
        let raw_idx = ((v - lo) / safe_w).floor();
        let idx = if raw_idx.is_finite() {
            raw_idx.clamp(0.0, (count - 1) as f64) as usize
        } else {
            0
        };
        counts[idx] += 1;
    }

    let n_f = n as f64;
    counts
        .into_iter()
        .enumerate()
        .map(|(i, c)| {
            let start = lo + i as f64 * safe_w;
            let end = start + safe_w;
            let share = c as f64 / n_f;
            let density = share / safe_w;
            HistogramBin {
                start,
                end,
                count: c,
                share,
                density,
            }
        })
        .collect()
}

fn sample_stats(sorted: &[f64]) -> (f64, f64, f64) {
    let n = sorted.len();
    let mean = sorted.iter().sum::<f64>() / n as f64;
    let var = if n > 1 {
        sorted.iter().map(|&v| (v - mean) * (v - mean)).sum::<f64>() / (n - 1) as f64
    } else {
        0.0
    };
    let std_dev = var.sqrt().max(0.0);
    let span = (sorted[n - 1] - sorted[0]).max(0.0);
    let bw = if std_dev > 1e-12 && n > 1 {
        1.06 * std_dev * (n as f64).powf(-0.2)
    } else if span > 1e-12 {
        span * 0.1
    } else {
        0.5
    };
    (mean, std_dev, bw.max(1e-6))
}

fn compute_kde_points(sorted: &[f64], bw: f64, lo: f64, hi: f64, scale: f64) -> Vec<(f64, f64)> {
    let n = sorted.len();
    if n == 0 || !bw.is_finite() || bw <= 0.0 || hi <= lo {
        return Vec::new();
    }
    let steps = 64usize;
    let inv_h = 1.0 / bw;
    let norm = scale * inv_h / (n as f64 * (2.0 * PI).sqrt());
    let span = hi - lo;
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let x = lo + span * (i as f64 / steps as f64);
        let sum: f64 = sorted
            .iter()
            .map(|&v| {
                let z = (x - v) * inv_h;
                (-0.5 * z * z).exp()
            })
            .sum();
        let y = (sum * norm).max(0.0);
        pts.push((x, if y.is_finite() { y } else { 0.0 }));
    }
    pts
}

#[derive(Clone)]
struct HistogramCanvasCfg {
    x_lo: f64,
    x_hi: f64,
    y_max: f64,
    y_step: f64,
    pad_t: f32,
    pad_b: f32,
    mode: HistogramMode,
    crosshair: CrosshairMode,
    hover_idx: Option<usize>,
    hover_y: Option<f32>,
    selected_keys: HashSet<String>,
    highlight_enabled: bool,
    annotations: Vec<ChartAnnotation>,
    theme: antd_tokens::theme::AntTheme,
    show_mean: bool,
    mean: f64,
    bar_color: Color,
    curve_color: Color,
    grid_color: Color,
    axis_color: Color,
    mean_color: Color,
    hover_band: Color,
}

fn paint_histogram_canvas(
    cw: f32,
    ch: f32,
    bins: &[HistogramBin],
    kde: &[(f64, f64)],
    cfg: &HistogramCanvasCfg,
) -> Shape {
    let inner_h = (ch - cfg.pad_t - cfg.pad_b).max(18.0);
    let x_span = (cfg.x_hi - cfg.x_lo).max(1e-9);
    let y_span = cfg.y_max.max(1e-9);
    let to_x = |v: f64| -> f32 { ((v - cfg.x_lo) / x_span).clamp(0.0, 1.0) as f32 * cw };
    let to_y = |v: f64| -> f32 { cfg.pad_t + inner_h * (1.0 - (v / y_span).clamp(0.0, 1.0) as f32) };
    let base_y = cfg.pad_t + inner_h;

    let mut shape = Shape::with_capacity(bins.len() + 14);
    let mut gv = 0.0_f64;
    let mut guard = 0usize;
    while gv <= cfg.y_max + cfg.y_step * 0.01 && guard < 12 {
        let py = to_y(gv);
        let col_c = if gv <= 1e-9 { cfg.axis_color } else { cfg.grid_color };
        shape = shape.segment([0.0, py], [cw, py], 1.0, LineCap::Butt, col_c);
        gv += cfg.y_step;
        guard += 1;
    }

    let layout = AnnotationLayout::cartesian(0.0, cfg.pad_t, cw, inner_h, cfg.x_lo, cfg.x_hi, 0.0, cfg.y_max);
    let (s_ann, _) = paint_annotations(shape, &cfg.annotations, layout, &cfg.theme);
    shape = s_ann;

    if let Some(hi) = cfg.hover_idx.filter(|&i| i < bins.len()) {
        let bin = &bins[hi];
        let bx0 = to_x(bin.start);
        let bx1 = to_x(bin.end);
        shape = shape.rounded_rect(
            [bx0, cfg.pad_t, (bx1 - bx0).max(2.0), inner_h],
            3.0,
            cfg.hover_band,
        );
    }

    let has_sel = !cfg.selected_keys.is_empty();
    let has_hov = cfg.hover_idx.is_some();
    for (i, bin) in bins.iter().enumerate() {
        let val = match cfg.mode {
            HistogramMode::Frequency => bin.count as f64,
            HistogramMode::Density => bin.density,
        };
        let x0 = to_x(bin.start);
        let x1 = to_x(bin.end);
        let gap = if bins.len() > 28 { 1.0 } else { 1.5 };
        let bw = (x1 - x0 - gap).max(1.5);
        let bx = x0 + gap * 0.5;
        let top = to_y(val);
        let bh = (base_y - top).max(if bin.count > 0 { 1.5 } else { 0.0 });
        if bh > 0.0 {
            let skey = format!("bin:{i}");
            let is_sel = cfg.selected_keys.contains(&skey);
            let is_hov = cfg.hover_idx == Some(i);
            let vs = resolve_element_state(is_sel, has_sel, is_hov, has_hov, cfg.highlight_enabled);
            let dim = if matches!(vs, super::plot_kit::ChartElementVisualState::Dimmed) {
                0.62
            } else {
                1.0
            };
            let fill_c = if is_hov || is_sel {
                mix(Color::WHITE, cfg.bar_color, 0.16)
            } else {
                cfg.bar_color
            };
            let alpha = if is_sel {
                0.96
            } else if is_hov {
                0.94
            } else {
                0.82 * dim
            };
            let r = 2.0_f32.min(bw * 0.4).min(bh * 0.5);
            let poly = rounded_corners_poly([bx, top, bw, bh], [r, r, 0.0, 0.0]);
            shape = shape.fill(poly.clone(), fill_c.alpha(alpha));
            if is_sel {
                shape = shape.stroke_with(
                    poly.clone(),
                    true,
                    2.8,
                    LineCap::Round,
                    cfg.bar_color.alpha(0.30),
                );
                shape = shape.stroke_with(
                    poly,
                    true,
                    1.4,
                    LineCap::Round,
                    cfg.bar_color,
                );
            }
        }
    }

    if let Some(hi) = cfg.hover_idx.filter(|&i| i < bins.len()) {
        let bin = &bins[hi];
        let mx = to_x((bin.start + bin.end) * 0.5);
        let (s_ch, _) = paint_axis_crosshair(
            shape,
            &CrosshairSpec {
                mode: cfg.crosshair,
                x_px: Some(mx),
                y_px: cfg.hover_y,
                bounds: [0.0, cfg.pad_t, cw, inner_h],
                x_label: None,
                y_left_label: None,
                y_right_label: None,
            },
            &cfg.theme,
        );
        shape = s_ch;
    }

    if cfg.show_mean && cfg.mean.is_finite() {
        let mx = to_x(cfg.mean);
        shape = paint_dashed_segment(
            shape,
            [mx, cfg.pad_t],
            [mx, base_y],
            1.4,
            [4.0, 3.0],
            cfg.mean_color,
        );
    }

    if kde.len() >= 2 {
        let raw_pts: Vec<[f32; 2]> = kde.iter().map(|&(x, y)| [to_x(x), to_y(y)]).collect();
        let pts = if raw_pts.len() >= 3 {
            smooth_monotone_points(&raw_pts, 4)
        } else {
            raw_pts
        };
        shape = shape.stroke(pts, 2.0, cfg.curve_color);
    }

    shape
}

/// Histogram distribution chart with Frequency/Density toggle and optional KDE curve overlay.
pub struct HistogramChart {
    key: String,
    title: Option<String>,
    samples: Vec<f64>,
    annotations: Vec<ChartAnnotation>,
    binning: HistogramBinning,
    mode: Option<HistogramMode>,
    default_mode: HistogramMode,
    crosshair: CrosshairMode,
    data_labels: DataLabelPlacement,
    legend_position: ChartLegendPosition,
    interaction: ChartInteraction,
    show_mode_toggle: bool,
    show_curve: bool,
    show_curve_toggle: bool,
    show_mean_line: bool,
    color: Option<Color>,
    curve_color: Option<Color>,
    height: f32,
    unit: String,
    decimals: usize,
    on_select: Option<ChartSelectFn>,
    parts: PartModifiers<HistogramPart>,
}

impl HistogramChart {
    pub fn new(key: impl Into<String>, samples: Vec<f64>) -> Self {
        Self {
            key: key.into(),
            title: None,
            samples,
            annotations: Vec::new(),
            binning: HistogramBinning::AutoSturges,
            mode: None,
            default_mode: HistogramMode::Frequency,
            crosshair: CrosshairMode::X,
            data_labels: DataLabelPlacement::None,
            legend_position: ChartLegendPosition::Bottom,
            interaction: ChartInteraction::default(),
            show_mode_toggle: true,
            show_curve: false,
            show_curve_toggle: true,
            show_mean_line: true,
            color: None,
            curve_color: None,
            height: 240.0,
            unit: String::new(),
            decimals: 1,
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

    pub fn crosshair(mut self, mode: CrosshairMode) -> Self {
        self.crosshair = mode;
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

    pub fn binning(mut self, binning: HistogramBinning) -> Self {
        self.binning = binning;
        self
    }

    pub fn mode(mut self, mode: HistogramMode) -> Self {
        self.mode = Some(mode);
        self
    }

    pub fn default_mode(mut self, mode: HistogramMode) -> Self {
        self.default_mode = mode;
        self
    }

    pub fn show_mode_toggle(mut self, show: bool) -> Self {
        self.show_mode_toggle = show;
        self
    }

    pub fn show_curve(mut self, show: bool) -> Self {
        self.show_curve = show;
        self
    }

    pub fn show_curve_toggle(mut self, show: bool) -> Self {
        self.show_curve_toggle = show;
        self
    }

    pub fn show_mean_line(mut self, show: bool) -> Self {
        self.show_mean_line = show;
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn curve_color(mut self, color: Color) -> Self {
        self.curve_color = Some(color);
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
        self.decimals = decimals.min(3);
        self
    }

    pub fn parts(mut self, parts: PartModifiers<HistogramPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
        let palette = chart_palette_10(theme);
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let ui = store
            .get::<HistogramUiState>(&scope, &self.key)
            .unwrap_or_default();

        let bg = chart_surface(theme);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);
        let bar_color = self.color.unwrap_or(palette[0]);
        let curve_color = self.curve_color.unwrap_or(palette[4]);
        let ctrl_mode = self.mode.is_some();
        let mode = self
            .mode
            .unwrap_or_else(|| ui.mode_override.unwrap_or(self.default_mode));
        let show_curve = ui.curve_override.unwrap_or(self.show_curve);
        let _ = self.legend_position;

        let sorted = filter_sorted(&self.samples);
        let bins = compute_bins_from_sorted(&sorted, self.binning);

        let mut root = col()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .padding(14.0)
            .gap(8.0)
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary)
            .clip_x();

        let stats_opt = if sorted.is_empty() {
            None
        } else {
            Some(sample_stats(&sorted))
        };

        let has_hdr = self.title.is_some()
            || stats_opt.is_some()
            || (self.show_mode_toggle && !ctrl_mode)
            || self.show_curve_toggle;
        if has_hdr {
            let mut hdr = row()
                .w_full()
                .min_w(0.0)
                .flex_wrap()
                .gap(8.0)
                .justify_between()
                .center_y();
            let mut title_box = col().grow(1.0).min_w(0.0).gap(2.0);
            if let Some(t) = self.title {
                title_box = title_box.child(
                    text(t)
                        .font(theme.font_strong())
                        .color(theme.color_text)
                        .truncate(),
                );
            }
            if let Some((mean, std_dev, _)) = stats_opt {
                let meta_line = format!(
                    "n={} · μ={}{} · σ={}{}",
                    sorted.len(),
                    format_chart_number(mean, self.decimals),
                    self.unit,
                    format_chart_number(std_dev, self.decimals),
                    self.unit
                );
                title_box = title_box.child(
                    text(meta_line)
                        .font(theme.font_tabular(10.5).lh(14.0))
                        .color(sec_fg)
                        .truncate(),
                );
            }
            hdr = hdr.child(title_box);

            let mut chips = row().gap(4.0).center_y().shrink_by(0.0);
            if self.show_mode_toggle && !ctrl_mode {
                for (mi, (m, lbl)) in [
                    (HistogramMode::Frequency, if is_zh { "频数" } else { "Freq" }),
                    (HistogramMode::Density, if is_zh { "密度" } else { "Density" }),
                ]
                .into_iter()
                .enumerate()
                {
                    let (st_m, sc_m, k_m) = (store.clone(), scope.clone(), self.key.clone());
                    chips = chips.child(build_chip_button(
                        format!("{}/mode-{mi}", self.key),
                        lbl,
                        mode == m,
                        theme,
                        TxHandler::from_erased(move |_, _| {
                            st_m.update(&sc_m, &k_m, HistogramUiState::default, |u| {
                                u.mode_override = Some(m);
                            });
                        }),
                    ));
                }
            }
            if self.show_curve_toggle {
                let (st_c, sc_c, k_c) = (store.clone(), scope.clone(), self.key.clone());
                let next_c = !show_curve;
                chips = chips.child(build_chip_button(
                    format!("{}/curve-toggle", self.key),
                    if is_zh { "曲线" } else { "KDE" },
                    show_curve,
                    theme,
                    TxHandler::from_erased(move |_, _| {
                        st_c.update(&sc_c, &k_c, HistogramUiState::default, |u| {
                            u.curve_override = Some(next_c);
                        });
                    }),
                ));
            }
            hdr = hdr.child(chips);
            root = root.child(self.parts.apply_part(HistogramPart::Header, hdr, theme));
        }

        if bins.is_empty() {
            let empty_el = el()
                .key(format!("{}/empty", self.key))
                .w_full()
                .min_w(0.0)
                .h(self.height)
                .center()
                .child(
                    text(if is_zh { "暂无数据" } else { "No data" })
                        .font(theme.font_sm())
                        .color(sec_fg),
                );
            root = root.child(self.parts.apply_part(HistogramPart::Plot, empty_el, theme));
            return self.parts.apply_root(root, theme);
        }

        let x_lo = bins[0].start;
        let x_hi = bins[bins.len() - 1].end;
        let x_span = (x_hi - x_lo).max(1e-9);
        let avg_w = (x_span / bins.len().max(1) as f64).max(1e-12);
        let (mean, _, bw) = stats_opt.unwrap_or((0.0, 0.0, 1.0));
        let kde_pts = if show_curve {
            let scale = match mode {
                HistogramMode::Frequency => sorted.len() as f64 * avg_w,
                HistogramMode::Density => 1.0,
            };
            compute_kde_points(&sorted, bw, x_lo, x_hi, scale)
        } else {
            Vec::new()
        };

        let mut peak = 0.0_f64;
        for b in &bins {
            let v = match mode {
                HistogramMode::Frequency => b.count as f64,
                HistogramMode::Density => b.density,
            };
            peak = peak.max(v);
        }
        for &(_, kv) in &kde_pts {
            peak = peak.max(kv);
        }
        let (_, y_hi, y_step) = compute_nice_bounds(0.0, peak.max(1e-6), true, 4);
        let hover_idx = ui.hover_idx.filter(|&i| i < bins.len());
        let plot_w = if ui.measured_w > 80.0 { ui.measured_w } else { 520.0 };
        let plot_h = self.height;
        let pad_t = 14.0_f32;
        let pad_b = 8.0_f32;
        let inner_h = (plot_h - pad_t - pad_b).max(18.0);

        let ann_layout_ov = AnnotationLayout::cartesian(0.0, pad_t, plot_w, inner_h, x_lo, x_hi, 0.0, y_hi);
        let (_, ann_badges) = paint_annotations(Shape::new(), &self.annotations, ann_layout_ov, theme);

        let x_badge_lbl = hover_idx.and_then(|hi| {
            let b = bins.get(hi)?;
            Some(format!(
                "[{}, {})",
                format_chart_number(b.start, self.decimals),
                format_chart_number(b.end, self.decimals)
            ))
        });
        let y_badge_lbl = ui.hover_y.map(|hy| {
            let frac = (1.0 - (hy - pad_t) / inner_h).clamp(0.0, 1.0) as f64;
            format_chart_number(frac * y_hi, if mode == HistogramMode::Density { 3 } else { 0 })
        });
        let (_, ch_badges) = if let Some(hi) = hover_idx {
            let b = &bins[hi];
            let mx = (((b.start + b.end) * 0.5 - x_lo) / x_span).clamp(0.0, 1.0) as f32 * plot_w;
            paint_axis_crosshair(
                Shape::new(),
                &CrosshairSpec {
                    mode: self.crosshair,
                    x_px: Some(mx),
                    y_px: ui.hover_y,
                    bounds: [0.0, pad_t, plot_w, inner_h],
                    x_label: x_badge_lbl.as_deref(),
                    y_left_label: y_badge_lbl.as_deref(),
                    y_right_label: None,
                },
                theme,
            )
        } else {
            (Shape::new(), Vec::new())
        };

        let data_label_els = if self.data_labels != DataLabelPlacement::None {
            let cands: Vec<LabelCandidate> = bins
                .iter()
                .filter(|b| b.count > 0)
                .map(|b| {
                    let v = match mode {
                        HistogramMode::Frequency => b.count as f64,
                        HistogramMode::Density => b.density,
                    };
                    let txt = match mode {
                        HistogramMode::Frequency => b.count.to_string(),
                        HistogramMode::Density => format!("{v:.3}"),
                    };
                    let (lw, lh) = estimate_label_size(&txt, 9.0);
                    let cx_p = (((b.start + b.end) * 0.5 - x_lo) / x_span).clamp(0.0, 1.0) as f32 * plot_w;
                    let py = pad_t + inner_h * (1.0 - (v / y_hi).clamp(0.0, 1.0) as f32) - lh - 2.0;
                    LabelCandidate {
                        x: cx_p - lw * 0.5,
                        y: py.max(2.0),
                        w: lw + 4.0,
                        h: lh,
                        text: txt,
                        color: bar_color,
                        priority: b.count as i32,
                        filled: false,
                    }
                })
                .collect();
            let placed = place_non_overlapping_labels(cands, [2.0, 2.0, plot_w - 4.0, plot_h - 4.0], 10.0);
            render_placed_labels(&self.key, placed, bg, theme)
        } else {
            Vec::new()
        };

        let cfg = HistogramCanvasCfg {
            x_lo,
            x_hi,
            y_max: y_hi,
            y_step,
            pad_t,
            pad_b,
            mode,
            crosshair: self.crosshair,
            hover_idx,
            hover_y: ui.hover_y,
            selected_keys: ui.selected_keys.clone(),
            highlight_enabled: self.interaction.element_highlight,
            annotations: self.annotations.clone(),
            theme: theme.clone(),
            show_mean: self.show_mean_line,
            mean,
            bar_color,
            curve_color,
            grid_color: theme.color_split,
            axis_color: theme.color_border,
            mean_color: theme.warning.base,
            hover_band: chart_hover_band(theme),
        };
        let draw_bins = bins.clone();
        let draw_kde = kde_pts;
        let canvas_el = canvas_with(move |sz: [f32; 2], _sc: f32| {
            paint_histogram_canvas(sz[0].max(1.0), sz[1].max(1.0), &draw_bins, &draw_kde, &cfg)
        })
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert();

        let n_bins = bins.len();
        let (st_lay, sc_lay, k_lay) = (store.clone(), scope.clone(), self.key.clone());
        let (st_mv, sc_mv, k_mv) = (store.clone(), scope.clone(), self.key.clone());
        let (st_ex, sc_ex, k_ex) = (store.clone(), scope.clone(), self.key.clone());
        let (st_dn, sc_dn, k_dn) = (store, scope, self.key.clone());
        let enable_select = self.interaction.element_select;
        let multi = self.interaction.multi_select;
        let on_sel = self.on_select.clone();
        let pick_bins = bins.clone();

        let mut plot = el()
            .key(format!("{}/plot", self.key))
            .grow(1.0)
            .min_w(120.0)
            .h(plot_h)
            .clip_x()
            .clip_y()
            .on_layout_any(move |rect, _| {
                let prev = st_lay
                    .get::<HistogramUiState>(&sc_lay, &k_lay)
                    .unwrap_or_default()
                    .measured_w;
                if rect[2] > 80.0 && (rect[2] - prev).abs() > 1.5 {
                    st_lay.update(&sc_lay, &k_lay, HistogramUiState::default, |u| {
                        u.measured_w = rect[2];
                    });
                }
            })
            .on_pointer_move_local_handler(PointerHandler::from_erased(
                move |_, ev: PointerEvent, _| {
                    if n_bins == 0 {
                        return;
                    }
                    let idx = ((ev.x / ev.w.max(1.0)) * n_bins as f32)
                        .floor()
                        .clamp(0.0, (n_bins - 1) as f32) as usize;
                    let want_y = matches!(self.crosshair, CrosshairMode::Y | CrosshairMode::XY);
                    let cur = st_mv
                        .get::<HistogramUiState>(&sc_mv, &k_mv)
                        .unwrap_or_default();
                    if cur.hover_idx != Some(idx) || (want_y && cur.hover_y.is_none_or(|py| (py - ev.y).abs() > 2.5)) {
                        st_mv.update(&sc_mv, &k_mv, HistogramUiState::default, |u| {
                            u.hover_idx = Some(idx);
                            u.hover_y = if want_y { Some(ev.y) } else { None };
                        });
                    }
                },
            ))
            .on_drag_handler(DragHandler::from_erased(
                move |sa, d: &mut Drag, tx: &mut Tx| {
                    if !enable_select || d.phase != Phase::Down || pick_bins.is_empty() {
                        return;
                    }
                    let idx = ((d.x / d.w.max(1.0)) * pick_bins.len() as f32)
                        .floor()
                        .clamp(0.0, (pick_bins.len() - 1) as f32) as usize;
                    let b = &pick_bins[idx];
                    let additive = d.press_mods.shift || d.press_mods.ctrl || d.press_mods.cmd;
                    st_dn.update(&sc_dn, &k_dn, HistogramUiState::default, |u| {
                        toggle_selection_key(&mut u.selected_keys, format!("bin:{idx}"), multi, additive);
                    });
                    if let Some(ref cb) = on_sel {
                        let lbl = format!("[{:.1}, {:.1})", b.start, b.end);
                        let val = match mode {
                            HistogramMode::Frequency => b.count as f64,
                            HistogramMode::Density => b.density,
                        };
                        cb(sa, ChartSelectEvent::new("histogram", lbl, idx, val), tx);
                    }
                },
            ))
            .on_hover_change_any(move |inside, _| {
                if !inside {
                    let cur = st_ex
                        .get::<HistogramUiState>(&sc_ex, &k_ex)
                        .unwrap_or_default();
                    if cur.hover_idx.is_some() || cur.hover_y.is_some() {
                        st_ex.update(&sc_ex, &k_ex, HistogramUiState::default, |u| {
                            u.hover_idx = None;
                            u.hover_y = None;
                        });
                    }
                }
            })
            .child(canvas_el);

        for b in render_annotation_badges(&self.key, ann_badges, plot_w, plot_h, theme) {
            plot = plot.child(b);
        }
        for dl in data_label_els {
            plot = plot.child(dl);
        }
        for ch in ch_badges {
            plot = plot.child(ch);
        }

        if let Some(hi) = hover_idx
            && let Some(bin) = bins.get(hi)
        {
            let range_title = format!(
                "[{}{}, {}{})",
                format_chart_number(bin.start, self.decimals),
                self.unit,
                format_chart_number(bin.end, self.decimals),
                self.unit
            );
            let dens_dec = if bin.density < 0.01 { 4 } else { 3 };
            let tip = build_tooltip_card(
                format!("{}/tooltip", self.key),
                range_title,
                vec![
                    ChartTooltipRow::new(if is_zh { "频数" } else { "Count" }, bin.count.to_string(), Some(bar_color)),
                    ChartTooltipRow::new(if is_zh { "占比" } else { "Share" }, format!("{:.1}%", bin.share * 100.0), None),
                    ChartTooltipRow::new(if is_zh { "密度" } else { "Density" }, format!("{:.dens_dec$}", bin.density), None),
                ],
                theme,
            );
            let mid_frac = (((bin.start + bin.end) * 0.5 - x_lo) / x_span).clamp(0.0, 1.0) as f32;
            let tx_px = place_tooltip_x(mid_frac * plot_w, plot_w, 176.0);
            let tip = self.parts.apply_part(HistogramPart::Tooltip, tip, theme);
            plot = plot.child(tip.pin(Some(tx_px), Some(8.0), None, None));
        }

        let plot = self.parts.apply_part(HistogramPart::Plot, plot, theme);

        let y_dec = match mode {
            HistogramMode::Frequency => if y_step < 1.0 { 1 } else { 0 },
            HistogramMode::Density => if y_step < 0.01 { 4 } else if y_step < 0.1 { 3 } else { 2 },
        };
        let mut y_col = col()
            .w(48.0)
            .h(plot_h)
            .pt(pad_t - 4.0)
            .pb(pad_b - 2.0)
            .pr(6.0)
            .shrink_by(0.0)
            .justify_between()
            .items_end();
        let mut ticks = Vec::new();
        let mut gv = 0.0_f64;
        let mut guard = 0usize;
        while gv <= y_hi + y_step * 0.01 && guard < 12 {
            ticks.push(gv);
            gv += y_step;
            guard += 1;
        }
        for tv in ticks.into_iter().rev() {
            y_col = y_col.child(
                text(format!("{tv:.y_dec$}"))
                    .font(theme.font_tabular(10.0).lh(13.0))
                    .color(sec_fg)
                    .truncate(),
            );
        }

        let n_x_ticks = 5usize.min(bins.len().max(1));
        let mut x_axis = row().w_full().min_w(0.0).pl(48.0).justify_between().center_y();
        for ti in 0..=n_x_ticks {
            let frac = ti as f64 / n_x_ticks as f64;
            let xv = x_lo + (x_hi - x_lo) * frac;
            x_axis = x_axis.child(
                text(format!("{}{}", format_chart_number(xv, self.decimals), self.unit))
                    .font(theme.font_tabular(10.0).lh(13.0))
                    .color(sec_fg)
                    .truncate(),
            );
        }

        root = root
            .child(row().w_full().min_w(0.0).child(y_col).child(plot))
            .child(x_axis);
        self.parts.apply_root(root, theme)
    }
}

#[cfg(test)]
mod tests {
    use antd_tokens::theme::AntTheme;

    use super::*;

    #[test]
    fn binning_invariants_across_strategies() {
        let data = vec![1.0, 2.0, 2.5, 3.0, 4.0, 5.0, 5.2, 6.0, 7.0, 8.0, 9.0, 12.0, f64::NAN];
        for strat in [
            HistogramBinning::AutoSturges,
            HistogramBinning::AutoFreedmanDiaconis,
            HistogramBinning::Count(5),
            HistogramBinning::Width(2.5),
            HistogramBinning::Width(-1.0),
        ] {
            let bins = compute_histogram_bins(&data, strat);
            assert!(!bins.is_empty());
            assert_eq!(bins.iter().map(|b| b.count).sum::<usize>(), 12);
            let integral: f64 = bins.iter().map(|b| b.density * (b.end - b.start)).sum();
            assert!((integral - 1.0).abs() < 1e-6);
        }
    }

    #[test]
    fn builds_histogram_with_annotations_crosshair_labels_and_select() {
        let samples = vec![10.0, 12.0, 14.0, 15.0, 15.0, 18.0, 20.0, 24.0, 26.0, 32.0];
        for theme in [AntTheme::light(), AntTheme::dark()] {
            let cx = UiCtx::standalone(&theme);
            let _ = HistogramChart::new("h-kit", samples.clone())
                .annotation(ChartAnnotation::line_x_labeled(20.0, "P50"))
                .crosshair(CrosshairMode::XY)
                .data_labels(DataLabelPlacement::Top)
                .element_select(true)
                .show_curve(true)
                .build(&cx);
        }
    }

    #[test]
    fn histogram_defaults_to_decluttered_no_labels() {
        let hist = HistogramChart::new("h-def", vec![1.0, 2.0, 3.0]);
        assert_eq!(hist.data_labels, DataLabelPlacement::None);
    }
}
