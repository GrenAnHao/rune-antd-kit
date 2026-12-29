//! [`BulletChart`] (qualitative background bands + actual bar + target tick mark + variance +
//! `on_select`) and [`WaterfallChart`] (auto-accumulating start/delta/total bars with dashed
//! connector lines + variance labels + `on_select`). Strict `0-FPS` idle.

use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::locale::is_zh_cn_tag;
use rune::{
    BoolHandler, Color, Cursor, Drag, DragHandler, El, LineCap, Phase, PointerEvent,
    PointerHandler, Shape, StateAccess, TextStyle, Tx, TxHandler, canvas_with, col, el, row, text,
};

use super::common::{ChartTooltipRow, paint_dashed_segment};
use super::plot_kit::{
    ChartAnimate, ChartHoverEvent, ChartHoverFn, ChartInteraction, ChartLinkFocus, ChartLinkGroup,
    HighlightMode, chart_enter_progress, chart_hover_cb, nearest_band_index,
    render_gliding_tooltip_placed, resolve_state_token,
};
use super::theme::{
    chart_hover_band, chart_palette_10, chart_recessed, chart_surface, compute_nice_bounds,
    ensure_chart_aa_contrast, format_chart_number,
};
use crate::locale::DesktopLocale;

/// One qualitative range band inside [`BulletItem`].
#[derive(Clone, Debug)]
pub struct BulletRange {
    pub label: String,
    pub max: f64,
    pub color: Option<Color>,
}

impl BulletRange {
    pub fn new(label: impl Into<String>, max: f64) -> Self {
        Self {
            label: label.into(),
            max: if max.is_finite() { max.max(0.0) } else { 0.0 },
            color: None,
        }
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

/// Axis orientation for [`BulletChart`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BulletOrientation {
    #[default]
    Horizontal,
    Vertical,
}

/// One metric row displayed in [`BulletChart`].
#[derive(Clone, Debug)]
pub struct BulletItem {
    pub label: String,
    pub actual: f64,
    /// Optional grouped multi-measure values rendered side-by-side instead of a single `actual` bar.
    pub measures: Vec<f64>,
    pub target: f64,
    pub ranges: Vec<BulletRange>,
    pub color: Option<Color>,
}

impl BulletItem {
    pub fn new(
        label: impl Into<String>,
        actual: f64,
        target: f64,
        ranges: Vec<BulletRange>,
    ) -> Self {
        Self {
            label: label.into(),
            actual: if actual.is_finite() { actual.max(0.0) } else { 0.0 },
            measures: Vec::new(),
            target: if target.is_finite() { target.max(0.0) } else { 0.0 },
            ranges,
            color: None,
        }
    }

