//! Built-in composable plot layers: [`GridLayer`], [`RegionLayer`], [`WaveformEnvelopeLayer`],
//! [`TraceLayer`], and [`CursorOverlayLayer`].

use std::cell::RefCell;

use rune::{Color, LineCap, LiveRev, Shape};

use super::curve::{
    CurveInterpolation, bins_to_screen_polyline, fill_dense_waveform_band, prepare_curve_points,
    ring_to_screen_polyline, stroke_smooth_curve,
};
use super::data::{
    MipmapSeries, MultiChannelRing, SampleBin, SignalRingBuffer, TriggerConfig, TriggerMode,
};
use super::layer::{LayerChannel, PlotLayer, PlotPaintCtx};
use super::ticks::{AxisUnit, generate_log10_ticks};
use super::viewport::{AxisRange, AxisScale, ChannelLane, YAxisSide};

/// Grid style drawn by [`GridLayer`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GridStyle {
    Standard {
        x_lines: usize,
        y_lines: usize,
    },
    OscilloscopeGraticule {
        x_divs: usize,
        y_divs: usize,
        sub_divs: usize,
    },
    None,
}

impl Default for GridStyle {
    fn default() -> Self {
        Self::Standard {
            x_lines: 6,
            y_lines: 4,
        }
    }
}

/// Background grid, oscilloscope graticule, zero baseline, and multi-channel lane separator layer.
#[derive(Clone, Debug)]
pub struct GridLayer {
    id: String,
    style: GridStyle,
    lane_splits: Vec<f32>,
    show_zero_y: bool,
    lane_zero_lines: Vec<ChannelLane>,
}

impl GridLayer {
    pub fn new(id: impl Into<String>, style: GridStyle) -> Self {
        Self {
            id: id.into(),
            style,
            lane_splits: Vec::new(),
            show_zero_y: false,
            lane_zero_lines: Vec::new(),
        }
    }

    pub fn lane_splits(mut self, fracs: impl Into<Vec<f32>>) -> Self {
        self.lane_splits = fracs.into();
        self
    }

    pub fn show_zero_y(mut self, show: bool) -> Self {
        self.show_zero_y = show;
        self
    }

    pub fn lane_zero_lines(mut self, lanes: impl Into<Vec<ChannelLane>>) -> Self {
        self.lane_zero_lines = lanes.into();
        self
    }
}

impl PlotLayer for GridLayer {
    fn id(&self) -> &str {
        &self.id
    }

    fn channel(&self) -> LayerChannel {
        LayerChannel::Background
    }

