//! Ant Design `Anchor` table-of-contents navigation (`Navigation`) with 1:1 two-way scroll-spy,
//! smooth scroll glide (`ScrollGlide`, ~450ms critically damped), and sliding ink bar (`matched`).
//!
//! - **Click → Smooth Scroll**: Clicking an anchor link smoothly glides the nearest enclosing
//!   vertical scroll viewport so the target aligns `target_offset` pt below the viewport top
//!   (`Tx::scroll_to_glide`, matching official Ant Design's 450ms `scrollTo`; respects system
//!   Reduced Motion automatically) while smoothly sliding the 2px `#1677FF` ink indicator over
//!   300ms `ease-in-out`.
//! - **Scroll → Active**: Pairing the scroll viewport with [`Anchor::bind_viewport`] and each
//!   section with [`Anchor::bind_target`] (uncontrolled) or [`Anchor::bind_target_tx`] (controlled)
//!   tracks target positions in real time (zero view rebuilds while staying inside the same section)
//!   and smoothly slides the active ink bar as sections cross the threshold.

use std::rc::Rc;
use rune::Anim;
use rune::Curve;
use rune::Cursor;
use rune::Easing;
use rune::El;
use rune::ScrollGlide;
use rune::ScrollPos;
use rune::Spring;
use rune::Tx;
use rune::col;
use rune::el;
use rune::row;
use rune::text;
use rune_headless::StrHandler;
use crate::context::UiCtx;
use crate::primitives::PartModifiers;
use crate::primitives::Slot;
use crate::theme::AntTheme;
use std::cell::RefCell;
use std::collections::HashMap;
use rune::ScrollSource;
use crate::store::WidgetStore;

/// Semantic part identifiers for `Anchor` styling overrides via [`PartModifiers<AnchorPart>`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AnchorPart {
    Root,
    Rail,
    Ink,
    Link,
    Title,
}

/// Smooth critically-damped glide spring (~450ms visual settle, matching Ant Design `scrollTo`).
const ANCHOR_SCROLL_SPRING: Spring = Spring::new(0.36, 0.0);
/// Ink bar slide transition duration (`motionDurationSlow` = 0.3s `ease-in-out`).
const ANCHOR_INK_DURATION: f32 = 0.3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AnchorDirection {
    #[default]
    Vertical,
    Horizontal,
}

/// One TOC link entry in `Anchor`.
#[derive(Clone)]
pub struct AnchorLink {
    pub key: String,
    pub title: Slot,
    pub target_key: String,
    pub target_offset: Option<f32>,
    pub children: Vec<AnchorLink>,
}

impl AnchorLink {
    pub fn new(key: impl Into<String>, title: impl Into<Slot>, target_key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            target_key: target_key.into(),
            target_offset: None,
            children: Vec::new(),
        }
    }

    /// Overrides the scroll & scroll-spy threshold offset for this individual link (`targetOffset-per-link`).
    pub fn target_offset(mut self, offset: f32) -> Self {
        self.target_offset = Some(offset.max(0.0));
        self
    }

    pub fn children(mut self, children: Vec<AnchorLink>) -> Self {
        self.children = children;
        self
    }
}

/// Sticky or static outline indicator (`Anchor`) with smooth glide scroll, sliding ink bar,
/// per-link `targetOffset`, `getCurrentAnchor`, `PartModifiers<AnchorPart>`, and two-way scroll-spy
/// support backed by [`crate::WidgetStore`].
pub struct Anchor {
    key: String,
    active_key: String,
    direction: AnchorDirection,
    affix: bool,
    show_ink_in_fixed: bool,
    offset_top: f32,
    target_offset: Option<f32>,
    bounds: f32,
    items: Vec<AnchorLink>,
    get_current_anchor: Option<CurrentAnchorFn>,
    live_scroll_spy: bool,
    parts: PartModifiers<AnchorPart>,
    on_click: Option<StrHandler>,
    on_change: Option<StrHandler>,
}

type CurrentAnchorFn = Rc<dyn Fn(&str) -> String>;

impl Anchor {
    pub fn new(key: impl Into<String>, active_key: impl Into<String>, items: Vec<AnchorLink>) -> Self {
        Self {
            key: key.into(),
            active_key: active_key.into(),
            direction: AnchorDirection::Vertical,
            affix: true,
            show_ink_in_fixed: false,
            offset_top: 0.0,
            target_offset: None,
            bounds: 5.0,
            items,
            get_current_anchor: None,
            live_scroll_spy: false,
            parts: PartModifiers::default(),
            on_click: None,
            on_change: None,
        }
    }

    pub fn direction(mut self, dir: AnchorDirection) -> Self {
        self.direction = dir;
        self
    }

    /// Fixed affix mode (`true` by default; attaches `.sticky_top(offset_top)` when placed inside
    /// a vertical scroll viewport). Set `false` for static non-affixed TOC.
    pub fn affix(mut self, affix: bool) -> Self {
        self.affix = affix;
        self
    }

