//! Pure-Rust DSP engine (`#![forbid(unsafe_code)]`):
//! - Radix-2 Cooley-Tukey FFT ([`fft_radix2_in_place`])
//! - Window functions (`Hann`, `Hamming`, `Blackman`, `FlatTop`, `Rect`)
//! - Single-sided dBFS spectrum with parabolic peak interpolation, Top-N peaks, `H1..H5`
//!   harmonics, `THD (% / dB)`, and `SNR (dB)`
//! - STFT spectrogram matrix + 5 scientific colormaps (`Viridis`, `Magma`, `Inferno`, `Plasma`, `Turbo`)
//! - Deterministic waveform generators for showcases and unit tests.

use std::f64::consts::{PI, TAU};

use rune::{Color, Pixels};

/// Minimal double-precision complex number for Radix-2 FFT.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Complex {
    pub re: f64,
    pub im: f64,
}

impl Complex {
    #[inline]
    pub const fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    #[inline]
    pub fn mag(self) -> f64 {
        (self.re * self.re + self.im * self.im).sqrt()
    }

    #[inline]
    pub fn mag_sq(self) -> f64 {
        self.re * self.re + self.im * self.im
    }
}

/// Classic spectral analysis window functions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum WindowFunction {
    #[default]
    Hann,
    Hamming,
    Blackman,
    FlatTop,
    Rect,
}

impl WindowFunction {
    pub const ALL: [Self; 5] = [
        Self::Hann,
        Self::Hamming,
        Self::Blackman,
        Self::FlatTop,
        Self::Rect,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Hann => "Hann",
            Self::Hamming => "Hamming",
            Self::Blackman => "Blackman",
            Self::FlatTop => "FlatTop",
            Self::Rect => "Rect",
        }
    }
}

/// Generates `n` symmetric-ish periodic DFT window coefficients.
pub fn window_coefficients(window: WindowFunction, n: usize) -> Vec<f64> {
    if n == 0 {
        return Vec::new();
    }
    if n == 1 || window == WindowFunction::Rect {
        return vec![1.0; n];
    }
    let denom = n as f64;
    (0..n)
        .map(|i| {
            let phase = TAU * i as f64 / denom;
            match window {
                WindowFunction::Rect => 1.0,
                WindowFunction::Hann => 0.5 * (1.0 - phase.cos()),
                WindowFunction::Hamming => 0.54 - 0.46 * phase.cos(),
                WindowFunction::Blackman => {
                    0.42 - 0.5 * phase.cos() + 0.08 * (2.0 * phase).cos()
                }
                WindowFunction::FlatTop => {
                    // ISO 18431-2 normalized flat-top coefficients (excellent amplitude accuracy)
                    0.21557895
                        - 0.41663158 * phase.cos()
                        + 0.277263158 * (2.0 * phase).cos()
                        - 0.083578947 * (3.0 * phase).cos()
                        + 0.006947368 * (4.0 * phase).cos()
                }
            }
        })
        .collect()
}

/// Coherent gain `(sum w[n]) / N` of a window coefficient vector.
pub fn window_coherent_gain(coeffs: &[f64]) -> f64 {
    if coeffs.is_empty() {
        return 1.0;
    }
    let sum: f64 = coeffs.iter().sum();
    (sum / coeffs.len() as f64).max(1e-9)
}

/// Iterative in-place Radix-2 Cooley-Tukey FFT. Requires `data.len()` to be a power of two.
pub fn fft_radix2_in_place(data: &mut [Complex]) {
    let n = data.len();
    assert!(n.is_power_of_two(), "FFT length must be a power of two, got {n}");
    if n <= 1 {
        return;
    }

    // Bit-reversal permutation
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            data.swap(i, j);
        }
    }

    // Cooley-Tukey butterflies
    let mut len = 2usize;
    while len <= n {
        let half = len >> 1;
        let angle_step = -TAU / len as f64;
        let (ws_sin, ws_cos) = angle_step.sin_cos();
        for start in (0..n).step_by(len) {
            let mut wr = 1.0_f64;
            let mut wi = 0.0_f64;
            for k in 0..half {
                let u = data[start + k];
                let v = data[start + k + half];
                let tr = wr * v.re - wi * v.im;
                let ti = wr * v.im + wi * v.re;
                data[start + k] = Complex::new(u.re + tr, u.im + ti);
                data[start + k + half] = Complex::new(u.re - tr, u.im - ti);
                let next_wr = wr * ws_cos - wi * ws_sin;
                wi = wr * ws_sin + wi * ws_cos;
                wr = next_wr;
            }
        }
        len <<= 1;
    }
}

