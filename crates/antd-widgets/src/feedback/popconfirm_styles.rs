//! Semantic sub-part customization, `styles` / `styles_fn` descriptors, and button props
//! (`ok_button_props` / `cancel_button_props`) for [`super::Popconfirm`].

use rune::{Color, El, Tx, TxHandler};

use crate::general::{Button, ButtonPart, ButtonType};
use crate::primitives::PartModifiers;
use crate::theme::AntTheme;
use crate::types::{ComponentSize, Placement};

/// Semantic sub-parts of [`super::Popconfirm`] customizable via [`PartModifiers<PopconfirmPart>`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PopconfirmPart {
    Root,
    Trigger,
    Card,
    Arrow,
    Icon,
    Title,
    Description,
    Footer,
    OkButton,
    CancelButton,
}

/// Resolved prop snapshot passed to [`super::Popconfirm::styles_fn`] (Ant Design v6.0 semantic `info.props`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PopconfirmStyleInfo {
    pub placement: Placement,
    pub arrow: bool,
    pub disabled: bool,
    pub open: bool,
    pub show_cancel: bool,
}

/// Semantic style overrides for [`super::Popconfirm`] (`root`, `container`, `icon`, `title`, `content`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PopconfirmStyles {
    pub root_padding: Option<f32>,
    pub root_bg: Option<Color>,
    pub container_bg: Option<Color>,
    pub container_padding: Option<f32>,
    pub container_radius: Option<f32>,
    pub container_border: Option<(f32, Color)>,
    pub container_shadow_alpha: Option<f32>,
    pub icon_color: Option<Color>,
    pub icon_size: Option<f32>,
    pub title_color: Option<Color>,
    pub content_color: Option<Color>,
}

impl PopconfirmStyles {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn root_padding(mut self, padding: f32) -> Self {
        self.root_padding = Some(padding.max(0.0));
        self
    }

    pub fn root_bg(mut self, bg: Color) -> Self {
        self.root_bg = Some(bg);
        self
    }

    pub fn container_bg(mut self, bg: Color) -> Self {
        self.container_bg = Some(bg);
        self
    }

    pub fn container_padding(mut self, padding: f32) -> Self {
        self.container_padding = Some(padding.max(0.0));
        self
    }

    pub fn container_radius(mut self, radius: f32) -> Self {
        self.container_radius = Some(radius.max(0.0));
        self
    }

    pub fn container_border(mut self, width: f32, color: Color) -> Self {
        self.container_border = Some((width.max(0.0), color));
        self
    }

    pub fn container_shadow_alpha(mut self, alpha: f32) -> Self {
        self.container_shadow_alpha = Some(alpha.clamp(0.0, 0.65));
        self
    }

    pub fn icon_color(mut self, color: Color) -> Self {
        self.icon_color = Some(color);
        self
    }

    pub fn icon_size(mut self, size: f32) -> Self {
        self.icon_size = Some(size.max(8.0));
        self
    }

    pub fn title_color(mut self, color: Color) -> Self {
        self.title_color = Some(color);
        self
    }

    pub fn content_color(mut self, color: Color) -> Self {
        self.content_color = Some(color);
        self
    }

    /// Combines `self` with `other`, letting `other`'s populated overrides take precedence.
    pub fn merge(self, other: Self) -> Self {
        Self {
            root_padding: other.root_padding.or(self.root_padding),
            root_bg: other.root_bg.or(self.root_bg),
            container_bg: other.container_bg.or(self.container_bg),
            container_padding: other.container_padding.or(self.container_padding),
            container_radius: other.container_radius.or(self.container_radius),
            container_border: other.container_border.or(self.container_border),
            container_shadow_alpha: other.container_shadow_alpha.or(self.container_shadow_alpha),
            icon_color: other.icon_color.or(self.icon_color),
            icon_size: other.icon_size.or(self.icon_size),
            title_color: other.title_color.or(self.title_color),
            content_color: other.content_color.or(self.content_color),
        }
    }
}

/// Button overrides mirroring Ant Design `okButtonProps` and `cancelButtonProps`.
#[derive(Clone, Default)]
pub struct PopconfirmButtonProps {
    pub button_type: Option<ButtonType>,
    pub danger: Option<bool>,
    pub disabled: Option<bool>,
    pub loading: Option<bool>,
    pub ghost: Option<bool>,
    pub size: Option<ComponentSize>,
    pub bg: Option<Color>,
    pub color: Option<Color>,
    pub border_color: Option<Color>,
    pub on_click: Option<TxHandler>,
    pub parts: PartModifiers<ButtonPart>,
}

impl PopconfirmButtonProps {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn button_type(mut self, button_type: ButtonType) -> Self {
        self.button_type = Some(button_type);
        self
    }

    pub fn danger(mut self, danger: bool) -> Self {
        self.danger = Some(danger);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = Some(disabled);
        self
    }

    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = Some(loading);
        self
    }

    pub fn ghost(mut self, ghost: bool) -> Self {
        self.ghost = Some(ghost);
        self
    }

    pub fn size(mut self, size: ComponentSize) -> Self {
        self.size = Some(size);
        self
    }

    pub fn bg(mut self, bg: Color) -> Self {
        self.bg = Some(bg);
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn border_color(mut self, border_color: Color) -> Self {
        self.border_color = Some(border_color);
        self
    }

    pub fn on_click<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.on_click = Some(TxHandler::new(f));
        self
    }

    pub fn on_click_handler(mut self, handler: TxHandler) -> Self {
        self.on_click = Some(handler);
        self
    }

    pub fn parts(mut self, parts: PartModifiers<ButtonPart>) -> Self {
        self.parts.extend_from(parts);
        self
    }

    pub fn map_part(
        mut self,
        part: ButtonPart,
        f: impl Fn(El, &AntTheme) -> El + 'static,
    ) -> Self {
        self.parts = self.parts.map_part(part, f);
        self
    }

    pub(super) fn apply_visuals(self, mut btn: Button) -> Button {
        if let Some(ghost) = self.ghost {
            btn = btn.ghost(ghost);
        }
        if let Some(size) = self.size {
            btn = btn.size(size);
        }
        if self.bg.is_some() || self.border_color.is_some() {
            let bg = self.bg;
            let bc = self.border_color;
            btn = btn.map_part(ButtonPart::Root, move |mut el, _| {
                if let Some(fill) = bg {
                    el = el.fill(fill).hover_fill(fill).press_fill(fill);
                }
                if let Some(border) = bc {
                    el = el
                        .border(1.0, border)
                        .hover_border(border)
                        .press_border(border)
                        .border_layout();
                }
                el
            });
        }
        if let Some(fg) = self.color {
            btn = btn
                .map_part(ButtonPart::Label, move |el, _| el.color(fg).group_color(fg))
                .map_part(ButtonPart::Icon, move |el, _| el.color(fg).group_color(fg))
                .map_part(ButtonPart::LoadingIcon, move |el, _| el.color(fg));
        }
        if !self.parts.is_empty() {
            btn = btn.parts(self.parts);
        }
        btn
    }
}
