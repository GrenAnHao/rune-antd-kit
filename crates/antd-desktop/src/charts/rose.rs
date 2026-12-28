//! Nightingale Rose chart ([`RoseChart`]): equal-angle unequal-radius polar wedges supporting
//! grouped & stacked multi-series layouts, crisp 1px background separators, legend toggle & focus,
//! and polar hover tooltip. Strict `0-FPS` idle.

use std::collections::HashSet;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use rune::{Color, El, PointerEvent, PointerHandler, Shape, TxHandler, col, el, row, text};

use super::common::{
    ChartLegendEntry, ChartTooltipRow, LegendMarkerKind, build_chip_button,
    build_interactive_legend, build_tooltip_card, paint_ring_stroke, update_hover_series,
};
use super::theme::{
    chart_palette_10, chart_surface, ensure_chart_aa_contrast, format_chart_number,
};
use crate::locale::DesktopLocale;

/// Multi-series layout mode for [`RoseChart`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RoseLayoutMode {
    #[default]
    Grouped,
    Stacked,
}

/// One radial series plotted by [`RoseChart`].
#[derive(Clone, Debug)]
pub struct RoseSeries {
    pub id: String,
    pub label: String,
    pub values: Vec<f64>,
    pub color: Option<Color>,
    pub visible: bool,
}

impl RoseSeries {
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
}

#[derive(Clone, Debug, Default)]
struct RoseUiState {
    hidden_ids: HashSet<String>,
    hovered_series_id: Option<String>,
    mode_override: Option<RoseLayoutMode>,
    hover_cat: Option<usize>,
}

/// Semantic sub-parts exposed by [`RoseChart`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RosePart {
    Root,
    Header,
    Plot,
    Tooltip,
    Legend,
}

fn sector_polygon(
    cx: f32,
    cy: f32,
    r0: f32,
    r1: f32,
    a0: f32,
    a1: f32,
) -> Vec<[f32; 2]> {
    let steps = (((a1 - a0).abs() / 0.12).ceil() as usize).clamp(4, 24);
    let mut pts = Vec::with_capacity(if r0 > 0.5 { steps * 2 + 2 } else { steps + 2 });
    if r0 <= 0.5 {
        pts.push([cx, cy]);
        for i in 0..=steps {
            let a = a0 + (a1 - a0) * (i as f32 / steps as f32);
            pts.push([cx + a.cos() * r1, cy + a.sin() * r1]);
        }
    } else {
        for i in 0..=steps {
            let a = a0 + (a1 - a0) * (i as f32 / steps as f32);
            pts.push([cx + a.cos() * r1, cy + a.sin() * r1]);
        }
        for i in (0..=steps).rev() {
            let a = a0 + (a1 - a0) * (i as f32 / steps as f32);
            pts.push([cx + a.cos() * r0, cy + a.sin() * r0]);
        }
    }
    pts
}

/// Nightingale Rose polar chart (`@ant-design/plots` `Rose`) with grouped/stacked support.
pub struct RoseChart {
    key: String,
    title: Option<String>,
    categories: Vec<String>,
    series: Vec<RoseSeries>,
    size: f32,
    inner_ratio: f32,
    mode: Option<RoseLayoutMode>,
    default_mode: RoseLayoutMode,
    show_mode_toggle: bool,
    show_legend: bool,
    decimals: usize,
    parts: PartModifiers<RosePart>,
}

