//! Compact vertical icon-rail navigation ([`SideNav`]) tailored for desktop AI workbenches.

use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::motion::slide_anim;
use antd_primitives::primitives::{IconSource, PartModifiers, Slot};
use antd_tokens::alpha_over;
use antd_tokens::types::Placement;
use rune::{Color, El, StateAccess, Tx, col, el, row, text};

use super::action_icon::{ActionIcon, ActionIconSize, ActionIconVariant};

/// Descriptor for one icon-rail entry in [`SideNav`].
#[derive(Clone)]
pub struct SideNavItem {
    pub id: String,
    pub label: String,
    pub icon: IconSource,
    pub badge_count: Option<u32>,
    pub badge_dot: bool,
    pub active: bool,
    pub disabled: bool,
}

impl SideNavItem {
    pub fn new(id: impl Into<String>, label: impl Into<String>, icon: impl Into<IconSource>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: icon.into(),
            badge_count: None,
            badge_dot: false,
            active: false,
            disabled: false,
        }
    }

    pub fn badge_count(mut self, count: u32) -> Self {
        self.badge_count = (count > 0).then_some(count);
        self
    }

    pub fn badge_dot(mut self, dot: bool) -> Self {
        self.badge_dot = dot;
        self
    }

    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// Semantic sub-parts exposed by [`SideNav`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SideNavPart {
    Root,
    Brand,
    Items,
    BottomItems,
    ActiveIndicator,
}

#[derive(Clone, Debug, Default)]
struct SideNavUiState {
    selected: Option<String>,
}

