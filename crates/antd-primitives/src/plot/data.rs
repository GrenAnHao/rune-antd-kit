//! High-frequency signal storage & decimation:
//! - [`MipmapSeries`]: immutable 8-ary min/max/RMS pyramid for `O(target_bins)` queries across
//!   millions of audio or telemetry samples.
//! - [`SignalRingBuffer`] & [`MultiChannelRing`]: thread-safe lock-released `LiveRev` circular
//!   buffers supporting real-time streaming and cross-channel sub-sample edge triggering.
//! - [`decimate_minmax_slice`] & [`decimate_lttb`]: standalone slice decimators.

use std::sync::{Arc, Mutex};

use rune::LiveRev;

use super::viewport::AxisRange;

const MIP_BRANCH: usize = 8;

/// Aggregated sample bucket emitted by mipmap and slice decimators.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SampleBin {
    pub x_center: f64,
    pub x_start: f64,
    pub x_end: f64,
    pub min: f32,
    pub min_x: f64,
    pub max: f32,
    pub max_x: f64,
    pub rms: f32,
    pub first: f32,
    pub last: f32,
    pub count: usize,
}

#[derive(Clone, Copy, Debug, Default)]
struct MipBucket {
    min: f32,
    min_idx: u32,
    max: f32,
    max_idx: u32,
    rms: f32,
}

#[inline]
fn sanitize_sample(v: f32) -> f32 {
    if v.is_finite() { v } else { 0.0 }
}

/// Immutable time-series buffer backed by an 8-ary min/max/RMS mipmap pyramid.
#[derive(Clone, Debug)]
pub struct MipmapSeries {
    samples: Arc<[f32]>,
    x_start: f64,
    x_step: f64,
    /// `levels[0]` groups `MIP_BRANCH` level-0 samples; `levels[k]` groups `MIP_BRANCH^(k+1)`.
    levels: Arc<[Vec<MipBucket>]>,
}

impl MipmapSeries {
    /// Builds a mipmap pyramid over uniformly spaced `samples` starting at `x_start` with `x_step`.
    pub fn from_samples(samples: impl Into<Arc<[f32]>>, x_start: f64, x_step: f64) -> Self {
        let raw: Arc<[f32]> = samples.into();
        let x0 = if x_start.is_finite() { x_start } else { 0.0 };
        let dx = if x_step.is_finite() && x_step > 0.0 {
            x_step
        } else {
            1.0
        };
        let mut levels: Vec<Vec<MipBucket>> = Vec::new();
        if raw.len() >= MIP_BRANCH {
            let l0_len = raw.len().div_ceil(MIP_BRANCH);
            let mut l0 = Vec::with_capacity(l0_len);
            for (ci, chunk) in raw.chunks(MIP_BRANCH).enumerate() {
                let base_idx = ci * MIP_BRANCH;
                let mut mn = f32::INFINITY;
                let mut min_idx = base_idx as u32;
                let mut mx = f32::NEG_INFINITY;
                let mut max_idx = base_idx as u32;
                let mut sq_sum = 0.0_f64;
                for (offset, &s) in chunk.iter().enumerate() {
                    let v = sanitize_sample(s);
                    let idx = (base_idx + offset) as u32;
                    if v < mn {
                        mn = v;
                        min_idx = idx;
                    }
                    if v > mx {
                        mx = v;
                        max_idx = idx;
                    }
                    sq_sum += f64::from(v) * f64::from(v);
                }
                let rms = (sq_sum / chunk.len() as f64).sqrt() as f32;
                l0.push(MipBucket {
                    min: mn,
                    min_idx,
                    max: mx,
                    max_idx,
                    rms,
                });
            }
            levels.push(l0);
            while let Some(prev) = levels.last() {
                if prev.len() < MIP_BRANCH {
                    break;
                }
                let mut next = Vec::with_capacity(prev.len().div_ceil(MIP_BRANCH));
                for chunk in prev.chunks(MIP_BRANCH) {
                    let mut mn = f32::INFINITY;
                    let mut min_idx = chunk[0].min_idx;
                    let mut mx = f32::NEG_INFINITY;
                    let mut max_idx = chunk[0].max_idx;
                    let mut sq_sum = 0.0_f64;
                    for b in chunk {
                        if b.min < mn {
                            mn = b.min;
                            min_idx = b.min_idx;
                        }
                        if b.max > mx {
                            mx = b.max;
                            max_idx = b.max_idx;
                        }
                        sq_sum += f64::from(b.rms) * f64::from(b.rms);
                    }
                    let rms = (sq_sum / chunk.len() as f64).sqrt() as f32;
                    next.push(MipBucket {
                        min: mn,
                        min_idx,
                        max: mx,
                        max_idx,
                        rms,
                    });
                }
                levels.push(next);
            }
        }
        Self {
            samples: raw,
            x_start: x0,
            x_step: dx,
            levels: levels.into(),
        }
    }

