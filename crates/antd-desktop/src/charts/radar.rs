//! Multi-dimensional [`RadarChart`] (`@ant-design/plots` `Radar`) supporting polygon/circle
//! concentric grids, translucent area fills, interactive legend toggle & hover-focus, vertex
//! markers, and polar-axis hover tooltip. Strict `0-FPS` idle.

use std::collections::HashSet;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use rune::{Color, El, LineCap, PointerEvent, PointerHandler, Shape, TxHandler, col, el, row, text};

use super::common::{
    ChartLegendEntry, ChartTooltipRow, LegendMarkerKind, build_chip_button,
    build_interactive_legend, build_tooltip_card, paint_disc, paint_ring_stroke,
    update_hover_series,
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

#[derive(Clone, Debug, Default)]
struct RadarUiState {
    hidden_ids: HashSet<String>,
    hovered_series_id: Option<String>,
    grid_override: Option<RadarGridShape>,
    hover_axis: Option<usize>,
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

/// Multi-axis radar / spider chart with polygon/circle grid toggle and polar tooltip.
pub struct RadarChart {
    key: String,
    title: Option<String>,
    indicators: Vec<String>,
    series: Vec<RadarSeries>,
    max_value: Option<f64>,
    size: f32,
    grid_shape: Option<RadarGridShape>,
    default_grid_shape: RadarGridShape,
    show_grid_toggle: bool,
    show_area: bool,
    show_legend: bool,
    decimals: usize,
    parts: PartModifiers<RadarPart>,
}

impl RadarChart {
    pub fn new(key: impl Into<String>, indicators: Vec<String>, series: Vec<RadarSeries>) -> Self {
        Self {
            key: key.into(),
            title: None,
            indicators,
            series,
            max_value: None,
            size: 240.0,
            grid_shape: None,
            default_grid_shape: RadarGridShape::Polygon,
            show_grid_toggle: false,
            show_area: true,
            show_legend: true,
            decimals: 0,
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
        let ctrl_grid = self.grid_shape.is_some();
        let active_grid = self
            .grid_shape
            .unwrap_or_else(|| ui.grid_override.unwrap_or(self.default_grid_shape));
        let focused = ui.hovered_series_id.as_deref();

        let n_axes = self.indicators.len().max(3);
        let vis_series: Vec<(usize, &RadarSeries, Color)> = self
            .series
            .iter()
            .enumerate()
            .filter(|(_, s)| s.visible && !ui.hidden_ids.contains(&s.id))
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
            if m <= 0.0 { 100.0 } else { m * 1.1 }
        });

        let pad = 42.0_f32;
        let canvas_sz = self.size + pad * 2.0;
        let center = canvas_sz * 0.5;
        let outer_r = self.size * 0.44;
        let angle_at = |i: usize| -FRAC_PI_2 + TAU * (i as f32 / n_axes as f32);

        let mut shape = Shape::with_capacity(20).view_box(canvas_sz, canvas_sz);
        // 5 concentric grid rings
        let rings = 5usize;
        for ring_i in (1..=rings).rev() {
            let r = outer_r * (ring_i as f32 / rings as f32);
            let ring_fill = if ring_i % 2 == 0 {
                theme.color_fill_tertiary.alpha(0.38)
            } else {
                Color::TRANSPARENT
            };
            match active_grid {
                RadarGridShape::Polygon => {
                    let pts: Vec<[f32; 2]> = (0..n_axes)
                        .map(|i| {
                            let a = angle_at(i);
                            [center + a.cos() * r, center + a.sin() * r]
                        })
                        .collect();
                    if ring_fill.a > 0.01 {
                        shape = shape.fill(pts.clone(), ring_fill);
                    }
                    shape = shape.stroke_with(pts, true, 1.0, LineCap::Butt, theme.color_split);
                }
                RadarGridShape::Circle => {
                    if ring_fill.a > 0.01 {
                        shape = paint_disc(shape, center, center, r, ring_fill);
                    }
                    shape = paint_ring_stroke(shape, center, center, r, 1.0, theme.color_split);
                }
            }
        }

        // Spokes
        let hover_axis = ui.hover_axis.filter(|&i| i < n_axes);
        for i in 0..n_axes {
            let a = angle_at(i);
            let is_hov = hover_axis == Some(i);
            shape = shape.segment(
                [center, center],
                [center + a.cos() * outer_r, center + a.sin() * outer_r],
                if is_hov { 1.5 } else { 1.0 },
                LineCap::Butt,
                if is_hov {
                    theme.primary.base.alpha(0.75)
                } else {
                    theme.color_split
                },
            );
        }

        // Series polygons + dots
        for &(_, s, c) in &vis_series {
            let is_foc = focused == Some(s.id.as_str());
            let dimmed = focused.is_some() && !is_foc;
            let pts: Vec<[f32; 2]> = (0..n_axes)
                .map(|i| {
                    let v = s.values.get(i).copied().unwrap_or(0.0).max(0.0);
                    let r = outer_r * (v / max_v).clamp(0.0, 1.0) as f32;
                    let a = angle_at(i);
                    [center + a.cos() * r, center + a.sin() * r]
                })
                .collect();
            if self.show_area {
                shape = shape.fill(pts.clone(), c.alpha(if dimmed { 0.06 } else if is_foc { 0.30 } else { 0.18 }));
            }
            shape = shape.stroke_with(
                pts.clone(),
                true,
                if is_foc { 2.8 } else { 2.0 },
                LineCap::Round,
                c.alpha(if dimmed { 0.25 } else { 1.0 }),
            );
            for (i, &[px, py]) in pts.iter().enumerate() {
                let dr = if hover_axis == Some(i) { 4.5 } else { 2.8 };
                shape = paint_disc(shape, px, py, dr, c.alpha(if dimmed { 0.28 } else { 1.0 }));
                shape = paint_disc(shape, px, py, (dr - 1.5).max(1.0), bg);
            }
        }

        let st_mv = store.clone();
        let sc_mv = scope.clone();
        let k_mv = self.key.clone();
        let st_ex = store.clone();
        let sc_ex = scope.clone();
        let k_ex = self.key.clone();

        let mut plot = el()
            .key(format!("{}/plot", self.key))
            .size(canvas_sz, canvas_sz)
            .shrink_by(0.0)
            .role("img")
            .label(self.title.clone().unwrap_or_else(|| self.key.clone()))
            .on_pointer_move_local_handler(PointerHandler::from_erased(
                move |_, ev: PointerEvent, _tx| {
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
                        .unwrap_or_default()
                        .hover_axis;
                    if cur != next {
                        st_mv.update(&sc_mv, &k_mv, RadarUiState::default, |u| {
                            u.hover_axis = next;
                        });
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
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert()
                    .shape(shape),
            );

        // Perimeter indicator labels
        for (i, lbl) in self.indicators.iter().enumerate() {
            let a = angle_at(i);
            let lx = center + a.cos() * (outer_r + 20.0) - 34.0;
            let ly = center + a.sin() * (outer_r + 20.0) - 8.0;
            let is_hov = hover_axis == Some(i);
            plot = plot.child(
                el().pin(
                    Some(lx.clamp(2.0, (canvas_sz - 70.0).max(2.0))),
                    Some(ly.clamp(2.0, (canvas_sz - 18.0).max(2.0))),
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

        if let Some(hi) = hover_axis {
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
            let tip = build_tooltip_card(format!("{}/tooltip", self.key), title, rows, theme);
            let tip = self.parts.apply_part(RadarPart::Tooltip, tip, theme);
            plot = plot.child(tip.pin(Some(8.0), Some(8.0), None, None));
        }

        let plot = self.parts.apply_part(RadarPart::Plot, plot, theme);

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
                let st_g = store.clone();
                let sc_g = scope.clone();
                let k_g = self.key.clone();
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

        let mut root = col()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .padding(14.0)
            .gap(8.0)
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary)
            .child(header)
            .child(row().w_full().center().child(plot));

        if self.show_legend && !self.series.is_empty() {
            let entries: Vec<ChartLegendEntry> = self
                .series
                .iter()
                .enumerate()
                .map(|(i, s)| ChartLegendEntry {
                    id: s.id.clone(),
                    label: s.label.clone(),
                    color: s.color.unwrap_or(palette[i % palette.len()]),
                    visible: s.visible && !ui.hidden_ids.contains(&s.id),
                    focused: focused == Some(s.id.as_str()),
                    dimmed: focused.is_some() && focused != Some(s.id.as_str()),
                    suffix: None,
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
                    st_t.update(&sc_t, &k_t, RadarUiState::default, |u| {
                        if next_vis {
                            u.hidden_ids.remove(&id);
                        } else {
                            u.hidden_ids.insert(id);
                        }
                    });
                }),
                Rc::new(move |next_hov| {
                    update_hover_series::<RadarUiState>(
                        &st_h,
                        &sc_h,
                        &k_h,
                        next_hov,
                        |u| &u.hovered_series_id,
                        |u, v| u.hovered_series_id = v,
                    );
                }),
            );
            root = root.child(self.parts.apply_part(RadarPart::Legend, legend, theme));
        }

        self.parts.apply_root(root, theme)
    }
}
