//! Multi-channel real-time process trend chart ([`RealtimeTrend`]) built directly on
//! [`antd_primitives::plot::PlotCanvas`], [`SignalRingBuffer`], [`MipmapSeries`], and
//! [`CurveInterpolation`].
//!
//! Strictly `0-FPS` idle when `frozen == true` or when no new samples are pushed into the
//! underlying ring buffers (zero internal timers or polling loops).

use std::collections::HashSet;
use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::core_icons;
use antd_primitives::icons::AntIcon;
use antd_primitives::plot::{
    AxisConfig, AxisRange, AxisUnit, CursorOverlayLayer, CurveInterpolation, GridLayer, GridStyle,
    LayerChannel, MipmapSeries, PlotCanvas, PlotController, PlotDragMode, PlotInteraction,
    PlotLayer, PlotPaintCtx, PlotViewport, PlotVisualPreset, SignalRingBuffer, TraceLayer,
    TraceSource,
};
use antd_primitives::primitives::PartModifiers;
use antd_tokens::theme::AntTheme;
use rune::{Color, Cursor, El, LineCap, Shape, StateAccess, TextStyle, Tx, TxHandler, col, el, row, text};

use super::{ensure_industrial_aa_contrast, format_eng_value, panel_surface, recessed_surface};
use crate::locale::DesktopLocale;

/// Semantic sub-parts exposed by [`RealtimeTrend`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RealtimeTrendPart {
    Root,
    Header,
    Legend,
    Canvas,
    Controls,
}

/// Signal backing for a single [`TrendChannel`].
#[derive(Clone)]
pub enum TrendChannelSource {
    /// Streaming circular buffer reacting directly via `LiveRev` with zero `view()` rebuilds.
    Ring {
        ring: SignalRingBuffer,
        window_samples: Option<usize>,
    },
    /// Immutable historical / static time-series mipmap.
    Static(MipmapSeries),
}

/// One plotted channel on [`RealtimeTrend`].
#[derive(Clone)]
pub struct TrendChannel {
    pub id: String,
    pub label: String,
    pub unit: String,
    pub color: Color,
    pub source: TrendChannelSource,
    pub stroke_width: f32,
    pub glow_alpha: f32,
    pub fill_alpha: f32,
    pub interpolation: CurveInterpolation,
    pub decimals: usize,
    pub visible: bool,
    pub latest_override: Option<f64>,
}

impl TrendChannel {
    /// Creates a real-time channel backed by a [`SignalRingBuffer`].
    pub fn ring(
        id: impl Into<String>,
        label: impl Into<String>,
        color: Color,
        ring: SignalRingBuffer,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            unit: String::new(),
            color,
            source: TrendChannelSource::Ring {
                ring,
                window_samples: None,
            },
            stroke_width: 1.85,
            glow_alpha: 0.14,
            fill_alpha: 0.0,
            interpolation: CurveInterpolation::Smooth,
            decimals: 1,
            visible: true,
            latest_override: None,
        }
    }

    /// Creates a static/historical channel backed by a [`MipmapSeries`].
    pub fn static_series(
        id: impl Into<String>,
        label: impl Into<String>,
        color: Color,
        series: MipmapSeries,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            unit: String::new(),
            color,
            source: TrendChannelSource::Static(series),
            stroke_width: 1.85,
            glow_alpha: 0.12,
            fill_alpha: 0.0,
            interpolation: CurveInterpolation::Smooth,
            decimals: 1,
            visible: true,
            latest_override: None,
        }
    }

    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = unit.into();
        self
    }

    pub fn stroke_width(mut self, width: f32) -> Self {
        self.stroke_width = width.max(0.75);
        self
    }

    pub fn glow_alpha(mut self, alpha: f32) -> Self {
        self.glow_alpha = alpha.clamp(0.0, 0.7);
        self
    }

    pub fn fill_alpha(mut self, alpha: f32) -> Self {
        self.fill_alpha = alpha.clamp(0.0, 0.6);
        self
    }

    pub fn interpolation(mut self, mode: CurveInterpolation) -> Self {
        self.interpolation = mode;
        self
    }

    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals.min(5);
        self
    }

    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    pub fn window_samples(mut self, count: usize) -> Self {
        if let TrendChannelSource::Ring { window_samples, .. } = &mut self.source {
            *window_samples = Some(count.max(16));
        }
        self
    }

    pub fn latest_value(mut self, val: f64) -> Self {
        self.latest_override = Some(val);
        self
    }

    fn current_value(&self) -> Option<f64> {
        if self.latest_override.is_some() {
            return self.latest_override;
        }
        match &self.source {
            TrendChannelSource::Ring { ring, .. } => {
                let mut tmp = Vec::new();
                ring.copy_latest_into(1, &mut tmp);
                tmp.last().map(|&v| f64::from(v))
            }
            TrendChannelSource::Static(series) => {
                series.samples().last().map(|&v| f64::from(v))
            }
        }
    }
}