impl RoseChart {
    pub fn new(key: impl Into<String>, categories: Vec<String>, series: Vec<RoseSeries>) -> Self {
        Self {
            key: key.into(),
            title: None,
            categories,
            series,
            size: 224.0,
            inner_ratio: 0.18,
            mode: None,
            default_mode: RoseLayoutMode::Grouped,
            show_mode_toggle: false,
            show_legend: true,
            decimals: 0,
            parts: PartModifiers::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size.clamp(140.0, 380.0);
        self
    }

    pub fn inner_ratio(mut self, ratio: f32) -> Self {
        self.inner_ratio = ratio.clamp(0.0, 0.5);
        self
    }

    pub fn mode(mut self, mode: RoseLayoutMode) -> Self {
        self.mode = Some(mode);
        self
    }

    pub fn default_mode(mut self, mode: RoseLayoutMode) -> Self {
        self.default_mode = mode;
        self
    }

    pub fn show_mode_toggle(mut self, show: bool) -> Self {
        self.show_mode_toggle = show;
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

    pub fn parts(mut self, parts: PartModifiers<RosePart>) -> Self {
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
            .get::<RoseUiState>(&scope, &self.key)
            .unwrap_or_default();

        let bg = chart_surface(theme);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);
        let ctrl_mode = self.mode.is_some();
        let active_mode = self
            .mode
            .unwrap_or_else(|| ui.mode_override.unwrap_or(self.default_mode));
        let focused = ui.hovered_series_id.as_deref();

        let n_cats = self.categories.len().max(1);
        let vis_series: Vec<(usize, &RoseSeries, Color)> = self
            .series
            .iter()
            .enumerate()
            .filter(|(_, s)| s.visible && !ui.hidden_ids.contains(&s.id))
            .map(|(i, s)| (i, s, s.color.unwrap_or(palette[i % palette.len()])))
            .collect();
        let single_series = self.series.len() == 1;

        let max_v = match active_mode {
            RoseLayoutMode::Grouped => vis_series
                .iter()
                .flat_map(|(_, s, _)| s.values.iter().copied())
                .filter(|v| v.is_finite())
                .fold(0.0_f64, f64::max)
                .max(1.0),
            RoseLayoutMode::Stacked => (0..n_cats)
                .map(|ci| {
                    vis_series
                        .iter()
                        .filter_map(|(_, s, _)| s.values.get(ci).copied())
                        .filter(|v| v.is_finite() && *v > 0.0)
                        .sum::<f64>()
                })
                .fold(0.0_f64, f64::max)
                .max(1.0),
        };

        let pad = 32.0_f32;
        let canvas_sz = self.size + pad * 2.0;
        let center = canvas_sz * 0.5;
        let outer_r = self.size * 0.46;
        let inner_r = outer_r * self.inner_ratio;
        let cat_sweep = TAU / n_cats as f32;
        let hover_cat = ui.hover_cat.filter(|&i| i < n_cats);

        let mut shape = Shape::with_capacity(28).view_box(canvas_sz, canvas_sz);
        for k in 1..=3 {
            let rr = inner_r + (outer_r - inner_r) * (k as f32 / 3.0);
            shape = paint_ring_stroke(shape, center, center, rr, 1.0, theme.color_split);
        }

        for ci in 0..n_cats {
            let a0 = -FRAC_PI_2 + ci as f32 * cat_sweep;
            let cat_dim = hover_cat.is_some() && hover_cat != Some(ci);
            match active_mode {
                RoseLayoutMode::Grouped => {
                    let ns = vis_series.len().max(1);
                    let sub_sweep = cat_sweep / ns as f32;
                    for (si, &(_, s, sc)) in vis_series.iter().enumerate() {
                        let v = s.values.get(ci).copied().unwrap_or(0.0).max(0.0);
                        let r1 = inner_r + (outer_r - inner_r) * ((v / max_v).clamp(0.0, 1.0) as f32);
                        let c = if single_series { palette[ci % palette.len()] } else { sc };
                        let s_dim = focused.is_some() && focused != Some(s.id.as_str());
                        let alpha = if cat_dim || s_dim { 0.30 } else { 0.92 };
                        let sa0 = a0 + si as f32 * sub_sweep;
                        let sa1 = sa0 + sub_sweep;
                        let poly = sector_polygon(center, center, inner_r, r1, sa0, sa1);
                        shape = shape.fill(poly.clone(), c.alpha(alpha));
                        shape = shape.stroke_with(poly, true, 1.0, rune::LineCap::Butt, bg);
                    }
                }
                RoseLayoutMode::Stacked => {
                    let mut acc = 0.0_f64;
                    for &(_, s, sc) in &vis_series {
                        let v = s.values.get(ci).copied().unwrap_or(0.0).max(0.0);
                        let r0 = inner_r + (outer_r - inner_r) * ((acc / max_v).clamp(0.0, 1.0) as f32);
                        acc += v;
                        let r1 = inner_r + (outer_r - inner_r) * ((acc / max_v).clamp(0.0, 1.0) as f32);
                        if r1 - r0 < 0.5 {
                            continue;
                        }
                        let c = if single_series { palette[ci % palette.len()] } else { sc };
                        let s_dim = focused.is_some() && focused != Some(s.id.as_str());
                        let alpha = if cat_dim || s_dim { 0.30 } else { 0.92 };
                        let poly = sector_polygon(center, center, r0, r1, a0, a0 + cat_sweep);
                        shape = shape.fill(poly.clone(), c.alpha(alpha));
                        shape = shape.stroke_with(poly, true, 1.0, rune::LineCap::Butt, bg);
                    }
                }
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
                    let r = (dx * dx + dy * dy).sqrt();
                    let next = if r >= inner_r && r <= outer_r + 14.0 {
                        let mut a = dy.atan2(dx) + FRAC_PI_2;
                        if a < 0.0 {
                            a += TAU;
                        }
                        Some(((a / cat_sweep).floor() as usize).min(n_cats - 1))
                    } else {
                        None
                    };
                    let cur = st_mv
                        .get::<RoseUiState>(&sc_mv, &k_mv)
                        .unwrap_or_default()
                        .hover_cat;
                    if cur != next {
                        st_mv.update(&sc_mv, &k_mv, RoseUiState::default, |u| {
                            u.hover_cat = next;
                        });
                    }
                },
            ))
            .on_hover_change_any(move |inside, _tx| {
                if !inside {
                    let cur = st_ex
                        .get::<RoseUiState>(&sc_ex, &k_ex)
                        .unwrap_or_default()
                        .hover_cat;
                    if cur.is_some() {
                        st_ex.update(&sc_ex, &k_ex, RoseUiState::default, |u| {
                            u.hover_cat = None;
                        });
                    }
                }
            })
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert()
                    .shape(shape),
            );