    /// Configures grouped multi-measure bars on this bullet item.
    pub fn measures(mut self, measures: Vec<f64>) -> Self {
        self.measures = measures
            .into_iter()
            .map(|v| if v.is_finite() { v.max(0.0) } else { 0.0 })
            .collect();
        if let Some(&first) = self.measures.first() {
            self.actual = first;
        }
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn variance(&self) -> f64 {
        self.actual - self.target
    }

    fn effective_measures(&self) -> Vec<f64> {
        if self.measures.is_empty() {
            vec![self.actual]
        } else {
            self.measures.clone()
        }
    }
}

/// Payload emitted when a row is clicked inside [`BulletChart`].
#[derive(Clone, Debug)]
pub struct BulletSelectEvent {
    pub index: usize,
    pub label: String,
    pub actual: f64,
    pub target: f64,
    pub variance: f64,
}

/// Type-erased selection handler for [`BulletChart`].
pub type BulletSelectFn = Rc<dyn Fn(StateAccess<'_>, BulletSelectEvent, &mut Tx)>;

#[inline]
fn scale_alpha(c: Color, mul: f32) -> Color {
    Color {
        a: (c.a * mul).clamp(0.0, 1.0),
        ..c
    }
}

#[derive(Clone, Copy, Debug)]
struct BulletUiState {
    hover_idx: Option<usize>,
    hover_pos: [f32; 2],
    selected_idx: Option<usize>,
    selected_initialized: bool,
    tooltip_dismissed: bool,
    measured_w: f32,
    measured_h: f32,
}

impl Default for BulletUiState {
    fn default() -> Self {
        Self {
            hover_idx: None,
            hover_pos: [0.0, 0.0],
            selected_idx: None,
            selected_initialized: false,
            tooltip_dismissed: false,
            measured_w: 520.0,
            measured_h: 160.0,
        }
    }
}

/// Semantic sub-parts exposed by [`BulletChart`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BulletPart {
    Root,
    Header,
    Rows,
    Tooltip,
}

/// Multi-row bullet chart (`@ant-design/plots` `Bullet`).
pub struct BulletChart {
    key: String,
    title: Option<String>,
    items: Vec<BulletItem>,
    orientation: BulletOrientation,
    unit: String,
    decimals: usize,
    row_height: f32,
    interaction: ChartInteraction,
    animate: ChartAnimate,
    replay_token: u64,
    default_selected: Option<String>,
    default_tooltip: Option<usize>,
    on_select: Option<BulletSelectFn>,
    on_hover: Option<ChartHoverFn>,
    parts: PartModifiers<BulletPart>,
}

impl BulletChart {
    pub fn new(key: impl Into<String>, items: Vec<BulletItem>) -> Self {
        Self {
            key: key.into(),
            title: None,
            items,
            orientation: BulletOrientation::Horizontal,
            unit: String::new(),
            decimals: 0,
            row_height: 30.0,
            interaction: ChartInteraction::default(),
            animate: ChartAnimate::scale_in_x(),
            replay_token: 0,
            default_selected: None,
            default_tooltip: None,
            on_select: None,
            on_hover: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn orientation(mut self, orientation: BulletOrientation) -> Self {
        self.orientation = orientation;
        self
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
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

    pub fn row_height(mut self, height: f32) -> Self {
        self.row_height = height.clamp(22.0, 48.0);
        self
    }

    pub fn on_select<S: 'static>(
        mut self,
        f: impl Fn(&mut S, BulletSelectEvent, &mut Tx) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(move |sa, ev, tx| {
            f(sa.downcast::<S>(), ev, tx);
        }));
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

    pub fn element_highlight(mut self, enabled: bool) -> Self {
        self.interaction = self.interaction.element_highlight(enabled);
        self
    }

    pub fn highlight_mode(mut self, mode: HighlightMode) -> Self {
        self.interaction = self.interaction.highlight_mode(mode);
        self
    }

    pub fn default_selected(mut self, key: impl Into<String>) -> Self {
        self.default_selected = Some(key.into());
        self
    }

    pub fn default_tooltip(mut self, index: usize) -> Self {
        self.default_tooltip = Some(index);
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

    pub fn parts(mut self, parts: PartModifiers<BulletPart>) -> Self {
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
        let mut ui = store
            .get::<BulletUiState>(&scope, &self.key)
            .unwrap_or_default();
        if !ui.selected_initialized {
            if let Some(ref def_sel) = self.default_selected {
                ui.selected_idx = def_sel
                    .rsplit(':')
                    .next()
                    .and_then(|s| s.parse::<usize>().ok())
                    .filter(|&i| i < self.items.len())
                    .or_else(|| self.items.iter().position(|it| &it.label == def_sel));
            }
            ui.selected_initialized = true;
            store.set_silent(&scope, &self.key, ui);
        }
        let state_style = self.interaction.state_style;
        let hl_mode = self.interaction.effective_highlight();
        let enter_anim = chart_enter_progress(cx, &self.key, self.animate, self.replay_token);
        let bg = chart_surface(theme);
        let rec = chart_recessed(theme);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);
        let sel_idx = ui.selected_idx.filter(|&i| i < self.items.len());
        let has_sel = sel_idx.is_some();
        let hover_idx = ui.hover_idx.filter(|&i| i < self.items.len());
        let active_idx = hover_idx
            .or(sel_idx)
            .or_else(|| {
                if !ui.tooltip_dismissed {
                    self.default_tooltip.filter(|&i| i < self.items.len())
                } else {
                    None
                }
            });

        let orientation = self.orientation;
        let default_band_colors = if theme.dark {
            [
                scale_alpha(theme.error.base, 0.30),
                scale_alpha(theme.warning.base, 0.28),
                scale_alpha(theme.success.base, 0.26),
            ]
        } else {
            [
                scale_alpha(theme.error.base, 0.16),
                scale_alpha(theme.warning.base, 0.18),
                scale_alpha(theme.success.base, 0.16),
            ]
        };

        let items_count = self.items.len();
        let rows_container = match orientation {
            BulletOrientation::Horizontal => {
                let mut rows_col = col().w_full().min_w(0.0).gap(10.0);
                for (idx, item) in self.items.iter().enumerate() {
                    let measures = item.effective_measures();
                    let max_measure = measures.iter().copied().fold(0.0_f64, f64::max);
                    let max_v = item
                        .ranges
                        .iter()
                        .map(|r| r.max)
                        .fold(max_measure.max(item.target), f64::max)
                        .max(1.0);
                    let is_hov = ui.hover_idx == Some(idx);
                    let is_sel = sel_idx == Some(idx);
                    let (st_p, sc_p, k_p) = (store.clone(), scope.clone(), self.key.clone());
                    let on_sel_row = self.on_select.clone();
                    let ev_item = item.clone();

                    let draw_ranges = item.ranges.clone();
                    let act_c = item.color.unwrap_or(palette[0]);
                    let m_colors: Vec<Color> = (0..measures.len())
                        .map(|mi| {
                            if mi == 0 {
                                act_c
                            } else {
                                palette[(mi + 1) % palette.len()]
                            }
                        })
                        .collect();
                    let draw_measures = measures.clone();
                    let tgt_v = item.target;
                    let tgt_c = theme.color_text;
                    let tok = resolve_state_token(
                        is_sel,
                        has_sel,
                        is_hov,
                        hover_idx.is_some(),
                        hl_mode,
                    );
                    let alpha = tok.opacity(&state_style);

                    let ranges_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
                        let cw = sz[0].max(1.0);
                        let ch = sz[1].max(1.0);
                        let mut sh = Shape::with_capacity(draw_ranges.len());
                        let mut prev = 0.0_f64;
                        for (bi, band) in draw_ranges.iter().enumerate() {
                            let x0 = (prev / max_v).clamp(0.0, 1.0) as f32 * cw;
                            let x1 = (band.max / max_v).clamp(0.0, 1.0) as f32 * cw;
                            prev = band.max;
                            let bc = band
                                .color
                                .unwrap_or(default_band_colors[bi % default_band_colors.len()]);
                            sh = sh.fill(
                                vec![[x0, 2.0], [x1, 2.0], [x1, ch - 2.0], [x0, ch - 2.0]],
                                scale_alpha(bc, alpha),
                            );
                        }
                        sh
                    })
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert();

                    let actual_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
                        let cw = sz[0].max(1.0);
                        let ch = sz[1].max(1.0);
                        let nm = draw_measures.len().max(1);
                        let mut sh = Shape::with_capacity(nm);
                        if nm == 1 {
                            let act_w = (draw_measures[0] / max_v).clamp(0.0, 1.0) as f32 * cw;
                            sh = sh.rounded_rect(
                                [0.0, ch * 0.28, act_w, ch * 0.44],
                                2.0,
                                scale_alpha(m_colors[0], alpha),
                            );
                        } else {
                            let total_h = ch * 0.64;
                            let gap = 2.0_f32;
                            let bh = ((total_h - gap * (nm as f32 - 1.0)) / nm as f32).max(3.0);
                            let y0 = (ch - (bh * nm as f32 + gap * (nm as f32 - 1.0))) * 0.5;
                            for (mi, &mv) in draw_measures.iter().enumerate() {
                                let mw = (mv / max_v).clamp(0.0, 1.0) as f32 * cw;
                                let my = y0 + mi as f32 * (bh + gap);
                                sh = sh.rounded_rect([0.0, my, mw, bh], 1.5, scale_alpha(m_colors[mi], alpha));
                            }
                        }
                        sh
                    })
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert();
                    let revealed_actual = enter_anim.wrap_plot(&format!("{}/row-{idx}", self.key), actual_canvas);

                    let target_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
                        let cw = sz[0].max(1.0);
                        let ch = sz[1].max(1.0);
                        let tgt_x = (tgt_v / max_v).clamp(0.0, 1.0) as f32 * cw;
                        Shape::with_capacity(1).segment([tgt_x, 3.0], [tgt_x, ch - 3.0], 2.2, LineCap::Butt, tgt_c)
                    })
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert();

                    let variance = item.variance();
                    let var_c = if variance >= 0.0 {
                        ensure_chart_aa_contrast(theme.success.base, bg, theme.dark)
                    } else {
                        ensure_chart_aa_contrast(theme.error.base, bg, theme.dark)
                    };
                    let var_sign = if variance > 0.0 { "+" } else { "" };

