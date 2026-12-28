//! [`Spectrogram`] (alias [`WaterfallPlot`]): GPU-accelerated 2D time-frequency heatmap via
//! `rune::Pixels` (`ImageFilter::Linear`) with:
//! - 5 scientific colormaps (`Viridis`, `Magma`, `Inferno`, `Plasma`, `Turbo`)
//! - Right-side 256-step dB gradient colorbar
//! - Zero-rebuild interactive hover crosshair reporting `t` / `f` / `dBFS`
//! - Dynamic range floor toggle (`-80 / -100 / -120 dBFS`)
//! - Zero `thread_local!` caches (texture cache lives inside `cx.store()`), strict **`0 FPS` idle**.

use std::rc::Rc;

use rune::{
    Align, Color, El, ImageFilter, LineCap, LiveRev, LiveText, Pixels, PointerHandler, StateAccess,
    Transition, Tx, canvas_with_live, col, el, row, text,
};

use antd_primitives::context::UiCtx;
use antd_primitives::plot::PlotVisualPreset;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::types::hex;

use crate::locale::DesktopLocale;

use super::dsp::{
    ScientificColormap, SpectrogramData, WindowFunction, build_colorbar_pixels, compute_stft,
};
use super::{
    format_freq_compact, format_time_compact, instrument_border_color, instrument_panel_bg,
    instrument_text_muted, instrument_text_primary, signal_chip_btn,
};

/// Alias for [`Spectrogram`].
pub type WaterfallPlot = Spectrogram;

/// Semantic sub-parts exposed by [`Spectrogram`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SpectrogramPart {
    Root,
    Controls,
    Plot,
    Colorbar,
}

#[derive(Clone)]
struct SpectrogramUiState {
    colormap: ScientificColormap,
    min_db: f32,
    hover_px: Option<[f32; 2]>,
    hover_text: LiveText,
    hover_rev: LiveRev,
    cached_sig: (u64, ScientificColormap, i32, i32),
    cached_heatmap: Option<Pixels>,
    cached_bar_map: Option<ScientificColormap>,
    cached_bar: Option<Pixels>,
}

impl Default for SpectrogramUiState {
    fn default() -> Self {
        Self {
            colormap: ScientificColormap::Viridis,
            min_db: -100.0,
            hover_px: None,
            hover_text: LiveText::new(""),
            hover_rev: LiveRev::new(),
            cached_sig: (0, ScientificColormap::Viridis, -100, 0),
            cached_heatmap: None,
            cached_bar_map: None,
            cached_bar: None,
        }
    }
}