    /// Convenience constructor for uniformly sampled audio (`x_start = 0.0`, `x_step = 1.0 / sample_rate`).
    pub fn from_audio(samples: impl Into<Arc<[f32]>>, sample_rate: f64) -> Self {
        let sr = if sample_rate.is_finite() && sample_rate > 0.0 {
            sample_rate
        } else {
            48_000.0
        };
        Self::from_samples(samples, 0.0, 1.0 / sr)
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.samples.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    #[inline]
    pub fn sample_rate(&self) -> f64 {
        1.0 / self.x_step
    }

    #[inline]
    pub fn x_start(&self) -> f64 {
        self.x_start
    }

    #[inline]
    pub fn x_step(&self) -> f64 {
        self.x_step
    }

    /// Total spanned X interval `[x_start, x_start + len * x_step]`.
    #[inline]
    pub fn x_range(&self) -> AxisRange {
        AxisRange::new(self.x_start, self.x_start + self.samples.len() as f64 * self.x_step)
    }

    #[inline]
    pub fn samples(&self) -> &[f32] {
        &self.samples
    }

    /// Nearest-sample lookup at coordinate `x`.
    pub fn sample_at(&self, x: f64) -> Option<f32> {
        if self.samples.is_empty() || !x.is_finite() {
            return None;
        }
        let idx = ((x - self.x_start) / self.x_step).floor();
        if idx < 0.0 || idx >= self.samples.len() as f64 {
            return None;
        }
        Some(sanitize_sample(self.samples[idx as usize]))
    }

    /// Reduces `[lo, hi)` (sample indices) into `(min, min_idx, max, max_idx, rms)` using the
    /// coarsest aligned pyramid blocks so every pixel bin executes in `O(log N)` worst case and
    /// `O(1)` amortized.
    fn reduce_range(&self, lo: usize, hi: usize) -> (f32, usize, f32, usize, f32) {
        let count = hi - lo;
        if count == 0 {
            return (0.0, lo, 0.0, lo, 0.0);
        }
        if count == 1 {
            let v = sanitize_sample(self.samples[lo]);
            return (v, lo, v, lo, v.abs());
        }
        let mut mn = f32::INFINITY;
        let mut min_idx = lo;
        let mut mx = f32::NEG_INFINITY;
        let mut max_idx = lo;
        let mut weighted_sq = 0.0_f64;
        let mut covered = 0_usize;
        let mut pos = lo;
        let mut stack_lvl = self.levels.len();

        while pos < hi {
            let mut used = false;
            let rem = hi - pos;
            while stack_lvl > 0 {
                let stride = MIP_BRANCH.pow(stack_lvl as u32);
                if rem >= stride && pos.is_multiple_of(stride) {
                    let b = self.levels[stack_lvl - 1][pos / stride];
                    if b.min < mn {
                        mn = b.min;
                        min_idx = b.min_idx as usize;
                    }
                    if b.max > mx {
                        mx = b.max;
                        max_idx = b.max_idx as usize;
                    }
                    weighted_sq += f64::from(b.rms) * f64::from(b.rms) * (stride as f64);
                    covered += stride;
                    pos += stride;
                    used = true;
                    break;
                }
                stack_lvl -= 1;
            }
            if !used {
                // Consume individual samples up to the next level-0 boundary or `hi`.
                let next_align = if !self.levels.is_empty() {
                    ((pos / MIP_BRANCH) + 1) * MIP_BRANCH
                } else {
                    hi
                };
                let end = hi.min(next_align);
                for (offset, &s) in self.samples[pos..end].iter().enumerate() {
                    let v = sanitize_sample(s);
                    let idx = pos + offset;
                    if v < mn {
                        mn = v;
                        min_idx = idx;
                    }
                    if v > mx {
                        mx = v;
                        max_idx = idx;
                    }
                    weighted_sq += f64::from(v) * f64::from(v);
                }
                covered += end - pos;
                pos = end;
                // Re-enable coarser levels once aligned again.
                stack_lvl = self.levels.len();
            }
        }
        let rms = if covered > 0 {
            (weighted_sq / covered as f64).sqrt() as f32
        } else {
            0.0
        };
        (mn, min_idx, mx, max_idx, rms)
    }

    /// Queries up to `target_bins` min/max/RMS buckets covering `[x_min, x_max]` into `out`.
    pub fn query_buckets(
        &self,
        x_min: f64,
        x_max: f64,
        target_bins: usize,
        out: &mut Vec<SampleBin>,
    ) {
        out.clear();
        if self.samples.is_empty() || target_bins == 0 || !x_min.is_finite() || !x_max.is_finite() {
            return;
        }
        let (lo_x, hi_x) = if x_min <= x_max {
            (x_min, x_max)
        } else {
            (x_max, x_min)
        };
        if hi_x <= lo_x {
            return;
        }
        let n = self.samples.len();
        let raw_i0 = ((lo_x - self.x_start) / self.x_step).floor();
        let raw_i1 = ((hi_x - self.x_start) / self.x_step).ceil();
        if raw_i1 <= 0.0 || raw_i0 >= n as f64 {
            return;
        }
        let i_start = raw_i0.max(0.0) as usize;
        let i_end = (raw_i1 as usize).min(n);
        if i_end <= i_start {
            return;
        }
        let vis_count = i_end - i_start;
        let bins = target_bins.min(vis_count);
        out.reserve(bins);
        for b in 0..bins {
            let b_lo = i_start + ((b as u128 * vis_count as u128) / bins as u128) as usize;
            let b_hi = (i_start + (((b + 1) as u128 * vis_count as u128) / bins as u128) as usize)
                .max(b_lo + 1)
                .min(i_end);
            let (min, min_idx, max, max_idx, rms) = self.reduce_range(b_lo, b_hi);
            let x_start = self.x_start + b_lo as f64 * self.x_step;
            let x_end = self.x_start + b_hi as f64 * self.x_step;
            out.push(SampleBin {
                x_center: 0.5 * (x_start + x_end),
                x_start,
                x_end,
                min,
                min_x: self.x_start + min_idx as f64 * self.x_step,
                max,
                max_x: self.x_start + max_idx as f64 * self.x_step,
                rms,
                first: sanitize_sample(self.samples[b_lo]),
                last: sanitize_sample(self.samples[b_hi - 1]),
                count: b_hi - b_lo,
            });
        }
    }

    /// Extracts exact raw `[x, y]` samples spanning `[x_min, x_max]` (including 1-sample neighbors
    /// on either side so lines clip seamlessly across the plot viewport edge).
    pub fn query_raw_points(&self, x_min: f64, x_max: f64, out: &mut Vec<[f64; 2]>) {
        out.clear();
        if self.samples.is_empty() || !x_min.is_finite() || !x_max.is_finite() {
            return;
        }
        let (lo_x, hi_x) = if x_min <= x_max {
            (x_min, x_max)
        } else {
            (x_max, x_min)
        };
        let n = self.samples.len();
        let raw_i0 = ((lo_x - self.x_start) / self.x_step).floor() - 1.0;
        let raw_i1 = ((hi_x - self.x_start) / self.x_step).ceil() + 1.0;
        if raw_i1 <= 0.0 || raw_i0 >= n as f64 {
            return;
        }
        let i0 = raw_i0.max(0.0) as usize;
        let i1 = (raw_i1 as usize).min(n);
        out.reserve(i1.saturating_sub(i0));
        for i in i0..i1 {
            let x = self.x_start + i as f64 * self.x_step;
            out.push([x, f64::from(sanitize_sample(self.samples[i]))]);
        }
    }
}

/// Edge condition for oscilloscope-style signal triggering.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TriggerEdge {
    #[default]
    Rising,
    Falling,
    Either,
}