/// Detected spectral peak entry.
#[derive(Clone, Debug, PartialEq)]
pub struct SpectrumPeak {
    pub bin: usize,
    pub freq_hz: f64,
    pub db_fs: f32,
}

/// Fundamental (`order = 1`) or harmonic (`order = 2..`) marker.
#[derive(Clone, Debug, PartialEq)]
pub struct HarmonicMarker {
    pub order: usize,
    pub bin: usize,
    pub freq_hz: f64,
    pub db_fs: f32,
}

/// Output of a single-sided FFT spectral analysis pass.
#[derive(Clone, Debug, PartialEq)]
pub struct FftResult {
    pub fft_size: usize,
    pub sample_rate: f64,
    pub rbw_hz: f64,
    pub window: WindowFunction,
    pub freqs_hz: Vec<f64>,
    pub mag_dbfs: Vec<f32>,
    pub top_peaks: Vec<SpectrumPeak>,
    pub harmonics: Vec<HarmonicMarker>,
    pub fundamental_hz: f64,
    pub fundamental_dbfs: f32,
    pub thd_pct: f64,
    pub thd_db: f64,
    pub snr_db: f64,
}

/// Computes a windowed single-sided Radix-2 FFT spectrum in `dBFS` with parabolic peak
/// interpolation, harmonic detection (`H1..H5`), `THD`, and `SNR`.
pub fn compute_fft_spectrum(
    samples: &[f32],
    sample_rate: f64,
    fft_size: usize,
    window: WindowFunction,
    top_n_peaks: usize,
) -> FftResult {
    let n = fft_size.clamp(64, 8192).next_power_of_two();
    let sr = if sample_rate.is_finite() && sample_rate > 0.0 {
        sample_rate
    } else {
        16_384.0
    };
    let rbw_hz = sr / n as f64;
    let coeffs = window_coefficients(window, n);
    let cg = window_coherent_gain(&coeffs);
    let scale = 2.0 / (n as f64 * cg);

    let mut buf = vec![Complex::default(); n];
    // Use the latest `n` samples if input is longer; zero-pad if shorter.
    let src_slice = if samples.len() > n {
        &samples[samples.len() - n..]
    } else {
        samples
    };
    for (i, &s) in src_slice.iter().enumerate() {
        let v = if s.is_finite() { f64::from(s) } else { 0.0 };
        buf[i] = Complex::new(v * coeffs[i], 0.0);
    }

    fft_radix2_in_place(&mut buf);

    let bins = n / 2 + 1;
    let mut freqs_hz = Vec::with_capacity(bins);
    let mut mag_lin = Vec::with_capacity(bins);
    let mut mag_dbfs = Vec::with_capacity(bins);
    for (k, c) in buf.iter().take(bins).enumerate() {
        let bin_scale = if k == 0 || k == n / 2 { scale * 0.5 } else { scale };
        let amp = (c.mag() * bin_scale).max(1e-7);
        let db = (20.0 * amp.log10()).clamp(-140.0, 6.0) as f32;
        freqs_hz.push(k as f64 * rbw_hz);
        mag_lin.push(amp);
        mag_dbfs.push(db);
    }

    // Find local maxima above DC (`k >= 2`).
    let mut candidates: Vec<SpectrumPeak> = Vec::new();
    for k in 2..(bins.saturating_sub(1)) {
        let cur = mag_dbfs[k];
        if cur >= mag_dbfs[k - 1] && cur > mag_dbfs[k + 1] && cur > -105.0 {
            // Parabolic log-magnitude interpolation for sub-bin frequency precision.
            let a = f64::from(mag_dbfs[k - 1]);
            let b = f64::from(cur);
            let c = f64::from(mag_dbfs[k + 1]);
            let denom = a - 2.0 * b + c;
            let delta = if denom.abs() > 1e-6 {
                (0.5 * (a - c) / denom).clamp(-0.5, 0.5)
            } else {
                0.0
            };
            candidates.push(SpectrumPeak {
                bin: k,
                freq_hz: (k as f64 + delta) * rbw_hz,
                db_fs: cur,
            });
        }
    }
    candidates.sort_by(|x, y| y.db_fs.total_cmp(&x.db_fs));

    // Keep well-separated top-N peaks (>= 3 bins apart).
    let mut top_peaks: Vec<SpectrumPeak> = Vec::new();
    for cand in candidates {
        if top_peaks.iter().all(|p| p.bin.abs_diff(cand.bin) >= 3) {
            top_peaks.push(cand);
            if top_peaks.len() >= top_n_peaks.max(1) {
                break;
            }
        }
    }

    // Fundamental H1 and harmonics H2..H5
    let (fund_bin, fund_hz, fund_db) = if let Some(p1) = top_peaks.first() {
        (p1.bin, p1.freq_hz, p1.db_fs)
    } else {
        (1, rbw_hz, -120.0)
    };
    let mut harmonics = Vec::with_capacity(5);
    let mut used_bins = vec![false; bins];
    let mark_guard = |mask: &mut [bool], center: usize, radius: usize| {
        let lo = center.saturating_sub(radius);
        let hi = (center + radius).min(mask.len().saturating_sub(1));
        for flag in &mut mask[lo..=hi] {
            *flag = true;
        }
    };

    let guard_radius = match window {
        WindowFunction::Rect => 1,
        WindowFunction::Hann | WindowFunction::Hamming => 3,
        WindowFunction::Blackman => 4,
        WindowFunction::FlatTop => 5,
    };

    let fund_power = band_power(&mag_lin, fund_bin, 2);
    mark_guard(&mut used_bins, fund_bin, guard_radius);
    harmonics.push(HarmonicMarker {
        order: 1,
        bin: fund_bin,
        freq_hz: fund_hz,
        db_fs: fund_db,
    });

    let mut harm_power_sum = 0.0_f64;
    for order in 2..=5 {
        let target_f = fund_hz * order as f64;
        if target_f >= sr * 0.495 {
            break;
        }
        let est_bin = (target_f / rbw_hz).round() as usize;
        let lo = est_bin.saturating_sub(3).max(2);
        let hi = (est_bin + 3).min(bins.saturating_sub(2));
        if lo > hi {
            continue;
        }
        let mut best_k = lo;
        let mut best_db = mag_dbfs[lo];
        for (k, &db) in mag_dbfs.iter().enumerate().take(hi + 1).skip(lo) {
            if db > best_db {
                best_db = db;
                best_k = k;
            }
        }
        let p_h = band_power(&mag_lin, best_k, 2);
        harm_power_sum += p_h;
        mark_guard(&mut used_bins, best_k, guard_radius);
        harmonics.push(HarmonicMarker {
            order,
            bin: best_k,
            freq_hz: best_k as f64 * rbw_hz,
            db_fs: best_db,
        });
    }

    let thd_ratio = if fund_power > 1e-18 {
        (harm_power_sum / fund_power).sqrt()
    } else {
        0.0
    };
    let thd_pct = (thd_ratio * 100.0).clamp(0.0, 200.0);
    let thd_db = (20.0 * thd_ratio.max(1e-7).log10()).clamp(-140.0, 20.0);

    // Estimate noise power outside DC and guarded harmonic bins (ENBW corrected roughly).
    let mut noise_sq = 0.0_f64;
    for (k, &amp) in mag_lin.iter().enumerate().skip(2).take(bins.saturating_sub(3)) {
        if !used_bins[k] {
            noise_sq += amp * amp;
        }
    }
    let snr_db = if noise_sq > 1e-18 && fund_power > 1e-18 {
        (10.0 * (fund_power / noise_sq).log10()).clamp(-20.0, 120.0)
    } else {
        120.0
    };

    FftResult {
        fft_size: n,
        sample_rate: sr,
        rbw_hz,
        window,
        freqs_hz,
        mag_dbfs,
        top_peaks,
        harmonics,
        fundamental_hz: fund_hz,
        fundamental_dbfs: fund_db,
        thd_pct,
        thd_db,
        snr_db,
    }
}

