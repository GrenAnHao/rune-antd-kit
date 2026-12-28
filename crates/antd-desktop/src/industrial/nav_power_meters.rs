//! Navigation, aviation, and power-grid instrumentation meters:
//! - [`CompassHeading`] (360° rotating compass rose, fixed lubber line, draggable heading bug)
//! - [`AttitudeIndicator`] (artificial horizon / ADI with sky/earth gradient, pitch ladder & bank scale)
//! - [`Synchroscope`] (generator paralleling phase meter with `SLOW ← 12-o'clock → FAST` & sync lamp)
//! - [`AnalogMultimeter`] (curved multi-range V/A/Ω dial, anti-parallax mirror band & range knob)
//!
//! All widgets strictly idle at `0 FPS` and reuse prewarmed `build_circular_arc_ctx`.

use std::f32::consts::TAU;
use std::rc::Rc;

use antd_primitives::circular_arc::{ArcCap, CircularArcSpec, build_circular_arc_ctx};
use antd_primitives::context::UiCtx;
use antd_primitives::primitives::{ConcentricRing, PartModifiers};
use antd_tokens::alpha_over;
use antd_tokens::types::hex;
use rune::{
    Color, Cursor, Drag, DragHandler, El, Key, KeyHandler, LineCap, Phase, Shape, StateAccess,
    TextStyle, Tx, col, el, row, text,
};

use super::{
    ensure_industrial_aa_contrast, format_eng_value, is_activate_key, panel_surface,
    recessed_surface,
};
use crate::locale::DesktopLocale;

fn wrap_360(deg: f64) -> f64 {
    deg.rem_euclid(360.0)
}

fn wrap_180(deg: f64) -> f64 {
    let mut d = deg.rem_euclid(360.0);
    if d > 180.0 {
        d -= 360.0;
    }
    d
}

// ─────────────────────────────────────────────────────────────────────────────
// CompassHeading (360° rose + fixed lubber line + draggable heading bug)
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, Default)]
struct CompassUiState {
    bug_deg: Option<f64>,
}

/// Semantic sub-parts exposed by [`CompassHeading`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CompassHeadingPart {
    Root,
    Dial,
    Readout,
}

