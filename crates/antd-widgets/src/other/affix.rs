//! Ant Design `Affix` sticky container helper (`Other`).
//!
//! Supports two modes:
//! 1. **Live viewport scroll-pinning (default)**: bind the page scroll container via
//!    [`Affix::bind_viewport`] or a custom scroll container via [`Affix::bind_target`] +
//!    [`.target(key)`](Affix::target). The outer placeholder stays in normal document flow while the
//!    inner wrapper shifts via paint-time `live_offset.snap([0.0, dy])` with zero frame lag, zero
//!    layout reflow, zero view rebuilds while staying in the same pin state, and strict `0 FPS` idle.
//! 2. **Controlled / legacy mode**: passing [`.affixed(bool)`](Affix::affixed) or
//!    [`.scroll_offset(f32)`](Affix::scroll_offset) drives pinned state and optional elevated chrome
//!    directly.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use rune::{El, Live, ScrollPos, Tx, col};

use crate::context::UiCtx;
use crate::primitives::PartModifiers;
use crate::store::WidgetStore;
use crate::theme::AntThemeExt;

const DEFAULT_VIEWPORT_STORE_KEY: &str = "__antd_affix_default_viewport__";
const TARGET_VIEWPORT_STORE_PREFIX: &str = "__antd_affix_target__/";
const PIN_EPS: f32 = 0.001;
const DY_EPS: f32 = 1e-4;

/// Default elevated paint order (`zIndexPopup`) applied while affixed.
pub const AFFIX_Z_INDEX_POPUP: i16 = 20;

/// Semantic sub-parts of [`Affix`] customisable via [`PartModifiers<AffixPart>`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AffixPart {
    Root,
}