fn band_power(mag_lin: &[f64], center: usize, radius: usize) -> f64 {
    let lo = center.saturating_sub(radius).max(1);
    let hi = (center + radius).min(mag_lin.len().saturating_sub(2));
    let mut sum = 0.0_f64;
    for &a in &mag_lin[lo..=hi] {
        sum += a * a;
    }
    // Divide roughly by Hann-like ENBW factor so adjacent leakage bins do not double-count power
    sum * 0.55
}

/// 5 scientific perceptually-ordered colormaps for [`super::Spectrogram`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ScientificColormap {
    #[default]
    Viridis,
    Magma,
    Inferno,
    Plasma,
    Turbo,
}

impl ScientificColormap {
    pub const ALL: [Self; 5] = [
        Self::Viridis,
        Self::Magma,
        Self::Inferno,
        Self::Plasma,
        Self::Turbo,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Viridis => "Viridis",
            Self::Magma => "Magma",
            Self::Inferno => "Inferno",
            Self::Plasma => "Plasma",
            Self::Turbo => "Turbo",
        }
    }
}

const VIRIDIS_STOPS: [[u8; 3]; 6] = [
    [68, 1, 84],
    [59, 82, 139],
    [33, 145, 140],
    [94, 201, 98],
    [181, 222, 43],
    [253, 231, 37],
];

