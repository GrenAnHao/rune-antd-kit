//! Ant Design `Card`, `CardMeta`, `CardGrid`, `CardPart`, `CardType` (`Default` / `Inner`),
//! loading `Skeleton` body, and interactive `CardTab` bar (`Data Display`).

use std::rc::Rc;

use rune::{
    Anim, Color, Cursor, El, Key, KeyEvent, KeyHandler, TextStyle, Tx, TxHandler, col, el, row,
    spacer, text,
};
use rune_headless::StrHandler;

use crate::context::UiCtx;
use crate::feedback::Skeleton;
use crate::icons::AntIcon;
use crate::primitives::{IconSource, PartModifiers};
use crate::store::WidgetStore;
use crate::theme::AntThemeExt;
use crate::types::{ComponentSize, Variant};

/// Ant Design `Card` container with title, extra, cover, actions, inner type, tabs, loading, and hover elevation.
pub struct Card {
    key: Option<String>,
    title: Option<String>,
    extra: Option<El>,
    cover: Option<El>,
    actions: Vec<El>,
    body: Vec<El>,
    tab_list: Vec<CardTab>,
    active_tab_key: Option<String>,
    tab_size: Option<ComponentSize>,
    tab_extra: Option<El>,
    on_tab_change: Option<StrHandler>,
    size: ComponentSize,
    card_type: CardType,
    variant: Variant,
    hoverable: bool,
    loading: bool,
    body_padding: Option<f32>,
    grids: Vec<CardGrid>,
    parts: PartModifiers<CardPart>,
}

impl Card {
    pub fn new() -> Self {
        Self {
            key: None,
            title: None,
            extra: None,
            cover: None,
            actions: Vec::new(),
            body: Vec::new(),
            tab_list: Vec::new(),
            active_tab_key: None,
            tab_size: None,
            tab_extra: None,
            on_tab_change: None,
            size: ComponentSize::Middle,
            card_type: CardType::Default,
            variant: Variant::Outlined,
            hoverable: false,
            loading: false,
            body_padding: None,
            grids: Vec::new(),
            parts: PartModifiers::default(),
        }
    }

    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn extra(mut self, extra: El) -> Self {
        self.extra = Some(extra);
        self
    }

    pub fn cover(mut self, cover: El) -> Self {
        self.cover = Some(cover);
        self
    }

    pub fn action(mut self, action: El) -> Self {
        self.actions.push(action);
        self
    }

    pub fn child(mut self, child: El) -> Self {
        self.body.push(child);
        self
    }

    pub fn children(mut self, children: impl IntoIterator<Item = El>) -> Self {
        self.body.extend(children);
        self
    }

    pub fn size(mut self, size: ComponentSize) -> Self {
        self.size = size;
        self
    }

    pub fn card_type(mut self, ty: CardType) -> Self {
        self.card_type = ty;
        self
    }

    pub fn variant(mut self, variant: Variant) -> Self {
        self.variant = variant;
        self
    }

    pub fn hoverable(mut self, hoverable: bool) -> Self {
        self.hoverable = hoverable;
        self
    }

    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// Configures tabbed card header (`card/demo/tabs.tsx`).
    pub fn tab_list(mut self, tabs: Vec<CardTab>) -> Self {
        self.tab_list = tabs;
        self
    }

    pub fn active_tab_key(mut self, key: impl Into<String>) -> Self {
        self.active_tab_key = Some(key.into());
        self
    }

    /// Overrides the header tab bar size (`tabProps={{ size }}`); defaults to `Large` (or `Small` on small cards).
    pub fn tab_size(mut self, size: ComponentSize) -> Self {
        self.tab_size = Some(size);
        self
    }

    pub fn tab_extra(mut self, extra: El) -> Self {
        self.tab_extra = Some(extra);
        self
    }

