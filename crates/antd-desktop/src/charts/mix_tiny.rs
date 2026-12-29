//! Multi-view composite container [`MixChart`] (`@ant-design/plots` `Mix`) and ultra-compact
//! horizontal [`TinyProgress`] micro-chart (`@ant-design/plots` `Tiny.Progress`). Strict `0-FPS`
//! idle by default.

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::locale::is_zh_cn_tag;
use antd_tokens::types::mix;
use rune::{
    Color, Cursor, El, LineCap, PointerEvent, PointerHandler, Shape, TextStyle, TxHandler,
    canvas_with, col, el, row, text,
};

use super::common::{ChartTooltipRow, build_chip_button};
use super::plot_kit::{
    ChartAnimate, TooltipPlacement, chart_enter_progress, render_gliding_tooltip_with_placement,
};
use super::theme::{chart_recessed, chart_surface, ensure_chart_aa_contrast};

/// Spatial arrangement mode for [`MixChart`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MixLayout {
    Grid(usize),
    Row,
    Column,
    #[default]
    MasterDetail,
}

/// One embedded dashboard panel rendered inside [`MixChart`].
pub struct MixView {
    pub id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub span: usize,
    pub content: El,
}

impl MixView {
    pub fn new(id: impl Into<String>, title: impl Into<String>, content: El) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            subtitle: None,
            span: 1,
            content,
        }
    }

    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    pub fn span(mut self, span: usize) -> Self {
        self.span = span.clamp(1, 4);
        self
    }
}

#[derive(Clone, Debug, Default)]
struct MixUiState {
    layout_override: Option<MixLayout>,
    focused_id: Option<String>,
}

/// Semantic sub-parts exposed by [`MixChart`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MixPart {
    Root,
    Header,
    Body,
    Card,
    CardHeader,
}

/// Packs `(view_index, span)` items greedily into rows of up to `cols` columns.
fn pack_grid_rows(spans: &[usize], cols: usize) -> Vec<(Vec<(usize, usize)>, usize)> {
    let c = cols.clamp(1, 4);
    let mut rows = Vec::new();
    let mut cur: Vec<(usize, usize)> = Vec::new();
    let mut used = 0usize;
    for (idx, &raw_span) in spans.iter().enumerate() {
        let s = raw_span.clamp(1, c);
        if used > 0 && used + s > c {
            rows.push((std::mem::take(&mut cur), c.saturating_sub(used)));
            used = 0;
        }
        cur.push((idx, s));
        used += s;
        if used >= c {
            rows.push((std::mem::take(&mut cur), 0));
            used = 0;
        }
    }
    if !cur.is_empty() {
        rows.push((cur, c.saturating_sub(used)));
    }
    rows
}

/// Multi-view composite dashboard layout container (`@ant-design/plots` `Mix`) with layout
/// switcher chips and per-view focus/maximize (`Esc` restores all views).
pub struct MixChart {
    key: String,
    title: Option<String>,
    views: Vec<MixView>,
    layout: Option<MixLayout>,
    default_layout: MixLayout,
    show_layout_toggle: bool,
    show_focus_toggle: bool,
    gap: f32,
    animate: ChartAnimate,
    replay_token: u64,
    parts: PartModifiers<MixPart>,
}

