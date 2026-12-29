//! Faceted small-multiples ([`FacetRectChart`]), `N × N` Scatter Plot Matrix
//! ([`ScatterMatrixChart`]), interactive 2D drag-brush region filter ([`ChartBrushRegion`]), and
//! pure-Rust inert chart annotation helpers ([`ChartWatermark`], [`LineBadgeAnnotation`],
//! [`IntervalTargetAnnotation`]).
//!
//! Strict `#![forbid(unsafe_code)]`, zero `thread_local!`, strict `0-FPS` idle, WCAG AA contrast
//! across Light/Dark [`AntTheme`], `.clip_rounded(...)` 2D clipping, and always-mounted unclipped
//! gliding `.g2-tooltip` cards via `render_gliding_tooltip_placed`.

use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::locale::is_zh_cn_tag;
use antd_tokens::theme::AntTheme;
use antd_tokens::types::hex;
use rune::{
    BoolHandler, Color, Cursor, Drag, DragHandler, El, LineCap, Phase, PointerEvent,
    PointerHandler, Shadow, Shape, StateAccess, TextStyle, Tx, TxHandler, canvas_with, col, el,
    row, text,
};

use super::common::{
    ChartLegendEntry, ChartTooltipRow, LegendMarkerKind, paint_dashed_segment, paint_disc,
    paint_ring_stroke,
};
use super::plot_kit::{
    ChartAnimate, ChartLegendPosition, LegendFilterState, build_positioned_legend,
    chart_enter_progress, estimate_label_size, render_gliding_tooltip_placed,
    wrap_chart_with_legend,
};
use super::theme::{
    best_contrast_ink, chart_palette_10, chart_recessed, chart_surface, chart_tooltip_surface,
    compute_nice_bounds, ensure_chart_aa_contrast, format_chart_number,
};

#[inline]
fn scale_alpha(c: Color, mul: f32) -> Color {
    Color {
        a: (c.a * mul).clamp(0.0, 1.0),
        ..c
    }
}

// ===========================================================================
// 1. FacetRectChart (Synchronized Small-Multiples Grid)
// ===========================================================================

/// Single `(x, y)` datum inside a [`FacetPanel`].
#[derive(Clone, Debug)]
pub struct FacetPoint {
    pub x: f64,
    pub y: f64,
    pub label: Option<String>,
    pub color: Option<Color>,
}

