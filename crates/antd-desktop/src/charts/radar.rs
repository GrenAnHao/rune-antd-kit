//! Multi-dimensional [`RadarChart`] (`@ant-design/plots` `Radar`) supporting polygon/circle
//! concentric grids, translucent area fills, threshold-ring [`ChartAnnotation`]s, positioned
//! legend with Shift/double-click solo isolation & hover-focus dimming, element selection
//! callbacks, vertex markers, and polar-axis hover tooltip. Strict `0-FPS` idle.

use std::collections::HashSet;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use rune::{
    Color, Cursor, Drag, DragHandler, El, LineCap, Phase, PointerEvent, PointerHandler, Shape, Tx,
    TxHandler, col, el, row, text,
};

use super::common::{
    ChartLegendEntry, ChartTooltipRow, LegendMarkerKind, build_chip_button,
    paint_annular_sector, paint_dashed_segment, paint_disc, paint_ring_stroke,
};
use super::plot_kit::{
    ChartAnimate, ChartAnnotation, ChartHoverEvent, ChartHoverFn, ChartInteraction,
    ChartLegendPosition, ChartSelectEvent, ChartSelectFn, HighlightMode, LegendFilterState,
    build_positioned_legend, chart_enter_progress, chart_hover_cb, chart_select_cb,
    render_gliding_tooltip_placed, resolve_state_token, toggle_selection_key,
    wrap_chart_with_legend,
};
use super::theme::{
    chart_palette_10, chart_surface, ensure_chart_aa_contrast, format_chart_number,
};
use crate::locale::DesktopLocale;

/// Background grid shape for [`RadarChart`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RadarGridShape {
    #[default]
    Polygon,
    Circle,
}

/// One multi-axis data series in [`RadarChart`].
#[derive(Clone, Debug)]
pub struct RadarSeries {
    pub id: String,
    pub label: String,
    pub values: Vec<f64>,
    pub color: Option<Color>,
    pub visible: bool,
}

impl RadarSeries {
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

#[inline]
fn scale_alpha(c: Color, mul: f32) -> Color {
    Color {
        a: (c.a * mul).clamp(0.0, 1.0),
        ..c
    }
}

/// Samples a closed Catmull-Rom cubic spline through `pts` for smooth radar curves.
fn closed_catmull_rom_points(pts: &[[f32; 2]], segs_per_span: usize) -> Vec<[f32; 2]> {
    let n = pts.len();
    if n < 3 {
        return pts.to_vec();
    }
    let segs = segs_per_span.max(4);
    let mut out = Vec::with_capacity(n * segs);
    for i in 0..n {
        let p0 = pts[(i + n - 1) % n];
        let p1 = pts[i];
        let p2 = pts[(i + 1) % n];
        let p3 = pts[(i + 2) % n];
        for s in 0..segs {
            let t = s as f32 / segs as f32;
            let t2 = t * t;
            let t3 = t2 * t;
            let x = 0.5
                * ((2.0 * p1[0])
                    + (-p0[0] + p2[0]) * t
                    + (2.0 * p0[0] - 5.0 * p1[0] + 4.0 * p2[0] - p3[0]) * t2
                    + (-p0[0] + 3.0 * p1[0] - 3.0 * p2[0] + p3[0]) * t3);
            let y = 0.5
                * ((2.0 * p1[1])
                    + (-p0[1] + p2[1]) * t
                    + (2.0 * p0[1] - 5.0 * p1[1] + 4.0 * p2[1] - p3[1]) * t2
                    + (-p0[1] + 3.0 * p1[1] - 3.0 * p2[1] + p3[1]) * t3);
            out.push([x, y]);
        }
    }
    out
}

#[derive(Clone, Debug, Default)]
struct RadarUiState {
    legend: LegendFilterState,
    selected_keys: HashSet<String>,
    grid_override: Option<RadarGridShape>,
    hover_axis: Option<usize>,
    hover_pos: [f32; 2],
}

/// Semantic sub-parts exposed by [`RadarChart`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RadarPart {
    Root,
    Header,
    Plot,
    Tooltip,
    Legend,
}