    fn paint(&self, ctx: &PlotPaintCtx<'_>, mut shape: Shape) -> Shape {
        let [w, h] = ctx.size;
        let t = ctx.theme;
        match self.style {
            GridStyle::None => {}
            GridStyle::Standard { x_lines, y_lines } => {
                if ctx.viewport.x_scale == AxisScale::Log10 {
                    for tick in generate_log10_ticks(ctx.viewport.x, &AxisUnit::Plain) {
                        let x = tick.norm * w;
                        let c = if tick.major { t.grid_major } else { t.grid_minor };
                        let lw = if tick.major { 0.95 } else { 0.7 };
                        shape = shape.segment([x, 0.0], [x, h], lw, LineCap::Butt, c);
                    }
                } else if x_lines > 0 {
                    for i in 1..x_lines {
                        let x = (i as f32 / x_lines as f32) * w;
                        shape = shape.segment([x, 0.0], [x, h], 1.0, LineCap::Butt, t.grid_minor);
                    }
                }
                if ctx.viewport.y_scale == AxisScale::Log10 {
                    for tick in generate_log10_ticks(ctx.viewport.y, &AxisUnit::Plain) {
                        let y = (1.0 - tick.norm) * h;
                        let c = if tick.major { t.grid_major } else { t.grid_minor };
                        let lw = if tick.major { 0.95 } else { 0.7 };
                        shape = shape.segment([0.0, y], [w, y], lw, LineCap::Butt, c);
                    }
                } else if y_lines > 0 {
                    for j in 1..y_lines {
                        let y = (j as f32 / y_lines as f32) * h;
                        shape = shape.segment([0.0, y], [w, y], 1.0, LineCap::Butt, t.grid_minor);
                    }
                }
            }
            GridStyle::OscilloscopeGraticule {
                x_divs,
                y_divs,
                sub_divs,
            } => {
                let xd = x_divs.max(2);
                let yd = y_divs.max(2);
                let sd = sub_divs.max(1);
                for i in 1..xd {
                    let x = (i as f32 / xd as f32) * w;
                    let is_mid = i * 2 == xd;
                    let col = if is_mid { t.zero_axis } else { t.grid_major };
                    let lw = if is_mid { 1.1 } else { 0.85 };
                    shape = shape.segment([x, 0.0], [x, h], lw, LineCap::Butt, col);
                }
                for j in 1..yd {
                    let y = (j as f32 / yd as f32) * h;
                    let is_mid = j * 2 == yd;
                    let col = if is_mid { t.zero_axis } else { t.grid_major };
                    let lw = if is_mid { 1.1 } else { 0.85 };
                    shape = shape.segment([0.0, y], [w, y], lw, LineCap::Butt, col);
                }
                // Sub-division center crosshair ticks (classic bench oscilloscope look)
                let mid_x = w * 0.5;
                let mid_y = h * 0.5;
                let total_x = xd * sd;
                for i in 1..total_x {
                    if i % sd == 0 {
                        continue;
                    }
                    let x = (i as f32 / total_x as f32) * w;
                    shape = shape.segment(
                        [x, mid_y - 3.0],
                        [x, mid_y + 3.0],
                        1.0,
                        LineCap::Butt,
                        t.zero_axis,
                    );
                }
                let total_y = yd * sd;
                for j in 1..total_y {
                    if j % sd == 0 {
                        continue;
                    }
                    let y = (j as f32 / total_y as f32) * h;
                    shape = shape.segment(
                        [mid_x - 3.0, y],
                        [mid_x + 3.0, y],
                        1.0,
                        LineCap::Butt,
                        t.zero_axis,
                    );
                }
            }
        }
        if self.show_zero_y && ctx.viewport.y.contains(0.0) {
            let zy = ctx.transform.y_to_px(0.0);
            shape = shape.segment([0.0, zy], [w, zy], 1.0, LineCap::Butt, t.zero_axis);
        }
        for &frac in &self.lane_splits {
            let y = frac.clamp(0.0, 1.0) * h;
            shape = shape.segment([0.0, y], [w, y], 1.0, LineCap::Butt, t.border);
        }
        for lane in &self.lane_zero_lines {
            let [_, top, _, lh] = ctx.transform.lane_rect(*lane);
            let zy = top + lh * 0.5;
            shape = shape.segment([0.0, zy], [w, zy], 1.0, LineCap::Butt, t.zero_axis);
        }
        shape
    }
}

/// Highlighted horizontal time band (e.g. audio loop marker or anomaly window).
#[derive(Clone, Debug, PartialEq)]
pub struct PlotRegion {
    pub id: String,
    pub x_start: f64,
    pub x_end: f64,
    pub color: Color,
    pub border_color: Option<Color>,
}

impl PlotRegion {
    pub fn new(id: impl Into<String>, x_start: f64, x_end: f64, color: Color) -> Self {
        let (lo, hi) = if x_start <= x_end {
            (x_start, x_end)
        } else {
            (x_end, x_start)
        };
        Self {
            id: id.into(),
            x_start: lo,
            x_end: hi,
            color,
            border_color: None,
        }
    }

    pub fn border_color(mut self, color: Color) -> Self {
        self.border_color = Some(color);
        self
    }
}

/// Background layer rendering clipped vertical bands for [`PlotRegion`] markers.
#[derive(Clone, Debug)]
pub struct RegionLayer {
    id: String,
    regions: Vec<PlotRegion>,
}

impl RegionLayer {
    pub fn new(id: impl Into<String>, regions: Vec<PlotRegion>) -> Self {
        Self {
            id: id.into(),
            regions,
        }
    }
}

impl PlotLayer for RegionLayer {
    fn id(&self) -> &str {
        &self.id
    }

    fn channel(&self) -> LayerChannel {
        LayerChannel::Background
    }

    fn paint(&self, ctx: &PlotPaintCtx<'_>, mut shape: Shape) -> Shape {
        let [w, h] = ctx.size;
        for r in &self.regions {
            let x0 = ctx.transform.x_to_px(r.x_start).clamp(0.0, w);
            let x1 = ctx.transform.x_to_px(r.x_end).clamp(0.0, w);
            if x1 - x0 <= 0.5 {
                continue;
            }
            shape = shape.rect([x0, 0.0, x1 - x0, h], r.color);
            if let Some(bc) = r.border_color {
                shape = shape
                    .segment([x0, 0.0], [x0, h], 1.0, LineCap::Butt, bc)
                    .segment([x1, 0.0], [x1, h], 1.0, LineCap::Butt, bc);
            }
        }
        shape
    }
}

