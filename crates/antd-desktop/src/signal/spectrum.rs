//! [`SpectrumAnalyzer`] (alias [`FftPlot`]): pure-Rust Radix-2 FFT spectrum analyzer with:
//! - `256 / 512 / 1024 / 2048` FFT size selector
//! - 5 window functions (`Hann`, `Hamming`, `Blackman`, `FlatTop`, `Rect`)
//! - `Linear` / `Log10` frequency axis toggle
//! - `dBFS` vertical axis (`-100..0 dBFS`)
//! - Peak-Hold envelope trace + `Clear Peak`
//! - Top-N peak markers, `H1..H5` harmonic markers, and live `THD (% / dB)` / `SNR (dB)` / `RBW` telemetry.

use std::rc::Rc;

use rune::{Align, Color, El, LineCap, LiveRev, StateAccess, Transition, Tx, canvas_with_live, col, el, row, text};

use antd_primitives::context::UiCtx;
use antd_primitives::plot::{
    AxisRange, AxisScale, AxisUnit, PlotTransform, PlotViewport, PlotVisualPreset,
    format_axis_value, generate_log10_ticks,
};
use antd_primitives::primitives::PartModifiers;
use antd_tokens::theme::AntTheme;
use antd_tokens::types::hex;

use crate::locale::DesktopLocale;

use super::dsp::{FftResult, WindowFunction, compute_fft_spectrum};
use super::{
    ensure_signal_aa_contrast, format_freq_compact, instrument_border_color, instrument_panel_bg,
    instrument_text_muted, instrument_text_primary, signal_chip_btn,
};

/// Alias for [`SpectrumAnalyzer`].
pub type FftPlot = SpectrumAnalyzer;

/// Semantic sub-parts exposed by [`SpectrumAnalyzer`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SpectrumPart {
    Root,
    Controls,
    Telemetry,
    Plot,
    Harmonics,
}

/// Frequency axis mode for [`SpectrumAnalyzer`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SpectrumScale {
    #[default]
    Linear,
    Log10,
}

#[derive(Clone, Debug)]
struct SpectrumUiState {
    fft_size: usize,
    window: WindowFunction,
    scale: SpectrumScale,
    peak_hold_enabled: bool,
    show_harmonics: bool,
    peak_hold_bins: Vec<f32>,
    peak_key_sig: (usize, usize, u64),
    render_sig: (usize, usize, usize, bool, bool, u64, usize),
    hover_text: rune::LiveText,
    hover_px: Option<[f32; 2]>,
    hover_rev: LiveRev,
}

impl Default for SpectrumUiState {
    fn default() -> Self {
        Self {
            fft_size: 1024,
            window: WindowFunction::Hann,
            scale: SpectrumScale::Linear,
            peak_hold_enabled: true,
            show_harmonics: true,
            peak_hold_bins: Vec::new(),
            peak_key_sig: (0, 0, 0),
            render_sig: (0, 0, 0, true, true, 0, 0),
            hover_text: rune::LiveText::new(""),
            hover_px: None,
            hover_rev: LiveRev::new(),
        }
    }
}

