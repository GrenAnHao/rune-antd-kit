//! Pointer-anchored desktop context menus (`ContextMenu`, `ContextMenuArea`, `ContextMenuExt`).
//!
//! Renders native-style right-click / `Shift+F10` / `Menu` floating menus in `cx.push_popup(...)`
//! with viewport-edge clamping and automatic left/up flipping (`FloatingPlacement` +
//! `resolve_submenu_side`), cascading submenus with dynamic hover-bridges, checkable/radio items,
//! shortcut hints, keyboard traversal (`Up`/`Down`/`Left`/`Right`/`Home`/`End`/`Enter`/`Space`/`Escape`),
//! Escape focus return, and lazy localization via [`DesktopLocale::context_menu`].
//!
//! # Example
//!
//! ```rust
//! use antd_desktop::context_menu::{
//!     ContextMenu, ContextMenuArea, ContextMenuItem, StandardEditAction,
//! };
//! use antd_desktop::prelude::*;
//! use rune::text;
//!
//! let cx = UiCtx::standalone(&AntTheme::light());
//! let menu = ContextMenu::new("doc-menu")
//!     .item(ContextMenuItem::edit(StandardEditAction::Copy))
//!     .item(ContextMenuItem::edit(StandardEditAction::Paste))
//!     .item(ContextMenuItem::divider())
//!     .item(ContextMenuItem::edit(StandardEditAction::SelectAll));
//!
//! let _area = ContextMenuArea::new("doc-area", text("Right-click here"))
//!     .menu(menu)
//!     .build(&cx);
//! ```

use std::collections::BTreeMap;
use std::rc::Rc;

use rune::{
    BoolHandler, Chord, ChordKey, ChordMod, El, KeyEvent,
    KeyHandler, KeyPlatform, PointerEvent, PointerHandler, Side, StateAccess, Tx,
    TxHandler, el, text,
};
use rune_headless::{FloatingPlacement, Placement as HeadlessPlacement, resolve_submenu_side};

use antd_primitives::context::UiCtx;
use antd_primitives::host::DesktopHost;
use antd_primitives::icons::{self, AntIcon};
use antd_primitives::primitives::{
    ConcentricRing, IconSource, MenuFocusState, MenuKeyOutcome, MenuNavItem, MenuNavKind,
    MenuRow, MenuRowPalette, MenuSurfaceCard, MotionPrimitives, PartModifiers, PopupDismiss,
    PopupFrame, Slot, attach_menu_kb_pointer_exit, find_interactive_item, handle_menu_key,
    menu_divider, menu_group_header,
};
use antd_primitives::store::WidgetStore;
use antd_tokens::theme::AntTheme;
use antd_tokens::types::Placement as AntPlacement;

use crate::locale::DesktopLocale;

/// Semantic sub-part identifiers for [`ContextMenu`] and [`ContextMenuArea`] customization.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ContextMenuPart {
    Root, Scrim, Menu, Submenu, Item, CheckIndicator, Icon, Label, ShortcutHint, SubmenuArrow,
    Divider, GroupHeader, Empty,
}

/// Built-in localized edit commands for context menus (`DesktopLocale::context_menu` + `DesktopHost`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StandardEditAction {
    Cut, Copy, Paste, SelectAll, Delete, Rename,
}

impl StandardEditAction {
    /// Stable item identifier used when constructed via [`ContextMenuItem::edit`].
    pub const fn default_id(self) -> &'static str {
        match self {
            Self::Cut => "edit-cut", Self::Copy => "edit-copy", Self::Paste => "edit-paste",
            Self::SelectAll => "edit-select-all", Self::Delete => "edit-delete", Self::Rename => "edit-rename",
        }
    }
    fn resolve_label(self, dl: &DesktopLocale) -> &str {
        match self {
            Self::Cut => &dl.context_menu.cut, Self::Copy => &dl.context_menu.copy, Self::Paste => &dl.context_menu.paste,
            Self::SelectAll => &dl.context_menu.select_all, Self::Delete => &dl.context_menu.delete, Self::Rename => &dl.context_menu.rename,
        }
    }
    fn default_shortcut(self, platform: KeyPlatform, dl: &DesktopLocale) -> String {
        match self {
            Self::Cut => Chord::new(ChordKey::Char('x')).with(ChordMod::Primary).label_on(platform),
            Self::Copy => Chord::new(ChordKey::Char('c')).with(ChordMod::Primary).label_on(platform),
            Self::Paste => Chord::new(ChordKey::Char('v')).with(ChordMod::Primary).label_on(platform),
            Self::SelectAll => Chord::new(ChordKey::Char('a')).with(ChordMod::Primary).label_on(platform),
            Self::Delete => dl.shortcuts.key_delete.clone(),
            Self::Rename => "F2".to_owned(),
        }
    }
    fn default_icon(self) -> Option<IconSource> {
        match self {
            Self::Cut => Some((&icons::SCISSOR).into()),
            Self::Copy => Some((&icons::COPY).into()),
            Self::Paste => Some((&icons::FILE_TEXT).into()),
            Self::SelectAll => None,
            Self::Delete => Some((&icons::DELETE).into()),
            Self::Rename => Some((&icons::EDIT).into()),
        }
    }
}

