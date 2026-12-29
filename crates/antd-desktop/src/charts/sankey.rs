//! Sankey flow diagram ([`SankeyChart`]) with cycle-safe topological layer layout supporting
//! [`SankeyAlign`] (`Left` / `Right` / `Justify`), proportional cubic Bezier ribbon bands via
//! `canvas_with`, hover & click-to-lock node/link path highlighting (`Escape` clears lock),
//! `on_select` callback, and inflow/outflow/net breakdown tooltips. Strict `0-FPS` idle.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::locale::is_zh_cn_tag;
use antd_tokens::types::mix;
use rune::{
    Color, Cursor, Drag, DragHandler, El, Phase, PointerEvent, PointerHandler, Shape, StateAccess,
    TextStyle, Tx, TxHandler, canvas_with, col, el, row, text,
};

use super::common::{ChartTooltipRow, build_chip_button, sample_cubic_points};
use super::plot_kit::{
    AnimateType, ChartAnimate, chart_enter_progress, render_gliding_tooltip_placed,
};
use super::theme::{chart_palette_10, chart_surface, ensure_chart_aa_contrast, format_chart_number};
use crate::locale::DesktopLocale;

/// Horizontal column alignment mode for [`SankeyChart`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SankeyAlign {
    /// Source nodes flush left; others placed at longest distance from sources.
    #[default]
    Left,
    /// Sink nodes flush right; others placed as close to sinks as topological order allows.
    Right,
    /// Sources flush left and sinks flush right (`@ant-design/plots` justified default).
    Justify,
}

/// Vertical ordering strategy for nodes within each Sankey column.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SankeyNodeSort {
    /// Preserve input declaration order.
    #[default]
    Input,
    /// Sort nodes descending by flow magnitude inside each layer.
    Descending,
    /// Sort nodes ascending by flow magnitude inside each layer.
    Ascending,
}

/// Ribbon color interpolation mode for [`SankeyChart`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SankeyEdgeColor {
    /// Fill each flow ribbon using the source node's color.
    #[default]
    Source,
    /// Fill each flow ribbon using the target node's color.
    Target,
    /// Smoothly interpolate each flow ribbon from source color to target color.
    Gradient,
}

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
            value: if value.is_finite() { value.max(0.0) } else { 0.0 },
        }
    }
}

/// Payload emitted when a node or ribbon link is clicked inside [`SankeyChart`].
#[derive(Clone, Debug)]
pub struct SankeySelectEvent {
    pub node_id: Option<String>,
    pub source: Option<String>,
    pub target: Option<String>,
    pub value: f64,
}

