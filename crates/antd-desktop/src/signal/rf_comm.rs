//! High-speed SerDes [`EyeDiagram`] and RF/Modem [`ConstellationPlot`] (`QPSK` / `16-QAM` / `64-QAM`)
//! with real-time `Eye Height` / `Eye Width` / `Jitter RMS` and `EVM %` / `SNR dB` telemetry.
//! Strictly **`0 FPS` idle**.

use std::f64::consts::PI;

use rune::{
    Align, Color, El, LineCap, LiveRev, LiveText, PointerHandler, Transition, canvas_with_live,
    col, el, row, text,
};

use antd_primitives::context::UiCtx;
use antd_primitives::plot::PlotVisualPreset;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::types::hex;

use crate::locale::DesktopLocale;

use super::{
    ensure_signal_aa_contrast, instrument_border_color, instrument_panel_bg, instrument_text_muted,
    instrument_text_primary, signal_chip_btn,
};

/// Semantic sub-parts exposed by [`EyeDiagram`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EyeDiagramPart {
    Root,
    Header,
    Plot,
}

/// Measured eye opening metrics over a 2-UI superposed SerDes capture.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EyeMetrics {
    pub eye_height_v: f64,
    pub eye_width_ui: f64,
    pub jitter_rms_ui: f64,
    pub q_factor: f64,
}

/// Synthesizes superposed 2-UI NRZ SerDes waveforms (`samples_per_trace` points over `[0.0, 2.0]` UI).
pub fn synthesize_serdes_eye(
    num_traces: usize,
    samples_per_trace: usize,
    snr_db: f64,
    jitter_ui: f64,
) -> Vec<Vec<f32>> {
    let n_tr = num_traces.max(8);
    let sp = samples_per_trace.max(32);
    let noise_std = 10.0_f64.powf(-snr_db.clamp(4.0, 45.0) / 20.0);
    let mut rng = 0xA076_1D64_78BD_642F_u64;
    let mut next_u = || -> f64 {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        ((rng & 0xFFFF) as f64 / 32768.0) - 1.0
    };

    let mut traces = Vec::with_capacity(n_tr);
    for _ in 0..n_tr {
        let b0 = if next_u() >= 0.0 { 1.0 } else { -1.0 };
        let b1 = if next_u() >= 0.0 { 1.0 } else { -1.0 };
        let b2 = if next_u() >= 0.0 { 1.0 } else { -1.0 };
        let jit1 = next_u() * jitter_ui;
        let jit2 = next_u() * jitter_ui;
        let mut pts = Vec::with_capacity(sp);
        for i in 0..sp {
            let ui = (i as f64 / (sp - 1) as f64) * 2.0;
            let k1 = 0.5 * (1.0 + ((ui - (0.5 + jit1)) * 5.2).tanh());
            let k2 = 0.5 * (1.0 + ((ui - (1.5 + jit2)) * 5.2).tanh());
            let clean = b0 + (b1 - b0) * k1 + (b2 - b1) * k2;
            let n_gauss = (next_u() + next_u() + next_u()) * 0.58 * noise_std;
            pts.push((clean + n_gauss).clamp(-1.55, 1.55) as f32);
        }
        traces.push(pts);
    }
    traces
}