    /// Whether to show the active indicator rail/ink when `affix(false)`.
    pub fn show_ink_in_fixed(mut self, show: bool) -> Self {
        self.show_ink_in_fixed = show;
        self
    }

    /// Pixels to offset from the top of the scroll container when `affix(true)` (default `0.0`).
    /// Also used as the default `target_offset` when [`Self::target_offset`] is not explicitly set.
    pub fn offset_top(mut self, offset: f32) -> Self {
        self.offset_top = offset.max(0.0);
        self
    }

    /// Explicit scroll landing & scroll-spy threshold offset from viewport top (defaults to `offset_top`).
    pub fn target_offset(mut self, offset: f32) -> Self {
        self.target_offset = Some(offset.max(0.0));
        self
    }

    /// Bounding tolerance area of anchor in points (official Ant Design default: `5.0`).
    pub fn bounds(mut self, bounds: f32) -> Self {
        self.bounds = bounds.max(0.0);
        self
    }

    /// Custom active anchor highlight override (`getCurrentAnchor(active_link) -> override_key`).
    pub fn get_current_anchor(mut self, f: impl Fn(&str) -> String + 'static) -> Self {
        self.get_current_anchor = Some(Rc::new(f));
        self
    }

    /// Enables zero-rebuild live scroll-spy updates for vertical `Anchor` TOCs: link colors
    /// and the active 2px ink bar update directly via `Live` handles from viewport scroll
    /// events without rebuilding the surrounding view. Clicks still smoothly slide the ink bar.
    pub fn live_scroll_spy(mut self, live: bool) -> Self {
        self.live_scroll_spy = live;
        self
    }

    /// Attaches semantic part style/attribute overrides via [`PartModifiers<AnchorPart>`].
    pub fn parts(mut self, parts: PartModifiers<AnchorPart>) -> Self {
        self.parts = parts;
        self
    }