pub type SideNavSelectFn = Rc<dyn Fn(StateAccess<'_>, &str, &mut Tx)>;

/// Compact vertical icon rail with brand slot, main navigation items, active indicator bar,
/// floating tooltips, badges, and bottom utility actions.
pub struct SideNav {
    key: String,
    width: f32,
    brand: Option<Slot>,
    items: Vec<SideNavItem>,
    bottom_items: Vec<SideNavItem>,
    selected: Option<String>,
    default_selected: Option<String>,
    show_border: bool,
    avoid_titlebar: bool,
    top_inset: Option<f32>,
    bg_override: Option<Color>,
    on_select: Option<SideNavSelectFn>,
    on_bottom_action: Option<SideNavSelectFn>,
    parts: PartModifiers<SideNavPart>,
}

impl SideNav {
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            width: 56.0,
            brand: None,
            items: Vec::new(),
            bottom_items: Vec::new(),
            selected: None,
            default_selected: None,
            show_border: true,
            avoid_titlebar: false,
            top_inset: None,
            bg_override: None,
            on_select: None,
            on_bottom_action: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn width(mut self, width: f32) -> Self {
        if width.is_finite() {
            self.width = width.clamp(44.0, 96.0);
        }
        self
    }

    pub fn brand(mut self, brand: impl Into<Slot>) -> Self {
        self.brand = Some(brand.into());
        self
    }

    pub fn items(mut self, items: impl IntoIterator<Item = SideNavItem>) -> Self {
        self.items = items.into_iter().collect();
        self
    }

    pub fn item(mut self, item: SideNavItem) -> Self {
        self.items.push(item);
        self
    }

    pub fn bottom_items(mut self, items: impl IntoIterator<Item = SideNavItem>) -> Self {
        self.bottom_items = items.into_iter().collect();
        self
    }

    pub fn bottom_item(mut self, item: SideNavItem) -> Self {
        self.bottom_items.push(item);
        self
    }

    pub fn selected(mut self, id: impl Into<String>) -> Self {
        self.selected = Some(id.into());
        self
    }

    pub fn default_selected(mut self, id: impl Into<String>) -> Self {
        self.default_selected = Some(id.into());
        self
    }

    pub fn show_border(mut self, show: bool) -> Self {
        self.show_border = show;
        self
    }

    /// Adds top padding matching the host window's frameless titlebar inset when enabled.
    pub fn avoid_titlebar(mut self, avoid: bool) -> Self {
        self.avoid_titlebar = avoid;
        self
    }

    pub fn top_inset(mut self, inset: f32) -> Self {
        self.top_inset = (inset.is_finite() && inset >= 0.0).then_some(inset);
        self
    }

    pub fn bg(mut self, bg: Color) -> Self {
        self.bg_override = Some(bg);
        self
    }

    pub fn on_select<S: 'static>(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        self.on_select = Some(Rc::new(move |sa, id, tx| f(sa.downcast::<S>(), id, tx)));
        self
    }

    pub fn on_bottom_action<S: 'static>(
        mut self,
        f: impl Fn(&mut S, &str, &mut Tx) + 'static,
    ) -> Self {
        self.on_bottom_action = Some(Rc::new(move |sa, id, tx| {
            f(sa.downcast::<S>(), id, tx);
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<SideNavPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();

        let is_controlled = self.selected.is_some();
        let ui = store
            .get::<SideNavUiState>(&scope, &self.key)
            .unwrap_or_default();
        let active_id = self
            .selected
            .or(ui.selected)
            .or(self.default_selected)
            .or_else(|| self.items.first().map(|i| i.id.clone()));

        let bg = self.bg_override.unwrap_or_else(|| {
            if theme.dark {
                alpha_over(theme.color_bg_layout, Color::BLACK)
            } else {
                alpha_over(theme.color_fill_quaternary, Color::WHITE)
            }
        });
        let top_pad = self
            .top_inset
            .unwrap_or_else(|| {
                if self.avoid_titlebar {
                    cx.window_chrome().map_or(0.0, |w| w.insets.height)
                } else {
                    0.0
                }
            })
            + 12.0;

        let mut top_section = col()
            .key(format!("{}/top", self.key))
            .w_full()
            .items_center()
            .gap(12.0);

        if let Some(brand) = self.brand {
            let b_el = el()
                .key(format!("{}/brand", self.key))
                .w(36.0)
                .h(36.0)
                .center()
                .child(brand.render_el(cx));
            top_section = top_section.child(self.parts.apply_part(SideNavPart::Brand, b_el, theme));
        }

        let matched_key = format!("{}-ink", self.key);
        let mut items_col = col()
            .key(format!("{}/items", self.key))
            .w_full()
            .items_center()
            .gap(6.0);

        for item in self.items {
            let is_active = !item.disabled && active_id.as_deref() == Some(item.id.as_str());
            let item_id = item.id.clone();
            let st = store.clone();
            let sc = scope.clone();
            let k = self.key.clone();
            let cb = self.on_select.clone();

            let mut btn = ActionIcon::new(format!("{}/item-{}", self.key, item.id), item.icon)
                .role("tab")
                .size(ActionIconSize::Large)
                .variant(if is_active {
                    ActionIconVariant::Filled
                } else {
                    ActionIconVariant::Borderless
                })
                .active(is_active)
                .a11y_selected(is_active)
                .disabled(item.disabled)
                .tooltip(item.label)
                .tooltip_placement(Placement::Right);

            if !item.disabled {
                btn = btn.on_press_handler(rune::TxHandler::from_erased(move |sa, tx| {
                    if !is_controlled {
                        st.update(&sc, &k, SideNavUiState::default, |s| {
                            s.selected = Some(item_id.clone());
                        });
                    }
                    if let Some(f) = &cb {
                        f(sa, &item_id, tx);
                    }
                }));
            }

            let mut slot_wrap = row()
                .key(format!("{}/row-{}", self.key, item.id))
                .w_full()
                .h(36.0)
                .center()
                .child(attach_nav_badge(cx, btn.build(cx), item.badge_count, item.badge_dot, bg));

            if is_active {
                let mut indicator = el()
                    .key(format!("{}/indicator-{}", self.key, item.id))
                    .matched(matched_key.clone())
                    .matched_motion(slide_anim(theme))
                    .pin(Some(0.0), Some(7.0), None, Some(7.0))
                    .w(3.0)
                    .radius(1.5)
                    .fill(theme.primary.base)
                    .inert();
                if theme.motion {
                    indicator = indicator.animated_changes();
                }
                let indicator = self
                    .parts
                    .apply_part(SideNavPart::ActiveIndicator, indicator, theme);
                slot_wrap = slot_wrap.child(indicator);
            }
            items_col = items_col.child(slot_wrap);
        }
        top_section = top_section.child(
            self.parts
                .apply_part(SideNavPart::Items, items_col, theme),
        );

        let mut bottom_col = col()
            .key(format!("{}/bottom", self.key))
            .w_full()
            .items_center()
            .gap(6.0);
        for item in self.bottom_items {
            let item_id = item.id.clone();
            let cb = self.on_bottom_action.clone();
            let mut btn = ActionIcon::new(format!("{}/bottom-{}", self.key, item.id), item.icon)
                .size(ActionIconSize::Large)
                .variant(if item.active {
                    ActionIconVariant::Filled
                } else {
                    ActionIconVariant::Borderless
                })
                .active(item.active)
                .disabled(item.disabled)
                .tooltip(item.label)
                .tooltip_placement(Placement::Right);
            if !item.disabled {
                btn = btn.on_press_handler(rune::TxHandler::from_erased(move |sa, tx| {
                    if let Some(f) = &cb {
                        f(sa, &item_id, tx);
                    }
                }));
            }
            bottom_col = bottom_col.child(attach_nav_badge(
                cx,
                btn.build(cx),
                item.badge_count,
                item.badge_dot,
                bg,
            ));
        }

        let mut rail = col()
            .key(self.key)
            .role("tablist")
            .w(self.width)
            .h_full()
            .min_h(0.0)
            .pt(top_pad)
            .pb(12.0)
            .justify_between()
            .items_center()
            .fill(bg)
            .shrink_by(0.0)
            .child(top_section)
            .child(
                self.parts
                    .apply_part(SideNavPart::BottomItems, bottom_col, theme),
            );

        if self.show_border {
            rail = rail.border_sides([0.0, 1.0, 0.0, 0.0], theme.color_border_secondary);
        }

        self.parts.apply_root(rail, theme)
    }
}

fn attach_nav_badge(
    cx: &UiCtx,
    btn: El,
    badge_count: Option<u32>,
    badge_dot: bool,
    ring_bg: Color,
) -> El {
    let theme = cx.theme();
    if let Some(count) = badge_count {
        let txt = if count > 99 {
            "99+".to_owned()
        } else {
            count.to_string()
        };
        let badge = el()
            .pin(None, Some(0.0), Some(0.0), None)
            .h(16.0)
            .min_w(16.0)
            .px(4.0)
            .radius(8.0)
            .fill(theme.error.base)
            .border(1.5, ring_bg)
            .center()
            .inert()
            .child(
                text(txt)
                    .font(theme.font_tabular(9.5).lh(12.0))
                    .color(Color::WHITE),
            );
        el().w(40.0).h(40.0).center().child(btn).child(badge)
    } else if badge_dot {
        let dot = el()
            .pin(None, Some(3.0), Some(3.0), None)
            .w(8.0)
            .h(8.0)
            .radius(4.0)
            .fill(theme.error.base)
            .border(1.5, ring_bg)
            .inert();
        el().w(36.0).h(36.0).child(btn).child(dot)
    } else {
        btn
    }
}