impl FacetPoint {
    pub fn new(x: f64, y: f64) -> Self {
        Self {
            x,
            y,
            label: None,
            color: None,
        }
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

/// One subplot panel rendered inside [`FacetRectChart`].
#[derive(Clone, Debug)]
pub struct FacetPanel {
    pub id: String,
    pub title: String,
    pub points: Vec<FacetPoint>,
    pub color: Option<Color>,
}

impl FacetPanel {
    pub fn new(id: impl Into<String>, title: impl Into<String>, points: Vec<FacetPoint>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            points,
            color: None,
        }
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

/// Semantic sub-parts exposed by [`FacetRectChart`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FacetPart {
    Root,
    Header,
    Grid,
    Panel,
    Tooltip,
}

#[derive(Clone, Debug)]
struct FacetUiState {
    hover_panel: Option<usize>,
    hover_x_frac: Option<f32>,
    hover_pt_idx: Option<usize>,
    measured_w: f32,
}

impl Default for FacetUiState {
    fn default() -> Self {
        Self {
            hover_panel: None,
            hover_x_frac: None,
            hover_pt_idx: None,
            measured_w: 600.0,
        }
    }
}

/// Synchronized small-multiples grid chart (`@ant-design/plots` `FacetRect`).
/// Hovering any panel synchronizes a vertical crosshair and nearest-point highlight across ALL
/// panels while displaying one unclipped gliding `.g2-tooltip`.
pub struct FacetRectChart {
    key: String,
    title: Option<String>,
    panels: Vec<FacetPanel>,
    cols: usize,
    shared_scales: bool,
    panel_height: f32,
    decimals: usize,
    x_label: Option<String>,
    y_label: Option<String>,
    animate: ChartAnimate,
    replay_token: u64,
    parts: PartModifiers<FacetPart>,
}

impl FacetRectChart {
    pub fn new(key: impl Into<String>, panels: Vec<FacetPanel>) -> Self {
        Self {
            key: key.into(),
            title: None,
            panels,
            cols: 2,
            shared_scales: true,
            panel_height: 150.0,
            decimals: 1,
            x_label: None,
            y_label: None,
            animate: ChartAnimate::fade_in(),
            replay_token: 0,
            parts: PartModifiers::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn cols(mut self, cols: usize) -> Self {
        self.cols = cols.clamp(1, 6);
        self
    }

    pub fn shared_scales(mut self, shared: bool) -> Self {
        self.shared_scales = shared;
        self
    }

    pub fn panel_height(mut self, height: f32) -> Self {
        self.panel_height = height.max(100.0);
        self
    }

    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals.min(3);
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

    pub fn animate(mut self, animate: ChartAnimate) -> Self {
        self.animate = animate;
        self
    }

    pub fn replay_token(mut self, token: u64) -> Self {
        self.replay_token = token;
        self
    }

    pub fn parts(mut self, parts: PartModifiers<FacetPart>) -> Self {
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
            .get::<FacetUiState>(&scope, &self.key)
            .unwrap_or_default();
        let enter = chart_enter_progress(cx, &self.key, self.animate, self.replay_token);

        let bg = chart_surface(theme);
        let rec = chart_recessed(theme);
        let text_fg = ensure_chart_aa_contrast(theme.color_text, bg, theme.dark);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);

        let mut header = row()
            .w_full()
            .min_w(0.0)
            .justify_between()
            .center_y()
            .flex_wrap()
            .gap(8.0);
        if let Some(ref t) = self.title {
            header = header.child(
                text(t.clone())
                    .font(theme.font_strong())
                    .color(text_fg)
                    .truncate(),
            );
        }
        let scale_note = if self.shared_scales {
            if is_zh { "共享坐标轴" } else { "Shared scales" }
        } else if is_zh {
            "独立坐标轴"
        } else {
            "Free scales"
        };
        header = header.child(
            text(scale_note)
                .font(TextStyle::new(10.5, 400.0).lh(13.0))
                .color(sec_fg),
        );
        let header = self.parts.apply_part(FacetPart::Header, header, theme);

        if self.panels.is_empty() {
            let empty = el()
                .key(format!("{}/empty", self.key))
                .w_full()
                .h(self.panel_height)
                .center()
                .child(
                    text(if is_zh { "暂无分面数据" } else { "No facet data" })
                        .font(TextStyle::new(12.0, 500.0).lh(16.0))
                        .color(sec_fg),
                );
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
                .child(self.parts.apply_part(FacetPart::Grid, empty, theme));
            return self.parts.apply_root(root, theme);
        }

        let bounds_for_points = |pts: &[FacetPoint]| -> (f64, f64, f64, f64) {
            let (mut x0, mut x1) = (f64::INFINITY, f64::NEG_INFINITY);
            let (mut y0, mut y1) = (f64::INFINITY, f64::NEG_INFINITY);
            for p in pts {
                if p.x.is_finite() && p.y.is_finite() {
                    x0 = x0.min(p.x);
                    x1 = x1.max(p.x);
                    y0 = y0.min(p.y);
                    y1 = y1.max(p.y);
                }
            }
            if !x0.is_finite() {
                return (0.0, 10.0, 0.0, 10.0);
            }
            let (xl, xh, _) = compute_nice_bounds(x0, x1, false, 4);
            let (yl, yh, _) = compute_nice_bounds(y0, y1, false, 4);
            (xl, xh, yl, yh)
        };

        let all_pts: Vec<FacetPoint> = self
            .panels
            .iter()
            .flat_map(|p| p.points.iter().cloned())
            .collect();
        let global_bounds = bounds_for_points(&all_pts);
        let panel_bounds: Vec<(f64, f64, f64, f64)> = self
            .panels
            .iter()
            .map(|p| {
                if self.shared_scales {
                    global_bounds
                } else {
                    bounds_for_points(&p.points)
                }
            })
            .collect();

        let cols = self.cols.min(self.panels.len()).max(1);
        let n_rows = self.panels.len().div_ceil(cols);
        let gap = 10.0_f32;
        let hdr_h = 22.0_f32;
        let canvas_h = (self.panel_height - hdr_h).max(76.0);
        let grid_w = ui.measured_w.max(240.0);
        let grid_h = n_rows as f32 * self.panel_height + n_rows.saturating_sub(1) as f32 * gap;
        let cell_w = ((grid_w - gap * (cols.saturating_sub(1) as f32)) / cols as f32).max(80.0);

        let sync_x = ui.hover_x_frac;
        let sync_pt = ui.hover_pt_idx;
        let mut grid_col = col().w_full().min_w(0.0).gap(gap);
        for r in 0..n_rows {
            let mut row_el = row().w_full().min_w(0.0).gap(gap);
            for c in 0..cols {
                let pi = r * cols + c;
                if pi >= self.panels.len() {
                    row_el = row_el.child(el().grow(1.0).min_w(0.0).h(self.panel_height));
                    continue;
                }
                let panel = &self.panels[pi];
                let (xl, xh, yl, yh) = panel_bounds[pi];
                let xs = (xh - xl).max(1e-6);
                let ys = (yh - yl).max(1e-6);
                let base_c = panel.color.unwrap_or(palette[pi % palette.len()]);
                let draw_pts: Vec<(f64, f64, Color)> = panel
                    .points
                    .iter()
                    .filter(|pt| pt.x.is_finite() && pt.y.is_finite())
                    .map(|pt| (pt.x, pt.y, pt.color.unwrap_or(base_c)))
                    .collect();
                let split_c = theme.color_split;
                let ch_c = theme.color_text_tertiary.alpha(0.65);
                let is_active_panel = ui.hover_panel == Some(pi);
                let highlight_c = theme.primary.base;

                let panel_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
                    let cw = sz[0].max(16.0);
                    let ch = sz[1].max(16.0);
                    let pad = 10.0_f32;
                    let iw = (cw - pad * 2.0).max(8.0);
                    let ih = (ch - pad * 2.0).max(8.0);
                    let mut sh = Shape::with_capacity(draw_pts.len() * 3 + 8);
                    for g in 0..=2 {
                        let gy = pad + ih * (g as f32 * 0.5);
                        sh = sh.segment([pad, gy], [cw - pad, gy], 1.0, LineCap::Butt, split_c);
                    }
                    if let Some(xf) = sync_x {
                        let cx_px = pad + iw * xf.clamp(0.0, 1.0);
                        sh = paint_dashed_segment(sh, [cx_px, pad], [cx_px, ch - pad], 1.0, [4.0, 3.0], ch_c);
                    }
                    for (idx, &(xv, yv, col_v)) in draw_pts.iter().enumerate() {
                        let px = pad + iw * ((xv - xl) / xs).clamp(0.0, 1.0) as f32;
                        let py = pad + ih * (1.0 - ((yv - yl) / ys).clamp(0.0, 1.0) as f32);
                        let is_sync = sync_pt == Some(idx);
                        if is_sync {
                            sh = paint_disc(sh, px, py, 7.0, scale_alpha(col_v, 0.25));
                        }
                        sh = paint_disc(sh, px, py, if is_sync { 4.8 } else { 3.5 }, scale_alpha(col_v, if sync_pt.is_some() && !is_sync { 0.45 } else { 0.85 }));
                        if is_sync {
                            sh = paint_ring_stroke(sh, px, py, 4.8, 1.5, highlight_c);
                        }
                    }
                    sh
                })
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .inert();

                let (st_mv, sc_mv, k_mv) = (store.clone(), scope.clone(), self.key.clone());
                let (st_ex, sc_ex, k_ex) = (store.clone(), scope.clone(), self.key.clone());
                let mv_pts: Vec<(f64, f64)> = panel
                    .points
                    .iter()
                    .map(|pt| (pt.x, pt.y))
                    .collect();
                let plot_area = el()
                    .key(format!("{}/panel-plot-{pi}", self.key))
                    .w_full()
                    .h(canvas_h)
                    .clip_rounded(0.0)
                    .on_pointer_move_local_handler(PointerHandler::from_erased(
                        move |_, ev: PointerEvent, _| {
                            let pad = 10.0_f32;
                            let iw = (ev.w - pad * 2.0).max(8.0);
                            let xf = ((ev.x - pad) / iw).clamp(0.0, 1.0);
                            let mut best: Option<(usize, f32)> = None;
                            for (idx, &(xv, yv)) in mv_pts.iter().enumerate() {
                                if !xv.is_finite() || !yv.is_finite() {
                                    continue;
                                }
                                let px = pad + iw * ((xv - xl) / xs).clamp(0.0, 1.0) as f32;
                                let d = (ev.x - px).abs();
                                if best.is_none_or(|b| d < b.1) {
                                    best = Some((idx, d));
                                }
                            }
                            let next_idx = best.map(|b| b.0);
                            let cur = st_mv
                                .get::<FacetUiState>(&sc_mv, &k_mv)
                                .unwrap_or_default();
                            let xf_moved = cur
                                .hover_x_frac
                                .is_none_or(|prev| (prev - xf).abs() > 0.01);
                            if cur.hover_panel != Some(pi) || cur.hover_pt_idx != next_idx || xf_moved {
                                st_mv.update(&sc_mv, &k_mv, FacetUiState::default, |u| {
                                    u.hover_panel = Some(pi);
                                    u.hover_x_frac = Some(xf);
                                    u.hover_pt_idx = next_idx;
                                });
                            }
                        },
                    ))
                    .on_hover_change_handler(BoolHandler::from_erased(move |_, inside, _| {
                        if !inside {
                            let cur = st_ex
                                .get::<FacetUiState>(&sc_ex, &k_ex)
                                .unwrap_or_default();
                            if cur.hover_panel == Some(pi) {
                                st_ex.update(&sc_ex, &k_ex, FacetUiState::default, |u| {
                                    u.hover_panel = None;
                                    u.hover_x_frac = None;
                                    u.hover_pt_idx = None;
                                });
                            }
                        }
                    }))
                    .child(enter.wrap_plot(&format!("{}-p{pi}", self.key), panel_canvas));

                let p_hdr = row()
                    .w_full()
                    .h(hdr_h)
                    .px(8.0)
                    .justify_between()
                    .center_y()
                    .fill(rec)
                    .child(
                        row()
                            .gap(6.0)
                            .center_y()
                            .min_w(0.0)
                            .child(el().size(7.0, 7.0).radius(3.5).shrink_by(0.0).fill(base_c))
                            .child(
                                text(panel.title.clone())
                                    .font(TextStyle::new(11.0, 600.0).lh(14.0))
                                    .color(ensure_chart_aa_contrast(theme.color_text, rec, theme.dark))
                                    .truncate(),
                            ),
                    )
                    .child(
                        text(format!("[{}..{}]", format_chart_number(yl, 0), format_chart_number(yh, 0)))
                            .font(theme.font_tabular(9.5).lh(12.0))
                            .color(ensure_chart_aa_contrast(theme.color_text_secondary, rec, theme.dark)),
                    );

                let card = col()
                    .key(format!("{}/panel-{pi}", self.key))
                    .grow(1.0)
                    .min_w(0.0)
                    .h(self.panel_height)
                    .radius(theme.border_radius_sm)
                    .fill(bg)
                    .border(
                        1.0,
                        if is_active_panel {
                            theme.primary.border
                        } else {
                            theme.color_border_secondary
                        },
                    )
                    .clip_rounded(theme.border_radius_sm)
                    .child(p_hdr)
                    .child(plot_area);
                row_el = row_el.child(self.parts.apply_part(FacetPart::Panel, card, theme));
            }
            grid_col = grid_col.child(row_el);
        }

        let tip_content = ui.hover_pt_idx.and_then(|pt_idx| {
            let hp = ui.hover_panel.unwrap_or(0);
            let src_panel = self.panels.get(hp)?;
            let src_pt = src_panel.points.get(pt_idx)?;
            let title = src_pt
                .label
                .clone()
                .unwrap_or_else(|| format!("{} = {}", self.x_label.as_deref().unwrap_or("X"), format_chart_number(src_pt.x, self.decimals)));
            let mut rows = Vec::new();
            for (pi, p) in self.panels.iter().enumerate() {
                if let Some(pt) = p.points.get(pt_idx) {
                    let c = pt.color.or(p.color).unwrap_or(palette[pi % palette.len()]);
                    rows.push(ChartTooltipRow::new(
                        p.title.clone(),
                        format!(
                            "{}{}",
                            format_chart_number(pt.y, self.decimals),
                            self.y_label
                                .as_deref()
                                .map(|s| format!(" {s}"))
                                .unwrap_or_default()
                        ),
                        Some(c),
                    ));
                }
            }
            let r = hp / cols;
            let c = hp % cols;
            let xf = ui.hover_x_frac.unwrap_or(0.5);
            let ax = c as f32 * (cell_w + gap) + 10.0 + (cell_w - 20.0).max(1.0) * xf;
            let ay = r as f32 * (self.panel_height + gap) + hdr_h + canvas_h * 0.45;
            Some((title, rows, [ax, ay]))
        });

        let (st_lay, sc_lay, k_lay) = (store, scope, self.key.clone());
        let tip = self.parts.apply_part(
            FacetPart::Tooltip,
            render_gliding_tooltip_placed(cx, &self.key, tip_content, [grid_w, grid_h]),
            theme,
        );
        let grid_el = self.parts.apply_part(FacetPart::Grid, grid_col, theme);
        let grid_wrap = el()
            .key(format!("{}/grid-wrap", self.key))
            .w_full()
            .min_w(0.0)
            .on_layout_any(move |rect, _| {
                let prev = st_lay
                    .get::<FacetUiState>(&sc_lay, &k_lay)
                    .unwrap_or_default()
                    .measured_w;
                if rect[2] > 180.0 && (rect[2] - prev).abs() > 1.5 {
                    st_lay.update(&sc_lay, &k_lay, FacetUiState::default, |u| {
                        u.measured_w = rect[2];
                    });
                }
            })
            .child(grid_el)
            .child(tip);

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
            .child(grid_wrap);
        self.parts.apply_root(root, theme)
    }
}

// ===========================================================================
// 2. ScatterMatrixChart (Official N × N SPLOM with Diagonal Histogram / KDE)
// ===========================================================================

/// One numeric column in [`ScatterMatrixChart`].
#[derive(Clone, Debug)]
pub struct SplomDimension {
    pub key: String,
    pub label: String,
    pub values: Vec<f64>,
}

impl SplomDimension {
    pub fn new(key: impl Into<String>, label: impl Into<String>, values: Vec<f64>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            values,
        }
    }
}

