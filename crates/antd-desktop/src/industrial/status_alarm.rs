//! Industrial pilot indicator lamps ([`StatusLamp`] / [`LedIndicator`]) and multi-severity
//! plant alarm banner ([`AlarmBanner`]).
//!
//! Strictly `0-FPS` idle by default (`LampMotion::Static` mounts zero shaders or timers).
//! Breathing / blink animations run exclusively when opted into via [`LampMotion::Pulse`] or
//! [`LampMotion::Blink`].

use std::collections::HashSet;
use std::rc::Rc;
use std::sync::OnceLock;

use antd_primitives::context::UiCtx;
use antd_primitives::core_icons;
use antd_primitives::icons::AntIcon;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::alpha_over;
use antd_tokens::types::{hex, linear_to_srgb};
use rune::{
    Color, Cursor, El, ElementShader, ShaderSpec, ShaderUniforms, StateAccess, TextStyle, Tx,
    TxHandler, col, el, row, text,
};

use super::{ensure_industrial_aa_contrast, panel_surface, recessed_surface};
use crate::locale::DesktopLocale;

/// Operational equipment status shown on [`StatusLamp`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LampState {
    Running,
    #[default]
    Standby,
    Warning,
    Fault,
    Offline,
}

/// Bezel shape of [`StatusLamp`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LampShape {
    #[default]
    Circle,
    Square,
}

/// Optional illumination cadence for [`StatusLamp`].
/// Defaults to [`LampMotion::Static`] for strict `0-FPS` idle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LampMotion {
    #[default]
    Static,
    Pulse,
    Blink,
}

/// Semantic sub-parts exposed by [`StatusLamp`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StatusLampPart {
    Root,
    Lens,
    Label,
}

const LAMP_PULSE_WGSL: &str = r#"
@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let p = in.uv - vec2<f32>(0.5, 0.5);
    let r = length(p);
    let is_square = u_rune.params[1u].x > 0.5;
    let blink_mode = u_rune.params[1u].y > 0.5;
    let freq = u_rune.params[1u].z;

    let d = select(
        r - 0.34,
        max(abs(p.x), abs(p.y)) - 0.30,
        is_square
    );
    let wave = select(
        0.55 + 0.45 * sin(u_rune.time * freq * 6.2831853),
        step(0.0, sin(u_rune.time * freq * 6.2831853)) * 0.85 + 0.15,
        blink_mode
    );
    let body = clamp(0.5 - d * max(u_rune.pixel_size.x, 8.0) * 0.85, 0.0, 1.0);
    let glow = exp(-max(d, 0.0) * 10.0) * 0.48 * wave;
    let rgb = u_rune.params[0u].rgb;
    let core_a = body * (0.45 + 0.55 * wave);
    let a = clamp(max(core_a, glow), 0.0, 1.0);
    let spec = clamp(1.0 - length(p - vec2<f32>(-0.11, -0.11)) * 5.2, 0.0, 1.0) * body * 0.55;
    let final_rgb = clamp(rgb + vec3<f32>(spec), vec3<f32>(0.0), vec3<f32>(1.0));
    return rune_from_srgb(vec4<f32>(final_rgb, a));
}
"#;

static LAMP_SHADER: OnceLock<ShaderSpec> = OnceLock::new();

pub(crate) fn shader_spec() -> ShaderSpec {
    LAMP_SHADER
        .get_or_init(|| ShaderSpec::new(LAMP_PULSE_WGSL))
        .clone()
}

fn lamp_shader_spec() -> ShaderSpec {
    shader_spec()
}

/// Pilot light / LED status indicator supporting `Running`, `Standby`, `Warning`, `Fault`, and
/// `Offline` states in circular or square bezels with optional low-frequency breathing/blink.
pub struct StatusLamp {
    key: String,
    state: LampState,
    shape: LampShape,
    motion: LampMotion,
    size: f32,
    label: Option<String>,
    sub_label: Option<String>,
    parts: PartModifiers<StatusLampPart>,
}