/// Rendering style for [`WaveformEnvelopeLayer`].
#[derive(Clone, Copy, Debug, PartialEq)]
#[derive(Default)]
pub enum WaveformStyle {
    #[default]
    MirrorEnvelope,
    Bars {
        bar_width: f32,
        bar_gap: f32,
        bar_radius: f32,
    },
    Line {
        stroke_width: f32,
    },
}


/// Signal backing for [`WaveformEnvelopeLayer`].
#[derive(Clone)]
pub enum WaveformSource {
    Mipmap(MipmapSeries),
    Ring {
        ring: SignalRingBuffer,
        window_samples: usize,
    },
    MultiRingChannel {
        ring: MultiChannelRing,
        channel: usize,
        window_samples: usize,
    },
}

/// High-performance audio/signal waveform envelope layer supporting millions of samples via
/// [`MipmapSeries`] or zero-rebuild live streaming via [`SignalRingBuffer`] / [`MultiChannelRing`].
pub struct WaveformEnvelopeLayer {
    id: String,
    source: WaveformSource,
    style: WaveformStyle,
    lane: ChannelLane,
    y_range: Option<AxisRange>,
    wave_color: Option<Color>,
    played_color: Option<Color>,
    rms_color: Option<Color>,
    show_rms: bool,
    show_center_line: bool,
    bins_scratch: RefCell<Vec<SampleBin>>,
    pts_scratch: RefCell<Vec<[f64; 2]>>,
    poly_scratch: RefCell<Vec<[f32; 2]>>,
    smooth_scratch: RefCell<Vec<[f32; 2]>>,
}

impl WaveformEnvelopeLayer {
    pub fn new(id: impl Into<String>, source: WaveformSource) -> Self {
        Self {
            id: id.into(),
            source,
            style: WaveformStyle::MirrorEnvelope,
            lane: ChannelLane::full(),
            y_range: Some(AxisRange::new(-1.0, 1.0)),
            wave_color: None,
            played_color: None,
            rms_color: None,
            show_rms: true,
            show_center_line: true,
            bins_scratch: RefCell::new(Vec::new()),
            pts_scratch: RefCell::new(Vec::new()),
            poly_scratch: RefCell::new(Vec::new()),
            smooth_scratch: RefCell::new(Vec::new()),
        }
    }

    pub fn style(mut self, style: WaveformStyle) -> Self {
        self.style = style;
        self
    }

    pub fn lane(mut self, lane: ChannelLane) -> Self {
        self.lane = lane;
        self
    }

    pub fn y_range(mut self, range: AxisRange) -> Self {
        self.y_range = Some(range);
        self
    }

    pub fn wave_color(mut self, color: Color) -> Self {
        self.wave_color = Some(color);
        self
    }

    pub fn played_color(mut self, color: Color) -> Self {
        self.played_color = Some(color);
        self
    }

    pub fn rms_color(mut self, color: Color) -> Self {
        self.rms_color = Some(color);
        self
    }

    pub fn show_rms(mut self, show: bool) -> Self {
        self.show_rms = show;
        self
    }

    pub fn show_center_line(mut self, show: bool) -> Self {
        self.show_center_line = show;
        self
    }
}

impl PlotLayer for WaveformEnvelopeLayer {
    fn id(&self) -> &str {
        &self.id
    }

    fn channel(&self) -> LayerChannel {
        LayerChannel::Data
    }

    fn external_rev(&self) -> Option<LiveRev> {
        match &self.source {
            WaveformSource::Mipmap(_) => None,
            WaveformSource::Ring { ring, .. } => Some(ring.live_rev().clone()),
            WaveformSource::MultiRingChannel { ring, .. } => Some(ring.live_rev().clone()),
        }
    }