/// Semantic sub-parts exposed by [`ScatterMatrixChart`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScatterMatrixPart {
    Root,
    Header,
    Matrix,
    Cell,
    Legend,
    Tooltip,
}

#[derive(Clone, Debug, Default)]
struct SplomUiState {
    legend: LegendFilterState,
    hover_row: Option<usize>,
    hover_cell: Option<(usize, usize)>,
    hover_pos: [f32; 2],
    measured_w: f32,
}

/// Computes `(histogram_counts, kde_curve_normalized)` for diagonal SPLOM panels.
pub fn compute_splom_density(values: &[f64], lo: f64, hi: f64, bins: usize) -> (Vec<f32>, Vec<f32>) {
    let b = bins.clamp(3, 24);
    let span = (hi - lo).max(1e-9);
    let valid: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    if valid.is_empty() {
        return (vec![0.0; b], vec![0.0; 24]);
    }
    let mut counts = vec![0.0_f32; b];
    for &v in &valid {
        let idx = (((v - lo) / span) * b as f64)
            .floor()
            .clamp(0.0, (b - 1) as f64) as usize;
        counts[idx] += 1.0;
    }
    let max_c = counts.iter().copied().fold(0.0_f32, f32::max).max(1.0);
    for c in &mut counts {
        *c /= max_c;
    }

    // Silverman rule-of-thumb Gaussian KDE curve sampled at 24 points.
    let n = valid.len() as f64;
    let mean = valid.iter().sum::<f64>() / n;
    let var = valid.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n.max(1.0);
    let sd = var.sqrt().max(span * 0.06);
    let bw = (1.06 * sd * n.powf(-0.2)).max(span * 0.06);
    let samples = 24usize;
    let mut kde = vec![0.0_f32; samples];
    let inv_bw = 1.0 / bw;
    for (k, slot) in kde.iter_mut().enumerate() {
        let x = lo + span * (k as f64 / (samples - 1) as f64);
        let mut s = 0.0_f64;
        for &v in &valid {
            let z = (x - v) * inv_bw;
            s += (-0.5 * z * z).exp();
        }
        *slot = s as f32;
    }
    let max_k = kde.iter().copied().fold(0.0_f32, f32::max).max(1e-6);
    for k in &mut kde {
        *k /= max_k;
    }
    (counts, kde)
}

/// Official `N × N` **Scatter Plot Matrix (SPLOM)** with diagonal histograms + optional KDE curves,
/// off-diagonal class-colored scatter cells, cross-cell hover highlight, interactive class legend,
/// and unclipped gliding `.g2-tooltip`.
pub struct ScatterMatrixChart {
    key: String,
    title: Option<String>,
    dimensions: Vec<SplomDimension>,
    classes: Vec<String>,
    row_labels: Vec<String>,
    bins: usize,
    show_kde: bool,
    height: f32,
    decimals: usize,
    show_legend: bool,
    animate: ChartAnimate,
    replay_token: u64,
    parts: PartModifiers<ScatterMatrixPart>,
}

