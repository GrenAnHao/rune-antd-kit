//! Coordinate spaces, axis ranges, logarithmic/linear scaling, multi-channel lane splits,
//! and bidirectional data-to-pixel transforms for [`super::PlotCanvas`].

/// Axis mapping scale.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AxisScale {
    #[default]
    Linear,
    Log10,
}

/// Which vertical axis a [`super::TraceLayer`] binds to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum YAxisSide {
    #[default]
    Left,
    Right,
}

const LOG_EPS: f64 = 1e-12;

/// Closed numeric interval `[min, max]` along a single plot axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AxisRange {
    pub min: f64,
    pub max: f64,
}

impl Default for AxisRange {
    fn default() -> Self {
        Self { min: 0.0, max: 1.0 }
    }
}

impl AxisRange {
    /// Creates a normalized axis range (`min <= max`). Non-finite bounds fall back to `[0.0, 1.0]`.
    pub fn new(min: f64, max: f64) -> Self {
        if !min.is_finite() || !max.is_finite() {
            return Self::default();
        }
        let (lo, hi) = if min <= max { (min, max) } else { (max, min) };
        if (hi - lo).abs() < 1e-15 {
            Self { min: lo, max: lo + 1e-15 }
        } else {
            Self { min: lo, max: hi }
        }
    }

    /// Distance `max - min` (always strictly positive and finite).
    #[inline]
    pub fn span(self) -> f64 {
        (self.max - self.min).max(1e-15)
    }

    /// Midpoint `(min + max) * 0.5`.
    #[inline]
    pub fn center(self) -> f64 {
        0.5 * (self.min + self.max)
    }

    /// Whether `value` lies within `[min, max]`.
    #[inline]
    pub fn contains(self, value: f64) -> bool {
        value.is_finite() && value >= self.min && value <= self.max
    }

    /// Clamps this range inside `bounds`, preserving span where possible.
    pub fn clamp_within(self, bounds: AxisRange) -> Self {
        let b_span = bounds.span();
        let span = self.span().min(b_span);
        let mut min = self.min.max(bounds.min);
        let max = (min + span).min(bounds.max);
        min = (max - span).max(bounds.min);
        Self::new(min, max)
    }

    /// Maps data coordinate `value` into normalized `[0.0, 1.0]` space under `scale`.
    #[inline]
    pub fn normalize(self, value: f64, scale: AxisScale) -> f64 {
        match scale {
            AxisScale::Linear => (value - self.min) / self.span(),
            AxisScale::Log10 => {
                let lo = self.min.max(LOG_EPS).log10();
                let hi = self.max.max(LOG_EPS * 10.0).log10();
                let v = value.max(LOG_EPS).log10();
                let s = (hi - lo).max(1e-12);
                (v - lo) / s
            }
        }
    }

    /// Maps normalized coordinate `u` back into data space under `scale`.
    #[inline]
    pub fn denormalize(self, u: f64, scale: AxisScale) -> f64 {
        match scale {
            AxisScale::Linear => self.min + u * self.span(),
            AxisScale::Log10 => {
                let lo = self.min.max(LOG_EPS).log10();
                let hi = self.max.max(LOG_EPS * 10.0).log10();
                10.0_f64.powf(lo + u * (hi - lo))
            }
        }
    }

    /// Zooms around data-space `anchor` using linear scale.
    /// `factor > 1.0` zooms in (narrows span); `factor < 1.0` zooms out (widens span).
    pub fn zoom_around(
        self,
        anchor: f64,
        factor: f64,
        min_span: f64,
        max_span: f64,
        bounds: Option<AxisRange>,
    ) -> Self {
        self.zoom_around_scaled(anchor, factor, min_span, max_span, bounds, AxisScale::Linear)
    }