/// Estimates `eye_height_v`, `eye_width_ui`, `jitter_rms_ui`, and `q_factor` around the center UI eye (`ui = 1.0`).
pub fn compute_eye_metrics(traces: &[Vec<f32>]) -> EyeMetrics {
    if traces.is_empty() || traces[0].len() < 8 {
        return EyeMetrics::default();
    }
    let sp = traces[0].len();
    let mid_idx = sp / 2; // ui = 1.0 (open center)
    let mut hi_vals = Vec::new();
    let mut lo_vals = Vec::new();
    let mut cross_uis = Vec::new();

    for tr in traces {
        if tr.len() != sp {
            continue;
        }
        let v = f64::from(tr[mid_idx]);
        if v >= 0.0 {
            hi_vals.push(v);
        } else {
            lo_vals.push(v);
        }
        // Track crossing around ui = 0.5
        let lo_s = sp / 8;
        let hi_s = (sp * 3) / 8;
        for i in lo_s.max(1)..hi_s.min(sp) {
            let a = f64::from(tr[i - 1]);
            let b = f64::from(tr[i]);
            if (a < 0.0 && b >= 0.0) || (a >= 0.0 && b < 0.0) {
                let frac = (-a / (b - a)).clamp(0.0, 1.0);
                cross_uis.push(((i - 1) as f64 + frac) / (sp - 1) as f64 * 2.0);
                break;
            }
        }
    }

    let hi_min = hi_vals.iter().copied().fold(f64::INFINITY, f64::min);
    let lo_max = lo_vals.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let eye_height_v = if hi_vals.is_empty() || lo_vals.is_empty() {
        0.0
    } else {
        (hi_min - lo_max).max(0.0)
    };

    let (mean_hi, std_hi) = mean_std(&hi_vals);
    let (mean_lo, std_lo) = mean_std(&lo_vals);
    let q_factor = if std_hi + std_lo > 1e-6 {
        ((mean_hi - mean_lo).abs() / (std_hi + std_lo)).clamp(0.0, 30.0)
    } else {
        20.0
    };

    let (_, jitter_rms_ui) = mean_std(&cross_uis);
    let eye_width_ui = (1.0 - 4.0 * jitter_rms_ui).clamp(0.0, 1.0);

    EyeMetrics {
        eye_height_v,
        eye_width_ui,
        jitter_rms_ui,
        q_factor,
    }
}

fn mean_std(vals: &[f64]) -> (f64, f64) {
    if vals.is_empty() {
        return (0.0, 0.0);
    }
    let m = vals.iter().sum::<f64>() / vals.len() as f64;
    let var = vals.iter().map(|v| (v - m) * (v - m)).sum::<f64>() / vals.len() as f64;
    (m, var.sqrt())
}

/// High-speed SerDes 2-UI [`EyeDiagram`] widget.
pub struct EyeDiagram {
    key: String,
    traces: Vec<Vec<f32>>,
    show_mask: bool,
    height: f32,
    preset: PlotVisualPreset,
    parts: PartModifiers<EyeDiagramPart>,
}

impl EyeDiagram {
    pub fn new(key: impl Into<String>, traces: Vec<Vec<f32>>) -> Self {
        Self {
            key: key.into(),
            traces,
            show_mask: true,
            height: 210.0,
            preset: PlotVisualPreset::InstrumentDark,
            parts: PartModifiers::new(),
        }
    }

    pub fn show_mask(mut self, show: bool) -> Self {
        self.show_mask = show;
        self
    }

    pub fn height(mut self, h: f32) -> Self {
        self.height = h.max(130.0);
        self
    }

    pub fn preset(mut self, preset: PlotVisualPreset) -> Self {
        self.preset = preset;
        self
    }

