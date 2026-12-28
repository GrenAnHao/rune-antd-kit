//! Static-by-default P&ID process mimic symbols:
//! - [`ValveActuator`] (control globe / butterfly valve with opening `%` and fault/manual states)
//! - [`PumpMotor`] (centrifugal volute pump with rotating impeller angle)
//! - [`PipeFlow`] (straight / elbow / tee pipe segments with directional dashed flow indicator)
//!
//! All mimics render strictly at **`0 FPS` idle**; animation happens only when the caller
//! explicitly drives `impeller_angle_deg` / `flow_phase`.

use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::alpha_over;
use antd_tokens::types::hex;
use rune::{Color, Cursor, El, LineCap, Shape, StateAccess, TextStyle, Tx, TxHandler, col, el, text};

use super::{ensure_industrial_aa_contrast, panel_surface, recessed_surface};
use crate::locale::DesktopLocale;

/// Mechanical silhouette of [`ValveActuator`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ValveKind {
    #[default]
    ControlGlobe,
    Butterfly,
}

/// Operational status color of [`ValveActuator`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ValveState {
    Open,
    Closed,
    #[default]
    Modulating,
    Manual,
    Fault,
}

/// Semantic sub-parts exposed by [`ValveActuator`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ValveActuatorPart {
    Root,
    Symbol,
    Badge,
}