pub type HeadingBugChangeFn = Rc<dyn Fn(StateAccess<'_>, f64, &mut Tx)>;

/// 360° rotating compass rose with fixed amber lubber line and draggable target heading bug.
pub struct CompassHeading {
    key: String,
    heading_deg: f64,
    heading_bug: Option<f64>,
    default_heading_bug: f64,
    size: f32,
    label: Option<String>,
    on_bug_change: Option<HeadingBugChangeFn>,
    parts: PartModifiers<CompassHeadingPart>,
}

impl CompassHeading {
    pub fn new(key: impl Into<String>, heading_deg: f64) -> Self {
        Self {
            key: key.into(),
            heading_deg: wrap_360(heading_deg),
            heading_bug: None,
            default_heading_bug: 90.0,
            size: 184.0,
            label: None,
            on_bug_change: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn heading_bug(mut self, deg: f64) -> Self {
        self.heading_bug = Some(wrap_360(deg));
        self
    }

    pub fn default_heading_bug(mut self, deg: f64) -> Self {
        self.default_heading_bug = wrap_360(deg);
        self
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size.clamp(124.0, 320.0);
        self
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn on_bug_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, f64, &mut Tx) + 'static,
    ) -> Self {
        self.on_bug_change = Some(Rc::new(move |sa, v, tx| f(sa.downcast::<S>(), v, tx)));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<CompassHeadingPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().industrial;
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let bg = panel_surface(theme);
        let dial_bg = if theme.dark { hex(0x0F1720) } else { hex(0x19232E) };

        let ui = store
            .get::<CompassUiState>(&scope, &self.key)
            .unwrap_or_default();
        let is_ctrl = self.heading_bug.is_some();
        let hdg = wrap_360(self.heading_deg);
        let bug = wrap_360(
            self.heading_bug
                .unwrap_or_else(|| ui.bug_deg.unwrap_or(self.default_heading_bug)),
        );
        let sz = self.size;
        let c = sz * 0.5;
        let r_outer = sz * 0.44;

        let bezel = build_circular_arc_ctx(
            cx,
            CircularArcSpec {
                size: sz,
                stroke_width: 4.0,
                start_rad: 0.0,
                sweep_rad: TAU,
                frac: 1.0,
                success_frac: None,
                cap: ArcCap::Butt,
                steps: None,
                trail_color: Color::TRANSPARENT,
                active_color: if theme.dark { hex(0x3D4C5C) } else { hex(0x526170) },
                success_color: Color::TRANSPARENT,
                gradient_stops: None,
            },
        );

        let mut sh = Shape::with_capacity(90).view_box(sz, sz);
        // Rotating 360° degree ticks (top = current heading)
        for deg in (0..360).step_by(5) {
            let rel = (deg as f64 - hdg) as f32;
            let rad = (rel - 90.0).to_radians();
            let (sa, ca) = rad.sin_cos();
            let major = deg % 30 == 0;
            let med = deg % 10 == 0;
            let len = if major { 10.0 } else if med { 6.5 } else { 3.5 };
            sh = sh.segment(
                [c + ca * (r_outer - len), c + sa * (r_outer - len)],
                [c + ca * r_outer, c + sa * r_outer],
                if major { 1.8 } else { 0.9 },
                LineCap::Round,
                if deg == 0 {
                    hex(0xFF7875)
                } else if major {
                    hex(0xF0F4F8)
                } else {
                    Color::WHITE.alpha(0.55)
                },
            );
        }

        // Heading bug notch on outer rim
        let bug_rad = ((bug - hdg) as f32 - 90.0).to_radians();
        let (bsa, bca) = bug_rad.sin_cos();
        let (bnx, bny) = (-bsa, bca);
        let b_in = r_outer - 12.0;
        let b_out = r_outer + 1.0;
        sh = sh.fill(
            vec![
                [c + bca * b_in, c + bsa * b_in],
                [c + bca * b_out + bnx * 7.0, c + bsa * b_out + bny * 7.0],
                [c + bca * b_out - bnx * 7.0, c + bsa * b_out - bny * 7.0],
            ],
            hex(0xEB2F96),
        );

        // Fixed amber 12-o'clock Lubber triangle + center aircraft icon
        sh = sh.fill(
            vec![[c, c - r_outer + 14.0], [c - 5.5, c - r_outer + 2.0], [c + 5.5, c - r_outer + 2.0]],
            hex(0xFADB14),
        );
        sh = sh.segment([c, c - 14.0], [c, c + 14.0], 2.2, LineCap::Round, hex(0xFADB14));
        sh = sh.segment([c - 15.0, c + 1.0], [c + 15.0, c + 1.0], 2.2, LineCap::Round, hex(0xFADB14));
        sh = sh.segment([c - 6.0, c + 11.0], [c + 6.0, c + 11.0], 1.8, LineCap::Round, hex(0xFADB14));

        let mut dial = el()
            .key(format!("{}/dial", self.key))
            .role("slider")
            .label(format!(
                "{} {:.0}° / {:.0}°",
                self.label.as_deref().unwrap_or(&self.key),
                hdg,
                bug
            ))
            .size(sz, sz)
            .radius(sz * 0.5)
            .fill(dial_bg)
            .cursor(Cursor::Grab)
            .focusable(true)
            .keyboard_focus_only()
            .child(bezel.pin(Some(0.0), Some(0.0), None, None))
            .child(el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).inert().shape(sh));

        // Cardinal N/E/S/W & 30° labels rotated with compass rose
        let lbl_r = r_outer - 22.0;
        for deg in (0..360).step_by(30) {
            let rad = ((deg as f64 - hdg) as f32 - 90.0).to_radians();
            let lx = c + rad.cos() * lbl_r;
            let ly = c + rad.sin() * lbl_r;
            let txt = match deg {
                0 => "N".into(),
                90 => "E".into(),
                180 => "S".into(),
                270 => "W".into(),
                v => format!("{}", v / 10),
            };
            let is_card = deg % 90 == 0;
            dial = dial.child(
                el().pin(Some(lx - 11.0), Some(ly - 6.5), None, None)
                    .w(22.0)
                    .h(13.0)
                    .fill(dial_bg)
                    .center()
                    .inert()
                    .child(
                        text(txt)
                            .font(TextStyle::new(if is_card { 11.0 } else { 9.0 }, if is_card { 800.0 } else { 500.0 }).lh(11.0))
                            .color(if deg == 0 {
                                hex(0xFF7875)
                            } else {
                                Color::WHITE.alpha(0.92)
                            }),
                    ),
            );
        }

        // Interactive heading bug adjustment via angular drag or Left/Right arrows.
        let st_d = store.clone();
        let sc_d = scope.clone();
        let k_d = self.key.clone();
        let cb_d = self.on_bug_change.clone();
        dial = dial.on_drag_handler(DragHandler::from_erased(
            move |sa, d: &mut Drag, tx: &mut Tx| {
                let start_bug = if d.phase == Phase::Down {
                    let b = if is_ctrl {
                        bug
                    } else {
                        st_d.get::<CompassUiState>(&sc_d, &k_d)
                            .and_then(|u| u.bug_deg)
                            .unwrap_or(bug)
                    };
                    d.set_data_rect([b as f32, 0.0, 0.0, 0.0]);
                    b
                } else {
                    f64::from(d.data_rect()[0])
                };
                let next_bug = if d.phase == Phase::Up && d.cancelled() {
                    start_bug
                } else {
                    let dx = d.x - d.w * 0.5;
                    let dy = d.y - d.h * 0.5;
                    wrap_360(hdg + f64::from(dy.atan2(dx).to_degrees() + 90.0))
                };
                if !is_ctrl {
                    st_d.update(&sc_d, &k_d, CompassUiState::default, |u| {
                        u.bug_deg = Some(next_bug);
                    });
                }
                if let Some(f) = &cb_d {
                    f(sa, next_bug, tx);
                }
            },
        ));
        let st_k = store;
        let sc_k = scope;
        let k_k = self.key.clone();
        let cb_k = self.on_bug_change;
        dial = dial.on_key_handler(KeyHandler::from_erased(move |sa, ev, tx| {
            let delta = match ev.key {
                Key::Right | Key::Up => 5.0,
                Key::Left | Key::Down => -5.0,
                _ => return false,
            };
            let base = if is_ctrl {
                bug
            } else {
                st_k.get::<CompassUiState>(&sc_k, &k_k)
                    .and_then(|u| u.bug_deg)
                    .unwrap_or(bug)
            };
            let next_bug = wrap_360(base + delta);
            if !is_ctrl {
                st_k.update(&sc_k, &k_k, CompassUiState::default, |u| {
                    u.bug_deg = Some(next_bug);
                });
            }
            if let Some(f) = &cb_k {
                f(sa, next_bug, tx);
            }
            true
        }));

        let readout = row()
            .gap(10.0)
            .center_y()
            .child(
                text(format!("{} {:03.0}°", loc.compass_hdg, hdg))
                    .font(theme.font_tabular(12.0).lh(15.0))
                    .color(theme.color_text),
            )
            .child(
                text(format!("{} {:03.0}°", loc.compass_bug, bug))
                    .font(theme.font_tabular(12.0).lh(15.0))
                    .color(ensure_industrial_aa_contrast(hex(0xEB2F96), bg, theme.dark)),
            );

        let mut root = col()
            .key(self.key)
            .padding(12.0)
            .gap(8.0)
            .items_center()
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary);
        if let Some(lbl) = self.label {
            root = root.child(
                text(lbl)
                    .font(theme.font_strong())
                    .color(theme.color_text)
                    .truncate(),
            );
        }
        root = root
            .child(self.parts.apply_part(CompassHeadingPart::Dial, dial, theme))
            .child(self.parts.apply_part(CompassHeadingPart::Readout, readout, theme));
        self.parts.apply_root(root, theme)
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// AttitudeIndicator (Artificial Horizon / ADI)
// ─────────────────────────────────────────────────────────────────────────────

/// Semantic sub-parts exposed by [`AttitudeIndicator`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AttitudeIndicatorPart {
    Root,
    Horizon,
    Readout,
}

/// Aviation / robotics artificial horizon (ADI) featuring two-tone sky/earth sphere, pitch
/// ladder (`±10°/±20°/±30°`), roll bank pointer scale, and fixed aircraft reference wings.
pub struct AttitudeIndicator {
    key: String,
    pitch_deg: f64,
    roll_deg: f64,
    size: f32,
    label: Option<String>,
    parts: PartModifiers<AttitudeIndicatorPart>,
}

impl AttitudeIndicator {
    pub fn new(key: impl Into<String>, pitch_deg: f64, roll_deg: f64) -> Self {
        Self {
            key: key.into(),
            pitch_deg: pitch_deg.clamp(-45.0, 45.0),
            roll_deg: roll_deg.clamp(-90.0, 90.0),
            size: 184.0,
            label: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size.clamp(124.0, 320.0);
        self
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn parts(mut self, parts: PartModifiers<AttitudeIndicatorPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().industrial;
        let bg = panel_surface(theme);
        let sz = self.size;
        let c = sz * 0.5;
        let pitch = self.pitch_deg.clamp(-45.0, 45.0) as f32;
        let roll = self.roll_deg.clamp(-90.0, 90.0) as f32;
        let px_per_deg = sz * 0.011;
        let pitch_off = pitch * px_per_deg;
        let roll_rad = (-roll).to_radians();
        let (sr, cr) = roll_rad.sin_cos();

        let rot_pt = |lx: f32, ly: f32| -> [f32; 2] {
            let py = ly + pitch_off;
            [c + lx * cr - py * sr, c + lx * sr + py * cr]
        };

        let mut sh = Shape::with_capacity(32).view_box(sz, sz);
        // Oversized sky & earth half-planes clipped cleanly to the circular instrument face.
        let ext = sz * 1.4;
        sh = sh.fill(
            vec![rot_pt(-ext, -ext), rot_pt(ext, -ext), rot_pt(ext, 0.0), rot_pt(-ext, 0.0)],
            hex(0x1677C8),
        );
        sh = sh.fill(
            vec![rot_pt(-ext, 0.0), rot_pt(ext, 0.0), rot_pt(ext, ext), rot_pt(-ext, ext)],
            hex(0x7C4A22),
        );
        // Crisp horizon line
        sh = sh.segment(rot_pt(-ext, 0.0), rot_pt(ext, 0.0), 2.0, LineCap::Butt, Color::WHITE);

        // Pitch ladder (±10°, ±20°, ±30° + ±5° half ticks)
        for p in [-30, -20, -10, -5, 5, 10, 20, 30] {
            let ly = -(p as f32) * px_per_deg;
            let hw = if p % 10 == 0 { sz * 0.14 } else { sz * 0.065 };
            sh = sh.segment(
                rot_pt(-hw, ly),
                rot_pt(hw, ly),
                if p % 10 == 0 { 1.6 } else { 1.1 },
                LineCap::Round,
                Color::WHITE.alpha(0.92),
            );
        }

        // Fixed upper roll bank scale ticks + rotating bank pointer triangle
        let bank_r = sz * 0.44;
        for b in [-60.0_f32, -45.0, -30.0, -20.0, -10.0, 0.0, 10.0, 20.0, 30.0, 45.0, 60.0] {
            let rad = (b - 90.0).to_radians();
            let (sa, ca) = rad.sin_cos();
            let t_len = if b == 0.0 || b.abs() == 30.0 || b.abs() == 60.0 {
                9.0
            } else {
                5.0
            };
            sh = sh.segment(
                [c + ca * (bank_r - t_len), c + sa * (bank_r - t_len)],
                [c + ca * bank_r, c + sa * bank_r],
                if b == 0.0 { 2.2 } else { 1.3 },
                LineCap::Round,
                Color::WHITE,
            );
        }
        let p_rad = (-roll - 90.0).to_radians();
        let (psa, pca) = p_rad.sin_cos();
        let (pnx, pny) = (-psa, pca);
        let tip = bank_r - 9.0;
        let base_r = bank_r - 19.0;
        sh = sh.fill(
            vec![
                [c + pca * tip, c + psa * tip],
                [c + pca * base_r + pnx * 5.0, c + psa * base_r + pny * 5.0],
                [c + pca * base_r - pnx * 5.0, c + psa * base_r - pny * 5.0],
            ],
            hex(0xFADB14),
        );

        // Fixed yellow gull-wing aircraft reference reticle
        let w_span = sz * 0.24;
        let w_in = sz * 0.08;
        sh = sh.segment([c - w_span, c], [c - w_in, c], 3.2, LineCap::Round, hex(0xFADB14));
        sh = sh.segment([c - w_in, c], [c - w_in, c + 7.0], 3.2, LineCap::Round, hex(0xFADB14));
        sh = sh.segment([c + w_in, c], [c + w_span, c], 3.2, LineCap::Round, hex(0xFADB14));
        sh = sh.segment([c + w_in, c], [c + w_in, c + 7.0], 3.2, LineCap::Round, hex(0xFADB14));
        sh = sh.fill(
            vec![[c - 3.0, c - 3.0], [c + 3.0, c - 3.0], [c + 3.0, c + 3.0], [c - 3.0, c + 3.0]],
            hex(0xFADB14),
        );

        let bezel = build_circular_arc_ctx(
            cx,
            CircularArcSpec {
                size: sz,
                stroke_width: 4.5,
                start_rad: 0.0,
                sweep_rad: TAU,
                frac: 1.0,
                success_frac: None,
                cap: ArcCap::Butt,
                steps: None,
                trail_color: Color::TRANSPARENT,
                active_color: if theme.dark { hex(0x3D4C5C) } else { hex(0x475569) },
                success_color: Color::TRANSPARENT,
                gradient_stops: None,
            },
        );

        let horizon = el()
            .key(format!("{}/horizon", self.key))
            .size(sz, sz)
            .radius(sz * 0.5)
            .fill(hex(0x1677C8))
            .clip_rounded(sz * 0.5)
            .inert()
            .child(el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).shape(sh))
            .child(bezel.pin(Some(0.0), Some(0.0), None, None));

        let readout = row()
            .gap(10.0)
            .center_y()
            .child(
                text(format!("{} {:+.0}°", loc.adi_pitch, self.pitch_deg))
                    .font(theme.font_tabular(12.0).lh(15.0))
                    .color(theme.color_text),
            )
            .child(
                text(format!("{} {:+.0}°", loc.adi_roll, self.roll_deg))
                    .font(theme.font_tabular(12.0).lh(15.0))
                    .color(theme.color_text_secondary),
            );

        let mut root = col()
            .key(self.key)
            .padding(12.0)
            .gap(8.0)
            .items_center()
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary);
        if let Some(lbl) = self.label {
            root = root.child(
                text(lbl)
                    .font(theme.font_strong())
                    .color(theme.color_text)
                    .truncate(),
            );
        }
        root = root
            .child(self.parts.apply_part(AttitudeIndicatorPart::Horizon, horizon, theme))
            .child(self.parts.apply_part(AttitudeIndicatorPart::Readout, readout, theme));
        self.parts.apply_root(root, theme)
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Synchroscope (Generator paralleling phase meter)
// ─────────────────────────────────────────────────────────────────────────────

/// Semantic sub-parts exposed by [`Synchroscope`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SynchroscopePart {
    Root,
    Dial,
    Status,
}

/// Power-grid generator synchroscope clearly marking `SLOW ← 12-o'clock sync window → FAST`
/// with rotating phase angle pointer and sync-permissive indicator lamp.
pub struct Synchroscope {
    key: String,
    phase_deg: f64,
    sync_window_deg: f64,
    freq_delta_hz: Option<f64>,
    volt_delta_v: Option<f64>,
    size: f32,
    label: Option<String>,
    parts: PartModifiers<SynchroscopePart>,
}

impl Synchroscope {
    pub fn new(key: impl Into<String>, phase_deg: f64) -> Self {
        Self {
            key: key.into(),
            phase_deg: wrap_180(phase_deg),
            sync_window_deg: 10.0,
            freq_delta_hz: None,
            volt_delta_v: None,
            size: 184.0,
            label: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn sync_window_deg(mut self, window: f64) -> Self {
        self.sync_window_deg = window.clamp(3.0, 35.0);
        self
    }

    pub fn freq_delta_hz(mut self, df: f64) -> Self {
        self.freq_delta_hz = Some(df);
        self
    }

    pub fn volt_delta_v(mut self, dv: f64) -> Self {
        self.volt_delta_v = Some(dv);
        self
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size.clamp(124.0, 320.0);
        self
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn parts(mut self, parts: PartModifiers<SynchroscopePart>) -> Self {
        self.parts = parts;
        self
    }

    /// Returns `true` when `phase_deg` lies inside `±sync_window_deg` around 12 o'clock.
    pub fn is_in_sync(&self) -> bool {
        wrap_180(self.phase_deg).abs() <= self.sync_window_deg
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().industrial;
        let bg = panel_surface(theme);
        let dial_bg = if theme.dark { hex(0x0E151D) } else { hex(0xF7F9FC) };
        let in_sync = self.is_in_sync();
        let phase = wrap_180(self.phase_deg) as f32;
        let sz = self.size;
        let c = sz * 0.5;
        let win = self.sync_window_deg as f32;

        // Outer track + green 12-o'clock sync window via prewarmed WGSL arc
        let track_arc = build_circular_arc_ctx(
            cx,
            CircularArcSpec {
                size: sz,
                stroke_width: 6.0,
                start_rad: 0.0,
                sweep_rad: TAU,
                frac: 1.0,
                success_frac: None,
                cap: ArcCap::Butt,
                steps: None,
                trail_color: Color::TRANSPARENT,
                active_color: if theme.dark {
                    Color::WHITE.alpha(0.14)
                } else {
                    Color::BLACK.alpha(0.12)
                },
                success_color: Color::TRANSPARENT,
                gradient_stops: None,
            },
        );
        let sync_arc = build_circular_arc_ctx(
            cx,
            CircularArcSpec {
                size: sz,
                stroke_width: 7.0,
                start_rad: (-90.0 - win).to_radians(),
                sweep_rad: (win * 2.0).to_radians(),
                frac: 1.0,
                success_frac: None,
                cap: ArcCap::Round,
                steps: None,
                trail_color: Color::TRANSPARENT,
                active_color: theme.success.base,
                success_color: theme.success.base,
                gradient_stops: None,
            },
        );

        let mut sh = Shape::with_capacity(28).view_box(sz, sz);
        let r_tick = sz * 0.41;
        for deg in (0..360).step_by(15) {
            let rad = (deg as f32 - 90.0).to_radians();
            let (sa, ca) = rad.sin_cos();
            let major = deg % 45 == 0;
            sh = sh.segment(
                [c + ca * (r_tick - if major { 9.0 } else { 5.0 }), c + sa * (r_tick - if major { 9.0 } else { 5.0 })],
                [c + ca * r_tick, c + sa * r_tick],
                if deg == 0 { 2.6 } else if major { 1.6 } else { 0.9 },
                LineCap::Round,
                if deg == 0 {
                    theme.success.base
                } else {
                    theme.color_text_tertiary
                },
            );
        }

        // Curved SLOW (left arrow) and FAST (right arrow) indicators
        let arrow_r = sz * 0.31;
        for (start_d, end_d, dir_ccw) in [(-125.0_f32, -160.0_f32, true), (-55.0_f32, -20.0_f32, false)] {
            let steps = 8;
            let pts: Vec<[f32; 2]> = (0..=steps)
                .map(|i| {
                    let t = i as f32 / steps as f32;
                    let a = (start_d + (end_d - start_d) * t).to_radians();
                    [c + a.cos() * arrow_r, c + a.sin() * arrow_r]
                })
                .collect();
            let arrow_c = if dir_ccw { theme.warning.base } else { theme.primary.base };
            sh = sh.stroke(pts.clone(), 1.8, arrow_c);
            if let Some(&tip) = pts.last() {
                let a = end_d.to_radians();
                let sign = if dir_ccw { -1.0 } else { 1.0 };
                let tx_v = -a.sin() * sign;
                let ty_v = a.cos() * sign;
                let nx_v = a.cos();
                let ny_v = a.sin();
                sh = sh.fill(
                    vec![
                        [tip[0] + tx_v * 5.0, tip[1] + ty_v * 5.0],
                        [tip[0] - tx_v * 2.0 + nx_v * 3.5, tip[1] - ty_v * 2.0 + ny_v * 3.5],
                        [tip[0] - tx_v * 2.0 - nx_v * 3.5, tip[1] - ty_v * 2.0 - ny_v * 3.5],
                    ],
                    arrow_c,
                );
            }
        }

        // Phase angle needle (0° = 12 o'clock)
        let pr = (phase - 90.0).to_radians();
        let (psa, pca) = pr.sin_cos();
        let (nx, ny) = (-psa, pca);
        let needle_c = if in_sync {
            theme.success.base
        } else if theme.dark {
            hex(0xF5F7FA)
        } else {
            hex(0x1F2933)
        };
        sh = sh.fill(
            vec![
                [c + pca * (r_tick - 2.0), c + psa * (r_tick - 2.0)],
                [c + nx * 3.5, c + ny * 3.5],
                [c - pca * 14.0, c - psa * 14.0],
                [c - nx * 3.5, c - ny * 3.5],
            ],
            needle_c,
        );

        let hub = ConcentricRing::new(16.0, 4.0, needle_c, dial_bg).build();
        let slow_fg = ensure_industrial_aa_contrast(theme.warning.base, dial_bg, theme.dark);
        let fast_fg = ensure_industrial_aa_contrast(theme.primary.base, dial_bg, theme.dark);

        let dial = el()
            .key(format!("{}/dial", self.key))
            .size(sz, sz)
            .radius(sz * 0.5)
            .fill(dial_bg)
            .inert()
            .child(track_arc.pin(Some(0.0), Some(0.0), None, None))
            .child(sync_arc.pin(Some(0.0), Some(0.0), None, None))
            .child(el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).shape(sh))
            .child(
                el().pin(Some(c - 58.0), Some(c - 6.0), None, None)
                    .px(3.0)
                    .fill(dial_bg)
                    .child(text(format!("← {}", loc.sync_slow)).font(TextStyle::new(9.5, 700.0).lh(11.0)).color(slow_fg)),
            )
            .child(
                el().pin(None, Some(c - 6.0), Some(c - 58.0), None)
                    .px(3.0)
                    .fill(dial_bg)
                    .child(text(format!("{} →", loc.sync_fast)).font(TextStyle::new(9.5, 700.0).lh(11.0)).color(fast_fg)),
            )
            // Top sync-check indicator lamp
            .child(
                el().pin(Some(c - 7.0), Some(c + 24.0), None, None)
                    .size(14.0, 14.0)
                    .radius(7.0)
                    .fill(if in_sync {
                        theme.success.base
                    } else {
                        theme.warning.base.alpha(0.35)
                    }),
            )
            .child(hub.pin(Some(c - 8.0), Some(c - 8.0), None, None));

        let status_c = if in_sync {
            theme.success.base
        } else {
            theme.warning.base
        };
        let status_bg = alpha_over(status_c.alpha(0.16), bg);
        let status_fg = ensure_industrial_aa_contrast(status_c, status_bg, theme.dark);
        let mut status_col = col().items_center().gap(4.0).child(
            el().px(8.0)
                .h(20.0)
                .radius(10.0)
                .fill(status_bg)
                .center()
                .child(
                    text(format!(
                        "{} ({:+.0}°)",
                        if in_sync {
                            &loc.sync_in_sync
                        } else {
                            &loc.sync_out_of_sync
                        },
                        phase
                    ))
                    .font(theme.font_tabular(10.0).lh(12.0))
                    .color(status_fg),
                ),
        );
        if self.freq_delta_hz.is_some() || self.volt_delta_v.is_some() {
            let mut parts_txt = Vec::new();
            if let Some(df) = self.freq_delta_hz {
                parts_txt.push(format!("Δf {df:+.2}Hz"));
            }
            if let Some(dv) = self.volt_delta_v {
                parts_txt.push(format!("ΔV {dv:+.1}V"));
            }
            status_col = status_col.child(
                text(parts_txt.join(" · "))
                    .font(theme.font_tabular(10.0).lh(12.0))
                    .color(ensure_industrial_aa_contrast(theme.color_text_secondary, bg, theme.dark)),
            );
        }

        let mut root = col()
            .key(self.key)
            .padding(12.0)
            .gap(8.0)
            .items_center()
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, if in_sync { theme.success.base } else { theme.color_border_secondary });
        if let Some(lbl) = self.label {
            root = root.child(
                text(lbl)
                    .font(theme.font_strong())
                    .color(theme.color_text)
                    .truncate(),
            );
        }
        root = root
            .child(self.parts.apply_part(SynchroscopePart::Dial, dial, theme))
            .child(self.parts.apply_part(SynchroscopePart::Status, status_col, theme));
        self.parts.apply_root(root, theme)
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// AnalogMultimeter (Multi-range curved scales + anti-parallax mirror + knob)
// ─────────────────────────────────────────────────────────────────────────────

/// One measurement range on [`AnalogMultimeter`].
#[derive(Clone, Debug, PartialEq)]
pub struct MultimeterRange {
    pub id: String,
    pub label: String,
    pub unit: String,
    pub full_scale: f64,
    pub is_ohms: bool,
}

impl MultimeterRange {
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        unit: impl Into<String>,
        full_scale: f64,
        is_ohms: bool,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            unit: unit.into(),
            full_scale: full_scale.max(0.1),
            is_ohms,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct MultimeterUiState {
    selected_range: Option<usize>,
}

/// Semantic sub-parts exposed by [`AnalogMultimeter`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AnalogMultimeterPart {
    Root,
    MeterFace,
    RangeKnob,
    Readout,
}

pub type MultimeterRangeFn = Rc<dyn Fn(StateAccess<'_>, usize, &mut Tx)>;

/// Classic analog multimeter featuring concentric curved V/A/Ω scales, reflective anti-parallax
/// mirror band, knife-edge pointer needle, and bottom rotatable range selector knob.
pub struct AnalogMultimeter {
    key: String,
    value: f64,
    ranges: Vec<MultimeterRange>,
    selected_range: Option<usize>,
    default_selected_range: usize,
    width: f32,
    label: Option<String>,
    on_range_change: Option<MultimeterRangeFn>,
    parts: PartModifiers<AnalogMultimeterPart>,
}

impl AnalogMultimeter {
    pub fn new(key: impl Into<String>, value: f64) -> Self {
        Self {
            key: key.into(),
            value,
            ranges: vec![
                MultimeterRange::new("dcv20", "DC 20V", "V", 20.0, false),
                MultimeterRange::new("dcv200", "DC 200V", "V", 200.0, false),
                MultimeterRange::new("acv250", "AC 250V", "V", 250.0, false),
                MultimeterRange::new("dca10", "DC 10A", "A", 10.0, false),
                MultimeterRange::new("ohm10", "Ω ×10", "Ω", 1000.0, true),
            ],
            selected_range: None,
            default_selected_range: 0,
            width: 260.0,
            label: None,
            on_range_change: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn ranges(mut self, ranges: Vec<MultimeterRange>) -> Self {
        if !ranges.is_empty() {
            self.ranges = ranges;
        }
        self
    }

    pub fn selected_range(mut self, idx: usize) -> Self {
        self.selected_range = Some(idx);
        self
    }

    pub fn default_selected_range(mut self, idx: usize) -> Self {
        self.default_selected_range = idx;
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width.clamp(196.0, 360.0);
        self
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn on_range_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, usize, &mut Tx) + 'static,
    ) -> Self {
        self.on_range_change = Some(Rc::new(move |sa, i, tx| f(sa.downcast::<S>(), i, tx)));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<AnalogMultimeterPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().industrial;
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let bg = panel_surface(theme);
        let face_bg = if theme.dark { hex(0x16202B) } else { hex(0xFAF8F0) };
        let ink = if theme.dark { hex(0xE8EEF5) } else { hex(0x1F2933) };

        let n = self.ranges.len();
        let ui = store
            .get::<MultimeterUiState>(&scope, &self.key)
            .unwrap_or_default();
        let is_ctrl = self.selected_range.is_some();
        let cur_idx = self
            .selected_range
            .unwrap_or_else(|| ui.selected_range.unwrap_or(self.default_selected_range))
            .min(n - 1);
        let active_rng = &self.ranges[cur_idx];

        let frac = if active_rng.is_ohms {
            // Non-linear reversed ohmmeter deflection (0 on right, ∞ on left).
            let r = self.value.max(0.0);
            let k = active_rng.full_scale * 0.25;
            (k / (r + k)).clamp(0.0, 1.0) as f32
        } else {
            (self.value / active_rng.full_scale).clamp(0.0, 1.0) as f32
        };

        let w = self.width;
        let face_h = 128.0_f32;
        let px = w * 0.5;
        let py = face_h + 28.0;
        let start_deg = -132.0_f32;
        let sweep_deg = 84.0_f32;

        let mut sh = Shape::with_capacity(60).view_box(w, face_h);
        let sample_arc = |rad: f32, steps: usize| -> Vec<[f32; 2]> {
            (0..=steps)
                .map(|i| {
                    let a = (start_deg + (i as f32 / steps as f32) * sweep_deg).to_radians();
                    [px + a.cos() * rad, py + a.sin() * rad]
                })
                .collect()
        };

        // 1. Ω scale (top outer arc, green)
        let r_ohm = face_h + 8.0;
        sh = sh.stroke(sample_arc(r_ohm, 28), 1.4, theme.success.base);
        // 2. Reflective metallic anti-parallax mirror band
        let r_mir = face_h - 6.0;
        sh = sh.stroke(
            sample_arc(r_mir, 28),
            9.0,
            if theme.dark {
                hex(0x4A5B6E).alpha(0.75)
            } else {
                hex(0xCBD5E0).alpha(0.95)
            },
        );
        sh = sh.stroke(
            sample_arc(r_mir + 1.5, 28),
            2.0,
            Color::WHITE.alpha(if theme.dark { 0.25 } else { 0.72 }),
        );
        // 3. DC V/A main scale (black/light ink) & AC V scale (red)
        let r_dc = face_h - 19.0;
        let r_ac = face_h - 33.0;
        sh = sh.stroke(sample_arc(r_dc, 28), 1.4, ink);
        sh = sh.stroke(sample_arc(r_ac, 24), 1.3, hex(0xE03131));

        // Ticks along DC scale
        for i in 0..=20 {
            let t = i as f32 / 20.0;
            let a = (start_deg + t * sweep_deg).to_radians();
            let (sa, ca) = a.sin_cos();
            let major = i % 5 == 0;
            let len = if major { 7.5 } else { 4.0 };
            sh = sh.segment(
                [px + ca * r_dc, py + sa * r_dc],
                [px + ca * (r_dc + len), py + sa * (r_dc + len)],
                if major { 1.4 } else { 0.85 },
                LineCap::Round,
                ink,
            );
            sh = sh.segment(
                [px + ca * r_ohm, py + sa * r_ohm],
                [px + ca * (r_ohm + if major { 5.5 } else { 3.0 }), py + sa * (r_ohm + if major { 5.5 } else { 3.0 })],
                1.0,
                LineCap::Round,
                theme.success.base,
            );
        }

        // Precision knife-edge needle
        let n_ang = (start_deg + frac * sweep_deg).to_radians();
        let (nsa, nca) = n_ang.sin_cos();
        let needle_c = if active_rng.is_ohms {
            theme.success.base
        } else if active_rng.id.starts_with("ac") {
            hex(0xE03131)
        } else if theme.dark {
            hex(0xF5F7FA)
        } else {
            hex(0x1F2933)
        };
        sh = sh.segment(
            [px, py],
            [px + nca * (r_ohm + 2.0), py + nsa * (r_ohm + 2.0)],
            1.9,
            LineCap::Round,
            needle_c,
        );

        let meter_face = el()
            .key(format!("{}/face", self.key))
            .w(w)
            .h(face_h)
            .radius(6.0)
            .fill(face_bg)
            .border(1.5, theme.color_border)
            .clip_rounded(6.0)
            .inert()
            .child(el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).shape(sh))
            .child(
                el().pin(Some(10.0), Some(8.0), None, None)
                    .fill(face_bg)
                    .child(text("Ω").font(TextStyle::new(9.5, 700.0).lh(11.0)).color(ensure_industrial_aa_contrast(theme.success.base, face_bg, theme.dark))),
            )
            .child(
                el().pin(None, Some(8.0), Some(10.0), None)
                    .fill(face_bg)
                    .child(text("AC/DC").font(TextStyle::new(9.0, 700.0).lh(11.0)).color(ensure_industrial_aa_contrast(hex(0xE03131), face_bg, theme.dark))),
            )
            .child(
                el().pin(Some(10.0), None, None, Some(8.0))
                    .px(4.0)
                    .fill(face_bg)
                    .child(
                        text(active_rng.label.clone())
                            .font(theme.font_tabular(10.5).lh(13.0))
                            .color(ink),
                    ),
            );

        // Bottom rotary range selector knob (`drag` / `click` / `Left`/`Right`)
        let knob_sz = 64.0_f32;
        let kc = knob_sz * 0.5;
        let span_deg = 160.0_f32;
        let step_deg = span_deg / (n.saturating_sub(1).max(1)) as f32;
        let k_ang = (-span_deg * 0.5 + cur_idx as f32 * step_deg - 90.0).to_radians();
        let mut k_shape = Shape::with_capacity(n + 4).view_box(knob_sz, knob_sz);
        for i in 0..n {
            let a = (-span_deg * 0.5 + i as f32 * step_deg - 90.0).to_radians();
            k_shape = k_shape.segment(
                [kc + a.cos() * 24.0, kc + a.sin() * 24.0],
                [kc + a.cos() * 30.0, kc + a.sin() * 30.0],
                if i == cur_idx { 2.4 } else { 1.3 },
                LineCap::Round,
                if i == cur_idx {
                    theme.primary.base
                } else {
                    theme.color_text_tertiary
                },
            );
        }
        k_shape = k_shape.segment(
            [kc - k_ang.cos() * 8.0, kc - k_ang.sin() * 8.0],
            [kc + k_ang.cos() * 20.0, kc + k_ang.sin() * 20.0],
            4.5,
            LineCap::Round,
            theme.primary.base,
        );

        let mut range_knob = el()
            .key(format!("{}/range-knob", self.key))
            .role("slider")
            .label(format!("{} {}", loc.multimeter_range, active_rng.label))
            .size(knob_sz, knob_sz)
            .radius(knob_sz * 0.5)
            .fill(recessed_surface(theme))
            .cursor(Cursor::Grab)
            .focusable(true)
            .keyboard_focus_only()
            .center()
            .child(
                el().size(44.0, 44.0)
                    .radius(22.0)
                    .fill(if theme.dark { hex(0x2B343D) } else { hex(0xD8E0E8) })
                    .inert(),
            )
            .child(el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).inert().shape(k_shape));

        let st_d = store.clone();
        let sc_d = scope.clone();
        let k_d = self.key.clone();
        let cb_d = self.on_range_change.clone();
        range_knob = range_knob.on_drag_handler(DragHandler::from_erased(
            move |sa, d: &mut Drag, tx: &mut Tx| {
                let start_i = if d.phase == Phase::Down {
                    let i = if is_ctrl {
                        cur_idx
                    } else {
                        st_d.get::<MultimeterUiState>(&sc_d, &k_d)
                            .and_then(|u| u.selected_range)
                            .unwrap_or(cur_idx)
                            .min(n - 1)
                    };
                    d.set_data_rect([i as f32, 0.0, 0.0, 0.0]);
                    i
                } else {
                    (d.data_rect()[0].round() as usize).min(n - 1)
                };
                if d.phase == Phase::Up {
                    let next_i = if d.cancelled() {
                        start_i
                    } else if d.dx.abs() < 4.0 && d.dy.abs() < 4.0 {
                        (start_i + 1) % n
                    } else {
                        let shift = (d.dx / 24.0).round() as isize;
                        (start_i as isize + shift).clamp(0, n as isize - 1) as usize
                    };
                    if !is_ctrl {
                        st_d.update(&sc_d, &k_d, MultimeterUiState::default, |u| {
                            u.selected_range = Some(next_i);
                        });
                    }
                    if next_i != start_i
                        && let Some(f) = &cb_d
                    {
                        f(sa, next_i, tx);
                    }
                }
            },
        ));
        let st_k = store;
        let sc_k = scope;
        let k_k = self.key.clone();
        let cb_k = self.on_range_change;
        range_knob = range_knob.on_key_handler(KeyHandler::from_erased(move |sa, ev, tx| {
            let live_i = if is_ctrl {
                cur_idx
            } else {
                st_k.get::<MultimeterUiState>(&sc_k, &k_k)
                    .and_then(|u| u.selected_range)
                    .unwrap_or(cur_idx)
                    .min(n - 1)
            };
            let next_i = if matches!(ev.key, Key::Right | Key::Up) {
                (live_i + 1).min(n - 1)
            } else if matches!(ev.key, Key::Left | Key::Down) {
                live_i.saturating_sub(1)
            } else if is_activate_key(&ev.key) {
                (live_i + 1) % n
            } else {
                return false;
            };
            if !is_ctrl {
                st_k.update(&sc_k, &k_k, MultimeterUiState::default, |u| {
                    u.selected_range = Some(next_i);
                });
            }
            if next_i != live_i
                && let Some(f) = &cb_k
            {
                f(sa, next_i, tx);
            }
            true
        }));

        let readout_col = col()
            .gap(4.0)
            .child(
                text(format!("{} {}", format_eng_value(self.value, 1), active_rng.unit))
                    .font(theme.font_tabular(15.0).lh(19.0))
                    .color(theme.color_text),
            )
            .child(
                text(format!("{}: {}", loc.multimeter_range, active_rng.label))
                    .font(TextStyle::new(10.5, 500.0).lh(13.0))
                    .color(ensure_industrial_aa_contrast(theme.color_text_secondary, bg, theme.dark)),
            );

        let bottom_row = row()
            .w_full()
            .justify_between()
            .center_y()
            .gap(10.0)
            .child(self.parts.apply_part(AnalogMultimeterPart::Readout, readout_col, theme))
            .child(self.parts.apply_part(AnalogMultimeterPart::RangeKnob, range_knob, theme));

        let mut root = col()
            .key(self.key)
            .padding(12.0)
            .gap(8.0)
            .items_center()
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary);
        if let Some(lbl) = self.label {
            root = root.child(
                text(lbl)
                    .font(theme.font_strong())
                    .color(theme.color_text)
                    .truncate(),
            );
        }
        root = root
            .child(self.parts.apply_part(AnalogMultimeterPart::MeterFace, meter_face, theme))
            .child(bottom_row);
        self.parts.apply_root(root, theme)
    }
}