    pub fn parts(mut self, parts: PartModifiers<EyeDiagramPart>) -> Self {
        self.parts.extend_from(parts);
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().signal;
        let metrics = compute_eye_metrics(&self.traces);

        let panel_bg = instrument_panel_bg(theme, self.preset);
        let panel_bdr = instrument_border_color(theme, self.preset);
        let fg_mut = instrument_text_muted(theme, self.preset);
        let surf_bg = if self.preset == PlotVisualPreset::InstrumentDark {
            hex(0x0B1016)
        } else {
            theme.color_bg_container
        };
        let trace_c = hex(0x36CFC9);
        let mask_c = hex(0xFF4D8D);
        let grid_c = if self.preset == PlotVisualPreset::InstrumentDark {
            hex(0x3A4F63).alpha(0.38)
        } else {
            Color::BLACK.alpha(0.08)
        };

        let header = self.parts.apply_part(
            EyeDiagramPart::Header,
            row()
                .w_full()
                .min_w(0.0)
                .flex_wrap()
                .gap(6.0)
                .items_center()
                .child(rf_pill(theme, self.preset, &loc.eye_height, &format!("{:.2} V", metrics.eye_height_v)))
                .child(rf_pill(theme, self.preset, &loc.eye_width, &format!("{:.2} UI", metrics.eye_width_ui)))
                .child(rf_pill(theme, self.preset, &loc.jitter_rms, &format!("{:.3} UI", metrics.jitter_rms_ui)))
                .child(rf_pill(theme, self.preset, "Q", &format!("{:.1}", metrics.q_factor))),
            theme,
        );

        let show_mask = self.show_mask;
        let traces = self.traces;
        let rev = LiveRev::new();
        let canvas = canvas_with_live(&rev, move |box_sz, _scale, mut shape| {
            let [w, h] = box_sz;
            shape = shape.view_box(w.max(1.0), h.max(1.0));
            let y_of = |v: f64| ((1.0 - (v + 1.5) / 3.0) * f64::from(h)) as f32;
            let x_of = |ui: f64| ((ui / 2.0) * f64::from(w)) as f32;

            for ui_tick in [0.5, 1.0, 1.5] {
                let x = x_of(ui_tick);
                shape = shape.segment([x, 0.0], [x, h], 0.85, LineCap::Butt, grid_c);
            }
            for vt in [-1.0, 0.0, 1.0] {
                let y = y_of(vt);
                shape = shape.segment([0.0, y], [w, y], 0.85, LineCap::Butt, grid_c);
            }

            // Superposed phosphor traces
            for tr in &traces {
                if tr.len() < 2 {
                    continue;
                }
                let pts: Vec<[f32; 2]> = tr
                    .iter()
                    .enumerate()
                    .map(|(i, &v)| {
                        let ui = (i as f64 / (tr.len() - 1) as f64) * 2.0;
                        [x_of(ui), y_of(f64::from(v)).clamp(0.0, h)]
                    })
                    .collect();
                shape = shape.stroke(pts, 1.05, trace_c.alpha(0.28));
            }

            // Optional hexagonal compliance eye mask centered at UI = 1.0
            if show_mask {
                let mask_pts = vec![
                    [x_of(0.72), y_of(0.0)],
                    [x_of(0.86), y_of(0.42)],
                    [x_of(1.14), y_of(0.42)],
                    [x_of(1.28), y_of(0.0)],
                    [x_of(1.14), y_of(-0.42)],
                    [x_of(0.86), y_of(-0.42)],
                ];
                let mut mask_closed = mask_pts.clone();
                mask_closed.push(mask_pts[0]);
                shape = shape
                    .fill(mask_pts, mask_c.alpha(0.14))
                    .stroke(mask_closed, 1.25, mask_c.alpha(0.85));
            }

            // Eye height vertical caliper at UI = 1.0
            let eh = (metrics.eye_height_v * 0.5).clamp(0.0, 1.2);
            if eh > 0.05 {
                let xm = x_of(1.0);
                shape = shape
                    .segment([xm, y_of(eh)], [xm, y_of(-eh)], 1.5, LineCap::Butt, hex(0xFADB14))
                    .segment([xm - 5.0, y_of(eh)], [xm + 5.0, y_of(eh)], 1.5, LineCap::Butt, hex(0xFADB14))
                    .segment([xm - 5.0, y_of(-eh)], [xm + 5.0, y_of(-eh)], 1.5, LineCap::Butt, hex(0xFADB14));
            }
            shape
        })
        .key(format!("{}-cv", self.key))
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert()
        .transition(Transition::none());

        let surf = el()
            .key(format!("{}-surf", self.key))
            .role("region")
            .label("Eye diagram".to_owned())
            .grow(1.0)
            .min_w(0.0)
            .h(self.height)
            .radius(theme.border_radius_sm)
            .fill(surf_bg)
            .border(1.0, panel_bdr)
            .clip_rounded(theme.border_radius_sm)
            .child(canvas);

        let y_axis = col()
            .w(36.0)
            .h(self.height)
            .shrink_by(0.0)
            .justify_between()
            .items_end()
            .children(["1.5V", "0.0V", "-1.5V"].into_iter().map(|s| {
                text(s).font(theme.font_tabular(9.5)).color(fg_mut)
            }));
        let x_axis = row()
            .w_full()
            .pl(42.0)
            .justify_between()
            .children(["0.0 UI", "0.5 UI", "1.0 UI", "1.5 UI", "2.0 UI"].into_iter().map(|s| {
                text(s).font(theme.font_tabular(9.5)).color(fg_mut)
            }));

        let plot = self.parts.apply_part(
            EyeDiagramPart::Plot,
            col()
                .w_full()
                .min_w(0.0)
                .gap(3.0)
                .child(row().w_full().min_w(0.0).gap(6.0).child(y_axis).child(surf))
                .child(x_axis),
            theme,
        );

        let root = col()
            .key(self.key)
            .w_full()
            .min_w(0.0)
            .padding(12.0)
            .gap(8.0)
            .radius(theme.border_radius_lg)
            .fill(panel_bg)
            .border(1.0, panel_bdr)
            .child(header)
            .child(plot);
        let root = self.parts.apply_part(EyeDiagramPart::Root, root, theme);
        self.parts.apply_root(root, theme)
    }
}