impl StatusLamp {
    pub fn new(key: impl Into<String>, state: LampState) -> Self {
        Self {
            key: key.into(),
            state,
            shape: LampShape::Circle,
            motion: LampMotion::Static,
            size: 14.0,
            label: None,
            sub_label: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn shape(mut self, shape: LampShape) -> Self {
        self.shape = shape;
        self
    }

    pub fn motion(mut self, motion: LampMotion) -> Self {
        self.motion = motion;
        self
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size.clamp(8.0, 36.0);
        self
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn sub_label(mut self, sub: impl Into<String>) -> Self {
        self.sub_label = Some(sub.into());
        self
    }

    pub fn parts(mut self, parts: PartModifiers<StatusLampPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().industrial;
        let bg = panel_surface(theme);
        let (core, state_text) = match self.state {
            LampState::Running => (hex(0x52C41A), loc.lamp_running.as_str()),
            LampState::Standby => (hex(0x1677FF), loc.lamp_standby.as_str()),
            LampState::Warning => (hex(0xFAAD14), loc.lamp_warning.as_str()),
            LampState::Fault => (hex(0xFF4D4F), loc.lamp_fault.as_str()),
            LampState::Offline => (
                if theme.dark {
                    hex(0x596573)
                } else {
                    hex(0x8C96A0)
                },
                loc.lamp_offline.as_str(),
            ),
        };
        let is_square = self.shape == LampShape::Square;
        let outer_sz = self.size;
        let r = if is_square { outer_sz * 0.24 } else { outer_sz * 0.5 };
        let build_static_lens = || {
            // Pure static anti-aliased bezel + diode lens (strict 0-FPS idle, zero thin circle borders).
            let bezel_bg = if theme.dark {
                hex(0x2B343D)
            } else {
                hex(0xD8DFE6)
            };
            let diode_sz = (outer_sz * 0.72).max(5.0);
            let diode_r = if is_square {
                diode_sz * 0.22
            } else {
                diode_sz * 0.5
            };
            let spec_sz = (diode_sz * 0.28).max(2.0);
            el().key(format!("{}/lens", self.key))
                .size(outer_sz, outer_sz)
                .radius(r)
                .fill(bezel_bg)
                .center()
                .shrink_by(0.0)
                .child(
                    el().size(diode_sz, diode_sz)
                        .radius(diode_r)
                        .fill(core)
                        .child(
                            el().pin(Some(diode_sz * 0.18), Some(diode_sz * 0.16), None, None)
                                .size(spec_sz, spec_sz)
                                .radius(spec_sz * 0.5)
                                .fill(Color::WHITE.alpha(if self.state == LampState::Offline {
                                    0.18
                                } else {
                                    0.55
                                })),
                        ),
                )
        };
        let lens = match self.motion {
            LampMotion::Static => build_static_lens(),
            LampMotion::Pulse | LampMotion::Blink => {
                let spec = lamp_shader_spec();
                let use_fallback = matches!(
                    cx.shader_status(&spec),
                    Some(rune::ShaderStatus::Pending | rune::ShaderStatus::Failed)
                );
                if use_fallback {
                    build_static_lens()
                } else {
                    let blink = self.motion == LampMotion::Blink;
                    let freq = if blink { 1.4_f32 } else { 0.65_f32 };
                    let uniforms = ShaderUniforms::new()
                        .vec4([
                            linear_to_srgb(core.r),
                            linear_to_srgb(core.g),
                            linear_to_srgb(core.b),
                            1.0,
                        ])
                        .vec4([
                            if is_square { 1.0 } else { 0.0 },
                            if blink { 1.0 } else { 0.0 },
                            freq,
                            0.0,
                        ]);
                    let box_sz = outer_sz * 1.45;
                    el().key(format!("{}/lens", self.key))
                        .size(box_sz, box_sz)
                        .shrink_by(0.0)
                        .inert()
                        .shader(ElementShader::new(spec).uniforms(uniforms).clock(true))
                }
            }
        };
        let lens = self.parts.apply_part(StatusLampPart::Lens, lens, theme);

        let mut root = row()
            .key(self.key.clone())
            .role("status")
            .label(
                self.label
                    .clone()
                    .unwrap_or_else(|| state_text.to_owned()),
            )
            .gap(7.0)
            .center_y()
            .shrink_by(0.0)
            .child(lens);

        if self.label.is_some() || self.sub_label.is_some() {
            let mut txt_col = col().gap(1.0).min_w(0.0);
            if let Some(lbl) = self.label {
                txt_col = txt_col.child(
                    text(lbl)
                        .font(TextStyle::new(12.5, 500.0).lh(16.0))
                        .color(theme.color_text)
                        .truncate(),
                );
            }
            if let Some(sub) = self.sub_label {
                let sub_fg = ensure_industrial_aa_contrast(theme.color_text_tertiary, bg, theme.dark);
                txt_col = txt_col.child(
                    text(sub)
                        .font(TextStyle::new(11.0, 400.0).lh(14.0))
                        .color(sub_fg)
                        .truncate(),
                );
            }
            root = root.child(self.parts.apply_part(StatusLampPart::Label, txt_col, theme));
        }

        self.parts.apply_root(root, theme)
    }
}

/// Alias constructor matching common SCADA naming (`LedIndicator::new`).
pub struct LedIndicator;

impl LedIndicator {
    #[allow(clippy::new_ret_no_self)]
    pub fn new(key: impl Into<String>, state: LampState) -> StatusLamp {
        StatusLamp::new(key, state)
    }
}

/// Alarm severity level rendered by [`AlarmBanner`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AlarmSeverity {
    #[default]
    Info = 0,
    Warning = 1,
    Critical = 2,
}

/// Single plant alarm entry displayed in [`AlarmBanner`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AlarmEntry {
    pub id: String,
    pub severity: AlarmSeverity,
    pub timestamp: String,
    pub tag: String,
    pub source: String,
    pub message: String,
    pub acknowledged: bool,
    pub silenced: bool,
}

impl AlarmEntry {
    pub fn new(
        id: impl Into<String>,
        severity: AlarmSeverity,
        timestamp: impl Into<String>,
        tag: impl Into<String>,
        source: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            severity,
            timestamp: timestamp.into(),
            tag: tag.into(),
            source: source.into(),
            message: message.into(),
            acknowledged: false,
            silenced: false,
        }
    }

