//! Squarified [`TreemapChart`] (`@ant-design/plots` `Treemap`) using recursive nested flex
//! strips so tiles fill 100% of container width on Frame 1 with zero whitespace gap and zero
//! overflow warnings, supporting click-to-drilldown hierarchy navigation with breadcrumb return,
//! dynamic WCAG AA tile ink contrast, and hover tooltip. Strict `0-FPS` idle.

use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_primitives::store::WidgetStore;
use antd_tokens::locale::is_zh_cn_tag;
use antd_tokens::theme::AntTheme;
use antd_tokens::types::mix;
use rune::{
    Color, Cursor, El, PointerEvent, PointerHandler, StateAccess, TextStyle, Tx, TxHandler, col,
    el, row, text,
};

use super::common::ChartTooltipRow;
use super::plot_kit::{
    AnimateType, ChartAnimate, ChartInteraction, HighlightMode, chart_enter_progress,
    render_gliding_tooltip_placed, resolve_state_token,
};
use super::theme::{
    chart_palette_10, best_contrast_ink, chart_recessed, chart_surface, ensure_chart_aa_contrast,
    format_chart_number,
};
use crate::locale::DesktopLocale;

/// Recursive hierarchy node for [`TreemapChart`].
#[derive(Clone, Debug)]
pub struct TreemapNode {
    pub id: String,
    pub label: String,
    pub value: f64,
    pub color: Option<Color>,
    pub children: Vec<TreemapNode>,
}

impl TreemapNode {
    pub fn leaf(id: impl Into<String>, label: impl Into<String>, value: f64) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value: value.max(0.0),
            color: None,
            children: Vec::new(),
        }
    }

    pub fn group(
        id: impl Into<String>,
        label: impl Into<String>,
        children: Vec<TreemapNode>,
    ) -> Self {
        let sum = children.iter().map(Self::total_value).sum();
        Self {
            id: id.into(),
            label: label.into(),
            value: sum,
            color: None,
            children,
        }
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn total_value(&self) -> f64 {
        if self.children.is_empty() {
            self.value.max(0.0)
        } else {
            self.children.iter().map(Self::total_value).sum()
        }
    }
}

/// Payload emitted when a tile is clicked inside [`TreemapChart`].
#[derive(Clone, Debug)]
pub struct TreemapSelectEvent {
    pub id: String,
    pub label: String,
    pub value: f64,
    pub path: Vec<String>,
    pub is_group: bool,
}

/// Type-erased selection handler for [`TreemapChart`].
pub type TreemapSelectFn = Rc<dyn Fn(StateAccess<'_>, TreemapSelectEvent, &mut Tx)>;

#[inline]
fn scale_alpha(c: Color, mul: f32) -> Color {
    Color {
        a: (c.a * mul).clamp(0.0, 1.0),
        ..c
    }
}

#[derive(Clone, Debug)]
struct TreemapUiState {
    drill_path: Vec<String>,
    hover_id: Option<String>,
    selected_id: Option<String>,
    hover_pos: [f32; 2],
    measured_w: f32,
}

impl Default for TreemapUiState {
    fn default() -> Self {
        Self {
            drill_path: Vec::new(),
            hover_id: None,
            selected_id: None,
            hover_pos: [0.0, 0.0],
            measured_w: 640.0,
        }
    }
}

/// Semantic sub-parts exposed by [`TreemapChart`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TreemapPart {
    Root,
    Header,
    Breadcrumb,
    Plot,
    Tooltip,
}

struct TileBuildCtx<'a> {
    chart_key: &'a str,
    cur_slice: &'a [TreemapNode],
    values: &'a [f64],
    total_v: f64,
    palette: &'a [Color; 10],
    theme: &'a AntTheme,
    store: &'a WidgetStore,
    scope: &'a str,
    hover_id: Option<&'a str>,
    selected_id: Option<&'a str>,
    highlight_mode: HighlightMode,
    unselected_opacity: f32,
    inactive_opacity: f32,
    enable_select: bool,
    active_drill: &'a [String],
    unit: &'a str,
    decimals: usize,
    on_select: Option<&'a TreemapSelectFn>,
}