/// High or low alarm warning band rendered inside [`RealtimeTrend`].
#[derive(Clone, Debug, PartialEq)]
pub struct TrendAlarmBand {
    pub low: f64,
    pub high: f64,
    pub color: Color,
    pub border_alpha: f32,
}

impl TrendAlarmBand {
    pub fn new(low: f64, high: f64, color: Color) -> Self {
        Self {
            low: low.min(high),
            high: low.max(high),
            color,
            border_alpha: 0.55,
        }
    }
}

/// Selectable time-window button shown in the [`RealtimeTrend`] header.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrendWindow {
    pub id: String,
    pub label: String,
    pub samples: usize,
}

impl TrendWindow {
    pub fn new(id: impl Into<String>, label: impl Into<String>, samples: usize) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            samples: samples.max(16),
        }
    }
}

struct TrendOverlayBandsLayer {
    id: String,
    bands: Vec<TrendAlarmBand>,
    setpoint: Option<(f64, Color)>,
}

impl PlotLayer for TrendOverlayBandsLayer {
    fn id(&self) -> &str {
        &self.id
    }

    fn channel(&self) -> LayerChannel {
        LayerChannel::Background
    }

    fn paint(&self, ctx: &PlotPaintCtx<'_>, mut shape: Shape) -> Shape {
        let [w, h] = ctx.size;
        for band in &self.bands {
            let y_hi = ctx.transform.y_to_px(band.high).clamp(0.0, h);
            let y_lo = ctx.transform.y_to_px(band.low).clamp(0.0, h);
            let top = y_hi.min(y_lo);
            let bh = (y_lo - y_hi).abs();
            if bh > 0.5 {
                shape = shape.rect([0.0, top, w, bh], band.color.alpha(0.10));
            }
            if y_hi > 0.5 && y_hi < h - 0.5 {
                shape = shape.segment(
                    [0.0, y_hi],
                    [w, y_hi],
                    1.0,
                    LineCap::Butt,
                    band.color.alpha(band.border_alpha),
                );
            }
            if y_lo > 0.5 && y_lo < h - 0.5 {
                shape = shape.segment(
                    [0.0, y_lo],
                    [w, y_lo],
                    1.0,
                    LineCap::Butt,
                    band.color.alpha(band.border_alpha),
                );
            }
        }
        if let Some((sp, sp_col)) = self.setpoint {
            let sy = ctx.transform.y_to_px(sp);
            if sy >= -1.0 && sy <= h + 1.0 {
                let dash = 7.0_f32;
                let gap = 5.0_f32;
                let mut x = 0.0_f32;
                while x < w {
                    let x2 = (x + dash).min(w);
                    shape = shape.segment([x, sy], [x2, sy], 1.25, LineCap::Butt, sp_col);
                    x += dash + gap;
                }
            }
        }
        shape
    }
}

#[derive(Clone, Debug, Default)]
struct TrendUiState {
    hidden_channels: HashSet<String>,
    frozen: Option<bool>,
    window_id: Option<String>,
}