                    let r_el = row()
                        .key(format!("{}/row-{idx}", self.key))
                        .role("button")
                        .label(format!("{} {}", item.label, format_chart_number(item.actual, self.decimals)))
                        .w_full()
                        .min_w(0.0)
                        .gap(10.0)
                        .center_y()
                        .px(6.0)
                        .py(3.0)
                        .radius(4.0)
                        .fill(if is_hov || is_sel { rec } else { Color::TRANSPARENT })
                        .border(
                            if is_sel { state_style.selected_border_width } else { 0.0 },
                            if is_sel { theme.primary.border } else { Color::TRANSPARENT },
                        )
                        .cursor(Cursor::Pointer)
                        .focusable(true)
                        .keyboard_focus_only()
                        .press_on_return()
                        .on_press(TxHandler::from_erased(move |sa, tx| {
                            st_p.update(&sc_p, &k_p, BulletUiState::default, |u| {
                                u.selected_idx = if u.selected_idx == Some(idx) { None } else { Some(idx) };
                            });
                            if let Some(cb) = &on_sel_row {
                                cb(
                                    sa,
                                    BulletSelectEvent {
                                        index: idx,
                                        label: ev_item.label.clone(),
                                        actual: ev_item.actual,
                                        target: ev_item.target,
                                        variance,
                                    },
                                    tx,
                                );
                            }
                        }))
                        .child(
                            text(item.label.clone())
                                .w(88.0)
                                .shrink_by(0.0)
                                .font(TextStyle::new(11.5, 500.0).lh(15.0))
                                .color(theme.color_text)
                                .truncate(),
                        )
                        .child(
                            el().grow(1.0)
                                .min_w(120.0)
                                .h(self.row_height)
                                .radius(3.0)
                                .fill(rec)
                                .clip_rounded(0.0)
                                .child(ranges_canvas)
                                .child(revealed_actual)
                                .child(target_canvas),
                        )
                        .child(
                            text(format!(
                                "{}{} / {}{}",
                                format_chart_number(item.actual, self.decimals),
                                self.unit,
                                format_chart_number(item.target, self.decimals),
                                self.unit
                            ))
                            .w(86.0)
                            .shrink_by(0.0)
                            .font(theme.font_tabular(10.5).lh(14.0))
                            .color(sec_fg)
                            .truncate(),
                        )
                        .child(
                            text(format!(
                                "{var_sign}{}{}",
                                format_chart_number(variance, self.decimals),
                                self.unit
                            ))
                            .w(48.0)
                            .shrink_by(0.0)
                            .font(theme.font_tabular(10.5).lh(14.0))
                            .color(var_c)
                            .truncate(),
                        );
                    rows_col = rows_col.child(r_el);
                }
                rows_col
            }
            BulletOrientation::Vertical => {
                let col_h = (self.row_height * 5.0).clamp(140.0, 220.0);
                let mut cols_row = row().w_full().min_w(0.0).gap(10.0).items_end();
                for (idx, item) in self.items.iter().enumerate() {
                    let measures = item.effective_measures();
                    let max_measure = measures.iter().copied().fold(0.0_f64, f64::max);
                    let max_v = item
                        .ranges
                        .iter()
                        .map(|r| r.max)
                        .fold(max_measure.max(item.target), f64::max)
                        .max(1.0);
                    let is_hov = ui.hover_idx == Some(idx);
                    let is_sel = sel_idx == Some(idx);
                    let (st_p, sc_p, k_p) = (store.clone(), scope.clone(), self.key.clone());
                    let on_sel_row = self.on_select.clone();
                    let ev_item = item.clone();
                    let draw_ranges = item.ranges.clone();
                    let act_c = item.color.unwrap_or(palette[0]);
                    let m_colors: Vec<Color> = (0..measures.len())
                        .map(|mi| if mi == 0 { act_c } else { palette[(mi + 1) % palette.len()] })
                        .collect();
                    let draw_measures = measures;
                    let tgt_v = item.target;
                    let tgt_c = theme.color_text;
                    let tok = resolve_state_token(is_sel, has_sel, is_hov, hover_idx.is_some(), hl_mode);
                    let alpha = tok.opacity(&state_style);
                    let variance = item.variance();

                    let ranges_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
                        let cw = sz[0].max(1.0);
                        let ch = sz[1].max(1.0);
                        let mut sh = Shape::with_capacity(draw_ranges.len());
                        let mut prev = 0.0_f64;
                        for (bi, band) in draw_ranges.iter().enumerate() {
                            let y0 = ch * (1.0 - (band.max / max_v).clamp(0.0, 1.0) as f32);
                            let y1 = ch * (1.0 - (prev / max_v).clamp(0.0, 1.0) as f32);
                            prev = band.max;
                            let bc = band
                                .color
                                .unwrap_or(default_band_colors[bi % default_band_colors.len()]);
                            sh = sh.fill(
                                vec![[2.0, y0], [cw - 2.0, y0], [cw - 2.0, y1], [2.0, y1]],
                                scale_alpha(bc, alpha),
                            );
                        }
                        sh
                    })
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert();