    pub fn acknowledged(mut self, ack: bool) -> Self {
        self.acknowledged = ack;
        self
    }

    pub fn silenced(mut self, silenced: bool) -> Self {
        self.silenced = silenced;
        self
    }
}

#[derive(Clone, Debug, Default)]
struct AlarmBannerUiState {
    expanded: bool,
    acked_ids: HashSet<String>,
    cleared_ids: HashSet<String>,
    silenced: bool,
}

/// Semantic sub-parts exposed by [`AlarmBanner`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AlarmBannerPart {
    Root,
    Summary,
    Actions,
    List,
}

pub type AlarmAckFn = Rc<dyn Fn(StateAccess<'_>, &str, &mut Tx)>;
pub type AlarmSilenceFn = Rc<dyn Fn(StateAccess<'_>, bool, &mut Tx)>;
pub type AlarmClearFn = Rc<dyn Fn(StateAccess<'_>, &mut Tx)>;

/// Industrial alarm banner with severity summary, timestamps, tag/source codes, unacked badge,
/// expandable detail list, and `Ack` / `Silence` / `Clear` actions.
pub struct AlarmBanner {
    key: String,
    alarms: Vec<AlarmEntry>,
    silenced: Option<bool>,
    default_expanded: bool,
    on_ack: Option<AlarmAckFn>,
    on_ack_all: Option<AlarmClearFn>,
    on_silence: Option<AlarmSilenceFn>,
    on_clear: Option<AlarmClearFn>,
    parts: PartModifiers<AlarmBannerPart>,
}

impl AlarmBanner {
    pub fn new(key: impl Into<String>, alarms: Vec<AlarmEntry>) -> Self {
        Self {
            key: key.into(),
            alarms,
            silenced: None,
            default_expanded: false,
            on_ack: None,
            on_ack_all: None,
            on_silence: None,
            on_clear: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn silenced(mut self, silenced: bool) -> Self {
        self.silenced = Some(silenced);
        self
    }

    pub fn default_expanded(mut self, expanded: bool) -> Self {
        self.default_expanded = expanded;
        self
    }

    pub fn on_ack<S: 'static>(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        self.on_ack = Some(Rc::new(move |sa, id, tx| f(sa.downcast::<S>(), id, tx)));
        self
    }

    pub fn on_ack_all<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.on_ack_all = Some(Rc::new(move |sa, tx| f(sa.downcast::<S>(), tx)));
        self
    }

    pub fn on_silence<S: 'static>(mut self, f: impl Fn(&mut S, bool, &mut Tx) + 'static) -> Self {
        self.on_silence = Some(Rc::new(move |sa, sil, tx| f(sa.downcast::<S>(), sil, tx)));
        self
    }

    pub fn on_clear<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.on_clear = Some(Rc::new(move |sa, tx| f(sa.downcast::<S>(), tx)));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<AlarmBannerPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().industrial;
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();

        let ui = store
            .get::<AlarmBannerUiState>(&scope, &self.key)
            .unwrap_or_default();
        let is_ctrl_ack = self.on_ack.is_some() || self.on_ack_all.is_some();
        let is_ctrl_clear = self.on_clear.is_some();
        let is_ctrl_sil = self.silenced.is_some();

        let active_alarms: Vec<(AlarmEntry, bool)> = self
            .alarms
            .into_iter()
            .filter(|a| is_ctrl_clear || !ui.cleared_ids.contains(&a.id))
            .map(|a| {
                let ack = a.acknowledged || (!is_ctrl_ack && ui.acked_ids.contains(&a.id));
                (a, ack)
            })
            .collect();

        let silenced = self.silenced.unwrap_or(ui.silenced);
        let unacked_count = active_alarms.iter().filter(|(_, ack)| !*ack).count();
        let top_severity = active_alarms
            .iter()
            .map(|(a, ack)| (a.severity, !*ack))
            .max_by_key(|&(sev, unack)| (unack, sev));

        let base_panel = panel_surface(theme);
        let (accent, border_c, tint_bg, sev_icon, sev_text) = match top_severity {
            Some((AlarmSeverity::Critical, _)) => (
                theme.error.base,
                theme.error.border,
                alpha_over(theme.error.base.alpha(if theme.dark { 0.14 } else { 0.08 }), base_panel),
                &core_icons::CLOSE_CIRCLE,
                loc.alarm_critical.as_str(),
            ),
            Some((AlarmSeverity::Warning, _)) => (
                theme.warning.base,
                theme.warning.border,
                alpha_over(theme.warning.base.alpha(if theme.dark { 0.14 } else { 0.09 }), base_panel),
                &core_icons::WARNING,
                loc.alarm_warning.as_str(),
            ),
            Some((AlarmSeverity::Info, _)) => (
                theme.info.base,
                theme.info.border,
                alpha_over(theme.info.base.alpha(if theme.dark { 0.12 } else { 0.07 }), base_panel),
                &core_icons::INFO_CIRCLE,
                loc.alarm_info.as_str(),
            ),
            None => (
                theme.success.base,
                theme.success.border,
                alpha_over(theme.success.base.alpha(if theme.dark { 0.10 } else { 0.07 }), base_panel),
                &core_icons::CHECK_CIRCLE,
                loc.lamp_running.as_str(),
            ),
        };
        let accent_fg = ensure_industrial_aa_contrast(accent, tint_bg, theme.dark);
        let dim_fg = ensure_industrial_aa_contrast(theme.color_text_secondary, tint_bg, theme.dark);

        let expanded = ui.expanded || self.default_expanded;

        let summary_content = if let Some((lead, _)) = active_alarms
            .iter()
            .max_by_key(|(a, ack)| (!*ack, a.severity))
        {
            row()
                .grow(1.0)
                .min_w(240.0)
                .gap(6.0)
                .center_y()
                .child(
                    AntIcon::new(sev_icon)
                        .size(15.0)
                        .color(accent_fg)
                        .build(cx)
                        .shrink_by(0.0),
                )
                .child({
                    let pill_fill = accent.alpha(0.18);
                    let pill_bg = alpha_over(pill_fill, tint_bg);
                    let pill_fg = ensure_industrial_aa_contrast(accent, pill_bg, theme.dark);
                    el().px(6.0)
                        .h(19.0)
                        .radius(4.0)
                        .fill(pill_fill)
                        .shrink_by(0.0)
                        .center()
                        .child(
                            text(sev_text)
                                .font(TextStyle::new(10.0, 700.0).lh(12.0))
                                .color(pill_fg),
                        )
                })
                .child(
                    text(lead.timestamp.clone())
                        .shrink_by(0.0)
                        .font(theme.font_tabular(11.5).lh(16.0))
                        .color(dim_fg),
                )
                .child(
                    text(format!("{} · {}", lead.tag, lead.source))
                        .shrink_by(0.0)
                        .font(TextStyle::new(12.0, 600.0).lh(16.0))
                        .color(theme.color_text),
                )
                .child(
                    text(lead.message.clone())
                        .grow(1.0)
                        .min_w(0.0)
                        .font(theme.font_base())
                        .color(theme.color_text)
                        .truncate(),
                )
                .child(
                    el().px(7.0)
                        .h(20.0)
                        .radius(10.0)
                        .fill(recessed_surface(theme))
                        .shrink_by(0.0)
                        .center()
                        .child(
                            text(loc.format_unacked(unacked_count))
                                .font(theme.font_tabular(11.0).lh(14.0))
                                .color(if unacked_count > 0 { accent_fg } else { dim_fg }),
                        ),
                )
        } else {
            row()
                .grow(1.0)
                .min_w(0.0)
                .gap(8.0)
                .center_y()
                .child(AntIcon::new(sev_icon).size(15.0).color(accent_fg).build(cx))
                .child(
                    text(loc.alarm_normal.clone())
                        .font(theme.font_base())
                        .color(theme.color_text),
                )
        };

        let make_btn = |key: String, label: String, primary: bool, handler: TxHandler| {
            let fill = if primary {
                accent.alpha(if theme.dark { 0.24 } else { 0.14 })
            } else {
                base_panel
            };
            let fg = if primary {
                ensure_industrial_aa_contrast(accent, fill, theme.dark)
            } else {
                theme.color_text
            };
            el().key(key)
                .role("button")
                .label(label.clone())
                .px(7.0)
                .h(24.0)
                .radius(theme.border_radius_sm)
                .fill(fill)
                .border(1.0, if primary { border_c } else { theme.color_border })
                .hover_border(theme.primary.border_hover)
                .cursor(Cursor::Pointer)
                .focusable(true)
                .keyboard_focus_only()
                .press_on_return()
                .center()
                .on_press(handler)
                .child(text(label).font(TextStyle::new(11.5, 500.0).lh(15.0)).color(fg))
        };

        let mut actions = row().gap(5.0).center_y().shrink_by(0.0).flex_wrap();
        if !active_alarms.is_empty() {
            let st_a = store.clone();
            let sc_a = scope.clone();
            let k_a = self.key.clone();
            let ids_to_ack: Vec<String> = active_alarms
                .iter()
                .filter(|(_, ack)| !*ack)
                .map(|(a, _)| a.id.clone())
                .collect();
            let cb_ack_all = self.on_ack_all.clone();
            let cb_ack_one = self.on_ack.clone();
            if unacked_count > 0 {
                actions = actions.child(make_btn(
                    format!("{}/ack-all", self.key),
                    loc.alarm_ack_all.clone(),
                    true,
                    TxHandler::from_erased(move |mut sa, tx| {
                        if !is_ctrl_ack {
                            st_a.update(&sc_a, &k_a, AlarmBannerUiState::default, |u| {
                                for id in &ids_to_ack {
                                    u.acked_ids.insert(id.clone());
                                }
                            });
                        }
                        if let Some(f) = &cb_ack_all {
                            f(sa, tx);
                        } else if let Some(f) = &cb_ack_one {
                            for id in &ids_to_ack {
                                f(sa.reborrow(), id, tx);
                            }
                        }
                    }),
                ));
            }

            let st_s = store.clone();
            let sc_s = scope.clone();
            let k_s = self.key.clone();
            let cb_s = self.on_silence.clone();
            let next_sil = !silenced;
            actions = actions.child(make_btn(
                format!("{}/silence", self.key),
                if silenced {
                    loc.alarm_silenced.clone()
                } else {
                    loc.alarm_silence.clone()
                },
                false,
                TxHandler::from_erased(move |sa, tx| {
                    if !is_ctrl_sil {
                        st_s.update(&sc_s, &k_s, AlarmBannerUiState::default, |u| {
                            u.silenced = next_sil;
                        });
                    }
                    if let Some(f) = &cb_s {
                        f(sa, next_sil, tx);
                    }
                }),
            ));

            let st_c = store.clone();
            let sc_c = scope.clone();
            let k_c = self.key.clone();
            let ids_to_clear: Vec<String> = active_alarms
                .iter()
                .filter(|(_, ack)| *ack)
                .map(|(a, _)| a.id.clone())
                .collect();
            let cb_c = self.on_clear.clone();
            if active_alarms.iter().any(|(_, ack)| *ack) {
                actions = actions.child(make_btn(
                    format!("{}/clear", self.key),
                    loc.alarm_clear_acked.clone(),
                    false,
                    TxHandler::from_erased(move |sa, tx| {
                        if !is_ctrl_clear {
                            st_c.update(&sc_c, &k_c, AlarmBannerUiState::default, |u| {
                                for id in &ids_to_clear {
                                    u.cleared_ids.insert(id.clone());
                                }
                            });
                        }
                        if let Some(f) = &cb_c {
                            f(sa, tx);
                        }
                    }),
                ));
            }

            if active_alarms.len() > 1 {
                let st_e = store.clone();
                let sc_e = scope.clone();
                let k_e = self.key.clone();
                let next_exp = !ui.expanded;
                actions = actions.child(make_btn(
                    format!("{}/expand", self.key),
                    if expanded {
                        loc.alarm_collapse.clone()
                    } else {
                        loc.alarm_expand.clone()
                    },
                    false,
                    TxHandler::from_erased(move |_, _| {
                        st_e.update(&sc_e, &k_e, AlarmBannerUiState::default, |u| {
                            u.expanded = next_exp;
                        });
                    }),
                ));
            }
        }
        let actions = self
            .parts
            .apply_part(AlarmBannerPart::Actions, actions, theme);

        let summary_row = row()
            .key(format!("{}/summary", self.key))
            .w_full()
            .min_w(0.0)
            .justify_between()
            .center_y()
            .flex_wrap()
            .gap(10.0)
            .child(summary_content)
            .child(actions);
        let summary_row = self
            .parts
            .apply_part(AlarmBannerPart::Summary, summary_row, theme);

        let mut root = col()
            .key(self.key.clone())
            .role("alert")
            .w_full()
            .min_w(0.0)
            .px(12.0)
            .py(10.0)
            .gap(8.0)
            .radius(theme.border_radius_lg)
            .fill(tint_bg)
            .border(1.0, border_c)
            .border_sides([1.0, 1.0, 1.0, 4.0], accent)
            .child(summary_row);

        if expanded && !active_alarms.is_empty() {
            let mut list = col()
                .key(format!("{}/list", self.key))
                .w_full()
                .min_w(0.0)
                .pt(6.0)
                .gap(5.0)
                .border_sides([1.0, 0.0, 0.0, 0.0], border_c.alpha(0.6));
            for (entry, is_ack) in &active_alarms {
                let row_c = match entry.severity {
                    AlarmSeverity::Critical => theme.error.base,
                    AlarmSeverity::Warning => theme.warning.base,
                    AlarmSeverity::Info => theme.info.base,
                };
                let row_fg = ensure_industrial_aa_contrast(row_c, tint_bg, theme.dark);
                let aid = entry.id.clone();
                let st_i = store.clone();
                let sc_i = scope.clone();
                let k_i = self.key.clone();
                let cb_i = self.on_ack.clone();
                let mut item = row()
                    .key(format!("{}/item-{}", self.key, entry.id))
                    .w_full()
                    .min_w(0.0)
                    .px(8.0)
                    .py(5.0)
                    .gap(8.0)
                    .center_y()
                    .flex_wrap()
                    .radius(theme.border_radius_sm)
                    .fill(base_panel)
                    .opacity(if *is_ack { 0.72 } else { 1.0 })
                    .child(el().size(7.0, 7.0).radius(3.5).fill(row_c))
                    .child(
                        text(entry.timestamp.clone())
                            .font(theme.font_tabular(11.0).lh(14.0))
                            .color(ensure_industrial_aa_contrast(
                                theme.color_text_tertiary,
                                base_panel,
                                theme.dark,
                            )),
                    )
                    .child(
                        text(entry.tag.clone())
                            .font(TextStyle::new(11.5, 600.0).lh(14.0))
                            .color(row_fg),
                    )
                    .child(
                        text(entry.source.clone())
                            .font(TextStyle::new(11.5, 500.0).lh(14.0))
                            .color(theme.color_text_secondary),
                    )
                    .child(
                        text(entry.message.clone())
                            .grow(1.0)
                            .min_w(120.0)
                            .font(theme.font_sm())
                            .color(theme.color_text)
                            .truncate(),
                    );
                if !*is_ack {
                    item = item.child(make_btn(
                        format!("{}/ack-{}", self.key, entry.id),
                        loc.alarm_ack.clone(),
                        false,
                        TxHandler::from_erased(move |sa, tx| {
                            if !is_ctrl_ack {
                                st_i.update(&sc_i, &k_i, AlarmBannerUiState::default, |u| {
                                    u.acked_ids.insert(aid.clone());
                                });
                            }
                            if let Some(f) = &cb_i {
                                f(sa, &aid, tx);
                            }
                        }),
                    ));
                }
                list = list.child(item);
            }
            root = root.child(self.parts.apply_part(AlarmBannerPart::List, list, theme));
        }

        self.parts.apply_root(root, theme)
    }
}
