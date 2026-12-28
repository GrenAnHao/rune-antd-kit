//! Sankey flow diagram ([`SankeyChart`]) with cycle-safe topological layer layout, proportional
//! cubic Bezier ribbon bands, hover node/link path highlighting & dimming, and flow tooltips.
//! Strict `0-FPS` idle.

use std::collections::{HashMap, HashSet};

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use rune::{Color, Cursor, El, Shape, TextStyle, col, el, row, text};

use super::common::{ChartTooltipRow, build_tooltip_card, sample_cubic_points};
use super::theme::{chart_palette_10, chart_surface, ensure_chart_aa_contrast, format_chart_number};
use crate::locale::DesktopLocale;

/// One node in [`SankeyChart`].
#[derive(Clone, Debug)]
pub struct SankeyNode {
    pub id: String,
    pub label: String,
    pub color: Option<Color>,
}

impl SankeyNode {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            color: None,
        }
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

/// One directed weighted flow edge in [`SankeyChart`].
#[derive(Clone, Debug)]
pub struct SankeyLink {
    pub source: String,
    pub target: String,
    pub value: f64,
}

impl SankeyLink {
    pub fn new(source: impl Into<String>, target: impl Into<String>, value: f64) -> Self {
        Self {
            source: source.into(),
            target: target.into(),
            value: value.max(0.0),
        }
    }
}

#[derive(Clone, Debug)]
struct SankeyUiState {
    hover_node: Option<String>,
    measured_w: f32,
}

impl Default for SankeyUiState {
    fn default() -> Self {
        Self {
            hover_node: None,
            measured_w: 580.0,
        }
    }
}

/// Semantic sub-parts exposed by [`SankeyChart`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SankeyPart {
    Root,
    Header,
    Plot,
    Tooltip,
}

/// Layered Sankey flow diagram (`@ant-design/plots` `Sankey`) with proportional Bezier ribbons.
pub struct SankeyChart {
    key: String,
    title: Option<String>,
    nodes: Vec<SankeyNode>,
    links: Vec<SankeyLink>,
    height: f32,
    unit: String,
    decimals: usize,
    parts: PartModifiers<SankeyPart>,
}