impl ScatterMatrixChart {
    pub fn new(key: impl Into<String>, dimensions: Vec<SplomDimension>) -> Self {
        Self {
            key: key.into(),
            title: None,
            dimensions,
            classes: Vec::new(),
            row_labels: Vec::new(),
            bins: 8,
            show_kde: true,
            height: 360.0,
            decimals: 2,
            show_legend: true,
            animate: ChartAnimate::fade_in(),
            replay_token: 0,
            parts: PartModifiers::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn classes(mut self, classes: Vec<String>) -> Self {
        self.classes = classes;
        self
    }

    pub fn row_labels(mut self, labels: Vec<String>) -> Self {
        self.row_labels = labels;
        self
    }

    pub fn bins(mut self, bins: usize) -> Self {
        self.bins = bins.clamp(3, 24);
        self
    }

    pub fn show_kde(mut self, show: bool) -> Self {
        self.show_kde = show;
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(200.0);
        self
    }

    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals.min(3);
        self
    }

    pub fn show_legend(mut self, show: bool) -> Self {
        self.show_legend = show;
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

    pub fn parts(mut self, parts: PartModifiers<ScatterMatrixPart>) -> Self {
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
            .get::<SplomUiState>(&scope, &self.key)
            .unwrap_or_default();
        let enter = chart_enter_progress(cx, &self.key, self.animate, self.replay_token);

        let bg = chart_surface(theme);
        let rec = chart_recessed(theme);
        let text_fg = ensure_chart_aa_contrast(theme.color_text, bg, theme.dark);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);

        let mut header = row()
            .w_full()
            .min_w(0.0)
            .justify_between()
            .center_y()
            .flex_wrap()
            .gap(8.0);
        if let Some(ref t) = self.title {
            header = header.child(
                text(t.clone())
                    .font(theme.font_strong())
                    .color(text_fg)
                    .truncate(),
            );
        }
        let dim_count = self.dimensions.len().min(6);
        header = header.child(
            text(if is_zh {
                format!("{dim_count} × {dim_count} 散点矩阵")
            } else {
                format!("{dim_count} × {dim_count} SPLOM")
            })
            .font(theme.font_tabular(10.5).lh(13.0))
            .color(sec_fg),
        );
        let header = self.parts.apply_part(ScatterMatrixPart::Header, header, theme);

        if dim_count == 0 {
            let empty = el()
                .key(format!("{}/empty", self.key))
                .w_full()
                .h(self.height)
                .center()
                .child(
                    text(if is_zh { "暂无维度数据" } else { "No dimensions" })
                        .font(TextStyle::new(12.0, 500.0).lh(16.0))
                        .color(sec_fg),
                );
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
                .child(self.parts.apply_part(ScatterMatrixPart::Matrix, empty, theme));
            return self.parts.apply_root(root, theme);
        }

        let dims = &self.dimensions[..dim_count];
        let n_rows = dims.iter().map(|d| d.values.len()).min().unwrap_or(0);

        let mut unique_classes: Vec<String> = Vec::new();
        for cls in self.classes.iter().take(n_rows) {
            if !unique_classes.contains(cls) {
                unique_classes.push(cls.clone());
            }
        }
        let row_class = |ri: usize| -> &str {
            self.classes
                .get(ri)
                .map(String::as_str)
                .unwrap_or("all")
        };
        let class_color = |cls: &str| -> Color {
            let idx = unique_classes.iter().position(|c| c == cls).unwrap_or(0);
            palette[idx % palette.len()]
        };

        let dim_bounds: Vec<(f64, f64)> = dims
            .iter()
            .map(|d| {
                let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
                for &v in d.values.iter().take(n_rows) {
                    if v.is_finite() {
                        lo = lo.min(v);
                        hi = hi.max(v);
                    }
                }
                if !lo.is_finite() {
                    (0.0, 1.0)
                } else {
                    let (a, b, _) = compute_nice_bounds(lo, hi, false, 3);
                    (a, b)
                }
            })
            .collect();

        let gap = 6.0_f32;
        let mat_w = ui.measured_w.max(240.0);
        let mat_h = self.height;
        let cell_h = ((mat_h - gap * (dim_count.saturating_sub(1) as f32)) / dim_count as f32).max(40.0);
        let cell_w = ((mat_w - gap * (dim_count.saturating_sub(1) as f32)) / dim_count as f32).max(40.0);
        let hov_row = ui.hover_row;
        let focused_cls = ui.legend.hovered_id.as_deref();

        let mut matrix_col = col().w_full().min_w(0.0).gap(gap);
        for r in 0..dim_count {
            let mut row_el = row().w_full().min_w(0.0).gap(gap);
            for c in 0..dim_count {
                let cell_body = if r == c {
                    let (lo, hi) = dim_bounds[r];
                    let vis_vals: Vec<f64> = (0..n_rows)
                        .filter(|&ri| {
                            unique_classes.is_empty() || ui.legend.is_visible(row_class(ri), true)
                        })
                        .map(|ri| dims[r].values[ri])
                        .collect();
                    let (counts, kde) = compute_splom_density(&vis_vals, lo, hi, self.bins);
                    let bar_c = palette[r % palette.len()];
                    let line_c = theme.primary.base;
                    let show_kde = self.show_kde;
                    let diag_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
                        let cw = sz[0].max(16.0);
                        let ch = sz[1].max(16.0);
                        let pad = 6.0_f32;
                        let iw = (cw - pad * 2.0).max(6.0);
                        let ih = (ch - pad * 2.0 - 12.0).max(6.0);
                        let base_y = ch - pad;
                        let mut sh = Shape::with_capacity(counts.len() + 4);
                        let bw = iw / counts.len().max(1) as f32;
                        for (bi, &frac) in counts.iter().enumerate() {
                            let bh = (ih * frac).max(1.0);
                            let x0 = pad + bi as f32 * bw + 1.0;
                            let x1 = (x0 + bw - 2.0).max(x0 + 1.0);
                            sh = sh.fill(
                                vec![[x0, base_y - bh], [x1, base_y - bh], [x1, base_y], [x0, base_y]],
                                scale_alpha(bar_c, 0.50),
                            );
                        }
                        if show_kde && kde.len() >= 2 {
                            let pts: Vec<[f32; 2]> = kde
                                .iter()
                                .enumerate()
                                .map(|(ki, &kv)| {
                                    let kx = pad + iw * (ki as f32 / (kde.len() - 1) as f32);
                                    let ky = base_y - ih * kv;
                                    [kx, ky]
                                })
                                .collect();
                            sh = sh.stroke_with(pts, false, 1.5, LineCap::Round, line_c);
                        }
                        sh
                    })
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert();

                    el().key(format!("{}/cell-{r}-{c}", self.key))
                        .grow(1.0)
                        .min_w(0.0)
                        .h(cell_h)
                        .radius(4.0)
                        .fill(rec)
                        .border(1.0, theme.color_border_secondary)
                        .clip_rounded(4.0)
                        .child(diag_canvas)
                        .child(
                            el().pin(Some(6.0), Some(4.0), Some(6.0), None)
                                .inert()
                                .child(
                                    text(dims[r].label.clone())
                                        .font(TextStyle::new(10.0, 600.0).lh(12.0))
                                        .color(ensure_chart_aa_contrast(theme.color_text, rec, theme.dark))
                                        .truncate(),
                                ),
                        )
                } else {
                    let (x_lo, x_hi) = dim_bounds[c];
                    let (y_lo, y_hi) = dim_bounds[r];
                    let xs = (x_hi - x_lo).max(1e-6);
                    let ys = (y_hi - y_lo).max(1e-6);
                    let pts: Vec<(usize, f64, f64, Color, bool)> = (0..n_rows)
                        .filter_map(|ri| {
                            let cls = row_class(ri);
                            if !unique_classes.is_empty() && !ui.legend.is_visible(cls, true) {
                                return None;
                            }
                            let xv = dims[c].values[ri];
                            let yv = dims[r].values[ri];
                            if !xv.is_finite() || !yv.is_finite() {
                                return None;
                            }
                            let is_foc = focused_cls.is_none_or(|f| f == cls);
                            Some((ri, xv, yv, class_color(cls), is_foc))
                        })
                        .collect();
                    let hl_c = theme.primary.base;
                    let mv_pts: Vec<(usize, f64, f64)> =
                        pts.iter().map(|&(ri, xv, yv, _, _)| (ri, xv, yv)).collect();

                    let cell_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
                        let cw = sz[0].max(16.0);
                        let ch = sz[1].max(16.0);
                        let pad = 6.0_f32;
                        let iw = (cw - pad * 2.0).max(6.0);
                        let ih = (ch - pad * 2.0).max(6.0);
                        let mut sh = Shape::with_capacity(pts.len() * 2 + 2);
                        for &(ri, xv, yv, col_v, is_foc) in &pts {
                            let px = pad + iw * ((xv - x_lo) / xs).clamp(0.0, 1.0) as f32;
                            let py = pad + ih * (1.0 - ((yv - y_lo) / ys).clamp(0.0, 1.0) as f32);
                            let is_h = hov_row == Some(ri);
                            let alpha = if is_h {
                                1.0
                            } else if hov_row.is_some() || !is_foc {
                                0.25
                            } else {
                                0.78
                            };
                            sh = paint_disc(sh, px, py, if is_h { 4.4 } else { 2.8 }, scale_alpha(col_v, alpha));
                            if is_h {
                                sh = paint_ring_stroke(sh, px, py, 5.2, 1.4, hl_c);
                            }
                        }
                        sh
                    })
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert();

                    let (st_mv, sc_mv, k_mv) = (store.clone(), scope.clone(), self.key.clone());
                    let (st_ex, sc_ex, k_ex) = (store.clone(), scope.clone(), self.key.clone());
                    el().key(format!("{}/cell-{r}-{c}", self.key))
                        .grow(1.0)
                        .min_w(0.0)
                        .h(cell_h)
                        .radius(4.0)
                        .fill(bg)
                        .border(
                            1.0,
                            if ui.hover_cell == Some((r, c)) {
                                theme.primary.border
                            } else {
                                theme.color_border_secondary
                            },
                        )
                        .clip_rounded(4.0)
                        .on_pointer_move_local_handler(PointerHandler::from_erased(
                            move |_, ev: PointerEvent, _| {
                                let pad = 6.0_f32;
                                let iw = (ev.w - pad * 2.0).max(6.0);
                                let ih = (ev.h - pad * 2.0).max(6.0);
                                let mut best: Option<(usize, f32)> = None;
                                for &(ri, xv, yv) in &mv_pts {
                                    let px = pad + iw * ((xv - x_lo) / xs).clamp(0.0, 1.0) as f32;
                                    let py = pad + ih * (1.0 - ((yv - y_lo) / ys).clamp(0.0, 1.0) as f32);
                                    let d = (ev.x - px).hypot(ev.y - py);
                                    if d <= 14.0 && best.is_none_or(|b| d < b.1) {
                                        best = Some((ri, d));
                                    }
                                }
                                let next_r = best.map(|b| b.0);
                                let cur = st_mv
                                    .get::<SplomUiState>(&sc_mv, &k_mv)
                                    .unwrap_or_default();
                                let anchor = [
                                    c as f32 * (ev.w + gap) + ev.x,
                                    r as f32 * (ev.h + gap) + ev.y,
                                ];
                                if cur.hover_row != next_r || cur.hover_cell != Some((r, c)) {
                                    st_mv.update(&sc_mv, &k_mv, SplomUiState::default, |u| {
                                        u.hover_row = next_r;
                                        u.hover_cell = Some((r, c));
                                        u.hover_pos = anchor;
                                    });
                                }
                            },
                        ))
                        .on_hover_change_handler(BoolHandler::from_erased(move |_, inside, _| {
                            if !inside {
                                let cur = st_ex
                                    .get::<SplomUiState>(&sc_ex, &k_ex)
                                    .unwrap_or_default();
                                if cur.hover_cell == Some((r, c)) {
                                    st_ex.update(&sc_ex, &k_ex, SplomUiState::default, |u| {
                                        u.hover_row = None;
                                        u.hover_cell = None;
                                    });
                                }
                            }
                        }))
                        .child(cell_canvas)
                };
                row_el = row_el.child(self.parts.apply_part(ScatterMatrixPart::Cell, cell_body, theme));
            }
            matrix_col = matrix_col.child(row_el);
        }

        let mut matrix_inner = el()
            .key(format!("{}/matrix-stage", self.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .child(matrix_col);
        // Apply finite enter animation WITHOUT `.inert()` so off-diagonal cell hover stays interactive.
        if enter.is_active()
            && let Some(tw) = enter.progress_tween()
        {
            matrix_inner = matrix_inner.live_opacity(tw);
        }
        let tip_content = hov_row.filter(|&ri| ri < n_rows).map(|ri| {
            let cls = row_class(ri);
            let title = self
                .row_labels
                .get(ri)
                .cloned()
                .unwrap_or_else(|| {
                    if !unique_classes.is_empty() {
                        format!("{cls} · #{}", ri + 1)
                    } else {
                        format!("#{}", ri + 1)
                    }
                });
            let c_dot = class_color(cls);
            let rows: Vec<ChartTooltipRow> = dims
                .iter()
                .enumerate()
                .map(|(di, d)| {
                    ChartTooltipRow::new(
                        d.label.clone(),
                        format_chart_number(d.values[ri], self.decimals),
                        (di == 0).then_some(c_dot),
                    )
                })
                .collect();
            let anchor = if ui.hover_pos[0] > 0.0 || ui.hover_pos[1] > 0.0 {
                ui.hover_pos
            } else {
                [cell_w * 0.5, cell_h * 0.5]
            };
            (title, rows, anchor)
        });
        let tip = self.parts.apply_part(
            ScatterMatrixPart::Tooltip,
            render_gliding_tooltip_placed(cx, &self.key, tip_content, [mat_w, mat_h]),
            theme,
        );
        let (st_lay, sc_lay, k_lay) = (store.clone(), scope.clone(), self.key.clone());
        let matrix_wrap = el()
            .key(format!("{}/matrix-wrap", self.key))
            .w_full()
            .min_w(0.0)
            .h(mat_h)
            .on_layout_any(move |rect, _| {
                let prev = st_lay
                    .get::<SplomUiState>(&sc_lay, &k_lay)
                    .unwrap_or_default()
                    .measured_w;
                if rect[2] > 180.0 && (rect[2] - prev).abs() > 1.5 {
                    st_lay.update(&sc_lay, &k_lay, SplomUiState::default, |u| {
                        u.measured_w = rect[2];
                    });
                }
            })
            .child(self.parts.apply_part(ScatterMatrixPart::Matrix, matrix_inner, theme))
            .child(tip);

        let legend_el = if self.show_legend && !unique_classes.is_empty() {
            let entries: Vec<ChartLegendEntry> = unique_classes
                .iter()
                .enumerate()
                .map(|(i, cls)| ChartLegendEntry {
                    id: cls.clone(),
                    label: cls.clone(),
                    color: palette[i % palette.len()],
                    visible: ui.legend.is_visible(cls, true),
                    focused: focused_cls == Some(cls.as_str()),
                    dimmed: focused_cls.is_some() && focused_cls != Some(cls.as_str()),
                    suffix: None,
                    marker: LegendMarkerKind::Circle,
                })
                .collect();
            let (st_t, sc_t, k_t) = (store.clone(), scope.clone(), self.key.clone());
            let (st_d, sc_d, k_d) = (store.clone(), scope.clone(), self.key.clone());
            let (st_h, sc_h, k_h) = (store, scope, self.key.clone());
            let leg = build_positioned_legend(
                &self.key,
                entries,
                ChartLegendPosition::Bottom,
                ui.legend.solo_id.as_deref(),
                theme,
                Rc::new(move |_, id, shift, tx| {
                    st_t.update(&sc_t, &k_t, SplomUiState::default, |u| {
                        u.legend.toggle_click(&id, shift, tx.t);
                    });
                }),
                Rc::new(move |_, id, tx| {
                    st_d.update(&sc_d, &k_d, SplomUiState::default, |u| {
                        u.legend.toggle_double_click(&id, tx.t);
                    });
                }),
                Rc::new(move |next_hov| {
                    let cur = st_h
                        .get::<SplomUiState>(&sc_h, &k_h)
                        .unwrap_or_default();
                    if cur.legend.hovered_id != next_hov {
                        st_h.update(&sc_h, &k_h, SplomUiState::default, |u| {
                            u.legend.set_hover(next_hov);
                        });
                    }
                }),
            );
            Some(self.parts.apply_part(ScatterMatrixPart::Legend, leg, theme))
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
                matrix_wrap,
                legend_el,
                ChartLegendPosition::Bottom,
            ));
        self.parts.apply_root(root, theme)
    }
}