        for (ci, lbl) in self.categories.iter().enumerate() {
            let mid = -FRAC_PI_2 + (ci as f32 + 0.5) * cat_sweep;
            let lx = center + mid.cos() * (outer_r + 16.0) - 24.0;
            let ly = center + mid.sin() * (outer_r + 16.0) - 7.0;
            plot = plot.child(
                el().pin(
                    Some(lx.clamp(2.0, (canvas_sz - 50.0).max(2.0))),
                    Some(ly.clamp(2.0, (canvas_sz - 16.0).max(2.0))),
                    None,
                    None,
                )
                .w(48.0)
                .h(14.0)
                .center()
                .inert()
                .child(
                    text(lbl.clone())
                        .font(theme.font_tabular(9.5).lh(12.0))
                        .color(if hover_cat == Some(ci) {
                            theme.color_text
                        } else {
                            sec_fg
                        })
                        .truncate(),
                ),
            );
        }

        if let Some(hi) = hover_cat {
            let title = self
                .categories
                .get(hi)
                .cloned()
                .unwrap_or_else(|| format!("#{}", hi + 1));
            let rows: Vec<ChartTooltipRow> = vis_series
                .iter()
                .filter_map(|&(_, s, sc)| {
                    s.values.get(hi).map(|&v| {
                        let c = if single_series { palette[hi % palette.len()] } else { sc };
                        ChartTooltipRow::new(s.label.clone(), format_chart_number(v, self.decimals), Some(c))
                    })
                })
                .collect();
            let tip = build_tooltip_card(format!("{}/tooltip", self.key), title, rows, theme);
            let tip = self.parts.apply_part(RosePart::Tooltip, tip, theme);
            plot = plot.child(tip.pin(Some(6.0), Some(6.0), None, None));
        }

        let plot = self.parts.apply_part(RosePart::Plot, plot, theme);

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
        if self.show_mode_toggle && !single_series {
            let mut mr = row().gap(4.0).center_y();
            for (m, lbl) in [
                (RoseLayoutMode::Grouped, loc.mode_grouped.as_str()),
                (RoseLayoutMode::Stacked, loc.mode_stacked.as_str()),
            ] {
                let st_m = store.clone();
                let sc_m = scope.clone();
                let k_m = self.key.clone();
                mr = mr.child(build_chip_button(
                    format!("{}/mode-{m:?}", self.key),
                    lbl,
                    active_mode == m,
                    theme,
                    TxHandler::from_erased(move |_, _| {
                        if !ctrl_mode {
                            st_m.update(&sc_m, &k_m, RoseUiState::default, |u| {
                                u.mode_override = Some(m);
                            });
                        }
                    }),
                ));
            }
            header = header.child(mr);
        }
        let header = self.parts.apply_part(RosePart::Header, header, theme);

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

        if self.show_legend && !single_series {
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
                    marker: LegendMarkerKind::Square,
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
                    st_t.update(&sc_t, &k_t, RoseUiState::default, |u| {
                        if next_vis {
                            u.hidden_ids.remove(&id);
                        } else {
                            u.hidden_ids.insert(id);
                        }
                    });
                }),
                Rc::new(move |next_hov| {
                    update_hover_series::<RoseUiState>(
                        &st_h,
                        &sc_h,
                        &k_h,
                        next_hov,
                        |u| &u.hovered_series_id,
                        |u, v| u.hovered_series_id = v,
                    );
                }),
            );
            root = root.child(self.parts.apply_part(RosePart::Legend, legend, theme));
        }

        self.parts.apply_root(root, theme)
    }
}