                    let actual_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
                        let cw = sz[0].max(1.0);
                        let ch = sz[1].max(1.0);
                        let nm = draw_measures.len().max(1);
                        let mut sh = Shape::with_capacity(nm);
                        let total_w = (cw * 0.56).clamp(12.0, 48.0);
                        let gap = if nm > 1 { 3.0_f32 } else { 0.0 };
                        let bw = ((total_w - gap * (nm as f32 - 1.0)) / nm as f32).max(4.0);
                        let x0 = (cw - (bw * nm as f32 + gap * (nm as f32 - 1.0))) * 0.5;
                        for (mi, &mv) in draw_measures.iter().enumerate() {
                            let bh = (mv / max_v).clamp(0.0, 1.0) as f32 * ch;
                            let mx = x0 + mi as f32 * (bw + gap);
                            sh = sh.rounded_rect([mx, ch - bh, bw, bh], 2.0, scale_alpha(m_colors[mi], alpha));
                        }
                        sh
                    })
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert();
                    let revealed_actual = enter_anim.wrap_plot(&format!("{}/col-{idx}", self.key), actual_canvas);

                    let target_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
                        let cw = sz[0].max(1.0);
                        let ch = sz[1].max(1.0);
                        let tgt_y = ch * (1.0 - (tgt_v / max_v).clamp(0.0, 1.0) as f32);
                        Shape::with_capacity(1).segment([3.0, tgt_y], [cw - 3.0, tgt_y], 2.2, LineCap::Butt, tgt_c)
                    })
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert();

                    let c_el = col()
                        .key(format!("{}/col-{idx}", self.key))
                        .role("button")
                        .label(format!("{} {}", item.label, format_chart_number(item.actual, self.decimals)))
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(6.0)
                        .items_center()
                        .padding(4.0)
                        .radius(4.0)
                        .fill(if is_hov || is_sel { rec } else { Color::TRANSPARENT })
                        .border(
                            if is_sel { state_style.selected_border_width } else { 0.0 },
                            if is_sel { theme.primary.border } else { Color::TRANSPARENT },
                        )
                        .cursor(Cursor::Pointer)
                        .focusable(true)
                        .keyboard_focus_only()
                        .press_on_return()
                        .on_press(TxHandler::from_erased(move |sa, tx| {
                            st_p.update(&sc_p, &k_p, BulletUiState::default, |u| {
                                u.selected_idx = if u.selected_idx == Some(idx) { None } else { Some(idx) };
                            });
                            if let Some(cb) = &on_sel_row {
                                cb(
                                    sa,
                                    BulletSelectEvent {
                                        index: idx,
                                        label: ev_item.label.clone(),
                                        actual: ev_item.actual,
                                        target: ev_item.target,
                                        variance,
                                    },
                                    tx,
                                );
                            }
                        }))
                        .child(
                            el().w_full()
                                .max_w(64.0)
                                .h(col_h)
                                .radius(3.0)
                                .fill(rec)
                                .clip_rounded(0.0)
                                .child(ranges_canvas)
                                .child(revealed_actual)
                                .child(target_canvas),
                        )
                        .child(
                            text(item.label.clone())
                                .font(TextStyle::new(10.5, 500.0).lh(13.0))
                                .color(theme.color_text)
                                .truncate(),
                        )
                        .child(
                            text(format!(
                                "{}{}",
                                format_chart_number(item.actual, self.decimals),
                                self.unit
                            ))
                            .font(theme.font_tabular(10.0).lh(13.0))
                            .color(sec_fg),
                        );
                    cols_row = cols_row.child(c_el);
                }
                cols_row
            }
        };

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
                st_esc.update(&sc_esc, &k_esc, BulletUiState::default, |u| {
                    u.selected_idx = None;
                });
            }));

        if let Some(t) = self.title {
            let hdr = row().w_full().justify_between().center_y().child(
                text(t).font(theme.font_strong()).color(theme.color_text).truncate(),
            ).child(
                text(format!("▮ {}   │ {}", loc.actual, loc.target))
                    .font(theme.font_tabular(10.5).lh(13.0))
                    .color(sec_fg),
            );
            root = root.child(self.parts.apply_part(BulletPart::Header, hdr, theme));
        }

        let (st_lay, sc_lay, k_lay) = (store.clone(), scope.clone(), self.key.clone());
        let (st_mv, sc_mv, k_mv) = (store.clone(), scope.clone(), self.key.clone());
        let (st_ex, sc_ex, k_ex) = (store, scope, self.key.clone());
        let on_hov_mv = self.on_hover.clone();
        let on_hov_ex = self.on_hover.clone();
        let hov_items = self.items.clone();
        let k_ev = self.key.clone();

        let est_rows_h = match orientation {
            BulletOrientation::Horizontal => {
                let n = items_count.max(1);
                n as f32 * (self.row_height + 6.0) + n.saturating_sub(1) as f32 * 10.0
            }
            BulletOrientation::Vertical => (self.row_height * 5.0).clamp(140.0, 220.0) + 46.0,
        };
        let rows_w = if ui.measured_w > 120.0 { ui.measured_w } else { 520.0 };
        let rows_h = if ui.measured_h > 30.0 { ui.measured_h } else { est_rows_h };

        let tip_content = active_idx.and_then(|hi| {
            let item = self.items.get(hi)?;
            let var = item.variance();
            let sign = if var > 0.0 { "+" } else { "" };
            let measures = item.effective_measures();
            let mut tip_rows = Vec::with_capacity(measures.len() + 2);
            if measures.len() > 1 {
                for (mi, &mv) in measures.iter().enumerate() {
                    let mc = if mi == 0 {
                        item.color.unwrap_or(palette[0])
                    } else {
                        palette[(mi + 1) % palette.len()]
                    };
                    tip_rows.push(ChartTooltipRow::new(
                        format!("{} #{}", loc.actual, mi + 1),
                        format!("{}{}", format_chart_number(mv, self.decimals), self.unit),
                        Some(mc),
                    ));
                }
            } else {
                tip_rows.push(ChartTooltipRow::new(
                    loc.actual.clone(),
                    format!("{}{}", format_chart_number(item.actual, self.decimals), self.unit),
                    Some(item.color.unwrap_or(palette[0])),
                ));
            }
            tip_rows.push(ChartTooltipRow::new(
                loc.target.clone(),
                format!("{}{}", format_chart_number(item.target, self.decimals), self.unit),
                None,
            ));
            tip_rows.push(ChartTooltipRow::new(
                if is_zh { "偏差" } else { "Variance" },
                format!("{sign}{}{}", format_chart_number(var, self.decimals), self.unit),
                None,
            ));
            let (anchor_x, anchor_y) = match orientation {
                BulletOrientation::Horizontal => {
                    let slot_h = rows_h / items_count.max(1) as f32;
                    let ax = if hover_idx.is_some() { ui.hover_pos[0] } else { rows_w * 0.68 };
                    (ax, (hi as f32 + 0.5) * slot_h)
                }
                BulletOrientation::Vertical => {
                    let slot_w = rows_w / items_count.max(1) as f32;
                    let ay = if hover_idx.is_some() { ui.hover_pos[1] } else { rows_h * 0.35 };
                    ((hi as f32 + 0.5) * slot_w, ay)
                }
            };
            Some((item.label.clone(), tip_rows, [anchor_x, anchor_y]))
        });

        let rows_inner = self
            .parts
            .apply_part(BulletPart::Rows, rows_container, theme);
        let rows_interactive = el()
            .w_full()
            .min_w(0.0)
            .on_layout_any(move |rect, _| {
                let cur = st_lay
                    .get::<BulletUiState>(&sc_lay, &k_lay)
                    .unwrap_or_default();
                if rect[2] > 120.0
                    && ((rect[2] - cur.measured_w).abs() > 1.5
                        || (rect[3] - cur.measured_h).abs() > 1.5)
                {
                    st_lay.update(&sc_lay, &k_lay, BulletUiState::default, |u| {
                        u.measured_w = rect[2];
                        u.measured_h = rect[3].max(30.0);
                    });
                }
            })
            .on_pointer_move_local_handler(PointerHandler::from_erased(
                move |sa, ev: PointerEvent, tx| {
                    if items_count == 0 {
                        return;
                    }
                    let idx = match orientation {
                        BulletOrientation::Horizontal => {
                            nearest_band_index(ev.y.clamp(0.0, ev.h.max(1.0)), items_count, 0.0, ev.h.max(1.0))
                        }
                        BulletOrientation::Vertical => {
                            nearest_band_index(ev.x.clamp(0.0, ev.w.max(1.0)), items_count, 0.0, ev.w.max(1.0))
                        }
                    }
                    .unwrap_or(0);
                    let cur = st_mv
                        .get::<BulletUiState>(&sc_mv, &k_mv)
                        .unwrap_or_default();
                    let changed_idx = cur.hover_idx != Some(idx);
                    if changed_idx
                        || (ev.x - cur.hover_pos[0]).abs() > 8.0
                        || (ev.y - cur.hover_pos[1]).abs() > 8.0
                    {
                        st_mv.update(&sc_mv, &k_mv, BulletUiState::default, |u| {
                            u.hover_idx = Some(idx);
                            u.hover_pos = [ev.x, ev.y];
                            u.tooltip_dismissed = true;
                        });
                    }
                    if changed_idx
                        && let Some(it) = hov_items.get(idx)
                        && let Some(ref cb) = on_hov_mv
                    {
                        cb(
                            sa,
                            Some(ChartHoverEvent {
                                chart_key: k_ev.clone(),
                                series_id: None,
                                category: it.label.clone(),
                                index: idx,
                                value: Some(it.actual),
                            }),
                            tx,
                        );
                    }
                },
            ))
            .on_hover_change_handler(BoolHandler::from_erased(move |sa, inside, tx| {
                if !inside {
                    let cur = st_ex
                        .get::<BulletUiState>(&sc_ex, &k_ex)
                        .unwrap_or_default();
                    if cur.hover_idx.is_some() || !cur.tooltip_dismissed {
                        st_ex.update(&sc_ex, &k_ex, BulletUiState::default, |u| {
                            u.hover_idx = None;
                            u.tooltip_dismissed = true;
                        });
                    }
                    if let Some(ref cb) = on_hov_ex {
                        cb(sa, None, tx);
                    }
                }
            }))
            .child(rows_inner);

        let tip = render_gliding_tooltip_placed(cx, &self.key, tip_content, [rows_w, rows_h]);
        let tip = self.parts.apply_part(BulletPart::Tooltip, tip, theme);
        let rows_wrap = el()
            .w_full()
            .min_w(0.0)
            .child(rows_interactive)
            .child(tip);
        root = root.child(rows_wrap);

        self.parts.apply_root(root, theme)
    }
}