pub type TrendToggleFn = Rc<dyn Fn(StateAccess<'_>, &str, bool, &mut Tx)>;
pub type TrendFreezeFn = Rc<dyn Fn(StateAccess<'_>, bool, &mut Tx)>;
pub type TrendWindowFn = Rc<dyn Fn(StateAccess<'_>, &str, &mut Tx)>;

/// Multi-channel industrial process trend chart built directly on [`PlotCanvas`].
pub struct RealtimeTrend {
    key: String,
    title: Option<String>,
    channels: Vec<TrendChannel>,
    y_range: AxisRange,
    x_range: Option<AxisRange>,
    x_unit: AxisUnit,
    y_unit: AxisUnit,
    height: f32,
    preset: Option<PlotVisualPreset>,
    setpoint: Option<f64>,
    setpoint_label: Option<String>,
    setpoint_color: Option<Color>,
    alarm_bands: Vec<TrendAlarmBand>,
    windows: Vec<TrendWindow>,
    active_window: Option<String>,
    default_window: Option<String>,
    frozen: Option<bool>,
    default_frozen: bool,
    show_legend: bool,
    show_freeze_toggle: bool,
    show_crosshair: bool,
    default_window_samples: usize,
    controller: Option<PlotController>,
    on_toggle_channel: Option<TrendToggleFn>,
    on_freeze_change: Option<TrendFreezeFn>,
    on_window_change: Option<TrendWindowFn>,
    parts: PartModifiers<RealtimeTrendPart>,
}

impl RealtimeTrend {
    pub fn new(key: impl Into<String>, channels: Vec<TrendChannel>) -> Self {
        Self {
            key: key.into(),
            title: None,
            channels,
            y_range: AxisRange::new(0.0, 100.0),
            x_range: None,
            x_unit: AxisUnit::Seconds,
            y_unit: AxisUnit::Plain,
            height: 220.0,
            preset: None,
            setpoint: None,
            setpoint_label: None,
            setpoint_color: None,
            alarm_bands: Vec::new(),
            windows: Vec::new(),
            active_window: None,
            default_window: None,
            frozen: None,
            default_frozen: true,
            show_legend: true,
            show_freeze_toggle: true,
            show_crosshair: true,
            default_window_samples: 240,
            controller: None,
            on_toggle_channel: None,
            on_freeze_change: None,
            on_window_change: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn y_range(mut self, min: f64, max: f64) -> Self {
        self.y_range = AxisRange::new(min.min(max), min.max(max).max(min + 1e-3));
        self
    }

    pub fn x_range(mut self, min: f64, max: f64) -> Self {
        self.x_range = Some(AxisRange::new(min.min(max), min.max(max).max(min + 1e-3)));
        self
    }

    pub fn x_unit(mut self, unit: AxisUnit) -> Self {
        self.x_unit = unit;
        self
    }

    pub fn y_unit(mut self, unit: AxisUnit) -> Self {
        self.y_unit = unit;
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(120.0);
        self
    }

    pub fn preset(mut self, preset: PlotVisualPreset) -> Self {
        self.preset = Some(preset);
        self
    }

    pub fn setpoint(mut self, value: f64) -> Self {
        self.setpoint = Some(value);
        self
    }

    pub fn setpoint_label(mut self, label: impl Into<String>) -> Self {
        self.setpoint_label = Some(label.into());
        self
    }

    pub fn setpoint_color(mut self, color: Color) -> Self {
        self.setpoint_color = Some(color);
        self
    }

    pub fn alarm_band(mut self, band: TrendAlarmBand) -> Self {
        self.alarm_bands.push(band);
        self
    }

    pub fn alarm_bands(mut self, bands: impl IntoIterator<Item = TrendAlarmBand>) -> Self {
        self.alarm_bands.extend(bands);
        self
    }

    pub fn windows(mut self, windows: impl IntoIterator<Item = TrendWindow>) -> Self {
        self.windows = windows.into_iter().collect();
        self
    }

    pub fn active_window(mut self, id: impl Into<String>) -> Self {
        self.active_window = Some(id.into());
        self
    }

    pub fn default_window(mut self, id: impl Into<String>) -> Self {
        self.default_window = Some(id.into());
        self
    }

    pub fn window_samples(mut self, samples: usize) -> Self {
        self.default_window_samples = samples.max(16);
        self
    }

    pub fn frozen(mut self, frozen: bool) -> Self {
        self.frozen = Some(frozen);
        self
    }

    pub fn default_frozen(mut self, frozen: bool) -> Self {
        self.default_frozen = frozen;
        self
    }

    pub fn show_legend(mut self, show: bool) -> Self {
        self.show_legend = show;
        self
    }

    pub fn show_freeze_toggle(mut self, show: bool) -> Self {
        self.show_freeze_toggle = show;
        self
    }

    pub fn show_crosshair(mut self, show: bool) -> Self {
        self.show_crosshair = show;
        self
    }

    pub fn controller(mut self, ctrl: PlotController) -> Self {
        self.controller = Some(ctrl);
        self
    }

    pub fn on_toggle_channel<S: 'static>(
        mut self,
        f: impl Fn(&mut S, &str, bool, &mut Tx) + 'static,
    ) -> Self {
        self.on_toggle_channel = Some(Rc::new(move |sa, id, vis, tx| {
            f(sa.downcast::<S>(), id, vis, tx);
        }));
        self
    }

    pub fn on_freeze_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, bool, &mut Tx) + 'static,
    ) -> Self {
        self.on_freeze_change = Some(Rc::new(move |sa, frozen, tx| {
            f(sa.downcast::<S>(), frozen, tx);
        }));
        self
    }

    pub fn on_window_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, &str, &mut Tx) + 'static,
    ) -> Self {
        self.on_window_change = Some(Rc::new(move |sa, id, tx| {
            f(sa.downcast::<S>(), id, tx);
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<RealtimeTrendPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().industrial;
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();

        let ui = store
            .get::<TrendUiState>(&scope, &self.key)
            .unwrap_or_default();
        let is_ctrl_frozen = self.frozen.is_some();
        let is_frozen = self
            .frozen
            .unwrap_or_else(|| ui.frozen.unwrap_or(self.default_frozen));

        let active_win_id = self
            .active_window
            .clone()
            .or_else(|| ui.window_id.clone())
            .or_else(|| self.default_window.clone())
            .or_else(|| self.windows.first().map(|w| w.id.clone()));
        let active_win_samples = active_win_id
            .as_deref()
            .and_then(|id| self.windows.iter().find(|w| w.id == id))
            .map_or(self.default_window_samples, |w| w.samples);

        let preset = self.preset.unwrap_or(if theme.dark {
            PlotVisualPreset::InstrumentDark
        } else {
            PlotVisualPreset::AntStandard
        });
        let bg = panel_surface(theme);
        let sp_color = self.setpoint_color.unwrap_or(theme.warning.base);
        let text_secondary = ensure_industrial_aa_contrast(theme.color_text_secondary, bg, theme.dark);

        let x_rng = self.x_range.unwrap_or_else(|| {
            if let Some(ch) = self.channels.iter().find_map(|c| match &c.source {
                TrendChannelSource::Static(s) => Some(s.x_range()),
                TrendChannelSource::Ring { .. } => None,
            }) {
                ch
            } else {
                AxisRange::new(0.0, active_win_samples as f64)
            }
        });
        let vp = PlotViewport::new(x_rng, self.y_range);
        let ctrl = self.controller.unwrap_or_else(|| {
            let c = PlotController::for_key(cx, &self.key, vp);
            c.set_units(self.x_unit.clone(), self.y_unit.clone());
            c
        });
        if ctrl.default_viewport() != vp {
            ctrl.set_default_viewport(vp);
            ctrl.set_viewport(vp);
        }
        ctrl.set_units(self.x_unit.clone(), self.y_unit.clone());
        ctrl.set_hover_placeholder(loc.trend_hover_hint.clone());

        let mut canvas = PlotCanvas::new(format!("{}/plot", self.key))
            .controller(ctrl.clone())
            .preset(preset)
            .height(self.height)
            .x_axis(AxisConfig::default().unit(self.x_unit).visible(true))
            .y_axis(AxisConfig::default().unit(self.y_unit).visible(true))
            .interaction(PlotInteraction {
                primary_drag: PlotDragMode::Pan,
                shift_drag: PlotDragMode::SelectRange,
                wheel_zoom_x: true,
                ctrl_wheel_zoom_y: false,
                double_click_reset: true,
                enable_crosshair: self.show_crosshair,
                enable_cursor_drag: false,
                keyboard_nav: true,
            })
            .layer(GridLayer::new(
                format!("{}/grid", self.key),
                GridStyle::Standard {
                    x_lines: 8,
                    y_lines: 5,
                },
            ));

        if !self.alarm_bands.is_empty() || self.setpoint.is_some() {
            canvas = canvas.layer(TrendOverlayBandsLayer {
                id: format!("{}/bands", self.key),
                bands: self.alarm_bands,
                setpoint: self.setpoint.map(|sp| (sp, sp_color)),
            });
        }

        let ctrl_toggle = self.on_toggle_channel.is_some();
        for ch in &self.channels {
            let is_vis = if ctrl_toggle {
                ch.visible
            } else {
                ch.visible && !ui.hidden_channels.contains(&ch.id)
            };
            if !is_vis {
                continue;
            }
            let src = match &ch.source {
                TrendChannelSource::Ring {
                    ring,
                    window_samples,
                } => TraceSource::Ring {
                    ring: ring.clone(),
                    window_samples: window_samples.unwrap_or(active_win_samples),
                    trigger: None,
                },
                TrendChannelSource::Static(series) => TraceSource::Mipmap(series.clone()),
            };
            canvas = canvas.layer(
                TraceLayer::new(format!("{}/ch-{}", self.key, ch.id), src)
                    .y_range(self.y_range)
                    .color(ch.color)
                    .stroke_width(ch.stroke_width)
                    .glow_alpha(if preset == PlotVisualPreset::InstrumentDark {
                        ch.glow_alpha
                    } else {
                        0.0
                    })
                    .fill_alpha(ch.fill_alpha)
                    .interpolation(ch.interpolation),
            );
        }

        canvas = canvas.layer(
            CursorOverlayLayer::new(format!("{}/overlay", self.key))
                .show_crosshair(self.show_crosshair)
                .show_playhead(false)
                .show_selection(true)
                .show_cursors(false)
                .show_trigger(false),
        );

        let canvas_el = self
            .parts
            .apply_part(RealtimeTrendPart::Canvas, canvas.build(cx), theme);

        // Header bar: title + live/freeze pill + window chips + hover crosshair readout
        let mut left_hdr = row().gap(8.0).center_y().flex_wrap().min_w(0.0);
        if let Some(t) = self.title {
            left_hdr = left_hdr.child(
                text(t)
                    .font(theme.font_strong())
                    .color(theme.color_text)
                    .truncate(),
            );
        }
        let status_fg = ensure_industrial_aa_contrast(
            if is_frozen {
                theme.warning.text
            } else {
                theme.success.text
            },
            bg,
            theme.dark,
        );
        let status_dot = el()
            .size(7.0, 7.0)
            .radius(3.5)
            .fill(if is_frozen {
                theme.warning.base
            } else {
                theme.success.base
            });
        left_hdr = left_hdr.child(
            row()
                .key(format!("{}/state-pill", self.key))
                .px(7.0)
                .h(20.0)
                .gap(5.0)
                .radius(10.0)
                .fill(recessed_surface(theme))
                .border(
                    1.0,
                    if is_frozen {
                        theme.warning.border
                    } else {
                        theme.success.border
                    },
                )
                .center_y()
                .child(status_dot)
                .child(
                    text(if is_frozen {
                        loc.trend_frozen.clone()
                    } else {
                        loc.trend_live.clone()
                    })
                    .font(TextStyle::new(10.5, 600.0).lh(14.0))
                    .color(status_fg),
                ),
        );

        if let Some(sp) = self.setpoint {
            let sp_lbl = self
                .setpoint_label
                .unwrap_or_else(|| loc.trend_setpoint.clone());
            let sp_fg = ensure_industrial_aa_contrast(sp_color, bg, theme.dark);
            left_hdr = left_hdr.child(
                text(format!("{sp_lbl}: {}", format_eng_value(sp, 1)))
                    .font(theme.font_tabular(11.0).lh(16.0))
                    .color(sp_fg),
            );
        }

        let mut controls = row().gap(6.0).center_y().flex_wrap().min_w(0.0);
        if self.show_crosshair {
            let readout_bg = recessed_surface(theme);
            let readout_fg = ensure_industrial_aa_contrast(
                theme.color_text_tertiary,
                readout_bg,
                theme.dark,
            );
            controls = controls.child(
                row()
                    .key(format!("{}/xy-readout", self.key))
                    .px(7.0)
                    .h(22.0)
                    .gap(5.0)
                    .radius(theme.border_radius_sm)
                    .fill(readout_bg)
                    .border(1.0, theme.color_border_secondary)
                    .center_y()
                    .child(
                        text("XY")
                            .font(theme.font_tabular(9.5).lh(12.0))
                            .color(readout_fg),
                    )
                    .child(
                        text(loc.trend_hover_hint.clone())
                            .w(94.0)
                            .font(theme.font_tabular(11.0).lh(14.0))
                            .color(readout_fg)
                            .truncate()
                            .live_text(ctrl.hover_readout()),
                    ),
            );
        }
        if !self.windows.is_empty() {
            let mut win_row = row().gap(3.0).center_y();
            for win in &self.windows {
                let active = active_win_id.as_deref() == Some(win.id.as_str());
                let wid = win.id.clone();
                let st_w = store.clone();
                let sc_w = scope.clone();
                let k_w = self.key.clone();
                let cb_w = self.on_window_change.clone();
                let is_ctrl_w = self.active_window.is_some();
                win_row = win_row.child(
                    el().key(format!("{}/win-{}", self.key, win.id))
                        .role("button")
                        .label(win.label.clone())
                        .px(7.0)
                        .h(22.0)
                        .radius(theme.border_radius_sm)
                        .fill(if active {
                            theme.primary.bg
                        } else {
                            recessed_surface(theme)
                        })
                        .border(
                            1.0,
                            if active {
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
                        .on_press(TxHandler::from_erased(move |sa, tx| {
                            if !is_ctrl_w {
                                st_w.update(&sc_w, &k_w, TrendUiState::default, |u| {
                                    u.window_id = Some(wid.clone());
                                });
                            }
                            if let Some(f) = &cb_w {
                                f(sa, &wid, tx);
                            }
                        }))
                        .child(
                            text(win.label.clone())
                                .font(theme.font_tabular(11.0).lh(14.0))
                                .color(if active {
                                    ensure_industrial_aa_contrast(theme.primary.text, theme.primary.bg, theme.dark)
                                } else {
                                    text_secondary
                                }),
                        ),
                );
            }
            controls = controls.child(win_row);
        }

        if self.show_freeze_toggle {
            let next_frozen = !is_frozen;
            let st_f = store.clone();
            let sc_f = scope.clone();
            let k_f = self.key.clone();
            let cb_f = self.on_freeze_change.clone();
            let icon = if is_frozen {
                &core_icons::PLAY_CIRCLE
            } else {
                &core_icons::PAUSE_CIRCLE
            };
            let btn_lbl = if is_frozen {
                loc.trend_resume.clone()
            } else {
                loc.trend_freeze.clone()
            };
            controls = controls.child(
                row()
                    .key(format!("{}/freeze-btn", self.key))
                    .role("button")
                    .label(btn_lbl.clone())
                    .px(8.0)
                    .h(22.0)
                    .gap(4.0)
                    .radius(theme.border_radius_sm)
                    .fill(recessed_surface(theme))
                    .border(
                        1.0,
                        if is_frozen {
                            theme.primary.border
                        } else {
                            theme.color_border
                        },
                    )
                    .hover_border(theme.primary.border_hover)
                    .cursor(Cursor::Pointer)
                    .focusable(true)
                    .keyboard_focus_only()
                    .press_on_return()
                    .center_y()
                    .on_press(TxHandler::from_erased(move |sa, tx| {
                        if !is_ctrl_frozen {
                            st_f.update(&sc_f, &k_f, TrendUiState::default, |u| {
                                u.frozen = Some(next_frozen);
                            });
                        }
                        if let Some(f) = &cb_f {
                            f(sa, next_frozen, tx);
                        }
                    }))
                    .child(AntIcon::new(icon).size(12.0).color(theme.color_text).build(cx))
                    .child(
                        text(btn_lbl)
                            .font(TextStyle::new(11.0, 500.0).lh(14.0))
                            .color(theme.color_text),
                    ),
            );
        }
        let controls = self
            .parts
            .apply_part(RealtimeTrendPart::Controls, controls, theme);

        let header = row()
            .key(format!("{}/header", self.key))
            .w_full()
            .min_w(0.0)
            .justify_between()
            .center_y()
            .flex_wrap()
            .gap(8.0)
            .child(left_hdr)
            .child(controls);
        let header = self
            .parts
            .apply_part(RealtimeTrendPart::Header, header, theme);

        let mut root = col()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .padding(12.0)
            .gap(10.0)
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary)
            .child(header)
            .child(canvas_el);

        if self.show_legend && !self.channels.is_empty() {
            let mut legend = row()
                .key(format!("{}/legend", self.key))
                .w_full()
                .min_w(0.0)
                .flex_wrap()
                .gap(6.0)
                .center_y();
            for ch in &self.channels {
                let is_vis = if ctrl_toggle {
                    ch.visible
                } else {
                    ch.visible && !ui.hidden_channels.contains(&ch.id)
                };
                let cid = ch.id.clone();
                let st_c = store.clone();
                let sc_c = scope.clone();
                let k_c = self.key.clone();
                let cb_c = self.on_toggle_channel.clone();
                let latest_str = ch
                    .current_value()
                    .map(|v| {
                        let fmt = format_eng_value(v, ch.decimals);
                        if ch.unit.is_empty() {
                            fmt
                        } else {
                            format!("{fmt} {}", ch.unit)
                        }
                    })
                    .unwrap_or_else(|| loc.trend_no_data.clone());
                let chip_bg = recessed_surface(theme);
                let dot_c = if is_vis {
                    ch.color
                } else {
                    theme.color_text_quaternary
                };
                legend = legend.child(
                    row()
                        .key(format!("{}/legend-{}", self.key, ch.id))
                        .role("button")
                        .label(format!("{} {latest_str}", ch.label))
                        .checked(is_vis)
                        .px(8.0)
                        .h(24.0)
                        .gap(6.0)
                        .radius(theme.border_radius_sm)
                        .fill(chip_bg)
                        .border(
                            1.0,
                            if is_vis {
                                ch.color.alpha(0.55)
                            } else {
                                theme.color_border_secondary
                            },
                        )
                        .hover_border(theme.primary.border_hover)
                        .opacity(if is_vis { 1.0 } else { 0.58 })
                        .cursor(Cursor::Pointer)
                        .focusable(true)
                        .keyboard_focus_only()
                        .press_on_return()
                        .center_y()
                        .on_press(TxHandler::from_erased(move |sa, tx| {
                            let next_vis = !is_vis;
                            if !ctrl_toggle {
                                st_c.update(&sc_c, &k_c, TrendUiState::default, |u| {
                                    if next_vis {
                                        u.hidden_channels.remove(&cid);
                                    } else {
                                        u.hidden_channels.insert(cid.clone());
                                    }
                                });
                            }
                            if let Some(f) = &cb_c {
                                f(sa, &cid, next_vis, tx);
                            }
                        }))
                        .child(el().w(10.0).h(3.0).radius(1.5).fill(dot_c))
                        .child(
                            text(ch.label.clone())
                                .font(TextStyle::new(11.5, 500.0).lh(15.0))
                                .color(theme.color_text),
                        )
                        .child(
                            text(latest_str)
                                .font(theme.font_tabular(11.0).lh(15.0))
                                .color(text_secondary),
                        ),
                );
            }
            root = root.child(
                self.parts
                    .apply_part(RealtimeTrendPart::Legend, legend, theme),
            );
        }

        let _ = AntTheme::light;
        self.parts.apply_root(root, theme)
    }
}