/// Type-erased selection handler for [`SankeyChart`].
pub type SankeySelectFn = Rc<dyn Fn(StateAccess<'_>, SankeySelectEvent, &mut Tx)>;

#[inline]
fn scale_alpha(c: Color, mul: f32) -> Color {
    Color {
        a: (c.a * mul).clamp(0.0, 1.0),
        ..c
    }
}

fn estimate_sankey_label_w(label: &str, val_str: &str) -> f32 {
    let char_w = |s: &str| -> f32 {
        s.chars()
            .map(|c| if c > '\u{2E7F}' { 10.6 } else { 6.0 })
            .sum()
    };
    (char_w(label) + char_w(val_str) + 18.0).clamp(62.0, 132.0)
}

#[derive(Clone, Debug)]
struct SankeyUiState {
    hover_node: Option<String>,
    hover_link: Option<(String, String)>,
    locked_node: Option<String>,
    locked_link: Option<(String, String)>,
    align_override: Option<SankeyAlign>,
    hover_pos: [f32; 2],
    measured_w: f32,
}

impl Default for SankeyUiState {
    fn default() -> Self {
        Self {
            hover_node: None,
            hover_link: None,
            locked_node: None,
            locked_link: None,
            align_override: None,
            hover_pos: [0.0, 0.0],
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

/// Computes cycle-safe column assignments `(layers, max_layer)` for a directed graph under `align`.
pub fn compute_sankey_layers(
    n_nodes: usize,
    links: &[(usize, usize, f64)],
    align: SankeyAlign,
) -> (Vec<usize>, usize) {
    if n_nodes == 0 {
        return (Vec::new(), 0);
    }
    let mut layer = vec![0usize; n_nodes];
    let mut has_out = vec![false; n_nodes];
    let mut has_in = vec![false; n_nodes];
    for &(s, t, _) in links {
        if s < n_nodes && t < n_nodes && s != t {
            has_out[s] = true;
            has_in[t] = true;
        }
    }
    for _ in 0..n_nodes {
        let mut changed = false;
        for &(s, t, _) in links {
            if s < n_nodes && t < n_nodes && s != t && layer[t] <= layer[s] && layer[s] + 1 < n_nodes {
                layer[t] = layer[s] + 1;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    let max_layer = layer.iter().copied().max().unwrap_or(0);
    if max_layer == 0 {
        return (layer, 0);
    }

    match align {
        SankeyAlign::Left => {}
        SankeyAlign::Justify => {
            for i in 0..n_nodes {
                if !has_out[i] && has_in[i] {
                    layer[i] = max_layer;
                }
            }
        }
        SankeyAlign::Right => {
            // Pull every node with outgoing edges as far right as its earliest successor allows.
            let mut right_l = vec![max_layer; n_nodes];
            for _ in 0..n_nodes {
                let mut changed = false;
                for &(s, t, _) in links {
                    if s < n_nodes && t < n_nodes && s != t && right_l[t] > 0 && right_l[s] >= right_l[t] {
                        let next_s = right_l[t].saturating_sub(1);
                        if next_s < right_l[s] {
                            right_l[s] = next_s;
                            changed = true;
                        }
                    }
                }
                if !changed {
                    break;
                }
            }
            for i in 0..n_nodes {
                if !has_out[i] {
                    right_l[i] = max_layer;
                }
            }
            layer = right_l;
        }
    }
    (layer, max_layer)
}

fn point_in_polygon(pt: [f32; 2], poly: &[[f32; 2]]) -> bool {
    let n = poly.len();
    if n < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
        let pi = poly[i];
        let pj = poly[j];
        let intersects = (pi[1] > pt[1]) != (pj[1] > pt[1])
            && pt[0] < (pj[0] - pi[0]) * (pt[1] - pi[1]) / (pj[1] - pi[1]) + pi[0];
        if intersects {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Layered Sankey flow diagram (`@ant-design/plots` `Sankey`) with proportional Bezier ribbons.
pub struct SankeyChart {
    key: String,
    title: Option<String>,
    nodes: Vec<SankeyNode>,
    links: Vec<SankeyLink>,
    align: Option<SankeyAlign>,
    default_align: SankeyAlign,
    show_align_toggle: bool,
    node_sort: SankeyNodeSort,
    edge_color: SankeyEdgeColor,
    height: f32,
    unit: String,
    decimals: usize,
    animate: ChartAnimate,
    replay_token: u64,
    on_select: Option<SankeySelectFn>,
    parts: PartModifiers<SankeyPart>,
}

impl SankeyChart {
    pub fn new(key: impl Into<String>, nodes: Vec<SankeyNode>, links: Vec<SankeyLink>) -> Self {
        Self {
            key: key.into(),
            title: None,
            nodes,
            links,
            align: None,
            default_align: SankeyAlign::Left,
            show_align_toggle: false,
            node_sort: SankeyNodeSort::Input,
            edge_color: SankeyEdgeColor::Source,
            height: 260.0,
            unit: String::new(),
            decimals: 0,
            animate: ChartAnimate::fade_in(),
            replay_token: 0,
            on_select: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn align(mut self, align: SankeyAlign) -> Self {
        self.align = Some(align);
        self
    }

    pub fn default_align(mut self, align: SankeyAlign) -> Self {
        self.default_align = align;
        self
    }

    pub fn show_align_toggle(mut self, show: bool) -> Self {
        self.show_align_toggle = show;
        self
    }

    pub fn node_sort(mut self, sort: SankeyNodeSort) -> Self {
        self.node_sort = sort;
        self
    }

    pub fn edge_color(mut self, edge_color: SankeyEdgeColor) -> Self {
        self.edge_color = edge_color;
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

    pub fn animate(mut self, animate: ChartAnimate) -> Self {
        self.animate = animate;
        self
    }

    pub fn replay_token(mut self, token: u64) -> Self {
        self.replay_token = token;
        self
    }

    pub fn on_select<S: 'static>(
        mut self,
        f: impl Fn(&mut S, SankeySelectEvent, &mut Tx) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(move |sa, ev, tx| {
            f(sa.downcast::<S>(), ev, tx);
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<SankeyPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
        let loc = &cx.locale_ext::<DesktopLocale>().charts;
        let palette = chart_palette_10(theme);
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let ui = store
            .get::<SankeyUiState>(&scope, &self.key)
            .unwrap_or_default();
        let enter = chart_enter_progress(cx, &self.key, self.animate, self.replay_token);

        let bg = chart_surface(theme);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);
        let ctrl_align = self.align.is_some();
        let active_align = self
            .align
            .unwrap_or_else(|| ui.align_override.unwrap_or(self.default_align));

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
            if let (Some(&s), Some(&t)) =
                (idx_by_id.get(l.source.as_str()), idx_by_id.get(l.target.as_str()))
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

        let (layer, max_layer) = compute_sankey_layers(n_nodes, &valid_links, active_align);
        let mut columns: Vec<Vec<usize>> = vec![Vec::new(); max_layer + 1];
        for (i, &l) in layer.iter().enumerate() {
            columns[l].push(i);
        }
        match self.node_sort {
            SankeyNodeSort::Input => {}
            SankeyNodeSort::Descending => {
                for col_nodes in &mut columns {
                    col_nodes.sort_by(|&a, &b| {
                        node_val[b]
                            .total_cmp(&node_val[a])
                            .then_with(|| self.nodes[a].id.cmp(&self.nodes[b].id))
                    });
                }
            }
            SankeyNodeSort::Ascending => {
                for col_nodes in &mut columns {
                    col_nodes.sort_by(|&a, &b| {
                        node_val[a]
                            .total_cmp(&node_val[b])
                            .then_with(|| self.nodes[a].id.cmp(&self.nodes[b].id))
                    });
                }
            }
        }

        let plot_w = if ui.measured_w > 140.0 {
            ui.measured_w
        } else {
            580.0
        };
        let plot_h = self.height;
        let node_w = 14.0_f32;
        let pad_y = 14.0_f32;
        let node_gap = 12.0_f32;
        let inner_h = (plot_h - pad_y * 2.0).max(60.0);

        // Reserve dedicated left & right label gutters so sink labels (e.g., "转化成功 420")
        // render cleanly OUTSIDE the rightmost bar column with zero clipping or bar overlap.
        let left_gutter = if max_layer > 0 && plot_w >= 280.0 {
            columns
                .first()
                .map(|c| {
                    c.iter()
                        .map(|&i| {
                            estimate_sankey_label_w(
                                &self.nodes[i].label,
                                &format_chart_number(node_val[i], self.decimals),
                            )
                        })
                        .fold(68.0_f32, f32::max)
                })
                .unwrap_or(68.0)
                .min(plot_w * 0.24)
        } else {
            14.0
        };
        let right_gutter = if max_layer > 0 && plot_w >= 280.0 {
            columns
                .last()
                .map(|c| {
                    c.iter()
                        .map(|&i| {
                            estimate_sankey_label_w(
                                &self.nodes[i].label,
                                &format_chart_number(node_val[i], self.decimals),
                            )
                        })
                        .fold(76.0_f32, f32::max)
                })
                .unwrap_or(76.0)
                .min(plot_w * 0.26)
        } else {
            14.0
        };
        let bars_span = (plot_w - left_gutter - right_gutter - node_w).max(60.0);

        let col_x = |l: usize| -> f32 {
            if max_layer == 0 {
                left_gutter
            } else {
                left_gutter + bars_span * (l as f32 / max_layer as f32)
            }
        };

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

        let locked_node_idx = ui
            .locked_node
            .as_deref()
            .and_then(|id| idx_by_id.get(id).copied());
        let hover_node_idx = ui
            .hover_node
            .as_deref()
            .and_then(|id| idx_by_id.get(id).copied());
        let locked_link_idx = ui.locked_link.as_ref().and_then(|(ls, lt)| {
            valid_links.iter().position(|&(s, t, _)| {
                self.nodes[s].id == *ls && self.nodes[t].id == *lt
            })
        });
        let active_link_idx = ui
            .hover_link
            .as_ref()
            .and_then(|(hs, ht)| {
                valid_links.iter().position(|&(s, t, _)| {
                    self.nodes[s].id == *hs && self.nodes[t].id == *ht
                })
            })
            .or(locked_link_idx);
        let active_node_idx = hover_node_idx.or(if active_link_idx.is_none() {
            locked_node_idx
        } else {
            None
        });
        let has_focus = active_node_idx.is_some() || active_link_idx.is_some();

        // Cycle-safe full upstream (ancestor) and downstream (descendant) chain highlighting.
        let mut related_nodes: HashSet<usize> = HashSet::new();
        let mut related_links: HashSet<usize> = HashSet::new();
        let walk_upstream = |seeds: &[usize], rnodes: &mut HashSet<usize>, rlinks: &mut HashSet<usize>| {
            let mut stack: Vec<usize> = seeds.to_vec();
            for &id in seeds {
                rnodes.insert(id);
            }
            while let Some(cur) = stack.pop() {
                for (li, &(s, t, _)) in valid_links.iter().enumerate() {
                    if t == cur {
                        rlinks.insert(li);
                        if rnodes.insert(s) {
                            stack.push(s);
                        }
                    }
                }
            }
        };
        let walk_downstream = |seeds: &[usize], rnodes: &mut HashSet<usize>, rlinks: &mut HashSet<usize>| {
            let mut stack: Vec<usize> = seeds.to_vec();
            for &id in seeds {
                rnodes.insert(id);
            }
            while let Some(cur) = stack.pop() {
                for (li, &(s, t, _)) in valid_links.iter().enumerate() {
                    if s == cur {
                        rlinks.insert(li);
                        if rnodes.insert(t) {
                            stack.push(t);
                        }
                    }
                }
            }
        };
        if let Some(hi) = active_node_idx {
            walk_upstream(&[hi], &mut related_nodes, &mut related_links);
            walk_downstream(&[hi], &mut related_nodes, &mut related_links);
        } else if let Some(li) = active_link_idx {
            let (s, t, _) = valid_links[li];
            related_links.insert(li);
            walk_upstream(&[s], &mut related_nodes, &mut related_links);
            walk_downstream(&[t], &mut related_nodes, &mut related_links);
        }

        // Build ribbon polygons once for both drawing and click hit-testing.
        let mut out_off = vec![0.0_f32; n_nodes];
        let mut in_off = vec![0.0_f32; n_nodes];
        struct RibbonGeom {
            s: usize,
            t: usize,
            poly: Vec<[f32; 2]>,
            top_curve: Vec<[f32; 2]>,
            bot_curve_fwd: Vec<[f32; 2]>,
            src_c: Color,
            dst_c: Color,
        }
        let mut ribbon_polys: Vec<RibbonGeom> = Vec::with_capacity(valid_links.len());
        let mut ribbon_hit_polys: Vec<(usize, usize, f64, Vec<[f32; 2]>)> =
            Vec::with_capacity(valid_links.len());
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
            let bot_curve_fwd = sample_cubic_points([x0, y0_bot], [mx, y0_bot], [mx, y1_bot], [x1, y1_bot], 16);
            let mut poly = Vec::with_capacity(top_curve.len() + bot_curve_fwd.len());
            poly.extend_from_slice(&top_curve);
            poly.extend(bot_curve_fwd.iter().rev().copied());
            let src_c = self.nodes[s].color.unwrap_or(palette[s % palette.len()]);
            let dst_c = self.nodes[t].color.unwrap_or(palette[t % palette.len()]);
            ribbon_hit_polys.push((s, t, val, poly.clone()));
            ribbon_polys.push(RibbonGeom {
                s,
                t,
                poly,
                top_curve,
                bot_curve_fwd,
                src_c,
                dst_c,
            });
        }

        let draw_polys = ribbon_polys;
        let draw_related_links = related_links.clone();
        let edge_color_mode = self.edge_color;
        let ribbon_canvas = canvas_with(move |_sz: [f32; 2], _sc: f32| {
            let mut shape = Shape::with_capacity(draw_polys.len() * 4);
            for (li, rg) in draw_polys.iter().enumerate() {
                let _ = (rg.s, rg.t);
                let alpha = if !has_focus {
                    0.38
                } else if active_link_idx == Some(li) {
                    0.82
                } else if draw_related_links.contains(&li) {
                    0.68
                } else {
                    0.12
                };
                match edge_color_mode {
                    SankeyEdgeColor::Source => {
                        shape = shape.fill(rg.poly.clone(), scale_alpha(rg.src_c, alpha));
                    }
                    SankeyEdgeColor::Target => {
                        shape = shape.fill(rg.poly.clone(), scale_alpha(rg.dst_c, alpha));
                    }
                    SankeyEdgeColor::Gradient => {
                        let segs = rg.top_curve.len().min(rg.bot_curve_fwd.len()).saturating_sub(1);
                        if segs == 0 {
                            shape = shape.fill(rg.poly.clone(), scale_alpha(rg.src_c, alpha));
                        } else {
                            for k in 0..segs {
                                let t_mid = (k as f32 + 0.5) / segs as f32;
                                let c = mix(rg.dst_c, rg.src_c, t_mid);
                                // Overlap adjacent quad right edge slightly (0.45px) to eliminate hairline seams.
                                let p_tr = rg.top_curve[k + 1];
                                let p_br = rg.bot_curve_fwd[k + 1];
                                let nudge = if k + 1 < segs { 0.45 } else { 0.0 };
                                let quad = vec![
                                    rg.top_curve[k],
                                    [p_tr[0] + nudge, p_tr[1]],
                                    [p_br[0] + nudge, p_br[1]],
                                    rg.bot_curve_fwd[k],
                                ];
                                shape = shape.fill(quad, scale_alpha(c, alpha));
                            }
                        }
                    }
                }
            }
            shape
        })
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert();

        let (st_lay, sc_lay, k_lay) = (store.clone(), scope.clone(), self.key.clone());
        let (st_mv, sc_mv, k_mv) = (store.clone(), scope.clone(), self.key.clone());
        let (st_ex, sc_ex, k_ex) = (store.clone(), scope.clone(), self.key.clone());
        let (st_rclick, sc_rclick, k_rclick) = (store.clone(), scope.clone(), self.key.clone());
        let mv_polys = ribbon_hit_polys.clone();
        let mv_node_ids: Vec<String> = self.nodes.iter().map(|n| n.id.clone()).collect();
        let mv_node_rects = node_rect.clone();
        let hit_polys = ribbon_hit_polys;
        let hit_node_ids: Vec<String> = self.nodes.iter().map(|n| n.id.clone()).collect();
        let on_sel_link = self.on_select.clone();

        let mut inner_stage = el()
            .key(format!("{}/stage", self.key))
            .size(plot_w, plot_h)
            .shrink_by(0.0)
            .cursor(if ui.hover_link.is_some() || ui.hover_node.is_some() {
                Cursor::Pointer
            } else {
                Cursor::Default
            })
            .on_pointer_move_local_handler(PointerHandler::from_erased(
                move |_, ev: PointerEvent, _| {
                    let pt = [ev.x, ev.y];
                    let hit_node = mv_node_rects
                        .iter()
                        .enumerate()
                        .find(|(_, r)| {
                            pt[0] >= r[0] - 2.0
                                && pt[0] <= r[0] + r[2] + 2.0
                                && pt[1] >= r[1] - 2.0
                                && pt[1] <= r[1] + r[3] + 2.0
                        })
                        .map(|(i, _)| mv_node_ids[i].clone());
                    let hit_link = if hit_node.is_some() {
                        None
                    } else {
                        mv_polys
                            .iter()
                            .rev()
                            .find(|(_, _, _, poly)| point_in_polygon(pt, poly))
                            .map(|&(s, t, _, _)| (mv_node_ids[s].clone(), mv_node_ids[t].clone()))
                    };
                    let cur = st_mv
                        .get::<SankeyUiState>(&sc_mv, &k_mv)
                        .unwrap_or_default();
                    let moved = (ev.x - cur.hover_pos[0]).abs() > 2.0
                        || (ev.y - cur.hover_pos[1]).abs() > 2.0;
                    if hit_node.is_some() || hit_link.is_some() {
                        if cur.hover_node != hit_node || cur.hover_link != hit_link || moved {
                            st_mv.update(&sc_mv, &k_mv, SankeyUiState::default, |u| {
                                u.hover_node = hit_node;
                                u.hover_link = hit_link;
                                u.hover_pos = pt;
                            });
                        }
                    } else if moved && (cur.hover_node.is_some() || cur.hover_link.is_some()) {
                        st_mv.update(&sc_mv, &k_mv, SankeyUiState::default, |u| {
                            u.hover_pos = pt;
                        });
                    }
                },
            ))
            .on_hover_change_any(move |inside, _| {
                if !inside {
                    let cur = st_ex
                        .get::<SankeyUiState>(&sc_ex, &k_ex)
                        .unwrap_or_default();
                    if cur.hover_link.is_some() || cur.hover_node.is_some() {
                        st_ex.update(&sc_ex, &k_ex, SankeyUiState::default, |u| {
                            u.hover_link = None;
                            u.hover_node = None;
                        });
                    }
                }
            })
            .on_drag_handler(DragHandler::from_erased(move |sa, d: &mut Drag, tx| {
                if d.phase != Phase::Up || d.cancelled() || d.dx.hypot(d.dy) > 4.0 {
                    return;
                }
                let pt = [d.x, d.y];
                if let Some(&(s, t, val, _)) = hit_polys
                    .iter()
                    .rev()
                    .find(|(_, _, _, poly)| point_in_polygon(pt, poly))
                {
                    let sid = hit_node_ids[s].clone();
                    let tid = hit_node_ids[t].clone();
                    st_rclick.update(&sc_rclick, &k_rclick, SankeyUiState::default, |u| {
                        let pair = (sid.clone(), tid.clone());
                        if u.locked_link.as_ref() == Some(&pair) {
                            u.locked_link = None;
                        } else {
                            u.locked_link = Some(pair);
                            u.locked_node = None;
                        }
                    });
                    if let Some(cb) = &on_sel_link {
                        cb(
                            sa,
                            SankeySelectEvent {
                                node_id: None,
                                source: Some(sid),
                                target: Some(tid),
                                value: val,
                            },
                            tx,
                        );
                    }
                } else {
                    st_rclick.update(&sc_rclick, &k_rclick, SankeyUiState::default, |u| {
                        u.locked_node = None;
                        u.locked_link = None;
                    });
                }
            }))
            .child(ribbon_canvas);

        for (i, n) in self.nodes.iter().enumerate() {
            let [nx, ny, nw, nh] = node_rect[i];
            let nc = n.color.unwrap_or(palette[i % palette.len()]);
            let is_active = active_node_idx == Some(i) || locked_node_idx == Some(i);
            let dimmed = has_focus && !related_nodes.contains(&i);
            let nid = n.id.clone();
            let nid_h = n.id.clone();
            let nid_p = n.id.clone();
            let nv = node_val[i];
            let (st_h, sc_h, k_h) = (store.clone(), scope.clone(), self.key.clone());
            let (st_p, sc_p, k_p) = (store.clone(), scope.clone(), self.key.clone());
            let on_sel_node = self.on_select.clone();

            inner_stage = inner_stage.child(
                el().key(format!("{}/node-{nid}", self.key))
                    .role("button")
                    .label(format!(
                        "{}: {}{}",
                        n.label,
                        format_chart_number(nv, self.decimals),
                        self.unit
                    ))
                    .pin(Some(nx), Some(ny), None, None)
                    .size(nw, nh)
                    .radius(3.0)
                    .fill(scale_alpha(nc, if dimmed { 0.34 } else { 1.0 }))
                    .border(
                        if is_active { 2.0 } else { 0.0 },
                        if is_active { theme.primary.base } else { Color::TRANSPARENT },
                    )
                    .cursor(Cursor::Pointer)
                    .focusable(true)
                    .keyboard_focus_only()
                    .press_on_return()
                    .on_hover_change_any(move |inside, _| {
                        if inside {
                            let cur = st_h
                                .get::<SankeyUiState>(&sc_h, &k_h)
                                .unwrap_or_default()
                                .hover_node;
                            if cur.as_deref() != Some(nid_h.as_str()) {
                                st_h.update(&sc_h, &k_h, SankeyUiState::default, |u| {
                                    u.hover_node = Some(nid_h.clone());
                                    u.hover_link = None;
                                });
                            }
                        }
                    })
                    .on_press(TxHandler::from_erased(move |sa, tx| {
                        st_p.update(&sc_p, &k_p, SankeyUiState::default, |u| {
                            if u.locked_node.as_deref() == Some(nid_p.as_str()) {
                                u.locked_node = None;
                            } else {
                                u.locked_node = Some(nid_p.clone());
                                u.locked_link = None;
                            }
                        });
                        if let Some(cb) = &on_sel_node {
                            cb(
                                sa,
                                SankeySelectEvent {
                                    node_id: Some(nid_p.clone()),
                                    source: None,
                                    target: None,
                                    value: nv,
                                },
                                tx,
                            );
                        }
                    })),
            );

            // Place source labels in the left gutter, sink labels in the right gutter, and
            // intermediate labels cleanly beside their bar with an opaque backdrop pill.
            let is_first_col = layer[i] == 0 && max_layer > 0;
            let is_last_col = layer[i] == max_layer && max_layer > 0;
            let put_left = is_first_col;
            let lbl_w = if is_first_col {
                (left_gutter - 8.0).max(48.0)
            } else if is_last_col {
                (right_gutter - 8.0).max(52.0)
            } else {
                92.0_f32
            };
            let lx = if put_left {
                (nx - lbl_w - 6.0).max(2.0)
            } else {
                (nx + nw + 6.0).min((plot_w - lbl_w - 2.0).max(2.0))
            };
            let lbl_halo = scale_alpha(bg, 0.78);
            let lbl_el = el()
                .h(18.0)
                .center_y()
                .child(
                    text(format!("{} {}", n.label, format_chart_number(nv, self.decimals)))
                        .font(theme.font_tabular(10.0).lh(12.0))
                        .color(if is_active {
                            ensure_chart_aa_contrast(theme.color_text, bg, theme.dark)
                        } else {
                            sec_fg
                        })
                        .text_stroke(0.75, lbl_halo)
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
            inner_stage = inner_stage.child(lbl_row.child(lbl_el));
        }

        // Apply finite enter animation WITHOUT `.inert()` so node buttons & ribbons remain interactive.
        if enter.is_active()
            && let Some(tw) = enter.progress_tween()
        {
            inner_stage = match enter.enter_type() {
                AnimateType::ZoomIn | AnimateType::SectorIn | AnimateType::WaveIn => {
                    if let Some(stw) =
                        enter.sync_rotation_tween(cx, &format!("{}/enter-scale", self.key), 0.84, 1.0)
                    {
                        inner_stage.origin(0.5, 0.5).live_scale(&stw).live_opacity(tw)
                    } else {
                        inner_stage.live_opacity(tw)
                    }
                }
                AnimateType::None => inner_stage,
                _ => inner_stage.live_opacity(tw),
            };
        }

        let plot = el()
            .key(format!("{}/plot", self.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .clip_rounded(0.0)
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

        // Gliding opaque tooltip for hovered/locked node OR locked link
        let tip_content = if let Some(hi) = active_node_idx {
            let n = &self.nodes[hi];
            let locked = hover_node_idx.is_none() && locked_node_idx == Some(hi);
            let net = out_sum[hi] - in_sum[hi];
            let title = if locked {
                format!("{} {}", n.label, if is_zh { "(已锁定)" } else { "(Locked)" })
            } else {
                n.label.clone()
            };
            let mut rows = vec![
                ChartTooltipRow::new(
                    if is_zh { "总流入 / 流出" } else { "In / Out" },
                    format!(
                        "{}{} / {}{}",
                        format_chart_number(in_sum[hi], self.decimals),
                        self.unit,
                        format_chart_number(out_sum[hi], self.decimals),
                        self.unit
                    ),
                    Some(n.color.unwrap_or(palette[hi % palette.len()])),
                ),
                ChartTooltipRow::new(
                    if is_zh { "净流量" } else { "Net" },
                    format!(
                        "{}{}",
                        format_chart_number(net, self.decimals),
                        self.unit
                    ),
                    None,
                ),
            ];
            let mut incoming: Vec<(usize, f64)> = valid_links
                .iter()
                .filter_map(|&(s, t, val)| (t == hi).then_some((s, val)))
                .collect();
            incoming.sort_by(|a, b| b.1.total_cmp(&a.1));
            for (s, val) in incoming.into_iter().take(4) {
                rows.push(ChartTooltipRow::new(
                    format!("← {}", self.nodes[s].label),
                    format!("{}{}", format_chart_number(val, self.decimals), self.unit),
                    Some(self.nodes[s].color.unwrap_or(palette[s % palette.len()])),
                ));
            }
            let mut outgoing: Vec<(usize, f64)> = valid_links
                .iter()
                .filter_map(|&(s, t, val)| (s == hi).then_some((t, val)))
                .collect();
            outgoing.sort_by(|a, b| b.1.total_cmp(&a.1));
            for (t, val) in outgoing.into_iter().take(4) {
                rows.push(ChartTooltipRow::new(
                    format!("→ {}", self.nodes[t].label),
                    format!("{}{}", format_chart_number(val, self.decimals), self.unit),
                    Some(self.nodes[t].color.unwrap_or(palette[t % palette.len()])),
                ));
            }
            let anchor_x = if hover_node_idx.is_some() {
                ui.hover_pos[0]
            } else {
                node_rect[hi][0] + node_rect[hi][2] * 0.5
            };
            let anchor_y = if hover_node_idx.is_some() {
                ui.hover_pos[1]
            } else {
                node_rect[hi][1]
            };
            Some((title, rows, [anchor_x, anchor_y]))
        } else {
            active_link_idx.map(|li| {
                let (s, t, val) = valid_links[li];
                let rows = vec![
                    ChartTooltipRow::new(
                        if is_zh { "流量" } else { "Flow" },
                        format!("{}{}", format_chart_number(val, self.decimals), self.unit),
                        Some(self.nodes[s].color.unwrap_or(palette[s % palette.len()])),
                    ),
                    ChartTooltipRow::new(
                        if is_zh { "占源节点流出" } else { "of Source Out" },
                        format!("{:.1}%", (val / out_sum[s].max(1e-9)) * 100.0),
                        None,
                    ),
                    ChartTooltipRow::new(
                        if is_zh { "占目标流入" } else { "of Target In" },
                        format!("{:.1}%", (val / in_sum[t].max(1e-9)) * 100.0),
                        None,
                    ),
                ];
                (
                    format!("{} → {}", self.nodes[s].label, self.nodes[t].label),
                    rows,
                    ui.hover_pos,
                )
            })
        };
        let tip = self.parts.apply_part(
            SankeyPart::Tooltip,
            render_gliding_tooltip_placed(cx, &self.key, tip_content, [plot_w, plot_h]),
            theme,
        );
        let plot = self.parts.apply_part(SankeyPart::Plot, plot, theme);
        let plot_wrap = el()
            .key(format!("{}/plot-wrap", self.key))
            .w_full()
            .min_w(140.0)
            .h(plot_h)
            .child(plot)
            .child(tip);

        let (st_esc, sc_esc, k_esc) = (store.clone(), scope.clone(), self.key.clone());
        let mut root = col()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .padding(14.0)
            .gap(10.0)
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary)
            .on_escape_handler(TxHandler::from_erased(move |_, _| {
                st_esc.update(&sc_esc, &k_esc, SankeyUiState::default, |u| {
                    u.locked_node = None;
                    u.locked_link = None;
                });
            }));

        if self.title.is_some() || self.show_align_toggle || locked_node_idx.is_some() || locked_link_idx.is_some() {
            let mut hdr = row()
                .w_full()
                .min_w(0.0)
                .justify_between()
                .center_y()
                .flex_wrap()
                .gap(8.0);
            if let Some(t) = self.title {
                hdr = hdr.child(
                    text(t)
                        .font(theme.font_strong())
                        .color(theme.color_text)
                        .truncate(),
                );
            }
            let mut right = row().gap(4.0).flex_wrap().center_y();
            if self.show_align_toggle {
                for (mode, lbl) in [
                    (SankeyAlign::Left, if is_zh { "左对齐" } else { "Left" }),
                    (SankeyAlign::Justify, if is_zh { "两端" } else { "Justify" }),
                    (SankeyAlign::Right, if is_zh { "右对齐" } else { "Right" }),
                ] {
                    let (st_a, sc_a, k_a) = (store.clone(), scope.clone(), self.key.clone());
                    right = right.child(build_chip_button(
                        format!("{}/align-{mode:?}", self.key),
                        lbl,
                        active_align == mode,
                        theme,
                        TxHandler::from_erased(move |_, _| {
                            if !ctrl_align {
                                st_a.update(&sc_a, &k_a, SankeyUiState::default, |u| {
                                    u.align_override = Some(mode);
                                });
                            }
                        }),
                    ));
                }
            }
            if locked_node_idx.is_some() || locked_link_idx.is_some() {
                let (st_c, sc_c, k_c) = (store, scope, self.key.clone());
                right = right.child(build_chip_button(
                    format!("{}/clear-lock", self.key),
                    if is_zh { "解除锁定" } else { "Unlock" },
                    true,
                    theme,
                    TxHandler::from_erased(move |_, _| {
                        st_c.update(&sc_c, &k_c, SankeyUiState::default, |u| {
                            u.locked_node = None;
                            u.locked_link = None;
                        });
                    }),
                ));
            } else if !self.show_align_toggle {
                right = right.child(
                    text(loc.hover_hint.clone())
                        .font(TextStyle::new(10.5, 400.0).lh(13.0))
                        .color(sec_fg),
                );
            }
            hdr = hdr.child(right);
            root = root.child(self.parts.apply_part(SankeyPart::Header, hdr, theme));
        }

        root = root.child(plot_wrap);
        self.parts.apply_root(root, theme)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::AntTheme;

    #[test]
    fn sankey_align_places_orphan_sinks_correctly() {
        // 0 -> 1 -> 2, and 0 -> 3 (3 is a sink directly attached to 0)
        let links = [(0, 1, 10.0), (1, 2, 10.0), (0, 3, 5.0)];
        let (left, ml) = compute_sankey_layers(4, &links, SankeyAlign::Left);
        let (just, mj) = compute_sankey_layers(4, &links, SankeyAlign::Justify);
        let (right, mr) = compute_sankey_layers(4, &links, SankeyAlign::Right);
        assert_eq!((ml, mj, mr), (2, 2, 2));
        assert_eq!(left[3], 1, "Left keeps sink 3 at layer 1");
        assert_eq!(just[3], 2, "Justify stretches sink 3 to max_layer 2");
        assert_eq!(right[3], 2, "Right aligns sink 3 to max_layer 2");
        assert_eq!(right[0], 0);
    }

    #[test]
    fn builds_light_dark_zh_and_edge_cases() {
        let nodes = vec![
            SankeyNode::new("a", "A"),
            SankeyNode::new("b", "B"),
            SankeyNode::new("c", "C"),
        ];
        let links = vec![SankeyLink::new("a", "b", 12.0), SankeyLink::new("b", "c", 8.0)];
        for (theme, loc) in [
            (AntTheme::light(), AntLocale::en_us()),
            (AntTheme::dark(), AntLocale::zh_cn()),
        ] {
            let cx = UiCtx::standalone_with(&theme, &loc);
            let _ = SankeyChart::new("sk-t", nodes.clone(), links.clone())
                .title("Flow")
                .show_align_toggle(true)
                .build(&cx);
            let _ = SankeyChart::new("sk-empty", vec![], vec![]).build(&cx);
        }
    }

    #[test]
    fn sankey_node_sort_and_edge_color_modes_build() {
        let nodes = vec![
            SankeyNode::new("a", "A"),
            SankeyNode::new("b", "B"),
            SankeyNode::new("c", "C"),
            SankeyNode::new("d", "D"),
        ];
        let links = vec![
            SankeyLink::new("a", "c", 4.0),
            SankeyLink::new("a", "d", 20.0),
            SankeyLink::new("b", "d", 10.0),
        ];
        for theme in [AntTheme::light(), AntTheme::dark()] {
            let cx = UiCtx::standalone(&theme);
            for sort in [
                SankeyNodeSort::Input,
                SankeyNodeSort::Descending,
                SankeyNodeSort::Ascending,
            ] {
                for ec in [
                    SankeyEdgeColor::Source,
                    SankeyEdgeColor::Target,
                    SankeyEdgeColor::Gradient,
                ] {
                    let _ = SankeyChart::new(format!("sk-{sort:?}-{ec:?}"), nodes.clone(), links.clone())
                        .node_sort(sort)
                        .edge_color(ec)
                        .build(&cx);
                }
            }
        }
    }
}