    fn paint(&self, ctx: &PlotPaintCtx<'_>, mut shape: Shape) -> Shape {
        let [w, _] = ctx.size;
        let [_, lane_top, _, lane_h] = ctx.transform.lane_rect(self.lane);
        let y_range = self.y_range.unwrap_or(ctx.viewport.y);
        let mid_y = ctx.transform.y_to_px_in_lane(0.0, y_range, self.lane).clamp(lane_top, lane_top + lane_h);
        let unplayed = self.wave_color.unwrap_or(ctx.theme.channel_palette[0].alpha(0.55));
        let played = self.played_color.unwrap_or(ctx.theme.playhead);
        let rms_c = self.rms_color.unwrap_or(played.alpha(0.45));
        let playhead_px = ctx.playhead_x.map(|ph| ctx.transform.x_to_px(ph));

        if self.show_center_line {
            shape = shape.segment([0.0, mid_y], [w, mid_y], 1.0, LineCap::Butt, ctx.theme.zero_axis);
        }

        let eff_scale = ctx.scale.clamp(1.0, 2.0);
        let target_bins = match self.style {
            WaveformStyle::MirrorEnvelope => ((w * eff_scale).ceil() as usize).clamp(32, 2400),
            WaveformStyle::Bars { bar_width, bar_gap, .. } => {
                let stride = (bar_width + bar_gap).max(2.0);
                (w / stride).floor().max(4.0) as usize
            }
            WaveformStyle::Line { .. } => ((w * eff_scale).ceil() as usize).clamp(64, 2000),
        };

        // Line mode switches to exact raw points when zoomed in tightly on a mipmap series.
        if let WaveformStyle::Line { stroke_width } = self.style
            && let WaveformSource::Mipmap(series) = &self.source
        {
            let vis_samples = (ctx.viewport.x.span() / series.x_step()).abs();
            if vis_samples <= (target_bins as f64) * 1.25 {
                let mut pts_raw = self.pts_scratch.borrow_mut();
                series.query_raw_points(ctx.viewport.x.min, ctx.viewport.x.max, &mut pts_raw);
                if pts_raw.len() >= 2 {
                    let mut poly = self.poly_scratch.borrow_mut();
                    poly.clear();
                    poly.reserve(pts_raw.len());
                    for &[x, y] in pts_raw.iter() {
                        poly.push([
                            ctx.transform.x_to_px(x),
                            ctx.transform.y_to_px_in_lane(y, y_range, self.lane),
                        ]);
                    }
                    let mut smooth = self.smooth_scratch.borrow_mut();
                    prepare_curve_points(&poly, CurveInterpolation::Smooth, ctx.scale, &mut smooth);
                    let line_c = if playhead_px.is_some() { played } else { unplayed };
                    shape = stroke_smooth_curve(
                        shape,
                        &smooth,
                        stroke_width.max(0.8),
                        line_c,
                        0.0,
                        ctx.scale,
                    );
                }
                return shape;
            }
        }

        let mut bins = self.bins_scratch.borrow_mut();
        let is_ring = match &self.source {
            WaveformSource::Mipmap(series) => {
                series.query_buckets(ctx.viewport.x.min, ctx.viewport.x.max, target_bins, &mut bins);
                false
            }
            WaveformSource::Ring { ring, window_samples } => {
                ring.query_latest_buckets(*window_samples, target_bins, &mut bins);
                true
            }
            WaveformSource::MultiRingChannel { ring, channel, window_samples } => {
                ring.query_channel_latest_buckets(*channel, *window_samples, target_bins, &mut bins);
                true
            }
        };
        if bins.is_empty() {
            return shape;
        }

        let bin_count = bins.len();
        let bin_x_px = |idx: usize, b: &SampleBin| -> f32 {
            if is_ring {
                let u = if bin_count <= 1 {
                    0.5
                } else {
                    idx as f32 / (bin_count - 1) as f32
                };
                u * w
            } else {
                ctx.transform.x_to_px(b.x_center)
            }
        };

        match self.style {
            WaveformStyle::MirrorEnvelope => {
                let min_col_w = 1.0 / eff_scale;
                let pad_y = 2.0_f32;
                let max_top = lane_top + pad_y;
                let max_bot = (lane_top + lane_h - pad_y).max(max_top + 1.0);
                for (i, b) in bins.iter().enumerate() {
                    let x = if is_ring {
                        (i as f32 / bin_count as f32) * w
                    } else {
                        ctx.transform.x_to_px(b.x_start)
                    };
                    let next_x = if is_ring {
                        ((i + 1) as f32 / bin_count as f32) * w
                    } else {
                        ctx.transform.x_to_px(b.x_end)
                    };
                    let col_w = (next_x - x).abs().max(min_col_w);
                    if x + col_w < 0.0 || x > w {
                        continue;
                    }
                    let y_hi = ctx.transform.y_to_px_in_lane(f64::from(b.max), y_range, self.lane).clamp(max_top, max_bot);
                    let y_lo = ctx.transform.y_to_px_in_lane(f64::from(b.min), y_range, self.lane).clamp(max_top, max_bot);
                    let top = y_hi.min(y_lo);
                    let bh = (y_lo - y_hi).abs().max(1.2);
                    let is_played = playhead_px.is_some_and(|ph| x + col_w * 0.5 <= ph);
                    shape = shape.rect([x, top, col_w, bh], if is_played { played } else { unplayed });
                    if self.show_rms && b.rms > 1e-4 {
                        let ry_hi = ctx.transform.y_to_px_in_lane(f64::from(b.rms), y_range, self.lane).clamp(max_top, max_bot);
                        let ry_lo = ctx.transform.y_to_px_in_lane(f64::from(-b.rms), y_range, self.lane).clamp(max_top, max_bot);
                        let rtop = ry_hi.min(ry_lo);
                        let rbh = (ry_lo - ry_hi).abs().max(1.0);
                        let rc = if is_played { played.alpha(0.65) } else { rms_c };
                        shape = shape.rect([x, rtop, col_w, rbh], rc);
                    }
                }
            }
            WaveformStyle::Bars {
                bar_width,
                bar_gap,
                bar_radius,
            } => {
                let stride = (bar_width + bar_gap).max(2.0);
                let pad_y = 3.0_f32;
                let max_half = ((lane_h * 0.5) - pad_y).max(2.0);
                let peak_scale = y_range.span().max(1e-6) * 0.5;
                for (i, b) in bins.iter().enumerate() {
                    let cx_px = if is_ring {
                        (i as f32 + 0.5) * stride
                    } else {
                        bin_x_px(i, b)
                    };
                    let x = cx_px - bar_width * 0.5;
                    if x + bar_width < 0.0 || x > w {
                        continue;
                    }
                    let amp = b.max.abs().max(b.min.abs());
                    let frac = (f64::from(amp) / peak_scale).clamp(0.0, 1.0) as f32;
                    let half = (frac * max_half).max(1.5);
                    let is_played = playhead_px.is_some_and(|ph| cx_px <= ph);
                    let r = bar_radius.min(bar_width * 0.5).min(half);
                    shape = shape.rounded_rect(
                        [x, mid_y - half, bar_width, half * 2.0],
                        r,
                        if is_played { played } else { unplayed },
                    );
                }
            }
            WaveformStyle::Line { stroke_width } => {
                let line_c = if playhead_px.is_some() { played } else { unplayed };
                let mut poly = self.poly_scratch.borrow_mut();
                let dual_extrema_bins =
                    bins_to_screen_polyline(&bins, is_ring, w, y_range, self.lane, ctx, &mut poly);
                if dual_extrema_bins * 3 > bins.len() && bins.len() > 64 {
                    shape = fill_dense_waveform_band(
                        shape,
                        &bins,
                        is_ring,
                        w,
                        y_range,
                        self.lane,
                        ctx,
                        stroke_width.max(1.0),
                        line_c,
                    );
                } else {
                    let mut smooth = self.smooth_scratch.borrow_mut();
                    prepare_curve_points(&poly, CurveInterpolation::Smooth, ctx.scale, &mut smooth);
                    shape = stroke_smooth_curve(
                        shape,
                        &smooth,
                        stroke_width.max(0.8),
                        line_c,
                        0.0,
                        ctx.scale,
                    );
                }
            }
        }

        shape
    }
}