    /// Zooms around data-space `anchor` respecting `scale`.
    /// `factor > 1.0` zooms in (narrows span); `factor < 1.0` zooms out (widens span).
    pub fn zoom_around_scaled(
        self,
        anchor: f64,
        factor: f64,
        min_span: f64,
        max_span: f64,
        bounds: Option<AxisRange>,
        scale: AxisScale,
    ) -> Self {
        if !factor.is_finite() || factor <= 1e-6 {
            return self;
        }
        let eff_max = bounds
            .map_or(max_span, |b| max_span.min(b.span()))
            .max(min_span.max(1e-12));
        let eff_min = min_span.max(1e-12).min(eff_max);

        let next = match scale {
            AxisScale::Linear => {
                let cur_span = self.span();
                let u = ((anchor - self.min) / cur_span).clamp(0.0, 1.0);
                let new_span = (cur_span / factor).clamp(eff_min, eff_max);
                let new_min = anchor - u * new_span;
                Self::new(new_min, new_min + new_span)
            }
            AxisScale::Log10 => {
                let lo = self.min.max(LOG_EPS).log10();
                let hi = self.max.max(LOG_EPS * 10.0).log10();
                let log_span = (hi - lo).max(1e-9);
                let u = ((anchor.max(LOG_EPS).log10() - lo) / log_span).clamp(0.0, 1.0);
                let new_log_span = (log_span / factor).clamp(0.05, 12.0);
                let a_log = anchor.max(LOG_EPS).log10();
                let n_lo = a_log - u * new_log_span;
                let candidate = Self::new(10.0_f64.powf(n_lo), 10.0_f64.powf(n_lo + new_log_span));
                if candidate.span() < eff_min || candidate.span() > eff_max {
                    return self;
                }
                candidate
            }
        };

        if let Some(b) = bounds {
            next.clamp_within(b)
        } else {
            next
        }
    }

    /// Shifts this range by `delta` in data units, clamping within `bounds` when provided.
    pub fn pan_by(self, delta: f64, bounds: Option<AxisRange>) -> Self {
        if !delta.is_finite() {
            return self;
        }
        let shifted = Self::new(self.min + delta, self.max + delta);
        if let Some(b) = bounds {
            shifted.clamp_within(b)
        } else {
            shifted
        }
    }

    /// Shifts this range by normalized fraction `delta_norm` in screen space under `scale`,
    /// preserving logarithmic decade span when `scale == AxisScale::Log10`.
    pub fn pan_by_scaled(self, delta_norm: f64, bounds: Option<AxisRange>, scale: AxisScale) -> Self {
        if !delta_norm.is_finite() {
            return self;
        }
        match scale {
            AxisScale::Linear => self.pan_by(delta_norm * self.span(), bounds),
            AxisScale::Log10 => {
                let lo = self.min.max(LOG_EPS).log10();
                let hi = self.max.max(LOG_EPS * 10.0).log10();
                let shift = delta_norm * (hi - lo);
                let mut n_lo = lo + shift;
                let mut n_hi = hi + shift;
                if let Some(b) = bounds {
                    let b_lo = b.min.max(LOG_EPS).log10();
                    let b_hi = b.max.max(LOG_EPS * 10.0).log10();
                    let span = (n_hi - n_lo).min((b_hi - b_lo).max(1e-9));
                    if n_lo < b_lo {
                        n_lo = b_lo;
                        n_hi = n_lo + span;
                    }
                    if n_hi > b_hi {
                        n_hi = b_hi;
                        n_lo = (n_hi - span).max(b_lo);
                    }
                }
                Self::new(10.0_f64.powf(n_lo), 10.0_f64.powf(n_hi))
            }
        }
    }
}

/// Optional pan/zoom limits for a [`PlotViewport`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlotBounds {
    pub x: Option<AxisRange>,
    pub y: Option<AxisRange>,
    pub min_x_span: f64,
    pub max_x_span: f64,
    pub min_y_span: f64,
    pub max_y_span: f64,
}

impl Default for PlotBounds {
    fn default() -> Self {
        Self {
            x: None,
            y: None,
            min_x_span: 1e-6,
            max_x_span: 1e9,
            min_y_span: 1e-6,
            max_y_span: 1e9,
        }
    }
}