    pub fn on_tab_change<S: 'static>(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        self.on_tab_change = Some(Rc::new(move |s: rune::StateAccess<'_>, k, tx| {
            f(s.downcast::<S>(), k, tx);
        }));
        self
    }

    /// Overrides the card body padding (`0.0` for flush grid/cover layouts).
    pub fn body_padding(mut self, pad: f32) -> Self {
        self.body_padding = Some(pad.max(0.0));
        self
    }

    /// Appends a [`CardGrid`] cell inside the card body (`card/demo/grid-card.tsx`).
    pub fn grid(mut self, grid: CardGrid) -> Self {
        self.grids.push(grid);
        self
    }

    /// Appends multiple [`CardGrid`] cells inside the card body.
    pub fn grids(mut self, grids: impl IntoIterator<Item = CardGrid>) -> Self {
        self.grids.extend(grids);
        self
    }

    /// Customises semantic sub-parts (`Root`, `Header`, `Title`, `Extra`, `Cover`, `Body`, `Actions`, `Tabs`).
    pub fn parts(mut self, parts: PartModifiers<CardPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let store = cx.store();
        let scope = cx.scope();
        let is_sm = self.size == ComponentSize::Small;
        let is_inner = self.card_type == CardType::Inner;
        let pad = if is_sm { 12.0 } else { theme.components.card_padding_lg };
        let body_py = if is_sm { 12.0 } else if is_inner { 16.0 } else { pad };
        let hdr_h = if is_sm { 38.0 } else { 56.0 };
        let sel_tint = theme.primary.base.alpha(0.22);
        let r = theme.border_radius_lg;
        let card_key_str = self.key.clone().unwrap_or_else(|| "card".into());
        let has_title_row = self.title.is_some() || self.extra.is_some();
        let has_tabs = !self.tab_list.is_empty();
        let has_header = has_title_row || has_tabs;
        let has_grids = !self.grids.is_empty();

        let hover_store_key = format!("{card_key_str}/card-hover");
        let card_hovered = self.hoverable
            && store
                .get::<CardHoverState>(scope, &hover_store_key)
                .unwrap_or_default()
                .0;

        let mut card = col().w_full().min_w(0.0).fill(theme.color_bg_container);
        card = if has_grids {
            if has_header {
                card.corners([r, r, 0.0, 0.0])
            } else {
                card.radius(0.0)
            }
        } else {
            card.radius(r)
        };
        if let Some(key) = self.key {
            card = card.key(key);
        }
        if self.variant != Variant::Borderless {
            let bc = if card_hovered { Color::TRANSPARENT } else { theme.color_border_secondary };
            card = card.border(1.0, bc).border_layout();
            if card_hovered {
                card = theme.apply_shadow(card, &theme.box_shadow_card);
            }
        } else if card_hovered {
            card = theme.apply_shadow(card, &theme.box_shadow_card);
        } else {
            card = theme.apply_shadow(card, &theme.box_shadow_tertiary);
        }
        if self.hoverable {
            let st_h = store.clone();
            let sc_h = scope.to_owned();
            let hk_h = hover_store_key;
            card = card.cursor(Cursor::Pointer).on_hover_change_any(move |inside, tx| {
                st_h.set(&sc_h, &hk_h, CardHoverState(inside));
                tx.instant();
            });
        }

        if has_header {
            let mut hdr_wrap = col()
                .w_full()
                .min_w(0.0)
                .corners([r, r, 0.0, 0.0])
                .fill(if is_inner { theme.color_fill_alter } else { Color::TRANSPARENT })
                .border_sides([0.0, 0.0, 1.0, 0.0], theme.color_border_secondary);

            if has_title_row {
                let mut hdr = row().w_full().min_w(0.0).px(pad).gap(12.0).center_y().justify_between();
                hdr = if has_tabs {
                    hdr.pt(if is_sm { 8.0 } else { 16.0 })
                } else {
                    hdr.min_h(hdr_h)
                };
                if let Some(t) = self.title {
                    let t_el = text(t)
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate()
                        .font(if is_sm || is_inner { theme.font_strong() } else { theme.font_lg_strong() })
                        .color(theme.color_text)
                        .selectable(true)
                        .selection_color(sel_tint);
                    hdr = hdr.child(self.parts.apply_part(CardPart::Title, t_el, theme));
                } else {
                    hdr = hdr.child(spacer());
                }
                if let Some(ex) = self.extra {
                    let wrapped = el().shrink().min_w(0.0).color(theme.color_text).child(ex);
                    hdr = hdr.child(self.parts.apply_part(CardPart::Extra, wrapped, theme));
                }
                hdr_wrap = hdr_wrap.child(self.parts.apply_part(CardPart::Header, hdr, theme));
            }

            if has_tabs {
                let default_tab = self.tab_list.first().map(|t| t.key.clone()).unwrap_or_default();
                let controlled_active = self
                    .on_tab_change
                    .is_some()
                    .then(|| self.active_tab_key.clone())
                    .flatten();
                let active_tab = if let Some(ctrl) = controlled_active {
                    ctrl
                } else {
                    store
                        .get::<CardTabState>(scope, &card_key_str)
                        .map(|st| st.0)
                        .or_else(|| self.active_tab_key.clone())
                        .unwrap_or(default_tab)
                };
                let tab_sz = self.tab_size.unwrap_or(if is_sm {
                    ComponentSize::Small
                } else {
                    ComponentSize::Large
                });
                let tab_bar = build_card_tab_bar(
                    cx,
                    CardTabBarCfg {
                        card_key: &card_key_str,
                        active_tab: &active_tab,
                        tab_list: self.tab_list,
                        tab_size: tab_sz,
                        pad,
                        tab_extra: self.tab_extra,
                        on_tab_change: self.on_tab_change,
                        parts: &self.parts,
                    },
                );
                hdr_wrap = hdr_wrap.child(tab_bar);
            }
            card = card.child(hdr_wrap);
        }

        if let Some(cover) = self.cover {
            let cover_r = if has_header {
                0.0
            } else if self.variant != Variant::Borderless {
                (r - 1.0).max(0.0)
            } else {
                r
            };
            let cover_wrap = el().w_full().clip_corners([cover_r, cover_r, 0.0, 0.0]).child(cover);
            card = card.child(self.parts.apply_part(CardPart::Cover, cover_wrap, theme));
        }

        let eff_pad = self.body_padding.unwrap_or(if has_grids && !self.loading { 0.0 } else { pad });
        let eff_py = self.body_padding.unwrap_or(if has_grids && !self.loading { 0.0 } else { body_py });
        if self.loading || has_grids || !self.body.is_empty() {
            let body_el = if self.loading {
                col()
                    .w_full()
                    .min_w(0.0)
                    .px(eff_pad)
                    .py(eff_py)
                    .child(
                        el().w_full().py(14.0).child(
                            Skeleton::new().loading(true).active(true).title(false).rows(4).build(cx),
                        ),
                    )
            } else if has_grids {
                build_card_grid_body(cx, &card_key_str, self.grids)
            } else {
                col().w_full().min_w(0.0).px(eff_pad).py(eff_py).gap(8.0).children(self.body)
            };
            card = card.child(self.parts.apply_part(CardPart::Body, body_el, theme));
        }

        if !self.actions.is_empty() {
            card = card.child(build_card_actions(cx, self.actions, &self.parts));
        }
        let card = self.parts.apply_part(CardPart::Root, card, theme);
        self.parts.apply_root(card, theme)
    }
}