    /// Fired whenever an anchor link is clicked (receives the clicked link `key`).
    pub fn on_click<S: 'static>(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        self.on_click = Some(std::rc::Rc::new(move |s: rune::StateAccess<'_>, k, tx| {
            f(s.downcast::<S>(), k, tx);
        }));
        self
    }

    /// Fired when the active anchor link changes on click (pair with [`Anchor::bind_target_tx`]
    /// to receive scroll-driven active link changes in app state `S`).
    pub fn on_change<S: 'static>(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        self.on_change = Some(std::rc::Rc::new(move |s: rune::StateAccess<'_>, k, tx| {
            f(s.downcast::<S>(), k, tx);
        }));
        self
    }

    /// Binds a vertical scroll container to `anchor_key` so scroll-spy measures section positions
    /// relative to that viewport (immune to outer scrolling) and releases click-lock on user scroll.
    pub fn bind_viewport(cx: &UiCtx, anchor_key: impl Into<String>, el: El) -> El {
        let anchor_id = anchor_key.into();
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let vp_rect = {
            let handle = ensure_spy(&store, &scope, &anchor_id);
            let mut spy = handle.0.borrow_mut();
            spy.has_viewport = true;
            Rc::clone(&spy.vp_rect)
        };

        el.on_layout_any(move |rect, tx| {
            vp_rect.set(rect);
            tx.live_only();
        })
        .chain_scroll_offset(move |pos: ScrollPos| {
            on_viewport_scroll(&store, &scope, &anchor_id, pos);
        })
    }

    /// Binds a content section element to `anchor_key` for **uncontrolled** two-way scroll-spy.
    ///
    /// Automatically updates `Anchor`'s active highlight when scrolling crosses `target_key`,
    /// calling `tx.live_only()` on frames where the active link does not change (0 idle rebuilds).
    pub fn bind_target(
        cx: &UiCtx,
        anchor_key: impl Into<String>,
        target_key: impl Into<String>,
        el: El,
    ) -> El {
        let anchor_id = anchor_key.into();
        let target_id = target_key.into();
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        register_target_owner(&store, &scope, &target_id, &anchor_id);

        el.on_layout_any(move |rect, tx| {
            if record_target_and_eval(&store, &scope, &anchor_id, &target_id, rect[1]).is_some() {
                tx.instant();
            } else {
                tx.live_only();
            }
        })
    }

    /// Binds a content section element to `anchor_key` for zero-rebuild live scroll-spy
    /// (pair with [`Anchor::live_scroll_spy(true)`]). Updates cached target positions and
    /// live TOC highlights using `tx.live_only()` so scrolling triggers 0 view rebuilds.
    pub fn bind_target_live(
        cx: &UiCtx,
        anchor_key: impl Into<String>,
        target_key: impl Into<String>,
        el: El,
    ) -> El {
        let anchor_id = anchor_key.into();
        let target_id = target_key.into();
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        register_target_owner(&store, &scope, &target_id, &anchor_id);

        el.on_layout_any(move |rect, tx| {
            record_target_and_eval_live(&store, &scope, &anchor_id, &target_id, rect[1]);
            tx.live_only();
        })
    }

    /// Binds a content section element to `anchor_key` for **controlled** two-way scroll-spy.
    ///
    /// Invokes `on_change(state, new_active_key, tx)` ONLY when scrolling switches the active link;
    /// calls `tx.live_only()` on all other scroll frames so scrolling incurs zero redundant view runs.
    pub fn bind_target_tx<S: 'static>(
        cx: &UiCtx,
        anchor_key: impl Into<String>,
        target_key: impl Into<String>,
        el: El,
        on_change: impl Fn(&mut S, &str, &mut Tx) + 'static,
    ) -> El {
        let anchor_id = anchor_key.into();
        let target_id = target_key.into();
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        register_target_owner(&store, &scope, &target_id, &anchor_id);

        el.chain_on_layout_tx::<S>(move |st, rect, tx| {
            if let Some(next) = record_target_and_eval(&store, &scope, &anchor_id, &target_id, rect[1])
            {
                tx.instant();
                on_change(st, &next, tx);
            } else {
                tx.live_only();
            }
        })
    }

    /// Synchronizes an anchor's link list & offsets even when the `Anchor` widget itself is
    /// responsively hidden (e.g. narrow viewports), keeping scroll-spy state up to date.
    pub fn sync_links(
        cx: &UiCtx,
        anchor_key: impl Into<String>,
        active_key: &str,
        items: &[AnchorLink],
        target_offset: f32,
        bounds: f32,
    ) -> String {
        Self::sync_links_with_motion(cx, anchor_key, active_key, items, target_offset, bounds).0
    }

    fn sync_links_with_motion(
        cx: &UiCtx,
        anchor_key: impl Into<String>,
        active_key: &str,
        items: &[AnchorLink],
        target_offset: f32,
        bounds: f32,
    ) -> (String, bool) {
        let anchor_id = anchor_key.into();
        sync_links_in_store(
            cx.store(),
            cx.scope(),
            &anchor_id,
            active_key,
            items,
            target_offset,
            bounds,
        )
    }

    /// Returns the currently active link key tracked for `anchor_key` in `cx.store()`, if initialized.
    pub fn active_key(cx: &UiCtx, anchor_key: &str) -> Option<String> {
        read_active_key(cx.store(), cx.scope(), anchor_key)
    }

    /// Shared smooth glide configuration matching Ant Design's 450ms `scrollTo`.
    pub fn smooth_glide() -> ScrollGlide {
        ScrollGlide::new()
            .spring(ANCHOR_SCROLL_SPRING)
            .pre_jump(false)
    }

    fn effective_target_offset(&self) -> f32 {
        self.target_offset.unwrap_or(self.offset_top)
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let eff_offset = self.effective_target_offset();
        let (spy_active, animate_ink) = Self::sync_links_with_motion(
            cx,
            self.key.clone(),
            &self.active_key,
            &self.items,
            eff_offset,
            self.bounds,
        );
        let active_key = if let Some(ref getter) = self.get_current_anchor {
            let over = getter(&spy_active);
            if over.is_empty() {
                spy_active
            } else {
                over
            }
        } else {
            spy_active
        };
        let show_ink = self.affix || self.show_ink_in_fixed;

        if self.direction == AnchorDirection::Horizontal {
            let rail = self.parts.apply_part(
                AnchorPart::Rail,
                el().pin(Some(0.0), None, Some(0.0), Some(0.0))
                    .h(1.0)
                    .fill(theme.color_split)
                    .inert(),
                theme,
            );
            let mut r = row()
                .key(self.key.clone())
                .role("navigation")
                .label("Anchor")
                .w_full()
                .gap(theme.padding)
                .child(rail);

            for item in &self.items {
                let active = item.key == active_key;
                let plain_title = item.title.search_text().unwrap_or("").trim().to_owned();
                let a11y_label = if plain_title.is_empty() {
                    item.key.clone()
                } else {
                    plain_title
                };
                let fg = if active {
                    theme.primary.text
                } else {
                    theme.color_text
                };

                let label_el = item.title.render_text_with(cx, |txt, _| {
                    let mut t = text(txt).font(theme.font_base()).color(fg);
                    if !active {
                        t = t.group_color(theme.primary.hover);
                    }
                    t
                });
                let label_el = self.parts.apply_part(AnchorPart::Title, label_el, theme);

                let link_off = item.target_offset.unwrap_or(eff_offset);
                let mut link = el()
                    .key(format!("{}/{}", self.key, item.key))
                    .role("link")
                    .label(a11y_label)
                    .pt(theme.padding_xs)
                    .pb(theme.padding_xs + 2.0)
                    .hover_group_pointer()
                    .cursor(Cursor::Pointer)
                    .focusable(true)
                    .keyboard_focus_only()
                    .focus_ring(2.0, 1.0, theme.primary.border)
                    .on_press(self.press_handler(cx, &item.key, &item.target_key, link_off))
                    .child(label_el);

                if active && show_ink {
                    let ink_anim: Anim = if theme.motion && animate_ink {
                        Curve::tween(ANCHOR_INK_DURATION, Easing::EASE_IN_OUT).into()
                    } else {
                        Anim::INSTANT
                    };
                    let mut ink = el()
                        .key(format!("{}/{}/ink", self.key, item.key))
                        .matched(format!("anchor-ink:{}", self.key))
                        .matched_in_place()
                        .matched_motion(ink_anim)
                        .pin(Some(0.0), None, Some(0.0), Some(0.0))
                        .h(2.0)
                        .fill(theme.primary.text)
                        .inert();
                    if theme.motion && animate_ink {
                        ink = ink.animated_changes();
                    }
                    ink = self.parts.apply_part(AnchorPart::Ink, ink, theme);
                    link = link.child(ink);
                }
                link = self.parts.apply_part(AnchorPart::Link, link, theme);
                r = r.child(link);
            }
            let r = self.parts.apply_part(AnchorPart::Root, r, theme);
            let r = self.parts.apply_root(r, theme);
            return if self.affix {
                r.sticky_top(self.offset_top)
            } else {
                r
            };
        }

        // Seamless vertical 2px rail + smooth matched sliding blue ink bar (`.ant-anchor-ink`).
        let mut list = col()
            .key(self.key.clone())
            .role("navigation")
            .label("Anchor")
            .w_full()
            .gap(0.0);
        if show_ink {
            let rail = self.parts.apply_part(
                AnchorPart::Rail,
                el().pin(Some(0.0), Some(0.0), None, Some(0.0))
                    .w(2.0)
                    .fill(theme.color_split)
                    .inert(),
                theme,
            );
            list = list.child(rail);
        }
        let live_state = if self.live_scroll_spy {
            let mut depths = HashMap::new();
            let mut ink_rects = HashMap::new();
            let mut cur_y = 0.0_f32;
            collect_live_layout(&self.items, 0, theme, &mut cur_y, &mut depths, &mut ink_rects);
            let handle = ensure_spy(cx.store(), cx.scope(), &self.key);
            let mut spy = handle.0.borrow_mut();
            spy.live_mode = true;
            spy.link_depths = depths;
            spy.link_ink_rects = ink_rects;
            spy.palette = (theme.primary.text, theme.color_text, theme.color_text_secondary);
            spy.motion_enabled = theme.motion;
            let (primary, fg0, fg1) = spy.palette;
            let keys: Vec<(String, usize)> = spy.link_depths.iter().map(|(k, &d)| (k.clone(), d)).collect();
            for (k, depth) in keys {
                let want = if k == active_key {
                    primary
                } else if depth == 0 {
                    fg0
                } else {
                    fg1
                };
                spy.link_fgs
                    .entry(k)
                    .or_insert_with(|| (rune::Live::new(want), want));
            }
            sync_live_visuals(&mut spy, animate_ink);
            let fgs = spy.link_fgs.clone();
            let ink_live = spy.ink_rect.clone();
            Some((fgs, ink_live))
        } else {
            None
        };

        for item in &self.items {
            list = list.child(self.render_link(
                cx,
                item,
                0,
                &active_key,
                show_ink && live_state.is_none(),
                animate_ink,
                eff_offset,
                theme,
                live_state.as_ref().map(|(fgs, _)| fgs),
            ));
        }
        if show_ink
            && let Some((_, ink_live)) = live_state
        {
            let ink_anim: Anim = if theme.motion {
                Curve::tween(ANCHOR_INK_DURATION, Easing::EASE_IN_OUT).into()
            } else {
                Anim::INSTANT
            };
            let ink = self.parts.apply_part(
                AnchorPart::Ink,
                el().key(format!("{}/ink", self.key))
                    .absolute(0.0, 0.0)
                    .live_rect(ink_live.smooth_with(ink_anim))
                    .fill(theme.primary.text)
                    .inert(),
                theme,
            );
            list = list.child(ink);
        }
        let list = self.parts.apply_part(AnchorPart::Root, list, theme);
        let list = self.parts.apply_root(list, theme);
        if self.affix {
            list.sticky_top(self.offset_top)
        } else {
            list
        }
    }

    fn press_handler(
        &self,
        cx: &UiCtx,
        link_key: &str,
        target_key: &str,
        eff_offset: f32,
    ) -> rune::TxHandler {
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let anchor_id = self.key.clone();
        let k = link_key.to_owned();
        let target = target_key.to_owned();
        let on_click = self.on_click.clone();
        let on_change = self.on_change.clone();

        rune::TxHandler::from_erased(move |mut s, tx| {
            let (changed, dest_y) =
                handle_link_press(&store, &scope, &anchor_id, &k, &target, eff_offset);

            if let Some(y) = dest_y {
                tx.scroll_to_glide(&target, 0.0, y, Self::smooth_glide());
            } else {
                tx.scroll_key_to(&target, eff_offset);
            }

            if let Some(h) = &on_click {
                h(s.reborrow(), &k, tx);
            }
            if changed
                && let Some(h) = &on_change
            {
                h(s, &k, tx);
            }
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn render_link(
        &self,
        cx: &UiCtx,
        item: &AnchorLink,
        depth: usize,
        active_key: &str,
        show_ink: bool,
        animate_ink: bool,
        eff_offset: f32,
        theme: &AntTheme,
        live_fgs: Option<&HashMap<String, (rune::Live<rune::Color>, rune::Color)>>,
    ) -> El {
        let active = item.key == active_key;
        let plain_title = item.title.search_text().unwrap_or("").trim().to_owned();
        let a11y_label = if plain_title.is_empty() {
            item.key.clone()
        } else {
            plain_title
        };

        let pad_block = if depth == 0 {
            theme.padding_xxs
        } else {
            (theme.padding_xxs * 0.5).max(2.0)
        };
        let indent = 2.0 + theme.padding_sm + (depth as f32) * theme.padding_sm;
        let live_entry = live_fgs.and_then(|m| m.get(&item.key));
        let fg = if let Some((_, cached_c)) = live_entry {
            *cached_c
        } else if active {
            theme.primary.text
        } else if depth == 0 {
            theme.color_text
        } else {
            theme.color_text_secondary
        };

        let label_el = item.title.render_text_with(cx, |txt, _| {
            let mut t = text(txt).truncate().font(theme.font_base()).color(fg);
            if let Some((fg_live, _)) = live_entry {
                t = t.live_text_color(fg_live).group_color(theme.primary.text_hover);
            } else if !active {
                t = t.group_color(theme.primary.text_hover);
            }
            t
        });
        let label_el = self.parts.apply_part(AnchorPart::Title, label_el, theme);

        let link_off = item.target_offset.unwrap_or(eff_offset);
        let mut link = row()
            .key(format!("{}/{}", self.key, item.key))
            .role("link")
            .label(a11y_label)
            .w_full()
            .min_w(0.0)
            .pl(indent)
            .py(pad_block)
            .hover_group_pointer()
            .cursor(Cursor::Pointer)
            .focusable(true)
            .keyboard_focus_only()
            .focus_ring(2.0, 1.0, theme.primary.border)
            .on_press(self.press_handler(cx, &item.key, &item.target_key, link_off))
            .child(label_el);

        if active && show_ink {
            let ink_anim: Anim = if theme.motion && animate_ink {
                Curve::tween(ANCHOR_INK_DURATION, Easing::EASE_IN_OUT).into()
            } else {
                Anim::INSTANT
            };
            let mut ink = el()
                .key(format!("{}/{}/ink", self.key, item.key))
                .matched(format!("anchor-ink:{}", self.key))
                .matched_in_place()
                .matched_motion(ink_anim)
                .pin(Some(0.0), Some(pad_block), None, Some(pad_block))
                .w(2.0)
                .fill(theme.primary.text)
                .inert();
            if theme.motion && animate_ink {
                ink = ink.animated_changes();
            }
            ink = self.parts.apply_part(AnchorPart::Ink, ink, theme);
            link = link.child(ink);
        }
        link = self.parts.apply_part(AnchorPart::Link, link, theme);

        if item.children.is_empty() {
            link
        } else {
            let mut c = col().w_full().gap(0.0).child(link);
            for child in &item.children {
                c = c.child(self.render_link(cx, child, depth + 1, active_key, show_ink, animate_ink, eff_offset, theme, live_fgs));
            }
            c
        }
    }
}

// ─── Merged from `anchor_spy.rs (two-way scroll-spy state)` ────────────────────────────────────────────────

#[derive(Clone, Debug)]
struct ClickLock {
    key: String,
    /// Unclamped desired scroll Y when gliding via `scroll_to_glide`, or `None` for instant fallback.
    target_y: Option<f32>,
    /// Previous distance to clamped target (detects external programmatic scroll hijacking mid-glide).
    prev_dist: Option<f32>,
    /// `true` once the glide lands (or instant scroll settles).
    settled: bool,
    /// Scroll offset where the click scroll came to rest.
    settled_scroll_y: Option<f32>,
}

struct AnchorSpyState {
    initialized: bool,
    links: Vec<(String, String)>,
    link_offsets: HashMap<String, f32>,
    target_offset: f32,
    bounds: f32,
    has_viewport: bool,
    vp_rect: Rc<std::cell::Cell<[f32; 4]>>,
    scroll_y: f32,
    scroll_max: f32,
    target_content_y: HashMap<String, f32>,
    last_prop_active: String,
    current_active: String,
    click_lock: Option<ClickLock>,
    last_change_by_click: bool,
    live_mode: bool,
    ink_rect: rune::Live<[f32; 4]>,
    last_ink_rect: [f32; 4],
    link_fgs: HashMap<String, (rune::Live<rune::Color>, rune::Color)>,
    link_depths: HashMap<String, usize>,
    link_ink_rects: HashMap<String, [f32; 4]>,
    palette: (rune::Color, rune::Color, rune::Color),
    motion_enabled: bool,
}

impl Default for AnchorSpyState {
    fn default() -> Self {
        Self {
            initialized: false,
            links: Vec::new(),
            link_offsets: HashMap::new(),
            target_offset: 0.0,
            bounds: 5.0,
            has_viewport: false,
            vp_rect: Rc::new(std::cell::Cell::new([0.0; 4])),
            scroll_y: 0.0,
            scroll_max: 0.0,
            target_content_y: HashMap::new(),
            last_prop_active: String::new(),
            current_active: String::new(),
            click_lock: None,
            last_change_by_click: false,
            live_mode: false,
            ink_rect: rune::Live::new([0.0; 4]),
            last_ink_rect: [0.0; 4],
            link_fgs: HashMap::new(),
            link_depths: HashMap::new(),
            link_ink_rects: HashMap::new(),
            palette: (
                rune::Color::TRANSPARENT,
                rune::Color::TRANSPARENT,
                rune::Color::TRANSPARENT,
            ),
            motion_enabled: true,
        }
    }
}

fn collect_live_layout(
    items: &[AnchorLink],
    depth: usize,
    theme: &AntTheme,
    cur_y: &mut f32,
    depths: &mut HashMap<String, usize>,
    rects: &mut HashMap<String, [f32; 4]>,
) {
    let line_h = theme.line_height_base;
    let pad_block = if depth == 0 {
        theme.padding_xxs
    } else {
        (theme.padding_xxs * 0.5).max(2.0)
    };
    for item in items {
        depths.insert(item.key.clone(), depth);
        rects.insert(item.key.clone(), [0.0, *cur_y + pad_block, 2.0, line_h]);
        *cur_y += line_h + 2.0 * pad_block;
        if !item.children.is_empty() {
            collect_live_layout(&item.children, depth + 1, theme, cur_y, depths, rects);
        }
    }
}

fn sync_live_visuals(spy: &mut AnchorSpyState, animate_ink: bool) {
    if !spy.live_mode {
        return;
    }
    let (primary, fg0, fg1) = spy.palette;
    for (k, (live_c, cached_c)) in &mut spy.link_fgs {
        let depth = spy.link_depths.get(k).copied().unwrap_or(0);
        let want = if *k == spy.current_active {
            primary
        } else if depth == 0 {
            fg0
        } else {
            fg1
        };
        if *cached_c != want {
            *cached_c = want;
            live_c.snap(want);
        }
    }
    let want_rect = spy
        .link_ink_rects
        .get(&spy.current_active)
        .copied()
        .unwrap_or([0.0; 4]);
    if spy.last_ink_rect != want_rect {
        let first_snap = spy.last_ink_rect == [0.0; 4];
        spy.last_ink_rect = want_rect;
        if animate_ink && spy.motion_enabled && !first_snap {
            spy.ink_rect.set(want_rect);
        } else {
            spy.ink_rect.snap(want_rect);
        }
    }
}

/// Shared handle stored inside [`WidgetStore`] at `(scope, anchor_id)`.
#[derive(Clone, Default)]
struct AnchorSpyHandle(pub(super) Rc<RefCell<AnchorSpyState>>);

/// Reverse index stored at `(scope, "__antd_anchor_target/<target_key>")` so cross-anchor
/// demos (e.g. a static TOC clicking a target owned by the doc page anchor) resolve targets
/// cleanly inside the active `WidgetStore`.
#[derive(Clone, Debug, PartialEq, Eq)]
struct AnchorTargetOwner(String);

fn target_owner_key(target_key: &str) -> String {
    format!("__antd_anchor_target/{target_key}")
}

fn ensure_spy(store: &WidgetStore, scope: &str, anchor_id: &str) -> AnchorSpyHandle {
    store.get_or_insert_with(scope, anchor_id, AnchorSpyHandle::default)
}

fn register_target_owner(
    store: &WidgetStore,
    scope: &str,
    target_key: &str,
    anchor_id: &str,
) {
    store.set(
        scope,
        target_owner_key(target_key),
        AnchorTargetOwner(anchor_id.to_owned()),
    );
}

fn flatten_links(
    items: &[AnchorLink],
    out: &mut Vec<(String, String)>,
    offsets: &mut HashMap<String, f32>,
) {
    for item in items {
        out.push((item.key.clone(), item.target_key.clone()));
        if let Some(off) = item.target_offset {
            offsets.insert(item.key.clone(), off.max(0.0));
        }
        if !item.children.is_empty() {
            flatten_links(&item.children, out, offsets);
        }
    }
}

/// Official Ant Design v6 `getInternalCurrentAnchor` selection rule with click-lock,
/// per-link `targetOffset`, and short-bottom-section support.
fn compute_active(spy: &AnchorSpyState) -> Option<String> {
    if let Some(lock) = &spy.click_lock {
        return Some(lock.key.clone());
    }
    if spy.links.is_empty() || spy.target_content_y.is_empty() {
        return None;
    }

    // When scrolled all the way to the bottom of a scrollable container, highlight the last
    // bound target even if it is shorter than the viewport and cannot reach `target_offset`.
    if spy.has_viewport
        && spy.scroll_max > 0.5
        && spy.scroll_y >= spy.scroll_max - 2.0
        && let Some((k, _)) = spy
            .links
            .iter()
            .rev()
            .find(|(_, tk)| spy.target_content_y.contains_key(tk))
    {
        return Some(k.clone());
    }

    let mut best: Option<(&str, f32)> = None;
    let mut first_bound: Option<&str> = None;

    for (link_key, target_key) in &spy.links {
        let Some(&content_y) = spy.target_content_y.get(target_key) else {
            continue;
        };
        if first_bound.is_none() {
            first_bound = Some(link_key.as_str());
        }
        let eff_offset = spy
            .link_offsets
            .get(link_key)
            .copied()
            .unwrap_or(spy.target_offset);
        let threshold = eff_offset + spy.bounds;
        let top = content_y - spy.scroll_y;
        if top <= threshold && best.is_none_or(|(_, best_top)| top > best_top) {
            best = Some((link_key.as_str(), top));
        }
    }

    best.map(|(k, _)| k.to_owned())
        .or_else(|| first_bound.map(str::to_owned))
}

/// Records a target's latest window-space `y` and returns `Some(new_active)` ONLY if the
/// active anchor changed (allowing callers to call `tx.live_only()` when unchanged).
fn record_target_and_eval(
    store: &WidgetStore,
    scope: &str,
    anchor_id: &str,
    target_key: &str,
    target_window_y: f32,
) -> Option<String> {
    let _ = store.contains::<AnchorTargetOwner>(scope, &target_owner_key(target_key));
    let handle = ensure_spy(store, scope, anchor_id);
    let mut spy = handle.0.borrow_mut();

    let vp_top = if spy.has_viewport {
        let vp = spy.vp_rect.get();
        // Skip while a nested scroll container is completely culled offscreen (`[0; 4]`).
        if vp[2] <= 0.0 || vp[3] <= 0.0 {
            return None;
        }
        vp[1]
    } else {
        0.0
    };

    let content_y = (target_window_y - vp_top) + spy.scroll_y;
    spy.target_content_y.insert(target_key.to_owned(), content_y);

    let next = compute_active(&spy)?;
    if next != spy.current_active {
        spy.current_active = next.clone();
        spy.last_change_by_click = false;
        Some(next)
    } else {
        None
    }
}

fn record_target_and_eval_live(
    store: &WidgetStore,
    scope: &str,
    anchor_id: &str,
    target_key: &str,
    target_window_y: f32,
) {
    let _ = store.contains::<AnchorTargetOwner>(scope, &target_owner_key(target_key));
    let handle = ensure_spy(store, scope, anchor_id);
    let mut spy = handle.0.borrow_mut();

    let vp_top = if spy.has_viewport {
        let vp = spy.vp_rect.get();
        if vp[2] <= 0.0 || vp[3] <= 0.0 {
            return;
        }
        vp[1]
    } else {
        0.0
    };

    let content_y = (target_window_y - vp_top) + spy.scroll_y;
    spy.target_content_y.insert(target_key.to_owned(), content_y);

    if let Some(next) = compute_active(&spy)
        && next != spy.current_active
    {
        spy.current_active = next;
        spy.last_change_by_click = false;
        sync_live_visuals(&mut spy, false);
    }
}

fn on_viewport_scroll(
    store: &WidgetStore,
    scope: &str,
    anchor_id: &str,
    pos: ScrollPos,
) {
    let handle = ensure_spy(store, scope, anchor_id);
    let mut spy = handle.0.borrow_mut();
    spy.scroll_y = pos.offset[1];
    spy.scroll_max = pos.max[1];

    match pos.source {
        // Any direct user input (wheel, trackpad, scrollbar drag, keys) immediately takes over.
        ScrollSource::Direct | ScrollSource::Momentum => {
            spy.click_lock = None;
            spy.last_change_by_click = false;
        }
        ScrollSource::Programmatic => {
            let mut clear_lock = false;
            if let Some(lock) = &mut spy.click_lock {
                if !lock.settled {
                    if let Some(target_y) = lock.target_y {
                        let clamped = target_y.clamp(0.0, pos.max[1]);
                        let dist = (pos.offset[1] - clamped).abs();
                        if lock.prev_dist.is_some_and(|prev| dist > prev + 2.0) {
                            // External programmatic scroll (e.g. BackTop) moved away mid-glide.
                            clear_lock = true;
                        } else {
                            lock.prev_dist = Some(dist);
                            if dist <= 1.5 {
                                lock.settled = true;
                                lock.settled_scroll_y = Some(pos.offset[1]);
                            }
                        }
                    } else {
                        lock.settled = true;
                        lock.settled_scroll_y = Some(pos.offset[1]);
                    }
                } else if lock
                    .settled_scroll_y
                    .is_some_and(|y| (pos.offset[1] - y).abs() > 1.5)
                {
                    clear_lock = true;
                }
            }
            if clear_lock {
                spy.click_lock = None;
            }
        }
        ScrollSource::None => {
            if let Some(lock) = &mut spy.click_lock
                && !lock.settled
            {
                match lock.target_y {
                    Some(target_y) => {
                        let clamped = target_y.clamp(0.0, pos.max[1]);
                        let dist = (pos.offset[1] - clamped).abs();
                        lock.prev_dist = Some(dist);
                        if dist <= 1.5 {
                            lock.settled = true;
                            lock.settled_scroll_y = Some(pos.offset[1]);
                        }
                    }
                    None => {
                        lock.settled = true;
                        lock.settled_scroll_y = Some(pos.offset[1]);
                    }
                }
            }
        }
        _ => {}
    }

    if spy.live_mode
        && let Some(next) = compute_active(&spy)
        && next != spy.current_active
    {
        spy.current_active = next;
        spy.last_change_by_click = false;
        sync_live_visuals(&mut spy, false);
    }
}

fn sync_links_in_store(
    store: &WidgetStore,
    scope: &str,
    anchor_id: &str,
    active_key: &str,
    items: &[AnchorLink],
    target_offset: f32,
    bounds: f32,
) -> (String, bool) {
    let handle = ensure_spy(store, scope, anchor_id);
    let mut spy = handle.0.borrow_mut();

    let s = &mut *spy;
    s.links.clear();
    s.link_offsets.clear();
    flatten_links(items, &mut s.links, &mut s.link_offsets);
    spy.target_offset = target_offset.max(0.0);
    spy.bounds = bounds.max(0.0);

    if !spy.initialized {
        spy.initialized = true;
        spy.last_prop_active = active_key.to_owned();
        spy.current_active = active_key.to_owned();
    } else if spy.last_prop_active != active_key {
        spy.last_prop_active = active_key.to_owned();
        spy.current_active = active_key.to_owned();
        if spy.click_lock.as_ref().is_some_and(|l| l.key != active_key) {
            spy.click_lock = None;
        }
    }

    let animate_ink = spy.click_lock.is_some() || spy.last_change_by_click;
    (spy.current_active.clone(), animate_ink)
}

fn read_active_key(store: &WidgetStore, scope: &str, anchor_key: &str) -> Option<String> {
    let handle = store.get::<AnchorSpyHandle>(scope, anchor_key)?;
    let spy = handle.0.borrow();
    spy.initialized.then(|| spy.current_active.clone())
}

fn handle_link_press(
    store: &WidgetStore,
    scope: &str,
    anchor_id: &str,
    link_key: &str,
    target: &str,
    eff_offset: f32,
) -> (bool, Option<f32>) {
    let own_handle = ensure_spy(store, scope, anchor_id);
    let own_y = own_handle.0.borrow().target_content_y.get(target).copied();

    let dest_y = if let Some(cy) = own_y {
        Some((cy - eff_offset).max(0.0))
    } else {
        let tk = target_owner_key(target);
        let owner = store
            .get::<AnchorTargetOwner>(scope, &tk)
            .map(|o| (scope, o.0))
            .or_else(|| {
                (!scope.is_empty())
                    .then(|| store.get::<AnchorTargetOwner>("", &tk).map(|o| ("", o.0)))
                    .flatten()
            });
        if let Some((owner_scope, owner_id)) = owner
            && owner_id != anchor_id
            && let Some(owner_handle) = store.get::<AnchorSpyHandle>(owner_scope, &owner_id)
        {
            let mut owner_spy = owner_handle.0.borrow_mut();
            let resolved_y = owner_spy
                .target_content_y
                .get(target)
                .copied()
                .map(|cy| (cy - eff_offset).max(0.0));
            if let Some((owner_link, _)) = owner_spy.links.iter().find(|(_, t)| t == target) {
                let owner_link = owner_link.clone();
                owner_spy.current_active = owner_link.clone();
                owner_spy.last_change_by_click = true;
                owner_spy.click_lock = Some(ClickLock {
                    key: owner_link,
                    target_y: resolved_y,
                    prev_dist: None,
                    settled: false,
                    settled_scroll_y: None,
                });
                sync_live_visuals(&mut owner_spy, true);
            }
            resolved_y
        } else {
            None
        }
    };

    let mut spy = own_handle.0.borrow_mut();
    let changed = spy.current_active != link_key;
    spy.current_active = link_key.to_owned();
    spy.last_change_by_click = true;
    spy.click_lock = Some(ClickLock {
        key: link_key.to_owned(),
        target_y: dest_y,
        prev_dist: None,
        settled: false,
        settled_scroll_y: None,
    });
    sync_live_visuals(&mut spy, true);
    (changed, dest_y)
}