/// Oscilloscope trigger acquisition mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TriggerMode {
    /// Triggers on crossing; falls back to newest free-running window if no crossing exists.
    #[default]
    Auto,
    /// Updates only when a crossing is found; otherwise callers hold the previous trace.
    Normal,
    /// One-shot trigger capture controlled by the caller.
    Single,
}

/// Trigger configuration for [`SignalRingBuffer`] and [`MultiChannelRing`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TriggerConfig {
    pub channel: usize,
    pub edge: TriggerEdge,
    pub mode: TriggerMode,
    pub level: f32,
    pub hysteresis: f32,
    pub pre_trigger_ratio: f32,
    pub holdoff_samples: usize,
}

impl Default for TriggerConfig {
    fn default() -> Self {
        Self {
            channel: 0,
            edge: TriggerEdge::Rising,
            mode: TriggerMode::Auto,
            level: 0.0,
            hysteresis: 0.05,
            pre_trigger_ratio: 0.25,
            holdoff_samples: 0,
        }
    }
}

/// Metadata describing the trigger match returned by triggered ring reads.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TriggerResult {
    pub triggered: bool,
    pub fractional_offset: f64,
    pub trigger_level: f32,
}

struct RingCore {
    buf: Vec<f32>,
    cap: usize,
    write_pos: usize,
    len: usize,
    total_written: u64,
}