pub type ContextMenuOpenFn = Rc<dyn Fn(StateAccess<'_>, bool, &mut Tx)>;
pub type ContextMenuSelectFn = Rc<dyn Fn(StateAccess<'_>, &str, &mut Tx)>;
pub type ContextMenuActionFn = Rc<dyn Fn(StateAccess<'_>, &mut Tx)>;
pub type ContextMenuCheckFn = Rc<dyn Fn(StateAccess<'_>, bool, &mut Tx)>;

#[derive(Clone)]
enum ContextMenuItemKind {
    Action,
    Edit(StandardEditAction),
    Checkbox { checked: Option<bool>, default_checked: bool, on_change: Option<ContextMenuCheckFn> },
    Radio { group: String, checked: Option<bool>, default_checked: bool, on_change: Option<ContextMenuCheckFn> },
    Submenu { children: Vec<ContextMenuItem> },
    Divider,
    Group,
}

/// A single row, checkable/radio toggle, cascading submenu, section header, or divider.
#[derive(Clone)]
pub struct ContextMenuItem {
    id: String,
    kind: ContextMenuItemKind,
    label: Option<Slot>,
    icon: Option<IconSource>,
    shortcut: Option<String>,
    danger: bool,
    disabled: bool,
    close_on_select: bool,
    on_press: Option<ContextMenuActionFn>,
}

impl ContextMenuItem {
    fn base(id: impl Into<String>, kind: ContextMenuItemKind) -> Self {
        Self { id: id.into(), kind, label: None, icon: None, shortcut: None, danger: false, disabled: false, close_on_select: true, on_press: None }
    }

    pub fn new(id: impl Into<String>, label: impl Into<Slot>) -> Self { Self::base(id, ContextMenuItemKind::Action).label(label) }
    pub fn checkbox(id: impl Into<String>, label: impl Into<Slot>) -> Self {
        Self::base(id, ContextMenuItemKind::Checkbox { checked: None, default_checked: false, on_change: None }).label(label)
    }
    pub fn radio(id: impl Into<String>, group: impl Into<String>, label: impl Into<Slot>) -> Self {
        Self::base(id, ContextMenuItemKind::Radio { group: group.into(), checked: None, default_checked: false, on_change: None }).label(label)
    }
    pub fn submenu(id: impl Into<String>, label: impl Into<Slot>, children: impl IntoIterator<Item = ContextMenuItem>) -> Self {
        Self::base(id, ContextMenuItemKind::Submenu { children: children.into_iter().collect() }).label(label)
    }
    pub fn divider() -> Self { Self::base("", ContextMenuItemKind::Divider) }
    pub fn group(id: impl Into<String>, label: impl Into<Slot>) -> Self { Self::base(id, ContextMenuItemKind::Group).label(label).disabled(true) }
    /// Creates a localized standard desktop edit item resolving labels via [`DesktopLocale`].
    pub fn edit(action: StandardEditAction) -> Self {
        let mut item = Self::base(action.default_id(), ContextMenuItemKind::Edit(action));
        item.icon = action.default_icon();
        item.danger = action == StandardEditAction::Delete;
        item
    }
    pub fn cut() -> Self { Self::edit(StandardEditAction::Cut) }
    pub fn copy() -> Self { Self::edit(StandardEditAction::Copy) }
    pub fn paste() -> Self { Self::edit(StandardEditAction::Paste) }
    pub fn select_all() -> Self { Self::edit(StandardEditAction::SelectAll) }
    pub fn delete() -> Self { Self::edit(StandardEditAction::Delete) }
    pub fn rename() -> Self { Self::edit(StandardEditAction::Rename) }
    pub fn id(mut self, id: impl Into<String>) -> Self { self.id = id.into(); self }
    pub fn label(mut self, label: impl Into<Slot>) -> Self { self.label = Some(label.into()); self }
    pub fn icon(mut self, icon: impl Into<IconSource>) -> Self { self.icon = Some(icon.into()); self }
    pub fn shortcut(mut self, keys: impl Into<String>) -> Self { self.shortcut = Some(keys.into()); self }
    pub fn chord(mut self, chord: Chord) -> Self {
        let plat = if cfg!(target_os = "macos") { KeyPlatform::Mac } else { KeyPlatform::Windows };
        self.shortcut = Some(chord.label_on(plat));
        self
    }
    pub fn checked(mut self, checked: bool) -> Self {
        match &mut self.kind { ContextMenuItemKind::Checkbox { checked: c, .. } | ContextMenuItemKind::Radio { checked: c, .. } => *c = Some(checked), _ => {} }
        self
    }
    pub fn default_checked(mut self, checked: bool) -> Self {
        match &mut self.kind { ContextMenuItemKind::Checkbox { default_checked: d, .. } | ContextMenuItemKind::Radio { default_checked: d, .. } => *d = checked, _ => {} }
        self
    }
    pub fn danger(mut self, danger: bool) -> Self { self.danger = danger; self }
    pub fn disabled(mut self, disabled: bool) -> Self { self.disabled = disabled; self }
    pub fn close_on_select(mut self, close: bool) -> Self { self.close_on_select = close; self }
    pub fn on_press<S: 'static>(mut self, handler: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        let th = TxHandler::new(handler);
        self.on_press = Some(Rc::new(move |s, tx| th.call(s, tx)));
        self
    }
    pub fn on_press_any(mut self, handler: TxHandler) -> Self { self.on_press = Some(Rc::new(move |s, tx| handler.call(s, tx))); self }
    pub fn on_checked_change<S: 'static>(self, handler: impl Fn(&mut S, bool, &mut Tx) + 'static) -> Self {
        self.on_checked_change_any(BoolHandler::new(handler))
    }
    pub fn on_checked_change_any(mut self, handler: BoolHandler) -> Self {
        let cb: ContextMenuCheckFn = Rc::new(move |s, val, tx| handler.call(s, val, tx));
        match &mut self.kind { ContextMenuItemKind::Checkbox { on_change, .. } | ContextMenuItemKind::Radio { on_change, .. } => *on_change = Some(cb), _ => {} }
        self
    }

    fn is_interactive(&self) -> bool { !self.disabled && !matches!(self.kind, ContextMenuItemKind::Divider | ContextMenuItemKind::Group) }
    fn is_submenu(&self) -> bool { matches!(self.kind, ContextMenuItemKind::Submenu { .. }) }
    fn has_check_or_radio(&self) -> bool { matches!(self.kind, ContextMenuItemKind::Checkbox { .. } | ContextMenuItemKind::Radio { .. }) }
}

impl MenuNavItem for ContextMenuItem {
    fn nav_id(&self) -> &str { &self.id }
    fn nav_disabled(&self) -> bool { self.disabled }
    fn nav_kind(&self) -> MenuNavKind<'_, Self> {
        match &self.kind {
            ContextMenuItemKind::Divider | ContextMenuItemKind::Group => MenuNavKind::Static,
            ContextMenuItemKind::Submenu { children } => MenuNavKind::Submenu(children),
            ContextMenuItemKind::Action
            | ContextMenuItemKind::Edit(_)
            | ContextMenuItemKind::Checkbox { .. }
            | ContextMenuItemKind::Radio { .. } => MenuNavKind::Leaf,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
struct ContextMenuRtState {
    open: bool,
    anchor_xy: [f32; 2],
    focus: MenuFocusState,
    submenu_sides: Vec<(String, Side)>,
    root_rect: Option<[f32; 4]>,
    submenu_rects: Vec<(String, [f32; 4])>,
    opened_via_keyboard: bool,
    trigger_focus_key: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct ContextMenuSelectionRt {
    checks: BTreeMap<String, bool>,
    radios: BTreeMap<String, String>,
}

fn sel_store_key(menu_key: &str) -> String { format!("{menu_key}/sel") }

fn menu_row_key(menu_key: &str, depth: usize, prefix: &[String], id: &str) -> String {
    if prefix.is_empty() { format!("{menu_key}/d{depth}/{id}") } else { format!("{menu_key}/d{depth}/{}/{id}", prefix.join("/")) }
}

fn is_checked_effective(item: &ContextMenuItem, siblings: &[ContextMenuItem], sel: &ContextMenuSelectionRt) -> bool {
    match &item.kind {
        ContextMenuItemKind::Checkbox { checked, default_checked, .. } => {
            checked.unwrap_or_else(|| sel.checks.get(&item.id).copied().unwrap_or(*default_checked))
        }
        ContextMenuItemKind::Radio { group, checked, default_checked, .. } => {
            if let Some(c) = checked {
                *c
            } else if let Some(chosen) = sel.radios.get(group) {
                chosen == &item.id
            } else {
                siblings.iter().find(|it| matches!(&it.kind, ContextMenuItemKind::Radio { group: g, default_checked: true, .. } if g == group))
                    .map_or(*default_checked, |it| it.id == item.id)
            }
        }
        _ => false,
    }
}

// Private helper closing a context menu and restoring focus to the triggering element.
#[allow(clippy::too_many_arguments)]
fn finish_menu_close(
    store: &WidgetStore, scope: &str, menu_key: &str, controlled: Option<bool>,
    on_open: &Option<ContextMenuOpenFn>, mut s: StateAccess<'_>, tx: &mut Tx, restore_focus: bool,
) {
    let mut ret_key = None;
    store.update(scope, menu_key, ContextMenuRtState::default, |st| {
        if controlled.is_none() { st.open = false; }
        st.focus.reset();
        st.opened_via_keyboard = false;
        ret_key = st.trigger_focus_key.clone();
    });
    if let Some(cb) = on_open { cb(s.reborrow(), false, tx); }
    if restore_focus {
        if let Some(k) = ret_key { tx.return_focus(k, true); } else { tx.restore_menu_return_focus(); }
    } else {
        tx.blur();
    }
}

#[allow(clippy::too_many_arguments)]
fn activate_menu_item(
    item: &ContextMenuItem, siblings: &[ContextMenuItem], store: &WidgetStore, scope: &str,
    menu_key: &str, host: &Rc<dyn DesktopHost>, controlled: Option<bool>,
    on_open: &Option<ContextMenuOpenFn>, on_select: &Option<ContextMenuSelectFn>,
    mut s: StateAccess<'_>, tx: &mut Tx, restore_focus: bool,
) {
    if !item.is_interactive() { return; }
    let trigger_key = store.get::<ContextMenuRtState>(scope, menu_key).and_then(|st| st.trigger_focus_key);

    match &item.kind {
        ContextMenuItemKind::Checkbox { on_change, .. } => {
            let sel = store.get::<ContextMenuSelectionRt>(scope, &sel_store_key(menu_key)).unwrap_or_default();
            let next = !is_checked_effective(item, siblings, &sel);
            store.update(scope, sel_store_key(menu_key), ContextMenuSelectionRt::default, |sel| { sel.checks.insert(item.id.clone(), next); });
            if let Some(cb) = on_change { cb(s.reborrow(), next, tx); }
        }
        ContextMenuItemKind::Radio { group, on_change, .. } => {
            store.update(scope, sel_store_key(menu_key), ContextMenuSelectionRt::default, |sel| { sel.radios.insert(group.clone(), item.id.clone()); });
            if let Some(cb) = on_change { cb(s.reborrow(), true, tx); }
        }
        ContextMenuItemKind::Edit(action) => match action {
            StandardEditAction::Cut | StandardEditAction::Copy => {
                if let Some(txt) = tx.text_selection().map(|sel| sel.text()).filter(|t| !t.is_empty()) {
                    let _ = host.write_clipboard_text(txt);
                }
            }
            StandardEditAction::Paste => { let _ = host.read_clipboard_text(); }
            StandardEditAction::SelectAll => { if let Some(ref k) = trigger_key { tx.select_all_text(k.clone()); } }
            StandardEditAction::Delete | StandardEditAction::Rename => {}
        },
        _ => {}
    }

    if let Some(cb) = &item.on_press { cb(s.reborrow(), tx); }
    if let Some(cb) = on_select { cb(s.reborrow(), &item.id, tx); }
    if item.close_on_select {
        finish_menu_close(store, scope, menu_key, controlled, on_open, s, tx, restore_focus);
    }
}

/// Pointer-anchored desktop context menu overlay and interaction builder.
#[derive(Clone)]
pub struct ContextMenu {
    key: String,
    items: Vec<ContextMenuItem>,
    open: Option<bool>,
    on_open_change: Option<ContextMenuOpenFn>,
    on_select: Option<ContextMenuSelectFn>,
    min_width: Option<f32>,
    max_width: Option<f32>,
    max_height: Option<f32>,
    empty_text: Option<Slot>,
    trigger_focus_key: Option<String>,
    anchor_key: Option<String>,
    platform: KeyPlatform,
    parts: PartModifiers<ContextMenuPart>,
}

impl ContextMenu {
    /// Creates a new pointer-anchored context menu scoped by `key`.
    pub fn new(key: impl Into<String>) -> Self {
        let platform = if cfg!(target_os = "macos") { KeyPlatform::Mac } else { KeyPlatform::Windows };
        Self {
            key: key.into(), items: Vec::new(), open: None, on_open_change: None, on_select: None,
            min_width: None, max_width: None, max_height: None, empty_text: None,
            trigger_focus_key: None, anchor_key: None, platform, parts: PartModifiers::new(),
        }
    }

    pub fn item(mut self, item: ContextMenuItem) -> Self { self.items.push(item); self }
    pub fn items(mut self, items: impl IntoIterator<Item = ContextMenuItem>) -> Self { self.items.extend(items); self }
    /// Appends localized `Cut`, `Copy`, `Paste`, `Divider`, `Select All` edit items.
    pub fn standard_edit(self) -> Self {
        self.items([ContextMenuItem::cut(), ContextMenuItem::copy(), ContextMenuItem::paste(), ContextMenuItem::divider(), ContextMenuItem::select_all()])
    }
    pub fn open(mut self, open: bool) -> Self { self.open = Some(open); self }
    pub fn min_width(mut self, w: f32) -> Self { self.min_width = Some(w.max(80.0)); self }
    pub fn max_width(mut self, w: f32) -> Self { self.max_width = Some(w.max(120.0)); self }
    pub fn max_height(mut self, h: f32) -> Self { self.max_height = Some(h.max(80.0)); self }
    pub fn empty_text(mut self, text: impl Into<Slot>) -> Self { self.empty_text = Some(text.into()); self }
    pub fn trigger_focus_key(mut self, key: impl Into<String>) -> Self { self.trigger_focus_key = Some(key.into()); self }
    /// Anchors the menu to an existing keyed element instead of raw pointer coordinates.
    pub fn anchor_key(mut self, key: impl Into<String>) -> Self { self.anchor_key = Some(key.into()); self }
    pub fn platform(mut self, platform: KeyPlatform) -> Self { self.platform = platform; self }
    pub fn on_open_change<S: 'static>(mut self, f: impl Fn(&mut S, bool, &mut Tx) + 'static) -> Self {
        let bh = BoolHandler::new(f);
        self.on_open_change = Some(Rc::new(move |s, open, tx| bh.call(s, open, tx)));
        self
    }
    pub fn on_open_change_any(mut self, handler: ContextMenuOpenFn) -> Self { self.on_open_change = Some(handler); self }
    pub fn on_select<S: 'static>(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        self.on_select = Some(Rc::new(move |s, id, tx| f(s.downcast::<S>(), id, tx)));
        self
    }
    pub fn on_select_any(mut self, handler: ContextMenuSelectFn) -> Self { self.on_select = Some(handler); self }
    pub fn map_root(mut self, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self { self.parts.push_root(f); self }
    pub fn map_part(mut self, part: ContextMenuPart, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self { self.parts.push_part(part, f); self }
    pub fn parts(mut self, parts: PartModifiers<ContextMenuPart>) -> Self { self.parts.extend_from(parts); self }

    #[allow(clippy::too_many_arguments)]
    fn build_item_row(
        &self, cx: &UiCtx, item: &ContextMenuItem, depth: usize, prefix: &[String], siblings: &[ContextMenuItem],
        sel: &ContextMenuSelectionRt, rt: &ContextMenuRtState, show_check: bool, show_icon: bool,
    ) -> El {
        let (theme, dl) = (cx.theme(), cx.locale_ext::<DesktopLocale>());
        let rkey = menu_row_key(&self.key, depth, prefix, &item.id);
        if matches!(item.kind, ContextMenuItemKind::Divider) {
            return self.parts.apply_part(ContextMenuPart::Divider, menu_divider(format!("{}/div-{depth}", self.key), false, 2.0, theme), theme);
        }
        if matches!(item.kind, ContextMenuItemKind::Group) {
            let hdr_el = item.label.as_ref().map_or_else(|| text("").font(theme.font_sm()), |s| s.render_styled(cx, theme.font_sm(), theme.color_text_tertiary));
            return self.parts.apply_part(ContextMenuPart::GroupHeader, menu_group_header(rkey, hdr_el, theme.padding_xs, 2.0), theme);
        }

        let is_active = rt.focus.is_row_active(depth, &item.id);
        let suppress_hover = rt.focus.is_keyboard_mode();
        let is_checked = is_checked_effective(item, siblings, sel);
        let palette = MenuRowPalette::context_menu(theme, item.danger, item.disabled);
        let ink = palette.resolved_fg(is_active);
        let role = match &item.kind { ContextMenuItemKind::Checkbox { .. } => "menuitemcheckbox", ContextMenuItemKind::Radio { .. } => "menuitemradio", _ => "menuitem" };

        let mut row_builder = MenuRow::new(rkey.clone(), palette)
            .role(role)
            .min_height(theme.control_height_sm.max(24.0))
            .px(theme.padding_xs)
            .gap(theme.margin_xs)
            .radius(theme.border_radius_sm)
            .active(is_active)
            .suppress_hover(suppress_hover)
            .disabled(item.disabled)
            .aria_disabled(item.disabled)
            .focusable(false)
            .focus_ring_width(0.0);
        if matches!(item.kind, ContextMenuItemKind::Checkbox { .. } | ContextMenuItemKind::Radio { .. }) {
            row_builder = row_builder.checked(is_checked);
        }
        if item.is_submenu() {
            row_builder = row_builder
                .has_popup_menu(true)
                .expanded(rt.focus.active_path.get(depth).is_some_and(|id| id == &item.id));
        }

        if show_check {
            let mut ind = el().w(14.0).h(14.0).center().shrink_by(0.0);
            if is_checked {
                ind = match &item.kind {
                    ContextMenuItemKind::Checkbox { .. } => ind.child(AntIcon::new(&icons::CHECK).size(12.0).color(theme.primary.base).build(cx).key(format!("{rkey}/checked"))),
                    ContextMenuItemKind::Radio { .. } => ind.child(ConcentricRing::new(10.0, 2.5, theme.primary.base, theme.color_bg_elevated).key(format!("{rkey}/checked")).center_dot(4.0, theme.primary.base).build()),
                    _ => ind,
                };
            }
            row_builder = row_builder.child(self.parts.apply_part(ContextMenuPart::CheckIndicator, ind, theme));
        }
        if show_icon {
            let mut ib = el().w(14.0).h(14.0).center().shrink_by(0.0);
            if let Some(ref ic) = item.icon { ib = ib.child(AntIcon::new(ic.clone()).size(14.0).color(ink).build(cx)); }
            row_builder = row_builder.child(self.parts.apply_part(ContextMenuPart::Icon, ib, theme));
        }

        let lbl = match (&item.label, &item.kind) {
            (Some(slot), _) => slot.render_styled(cx, theme.font_base(), ink),
            (None, ContextMenuItemKind::Edit(act)) => text(act.resolve_label(&dl).to_owned()).font(theme.font_base()).color(ink),
            (None, _) => text(item.id.clone()).font(theme.font_base()).color(ink),
        };
        row_builder = row_builder.child(self.parts.apply_part(ContextMenuPart::Label, el().grow(1.0).min_w(0.0).child(lbl.truncate()), theme));

        let hint = item.shortcut.clone().or_else(|| match &item.kind { ContextMenuItemKind::Edit(act) => Some(act.default_shortcut(self.platform, &dl)), _ => None });
        if let Some(h) = hint {
            row_builder = row_builder.shortcut_hint(h.clone());
            let h_el = text(h).font(theme.font_tabular(theme.font_size_sm)).color(if item.disabled { theme.color_text_disabled } else { theme.color_text_tertiary }).ml(theme.margin_sm).shrink_by(0.0);
            row_builder = row_builder.child(self.parts.apply_part(ContextMenuPart::ShortcutHint, h_el, theme));
        }
        if item.is_submenu() {
            let arr = AntIcon::new(&icons::RIGHT).size(11.0).color(if item.disabled { theme.color_text_disabled } else { theme.color_text_tertiary }).build(cx);
            row_builder = row_builder.child(self.parts.apply_part(ContextMenuPart::SubmenuArrow, el().ml(theme.margin_xs).shrink_by(0.0).child(arr), theme));
        }

        let mut r = row_builder.build(theme);
        if !item.disabled {
            let (store, scope, mkey, iid, is_sub) = (cx.store().clone(), cx.scope().to_owned(), self.key.clone(), item.id.clone(), item.is_submenu());
            r = r.on_hover_change_handler(BoolHandler::from_erased(move |_, inside, tx| {
                if !inside {
                    store.update_in_place_silent(&scope, &mkey, ContextMenuRtState::default, |st| {
                        st.focus.on_row_hover_leave(&iid);
                    });
                    tx.live_only();
                    return;
                }
                let mut need_commit = false;
                let mut path_changed = false;
                store.update_in_place_silent(&scope, &mkey, ContextMenuRtState::default, |st| {
                    (need_commit, path_changed) = st.focus.on_row_hover_enter(depth, &iid, is_sub, true);
                });
                if !need_commit {
                    tx.live_only();
                } else {
                    store.update(&scope, &mkey, ContextMenuRtState::default, |_| {});
                    if !path_changed {
                        tx.instant();
                    }
                }
            }));
            if !is_sub {
                let (store, scope, mkey, host, ctrl, oc, os, it, sibs) = (
                    cx.store().clone(), cx.scope().to_owned(), self.key.clone(), Rc::clone(cx.host()),
                    self.open, self.on_open_change.clone(), self.on_select.clone(), item.clone(), siblings.to_vec(),
                );
                r = r.on_press(TxHandler::from_erased(move |s, tx| activate_menu_item(&it, &sibs, &store, &scope, &mkey, &host, ctrl, &oc, &os, s, tx, false)));
            }
        }
        self.parts.apply_part(ContextMenuPart::Item, r, theme)
    }

    #[allow(clippy::too_many_arguments)]
    fn build_menu_card(&self, cx: &UiCtx, card_key: String, items: &[ContextMenuItem], depth: usize, prefix: &[String], sel: &ContextMenuSelectionRt, rt: &ContextMenuRtState) -> El {
        let (theme, dl) = (cx.theme(), cx.locale_ext::<DesktopLocale>());
        let (show_check, show_icon) = (items.iter().any(|it| it.has_check_or_radio()), items.iter().any(|it| it.icon.is_some()));
        // The menu surface swallows presses that land on disabled items or padding so they never
        // fall through to the content underneath the open menu.
        let mut card = MenuSurfaceCard::new(card_key)
            .padding(4.0)
            .gap(2.0)
            .min_width(self.min_width.unwrap_or(180.0))
            .max_width(self.max_width.unwrap_or(320.0))
            .swallow_press(true);
        if let Some(mh) = self.max_height { card = card.max_height(mh); }

        if items.is_empty() {
            let empty_el = match &self.empty_text {
                Some(slot) => slot.render_styled(cx, theme.font_base(), theme.color_text_tertiary),
                None => text(dl.context_menu.empty_text.clone()).font(theme.font_base()).color(theme.color_text_tertiary),
            };
            card = card.child(self.parts.apply_part(ContextMenuPart::Empty, el().px(theme.padding_xs).py(theme.padding_xs).center().child(empty_el), theme));
        } else {
            for (idx, item) in items.iter().enumerate() {
                let mut row_el = self.build_item_row(cx, item, depth, prefix, items, sel, rt, show_check, show_icon);
                if matches!(item.kind, ContextMenuItemKind::Divider) { row_el = row_el.key(format!("{}/d{depth}/div-{idx}", self.key)); }
                card = card.child(row_el);
            }
        }
        let built = attach_menu_kb_pointer_exit(
            card.build(theme),
            rt.focus.is_keyboard_mode(),
            cx.store().clone(),
            cx.scope().to_owned(),
            self.key.clone(),
            ContextMenuRtState::default,
            |st| &mut st.focus,
        );
        self.parts.apply_part(if depth == 0 { ContextMenuPart::Menu } else { ContextMenuPart::Submenu }, built, theme)
    }

    fn key_layer_handler(&self, cx: &UiCtx) -> KeyHandler {
        let (store, scope, mkey, host) = (cx.store().clone(), cx.scope().to_owned(), self.key.clone(), Rc::clone(cx.host()));
        let (ctrl, oc, os, items) = (self.open, self.on_open_change.clone(), self.on_select.clone(), self.items.clone());

        KeyHandler::from_erased(move |s, ev: &KeyEvent, tx: &mut Tx| -> bool {
            let mut outcome = MenuKeyOutcome::Ignored;
            let mut path_unchanged = true;
            let mut depth_path = Vec::new();
            store.update_in_place_silent(&scope, &mkey, ContextMenuRtState::default, |st| {
                let before_path = st.focus.active_path.clone();
                outcome = handle_menu_key(ev, &items, &mut st.focus);
                path_unchanged = st.focus.active_path == before_path;
                depth_path = st.focus.active_path.clone();
            });
            match outcome {
                MenuKeyOutcome::Ignored => false,
                MenuKeyOutcome::Handled => {
                    store.update(&scope, &mkey, ContextMenuRtState::default, |_| {});
                    if path_unchanged { tx.instant(); }
                    true
                }
                MenuKeyOutcome::Close { restore_focus } => {
                    finish_menu_close(&store, &scope, &mkey, ctrl, &oc, s, tx, restore_focus);
                    true
                }
                MenuKeyOutcome::Activate(id) => {
                    if let Some(depth_items) = antd_primitives::primitives::items_at_path(&items, &depth_path)
                        && let Some(item) = find_interactive_item(depth_items, &id)
                    {
                        activate_menu_item(item, depth_items, &store, &scope, &mkey, &host, ctrl, &oc, &os, s, tx, true);
                    }
                    true
                }
            }
        })
    }

    fn close_tx_handler(&self, cx: &UiCtx, restore_focus: bool) -> TxHandler {
        let (store, scope, mkey, ctrl, oc) = (cx.store().clone(), cx.scope().to_owned(), self.key.clone(), self.open, self.on_open_change.clone());
        TxHandler::from_erased(move |s, tx| finish_menu_close(&store, &scope, &mkey, ctrl, &oc, s, tx, restore_focus))
    }

    fn emit_open_overlays(&self, cx: &UiCtx, rt: &ContextMenuRtState, trigger_key: &str) {
        let (theme, dl) = (cx.theme(), cx.locale_ext::<DesktopLocale>());
        let sel = cx.store().get::<ContextMenuSelectionRt>(cx.scope(), &sel_store_key(&self.key)).unwrap_or_default();
        let probe_key = format!("{}/anchor-probe", self.key);
        let target_key = if let Some(ref ak) = self.anchor_key {
            ak.clone()
        } else {
            cx.push_popup(el().key(probe_key.clone()).role("none").a11y_hidden().absolute(rt.anchor_xy[0], rt.anchor_xy[1]).w(1.0).h(1.0));
            probe_key.clone()
        };
        let sub_keys = (0..rt.focus.active_path.len())
            .map(|i| format!("{}/sub/{}", self.key, rt.focus.active_path[..=i].join("/")));
        PopupDismiss::new(format!("{}/scrim", self.key), self.close_tx_handler(cx, false))
            .protect_popup(format!("{}/menu", self.key))
            .protect_popups(sub_keys)
            .protect_trigger_opt(self.anchor_key.clone())
            .push_mapped(cx, |e| self.parts.apply_part(ContextMenuPart::Scrim, e, theme));

        let (store, scope, mkey) = (cx.store().clone(), cx.scope().to_owned(), self.key.clone());
        let root_card = FloatingPlacement::new(HeadlessPlacement::BottomStart).gap(0.0).margin(8.0)
            .apply(self.build_menu_card(cx, format!("{}/menu", self.key), &self.items, 0, &[], &sel, rt), &target_key);
        let root_card = MotionPrimitives::popup_transition(root_card, AntPlacement::BottomLeft, theme)
            .focus_return(trigger_key.to_owned())
            .on_escape_handler(self.close_tx_handler(cx, true))
            .key_layer_handler(self.key_layer_handler(cx))
            .on_layout_any(move |rect, tx| {
                store.update_in_place_silent(&scope, &mkey, ContextMenuRtState::default, |st| st.root_rect = Some(rect));
                tx.live_only();
            });
        cx.push_popup(root_card);

        let mut parent_items: &[ContextMenuItem] = &self.items;
        let mut prefix: Vec<String> = Vec::new();
        for (depth_idx, sub_id) in rt.focus.active_path.iter().enumerate() {
            let Some(ContextMenuItem { kind: ContextMenuItemKind::Submenu { children }, .. }) = parent_items.iter().find(|it| it.id == *sub_id && !it.disabled) else { break; };
            let parent_row_key = menu_row_key(&self.key, depth_idx, &prefix, sub_id);
            prefix.push(sub_id.clone());
            let sub_key = format!("{}/sub/{}", self.key, prefix.join("/"));
            let est_side = rt.submenu_sides.iter().find(|(k, _)| k == &sub_key).map(|(_, s)| *s).unwrap_or_else(|| {
                let near_r = rt.root_rect.map_or(rt.anchor_xy[0] + 360.0 > theme.viewport_width, |rr| rr[0] + rr[2] + 190.0 > theme.viewport_width - 8.0);
                if near_r { Side::Left } else { Side::Right }
            });
            let facing_side = if est_side == Side::Left { Side::Right } else { Side::Left };
            let (st, sc, mk, sk) = (cx.store().clone(), cx.scope().to_owned(), self.key.clone(), sub_key.clone());
            let p_key = (depth_idx > 0).then(|| format!("{}/sub/{}", self.key, prefix[..depth_idx].join("/")));
            // A narrow window may have room for the submenu on neither side of its parent. Then it
            // opens below the parent row (flipping above when needed) over the parent menu, where
            // the placement, layout and hit-testing all stay real instead of running off-screen.
            let parent_rect = p_key.as_deref()
                .and_then(|pk| rt.submenu_rects.iter().find(|(k, _)| k == pk))
                .map(|(_, r)| *r)
                .or(rt.root_rect);
            let sub_w = rt.submenu_rects.iter().find(|(k, _)| k == &sub_key)
                .map_or(self.min_width.unwrap_or(180.0), |(_, r)| r[2]);
            let cramped = parent_rect.is_some_and(|pr| {
                pr[0] + pr[2] + 8.0 + sub_w + 8.0 > theme.viewport_width && pr[0] - 8.0 - sub_w < 8.0
            });
            let sub_card = self.build_menu_card(cx, sub_key.clone(), children, depth_idx + 1, &prefix, &sel, rt)
                .label(dl.context_menu.submenu_aria.clone())
                .on_layout_any(move |sub_rect, tx| {
                    let mut flipped = false;
                    st.update(&sc, &mk, ContextMenuRtState::default, |s| {
                        let parent_rect = p_key.as_deref().map_or(s.root_rect, |pk| s.submenu_rects.iter().find(|(k, _)| k == pk).map(|(_, r)| *r));
                        let side = resolve_submenu_side(parent_rect, s.anchor_xy, sub_rect);
                        if let Some(pos) = s.submenu_rects.iter_mut().find(|(k, _)| k == &sk) { pos.1 = sub_rect; } else { s.submenu_rects.push((sk.clone(), sub_rect)); }
                        if let Some(pos) = s.submenu_sides.iter_mut().find(|(k, _)| k == &sk) {
                            if pos.1 != side { pos.1 = side; flipped = true; }
                        } else { s.submenu_sides.push((sk.clone(), side)); flipped = true; }
                    });
                    if !flipped { tx.live_only(); }
                });
            let shell = if cramped {
                FloatingPlacement::new(HeadlessPlacement::BottomStart).gap(0.0).margin(8.0)
                    .apply(sub_card, &parent_row_key)
            } else {
                FloatingPlacement::new(HeadlessPlacement::RightStart).gap(0.0).margin(8.0)
                    .apply(PopupFrame::hover_bridge_shell(format!("{sub_key}/bridge"), facing_side, 2.0, sub_card), &parent_row_key)
            };
            let transition = if cramped { AntPlacement::BottomLeft } else { AntPlacement::RightTop };
            cx.push_popup(MotionPrimitives::popup_transition(shell, transition, theme));
            parent_items = children;
        }
    }

    /// Returns whether this menu's persisted runtime state is currently open.
    pub fn is_open(&self, cx: &UiCtx) -> bool {
        cx.store()
            .get::<ContextMenuRtState>(cx.scope(), &self.key)
            .is_some_and(|rt| rt.open)
    }

    /// Emits the open menu overlays, preserving active submenu/highlight state across view
    /// rebuilds so callers can re-emit the popup each frame while `GridStoreState` stays open.
    pub fn push_open(&self, cx: &UiCtx, anchor_key: Option<&str>, anchor_xy: [f32; 2], trigger_key: &str) {
        let menu = if let Some(ak) = anchor_key {
            self.clone().anchor_key(ak).trigger_focus_key(trigger_key)
        } else {
            self.clone().trigger_focus_key(trigger_key)
        };
        let mut rt = cx
            .store()
            .get::<ContextMenuRtState>(cx.scope(), &menu.key)
            .unwrap_or_default();
        let was_open = rt.open;
        rt.open = true;
        if !was_open {
            rt.anchor_xy = anchor_xy;
            rt.focus.reset();
            rt.submenu_sides.clear();
            rt.submenu_rects.clear();
            rt.root_rect = None;
        }
        rt.trigger_focus_key = Some(trigger_key.to_owned());
        let rt_snap = rt.clone();
        cx.store().update(cx.scope(), &menu.key, ContextMenuRtState::default, |st| {
            *st = rt;
        });
        let _ = &rt_snap;
        menu.emit_open_overlays(cx, &rt_snap, trigger_key);
    }

    /// Attaches secondary-press handling without emitting overlays from stored open state.
    pub fn attach_silent(self, cx: &UiCtx, mut target: El) -> El {
        let trigger_key = self.trigger_focus_key.clone().or_else(|| target.key_ref().map(str::to_owned)).unwrap_or_else(|| format!("{}-trigger", self.key));
        if target.key_ref().is_none() { target = target.key(trigger_key.clone()); }
        let (st_c, sc_c, mkey, ctrl, oc, items_snap, trig) = (
            cx.store().clone(), cx.scope().to_owned(), self.key.clone(), self.open, self.on_open_change.clone(), self.items.clone(), trigger_key.clone(),
        );
        target = target.chain_on_secondary_press_local_handler(PointerHandler::from_erased(move |mut s, ev: PointerEvent, tx: &mut Tx| {
            tx.save_menu_return_focus();
            let (win, by_keys) = (ev.window(), tx.by_keys());
            st_c.update(&sc_c, &mkey, ContextMenuRtState::default, |rt| {
                rt.anchor_xy = [win.x, win.y]; rt.submenu_sides.clear(); rt.submenu_rects.clear();
                rt.root_rect = None; rt.opened_via_keyboard = by_keys;
                if by_keys { rt.focus.open_keyboard(&items_snap); } else { rt.focus.reset(); }
                rt.trigger_focus_key = Some(trig.clone());
                if ctrl.is_none() { rt.open = true; }
            });
            if let Some(cb) = &oc { cb(s.reborrow(), true, tx); }
        }));
        self.parts.apply_root(target, cx.theme())
    }

    /// Attaches secondary-press (right-click / `Shift+F10` / `Menu`) context menu behavior onto
    /// `target` and emits any open overlay popups into `cx.push_popup(...)`.
    pub fn attach(self, cx: &UiCtx, target: El) -> El {
        let trigger_key = self.trigger_focus_key.clone().or_else(|| target.key_ref().map(str::to_owned)).unwrap_or_else(|| format!("{}-trigger", self.key));
        let target = self.clone().attach_silent(cx, target);
        let controlled_rt = self.open.map(|open| ContextMenuRtState { open, ..Default::default() });
        let rt_state = cx.store().resolve_state(cx.scope(), &self.key, controlled_rt.as_ref(), ContextMenuRtState::default);
        if self.open.unwrap_or(rt_state.open) { self.emit_open_overlays(cx, &rt_state, &trigger_key); }
        target
    }
}

/// Convenience wrapper area component binding a [`ContextMenu`] around a child subtree.
pub struct ContextMenuArea { key: String, content: El, menu: ContextMenu, focusable: bool }

impl ContextMenuArea {
    pub fn new(key: impl Into<String>, content: El) -> Self {
        let k: String = key.into();
        Self { menu: ContextMenu::new(format!("{k}/menu")), key: k, content, focusable: true }
    }
    pub fn menu(mut self, menu: ContextMenu) -> Self { self.menu = menu; self }
    pub fn items(mut self, items: impl IntoIterator<Item = ContextMenuItem>) -> Self { self.menu = self.menu.items(items); self }
    pub fn standard_edit(mut self) -> Self { self.menu = self.menu.standard_edit(); self }
    pub fn focusable(mut self, focusable: bool) -> Self { self.focusable = focusable; self }
    pub fn build(self, cx: &UiCtx) -> El {
        let trigger_key = format!("{}-trigger", self.key);
        let mut area = el().key(trigger_key.clone()).role("region").child(self.content);
        if self.focusable { area = area.focusable(true).keyboard_focus_only(); }
        self.menu.trigger_focus_key(trigger_key).attach(cx, area)
    }
}

/// Extension trait adding `.with_context_menu(&cx, menu)` directly onto any [`El`].
pub trait ContextMenuExt { fn with_context_menu(self, cx: &UiCtx, menu: ContextMenu) -> El; }
impl ContextMenuExt for El { fn with_context_menu(self, cx: &UiCtx, menu: ContextMenu) -> El { menu.attach(cx, self) } }

#[cfg(test)]
mod tests {
        use std::cell::{Cell, RefCell};
        use std::rc::Rc;
        use rune::{Key, col, el, row, text};
        use super::*;
        use antd_primitives::testing::RuneTestHarness;
        use antd_primitives::testing::assertions::{assert_focus_returned, assert_no_sticky_mouse_focus};
        use antd_tokens::locale::AntLocale;

        #[test]
        fn programmatic_push_open_click_activates_item() {
            struct St { clicked: bool }
            let mut h = RuneTestHarness::new(St { clicked: false }, |s, cx| {
                let menu = ContextMenu::new("pm").item(ContextMenuItem::new("a", "A").on_press(|st: &mut St, _| st.clicked = true));
                if !s.clicked {
                    menu.push_open(cx, None, [20.0, 20.0], "pm-trigger");
                }
                el().key("pm-trigger").size(200.0, 100.0).focusable(true)
            }, (420.0, 320.0));
            h.pump_frames(20, 1.0 / 60.0);
            h.click_key("pm/d0/a");
            h.pump_frames(2, 1.0 / 60.0);
            assert!(h.state().clicked, "push_open menu item click should fire handler");
        }

        #[test]
        fn programmatic_push_open_over_grid_like_body() {
            use std::cell::Cell;
            let clicked_menu = Rc::new(Cell::new(false));
            let clicked_cell = Rc::new(Cell::new(false));
            let cm = Rc::clone(&clicked_menu);
            let cc = Rc::clone(&clicked_cell);
            let mut h = RuneTestHarness::new((), move |_, cx| {
                let cm = Rc::clone(&cm);
                let cc = Rc::clone(&cc);
                let menu = ContextMenu::new("pm2")
                    .item(ContextMenuItem::new("a", "A").on_press(move |_: &mut (), _| cm.set(true)));
                menu.push_open(cx, None, [160.0, 58.0], "pm2-trigger");
                col().key("pm2-trigger").w(520.0).h(260.0)
                    .child(
                        col().key("pm2-frame").w_full().h_full().clip_rounded(8.0).role("grid")
                            .child(
                                row().key("pm2-cell").size(520.0, 260.0).on_press(move |_: &mut (), _: &mut Tx| {
                                    cc.set(true);
                                })
                            )
                    )
            }, (620.0, 560.0));
            h.pump_frames(20, 1.0 / 60.0);
            h.click_key("pm2/d0/a");
            h.pump_frames(2, 1.0 / 60.0);
            assert!(clicked_menu.get() && !clicked_cell.get(), "menu={} cell={}", clicked_menu.get(), clicked_cell.get());
        }

        #[test]
        fn right_click_near_bottom_right_clamps_and_flips_inside_viewport() {
            let mut h = RuneTestHarness::new((), |_, ui| {
                let menu = ContextMenu::new("edge-ctx").items([
                    ContextMenuItem::copy(), ContextMenuItem::paste(),
                    ContextMenuItem::submenu("more", "More", [ContextMenuItem::new("sub-a", "Action A")]),
                ]);
                el().key("edge-area").w_full().h_full().with_context_menu(ui, menu)
            }, (400.0, 300.0));

            h.right_click_at((380.0, 285.0));
            let els = h.elements();
            let menu_el = els.iter().find(|e| !e.exiting && e.key.as_deref() == Some("edge-ctx/menu")).expect("menu open");
            assert!(menu_el.rect[0] >= 8.0 && menu_el.rect[0] + menu_el.rect[2] <= 392.0, "x clamped: {:?}", menu_el.rect);
            assert!(menu_el.rect[1] >= 8.0 && menu_el.rect[1] + menu_el.rect[3] <= 292.0, "y flipped: {:?}", menu_el.rect);

            h.press_key(Key::Down); h.press_key(Key::Down); h.press_key(Key::Down); h.press_key(Key::Right);
            let els2 = h.elements();
            let parent_r = els2.iter().find(|e| !e.exiting && e.key.as_deref() == Some("edge-ctx/menu")).unwrap().rect;
            let sub_r = els2.iter().find(|e| !e.exiting && e.key.as_deref() == Some("edge-ctx/sub/more")).unwrap().rect;
            assert!(sub_r[0] < parent_r[0], "submenu flipped left: sub={sub_r:?} parent={parent_r:?}");

            h.click_at(20.0, 20.0);
            assert_no_sticky_mouse_focus(h.runtime());
            assert!(h.elements().into_iter().all(|e| e.exiting || e.key.as_deref() != Some("edge-ctx/menu")));
            assert!(h.next_wake().is_none(), "ContextMenu must idle at 0 FPS once dismissed");
        }

        #[test]
        fn cascading_submenu_keyboard_traversal_and_escape_focus_return() {
            let picked: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
            let picked_ref = Rc::clone(&picked);
            let mut h = RuneTestHarness::new((), move |_, ui| {
                let p = Rc::clone(&picked_ref);
                let menu = ContextMenu::new("nav-ctx")
                    .item(ContextMenuItem::new("open", "Open"))
                    .item(ContextMenuItem::submenu("share", "Share", [ContextMenuItem::new("email", "Email"), ContextMenuItem::new("link", "Copy Link")]))
                    .on_select(move |_: &mut (), id, _| p.borrow_mut().push(id.to_owned()));
                ContextMenuArea::new("nav-area", text("Doc").key("doc-label")).menu(menu).build(ui)
            }, (480.0, 320.0));

            h.right_click_key("nav-area-trigger");
            h.press_key(Key::Down); h.press_key(Key::Down); h.press_key(Key::Right);
            assert!(h.elements().iter().any(|e| !e.exiting && e.key.as_deref() == Some("nav-ctx/sub/share")));
            h.press_key(Key::Left);
            assert!(h.elements().iter().all(|e| e.exiting || e.key.as_deref() != Some("nav-ctx/sub/share")));
            h.press_key(Key::Right); h.press_key(Key::Down); h.press_key(Key::Enter);
            assert_eq!(*picked.borrow(), vec!["link".to_string()]);
            assert_focus_returned(h.runtime(), "nav-area-trigger");

            h.right_click_key("nav-area-trigger");
            assert!(h.elements().iter().any(|e| !e.exiting && e.key.as_deref() == Some("nav-ctx/menu")));
            h.press_key(Key::Escape);
            assert!(h.elements().iter().all(|e| e.exiting || e.key.as_deref() != Some("nav-ctx/menu")));
            assert_focus_returned(h.runtime(), "nav-area-trigger");
        }

        #[test]
        fn checkable_radio_and_localized_standard_edit_actions() {
            let (paste_reads, wrap_val) = (Rc::new(Cell::new(0usize)), Rc::new(Cell::new(false)));
            let (pr_ref, wv_ref) = (Rc::clone(&paste_reads), Rc::clone(&wrap_val));
            let mut h = RuneTestHarness::new((), move |_, ui| {
                let (pr, wv, host) = (Rc::clone(&pr_ref), Rc::clone(&wv_ref), Rc::clone(ui.host()));
                let menu = ContextMenu::new("edit-ctx").items([
                    ContextMenuItem::cut(), ContextMenuItem::copy(), ContextMenuItem::select_all(), ContextMenuItem::divider(),
                    ContextMenuItem::checkbox("wrap", "Word Wrap").on_checked_change(move |_: &mut (), v, _| wv.set(v)),
                    ContextMenuItem::radio("lf", "eol", "LF").default_checked(true),
                    ContextMenuItem::radio("crlf", "eol", "CRLF"),
                    ContextMenuItem::paste().on_press(move |_: &mut (), _| {
                        if host.read_clipboard_text().as_deref() == Some("hello-clip") { pr.set(pr.get() + 1); }
                    }),
                ]);
                ContextMenuArea::new("edit-area", text("Editor")).menu(menu).build(ui)
            }, (520.0, 420.0));
            h.host().set_clipboard_text("hello-clip");

            h.right_click_key("edit-area-trigger");
            let texts_en: Vec<String> = h.elements().into_iter().filter(|e| !e.exiting).filter_map(|e| e.text).collect();
            for expected in ["Cut", "Copy", "Paste", "Select All"] { assert!(texts_en.iter().any(|t| t == expected), "missing {expected}"); }
            h.click_key("edit-ctx/d0/wrap");
            assert!(wrap_val.get());

            h.set_locale(AntLocale::zh_cn());
            h.right_click_key("edit-area-trigger");
            let els_zh = h.elements();
            assert!(els_zh.iter().any(|e| !e.exiting && e.key.as_deref() == Some("edit-ctx/d0/wrap/checked")));
            let texts_zh: Vec<String> = els_zh.iter().filter(|e| !e.exiting).filter_map(|e| e.text.clone()).collect();
            for expected in ["剪切", "复制", "粘贴", "全选"] { assert!(texts_zh.iter().any(|t| t == expected), "missing zh-CN {expected}"); }

            h.click_key("edit-ctx/d0/crlf");
            h.right_click_key("edit-area-trigger");
            assert!(h.elements().iter().any(|e| !e.exiting && e.key.as_deref() == Some("edit-ctx/d0/crlf/checked")));
            h.press_key(Key::Up);
            h.press_key(Key::Enter);
            assert_eq!(paste_reads.get(), 1);
        }

        #[test]
        fn context_menu_fast_sweep_zero_ghosting_and_leave_clears_highlight() {
            let mut h = RuneTestHarness::new((), |_, ui| {
                let menu = ContextMenu::new("sweep-ctx").items([
                    ContextMenuItem::cut(),
                    ContextMenuItem::copy(),
                    ContextMenuItem::paste(),
                    ContextMenuItem::divider(),
                    ContextMenuItem::checkbox("ruler", "Show Ruler"),
                    ContextMenuItem::checkbox("wrap", "Word Wrap"),
                    ContextMenuItem::divider(),
                    ContextMenuItem::radio("std", "density", "Standard").default_checked(true),
                    ContextMenuItem::radio("dense", "density", "IdeDense"),
                    ContextMenuItem::divider(),
                    ContextMenuItem::delete(),
                ]);
                ContextMenuArea::new("sweep-area", el().w(320.0).h(120.0).child(text("Area")))
                    .menu(menu)
                    .build(ui)
            }, (600.0, 520.0));

            let lit_rows = |rt: &rune::Runtime<()>| -> Vec<String> {
                rt.elements()
                    .into_iter()
                    .filter(|e| {
                        !e.exiting
                            && matches!(e.role, "menuitem" | "menuitemcheckbox" | "menuitemradio")
                            && e.effective_fill.is_some_and(|c| c.a > 0.001)
                    })
                    .filter_map(|e| e.key)
                    .collect()
            };

            h.right_click_at((120.0, 80.0));
            h.pump_frames(20, 1.0 / 60.0);
            h.runtime_mut().check_live_only(false);
            let commits_open = h.runtime().stats.commits;

            let row_ids = [
                "edit-cut", "edit-copy", "edit-paste", "ruler", "wrap", "std", "dense", "edit-delete",
                "dense", "edit-copy", "edit-delete",
            ];
            for id in row_ids {
                let key = format!("sweep-ctx/d0/{id}");
                let before_c = h.runtime().stats.commits;
                let (x, y) = h.find(&key).unwrap_or_else(|| panic!("missing {key}"));
                h.runtime_mut().pointer_move(x, y);
                h.runtime_mut().frame(1.0 / 60.0);
                let lit = lit_rows(h.runtime());
                assert_eq!(lit, vec![key.clone()], "only {key} should be lit during fast sweep, got {lit:?}");
                assert_eq!(
                    h.runtime().stats.commits,
                    before_c,
                    "sweeping onto ContextMenu leaf {key} must stay 0-commit (open={commits_open}, before={before_c})"
                );
            }
            // Re-enable Rune's debug stale-view check and verify no warnings fire.
            h.runtime_mut().check_live_only(true);
            let (wx, wy) = h.find("sweep-ctx/d0/edit-copy").unwrap();
            h.runtime_mut().pointer_move(wx, wy);
            h.runtime_mut().frame(1.0 / 60.0);
            assert!(
                h.runtime().live_only_warnings().is_empty(),
                "live-only ContextMenu hover emitted stale-view warnings: {:?}",
                h.runtime().live_only_warnings()
            );
            let (dx, dy) = h.find("sweep-ctx/d0/edit-delete").unwrap();
            h.runtime_mut().pointer_move(dx, dy);
            h.runtime_mut().frame(1.0 / 60.0);

            // Leaving from the danger Delete item must clear highlight immediately (no stuck row).
            let del_fill_hovered = h.elements().into_iter()
                .find(|e| !e.exiting && e.key.as_deref() == Some("sweep-ctx/d0/edit-delete"))
                .and_then(|e| e.effective_fill)
                .expect("hovered delete fill");
            h.runtime_mut().pointer_move(540.0, 480.0);
            h.runtime_mut().frame(1.0 / 60.0);
            assert!(lit_rows(h.runtime()).is_empty(), "leaving menu must leave 0 lit rows");
            assert!(h.next_wake().is_none(), "settled ContextMenu must idle at 0 FPS");

            // Danger item uses identical error.bg_hover fill for both hover and keyboard highlight.
            h.press_key(Key::Up);
            h.runtime_mut().frame(1.0 / 60.0);
            let del_fill_kb = h.elements().into_iter()
                .find(|e| !e.exiting && e.key.as_deref() == Some("sweep-ctx/d0/edit-delete"))
                .and_then(|e| e.effective_fill)
                .expect("kb delete fill");
            assert_eq!(del_fill_kb, del_fill_hovered, "danger hover and keyboard fills must match");

            // Park pointer on Copy, press Up -> keyboard highlight stays exclusively on Cut.
            let (cx, cy) = h.find("sweep-ctx/d0/edit-copy").unwrap();
            h.runtime_mut().pointer_move(cx, cy);
            h.runtime_mut().frame(1.0 / 60.0);
            assert_eq!(lit_rows(h.runtime()), vec!["sweep-ctx/d0/edit-copy".to_owned()]);
            h.press_key(Key::Up);
            h.runtime_mut().frame(1.0 / 60.0);
            assert_eq!(lit_rows(h.runtime()), vec!["sweep-ctx/d0/edit-cut".to_owned()]);
            // Moving pointer over Copy again hands highlight cleanly back to mouse.
            h.runtime_mut().pointer_move(cx, cy);
            h.runtime_mut().frame(1.0 / 60.0);
            h.runtime_mut().pointer_move(cx + 6.0, cy);
            h.runtime_mut().frame(1.0 / 60.0);
            assert_eq!(lit_rows(h.runtime()), vec!["sweep-ctx/d0/edit-copy".to_owned()]);
        }
}
