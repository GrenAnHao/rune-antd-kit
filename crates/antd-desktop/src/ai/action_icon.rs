//! Compact square icon action button ([`ActionIcon`]) with `Text` / `Filled` / `Outlined` /
//! `Borderless` variants, active/danger/loading states, keyboard-only focus ring, and anchored
//! floating tooltip popup (`PopupFrame`).

use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::core_icons;
use antd_primitives::icons::AntIcon;
use antd_primitives::primitives::{IconSource, PartModifiers};
use antd_primitives::AntThemeExt;
use antd_tokens::alpha_over;
use antd_tokens::theme::AntTheme;
use antd_tokens::types::{ComponentSize, Placement};
use rune::{Anim, Color, Cursor, Curve, Easing, El, StateAccess, Tx, TxHandler, el, row, text};

/// Visual surface style for [`ActionIcon`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ActionIconVariant {
    #[default]
    Borderless,
    Text,
    Filled,
    Outlined,
}

/// Size preset (or custom square pixel dimension) for [`ActionIcon`].
#[derive(Clone, Copy, Debug, PartialEq)]
#[derive(Default)]
pub enum ActionIconSize {
    /// `24×24` box with `14px` icon.
    Small,
    /// `30×30` box with `16px` icon.
    #[default]
    Middle,
    /// `36×36` box with `18px` icon.
    Large,
    /// Custom square box size (clamped to `>= 18.0`), scaling icon proportionally.
    Custom(f32),
}


impl From<ComponentSize> for ActionIconSize {
    fn from(size: ComponentSize) -> Self {
        match size {
            ComponentSize::Small => Self::Small,
            ComponentSize::Middle => Self::Middle,
            ComponentSize::Large => Self::Large,
        }
    }
}

impl ActionIconSize {
    /// Outer square edge length in logical points.
    pub fn box_px(self) -> f32 {
        match self {
            Self::Small => 24.0,
            Self::Middle => 30.0,
            Self::Large => 36.0,
            Self::Custom(px) if px.is_finite() => px.max(18.0),
            Self::Custom(_) => 30.0,
        }
    }

    /// Inner icon edge length in logical points.
    pub fn icon_px(self) -> f32 {
        match self {
            Self::Small => 14.0,
            Self::Middle => 16.0,
            Self::Large => 18.0,
            Self::Custom(px) => (self.box_px() * 0.54).clamp(12.0, px.max(18.0) - 6.0),
        }
    }

    /// Corner radius derived from theme tokens.
    pub fn radius(self, theme: &AntTheme) -> f32 {
        match self {
            Self::Small => theme.border_radius_sm,
            Self::Middle => theme.border_radius,
            Self::Large => theme.border_radius_lg,
            Self::Custom(_) => {
                if self.box_px() <= 24.0 {
                    theme.border_radius_sm
                } else {
                    theme.border_radius
                }
            }
        }
    }
}

/// Semantic sub-parts exposed by [`ActionIcon`] for [`PartModifiers`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ActionIconPart {
    Root,
    Icon,
    Tooltip,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct ActionIconHoverState {
    hovered: bool,
}