/// Signal backing for [`TraceLayer`].
#[derive(Clone)]
pub enum TraceSource {
    Mipmap(MipmapSeries),
    Ring {
        ring: SignalRingBuffer,
        window_samples: usize,
        trigger: Option<TriggerConfig>,
    },
    MultiRingChannel {
        ring: MultiChannelRing,
        channel: usize,
        window_samples: usize,
        trigger: Option<TriggerConfig>,
    },
}

/// Continuous multi-channel industrial / oscilloscope trace layer with per-channel vertical range,
/// optional phosphor glow halo, and sub-sample trigger phase lock.
pub struct TraceLayer {
    id: String,
    source: TraceSource,
    lane: ChannelLane,
    y_range: Option<AxisRange>,
    y_axis: YAxisSide,
    color: Option<Color>,
    stroke_width: f32,
    glow_alpha: f32,
    fill_alpha: f32,
    interpolation: CurveInterpolation,
    trace_scratch: RefCell<Vec<f32>>,
    bins_scratch: RefCell<Vec<SampleBin>>,
    raw_pts_scratch: RefCell<Vec<[f64; 2]>>,
    poly_scratch: RefCell<Vec<[f32; 2]>>,
    smooth_scratch: RefCell<Vec<[f32; 2]>>,
    last_valid_trace: RefCell<Vec<f32>>,
    last_frac: RefCell<f64>,
}