impl RingCore {
    fn new(capacity: usize) -> Self {
        let cap = capacity.max(16);
        Self {
            buf: vec![0.0; cap],
            cap,
            write_pos: 0,
            len: 0,
            total_written: 0,
        }
    }

    fn clear(&mut self) {
        self.buf.fill(0.0);
        self.write_pos = 0;
        self.len = 0;
        self.total_written = 0;
    }

    #[inline]
    fn push(&mut self, sample: f32) {
        self.buf[self.write_pos] = sanitize_sample(sample);
        self.write_pos = (self.write_pos + 1) % self.cap;
        if self.len < self.cap {
            self.len += 1;
        }
        self.total_written = self.total_written.wrapping_add(1);
    }

    fn push_slice(&mut self, samples: &[f32]) {
        for &s in samples {
            self.push(s);
        }
    }

    /// Reads sample `idx` in `[0, self.len)` ordered oldest -> newest.
    #[inline]
    fn get_logical(&self, idx: usize) -> f32 {
        let start = if self.len == self.cap {
            self.write_pos
        } else {
            0
        };
        self.buf[(start + idx) % self.cap]
    }

    fn copy_window(&self, start_logical: usize, count: usize, out: &mut Vec<f32>) {
        out.clear();
        if count == 0 || self.len == 0 || start_logical >= self.len {
            return;
        }
        let n = count.min(self.len - start_logical);
        out.reserve(n);
        let ring_origin = if self.len == self.cap {
            self.write_pos
        } else {
            0
        };
        let mut p = (ring_origin + start_logical) % self.cap;
        for _ in 0..n {
            out.push(self.buf[p]);
            p += 1;
            if p == self.cap {
                p = 0;
            }
        }
    }
}

fn find_trigger_crossing(ring: &RingCore, trigger: &TriggerConfig, window_samples: usize) -> Option<(usize, f64)> {
    let win = window_samples.max(2);
    if ring.len < win {
        return None;
    }
    let pre = ((win as f64) * f64::from(trigger.pre_trigger_ratio.clamp(0.0, 0.95))).round() as usize;
    let post = win.saturating_sub(pre);
    let max_idx = ring.len.saturating_sub(post + 1);
    let min_idx = pre.max(1);
    if max_idx < min_idx {
        return None;
    }
    let level = trigger.level;
    let hyst = trigger.hysteresis.abs();
    let arm_lookback = 64usize;

    let mut idx = max_idx;
    loop {
        let prev = ring.get_logical(idx - 1);
        let cur = ring.get_logical(idx);
        let rising = prev < level && cur >= level;
        let falling = prev > level && cur <= level;
        let edge_hit = match trigger.edge {
            TriggerEdge::Rising => rising,
            TriggerEdge::Falling => falling,
            TriggerEdge::Either => rising || falling,
        };
        if edge_hit {
            let armed = if hyst <= 1e-6 {
                true
            } else {
                let lb_start = idx.saturating_sub(arm_lookback);
                let mut ok = false;
                for j in (lb_start..idx).rev() {
                    let s = ring.get_logical(j);
                    if (rising && s <= level - hyst) || (falling && s >= level + hyst) {
                        ok = true;
                        break;
                    }
                }
                ok
            };
            if armed {
                let denom = cur - prev;
                let frac = if denom.abs() > 1e-9 {
                    f64::from((level - prev) / denom).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                return Some((idx - pre, frac));
            }
        }
        if idx == min_idx {
            break;
        }
        let step = 1usize;
        if idx - step < min_idx {
            break;
        }
        idx -= step;
    }
    None
}

fn fill_buckets_from_ring(
    ring: &RingCore,
    window_samples: usize,
    sample_rate: f64,
    target_bins: usize,
    out: &mut Vec<SampleBin>,
) {
    out.clear();
    if ring.len == 0 || target_bins == 0 {
        return;
    }
    let sr = sample_rate.max(1e-6);
    let dx = 1.0 / sr;
    let take = window_samples.min(ring.len).max(1);
    let start_logical = ring.len - take;
    let total = ring.total_written as f64;
    let x_origin = ((total - take as f64).max(0.0)) * dx;
    let bins = target_bins.min(take);
    out.reserve(bins);
    for b in 0..bins {
        let b_lo = ((b as u128 * take as u128) / bins as u128) as usize;
        let b_hi = (((b + 1) as u128 * take as u128) / bins as u128) as usize;
        let b_hi = b_hi.max(b_lo + 1).min(take);
        let mut mn = f32::INFINITY;
        let mut min_i = b_lo;
        let mut mx = f32::NEG_INFINITY;
        let mut max_i = b_lo;
        let mut sq = 0.0_f64;
        for i in b_lo..b_hi {
            let v = ring.get_logical(start_logical + i);
            if v < mn {
                mn = v;
                min_i = i;
            }
            if v > mx {
                mx = v;
                max_i = i;
            }
            sq += f64::from(v) * f64::from(v);
        }
        let cnt = b_hi - b_lo;
        let xs = x_origin + b_lo as f64 * dx;
        let xe = x_origin + b_hi as f64 * dx;
        out.push(SampleBin {
            x_center: 0.5 * (xs + xe),
            x_start: xs,
            x_end: xe,
            min: mn,
            min_x: x_origin + min_i as f64 * dx,
            max: mx,
            max_x: x_origin + max_i as f64 * dx,
            rms: (sq / cnt as f64).sqrt() as f32,
            first: ring.get_logical(start_logical + b_lo),
            last: ring.get_logical(start_logical + b_hi - 1),
            count: cnt,
        });
    }
}

struct SingleRingState {
    core: RingCore,
    sample_rate: f64,
}

struct SingleRingInner {
    state: Mutex<SingleRingState>,
    rev: LiveRev,
}

/// Thread-safe single-channel streaming ring buffer coupled with a Rune [`LiveRev`].
#[derive(Clone)]
pub struct SignalRingBuffer {
    inner: Arc<SingleRingInner>,
}

impl std::fmt::Debug for SignalRingBuffer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SignalRingBuffer")
            .field("capacity", &self.capacity())
            .field("len", &self.len())
            .finish()
    }
}