const MAGMA_STOPS: [[u8; 3]; 6] = [
    [0, 0, 4],
    [59, 15, 112],
    [140, 41, 129],
    [222, 73, 104],
    [254, 159, 109],
    [252, 253, 191],
];

const INFERNO_STOPS: [[u8; 3]; 6] = [
    [0, 0, 4],
    [66, 10, 104],
    [147, 38, 103],
    [221, 81, 58],
    [252, 165, 10],
    [252, 255, 164],
];

const PLASMA_STOPS: [[u8; 3]; 6] = [
    [13, 8, 135],
    [106, 0, 168],
    [177, 42, 144],
    [225, 100, 98],
    [252, 166, 54],
    [240, 249, 33],
];

const TURBO_STOPS: [[u8; 3]; 7] = [
    [48, 18, 59],
    [70, 107, 227],
    [40, 188, 235],
    [50, 242, 152],
    [164, 252, 60],
    [251, 126, 33],
    [122, 4, 3],
];

/// Samples a scientific colormap at normalized intensity `t` in `[0.0, 1.0]`.
pub fn sample_colormap_rgb8(colormap: ScientificColormap, t: f32) -> [u8; 3] {
    let stops: &[[u8; 3]] = match colormap {
        ScientificColormap::Viridis => &VIRIDIS_STOPS,
        ScientificColormap::Magma => &MAGMA_STOPS,
        ScientificColormap::Inferno => &INFERNO_STOPS,
        ScientificColormap::Plasma => &PLASMA_STOPS,
        ScientificColormap::Turbo => &TURBO_STOPS,
    };
    let u = t.clamp(0.0, 1.0) * (stops.len() - 1) as f32;
    let i = (u.floor() as usize).min(stops.len() - 2);
    let f = u - i as f32;
    let a = stops[i];
    let b = stops[i + 1];
    [
        (a[0] as f32 + (b[0] as f32 - a[0] as f32) * f).round() as u8,
        (a[1] as f32 + (b[1] as f32 - a[1] as f32) * f).round() as u8,
        (a[2] as f32 + (b[2] as f32 - a[2] as f32) * f).round() as u8,
    ]
}

/// Samples a scientific colormap as a Rune linear-sRGB [`Color`].
pub fn sample_colormap_color(colormap: ScientificColormap, t: f32) -> Color {
    let [r, g, b] = sample_colormap_rgb8(colormap, t);
    Color::srgb_u8(r, g, b)
}