impl MixChart {
    pub fn new(key: impl Into<String>, views: Vec<MixView>) -> Self {
        Self {
            key: key.into(),
            title: None,
            views,
            layout: None,
            default_layout: MixLayout::Grid(2),
            show_layout_toggle: true,
            show_focus_toggle: true,
            gap: 12.0,
            animate: ChartAnimate::fade_in(),
            replay_token: 0,
            parts: PartModifiers::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn layout(mut self, layout: MixLayout) -> Self {
        self.layout = Some(layout);
        self
    }

    pub fn default_layout(mut self, layout: MixLayout) -> Self {
        self.default_layout = layout;
        self
    }

    pub fn show_layout_toggle(mut self, show: bool) -> Self {
        self.show_layout_toggle = show;
        self
    }

    pub fn show_focus_toggle(mut self, show: bool) -> Self {
        self.show_focus_toggle = show;
        self
    }

    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap.clamp(4.0, 28.0);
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

    pub fn parts(mut self, parts: PartModifiers<MixPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let ui = store
            .get::<MixUiState>(&scope, &self.key)
            .unwrap_or_default();

        let bg = chart_surface(theme);
        let rec = chart_recessed(theme);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);
        let ctrl_layout = self.layout.is_some();
        let default_cols = match self.layout.unwrap_or(self.default_layout) {
            MixLayout::Grid(c) => c.clamp(1, 4),
            _ => 2,
        };
        let active_layout = self
            .layout
            .unwrap_or_else(|| ui.layout_override.unwrap_or(self.default_layout));
        let focused_idx = ui
            .focused_id
            .as_deref()
            .and_then(|fid| self.views.iter().position(|v| v.id == fid));

        let mut root = col()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .gap(self.gap)
            .clip_x();

        if focused_idx.is_some() {
            let (st_esc, sc_esc, k_esc) = (store.clone(), scope.clone(), self.key.clone());
            root = root.on_escape_handler(TxHandler::from_erased(move |_, _| {
                st_esc.update(&sc_esc, &k_esc, MixUiState::default, |u| {
                    u.focused_id = None;
                });
            }));
        }

        let has_hdr = self.title.is_some() || (self.show_layout_toggle && !ctrl_layout) || focused_idx.is_some();
        if has_hdr {
            let mut hdr = row()
                .w_full()
                .min_w(0.0)
                .flex_wrap()
                .gap(8.0)
                .justify_between()
                .center_y();
            let mut left_hdr = row().grow(1.0).min_w(0.0).gap(8.0).center_y();
            if let Some(t) = self.title {
                left_hdr = left_hdr.child(
                    text(t)
                        .font(theme.font_strong())
                        .color(theme.color_text)
                        .truncate(),
                );
            }
            if focused_idx.is_some() {
                let badge_bg = rec;
                let badge_fg = ensure_chart_aa_contrast(theme.color_text_secondary, badge_bg, theme.dark);
                left_hdr = left_hdr.child(
                    el().px(6.0)
                        .h(20.0)
                        .radius(theme.border_radius_sm)
                        .fill(badge_bg)
                        .border(1.0, theme.color_border_secondary)
                        .center()
                        .shrink_by(0.0)
                        .child(
                            text(if is_zh { "Esc 还原" } else { "Esc to restore" })
                                .font(TextStyle::new(10.0, 500.0).lh(13.0))
                                .color(badge_fg),
                        ),
                );
            }
            hdr = hdr.child(left_hdr);

            if self.show_layout_toggle && !ctrl_layout && focused_idx.is_none() {
                let options = [
                    (MixLayout::Grid(default_cols), if is_zh { "网格" } else { "Grid" }),
                    (MixLayout::Row, if is_zh { "横向" } else { "Row" }),
                    (MixLayout::Column, if is_zh { "纵向" } else { "Column" }),
                    (MixLayout::MasterDetail, if is_zh { "主从" } else { "Master" }),
                ];
                let mut chips = row().gap(4.0).center_y().shrink_by(0.0);
                for (li, (lay, lbl)) in options.into_iter().enumerate() {
                    let is_act = matches!(
                        (active_layout, lay),
                        (MixLayout::Grid(_), MixLayout::Grid(_))
                    ) || active_layout == lay;
                    let (st_l, sc_l, k_l) = (store.clone(), scope.clone(), self.key.clone());
                    chips = chips.child(build_chip_button(
                        format!("{}/layout-{li}", self.key),
                        lbl,
                        is_act,
                        theme,
                        TxHandler::from_erased(move |_, _| {
                            st_l.update(&sc_l, &k_l, MixUiState::default, |u| {
                                u.layout_override = Some(lay);
                            });
                        }),
                    ));
                }
                hdr = hdr.child(chips);
            }
            root = root.child(self.parts.apply_part(MixPart::Header, hdr, theme));
        }

        if self.views.is_empty() {
            let empty_card = el()
                .key(format!("{}/empty", self.key))
                .w_full()
                .min_w(0.0)
                .h(140.0)
                .radius(theme.border_radius_lg)
                .fill(bg)
                .border(1.0, theme.color_border_secondary)
                .center()
                .child(
                    text(if is_zh { "暂无视图" } else { "No views" })
                        .font(theme.font_sm())
                        .color(sec_fg),
                );
            root = root.child(self.parts.apply_part(MixPart::Body, empty_card, theme));
            return self.parts.apply_root(root, theme);
        }

        let build_card = |view: MixView, is_focused: bool| -> El {
            let vid_btn = view.id.clone();
            let mut chdr = row()
                .w_full()
                .min_w(0.0)
                .gap(8.0)
                .justify_between()
                .center_y();
            let mut titles = col().grow(1.0).min_w(0.0).gap(1.0);
            titles = titles.child(
                text(view.title.clone())
                    .font(TextStyle::new(12.5, 600.0).lh(17.0))
                    .color(theme.color_text)
                    .truncate(),
            );
            if let Some(sub) = view.subtitle {
                titles = titles.child(
                    text(sub)
                        .font(TextStyle::new(10.5, 400.0).lh(14.0))
                        .color(sec_fg)
                        .truncate(),
                );
            }
            chdr = chdr.child(titles);
            if self.show_focus_toggle {
                let (st_f, sc_f, k_f) = (store.clone(), scope.clone(), self.key.clone());
                let btn_lbl = if is_focused {
                    if is_zh { "还原" } else { "Restore" }
                } else if is_zh {
                    "聚焦"
                } else {
                    "Focus"
                };
                let next_focus = if is_focused { None } else { Some(vid_btn.clone()) };
                let a11y = format!("{btn_lbl} {}", view.title);
                let focus_btn = el()
                    .key(format!("{}/focus-{}", self.key, view.id))
                    .role("button")
                    .label(a11y)
                    .px(7.0)
                    .h(22.0)
                    .radius(theme.border_radius_sm)
                    .fill(if is_focused { theme.primary.bg } else { rec })
                    .border(
                        1.0,
                        if is_focused {
                            theme.primary.border
                        } else {
                            theme.color_border_secondary
                        },
                    )
                    .cursor(Cursor::Pointer)
                    .focusable(true)
                    .keyboard_focus_only()
                    .press_on_return()
                    .center()
                    .shrink_by(0.0)
                    .on_press(TxHandler::from_erased(move |_, _| {
                        st_f.update(&sc_f, &k_f, MixUiState::default, |u| {
                            u.focused_id = next_focus.clone();
                        });
                    }))
                    .child(
                        text(btn_lbl.to_owned())
                            .font(TextStyle::new(10.5, 500.0).lh(14.0))
                            .color(ensure_chart_aa_contrast(
                                if is_focused {
                                    theme.primary.text
                                } else {
                                    theme.color_text_secondary
                                },
                                if is_focused { theme.primary.bg } else { rec },
                                theme.dark,
                            )),
                    );
                chdr = chdr.child(focus_btn);
            }
            let card = col()
                .key(format!("{}/card-{}", self.key, view.id))
                .w_full()
                .min_w(0.0)
                .padding(12.0)
                .gap(8.0)
                .radius(theme.border_radius_lg)
                .fill(bg)
                .border(1.0, if is_focused { theme.primary.border } else { theme.color_border_secondary })
                .clip_x()
                .child(self.parts.apply_part(MixPart::CardHeader, chdr, theme))
                .child(el().w_full().min_w(0.0).clip_x().child(view.content));
            self.parts.apply_part(MixPart::Card, card, theme)
        };

        let body = if let Some(fi) = focused_idx {
            let mut views = self.views;
            let chosen = views.swap_remove(fi);
            el().w_full().min_w(0.0).child(build_card(chosen, true))
        } else {
            match active_layout {
                MixLayout::Column => {
                    let mut c = col().w_full().min_w(0.0).gap(self.gap);
                    for v in self.views {
                        c = c.child(build_card(v, false));
                    }
                    c
                }
                MixLayout::Row => {
                    let mut r = row().w_full().min_w(0.0).flex_wrap().gap(self.gap);
                    for v in self.views {
                        let span = v.span.max(1) as f32;
                        r = r.child(el().grow(span).min_w(220.0).child(build_card(v, false)));
                    }
                    r
                }
                MixLayout::Grid(cols) => {
                    let c = cols.clamp(1, 4);
                    let spans: Vec<usize> = self.views.iter().map(|v| v.span).collect();
                    let packed = pack_grid_rows(&spans, c);
                    let mut slots: Vec<Option<MixView>> = self.views.into_iter().map(Some).collect();
                    let mut grid_col = col().w_full().min_w(0.0).gap(self.gap);
                    for (ri, (row_items, rem)) in packed.into_iter().enumerate() {
                        let mut r = row().key(format!("{}/grid-row-{ri}", self.key)).w_full().min_w(0.0).flex_wrap().gap(self.gap);
                        for (idx, span) in row_items {
                            if let Some(v) = slots[idx].take() {
                                let min_w = if c == 1 { 0.0 } else { 240.0 };
                                r = r.child(el().grow(span as f32).min_w(min_w).child(build_card(v, false)));
                            }
                        }
                        if rem > 0 {
                            r = r.child(el().grow(rem as f32).min_w(0.0));
                        }
                        grid_col = grid_col.child(r);
                    }
                    grid_col
                }
                MixLayout::MasterDetail => {
                    let mut iter = self.views.into_iter();
                    let mut layout_col = col().w_full().min_w(0.0).gap(self.gap);
                    if let Some(master) = iter.next() {
                        layout_col = layout_col.child(build_card(master, false));
                    }
                    let rest: Vec<MixView> = iter.collect();
                    if !rest.is_empty() {
                        let mut detail_row = row().w_full().min_w(0.0).flex_wrap().gap(self.gap);
                        for v in rest {
                            let span = v.span.max(1) as f32;
                            detail_row = detail_row.child(el().grow(span).min_w(240.0).child(build_card(v, false)));
                        }
                        layout_col = layout_col.child(detail_row);
                    }
                    layout_col
                }
            }
        };

        let enter_anim = chart_enter_progress(cx, &self.key, self.animate, self.replay_token);
        let body_el = self.parts.apply_part(MixPart::Body, body, theme);
        let body_el = if enter_anim.is_active()
            && let Some(tw) = enter_anim.progress_tween()
        {
            body_el.live_opacity(tw)
        } else {
            body_el
        };
        root = root.child(body_el);
        self.parts.apply_root(root, theme)
    }
}

/// Normalizes progress value accepting either `0.0..=1.0` or `0.0..=100.0` (scaled when `> 1.0`).
fn normalize_percent(raw: f64) -> f64 {
    if !raw.is_finite() {
        0.0
    } else if raw > 1.0 {
        (raw / 100.0).clamp(0.0, 1.0)
    } else {
        raw.clamp(0.0, 1.0)
    }
}

/// Semantic sub-parts exposed by [`TinyProgress`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TinyProgressPart {
    Root,
    Bar,
    Label,
}