pub type ValveChangeFn = Rc<dyn Fn(StateAccess<'_>, f64, &mut Tx)>;

/// ISA P&ID valve actuator mimic displaying opening percentage (`0..=100%`) and status color.
pub struct ValveActuator {
    key: String,
    opening_pct: f64,
    kind: ValveKind,
    state: ValveState,
    size: f32,
    tag: Option<String>,
    label: Option<String>,
    on_change: Option<ValveChangeFn>,
    parts: PartModifiers<ValveActuatorPart>,
}

impl ValveActuator {
    pub fn new(key: impl Into<String>, opening_pct: f64) -> Self {
        Self {
            key: key.into(),
            opening_pct: opening_pct.clamp(0.0, 100.0),
            kind: ValveKind::ControlGlobe,
            state: ValveState::Modulating,
            size: 86.0,
            tag: None,
            label: None,
            on_change: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn kind(mut self, kind: ValveKind) -> Self {
        self.kind = kind;
        self
    }

    pub fn state(mut self, state: ValveState) -> Self {
        self.state = state;
        self
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size.clamp(56.0, 150.0);
        self
    }

    pub fn tag(mut self, tag: impl Into<String>) -> Self {
        self.tag = Some(tag.into());
        self
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn on_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, f64, &mut Tx) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(move |sa, v, tx| f(sa.downcast::<S>(), v, tx)));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<ValveActuatorPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().industrial;
        let bg = panel_surface(theme);
        let pct = self.opening_pct.clamp(0.0, 100.0);

        let (accent, st_txt) = match self.state {
            ValveState::Open => (theme.success.base, loc.valve_open.as_str()),
            ValveState::Closed => (theme.color_text_tertiary, loc.valve_closed.as_str()),
            ValveState::Modulating => (theme.primary.base, loc.valve_modulating.as_str()),
            ValveState::Manual => (theme.warning.base, loc.valve_manual.as_str()),
            ValveState::Fault => (theme.error.base, loc.valve_fault.as_str()),
        };

        let sz = self.size;
        let mid_x = sz * 0.5;
        let mid_y = sz * 0.60;
        let mut sh = Shape::with_capacity(8).view_box(sz, sz);

        // Pipe flanges left & right
        sh = sh.segment([0.0, mid_y], [sz, mid_y], 8.0, LineCap::Butt, if theme.dark { hex(0x37414D) } else { hex(0xA4B0BD) });

        // Actuator stem + dome (ControlGlobe) or lever handle (Butterfly)
        if self.kind == ValveKind::ControlGlobe {
            sh = sh.segment([mid_x, mid_y], [mid_x, sz * 0.24], 3.5, LineCap::Round, theme.color_text_secondary);
            sh = sh.fill(
                vec![
                    [mid_x - sz * 0.22, sz * 0.28],
                    [mid_x - sz * 0.16, sz * 0.10],
                    [mid_x + sz * 0.16, sz * 0.10],
                    [mid_x + sz * 0.22, sz * 0.28],
                ],
                accent,
            );
            // Bow-tie valve body
            sh = sh.fill(
                vec![
                    [sz * 0.14, mid_y - sz * 0.20],
                    [mid_x, mid_y],
                    [sz * 0.14, mid_y + sz * 0.20],
                ],
                accent,
            );
            sh = sh.fill(
                vec![
                    [sz * 0.86, mid_y - sz * 0.20],
                    [mid_x, mid_y],
                    [sz * 0.86, mid_y + sz * 0.20],
                ],
                accent,
            );
        } else {
            // Butterfly circular body + rotating disc line
            sh = sh.segment([mid_x, mid_y], [mid_x, sz * 0.18], 3.5, LineCap::Round, theme.color_text_secondary);
            sh = sh.segment([mid_x - sz * 0.16, sz * 0.18], [mid_x + sz * 0.16, sz * 0.18], 4.0, LineCap::Round, accent);
            let disc_ang = (1.0 - pct as f32 / 100.0) * 90.0;
            let (sa, ca) = disc_ang.to_radians().sin_cos();
            let dr = sz * 0.22;
            sh = sh.segment(
                [mid_x - ca * dr, mid_y - sa * dr],
                [mid_x + ca * dr, mid_y + sa * dr],
                4.5,
                LineCap::Round,
                if theme.dark {
                    Color::WHITE.alpha(0.92)
                } else {
                    hex(0x1F2933)
                },
            );
            sh = sh.stroke_with(
                (0..16)
                    .map(|i| {
                        let a = (i as f32 / 16.0) * std::f32::consts::TAU;
                        [mid_x + a.cos() * (sz * 0.25), mid_y + a.sin() * (sz * 0.25)]
                    })
                    .collect::<Vec<_>>(),
                true,
                2.5,
                LineCap::Round,
                accent,
            );
        }

        let mut symbol = el()
            .key(format!("{}/sym", self.key))
            .size(sz, sz)
            .shrink_by(0.0)
            .child(el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).inert().shape(sh));
        if let Some(cb) = self.on_change {
            let next_pct = if pct >= 50.0 { 0.0 } else { 100.0 };
            symbol = symbol
                .role("button")
                .label(format!(
                    "{} {:.0}%",
                    self.tag.as_deref().unwrap_or(&self.key),
                    pct
                ))
                .cursor(Cursor::Pointer)
                .focusable(true)
                .keyboard_focus_only()
                .press_on_return()
                .on_press(TxHandler::from_erased(move |sa, tx| cb(sa, next_pct, tx)));
        }

        let badge_bg = alpha_over(accent.alpha(0.16), bg);
        let badge_fg = ensure_industrial_aa_contrast(accent, badge_bg, theme.dark);
        let badge = el()
            .px(6.0)
            .h(18.0)
            .radius(9.0)
            .fill(badge_bg)
            .center()
            .child(
                text(format!("{st_txt} {:.0}%", pct))
                    .font(theme.font_tabular(9.5).lh(11.0))
                    .color(badge_fg),
            );

        let mut root = col()
            .key(self.key)
            .padding(8.0)
            .gap(4.0)
            .items_center()
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary);
        if let Some(t) = self.tag {
            root = root.child(
                text(t)
                    .font(theme.font_tabular(10.0).lh(12.0))
                    .color(ensure_industrial_aa_contrast(theme.color_text_secondary, bg, theme.dark)),
            );
        }
        root = root
            .child(self.parts.apply_part(ValveActuatorPart::Symbol, symbol, theme))
            .child(
                el().w(sz * 0.85)
                    .h(4.0)
                    .radius(2.0)
                    .fill(recessed_surface(theme))
                    .clip_rounded(2.0)
                    .child(
                        el().pin(Some(0.0), Some(0.0), None, Some(0.0))
                            .w((sz * 0.85) * (pct as f32 / 100.0))
                            .fill(accent),
                    ),
            )
            .child(self.parts.apply_part(ValveActuatorPart::Badge, badge, theme));
        if let Some(lbl) = self.label {
            root = root.child(
                text(lbl)
                    .font(TextStyle::new(10.5, 500.0).lh(13.0))
                    .color(theme.color_text)
                    .truncate(),
            );
        }
        self.parts.apply_root(root, theme)
    }
}

/// Operational status of [`PumpMotor`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PumpState {
    Running,
    #[default]
    Stopped,
    Fault,
}

/// Semantic sub-parts exposed by [`PumpMotor`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PumpMotorPart {
    Root,
    Casing,
    Badge,
}

