//! Empty-state conversation welcome hero ([`WelcomeBanner`]) and clickable guide cards /
//! follow-up suggestion chips ([`PromptSuggestions`]).

use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::core_icons;
use antd_primitives::icons::AntIcon;
use antd_primitives::primitives::{IconSource, PartModifiers, Slot};
use antd_tokens::alpha_over;
use rune::{Color, Cursor, El, StateAccess, TextStyle, Tx, col, el, row, text};

use crate::markdown::BlockVariant;

/// Quick-entry button descriptor rendered inside [`WelcomeBanner`].
#[derive(Clone)]
pub struct WelcomeQuickAction {
    pub id: String,
    pub label: String,
    pub icon: Option<IconSource>,
    pub primary: bool,
}

impl WelcomeQuickAction {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            primary: false,
        }
    }

    pub fn icon(mut self, icon: impl Into<IconSource>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn primary(mut self, primary: bool) -> Self {
        self.primary = primary;
        self
    }
}

/// Semantic sub-parts exposed by [`WelcomeBanner`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WelcomeBannerPart {
    Root,
    Brand,
    Title,
    Subtitle,
    Actions,
}

pub type WelcomeActionFn = Rc<dyn Fn(StateAccess<'_>, &str, &mut Tx)>;

/// Empty-state conversation welcome hero displaying a brand icon/logo, headline, subtitle,
/// and clickable quick-entry buttons.
pub struct WelcomeBanner {
    key: String,
    brand: Option<Slot>,
    icon: Option<IconSource>,
    title: String,
    subtitle: Option<String>,
    quick_actions: Vec<WelcomeQuickAction>,
    extra: Option<Slot>,
    variant: BlockVariant,
    centered: bool,
    on_action: Option<WelcomeActionFn>,
    parts: PartModifiers<WelcomeBannerPart>,
}

impl WelcomeBanner {
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            brand: None,
            icon: None,
            title: title.into(),
            subtitle: None,
            quick_actions: Vec::new(),
            extra: None,
            variant: BlockVariant::Borderless,
            centered: true,
            on_action: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn brand(mut self, brand: impl Into<Slot>) -> Self {
        self.brand = Some(brand.into());
        self
    }

    pub fn icon(mut self, icon: impl Into<IconSource>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    pub fn quick_actions(mut self, actions: impl IntoIterator<Item = WelcomeQuickAction>) -> Self {
        self.quick_actions = actions.into_iter().collect();
        self
    }

    pub fn extra(mut self, extra: impl Into<Slot>) -> Self {
        self.extra = Some(extra.into());
        self
    }

    pub fn variant(mut self, variant: BlockVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn centered(mut self, centered: bool) -> Self {
        self.centered = centered;
        self
    }

    pub fn on_action<S: 'static>(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        self.on_action = Some(Rc::new(move |sa, id, tx| f(sa.downcast::<S>(), id, tx)));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<WelcomeBannerPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let surf_base = if theme.dark {
            theme.color_bg_elevated
        } else {
            theme.color_bg_container
        };
        let (outer_bg, _, border_c) = crate::markdown::block_chrome_surfaces(theme, self.variant);

        let brand_el = if let Some(b) = self.brand {
            Some(b.render_el(cx))
        } else {
            self.icon.map(|ic| {
                el().size(48.0, 48.0)
                    .radius(14.0)
                    .fill(alpha_over(theme.primary.bg, surf_base))
                    .border(1.0, theme.primary.border)
                    .center()
                    .child(AntIcon::new(ic).size(26.0).color(theme.primary.text).build(cx))
            })
        };

        let mut banner = col()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .px(if self.variant == BlockVariant::Borderless {
                12.0
            } else {
                24.0
            })
            .py(if self.variant == BlockVariant::Borderless {
                18.0
            } else {
                26.0
            })
            .gap(12.0);
        if self.centered {
            banner = banner.items_center();
        }
        match self.variant {
            BlockVariant::Filled => {
                banner = banner.radius(theme.border_radius_lg).fill(outer_bg);
            }
            BlockVariant::Outlined => {
                banner = banner
                    .radius(theme.border_radius_lg)
                    .fill(surf_base)
                    .border(1.0, border_c)
                    .border_layout();
            }
            BlockVariant::Borderless => {}
        }

        if let Some(b_el) = brand_el {
            banner = banner.child(self.parts.apply_part(WelcomeBannerPart::Brand, b_el, theme));
        }

        let title_el = text(self.title)
            .font(TextStyle::new(22.0, 600.0).lh(30.0))
            .color(theme.color_text)
            .align(if self.centered {
                rune::Align::Center
            } else {
                rune::Align::Start
            })
            .wrap();
        banner = banner.child(self.parts.apply_part(WelcomeBannerPart::Title, title_el, theme));

        if let Some(sub) = self.subtitle {
            let sub_el = text(sub)
                .font(theme.font_base())
                .color(theme.color_text_secondary)
                .align(if self.centered {
                    rune::Align::Center
                } else {
                    rune::Align::Start
                })
                .wrap()
                .max_w(560.0);
            banner = banner.child(
                self.parts
                    .apply_part(WelcomeBannerPart::Subtitle, sub_el, theme),
            );
        }

        if !self.quick_actions.is_empty() || self.extra.is_some() {
            let mut actions_row = row().w_full().min_w(0.0).flex_wrap().gap(8.0);
            if self.centered {
                actions_row = actions_row.justify_center();
            }
            for act in self.quick_actions {
                let id_for_cb = act.id.clone();
                let cb = self.on_action.clone();
                let btn_bg = if act.primary {
                    theme.primary.base
                } else {
                    surf_base
                };
                let btn_fg = if act.primary {
                    Color::WHITE
                } else {
                    theme.color_text
                };
                let btn_bdr = if act.primary {
                    theme.primary.base
                } else {
                    theme.color_border
                };
                let mut chip = row()
                    .key(format!("{}/action-{}", self.key, act.id))
                    .role("button")
                    .label(act.label.clone())
                    .h(32.0)
                    .px(12.0)
                    .gap(6.0)
                    .center_y()
                    .radius(16.0)
                    .fill(btn_bg)
                    .border(1.0, btn_bdr)
                    .border_layout()
                    .hover_border(if act.primary {
                        theme.primary.hover
                    } else {
                        theme.primary.border_hover
                    })
                    .hover_fill(if act.primary {
                        theme.primary.hover
                    } else {
                        alpha_over(theme.primary.bg, surf_base)
                    })
                    .cursor(Cursor::Pointer)
                    .focusable(true)
                    .keyboard_focus_only()
                    .press_on_return()
                    .on_press(rune::TxHandler::from_erased(move |sa, tx| {
                        if let Some(f) = &cb {
                            f(sa, &id_for_cb, tx);
                        } else {
                            tx.live_only();
                        }
                    }));
                if let Some(ic) = act.icon {
                    chip = chip.child(AntIcon::new(ic).size(14.0).color(btn_fg).build(cx));
                }
                chip = chip.child(text(act.label).font(theme.font_sm()).color(btn_fg));
                actions_row = actions_row.child(chip);
            }
            if let Some(extra) = self.extra {
                actions_row = actions_row.child(extra.render_el(cx));
            }
            banner = banner.child(
                self.parts
                    .apply_part(WelcomeBannerPart::Actions, actions_row, theme),
            );
        }

        self.parts.apply_root(banner, theme)
    }
}

/// Guide card entry for [`PromptSuggestions`].
#[derive(Clone)]
pub struct PromptCard {
    pub id: String,
    pub title: String,
    pub description: String,
    pub prompt: String,
    pub icon: Option<IconSource>,
    pub tag: Option<String>,
}

impl PromptCard {
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        description: impl Into<String>,
    ) -> Self {
        let title = title.into();
        Self {
            id: id.into(),
            prompt: title.clone(),
            title,
            description: description.into(),
            icon: None,
            tag: None,
        }
    }

    pub fn prompt(mut self, prompt: impl Into<String>) -> Self {
        self.prompt = prompt.into();
        self
    }

    pub fn icon(mut self, icon: impl Into<IconSource>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn tag(mut self, tag: impl Into<String>) -> Self {
        self.tag = Some(tag.into());
        self
    }
}

/// Follow-up suggestion chip entry for [`PromptSuggestions`].
#[derive(Clone)]
pub struct PromptChip {
    pub id: String,
    pub label: String,
    pub prompt: String,
    pub icon: Option<IconSource>,
}

impl PromptChip {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        let label = label.into();
        Self {
            id: id.into(),
            prompt: label.clone(),
            label,
            icon: None,
        }
    }

    pub fn prompt(mut self, prompt: impl Into<String>) -> Self {
        self.prompt = prompt.into();
        self
    }

    pub fn icon(mut self, icon: impl Into<IconSource>) -> Self {
        self.icon = Some(icon.into());
        self
    }
}