pub type SpectrogramColormapFn = Rc<dyn Fn(StateAccess<'_>, ScientificColormap, &mut Tx)>;

/// 2D GPU time-frequency spectrogram / waterfall heatmap with scientific colormaps & colorbar.
pub struct Spectrogram {
    key: String,
    data: SpectrogramData,
    colormap: Option<ScientificColormap>,
    min_db: Option<f32>,
    max_db: f32,
    height: f32,
    show_controls: bool,
    preset: PlotVisualPreset,
    on_colormap_change: Option<SpectrogramColormapFn>,
    parts: PartModifiers<SpectrogramPart>,
}

impl Spectrogram {
    /// Creates a spectrogram directly from a precomputed [`SpectrogramData`] STFT matrix.
    pub fn from_data(key: impl Into<String>, data: SpectrogramData) -> Self {
        Self {
            key: key.into(),
            max_db: data.max_db,
            data,
            colormap: None,
            min_db: None,
            height: 210.0,
            show_controls: true,
            preset: PlotVisualPreset::InstrumentDark,
            on_colormap_change: None,
            parts: PartModifiers::new(),
        }
    }

    /// Computes an STFT spectrogram from raw mono time-domain samples.
    pub fn from_samples(key: impl Into<String>, samples: &[f32], sample_rate: f64) -> Self {
        let data = compute_stft(samples, sample_rate, 256, 64, WindowFunction::Hann, -100.0, 0.0);
        Self::from_data(key, data)
    }

    pub fn colormap(mut self, colormap: ScientificColormap) -> Self {
        self.colormap = Some(colormap);
        self
    }

    pub fn min_db(mut self, min_db: f32) -> Self {
        self.min_db = Some(min_db);
        self
    }

    pub fn max_db(mut self, max_db: f32) -> Self {
        self.max_db = max_db;
        self
    }

    pub fn height(mut self, h: f32) -> Self {
        self.height = h.max(120.0);
        self
    }

    pub fn show_controls(mut self, show: bool) -> Self {
        self.show_controls = show;
        self
    }

    pub fn preset(mut self, preset: PlotVisualPreset) -> Self {
        self.preset = preset;
        self
    }

    pub fn on_colormap_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, ScientificColormap, &mut Tx) + 'static,
    ) -> Self {
        self.on_colormap_change = Some(Rc::new(move |sa, cm, tx| {
            if let Some(s) = sa.cast::<S>() {
                f(s, cm, tx);
            }
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<SpectrogramPart>) -> Self {
        self.parts.extend_from(parts);
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().signal;
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let st_key = format!("{}::stft_ui", self.key);
        let mut ui = store.get_or_insert_with(&scope, &st_key, SpectrogramUiState::default);

        let colormap = self.colormap.unwrap_or(ui.colormap);
        let min_db = self.min_db.unwrap_or(ui.min_db).min(self.max_db - 10.0);
        let max_db = self.max_db;

        let want_sig = (
            self.data.fingerprint,
            colormap,
            min_db.round() as i32,
            max_db.round() as i32,
        );
        if ui.cached_sig != want_sig || ui.cached_heatmap.is_none() {
            ui.cached_heatmap = Some(self.data.to_rgba_pixels(colormap, min_db, max_db));
            ui.cached_sig = want_sig;
            store.set(&scope, &st_key, ui.clone());
        }
        if ui.cached_bar_map != Some(colormap) || ui.cached_bar.is_none() {
            ui.cached_bar = Some(build_colorbar_pixels(colormap));
            ui.cached_bar_map = Some(colormap);
            store.set(&scope, &st_key, ui.clone());
        }
        let heatmap_px = ui.cached_heatmap.clone().expect("cached heatmap");
        let bar_px = ui.cached_bar.clone().expect("cached colorbar");

        let panel_bg = instrument_panel_bg(theme, self.preset);
        let panel_bdr = instrument_border_color(theme, self.preset);
        let fg_pri = instrument_text_primary(theme, self.preset);
        let fg_mut = instrument_text_muted(theme, self.preset);

        let mut root = col()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .padding(12.0)
            .gap(8.0)
            .radius(theme.border_radius_lg)
            .fill(panel_bg)
            .border(1.0, panel_bdr);

        if self.show_controls {
            let mut cm_row = row().min_w(0.0).flex_wrap().gap(4.0).items_center().child(
                text(&loc.colormap_label)
                    .font(theme.font_tabular(10.0))
                    .color(fg_mut),
            );
            for cm in ScientificColormap::ALL {
                let (st_c, sc_c, k_c, cb_c) = (
                    store.clone(),
                    scope.clone(),
                    st_key.clone(),
                    self.on_colormap_change.clone(),
                );
                cm_row = cm_row.child(signal_chip_btn(
                    format!("{}-cm-{}", self.key, cm.label()),
                    cm.label(),
                    colormap == cm,
                    self.preset,
                    theme,
                    move |sa, tx| {
                        st_c.update(&sc_c, &k_c, SpectrogramUiState::default, |u| u.colormap = cm);
                        if let Some(cb) = &cb_c {
                            cb(sa, cm, tx);
                        }
                    },
                ));
            }
            let mut floor_row = row().min_w(0.0).flex_wrap().gap(4.0).items_center().child(
                text(&loc.floor_label)
                    .font(theme.font_tabular(10.0))
                    .color(fg_mut),
            );
            for fl in [-80.0_f32, -100.0, -120.0] {
                let (st_f, sc_f, k_f) = (store.clone(), scope.clone(), st_key.clone());
                floor_row = floor_row.child(signal_chip_btn(
                    format!("{}-floor-{}", self.key, fl.abs() as i32),
                    format!("{fl:.0}dB"),
                    (min_db - fl).abs() < 1.0,
                    self.preset,
                    theme,
                    move |_, _| {
                        st_f.update(&sc_f, &k_f, SpectrogramUiState::default, |u| u.min_db = fl);
                    },
                ));
            }
            let controls = col()
                .w_full()
                .min_w(0.0)
                .gap(5.0)
                .child(cm_row.w_full())
                .child(
                    row()
                        .w_full()
                        .min_w(0.0)
                        .flex_wrap()
                        .gap(6.0)
                        .items_center()
                        .justify_between()
                        .child(floor_row)
                        .child(
                            text("")
                                .key(format!("{}-readout", self.key))
                                .min_w(0.0)
                                .shrink_by(1.0)
                                .font(theme.font_tabular(10.5))
                                .color(fg_pri)
                                .align(Align::End)
                                .truncate()
                                .live_text(&ui.hover_text),
                        ),
                );
            root = root.child(self.parts.apply_part(SpectrogramPart::Controls, controls, theme));
        }

        let hover_rev = ui.hover_rev.clone();
        let (st_ov, sc_ov, k_ov) = (store.clone(), scope.clone(), st_key.clone());
        let overlay = canvas_with_live(&hover_rev, move |box_sz, _scale, mut shape| {
            let [w, h] = box_sz;
            shape = shape.view_box(w.max(1.0), h.max(1.0));
            for i in 1..6 {
                let x = (i as f32 / 6.0) * w;
                shape = shape.segment([x, 0.0], [x, h], 0.75, LineCap::Butt, Color::WHITE.alpha(0.14));
            }
            for j in 1..5 {
                let y = (j as f32 / 5.0) * h;
                shape = shape.segment([0.0, y], [w, y], 0.75, LineCap::Butt, Color::WHITE.alpha(0.14));
            }
            if let Some(cur) = st_ov.get::<SpectrogramUiState>(&sc_ov, &k_ov)
                && let Some([hx, hy]) = cur.hover_px
                && hx >= 0.0
                && hx <= w
                && hy >= 0.0
                && hy <= h
            {
                shape = shape
                    .segment([hx, 0.0], [hx, h], 1.15, LineCap::Butt, Color::WHITE.alpha(0.75))
                    .segment([0.0, hy], [w, hy], 1.15, LineCap::Butt, Color::WHITE.alpha(0.75))
                    .rounded_rect([hx - 3.5, hy - 3.5, 7.0, 7.0], 3.5, Color::WHITE);
            }
            shape
        })
        .key(format!("{}-overlay", self.key))
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert()
        .transition(Transition::none());

        let data_mv = self.data.clone();
        let (st_mv, sc_mv, k_mv, ht_mv, hr_mv) = (
            store.clone(),
            scope.clone(),
            st_key.clone(),
            ui.hover_text.clone(),
            ui.hover_rev.clone(),
        );
        let (st_ex, sc_ex, k_ex, ht_ex, hr_ex) = (
            store.clone(),
            scope.clone(),
            st_key.clone(),
            ui.hover_text.clone(),
            ui.hover_rev.clone(),
        );

        let heatmap_el = el()
            .key(format!("{}-surface", self.key))
            .role("region")
            .label("Spectrogram heatmap".to_owned())
            .grow(1.0)
            .min_w(0.0)
            .h(self.height)
            .radius(theme.border_radius_sm)
            .fill(hex(0x0B1016))
            .border(1.0, panel_bdr)
            .clip_rounded(theme.border_radius_sm)
            .child(
                el().key(format!("{}-px", self.key))
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .pixels(&heatmap_px)
                    .image_filter(ImageFilter::Linear)
                    .inert(),
            )
            .child(overlay)
            .on_pointer_move_local_handler(PointerHandler::from_erased(move |_, ev, tx| {
                if ev.w > 1.0 && ev.h > 1.0 && ev.x >= 0.0 && ev.x <= ev.w && ev.y >= 0.0 && ev.y <= ev.h {
                    let tn = (f64::from(ev.x) / f64::from(ev.w)).clamp(0.0, 1.0);
                    let fn_ = (1.0 - f64::from(ev.y) / f64::from(ev.h)).clamp(0.0, 1.0);
                    let db = data_mv.sample_db(tn, fn_);
                    ht_mv.set(format!(
                        "{} · {} · {db:.1} dBFS",
                        format_time_compact(tn * data_mv.duration_secs),
                        format_freq_compact(fn_ * data_mv.nyquist_hz)
                    ));
                    st_mv.update(&sc_mv, &k_mv, SpectrogramUiState::default, |u| {
                        u.hover_px = Some([ev.x, ev.y]);
                    });
                    hr_mv.bump();
                }
                tx.live_only();
            }))
            .on_hover_change_any(move |inside, tx| {
                if !inside {
                    ht_ex.set("");
                    st_ex.update(&sc_ex, &k_ex, SpectrogramUiState::default, |u| {
                        u.hover_px = None;
                    });
                    hr_ex.bump();
                }
                tx.live_only();
            });

        let tick_font = theme.font_tabular(10.0).lh(12.0);
        let y_axis = col()
            .w(56.0)
            .h(self.height)
            .shrink_by(0.0)
            .justify_between()
            .items_end()
            .children((0..5).map(|j| {
                let f = (1.0 - j as f64 / 4.0) * self.data.nyquist_hz;
                text(format_freq_compact(f)).font(tick_font).color(fg_mut)
            }));

        let colorbar = self.parts.apply_part(
            SpectrogramPart::Colorbar,
            row()
                .h(self.height)
                .gap(4.0)
                .shrink_by(0.0)
                .child(
                    el().key(format!("{}-cbar-px", self.key))
                        .w(14.0)
                        .h(self.height)
                        .radius(3.0)
                        .border(1.0, panel_bdr)
                        .clip_rounded(3.0)
                        .pixels(&bar_px)
                        .image_filter(ImageFilter::Linear),
                )
                .child(
                    col()
                        .w(38.0)
                        .h(self.height)
                        .justify_between()
                        .items_start()
                        .children((0..5).map(|j| {
                            let db = max_db - (j as f32 / 4.0) * (max_db - min_db);
                            text(format!("{db:.0}")).font(tick_font).color(fg_mut)
                        })),
                ),
            theme,
        );

        let plot_row = row()
            .w_full()
            .min_w(0.0)
            .gap(6.0)
            .child(y_axis)
            .child(heatmap_el)
            .child(colorbar);

        let x_axis = row()
            .w_full()
            .min_w(0.0)
            .pl(56.0)
            .pr(56.0)
            .justify_between()
            .children((0..5).map(|i| {
                let t = (i as f64 / 4.0) * self.data.duration_secs;
                text(format_time_compact(t)).font(tick_font).color(fg_mut)
            }));

        root = root.child(self.parts.apply_part(
            SpectrogramPart::Plot,
            col().w_full().min_w(0.0).gap(3.0).child(plot_row).child(x_axis),
            theme,
        ));
        let root = self.parts.apply_part(SpectrogramPart::Root, root, theme);
        self.parts.apply_root(root, theme)
    }
}