pub type ActionIconPressFn = Rc<dyn Fn(StateAccess<'_>, &mut Tx)>;

/// Compact square icon button tailored for AI toolbars, message action bars, and icon rails.
pub struct ActionIcon {
    key: String,
    icon: IconSource,
    label: Option<String>,
    tooltip: Option<String>,
    tooltip_placement: Placement,
    variant: ActionIconVariant,
    size: ActionIconSize,
    icon_size_override: Option<f32>,
    active: bool,
    danger: bool,
    disabled: bool,
    loading: bool,
    preserve_focus: bool,
    color_override: Option<Color>,
    bg_override: Option<Color>,
    radius_override: Option<f32>,
    selected_role: Option<bool>,
    role: &'static str,
    on_press: Option<ActionIconPressFn>,
    parts: PartModifiers<ActionIconPart>,
}

impl ActionIcon {
    /// Creates an [`ActionIcon`] keyed `key` rendering `icon`.
    pub fn new(key: impl Into<String>, icon: impl Into<IconSource>) -> Self {
        Self {
            key: key.into(),
            icon: icon.into(),
            label: None,
            tooltip: None,
            tooltip_placement: Placement::Top,
            variant: ActionIconVariant::Borderless,
            size: ActionIconSize::Middle,
            icon_size_override: None,
            active: false,
            danger: false,
            disabled: false,
            loading: false,
            preserve_focus: false,
            color_override: None,
            bg_override: None,
            radius_override: None,
            selected_role: None,
            role: "button",
            on_press: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn variant(mut self, variant: ActionIconVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn size(mut self, size: impl Into<ActionIconSize>) -> Self {
        self.size = size.into();
        self
    }

    pub fn icon_size(mut self, px: f32) -> Self {
        if px.is_finite() && px > 0.0 {
            self.icon_size_override = Some(px);
        }
        self
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn tooltip(mut self, tip: impl Into<String>) -> Self {
        let tip = tip.into();
        if self.label.is_none() {
            self.label = Some(tip.clone());
        }
        self.tooltip = Some(tip);
        self
    }

    pub fn tooltip_placement(mut self, placement: Placement) -> Self {
        self.tooltip_placement = placement;
        self
    }

    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    pub fn danger(mut self, danger: bool) -> Self {
        self.danger = danger;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    pub fn preserve_focus_on_press(mut self, preserve: bool) -> Self {
        self.preserve_focus = preserve;
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color_override = Some(color);
        self
    }

    pub fn bg(mut self, bg: Color) -> Self {
        self.bg_override = Some(bg);
        self
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.radius_override = Some(radius.max(0.0));
        self
    }

    pub fn role(mut self, role: &'static str) -> Self {
        self.role = role;
        self
    }

    pub fn a11y_selected(mut self, selected: bool) -> Self {
        self.selected_role = Some(selected);
        self
    }

    pub fn on_press<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.on_press = Some(Rc::new(move |sa, tx| f(sa.downcast::<S>(), tx)));
        self
    }

    pub fn on_press_handler(mut self, handler: TxHandler) -> Self {
        self.on_press = Some(Rc::new(move |sa, tx| handler.call(sa, tx)));
        self
    }

    pub fn on_press_any(mut self, f: impl Fn(&mut Tx) + 'static) -> Self {
        self.on_press = Some(Rc::new(move |_, tx| f(tx)));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<ActionIconPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn map_root(mut self, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self {
        self.parts.push_root(f);
        self
    }

    pub fn map_part(
        mut self,
        part: ActionIconPart,
        f: impl Fn(El, &AntTheme) -> El + 'static,
    ) -> Self {
        self.parts.push_part(part, f);
        self
    }

    /// Builds the interactive [`ActionIcon`] element.
    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();

        let box_px = self.size.box_px();
        let icon_px = self.icon_size_override.unwrap_or_else(|| self.size.icon_px());
        let radius = self.radius_override.unwrap_or_else(|| self.size.radius(theme));
        let interactive = !self.disabled && !self.loading;

        let container_bg = if theme.dark {
            theme.color_bg_container
        } else {
            Color::WHITE
        };
        let (bg, hover_bg, border_color, fg) = resolve_palette(
            theme,
            container_bg,
            self.variant,
            self.active,
            self.danger,
            self.disabled,
        );
        let bg = self.bg_override.unwrap_or(bg);
        let fg = self.color_override.unwrap_or(fg);

        let a11y_label = self
            .label
            .clone()
            .or_else(|| self.tooltip.clone())
            .or_else(|| self.icon.name().map(str::to_owned))
            .unwrap_or_else(|| "Action".to_owned());

        let hover_state = store
            .get::<ActionIconHoverState>(&scope, &self.key)
            .unwrap_or_default();
        let show_tip = interactive && hover_state.hovered && self.tooltip.as_deref().is_some_and(|t| !t.is_empty());

        if show_tip && let Some(tip_text) = self.tooltip.clone() {
            let (side, align) = self.tooltip_placement.to_side_align();
            let tip_bg = if theme.dark {
                alpha_over(theme.color_bg_elevated, theme.color_bg_layout)
            } else {
                theme.color_bg_spotlight
            };
            let tip_fg = if theme.dark {
                theme.color_text
            } else {
                theme.color_text_light_solid
            };
            let mut tip_el = row()
                .key(format!("{}/tooltip", self.key))
                .role("tooltip")
                .px(8.0)
                .py(4.0)
                .radius(theme.border_radius_sm)
                .fill(tip_bg)
                .border(1.0, theme.color_border_secondary.alpha(if theme.dark { 0.8 } else { 0.0 }))
                .inert()
                .anchored_fit(self.key.clone(), side, align, 6.0)
                .child(text(tip_text).font(theme.font_sm()).color(tip_fg));
            tip_el = theme.apply_shadow(tip_el, &theme.box_shadow_secondary);
            tip_el = self.parts.apply_part(ActionIconPart::Tooltip, tip_el, theme);
            cx.push_popup(tip_el);
        }

        let icon_el = if self.loading {
            AntIcon::new(&core_icons::LOADING)
                .size(icon_px)
                .color(fg)
                .spin(true)
                .build(cx)
        } else {
            AntIcon::new(self.icon)
                .size(icon_px)
                .color(fg)
                .build(cx)
        };
        let icon_el = self.parts.apply_part(ActionIconPart::Icon, icon_el, theme);

        let mut btn = el()
            .key(self.key.clone())
            .role(self.role)
            .label(a11y_label)
            .size(box_px, box_px)
            .radius(radius)
            .center()
            .fill(bg)
            .focusable(interactive)
            .keyboard_focus_only()
            .press_on_return();

        if let Some(tip) = &self.tooltip {
            btn = btn.help(tip.clone());
        }
        if let Some(sel) = self.selected_role {
            btn = btn.a11y_selected(sel);
        } else if self.active {
            btn = btn.a11y_selected(true);
        }
        if let Some(bc) = border_color {
            btn = btn.border(1.0, bc).border_layout();
        }
        if self.preserve_focus {
            btn = btn.preserve_focus_on_press(true);
        }

        if interactive {
            let hover_anim = if theme.motion {
                Anim::from(Curve::tween(0.12, Easing::EASE_OUT))
            } else {
                Anim::INSTANT
            };
            btn = btn
                .cursor(Cursor::Pointer)
                .hover_group_pointer()
                .hover_fill(hover_bg)
                .press_fill(alpha_over(theme.color_fill_secondary, hover_bg))
                .hover_motion(hover_anim, hover_anim)
                .focus_ring(2.0, 1.0, theme.primary.border);

            if self.tooltip.as_deref().is_some_and(|t| !t.is_empty()) {
                let st = store.clone();
                let sc = scope.clone();
                let k = self.key.clone();
                btn = btn.on_hover_change_any(move |entered, tx| {
                    let prev = st
                        .get::<ActionIconHoverState>(&sc, &k)
                        .is_some_and(|s| s.hovered);
                    if prev == entered {
                        tx.live_only();
                    } else {
                        st.set(&sc, &k, ActionIconHoverState { hovered: entered });
                    }
                });
            }

            let on_press = self.on_press;
            let st_press = store;
            let sc_press = scope;
            let k_press = self.key;
            let has_tip = self.tooltip.is_some();
            btn = btn.on_press(TxHandler::from_erased(move |sa, tx| {
                if has_tip {
                    st_press.update(&sc_press, &k_press, ActionIconHoverState::default, |s| {
                        s.hovered = false;
                    });
                }
                if let Some(cb) = &on_press {
                    cb(sa, tx);
                } else {
                    tx.live_only();
                }
            }));
        } else {
            btn = btn.cursor(Cursor::NotAllowed).disabled(true);
        }

        self.parts.apply_root(btn.child(icon_el), theme)
    }
}

fn resolve_palette(
    theme: &AntTheme,
    surface: Color,
    variant: ActionIconVariant,
    active: bool,
    danger: bool,
    disabled: bool,
) -> (Color, Color, Option<Color>, Color) {
    if disabled {
        let bg = match variant {
            ActionIconVariant::Filled | ActionIconVariant::Outlined => {
                alpha_over(theme.color_bg_container_disabled, surface)
            }
            ActionIconVariant::Borderless | ActionIconVariant::Text => Color::TRANSPARENT,
        };
        let bdr = (variant == ActionIconVariant::Outlined).then_some(theme.color_border_secondary);
        return (bg, bg, bdr, theme.color_text_disabled);
    }

    if danger {
        let active_bg = alpha_over(theme.error.bg, surface);
        let hover_bg = alpha_over(theme.error.bg_hover, surface);
        let rest_bg = match variant {
            ActionIconVariant::Filled => active_bg,
            ActionIconVariant::Outlined => surface,
            ActionIconVariant::Borderless | ActionIconVariant::Text => {
                if active { active_bg } else { Color::TRANSPARENT }
            }
        };
        let bdr = (variant == ActionIconVariant::Outlined).then_some(theme.error.border);
        let fg = super::ensure_aa_contrast(
            theme.error.text,
            if rest_bg.a > 0.5 { rest_bg } else { surface },
            theme.dark,
        );
        return (rest_bg, hover_bg, bdr, fg);
    }

    if active {
        let bg = alpha_over(theme.primary.bg, surface);
        let hover_bg = alpha_over(theme.primary.bg_hover, surface);
        let bdr = match variant {
            ActionIconVariant::Outlined => Some(theme.primary.border),
            _ => None,
        };
        let fg = super::ensure_aa_contrast(theme.primary.text, bg, theme.dark);
        return (bg, hover_bg, bdr, fg);
    }

    match variant {
        ActionIconVariant::Borderless => (
            Color::TRANSPARENT,
            alpha_over(theme.color_fill_tertiary, surface),
            None,
            theme.color_text_secondary,
        ),
        ActionIconVariant::Text => (
            Color::TRANSPARENT,
            alpha_over(theme.color_fill_tertiary, surface),
            None,
            theme.color_text,
        ),
        ActionIconVariant::Filled => (
            alpha_over(theme.color_fill_tertiary, surface),
            alpha_over(theme.color_fill_secondary, surface),
            None,
            theme.color_text_secondary,
        ),
        ActionIconVariant::Outlined => (
            surface,
            alpha_over(theme.color_fill_quaternary, surface),
            Some(theme.color_border_secondary),
            theme.color_text_secondary,
        ),
    }
}