/// Digital modulation scheme for [`ConstellationPlot`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ModulationScheme {
    #[default]
    Qpsk,
    Qam16,
    Qam64,
}

impl ModulationScheme {
    pub const ALL: [Self; 3] = [Self::Qpsk, Self::Qam16, Self::Qam64];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Qpsk => "QPSK",
            Self::Qam16 => "16-QAM",
            Self::Qam64 => "64-QAM",
        }
    }
}

/// One received complex baseband `I / Q` sample.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct IqSample {
    pub i: f64,
    pub q: f64,
}

/// Calculated EVM / SNR modulation quality metrics.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ConstellationMetrics {
    pub evm_rms_pct: f64,
    pub evm_db: f64,
    pub snr_db: f64,
    pub symbol_count: usize,
}

/// Returns unit-average-power normalized ideal constellation grid points for `scheme`.
pub fn ideal_constellation_points(scheme: ModulationScheme) -> Vec<IqSample> {
    let (levels, norm): (&[f64], f64) = match scheme {
        ModulationScheme::Qpsk => (&[-1.0, 1.0], 2.0_f64.sqrt()),
        ModulationScheme::Qam16 => (&[-3.0, -1.0, 1.0, 3.0], 10.0_f64.sqrt()),
        ModulationScheme::Qam64 => (&[-7.0, -5.0, -3.0, -1.0, 1.0, 3.0, 5.0, 7.0], 42.0_f64.sqrt()),
    };
    let mut pts = Vec::with_capacity(levels.len() * levels.len());
    for &q in levels {
        for &i in levels {
            pts.push(IqSample {
                i: i / norm,
                q: q / norm,
            });
        }
    }
    pts
}

/// Synthesizes deterministic noisy IQ symbols with optional phase noise (degrees).
pub fn synthesize_constellation(
    scheme: ModulationScheme,
    num_symbols: usize,
    snr_db: f64,
    phase_noise_deg: f64,
) -> Vec<IqSample> {
    let ideal = ideal_constellation_points(scheme);
    let noise_std = 10.0_f64.powf(-snr_db.clamp(4.0, 45.0) / 20.0) * 0.707;
    let pn_rad = phase_noise_deg * PI / 180.0;
    let mut rng = 0x9E37_79B9_7F4A_7C15_u64 ^ (scheme as u64 + 1).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let mut next_u = || -> f64 {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        ((rng & 0xFFFF) as f64 / 32768.0) - 1.0
    };

    let mut out = Vec::with_capacity(num_symbols);
    for _ in 0..num_symbols {
        let idx = ((next_u() + 1.0) * 0.5 * ideal.len() as f64) as usize;
        let sym = ideal[idx.min(ideal.len() - 1)];
        let dphi = (next_u() + next_u()) * 0.5 * pn_rad;
        let (s, c) = dphi.sin_cos();
        let ni = (next_u() + next_u() + next_u()) * 0.58 * noise_std;
        let nq = (next_u() + next_u() + next_u()) * 0.58 * noise_std;
        out.push(IqSample {
            i: sym.i * c - sym.q * s + ni,
            q: sym.i * s + sym.q * c + nq,
        });
    }
    out
}