// ===========================================================================
// 3. ChartBrushRegion (Interactive 2D Drag-Brush Filter & Highlight)
// ===========================================================================

/// Normalized `[0.0, 1.0]` 2D selection rectangle used by [`ChartBrushRegion`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BrushRect {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

impl BrushRect {
    pub fn new(x0: f32, y0: f32, x1: f32, y1: f32) -> Self {
        Self {
            x0: x0.clamp(0.0, 1.0),
            y0: y0.clamp(0.0, 1.0),
            x1: x1.clamp(0.0, 1.0),
            y1: y1.clamp(0.0, 1.0),
        }
        .normalized()
    }

    pub fn normalized(self) -> Self {
        Self {
            x0: self.x0.min(self.x1).clamp(0.0, 1.0),
            y0: self.y0.min(self.y1).clamp(0.0, 1.0),
            x1: self.x0.max(self.x1).clamp(0.0, 1.0),
            y1: self.y0.max(self.y1).clamp(0.0, 1.0),
        }
    }

    pub fn width(self) -> f32 {
        (self.x1 - self.x0).abs()
    }

    pub fn height(self) -> f32 {
        (self.y1 - self.y0).abs()
    }

    pub fn is_active(self) -> bool {
        self.width() >= 0.025 && self.height() >= 0.025
    }

    pub fn contains(self, nx: f32, ny: f32) -> bool {
        let r = self.normalized();
        nx >= r.x0 && nx <= r.x1 && ny >= r.y0 && ny <= r.y1
    }
}

/// Datum rendered inside [`ChartBrushRegion`].
#[derive(Clone, Debug)]
pub struct BrushPoint {
    pub id: String,
    pub x: f64,
    pub y: f64,
    pub label: Option<String>,
    pub group: Option<String>,
    pub color: Option<Color>,
}