impl SignalRingBuffer {
    pub fn new(capacity: usize, sample_rate: f64) -> Self {
        let sr = if sample_rate.is_finite() && sample_rate > 0.0 {
            sample_rate
        } else {
            48_000.0
        };
        Self {
            inner: Arc::new(SingleRingInner {
                state: Mutex::new(SingleRingState {
                    core: RingCore::new(capacity),
                    sample_rate: sr,
                }),
                rev: LiveRev::new(),
            }),
        }
    }

    pub fn push(&self, sample: f32) {
        {
            let mut st = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
            st.core.push(sample);
        }
        self.inner.rev.bump();
    }

    pub fn push_slice(&self, samples: &[f32]) {
        if samples.is_empty() {
            return;
        }
        {
            let mut st = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
            st.core.push_slice(samples);
        }
        self.inner.rev.bump();
    }

    pub fn clear(&self) {
        {
            let mut st = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
            st.core.clear();
        }
        self.inner.rev.bump();
    }

    pub fn capacity(&self) -> usize {
        self.inner.state.lock().unwrap_or_else(|e| e.into_inner()).core.cap
    }

    pub fn len(&self) -> usize {
        self.inner.state.lock().unwrap_or_else(|e| e.into_inner()).core.len
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn total_written(&self) -> u64 {
        self.inner.state.lock().unwrap_or_else(|e| e.into_inner()).core.total_written
    }

    pub fn sample_rate(&self) -> f64 {
        self.inner.state.lock().unwrap_or_else(|e| e.into_inner()).sample_rate
    }

    pub fn set_sample_rate(&self, hz: f64) {
        if hz.is_finite() && hz > 0.0 {
            self.inner.state.lock().unwrap_or_else(|e| e.into_inner()).sample_rate = hz;
            self.inner.rev.bump();
        }
    }

    pub fn live_rev(&self) -> &LiveRev {
        &self.inner.rev
    }

    pub fn latest_x_range(&self, window_samples: usize) -> AxisRange {
        let st = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
        let sr = st.sample_rate.max(1e-6);
        let win = window_samples.max(1) as f64;
        let end = (st.core.total_written as f64) / sr;
        AxisRange::new((end - win / sr).max(0.0), end.max(win / sr))
    }

    pub fn copy_latest_into(&self, count: usize, out: &mut Vec<f32>) -> u64 {
        let st = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
        let take = count.min(st.core.len);
        st.core.copy_window(st.core.len - take, take, out);
        st.core.total_written
    }

    pub fn query_latest_buckets(&self, window_samples: usize, target_bins: usize, out: &mut Vec<SampleBin>) {
        let st = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
        fill_buckets_from_ring(&st.core, window_samples, st.sample_rate, target_bins, out);
    }

    pub fn query_triggered_into(
        &self,
        trigger: &TriggerConfig,
        window_samples: usize,
        out: &mut Vec<f32>,
    ) -> TriggerResult {
        let st = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
        let win = window_samples.max(2);
        if let Some((start, frac)) = find_trigger_crossing(&st.core, trigger, win) {
            st.core.copy_window(start, win, out);
            TriggerResult {
                triggered: true,
                fractional_offset: frac,
                trigger_level: trigger.level,
            }
        } else {
            if trigger.mode == TriggerMode::Auto || out.is_empty() {
                let take = win.min(st.core.len);
                st.core.copy_window(st.core.len - take, take, out);
            }
            TriggerResult {
                triggered: false,
                fractional_offset: 0.0,
                trigger_level: trigger.level,
            }
        }
    }
}

struct MultiRingState {
    channels: Vec<RingCore>,
    sample_rate: f64,
}

struct MultiRingInner {
    state: Mutex<MultiRingState>,
    rev: LiveRev,
}

/// Synchronized N-channel ring buffer sharing a single [`LiveRev`] so multi-channel audio
/// waveforms and phase-locked oscilloscope traces update atomically in one frame wake.
#[derive(Clone)]
pub struct MultiChannelRing {
    inner: Arc<MultiRingInner>,
}

impl std::fmt::Debug for MultiChannelRing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MultiChannelRing")
            .field("channels", &self.channel_count())
            .field("capacity", &self.capacity())
            .finish()
    }
}