impl Default for Card {
    fn default() -> Self {
        Self::new()
    }
}

/// `Card.Meta` (avatar + title + description block).
pub struct CardMeta {
    avatar: Option<El>,
    title: String,
    description: Option<String>,
    description_el: Option<El>,
}

impl CardMeta {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            avatar: None,
            title: title.into(),
            description: None,
            description_el: None,
        }
    }

    pub fn avatar(mut self, av: El) -> Self {
        self.avatar = Some(av);
        self
    }

    pub fn description(mut self, desc: impl Into<String>) -> Self {
        self.description = Some(desc.into());
        self.description_el = None;
        self
    }

    /// Supplies a custom rich description element (`Card.Meta` multi-paragraph or JSX content).
    pub fn description_el(mut self, el: El) -> Self {
        self.description_el = Some(el);
        self.description = None;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let sel_tint = theme.primary.base.alpha(0.22);
        let mut info = col().grow(1.0).min_w(0.0).gap(8.0).selection_group(true).child(
            text(self.title)
                .w_full()
                .truncate()
                .font(theme.font_lg_strong())
                .color(theme.color_text)
                .selectable(true)
                .selection_color(sel_tint),
        );
        if let Some(d_el) = self.description_el {
            info = info.child(el().w_full().color(theme.color_text_tertiary).child(d_el));
        } else if let Some(d) = self.description {
            info = info.child(
                text(d)
                    .font(theme.font_base())
                    .color(theme.color_text_tertiary)
                    .selectable(true)
                    .selection_color(sel_tint)
                    .wrap(),
            );
        }
        row()
            .w_full()
            .items_start()
            .gap(16.0)
            .children(self.avatar)
            .child(info)
    }
}