/// Builds a vertical 256-step GPU colorbar texture (bright `max_db` at top, `min_db` at bottom).
pub fn build_colorbar_pixels(colormap: ScientificColormap) -> Pixels {
    let (w, h) = (16u32, 256u32);
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        let t = 1.0 - (y as f32 / (h - 1) as f32);
        let [r, g, b] = sample_colormap_rgb8(colormap, t);
        for _ in 0..w {
            rgba.extend_from_slice(&[r, g, b, 255]);
        }
    }
    Pixels::from_rgba(w, h, rgba)
}

/// Precomputed STFT time-frequency matrix in row-major `[frame * freq_bins + bin]` layout.
#[derive(Clone, Debug)]
pub struct SpectrogramData {
    pub frames: usize,
    pub freq_bins: usize,
    pub duration_secs: f64,
    pub sample_rate: f64,
    pub nyquist_hz: f64,
    pub min_db: f32,
    pub max_db: f32,
    pub cells_db: Vec<f32>,
    pub fingerprint: u64,
}

impl SpectrogramData {
    /// Looks up interpolated `dBFS` intensity at normalized `(t_norm, f_norm)` in `[0, 1]^2`.
    pub fn sample_db(&self, t_norm: f64, f_norm: f64) -> f32 {
        if self.frames == 0 || self.freq_bins == 0 {
            return self.min_db;
        }
        let fi = (t_norm.clamp(0.0, 1.0) * (self.frames - 1) as f64).round() as usize;
        let bi = (f_norm.clamp(0.0, 1.0) * (self.freq_bins - 1) as f64).round() as usize;
        self.cells_db[fi * self.freq_bins + bi]
    }

    /// Converts the STFT matrix into a GPU-ready RGBA texture (high frequency at top `y = 0`).
    pub fn to_rgba_pixels(
        &self,
        colormap: ScientificColormap,
        min_db: f32,
        max_db: f32,
    ) -> Pixels {
        let w = self.frames.max(1) as u32;
        let h = self.freq_bins.max(1) as u32;
        let lo = min_db.min(max_db - 1.0);
        let span = (max_db - lo).max(1.0);
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            let bin = (h - 1 - y) as usize;
            for x in 0..w {
                let db = self
                    .cells_db
                    .get(x as usize * self.freq_bins + bin)
                    .copied()
                    .unwrap_or(lo);
                let norm = ((db - lo) / span).clamp(0.0, 1.0);
                let [r, g, b] = sample_colormap_rgb8(colormap, norm);
                rgba.extend_from_slice(&[r, g, b, 255]);
            }
        }
        Pixels::from_rgba(w, h, rgba)
    }
}

/// Computes a windowed Short-Time Fourier Transform (`STFT`) matrix over `samples`.
pub fn compute_stft(
    samples: &[f32],
    sample_rate: f64,
    fft_size: usize,
    hop_size: usize,
    window: WindowFunction,
    min_db: f32,
    max_db: f32,
) -> SpectrogramData {
    let n = fft_size.clamp(64, 1024).next_power_of_two();
    let hop = hop_size.clamp(16, n);
    let sr = if sample_rate.is_finite() && sample_rate > 0.0 {
        sample_rate
    } else {
        16_384.0
    };
    let coeffs = window_coefficients(window, n);
    let cg = window_coherent_gain(&coeffs);
    let scale = 2.0 / (n as f64 * cg);
    let freq_bins = n / 2;

    let frames = if samples.len() < n {
        1
    } else {
        ((samples.len() - n) / hop) + 1
    };
    let mut cells_db = Vec::with_capacity(frames * freq_bins);
    let mut buf = vec![Complex::default(); n];
    let mut hash = 0xCBF2_9CE4_8422_2325_u64;

    for f in 0..frames {
        let start = f * hop;
        for (i, slot) in buf.iter_mut().enumerate() {
            let s = samples.get(start + i).copied().unwrap_or(0.0);
            let v = if s.is_finite() { f64::from(s) } else { 0.0 };
            *slot = Complex::new(v * coeffs[i], 0.0);
        }
        fft_radix2_in_place(&mut buf);
        for (k, c) in buf.iter().take(freq_bins).enumerate() {
            let bs = if k == 0 { scale * 0.5 } else { scale };
            let amp = (c.mag() * bs).max(1e-7);
            let db = (20.0 * amp.log10()).clamp(f64::from(min_db - 20.0), f64::from(max_db + 6.0))
                as f32;
            cells_db.push(db);
            if (f + k) % 17 == 0 {
                hash ^= u64::from(db.to_bits());
                hash = hash.wrapping_mul(0x0100_0000_01B3);
            }
        }
    }

    SpectrogramData {
        frames,
        freq_bins,
        duration_secs: samples.len() as f64 / sr,
        sample_rate: sr,
        nyquist_hz: sr * 0.5,
        min_db,
        max_db,
        cells_db,
        fingerprint: hash,
    }
}

