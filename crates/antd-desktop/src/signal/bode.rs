//! Linked dual-subplot [`BodePlot`] (Magnitude dB + Phase ° vs Log10 frequency `10 Hz .. 100 kHz`)
//! with automatic Gain Margin (`GM` dB) and Phase Margin (`PM` °) crossover detection, dashed
//! drop-lines, and zero-rebuild synchronized hover crosshairs.

use rune::{
    Align, Color, El, LineCap, LiveRev, LiveText, PointerHandler, Transition, canvas_with_live,
    col, el, row, text,
};

use antd_primitives::context::UiCtx;
use antd_primitives::plot::{
    AxisRange, AxisScale, AxisUnit, PlotTransform, PlotViewport, PlotVisualPreset,
    generate_log10_ticks,
};
use antd_primitives::primitives::PartModifiers;
use antd_tokens::types::hex;

use crate::locale::DesktopLocale;

use super::{
    ensure_signal_aa_contrast, format_freq_compact, instrument_border_color, instrument_panel_bg,
    instrument_text_muted, instrument_text_primary,
};

/// Semantic sub-parts exposed by [`BodePlot`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BodePlotPart {
    Root,
    Header,
    Magnitude,
    Phase,
}

/// One frequency response sample.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodePoint {
    pub freq_hz: f64,
    pub mag_db: f64,
    pub phase_deg: f64,
}

/// Automatically detected stability margins from an open-loop Bode response.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BodeMargins {
    pub gain_crossover_hz: Option<f64>,
    pub phase_margin_deg: Option<f64>,
    pub phase_crossover_hz: Option<f64>,
    pub gain_margin_db: Option<f64>,
}

/// Computes `PM` at `0 dB` gain crossover and `GM` at `-180°` phase crossover using log-frequency
/// linear interpolation.
pub fn compute_bode_margins(points: &[BodePoint]) -> BodeMargins {
    let mut out = BodeMargins::default();
    for w in points.windows(2) {
        let (a, b) = (w[0], w[1]);
        if a.freq_hz <= 0.0 || b.freq_hz <= 0.0 {
            continue;
        }
        let log_a = a.freq_hz.log10();
        let log_b = b.freq_hz.log10();
        // 0 dB gain crossover -> Phase Margin
        if out.gain_crossover_hz.is_none()
            && ((a.mag_db >= 0.0 && b.mag_db <= 0.0) || (a.mag_db <= 0.0 && b.mag_db >= 0.0))
            && (b.mag_db - a.mag_db).abs() > 1e-9
        {
            let t = ((0.0 - a.mag_db) / (b.mag_db - a.mag_db)).clamp(0.0, 1.0);
            let f_gc = 10.0_f64.powf(log_a + t * (log_b - log_a));
            let ph = a.phase_deg + t * (b.phase_deg - a.phase_deg);
            out.gain_crossover_hz = Some(f_gc);
            out.phase_margin_deg = Some(180.0 + ph);
        }
        // -180° phase crossover -> Gain Margin
        if out.phase_crossover_hz.is_none()
            && ((a.phase_deg >= -180.0 && b.phase_deg <= -180.0)
                || (a.phase_deg <= -180.0 && b.phase_deg >= -180.0))
            && (b.phase_deg - a.phase_deg).abs() > 1e-9
        {
            let t = ((-180.0 - a.phase_deg) / (b.phase_deg - a.phase_deg)).clamp(0.0, 1.0);
            let f_pc = 10.0_f64.powf(log_a + t * (log_b - log_a));
            let mag = a.mag_db + t * (b.mag_db - a.mag_db);
            out.phase_crossover_hz = Some(f_pc);
            out.gain_margin_db = Some(-mag);
        }
    }
    out
}

/// Generates a 3-pole open-loop control plant response (`10 Hz .. 100 kHz`) with clean `GM`/`PM`.
pub fn pid_loop_bode(gain: f64, f1_hz: f64, f2_hz: f64, f3_hz: f64, steps: usize) -> Vec<BodePoint> {
    let n = steps.max(32);
    let mut pts = Vec::with_capacity(n);
    for i in 0..n {
        let u = i as f64 / (n - 1) as f64;
        let f = 10.0_f64.powf(1.0 + u * 4.0); // 10 Hz .. 100 kHz
        let r1 = f / f1_hz.max(1.0);
        let r2 = f / f2_hz.max(1.0);
        let r3 = f / f3_hz.max(1.0);
        let mag = gain
            / ((1.0 + r1 * r1).sqrt() * (1.0 + r2 * r2).sqrt() * (1.0 + r3 * r3).sqrt()).max(1e-9);
        let mag_db = 20.0 * mag.max(1e-6).log10();
        let phase_deg = -(r1.atan() + r2.atan() + r3.atan()).to_degrees();
        pts.push(BodePoint {
            freq_hz: f,
            mag_db,
            phase_deg,
        });
    }
    pts
}