#[derive(Clone, Copy, Debug, Default)]
struct TinyProgressUiState {
    hovered: bool,
    hover_x: f32,
    layout_rect: Option<[f32; 4]>,
}

/// Ultra-compact inline horizontal progress bar micro-chart (`@ant-design/plots` `Tiny.Progress`)
/// rendered via `canvas_with` with optional target marker tick, unclipped hover tooltip, and
/// strict `0-FPS` idle.
pub struct TinyProgress {
    key: String,
    percent: f64,
    width: f32,
    height: f32,
    color: Option<Color>,
    trail_color: Option<Color>,
    target: Option<f64>,
    show_percent: bool,
    show_tooltip: bool,
    radius: Option<f32>,
    label: Option<String>,
    animate: ChartAnimate,
    replay_token: u64,
    parts: PartModifiers<TinyProgressPart>,
}

impl TinyProgress {
    /// Creates a compact horizontal progress bar micro-chart. Accepts `0.0..=1.0` (or
    /// `0.0..=100.0`, automatically scaled when `percent > 1.0`, matching `RingProgress`).
    pub fn new(key: impl Into<String>, percent: f64) -> Self {
        Self {
            key: key.into(),
            percent: normalize_percent(percent),
            width: 140.0,
            height: 14.0,
            color: None,
            trail_color: None,
            target: None,
            show_percent: true,
            show_tooltip: true,
            radius: None,
            label: None,
            animate: ChartAnimate::scale_in_x(),
            replay_token: 0,
            parts: PartModifiers::new(),
        }
    }