impl TraceLayer {
    pub fn new(id: impl Into<String>, source: TraceSource) -> Self {
        Self {
            id: id.into(),
            source,
            lane: ChannelLane::full(),
            y_range: None,
            y_axis: YAxisSide::Left,
            color: None,
            stroke_width: 1.75,
            glow_alpha: 0.0,
            fill_alpha: 0.0,
            interpolation: CurveInterpolation::Smooth,
            trace_scratch: RefCell::new(Vec::new()),
            bins_scratch: RefCell::new(Vec::new()),
            raw_pts_scratch: RefCell::new(Vec::new()),
            poly_scratch: RefCell::new(Vec::new()),
            smooth_scratch: RefCell::new(Vec::new()),
            last_valid_trace: RefCell::new(Vec::new()),
            last_frac: RefCell::new(0.0),
        }
    }

    pub fn interpolation(mut self, mode: CurveInterpolation) -> Self {
        self.interpolation = mode;
        self
    }

    pub fn lane(mut self, lane: ChannelLane) -> Self {
        self.lane = lane;
        self
    }

    pub fn y_range(mut self, range: AxisRange) -> Self {
        self.y_range = Some(range);
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn stroke_width(mut self, width: f32) -> Self {
        self.stroke_width = width.max(0.5);
        self
    }

    pub fn glow_alpha(mut self, alpha: f32) -> Self {
        self.glow_alpha = alpha.clamp(0.0, 0.8);
        self
    }

    pub fn fill_alpha(mut self, alpha: f32) -> Self {
        self.fill_alpha = alpha.clamp(0.0, 0.8);
        self
    }

    pub fn y_axis(mut self, side: YAxisSide) -> Self {
        self.y_axis = side;
        self
    }
}

impl PlotLayer for TraceLayer {
    fn id(&self) -> &str {
        &self.id
    }

    fn channel(&self) -> LayerChannel {
        LayerChannel::Data
    }

    fn external_rev(&self) -> Option<LiveRev> {
        match &self.source {
            TraceSource::Mipmap(_) => None,
            TraceSource::Ring { ring, .. } => Some(ring.live_rev().clone()),
            TraceSource::MultiRingChannel { ring, .. } => Some(ring.live_rev().clone()),
        }
    }

