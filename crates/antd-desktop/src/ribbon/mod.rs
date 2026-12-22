//! Multi-tab desktop Ribbon command bar (`Ribbon`, `RibbonTab`, `RibbonGroup`, `RibbonCommand`)
//! with Quick Access Toolbar (QAT), large/compact/split/custom-slot command layouts, zero-overshoot
//! active tab indicator, collapsible popup overlay mode, and keyboard KeyTip navigation.

mod commands;
mod render;

use std::rc::Rc;

use rune::{El, StateAccess, Tx};

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::{IconSource, PartModifiers, Slot};
use antd_tokens::theme::AntTheme;

/// Semantic sub-parts exposed by [`Ribbon`] for [`PartModifiers<RibbonPart>`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RibbonPart {
    Root,
    HeaderStrip,
    QuickAccess,
    TabStrip,
    Tab,
    TabIndicator,
    Body,
    Group,
    Command,
    KeyTip,
    CollapseButton,
}

/// Menu entry inside a [`RibbonCommandKind::Split`] dropdown menu.
#[derive(Clone)]
pub struct RibbonMenuItem {
    pub key: String,
    pub label: String,
    pub icon: Option<IconSource>,
    pub shortcut: Option<String>,
    pub disabled: bool,
}

impl RibbonMenuItem {
    /// Creates an enabled menu entry under a split Ribbon command.
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            icon: None,
            shortcut: None,
            disabled: false,
        }
    }

    pub fn icon(mut self, icon: impl Into<IconSource>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn shortcut(mut self, shortcut: impl Into<String>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// Visual presentation layout for a [`RibbonCommand`] inside a [`RibbonGroup`].
#[derive(Clone)]
pub enum RibbonCommandKind {
    Large,
    Compact,
    Split { items: Vec<RibbonMenuItem> },
    Slot(Slot),
}

/// Individual command or widget slot hosted inside a [`RibbonGroup`] or Quick Access Toolbar.
#[derive(Clone)]
pub struct RibbonCommand {
    pub key: String,
    pub label: String,
    pub icon: Option<IconSource>,
    pub kind: RibbonCommandKind,
    pub keytip: Option<String>,
    pub disabled: bool,
    pub selected: bool,
}

impl RibbonCommand {
    /// Large vertical icon-over-label Ribbon command button.
    pub fn large(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            icon: None,
            kind: RibbonCommandKind::Large,
            keytip: None,
            disabled: false,
            selected: false,
        }
    }

    /// Compact horizontal icon-plus-label command row (auto-packed up to 3 rows per column).
    pub fn compact(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            icon: None,
            kind: RibbonCommandKind::Compact,
            keytip: None,
            disabled: false,
            selected: false,
        }
    }

    /// Split button pairing a primary large action with a dropdown menu of sub-commands.
    pub fn split<I>(key: impl Into<String>, label: impl Into<String>, items: I) -> Self
    where
        I: IntoIterator<Item = RibbonMenuItem>,
    {
        Self {
            key: key.into(),
            label: label.into(),
            icon: None,
            kind: RibbonCommandKind::Split {
                items: items.into_iter().collect(),
            },
            keytip: None,
            disabled: false,
            selected: false,
        }
    }

    /// Custom widget slot embedded directly inside a [`RibbonGroup`].
    pub fn slot(key: impl Into<String>, slot: impl Into<Slot>) -> Self {
        let k = key.into();
        Self {
            key: k.clone(),
            label: String::new(),
            icon: None,
            kind: RibbonCommandKind::Slot(slot.into()),
            keytip: None,
            disabled: false,
            selected: false,
        }
    }

    pub fn icon(mut self, icon: impl Into<IconSource>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn keytip(mut self, keytip: impl Into<String>) -> Self {
        self.keytip = Some(keytip.into().to_uppercase());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }
}

/// Labeled command cluster separated vertically inside a [`RibbonTab`].
#[derive(Clone)]
pub struct RibbonGroup {
    pub key: String,
    pub label: String,
    pub commands: Vec<RibbonCommand>,
}

impl RibbonGroup {
    /// Creates a Ribbon command group with footer `label` and `commands`.
    pub fn new<I>(key: impl Into<String>, label: impl Into<String>, commands: I) -> Self
    where
        I: IntoIterator<Item = RibbonCommand>,
    {
        Self {
            key: key.into(),
            label: label.into(),
            commands: commands.into_iter().collect(),
        }
    }
}

/// Single Ribbon tab containing ordered [`RibbonGroup`] clusters.
#[derive(Clone)]
pub struct RibbonTab {
    pub key: String,
    pub label: String,
    pub keytip: Option<String>,
    pub groups: Vec<RibbonGroup>,
    pub disabled: bool,
}

impl RibbonTab {
    /// Creates a Ribbon tab with `key`, display `label`, and its command `groups`.
    pub fn new<I>(key: impl Into<String>, label: impl Into<String>, groups: I) -> Self
    where
        I: IntoIterator<Item = RibbonGroup>,
    {
        Self {
            key: key.into(),
            label: label.into(),
            keytip: None,
            groups: groups.into_iter().collect(),
            disabled: false,
        }
    }

    pub fn keytip(mut self, keytip: impl Into<String>) -> Self {
        self.keytip = Some(keytip.into().to_uppercase());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

pub type RibbonTabChangeFn = Rc<dyn Fn(StateAccess<'_>, String, &mut Tx)>;
pub type RibbonCollapseChangeFn = Rc<dyn Fn(StateAccess<'_>, bool, &mut Tx)>;
pub type RibbonCommandFn = Rc<dyn Fn(StateAccess<'_>, String, &mut Tx)>;

/// Desktop multi-tab command bar with QAT, collapsible popup mode, and keyboard KeyTips.
#[derive(Clone)]
pub struct Ribbon {
    pub(crate) key: String,
    pub(crate) tabs: Vec<RibbonTab>,
    pub(crate) quick_access: Vec<RibbonCommand>,
    pub(crate) active_tab: Option<String>,
    pub(crate) default_active_tab: Option<String>,
    pub(crate) collapsed: Option<bool>,
    pub(crate) default_collapsed: bool,
    pub(crate) leading_slot: Option<Slot>,
    pub(crate) trailing_slot: Option<Slot>,
    pub(crate) on_tab_change: Option<RibbonTabChangeFn>,
    pub(crate) on_collapse_change: Option<RibbonCollapseChangeFn>,
    pub(crate) on_command: Option<RibbonCommandFn>,
    pub(crate) parts: PartModifiers<RibbonPart>,
}

impl Ribbon {
    /// Creates a [`Ribbon`] command bar with the given `tabs`.
    pub fn new<I>(key: impl Into<String>, tabs: I) -> Self
    where
        I: IntoIterator<Item = RibbonTab>,
    {
        Self {
            key: key.into(),
            tabs: tabs.into_iter().collect(),
            quick_access: Vec::new(),
            active_tab: None,
            default_active_tab: None,
            collapsed: None,
            default_collapsed: false,
            leading_slot: None,
            trailing_slot: None,
            on_tab_change: None,
            on_collapse_change: None,
            on_command: None,
            parts: PartModifiers::default(),
        }
    }

    pub fn quick_access<I>(mut self, commands: I) -> Self
    where
        I: IntoIterator<Item = RibbonCommand>,
    {
        self.quick_access = commands.into_iter().collect();
        self
    }

    pub fn active_tab(mut self, key: impl Into<String>) -> Self {
        self.active_tab = Some(key.into());
        self
    }

    pub fn default_active_tab(mut self, key: impl Into<String>) -> Self {
        self.default_active_tab = Some(key.into());
        self
    }

    pub fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = Some(collapsed);
        self
    }

    pub fn default_collapsed(mut self, collapsed: bool) -> Self {
        self.default_collapsed = collapsed;
        self
    }

    pub fn leading_slot(mut self, slot: impl Into<Slot>) -> Self {
        self.leading_slot = Some(slot.into());
        self
    }

    pub fn trailing_slot(mut self, slot: impl Into<Slot>) -> Self {
        self.trailing_slot = Some(slot.into());
        self
    }

    pub fn on_tab_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, String, &mut Tx) + 'static,
    ) -> Self {
        let cb = Rc::new(f);
        self.on_tab_change = Some(Rc::new(move |sa, key, tx| {
            if let Some(s) = sa.cast::<S>() {
                cb(s, key, tx);
            }
        }));
        self
    }

    pub fn on_collapse_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, bool, &mut Tx) + 'static,
    ) -> Self {
        let cb = Rc::new(f);
        self.on_collapse_change = Some(Rc::new(move |sa, collapsed, tx| {
            if let Some(s) = sa.cast::<S>() {
                cb(s, collapsed, tx);
            }
        }));
        self
    }

    pub fn on_command<S: 'static>(
        mut self,
        f: impl Fn(&mut S, String, &mut Tx) + 'static,
    ) -> Self {
        let cb = Rc::new(f);
        self.on_command = Some(Rc::new(move |sa, cmd_key, tx| {
            if let Some(s) = sa.cast::<S>() {
                cb(s, cmd_key, tx);
            }
        }));
        self
    }

    pub fn map_root<F>(mut self, f: F) -> Self
    where
        F: Fn(El, &AntTheme) -> El + 'static,
    {
        self.parts.push_root(f);
        self
    }

    pub fn map_part<F>(mut self, part: RibbonPart, f: F) -> Self
    where
        F: Fn(El, &AntTheme) -> El + 'static,
    {
        self.parts.push_part(part, f);
        self
    }

    pub fn parts(mut self, parts: PartModifiers<RibbonPart>) -> Self {
        self.parts.extend_from(parts);
        self
    }

    /// Builds the [`Ribbon`] UI subtree under `&UiCtx`.
    pub fn build(self, cx: &UiCtx) -> El {
        render::build_ribbon(self, cx)
    }
}

#[cfg(test)]
mod tests;