impl PlotBounds {
    pub fn x_bounds(mut self, range: AxisRange) -> Self {
        self.x = Some(range);
        self
    }

    pub fn y_bounds(mut self, range: AxisRange) -> Self {
        self.y = Some(range);
        self
    }

    pub fn x_span_limits(mut self, min_span: f64, max_span: f64) -> Self {
        self.min_x_span = min_span.max(1e-12);
        self.max_x_span = max_span.max(self.min_x_span);
        self
    }

    pub fn y_span_limits(mut self, min_span: f64, max_span: f64) -> Self {
        self.min_y_span = min_span.max(1e-12);
        self.max_y_span = max_span.max(self.min_y_span);
        self
    }
}

/// Active 2D visible range and axis scales of a plot surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlotViewport {
    pub x: AxisRange,
    pub y: AxisRange,
    pub x_scale: AxisScale,
    pub y_scale: AxisScale,
}

impl Default for PlotViewport {
    fn default() -> Self {
        Self {
            x: AxisRange::new(0.0, 1.0),
            y: AxisRange::new(-1.0, 1.0),
            x_scale: AxisScale::Linear,
            y_scale: AxisScale::Linear,
        }
    }
}

impl PlotViewport {
    pub fn new(x: AxisRange, y: AxisRange) -> Self {
        Self {
            x,
            y,
            x_scale: AxisScale::Linear,
            y_scale: AxisScale::Linear,
        }
    }

    pub fn x_scale(mut self, scale: AxisScale) -> Self {
        self.x_scale = scale;
        self
    }

    pub fn y_scale(mut self, scale: AxisScale) -> Self {
        self.y_scale = scale;
        self
    }

    pub fn clamp_within(self, bounds: &PlotBounds) -> Self {
        Self {
            x: bounds.x.map_or(self.x, |b| self.x.clamp_within(b)),
            y: bounds.y.map_or(self.y, |b| self.y.clamp_within(b)),
            x_scale: self.x_scale,
            y_scale: self.y_scale,
        }
    }
}

/// Vertical sub-band fraction `[top_frac, bottom_frac]` inside `[0.0, 1.0]` for multi-channel
/// stacked waveforms or oscilloscope traces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChannelLane {
    pub top_frac: f32,
    pub bottom_frac: f32,
}

impl Default for ChannelLane {
    fn default() -> Self {
        Self::full()
    }
}

impl ChannelLane {
    /// Full plot height `[0.0, 1.0]`.
    pub const fn full() -> Self {
        Self {
            top_frac: 0.0,
            bottom_frac: 1.0,
        }
    }

    /// Splits plot height evenly into `total` vertical lanes with fractional `gap_frac` between them.
    pub fn split(index: usize, total: usize, gap_frac: f32) -> Self {
        let n = total.max(1);
        let idx = index.min(n - 1);
        let gap = if n > 1 {
            gap_frac.clamp(0.0, 0.25 / n as f32)
        } else {
            0.0
        };
        let total_gap = gap * (n - 1) as f32;
        let lane_h = ((1.0 - total_gap) / n as f32).max(0.01);
        let top = idx as f32 * (lane_h + gap);
        let bottom = (top + lane_h).min(1.0);
        Self {
            top_frac: top,
            bottom_frac: bottom,
        }
    }
}

/// Bidirectional coordinate transform between data space and element-local logical points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlotTransform {
    pub size: [f32; 2],
    pub viewport: PlotViewport,
}

impl PlotTransform {
    pub fn new(size: [f32; 2], viewport: PlotViewport) -> Self {
        Self {
            size: [size[0].max(1.0), size[1].max(1.0)],
            viewport,
        }
    }

    /// Maps X data value to local logical pixel coordinate `[0..=size[0]]`.
    #[inline]
    pub fn x_to_px(&self, x: f64) -> f32 {
        (self.viewport.x.normalize(x, self.viewport.x_scale) * f64::from(self.size[0])) as f32
    }