/// Generates a resonant 2nd-order RLC low-pass response (`10 Hz .. 100 kHz`).
pub fn second_order_rlc_bode(fc_hz: f64, q: f64, steps: usize) -> Vec<BodePoint> {
    let n = steps.max(32);
    let mut pts = Vec::with_capacity(n);
    for i in 0..n {
        let u = i as f64 / (n - 1) as f64;
        let f = 10.0_f64.powf(1.0 + u * 4.0);
        let r = f / fc_hz.max(1.0);
        let re = 1.0 - r * r;
        let im = r / q.max(0.1);
        let mag = 1.0 / (re * re + im * im).sqrt().max(1e-9);
        let mut phase = -(im.atan2(re)).to_degrees();
        if phase > 0.0 {
            phase -= 180.0;
        }
        pts.push(BodePoint {
            freq_hz: f,
            mag_db: 20.0 * mag.max(1e-6).log10(),
            phase_deg: phase,
        });
    }
    pts
}

#[derive(Clone, Debug)]
struct BodeHoverState {
    hover_f_hz: Option<f64>,
    points_sig: u64,
    rev: LiveRev,
    readout: LiveText,
}

impl Default for BodeHoverState {
    fn default() -> Self {
        Self {
            hover_f_hz: None,
            points_sig: 0,
            rev: LiveRev::new(),
            readout: LiveText::new("—"),
        }
    }
}

/// Linked dual-subplot Bode diagram with automatic `GM`/`PM` detection.
pub struct BodePlot {
    key: String,
    points: Vec<BodePoint>,
    preset: PlotVisualPreset,
    mag_height: f32,
    phase_height: f32,
    parts: PartModifiers<BodePlotPart>,
}

impl BodePlot {
    pub fn new(key: impl Into<String>, points: Vec<BodePoint>) -> Self {
        Self {
            key: key.into(),
            points,
            preset: PlotVisualPreset::InstrumentDark,
            mag_height: 150.0,
            phase_height: 140.0,
            parts: PartModifiers::new(),
        }
    }

    pub fn preset(mut self, preset: PlotVisualPreset) -> Self {
        self.preset = preset;
        self
    }

    pub fn heights(mut self, mag_h: f32, phase_h: f32) -> Self {
        self.mag_height = mag_h.max(96.0);
        self.phase_height = phase_h.max(96.0);
        self
    }