// ─── Merged from `card_parts.rs (CardPart, CardGrid, CardTab, helpers)` ────────────────────────────────────────────────

/// Semantic sub-parts of [`super::Card`] customisable via [`PartModifiers<CardPart>`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CardPart {
    Root,
    Header,
    Title,
    Extra,
    Cover,
    Body,
    Actions,
    Tabs,
}

/// Grid cell entry inside a grid [`super::Card`] (`card/demo/grid-card.tsx`).
#[derive(Clone)]
pub struct CardGrid {
    pub key: Option<String>,
    pub width_pct: f32,
    pub hoverable: bool,
    pub child: El,
}

impl CardGrid {
    pub fn new(child: El) -> Self {
        Self {
            key: None,
            width_pct: 25.0,
            hoverable: true,
            child,
        }
    }

    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Percentage width within a 100%-wide grid row (default `25.0` = 4 columns).
    pub fn width_pct(mut self, pct: f32) -> Self {
        self.width_pct = pct.clamp(5.0, 100.0);
        self
    }

    pub fn hoverable(mut self, hoverable: bool) -> Self {
        self.hoverable = hoverable;
        self
    }
}

/// Surface nesting style of `Card` (`Default` or `Inner` matching Ant Design `type="inner"`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CardType {
    #[default]
    Default,
    Inner,
}

/// One tab entry in a tabbed `Card` (`tabList`).
#[derive(Clone)]
pub struct CardTab {
    pub key: String,
    pub label: String,
    pub icon: Option<IconSource>,
    pub disabled: bool,
}

impl CardTab {
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            icon: None,
            disabled: false,
        }
    }

    pub fn icon(mut self, icon: impl Into<IconSource>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct CardTabState(pub String);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct CardHoverState(pub bool);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct CardGridHoverState(pub Option<usize>);

fn make_card_tab_key_handler(
    card_key: String,
    tab_key: String,
    enabled_keys: Vec<String>,
    store: WidgetStore,
    scope: String,
    on_tab_change: Option<StrHandler>,
) -> KeyHandler {
    KeyHandler::from_erased(move |s, ev: &KeyEvent, tx: &mut Tx| {
        if enabled_keys.is_empty() {
            return false;
        }
        let target: Option<&str> = match &ev.key {
            Key::Left => enabled_keys
                .iter()
                .position(|k| k == &tab_key)
                .map(|pos| enabled_keys[(pos + enabled_keys.len() - 1) % enabled_keys.len()].as_str())
                .or_else(|| enabled_keys.first().map(String::as_str)),
            Key::Right => enabled_keys
                .iter()
                .position(|k| k == &tab_key)
                .map(|pos| enabled_keys[(pos + 1) % enabled_keys.len()].as_str())
                .or_else(|| enabled_keys.first().map(String::as_str)),
            Key::Home => enabled_keys.first().map(String::as_str),
            Key::End => enabled_keys.last().map(String::as_str),
            Key::Enter => Some(tab_key.as_str()),
            Key::Text(c) if c == " " => Some(tab_key.as_str()),
            _ => None,
        };
        let Some(next_key) = target else {
            return false;
        };
        if let Some(ref cb) = on_tab_change {
            cb(s, next_key, tx);
        } else {
            store.set(&scope, &card_key, CardTabState(next_key.to_owned()));
        }
        tx.focus(format!("{card_key}/tab-{next_key}"), true);
        true
    })
}

struct CardTabBarCfg<'a> {
    pub card_key: &'a str,
    pub active_tab: &'a str,
    pub tab_list: Vec<CardTab>,
    pub tab_size: ComponentSize,
    pub pad: f32,
    pub tab_extra: Option<El>,
    pub on_tab_change: Option<StrHandler>,
    pub parts: &'a PartModifiers<CardPart>,
}