/// Semantic sub-parts exposed by [`PromptSuggestions`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PromptSuggestionsPart {
    Root,
    Title,
    Cards,
    Card,
    Chips,
    Chip,
}

pub type PromptSelectFn = Rc<dyn Fn(StateAccess<'_>, &str, &str, &mut Tx)>;

/// Clickable guide-card grid and wrapped follow-up suggestion chip bar.
pub struct PromptSuggestions {
    key: String,
    title: Option<String>,
    cards: Vec<PromptCard>,
    chips: Vec<PromptChip>,
    columns: Option<usize>,
    centered_chips: bool,
    on_select: Option<PromptSelectFn>,
    parts: PartModifiers<PromptSuggestionsPart>,
}

impl PromptSuggestions {
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            title: None,
            cards: Vec::new(),
            chips: Vec::new(),
            columns: None,
            centered_chips: false,
            on_select: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn cards(mut self, cards: impl IntoIterator<Item = PromptCard>) -> Self {
        self.cards = cards.into_iter().collect();
        self
    }

    pub fn chips(mut self, chips: impl IntoIterator<Item = PromptChip>) -> Self {
        self.chips = chips.into_iter().collect();
        self
    }

    pub fn columns(mut self, cols: usize) -> Self {
        self.columns = Some(cols.clamp(1, 4));
        self
    }

    pub fn centered_chips(mut self, centered: bool) -> Self {
        self.centered_chips = centered;
        self
    }

    /// Invoked with `(state, id, prompt_text, tx)` when a card or follow-up chip is clicked.
    pub fn on_select<S: 'static>(
        mut self,
        f: impl Fn(&mut S, &str, &str, &mut Tx) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(move |sa, id, prompt, tx| {
            f(sa.downcast::<S>(), id, prompt, tx);
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<PromptSuggestionsPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let scr = theme.screens();
        let surf_base = if theme.dark {
            theme.color_bg_elevated
        } else {
            theme.color_bg_container
        };
        let cols_n = self.columns.unwrap_or({
            if scr.lg {
                3
            } else if scr.sm {
                2
            } else {
                1
            }
        });

        let mut root = col().key(self.key.clone()).w_full().min_w(0.0).gap(12.0);

        if let Some(title) = self.title {
            let t_el = text(title)
                .font(theme.font_strong())
                .color(theme.color_text_secondary);
            root = root.child(
                self.parts
                    .apply_part(PromptSuggestionsPart::Title, t_el, theme),
            );
        }

        if !self.cards.is_empty() {
            let mut grid = col().w_full().min_w(0.0).gap(12.0);
            for chunk in self.cards.chunks(cols_n) {
                let mut r = row().w_full().min_w(0.0).gap(12.0);
                for card in chunk {
                    let cid = card.id.clone();
                    let prompt = card.prompt.clone();
                    let cb = self.on_select.clone();
                    let mut hdr = row().w_full().min_w(0.0).gap(8.0).center_y();
                    let ic_src = card.icon.clone().unwrap_or_else(|| (&core_icons::BULB).into());
                    hdr = hdr.child(
                        el().size(28.0, 28.0)
                            .radius(8.0)
                            .fill(alpha_over(theme.primary.bg, surf_base))
                            .center()
                            .shrink_by(0.0)
                            .child(
                                AntIcon::new(ic_src)
                                    .size(15.0)
                                    .color(theme.primary.text)
                                    .build(cx),
                            ),
                    );
                    hdr = hdr.child(
                        text(card.title.clone())
                            .font(theme.font_strong())
                            .color(theme.color_text)
                            .wrap()
                            .grow(1.0)
                            .min_w(0.0),
                    );
                    if let Some(tag) = &card.tag {
                        hdr = hdr.child(
                            el().px(6.0)
                                .h(18.0)
                                .radius(9.0)
                                .fill(alpha_over(theme.color_fill_tertiary, surf_base))
                                .center()
                                .shrink_by(0.0)
                                .child(
                                    text(tag.clone())
                                        .font(TextStyle::new(11.0, 500.0).lh(14.0))
                                        .color(theme.color_text_secondary),
                                ),
                        );
                    }

                    let card_el = col()
                        .key(format!("{}/card-{}", self.key, card.id))
                        .role("button")
                        .label(card.title.clone())
                        .grow(1.0)
                        .flex_basis(0.0)
                        .min_w(0.0)
                        .padding(14.0)
                        .gap(8.0)
                        .radius(theme.border_radius_lg)
                        .fill(surf_base)
                        .border(1.0, theme.color_border_secondary)
                        .border_layout()
                        .hover_border(theme.primary.border_hover)
                        .hover_fill(alpha_over(theme.color_fill_quaternary, surf_base))
                        .cursor(Cursor::Pointer)
                        .focusable(true)
                        .keyboard_focus_only()
                        .press_on_return()
                        .on_press(rune::TxHandler::from_erased(move |sa, tx| {
                            if let Some(f) = &cb {
                                f(sa, &cid, &prompt, tx);
                            } else {
                                tx.live_only();
                            }
                        }))
                        .child(hdr)
                        .child(
                            text(card.description.clone())
                                .font(theme.font_sm())
                                .color(theme.color_text_secondary)
                                .wrap(),
                        );
                    r = r.child(
                        self.parts
                            .apply_part(PromptSuggestionsPart::Card, card_el, theme),
                    );
                }
                for _ in chunk.len()..cols_n {
                    r = r.child(el().grow(1.0).flex_basis(0.0).min_w(0.0));
                }
                grid = grid.child(r);
            }
            root = root.child(
                self.parts
                    .apply_part(PromptSuggestionsPart::Cards, grid, theme),
            );
        }

        if !self.chips.is_empty() {
            let mut chips_row = row().w_full().min_w(0.0).flex_wrap().gap(8.0);
            if self.centered_chips {
                chips_row = chips_row.justify_center();
            }
            for chip in self.chips {
                let cid = chip.id.clone();
                let prompt = chip.prompt.clone();
                let cb = self.on_select.clone();
                let mut chip_el = row()
                    .key(format!("{}/chip-{}", self.key, chip.id))
                    .role("button")
                    .label(chip.label.clone())
                    .h(30.0)
                    .px(12.0)
                    .gap(6.0)
                    .center_y()
                    .radius(15.0)
                    .fill(alpha_over(theme.color_fill_quaternary, surf_base))
                    .border(1.0, theme.color_border_secondary)
                    .border_layout()
                    .hover_border(theme.primary.border_hover)
                    .hover_fill(alpha_over(theme.primary.bg, surf_base))
                    .cursor(Cursor::Pointer)
                    .focusable(true)
                    .keyboard_focus_only()
                    .press_on_return()
                    .on_press(rune::TxHandler::from_erased(move |sa, tx| {
                        if let Some(f) = &cb {
                            f(sa, &cid, &prompt, tx);
                        } else {
                            tx.live_only();
                        }
                    }));
                if let Some(ic) = chip.icon {
                    chip_el = chip_el.child(
                        AntIcon::new(ic)
                            .size(13.0)
                            .color(theme.primary.text)
                            .build(cx),
                    );
                }
                chip_el = chip_el.child(
                    text(chip.label)
                        .font(theme.font_sm())
                        .color(theme.color_text)
                        .truncate(),
                );
                chips_row = chips_row.child(
                    self.parts
                        .apply_part(PromptSuggestionsPart::Chip, chip_el, theme),
                );
            }
            root = root.child(
                self.parts
                    .apply_part(PromptSuggestionsPart::Chips, chips_row, theme),
            );
        }

        self.parts.apply_root(root, theme)
    }
}