/// Computes RMS Error Vector Magnitude (`EVM %`, `EVM dB`) and equivalent `SNR dB` relative to the
/// nearest ideal constellation point.
pub fn compute_constellation_metrics(
    samples: &[IqSample],
    scheme: ModulationScheme,
) -> ConstellationMetrics {
    if samples.is_empty() {
        return ConstellationMetrics::default();
    }
    let ideal = ideal_constellation_points(scheme);
    let mut err_sq = 0.0_f64;
    let mut ref_sq = 0.0_f64;
    for s in samples {
        let mut best_d2 = f64::INFINITY;
        let mut best_r2 = 1.0_f64;
        for id in &ideal {
            let di = s.i - id.i;
            let dq = s.q - id.q;
            let d2 = di * di + dq * dq;
            if d2 < best_d2 {
                best_d2 = d2;
                best_r2 = id.i * id.i + id.q * id.q;
            }
        }
        err_sq += best_d2;
        ref_sq += best_r2;
    }
    let ratio = (err_sq / ref_sq.max(1e-12)).sqrt();
    let evm_rms_pct = (ratio * 100.0).clamp(0.0, 200.0);
    let evm_db = (20.0 * ratio.max(1e-6).log10()).clamp(-100.0, 20.0);
    let snr_db = (-evm_db).clamp(-20.0, 100.0);
    ConstellationMetrics {
        evm_rms_pct,
        evm_db,
        snr_db,
        symbol_count: samples.len(),
    }
}

/// Semantic sub-parts exposed by [`ConstellationPlot`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ConstellationPart {
    Root,
    Header,
    Plot,
}

#[derive(Clone, Debug)]
struct ConstUiState {
    scheme: ModulationScheme,
    hover: LiveText,
}

impl Default for ConstUiState {
    fn default() -> Self {
        Self {
            scheme: ModulationScheme::Qam16,
            hover: LiveText::new(""),
        }
    }
}

/// Interactive IQ [`ConstellationPlot`] supporting `QPSK`, `16-QAM`, and `64-QAM` with `EVM %` & `SNR dB`.
pub struct ConstellationPlot {
    key: String,
    scheme: Option<ModulationScheme>,
    samples: Option<Vec<IqSample>>,
    snr_db: f64,
    phase_noise_deg: f64,
    size: f32,
    preset: PlotVisualPreset,
    parts: PartModifiers<ConstellationPart>,
}