    pub fn show_tooltip(mut self, show: bool) -> Self {
        self.show_tooltip = show;
        self
    }

    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.width = width.max(24.0);
        self.height = height.max(6.0);
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn trail_color(mut self, color: Color) -> Self {
        self.trail_color = Some(color);
        self
    }

    pub fn target(mut self, target: f64) -> Self {
        self.target = if target.is_finite() {
            Some(normalize_percent(target))
        } else {
            None
        };
        self
    }

    pub fn show_percent(mut self, show: bool) -> Self {
        self.show_percent = show;
        self
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = Some(radius.max(0.0));
        self
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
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

    pub fn parts(mut self, parts: PartModifiers<TinyProgressPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let bg = chart_surface(theme);
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let ui = store
            .get::<TinyProgressUiState>(&scope, &self.key)
            .unwrap_or_default();

        let base_color = self.color.unwrap_or(theme.primary.base);
        let active_color = if ui.hovered {
            mix(Color::WHITE, base_color, 0.16)
        } else {
            base_color
        };
        let trail_color = self.trail_color.unwrap_or(theme.color_fill_secondary);
        let ink_color = theme.color_text;
        let pct = self.percent;
        let target = self.target;
        let rad_override = self.radius;
        let w = self.width;
        let h = self.height;

        let enter_anim = chart_enter_progress(cx, &self.key, self.animate, self.replay_token);
        let fill_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
            let cw = sz[0].max(1.0);
            let ch = sz[1].max(1.0);
            let r = rad_override.unwrap_or(ch * 0.5).min(ch * 0.5);
            let mut shape = Shape::with_capacity(2);
            if pct > 0.0 {
                let fw = (cw * pct as f32).max(2.0).min(cw);
                let fr = r.min(fw * 0.5);
                shape = shape.rounded_rect([0.0, 0.0, fw, ch], fr, active_color);
            }
            shape
        })
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert();
        let revealed_fill = enter_anim.wrap_plot(&self.key, fill_canvas);