    /// Maps local logical pixel X coordinate back to data space.
    #[inline]
    pub fn px_to_x(&self, px: f32) -> f64 {
        let u = f64::from(px) / f64::from(self.size[0].max(1.0));
        self.viewport.x.denormalize(u, self.viewport.x_scale)
    }

    /// Maps Y data value to local logical pixel coordinate (`max` at top `0.0`, `min` at bottom `size[1]`).
    #[inline]
    pub fn y_to_px(&self, y: f64) -> f32 {
        let u = self.viewport.y.normalize(y, self.viewport.y_scale);
        ((1.0 - u) * f64::from(self.size[1])) as f32
    }

    /// Maps local logical pixel Y coordinate back to data space.
    #[inline]
    pub fn px_to_y(&self, py: f32) -> f64 {
        let u = 1.0 - (f64::from(py) / f64::from(self.size[1].max(1.0)));
        self.viewport.y.denormalize(u, self.viewport.y_scale)
    }

    /// Returns `[x, y, width, height]` in logical points for `lane`.
    #[inline]
    pub fn lane_rect(&self, lane: ChannelLane) -> [f32; 4] {
        let top = lane.top_frac.clamp(0.0, 1.0) * self.size[1];
        let bot = lane.bottom_frac.clamp(lane.top_frac, 1.0) * self.size[1];
        [0.0, top, self.size[0], (bot - top).max(1.0)]
    }

    /// Maps a Y data value in `y_range` under `scale` to local logical pixel space.
    #[inline]
    pub fn y_to_px_scaled(&self, y: f64, y_range: AxisRange, scale: AxisScale) -> f32 {
        let u = y_range.normalize(y, scale);
        ((1.0 - u) * f64::from(self.size[1])) as f32
    }

    /// Maps a channel-local Y value in `y_range` into vertical pixel space inside `lane`.
    #[inline]
    pub fn y_to_px_in_lane(&self, y: f64, y_range: AxisRange, lane: ChannelLane) -> f32 {
        self.y_to_px_in_lane_scaled(y, y_range, lane, self.viewport.y_scale)
    }

    /// Maps a channel-local Y value in `y_range` under `scale` into vertical pixel space inside `lane`.
    #[inline]
    pub fn y_to_px_in_lane_scaled(
        &self,
        y: f64,
        y_range: AxisRange,
        lane: ChannelLane,
        scale: AxisScale,
    ) -> f32 {
        let [_, top, _, h] = self.lane_rect(lane);
        let u = y_range.normalize(y, scale);
        top + ((1.0 - u) * f64::from(h)) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_around_keeps_anchor_invariant() {
        let r = AxisRange::new(0.0, 20.0);
        let anchor = 7.5;
        let u_before = (anchor - r.min) / r.span();
        let zoomed = r.zoom_around(anchor, 4.0, 0.01, 20.0, Some(AxisRange::new(0.0, 20.0)));
        assert!((zoomed.span() - 5.0).abs() < 1e-9);
        let u_after = (anchor - zoomed.min) / zoomed.span();
        assert!((u_before - u_after).abs() < 1e-9);
    }

    #[test]
    fn log10_transform_round_trips() {
        let vp = PlotViewport::new(AxisRange::new(20.0, 20_000.0), AxisRange::new(-60.0, 0.0))
            .x_scale(AxisScale::Log10);
        let tx = PlotTransform::new([600.0, 200.0], vp);
        let mid_px = tx.x_to_px(632.455532);
        assert!((mid_px - 300.0).abs() < 0.5);
        let recovered = tx.px_to_x(mid_px);
        assert!((recovered - 632.455532).abs() < 2.0);
    }

    #[test]
    fn lane_split_partitions_without_overlap() {
        let l0 = ChannelLane::split(0, 2, 0.06);
        let l1 = ChannelLane::split(1, 2, 0.06);
        assert_eq!(l0.top_frac, 0.0);
        assert!((l1.bottom_frac - 1.0).abs() < 1e-5);
        assert!(l1.top_frac - l0.bottom_frac >= 0.059);
    }
}