impl BrushPoint {
    pub fn new(id: impl Into<String>, x: f64, y: f64) -> Self {
        Self {
            id: id.into(),
            x,
            y,
            label: None,
            group: None,
            color: None,
        }
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn group(mut self, group: impl Into<String>) -> Self {
        self.group = Some(group.into());
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

/// Type-erased callback fired when the 2D brush selection changes.
pub type BrushChangeFn = Rc<dyn Fn(StateAccess<'_>, Option<BrushRect>, Vec<usize>, &mut Tx)>;

/// Semantic sub-parts exposed by [`ChartBrushRegion`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BrushRegionPart {
    Root,
    Header,
    Plot,
    Badge,
    Reset,
    Tooltip,
}

#[derive(Clone, Debug)]
struct BrushRegionUiState {
    brush: Option<BrushRect>,
    draft: Option<BrushRect>,
    saved_brush: Option<BrushRect>,
    drag_anchor: Option<[f32; 2]>,
    initialized: bool,
    hover_idx: Option<usize>,
    hover_pos: [f32; 2],
    measured_w: f32,
}

impl Default for BrushRegionUiState {
    fn default() -> Self {
        Self {
            brush: None,
            draft: None,
            saved_brush: None,
            drag_anchor: None,
            initialized: false,
            hover_idx: None,
            hover_pos: [0.0, 0.0],
            measured_w: 520.0,
        }
    }
}

/// Interactive 2D drag-brush filter & highlight scatter region with `Phase::Down` start snapshot,
/// `Escape` rollback, selected-point count badge, Reset button (`{key}/brush-reset`), and
/// unclipped gliding `.g2-tooltip`.
pub struct ChartBrushRegion {
    key: String,
    title: Option<String>,
    points: Vec<BrushPoint>,
    x_label: Option<String>,
    y_label: Option<String>,
    height: f32,
    decimals: usize,
    brush: Option<Option<BrushRect>>,
    default_brush: Option<BrushRect>,
    animate: ChartAnimate,
    replay_token: u64,
    on_brush_change: Option<BrushChangeFn>,
    parts: PartModifiers<BrushRegionPart>,
}

impl ChartBrushRegion {
    pub fn new(key: impl Into<String>, points: Vec<BrushPoint>) -> Self {
        Self {
            key: key.into(),
            title: None,
            points,
            x_label: None,
            y_label: None,
            height: 240.0,
            decimals: 1,
            brush: None,
            default_brush: None,
            animate: ChartAnimate::fade_in(),
            replay_token: 0,
            on_brush_change: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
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

    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(140.0);
        self
    }

    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals.min(3);
        self
    }

    pub fn brush(mut self, rect: Option<BrushRect>) -> Self {
        self.brush = Some(rect.map(BrushRect::normalized));
        self
    }

    pub fn default_brush(mut self, rect: Option<BrushRect>) -> Self {
        self.default_brush = rect.map(BrushRect::normalized);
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

    pub fn on_brush_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, Option<BrushRect>, Vec<usize>, &mut Tx) + 'static,
    ) -> Self {
        self.on_brush_change = Some(Rc::new(move |sa, rect, idxs, tx| {
            f(sa.downcast::<S>(), rect, idxs, tx);
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<BrushRegionPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
        let palette = chart_palette_10(theme);
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let mut ui = store
            .get::<BrushRegionUiState>(&scope, &self.key)
            .unwrap_or_default();
        if !ui.initialized {
            ui.brush = self.default_brush;
            ui.initialized = true;
            store.set_silent(&scope, &self.key, ui.clone());
        }
        let enter = chart_enter_progress(cx, &self.key, self.animate, self.replay_token);

        let bg = chart_surface(theme);
        let rec = chart_recessed(theme);
        let text_fg = ensure_chart_aa_contrast(theme.color_text, bg, theme.dark);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);

        let controlled = self.brush.is_some();
        let active_brush = ui
            .draft
            .or_else(|| self.brush.unwrap_or(ui.brush))
            .map(BrushRect::normalized);

        let (mut x0, mut x1) = (f64::INFINITY, f64::NEG_INFINITY);
        let (mut y0, mut y1) = (f64::INFINITY, f64::NEG_INFINITY);
        for p in &self.points {
            if p.x.is_finite() && p.y.is_finite() {
                x0 = x0.min(p.x);
                x1 = x1.max(p.x);
                y0 = y0.min(p.y);
                y1 = y1.max(p.y);
            }
        }
        if !x0.is_finite() {
            x0 = 0.0;
            x1 = 100.0;
            y0 = 0.0;
            y1 = 100.0;
        }
        let (x_lo, x_hi, x_step) = compute_nice_bounds(x0, x1, false, 4);
        let (y_lo, y_hi, y_step) = compute_nice_bounds(y0, y1, false, 4);
        let x_span = (x_hi - x_lo).max(1e-6);
        let y_span = (y_hi - y_lo).max(1e-6);

        let mut groups: Vec<String> = Vec::new();
        for p in &self.points {
            if let Some(ref g) = p.group
                && !groups.contains(g)
            {
                groups.push(g.clone());
            }
        }
        let norm_pts: Vec<(f32, f32, Color)> = self
            .points
            .iter()
            .map(|p| {
                let nx = if p.x.is_finite() {
                    ((p.x - x_lo) / x_span).clamp(0.0, 1.0) as f32
                } else {
                    0.0
                };
                // ny = 0 at top, 1 at bottom for intuitive drag-rect containment.
                let ny = if p.y.is_finite() {
                    (1.0 - ((p.y - y_lo) / y_span).clamp(0.0, 1.0)) as f32
                } else {
                    1.0
                };
                let c = p.color.unwrap_or_else(|| {
                    let gi = p
                        .group
                        .as_deref()
                        .and_then(|g| groups.iter().position(|x| x == g))
                        .unwrap_or(0);
                    palette[gi % palette.len()]
                });
                (nx, ny, c)
            })
            .collect();

        let selected_indices: Vec<usize> = match active_brush.filter(|r| r.is_active()) {
            Some(r) => norm_pts
                .iter()
                .enumerate()
                .filter(|&(_, &(nx, ny, _))| r.contains(nx, ny))
                .map(|(i, _)| i)
                .collect(),
            None => Vec::new(),
        };
        let has_brush = active_brush.is_some_and(BrushRect::is_active);
        let plot_w = ui.measured_w.max(180.0);
        let plot_h = self.height;
        let pad = 16.0_f32;
        let inner_w = (plot_w - pad * 2.0).max(20.0);
        let inner_h = (plot_h - pad * 2.0).max(20.0);

        let draw_pts = norm_pts.clone();
        let draw_sel = selected_indices.clone();
        let draw_hov = ui.hover_idx;
        let draw_theme = theme.clone();
        let data_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
            let cw = sz[0].max(32.0);
            let ch = sz[1].max(32.0);
            let iw = (cw - pad * 2.0).max(16.0);
            let ih = (ch - pad * 2.0).max(16.0);
            let mut sh = Shape::with_capacity(draw_pts.len() * 2 + 12);

            let mut gx = x_lo;
            let mut gi = 0usize;
            while gx <= x_hi + x_step * 0.01 && gi < 10 {
                let px = pad + iw * ((gx - x_lo) / x_span).clamp(0.0, 1.0) as f32;
                sh = sh.segment([px, pad], [px, ch - pad], 1.0, LineCap::Butt, draw_theme.color_split);
                gx += x_step;
                gi += 1;
            }
            let mut gy = y_lo;
            gi = 0;
            while gy <= y_hi + y_step * 0.01 && gi < 10 {
                let py = pad + ih * (1.0 - ((gy - y_lo) / y_span).clamp(0.0, 1.0) as f32);
                sh = sh.segment([pad, py], [cw - pad, py], 1.0, LineCap::Butt, draw_theme.color_split);
                gy += y_step;
                gi += 1;
            }

            for (i, &(nx, ny, c)) in draw_pts.iter().enumerate() {
                let px = pad + iw * nx;
                let py = pad + ih * ny;
                let in_sel = !has_brush || draw_sel.contains(&i);
                let is_h = draw_hov == Some(i);
                if is_h {
                    sh = paint_disc(sh, px, py, 8.5, scale_alpha(c, 0.25));
                }
                let a = if is_h {
                    0.96
                } else if in_sel {
                    0.82
                } else {
                    0.20
                };
                sh = paint_disc(sh, px, py, if is_h { 5.4 } else { 4.2 }, scale_alpha(c, a));
                if in_sel || is_h {
                    sh = paint_ring_stroke(
                        sh,
                        px,
                        py,
                        if is_h { 5.4 } else { 4.2 },
                        if is_h { 1.8 } else { 1.0 },
                        if is_h {
                            draw_theme.primary.base
                        } else {
                            scale_alpha(c, 0.95)
                        },
                    );
                }
            }

            if let Some(r) = active_brush.filter(|b| b.is_active()) {
                let rx0 = pad + iw * r.x0;
                let ry0 = pad + ih * r.y0;
                let rx1 = pad + iw * r.x1;
                let ry1 = pad + ih * r.y1;
                let rect_poly = vec![[rx0, ry0], [rx1, ry0], [rx1, ry1], [rx0, ry1]];
                sh = sh.fill(
                    rect_poly.clone(),
                    draw_theme
                        .primary
                        .base
                        .alpha(if draw_theme.dark { 0.20 } else { 0.12 }),
                );
                sh = sh.stroke_with(rect_poly, true, 1.4, LineCap::Butt, draw_theme.primary.base);
            }
            sh
        })
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert();

        let (st_lay, sc_lay, k_lay) = (store.clone(), scope.clone(), self.key.clone());
        let (st_mv, sc_mv, k_mv) = (store.clone(), scope.clone(), self.key.clone());
        let (st_ex, sc_ex, k_ex) = (store.clone(), scope.clone(), self.key.clone());
        let (st_dg, sc_dg, k_dg) = (store.clone(), scope.clone(), self.key.clone());
        let (st_esc, sc_esc, k_esc) = (store.clone(), scope.clone(), self.key.clone());
        let hit_pts = norm_pts.clone();
        let drag_pts = norm_pts.clone();
        let on_cb = self.on_brush_change.clone();
        let cur_brush_snap = self.brush.unwrap_or(ui.brush);

        let plot_box = el()
            .key(format!("{}/plot", self.key))
            .label(if is_zh { "二维刷选散点画布" } else { "2D brush scatter plot" })
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .clip_rounded(0.0)
            .cursor(Cursor::Crosshair)
            .focusable(true)
            .keyboard_focus_only()
            .on_layout_any(move |rect, _| {
                let prev = st_lay
                    .get::<BrushRegionUiState>(&sc_lay, &k_lay)
                    .unwrap_or_default()
                    .measured_w;
                if rect[2] > 120.0 && (rect[2] - prev).abs() > 1.5 {
                    st_lay.update(&sc_lay, &k_lay, BrushRegionUiState::default, |u| {
                        u.measured_w = rect[2];
                    });
                }
            })
            .on_pointer_move_local_handler(PointerHandler::from_erased(
                move |_, ev: PointerEvent, _| {
                    let iw = (ev.w - pad * 2.0).max(16.0);
                    let ih = (ev.h - pad * 2.0).max(16.0);
                    let mut best: Option<(usize, f32)> = None;
                    for (i, &(nx, ny, _)) in hit_pts.iter().enumerate() {
                        let px = pad + iw * nx;
                        let py = pad + ih * ny;
                        let d = (ev.x - px).hypot(ev.y - py);
                        if d <= 14.0 && best.is_none_or(|b| d < b.1) {
                            best = Some((i, d));
                        }
                    }
                    let next = best.map(|b| b.0);
                    let cur = st_mv
                        .get::<BrushRegionUiState>(&sc_mv, &k_mv)
                        .unwrap_or_default();
                    if cur.hover_idx != next {
                        st_mv.update(&sc_mv, &k_mv, BrushRegionUiState::default, |u| {
                            u.hover_idx = next;
                            u.hover_pos = [ev.x, ev.y];
                        });
                    }
                },
            ))
            .on_hover_change_handler(BoolHandler::from_erased(move |_, inside, _| {
                if !inside {
                    let cur = st_ex
                        .get::<BrushRegionUiState>(&sc_ex, &k_ex)
                        .unwrap_or_default();
                    if cur.hover_idx.is_some() {
                        st_ex.update(&sc_ex, &k_ex, BrushRegionUiState::default, |u| {
                            u.hover_idx = None;
                        });
                    }
                }
            }))
            .on_drag_handler(DragHandler::from_erased(move |sa, d: &mut Drag, tx: &mut Tx| {
                let iw = (d.w - pad * 2.0).max(16.0);
                let ih = (d.h - pad * 2.0).max(16.0);
                let norm = |x: f32, y: f32| {
                    (
                        ((x - pad) / iw).clamp(0.0, 1.0),
                        ((y - pad) / ih).clamp(0.0, 1.0),
                    )
                };
                match d.phase {
                    Phase::Down => {
                        let (nx0, ny0) = norm(d.x, d.y);
                        let (sx0, sy0, sx1, sy1) = match cur_brush_snap {
                            Some(r) => (r.x0, r.y0, r.x1, r.y1),
                            None => (-1.0, -1.0, -1.0, -1.0),
                        };
                        d.set_data_rect([sx0, sy0, sx1, sy1]);
                        st_dg.update(&sc_dg, &k_dg, BrushRegionUiState::default, |u| {
                            u.saved_brush = cur_brush_snap;
                            u.drag_anchor = Some([nx0, ny0]);
                            u.draft = None;
                        });
                    }
                    Phase::Move => {
                        if d.dx.hypot(d.dy) >= 4.0
                            && let Some([nx0, ny0]) = st_dg
                                .get::<BrushRegionUiState>(&sc_dg, &k_dg)
                                .and_then(|u| u.drag_anchor)
                        {
                            let (nx1, ny1) = norm(d.x, d.y);
                            let draft = BrushRect::new(nx0, ny0, nx1, ny1);
                            st_dg.update(&sc_dg, &k_dg, BrushRegionUiState::default, |u| {
                                u.draft = Some(draft);
                            });
                        }
                    }
                    Phase::Up => {
                        let [sx0, sy0, sx1, sy1] = d.data_rect();
                        let saved = if sx0 >= 0.0 {
                            Some(BrushRect::new(sx0, sy0, sx1, sy1))
                        } else {
                            None
                        };
                        let anchor = st_dg
                            .get::<BrushRegionUiState>(&sc_dg, &k_dg)
                            .and_then(|u| u.drag_anchor);
                        if d.cancelled() {
                            st_dg.update(&sc_dg, &k_dg, BrushRegionUiState::default, |u| {
                                if !controlled {
                                    u.brush = saved;
                                }
                                u.draft = None;
                                u.drag_anchor = None;
                            });
                        } else if let Some([nx0, ny0]) = anchor
                            && d.dx.hypot(d.dy) >= 6.0
                        {
                            let (nx1, ny1) = norm(d.x, d.y);
                            let rect = BrushRect::new(nx0, ny0, nx1, ny1);
                            let next = rect.is_active().then_some(rect);
                            let idxs: Vec<usize> = match next {
                                Some(r) => drag_pts
                                    .iter()
                                    .enumerate()
                                    .filter(|&(_, &(px, py, _))| r.contains(px, py))
                                    .map(|(i, _)| i)
                                    .collect(),
                                None => Vec::new(),
                            };
                            st_dg.update(&sc_dg, &k_dg, BrushRegionUiState::default, |u| {
                                if !controlled {
                                    u.brush = next;
                                }
                                u.draft = None;
                                u.drag_anchor = None;
                            });
                            if let Some(ref cb) = on_cb {
                                cb(sa, next, idxs, tx);
                            }
                        } else {
                            st_dg.update(&sc_dg, &k_dg, BrushRegionUiState::default, |u| {
                                if !controlled {
                                    u.brush = None;
                                }
                                u.draft = None;
                                u.drag_anchor = None;
                            });
                            if let Some(ref cb) = on_cb {
                                cb(sa, None, Vec::new(), tx);
                            }
                        }
                    }
                }
            }))
            .on_escape_handler(TxHandler::from_erased(move |sa, tx| {
                st_esc.update(&sc_esc, &k_esc, BrushRegionUiState::default, |u| {
                    if !controlled {
                        if u.draft.is_some() {
                            u.brush = u.saved_brush;
                        } else {
                            u.brush = None;
                        }
                    }
                    u.draft = None;
                    u.drag_anchor = None;
                });
                let _ = (sa, tx);
            }))
            .child(enter.wrap_plot(&self.key, data_canvas));

        let tip_content = ui.hover_idx.and_then(|hi| {
            let p = self.points.get(hi)?;
            let (nx, ny, c) = norm_pts[hi];
            let title = p.label.clone().unwrap_or_else(|| p.id.clone());
            let mut rows = vec![
                ChartTooltipRow::new(
                    self.x_label.clone().unwrap_or_else(|| "X".into()),
                    format_chart_number(p.x, self.decimals),
                    Some(c),
                ),
                ChartTooltipRow::new(
                    self.y_label.clone().unwrap_or_else(|| "Y".into()),
                    format_chart_number(p.y, self.decimals),
                    None,
                ),
            ];
            if has_brush {
                let inside = selected_indices.contains(&hi);
                rows.push(ChartTooltipRow::new(
                    if is_zh { "选区状态" } else { "Selection" },
                    if inside {
                        if is_zh { "已选中" } else { "Selected" }
                    } else if is_zh {
                        "未选中"
                    } else {
                        "Dimmed"
                    },
                    None,
                ));
            }
            Some((title, rows, [pad + inner_w * nx, pad + inner_h * ny]))
        });
        let tip = self.parts.apply_part(
            BrushRegionPart::Tooltip,
            render_gliding_tooltip_placed(cx, &self.key, tip_content, [plot_w, plot_h]),
            theme,
        );
        let plot_el = self.parts.apply_part(BrushRegionPart::Plot, plot_box, theme);
        let plot_wrap = el()
            .key(format!("{}/plot-wrap", self.key))
            .w_full()
            .min_w(120.0)
            .h(plot_h)
            .child(plot_el)
            .child(tip);

        let mut header = row()
            .w_full()
            .min_w(0.0)
            .justify_between()
            .center_y()
            .flex_wrap()
            .gap(8.0);
        if let Some(ref t) = self.title {
            header = header.child(
                text(t.clone())
                    .font(theme.font_strong())
                    .color(text_fg)
                    .truncate(),
            );
        }
        let mut right = row().gap(6.0).center_y().flex_wrap();
        if has_brush {
            let count_txt = if is_zh {
                format!("已选 {} / {}", selected_indices.len(), self.points.len())
            } else {
                format!("{} / {} selected", selected_indices.len(), self.points.len())
            };
            let badge = el()
                .key(format!("{}/brush-count", self.key))
                .px(7.0)
                .h(20.0)
                .radius(4.0)
                .fill(theme.primary.bg)
                .border(1.0, theme.primary.border)
                .center()
                .child(
                    text(count_txt)
                        .font(theme.font_tabular(10.5).lh(13.0))
                        .color(ensure_chart_aa_contrast(theme.primary.text, theme.primary.bg, theme.dark)),
                );
            right = right.child(self.parts.apply_part(BrushRegionPart::Badge, badge, theme));

            let (st_r, sc_r, k_r) = (store, scope, self.key.clone());
            let on_r = self.on_brush_change;
            let reset_lbl = if is_zh { "重置选区" } else { "Reset" };
            let reset_btn = el()
                .key(format!("{}/brush-reset", self.key))
                .role("button")
                .label(reset_lbl)
                .px(8.0)
                .h(20.0)
                .radius(theme.border_radius_sm)
                .fill(rec)
                .border(1.0, theme.color_border_secondary)
                .cursor(Cursor::Pointer)
                .focusable(true)
                .keyboard_focus_only()
                .press_on_return()
                .center()
                .on_press(TxHandler::from_erased(move |sa, tx| {
                    st_r.update(&sc_r, &k_r, BrushRegionUiState::default, |u| {
                        if !controlled {
                            u.brush = None;
                        }
                        u.draft = None;
                        u.drag_anchor = None;
                    });
                    if let Some(ref cb) = on_r {
                        cb(sa, None, Vec::new(), tx);
                    }
                }))
                .child(
                    text(reset_lbl)
                        .font(TextStyle::new(10.5, 500.0).lh(13.0))
                        .color(ensure_chart_aa_contrast(theme.color_text, rec, theme.dark)),
                );
            right = right.child(self.parts.apply_part(BrushRegionPart::Reset, reset_btn, theme));
        } else {
            right = right.child(
                text(if is_zh { "拖拽框选过滤" } else { "Drag to brush" })
                    .font(TextStyle::new(10.5, 400.0).lh(13.0))
                    .color(sec_fg),
            );
        }
        header = header.child(right);
        let header = self.parts.apply_part(BrushRegionPart::Header, header, theme);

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
            .child(plot_wrap);
        self.parts.apply_root(root, theme)
    }
}

// ===========================================================================
// 4. Inert Pure-Rust Chart Annotation Helpers
// ===========================================================================

/// Diagonal repeating background watermark overlay (`.inert()`, strict `0-FPS` idle).
#[derive(Clone, Debug)]
pub struct ChartWatermark {
    pub text: String,
    pub sub_text: Option<String>,
    pub opacity: f32,
    pub angle_deg: f32,
    pub rows: usize,
    pub cols: usize,
}

impl ChartWatermark {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            sub_text: None,
            opacity: 0.10,
            angle_deg: -22.0,
            rows: 2,
            cols: 3,
        }
    }

