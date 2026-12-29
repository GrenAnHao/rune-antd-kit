//! Financial K-line / candlestick chart ([`StockChart`] / [`CandlestickChart`] alias) with
//! OHLC bodies & wicks, toggleable CN (Red↑/Green↓) vs Intl (Green↑/Red↓) color scheme,
//! `MA5` / `MA10` / `MA20` moving averages with legend strip, synced bottom volume sub-panel,
//! linked [`ChartSlider`] zoom with `Escape` rollback, click selection (`on_select`), and
//! crosshair OHLCV + MA tooltip. Strict `0-FPS` idle.

use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::locale::is_zh_cn_tag;
use antd_tokens::types::{hex, mix};
use rune::{
    BoolHandler, Color, Cursor, Drag, DragHandler, El, LineCap, Phase, PointerEvent,
    PointerHandler, Shape, StateAccess, Tx, TxHandler, canvas_with, col, el, row, text,
};

use super::common::{
    ChartTooltipRow, build_chip_button, paint_crosshair, rounded_corners_poly,
    smooth_monotone_points,
};
use super::plot_kit::{
    ChartAnimate, ChartHoverEvent, ChartHoverFn, ChartInteraction, ChartLinkFocus, ChartLinkGroup,
    HighlightMode, chart_enter_progress, chart_hover_cb, nearest_band_index,
    render_gliding_tooltip_placed, resolve_state_token,
};
use super::slider::{ChartSlider, ChartSliderChangeFn, ChartSliderRange};
use super::theme::{
    chart_hover_band, chart_recessed, chart_surface, compute_nice_bounds, ensure_chart_aa_contrast,
    format_chart_number,
};
use crate::locale::DesktopLocale;

/// Ant Design Charts alias for [`StockChart`].
pub type CandlestickChart = StockChart;

/// Bullish / bearish semantic color convention.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StockColorScheme {
    #[default]
    RedUpGreenDown,
    GreenUpRedDown,
}

/// One OHLCV trading bar displayed in [`StockChart`].
#[derive(Clone, Debug)]
pub struct OhlcBar {
    pub date: String,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: f64,
}

impl OhlcBar {
    pub fn new(
        date: impl Into<String>,
        open: f64,
        high: f64,
        low: f64,
        close: f64,
        volume: f64,
    ) -> Self {
        let o = if open.is_finite() { open } else { 0.0 };
        let c = if close.is_finite() { close } else { o };
        let h = if high.is_finite() { high } else { o.max(c) };
        let l = if low.is_finite() { low } else { o.min(c) };
        let v = if volume.is_finite() { volume.max(0.0) } else { 0.0 };
        Self {
            date: date.into(),
            open: o,
            high: h.max(o).max(c),
            low: l.min(o).min(c),
            close: c,
            volume: v,
        }
    }
}

/// Payload emitted when a trading bar is clicked inside [`StockChart`].
#[derive(Clone, Debug)]
pub struct StockSelectEvent {
    pub index: usize,
    pub bar: OhlcBar,
}

/// Type-erased selection handler for [`StockChart`].
pub type StockSelectFn = Rc<dyn Fn(StateAccess<'_>, StockSelectEvent, &mut Tx)>;

#[derive(Clone, Copy, Debug)]
struct StockUiState {
    scheme_override: Option<StockColorScheme>,
    show_ma_override: Option<bool>,
    hover_idx: Option<usize>,
    selected_idx: Option<usize>,
    selected_initialized: bool,
    tooltip_dismissed: bool,
    slider_range: Option<ChartSliderRange>,
    measured_w: f32,
}

impl Default for StockUiState {
    fn default() -> Self {
        Self {
            scheme_override: None,
            show_ma_override: None,
            hover_idx: None,
            selected_idx: None,
            selected_initialized: false,
            tooltip_dismissed: false,
            slider_range: None,
            measured_w: 580.0,
        }
    }
}

/// Semantic sub-parts exposed by [`StockChart`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StockPart {
    Root,
    Header,
    Plot,
    Volume,
    Tooltip,
    Slider,
}

fn moving_average(bars: &[OhlcBar], window: usize) -> Vec<Option<f64>> {
    if window == 0 {
        return vec![None; bars.len()];
    }
    let mut out = Vec::with_capacity(bars.len());
    for i in 0..bars.len() {
        if i + 1 < window {
            out.push(None);
        } else {
            let sum: f64 = bars[(i + 1 - window)..=i].iter().map(|b| b.close).sum();
            let avg = sum / window as f64;
            out.push(avg.is_finite().then_some(avg));
        }
    }
    out
}