/// Builds the card header's interactive tab strip with smooth zero-overshoot ink indicator
/// and keyboard roving focus.
fn build_card_tab_bar(cx: &UiCtx, cfg: CardTabBarCfg<'_>) -> El {
    let theme = cx.theme();
    let store = cx.store();
    let scope = cx.scope();

    let (tab_py, label_font, icon_sz, tab_gap) = match cfg.tab_size {
        ComponentSize::Small => (8.0, theme.font_base(), 13.0, 24.0),
        ComponentSize::Middle => (
            12.0,
            theme.font_base(),
            14.0,
            if theme.compact { 24.0 } else { 32.0 },
        ),
        ComponentSize::Large => (
            16.0,
            theme.font_lg(),
            15.0,
            if theme.compact { 24.0 } else { 32.0 },
        ),
    };
    let active_font = TextStyle::new(label_font.size, 500.0).lh(label_font.line_height);
    let ink_anim = if theme.motion {
        crate::motion::slide_anim(theme)
    } else {
        Anim::INSTANT
    };

    let enabled_keys: Vec<String> = cfg
        .tab_list
        .iter()
        .filter(|t| !t.disabled)
        .map(|t| t.key.clone())
        .collect();

    let mut tabs_row = row().gap(tab_gap).center_y();
    for tab in cfg.tab_list {
        let is_act = tab.key == cfg.active_tab;
        let fg = if tab.disabled {
            theme.color_text_disabled
        } else if is_act {
            theme.primary.text
        } else {
            theme.color_text
        };

        let mut item = row()
            .key(format!("{}/tab-{}", cfg.card_key, tab.key))
            .role("tab")
            .label(tab.label.clone())
            .a11y_selected(is_act)
            .gap(6.0)
            .center_y()
            .py(tab_py)
            .focusable(!tab.disabled)
            .keyboard_focus_only();

        if let Some(ic) = tab.icon {
            let mut ic_b = AntIcon::new(ic).size(icon_sz).color(fg);
            if !tab.disabled && !is_act {
                ic_b = ic_b.group_color(theme.primary.hover);
            }
            item = item.child(ic_b.build(cx));
        }

        let mut lbl = text(tab.label)
            .font(if is_act { active_font } else { label_font })
            .color(fg);
        if !tab.disabled && !is_act {
            lbl = lbl.group_color(theme.primary.hover);
        }
        item = item.child(lbl);

        if is_act {
            let mut ink = el()
                .key(format!("{}/ink/{}", cfg.card_key, tab.key))
                .matched(format!("card-tabs-ink:{}", cfg.card_key))
                .matched_motion(ink_anim)
                .pin(Some(0.0), None, Some(0.0), Some(0.0))
                .h(2.0)
                .fill(theme.components.tabs_ink_bar_color)
                .inert();
            if theme.motion {
                ink = ink.animated_changes();
            }
            item = item.child(ink);
        }

        if tab.disabled {
            item = item.disabled(true).cursor(Cursor::NotAllowed);
        } else {
            item = item.hover_group_pointer().cursor(Cursor::Pointer);
            let kb_handler = make_card_tab_key_handler(
                cfg.card_key.to_owned(),
                tab.key.clone(),
                enabled_keys.clone(),
                store.clone(),
                scope.to_owned(),
                cfg.on_tab_change.clone(),
            );
            item = item.on_key_handler(kb_handler);
            let tk = tab.key;
            if let Some(cb) = cfg.on_tab_change.clone() {
                item = item.on_press(TxHandler::from_erased(move |s, tx| cb(s, &tk, tx)));
            } else {
                let st = store.clone();
                let sc = scope.to_owned();
                let ck = cfg.card_key.to_owned();
                item = item.on_press(TxHandler::from_erased(move |_, tx| {
                    st.set(&sc, &ck, CardTabState(tk.clone()));
                    tx.instant();
                }));
            }
        }
        tabs_row = tabs_row.child(item);
    }

    let mut tab_bar = row()
        .w_full()
        .px(cfg.pad)
        .gap(tab_gap)
        .center_y()
        .justify_between()
        .child(tabs_row);
    if let Some(tex) = cfg.tab_extra {
        tab_bar = tab_bar.child(el().color(theme.color_text).child(tex));
    }
    cfg.parts.apply_part(CardPart::Tabs, tab_bar, theme)
}