/// Deterministic multi-tone signal with controllable fundamental and harmonics (for FFT/THD tests).
pub fn synthesize_multitone_signal(
    sample_count: usize,
    sample_rate: f64,
    fund_hz: f64,
    h2_amp: f64,
    h3_amp: f64,
    noise_amp: f64,
) -> Vec<f32> {
    let mut out = Vec::with_capacity(sample_count);
    let mut rng = 0x51A9_23E7_1F8C_4B01_u64;
    for i in 0..sample_count {
        let t = i as f64 / sample_rate;
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        let noise = ((rng & 0xFFFF) as f64 / 32768.0 - 1.0) * noise_amp;
        let v = 0.72 * (TAU * fund_hz * t).sin()
            + h2_amp * (TAU * fund_hz * 2.0 * t + 0.3).sin()
            + h3_amp * (TAU * fund_hz * 3.0 * t + 0.8).sin()
            + 0.015 * (TAU * fund_hz * 4.0 * t).sin()
            + noise;
        out.push(v.clamp(-1.0, 1.0) as f32);
    }
    out
}

/// Linear frequency chirp sweeping from `f0_hz` to `f1_hz` over `sample_count` samples.
pub fn synthesize_chirp_signal(
    sample_count: usize,
    sample_rate: f64,
    f0_hz: f64,
    f1_hz: f64,
) -> Vec<f32> {
    let dur = sample_count as f64 / sample_rate;
    let mut out = Vec::with_capacity(sample_count);
    for i in 0..sample_count {
        let t = i as f64 / sample_rate;
        let phase = TAU * (f0_hz * t + 0.5 * ((f1_hz - f0_hz) / dur) * t * t);
        let harm = 0.32 * (phase * 1.85).sin();
        let pulse = if (t * 4.0).fract() < 0.2 {
            0.22 * (TAU * 3200.0 * t).sin()
        } else {
            0.0
        };
        out.push((0.68 * phase.sin() + harm + pulse).clamp(-1.0, 1.0) as f32);
    }
    out
}

/// Amplitude-modulated carrier signal with sidebands.
pub fn synthesize_am_signal(sample_count: usize, sample_rate: f64) -> Vec<f32> {
    let mut out = Vec::with_capacity(sample_count);
    for i in 0..sample_count {
        let t = i as f64 / sample_rate;
        let mod_env = 0.55 + 0.45 * (TAU * 180.0 * t).sin();
        let sig = 0.78 * mod_env * (TAU * 1800.0 * t).sin() + 0.14 * (TAU * 4200.0 * t).cos();
        out.push(sig.clamp(-1.0, 1.0) as f32);
    }
    out
}

/// Band-limited odd-harmonic square-like wave with light noise.
pub fn synthesize_noisy_square_signal(sample_count: usize, sample_rate: f64, freq_hz: f64) -> Vec<f32> {
    let mut out = Vec::with_capacity(sample_count);
    let mut rng = 0xD1B5_4A32_D192_ED03_u64;
    for i in 0..sample_count {
        let t = i as f64 / sample_rate;
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        let noise = ((rng & 0xFFFF) as f64 / 32768.0 - 1.0) * 0.015;
        let mut s = 0.0;
        for h in (1..=9).step_by(2) {
            if freq_hz * h as f64 >= sample_rate * 0.48 {
                break;
            }
            s += (TAU * freq_hz * h as f64 * t).sin() / h as f64;
        }
        out.push((s * 0.72 + noise).clamp(-1.0, 1.0) as f32);
    }
    out
}