type AffixChangeFn = Rc<dyn Fn(rune::StateAccess<'_>, bool, &mut Tx)>;
type AttachLayoutChangeFn = Rc<dyn Fn(El, AffixViewportHandle, String) -> El>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct AffixTrackedState(bool);

struct AffixEntry {
    offset_top: Option<f32>,
    offset_bottom: Option<f32>,
    content_y: Option<f32>,
    ph_h: f32,
    /// Latest placeholder rect + viewport scroll_y observed in `on_layout_any` so initial-mount
    /// layout events arriving before `drawn_rect_into` writes can resolve once viewport bounds appear.
    last_ph: Option<([f32; 4], f32)>,
    live_offset: Live<[f32; 2]>,
    last_dy: f32,
    visual_pinned: bool,
    last_reported_pinned: bool,
    on_change: Option<AffixChangeFn>,
    seen_gen: u64,
}

impl AffixEntry {
    fn new(offset_top: Option<f32>, offset_bottom: Option<f32>, seen_gen: u64) -> Self {
        Self {
            offset_top,
            offset_bottom,
            content_y: None,
            ph_h: 0.0,
            last_ph: None,
            live_offset: Live::new([0.0, 0.0]),
            last_dy: 0.0,
            visual_pinned: false,
            last_reported_pinned: false,
            on_change: None,
            seen_gen,
        }
    }

    fn snap_dy(&mut self, dy: f32) {
        if (self.last_dy - dy).abs() > DY_EPS {
            self.last_dy = dy;
            self.live_offset.snap([0.0, dy]);
        }
    }

    fn resolve_pending(&mut self, vp_rect: [f32; 4]) {
        if self.content_y.is_none()
            && vp_rect[3] > 0.0
            && let Some((ph_rect, ph_sy)) = self.last_ph
        {
            self.content_y = Some((ph_rect[1] - vp_rect[1]) + ph_sy);
            self.ph_h = ph_rect[3];
        }
    }

    fn compute_pin(&self, scroll_y: f32, vp_h: f32) -> Option<(bool, f32)> {
        let content_y = self.content_y?;
        Some(compute_pin_math(
            content_y,
            self.ph_h,
            scroll_y,
            vp_h,
            self.offset_top,
            self.offset_bottom,
        ))
    }
}

fn compute_pin_math(
    content_y: f32,
    ph_h: f32,
    scroll_y: f32,
    vp_h: f32,
    offset_top: Option<f32>,
    offset_bottom: Option<f32>,
) -> (bool, f32) {
    if let Some(top) = offset_top {
        let rel_top = content_y - scroll_y;
        let pinned = rel_top < top - PIN_EPS;
        let dy = if pinned { top - rel_top } else { 0.0 };
        (pinned, dy)
    } else if let Some(bottom) = offset_bottom {
        let rel_bottom = (content_y - scroll_y) + ph_h;
        let pinned = vp_h > 0.0 && rel_bottom > vp_h - bottom + PIN_EPS;
        let dy = if pinned {
            (vp_h - bottom) - rel_bottom
        } else {
            0.0
        };
        (pinned, dy)
    } else {
        (false, 0.0)
    }
}

struct AffixViewportState {
    has_viewport: bool,
    rect_live: Live<[f32; 4]>,
    layout_rect: Rc<Cell<[f32; 4]>>,
    scroll_y: f32,
    vp_h: f32,
    build_gen: u64,
    entries: HashMap<String, AffixEntry>,
}

impl Default for AffixViewportState {
    fn default() -> Self {
        Self {
            has_viewport: false,
            rect_live: Live::new([0.0; 4]),
            layout_rect: Rc::new(Cell::new([0.0; 4])),
            scroll_y: 0.0,
            vp_h: 0.0,
            build_gen: 0,
            entries: HashMap::new(),
        }
    }
}

impl AffixViewportState {
    fn effective_vp_rect(&self) -> [f32; 4] {
        let lr = self.layout_rect.get();
        if lr[3] > 0.0 {
            lr
        } else {
            self.rect_live.get()
        }
    }

    fn effective_vp_h(&self) -> f32 {
        if self.vp_h > 0.0 {
            self.vp_h
        } else {
            self.effective_vp_rect()[3]
        }
    }

    fn update_scroll(&mut self, pos: ScrollPos) {
        self.scroll_y = pos.offset[1];
        let h = if pos.drawn[1] > 0.0 {
            pos.drawn[1]
        } else {
            pos.viewport[1]
        };
        if h > 0.0 {
            self.vp_h = h;
        }
    }

    fn recompute_all_offsets(&mut self) {
        let vp_rect = self.effective_vp_rect();
        let vp_h = self.effective_vp_h();
        let scroll_y = self.scroll_y;
        for entry in self.entries.values_mut() {
            entry.resolve_pending(vp_rect);
            if let Some((_, dy)) = entry.compute_pin(scroll_y, vp_h) {
                entry.snap_dy(dy);
            }
        }
    }

    fn prune_unseen_and_advance_gen(&mut self) {
        let current = self.build_gen;
        self.entries.retain(|_, entry| entry.seen_gen == current);
        self.build_gen = current.wrapping_add(1);
    }

    fn record_placeholder_layout(&mut self, entry_id: &str, ph_rect: [f32; 4]) -> bool {
        let vp_rect = self.effective_vp_rect();
        let vp_h = self.effective_vp_h();
        let scroll_y = self.scroll_y;
        let Some(entry) = self.entries.get_mut(entry_id) else {
            return false;
        };
        entry.last_ph = Some((ph_rect, scroll_y));
        entry.ph_h = ph_rect[3];
        if vp_rect[3] <= 0.0 {
            return false;
        }
        entry.content_y = Some((ph_rect[1] - vp_rect[1]) + scroll_y);
        let Some((pinned, dy)) = entry.compute_pin(scroll_y, vp_h) else {
            return false;
        };
        entry.snap_dy(dy);
        let needs_change = entry.on_change.is_some() && entry.last_reported_pinned != pinned;
        entry.visual_pinned != pinned || needs_change
    }
}

#[derive(Clone, Default)]
struct AffixViewportHandle(Rc<RefCell<AffixViewportState>>);

impl AffixViewportHandle {
    fn is_bound(&self) -> bool {
        self.0.borrow().has_viewport
    }
}

fn target_store_key(target_key: &str) -> String {
    format!("{TARGET_VIEWPORT_STORE_PREFIX}{target_key}")
}

fn resolve_viewport_handle(
    store: &WidgetStore,
    scope: &str,
    target: Option<&str>,
) -> AffixViewportHandle {
    match target {
        None => store.get_or_insert_with("", DEFAULT_VIEWPORT_STORE_KEY, AffixViewportHandle::default),
        Some(tk) => {
            let key = target_store_key(tk);
            if !scope.is_empty()
                && let Some(root_h) = store.get::<AffixViewportHandle>("", &key)
                && root_h.is_bound()
            {
                return root_h;
            }
            store.get_or_insert_with(scope, key, AffixViewportHandle::default)
        }
    }
}

fn attach_viewport_observers(handle: AffixViewportHandle, scroll_el: El, capture_layout: bool) -> El {
    let (rect_live, layout_rect) = {
        let mut st = handle.0.borrow_mut();
        st.has_viewport = true;
        st.prune_unseen_and_advance_gen();
        (st.rect_live.clone(), Rc::clone(&st.layout_rect))
    };

    let mut el = scroll_el.drawn_rect_into(&rect_live);
    if capture_layout {
        el = el.on_layout_any(move |rect, tx| {
            layout_rect.set(rect);
            tx.live_only();
        });
    }

    let h_sync = handle.clone();
    let h_state = handle;
    el.chain_scroll_offset(move |pos: ScrollPos| {
        let mut st = h_sync.0.borrow_mut();
        st.update_scroll(pos);
        st.recompute_all_offsets();
    })
    .chain_scroll_offset_handler(move |mut s, pos: ScrollPos, tx| {
        let (to_fire, needs_commit) = {
            let mut st = h_state.0.borrow_mut();
            st.update_scroll(pos);
            let vp_rect = st.effective_vp_rect();
            let vp_h = st.effective_vp_h();
            let scroll_y = st.scroll_y;
            let mut fire = Vec::new();
            let mut commit = false;
            for entry in st.entries.values_mut() {
                entry.resolve_pending(vp_rect);
                let Some((pinned, dy)) = entry.compute_pin(scroll_y, vp_h) else {
                    continue;
                };
                entry.snap_dy(dy);
                if entry.last_reported_pinned != pinned {
                    entry.last_reported_pinned = pinned;
                    if let Some(cb) = &entry.on_change {
                        fire.push((Rc::clone(cb), pinned));
                        commit = true;
                    }
                }
                if entry.visual_pinned != pinned {
                    commit = true;
                }
            }
            (fire, commit)
        };
        for (cb, pinned) in to_fire {
            cb(s.reborrow(), pinned, tx);
        }
        if !needs_commit {
            tx.live_only();
        }
    })
}

/// Sticky/pinned container wrapper with real viewport scroll-pinning, placeholder flow stability,
/// `on_change` transition dispatch, custom scroll targets, and optional elevated chrome.
pub struct Affix {
    key: Option<String>,
    affixed: Option<bool>,
    scroll_offset: Option<f32>,
    offset_top: Option<f32>,
    offset_bottom: Option<f32>,
    target: Option<String>,
    elevate: Option<bool>,
    z_index: i16,
    on_change: Option<AffixChangeFn>,
    attach_layout_change: Option<AttachLayoutChangeFn>,
    child: El,
    parts: PartModifiers<AffixPart>,
}

impl Affix {
    pub fn new(child: El) -> Self {
        Self {
            key: None,
            affixed: None,
            scroll_offset: None,
            offset_top: Some(0.0),
            offset_bottom: None,
            target: None,
            elevate: None,
            z_index: AFFIX_Z_INDEX_POPUP,
            on_change: None,
            attach_layout_change: None,
            child,
            parts: PartModifiers::default(),
        }
    }

    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    pub fn affixed(mut self, affixed: bool) -> Self {
        self.affixed = Some(affixed);
        self
    }

    /// Evaluates sticky pinned state from a manual scroll offset (`y >= offset_top`).
    pub fn scroll_offset(mut self, y: f32) -> Self {
        self.scroll_offset = Some(y);
        self
    }

    pub fn offset_top(mut self, top: f32) -> Self {
        self.offset_top = Some(top);
        self.offset_bottom = None;
        self
    }

    pub fn offset_bottom(mut self, bottom: f32) -> Self {
        self.offset_bottom = Some(bottom);
        self.offset_top = None;
        self
    }

    /// Binds this `Affix` to a custom scroll container registered via [`Affix::bind_target`].
    pub fn target(mut self, target_key: impl Into<String>) -> Self {
        self.target = Some(target_key.into());
        self
    }

    /// Explicitly enables or disables elevated surface chrome (background, hairline split border,
    /// tertiary shadow) when pinned. Defaults to `false` in live scroll mode and `true` in
    /// controlled `.affixed(...)` / `.scroll_offset(...)` mode.
    pub fn elevate(mut self, elevate: bool) -> Self {
        self.elevate = Some(elevate);
        self
    }

    /// Sets the elevated paint order (`zIndexPopup`) applied while affixed (default `20`).
    pub fn z_index(mut self, z_index: i16) -> Self {
        self.z_index = z_index;
        self
    }

    /// Registers a change handler invoked ONLY on real `false -> true` and `true -> false`
    /// affix transitions (`affix/demo/on-change.tsx`).
    pub fn on_change<S: 'static>(mut self, f: impl Fn(&mut S, bool, &mut Tx) + 'static) -> Self {
        let f = Rc::new(f);
        let f_scroll = Rc::clone(&f);
        self.on_change = Some(Rc::new(move |s: rune::StateAccess<'_>, v, tx| {
            f_scroll(s.downcast::<S>(), v, tx);
        }));
        let f_layout = Rc::clone(&f);
        self.attach_layout_change = Some(Rc::new(move |el, vp_handle, entry_id| {
            let f_layout = Rc::clone(&f_layout);
            el.chain_on_layout_tx::<S>(move |st, _rect, tx| {
                let (on_change_to, needs_commit) = {
                    let mut vp = vp_handle.0.borrow_mut();
                    let vp_h = vp.effective_vp_h();
                    let scroll_y = vp.scroll_y;
                    let Some(entry) = vp.entries.get_mut(&entry_id) else {
                        tx.live_only();
                        return;
                    };
                    let Some((pinned, _)) = entry.compute_pin(scroll_y, vp_h) else {
                        tx.live_only();
                        return;
                    };
                    let change = if entry.last_reported_pinned != pinned {
                        entry.last_reported_pinned = pinned;
                        Some(pinned)
                    } else {
                        None
                    };
                    let commit = change.is_some() || entry.visual_pinned != pinned;
                    (change, commit)
                };
                if let Some(next_pinned) = on_change_to {
                    f_layout(st, next_pinned, tx);
                }
                if !needs_commit {
                    tx.live_only();
                }
            })
        }));
        self
    }

    /// Customises semantic sub-parts (`Root`).
    pub fn parts(mut self, parts: PartModifiers<AffixPart>) -> Self {
        self.parts = parts;
        self
    }

    /// Binds the default page/window scroll container (stored in root scope `""`) without
    /// conflicting with `Anchor::bind_viewport` or `OverlayScrollBar`.
    pub fn bind_viewport(cx: &UiCtx, scroll_el: El) -> El {
        let handle = cx.store().get_or_insert_with(
            "",
            DEFAULT_VIEWPORT_STORE_KEY,
            AffixViewportHandle::default,
        );
        attach_viewport_observers(handle, scroll_el, false)
    }

    /// Binds a custom scrollable container under `target_key` (stored in `cx.scope()`, with root
    /// scope `""` fallback lookup when `Affix` renders in a child scope).
    ///
    /// Also captures the container's layout rect via `on_layout_any` so scrolling an enclosing
    /// viewport does not produce stale relative coordinates for nested `Affix` widgets.
    pub fn bind_target(cx: &UiCtx, target_key: impl Into<String>, scroll_el: El) -> El {
        let key = target_store_key(&target_key.into());
        let handle = cx
            .store()
            .get_or_insert_with(cx.scope(), key, AffixViewportHandle::default);
        attach_viewport_observers(handle, scroll_el, true)
    }

    /// Computes whether the affix bar is currently pinned given optional controlled/manual offset.
    pub fn is_affixed(&self) -> bool {
        if let Some(a) = self.affixed {
            return a;
        }
        if let (Some(y), Some(top)) = (self.scroll_offset, self.offset_top) {
            return y >= top;
        }
        if let (Some(y), Some(bottom)) = (self.scroll_offset, self.offset_bottom) {
            return y <= bottom;
        }
        false
    }

    /// Emits `on_change` if `next` differs from the previously recorded state in `cx.store()`.
    pub fn dispatch_if_changed(
        &self,
        cx: &UiCtx,
        s: rune::StateAccess<'_>,
        next: bool,
        tx: &mut Tx,
    ) {
        let store = cx.store();
        let scope = cx.scope();
        let k = self.key.as_deref().unwrap_or("affix");
        let prev = store
            .get::<AffixTrackedState>(scope, k)
            .is_some_and(|st| st.0);
        if prev != next {
            store.set(scope, k, AffixTrackedState(next));
            if let Some(cb) = &self.on_change {
                cb(s, next, tx);
            }
        }
    }

    fn apply_elevated_chrome(mut wrap: El, is_bottom: bool, theme: &crate::theme::AntTheme) -> El {
        let edge_sides = if is_bottom {
            [1.0, 0.0, 0.0, 0.0]
        } else {
            [0.0, 0.0, 1.0, 0.0]
        };
        let split_c = if theme.dark {
            theme.color_border_secondary
        } else {
            theme.color_split
        };
        wrap = wrap
            .fill(theme.color_bg_elevated)
            .border_sides(edge_sides, split_c);
        theme.apply_shadow(wrap, &theme.box_shadow_tertiary)
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let controlled = self.affixed.is_some() || self.scroll_offset.is_some();
        let is_bottom = self.offset_bottom.is_some();
        let scope = cx.scope();

        if controlled {
            let pinned = self.is_affixed();
            if let Some(ref k) = self.key {
                cx.store().set(scope, k, AffixTrackedState(pinned));
                let vp_key = match self.target.as_deref() {
                    None => DEFAULT_VIEWPORT_STORE_KEY.to_owned(),
                    Some(tk) => target_store_key(tk),
                };
                let vp_scope = if self.target.is_none() { "" } else { scope };
                if let Some(vp_h) = cx.store().get::<AffixViewportHandle>(vp_scope, &vp_key) {
                    let entry_id = format!("{scope}::{k}");
                    vp_h.0.borrow_mut().entries.remove(&entry_id);
                }
            }
            let mut wrap = col().w_fit().items_start().child(self.child);
            if let Some(ref key) = self.key {
                wrap = wrap.key(key.clone());
            }
            if pinned {
                if self.elevate.unwrap_or(true) {
                    wrap = Self::apply_elevated_chrome(wrap, is_bottom, theme);
                }
                wrap = wrap.paint_order(self.z_index);
            }
            let root = self.parts.apply_part(AffixPart::Root, wrap, theme);
            return self.parts.apply_root(root, theme);
        }

        // Live viewport scroll-pinning mode.
        let Some(ref k) = self.key else {
            let wrap = col().w_fit().items_start().child(self.child);
            let root = self.parts.apply_part(AffixPart::Root, wrap, theme);
            return self.parts.apply_root(root, theme);
        };

        let vp_handle = resolve_viewport_handle(cx.store(), scope, self.target.as_deref());
        let entry_id = format!("{scope}::{k}");
        let (live_offset, pinned) = {
            let mut vp = vp_handle.0.borrow_mut();
            let build_gen = vp.build_gen;
            let vp_rect = vp.effective_vp_rect();
            let vp_h = vp.effective_vp_h();
            let scroll_y = vp.scroll_y;
            let entry = vp
                .entries
                .entry(entry_id.clone())
                .or_insert_with(|| AffixEntry::new(self.offset_top, self.offset_bottom, build_gen));
            entry.seen_gen = build_gen;
            entry.offset_top = self.offset_top;
            entry.offset_bottom = self.offset_bottom;
            entry.on_change = self.on_change.clone();
            entry.resolve_pending(vp_rect);
            let pinned = if let Some((p, dy)) = entry.compute_pin(scroll_y, vp_h) {
                entry.snap_dy(dy);
                p
            } else {
                false
            };
            entry.visual_pinned = pinned;
            (entry.live_offset.clone(), pinned)
        };
        cx.store().set(scope, k, AffixTrackedState(pinned));

        let z = self.z_index;
        let is_page_affix = self.target.is_none();
        let mut wrap = col()
            .key(k.clone())
            .w_fit()
            .items_start()
            .live_offset(&live_offset)
            .child(self.child);
        if pinned {
            if self.elevate.unwrap_or(false) {
                wrap = Self::apply_elevated_chrome(wrap, is_bottom, theme);
            }
            wrap = wrap.paint_order(z);
            if is_page_affix {
                wrap = wrap.raise();
            }
        }
        let root = self.parts.apply_part(AffixPart::Root, wrap, theme);
        let root = self.parts.apply_root(root, theme);

        let vp_for_layout = vp_handle.clone();
        let id_for_layout = entry_id.clone();
        let mut placeholder = col()
            .key(format!("{k}/placeholder"))
            .w_fit()
            .items_start()
            .on_layout_any(move |ph_rect, tx| {
                let needs_commit = vp_for_layout
                    .0
                    .borrow_mut()
                    .record_placeholder_layout(&id_for_layout, ph_rect);
                if !needs_commit {
                    tx.live_only();
                }
            })
            .child(root);
        if pinned {
            placeholder = placeholder.paint_order(z);
        }
        if let Some(attach) = self.attach_layout_change {
            placeholder = attach(placeholder, vp_handle, entry_id);
        }
        placeholder
    }
}