fn build_tile(ctx: &TileBuildCtx<'_>, idx: usize, grow_weight: f32, vertical_strip: bool) -> El {
    let node = &ctx.cur_slice[idx];
    let tile_c = node.color.unwrap_or(ctx.palette[idx % ctx.palette.len()]);
    let ink = best_contrast_ink(tile_c);
    let is_hov = ctx.hover_id == Some(node.id.as_str());
    let is_sel = ctx.selected_id == Some(node.id.as_str());
    let tok = resolve_state_token(
        is_sel,
        ctx.selected_id.is_some(),
        is_hov,
        ctx.hover_id.is_some(),
        ctx.highlight_mode,
    );
    let tile_op = match tok {
        super::plot_kit::ElementStateToken::Unselected => ctx.unselected_opacity,
        super::plot_kit::ElementStateToken::Inactive => ctx.inactive_opacity,
        _ => 1.0,
    };
    let has_children = !node.children.is_empty();
    let enable_select = ctx.enable_select;
    let nid = node.id.clone();
    let nid_h = node.id.clone();
    let nid_p = node.id.clone();
    let nlabel_p = node.label.clone();
    let val = ctx.values[idx];
    let frac = val / ctx.total_v.max(1e-9);
    let pct = frac * 100.0;

    let st_h = ctx.store.clone();
    let sc_h = ctx.scope.to_owned();
    let k_h = ctx.chart_key.to_owned();
    let st_p = ctx.store.clone();
    let sc_p = ctx.scope.to_owned();
    let k_p = ctx.chart_key.to_owned();
    let path_for_click = ctx.active_drill.to_vec();
    let on_sel_p = ctx.on_select.cloned();

    let mut tile = el()
        .key(format!("{}/tile-{nid}", ctx.chart_key))
        .role("button")
        .label(format!(
            "{} {}{} ({:.1}%)",
            node.label,
            format_chart_number(val, ctx.decimals),
            ctx.unit,
            pct
        ))
        .grow(grow_weight.clamp(0.01, 1.0))
        .min_w(0.0)
        .min_h(0.0);
    tile = if vertical_strip {
        tile.w_full().h(0.0)
    } else {
        tile.h_full().w(0.0)
    };
    let fill_c = if is_hov && !is_sel {
        mix(Color::WHITE, tile_c, 0.14)
    } else {
        scale_alpha(tile_c, tile_op)
    };
    let mut tile = tile
        .padding(8.0)
        .radius(3.0)
        .fill(fill_c)
        .border(
            if is_sel { 2.0 } else if is_hov { 1.5 } else { 0.0 },
            if is_sel {
                ctx.theme.primary.base
            } else if is_hov {
                Color::WHITE
            } else {
                Color::TRANSPARENT
            },
        )
        .cursor(Cursor::Pointer)
        .focusable(true)
        .keyboard_focus_only()
        .press_on_return()
        .clip_rounded(3.0)
        .on_hover_change_any(move |inside, _| {
            if inside {
                let cur = st_h
                    .get::<TreemapUiState>(&sc_h, &k_h)
                    .unwrap_or_default()
                    .hover_id;
                if cur.as_deref() != Some(nid_h.as_str()) {
                    st_h.update(&sc_h, &k_h, TreemapUiState::default, |u| {
                        u.hover_id = Some(nid_h.clone());
                    });
                }
            }
        })
        .on_press(TxHandler::from_erased(move |sa, tx| {
            let mut next_path = path_for_click.clone();
            next_path.push(nid_p.clone());
            if has_children {
                st_p.update(&sc_p, &k_p, TreemapUiState::default, |u| {
                    u.drill_path = next_path.clone();
                    u.hover_id = None;
                    u.selected_id = None;
                });
            } else if enable_select {
                st_p.update(&sc_p, &k_p, TreemapUiState::default, |u| {
                    u.selected_id = if u.selected_id.as_deref() == Some(nid_p.as_str()) {
                        None
                    } else {
                        Some(nid_p.clone())
                    };
                });
            }
            if let Some(cb) = &on_sel_p {
                cb(
                    sa,
                    TreemapSelectEvent {
                        id: nid_p.clone(),
                        label: nlabel_p.clone(),
                        value: val,
                        path: next_path,
                        is_group: has_children,
                    },
                    tx,
                );
            }
        }));

    if frac >= 0.04 {
        let title_str = if has_children {
            format!("{} ▸", node.label)
        } else {
            node.label.clone()
        };
        let mut inner = col().w_full().min_w(0.0).gap(2.0).child(
            text(title_str)
                .font(TextStyle::new(11.5, 600.0).lh(14.0))
                .color(ink)
                .truncate(),
        );
        if frac >= 0.07 {
            inner = inner.child(
                text(format!(
                    "{}{} · {:.1}%",
                    format_chart_number(val, ctx.decimals),
                    ctx.unit,
                    pct
                ))
                .font(ctx.theme.font_tabular(10.0).lh(13.0))
                .color(ink)
                .truncate(),
            );
        }
        tile = tile.child(inner);
    }
    tile
}