    pub fn sub_text(mut self, sub_text: impl Into<String>) -> Self {
        self.sub_text = Some(sub_text.into());
        self
    }

    pub fn opacity(mut self, opacity: f32) -> Self {
        self.opacity = if opacity.is_finite() {
            opacity.clamp(0.02, 0.45)
        } else {
            0.10
        };
        self
    }

    pub fn angle_deg(mut self, angle_deg: f32) -> Self {
        self.angle_deg = if angle_deg.is_finite() {
            angle_deg.clamp(-75.0, 75.0)
        } else {
            -22.0
        };
        self
    }

    pub fn grid(mut self, rows: usize, cols: usize) -> Self {
        self.rows = rows.clamp(1, 5);
        self.cols = cols.clamp(1, 5);
        self
    }

    pub fn build(self, theme: &AntTheme) -> El {
        let fg = theme.color_text.alpha(self.opacity);
        let rad = self.angle_deg.to_radians();
        let mut outer = col()
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .justify_around()
            .inert();
        for _ in 0..self.rows {
            let mut r_el = row().w_full().justify_around().center_y().inert();
            for _ in 0..self.cols {
                let mut stamp = col()
                    .items_center()
                    .gap(1.0)
                    .rotate(rad)
                    .inert()
                    .child(
                        text(self.text.clone())
                            .font(TextStyle::new(13.0, 600.0).lh(16.0))
                            .color(fg),
                    );
                if let Some(ref sub) = self.sub_text {
                    stamp = stamp.child(
                        text(sub.clone())
                            .font(TextStyle::new(10.0, 400.0).lh(12.0))
                            .color(fg),
                    );
                }
                r_el = r_el.child(stamp);
            }
            outer = outer.child(r_el);
        }
        outer
    }
}

/// Crisp inert capsule badge anchored along a reference line with WCAG AA contrast.
#[derive(Clone, Debug)]
pub struct LineBadgeAnnotation {
    pub key: String,
    pub label: String,
    pub x_px: f32,
    pub y_px: f32,
    pub color: Option<Color>,
    pub filled: bool,
    pub align_right: bool,
}