        let target_canvas = target.map(|t| {
            canvas_with(move |sz: [f32; 2], _sc: f32| {
                let cw = sz[0].max(1.0);
                let ch = sz[1].max(1.0);
                let tx = (cw * t as f32).clamp(1.5, (cw - 1.5).max(1.5));
                Shape::with_capacity(2)
                    .segment([tx, 0.0], [tx, ch], 3.4, LineCap::Butt, bg.alpha(0.85))
                    .segment([tx, 0.0], [tx, ch], 1.8, LineCap::Butt, ink_color)
            })
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert()
        });

        let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
        let (st_mv, sc_mv, k_mv) = (store.clone(), scope.clone(), self.key.clone());
        let (st_h, sc_h, k_h) = (store.clone(), scope.clone(), self.key.clone());
        let (st_lay, sc_lay, k_lay) = (store, scope, self.key.clone());
        let mut bar_wrap = el()
            .key(format!("{}/bar", self.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .fill(trail_color)
            .clip_rounded(self.radius.unwrap_or(h * 0.5).min(h * 0.5))
            .on_pointer_move_local_handler(PointerHandler::from_erased(
                move |_, ev: PointerEvent, _| {
                    let cur = st_mv
                        .get::<TinyProgressUiState>(&sc_mv, &k_mv)
                        .unwrap_or_default();
                    if !cur.hovered || (ev.x - cur.hover_x).abs() > 6.0 {
                        st_mv.update(&sc_mv, &k_mv, TinyProgressUiState::default, |u| {
                            u.hovered = true;
                            u.hover_x = ev.x;
                        });
                    }
                },
            ))
            .on_hover_change_any(move |inside, _| {
                let prev = st_h
                    .get::<TinyProgressUiState>(&sc_h, &k_h)
                    .unwrap_or_default()
                    .hovered;
                if prev != inside {
                    st_h.update(&sc_h, &k_h, TinyProgressUiState::default, |u| {
                        u.hovered = inside;
                    });
                }
            })
            .child(revealed_fill);
        if let Some(tc) = target_canvas {
            bar_wrap = bar_wrap.child(tc);
        }

        let bar_clipped = self.parts.apply_part(TinyProgressPart::Bar, bar_wrap, theme);
        let pct_str = format!("{:.0}%", pct * 100.0);
        let tip_content = if self.show_tooltip && ui.hovered {
            let mut rows = vec![ChartTooltipRow::new(
                if is_zh { "当前进度" } else { "Progress" },
                pct_str.clone(),
                Some(base_color),
            )];
            if let Some(t) = target {
                rows.push(ChartTooltipRow::new(
                    if is_zh { "目标" } else { "Target" },
                    format!("{:.0}%", t * 100.0),
                    None,
                ));
            }
            let title = self
                .label
                .clone()
                .unwrap_or_else(|| if is_zh { "进度" } else { "Progress" }.into());
            Some((title, rows, [ui.hover_x.clamp(0.0, w), h * 0.5]))
        } else {
            None
        };
        let tip = render_gliding_tooltip_with_placement(
            cx,
            &self.key,
            tip_content,
            [w, h],
            TooltipPlacement::Top,
            ui.layout_rect,
        );
        let bar_el = el()
            .size(w, h)
            .shrink_by(0.0)
            .on_layout_any(move |rect, _| {
                if rect[2] > 4.0 && rect[3] > 4.0 {
                    let mut cur = st_lay
                        .get::<TinyProgressUiState>(&sc_lay, &k_lay)
                        .unwrap_or_default();
                    let changed = cur.layout_rect.is_none_or(|p| {
                        (p[0] - rect[0]).abs() > 1.5
                            || (p[1] - rect[1]).abs() > 1.5
                            || (p[2] - rect[2]).abs() > 1.5
                            || (p[3] - rect[3]).abs() > 1.5
                    });
                    if changed {
                        cur.layout_rect = Some(rect);
                        st_lay.set_silent(&sc_lay, &k_lay, cur);
                    }
                }
            })
            .child(bar_clipped)
            .child(tip);
        let a11y = match &self.label {
            Some(l) => format!("{l} {pct_str}"),
            None => format!("TinyProgress {pct_str}"),
        };

        let mut root = row()
            .key(self.key.clone())
            .role("img")
            .label(a11y)
            .gap(8.0)
            .center_y()
            .shrink_by(0.0)
            .child(bar_el);

        if self.show_percent {
            let lbl_fg = if ui.hovered {
                ensure_chart_aa_contrast(theme.color_text, bg, theme.dark)
            } else {
                ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark)
            };
            let lbl = el().key(format!("{}/label", self.key)).shrink_by(0.0).child(
                text(pct_str)
                    .font(theme.font_tabular(11.0).lh(14.0))
                    .color(lbl_fg),
            );
            root = root.child(self.parts.apply_part(TinyProgressPart::Label, lbl, theme));
        }

        self.parts.apply_root(root, theme)
    }
}