pub type PumpToggleFn = Rc<dyn Fn(StateAccess<'_>, bool, &mut Tx)>;

/// Centrifugal pump / electric motor P&ID mimic with volute discharge silhouette, 6-blade vector
/// impeller driven by `impeller_angle_deg`, and static `0 FPS` default rendering.
pub struct PumpMotor {
    key: String,
    state: PumpState,
    impeller_angle_deg: f32,
    rpm: Option<f64>,
    size: f32,
    tag: Option<String>,
    label: Option<String>,
    on_toggle: Option<PumpToggleFn>,
    parts: PartModifiers<PumpMotorPart>,
}

impl PumpMotor {
    pub fn new(key: impl Into<String>, state: PumpState) -> Self {
        Self {
            key: key.into(),
            state,
            impeller_angle_deg: 0.0,
            rpm: None,
            size: 86.0,
            tag: None,
            label: None,
            on_toggle: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn impeller_angle_deg(mut self, deg: f32) -> Self {
        self.impeller_angle_deg = deg;
        self
    }

    pub fn rpm(mut self, rpm: f64) -> Self {
        self.rpm = Some(rpm);
        self
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size.clamp(56.0, 150.0);
        self
    }

    pub fn tag(mut self, tag: impl Into<String>) -> Self {
        self.tag = Some(tag.into());
        self
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn on_toggle<S: 'static>(
        mut self,
        f: impl Fn(&mut S, bool, &mut Tx) + 'static,
    ) -> Self {
        self.on_toggle = Some(Rc::new(move |sa, r, tx| f(sa.downcast::<S>(), r, tx)));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<PumpMotorPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().industrial;
        let bg = panel_surface(theme);
        let sz = self.size;
        let (accent, st_txt) = match self.state {
            PumpState::Running => (theme.success.base, loc.pump_running.as_str()),
            PumpState::Stopped => (theme.color_text_tertiary, loc.pump_stopped.as_str()),
            PumpState::Fault => (theme.error.base, loc.pump_fault.as_str()),
        };

        let c = sz * 0.5;
        let casing_r = sz * 0.36;
        let blade_r = sz * 0.25;

        // Tangential discharge nozzle + base stand drawn behind the volute casing.
        let mut frame_sh = Shape::with_capacity(4).view_box(sz, sz);
        frame_sh = frame_sh.fill(
            vec![[c, c - casing_r], [sz - 2.0, c - casing_r], [sz - 2.0, c - casing_r + 12.0], [c, c - casing_r + 12.0]],
            if theme.dark { hex(0x3E4956) } else { hex(0x9BA7B4) },
        );
        frame_sh = frame_sh.fill(
            vec![[c - casing_r * 0.72, c + casing_r - 2.0], [c + casing_r * 0.72, c + casing_r - 2.0], [c + casing_r * 0.9, sz - 3.0], [c - casing_r * 0.9, sz - 3.0]],
            if theme.dark { hex(0x2F3944) } else { hex(0xB8C3CE) },
        );

        // 6-blade rotating impeller inside volute
        let mut imp_sh = Shape::with_capacity(8).view_box(sz, sz);
        let base_rot = self.impeller_angle_deg.to_radians();
        for i in 0..6 {
            let a = base_rot + i as f32 * (std::f32::consts::TAU / 6.0);
            let a_tip = a + 0.34;
            imp_sh = imp_sh.segment(
                [c + a.cos() * 5.0, c + a.sin() * 5.0],
                [c + a_tip.cos() * blade_r, c + a_tip.sin() * blade_r],
                3.2,
                LineCap::Round,
                if self.state == PumpState::Running {
                    accent
                } else {
                    theme.color_text_secondary
                },
            );
        }

        let mut casing = el()
            .key(format!("{}/casing", self.key))
            .size(sz, sz)
            .shrink_by(0.0)
            .child(el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).inert().shape(frame_sh))
            .child(
                el().pin(Some(c - casing_r), Some(c - casing_r), None, None)
                    .size(casing_r * 2.0, casing_r * 2.0)
                    .radius(casing_r)
                    .fill(accent)
                    .center()
                    .inert()
                    .child(
                        el().size(casing_r * 2.0 - 7.0, casing_r * 2.0 - 7.0)
                            .radius(casing_r - 3.5)
                            .fill(if theme.dark { hex(0x161D24) } else { hex(0xEEF2F6) }),
                    ),
            )
            .child(el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).inert().shape(imp_sh))
            .child(
                el().pin(Some(c - 6.0), Some(c - 6.0), None, None)
                    .size(12.0, 12.0)
                    .radius(6.0)
                    .fill(accent)
                    .inert(),
            );

        if let Some(cb) = self.on_toggle {
            let next_run = self.state != PumpState::Running;
            casing = casing
                .role("button")
                .label(format!(
                    "{} {st_txt}",
                    self.tag.as_deref().unwrap_or(&self.key)
                ))
                .cursor(Cursor::Pointer)
                .focusable(true)
                .keyboard_focus_only()
                .press_on_return()
                .on_press(TxHandler::from_erased(move |sa, tx| cb(sa, next_run, tx)));
        }

        let badge_bg = alpha_over(accent.alpha(0.16), bg);
        let badge_fg = ensure_industrial_aa_contrast(accent, badge_bg, theme.dark);
        let badge_txt = match self.rpm {
            Some(r) => format!("{st_txt} · {r:.0}"),
            None => st_txt.to_owned(),
        };
        let mut root = col()
            .key(self.key)
            .padding(8.0)
            .gap(4.0)
            .items_center()
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary);
        if let Some(t) = self.tag {
            root = root.child(
                text(t)
                    .font(theme.font_tabular(10.0).lh(12.0))
                    .color(ensure_industrial_aa_contrast(theme.color_text_secondary, bg, theme.dark)),
            );
        }
        root = root
            .child(self.parts.apply_part(PumpMotorPart::Casing, casing, theme))
            .child(
                self.parts.apply_part(
                    PumpMotorPart::Badge,
                    el().px(6.0)
                        .h(18.0)
                        .radius(9.0)
                        .fill(badge_bg)
                        .center()
                        .child(
                            text(badge_txt)
                                .font(theme.font_tabular(9.5).lh(11.0))
                                .color(badge_fg),
                        ),
                    theme,
                ),
            );
        if let Some(lbl) = self.label {
            root = root.child(
                text(lbl)
                    .font(TextStyle::new(10.5, 500.0).lh(13.0))
                    .color(theme.color_text)
                    .truncate(),
            );
        }
        self.parts.apply_root(root, theme)
    }
}