/// Recursively builds a Squarified strip tree using flex `row()` / `col()` proportions so
/// tiles always fill 100% of container width and height cleanly on Frame 1.
fn build_squarified_flex(
    items: &[(usize, f64)],
    aspect_w: f64,
    aspect_h: f64,
    ctx: &TileBuildCtx<'_>,
) -> El {
    let gap = 2.0_f32;
    if items.is_empty() {
        return el().grow(1.0).min_w(0.0).min_h(0.0);
    }
    if items.len() == 1 {
        return build_tile(ctx, items[0].0, 1.0, false);
    }

    let total_v: f64 = items.iter().map(|(_, v)| *v).sum::<f64>().max(1e-9);
    let area = (aspect_w * aspect_h).max(1.0);
    let scale = area / total_v;
    let short_side = aspect_w.min(aspect_h).max(1.0);
    let s2 = short_side * short_side;

    let mut strip_len = 0usize;
    let mut strip_area = 0.0_f64;
    let mut best_worst = f64::INFINITY;
    for &(_, val) in items {
        let a = val * scale;
        let next_area = strip_area + a;
        let mut max_a = a;
        let mut min_a = a;
        for &(_, pv) in &items[..strip_len] {
            let pa = pv * scale;
            max_a = max_a.max(pa);
            min_a = min_a.min(pa);
        }
        let na2 = next_area * next_area;
        let worst = ((s2 * max_a) / na2.max(1e-9)).max(na2 / (s2 * min_a).max(1e-9));
        if strip_len == 0 || worst <= best_worst {
            strip_len += 1;
            strip_area = next_area;
            best_worst = worst;
        } else {
            break;
        }
    }

    let (head, tail) = items.split_at(strip_len);
    let head_sum: f64 = head.iter().map(|(_, v)| *v).sum::<f64>().max(1e-9);
    let tail_sum: f64 = tail.iter().map(|(_, v)| *v).sum();
    let head_frac = (head_sum / (head_sum + tail_sum).max(1e-9)).clamp(0.01, 1.0) as f32;
    let tail_frac = (tail_sum / (head_sum + tail_sum).max(1e-9)).clamp(0.01, 1.0) as f32;

    if aspect_w >= aspect_h {
        let strip_el = col()
            .grow(head_frac)
            .w(0.0)
            .min_w(0.0)
            .h_full()
            .gap(gap)
            .items_stretch()
            .children(head.iter().map(|&(idx, v)| {
                build_tile(ctx, idx, (v / head_sum) as f32, true)
            }));
        if tail.is_empty() {
            return strip_el;
        }
        let strip_w = aspect_w * (head_sum / total_v);
        let rest_el = build_squarified_flex(tail, (aspect_w - strip_w).max(1.0), aspect_h, ctx);
        row()
            .grow(1.0)
            .w_full()
            .h_full()
            .min_w(0.0)
            .min_h(0.0)
            .items_stretch()
            .gap(gap)
            .child(strip_el)
            .child(rest_el.grow(tail_frac).w(0.0).min_w(0.0).h_full())
    } else {
        let strip_el = row()
            .grow(head_frac)
            .h(0.0)
            .w_full()
            .min_h(0.0)
            .gap(gap)
            .items_stretch()
            .children(head.iter().map(|&(idx, v)| {
                build_tile(ctx, idx, (v / head_sum) as f32, false)
            }));
        if tail.is_empty() {
            return strip_el;
        }
        let strip_h = aspect_h * (head_sum / total_v);
        let rest_el = build_squarified_flex(tail, aspect_w, (aspect_h - strip_h).max(1.0), ctx);
        col()
            .grow(1.0)
            .w_full()
            .h_full()
            .min_w(0.0)
            .min_h(0.0)
            .items_stretch()
            .gap(gap)
            .child(strip_el)
            .child(rest_el.grow(tail_frac).h(0.0).min_h(0.0).w_full())
    }
}