    fn paint(&self, ctx: &PlotPaintCtx<'_>, mut shape: Shape) -> Shape {
        let [w, _] = ctx.size;
        let (y_range, y_scale) = match self.y_axis {
            YAxisSide::Left => (
                self.y_range.unwrap_or(ctx.viewport.y),
                ctx.viewport.y_scale,
            ),
            YAxisSide::Right => (
                self.y_range.or(ctx.y_right).unwrap_or(ctx.viewport.y),
                if ctx.y_right.is_some() {
                    ctx.y_right_scale
                } else {
                    ctx.viewport.y_scale
                },
            ),
        };
        let color = self.color.unwrap_or(ctx.theme.channel_palette[0]);
        let eff_scale = ctx.scale.clamp(1.0, 2.0);
        let target_bins = ((w * eff_scale).ceil() as usize).clamp(64, 2400);
        let mut poly = self.poly_scratch.borrow_mut();
        poly.clear();

        match &self.source {
            TraceSource::Mipmap(series) => {
                let vis_samples = (ctx.viewport.x.span() / series.x_step()).abs();
                if vis_samples <= (target_bins as f64) * 1.25 {
                    let mut raw_pts = self.raw_pts_scratch.borrow_mut();
                    series.query_raw_points(ctx.viewport.x.min, ctx.viewport.x.max, &mut raw_pts);
                    poly.reserve(raw_pts.len());
                    for &[x, y] in raw_pts.iter() {
                        poly.push([
                            ctx.transform.x_to_px(x),
                            ctx.transform.y_to_px_in_lane_scaled(y, y_range, self.lane, y_scale),
                        ]);
                    }
                } else {
                    let mut bins = self.bins_scratch.borrow_mut();
                    series.query_buckets(
                        ctx.viewport.x.min,
                        ctx.viewport.x.max,
                        target_bins,
                        &mut bins,
                    );
                    let mut tmp_ctx = *ctx;
                    tmp_ctx.viewport.y_scale = y_scale;
                    let _ = bins_to_screen_polyline(
                        &bins,
                        false,
                        w,
                        y_range,
                        self.lane,
                        &tmp_ctx,
                        &mut poly,
                    );
                }
            }
            TraceSource::Ring { ring, window_samples, trigger } => {
                let mut buf = self.trace_scratch.borrow_mut();
                let frac = if let Some(cfg) = trigger {
                    let res = ring.query_triggered_into(cfg, *window_samples, &mut buf);
                    if res.triggered || cfg.mode == TriggerMode::Auto || self.last_valid_trace.borrow().is_empty() {
                        *self.last_valid_trace.borrow_mut() = buf.clone();
                        *self.last_frac.borrow_mut() = res.fractional_offset;
                        res.fractional_offset
                    } else {
                        buf.clone_from(&self.last_valid_trace.borrow());
                        *self.last_frac.borrow()
                    }
                } else {
                    ring.copy_latest_into(*window_samples, &mut buf);
                    0.0
                };
                ring_to_screen_polyline(&buf, frac, w, y_range, self.lane, ctx, target_bins, &mut poly);
            }
            TraceSource::MultiRingChannel {
                ring,
                channel,
                window_samples,
                trigger,
            } => {
                let mut buf = self.trace_scratch.borrow_mut();
                let frac = if let Some(cfg) = trigger {
                    let res = ring.query_channel_triggered_into(cfg, *channel, *window_samples, &mut buf);
                    if res.triggered || cfg.mode == TriggerMode::Auto || self.last_valid_trace.borrow().is_empty() {
                        *self.last_valid_trace.borrow_mut() = buf.clone();
                        *self.last_frac.borrow_mut() = res.fractional_offset;
                        res.fractional_offset
                    } else {
                        buf.clone_from(&self.last_valid_trace.borrow());
                        *self.last_frac.borrow()
                    }
                } else {
                    ring.copy_channel_latest_into(*channel, *window_samples, &mut buf);
                    0.0
                };
                ring_to_screen_polyline(&buf, frac, w, y_range, self.lane, ctx, target_bins, &mut poly);
            }
        }

        let mut smooth = self.smooth_scratch.borrow_mut();
        prepare_curve_points(&poly, self.interpolation, ctx.scale, &mut smooth);

        if smooth.len() >= 2 {
            if self.fill_alpha > 0.005 {
                let zy = ctx.transform.y_to_px_in_lane(0.0, y_range, self.lane);
                let mut area = smooth.clone();
                if let (Some(last), Some(first)) = (smooth.last(), smooth.first()) {
                    area.push([last[0], zy]);
                    area.push([first[0], zy]);
                    shape = shape.fill(area, color.alpha(self.fill_alpha));
                }
            }
            shape = stroke_smooth_curve(
                shape,
                &smooth,
                self.stroke_width,
                color,
                self.glow_alpha,
                ctx.scale,
            );
        }
        shape
    }
}

/// Interactive overlay layer rendering selection band, playhead, A/B cursors, trigger level,
/// and hover crosshair strictly on [`LayerChannel::Overlay`].
#[derive(Clone, Debug)]
pub struct CursorOverlayLayer {
    id: String,
    show_crosshair: bool,
    show_playhead: bool,
    show_selection: bool,
    show_cursors: bool,
    show_trigger: bool,
    trigger_y_range: Option<AxisRange>,
}

impl CursorOverlayLayer {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            show_crosshair: true,
            show_playhead: true,
            show_selection: true,
            show_cursors: true,
            show_trigger: true,
            trigger_y_range: None,
        }
    }

    pub fn show_crosshair(mut self, show: bool) -> Self {
        self.show_crosshair = show;
        self
    }

    pub fn show_playhead(mut self, show: bool) -> Self {
        self.show_playhead = show;
        self
    }

    pub fn show_selection(mut self, show: bool) -> Self {
        self.show_selection = show;
        self
    }

    pub fn show_cursors(mut self, show: bool) -> Self {
        self.show_cursors = show;
        self
    }

    pub fn show_trigger(mut self, show: bool) -> Self {
        self.show_trigger = show;
        self
    }

    pub fn trigger_y_range(mut self, range: AxisRange) -> Self {
        self.trigger_y_range = Some(range);
        self
    }
}

impl PlotLayer for CursorOverlayLayer {
    fn id(&self) -> &str {
        &self.id
    }

    fn channel(&self) -> LayerChannel {
        LayerChannel::Overlay
    }

