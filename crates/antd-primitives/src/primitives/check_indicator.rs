//! Cross-crate stateless Ant Design tri-state checkbox indicator (`Unchecked`, `Checked`,
//! `Indeterminate`) shared across `antd-widgets` (`Checkbox`, `Cascader`) and `antd-desktop`
//! (`InlineCheckbox`).

use rune::{El, el};

use crate::context::UiCtx;
use crate::core_icons::CHECK;
use crate::icons::AntIcon;

/// Visual state of an Ant Design tri-state checkbox box.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CheckIndicatorState {
    #[default]
    Unchecked,
    Checked,
    Indeterminate,
}

impl CheckIndicatorState {
    /// Derives the indicator state from `(checked, indeterminate)` flags, matching Ant Design
    /// where `indeterminate` takes visual precedence over `checked`.
    pub const fn from_flags(checked: bool, indeterminate: bool) -> Self {
        if indeterminate {
            Self::Indeterminate
        } else if checked {
            Self::Checked
        } else {
            Self::Unchecked
        }
    }
}

/// Hover tinting mode applied to an enabled [`CheckIndicator`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CheckIndicatorHover {
    /// No hover styling attached directly to the box.
    #[default]
    None,
    /// Reacts to an enclosing `.hover_group_pointer()` container (`Checkbox` label row).
    Group,
    /// Reacts to pointer hover directly on the box (`InlineCheckbox` without label row).
    Direct,
}

/// Stateless visual primitive rendering the Ant Design v6 checkbox square indicator:
/// - `Checked`: `primary.base` fill/border with white `CHECK` glyph.
/// - `Indeterminate`: `color_bg_container` fill, `color_border` border, and centered primary square.
/// - `Unchecked`: `color_bg_container` fill and `color_border` border.
pub struct CheckIndicator {
    state: CheckIndicatorState,
    size: f32,
    radius: Option<f32>,
    disabled: bool,
    hover: CheckIndicatorHover,
    mark_key_prefix: Option<String>,
}

impl CheckIndicator {
    /// Creates a new [`CheckIndicator`] defaulting to standard `16x16` sizing.
    pub fn new(state: CheckIndicatorState) -> Self {
        Self {
            state,
            size: 16.0,
            radius: None,
            disabled: false,
            hover: CheckIndicatorHover::None,
            mark_key_prefix: None,
        }
    }

    /// Toggles between compact `14x14` (`true`, `Cascader` / dense grid) and standard `16x16`.
    pub fn compact(mut self, compact: bool) -> Self {
        self.size = if compact { 14.0 } else { 16.0 };
        self
    }

    /// Sets explicit square dimension in logical points.
    pub fn size(mut self, size: f32) -> Self {
        self.size = size.max(8.0);
        self
    }