#[cfg(test)]
mod tests {
    use rune::{Cx, Env, Runtime, ScrollSpec, el, text};

    use super::*;
    use crate::navigation::{Anchor, AnchorLink};
    use crate::store::WidgetStore;
    use crate::theme::AntTheme;

    fn pump<S: 'static>(rt: &mut Runtime<S>, frames: usize) {
        for _ in 0..frames {
            rt.frame(1.0 / 60.0);
        }
    }

    fn settle<S: 'static>(rt: &mut Runtime<S>) {
        for _ in 0..30 {
            if !rt.frame(1.0 / 60.0) {
                break;
            }
        }
    }

    fn el_rect<S: 'static>(rt: &Runtime<S>, key: &str) -> [f32; 4] {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("element `{key}` not found"))
            .rect
    }

    #[test]
    fn affix_builds_with_ui_ctx_and_elevates_when_affixed() {
        fn view(affixed: &bool, _: &mut Cx<bool>) -> El {
            let cx = UiCtx::standalone(&AntTheme::light());
            el().size(200.0, 80.0).child(
                Affix::new(text("Pinned header"))
                    .key("affix-box")
                    .offset_top(12.0)
                    .affixed(*affixed)
                    .build(&cx),
            )
        }

        let mut rt = Runtime::new(false, view, (200.0, 80.0), Env::new(true, 1.0));
        rt.frame(0.0);
        let resting = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("affix-box"))
            .unwrap();
        assert_eq!(resting.fill, rune::Color::TRANSPARENT);

        rt.update(|st, _| *st = true);
        settle(&mut rt);
        let pinned = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("affix-box"))
            .unwrap();
        assert_eq!(pinned.fill, AntTheme::light().color_bg_elevated);
    }

    #[test]
    fn affix_live_offset_top_pins_shifts_on_prop_change_and_fires_on_change_once() {
        struct St {
            store: WidgetStore,
            offset_top: f32,
            changes: Vec<bool>,
        }

        fn view(s: &St, _: &mut Cx<St>) -> El {
            let theme = AntTheme::light();
            let root_cx = UiCtx::new(
                theme,
                crate::locale::AntLocale::en_us(),
                s.store.clone(),
                Rc::new(crate::host::NoopHost),
            );
            let doc_cx = root_cx.with_scope("doc/affix");
            let content = col()
                .w_full()
                .child(el().w_full().h(200.0))
                .child(
                    Affix::new(el().key("inner-top").size(100.0, 32.0))
                        .key("aff-top")
                        .offset_top(s.offset_top)
                        .on_change(|st: &mut St, pinned, _| st.changes.push(pinned))
                        .build(&doc_cx),
                )
                .child(el().w_full().h(1000.0));
            let scroll = col()
                .key("vp")
                .w_full()
                .h(400.0)
                .scroll(ScrollSpec { stick_bottom: false })
                .child(content);
            let scroll = Anchor::bind_viewport(&doc_cx, "doc-anc", scroll);
            let _ = Anchor::new(
                "doc-anc",
                "s1",
                vec![AnchorLink::new("s1", "S1", "aff-top/placeholder")],
            );
            Affix::bind_viewport(&root_cx, scroll)
        }

        let mut rt = Runtime::new(
            St {
                store: WidgetStore::new(),
                offset_top: 50.0,
                changes: Vec::new(),
            },
            view,
            (400.0, 400.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        pump(&mut rt, 3);
        let init_y = el_rect(&rt, "aff-top")[1];
        assert!((init_y - 200.0).abs() < 1.0, "init_y={init_y}");
        assert!(rt.state.changes.is_empty());

        // Scroll past 200 - 50 = 150px threshold.
        rt.wheel(100.0, 100.0, -220.0);
        pump(&mut rt, 4);
        let pinned_y = el_rect(&rt, "aff-top")[1];
        assert!((pinned_y - 50.0).abs() < 1.0, "pinned_y={pinned_y}");
        assert_eq!(rt.state.changes, vec![true]);

        // Placeholder stays in document flow at 200 - 220 = -20px.
        let ph_y = el_rect(&rt, "aff-top/placeholder")[1];
        assert!((ph_y - -20.0).abs() < 1.0, "ph_y={ph_y}");

        // Further scrolling keeps it pinned with zero extra on_change calls and zero view commits.
        let commits_before = rt.stats.commits;
        rt.wheel(100.0, 100.0, -180.0);
        pump(&mut rt, 4);
        assert!((el_rect(&rt, "aff-top")[1] - 50.0).abs() < 1.0);
        assert_eq!(rt.state.changes, vec![true]);
        assert_eq!(rt.stats.commits, commits_before, "staying pinned must trigger 0 view commits");

        // Dynamic offset_top update shifts the pinned element on the very same frame.
        rt.update(|st, _| st.offset_top = 80.0);
        rt.frame(1.0 / 60.0);
        let shifted_y = el_rect(&rt, "aff-top")[1];
        assert!((shifted_y - 80.0).abs() < 1.0, "shifted_y={shifted_y}");

        // Scroll back to top un-pins cleanly and fires on_change(false) once.
        rt.wheel(100.0, 100.0, 500.0);
        pump(&mut rt, 4);
        let unpinned_y = el_rect(&rt, "aff-top")[1];
        assert!((unpinned_y - 200.0).abs() < 1.0, "unpinned_y={unpinned_y}");
        assert_eq!(rt.state.changes, vec![true, false]);
        assert!(!rt.animating());
        assert!(rt.next_wake().is_none());
    }

    #[test]
    fn affix_offset_bottom_pins_initially_shifts_on_prop_change_and_unpins() {
        struct St {
            store: WidgetStore,
            offset_bottom: f32,
        }

        fn view(s: &St, _: &mut Cx<St>) -> El {
            let cx = UiCtx::new(
                AntTheme::light(),
                crate::locale::AntLocale::en_us(),
                s.store.clone(),
                Rc::new(crate::host::NoopHost),
            );
            let scroll = col()
                .key("vp")
                .w_full()
                .h(400.0)
                .scroll(ScrollSpec { stick_bottom: false })
                .child(el().w_full().h(600.0))
                .child(
                    Affix::new(el().size(120.0, 32.0))
                        .key("aff-bot")
                        .offset_bottom(s.offset_bottom)
                        .build(&cx),
                )
                .child(el().w_full().h(400.0));
            Affix::bind_viewport(&cx, scroll)
        }

        let mut rt = Runtime::new(
            St {
                store: WidgetStore::new(),
                offset_bottom: 60.0,
            },
            view,
            (400.0, 400.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        pump(&mut rt, 4);
        // Pinned bottom edge sits at vp_h - offset_bottom = 340 -> top at 308.
        let init_y = el_rect(&rt, "aff-bot")[1];
        assert!((init_y - 308.0).abs() < 1.0, "init_y={init_y}");

        // Bumping offset_bottom shifts pinned element upward on the very same frame.
        rt.update(|st, _| st.offset_bottom = 80.0);
        rt.frame(1.0 / 60.0);
        let shifted_y = el_rect(&rt, "aff-bot")[1];
        assert!((shifted_y - 288.0).abs() < 1.0, "shifted_y={shifted_y}");

        // Scroll far enough down so bottom edge rises above 320 -> un-pins into document flow.
        rt.wheel(100.0, 100.0, -400.0);
        pump(&mut rt, 4);
        let unpinned_y = el_rect(&rt, "aff-bot")[1];
        assert!((unpinned_y - 200.0).abs() < 1.0, "unpinned_y={unpinned_y}");
        assert!(!rt.animating());
        assert!(rt.next_wake().is_none());
    }

    #[test]
    fn affix_nested_target_ignores_outer_scroll_and_pins_on_inner_scroll() {
        struct St {
            store: WidgetStore,
        }

        fn view(s: &St, _: &mut Cx<St>) -> El {
            let cx = UiCtx::new(
                AntTheme::light(),
                crate::locale::AntLocale::en_us(),
                s.store.clone(),
                Rc::new(crate::host::NoopHost),
            );
            let inner_scroll = Affix::bind_target(
                &cx,
                "tgt",
                col()
                    .key("tgt-scroll")
                    .w(260.0)
                    .h(160.0)
                    .clip_rounded(0.0)
                    .scroll(ScrollSpec { stick_bottom: false })
                    .child(
                        col()
                            .w_full()
                            .h(800.0)
                            .child(el().w_full().h(40.0))
                            .child(
                                Affix::new(el().size(120.0, 32.0))
                                    .key("aff-tgt")
                                    .target("tgt")
                                    .offset_top(0.0)
                                    .build(&cx),
                            ),
                    ),
            );
            let outer = col()
                .key("outer-scroll")
                .w_full()
                .h(400.0)
                .scroll(ScrollSpec { stick_bottom: false })
                .child(el().w_full().h(100.0))
                .child(inner_scroll)
                .child(el().w_full().h(800.0));
            Affix::bind_viewport(&cx, outer)
        }

        let mut rt = Runtime::new(
            St {
                store: WidgetStore::new(),
            },
            view,
            (400.0, 400.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        pump(&mut rt, 4);
        assert!((el_rect(&rt, "aff-tgt")[1] - 140.0).abs() < 1.0);

        // Scrolling OUTER container moves target box up by 80px; affix must stay 40px below target top!
        rt.wheel(350.0, 200.0, -80.0);
        pump(&mut rt, 4);
        let box_y = el_rect(&rt, "tgt-scroll")[1];
        let aff_y = el_rect(&rt, "aff-tgt")[1];
        assert!((box_y - 20.0).abs() < 1.0, "box_y={box_y}");
        assert!(
            (aff_y - (box_y + 40.0)).abs() < 1.0,
            "outer scroll must not falsely pin nested target: box_y={box_y}, aff_y={aff_y}"
        );

        // Scrolling INNER container by 120px pins affix exactly at top of target box.
        rt.wheel(100.0, box_y + 80.0, -120.0);
        pump(&mut rt, 4);
        let aff_pinned_y = el_rect(&rt, "aff-tgt")[1];
        assert!(
            (aff_pinned_y - box_y).abs() < 1.0,
            "aff_pinned_y={aff_pinned_y}, box_y={box_y}"
        );
        assert!(!rt.animating());
        assert!(rt.next_wake().is_none());
    }

    #[test]
    fn affix_prunes_stale_entries_on_page_switch() {
        struct St {
            store: WidgetStore,
            show_affix: bool,
            changes: Vec<bool>,
        }

        fn view(s: &St, _: &mut Cx<St>) -> El {
            let cx = UiCtx::new(
                AntTheme::light(),
                crate::locale::AntLocale::en_us(),
                s.store.clone(),
                Rc::new(crate::host::NoopHost),
            );
            let mut body = col().w_full();
            if s.show_affix {
                body = body.child(el().w_full().h(200.0)).child(
                    Affix::new(el().size(80.0, 32.0))
                        .key("page-affix")
                        .offset_top(50.0)
                        .on_change(|st: &mut St, p, _| st.changes.push(p))
                        .build(&cx),
                );
            }
            body = body.child(el().w_full().h(900.0));
            let scroll = col()
                .key("vp")
                .w_full()
                .h(400.0)
                .scroll(ScrollSpec { stick_bottom: false })
                .child(body);
            Affix::bind_viewport(&cx, scroll)
        }

        let mut rt = Runtime::new(
            St {
                store: WidgetStore::new(),
                show_affix: true,
                changes: Vec::new(),
            },
            view,
            (400.0, 400.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        pump(&mut rt, 3);
        rt.wheel(100.0, 100.0, -250.0);
        pump(&mut rt, 3);
        assert_eq!(rt.state.changes, vec![true]);

        // Leave page (unmount affix) and scroll back to top: no phantom callback fires!
        rt.update(|st, _| st.show_affix = false);
        pump(&mut rt, 2);
        rt.wheel(100.0, 100.0, 250.0);
        pump(&mut rt, 3);
        assert_eq!(rt.state.changes, vec![true]);
    }
}