    fn paint(&self, ctx: &PlotPaintCtx<'_>, mut shape: Shape) -> Shape {
        let [w, h] = ctx.size;
        let t = ctx.theme;

        if self.show_selection
            && let Some((s0, s1)) = ctx.selection_x
        {
            let (lo, hi) = if s0 <= s1 { (s0, s1) } else { (s1, s0) };
            let x0 = ctx.transform.x_to_px(lo).clamp(0.0, w);
            let x1 = ctx.transform.x_to_px(hi).clamp(0.0, w);
            if x1 - x0 >= 1.0 {
                shape = shape
                    .rect([x0, 0.0, x1 - x0, h], t.selection_fill)
                    .segment([x0, 0.0], [x0, h], 1.5, LineCap::Butt, t.selection_border)
                    .segment([x1, 0.0], [x1, h], 1.5, LineCap::Butt, t.selection_border);
                // Draggable edge grip tabs (`A` / `B`) on left and right selection boundaries.
                let grip_h = 18.0_f32.min(h * 0.35);
                let grip_y = (h * 0.5 - grip_h * 0.5).max(0.0);
                shape = shape
                    .rounded_rect([x0 - 3.0, grip_y, 6.0, grip_h], 2.0, t.selection_border)
                    .rounded_rect([x1 - 3.0, grip_y, 6.0, grip_h], 2.0, t.selection_border);
            }
        }

        if let Some([bx, by, bw, bh]) = ctx.zoom_box_px
            && bw > 1.0
            && bh > 1.0
        {
            shape = shape
                .rect([bx, by, bw, bh], t.selection_fill.alpha(0.28))
                .segment([bx, by], [bx + bw, by], 1.25, LineCap::Butt, t.selection_border)
                .segment([bx, by + bh], [bx + bw, by + bh], 1.25, LineCap::Butt, t.selection_border)
                .segment([bx, by], [bx, by + bh], 1.25, LineCap::Butt, t.selection_border)
                .segment([bx + bw, by], [bx + bw, by + bh], 1.25, LineCap::Butt, t.selection_border);
        }

        if self.show_trigger
            && let Some(level) = ctx.trigger_level
        {
            let yr = self.trigger_y_range.unwrap_or(ctx.viewport.y);
            let ty = ctx.transform.y_to_px_in_lane(f64::from(level), yr, ChannelLane::full());
            if ty >= -2.0 && ty <= h + 2.0 {
                // Dashed horizontal line
                let dash = 6.0_f32;
                let gap = 5.0_f32;
                let mut x = 0.0_f32;
                while x < w - 10.0 {
                    let x2 = (x + dash).min(w - 10.0);
                    shape = shape.segment([x, ty], [x2, ty], 1.0, LineCap::Butt, t.trigger.alpha(0.75));
                    x += dash + gap;
                }
                // Right-edge triangle pointer
                shape = shape.fill(
                    vec![[w - 9.0, ty], [w - 1.0, ty - 5.0], [w - 1.0, ty + 5.0]],
                    t.trigger,
                );
            }
        }

        if self.show_cursors {
            let draw_x_cursor = |mut s: Shape, val: Option<f64>, c: Color| -> Shape {
                if let Some(x_val) = val {
                    let x = ctx.transform.x_to_px(x_val);
                    if x >= -1.0 && x <= w + 1.0 {
                        s = s
                            .segment([x, 0.0], [x, h], 1.4, LineCap::Butt, c)
                            .fill(vec![[x - 5.0, 0.0], [x + 5.0, 0.0], [x, 7.5]], c)
                            .fill(vec![[x - 4.0, h], [x + 4.0, h], [x, h - 6.0]], c);
                    }
                }
                s
            };
            let draw_y_cursor = |mut s: Shape, val: Option<f64>, c: Color| -> Shape {
                if let Some(y_val) = val {
                    let y = ctx.transform.y_to_px(y_val);
                    if y >= -1.0 && y <= h + 1.0 {
                        s = s
                            .segment([0.0, y], [w, y], 1.35, LineCap::Butt, c)
                            .fill(vec![[0.0, y - 5.0], [0.0, y + 5.0], [7.5, y]], c);
                    }
                }
                s
            };
            shape = draw_x_cursor(shape, ctx.cursors.x_a, t.cursor_a);
            shape = draw_x_cursor(shape, ctx.cursors.x_b, t.cursor_b);
            shape = draw_y_cursor(shape, ctx.cursors.y_a, t.cursor_a);
            shape = draw_y_cursor(shape, ctx.cursors.y_b, t.cursor_b);
        }

        if self.show_playhead
            && let Some(ph) = ctx.playhead_x
        {
            let x = ctx.transform.x_to_px(ph);
            if x >= -2.0 && x <= w + 2.0 {
                shape = shape
                    .segment([x, 0.0], [x, h], 1.75, LineCap::Butt, t.playhead)
                    .fill(vec![[x - 5.0, 0.0], [x + 5.0, 0.0], [x, 7.5]], t.playhead);
            }
        }

        if self.show_crosshair
            && let Some([hx, hy]) = ctx.hover_px
            && hx >= 0.0
            && hx <= w
            && hy >= 0.0
            && hy <= h
        {
            shape = shape
                .segment([hx, 0.0], [hx, h], 1.0, LineCap::Butt, t.crosshair)
                .segment([0.0, hy], [w, hy], 1.0, LineCap::Butt, t.crosshair.alpha(0.55));
        }

        shape
    }
}
