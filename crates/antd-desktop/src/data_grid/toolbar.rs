//! AG Grid Enterprise Quick Access Toolbar (`toolbar` grid option parity): configurable
//! action buttons, separators, built-in Columns/Filters panel toggles, inline Find input with
//! match count/navigation, and Quick Filter input.

use std::rc::Rc;

use rune::{El, StateAccess, TextEdit, Tx, TxHandler, el, row, text};

use antd_primitives::context::UiCtx;
use antd_primitives::icons::{CARET_DOWN, CARET_UP};
use antd_primitives::primitives::IconSource;
use antd_tokens::types::ComponentSize;

use crate::action_button::DesktopActionButton;
use crate::locale::DataGridLocale;

use super::find::{build_find_search_input, navigate_shared};
use super::{
    DataGridPart, GridPalette, GridPanelTab, GridShared, GridStoreState, };

/// Toolbar item alignment (AG Grid `Toolbar.alignment`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GridToolbarAlign {
    #[default]
    Left,
    Right,
}

/// Action button definition inside [`GridToolbarItem::Button`].
#[derive(Default)]
pub struct GridToolbarButton {
    pub key: Option<String>,
    pub label: Option<String>,
    pub tooltip: Option<String>,
    pub icon: Option<IconSource>,
    pub alignment: Option<GridToolbarAlign>,
    pub on_action: Option<Rc<dyn Fn(StateAccess<'_>, &mut Tx)>>,
}

impl GridToolbarButton {
    pub fn new() -> Self {
        Self::default()
    }

    into_option_setters!(key: String, label: String, tooltip: String, icon: IconSource);

    pub fn align(mut self, alignment: GridToolbarAlign) -> Self {
        self.alignment = Some(alignment);
        self
    }

    /// Registers the click action (receives the app-state access handle and frame transmitter).
    pub fn on_action(mut self, action: impl Fn(StateAccess<'_>, &mut Tx) + 'static) -> Self {
        self.on_action = Some(Rc::new(action));
        self
    }
}

/// Built-in toolbar controls provided by AG Grid Enterprise.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GridToolbarBuiltin {
    /// Opens/toggles the Columns side-panel tab.
    Columns,
    /// Opens/toggles the Filters side-panel tab.
    Filters,
    /// Inline Find input with match counter and previous/next navigation.
    Find,
    /// Inline Quick Filter input with clear button.
    QuickFilter,
    /// Undo cell edit button (disabled when undo stack is empty).
    Undo,
    /// Redo cell edit button (disabled when redo stack is empty).
    Redo,
    /// Opens an integrated range chart from the active selection or visible rows.
    Chart,
}

/// One item in the grid toolbar (`ToolbarItemDef` parity).
pub enum GridToolbarItem {
    Button(GridToolbarButton),
    Separator,
    Builtin(GridToolbarBuiltin),
}

impl GridToolbarItem {
    pub fn button() -> GridToolbarButton {
        GridToolbarButton::new()
    }

    pub fn separator() -> Self {
        Self::Separator
    }

    pub fn builtin(builtin: GridToolbarBuiltin) -> Self {
        Self::Builtin(builtin)
    }

    pub fn columns() -> Self {
        Self::Builtin(GridToolbarBuiltin::Columns)
    }

    pub fn filters() -> Self {
        Self::Builtin(GridToolbarBuiltin::Filters)
    }

    pub fn find() -> Self {
        Self::Builtin(GridToolbarBuiltin::Find)
    }

    pub fn quick_filter() -> Self {
        Self::Builtin(GridToolbarBuiltin::QuickFilter)
    }

    pub fn undo() -> Self {
        Self::Builtin(GridToolbarBuiltin::Undo)
    }

    pub fn redo() -> Self {
        Self::Builtin(GridToolbarBuiltin::Redo)
    }