/// Interactive Squarified Treemap with click-to-drilldown & breadcrumb return.
pub struct TreemapChart {
    key: String,
    title: Option<String>,
    nodes: Vec<TreemapNode>,
    height: f32,
    unit: String,
    decimals: usize,
    drill_depth_badge: bool,
    interaction: ChartInteraction,
    animate: ChartAnimate,
    replay_token: u64,
    on_select: Option<TreemapSelectFn>,
    parts: PartModifiers<TreemapPart>,
}

impl TreemapChart {
    pub fn new(key: impl Into<String>, nodes: Vec<TreemapNode>) -> Self {
        Self {
            key: key.into(),
            title: None,
            nodes,
            height: 250.0,
            unit: String::new(),
            decimals: 0,
            drill_depth_badge: false,
            interaction: ChartInteraction::default().element_select(true),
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

    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(150.0);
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

    pub fn drill_depth_badge(mut self, show: bool) -> Self {
        self.drill_depth_badge = show;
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

    pub fn on_select<S: 'static>(
        mut self,
        f: impl Fn(&mut S, TreemapSelectEvent, &mut Tx) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(move |sa, ev, tx| {
            f(sa.downcast::<S>(), ev, tx);
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<TreemapPart>) -> Self {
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
            .get::<TreemapUiState>(&scope, &self.key)
            .unwrap_or_default();
        let enter = chart_enter_progress(cx, &self.key, self.animate, self.replay_token);

        let bg = chart_surface(theme);
        let rec = chart_recessed(theme);

        // Resolve current drilldown slice and breadcrumb trail
        let mut cur_slice: &[TreemapNode] = &self.nodes;
        let mut crumbs: Vec<(String, String)> = vec![("__root__".into(), loc.root.clone())];
        let mut valid_depth = 0usize;
        for step_id in &ui.drill_path {
            if let Some(found) = cur_slice
                .iter()
                .find(|n| n.id == *step_id && !n.children.is_empty())
            {
                crumbs.push((found.id.clone(), found.label.clone()));
                cur_slice = &found.children;
                valid_depth += 1;
            } else {
                break;
            }
        }
        let active_drill = ui.drill_path[..valid_depth].to_vec();

        let values: Vec<f64> = cur_slice.iter().map(TreemapNode::total_value).collect();
        let total_v: f64 = values.iter().sum::<f64>().max(1e-9);
        let mut indexed: Vec<(usize, f64)> = values
            .iter()
            .enumerate()
            .filter(|(_, v)| **v > 0.0 && v.is_finite())
            .map(|(i, &v)| (i, v))
            .collect();
        indexed.sort_by(|a, b| b.1.total_cmp(&a.1));

        let valid_sel_id = ui
            .selected_id
            .as_deref()
            .filter(|id| cur_slice.iter().any(|n| n.id == *id));
        let active_tip_id = ui.hover_id.as_deref().or(valid_sel_id);

        let plot_h = self.height;
        let ctx = TileBuildCtx {
            chart_key: &self.key,
            cur_slice,
            values: &values,
            total_v,
            palette: &palette,
            theme,
            store: &store,
            scope: &scope,
            hover_id: ui.hover_id.as_deref(),
            selected_id: valid_sel_id,
            highlight_mode: self.interaction.effective_highlight(),
            unselected_opacity: self.interaction.state_style.unselected_opacity,
            inactive_opacity: self.interaction.state_style.inactive_opacity,
            enable_select: self.interaction.element_select,
            active_drill: &active_drill,
            unit: &self.unit,
            decimals: self.decimals,
            on_select: self.on_select.as_ref(),
        };
        let plot_w = ui.measured_w.max(180.0);
        let mut tree_body = build_squarified_flex(&indexed, plot_w as f64, plot_h as f64, &ctx);
        // Apply finite enter animation WITHOUT `.inert()` so tiles stay clickable.
        if enter.is_active()
            && let Some(tw) = enter.progress_tween()
        {
            tree_body = match enter.enter_type() {
                AnimateType::ZoomIn | AnimateType::SectorIn | AnimateType::WaveIn => {
                    if let Some(stw) =
                        enter.sync_rotation_tween(cx, &format!("{}/enter-scale", self.key), 0.84, 1.0)
                    {
                        tree_body.origin(0.5, 0.5).live_scale(&stw).live_opacity(tw)
                    } else {
                        tree_body.live_opacity(tw)
                    }
                }
                AnimateType::None => tree_body,
                _ => tree_body.live_opacity(tw),
            };
        }

        let (st_lay, sc_lay, k_lay) = (store.clone(), scope.clone(), self.key.clone());
        let (st_mv, sc_mv, k_mv) = (store.clone(), scope.clone(), self.key.clone());
        let (st_ex, sc_ex, k_ex) = (store.clone(), scope.clone(), self.key.clone());
        let plot = el()
            .key(format!("{}/plot", self.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .clip_rounded(0.0)
            .on_layout_any(move |rect, _| {
                let prev = st_lay
                    .get::<TreemapUiState>(&sc_lay, &k_lay)
                    .unwrap_or_default()
                    .measured_w;
                if rect[2] > 120.0 && (rect[2] - prev).abs() > 1.5 {
                    st_lay.update(&sc_lay, &k_lay, TreemapUiState::default, |u| {
                        u.measured_w = rect[2];
                    });
                }
            })
            .on_pointer_move_local_handler(PointerHandler::from_erased(
                move |_, ev: PointerEvent, _| {
                    let cur = st_mv
                        .get::<TreemapUiState>(&sc_mv, &k_mv)
                        .unwrap_or_default();
                    if cur.hover_id.is_some()
                        && ((ev.x - cur.hover_pos[0]).abs() > 2.0
                            || (ev.y - cur.hover_pos[1]).abs() > 2.0)
                    {
                        st_mv.update(&sc_mv, &k_mv, TreemapUiState::default, |u| {
                            u.hover_pos = [ev.x, ev.y];
                        });
                    }
                },
            ))
            .on_hover_change_any(move |inside, _| {
                if !inside {
                    let cur = st_ex
                        .get::<TreemapUiState>(&sc_ex, &k_ex)
                        .unwrap_or_default()
                        .hover_id;
                    if cur.is_some() {
                        st_ex.update(&sc_ex, &k_ex, TreemapUiState::default, |u| {
                            u.hover_id = None;
                        });
                    }
                }
            })
            .child(tree_body);

        let tip_content = active_tip_id
            .and_then(|hid| cur_slice.iter().enumerate().find(|(_, n)| n.id == hid))
            .map(|(idx, node)| {
                let val = values[idx];
                let c = node.color.unwrap_or(palette[idx % palette.len()]);
                let mut full_path: Vec<&str> = crumbs.iter().map(|(_, l)| l.as_str()).collect();
                full_path.push(node.label.as_str());
                let tip_rows = vec![
                    ChartTooltipRow::new(
                        loc.actual.clone(),
                        format!("{}{}", format_chart_number(val, self.decimals), self.unit),
                        Some(c),
                    ),
                    ChartTooltipRow::new(
                        loc.total.clone(),
                        format!("{:.1}%", (val / total_v) * 100.0),
                        None,
                    ),
                    ChartTooltipRow::new(
                        if is_zh { "路径" } else { "Path" },
                        full_path.join(" / "),
                        None,
                    ),
                ];
                (node.label.clone(), tip_rows, ui.hover_pos)
            });
        let tip = self.parts.apply_part(
            TreemapPart::Tooltip,
            render_gliding_tooltip_placed(cx, &self.key, tip_content, [plot_w, plot_h]),
            theme,
        );
        let plot = self.parts.apply_part(TreemapPart::Plot, plot, theme);
        let plot_wrap = el()
            .key(format!("{}/plot-wrap", self.key))
            .w_full()
            .min_w(0.0)
            .h(plot_h)
            .child(plot)
            .child(tip);

        // Breadcrumb bar
        let mut bc = row().gap(4.0).flex_wrap().center_y();
        for (i, (_, lbl)) in crumbs.iter().enumerate() {
            let is_last = i + 1 == crumbs.len();
            let target_path = active_drill[..i].to_vec();
            let st_b = store.clone();
            let sc_b = scope.clone();
            let k_b = self.key.clone();
            let fg = if is_last {
                ensure_chart_aa_contrast(theme.color_text, rec, theme.dark)
            } else {
                ensure_chart_aa_contrast(theme.primary.text, rec, theme.dark)
            };
            bc = bc.child(
                el().key(format!("{}/crumb-{i}", self.key))
                    .role("button")
                    .label(lbl.clone())
                    .px(7.0)
                    .h(20.0)
                    .radius(4.0)
                    .fill(rec)
                    .border(
                        1.0,
                        if is_last {
                            theme.color_border_secondary
                        } else {
                            theme.primary.border
                        },
                    )
                    .cursor(Cursor::Pointer)
                    .focusable(true)
                    .keyboard_focus_only()
                    .press_on_return()
                    .center()
                    .on_press(TxHandler::from_erased(move |_, _| {
                        st_b.update(&sc_b, &k_b, TreemapUiState::default, |u| {
                            u.drill_path = target_path.clone();
                            u.hover_id = None;
                            u.selected_id = None;
                        });
                    }))
                    .child(text(lbl.clone()).font(TextStyle::new(10.5, 500.0).lh(13.0)).color(fg)),
            );
            if !is_last {
                bc = bc.child(
                    text("/")
                        .font(TextStyle::new(10.5, 400.0).lh(13.0))
                        .color(ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark)),
                );
            }
        }
        if self.drill_depth_badge && !active_drill.is_empty() {
            let depth_lbl = format!("L{}", active_drill.len());
            let d_fg = ensure_chart_aa_contrast(theme.primary.text, theme.primary.bg, theme.dark);
            bc = bc.child(
                el().key(format!("{}/depth-badge", self.key))
                    .px(6.0)
                    .h(18.0)
                    .radius(4.0)
                    .fill(theme.primary.bg)
                    .border(1.0, theme.primary.border)
                    .center()
                    .inert()
                    .child(
                        text(depth_lbl)
                            .font(theme.font_tabular(9.5).lh(12.0))
                            .color(d_fg),
                    ),
            );
        }
        let bc = self.parts.apply_part(TreemapPart::Breadcrumb, bc, theme);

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
        header = header.child(bc);
        let header = self.parts.apply_part(TreemapPart::Header, header, theme);

        let (st_esc, sc_esc, k_esc) = (store, scope, self.key.clone());
        let root = col()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .padding(14.0)
            .gap(10.0)
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary)
            .on_escape_handler(TxHandler::from_erased(move |_, _| {
                st_esc.update(&sc_esc, &k_esc, TreemapUiState::default, |u| {
                    if u.selected_id.is_some() {
                        u.selected_id = None;
                    } else {
                        u.drill_path.pop();
                        u.hover_id = None;
                    }
                });
            }))
            .child(header)
            .child(plot_wrap);

        self.parts.apply_root(root, theme)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::AntTheme;

    #[test]
    fn treemap_total_value_and_builds_light_dark() {
        let nodes = vec![
            TreemapNode::group(
                "grp",
                "Group",
                vec![
                    TreemapNode::leaf("c1", "One", 40.0),
                    TreemapNode::leaf("c2", "Two", 60.0),
                ],
            ),
            TreemapNode::leaf("solo", "Solo", 25.0),
        ];
        assert!((nodes[0].total_value() - 100.0).abs() < 1e-6);
        for (theme, loc) in [
            (AntTheme::light(), AntLocale::en_us()),
            (AntTheme::dark(), AntLocale::zh_cn()),
        ] {
            let cx = UiCtx::standalone_with(&theme, &loc);
            let _ = TreemapChart::new("tm-test", nodes.clone())
                .title("TM")
                .drill_depth_badge(true)
                .build(&cx);
            let _ = TreemapChart::new("tm-empty", vec![]).build(&cx);
        }
    }
}