impl SankeyChart {
    pub fn new(key: impl Into<String>, nodes: Vec<SankeyNode>, links: Vec<SankeyLink>) -> Self {
        Self {
            key: key.into(),
            title: None,
            nodes,
            links,
            height: 260.0,
            unit: String::new(),
            decimals: 0,
            parts: PartModifiers::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(160.0);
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

    pub fn parts(mut self, parts: PartModifiers<SankeyPart>) -> Self {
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
            .get::<SankeyUiState>(&scope, &self.key)
            .unwrap_or_default();

        let bg = chart_surface(theme);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);

        let n_nodes = self.nodes.len();
        let idx_by_id: HashMap<&str, usize> = self
            .nodes
            .iter()
            .enumerate()
            .map(|(i, n)| (n.id.as_str(), i))
            .collect();

        let mut in_sum = vec![0.0_f64; n_nodes];
        let mut out_sum = vec![0.0_f64; n_nodes];
        let mut valid_links: Vec<(usize, usize, f64)> = Vec::new();
        for l in &self.links {
            if l.value <= 0.0 || !l.value.is_finite() {
                continue;
            }
            if let (Some(&s), Some(&t)) = (idx_by_id.get(l.source.as_str()), idx_by_id.get(l.target.as_str()))
                && s != t
            {
                out_sum[s] += l.value;
                in_sum[t] += l.value;
                valid_links.push((s, t, l.value));
            }
        }
        let node_val: Vec<f64> = (0..n_nodes)
            .map(|i| in_sum[i].max(out_sum[i]).max(1.0))
            .collect();

        // Cycle-safe longest-path layer assignment
        let mut layer = vec![0usize; n_nodes];
        for _ in 0..n_nodes {
            let mut changed = false;
            for &(s, t, _) in &valid_links {
                if layer[t] <= layer[s] && layer[s] + 1 < n_nodes {
                    layer[t] = layer[s] + 1;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        let max_layer = layer.iter().copied().max().unwrap_or(0);
        let mut columns: Vec<Vec<usize>> = vec![Vec::new(); max_layer + 1];
        for (i, &l) in layer.iter().enumerate() {
            columns[l].push(i);
        }

        let plot_w = if ui.measured_w > 140.0 {
            ui.measured_w
        } else {
            580.0
        };
        let plot_h = self.height;
        let node_w = 14.0_f32;
        let pad_x = 12.0_f32;
        let pad_y = 14.0_f32;
        let node_gap = 12.0_f32;
        let inner_h = (plot_h - pad_y * 2.0).max(60.0);

        let col_x = |l: usize| -> f32 {
            if max_layer == 0 {
                pad_x
            } else {
                pad_x + (plot_w - pad_x * 2.0 - node_w) * (l as f32 / max_layer as f32)
            }
        };

        // Choose common vertical value-to-pixel scale fitting the densest column
        let mut px_per_val = f64::INFINITY;
        for col_nodes in &columns {
            if col_nodes.is_empty() {
                continue;
            }
            let sum_v: f64 = col_nodes.iter().map(|&i| node_val[i]).sum();
            let avail = (inner_h - node_gap * (col_nodes.len().saturating_sub(1) as f32)).max(24.0) as f64;
            px_per_val = px_per_val.min(avail / sum_v.max(1e-9));
        }
        if !px_per_val.is_finite() {
            px_per_val = 1.0;
        }

        let mut node_rect = vec![[0.0_f32; 4]; n_nodes];
        for (l, col_nodes) in columns.iter().enumerate() {
            let tot_h: f32 = col_nodes
                .iter()
                .map(|&i| (node_val[i] * px_per_val) as f32)
                .sum::<f32>()
                + node_gap * (col_nodes.len().saturating_sub(1) as f32);
            let mut y = pad_y + ((inner_h - tot_h) * 0.5).max(0.0);
            let x = col_x(l);
            for &i in col_nodes {
                let h = ((node_val[i] * px_per_val) as f32).max(6.0);
                node_rect[i] = [x, y, node_w, h];
                y += h + node_gap;
            }
        }

        // Compute connected set when a node is hovered
        let hover_idx = ui
            .hover_node
            .as_deref()
            .and_then(|id| idx_by_id.get(id).copied());
        let mut related_nodes: HashSet<usize> = HashSet::new();
        if let Some(hi) = hover_idx {
            related_nodes.insert(hi);
            for &(s, t, _) in &valid_links {
                if s == hi || t == hi {
                    related_nodes.insert(s);
                    related_nodes.insert(t);
                }
            }
        }

        // Paint cubic Bezier ribbons
        let mut out_off = vec![0.0_f32; n_nodes];
        let mut in_off = vec![0.0_f32; n_nodes];
        let mut shape = Shape::with_capacity(valid_links.len()).view_box(plot_w, plot_h);
        for &(s, t, val) in &valid_links {
            let thick = ((val * px_per_val) as f32).max(2.0);
            let sr = node_rect[s];
            let tr = node_rect[t];
            let x0 = sr[0] + sr[2];
            let y0_top = sr[1] + out_off[s];
            let y0_bot = y0_top + thick;
            out_off[s] += thick;

            let x1 = tr[0];
            let y1_top = tr[1] + in_off[t];
            let y1_bot = y1_top + thick;
            in_off[t] += thick;

            let mx = (x0 + x1) * 0.5;
            let top_curve = sample_cubic_points([x0, y0_top], [mx, y0_top], [mx, y1_top], [x1, y1_top], 16);
            let bot_curve = sample_cubic_points([x1, y1_bot], [mx, y1_bot], [mx, y0_bot], [x0, y0_bot], 16);
            let mut poly = Vec::with_capacity(top_curve.len() + bot_curve.len());
            poly.extend_from_slice(&top_curve);
            poly.extend_from_slice(&bot_curve);

            let sc = self.nodes[s].color.unwrap_or(palette[s % palette.len()]);
            let alpha = match hover_idx {
                Some(hi) if s == hi || t == hi => 0.68,
                Some(_) => 0.10,
                None => 0.36,
            };
            shape = shape.fill(poly, sc.alpha(alpha));
        }

        let st_lay = store.clone();
        let sc_lay = scope.clone();
        let k_lay = self.key.clone();

        let mut inner_stage = el()
            .key(format!("{}/stage", self.key))
            .size(plot_w, plot_h)
            .shrink_by(0.0)
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert()
                    .shape(shape),
            );

        // Node rectangles + crisp AA labels (share `inner_stage` so ribbons & nodes never detach)
        for (i, n) in self.nodes.iter().enumerate() {
            let [nx, ny, nw, nh] = node_rect[i];
            let nc = n.color.unwrap_or(palette[i % palette.len()]);
            let is_hov = hover_idx == Some(i);
            let dimmed = hover_idx.is_some() && !related_nodes.contains(&i);
            let nid = n.id.clone();
            let nid_h = n.id.clone();
            let st_h = store.clone();
            let sc_h = scope.clone();
            let k_h = self.key.clone();

            inner_stage = inner_stage.child(
                el().key(format!("{}/node-{nid}", self.key))
                    .role("button")
                    .label(format!(
                        "{}: {}{}",
                        n.label,
                        format_chart_number(node_val[i], self.decimals),
                        self.unit
                    ))
                    .pin(Some(nx), Some(ny), None, None)
                    .size(nw, nh)
                    .radius(3.0)
                    .fill(nc.alpha(if dimmed { 0.32 } else { 1.0 }))
                    .border(
                        if is_hov { 2.0 } else { 0.0 },
                        if is_hov { theme.color_text } else { Color::TRANSPARENT },
                    )
                    .cursor(Cursor::Pointer)
                    .focusable(true)
                    .keyboard_focus_only()
                    .on_hover_change_any(move |inside, _| {
                        let cur = st_h
                            .get::<SankeyUiState>(&sc_h, &k_h)
                            .unwrap_or_default()
                            .hover_node;
                        if inside && cur.as_deref() != Some(nid_h.as_str()) {
                            st_h.update(&sc_h, &k_h, SankeyUiState::default, |u| {
                                u.hover_node = Some(nid_h.clone());
                            });
                        } else if !inside && cur.as_deref() == Some(nid_h.as_str()) {
                            st_h.update(&sc_h, &k_h, SankeyUiState::default, |u| {
                                u.hover_node = None;
                            });
                        }
                    }),
            );

            let put_left = layer[i] == max_layer && max_layer > 0;
            let lbl_w = 74.0_f32;
            let lx = if put_left {
                (nx - lbl_w - 4.0).max(2.0)
            } else {
                (nx + nw + 4.0).min((plot_w - lbl_w - 2.0).max(2.0))
            };
            let pill = el()
                .px(4.0)
                .h(18.0)
                .radius(3.0)
                .fill(bg.alpha(0.92))
                .center_y()
                .child(
                    text(format!("{} {}", n.label, format_chart_number(node_val[i], self.decimals)))
                        .font(theme.font_tabular(10.0).lh(12.0))
                        .color(if is_hov {
                            ensure_chart_aa_contrast(theme.color_text, bg, theme.dark)
                        } else {
                            sec_fg
                        })
                        .truncate(),
                );
            let lbl_row = row()
                .pin(Some(lx), Some(ny + nh * 0.5 - 9.0), None, None)
                .w(lbl_w)
                .h(18.0)
                .center_y()
                .inert();
            let lbl_row = if put_left {
                lbl_row.justify_end()
            } else {
                lbl_row.justify_start()
            };
            inner_stage = inner_stage.child(lbl_row.child(pill));
        }

        let mut plot = el()
            .key(format!("{}/plot", self.key))
            .w_full()
            .min_w(140.0)
            .h(plot_h)
            .clip_x()
            .clip_y()
            .on_layout_any(move |rect, _| {
                let prev = st_lay
                    .get::<SankeyUiState>(&sc_lay, &k_lay)
                    .unwrap_or_default()
                    .measured_w;
                if rect[2] > 140.0 && (rect[2] - prev).abs() > 1.5 {
                    st_lay.update(&sc_lay, &k_lay, SankeyUiState::default, |u| {
                        u.measured_w = rect[2];
                    });
                }
            })
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .center()
                    .child(inner_stage),
            );

        if let Some(hi) = hover_idx {
            let n = &self.nodes[hi];
            let mut rows = vec![ChartTooltipRow::new(
                loc.total.clone(),
                format!("{}{}", format_chart_number(node_val[hi], self.decimals), self.unit),
                Some(n.color.unwrap_or(palette[hi % palette.len()])),
            )];
            for &(s, t, val) in &valid_links {
                if s == hi {
                    rows.push(ChartTooltipRow::new(
                        format!("→ {}", self.nodes[t].label),
                        format!("{}{}", format_chart_number(val, self.decimals), self.unit),
                        None,
                    ));
                } else if t == hi {
                    rows.push(ChartTooltipRow::new(
                        format!("← {}", self.nodes[s].label),
                        format!("{}{}", format_chart_number(val, self.decimals), self.unit),
                        None,
                    ));
                }
            }
            let tip = build_tooltip_card(format!("{}/tooltip", self.key), n.label.clone(), rows, theme);
            let tip = self.parts.apply_part(SankeyPart::Tooltip, tip, theme);
            plot = plot.child(tip.pin(Some(8.0), Some(8.0), None, None));
        }

        let plot = self.parts.apply_part(SankeyPart::Plot, plot, theme);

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
                text(t)
                    .font(theme.font_strong())
                    .color(theme.color_text)
                    .truncate(),
            ).child(
                text(loc.hover_hint.clone())
                    .font(TextStyle::new(10.5, 400.0).lh(13.0))
                    .color(sec_fg),
            );
            root = root.child(self.parts.apply_part(SankeyPart::Header, hdr, theme));
        }

        root = root.child(plot);
        self.parts.apply_root(root, theme)
    }
}
