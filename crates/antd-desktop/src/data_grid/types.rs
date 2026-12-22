//! Shared grid types: pin/sort/align enums, palette, callbacks, resolved columns, `GridShared`,
//! pinned summary rows, and key/range helpers.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

use rune::{Color, Cursor, El, Key, KeyEvent, OverlayTarget, StateAccess, Tx};

use antd_primitives::host::DesktopHost;
use antd_primitives::primitives::PartModifiers;
use antd_primitives::primitives::overlay_scrollbar::ScrollBarVisibility;
use antd_primitives::primitives::SelectionMode;
use antd_primitives::store::WidgetStore;
use antd_tokens::theme::AntTheme;
use antd_tokens::types::{alpha_over, rgba};

use super::batch::GridBatchEdit;
use super::column::{GridCellStyleFn, GridColumn, GridColumnGroup, GridRowStyleFn};
use super::column_dnd::GridColDnd;
use super::row_model::{
    DisplayRowRef, GridDetailRenderFn, GridGroupConfig, GridRows, GridTreeParentFn, ProjectedRows,
};
use super::state::{ActiveCellEdit, CellChangeTracker, CopyFlashTracker, RangeDragState};
use super::GridStoreState;
use std::collections::HashMap;

/// Semantic sub-parts exposed by [`VirtualDataGrid`](super::VirtualDataGrid) for
/// [`PartModifiers<DataGridPart>`](antd_primitives::primitives::PartModifiers).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DataGridPart {
    Root,
    Header,
    FloatingFilter,
    PinnedSummary,
    Row,
    Cell,
    Footer,
    Pagination,
    RowGroupPanel,
    ColumnPanel,
    FindBar,
    Toolbar,
    ChartPanel,
    SideBar,
}

/// Tabs exposed by the built-in right-hand side panel (AG Grid Enterprise Side Bar parity).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GridPanelTab {
    #[default]
    Columns,
    Filters,
}

/// Horizontal pinning mode for a [`GridColumn`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GridPin {
    #[default]
    None,
    Left,
    Right,
}

/// Sort direction for a [`GridColumn`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GridSortOrder {
    Ascend,
    Descend,
}

impl GridSortOrder {
    pub const fn flip(self) -> Self {
        match self {
            Self::Ascend => Self::Descend,
            Self::Descend => Self::Ascend,
        }
    }

    pub const fn cycle(current: Option<Self>) -> Option<Self> {
        match current {
            None => Some(Self::Ascend),
            Some(Self::Ascend) => Some(Self::Descend),
            Some(Self::Descend) => None,
        }
    }

    pub const fn is_ascending(self) -> bool {
        matches!(self, Self::Ascend)
    }

    pub const fn apply(self, ordering: std::cmp::Ordering) -> std::cmp::Ordering {
        match self {
            Self::Ascend => ordering,
            Self::Descend => ordering.reverse(),
        }
    }
}

/// Active sort column and direction for [`VirtualDataGrid`](super::VirtualDataGrid).
#[derive(Clone, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct GridSortState {
    pub column_id: String,
    pub order: GridSortOrder,
}

impl GridSortState {
    pub fn new(column_id: impl Into<String>, order: GridSortOrder) -> Self {
        Self { column_id: column_id.into(), order }
    }
}

/// Horizontal text alignment within a [`GridColumn`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GridAlign {
    #[default]
    Left,
    Center,
    Right,
}

