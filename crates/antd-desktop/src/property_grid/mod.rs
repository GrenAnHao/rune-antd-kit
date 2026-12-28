//! Two-column desktop property inspector (`PropertyGrid`) with collapsible categories, live
//! search filtering, zero-drift `DragSession` label-column resizing (`Escape` rollback), bottom
//! description pane, built-in typed editors, custom `Slot` overrides, and lazy [`DesktopLocale`].

mod editors;
mod render;
mod schema;

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use rune::{El, StateAccess, TextEdit, Tx};

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_primitives::store::WidgetStore;
use antd_tokens::theme::AntTheme;

pub use schema::{
    PropertyAlign, PropertyEnumOption, PropertyItem, PropertyKind, PropertyValue,
};
pub(crate) use schema::values_match;

/// Semantic sub-parts exposed by [`PropertyGrid`] for [`PartModifiers<PropertyGridPart>`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PropertyGridPart {
    Root,
    SearchBar,
    CategoryHeader,
    Row,
    LabelCell,
    Splitter,
    EditorCell,
    DescriptionPane,
    EmptyState,
}

pub type PropertyChangeFn = Rc<dyn Fn(StateAccess<'_>, &str, &PropertyValue, &mut Tx)>;
pub type ActivePropertyFn = Rc<dyn Fn(StateAccess<'_>, Option<&str>, &mut Tx)>;
pub type LabelWidthChangeFn = Rc<dyn Fn(StateAccess<'_>, f32, &mut Tx)>;

#[derive(Clone, Debug)]
pub(super) struct PropertyGridStoreState {
    pub search: TextEdit,
    pub collapsed_categories: HashSet<String>,
    pub active_key: Option<String>,
    pub label_width: f32,
    pub open_popup_key: Option<String>,
    pub overrides: HashMap<String, (PropertyValue, PropertyValue)>,
    pub draft_edits: HashMap<String, (String, TextEdit)>,
}

impl Default for PropertyGridStoreState {
    fn default() -> Self {
        Self {
            search: TextEdit::default(),
            collapsed_categories: HashSet::new(),
            active_key: None,
            label_width: 140.0,
            open_popup_key: None,
            overrides: HashMap::new(),
            draft_edits: HashMap::new(),
        }
    }
}

#[derive(Clone)]
pub(super) struct PropertyGridCallbacks {
    pub on_change: Option<PropertyChangeFn>,
    pub on_active_change: Option<ActivePropertyFn>,
    pub on_label_width_change: Option<LabelWidthChangeFn>,
}

/// High-density two-column desktop property inspector.
#[derive(Clone)]
pub struct PropertyGrid {
    pub(super) key: String,
    pub(super) items: Vec<PropertyItem>,
    pub(super) width: Option<f32>,
    pub(super) height: Option<f32>,
    pub(super) max_height: Option<f32>,
    pub(super) label_width: Option<f32>,
    pub(super) default_label_width: f32,
    pub(super) min_label_width: f32,
    pub(super) max_label_width: f32,
    pub(super) show_search: bool,
    pub(super) show_description: bool,
    pub(super) search_placeholder: Option<String>,
    pub(super) empty_text: Option<String>,
    pub(super) description_placeholder: Option<String>,
    pub(super) active_key: Option<String>,
    pub(super) default_active_key: Option<String>,
    pub(super) on_change: Option<PropertyChangeFn>,
    pub(super) on_active_change: Option<ActivePropertyFn>,
    pub(super) on_label_width_change: Option<LabelWidthChangeFn>,
    pub(super) parts: PartModifiers<PropertyGridPart>,
}

impl PropertyGrid {
    /// Creates a [`PropertyGrid`] scoped by `key` with initial `items`.
    pub fn new(key: impl Into<String>, items: Vec<PropertyItem>) -> Self {
        Self {
            key: key.into(),
            items,
            width: None,
            height: None,
            max_height: Some(460.0),
            label_width: None,
            default_label_width: 140.0,
            min_label_width: 80.0,
            max_label_width: 320.0,
            show_search: true,
            show_description: true,
            search_placeholder: None,
            empty_text: None,
            description_placeholder: None,
            active_key: None,
            default_active_key: None,
            on_change: None,
            on_active_change: None,
            on_label_width_change: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn width(mut self, w: f32) -> Self { self.width = Some(w.max(120.0)); self }
    pub fn height(mut self, h: f32) -> Self { self.height = Some(h.max(120.0)); self }
    pub fn max_height(mut self, h: Option<f32>) -> Self { self.max_height = h.map(|v| v.max(120.0)); self }
    pub fn label_width(mut self, w: f32) -> Self { self.label_width = Some(w); self }
    pub fn default_label_width(mut self, w: f32) -> Self { self.default_label_width = w; self }

    pub fn label_width_range(mut self, min: f32, max: f32) -> Self {
        let lo = min.max(48.0);
        let hi = max.max(lo + 16.0);
        self.min_label_width = lo;
        self.max_label_width = hi;
        self
    }

    pub fn show_search(mut self, show: bool) -> Self { self.show_search = show; self }
    pub fn show_description(mut self, show: bool) -> Self { self.show_description = show; self }
    pub fn search_placeholder(mut self, text: impl Into<String>) -> Self { self.search_placeholder = Some(text.into()); self }
    pub fn empty_text(mut self, text: impl Into<String>) -> Self { self.empty_text = Some(text.into()); self }
    pub fn description_placeholder(mut self, text: impl Into<String>) -> Self { self.description_placeholder = Some(text.into()); self }
    pub fn active_key(mut self, key: impl Into<String>) -> Self { self.active_key = Some(key.into()); self }
    pub fn default_active_key(mut self, key: impl Into<String>) -> Self { self.default_active_key = Some(key.into()); self }

    pub fn on_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, &str, &PropertyValue, &mut Tx) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(move |sa, key, val, tx| {
            if let Some(s) = sa.cast::<S>() { f(s, key, val, tx); }
        }));
        self
    }

    pub fn on_change_handler(
        mut self,
        f: impl Fn(StateAccess<'_>, &str, &PropertyValue, &mut Tx) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    pub fn on_active_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, Option<&str>, &mut Tx) + 'static,
    ) -> Self {
        self.on_active_change = Some(Rc::new(move |sa, key, tx| {
            if let Some(s) = sa.cast::<S>() { f(s, key, tx); }
        }));
        self
    }

    pub fn on_label_width_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, f32, &mut Tx) + 'static,
    ) -> Self {
        self.on_label_width_change = Some(Rc::new(move |sa, w, tx| {
            if let Some(s) = sa.cast::<S>() { f(s, w, tx); }
        }));
        self
    }

    pub fn map_root(mut self, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self { self.parts.push_root(f); self }

    pub fn map_part(
        mut self,
        part: PropertyGridPart,
        f: impl Fn(El, &AntTheme) -> El + 'static,
    ) -> Self {
        self.parts.push_part(part, f);
        self
    }

    pub fn parts(mut self, parts: PartModifiers<PropertyGridPart>) -> Self { self.parts.extend_from(parts); self }

    /// Reads the effective label-column width from [`WidgetStore`].
    pub fn effective_label_width(cx: &UiCtx, key: &str) -> Option<f32> {
        cx.store()
            .get::<PropertyGridStoreState>(cx.scope(), key)
            .map(|st| st.label_width)
    }

    /// Reads the currently active property key from [`WidgetStore`].
    pub fn active_item_key(cx: &UiCtx, key: &str) -> Option<String> {
        cx.store()
            .get::<PropertyGridStoreState>(cx.scope(), key)
            .and_then(|st| st.active_key)
    }

    /// Builds the [`PropertyGrid`] UI tree under `&UiCtx`.
    pub fn build(self, cx: &UiCtx) -> El {
        render::build_property_grid(self, cx)
    }
}

// Internal helper committing a property edit into store state and firing callbacks.
#[allow(clippy::too_many_arguments)]
pub(super) fn commit_property_value(
    store: &WidgetStore,
    scope: &str,
    grid_key: &str,
    item_key: &str,
    prop_snapshot: &PropertyValue,
    next_val: PropertyValue,
    callbacks: &PropertyGridCallbacks,
    mut sa: StateAccess<'_>,
    tx: &mut Tx,
) {
    let prev_active = store
        .get::<PropertyGridStoreState>(scope, grid_key)
        .and_then(|st| st.active_key);
    let active_changed = prev_active.as_deref() != Some(item_key);
    store.update(scope, grid_key, PropertyGridStoreState::default, |st| {
        st.active_key = Some(item_key.to_owned());
        st.overrides
            .insert(item_key.to_owned(), (prop_snapshot.clone(), next_val.clone()));
    });
    if active_changed && let Some(active_cb) = &callbacks.on_active_change {
        active_cb(sa.reborrow(), Some(item_key), tx);
    }
    if let Some(cb) = &callbacks.on_change {
        cb(sa, item_key, &next_val, tx);
    }
}

pub(super) fn select_active_property(
    store: &WidgetStore,
    scope: &str,
    grid_key: &str,
    item_key: &str,
    callbacks: &PropertyGridCallbacks,
    sa: StateAccess<'_>,
    tx: &mut Tx,
) {
    let prev = store
        .get::<PropertyGridStoreState>(scope, grid_key)
        .and_then(|st| st.active_key);
    let changed = prev.as_deref() != Some(item_key);
    store.update(scope, grid_key, PropertyGridStoreState::default, |st| {
        st.active_key = Some(item_key.to_owned());
    });
    if changed && let Some(cb) = &callbacks.on_active_change {
        cb(sa, Some(item_key), tx);
    }
}

#[cfg(test)]
mod tests;