    pub fn parts(mut self, parts: PartModifiers<BodePlotPart>) -> Self {
        self.parts.extend_from(parts);
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().signal;
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let hv_key = format!("{}::bode_hv", self.key);
        let hv = store.get_or_insert_with(&scope, &hv_key, BodeHoverState::default);
        let mut pts_sig = 0xCBF2_9CE4_8422_2325_u64 ^ self.points.len() as u64;
        let step = (self.points.len() / 24).max(1);
        for p in self.points.iter().step_by(step) {
            pts_sig ^= p.mag_db.to_bits() ^ p.phase_deg.to_bits().rotate_left(17);
            pts_sig = pts_sig.wrapping_mul(0x0100_0000_01B3);
        }
        if hv.points_sig != pts_sig {
            store.update(&scope, &hv_key, BodeHoverState::default, |u| u.points_sig = pts_sig);
            hv.rev.bump();
        }

        let margins = compute_bode_margins(&self.points);
        let is_stable = margins.gain_margin_db.is_none_or(|g| g > 0.0)
            && margins.phase_margin_deg.is_none_or(|p| p > 0.0);

        let f_min = self.points.first().map_or(10.0, |p| p.freq_hz.max(1.0));
        let f_max = self.points.last().map_or(100_000.0, |p| p.freq_hz.max(f_min * 10.0));
        let x_range = AxisRange::new(f_min, f_max);

        let mag_min = self.points.iter().map(|p| p.mag_db).fold(f64::INFINITY, f64::min).min(-20.0);
        let mag_max = self.points.iter().map(|p| p.mag_db).fold(f64::NEG_INFINITY, f64::max).max(10.0);
        let mag_range = AxisRange::new((mag_min / 10.0).floor() * 10.0 - 5.0, (mag_max / 10.0).ceil() * 10.0 + 5.0);

        let ph_min = self.points.iter().map(|p| p.phase_deg).fold(f64::INFINITY, f64::min).min(-210.0);
        let ph_max = self.points.iter().map(|p| p.phase_deg).fold(f64::NEG_INFINITY, f64::max).max(0.0);
        let ph_range = AxisRange::new((ph_min / 45.0).floor() * 45.0, (ph_max / 45.0).ceil() * 45.0);

        let panel_bg = instrument_panel_bg(theme, self.preset);
        let panel_bdr = instrument_border_color(theme, self.preset);
        let fg_pri = instrument_text_primary(theme, self.preset);
        let fg_mut = instrument_text_muted(theme, self.preset);
        let surf_bg = if self.preset == PlotVisualPreset::InstrumentDark {
            hex(0x0B1016)
        } else {
            theme.color_bg_container
        };
        let mag_col = if self.preset == PlotVisualPreset::InstrumentDark {
            hex(0x36CFC9)
        } else {
            theme.primary.base
        };
        let ph_col = if self.preset == PlotVisualPreset::InstrumentDark {
            hex(0xFFA940)
        } else {
            hex(0xD46B08)
        };
        let gm_col = hex(0xFF4D8D);
        let pm_col = hex(0x73D13D);
        let grid_maj = if self.preset == PlotVisualPreset::InstrumentDark {
            hex(0x3A4F63).alpha(0.45)
        } else {
            Color::BLACK.alpha(0.09)
        };
        let grid_min = if self.preset == PlotVisualPreset::InstrumentDark {
            hex(0x283847).alpha(0.28)
        } else {
            Color::BLACK.alpha(0.04)
        };

        let gm_txt = margins
            .gain_margin_db
            .map_or_else(|| "∞".into(), |g| format!("{g:.1} dB"));
        let pm_txt = margins
            .phase_margin_deg
            .map_or_else(|| "—".into(), |p| format!("{p:.1}°"));
        let (st_bg, st_fg) = if is_stable {
            (hex(0x163826), hex(0x73D13D))
        } else {
            (hex(0x471B1E), hex(0xFF7875))
        };

        let header = self.parts.apply_part(
            BodePlotPart::Header,
            row()
                .w_full()
                .min_w(0.0)
                .flex_wrap()
                .gap(8.0)
                .items_center()
                .justify_between()
                .child(
                    row()
                        .flex_wrap()
                        .gap(6.0)
                        .items_center()
                        .child(bode_pill(theme, self.preset, &loc.gain_margin, &gm_txt, gm_col))
                        .child(bode_pill(theme, self.preset, &loc.phase_margin, &pm_txt, pm_col))
                        .child(
                            el().px(7.0)
                                .h(22.0)
                                .radius(4.0)
                                .fill(st_bg)
                                .center()
                                .child(
                                    text(if is_stable { &loc.stable } else { &loc.unstable })
                                        .font(theme.font_tabular(9.5))
                                        .color(ensure_signal_aa_contrast(st_fg, st_bg, 4.5)),
                                ),
                        ),
                )
                .child(
                    text("")
                        .w(210.0)
                        .shrink_by(0.0)
                        .font(theme.font_tabular(10.0))
                        .color(fg_pri)
                        .align(Align::End)
                        .truncate()
                        .live_text(&hv.readout),
                ),
            theme,
        );

        let build_subplot = |sub_key: String,
                             is_mag: bool,
                             y_range: AxisRange,
                             height: f32,
                             ref_val: f64,
                             trace_col: Color,
                             title: &str|
         -> El {
            let pts_d = self.points.clone();
            let pts_mv = self.points.clone();
            let vp = PlotViewport::new(x_range, y_range).x_scale(AxisScale::Log10);
            let (st_p, sc_p, k_p) = (store.clone(), scope.clone(), hv_key.clone());
            let (st_m, sc_m, k_m, r_m, rev_m) = (
                store.clone(),
                scope.clone(),
                hv_key.clone(),
                hv.readout.clone(),
                hv.rev.clone(),
            );
            let (st_x, sc_x, k_x, r_x, rev_x) = (
                store.clone(),
                scope.clone(),
                hv_key.clone(),
                hv.readout.clone(),
                hv.rev.clone(),
            );

            let canvas = canvas_with_live(&hv.rev, move |box_sz, _scale, mut shape| {
                let [w, h] = box_sz;
                shape = shape.view_box(w.max(1.0), h.max(1.0));
                let tf = PlotTransform::new(box_sz, vp);

                for tick in generate_log10_ticks(x_range, &AxisUnit::FrequencyHz) {
                    let x = tick.norm * w;
                    shape = shape.segment(
                        [x, 0.0],
                        [x, h],
                        if tick.major { 0.9 } else { 0.65 },
                        LineCap::Butt,
                        if tick.major { grid_maj } else { grid_min },
                    );
                }
                for j in 1..4 {
                    let y = (j as f32 / 4.0) * h;
                    shape = shape.segment([0.0, y], [w, y], 0.8, LineCap::Butt, grid_min);
                }

                // Reference horizontal line (0 dB or -180°)
                let ry = tf.y_to_px(ref_val).clamp(0.0, h);
                let mut rx = 0.0_f32;
                while rx < w {
                    shape = shape.segment(
                        [rx, ry],
                        [(rx + 6.0).min(w), ry],
                        1.0,
                        LineCap::Butt,
                        trace_col.alpha(0.45),
                    );
                    rx += 10.0;
                }

                // Vertical crossover guides + margin highlight bar
                if let Some(fgc) = margins.gain_crossover_hz {
                    let x = tf.x_to_px(fgc).clamp(0.0, w);
                    shape = shape.segment([x, 0.0], [x, h], 1.1, LineCap::Butt, pm_col.alpha(0.65));
                    if !is_mag && let Some(pm) = margins.phase_margin_deg {
                        let yp = tf.y_to_px(pm - 180.0).clamp(0.0, h);
                        let yr = tf.y_to_px(-180.0).clamp(0.0, h);
                        shape = shape
                            .segment([x, yp], [x, yr], 3.0, LineCap::Butt, pm_col)
                            .rounded_rect([x - 3.5, yp - 3.5, 7.0, 7.0], 3.5, pm_col);
                    } else if is_mag {
                        shape = shape.rounded_rect([x - 3.5, ry - 3.5, 7.0, 7.0], 3.5, pm_col);
                    }
                }
                if let Some(fpc) = margins.phase_crossover_hz {
                    let x = tf.x_to_px(fpc).clamp(0.0, w);
                    shape = shape.segment([x, 0.0], [x, h], 1.1, LineCap::Butt, gm_col.alpha(0.65));
                    if is_mag && let Some(gm) = margins.gain_margin_db {
                        let ym = tf.y_to_px(-gm).clamp(0.0, h);
                        shape = shape
                            .segment([x, ym], [x, ry], 3.0, LineCap::Butt, gm_col)
                            .rounded_rect([x - 3.5, ym - 3.5, 7.0, 7.0], 3.5, gm_col);
                    } else if !is_mag {
                        shape = shape.rounded_rect([x - 3.5, ry - 3.5, 7.0, 7.0], 3.5, gm_col);
                    }
                }

                // Main curve
                let poly: Vec<[f32; 2]> = pts_d
                    .iter()
                    .map(|p| {
                        let yv = if is_mag { p.mag_db } else { p.phase_deg };
                        [tf.x_to_px(p.freq_hz).clamp(0.0, w), tf.y_to_px(yv).clamp(0.0, h)]
                    })
                    .collect();
                if poly.len() >= 2 {
                    shape = shape.stroke(poly, 1.85, trace_col);
                }

                // Linked hover hairline
                if let Some(cur) = st_p.get::<BodeHoverState>(&sc_p, &k_p)
                    && let Some(hf) = cur.hover_f_hz
                {
                    let hx = tf.x_to_px(hf).clamp(0.0, w);
                    shape = shape.segment([hx, 0.0], [hx, h], 1.1, LineCap::Butt, Color::WHITE.alpha(0.55));
                }
                shape
            })
            .key(format!("{sub_key}-cv"))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert()
            .transition(Transition::none());

            let surf = el()
                .key(format!("{sub_key}-surf"))
                .role("region")
                .label(title.to_owned())
                .grow(1.0)
                .min_w(0.0)
                .h(height)
                .radius(theme.border_radius_sm)
                .fill(surf_bg)
                .border(1.0, panel_bdr)
                .clip_rounded(theme.border_radius_sm)
                .child(canvas)
                .on_pointer_move_local_handler(PointerHandler::from_erased(move |_, ev, tx| {
                    if ev.w > 1.0 && ev.x >= 0.0 && ev.x <= ev.w {
                        let tf = PlotTransform::new([ev.w, ev.h], vp);
                        let f = tf.px_to_x(ev.x);
                        let near = pts_mv.iter().min_by(|a, b| {
                            (a.freq_hz.log10() - f.log10())
                                .abs()
                                .total_cmp(&(b.freq_hz.log10() - f.log10()).abs())
                        });
                        if let Some(pt) = near {
                            r_m.set(format!(
                                "{} · {:.1} dB · {:.1}°",
                                format_freq_compact(pt.freq_hz),
                                pt.mag_db,
                                pt.phase_deg
                            ));
                        }
                        st_m.update(&sc_m, &k_m, BodeHoverState::default, |u| u.hover_f_hz = Some(f));
                        rev_m.bump();
                    }
                    tx.live_only();
                }))
                .on_hover_change_any(move |inside, tx| {
                    if !inside {
                        r_x.set("—");
                        st_x.update(&sc_x, &k_x, BodeHoverState::default, |u| u.hover_f_hz = None);
                        rev_x.bump();
                    }
                    tx.live_only();
                });

            let tick_font = theme.font_tabular(9.5).lh(12.0);
            let y_axis = col()
                .w(48.0)
                .h(height)
                .shrink_by(0.0)
                .justify_between()
                .items_end()
                .children((0..5).map(|j| {
                    let v = y_range.max - (j as f64 / 4.0) * y_range.span();
                    let s = if is_mag {
                        format!("{v:.0}dB")
                    } else {
                        format!("{v:.0}°")
                    };
                    text(s).font(tick_font).color(fg_mut)
                }));

            col()
                .w_full()
                .min_w(0.0)
                .gap(3.0)
                .child(
                    text(title)
                        .font(theme.font_tabular(10.0))
                        .color(fg_mut)
                        .pl(54.0),
                )
                .child(row().w_full().min_w(0.0).gap(6.0).child(y_axis).child(surf))
        };

        let mag_sec = self.parts.apply_part(
            BodePlotPart::Magnitude,
            build_subplot(
                format!("{}-mag", self.key),
                true,
                mag_range,
                self.mag_height,
                0.0,
                mag_col,
                &loc.magnitude_db,
            ),
            theme,
        );
        let phase_sec = self.parts.apply_part(
            BodePlotPart::Phase,
            build_subplot(
                format!("{}-phase", self.key),
                false,
                ph_range,
                self.phase_height,
                -180.0,
                ph_col,
                &loc.phase_deg,
            ),
            theme,
        );

        let x_axis = row()
            .w_full()
            .min_w(0.0)
            .pl(54.0)
            .justify_between()
            .children((0..5).map(|i| {
                let u = i as f64 / 4.0;
                let f = x_range.denormalize(u, AxisScale::Log10);
                text(format_freq_compact(f))
                    .font(theme.font_tabular(9.5))
                    .color(fg_mut)
            }));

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
            .child(mag_sec)
            .child(phase_sec)
            .child(x_axis);
        let root = self.parts.apply_part(BodePlotPart::Root, root, theme);
        self.parts.apply_root(root, theme)
    }
}

fn bode_pill(
    theme: &antd_tokens::theme::AntTheme,
    preset: PlotVisualPreset,
    label: &str,
    value: &str,
    dot: Color,
) -> El {
    let bg = if preset == PlotVisualPreset::InstrumentDark {
        hex(0x162230)
    } else {
        theme.color_fill_tertiary
    };
    let bdr = instrument_border_color(theme, preset);
    row()
        .px(7.0)
        .h(22.0)
        .gap(5.0)
        .shrink_by(0.0)
        .radius(4.0)
        .fill(bg)
        .border(1.0, bdr)
        .center_y()
        .child(el().w(6.0).h(6.0).radius(3.0).fill(dot))
        .child(
            text(format!("{label} {value}"))
                .font(theme.font_tabular(10.0))
                .color(ensure_signal_aa_contrast(
                    if preset == PlotVisualPreset::InstrumentDark {
                        hex(0xE6EEF5)
                    } else {
                        theme.color_text
                    },
                    bg,
                    4.5,
                )),
        )
}