    pub fn chart() -> Self {
        Self::Builtin(GridToolbarBuiltin::Chart)
    }
}

impl From<GridToolbarButton> for GridToolbarItem {
    fn from(button: GridToolbarButton) -> Self {
        Self::Button(button)
    }
}

struct ToolbarBuiltParts {
    left: Vec<El>,
    right: Vec<El>,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn build_toolbar<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    state: &GridStoreState,
    palette: &GridPalette,
    items: Vec<GridToolbarItem>,
    default_align: GridToolbarAlign,
    dl: &DataGridLocale,
) -> El {
    let theme = cx.theme();
    let mut parts = ToolbarBuiltParts { left: Vec::new(), right: Vec::new() };
    for (index, item) in items.into_iter().enumerate() {
        match item {
            GridToolbarItem::Separator => {
                let sep = el()
                    .key(format!("{}-toolbar-sep-{index}", shared.key))
                    .w(1.0)
                    .h(18.0)
                    .shrink_by(0.0)
                    .fill(palette.border_color);
                parts.left.push(sep);
            }
            GridToolbarItem::Button(button) => {
                let align = button.alignment.unwrap_or(default_align);
                let item_key = button
                    .key
                    .clone()
                    .unwrap_or_else(|| format!("item-{index}"));
                let built = build_toolbar_button(cx, button, &format!("{}-toolbar-{item_key}", shared.key));
                match align {
                    GridToolbarAlign::Left => parts.left.push(built),
                    GridToolbarAlign::Right => parts.right.push(built),
                }
            }
            GridToolbarItem::Builtin(builtin) => {
                let built = match builtin {
                    GridToolbarBuiltin::Columns => {
                        build_panel_button(cx, shared, dl.columns_panel_button.clone(), "columns", GridPanelTab::Columns)
                    }
                    GridToolbarBuiltin::Filters => {
                        build_panel_button(cx, shared, dl.panel_tab_filters.clone(), "filters", GridPanelTab::Filters)
                    }
                    GridToolbarBuiltin::Find => build_toolbar_find(cx, shared, state, dl),
                    GridToolbarBuiltin::QuickFilter => build_toolbar_quick_filter(cx, shared, state, dl),
                    GridToolbarBuiltin::Undo => {
                        let sh = Rc::clone(shared);
                        let empty = state.undo_stack.borrow().is_empty();
                        DesktopActionButton::new(dl.undo.clone())
                            .key(format!("{}-toolbar-undo", shared.key))
                            .size(ComponentSize::Small)
                            .icon(&antd_primitives::icons::UNDO)
                            .disabled(!shared.undo_redo_enabled || empty)
                            .on_press_handler(TxHandler::from_erased(move |sa, tx| {
                                let _ = super::undo_redo::apply_undo_shared(&sh, sa, tx);
                                tx.focus(super::grid_focus_key(&sh.key), false);
                            }))
                            .build(cx)
                    }
                    GridToolbarBuiltin::Redo => {
                        let sh = Rc::clone(shared);
                        let empty = state.redo_stack.borrow().is_empty();
                        DesktopActionButton::new(dl.redo.clone())
                            .key(format!("{}-toolbar-redo", shared.key))
                            .size(ComponentSize::Small)
                            .icon(&antd_primitives::icons::REDO)
                            .disabled(!shared.undo_redo_enabled || empty)
                            .on_press_handler(TxHandler::from_erased(move |sa, tx| {
                                let _ = super::undo_redo::apply_redo_shared(&sh, sa, tx);
                                tx.focus(super::grid_focus_key(&sh.key), false);
                            }))
                            .build(cx)
                    }
                    GridToolbarBuiltin::Chart => {
                        let sh = Rc::clone(shared);
                        DesktopActionButton::new(dl.chart_range.clone())
                            .key(format!("{}-toolbar-chart", shared.key))
                            .size(ComponentSize::Small)
                            .icon(&antd_primitives::icons::BAR_CHART)
                            .on_press_handler(TxHandler::from_erased(move |_, tx| {
                                sh.update(|st| {
                                    let range = st.normalized_cell_ranges().first().copied().or_else(|| {
                                        st.cell_range.map(|(a, b)| super::normalized_cell_range(a, b))
                                    });
                                    st.active_chart = Some(super::range_chart::GridActiveChart {
                                        kind: super::charts::GridChartKind::Bar,
                                        source_range: range,
                                        title: String::new(),
                                    });
                                });
                                tx.instant();
                            }))
                            .build(cx)
                    }
                };
                parts.left.push(built);
            }
        }
    }

    let bar_h = (theme.control_height_sm + 10.0).max(32.0);
    let mut bar = row()
        .key(format!("{}-toolbar", shared.key))
        .role("toolbar")
        .label(dl.columns_panel_button.clone())
        .w_full()
        .h(bar_h)
        .shrink_by(0.0)
        .px(8.0)
        .gap(6.0)
        .items_center()
        .clip_x()
        .fill(palette.header_bg)
        .border_sides([0.0, 0.0, 1.0, 0.0], palette.border_color);
    for left in parts.left {
        bar = bar.child(left);
    }
    bar = bar.child(el().grow(1.0).min_w(0.0).h(bar_h).shrink_by(0.0));
    for right in parts.right {
        bar = bar.child(right);
    }
    shared.parts.apply_part(DataGridPart::Toolbar, bar, theme)
}

fn build_toolbar_button(
    cx: &UiCtx,
    button: GridToolbarButton,
    key: &str,
) -> El {
    let label = button.label.clone().unwrap_or_default();
    let has_visual = button.label.is_some() || button.icon.is_some();
    let mut b = DesktopActionButton::new(label)
        .key(key.to_owned())
        .size(ComponentSize::Small);
    if let Some(icon) = button.icon {
        b = b.icon(icon);
    }
    if let Some(action) = button.on_action {
        b = b.on_press_handler(TxHandler::from_erased(move |sa, tx| action(sa, tx)));
    }
    let mut built = b.build(cx);
    if let Some(tooltip) = button.tooltip {
        built = built.help(tooltip);
    }
    if !has_visual {
        // Empty placeholder button remains focusable/visible rather than collapsing to zero width.
        built = built.min_w(28.0).child(text(" "));
    }
    built
}

fn build_panel_button<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    label: String,
    suffix: &str,
    tab: GridPanelTab,
) -> El {
    let sh = Rc::clone(shared);
    DesktopActionButton::new(label)
        .key(format!("{}-toolbar-{suffix}", shared.key))
        .size(ComponentSize::Small)
        .on_press_handler(TxHandler::from_erased(move |_, tx| {
            sh.update(|st| {
                if st.column_panel_open && st.panel_tab == tab {
                    st.column_panel_open = false;
                } else {
                    st.column_panel_open = true;
                    st.panel_tab = tab;
                }
            });
            tx.instant();
        }))
        .build(cx)
}