/// Pipe segment topology for [`PipeFlow`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PipeGeometry {
    #[default]
    StraightHorizontal,
    StraightVertical,
    ElbowNE,
    ElbowNW,
    ElbowSE,
    ElbowSW,
    TeeTop,
    TeeBottom,
    TeeLeft,
    TeeRight,
}

/// Flow direction shown along [`PipeFlow`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FlowDirection {
    #[default]
    Forward,
    Reverse,
    Stopped,
}

/// Semantic sub-parts exposed by [`PipeFlow`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PipeFlowPart {
    Root,
    Pipe,
}

/// Straight, elbow, or tee P&ID pipe segment with directional chevrons and dashed stream dashes.
/// Defaults to static (`flow_phase = 0.0`, strict `0 FPS`).
pub struct PipeFlow {
    key: String,
    geometry: PipeGeometry,
    direction: FlowDirection,
    flowing: bool,
    flow_phase: f32,
    fluid_color: Option<Color>,
    width: f32,
    height: f32,
    diameter: f32,
    show_arrows: bool,
    parts: PartModifiers<PipeFlowPart>,
}

impl PipeFlow {
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            geometry: PipeGeometry::StraightHorizontal,
            direction: FlowDirection::Forward,
            flowing: true,
            flow_phase: 0.0,
            fluid_color: None,
            width: 84.0,
            height: 44.0,
            diameter: 14.0,
            show_arrows: true,
            parts: PartModifiers::new(),
        }
    }

    pub fn geometry(mut self, geom: PipeGeometry) -> Self {
        self.geometry = geom;
        self
    }

    pub fn direction(mut self, dir: FlowDirection) -> Self {
        self.direction = dir;
        self
    }

    pub fn flowing(mut self, flowing: bool) -> Self {
        self.flowing = flowing;
        self
    }

    pub fn flow_phase(mut self, phase: f32) -> Self {
        self.flow_phase = phase;
        self
    }

    pub fn fluid_color(mut self, color: Color) -> Self {
        self.fluid_color = Some(color);
        self
    }

    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.width = width.clamp(32.0, 420.0);
        self.height = height.clamp(32.0, 260.0);
        self
    }

    pub fn diameter(mut self, d: f32) -> Self {
        self.diameter = d.clamp(6.0, 28.0);
        self
    }

    pub fn show_arrows(mut self, show: bool) -> Self {
        self.show_arrows = show;
        self
    }

    pub fn parts(mut self, parts: PartModifiers<PipeFlowPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let (w, h) = (self.width, self.height);
        let (mx, my) = (w * 0.5, h * 0.5);
        let d = self.diameter.min(w.min(h) - 6.0);
        let wall = if theme.dark { hex(0x4B5563) } else { hex(0x8C9AA8) };
        let core = if theme.dark { hex(0x1E2630) } else { hex(0xDCE3EB) };
        let active_flow = self.flowing && self.direction != FlowDirection::Stopped;
        let fluid = self.fluid_color.unwrap_or(theme.primary.base);
        let dash_c = if active_flow { fluid } else { core };

        let arms: Vec<[[f32; 2]; 2]> = match self.geometry {
            PipeGeometry::StraightHorizontal => vec![[[0.0, my], [w, my]]],
            PipeGeometry::StraightVertical => vec![[[mx, 0.0], [mx, h]]],
            PipeGeometry::ElbowNE => vec![[[mx, 0.0], [mx, my]], [[mx, my], [w, my]]],
            PipeGeometry::ElbowNW => vec![[[mx, 0.0], [mx, my]], [[mx, my], [0.0, my]]],
            PipeGeometry::ElbowSE => vec![[[mx, h], [mx, my]], [[mx, my], [w, my]]],
            PipeGeometry::ElbowSW => vec![[[mx, h], [mx, my]], [[mx, my], [0.0, my]]],
            PipeGeometry::TeeTop => vec![[[0.0, my], [w, my]], [[mx, my], [mx, 0.0]]],
            PipeGeometry::TeeBottom => vec![[[0.0, my], [w, my]], [[mx, my], [mx, h]]],
            PipeGeometry::TeeLeft => vec![[[mx, 0.0], [mx, h]], [[mx, my], [0.0, my]]],
            PipeGeometry::TeeRight => vec![[[mx, 0.0], [mx, h]], [[mx, my], [w, my]]],
        };

        let mut sh = Shape::with_capacity(arms.len() * 4 + 8).view_box(w, h);
        for &[p0, p1] in &arms {
            sh = sh.segment(p0, p1, d, LineCap::Round, wall);
        }
        for &[p0, p1] in &arms {
            sh = sh.segment(p0, p1, (d - 4.0).max(3.0), LineCap::Round, core);
        }
        if active_flow {
            let phase_signed = match self.direction {
                FlowDirection::Forward => self.flow_phase.rem_euclid(1.0),
                FlowDirection::Reverse => (1.0 - self.flow_phase.rem_euclid(1.0)).rem_euclid(1.0),
                FlowDirection::Stopped => 0.0,
            };
            for &[p0, p1] in &arms {
                let dx = p1[0] - p0[0];
                let dy = p1[1] - p0[1];
                let seg_len = (dx * dx + dy * dy).sqrt().max(1.0);
                let ux = dx / seg_len;
                let uy = dy / seg_len;
                let step = 18.0_f32;
                let offset = phase_signed * step;
                let mut s = offset - step;
                while s < seg_len {
                    let s0 = s.max(2.0);
                    let s1 = (s + 8.0).min(seg_len - 2.0);
                    if s1 > s0 + 1.0 {
                        sh = sh.segment(
                            [p0[0] + ux * s0, p0[1] + uy * s0],
                            [p0[0] + ux * s1, p0[1] + uy * s1],
                            (d * 0.34).max(2.5),
                            LineCap::Round,
                            dash_c,
                        );
                    }
                    s += step;
                }
                if self.show_arrows && seg_len >= 28.0 {
                    let mid = (phase_signed * seg_len).clamp(12.0, seg_len - 12.0);
                    let ax = p0[0] + ux * mid;
                    let ay = p0[1] + uy * mid;
                    let dir_sign = if self.direction == FlowDirection::Reverse {
                        -1.0
                    } else {
                        1.0
                    };
                    let fux = ux * dir_sign;
                    let fuy = uy * dir_sign;
                    let nx = -fuy;
                    let ny = fux;
                    sh = sh.fill(
                        vec![
                            [ax + fux * 5.5, ay + fuy * 5.5],
                            [ax - fux * 3.5 + nx * 4.2, ay - fuy * 3.5 + ny * 4.2],
                            [ax - fux * 3.5 - nx * 4.2, ay - fuy * 3.5 - ny * 4.2],
                        ],
                        if theme.dark {
                            Color::WHITE.alpha(0.95)
                        } else {
                            hex(0x002C8C)
                        },
                    );
                }
            }
        }

        let pipe = el()
            .key(self.key)
            .size(w, h)
            .shrink_by(0.0)
            .inert()
            .shape(sh);
        self.parts.apply_root(self.parts.apply_part(PipeFlowPart::Pipe, pipe, theme), theme)
    }
}