impl ConstellationPlot {
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            scheme: None,
            samples: None,
            snr_db: 24.0,
            phase_noise_deg: 2.2,
            size: 210.0,
            preset: PlotVisualPreset::InstrumentDark,
            parts: PartModifiers::new(),
        }
    }

    pub fn scheme(mut self, scheme: ModulationScheme) -> Self {
        self.scheme = Some(scheme);
        self
    }

    pub fn samples(mut self, samples: Vec<IqSample>) -> Self {
        self.samples = Some(samples);
        self
    }

    pub fn rf_params(mut self, snr_db: f64, phase_noise_deg: f64) -> Self {
        self.snr_db = snr_db;
        self.phase_noise_deg = phase_noise_deg;
        self
    }

    pub fn size(mut self, px: f32) -> Self {
        self.size = px.max(140.0);
        self
    }

    pub fn preset(mut self, preset: PlotVisualPreset) -> Self {
        self.preset = preset;
        self
    }

    pub fn parts(mut self, parts: PartModifiers<ConstellationPart>) -> Self {
        self.parts.extend_from(parts);
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().signal;
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let st_key = format!("{}::iq_ui", self.key);
        let ui = store.get_or_insert_with(&scope, &st_key, ConstUiState::default);

        let scheme = self.scheme.unwrap_or(ui.scheme);
        let samples = self
            .samples
            .unwrap_or_else(|| synthesize_constellation(scheme, 320, self.snr_db, self.phase_noise_deg));
        let ideal = ideal_constellation_points(scheme);
        let metrics = compute_constellation_metrics(&samples, scheme);

        let panel_bg = instrument_panel_bg(theme, self.preset);
        let panel_bdr = instrument_border_color(theme, self.preset);
        let fg_pri = instrument_text_primary(theme, self.preset);
        let surf_bg = if self.preset == PlotVisualPreset::InstrumentDark {
            hex(0x0B1016)
        } else {
            theme.color_bg_container
        };
        let grid_c = if self.preset == PlotVisualPreset::InstrumentDark {
            hex(0x3A4F63).alpha(0.36)
        } else {
            Color::BLACK.alpha(0.08)
        };
        let scatter_c = hex(0x4096FF);
        let ideal_c = hex(0xFADB14);

        let mut mod_row = row().flex_wrap().gap(4.0).items_center();
        for sc in ModulationScheme::ALL {
            let (st_m, scp_m, k_m) = (store.clone(), scope.clone(), st_key.clone());
            mod_row = mod_row.child(signal_chip_btn(
                format!("{}-mod-{}", self.key, sc.label()),
                sc.label(),
                scheme == sc,
                self.preset,
                theme,
                move |_, _| {
                    st_m.update(&scp_m, &k_m, ConstUiState::default, |u| u.scheme = sc);
                },
            ));
        }

        let header = self.parts.apply_part(
            ConstellationPart::Header,
            row()
                .w_full()
                .min_w(0.0)
                .flex_wrap()
                .gap(6.0)
                .items_center()
                .justify_between()
                .child(mod_row)
                .child(
                    row()
                        .flex_wrap()
                        .gap(6.0)
                        .items_center()
                        .child(rf_pill(theme, self.preset, &loc.evm_label, &format!("{:.2}%", metrics.evm_rms_pct)))
                        .child(rf_pill(theme, self.preset, &loc.snr_label, &format!("{:.1} dB", metrics.snr_db))),
                ),
            theme,
        );

        let rev = LiveRev::new();
        let canvas = canvas_with_live(&rev, move |box_sz, _scale, mut shape| {
            let [w, h] = box_sz;
            shape = shape.view_box(w.max(1.0), h.max(1.0));
            let range = 1.45_f64;
            let x_of = |i: f64| (((i + range) / (2.0 * range)) * f64::from(w)) as f32;
            let y_of = |q: f64| ((1.0 - (q + range) / (2.0 * range)) * f64::from(h)) as f32;

            // IQ axes & grid
            shape = shape
                .segment([0.0, y_of(0.0)], [w, y_of(0.0)], 1.0, LineCap::Butt, grid_c)
                .segment([x_of(0.0), 0.0], [x_of(0.0), h], 1.0, LineCap::Butt, grid_c);
            for k in [-1.0, -0.5, 0.5, 1.0] {
                shape = shape
                    .segment([x_of(k), 0.0], [x_of(k), h], 0.65, LineCap::Butt, grid_c.alpha(0.5))
                    .segment([0.0, y_of(k)], [w, y_of(k)], 0.65, LineCap::Butt, grid_c.alpha(0.5));
            }

            // Received scatter dots
            for s in &samples {
                let px = x_of(s.i);
                let py = y_of(s.q);
                if px >= 0.0 && px <= w && py >= 0.0 && py <= h {
                    shape = shape.rounded_rect([px - 2.2, py - 2.2, 4.4, 4.4], 2.2, scatter_c.alpha(0.68));
                }
            }
            // Ideal crosshairs
            for id in &ideal {
                let px = x_of(id.i);
                let py = y_of(id.q);
                shape = shape
                    .segment([px - 4.0, py], [px + 4.0, py], 1.35, LineCap::Butt, ideal_c)
                    .segment([px, py - 4.0], [px, py + 4.0], 1.35, LineCap::Butt, ideal_c);
            }
            shape
        })
        .key(format!("{}-cv", self.key))
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert()
        .transition(Transition::none());

        let hv_mv = ui.hover.clone();
        let hv_ex = ui.hover.clone();
        let surf = el()
            .key(format!("{}-surf", self.key))
            .role("region")
            .label("Constellation IQ diagram".to_owned())
            .w_full()
            .h(self.size)
            .radius(theme.border_radius_sm)
            .fill(surf_bg)
            .border(1.0, panel_bdr)
            .clip_rounded(theme.border_radius_sm)
            .child(canvas)
            .on_pointer_move_local_handler(PointerHandler::from_erased(move |_, ev, tx| {
                if ev.w > 1.0 && ev.h > 1.0 {
                    let i = (f64::from(ev.x) / f64::from(ev.w)) * 2.9 - 1.45;
                    let q = (1.0 - f64::from(ev.y) / f64::from(ev.h)) * 2.9 - 1.45;
                    hv_mv.set(format!("I {i:+.2}  ·  Q {q:+.2}"));
                }
                tx.live_only();
            }))
            .on_hover_change_any(move |inside, tx| {
                if !inside {
                    hv_ex.set("");
                }
                tx.live_only();
            });

        let footer = row()
            .w_full()
            .justify_between()
            .items_center()
            .child(
                text(format!("{} {} · {:.1} dB EVM", metrics.symbol_count, loc.symbols_label, metrics.evm_db))
                    .font(theme.font_tabular(9.5))
                    .color(instrument_text_muted(theme, self.preset)),
            )
            .child(
                text("")
                    .w(128.0)
                    .font(theme.font_tabular(9.5))
                    .color(fg_pri)
                    .align(Align::End)
                    .truncate()
                    .live_text(&ui.hover),
            );

        let root = col()
            .key(self.key)
            .w_full()
            .min_w(0.0)
            .padding(12.0)
            .gap(8.0)
            .radius(theme.border_radius_lg)
            .fill(panel_bg)
            .border(1.0, panel_bdr)
            .child(header)
            .child(self.parts.apply_part(ConstellationPart::Plot, surf, theme))
            .child(footer);
        let root = self.parts.apply_part(ConstellationPart::Root, root, theme);
        self.parts.apply_root(root, theme)
    }
}

fn rf_pill(
    theme: &antd_tokens::theme::AntTheme,
    preset: PlotVisualPreset,
    label: &str,
    value: &str,
) -> El {
    let bg = if preset == PlotVisualPreset::InstrumentDark {
        hex(0x162230)
    } else {
        theme.color_fill_tertiary
    };
    let bdr = instrument_border_color(theme, preset);
    let lbl_c = ensure_signal_aa_contrast(
        if preset == PlotVisualPreset::InstrumentDark {
            hex(0x8FA3B5)
        } else {
            theme.color_text_tertiary
        },
        bg,
        4.5,
    );
    let val_c = ensure_signal_aa_contrast(
        if preset == PlotVisualPreset::InstrumentDark {
            hex(0xE6EEF5)
        } else {
            theme.color_text
        },
        bg,
        4.5,
    );
    row()
        .px(7.0)
        .h(22.0)
        .gap(5.0)
        .shrink_by(0.0)
        .radius(4.0)
        .fill(bg)
        .border(1.0, bdr)
        .center_y()
        .child(text(label).font(theme.font_tabular(9.5)).color(lbl_c))
        .child(text(value).font(theme.font_tabular(10.0)).color(val_c))
}