/// Role of one bar inside [`WaterfallChart`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum WaterfallItemKind {
    Start,
    #[default]
    Delta,
    Total,
}

/// One bar entry inside [`WaterfallChart`].
#[derive(Clone, Debug)]
pub struct WaterfallItem {
    pub label: String,
    pub value: f64,
    pub kind: WaterfallItemKind,
}

impl WaterfallItem {
    pub fn start(label: impl Into<String>, value: f64) -> Self {
        Self {
            label: label.into(),
            value: if value.is_finite() { value } else { 0.0 },
            kind: WaterfallItemKind::Start,
        }
    }

    pub fn delta(label: impl Into<String>, value: f64) -> Self {
        Self {
            label: label.into(),
            value: if value.is_finite() { value } else { 0.0 },
            kind: WaterfallItemKind::Delta,
        }
    }

    pub fn total(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: 0.0,
            kind: WaterfallItemKind::Total,
        }
    }
}

/// Payload emitted when a bar is clicked inside [`WaterfallChart`].
#[derive(Clone, Debug)]
pub struct WaterfallSelectEvent {
    pub index: usize,
    pub label: String,
    pub value: f64,
    pub running_total: f64,
    pub kind: WaterfallItemKind,
}

/// Type-erased selection handler for [`WaterfallChart`].
pub type WaterfallSelectFn = Rc<dyn Fn(StateAccess<'_>, WaterfallSelectEvent, &mut Tx)>;

#[derive(Clone, Copy, Debug)]
struct WaterfallUiState {
    hover_idx: Option<usize>,
    selected_idx: Option<usize>,
    selected_initialized: bool,
    tooltip_dismissed: bool,
    hover_pos: [f32; 2],
    measured_w: f32,
}

impl Default for WaterfallUiState {
    fn default() -> Self {
        Self {
            hover_idx: None,
            selected_idx: None,
            selected_initialized: false,
            tooltip_dismissed: false,
            hover_pos: [0.0, 0.0],
            measured_w: 520.0,
        }
    }
}

/// Semantic sub-parts exposed by [`WaterfallChart`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WaterfallPart {
    Root,
    Header,
    Plot,
    Tooltip,
}

/// Auto-accumulating waterfall chart (`@ant-design/plots` `Waterfall`) with dashed connector lines.
pub struct WaterfallChart {
    key: String,
    title: Option<String>,
    items: Vec<WaterfallItem>,
    reverse: bool,
    show_connectors: bool,
    height: f32,
    unit: String,
    decimals: usize,
    interaction: ChartInteraction,
    animate: ChartAnimate,
    replay_token: u64,
    default_selected: Option<String>,
    default_tooltip: Option<usize>,
    link_group: Option<ChartLinkGroup>,
    on_select: Option<WaterfallSelectFn>,
    on_hover: Option<ChartHoverFn>,
    parts: PartModifiers<WaterfallPart>,
}