    /// Overrides corner radius (defaults to `border_radius_xs` when compact, `border_radius_sm` otherwise).
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = Some(radius.max(0.0));
        self
    }

    /// Renders disabled surface and mark tokens and suppresses hover styling.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Selects how hover border/fill transitions attach (`None`, `Group`, or `Direct`).
    pub fn hover(mut self, hover: CheckIndicatorHover) -> Self {
        self.hover = hover;
        self
    }

    /// Optional key prefix attached as `"{prefix}-check"` / `"{prefix}-mixed"` on inner marks.
    pub fn mark_key_prefix(mut self, prefix: impl Into<String>) -> Self {
        self.mark_key_prefix = Some(prefix.into());
        self
    }

    /// Builds the checkbox indicator element styled from `cx.theme()`.
    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let compact = self.size <= 14.5;
        let radius = self.radius.unwrap_or(if compact {
            theme.border_radius_xs
        } else {
            theme.border_radius_sm
        });
        let tick_sz = if compact { 9.0 } else { 11.0 };
        let (sq_sz, sq_r) = if compact { (7.0, 1.0) } else { (8.0, 1.5) };
        let checked = self.state == CheckIndicatorState::Checked;

        let (bg, border) = if self.disabled {
            (theme.color_bg_container_disabled, theme.color_border)
        } else if checked {
            (theme.primary.base, theme.primary.base)
        } else {
            (theme.color_bg_container, theme.color_border)
        };

        let mut box_el = el()
            .size(self.size, self.size)
            .shrink_by(0.0)
            .radius(radius)
            .fill(bg)
            .border(1.0, border)
            .border_layout()
            .center();

        if !self.disabled {
            match (self.hover, checked) {
                (CheckIndicatorHover::Group, true) => {
                    box_el = box_el
                        .group_fill(theme.primary.hover)
                        .group_border(theme.primary.hover);
                }
                (CheckIndicatorHover::Group, false) => {
                    box_el = box_el.group_border(theme.primary.base);
                }
                (CheckIndicatorHover::Direct, true) => {
                    box_el = box_el
                        .hover_fill(theme.primary.hover)
                        .hover_border(theme.primary.hover);
                }
                (CheckIndicatorHover::Direct, false) => {
                    box_el = box_el.hover_border(theme.primary.base);
                }
                (CheckIndicatorHover::None, _) => {}
            }
        }

        match self.state {
            CheckIndicatorState::Checked => {
                let tick_c = if self.disabled {
                    theme.color_text_disabled
                } else {
                    theme.color_text_light_solid
                };
                let mut tick = AntIcon::new(&CHECK).size(tick_sz).color(tick_c).build(cx);
                if let Some(prefix) = self.mark_key_prefix {
                    tick = tick.key(format!("{prefix}-check"));
                }
                box_el = box_el.child(tick);
            }
            CheckIndicatorState::Indeterminate => {
                let mut sq = el().w(sq_sz).h(sq_sz).radius(sq_r).fill(if self.disabled {
                    theme.color_text_disabled
                } else {
                    theme.primary.base
                });
                if let Some(prefix) = self.mark_key_prefix {
                    sq = sq.key(format!("{prefix}-mixed"));
                }
                box_el = box_el.child(sq);
            }
            CheckIndicatorState::Unchecked => {}
        }

        box_el
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use rune::{Cx, Env, Runtime, row};

    use super::*;
    use crate::app_root::{AntApp, configure_cx};
    use crate::host::HeadlessHost;
    use crate::store::WidgetStore;
    use antd_tokens::{AntLocale, AntTheme, ConfigProvider};

    fn info_of<S: 'static>(rt: &Runtime<S>, key: &str) -> rune::ElementInfo {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("expected element `{key}`"))
    }

    #[test]
    fn check_indicator_renders_tri_state_disabled_compact_and_mark_keys() {
        #[derive(Default)]
        struct State {
            store: WidgetStore,
        }

        fn view(s: &State, cx: &mut Cx<State>) -> El {
            let mut theme = ConfigProvider::new().resolve();
            theme.motion = false;
            configure_cx(cx, &theme);
            let ui_cx = UiCtx::new(
                theme,
                AntLocale::en_us(),
                s.store.clone(),
                Rc::new(HeadlessHost::new()),
            );
            let body = row()
                .padding(12.0)
                .gap(8.0)
                .child(
                    CheckIndicator::new(CheckIndicatorState::Unchecked)
                        .build(&ui_cx)
                        .key("cb-u"),
                )
                .child(
                    CheckIndicator::new(CheckIndicatorState::Checked)
                        .mark_key_prefix("cb-c")
                        .build(&ui_cx)
                        .key("cb-c"),
                )
                .child(
                    CheckIndicator::new(CheckIndicatorState::from_flags(true, true))
                        .mark_key_prefix("cb-i")
                        .build(&ui_cx)
                        .key("cb-i"),
                )
                .child(
                    CheckIndicator::new(CheckIndicatorState::Indeterminate)
                        .compact(true)
                        .disabled(true)
                        .mark_key_prefix("cb-cd")
                        .build(&ui_cx)
                        .key("cb-cd"),
                );
            AntApp::new(body).build(&ui_cx)
        }

        let theme = AntTheme::light();
        let mut rt = Runtime::new(State::default(), view, (240.0, 80.0), Env::new(true, 1.0));
        rt.frame(0.0);

        let u = info_of(&rt, "cb-u");
        assert_eq!(u.fill, theme.color_bg_container);
        assert_eq!(u.rect[2], 16.0);

        let c = info_of(&rt, "cb-c");
        assert_eq!(c.fill, theme.primary.base);
        assert!(rt.elements().iter().any(|e| e.key.as_deref() == Some("cb-c-check")));

        let i = info_of(&rt, "cb-i");
        assert_eq!(i.fill, theme.color_bg_container);
        let i_mark = info_of(&rt, "cb-i-mixed");
        assert_eq!(i_mark.rect[2], 8.0);
        assert_eq!(i_mark.rect[3], 8.0);
        assert_eq!(i_mark.fill, theme.primary.base);

        let cd = info_of(&rt, "cb-cd");
        assert_eq!(cd.fill, theme.color_bg_container_disabled);
        assert_eq!(cd.rect[2], 14.0);
        let cd_mark = info_of(&rt, "cb-cd-mixed");
        assert_eq!(cd_mark.rect[2], 7.0);
        assert_eq!(cd_mark.rect[3], 7.0);
        assert_eq!(cd_mark.fill, theme.color_text_disabled);
    }
}