/// Multi-axis radar / spider chart with polygon/circle grid toggle, threshold ring annotations,
/// positioned solo legend, element selection, and polar tooltip.
pub struct RadarChart {
    key: String,
    title: Option<String>,
    indicators: Vec<String>,
    series: Vec<RadarSeries>,
    annotations: Vec<ChartAnnotation>,
    max_value: Option<f64>,
    size: f32,
    grid_shape: Option<RadarGridShape>,
    default_grid_shape: RadarGridShape,
    legend_position: ChartLegendPosition,
    interaction: ChartInteraction,
    animate: ChartAnimate,
    replay_token: u64,
    show_grid_toggle: bool,
    show_area: bool,
    show_legend: bool,
    alternating_rings: bool,
    smooth: bool,
    radial_area: bool,
    decimals: usize,
    on_select: Option<ChartSelectFn>,
    on_hover: Option<ChartHoverFn>,
    parts: PartModifiers<RadarPart>,
}

impl RadarChart {
    pub fn new(key: impl Into<String>, indicators: Vec<String>, series: Vec<RadarSeries>) -> Self {
        Self {
            key: key.into(),
            title: None,
            indicators,
            series,
            annotations: Vec::new(),
            max_value: None,
            size: 240.0,
            grid_shape: None,
            default_grid_shape: RadarGridShape::Polygon,
            legend_position: ChartLegendPosition::Bottom,
            interaction: ChartInteraction::default(),
            animate: ChartAnimate::zoom_in(),
            replay_token: 0,
            show_grid_toggle: false,
            show_area: true,
            show_legend: true,
            alternating_rings: true,
            smooth: false,
            radial_area: false,
            decimals: 0,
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

    pub fn max_value(mut self, max: f64) -> Self {
        self.max_value = Some(max.max(1e-6));
        self
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size.clamp(160.0, 420.0);
        self
    }

    pub fn grid_shape(mut self, shape: RadarGridShape) -> Self {
        self.grid_shape = Some(shape);
        self
    }

    pub fn default_grid_shape(mut self, shape: RadarGridShape) -> Self {
        self.default_grid_shape = shape;
        self
    }

    pub fn show_grid_toggle(mut self, show: bool) -> Self {
        self.show_grid_toggle = show;
        self
    }

    pub fn show_area(mut self, show: bool) -> Self {
        self.show_area = show;
        self
    }

    pub fn show_legend(mut self, show: bool) -> Self {
        self.show_legend = show;
        self
    }

    /// Toggles alternating translucent background bands across concentric grid rings.
    pub fn alternating_rings(mut self, enabled: bool) -> Self {
        self.alternating_rings = enabled;
        self
    }

    /// Enables smooth closed Catmull-Rom cubic curves for radar polygons and fills.
    pub fn smooth(mut self, smooth: bool) -> Self {
        self.smooth = smooth;
        self
    }

    /// Renders radar series as filled polar sector wedges radiating from the center.
    pub fn radial_area(mut self, enabled: bool) -> Self {
        self.radial_area = enabled;
        self
    }

    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals.min(2);
        self
    }

    pub fn parts(mut self, parts: PartModifiers<RadarPart>) -> Self {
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
            .get::<RadarUiState>(&scope, &self.key)
            .unwrap_or_default();

        let bg = chart_surface(theme);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);
        let enter = chart_enter_progress(cx, &self.key, self.animate, self.replay_token);
        let hl_mode = self.interaction.effective_highlight();
        let state_style = self.interaction.state_style;
        let ctrl_grid = self.grid_shape.is_some();
        let active_grid = self
            .grid_shape
            .unwrap_or_else(|| ui.grid_override.unwrap_or(self.default_grid_shape));
        let focused = ui.legend.hovered_id.as_deref();
        let has_sel = !ui.selected_keys.is_empty();

        let n_axes = self.indicators.len().max(3);
        let vis_series: Vec<(usize, &RadarSeries, Color)> = self
            .series
            .iter()
            .enumerate()
            .filter(|(_, s)| ui.legend.is_visible(&s.id, s.visible))
            .map(|(i, s)| (i, s, s.color.unwrap_or(palette[i % palette.len()])))
            .collect();

        let max_v = self.max_value.unwrap_or_else(|| {
            let mut m = 0.0_f64;
            for &(_, s, _) in &vis_series {
                for &v in &s.values {
                    if v.is_finite() {
                        m = m.max(v);
                    }
                }
            }
            for ann in &self.annotations {
                if let ChartAnnotation::LineY { value, .. } = ann
                    && value.is_finite()
                {
                    m = m.max(*value);
                }
            }
            if m <= 0.0 { 100.0 } else { m * 1.1 }
        });

        let pad_x = 64.0_f32;
        let pad_y = 26.0_f32;
        let canvas_w = self.size + pad_x * 2.0;
        let canvas_h = self.size + pad_y * 2.0;
        let cx_p = canvas_w * 0.5;
        let cy_p = canvas_h * 0.5;
        let outer_r = (canvas_h * 0.41).max(52.0);
        let angle_at = |i: usize| -FRAC_PI_2 + TAU * (i as f32 / n_axes as f32);

        let mut shape = Shape::with_capacity(32).view_box(canvas_w, canvas_h);
        // 5 concentric grid rings with subtle translucent web fill (avoids theme alpha replace trap).
        let rings = 5usize;
        let web_band_fill = if theme.dark {
            Color::WHITE.alpha(0.035)
        } else {
            Color::BLACK.alpha(0.025)
        };
        for ring_i in (1..=rings).rev() {
            let r = outer_r * (ring_i as f32 / rings as f32);
            let fill_band = self.alternating_rings && ring_i % 2 == 0;
            match active_grid {
                RadarGridShape::Polygon => {
                    let pts: Vec<[f32; 2]> = (0..n_axes)
                        .map(|i| {
                            let a = angle_at(i);
                            [cx_p + a.cos() * r, cy_p + a.sin() * r]
                        })
                        .collect();
                    if fill_band {
                        shape = shape.fill(pts.clone(), web_band_fill);
                    }
                    shape = shape.stroke_with(pts, true, 1.0, LineCap::Butt, theme.color_split);
                }
                RadarGridShape::Circle => {
                    if fill_band {
                        shape = paint_disc(shape, cx_p, cy_p, r, web_band_fill);
                    }
                    shape = paint_ring_stroke(shape, cx_p, cy_p, r, 1.0, theme.color_split);
                }
            }
        }

        // Spokes
        let hover_axis = ui.hover_axis.filter(|&i| i < n_axes);
        for i in 0..n_axes {
            let a = angle_at(i);
            let is_hov = hover_axis == Some(i);
            shape = shape.segment(
                [cx_p, cy_p],
                [cx_p + a.cos() * outer_r, cy_p + a.sin() * outer_r],
                if is_hov { 1.5 } else { 1.0 },
                LineCap::Butt,
                if is_hov {
                    scale_alpha(theme.primary.base, 0.78)
                } else {
                    theme.color_split
                },
            );
        }

        // Threshold-ring annotations (`LineY`)
        let mut ring_badges: Vec<(f32, String, Color)> = Vec::new();
        for ann in &self.annotations {
            if let ChartAnnotation::LineY {
                value,
                label,
                color,
                dashed,
            } = ann
                && value.is_finite()
                && *value > 0.0
            {
                let r = outer_r * (*value / max_v).clamp(0.0, 1.0) as f32;
                let rc = color.unwrap_or(theme.warning.base);
                let segs = 36usize;
                let pts: Vec<[f32; 2]> = (0..=segs)
                    .map(|k| {
                        let a = -FRAC_PI_2 + TAU * (k as f32 / segs as f32);
                        [cx_p + a.cos() * r, cy_p + a.sin() * r]
                    })
                    .collect();
                if *dashed {
                    for win in pts.windows(2) {
                        shape = paint_dashed_segment(shape, win[0], win[1], 1.4, [4.0, 3.0], rc);
                    }
                } else {
                    shape = shape.stroke(pts, 1.4, rc);
                }
                if let Some(lbl) = label
                    && !lbl.is_empty()
                {
                    ring_badges.push((cy_p - r - 8.0, lbl.clone(), rc));
                }
            }
        }

        // Series polygons + crisp white-centered vertex hover halos (`r = 7.5px` halo + `4.5px` dot + `2px` ring)
        for &(_, s, c) in &vis_series {
            let is_foc = focused == Some(s.id.as_str());
            let is_sel_series = ui.selected_keys.iter().any(|k| k.starts_with(&format!("{}:", s.id)));
            let effective_hl = if focused.is_some() {
                HighlightMode::ByColor
            } else {
                hl_mode
            };
            let tok = resolve_state_token(
                is_sel_series,
                has_sel,
                is_foc,
                focused.is_some(),
                effective_hl,
            );
            let op = tok.opacity(&state_style);
            let stroke_boost = if is_sel_series {
                1.4
            } else if is_foc {
                state_style.active_stroke_boost
            } else {
                0.0
            };
            let pts: Vec<[f32; 2]> = (0..n_axes)
                .map(|i| {
                    let v = s.values.get(i).copied().unwrap_or(0.0).max(0.0);
                    let r = outer_r * (v / max_v).clamp(0.0, 1.0) as f32;
                    let a = angle_at(i);
                    [cx_p + a.cos() * r, cy_p + a.sin() * r]
                })
                .collect();
            if self.radial_area {
                let half_sector = (TAU / n_axes as f32) * 0.46;
                for i in 0..n_axes {
                    let v = s.values.get(i).copied().unwrap_or(0.0).max(0.0);
                    let r = outer_r * (v / max_v).clamp(0.0, 1.0) as f32;
                    if r < 1.0 {
                        continue;
                    }
                    let a = angle_at(i);
                    let fa = if is_foc || is_sel_series || hover_axis == Some(i) {
                        0.48
                    } else {
                        0.32
                    };
                    shape = paint_annular_sector(
                        shape,
                        [cx_p, cy_p],
                        0.0,
                        r,
                        a - half_sector,
                        a + half_sector,
                        scale_alpha(c, fa * op),
                    );
                }
            } else {
                let curve_pts = if self.smooth {
                    closed_catmull_rom_points(&pts, 12)
                } else {
                    pts.clone()
                };
                if self.show_area {
                    let fa = if is_foc || is_sel_series { 0.30 } else { 0.16 };
                    shape = shape.fill(curve_pts.clone(), scale_alpha(c, fa * op));
                }
                shape = shape.stroke_with(
                    curve_pts,
                    true,
                    2.0 + stroke_boost,
                    LineCap::Round,
                    scale_alpha(c, op),
                );
            }
            for (i, &[px, py]) in pts.iter().enumerate() {
                let skey = format!("{}:{i}", s.id);
                let pt_sel = ui.selected_keys.contains(&skey);
                let is_axis_hov = hover_axis == Some(i);
                if pt_sel || is_axis_hov {
                    let dot_r = if pt_sel { 5.0 } else { 4.5 };
                    shape = paint_disc(shape, px, py, 7.5_f32.max(dot_r + 3.0), scale_alpha(c, 0.22));
                    shape = paint_disc(shape, px, py, dot_r + 2.0, bg);
                    shape = paint_disc(shape, px, py, dot_r, scale_alpha(c, if pt_sel { 1.0 } else { op }));
                } else {
                    shape = paint_disc(shape, px, py, 2.9, scale_alpha(c, op));
                    shape = paint_disc(shape, px, py, 1.3, bg);
                }
            }
        }

        let (st_mv, sc_mv, k_mv) = (store.clone(), scope.clone(), self.key.clone());
        let (st_ex, sc_ex, k_ex) = (store.clone(), scope.clone(), self.key.clone());
        let (st_dn, sc_dn, k_dn) = (store.clone(), scope.clone(), self.key.clone());
        let enable_select = self.interaction.element_select;
        let multi = self.interaction.multi_select;
        let on_sel = self.on_select.clone();
        let on_hov_mv = self.on_hover.clone();
        let pick_ind = self.indicators.clone();
        let pick_ind_mv = self.indicators.clone();
        let pick_series: Vec<(String, Vec<f64>)> = vis_series
            .iter()
            .map(|&(_, s, _)| (s.id.clone(), s.values.clone()))
            .collect();

        let mut visual_layer = el()
            .key(format!("{}/visual", self.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert()
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert()
                    .shape(shape),
            );

        // Clean radial value ring labels along the top spoke (transparent backdrop + per-glyph halo).
        let tick_halo = scale_alpha(bg, 0.78);
        for ring_i in 1..=rings {
            let r = outer_r * (ring_i as f32 / rings as f32);
            let val = max_v * (ring_i as f64 / rings as f64);
            let dec = if max_v <= 10.0 { 1 } else { 0 };
            visual_layer = visual_layer.child(
                el().key(format!("{}/tick-{ring_i}", self.key))
                    .pin(
                        Some(cx_p + 5.0),
                        Some((cy_p - r - 6.0).clamp(2.0, (canvas_h - 14.0).max(2.0))),
                        None,
                        None,
                    )
                    .h(12.0)
                    .inert()
                    .center_y()
                    .child(
                        text(format_chart_number(val, dec))
                            .font(theme.font_tabular(8.5).lh(10.5))
                            .color(sec_fg)
                            .text_stroke(0.8, tick_halo),
                    ),
            );
        }

        for (ri, (ry, rlbl, rc)) in ring_badges.into_iter().enumerate() {
            let fg = ensure_chart_aa_contrast(rc, bg, theme.dark);
            visual_layer = visual_layer.child(
                el().key(format!("{}/th-{ri}", self.key))
                    .pin(Some(cx_p + 28.0), Some(ry.clamp(4.0, (canvas_h - 20.0).max(4.0))), None, None)
                    .px(4.0)
                    .h(14.0)
                    .radius(3.0)
                    .fill(bg)
                    .border(1.0, scale_alpha(rc, 0.55))
                    .inert()
                    .center()
                    .child(text(rlbl).font(theme.font_tabular(9.0).lh(11.0)).color(fg)),
            );
        }

        // Perimeter indicator labels
        for (i, lbl) in self.indicators.iter().enumerate() {
            let a = angle_at(i);
            let lx = cx_p + a.cos() * (outer_r + 18.0) - 34.0;
            let ly = cy_p + a.sin() * (outer_r + 18.0) - 8.0;
            let is_hov = hover_axis == Some(i);
            visual_layer = visual_layer.child(
                el().pin(
                    Some(lx.clamp(2.0, (canvas_w - 70.0).max(2.0))),
                    Some(ly.clamp(2.0, (canvas_h - 18.0).max(2.0))),
                    None,
                    None,
                )
                .w(68.0)
                .h(16.0)
                .center()
                .inert()
                .child(
                    text(lbl.clone())
                        .font(theme.font_tabular(10.5).lh(13.0))
                        .color(if is_hov {
                            ensure_chart_aa_contrast(theme.primary.text, bg, theme.dark)
                        } else {
                            sec_fg
                        })
                        .truncate(),
                ),
            );
        }

        let plot_clipped = el()
            .key(format!("{}/plot", self.key))
            .size(canvas_w, canvas_h)
            .shrink_by(0.0)
            .clip_rounded(0.0)
            .role("img")
            .label(self.title.clone().unwrap_or_else(|| self.key.clone()))
            .cursor(Cursor::Pointer)
            .on_pointer_move_local_handler(PointerHandler::from_erased(
                move |sa, ev: PointerEvent, tx| {
                    let dx = ev.x - ev.w * 0.5;
                    let dy = ev.y - ev.h * 0.5;
                    let dist = (dx * dx + dy * dy).sqrt();
                    let next = if dist <= outer_r + 22.0 && dist >= 4.0 {
                        let mut ang = dy.atan2(dx) + FRAC_PI_2;
                        if ang < 0.0 {
                            ang += TAU;
                        }
                        let sector = TAU / n_axes as f32;
                        Some(((ang + sector * 0.5) / sector).floor() as usize % n_axes)
                    } else {
                        None
                    };
                    let cur = st_mv
                        .get::<RadarUiState>(&sc_mv, &k_mv)
                        .unwrap_or_default();
                    let changed = cur.hover_axis != next;
                    let moved = next.is_some()
                        && ((ev.x - cur.hover_pos[0]).abs() > 2.0
                            || (ev.y - cur.hover_pos[1]).abs() > 2.0);
                    if changed || moved {
                        st_mv.update(&sc_mv, &k_mv, RadarUiState::default, |u| {
                            u.hover_axis = next;
                            u.hover_pos = [ev.x, ev.y];
                        });
                        if changed && let Some(ref cb) = on_hov_mv {
                            let ev_out = next.map(|ax| ChartHoverEvent {
                                chart_key: k_mv.clone(),
                                series_id: None,
                                category: pick_ind_mv.get(ax).cloned().unwrap_or_default(),
                                index: ax,
                                value: None,
                            });
                            cb(sa, ev_out, tx);
                        }
                    }
                },
            ))
            .on_drag_handler(DragHandler::from_erased(
                move |sa, d: &mut Drag, tx: &mut Tx| {
                    if !enable_select || d.phase != Phase::Down || pick_series.is_empty() {
                        return;
                    }
                    let dx = d.x - d.w * 0.5;
                    let dy = d.y - d.h * 0.5;
                    let dist = (dx * dx + dy * dy).sqrt();
                    if dist > outer_r + 22.0 || dist < 4.0 {
                        return;
                    }
                    let mut ang = dy.atan2(dx) + FRAC_PI_2;
                    if ang < 0.0 {
                        ang += TAU;
                    }
                    let sector = TAU / n_axes as f32;
                    let ax = ((ang + sector * 0.5) / sector).floor() as usize % n_axes;
                    let target_frac = (dist / outer_r).clamp(0.0, 1.0) as f64 * max_v;
                    let best = pick_series
                        .iter()
                        .min_by(|a, b| {
                            let va = a.1.get(ax).copied().unwrap_or(0.0);
                            let vb = b.1.get(ax).copied().unwrap_or(0.0);
                            (va - target_frac).abs().total_cmp(&(vb - target_frac).abs())
                        });
                    if let Some((sid, vals)) = best {
                        let v = vals.get(ax).copied().unwrap_or(0.0);
                        let additive = d.press_mods.shift || d.press_mods.ctrl || d.press_mods.cmd;
                        let skey = format!("{sid}:{ax}");
                        st_dn.update(&sc_dn, &k_dn, RadarUiState::default, |u| {
                            toggle_selection_key(&mut u.selected_keys, skey, multi, additive);
                        });
                        if let Some(ref cb) = on_sel {
                            let cat = pick_ind.get(ax).cloned().unwrap_or_default();
                            cb(sa, ChartSelectEvent::new(sid.clone(), cat, ax, v), tx);
                        }
                    }
                },
            ))
            .on_hover_change_any(move |inside, _tx| {
                if !inside {
                    let cur = st_ex
                        .get::<RadarUiState>(&sc_ex, &k_ex)
                        .unwrap_or_default()
                        .hover_axis;
                    if cur.is_some() {
                        st_ex.update(&sc_ex, &k_ex, RadarUiState::default, |u| {
                            u.hover_axis = None;
                        });
                    }
                }
            })
            .child(enter.wrap_plot(&self.key, visual_layer));

        let tip_content = hover_axis.map(|hi| {
            let title = self
                .indicators
                .get(hi)
                .cloned()
                .unwrap_or_else(|| format!("#{}", hi + 1));
            let rows: Vec<ChartTooltipRow> = vis_series
                .iter()
                .filter_map(|&(_, s, c)| {
                    s.values.get(hi).map(|&v| {
                        ChartTooltipRow::new(
                            s.label.clone(),
                            format_chart_number(v, self.decimals),
                            Some(c),
                        )
                    })
                })
                .collect();
            let anchor = if ui.hover_pos[0] > 0.5 || ui.hover_pos[1] > 0.5 {
                ui.hover_pos
            } else {
                let a = angle_at(hi);
                [cx_p + a.cos() * outer_r * 0.5, cy_p + a.sin() * outer_r * 0.5]
            };
            (title, rows, anchor)
        });
        let tip = render_gliding_tooltip_placed(cx, &self.key, tip_content, [canvas_w, canvas_h]);
        let tip = self.parts.apply_part(RadarPart::Tooltip, tip, theme);
        let plot_host = el()
            .size(canvas_w, canvas_h)
            .shrink_by(0.0)
            .child(plot_clipped)
            .child(tip);

        let plot = self.parts.apply_part(RadarPart::Plot, plot_host, theme);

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
        if self.show_grid_toggle {
            let mut g_row = row().gap(4.0).center_y();
            for (gs, lbl) in [
                (RadarGridShape::Polygon, loc.grid_polygon.as_str()),
                (RadarGridShape::Circle, loc.grid_circle.as_str()),
            ] {
                let (st_g, sc_g, k_g) = (store.clone(), scope.clone(), self.key.clone());
                g_row = g_row.child(build_chip_button(
                    format!("{}/grid-{gs:?}", self.key),
                    lbl,
                    active_grid == gs,
                    theme,
                    TxHandler::from_erased(move |_, _| {
                        if !ctrl_grid {
                            st_g.update(&sc_g, &k_g, RadarUiState::default, |u| {
                                u.grid_override = Some(gs);
                            });
                        }
                    }),
                ));
            }
            header = header.child(g_row);
        }
        let header = self.parts.apply_part(RadarPart::Header, header, theme);

        let legend_el = if self.show_legend && !self.series.is_empty() {
            let entries: Vec<ChartLegendEntry> = self
                .series
                .iter()
                .enumerate()
                .map(|(i, s)| ChartLegendEntry {
                    id: s.id.clone(),
                    label: s.label.clone(),
                    color: s.color.unwrap_or(palette[i % palette.len()]),
                    visible: ui.legend.is_visible(&s.id, s.visible),
                    focused: focused == Some(s.id.as_str()),
                    dimmed: focused.is_some() && focused != Some(s.id.as_str()),
                    suffix: None,
                    marker: LegendMarkerKind::Circle,
                })
                .collect();
            let (st_t, sc_t, k_t) = (store.clone(), scope.clone(), self.key.clone());
            let (st_d, sc_d, k_d) = (store.clone(), scope.clone(), self.key.clone());
            let (st_h, sc_h, k_h) = (store, scope, self.key.clone());
            let legend = build_positioned_legend(
                &self.key,
                entries,
                self.legend_position,
                ui.legend.solo_id.as_deref(),
                theme,
                Rc::new(move |_, id, shift, tx| {
                    st_t.update(&sc_t, &k_t, RadarUiState::default, |u| {
                        u.legend.toggle_click(&id, shift, tx.t);
                    });
                }),
                Rc::new(move |_, id, tx| {
                    st_d.update(&sc_d, &k_d, RadarUiState::default, |u| {
                        u.legend.toggle_double_click(&id, tx.t);
                    });
                }),
                Rc::new(move |next_hov| {
                    let cur = st_h
                        .get::<RadarUiState>(&sc_h, &k_h)
                        .unwrap_or_default();
                    if cur.legend.hovered_id != next_hov {
                        st_h.update(&sc_h, &k_h, RadarUiState::default, |u| {
                            u.legend.set_hover(next_hov);
                        });
                    }
                }),
            );
            Some(self.parts.apply_part(RadarPart::Legend, legend, theme))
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
                row().w_full().center().child(plot),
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
    fn builds_radar_with_threshold_ring_and_positions() {
        let ind = vec!["A", "B", "C", "D", "E"].into_iter().map(String::from).collect::<Vec<_>>();
        let ser = vec![RadarSeries::new("s1", "Alpha", vec![80.0, 65.0, 90.0, 72.0, 88.0])];
        let smooth_pts = closed_catmull_rom_points(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]], 8);
        assert_eq!(smooth_pts.len(), 32);
        assert!(smooth_pts.iter().all(|p| p[0].is_finite() && p[1].is_finite()));
        for theme in [AntTheme::light(), AntTheme::dark()] {
            let cx = UiCtx::standalone(&theme);
            let _ = RadarChart::new("rd-t", ind.clone(), ser.clone())
                .annotation(ChartAnnotation::line_y_labeled(75.0, "Target"))
                .element_select(true)
                .legend_position(ChartLegendPosition::Left)
                .build(&cx);
            let _ = RadarChart::new("rd-sm", ind.clone(), ser.clone())
                .alternating_rings(false)
                .smooth(true)
                .build(&cx);
            let _ = RadarChart::new("rd-ra", ind.clone(), ser.clone())
                .radial_area(true)
                .grid_shape(RadarGridShape::Circle)
                .build(&cx);
        }
    }
}