fn build_toolbar_find<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    state: &GridStoreState,
    dl: &DataGridLocale,
) -> El {
    let search_box = build_find_search_input(cx, shared, state, dl, "toolbar-find", false);

    let (active_num, total) = state.find_cache.borrow().match_counts();
    let count_text = if !state.find_search.trim().is_empty() {
        format!("{active_num}/{total}")
    } else {
        String::new()
    };
    let has_matches = total > 0;

    let sh_prev = Rc::clone(shared);
    let prev = DesktopActionButton::new("")
        .key(format!("{}-toolbar-find-prev", shared.key))
        .size(ComponentSize::Small)
        .icon(&CARET_UP)
        .disabled(!has_matches)
        .on_press_handler(TxHandler::from_erased(move |_, tx| {
            navigate_shared(&sh_prev, true, tx);
        }))
        .build(cx)
        .help(dl.find_previous.clone());
    let sh_next = Rc::clone(shared);
    let next = DesktopActionButton::new("")
        .key(format!("{}-toolbar-find-next", shared.key))
        .size(ComponentSize::Small)
        .icon(&CARET_DOWN)
        .disabled(!has_matches)
        .on_press_handler(TxHandler::from_erased(move |_, tx| {
            navigate_shared(&sh_next, false, tx);
        }))
        .build(cx)
        .help(dl.find_next.clone());

    let mut group = row()
        .key(format!("{}-toolbar-find", shared.key))
        .h(26.0)
        .shrink_by(0.0)
        .items_center()
        .gap(3.0)
        .child(
            row()
                .w(124.0)
                .h(24.0)
                .shrink_by(0.0)
                .child(search_box),
        );
    if !count_text.is_empty() {
        group = group.child(
            text(count_text)
                .key(format!("{}-toolbar-find-count", shared.key))
                .font(cx.theme().font_tabular(cx.theme().font_size_sm))
                .color(cx.theme().color_text_secondary),
        );
    }
    group.child(prev).child(next)
}

fn build_toolbar_quick_filter<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    state: &GridStoreState,
    dl: &DataGridLocale,
) -> El {
    let draft = TextEdit::new(&state.quick_filter);
    let input_key = format!("{}-toolbar-quick-input", shared.key);
    let search_box = super::floating_filter::build_state_text_input(
        cx,
        shared,
        &draft,
        format!("{}-toolbar-quick-chrome", shared.key),
        input_key,
        format!("{}-toolbar-quick-clear", shared.key),
        dl.toolbar_quick_filter_placeholder.clone(),
        dl.toolbar_quick_filter_clear.clone(),
        24.0,
        false,
        |st, ev| {
            let mut ed = TextEdit::new(&st.quick_filter);
            ed.set_return_inserts_newline(false);
            let _ = ed.key(ev, None);
            if ed.text != st.quick_filter {
                st.quick_filter = ed.text.clone();
                st.cached_projection = None;
                true
            } else {
                false
            }
        },
        |st| {
            st.quick_filter.clear();
            st.cached_projection = None;
        },
    );
    row()
        .key(format!("{}-toolbar-quick", shared.key))
        .h(26.0)
        .w(132.0)
        .shrink_by(0.0)
        .items_center()
        .child(search_box)
}