impl MultiChannelRing {
    pub fn new(channel_count: usize, capacity: usize, sample_rate: f64) -> Self {
        let ch = channel_count.max(1);
        let sr = if sample_rate.is_finite() && sample_rate > 0.0 {
            sample_rate
        } else {
            48_000.0
        };
        let channels = (0..ch).map(|_| RingCore::new(capacity)).collect();
        Self {
            inner: Arc::new(MultiRingInner {
                state: Mutex::new(MultiRingState {
                    channels,
                    sample_rate: sr,
                }),
                rev: LiveRev::new(),
            }),
        }
    }

    pub fn channel_count(&self) -> usize {
        self.inner.state.lock().unwrap_or_else(|e| e.into_inner()).channels.len()
    }

    pub fn capacity(&self) -> usize {
        self.inner.state.lock().unwrap_or_else(|e| e.into_inner()).channels[0].cap
    }

    pub fn len(&self) -> usize {
        self.inner.state.lock().unwrap_or_else(|e| e.into_inner()).channels[0].len
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn total_written(&self) -> u64 {
        self.inner.state.lock().unwrap_or_else(|e| e.into_inner()).channels[0].total_written
    }

    pub fn sample_rate(&self) -> f64 {
        self.inner.state.lock().unwrap_or_else(|e| e.into_inner()).sample_rate
    }

    pub fn live_rev(&self) -> &LiveRev {
        &self.inner.rev
    }

    pub fn clear(&self) {
        {
            let mut st = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
            for ch in &mut st.channels {
                ch.clear();
            }
        }
        self.inner.rev.bump();
    }

    /// Atomically pushes planar slices (pads shorter slices with `0.0` to keep channels aligned).
    pub fn push_planar(&self, planar: &[&[f32]]) {
        let frames = planar.iter().map(|s| s.len()).max().unwrap_or(0);
        if frames == 0 {
            return;
        }
        {
            let mut st = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
            for (ch_idx, ring) in st.channels.iter_mut().enumerate() {
                if let Some(src) = planar.get(ch_idx) {
                    ring.push_slice(src);
                    for _ in src.len()..frames {
                        ring.push(0.0);
                    }
                } else {
                    for _ in 0..frames {
                        ring.push(0.0);
                    }
                }
            }
        }
        self.inner.rev.bump();
    }

    /// Atomically pushes interleaved samples `[ch0_0, ch1_0, ..., ch0_1, ch1_1, ...]`.
    pub fn push_interleaved(&self, interleaved: &[f32]) {
        if interleaved.is_empty() {
            return;
        }
        {
            let mut st = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
            let ch_n = st.channels.len();
            let frames = interleaved.len() / ch_n;
            if frames == 0 {
                return;
            }
            for f in 0..frames {
                let base = f * ch_n;
                for c in 0..ch_n {
                    st.channels[c].push(interleaved[base + c]);
                }
            }
        }
        self.inner.rev.bump();
    }

    pub fn query_channel_latest_buckets(
        &self,
        channel: usize,
        window_samples: usize,
        target_bins: usize,
        out: &mut Vec<SampleBin>,
    ) {
        let st = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
        let Some(ring) = st.channels.get(channel) else {
            out.clear();
            return;
        };
        fill_buckets_from_ring(ring, window_samples, st.sample_rate, target_bins, out);
    }

    pub fn copy_channel_latest_into(&self, channel: usize, count: usize, out: &mut Vec<f32>) -> u64 {
        let st = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
        let Some(ring) = st.channels.get(channel) else {
            out.clear();
            return 0;
        };
        let take = count.min(ring.len);
        ring.copy_window(ring.len - take, take, out);
        ring.total_written
    }

    /// Triggers on `trigger.channel` and extracts `target_channel` at the exact same sample window
    /// and sub-sample fractional offset so multi-channel oscilloscope traces remain phase-locked.
    pub fn query_channel_triggered_into(
        &self,
        trigger: &TriggerConfig,
        target_channel: usize,
        window_samples: usize,
        out: &mut Vec<f32>,
    ) -> TriggerResult {
        let st = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
        let Some(target) = st.channels.get(target_channel) else {
            out.clear();
            return TriggerResult::default();
        };
        let trig_ring = st.channels.get(trigger.channel).unwrap_or(target);
        let win = window_samples.max(2);
        if let Some((start, frac)) = find_trigger_crossing(trig_ring, trigger, win) {
            target.copy_window(start, win, out);
            TriggerResult {
                triggered: true,
                fractional_offset: frac,
                trigger_level: trigger.level,
            }
        } else {
            if trigger.mode == TriggerMode::Auto || out.is_empty() {
                let take = win.min(target.len);
                target.copy_window(target.len - take, take, out);
            }
            TriggerResult {
                triggered: false,
                fractional_offset: 0.0,
                trigger_level: trigger.level,
            }
        }
    }
}

/// Standalone min/max/RMS bucket decimator for arbitrary contiguous slices.
pub fn decimate_minmax_slice(
    samples: &[f32],
    x0: f64,
    dx: f64,
    bins: usize,
    out: &mut Vec<SampleBin>,
) {
    out.clear();
    if samples.is_empty() || bins == 0 {
        return;
    }
    let step_x = if dx.is_finite() && dx > 0.0 { dx } else { 1.0 };
    let n = samples.len();
    let count = bins.min(n);
    out.reserve(count);
    for b in 0..count {
        let lo = ((b as u128 * n as u128) / count as u128) as usize;
        let hi = (((b + 1) as u128 * n as u128) / count as u128) as usize;
        let hi = hi.max(lo + 1).min(n);
        let mut mn = f32::INFINITY;
        let mut min_i = lo;
        let mut mx = f32::NEG_INFINITY;
        let mut max_i = lo;
        let mut sq = 0.0_f64;
        for (offset, &s) in samples[lo..hi].iter().enumerate() {
            let v = sanitize_sample(s);
            let idx = lo + offset;
            if v < mn {
                mn = v;
                min_i = idx;
            }
            if v > mx {
                mx = v;
                max_i = idx;
            }
            sq += f64::from(v) * f64::from(v);
        }
        let c = hi - lo;
        let xs = x0 + lo as f64 * step_x;
        let xe = x0 + hi as f64 * step_x;
        out.push(SampleBin {
            x_center: 0.5 * (xs + xe),
            x_start: xs,
            x_end: xe,
            min: mn,
            min_x: x0 + min_i as f64 * step_x,
            max: mx,
            max_x: x0 + max_i as f64 * step_x,
            rms: (sq / c as f64).sqrt() as f32,
            first: sanitize_sample(samples[lo]),
            last: sanitize_sample(samples[hi - 1]),
            count: c,
        });
    }
}

/// Largest-Triangle-Three-Buckets (LTTB) downsampler preserving visual peaks and inflection points.
pub fn decimate_lttb(points: &[[f64; 2]], threshold: usize, out: &mut Vec<[f64; 2]>) {
    out.clear();
    if points.is_empty() || threshold == 0 {
        return;
    }
    if threshold >= points.len() || threshold < 3 {
        out.extend_from_slice(points);
        return;
    }
    out.reserve(threshold);
    out.push(points[0]);
    let every = (points.len() - 2) as f64 / (threshold - 2) as f64;
    let mut a = 0usize;
    for i in 0..(threshold - 2) {
        let avg_start = ((i + 1) as f64 * every).floor() as usize + 1;
        let avg_end = (((i + 2) as f64 * every).floor() as usize + 1).min(points.len());
        let mut avg_x = 0.0;
        let mut avg_y = 0.0;
        let avg_len = (avg_end - avg_start).max(1) as f64;
        for p in &points[avg_start..avg_end] {
            avg_x += p[0];
            avg_y += p[1];
        }
        avg_x /= avg_len;
        avg_y /= avg_len;

        let range_offs = (i as f64 * every).floor() as usize + 1;
        let range_to = (((i + 1) as f64 * every).floor() as usize + 1).min(points.len() - 1);
        let [ax, ay] = points[a];
        let mut max_area = -1.0_f64;
        let mut next_a = range_offs;
        for (j, &[px, py]) in points.iter().enumerate().take(range_to).skip(range_offs) {
            let area = ((ax - avg_x) * (py - ay) - (ax - px) * (avg_y - ay)).abs();
            if area > max_area {
                max_area = area;
                next_a = j;
            }
        }
        out.push(points[next_a]);
        a = next_a;
    }
    out.push(points[points.len() - 1]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mipmap_one_million_samples_matches_exact_extrema() {
        let n = 1_000_000usize;
        let mut data = vec![0.1_f32; n];
        data[123_456] = 0.97;
        data[789_012] = -0.89;
        let series = MipmapSeries::from_audio(data, 48_000.0);
        let mut bins = Vec::new();
        series.query_buckets(0.0, series.x_range().max, 500, &mut bins);
        assert_eq!(bins.len(), 500);
        let g_max = bins.iter().map(|b| b.max).fold(f32::NEG_INFINITY, f32::max);
        let g_min = bins.iter().map(|b| b.min).fold(f32::INFINITY, f32::min);
        assert!((g_max - 0.97).abs() < 1e-5);
        assert!((g_min - -0.89).abs() < 1e-5);
        let max_bin = bins.iter().find(|b| (b.max - 0.97).abs() < 1e-5).unwrap();
        let min_bin = bins.iter().find(|b| (b.min - -0.89).abs() < 1e-5).unwrap();
        assert!((max_bin.max_x - 123_456.0 / 48_000.0).abs() < 1e-9);
        assert!((min_bin.min_x - 789_012.0 / 48_000.0).abs() < 1e-9);
    }

    #[test]
    fn ring_and_slice_decimators_report_exact_extremum_x() {
        let mut samples = vec![0.0_f32; 256];
        samples[73] = 2.5;
        samples[199] = -3.25;

        let mut slice_bins = Vec::new();
        decimate_minmax_slice(&samples, 1.0, 0.01, 4, &mut slice_bins);
        let s_max = slice_bins.iter().max_by(|a, b| a.max.total_cmp(&b.max)).unwrap();
        let s_min = slice_bins.iter().min_by(|a, b| a.min.total_cmp(&b.min)).unwrap();
        assert!((s_max.max_x - 1.73).abs() < 1e-9);
        assert!((s_min.min_x - 2.99).abs() < 1e-9);

        let ring = SignalRingBuffer::new(256, 100.0);
        ring.push_slice(&samples);
        let mut ring_bins = Vec::new();
        ring.query_latest_buckets(256, 4, &mut ring_bins);
        let r_max = ring_bins.iter().max_by(|a, b| a.max.total_cmp(&b.max)).unwrap();
        let r_min = ring_bins.iter().min_by(|a, b| a.min.total_cmp(&b.min)).unwrap();
        assert!((r_max.max_x - 0.73).abs() < 1e-9);
        assert!((r_min.min_x - 1.99).abs() < 1e-9);
    }

    #[test]
    fn multi_channel_ring_triggers_phase_locked() {
        let ring = MultiChannelRing::new(2, 1024, 10_000.0);
        let n = 512usize;
        let ch0: Vec<f32> = (0..n).map(|i| (i as f32 * 0.2).sin()).collect();
        let ch1: Vec<f32> = (0..n).map(|i| (i as f32 * 0.2).cos()).collect();
        let rev_before = ring.live_rev().get();
        ring.push_planar(&[&ch0, &ch1]);
        assert!(ring.live_rev().get() > rev_before);

        let trig = TriggerConfig {
            channel: 0,
            edge: TriggerEdge::Rising,
            mode: TriggerMode::Normal,
            level: 0.0,
            hysteresis: 0.1,
            pre_trigger_ratio: 0.25,
            holdoff_samples: 0,
        };
        let mut out0 = Vec::new();
        let mut out1 = Vec::new();
        let r0 = ring.query_channel_triggered_into(&trig, 0, 200, &mut out0);
        let r1 = ring.query_channel_triggered_into(&trig, 1, 200, &mut out1);
        assert!(r0.triggered && r1.triggered);
        assert_eq!(out0.len(), 200);
        assert_eq!(out1.len(), 200);
        assert!((r0.fractional_offset - r1.fractional_offset).abs() < 1e-9);
        // At rising zero-crossing of sin(x), cos(x) is near +1.0 at index pre=50.
        assert!(out1[50] > 0.9);
    }

    #[test]
    fn decimate_lttb_preserves_endpoints_and_spike() {
        let mut pts: Vec<[f64; 2]> = (0..500).map(|i| [i as f64, 0.0]).collect();
        pts[250][1] = 10.0;
        let mut out = Vec::new();
        decimate_lttb(&pts, 25, &mut out);
        assert_eq!(out.len(), 25);
        assert_eq!(out[0], pts[0]);
        assert_eq!(out[24], pts[499]);
        assert!(out.iter().any(|p| (p[1] - 10.0).abs() < 1e-9));
    }
}