/// State-erased sort change callback.
pub type GridSortChangeFn = Rc<dyn Fn(StateAccess<'_>, Option<&GridSortState>, &mut Tx)>;
/// State-erased column width change callback.
pub type GridColumnResizeFn = Rc<dyn Fn(StateAccess<'_>, &str, f32, &mut Tx)>;
/// State-erased row selection change callback (receives sorted displayed indices).
pub type GridSelectionChangeFn = Rc<dyn Fn(StateAccess<'_>, &[usize], &mut Tx)>;
/// State-erased column pin change callback.
pub type GridPinChangeFn = Rc<dyn Fn(StateAccess<'_>, &str, GridPin, &mut Tx)>;
/// State-erased filter change callback.
pub type GridFilterChangeFn = Rc<dyn Fn(StateAccess<'_>, &str, &[String], &mut Tx)>;
/// State-erased clipboard copy callback (receives generated TSV payload).
pub type GridCopyFn = Rc<dyn Fn(StateAccess<'_>, &str, &mut Tx)>;
/// State-erased cell edit callback `(orig_row_index, column_id, new_text)`.
pub type GridCellChangeFn = Rc<dyn Fn(StateAccess<'_>, usize, &str, &str, &mut Tx)>;
/// State-erased row reorder callback (new original row indices order).
pub type GridRowReorderFn = Rc<dyn Fn(StateAccess<'_>, &[usize], &mut Tx)>;
/// State-erased CSV export callback.
pub type GridExportCsvFn = Rc<dyn Fn(StateAccess<'_>, &str, &mut Tx)>;
/// State-erased Excel `.xlsx` export callback (receives workbook bytes).
pub type GridExportExcelFn = Rc<dyn Fn(StateAccess<'_>, &[u8], &mut Tx)>;
/// State-erased PDF export callback (receives PDF bytes).
pub type GridExportPdfFn = Rc<dyn Fn(StateAccess<'_>, &[u8], &mut Tx)>;

/// Pinned top or bottom summary row definition (e.g., Total / Average row).
#[derive(Clone, Debug, Default)]
pub struct GridPinnedRow {
    pub cells: HashMap<String, String>,
}

impl GridPinnedRow {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cell(mut self, col_id: impl Into<String>, text: impl Into<String>) -> Self {
        self.cells.insert(col_id.into(), text.into());
        self
    }

    pub fn cells(mut self, cells: impl IntoIterator<Item = (impl Into<String>, impl Into<String>)>) -> Self {
        for (k, v) in cells {
            self.cells.insert(k.into(), v.into());
        }
        self
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct GridPalette {
    pub surface_bg: Color,
    pub header_bg: Color,
    pub row_bg: Color,
    pub row_striped_bg: Color,
    pub row_hover_bg: Color,
    pub row_selected_bg: Color,
    pub row_selected_hover_bg: Color,
    pub row_disabled_bg: Color,
    pub cell_active_border: Color,
    pub border_color: Color,
    pub footer_bg: Color,
    pub pin_shadow_color: Color,
}

impl GridPalette {
    pub(crate) fn from_theme(theme: &AntTheme) -> Self {
        let base = theme.color_bg_container;
        Self {
            surface_bg: base,
            header_bg: alpha_over(theme.components.table_header_bg, base),
            row_bg: base,
            row_striped_bg: alpha_over(theme.color_fill_alter, base),
            row_hover_bg: alpha_over(theme.components.table_row_hover_bg, base),
            // AG Grid: selected rows take the accent colour mixed 12%, lighter than the 20%
            // range-selection tint so a cell range stays readable over selected rows.
            row_selected_bg: alpha_over(theme.primary.base.alpha(0.12), base),
            row_selected_hover_bg: alpha_over(theme.primary.base.alpha(0.18), base),
            row_disabled_bg: alpha_over(theme.color_bg_container_disabled, base),
            cell_active_border: theme.primary.base,
            border_color: theme.color_border_secondary,
            footer_bg: alpha_over(theme.color_fill_alter, base),
            pin_shadow_color: if theme.dark { rgba(0, 0, 0, 0.45) } else { rgba(0, 0, 0, 0.08) },
        }
    }
}

#[derive(Clone)]
pub(crate) struct GridCallbacks {
    pub on_selection_change: Option<GridSelectionChangeFn>,
    pub on_sort: Option<GridSortChangeFn>,
    pub on_column_resize: Option<GridColumnResizeFn>,
    pub on_pin_change: Option<GridPinChangeFn>,
    pub on_filter_change: Option<GridFilterChangeFn>,
    pub on_column_reorder: Option<super::column_dnd::GridColumnReorderFn>,
    pub on_copy: Option<GridCopyFn>,
    pub on_cell_change: Option<GridCellChangeFn>,
    pub on_export_csv: Option<GridExportCsvFn>,
    pub on_export_excel: Option<GridExportExcelFn>,
    pub on_export_pdf: Option<GridExportPdfFn>,
    pub on_note_change: Option<super::notes::GridNoteChangeFn>,
    pub on_pagination_change: Option<super::pagination::GridPaginationChangeFn>,
    pub on_row_group_change: Option<super::row_group_panel::GridRowGroupChangeFn>,
}

pub(crate) struct ResolvedColumn<T: 'static> {
    pub def: GridColumn<T>,
    pub width: f32,
    pub pin: GridPin,
    pub visual_col: usize,
}

/// Cached per-`scope_revision` snapshot of grid interaction state shared across all visible rows
/// so `build_data_row` skips repeated `store.read_with` calls and `Vec` allocations.
#[derive(Clone, Debug)]
pub(crate) struct RowRenderSnap {
    pub selection_empty: bool,
    pub active_cell: Option<(usize, usize)>,
    pub cell_ranges: Rc<[((usize, usize), (usize, usize))]>,
    pub editing: Option<(usize, Rc<str>)>,
    pub row_edit_row: Option<usize>,
    pub range_drag: Option<RangeDragState>,
    pub menu_open: bool,
}

pub(crate) struct GridShared<T: 'static> {
    pub key: String,
    pub scope: String,
    pub store: WidgetStore,
    pub host: Rc<dyn DesktopHost>,
    pub overlay_target: OverlayTarget,
    pub rows: GridRows<T>,
    pub display: ProjectedRows,
    pub projection_hash: u64,
    pub row_key: Rc<dyn Fn(&T) -> String>,
    pub is_row_disabled: Option<super::column::GridRowDisabledFn<T>>,
    pub columns: Vec<ResolvedColumn<T>>,
    pub all_columns: Vec<GridColumn<T>>,
    pub left_count: usize,
    pub center_count: usize,
    pub right_count: usize,
    pub left_pinned_width: f32,
    pub right_pinned_width: f32,
    pub resolved_total_width: f32,
    pub col_dnd: Option<GridColDnd>,
    pub selectable: bool,
    pub selection_mode: SelectionMode,
    pub cell_selection: bool,
    pub bordered: bool,
    pub cell_borders: bool,
    pub striped: bool,
    pub row_height: f32,
    pub header_height: f32,
    pub font_size: f32,
    pub font_size_sm: f32,
    pub cell_pad_x: f32,
    pub show_row_numbers: bool,
    pub show_checkbox_col: bool,
    pub draggable_rows: bool,
    pub floating_filters: bool,
    pub loading: bool,
    pub scroll_bar_visibility: ScrollBarVisibility,
    pub virtual_columns: bool,
    pub allow_h: bool,
    pub sys_w: f32,
    pub has_render_cols: bool,
    pub row_render_snap: RefCell<Option<(u64, Rc<RowRenderSnap>)>>,
    pub builtin_context_menu: bool,
    pub column_groups: Vec<GridColumnGroup>,
    pub center_lead_w: f32,
    pub center_trail_w: f32,
    pub center_visible_start: usize,
    pub center_visible_end: usize,
    pub col_window_anchor_x: f32,
    pub pinned_active_column: Option<String>,
    pub pinned_top_rows: Vec<GridPinnedRow>,
    pub pinned_bottom_rows: Vec<GridPinnedRow>,
    pub pinned_bottom_h: f32,
    pub group_config: GridGroupConfig,
    pub group_row_height: f32,
    pub default_expanded_depth: u32,
    pub tree_parent: Option<GridTreeParentFn<T>>,
    pub detail_render: Option<GridDetailRenderFn<T>>,
    pub detail_height: f32,
    pub row_style: Option<GridRowStyleFn<T>>,
    pub cell_style: Option<GridCellStyleFn<T>>,
    pub empty_text: Option<String>,
    pub invalid_number_msg: String,
    pub cell_changes: Rc<RefCell<CellChangeTracker>>,
    pub copy_flash: Rc<RefCell<CopyFlashTracker>>,
    pub batch_edits: Rc<RefCell<HashMap<usize, HashMap<String, GridBatchEdit>>>>,
    pub search_cache: Rc<RefCell<super::search_cache::SearchTextCache>>,
    pub search_cache_key: u64,
    pub is_infinite: bool,
    pub find_loaded_only: bool,
    pub infinite_cache: Option<Rc<RefCell<super::infinite::InfiniteCache>>>,
    pub infinite_group_lookup: Option<Rc<dyn Fn(usize) -> Option<super::infinite::GridInfiniteGroup>>>,
    pub find: Option<Rc<super::find::FindRender>>,
    pub copy_group_headers: bool,
    pub notes_enabled: bool,
    pub note_author: Option<String>,
    pub notes: Rc<RefCell<super::notes::NotesMap>>,
    pub undo_redo_enabled: bool,
    pub edit_type: super::row_edit::GridEditType,
    pub fill_handle_direction: super::fill_series::GridFillHandleDirection,
    pub fill_handle_smart_series: bool,
    pub row_group_panel: super::row_group_panel::GridRowGroupPanelShow,
    pub grand_total_row: super::row_group_panel::GridGrandTotalPosition,
    pub effective_group_columns: Vec<String>,
    pub effective_aggregations: Vec<super::row_model::GridAggregation>,
    pub pagination: bool,
    pub pagination_page_offset: usize,
    pub pagination_total_nodes: usize,
    pub pagination_current_page: usize,
    pub pagination_total_pages: usize,
    pub pagination_page_size: usize,
    pub pagination_page_size_selector: Vec<usize>,
    pub enable_charts: bool,
    pub show_side_bar: bool,
    pub invalid_date_msg: String,
    pub number_range_msg: String,
    pub callbacks: GridCallbacks,
    pub parts: PartModifiers<DataGridPart>,
    pub row_dnd: Option<(antd_primitives::dnd::DndHandle, antd_primitives::dnd::SortableContext)>,
}

impl<T: 'static> GridShared<T> {
    /// Updates this grid's `GridStoreState` in-place without cloning the entire state struct.
    pub(crate) fn update(&self, f: impl FnOnce(&mut GridStoreState)) {
        super::state::update_grid_state_in_place(&self.store, &self.scope, &self.key, self.selection_mode, f);
    }

    /// Updates this grid's `GridStoreState` and returns a cloned snapshot for immediate callbacks.
    pub(crate) fn update_clone(&self, f: impl FnOnce(&mut GridStoreState)) -> GridStoreState {
        super::state::update_grid_state(&self.store, &self.scope, &self.key, self.selection_mode, f)
    }

    /// Updates read-through cache fields on this grid's `GridStoreState` in-place without
    /// cloning or bumping `scope_revision` / `GridStoreState::revision`.
    pub(crate) fn update_silent(&self, f: impl FnOnce(&mut GridStoreState)) {
        super::state::update_grid_state_silent(&self.store, &self.scope, &self.key, self.selection_mode, f);
    }

    pub(crate) fn left_columns(&self) -> &[ResolvedColumn<T>] { &self.columns[..self.left_count] }
    pub(crate) fn center_columns(&self) -> &[ResolvedColumn<T>] {
        let s = self.left_count;
        &self.columns[s..s + self.center_count]
    }
    pub(crate) fn visible_center_columns(&self) -> &[ResolvedColumn<T>] {
        let s = self.left_count + self.center_visible_start.min(self.center_count);
        let e = self.left_count + self.center_visible_end.min(self.center_count).max(self.center_visible_start.min(self.center_count));
        &self.columns[s..e]
    }
    pub(crate) fn right_columns(&self) -> &[ResolvedColumn<T>] {
        let s = self.left_count + self.center_count;
        &self.columns[s..s + self.right_count]
    }
    /// Resolves the effective row key via lazy key formatters without fetching dynamic rows.
    pub(crate) fn row_key_at(&self, orig_idx: usize, row: Option<&T>) -> Option<String> {
        match self.rows.key_at(orig_idx, |r| (self.row_key)(r)) {
            Some(k) => Some(k),
            None => row.map(|r| (self.row_key)(r)),
        }
    }

    pub(crate) fn infinite_loaded_revision(&self) -> u64 {
        if self.is_infinite {
            self.infinite_cache.as_ref().map_or(0, |c| c.borrow().revision())
        } else {
            0
        }
    }

    /// Infinite grids with `find_loaded_only` skip rows whose server blocks have not loaded so
    /// Find never triggers network/block fetches for the entire dataset.
    pub(crate) fn is_find_row_available(&self, orig_idx: usize) -> bool {
        if self.is_infinite && self.find_loaded_only {
            self.infinite_cache
                .as_ref()
                .is_some_and(|c| c.borrow().is_row_loaded(orig_idx))
        } else {
            true
        }
    }

    pub(crate) fn is_display_row_disabled(&self, display_idx: usize) -> bool {
        let Some(pred) = &self.is_row_disabled else { return false; };
        let Some(orig_idx) = self.display.orig_index(display_idx) else { return true; };
        self.rows.with_row(orig_idx, |row| pred(row, orig_idx)).unwrap_or(true)
    }

    pub(super) fn row_height_at(&self, display_idx: usize) -> f32 {
        if self.infinite_group_lookup.as_ref().is_some_and(|f| f(display_idx).is_some()) {
            return self.group_row_height;
        }
        match self.display.node_at(display_idx) {
            Some(DisplayRowRef::Group(_)) => self.group_row_height,
            Some(DisplayRowRef::Detail { height, .. }) => height,
            _ => self.row_height,
        }
    }

    pub(super) fn row_renders_column_cells(&self, display_idx: usize) -> bool {
        if self.infinite_group_lookup.as_ref().is_some_and(|f| f(display_idx).is_some()) {
            return false;
        }
        match self.display.node_at(display_idx) {
            Some(
                DisplayRowRef::Data { .. }
                | DisplayRowRef::GroupFooter(_)
                | DisplayRowRef::GrandTotal(_),
            ) => true,
            Some(DisplayRowRef::Group(_)) => {
                self.group_config.display_type == super::row_group_panel::GridGroupDisplayType::AlignedColumns
            }
            Some(DisplayRowRef::Detail { .. }) | None => false,
        }
    }

    pub(super) fn range_outline_sides(
        &self,
        rect: ((usize, usize), (usize, usize)),
        display_idx: usize,
        visual_col: usize,
    ) -> [f32; 4] {
        let prev_columnar = display_idx > 0 && self.row_renders_column_cells(display_idx - 1);
        let next_columnar = self.row_renders_column_cells(display_idx + 1);
        range_outline_sides_for(rect, display_idx, visual_col, prev_columnar, next_columnar)
    }
}

pub(super) fn range_outline_sides_for(
    rect: ((usize, usize), (usize, usize)),
    display_idx: usize,
    visual_col: usize,
    prev_columnar: bool,
    next_columnar: bool,
) -> [f32; 4] {
    let ((r0, c0), (r1, c1)) = rect;
    let top = display_idx == r0 || (display_idx > r0 && !prev_columnar);
    let bottom = display_idx == r1 || (display_idx < r1 && !next_columnar);
    [
        if top { 1.0 } else { 0.0 },
        if visual_col == c1 { 1.0 } else { 0.0 },
        if bottom { 1.0 } else { 0.0 },
        if visual_col == c0 { 1.0 } else { 0.0 },
    ]
}

pub(crate) fn grid_focus_key(grid_key: &str) -> String { format!("{grid_key}-frame") }
pub(crate) fn grid_viewport_key(grid_key: &str) -> String { format!("{grid_key}-viewport") }
pub(crate) fn grid_row_element_key(grid_key: &str, row_id: &str) -> String { format!("{grid_key}-row-{row_id}") }

/// Shared compact icon-button chrome for data-grid panels, popups, and find controls.
pub(crate) fn icon_button(el: El, theme: &AntTheme, size: f32) -> El {
    el.size(size, size)
        .center()
        .radius(theme.border_radius_xs)
        .hover_fill(theme.color_bg_text_hover)
        .cursor(Cursor::Pointer)
        .focusable(true)
        .keyboard_focus_only()
        .press_on_return()
}

/// Applies a text-input key event to the active cell edit draft and reports whether the key was
/// consumed (text changed, copy shortcut, or cursor/navigation key).
pub(crate) fn apply_editing_key<T: 'static>(
    shared: &GridShared<T>,
    ev: &KeyEvent,
    on_change: impl FnOnce(&mut ActiveCellEdit),
) -> bool {
    let mut handled = false;
    shared.update(|st| {
    if let Some(ed) = st.editing.as_mut() {
        let prev = ed.draft.text.clone();
        ed.draft.focused = true;
        ed.draft.set_return_inserts_newline(false);
        let outcome = ed.draft.key(ev, None);
        if ed.draft.text != prev {
            on_change(ed);
            handled = true;
        } else if outcome.copy.is_some()
            || matches!(
                ev.key,
                Key::Left
                    | Key::Right
                    | Key::Up
                    | Key::Down
                    | Key::Home
                    | Key::End
                    | Key::Backspace
                    | Key::Delete
            )
        {
            handled = true;
        }
    }
});
    handled
}

/// Delimiter-safe `(row_id, col_id)` pair encoding for DOM keys. Regular IDs keep the historical
/// `"{row}-{col}"` format; hyphenated column IDs switch to a control-character delimiter so
/// e.g. `(row="x-y", col="z")` and `(row="x", col="y-z")` can never collide.
pub(crate) fn grid_cell_pair_key(row_id: &str, col_id: &str) -> String {
    if col_id.contains('-') || row_id.contains('\u{1f}') || col_id.contains('\u{1f}') {
        format!(
            "{}\u{1f}{}",
            row_id.replace('\u{1f}', "\u{1e}"),
            col_id.replace('\u{1f}', "\u{1e}")
        )
    } else {
        format!("{row_id}-{col_id}")
    }
}

pub(crate) fn grid_cell_key(grid_key: &str, row_id: &str, col_id: &str) -> String {
    let mut out = String::with_capacity(grid_key.len() + row_id.len() + col_id.len() + 4);
    out.push_str(grid_key);
    out.push_str("-c-");
    if col_id.contains('-') || row_id.contains('\u{1f}') || col_id.contains('\u{1f}') {
        push_escaped_key_part(&mut out, row_id);
        out.push('\u{1f}');
        push_escaped_key_part(&mut out, col_id);
    } else {
        out.push_str(row_id);
        out.push('-');
        out.push_str(col_id);
    }
    out
}

#[inline]
fn push_escaped_key_part(out: &mut String, part: &str) {
    if !part.contains('\u{1f}') {
        out.push_str(part);
    } else {
        for ch in part.chars() {
            out.push(if ch == '\u{1f}' { '\u{1e}' } else { ch });
        }
    }
}

pub(crate) fn is_select_all_shortcut(ev: &KeyEvent) -> bool {
    !ev.mods.shift && !ev.mods.alt && super::excel_keys::is_primary_char(ev, 'a')
}

pub(crate) fn selected_cell_count(state: &GridStoreState) -> usize {
    let rects = super::ranges::normalized_ranges_of(state);
    let count = super::ranges::unique_cell_count(&rects);
    if count > 0 {
        count
    } else {
        usize::from(state.active_cell.is_some())
    }
}

pub(crate) fn normalized_cell_range(a: (usize, usize), b: (usize, usize)) -> ((usize, usize), (usize, usize)) {
    ((a.0.min(b.0), a.1.min(b.1)), (a.0.max(b.0), a.1.max(b.1)))
}

pub(crate) fn selected_indices_after_sync<T: 'static>(shared: &GridShared<T>, selected: &BTreeSet<usize>) -> Vec<usize> {
    selected.iter().copied().filter(|&i| i < shared.display.len()).collect()
}
