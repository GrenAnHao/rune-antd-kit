//! Financial K-line / candlestick chart ([`StockChart`] / [`CandlestickChart`] alias) with
//! OHLC bodies & wicks, toggleable CN (Red↑/Green↓) vs Intl (Green↑/Red↓) color scheme,
//! `MA5` / `MA10` moving averages, synced bottom volume sub-chart, linked [`ChartSlider`] zoom,
//! and crosshair OHLCV tooltip. Strict `0-FPS` idle.

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::types::hex;
use rune::{El, LineCap, PointerEvent, PointerHandler, Shape, TxHandler, col, el, row, text};

use super::common::{
    ChartTooltipRow, build_chip_button, build_tooltip_card, paint_crosshair, place_tooltip_x,
};
use super::slider::{ChartSlider, ChartSliderChangeFn, ChartSliderRange};
use super::theme::{chart_surface, compute_nice_bounds, ensure_chart_aa_contrast, format_chart_number};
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
        Self {
            date: date.into(),
            open,
            high: high.max(open).max(close),
            low: low.min(open).min(close),
            close,
            volume: volume.max(0.0),
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct StockUiState {
    scheme_override: Option<StockColorScheme>,
    show_ma_override: Option<bool>,
    hover_idx: Option<usize>,
    measured_w: f32,
}

impl Default for StockUiState {
    fn default() -> Self {
        Self {
            scheme_override: None,
            show_ma_override: None,
            hover_idx: None,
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
    let mut out = Vec::with_capacity(bars.len());
    for i in 0..bars.len() {
        if i + 1 < window {
            out.push(None);
        } else {
            let sum: f64 = bars[(i + 1 - window)..=i].iter().map(|b| b.close).sum();
            out.push(Some(sum / window as f64));
        }
    }
    out
}

/// Financial K-line chart with MA5/MA10 overlay, volume sub-chart, and linked [`ChartSlider`].
pub struct StockChart {
    key: String,
    title: Option<String>,
    bars: Vec<OhlcBar>,
    scheme: Option<StockColorScheme>,
    default_scheme: StockColorScheme,
    show_ma: bool,
    show_volume: bool,
    show_slider: bool,
    default_slider_range: ChartSliderRange,
    price_height: f32,
    volume_height: f32,
    decimals: usize,
    on_slider_change: Option<ChartSliderChangeFn>,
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
            show_volume: true,
            show_slider: true,
            default_slider_range: ChartSliderRange::default(),
            price_height: 196.0,
            volume_height: 58.0,
            decimals: 2,
            on_slider_change: None,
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
        f: impl Fn(&mut S, ChartSliderRange, &mut rune::Tx) + 'static,
    ) -> Self {
        self.on_slider_change = Some(std::rc::Rc::new(move |sa, r, tx| {
            f(sa.downcast::<S>(), r, tx);
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<StockPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().charts;
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let ui = store
            .get::<StockUiState>(&scope, &self.key)
            .unwrap_or_default();

        let ctrl_scheme = self.scheme.is_some();
        let active_scheme = self
            .scheme
            .unwrap_or_else(|| ui.scheme_override.unwrap_or(self.default_scheme));
        let ma_on = ui.show_ma_override.unwrap_or(self.show_ma);

        let bg = chart_surface(theme);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);

        let (up_c, down_c) = match (active_scheme, theme.dark) {
            (StockColorScheme::RedUpGreenDown, false) => (hex(0xCF1322), hex(0x237804)),
            (StockColorScheme::RedUpGreenDown, true) => (hex(0xFF7875), hex(0x73D13D)),
            (StockColorScheme::GreenUpRedDown, false) => (hex(0x237804), hex(0xCF1322)),
            (StockColorScheme::GreenUpRedDown, true) => (hex(0x73D13D), hex(0xFF7875)),
        };
        let ma5_c = if theme.dark { hex(0xFFD04A) } else { hex(0xFAAD14) };
        let ma10_c = if theme.dark { hex(0x6FA3FF) } else { hex(0x1677FF) };

        let ma5_all = moving_average(&self.bars, 5);
        let ma10_all = moving_average(&self.bars, 10);

        let slider_key = format!("{}/slider", self.key);
        let active_range = if self.show_slider {
            ChartSlider::read_range(cx, &slider_key, self.default_slider_range)
        } else {
            ChartSliderRange::default()
        };
        let (lo_i, hi_i) = if self.show_slider {
            active_range.slice_indices(self.bars.len())
        } else {
            (0, self.bars.len())
        };
        let vis_bars = &self.bars[lo_i..hi_i];
        let n_vis = vis_bars.len();

        let (mut p_min, mut p_max) = (f64::INFINITY, f64::NEG_INFINITY);
        let mut v_max = 1.0_f64;
        for b in vis_bars {
            p_min = p_min.min(b.low);
            p_max = p_max.max(b.high);
            v_max = v_max.max(b.volume);
        }
        if !p_min.is_finite() {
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
        let pad_t = 10.0_f32;
        let pad_b = 8.0_f32;
        let inner_h = (ph - pad_t - pad_b).max(24.0);
        let to_y = |p: f64| pad_t + inner_h * (1.0 - ((p - y_lo) / y_span).clamp(0.0, 1.0) as f32);
        let slot_w = if n_vis > 0 {
            plot_w / n_vis as f32
        } else {
            plot_w
        };
        let body_w = (slot_w * 0.56).clamp(3.0, 18.0);
        let hover_idx = ui.hover_idx.filter(|&i| i < n_vis);

        let mut price_sh = Shape::with_capacity(n_vis * 2 + 10).view_box(plot_w, ph);
        let mut gv = y_lo;
        let mut guard = 0usize;
        while gv <= y_hi + y_step * 0.01 && guard < 12 {
            let py = to_y(gv);
            price_sh = price_sh.segment([0.0, py], [plot_w, py], 1.0, LineCap::Butt, theme.color_split);
            gv += y_step;
            guard += 1;
        }

        if let Some(hi) = hover_idx {
            let hx = (hi as f32 + 0.5) * slot_w;
            price_sh = paint_crosshair(
                price_sh,
                Some(hx),
                None,
                [0.0, pad_t, plot_w, inner_h],
                theme.color_text_tertiary.alpha(0.70),
            );
        }

        for (i, b) in vis_bars.iter().enumerate() {
            let cx_b = (i as f32 + 0.5) * slot_w;
            let is_up = b.close >= b.open;
            let c = if is_up { up_c } else { down_c };
            price_sh = price_sh.segment([cx_b, to_y(b.high)], [cx_b, to_y(b.low)], 1.25, LineCap::Butt, c);
            let yo = to_y(b.open);
            let yc = to_y(b.close);
            let top = yo.min(yc);
            let bh = (yo - yc).abs().max(1.5);
            price_sh = price_sh.rounded_rect([cx_b - body_w * 0.5, top, body_w, bh], 1.0, c);
        }

        if ma_on {
            for (arr, mc) in [(&ma5_all[lo_i..hi_i], ma5_c), (&ma10_all[lo_i..hi_i], ma10_c)] {
                let mut seg = Vec::new();
                for (i, opt) in arr.iter().enumerate() {
                    if let Some(v) = opt {
                        seg.push([(i as f32 + 0.5) * slot_w, to_y(*v)]);
                    }
                }
                if seg.len() >= 2 {
                    price_sh = price_sh.stroke(seg, 1.4, mc);
                }
            }
        }

        // Volume sub-chart shape
        let vh = self.volume_height;
        let mut vol_sh = Shape::with_capacity(n_vis + 2).view_box(plot_w, vh);
        vol_sh = vol_sh.segment([0.0, 0.0], [plot_w, 0.0], 1.0, LineCap::Butt, theme.color_border_secondary);
        if self.show_volume {
            for (i, b) in vis_bars.iter().enumerate() {
                let cx_b = (i as f32 + 0.5) * slot_w;
                let c = if b.close >= b.open { up_c } else { down_c };
                let bh = ((b.volume / v_max).clamp(0.0, 1.0) as f32 * (vh - 8.0)).max(1.5);
                vol_sh = vol_sh.rounded_rect(
                    [cx_b - body_w * 0.5, vh - bh, body_w, bh],
                    1.0,
                    c.alpha(0.65),
                );
            }
        }

        let st_lay = store.clone();
        let sc_lay = scope.clone();
        let k_lay = self.key.clone();
        let st_mv = store.clone();
        let sc_mv = scope.clone();
        let k_mv = self.key.clone();
        let st_ex = store.clone();
        let sc_ex = scope.clone();
        let k_ex = self.key.clone();

        let mut price_box = el()
            .key(format!("{}/plot", self.key))
            .grow(1.0)
            .min_w(120.0)
            .h(ph)
            .clip_x()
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
                move |_, ev: PointerEvent, _| {
                    if n_vis == 0 {
                        return;
                    }
                    let idx = ((ev.x / ev.w.max(1.0)) * n_vis as f32)
                        .floor()
                        .clamp(0.0, (n_vis - 1) as f32) as usize;
                    let cur = st_mv
                        .get::<StockUiState>(&sc_mv, &k_mv)
                        .unwrap_or_default()
                        .hover_idx;
                    if cur != Some(idx) {
                        st_mv.update(&sc_mv, &k_mv, StockUiState::default, |u| {
                            u.hover_idx = Some(idx);
                        });
                    }
                },
            ))
            .on_hover_change_any(move |inside, _| {
                if !inside {
                    let cur = st_ex
                        .get::<StockUiState>(&sc_ex, &k_ex)
                        .unwrap_or_default()
                        .hover_idx;
                    if cur.is_some() {
                        st_ex.update(&sc_ex, &k_ex, StockUiState::default, |u| {
                            u.hover_idx = None;
                        });
                    }
                }
            })
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert()
                    .shape(price_sh),
            );

        if let Some(hi) = hover_idx
            && let Some(b) = vis_bars.get(hi)
        {
            let c = if b.close >= b.open { up_c } else { down_c };
            let mut rows = vec![
                ChartTooltipRow::new(loc.open.clone(), format_chart_number(b.open, self.decimals), Some(c)),
                ChartTooltipRow::new(loc.high_short.clone(), format_chart_number(b.high, self.decimals), None),
                ChartTooltipRow::new(loc.low_short.clone(), format_chart_number(b.low, self.decimals), None),
                ChartTooltipRow::new(loc.close.clone(), format_chart_number(b.close, self.decimals), None),
                ChartTooltipRow::new(loc.volume.clone(), format_chart_number(b.volume, 0), None),
            ];
            if ma_on {
                if let Some(Some(m5)) = ma5_all.get(lo_i + hi) {
                    rows.push(ChartTooltipRow::new("MA5", format_chart_number(*m5, self.decimals), Some(ma5_c)));
                }
                if let Some(Some(m10)) = ma10_all.get(lo_i + hi) {
                    rows.push(ChartTooltipRow::new("MA10", format_chart_number(*m10, self.decimals), Some(ma10_c)));
                }
            }
            let tip = build_tooltip_card(format!("{}/tooltip", self.key), b.date.clone(), rows, theme);
            let tx_px = place_tooltip_x((hi as f32 + 0.5) * slot_w, plot_w, 152.0);
            let tip = self.parts.apply_part(StockPart::Tooltip, tip, theme);
            price_box = price_box.child(tip.pin(Some(tx_px), Some(8.0), None, None));
        }

        let price_box = self.parts.apply_part(StockPart::Plot, price_box, theme);

        let mut y_col = col()
            .w(50.0)
            .h(ph)
            .pr(6.0)
            .shrink_by(0.0)
            .justify_between()
            .items_end();
        let mut ticks = Vec::new();
        let mut cur = y_lo;
        guard = 0;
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
                text(t).font(theme.font_strong()).color(theme.color_text).truncate(),
            );
        }
        let mut ctrls = row().gap(4.0).flex_wrap().center_y();
        let st_ma = store.clone();
        let sc_ma = scope.clone();
        let k_ma = self.key.clone();
        ctrls = ctrls.child(build_chip_button(
            format!("{}/ma-toggle", self.key),
            &loc.ma_toggle,
            ma_on,
            theme,
            TxHandler::from_erased(move |_, _| {
                st_ma.update(&sc_ma, &k_ma, StockUiState::default, |u| {
                    u.show_ma_override = Some(!ma_on);
                });
            }),
        ));
        let st_sc = store.clone();
        let sc_sc = scope.clone();
        let k_sc = self.key.clone();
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
            .child(row().w_full().min_w(0.0).child(y_col).child(price_box));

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
                        .child(
                            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                                .inert()
                                .shape(vol_sh),
                        ),
                );
            root = root.child(self.parts.apply_part(StockPart::Volume, vol_el, theme));
        }

        if self.show_slider && self.bars.len() >= 2 {
            let dates: Vec<String> = self.bars.iter().map(|b| b.date.clone()).collect();
            let closes: Vec<f64> = self.bars.iter().map(|b| b.close).collect();
            let mut slider = ChartSlider::new(slider_key)
                .default_range(self.default_slider_range.start, self.default_slider_range.end)
                .labels(dates)
                .preview_values(closes);
            if let Some(cb) = self.on_slider_change {
                slider = slider.on_change_rc(cb);
            }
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