impl WaterfallChart {
    pub fn new(key: impl Into<String>, items: Vec<WaterfallItem>) -> Self {
        Self {
            key: key.into(),
            title: None,
            items,
            reverse: false,
            show_connectors: true,
            height: 230.0,
            unit: String::new(),
            decimals: 0,
            interaction: ChartInteraction::default(),
            animate: ChartAnimate::scale_in_y(),
            replay_token: 0,
            default_selected: None,
            default_tooltip: None,
            link_group: None,
            on_select: None,
            on_hover: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn reverse(mut self, reverse: bool) -> Self {
        self.reverse = reverse;
        self
    }

    pub fn show_connectors(mut self, show: bool) -> Self {
        self.show_connectors = show;
        self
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

    pub fn on_select<S: 'static>(
        mut self,
        f: impl Fn(&mut S, WaterfallSelectEvent, &mut Tx) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(move |sa, ev, tx| {
            f(sa.downcast::<S>(), ev, tx);
        }));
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

    pub fn element_highlight(mut self, enabled: bool) -> Self {
        self.interaction = self.interaction.element_highlight(enabled);
        self
    }

    pub fn highlight_mode(mut self, mode: HighlightMode) -> Self {
        self.interaction = self.interaction.highlight_mode(mode);
        self
    }

    pub fn default_selected(mut self, key: impl Into<String>) -> Self {
        self.default_selected = Some(key.into());
        self
    }

    pub fn default_tooltip(mut self, index: usize) -> Self {
        self.default_tooltip = Some(index);
        self
    }

    pub fn link_group(mut self, group: ChartLinkGroup) -> Self {
        self.link_group = Some(group);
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

    pub fn parts(mut self, parts: PartModifiers<WaterfallPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().charts;
        let palette = chart_palette_10(theme);
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let mut ui = store
            .get::<WaterfallUiState>(&scope, &self.key)
            .unwrap_or_default();
        if !ui.selected_initialized {
            if let Some(ref def_sel) = self.default_selected {
                ui.selected_idx = def_sel
                    .rsplit(':')
                    .next()
                    .and_then(|s| s.parse::<usize>().ok())
                    .filter(|&i| i < self.items.len())
                    .or_else(|| self.items.iter().position(|it| &it.label == def_sel));
            }
            ui.selected_initialized = true;
            store.set_silent(&scope, &self.key, ui);
        }
        let state_style = self.interaction.state_style;
        let hl_mode = self.interaction.effective_highlight();
        let enter_anim = chart_enter_progress(cx, &self.key, self.animate, self.replay_token);

        let bg = chart_surface(theme);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);

        let mut raw_spans: Vec<(f64, f64, f64, WaterfallItemKind)> = Vec::with_capacity(self.items.len());
        let mut running = 0.0_f64;
        let mut d_min = 0.0_f64;
        let mut d_max = 0.0_f64;
        for item in &self.items {
            match item.kind {
                WaterfallItemKind::Start => {
                    raw_spans.push((0.0, item.value, item.value, item.kind));
                    running = item.value;
                }
                WaterfallItemKind::Delta => {
                    let lo = running;
                    running += item.value;
                    raw_spans.push((lo, running, item.value, item.kind));
                }
                WaterfallItemKind::Total => {
                    raw_spans.push((0.0, running, running, item.kind));
                }
            }
            d_min = d_min.min(0.0).min(running);
            d_max = d_max.max(running);
        }
        type WaterfallSpan = (f64, f64, f64, WaterfallItemKind);
        let (disp_items, spans): (Vec<WaterfallItem>, Vec<WaterfallSpan>) =
            if self.reverse {
                let mut rev_items = self.items.clone();
                rev_items.reverse();
                let rev_spans: Vec<(f64, f64, f64, WaterfallItemKind)> = raw_spans
                    .into_iter()
                    .rev()
                    .map(|(v0, v1, val, kind)| match kind {
                        WaterfallItemKind::Delta => (v1, v0, val, kind),
                        _ => (v0, v1, val, kind),
                    })
                    .collect();
                (rev_items, rev_spans)
            } else {
                (self.items.clone(), raw_spans)
            };
        let (y_lo, y_hi, y_step) = compute_nice_bounds(d_min, d_max.max(1.0), true, 4);
        let y_span = (y_hi - y_lo).max(1e-6);

        let plot_w = if ui.measured_w > 80.0 {
            ui.measured_w
        } else {
            520.0
        };
        let plot_h = self.height;
        let pad_top = 20.0_f32;
        let pad_bot = 18.0_f32;
        let n = disp_items.len().max(1);
        let item_labels: Vec<String> = disp_items.iter().map(|it| it.label.clone()).collect();
        let _link_rev = self.link_group.as_ref().map(|lg| lg.get());
        let local_hover = ui.hover_idx.filter(|&i| i < disp_items.len());
        let hover_idx = local_hover
            .or_else(|| {
                self.link_group
                    .as_ref()
                    .and_then(|lg| lg.resolve_index(&item_labels))
            })
            .or_else(|| {
                if !ui.tooltip_dismissed {
                    self.default_tooltip.filter(|&i| i < disp_items.len())
                } else {
                    None
                }
            });
        let selected_idx = ui.selected_idx.filter(|&i| i < disp_items.len());
        let has_sel = selected_idx.is_some();
        let active_idx = hover_idx.or(selected_idx);

        let draw_spans = spans.clone();
        let show_connectors = self.show_connectors;
        let split_c = theme.color_split;
        let border_c = theme.color_border;
        let conn_c = scale_alpha(theme.color_text_tertiary, 0.75);
        let succ_c = theme.success.base;
        let err_c = theme.error.base;
        let sel_c = if theme.dark {
            Color::WHITE.alpha(0.85)
        } else {
            Color::BLACK.alpha(0.65)
        };
        let hover_band_c = chart_hover_band(theme);
        let pri_c = palette[0];

        let wf_grid_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
            let cw = sz[0].max(1.0);
            let ch = sz[1].max(1.0);
            let inner_h = (ch - pad_top - pad_bot).max(24.0);
            let to_y = |v: f64| pad_top + inner_h * (1.0 - ((v - y_lo) / y_span).clamp(0.0, 1.0) as f32);
            let slot_w = cw / n as f32;
            let mut shape = Shape::with_capacity(12);
            let mut gv = y_lo;
            let mut guard = 0usize;
            while gv <= y_hi + y_step * 0.01 && guard < 12 {
                let py = to_y(gv);
                shape = shape.segment(
                    [0.0, py],
                    [cw, py],
                    1.0,
                    LineCap::Butt,
                    if gv == 0.0 { border_c } else { split_c },
                );
                gv += y_step;
                guard += 1;
            }
            if let Some(hi) = hover_idx {
                shape = shape.rounded_rect(
                    [hi as f32 * slot_w, pad_top, slot_w.max(4.0), inner_h],
                    0.0,
                    hover_band_c,
                );
            }
            shape
        })
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert();

        let wf_data_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
            let cw = sz[0].max(1.0);
            let ch = sz[1].max(1.0);
            let inner_h = (ch - pad_top - pad_bot).max(24.0);
            let to_y = |v: f64| pad_top + inner_h * (1.0 - ((v - y_lo) / y_span).clamp(0.0, 1.0) as f32);
            let slot_w = cw / n as f32;
            let bar_w = (slot_w * 0.54).clamp(12.0, 58.0);

            let mut shape = Shape::with_capacity(draw_spans.len() * 3 + 4);
            for (i, &(v0, v1, val, kind)) in draw_spans.iter().enumerate() {
                let bx = i as f32 * slot_w + (slot_w - bar_w) * 0.5;
                let py0 = to_y(v0);
                let py1 = to_y(v1);
                let top = py0.min(py1);
                let bh = (py1 - py0).abs().max(2.0);
                let color = match kind {
                    WaterfallItemKind::Start | WaterfallItemKind::Total => pri_c,
                    WaterfallItemKind::Delta => {
                        if val >= 0.0 { succ_c } else { err_c }
                    }
                };
                let tok = resolve_state_token(
                    selected_idx == Some(i),
                    has_sel,
                    hover_idx == Some(i),
                    hover_idx.is_some(),
                    hl_mode,
                );
                let alpha = tok.opacity(&state_style);
                shape = shape.rounded_rect([bx, top, bar_w, bh], 3.0_f32.min(bh * 0.5), scale_alpha(color, alpha));
                if selected_idx == Some(i) {
                    shape = shape.stroke_with(
                        vec![[bx, top], [bx + bar_w, top], [bx + bar_w, top + bh], [bx, top + bh]],
                        true,
                        state_style.selected_border_width,
                        LineCap::Butt,
                        sel_c,
                    );
                }
                if show_connectors && i + 1 < draw_spans.len() {
                    let conn_y = to_y(v1);
                    let nx = (i + 1) as f32 * slot_w + (slot_w - bar_w) * 0.5;
                    shape = paint_dashed_segment(
                        shape,
                        [bx + bar_w, conn_y],
                        [nx, conn_y],
                        1.0,
                        [4.0, 3.0],
                        conn_c,
                    );
                }
            }
            shape
        })
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert();
        let revealed_wf = enter_anim.wrap_plot(&self.key, wf_data_canvas);

        let inner_h = (plot_h - pad_top - pad_bot).max(24.0);
        let to_y_lbl = |v: f64| pad_top + inner_h * (1.0 - ((v - y_lo) / y_span).clamp(0.0, 1.0) as f32);
        let lbl_slots: Vec<El> = spans
            .iter()
            .enumerate()
            .map(|(i, &(v0, v1, val, kind))| {
                let py0 = to_y_lbl(v0);
                let py1 = to_y_lbl(v1);
                let top = py0.min(py1);
                let bot = py0.max(py1);
                let is_neg = kind == WaterfallItemKind::Delta && val < 0.0;
                let ly = if is_neg {
                    (bot + 3.0).min((plot_h - 14.0).max(1.0))
                } else {
                    (top - 15.0).max(1.0)
                };
                let color = match kind {
                    WaterfallItemKind::Start | WaterfallItemKind::Total => pri_c,
                    WaterfallItemKind::Delta => {
                        if val >= 0.0 { succ_c } else { err_c }
                    }
                };
                let prefix = if kind == WaterfallItemKind::Delta && val > 0.0 { "+" } else { "" };
                col()
                    .key(format!("{}/lbl-{i}", self.key))
                    .grow(1.0)
                    .w(0.0)
                    .min_w(0.0)
                    .h_full()
                    .pt(ly)
                    .items_center()
                    .justify_start()
                    .inert()
                    .child(
                        text(format!("{prefix}{}", format_chart_number(val, self.decimals)))
                            .font(theme.font_tabular(9.5).lh(12.0))
                            .color(ensure_chart_aa_contrast(color, bg, theme.dark)),
                    )
            })
            .collect();

        let (st_lay, sc_lay, k_lay) = (store.clone(), scope.clone(), self.key.clone());
        let (st_mv, sc_mv, k_mv) = (store.clone(), scope.clone(), self.key.clone());
        let (st_ex, sc_ex, k_ex) = (store.clone(), scope.clone(), self.key.clone());
        let (st_dn, sc_dn, k_dn) = (store.clone(), scope.clone(), self.key.clone());
        let items_dn = disp_items.clone();
        let spans_dn = spans.clone();
        let on_sel_wf = self.on_select;
        let lg_mv = self.link_group.clone();
        let lg_ex = self.link_group.clone();
        let on_hov_mv = self.on_hover.clone();
        let on_hov_ex = self.on_hover.clone();
        let hov_labels = item_labels;
        let hov_spans = spans.clone();
        let items_len = disp_items.len();

        let plot_box = el()
            .key(format!("{}/plot", self.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .clip_rounded(0.0)
            .cursor(Cursor::Pointer)
            .on_layout_any(move |rect, _| {
                let prev = st_lay
                    .get::<WaterfallUiState>(&sc_lay, &k_lay)
                    .unwrap_or_default()
                    .measured_w;
                if rect[2] > 80.0 && (rect[2] - prev).abs() > 1.5 {
                    st_lay.update(&sc_lay, &k_lay, WaterfallUiState::default, |u| {
                        u.measured_w = rect[2];
                    });
                }
            })
            .on_pointer_move_local_handler(PointerHandler::from_erased(
                move |sa, ev: PointerEvent, tx| {
                    if items_len == 0 {
                        return;
                    }
                    let idx = nearest_band_index(ev.x.clamp(0.0, ev.w.max(1.0)), items_len, 0.0, ev.w.max(1.0))
                        .unwrap_or(0);
                    let cur = st_mv
                        .get::<WaterfallUiState>(&sc_mv, &k_mv)
                        .unwrap_or_default();
                    let moved = (ev.x - cur.hover_pos[0]).abs() > 2.0
                        || (ev.y - cur.hover_pos[1]).abs() > 2.0;
                    let changed_idx = cur.hover_idx != Some(idx);
                    if changed_idx || moved {
                        st_mv.update(&sc_mv, &k_mv, WaterfallUiState::default, |u| {
                            u.hover_idx = Some(idx);
                            u.hover_pos = [ev.x, ev.y];
                            u.tooltip_dismissed = true;
                        });
                    }
                    if changed_idx {
                        let cat = hov_labels.get(idx).cloned().unwrap_or_default();
                        let val = hov_spans.get(idx).map(|s| s.2);
                        if let Some(ref lg) = lg_mv {
                            lg.set(Some(ChartLinkFocus {
                                source_chart: k_mv.clone(),
                                index: idx,
                                category: cat.clone(),
                                series_id: None,
                                value: val,
                            }));
                        }
                        if let Some(ref cb) = on_hov_mv {
                            cb(
                                sa,
                                Some(ChartHoverEvent {
                                    chart_key: k_mv.clone(),
                                    series_id: None,
                                    category: cat,
                                    index: idx,
                                    value: val,
                                }),
                                tx,
                            );
                        }
                    }
                },
            ))
            .on_hover_change_handler(BoolHandler::from_erased(move |sa, inside, tx| {
                if !inside {
                    let cur = st_ex
                        .get::<WaterfallUiState>(&sc_ex, &k_ex)
                        .unwrap_or_default();
                    if cur.hover_idx.is_some() || !cur.tooltip_dismissed {
                        st_ex.update(&sc_ex, &k_ex, WaterfallUiState::default, |u| {
                            u.hover_idx = None;
                            u.tooltip_dismissed = true;
                        });
                    }
                    if let Some(ref lg) = lg_ex {
                        lg.clear_from(&k_ex);
                    }
                    if let Some(ref cb) = on_hov_ex {
                        cb(sa, None, tx);
                    }
                }
            }))
            .on_drag_handler(DragHandler::from_erased(move |sa, d: &mut Drag, tx| {
                if d.phase == Phase::Up && !d.cancelled() && d.dx.hypot(d.dy) <= 4.0 && items_len > 0 {
                    let idx = nearest_band_index(d.x.clamp(0.0, d.w.max(1.0)), items_len, 0.0, d.w.max(1.0))
                        .unwrap_or(0);
                    st_dn.update(&sc_dn, &k_dn, WaterfallUiState::default, |u| {
                        u.selected_idx = if u.selected_idx == Some(idx) { None } else { Some(idx) };
                    });
                    if let (Some(cb), Some(it), Some(&(_, end_v, val, kind))) =
                        (&on_sel_wf, items_dn.get(idx), spans_dn.get(idx))
                    {
                        cb(
                            sa,
                            WaterfallSelectEvent {
                                index: idx,
                                label: it.label.clone(),
                                value: val,
                                running_total: end_v,
                                kind,
                            },
                            tx,
                        );
                    }
                }
            }))
            .child(wf_grid_canvas)
            .child(revealed_wf)
            .child(
                row()
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert()
                    .children(lbl_slots),
            );

        let tip_content = active_idx.and_then(|hi| {
            let item = disp_items.get(hi)?;
            let &(_, end_v, val, kind) = spans.get(hi)?;
            let c = match kind {
                WaterfallItemKind::Start | WaterfallItemKind::Total => pri_c,
                WaterfallItemKind::Delta => {
                    if val >= 0.0 { succ_c } else { err_c }
                }
            };
            let prefix = if kind == WaterfallItemKind::Delta && val > 0.0 { "+" } else { "" };
            let slot_w = plot_w / n as f32;
            let anchor_x = (hi as f32 + 0.5) * slot_w;
            let anchor_y = if hover_idx.is_some() {
                ui.hover_pos[1]
            } else {
                pad_top + inner_h * 0.35
            };
            Some((
                item.label.clone(),
                vec![
                    ChartTooltipRow::new(
                        loc.actual.clone(),
                        format!("{prefix}{}{}", format_chart_number(val, self.decimals), self.unit),
                        Some(c),
                    ),
                    ChartTooltipRow::new(
                        loc.total.clone(),
                        format!("{}{}", format_chart_number(end_v, self.decimals), self.unit),
                        None,
                    ),
                ],
                [anchor_x, anchor_y],
            ))
        });
        let tip = render_gliding_tooltip_placed(cx, &self.key, tip_content, [plot_w, plot_h]);
        let tip = self.parts.apply_part(WaterfallPart::Tooltip, tip, theme);
        let plot_host = el()
            .grow(1.0)
            .min_w(120.0)
            .h(plot_h)
            .child(plot_box)
            .child(tip);

        let plot_box = self.parts.apply_part(WaterfallPart::Plot, plot_host, theme);

        let mut y_col = col()
            .w(44.0)
            .h(plot_h)
            .pt(pad_top - 4.0)
            .pb(pad_bot - 2.0)
            .pr(6.0)
            .shrink_by(0.0)
            .justify_between()
            .items_end();
        let mut ticks = Vec::new();
        let mut cur = y_lo;
        let mut guard = 0usize;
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

        let x_cats = row().w_full().pl(44.0).children(disp_items.iter().map(|it| {
            el().grow(1.0).min_w(0.0).center().child(
                text(it.label.clone())
                    .font(TextStyle::new(10.5, 400.0).lh(14.0))
                    .color(sec_fg)
                    .truncate(),
            )
        }));

        let (st_esc, sc_esc, k_esc) = (store.clone(), scope.clone(), self.key.clone());
        let mut root = col()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .padding(14.0)
            .gap(8.0)
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary)
            .on_escape_handler(TxHandler::from_erased(move |_, _| {
                st_esc.update(&sc_esc, &k_esc, WaterfallUiState::default, |u| {
                    u.selected_idx = None;
                });
            }));

        if let Some(t) = self.title {
            let hdr = row().w_full().justify_between().center_y().child(
                text(t).font(theme.font_strong()).color(theme.color_text).truncate(),
            );
            root = root.child(self.parts.apply_part(WaterfallPart::Header, hdr, theme));
        }

        root = root
            .child(row().w_full().min_w(0.0).child(y_col).child(plot_box))
            .child(x_cats);

        self.parts.apply_root(root, theme)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::AntTheme;

    #[test]
    fn bullet_variance_and_waterfall_build_light_dark() {
        let bi = BulletItem::new("ARR", 92.0, 90.0, vec![BulletRange::new("Hi", 100.0)]);
        assert!((bi.variance() - 2.0).abs() < 1e-6);
        let bi_multi = BulletItem::new("GMV", 0.0, 90.0, vec![BulletRange::new("Max", 120.0)])
            .measures(vec![82.0, 96.0]);
        assert_eq!(bi_multi.effective_measures(), vec![82.0, 96.0]);
        let wf = vec![
            WaterfallItem::start("Open", 100.0),
            WaterfallItem::delta("Up", 40.0),
            WaterfallItem::delta("Down", -25.0),
            WaterfallItem::total("End"),
        ];
        for (theme, loc) in [
            (AntTheme::light(), AntLocale::en_us()),
            (AntTheme::dark(), AntLocale::zh_cn()),
        ] {
            let cx = UiCtx::standalone_with(&theme, &loc);
            let _ = BulletChart::new("bl", vec![bi.clone(), bi_multi.clone()])
                .title("KPI")
                .unit("%")
                .default_tooltip(0)
                .build(&cx);
            let _ = BulletChart::new("bl-v", vec![bi.clone(), bi_multi.clone()])
                .orientation(BulletOrientation::Vertical)
                .default_tooltip(1)
                .build(&cx);
            let _ = WaterfallChart::new("wf", wf.clone()).title("WF").build(&cx);
            let _ = WaterfallChart::new("wf-rev", wf.clone())
                .reverse(true)
                .show_connectors(false)
                .default_tooltip(1)
                .build(&cx);
            let _ = WaterfallChart::new("wf-empty", vec![]).build(&cx);
        }
    }
}