impl LineBadgeAnnotation {
    pub fn new(key: impl Into<String>, label: impl Into<String>, x_px: f32, y_px: f32) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            x_px,
            y_px,
            color: None,
            filled: false,
            align_right: false,
        }
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn filled(mut self, filled: bool) -> Self {
        self.filled = filled;
        self
    }

    pub fn align_right(mut self, align_right: bool) -> Self {
        self.align_right = align_right;
        self
    }

    pub fn build(self, theme: &AntTheme) -> El {
        let accent = self.color.unwrap_or(theme.primary.base);
        let tip_bg = chart_tooltip_surface(theme);
        let border_c = if theme.dark {
            hex(0x303030)
        } else {
            hex(0xF0F0F0)
        };
        let (fill_c, stroke_c, fg_c) = if self.filled {
            (accent, accent, best_contrast_ink(accent))
        } else {
            (
                tip_bg,
                border_c,
                ensure_chart_aa_contrast(accent, tip_bg, theme.dark),
            )
        };
        let (lw, lh) = estimate_label_size(&self.label, 9.5);
        let pill_w = lw + 10.0;
        let x = if self.align_right {
            (self.x_px - pill_w).max(2.0)
        } else {
            self.x_px.max(2.0)
        };
        el().key(self.key)
            .pin(Some(x), Some(self.y_px.max(2.0)), None, None)
            .px(5.0)
            .h(lh.max(16.0))
            .radius(4.0)
            .fill(fill_c)
            .border(1.0, stroke_c)
            .box_shadow(Shadow {
                x: 0.0,
                y: 1.0,
                blur: 4.0,
                spread: 0.0,
                color: Color::BLACK.alpha(if theme.dark { 0.30 } else { 0.07 }),
                ..Shadow::default()
            })
            .inert()
            .center()
            .child(
                text(self.label)
                    .font(TextStyle::new(9.5, 600.0).lh(12.0))
                    .color(fg_c)
                    .truncate(),
            )
    }
}

/// Horizontal target/threshold bar spanning an interval `[x_left, x_right]` (e.g., OKR/budget cap
/// overlaid on a column or bar chart). Strictly `.inert()` and `0-FPS` idle.
#[derive(Clone, Debug)]
pub struct IntervalTargetAnnotation {
    pub key: String,
    pub x_left: f32,
    pub x_right: f32,
    pub y_px: f32,
    pub label: Option<String>,
    pub color: Option<Color>,
    pub dashed: bool,
    pub thickness: f32,
}

impl IntervalTargetAnnotation {
    pub fn new(key: impl Into<String>, x_left: f32, x_right: f32, y_px: f32) -> Self {
        Self {
            key: key.into(),
            x_left: x_left.min(x_right),
            x_right: x_left.max(x_right),
            y_px,
            label: None,
            color: None,
            dashed: false,
            thickness: 2.0,
        }
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn dashed(mut self, dashed: bool) -> Self {
        self.dashed = dashed;
        self
    }

    pub fn thickness(mut self, thickness: f32) -> Self {
        self.thickness = thickness.clamp(1.0, 6.0);
        self
    }

    pub fn build_shape(&self, shape: Shape, theme: &AntTheme) -> Shape {
        let c = self.color.unwrap_or(theme.error.base);
        if self.dashed {
            paint_dashed_segment(
                shape,
                [self.x_left, self.y_px],
                [self.x_right, self.y_px],
                self.thickness,
                [5.0, 3.0],
                c,
            )
        } else {
            shape.segment(
                [self.x_left, self.y_px],
                [self.x_right, self.y_px],
                self.thickness,
                LineCap::Round,
                c,
            )
        }
    }

    pub fn build_badge(&self, theme: &AntTheme) -> Option<El> {
        let lbl = self.label.as_ref()?;
        if lbl.is_empty() {
            return None;
        }
        Some(
            LineBadgeAnnotation::new(format!("{}/badge", self.key), lbl.clone(), self.x_right, (self.y_px - 18.0).max(2.0))
                .color(self.color.unwrap_or(theme.error.base))
                .align_right(true)
                .build(theme),
        )
    }

    pub fn build_overlay(self, theme: &AntTheme) -> El {
        let badge = self.build_badge(theme);
        let c = self.color.unwrap_or(theme.error.base);
        let x0 = self.x_left;
        let x1 = self.x_right;
        let y = self.y_px;
        let dashed = self.dashed;
        let thick = self.thickness;
        let seg_canvas = canvas_with(move |_sz: [f32; 2], _sc: f32| {
            let sh = Shape::with_capacity(2);
            if dashed {
                paint_dashed_segment(sh, [x0, y], [x1, y], thick, [5.0, 3.0], c)
            } else {
                sh.segment([x0, y], [x1, y], thick, LineCap::Round, c)
            }
        })
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert();
        let mut wrap = el()
            .key(self.key)
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert()
            .child(seg_canvas);
        if let Some(b) = badge {
            wrap = wrap.child(b);
        }
        wrap
    }
}

#[cfg(test)]
mod tests {
    use antd_tokens::locale::AntLocale;

    use super::*;

    #[test]
    fn facet_rect_builds_shared_and_free_scales() {
        let panels = vec![
            FacetPanel::new(
                "east",
                "East",
                vec![FacetPoint::new(1.0, 12.0), FacetPoint::new(2.0, 28.0)],
            ),
            FacetPanel::new(
                "west",
                "West",
                vec![FacetPoint::new(1.0, 45.0), FacetPoint::new(2.0, 19.0)],
            ),
            FacetPanel::new(
                "south",
                "South",
                vec![FacetPoint::new(1.0, 8.0), FacetPoint::new(2.0, 14.0)],
            ),
        ];
        for (theme, loc) in [
            (AntTheme::light(), AntLocale::en_us()),
            (AntTheme::dark(), AntLocale::zh_cn()),
        ] {
            let cx = UiCtx::standalone_with(&theme, &loc);
            let _ = FacetRectChart::new("fc-shared", panels.clone())
                .title("Regional")
                .cols(2)
                .shared_scales(true)
                .build(&cx);
            let _ = FacetRectChart::new("fc-free", panels.clone())
                .shared_scales(false)
                .build(&cx);
            let _ = FacetRectChart::new("fc-empty", vec![]).build(&cx);
        }
    }

    #[test]
    fn scatter_matrix_density_and_splom_build() {
        let (counts, kde) = compute_splom_density(&[1.0, 2.0, 2.1, 3.0, 5.0, 5.2, 8.0], 0.0, 10.0, 5);
        assert_eq!(counts.len(), 5);
        assert_eq!(kde.len(), 24);
        assert!(counts.iter().all(|&c| (0.0..=1.0).contains(&c)));
        assert!(kde.iter().all(|&k| (0.0..=1.0).contains(&k)));

        let dims = vec![
            SplomDimension::new("len", "Sepal L", vec![5.1, 4.9, 7.0, 6.4, 6.3, 5.8]),
            SplomDimension::new("wid", "Sepal W", vec![3.5, 3.0, 3.2, 3.2, 3.3, 2.7]),
            SplomDimension::new("pet", "Petal L", vec![1.4, 1.4, 4.7, 4.5, 6.0, 5.1]),
        ];
        let classes = vec![
            "Setosa".into(),
            "Setosa".into(),
            "Versicolor".into(),
            "Versicolor".into(),
            "Virginica".into(),
            "Virginica".into(),
        ];
        for theme in [AntTheme::light(), AntTheme::dark()] {
            let cx = UiCtx::standalone(&theme);
            let _ = ScatterMatrixChart::new("splom-t", dims.clone())
                .title("Iris")
                .classes(classes.clone())
                .show_kde(true)
                .build(&cx);
            let _ = ScatterMatrixChart::new("splom-empty", vec![]).build(&cx);
        }
    }

    #[test]
    fn brush_rect_math_and_component_build() {
        let r = BrushRect::new(0.7, 0.8, 0.2, 0.1);
        assert!((r.x0 - 0.2).abs() < 1e-5 && (r.x1 - 0.7).abs() < 1e-5);
        assert!((r.y0 - 0.1).abs() < 1e-5 && (r.y1 - 0.8).abs() < 1e-5);
        assert!(r.is_active());
        assert!(r.contains(0.5, 0.5));
        assert!(!r.contains(0.1, 0.5));
        assert!(!BrushRect::new(0.2, 0.2, 0.21, 0.21).is_active());

        let pts = vec![
            BrushPoint::new("a", 10.0, 20.0).group("G1"),
            BrushPoint::new("b", 40.0, 60.0).group("G1"),
            BrushPoint::new("c", 80.0, 90.0).group("G2"),
        ];
        for (theme, loc) in [
            (AntTheme::light(), AntLocale::en_us()),
            (AntTheme::dark(), AntLocale::zh_cn()),
        ] {
            let cx = UiCtx::standalone_with(&theme, &loc);
            let _ = ChartBrushRegion::new("br-t", pts.clone())
                .title("Brush")
                .default_brush(Some(r))
                .build(&cx);
            let _ = ChartBrushRegion::new("br-empty", vec![]).build(&cx);
        }
    }

    #[test]
    fn inert_annotations_and_watermark_build() {
        for theme in [AntTheme::light(), AntTheme::dark()] {
            let _ = ChartWatermark::new("CONFIDENTIAL")
                .sub_text("Ant Design Rune")
                .opacity(0.08)
                .angle_deg(-24.0)
                .grid(2, 3)
                .build(&theme);
            let _ = LineBadgeAnnotation::new("lb", "SLO 99.9%", 200.0, 48.0)
                .color(hex(0xFAAD14))
                .filled(false)
                .align_right(true)
                .build(&theme);
            let _ = IntervalTargetAnnotation::new("it", 20.0, 120.0, 64.0)
                .label("Target")
                .dashed(true)
                .build_overlay(&theme);
        }
    }
}