#[cfg(test)]
mod tests {
    use antd_tokens::theme::AntTheme;

    use super::*;

    #[test]
    fn percent_normalization_handles_edge_cases() {
        assert_eq!(normalize_percent(0.0), 0.0);
        assert_eq!(normalize_percent(0.45), 0.45);
        assert_eq!(normalize_percent(1.0), 1.0);
        assert_eq!(normalize_percent(72.0), 0.72);
        assert_eq!(normalize_percent(180.0), 1.0);
        assert_eq!(normalize_percent(-10.0), 0.0);
        assert_eq!(normalize_percent(f64::NAN), 0.0);
        assert_eq!(normalize_percent(f64::INFINITY), 0.0);
    }

    #[test]
    fn pack_grid_rows_respects_spans() {
        assert!(pack_grid_rows(&[], 2).is_empty());
        let rows = pack_grid_rows(&[1, 1, 2, 1], 2);
        assert_eq!(rows, vec![(vec![(0, 1), (1, 1)], 0), (vec![(2, 2)], 0), (vec![(3, 1)], 1)]);
        let overflow = pack_grid_rows(&[5], 2);
        assert_eq!(overflow, vec![(vec![(0, 2)], 0)]);
    }

    #[test]
    fn builds_mix_and_tiny_progress_light_and_dark() {
        for theme in [AntTheme::light(), AntTheme::dark()] {
            let cx = UiCtx::standalone(&theme);
            for lay in [
                MixLayout::Grid(2),
                MixLayout::Row,
                MixLayout::Column,
                MixLayout::MasterDetail,
            ] {
                let views = vec![
                    MixView::new("v1", "Traffic", el().h(40.0)).subtitle("RPM").span(2),
                    MixView::new("v2", "Errors", el().h(40.0)),
                    MixView::new("v3", "Latency", el().h(40.0)),
                ];
                let _ = MixChart::new("mix-test", views)
                    .title("Overview")
                    .layout(lay)
                    .build(&cx);
            }
            let _ = MixChart::new("mix-empty", vec![]).build(&cx);
            let _ = TinyProgress::new("tp-1", 0.68)
                .size(160.0, 14.0)
                .target(0.85)
                .label("Quota")
                .show_tooltip(true)
                .build(&cx);
            let _ = TinyProgress::new("tp-2", 75.0)
                .show_percent(false)
                .show_tooltip(false)
                .build(&cx);
            let _ = TinyProgress::new("tp-zero", 0.0).build(&cx);
            let _ = TinyProgress::new("tp-nan", f64::NAN).build(&cx);
        }
    }
}