/// Financial K-line chart with MA5/MA10/MA20 overlay, volume sub-chart, and linked [`ChartSlider`].
pub struct StockChart {
    key: String,
    title: Option<String>,
    bars: Vec<OhlcBar>,
    scheme: Option<StockColorScheme>,
    default_scheme: StockColorScheme,
    show_ma: bool,
    show_ma5: bool,
    show_ma10: bool,
    show_ma20: bool,
    up_color: Option<Color>,
    down_color: Option<Color>,
    show_volume: bool,
    show_slider: bool,
    default_slider_range: ChartSliderRange,
    price_height: f32,
    volume_height: f32,
    decimals: usize,
    interaction: ChartInteraction,
    animate: ChartAnimate,
    replay_token: u64,
    default_selected: Option<String>,
    default_tooltip: Option<usize>,
    link_group: Option<ChartLinkGroup>,
    on_slider_change: Option<ChartSliderChangeFn>,
    on_select: Option<StockSelectFn>,
    on_hover: Option<ChartHoverFn>,
    parts: PartModifiers<StockPart>,
}

impl StockChart {
    pub fn new(key: impl Into<String>, bars: Vec<OhlcBar>) -> Self {
        Self {
            key: key.into(),
            title: None,
            bars,
            scheme: None,
            default_scheme: StockColorScheme::RedUpGreenDown,
            show_ma: true,
            show_ma5: true,
            show_ma10: true,
            show_ma20: true,
            up_color: None,
            down_color: None,
            show_volume: true,
            show_slider: true,
            default_slider_range: ChartSliderRange::default(),
            price_height: 196.0,
            volume_height: 62.0,
            decimals: 2,
            interaction: ChartInteraction::default(),
            animate: ChartAnimate::grow_in_x(),
            replay_token: 0,
            default_selected: None,
            default_tooltip: None,
            link_group: None,
            on_slider_change: None,
            on_select: None,
            on_hover: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn scheme(mut self, scheme: StockColorScheme) -> Self {
        self.scheme = Some(scheme);
        self
    }

    pub fn default_scheme(mut self, scheme: StockColorScheme) -> Self {
        self.default_scheme = scheme;
        self
    }

    pub fn show_ma(mut self, show: bool) -> Self {
        self.show_ma = show;
        self
    }

    pub fn show_ma5(mut self, show: bool) -> Self {
        self.show_ma5 = show;
        self
    }

    pub fn show_ma10(mut self, show: bool) -> Self {
        self.show_ma10 = show;
        self
    }

    pub fn show_ma20(mut self, show: bool) -> Self {
        self.show_ma20 = show;
        self
    }

    pub fn up_color(mut self, color: Color) -> Self {
        self.up_color = Some(color);
        self
    }

    pub fn down_color(mut self, color: Color) -> Self {
        self.down_color = Some(color);
        self
    }

    pub fn show_volume(mut self, show: bool) -> Self {
        self.show_volume = show;
        self
    }

    pub fn show_slider(mut self, show: bool) -> Self {
        self.show_slider = show;
        self
    }

    pub fn default_slider_range(mut self, start: f32, end: f32) -> Self {
        self.default_slider_range = ChartSliderRange::new(start, end);
        self
    }

    pub fn height(mut self, price_height: f32) -> Self {
        self.price_height = price_height.max(120.0);
        self
    }

    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals.min(3);
        self
    }

    pub fn on_slider_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, ChartSliderRange, &mut Tx) + 'static,
    ) -> Self {
        self.on_slider_change = Some(Rc::new(move |sa, r, tx| {
            f(sa.downcast::<S>(), r, tx);
        }));
        self
    }

    pub fn on_select<S: 'static>(
        mut self,
        f: impl Fn(&mut S, StockSelectEvent, &mut Tx) + 'static,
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

    pub fn parts(mut self, parts: PartModifiers<StockPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
        let loc = &cx.locale_ext::<DesktopLocale>().charts;
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let mut ui = store
            .get::<StockUiState>(&scope, &self.key)
            .unwrap_or_default();
        if !ui.selected_initialized {
            if let Some(ref def_sel) = self.default_selected {
                let idx_opt = def_sel
                    .rsplit(':')
                    .next()
                    .and_then(|s| s.parse::<usize>().ok())
                    .filter(|&i| i < self.bars.len())
                    .or_else(|| self.bars.iter().position(|b| &b.date == def_sel));
                ui.selected_idx = idx_opt;
            }
            ui.selected_initialized = true;
            store.set_silent(&scope, &self.key, ui);
        }
        let state_style = self.interaction.state_style;
        let hl_mode = self.interaction.effective_highlight();
        let enter_anim = chart_enter_progress(cx, &self.key, self.animate, self.replay_token);

        let ctrl_scheme = self.scheme.is_some();
        let active_scheme = self
            .scheme
            .unwrap_or_else(|| ui.scheme_override.unwrap_or(self.default_scheme));
        let ma_on = ui.show_ma_override.unwrap_or(self.show_ma);
        let ma5_on = ma_on && self.show_ma5;
        let ma10_on = ma_on && self.show_ma10;
        let ma20_on = ma_on && self.show_ma20;
        let any_ma_on = ma5_on || ma10_on || ma20_on;

        let bg = chart_surface(theme);
        let rec = chart_recessed(theme);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);

        let (def_up_c, def_down_c) = match (active_scheme, theme.dark) {
            (StockColorScheme::RedUpGreenDown, false) => (hex(0xCF1322), hex(0x237804)),
            (StockColorScheme::RedUpGreenDown, true) => (hex(0xFF7875), hex(0x73D13D)),
            (StockColorScheme::GreenUpRedDown, false) => (hex(0x237804), hex(0xCF1322)),
            (StockColorScheme::GreenUpRedDown, true) => (hex(0x73D13D), hex(0xFF7875)),
        };
        let up_c = self.up_color.unwrap_or(def_up_c);
        let down_c = self.down_color.unwrap_or(def_down_c);
        let ma5_c = if theme.dark { hex(0xFFD04A) } else { hex(0xFAAD14) };
        let ma10_c = if theme.dark { hex(0x6FA3FF) } else { hex(0x1677FF) };
        let ma20_c = if theme.dark { hex(0xB37FEB) } else { hex(0x722ED1) };

        let ma5_all = moving_average(&self.bars, 5);
        let ma10_all = moving_average(&self.bars, 10);
        let ma20_all = moving_average(&self.bars, 20);

        let slider_key = format!("{}/slider", self.key);
        let active_range = if self.show_slider {
            ui.slider_range.unwrap_or(self.default_slider_range)
        } else {
            ChartSliderRange::default()
        };
        let (lo_i, hi_i) = if self.show_slider {
            active_range.slice_indices(self.bars.len())
        } else {
            (0, self.bars.len())
        };
        let vis_bars: Vec<OhlcBar> = self.bars[lo_i..hi_i].to_vec();
        let n_vis = vis_bars.len();

        let (mut p_min, mut p_max) = (f64::INFINITY, f64::NEG_INFINITY);
        let mut v_max = 1.0_f64;
        for b in &vis_bars {
            p_min = p_min.min(b.low);
            p_max = p_max.max(b.high);
            v_max = v_max.max(b.volume);
        }
        if any_ma_on {
            for (enabled, arr) in [
                (ma5_on, &ma5_all[lo_i..hi_i]),
                (ma10_on, &ma10_all[lo_i..hi_i]),
                (ma20_on, &ma20_all[lo_i..hi_i]),
            ] {
                if !enabled {
                    continue;
                }
                for v in arr.iter().flatten() {
                    if v.is_finite() {
                        p_min = p_min.min(*v);
                        p_max = p_max.max(*v);
                    }
                }
            }
        }
        if !p_min.is_finite() || !p_max.is_finite() {
            p_min = 0.0;
            p_max = 100.0;
        }
        let (y_lo, y_hi, y_step) = compute_nice_bounds(p_min, p_max, false, 4);
        let y_span = (y_hi - y_lo).max(1e-6);

        let plot_w = if ui.measured_w > 100.0 {
            ui.measured_w
        } else {
            580.0
        };
        let ph = self.price_height;
        let vh = self.volume_height;
        let pad_t = 10.0_f32;
        let pad_b = 8.0_f32;

        let vis_dates: Vec<String> = vis_bars.iter().map(|b| b.date.clone()).collect();
        let _link_rev = self.link_group.as_ref().map(|lg| lg.get());
        let local_hover = ui.hover_idx.filter(|&i| i < n_vis);
        let hover_idx = local_hover
            .or_else(|| {
                self.link_group
                    .as_ref()
                    .and_then(|lg| lg.resolve_index(&vis_dates))
            })
            .or_else(|| {
                if !ui.tooltip_dismissed {
                    self.default_tooltip.filter(|&i| i < n_vis)
                } else {
                    None
                }
            });
        let selected_idx = ui
            .selected_idx
            .filter(|&gi| gi >= lo_i && gi < hi_i)
            .map(|gi| gi - lo_i);
        let has_sel = selected_idx.is_some();
        let active_vis_idx = hover_idx.or(selected_idx);

        let draw_bars = vis_bars.clone();
        let draw_ma5 = ma5_all[lo_i..hi_i].to_vec();
        let draw_ma10 = ma10_all[lo_i..hi_i].to_vec();
        let draw_ma20 = ma20_all[lo_i..hi_i].to_vec();
        let split_c = theme.color_split;
        let hover_band_c = chart_hover_band(theme);
        let cross_c = if theme.dark {
            Color::WHITE.alpha(0.32)
        } else {
            Color::BLACK.alpha(0.28)
        };
        let sel_bg_c = theme.primary.base.alpha(if theme.dark { 0.16 } else { 0.09 });
        let sel_line_c = theme.primary.base.alpha(0.65);

        let price_grid_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
            let cw = sz[0].max(1.0);
            let ch = sz[1].max(1.0);
            let inner_h = (ch - pad_t - pad_b).max(24.0);
            let to_y = |p: f64| pad_t + inner_h * (1.0 - ((p - y_lo) / y_span).clamp(0.0, 1.0) as f32);
            let slot_w = if n_vis > 0 { cw / n_vis as f32 } else { cw };
            let mut sh = Shape::with_capacity(16);
            let mut gv = y_lo;
            let mut guard = 0usize;
            while gv <= y_hi + y_step * 0.01 && guard < 12 {
                let py = to_y(gv);
                sh = sh.segment([0.0, py], [cw, py], 1.0, LineCap::Butt, split_c);
                gv += y_step;
                guard += 1;
            }
            if let Some(si) = selected_idx {
                let sx0 = si as f32 * slot_w;
                sh = sh.rounded_rect([sx0, pad_t, slot_w, inner_h], 2.0, sel_bg_c);
                sh = sh.segment([sx0 + slot_w * 0.5, pad_t], [sx0 + slot_w * 0.5, pad_t + inner_h], 1.0, LineCap::Butt, sel_line_c);
            }
            if let Some(hi) = hover_idx {
                let hx0 = hi as f32 * slot_w;
                sh = sh.rounded_rect([hx0, pad_t, slot_w, inner_h], 2.0, hover_band_c);
            }
            sh
        })
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert();

        let cross_bars = draw_bars.clone();
        let price_data_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
            let cw = sz[0].max(1.0);
            let ch = sz[1].max(1.0);
            let inner_h = (ch - pad_t - pad_b).max(24.0);
            let to_y = |p: f64| pad_t + inner_h * (1.0 - ((p - y_lo) / y_span).clamp(0.0, 1.0) as f32);
            let slot_w = if n_vis > 0 { cw / n_vis as f32 } else { cw };
            let body_w = (slot_w * 0.58).clamp(3.0, 18.0);

            let mut sh = Shape::with_capacity(n_vis * 2 + 12);
            for (i, b) in draw_bars.iter().enumerate() {
                let cx_b = (i as f32 + 0.5) * slot_w;
                let is_up = b.close >= b.open;
                let c = if is_up { up_c } else { down_c };
                let tok = resolve_state_token(
                    selected_idx == Some(i),
                    has_sel,
                    hover_idx == Some(i),
                    hover_idx.is_some(),
                    hl_mode,
                );
                let alpha = tok.opacity(&state_style);
                sh = sh.segment([cx_b, to_y(b.high)], [cx_b, to_y(b.low)], 1.25, LineCap::Butt, c.alpha(alpha));
                let yo = to_y(b.open);
                let yc = to_y(b.close);
                let top = yo.min(yc);
                let bh = (yo - yc).abs().max(1.5);
                sh = sh.rounded_rect([cx_b - body_w * 0.5, top, body_w, bh], 1.5_f32.min(bh * 0.5), c.alpha(alpha));
            }

            if any_ma_on {
                for (enabled, arr, mc) in [
                    (ma5_on, &draw_ma5, ma5_c),
                    (ma10_on, &draw_ma10, ma10_c),
                    (ma20_on, &draw_ma20, ma20_c),
                ] {
                    if !enabled {
                        continue;
                    }
                    let mut seg = Vec::new();
                    for (i, opt) in arr.iter().enumerate() {
                        if let Some(v) = opt {
                            seg.push([(i as f32 + 0.5) * slot_w, to_y(*v)]);
                        } else if seg.len() >= 2 {
                            let smooth = if seg.len() >= 3 {
                                smooth_monotone_points(&seg, 6)
                            } else {
                                seg.clone()
                            };
                            seg.clear();
                            sh = sh.stroke(smooth, 1.5, mc);
                        } else {
                            seg.clear();
                        }
                    }
                    if seg.len() >= 2 {
                        let smooth = if seg.len() >= 3 {
                            smooth_monotone_points(&seg, 6)
                        } else {
                            seg
                        };
                        sh = sh.stroke(smooth, 1.5, mc);
                    }
                }
            }
            sh
        })
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert();
        let revealed_price = enter_anim.wrap_plot(&self.key, price_data_canvas);

        let price_overlay_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
            let cw = sz[0].max(1.0);
            let ch = sz[1].max(1.0);
            let inner_h = (ch - pad_t - pad_b).max(24.0);
            let to_y = |p: f64| pad_t + inner_h * (1.0 - ((p - y_lo) / y_span).clamp(0.0, 1.0) as f32);
            let slot_w = if n_vis > 0 { cw / n_vis as f32 } else { cw };
            let mut sh = Shape::with_capacity(4);
            if let Some(hi) = hover_idx
                && let Some(hb) = cross_bars.get(hi)
            {
                let hx = (hi as f32 + 0.5) * slot_w;
                let hy = to_y(hb.close);
                sh = paint_crosshair(sh, Some(hx), Some(hy), [0.0, pad_t, cw, inner_h], cross_c);
            }
            sh
        })
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert();

        let vol_bars = vis_bars.clone();
        let vol_border = theme.color_border_secondary;
        let show_vol = self.show_volume;
        let vol_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
            let cw = sz[0].max(1.0);
            let ch = sz[1].max(1.0);
            let slot_w = if n_vis > 0 { cw / n_vis as f32 } else { cw };
            let body_w = (slot_w * 0.58).clamp(3.0, 18.0);
            let mut sh = Shape::with_capacity(n_vis + 4);
            sh = sh.segment([0.0, 0.0], [cw, 0.0], 1.0, LineCap::Butt, vol_border);
            if let Some(hi) = hover_idx {
                let hx0 = hi as f32 * slot_w;
                let hx = hx0 + slot_w * 0.5;
                sh = sh.rounded_rect([hx0, 0.0, slot_w, ch], 2.0, hover_band_c);
                sh = paint_crosshair(sh, Some(hx), None, [0.0, 0.0, cw, ch], cross_c);
            }
            if show_vol {
                for (i, b) in vol_bars.iter().enumerate() {
                    let cx_b = (i as f32 + 0.5) * slot_w;
                    let base_c = if b.close >= b.open { up_c } else { down_c };
                    let soft_c = mix(bg, base_c, 0.22);
                    let alpha = if hover_idx == Some(i) || selected_idx == Some(i) {
                        0.80
                    } else {
                        0.48
                    };
                    let bh = ((b.volume / v_max).clamp(0.0, 1.0) as f32 * (ch - 8.0)).max(1.5);
                    let r = 2.0_f32.min(body_w * 0.4).min(bh * 0.5);
                    let poly = rounded_corners_poly(
                        [cx_b - body_w * 0.5, ch - bh, body_w, bh],
                        [r, r, 0.0, 0.0],
                    );
                    sh = sh.fill(poly, soft_c.alpha(alpha));
                }
            }
            sh
        })
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert();

        let (st_lay, sc_lay, k_lay) = (store.clone(), scope.clone(), self.key.clone());
        let (st_mv, sc_mv, k_mv) = (store.clone(), scope.clone(), self.key.clone());
        let (st_ex, sc_ex, k_ex) = (store.clone(), scope.clone(), self.key.clone());
        let (st_dn, sc_dn, k_dn) = (store.clone(), scope.clone(), self.key.clone());
        let bars_dn = vis_bars.clone();
        let on_sel_cb = self.on_select.clone();
        let lg_mv = self.link_group.clone();
        let lg_ex = self.link_group.clone();
        let on_hov_mv = self.on_hover.clone();
        let on_hov_ex = self.on_hover.clone();
        let hov_dates = vis_dates;
        let hov_closes: Vec<f64> = vis_bars.iter().map(|b| b.close).collect();

        let price_clipped = el()
            .key(format!("{}/plot", self.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .clip_rounded(0.0)
            .cursor(Cursor::Pointer)
            .on_layout_any(move |rect, _| {
                let prev = st_lay
                    .get::<StockUiState>(&sc_lay, &k_lay)
                    .unwrap_or_default()
                    .measured_w;
                if rect[2] > 100.0 && (rect[2] - prev).abs() > 1.5 {
                    st_lay.update(&sc_lay, &k_lay, StockUiState::default, |u| {
                        u.measured_w = rect[2];
                    });
                }
            })
            .on_pointer_move_local_handler(PointerHandler::from_erased(
                move |sa, ev: PointerEvent, tx| {
                    if n_vis == 0 {
                        return;
                    }
                    let idx = nearest_band_index(ev.x.clamp(0.0, ev.w.max(1.0)), n_vis, 0.0, ev.w.max(1.0))
                        .unwrap_or(0);
                    let cur = st_mv
                        .get::<StockUiState>(&sc_mv, &k_mv)
                        .unwrap_or_default()
                        .hover_idx;
                    if cur != Some(idx) {
                        st_mv.update(&sc_mv, &k_mv, StockUiState::default, |u| {
                            u.hover_idx = Some(idx);
                            u.tooltip_dismissed = true;
                        });
                        let cat = hov_dates.get(idx).cloned().unwrap_or_default();
                        let val = hov_closes.get(idx).copied();
                        if let Some(ref lg) = lg_mv {
                            lg.set(Some(ChartLinkFocus {
                                source_chart: k_mv.clone(),
                                index: idx,
                                category: cat.clone(),
                                series_id: Some("close".into()),
                                value: val,
                            }));
                        }
                        if let Some(ref cb) = on_hov_mv {
                            cb(
                                sa,
                                Some(ChartHoverEvent {
                                    chart_key: k_mv.clone(),
                                    series_id: Some("close".into()),
                                    category: cat,
                                    index: lo_i + idx,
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
                        .get::<StockUiState>(&sc_ex, &k_ex)
                        .unwrap_or_default();
                    if cur.hover_idx.is_some() || !cur.tooltip_dismissed {
                        st_ex.update(&sc_ex, &k_ex, StockUiState::default, |u| {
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
                if d.phase == Phase::Up && !d.cancelled() && d.dx.hypot(d.dy) <= 4.0 && n_vis > 0 {
                    let idx = nearest_band_index(d.x.clamp(0.0, d.w.max(1.0)), n_vis, 0.0, d.w.max(1.0))
                        .unwrap_or(0);
                    let global_idx = lo_i + idx;
                    st_dn.update(&sc_dn, &k_dn, StockUiState::default, |u| {
                        u.selected_idx = if u.selected_idx == Some(global_idx) {
                            None
                        } else {
                            Some(global_idx)
                        };
                    });
                    if let (Some(cb), Some(bar)) = (&on_sel_cb, bars_dn.get(idx)) {
                        cb(
                            sa,
                            StockSelectEvent {
                                index: global_idx,
                                bar: bar.clone(),
                            },
                            tx,
                        );
                    }
                }
            }))
            .child(price_grid_canvas)
            .child(revealed_price)
            .child(price_overlay_canvas);

        let tip_content = hover_idx.and_then(|hi| {
            let b = vis_bars.get(hi)?;
            let c = if b.close >= b.open { up_c } else { down_c };
            let pct_chg = if b.open.abs() > 1e-9 {
                ((b.close - b.open) / b.open) * 100.0
            } else {
                0.0
            };
            let mut rows = vec![
                ChartTooltipRow::new(loc.open.clone(), format_chart_number(b.open, self.decimals), Some(c)),
                ChartTooltipRow::new(loc.high_short.clone(), format_chart_number(b.high, self.decimals), None),
                ChartTooltipRow::new(loc.low_short.clone(), format_chart_number(b.low, self.decimals), None),
                ChartTooltipRow::new(
                    loc.close.clone(),
                    format!("{} ({pct_chg:+.2}%)", format_chart_number(b.close, self.decimals)),
                    Some(c),
                ),
                ChartTooltipRow::new(loc.volume.clone(), format_chart_number(b.volume, 0), None),
            ];
            if ma5_on
                && let Some(Some(m5)) = ma5_all.get(lo_i + hi)
            {
                rows.push(ChartTooltipRow::new("MA5", format_chart_number(*m5, self.decimals), Some(ma5_c)));
            }
            if ma10_on
                && let Some(Some(m10)) = ma10_all.get(lo_i + hi)
            {
                rows.push(ChartTooltipRow::new("MA10", format_chart_number(*m10, self.decimals), Some(ma10_c)));
            }
            if ma20_on
                && let Some(Some(m20)) = ma20_all.get(lo_i + hi)
            {
                rows.push(ChartTooltipRow::new("MA20", format_chart_number(*m20, self.decimals), Some(ma20_c)));
            }
            let slot_w = if n_vis > 0 { plot_w / n_vis as f32 } else { plot_w };
            let inner_h = (ph - pad_t - pad_b).max(24.0);
            let anchor_x = (hi as f32 + 0.5) * slot_w;
            let anchor_y = pad_t + inner_h * (1.0 - ((b.close - y_lo) / y_span).clamp(0.0, 1.0) as f32);
            Some((b.date.clone(), rows, [anchor_x, anchor_y]))
        });
        let tip = render_gliding_tooltip_placed(cx, &self.key, tip_content, [plot_w, ph]);
        let tip = self.parts.apply_part(StockPart::Tooltip, tip, theme);
        let price_host = el()
            .grow(1.0)
            .min_w(120.0)
            .h(ph)
            .child(price_clipped)
            .child(tip);

        let price_box = self.parts.apply_part(StockPart::Plot, price_host, theme);

        let mut y_col = col()
            .w(50.0)
            .h(ph)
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

        // Header controls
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
                    .grow(1.0)
                    .min_w(0.0)
                    .font(theme.font_strong())
                    .color(theme.color_text)
                    .truncate(),
            );
        }
        let mut ctrls = row().gap(4.0).flex_wrap().center_y().shrink_by(0.0);
        let mut ma_lbl_parts: Vec<&str> = Vec::with_capacity(3);
        if self.show_ma5 {
            ma_lbl_parts.push("MA5");
        }
        if self.show_ma10 {
            ma_lbl_parts.push("10");
        }
        if self.show_ma20 {
            ma_lbl_parts.push("20");
        }
        let ma_btn_lbl = if ma_lbl_parts.is_empty() {
            "MA".to_owned()
        } else if self.show_ma5 {
            ma_lbl_parts.join("/")
        } else {
            format!("MA{}", ma_lbl_parts.join("/"))
        };
        let (st_ma, sc_ma, k_ma) = (store.clone(), scope.clone(), self.key.clone());
        ctrls = ctrls.child(build_chip_button(
            format!("{}/ma-toggle", self.key),
            &ma_btn_lbl,
            any_ma_on,
            theme,
            TxHandler::from_erased(move |_, _| {
                st_ma.update(&sc_ma, &k_ma, StockUiState::default, |u| {
                    u.show_ma_override = Some(!ma_on);
                });
            }),
        ));
        let (st_sc, sc_sc, k_sc) = (store.clone(), scope.clone(), self.key.clone());
        let next_scheme = match active_scheme {
            StockColorScheme::RedUpGreenDown => StockColorScheme::GreenUpRedDown,
            StockColorScheme::GreenUpRedDown => StockColorScheme::RedUpGreenDown,
        };
        let scheme_lbl = match active_scheme {
            StockColorScheme::RedUpGreenDown => loc.stock_cn.as_str(),
            StockColorScheme::GreenUpRedDown => loc.stock_intl.as_str(),
        };
        ctrls = ctrls.child(build_chip_button(
            format!("{}/scheme-toggle", self.key),
            scheme_lbl,
            true,
            theme,
            TxHandler::from_erased(move |_, _| {
                if !ctrl_scheme {
                    st_sc.update(&sc_sc, &k_sc, StockUiState::default, |u| {
                        u.scheme_override = Some(next_scheme);
                    });
                }
            }),
        ));
        header = header.child(ctrls);
        let header = self.parts.apply_part(StockPart::Header, header, theme);

        // Dedicated MA legend sub-row: wrapping left group cleanly separated from right-side badges.
        let ref_global_idx = active_vis_idx
            .map(|vi| lo_i + vi)
            .or_else(|| hi_i.checked_sub(1));
        let mut ma_chips = row().grow(1.0).min_w(0.0).gap(8.0).flex_wrap().center_y();
        if any_ma_on {
            for (enabled, lbl, arr, color) in [
                (ma5_on, "MA5", &ma5_all, ma5_c),
                (ma10_on, "MA10", &ma10_all, ma10_c),
                (ma20_on, "MA20", &ma20_all, ma20_c),
            ] {
                if !enabled {
                    continue;
                }
                let val_txt = ref_global_idx
                    .and_then(|gi| arr.get(gi).copied().flatten())
                    .map_or_else(|| "—".into(), |v| format_chart_number(v, self.decimals));
                let fg = ensure_chart_aa_contrast(color, rec, theme.dark);
                ma_chips = ma_chips.child(
                    row()
                        .key(format!("{}/legend-{lbl}", self.key))
                        .px(6.0)
                        .h(18.0)
                        .gap(5.0)
                        .radius(4.0)
                        .fill(rec)
                        .shrink_by(0.0)
                        .center_y()
                        .child(el().w(10.0).h(2.5).radius(1.0).shrink_by(0.0).fill(color))
                        .child(
                            text(format!("{lbl}: {val_txt}"))
                                .font(theme.font_tabular(10.0).lh(13.0))
                                .color(fg),
                        ),
                );
            }
        }
        let mut ma_legend = row()
            .w_full()
            .min_w(0.0)
            .py(2.0)
            .gap(8.0)
            .flex_wrap()
            .justify_between()
            .center_y()
            .child(ma_chips);
        if let Some(si) = selected_idx
            && let Some(b) = vis_bars.get(si)
        {
            ma_legend = ma_legend.child(
                el().px(6.0)
                    .h(18.0)
                    .radius(4.0)
                    .fill(rec)
                    .shrink_by(0.0)
                    .center()
                    .child(
                        text(format!(
                            "{}: {} {}",
                            if is_zh { "已选" } else { "Selected" },
                            b.date,
                            format_chart_number(b.close, self.decimals)
                        ))
                        .font(theme.font_tabular(10.0).lh(13.0))
                        .color(sec_fg),
                    ),
            );
        }

        let (st_esc, sc_esc, k_esc) = (store.clone(), scope.clone(), self.key.clone());
        let def_range = self.default_slider_range;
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
                st_esc.update(&sc_esc, &k_esc, StockUiState::default, |u| {
                    if u.selected_idx.is_some() {
                        u.selected_idx = None;
                    } else {
                        u.slider_range = Some(def_range);
                    }
                });
            }))
            .child(header);

        if any_ma_on || selected_idx.is_some() {
            root = root.child(ma_legend);
        }
        root = root.child(row().w_full().min_w(0.0).child(y_col).child(price_box));

        if self.show_volume {
            let vol_el = row()
                .w_full()
                .min_w(0.0)
                .child(
                    el().w(50.0)
                        .h(vh)
                        .pr(6.0)
                        .shrink_by(0.0)
                        .justify_end()
                        .items_start()
                        .child(
                            text(loc.volume.clone())
                                .font(theme.font_tabular(9.5).lh(12.0))
                                .color(sec_fg),
                        ),
                )
                .child(
                    el().grow(1.0)
                        .min_w(120.0)
                        .h(vh)
                        .clip_rounded(0.0)
                        .child(vol_canvas),
                );
            root = root.child(self.parts.apply_part(StockPart::Volume, vol_el, theme));
        }

        if self.show_slider && self.bars.len() >= 2 {
            let dates: Vec<String> = self.bars.iter().map(|b| b.date.clone()).collect();
            let closes: Vec<f64> = self.bars.iter().map(|b| b.close).collect();
            let (st_sl, sc_sl, k_sl) = (store, scope, self.key.clone());
            let ext_cb = self.on_slider_change;
            let slider = ChartSlider::new(slider_key)
                .range(active_range.start, active_range.end)
                .default_range(self.default_slider_range.start, self.default_slider_range.end)
                .labels(dates)
                .preview_values(closes)
                .on_change_rc(Rc::new(move |sa, r, tx| {
                    st_sl.update(&sc_sl, &k_sl, StockUiState::default, |u| {
                        u.slider_range = Some(r);
                    });
                    if let Some(cb) = &ext_cb {
                        cb(sa, r, tx);
                    }
                }));
            let slider_row = row()
                .w_full()
                .min_w(0.0)
                .child(el().w(50.0).shrink_by(0.0))
                .child(el().grow(1.0).min_w(0.0).child(slider.build(cx)));
            root = root.child(self.parts.apply_part(StockPart::Slider, slider_row, theme));
        }

        self.parts.apply_root(root, theme)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::AntTheme;

    fn sample_bars(n: usize) -> Vec<OhlcBar> {
        (0..n)
            .map(|i| {
                let c = 100.0 + i as f64;
                OhlcBar::new(format!("D{}", i + 1), c - 1.0, c + 2.0, c - 2.0, c, 1000.0 + i as f64 * 50.0)
            })
            .collect()
    }

    #[test]
    fn moving_averages_5_10_20_are_exact_and_nan_safe() {
        let bars = sample_bars(24);
        let ma5 = moving_average(&bars, 5);
        let ma10 = moving_average(&bars, 10);
        let ma20 = moving_average(&bars, 20);
        assert!(ma5[3].is_none());
        assert!((ma5[4].unwrap() - 102.0).abs() < 1e-9);
        assert!(ma10[8].is_none());
        assert!((ma10[9].unwrap() - 104.5).abs() < 1e-9);
        assert!(ma20[18].is_none());
        assert!((ma20[19].unwrap() - 109.5).abs() < 1e-9);
        assert!((ma20[23].unwrap() - 113.5).abs() < 1e-9);
        assert!(moving_average(&bars, 0).iter().all(Option::is_none));
    }

    #[test]
    fn builds_light_dark_zh_and_edge_cases() {
        let bad = vec![OhlcBar::new("D1", f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 10.0, -5.0)];
        for (theme, loc) in [
            (AntTheme::light(), AntLocale::en_us()),
            (AntTheme::dark(), AntLocale::zh_cn()),
        ] {
            let cx = UiCtx::standalone_with(&theme, &loc);
            let _ = StockChart::new("stk-test", sample_bars(25))
                .title("Stock")
                .build(&cx);
            let _ = StockChart::new("stk-custom", sample_bars(25))
                .show_ma5(true)
                .show_ma10(false)
                .show_ma20(true)
                .up_color(hex(0x00B96B))
                .down_color(hex(0xFF4D4F))
                .default_tooltip(20)
                .build(&cx);
            let _ = StockChart::new("stk-empty", vec![]).build(&cx);
            let _ = StockChart::new("stk-bad", bad.clone()).build(&cx);
        }
    }
}