/// Speech-like formant harmonic burst signal ideal for `Spectrogram` visual inspection.
pub fn synthesize_formant_signal(sample_count: usize, sample_rate: f64) -> Vec<f32> {
    let mut out = Vec::with_capacity(sample_count);
    for i in 0..sample_count {
        let t = i as f64 / sample_rate;
        let f1 = 420.0 + 360.0 * (TAU * 0.9 * t).sin();
        let f2 = 1550.0 + 620.0 * (TAU * 0.65 * t + 1.0).cos();
        let f3 = 2900.0 + 480.0 * (TAU * 1.4 * t + 0.4).sin();
        let env = 0.35 + 0.65 * (0.5 + 0.5 * (TAU * 2.2 * t).sin()).powf(1.3);
        let s = env * (0.52 * (TAU * f1 * t).sin() + 0.34 * (TAU * f2 * t).sin() + 0.22 * (TAU * f3 * t).sin());
        out.push(s.clamp(-1.0, 1.0) as f32);
    }
    out
}

/// Binary FSK hopping tone burst signal ideal for `Spectrogram` / waterfall displays.
pub fn synthesize_fsk_signal(sample_count: usize, sample_rate: f64) -> Vec<f32> {
    let freqs = [800.0_f64, 2100.0, 1400.0, 3400.0, 1100.0, 2900.0, 4100.0, 1750.0];
    let mut out = Vec::with_capacity(sample_count);
    let mut phase = 0.0_f64;
    for i in 0..sample_count {
        let hop_idx = (i * freqs.len() / sample_count.max(1)).min(freqs.len() - 1);
        let local = ((i * freqs.len()) % sample_count.max(1)) as f64 / sample_count.max(1) as f64;
        let win = (PI * local).sin().powf(0.25);
        phase += TAU * freqs[hop_idx] / sample_rate;
        let side = 0.25 * (phase * 0.5).sin();
        out.push(((0.72 * phase.sin() + side) * win).clamp(-1.0, 1.0) as f32);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fft_detects_fundamental_harmonics_and_window_differences() {
        let sr = 16_384.0;
        let n = 1024;
        let sig = synthesize_multitone_signal(n, sr, 1000.0, 0.09, 0.045, 0.002);
        let res = compute_fft_spectrum(&sig, sr, n, WindowFunction::Hann, 5);
        assert!(
            (res.fundamental_hz - 1000.0).abs() <= 2.5,
            "fundamental off: {}",
            res.fundamental_hz
        );
        assert!(res.harmonics.len() >= 3);
        assert!((res.harmonics[1].freq_hz - 2000.0).abs() <= 18.0);
        assert!(res.thd_pct > 5.0 && res.thd_pct < 30.0, "thd={}", res.thd_pct);
        assert!(res.snr_db > 25.0, "snr={}", res.snr_db);

        let hann = window_coherent_gain(&window_coefficients(WindowFunction::Hann, n));
        let rect = window_coherent_gain(&window_coefficients(WindowFunction::Rect, n));
        let flat = window_coherent_gain(&window_coefficients(WindowFunction::FlatTop, n));
        assert!(rect > hann && hann > flat);
    }

    #[test]
    fn stft_and_all_colormaps_produce_distinct_pixels() {
        let sig = synthesize_chirp_signal(4096, 16_384.0, 300.0, 6000.0);
        let stft = compute_stft(&sig, 16_384.0, 256, 64, WindowFunction::Hann, -100.0, 0.0);
        assert!(stft.frames >= 10);
        assert_eq!(stft.freq_bins, 128);
        let vir = sample_colormap_rgb8(ScientificColormap::Viridis, 0.5);
        let mag = sample_colormap_rgb8(ScientificColormap::Magma, 0.5);
        let tur = sample_colormap_rgb8(ScientificColormap::Turbo, 0.5);
        assert_ne!(vir, mag);
        assert_ne!(mag, tur);
        let _ = stft.to_rgba_pixels(ScientificColormap::Inferno, -100.0, 0.0);
    }
}