/// Renders equal-percentage-width `CardGrid` rows with hairline alignment and floating hover card shadow.
fn build_card_grid_body(cx: &UiCtx, card_key: &str, grids: Vec<CardGrid>) -> El {
    let theme = cx.theme();
    let store = cx.store();
    let scope = cx.scope();
    let grid_hover_key = format!("{card_key}/grid-hover");
    let hovered_idx = store
        .get::<CardGridHoverState>(scope, &grid_hover_key)
        .unwrap_or_default()
        .0;

    let mut grid_rows: Vec<Vec<CardGrid>> = Vec::new();
    let mut cur_row: Vec<CardGrid> = Vec::new();
    let mut used_pct = 0.0f32;
    for g in grids {
        if !cur_row.is_empty() && used_pct + g.width_pct > 100.01 {
            grid_rows.push(std::mem::take(&mut cur_row));
            used_pct = 0.0;
        }
        used_pct += g.width_pct;
        cur_row.push(g);
    }
    if !cur_row.is_empty() {
        grid_rows.push(cur_row);
    }

    let total_rows = grid_rows.len();
    let mut grid_col = rune::col().w_full();
    let mut flat_idx = 0usize;
    for (ri, r_cells) in grid_rows.into_iter().enumerate() {
        let mut row_el = row().w_full().items_stretch();
        let mut sum_pct = 0.0f32;
        let row_len = r_cells.len();
        let mut row_has_hover = false;

        for (ci, g) in r_cells.into_iter().enumerate() {
            let idx = flat_idx;
            flat_idx += 1;
            sum_pct += g.width_pct;
            let right_b = if ci + 1 < row_len || sum_pct < 99.5 { 1.0 } else { 0.0 };
            let bot_b = if ri + 1 < total_rows { 1.0 } else { 0.0 };
            let is_hov = g.hoverable && hovered_idx == Some(idx);
            if is_hov {
                row_has_hover = true;
            }

            let mut cell = el()
                .w_frac(g.width_pct / 100.0)
                .min_w(0.0)
                .padding(theme.components.card_padding_lg)
                .center()
                .fill(theme.color_bg_container)
                .border_sides([0.0, right_b, bot_b, 0.0], theme.color_border_secondary)
                .border_layout()
                .child(g.child);
            if let Some(gk) = g.key {
                cell = cell.key(gk);
            }
            if g.hoverable {
                let st_h = store.clone();
                let sc_h = scope.to_owned();
                let hk_h = grid_hover_key.clone();
                cell = cell
                    .cursor(Cursor::Pointer)
                    .on_hover_change_any(move |inside, tx| {
                        let _ = st_h.update::<CardGridHoverState>(
                            &sc_h,
                            &hk_h,
                            CardGridHoverState::default,
                            |s| {
                                if inside {
                                    s.0 = Some(idx);
                                } else if s.0 == Some(idx) {
                                    s.0 = None;
                                }
                            },
                        );
                        tx.instant();
                    });
                if is_hov {
                    cell = theme.apply_shadow(cell, &theme.box_shadow_card).raise();
                }
            }
            row_el = row_el.child(cell);
        }

        if sum_pct < 99.5 {
            row_el = row_el.child(el().w_frac((100.0 - sum_pct) / 100.0).min_w(0.0));
        }
        if row_has_hover {
            row_el = row_el.paint_order(1);
        }
        grid_col = grid_col.child(row_el);
    }
    grid_col
}

/// Renders the footer actions bar with vertical dividers and primary-blue hover tint group.
fn build_card_actions(
    cx: &UiCtx,
    actions: Vec<El>,
    parts: &PartModifiers<CardPart>,
) -> El {
    let theme = cx.theme();
    let r = theme.border_radius_lg;
    let len = actions.len();
    let mut act_row = row()
        .w_full()
        .h(46.0)
        .py(12.0)
        .corners([0.0, 0.0, r, r])
        .fill(theme.color_bg_container)
        .border_sides([1.0, 0.0, 0.0, 0.0], theme.color_border_secondary);
    for (idx, act) in actions.into_iter().enumerate() {
        let mut cell = el()
            .w(0.0)
            .grow(1.0)
            .min_w(0.0)
            .h_full()
            .center()
            .hover_group_pointer()
            .cursor(Cursor::Pointer)
            .color(theme.color_text_secondary)
            .child(act);
        if idx + 1 < len {
            cell = cell.border_sides([0.0, 1.0, 0.0, 0.0], theme.color_border_secondary);
        }
        act_row = act_row.child(cell);
    }
    parts.apply_part(CardPart::Actions, act_row, theme)
}