pub type SpectrumWindowFn = Rc<dyn Fn(StateAccess<'_>, WindowFunction, &mut Tx)>;
pub type SpectrumSizeFn = Rc<dyn Fn(StateAccess<'_>, usize, &mut Tx)>;
pub type SpectrumScaleFn = Rc<dyn Fn(StateAccess<'_>, SpectrumScale, &mut Tx)>;

/// Professional FFT spectrum analyzer with Peak-Hold, harmonics, THD, and SNR telemetry.
pub struct SpectrumAnalyzer {
    key: String,
    samples: Vec<f32>,
    sample_rate: f64,
    fft_size: Option<usize>,
    window: Option<WindowFunction>,
    scale: Option<SpectrumScale>,
    peak_hold: Option<bool>,
    show_harmonics: Option<bool>,
    min_db: f32,
    max_db: f32,
    height: f32,
    preset: PlotVisualPreset,
    on_window_change: Option<SpectrumWindowFn>,
    on_fft_size_change: Option<SpectrumSizeFn>,
    on_scale_change: Option<SpectrumScaleFn>,
    parts: PartModifiers<SpectrumPart>,
}

impl SpectrumAnalyzer {
    pub fn new(key: impl Into<String>, samples: impl Into<Vec<f32>>, sample_rate: f64) -> Self {
        Self {
            key: key.into(),
            samples: samples.into(),
            sample_rate: sample_rate.max(100.0),
            fft_size: None,
            window: None,
            scale: None,
            peak_hold: None,
            show_harmonics: None,
            min_db: -100.0,
            max_db: 0.0,
            height: 210.0,
            preset: PlotVisualPreset::InstrumentDark,
            on_window_change: None,
            on_fft_size_change: None,
            on_scale_change: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn fft_size(mut self, size: usize) -> Self {
        self.fft_size = Some(size);
        self
    }

    pub fn window(mut self, window: WindowFunction) -> Self {
        self.window = Some(window);
        self
    }

    pub fn scale(mut self, scale: SpectrumScale) -> Self {
        self.scale = Some(scale);
        self
    }

    pub fn peak_hold(mut self, enabled: bool) -> Self {
        self.peak_hold = Some(enabled);
        self
    }

    pub fn show_harmonics(mut self, show: bool) -> Self {
        self.show_harmonics = Some(show);
        self
    }

    pub fn db_range(mut self, min_db: f32, max_db: f32) -> Self {
        self.min_db = min_db.min(max_db - 10.0);
        self.max_db = max_db;
        self
    }

    pub fn height(mut self, h: f32) -> Self {
        self.height = h.max(120.0);
        self
    }

    pub fn preset(mut self, preset: PlotVisualPreset) -> Self {
        self.preset = preset;
        self
    }

    pub fn on_window_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, WindowFunction, &mut Tx) + 'static,
    ) -> Self {
        self.on_window_change = Some(Rc::new(move |sa, w, tx| {
            if let Some(s) = sa.cast::<S>() {
                f(s, w, tx);
            }
        }));
        self
    }

    pub fn on_fft_size_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, usize, &mut Tx) + 'static,
    ) -> Self {
        self.on_fft_size_change = Some(Rc::new(move |sa, n, tx| {
            if let Some(s) = sa.cast::<S>() {
                f(s, n, tx);
            }
        }));
        self
    }

    pub fn on_scale_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, SpectrumScale, &mut Tx) + 'static,
    ) -> Self {
        self.on_scale_change = Some(Rc::new(move |sa, sc, tx| {
            if let Some(s) = sa.cast::<S>() {
                f(s, sc, tx);
            }
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<SpectrumPart>) -> Self {
        self.parts.extend_from(parts);
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().signal;
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let st_key = format!("{}::spec_ui", self.key);
        let mut ui = store.get_or_insert_with(&scope, &st_key, SpectrumUiState::default);

        let fft_size = self.fft_size.unwrap_or(ui.fft_size);
        let window = self.window.unwrap_or(ui.window);
        let scale = self.scale.unwrap_or(ui.scale);
        let peak_hold_on = self.peak_hold.unwrap_or(ui.peak_hold_enabled);
        let show_harm = self.show_harmonics.unwrap_or(ui.show_harmonics);

        let fft: FftResult = compute_fft_spectrum(&self.samples, self.sample_rate, fft_size, window, 5);
        let sig_hash = quick_samples_hash(&self.samples);
        let key_sig = (fft.fft_size, window as usize, sig_hash);
        if ui.peak_hold_bins.len() != fft.mag_dbfs.len() || ui.peak_key_sig != key_sig {
            if ui.peak_hold_bins.len() == fft.mag_dbfs.len() && peak_hold_on {
                for (dst, &v) in ui.peak_hold_bins.iter_mut().zip(&fft.mag_dbfs) {
                    if v > *dst {
                        *dst = v;
                    }
                }
            } else {
                ui.peak_hold_bins = fft.mag_dbfs.clone();
            }
            ui.peak_key_sig = key_sig;
            store.set(&scope, &st_key, ui.clone());
        } else if peak_hold_on {
            let mut changed = false;
            for (dst, &v) in ui.peak_hold_bins.iter_mut().zip(&fft.mag_dbfs) {
                if v > *dst {
                    *dst = v;
                    changed = true;
                }
            }
            if changed {
                store.set(&scope, &st_key, ui.clone());
            }
        }
        let peak_bins = if peak_hold_on {
            ui.peak_hold_bins.clone()
        } else {
            Vec::new()
        };
        let render_sig = (
            fft.fft_size,
            window as usize,
            scale as usize,
            peak_hold_on,
            show_harm,
            sig_hash,
            peak_bins.len(),
        );
        if ui.render_sig != render_sig {
            ui.render_sig = render_sig;
            ui.hover_rev.bump();
            store.set(&scope, &st_key, ui.clone());
        }

        let nyq = self.sample_rate * 0.5;
        let x_min = if scale == SpectrumScale::Log10 {
            fft.rbw_hz.max(10.0).min(nyq * 0.1)
        } else {
            0.0
        };
        let x_range = AxisRange::new(x_min, nyq);
        let y_range = AxisRange::new(f64::from(self.min_db), f64::from(self.max_db));
        let x_scale = if scale == SpectrumScale::Log10 {
            AxisScale::Log10
        } else {
            AxisScale::Linear
        };
        let vp = PlotViewport::new(x_range, y_range).x_scale(x_scale);

        let panel_bg = instrument_panel_bg(theme, self.preset);
        let panel_bdr = instrument_border_color(theme, self.preset);
        let fg_pri = instrument_text_primary(theme, self.preset);
        let fg_mut = instrument_text_muted(theme, self.preset);
        let trace_col = if self.preset == PlotVisualPreset::InstrumentDark {
            hex(0x36CFC9)
        } else {
            theme.primary.base
        };
        let peak_col = hex(0xFAAD14);
        let harm_col = hex(0xFF4D8D);
        let grid_maj = if self.preset == PlotVisualPreset::InstrumentDark {
            hex(0x3A4F63).alpha(0.42)
        } else {
            Color::BLACK.alpha(0.085)
        };
        let grid_min = if self.preset == PlotVisualPreset::InstrumentDark {
            hex(0x283847).alpha(0.28)
        } else {
            Color::BLACK.alpha(0.035)
        };

        // Top controls bar
        let mut ctrl_left = row()
            .min_w(0.0)
            .flex_wrap()
            .gap(4.0)
            .items_center()
            .child(text(&loc.fft_size_label).font(theme.font_tabular(10.0)).color(fg_mut));
        for sz in [256usize, 512, 1024, 2048] {
            let (st_c, sc_c, k_c, cb_s) = (
                store.clone(),
                scope.clone(),
                st_key.clone(),
                self.on_fft_size_change.clone(),
            );
            ctrl_left = ctrl_left.child(signal_chip_btn(
                format!("{}-sz-{sz}", self.key),
                format!("{sz}"),
                fft_size == sz,
                self.preset,
                theme,
                move |sa, tx| {
                    st_c.update(&sc_c, &k_c, SpectrumUiState::default, |u| {
                        u.fft_size = sz;
                        u.peak_hold_bins.clear();
                    });
                    if let Some(cb) = &cb_s {
                        cb(sa, sz, tx);
                    }
                },
            ));
        }

        let mut win_row = row()
            .min_w(0.0)
            .flex_wrap()
            .gap(4.0)
            .items_center()
            .child(text(&loc.window_label).font(theme.font_tabular(10.0)).color(fg_mut));
        for w_fn in WindowFunction::ALL {
            let (st_w, sc_w, k_w, cb_w) = (
                store.clone(),
                scope.clone(),
                st_key.clone(),
                self.on_window_change.clone(),
            );
            win_row = win_row.child(signal_chip_btn(
                format!("{}-win-{}", self.key, w_fn.label()),
                w_fn.label(),
                window == w_fn,
                self.preset,
                theme,
                move |sa, tx| {
                    st_w.update(&sc_w, &k_w, SpectrumUiState::default, |u| {
                        u.window = w_fn;
                        u.peak_hold_bins.clear();
                    });
                    if let Some(cb) = &cb_w {
                        cb(sa, w_fn, tx);
                    }
                },
            ));
        }

        let mut right_opts = row().min_w(0.0).flex_wrap().gap(4.0).items_center();
        for (sc_val, lbl) in [
            (SpectrumScale::Linear, &loc.scale_linear),
            (SpectrumScale::Log10, &loc.scale_log),
        ] {
            let (st_sc, scp_sc, k_sc, cb_sc) = (
                store.clone(),
                scope.clone(),
                st_key.clone(),
                self.on_scale_change.clone(),
            );
            right_opts = right_opts.child(signal_chip_btn(
                format!("{}-scale-{sc_val:?}", self.key),
                lbl,
                scale == sc_val,
                self.preset,
                theme,
                move |sa, tx| {
                    st_sc.update(&scp_sc, &k_sc, SpectrumUiState::default, |u| u.scale = sc_val);
                    if let Some(cb) = &cb_sc {
                        cb(sa, sc_val, tx);
                    }
                },
            ));
        }
        let (st_pk, sc_pk, k_pk) = (store.clone(), scope.clone(), st_key.clone());
        right_opts = right_opts.child(signal_chip_btn(
            format!("{}-peak-toggle", self.key),
            &loc.peak_hold,
            peak_hold_on,
            self.preset,
            theme,
            move |_, _| {
                st_pk.update(&sc_pk, &k_pk, SpectrumUiState::default, |u| {
                    u.peak_hold_enabled = !u.peak_hold_enabled;
                });
            },
        ));
        let (st_cp, sc_cp, k_cp) = (store.clone(), scope.clone(), st_key.clone());
        let reset_bins = fft.mag_dbfs.clone();
        right_opts = right_opts.child(signal_chip_btn(
            format!("{}-peak-clear", self.key),
            &loc.clear_peak,
            false,
            self.preset,
            theme,
            move |_, _| {
                st_cp.update(&sc_cp, &k_cp, SpectrumUiState::default, |u| {
                    u.peak_hold_bins = reset_bins.clone();
                    u.hover_rev.bump();
                });
            },
        ));
        let (st_hm, sc_hm, k_hm) = (store.clone(), scope.clone(), st_key.clone());
        right_opts = right_opts.child(signal_chip_btn(
            format!("{}-harm-toggle", self.key),
            &loc.harmonics_label,
            show_harm,
            self.preset,
            theme,
            move |_, _| {
                st_hm.update(&sc_hm, &k_hm, SpectrumUiState::default, |u| {
                    u.show_harmonics = !u.show_harmonics;
                });
            },
        ));

        let controls = self.parts.apply_part(
            SpectrumPart::Controls,
            col()
                .w_full()
                .min_w(0.0)
                .gap(5.0)
                .child(ctrl_left.w_full())
                .child(win_row.w_full())
                .child(right_opts.w_full()),
            theme,
        );

        // Telemetry bar
        let telemetry = self.parts.apply_part(
            SpectrumPart::Telemetry,
            row()
                .w_full()
                .min_w(0.0)
                .flex_wrap()
                .gap(6.0)
                .items_center()
                .justify_between()
                .child(
                    row()
                        .grow(1.0)
                        .min_w(0.0)
                        .flex_wrap()
                        .gap(6.0)
                        .items_center()
                        .child(spec_stat_pill(
                            theme,
                            self.preset,
                            &loc.fund_label,
                            &format!("{} ({:.1} dB)", format_freq_compact(fft.fundamental_hz), fft.fundamental_dbfs),
                        ))
                        .child(spec_stat_pill(
                            theme,
                            self.preset,
                            &loc.thd_label,
                            &format!("{:.2}% ({:.1} dB)", fft.thd_pct, fft.thd_db),
                        ))
                        .child(spec_stat_pill(
                            theme,
                            self.preset,
                            &loc.snr_label,
                            &format!("{:.1} dB", fft.snr_db),
                        ))
                        .child(spec_stat_pill(
                            theme,
                            self.preset,
                            &loc.rbw_label,
                            &format!("{:.1} Hz", fft.rbw_hz),
                        )),
                )
                .child(
                    text("")
                        .min_w(0.0)
                        .shrink_by(1.0)
                        .font(theme.font_tabular(10.5))
                        .color(fg_pri)
                        .align(Align::End)
                        .truncate()
                        .live_text(&ui.hover_text),
                ),
            theme,
        );

        // Main GPU spectrum plot surface
        let surf_bg = if self.preset == PlotVisualPreset::InstrumentDark {
            hex(0x0B1016)
        } else {
            theme.color_bg_container
        };
        let freqs_draw = fft.freqs_hz.clone();
        let mags_draw = fft.mag_dbfs.clone();
        let peaks_draw = fft.top_peaks.clone();
        let harms_draw = fft.harmonics.clone();
        let hover_rev = ui.hover_rev.clone();
        let (st_hr, sc_hr, k_hr) = (store.clone(), scope.clone(), st_key.clone());

        let spectrum_canvas = canvas_with_live(&hover_rev, move |box_sz, _scale, mut shape| {
            let [w, h] = box_sz;
            shape = shape.view_box(w.max(1.0), h.max(1.0));
            let tf = PlotTransform::new(box_sz, vp);

            // Grid lines
            if x_scale == AxisScale::Log10 {
                for tick in generate_log10_ticks(x_range, &AxisUnit::FrequencyHz) {
                    let x = tick.norm * w;
                    shape = shape.segment(
                        [x, 0.0],
                        [x, h],
                        if tick.major { 0.95 } else { 0.7 },
                        LineCap::Butt,
                        if tick.major { grid_maj } else { grid_min },
                    );
                }
            } else {
                for i in 1..6 {
                    let x = (i as f32 / 6.0) * w;
                    shape = shape.segment([x, 0.0], [x, h], 0.9, LineCap::Butt, grid_min);
                }
            }
            for j in 1..5 {
                let y = (j as f32 / 5.0) * h;
                shape = shape.segment([0.0, y], [w, y], 0.9, LineCap::Butt, grid_maj);
            }

            // Build decimated screen polyline for spectrum
            let mut line_pts: Vec<[f32; 2]> = Vec::with_capacity(freqs_draw.len().min(640));
            for (f, db) in freqs_draw.iter().zip(&mags_draw) {
                if *f < x_min {
                    continue;
                }
                let px = tf.x_to_px(*f).clamp(0.0, w);
                let py = tf.y_to_px(f64::from(*db)).clamp(0.0, h);
                if let Some(last) = line_pts.last_mut()
                    && (px - last[0]).abs() < 0.75
                {
                    if py < last[1] {
                        last[1] = py;
                    }
                    continue;
                }
                line_pts.push([px, py]);
            }

            if line_pts.len() >= 2 {
                let mut area = Vec::with_capacity(line_pts.len() + 2);
                area.extend_from_slice(&line_pts);
                area.push([line_pts.last().unwrap()[0], h]);
                area.push([line_pts[0][0], h]);
                shape = shape
                    .fill(area, trace_col.alpha(0.18))
                    .stroke(line_pts, 1.55, trace_col);
            }

            // Peak-Hold envelope
            if !peak_bins.is_empty() {
                let mut pk_pts: Vec<[f32; 2]> = Vec::with_capacity(freqs_draw.len().min(480));
                for (f, db) in freqs_draw.iter().zip(&peak_bins) {
                    if *f < x_min {
                        continue;
                    }
                    let px = tf.x_to_px(*f).clamp(0.0, w);
                    let py = tf.y_to_px(f64::from(*db)).clamp(0.0, h);
                    if let Some(last) = pk_pts.last_mut()
                        && (px - last[0]).abs() < 1.0
                    {
                        if py < last[1] {
                            last[1] = py;
                        }
                        continue;
                    }
                    pk_pts.push([px, py]);
                }
                if pk_pts.len() >= 2 {
                    shape = shape.stroke(pk_pts, 1.15, peak_col.alpha(0.75));
                }
            }

            // Top-N peak diamonds
            for pk in &peaks_draw {
                if pk.freq_hz < x_min {
                    continue;
                }
                let px = tf.x_to_px(pk.freq_hz).clamp(2.0, w - 2.0);
                let py = tf.y_to_px(f64::from(pk.db_fs)).clamp(4.0, h - 4.0);
                shape = shape.fill(
                    vec![[px, py - 4.0], [px + 4.0, py], [px, py + 4.0], [px - 4.0, py]],
                    peak_col,
                );
            }

            // Harmonic H1..H5 vertical drop lines
            if show_harm {
                for hm in &harms_draw {
                    if hm.freq_hz < x_min {
                        continue;
                    }
                    let px = tf.x_to_px(hm.freq_hz).clamp(1.0, w - 1.0);
                    let py = tf.y_to_px(f64::from(hm.db_fs)).clamp(2.0, h - 2.0);
                    let hc = if hm.order == 1 { peak_col } else { harm_col };
                    shape = shape
                        .segment([px, py], [px, h], 1.0, LineCap::Butt, hc.alpha(0.42))
                        .rounded_rect([px - 3.0, py - 3.0, 6.0, 6.0], 3.0, hc);
                }
            }

            // Hover crosshair
            if let Some(cur) = st_hr.get::<SpectrumUiState>(&sc_hr, &k_hr)
                && let Some([hx, hy]) = cur.hover_px
                && hx >= 0.0
                && hx <= w
                && hy >= 0.0
                && hy <= h
            {
                let cross = if self.preset == PlotVisualPreset::InstrumentDark {
                    Color::WHITE.alpha(0.42)
                } else {
                    Color::BLACK.alpha(0.32)
                };
                shape = shape
                    .segment([hx, 0.0], [hx, h], 1.0, LineCap::Butt, cross)
                    .segment([0.0, hy], [w, hy], 1.0, LineCap::Butt, cross.alpha(0.55));
            }
            shape
        })
        .key(format!("{}-canvas", self.key))
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert()
        .transition(Transition::none());

        let (st_pm, sc_pm, k_pm, ht_pm, hr_pm) = (
            store.clone(),
            scope.clone(),
            st_key.clone(),
            ui.hover_text.clone(),
            ui.hover_rev.clone(),
        );
        let (st_hx, sc_hx, k_hx, ht_hx, hr_hx) = (
            store.clone(),
            scope.clone(),
            st_key.clone(),
            ui.hover_text.clone(),
            ui.hover_rev.clone(),
        );
        let surf = el()
            .key(format!("{}-surface", self.key))
            .role("region")
            .label("Spectrum analyzer plot".to_owned())
            .grow(1.0)
            .min_w(0.0)
            .h(self.height)
            .radius(theme.border_radius_sm)
            .fill(surf_bg)
            .border(1.0, panel_bdr)
            .clip_rounded(theme.border_radius_sm)
            .child(spectrum_canvas)
            .on_pointer_move_local_handler(rune::PointerHandler::from_erased(move |_, ev, tx| {
                if ev.w > 1.0 && ev.h > 1.0 && ev.x >= 0.0 && ev.x <= ev.w && ev.y >= 0.0 && ev.y <= ev.h {
                    let tf = PlotTransform::new([ev.w, ev.h], vp);
                    let f = tf.px_to_x(ev.x);
                    let db = tf.px_to_y(ev.y);
                    ht_pm.set(format!("{}  ·  {db:.1} dBFS", format_freq_compact(f)));
                    st_pm.update(&sc_pm, &k_pm, SpectrumUiState::default, |u| {
                        u.hover_px = Some([ev.x, ev.y]);
                    });
                    hr_pm.bump();
                }
                tx.live_only();
            }))
            .on_hover_change_any(move |inside, tx| {
                if !inside {
                    ht_hx.set("");
                    st_hx.update(&sc_hx, &k_hx, SpectrumUiState::default, |u| {
                        u.hover_px = None;
                    });
                    hr_hx.bump();
                }
                tx.live_only();
            });

        let tick_font = theme.font_tabular(10.0).lh(12.0);
        let y_axis = col()
            .w(52.0)
            .h(self.height)
            .shrink_by(0.0)
            .justify_between()
            .items_end()
            .children((0..5).map(|j| {
                let v = f64::from(self.max_db) - (j as f64 / 4.0) * f64::from(self.max_db - self.min_db);
                text(format!("{v:.0} dB")).font(tick_font).color(fg_mut)
            }));
        let plot_row = row().w_full().min_w(0.0).gap(6.0).child(y_axis).child(surf);

        let x_axis = row()
            .w_full()
            .min_w(0.0)
            .pl(58.0)
            .justify_between()
            .children((0..6).map(|i| {
                let u = i as f64 / 5.0;
                let v = x_range.denormalize(u, x_scale);
                text(format_axis_value(v, x_range.span(), &AxisUnit::FrequencyHz))
                    .font(tick_font)
                    .color(fg_mut)
            }));

        let plot_sec = self.parts.apply_part(
            SpectrumPart::Plot,
            col().w_full().min_w(0.0).gap(3.0).child(plot_row).child(x_axis),
            theme,
        );

        let mut root = col()
            .key(self.key)
            .w_full()
            .min_w(0.0)
            .padding(12.0)
            .gap(8.0)
            .radius(theme.border_radius_lg)
            .fill(panel_bg)
            .border(1.0, panel_bdr)
            .child(controls)
            .child(telemetry)
            .child(plot_sec);

        if show_harm && !fft.harmonics.is_empty() {
            let h_bar = row()
                .w_full()
                .min_w(0.0)
                .flex_wrap()
                .gap(6.0)
                .items_center()
                .children(fft.harmonics.iter().map(|hm| {
                    let bg = if self.preset == PlotVisualPreset::InstrumentDark {
                        hex(0x162230)
                    } else {
                        theme.color_fill_tertiary
                    };
                    let dot = if hm.order == 1 { peak_col } else { harm_col };
                    row()
                        .px(7.0)
                        .h(20.0)
                        .gap(5.0)
                        .shrink_by(0.0)
                        .radius(4.0)
                        .fill(bg)
                        .border(1.0, panel_bdr)
                        .center_y()
                        .child(el().w(6.0).h(6.0).radius(3.0).fill(dot))
                        .child(
                            text(format!(
                                "H{} {} · {:.1} dB",
                                hm.order,
                                format_freq_compact(hm.freq_hz),
                                hm.db_fs
                            ))
                            .font(theme.font_tabular(9.5))
                            .color(ensure_signal_aa_contrast(fg_pri, bg, 4.5)),
                        )
                }));
            root = root.child(self.parts.apply_part(SpectrumPart::Harmonics, h_bar, theme));
        }

        let root = self.parts.apply_part(SpectrumPart::Root, root, theme);
        self.parts.apply_root(root, theme)
    }
}

fn spec_stat_pill(theme: &AntTheme, preset: PlotVisualPreset, label: &str, value: &str) -> El {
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

fn quick_samples_hash(samples: &[f32]) -> u64 {
    let mut h = 0xCBF2_9CE4_8422_2325_u64 ^ samples.len() as u64;
    let step = (samples.len() / 64).max(1);
    for &s in samples.iter().step_by(step) {
        h ^= u64::from(s.to_bits());
        h = h.wrapping_mul(0x0100_0000_01B3);
    }
    h
}
