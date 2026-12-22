//! Column definitions, multi-level header groups, system column config, flex width distribution,
//! and hysteresis-band horizontal column virtualization (`ColumnWindow`).

use std::cmp::Ordering;
use std::rc::Rc;

use serde::{Deserialize, Serialize};

use super::{GridAlign, GridPin, GridShared};

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::Slot;
use rune::{Color, El};

/// Filter menu option attached to a [`GridColumn`].
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct GridFilterOption {
    pub text: String,
    pub value: String,
}

impl GridFilterOption {
    pub fn new(text: impl Into<String>, value: impl Into<String>) -> Self {
        Self { text: text.into(), value: value.into() }
    }
}

/// Horizontal pinning mode for a [`GridColumn`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GridPinSerde {
    #[default]
    None,
    Left,
    Right,
}

/// Context-aware cell renderer closure (`(&T, orig_row_index, &UiCtx) -> El`).
pub type GridCellRender<T> = Rc<dyn Fn(&T, usize, &UiCtx) -> El>;
/// Plain-text extractor used for TSV/CSV clipboard copy and column width auto-fit.
pub type GridTextFn<T> = Rc<dyn Fn(&T, usize) -> String>;
/// Optional numeric value extractor used for status-bar aggregations and conditional visual cells.
pub type GridNumericFn<T> = Rc<dyn Fn(&T, usize) -> Option<f64>>;
/// Row comparison closure for sortable columns.
pub type GridSorter<T> = Rc<dyn Fn(&T, &T) -> Ordering>;
/// Row filter predicate `(row, selected_filter_value) -> bool`.
pub type GridFilterFn<T> = Rc<dyn Fn(&T, &str) -> bool>;
/// Predicate marking specific rows disabled for selection/navigation.
pub type GridRowDisabledFn<T> = Rc<dyn Fn(&T, usize) -> bool>;
/// Optional inline cell validator returning `Some(error_message)` when the draft is invalid.
pub type GridCellValidator = Rc<dyn Fn(&str) -> Option<String>>;
/// Optional per-row dynamic style callback `(row, orig_index) -> Option<GridCellStyle>`.
pub type GridRowStyleFn<T> = Rc<dyn Fn(&T, usize) -> Option<GridCellStyle>>;
/// Optional per-cell dynamic style callback `(row, orig_index, col) -> Option<GridCellStyle>`.
pub type GridCellStyleFn<T> = Rc<dyn Fn(&T, usize, &str) -> Option<GridCellStyle>>;

/// Dynamic style override returned by `row_style` / `cell_style` callbacks.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GridCellStyle {
    pub bg: Option<Color>,
    pub fg: Option<Color>,
    pub bold: Option<bool>,
}

impl GridCellStyle {
    pub const fn bg(color: Color) -> Self {
        Self { bg: Some(color), fg: None, bold: None }
    }

    pub const fn fg(color: Color) -> Self {
        Self { bg: None, fg: Some(color), bold: None }
    }

    pub const fn bold(mut self, bold: bool) -> Self {
        self.bold = Some(bold);
        self
    }
}

/// Built-in zero-clock conditional visual cell renderer for a [`GridColumn`].
#[derive(Clone, Debug, PartialEq)]
pub enum GridVisualCell {
    /// Horizontal proportional data bar behind the cell text (`value / max`, clamped `0..=1`).
    DataBar { max: f64, color: Color },
    /// Heat-map background tint computed from normalized numeric range `[min, max]`.
    HeatColor { min: f64, max: f64, low: Color, high: Color },
    /// Horizontal progress bar showing `value` in `0..=1` (or `0..=max`).
    Progress { max: f64, color: Color },
    /// Inline vector sparkline bars for sequence values (e.g., `"12,18,9,24"`).
    Sparkline { color: Color },
    /// Inline vector sparkline polyline for sequence values (e.g., `"12,18,9,24"`).
    SparklineLine { color: Color },
}

/// Column visibility policy when its enclosing [`GridColumnGroup`] collapses or expands
/// (`columnGroupShow` parity with AG Grid).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GridColumnGroupShow {
    #[default]
    Always,
    Open,
    Closed,
}

/// Optional multiline popup configuration for `GridCellEditorKind::LargeText`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GridLargeTextEditorSpec {
    pub rows: usize,
    pub max_length: Option<usize>,
}

impl Default for GridLargeTextEditorSpec {
    fn default() -> Self {
        Self { rows: 5, max_length: None }
    }
}

/// Optional ISO date bounds (`YYYY-MM-DD`) for `GridCellEditorKind::Date`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GridDateEditorSpec {
    pub min: Option<String>,
    pub max: Option<String>,
}

/// Inline cell editor kind attached to a [`GridColumn`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GridCellEditorKind {
    #[default]
    None,
    Text,
    Number,
    Select,
    Switch,
    /// Caller-provided custom inline editor (`GridColumn::custom_editor`).
    Custom,
    /// Searchable popup dropdown editor (`agRichSelectCellEditor` subset).
    RichSelect,
    /// Multiline popup editor (`agLargeTextCellEditor`).
    LargeText,
    /// ISO calendar date string editor (`agDateStringCellEditor`, `YYYY-MM-DD`).
    Date,
}

/// Option item for `GridCellEditorKind::Select` inline editors.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridEditorOption {
    pub value: String,
    pub label: String,
}

impl GridEditorOption {
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self { value: value.into(), label: label.into() }
    }
}

/// Optional numeric bounds/precision for `GridCellEditorKind::Number`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GridNumberEditorSpec {
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub step: f64,
    pub precision: Option<usize>,
}

/// Column definition for [`VirtualDataGrid`](super::VirtualDataGrid).
pub struct GridColumn<T: 'static> {
    pub id: String,
    pub title: Slot,
    pub width: f32,
    pub min_width: f32,
    pub max_width: f32,
    pub flex: Option<f32>,
    pub resizable: bool,
    pub fixed: GridPin,
    pub align: Option<GridAlign>,
    pub numeric: bool,
    pub sortable: bool,
    pub sorter: Option<GridSorter<T>>,
    pub filterable: bool,
    pub filters: Vec<GridFilterOption>,
    pub on_filter: Option<GridFilterFn<T>>,
    pub cell_text: Option<GridTextFn<T>>,
    pub numeric_value: Option<GridNumericFn<T>>,
    pub render: Option<GridCellRender<T>>,
    pub visual: Option<GridVisualCell>,
    pub editor: GridCellEditorKind,
    pub custom_editor: Option<Rc<dyn Fn(&str, &UiCtx) -> El>>,
    pub editor_options: Vec<GridEditorOption>,
    pub number_editor: GridNumberEditorSpec,
    pub large_text_editor: GridLargeTextEditorSpec,
    pub date_editor: GridDateEditorSpec,
    pub validator: Option<GridCellValidator>,
    pub show_overflow_tooltip: bool,
    pub header_tooltip: Option<String>,
    pub enable_cell_change_flash: bool,
    pub enable_row_group: bool,
    pub agg_func: Option<super::row_model::GridAggFunc>,
    pub column_group_show: GridColumnGroupShow,
}

macro_rules! column_fields {
    ($($field:ident),* $(,)?) => {
        impl<T: 'static> Clone for GridColumn<T> {
            fn clone(&self) -> Self { Self { $($field: self.$field.clone(),)* } }
        }
        impl<T: 'static> GridColumn<T> {
            fn defaults() -> Self { Self { $($field: Default::default(),)* } }
        }
    };
}
column_fields!(
    id, title, width, min_width, max_width, flex, resizable, fixed, align, numeric, sortable,
    sorter, filterable, filters, on_filter, cell_text, numeric_value, render, visual, editor,
    custom_editor, editor_options, number_editor, large_text_editor, date_editor, validator,
    show_overflow_tooltip, header_tooltip, enable_cell_change_flash, enable_row_group, agg_func,
    column_group_show,
);

impl<T: 'static> GridColumn<T> {
    /// Creates a column with `id` and header [`Slot`].
    pub fn new(id: impl Into<String>, title: impl Into<Slot>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            width: 140.0,
            min_width: 60.0,
            max_width: 640.0,
            resizable: true,
            number_editor: GridNumberEditorSpec { min: None, max: None, step: 1.0, precision: None },
            enable_cell_change_flash: true,
            ..Self::defaults()
        }
    }

    /// Creates a plain-text column supplying display text, TSV copy, and auto-fit measurement.
    pub fn text(
        id: impl Into<String>,
        title: impl Into<Slot>,
        extract: impl Fn(&T) -> String + 'static,
    ) -> Self {
        let ext: GridTextFn<T> = Rc::new(move |item, _| extract(item));
        Self::new(id, title).cell_text_rc(ext)
    }

    pub fn width(mut self, width: f32) -> Self {
        if width.is_finite() && width > 0.0 { self.width = width; }
        self
    }
    pub fn min_width(mut self, min_width: f32) -> Self {
        if min_width.is_finite() && min_width > 0.0 {
            self.min_width = min_width;
            self.max_width = self.max_width.max(min_width);
        }
        self
    }
    pub fn max_width(mut self, max_width: f32) -> Self {
        if max_width.is_finite() && max_width > 0.0 {
            self.max_width = max_width.max(self.min_width);
        }
        self
    }
    /// Sets proportional flex weight so the column fills remaining viewport width automatically.
    pub fn flex(mut self, weight: f32) -> Self {
        if weight.is_finite() && weight > 0.0 {
            self.flex = Some(weight);
        }
        self
    }
    bool_setters!(resizable, numeric, sortable, filterable, show_overflow_tooltip, enable_row_group);
    option_setters!(align: GridAlign);
    pub fn fixed(mut self, pin: GridPin) -> Self { self.fixed = pin; self }
    pub fn sorter(mut self, sorter: impl Fn(&T, &T) -> Ordering + 'static) -> Self {
        self.sortable = true;
        self.sorter = Some(Rc::new(sorter));
        self
    }
    pub fn filters(mut self, filters: impl IntoIterator<Item = GridFilterOption>) -> Self {
        self.filters = filters.into_iter().collect();
        if !self.filters.is_empty() { self.filterable = true; }
        self
    }
    pub fn on_filter(mut self, predicate: impl Fn(&T, &str) -> bool + 'static) -> Self {
        self.on_filter = Some(Rc::new(predicate));
        self.filterable = true;
        self
    }
    pub fn cell_text(mut self, extract: impl Fn(&T, usize) -> String + 'static) -> Self {
        self.cell_text = Some(Rc::new(extract));
        self
    }
    fn cell_text_rc(mut self, extract: GridTextFn<T>) -> Self { self.cell_text = Some(extract); self }
    pub fn numeric_value(mut self, extract: impl Fn(&T, usize) -> Option<f64> + 'static) -> Self {
        self.numeric_value = Some(Rc::new(extract));
        self
    }
    pub fn render(mut self, f: impl Fn(&T, usize, &UiCtx) -> El + 'static) -> Self {
        self.render = Some(Rc::new(f));
        self
    }
    pub fn render_rc(mut self, f: GridCellRender<T>) -> Self { self.render = Some(f); self }
    pub fn visual(mut self, visual: GridVisualCell) -> Self { self.visual = Some(visual); self }
    pub fn editor(mut self, kind: GridCellEditorKind) -> Self { self.editor = kind; self }
    /// Attaches a custom inline editor renderer receiving `(draft_text, &UiCtx) -> El`.
    pub fn custom_editor(mut self, f: impl Fn(&str, &UiCtx) -> El + 'static) -> Self {
        self.editor = GridCellEditorKind::Custom;
        self.custom_editor = Some(Rc::new(f));
        self
    }
    pub fn editor_options(mut self, options: impl IntoIterator<Item = GridEditorOption>) -> Self {
        self.editor_options = options.into_iter().collect();
        if self.editor == GridCellEditorKind::None && !self.editor_options.is_empty() {
            self.editor = GridCellEditorKind::Select;
        }
        self
    }
    /// Configures a searchable Rich Select dropdown editor with `options`.
    pub fn rich_select(mut self, options: impl IntoIterator<Item = GridEditorOption>) -> Self {
        self.editor = GridCellEditorKind::RichSelect;
        self.editor_options = options.into_iter().collect();
        self
    }
    pub fn number_editor(mut self, min: Option<f64>, max: Option<f64>, step: f64, precision: Option<usize>) -> Self {
        self.number_editor = GridNumberEditorSpec {
            min,
            max,
            step: if step.is_finite() && step > 0.0 { step } else { 1.0 },
            precision,
        };
        self
    }
    /// Configures a multiline popup text editor (`GridCellEditorKind::LargeText`).
    pub fn large_text_editor(mut self, rows: usize, max_length: Option<usize>) -> Self {
        self.editor = GridCellEditorKind::LargeText;
        self.large_text_editor = GridLargeTextEditorSpec {
            rows: rows.max(2),
            max_length,
        };
        self
    }
    /// Configures a strict `YYYY-MM-DD` date string editor (`GridCellEditorKind::Date`).
    pub fn date_editor(mut self, min: Option<String>, max: Option<String>) -> Self {
        self.editor = GridCellEditorKind::Date;
        self.date_editor = GridDateEditorSpec { min, max };
        self
    }
    /// Sets the default aggregation function for this column when grouping or showing grand totals.
    pub fn agg_func(mut self, func: super::row_model::GridAggFunc) -> Self {
        self.agg_func = Some(func);
        self
    }
    /// Controls whether this column shows when its enclosing column group is open, closed, or always.
    pub fn column_group_show(mut self, show: GridColumnGroupShow) -> Self {
        self.column_group_show = show;
        self
    }
    pub fn validator(mut self, f: impl Fn(&str) -> Option<String> + 'static) -> Self {
        self.validator = Some(Rc::new(f));
        self
    }
    /// Flashes changed cells in this column when values update via editing, paste, or new row data
    /// (`enableCellChangeFlash` parity with AG Grid; default `true`). Set `false` to opt out.
    pub fn enable_cell_change_flash(mut self, enabled: bool) -> Self {
        self.enable_cell_change_flash = enabled;
        self
    }
    pub fn header_tooltip(mut self, tip: impl Into<String>) -> Self {
        self.header_tooltip = Some(tip.into());
        self
    }

    pub(super) fn effective_align(&self) -> GridAlign {
        self.align.unwrap_or(if self.numeric { GridAlign::Right } else { GridAlign::Left })
    }

    pub(super) fn extract_text(&self, item: &T, orig_index: usize) -> String {
        self.cell_text.as_ref().map_or_else(String::new, |f| f(item, orig_index))
    }

    pub(super) fn extract_numeric(&self, item: &T, orig_index: usize) -> Option<f64> {
        if let Some(f) = &self.numeric_value {
            return f(item, orig_index);
        }
        if !self.numeric {
            return None;
        }
        parse_leading_f64(&self.extract_text(item, orig_index))
    }

    pub(super) fn extract_numeric_with_text(
        &self,
        item: &T,
        orig_index: usize,
        text: &str,
    ) -> Option<f64> {
        if let Some(f) = &self.numeric_value {
            return f(item, orig_index);
        }
        if !self.numeric {
            return None;
        }
        parse_leading_f64(text)
    }

    /// Extracts display text and numeric value reusing the single extracted text (no double
    /// `extract_text` call for numeric/visual columns).
    pub(super) fn extract_value(&self, item: &T, orig_index: usize) -> (String, Option<f64>) {
        let text = self.extract_text(item, orig_index);
        let numeric = self.extract_numeric_with_text(item, orig_index, &text);
        (text, numeric)
    }

    pub(super) fn is_editable(&self) -> bool {
        self.editor != GridCellEditorKind::None || self.render.is_none()
    }
}

/// Parses the first numeric token from formatted cell text (e.g. `"142 ms"`, `"$1,280.5"`, `"-3.2"`).
pub(crate) fn parse_leading_f64(text: &str) -> Option<f64> {
    let mut buf = [0u8; 48];
    let mut len = 0usize;
    let mut started = false;
    let mut seen_dot = false;
    let mut overflow: Option<String> = None;
    for ch in text.chars() {
        if ch == ',' || ch == ' ' {
            continue;
        }
        if !started {
            if ch == '-' || ch == '+' || ch.is_ascii_digit() {
                started = true;
            } else {
                continue;
            }
        }
        let ok = ch.is_ascii_digit()
            || ((ch == '-' || ch == '+') && len == 0)
            || (ch == '.' && !seen_dot);
        if !ok {
            break;
        }
        if ch == '.' {
            seen_dot = true;
        }
        if let Some(extra) = &mut overflow {
            extra.push(ch);
        } else if len < buf.len() {
            buf[len] = ch as u8;
            len += 1;
        } else {
            let mut s = String::with_capacity(64);
            s.push_str(std::str::from_utf8(&buf[..len]).unwrap_or(""));
            s.push(ch);
            overflow = Some(s);
        }
    }
    if !started {
        return None;
    }
    let raw = match &overflow {
        Some(s) => s.as_str(),
        None => std::str::from_utf8(&buf[..len]).ok()?,
    };
    raw.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Multi-level merged column group header (`GridColumnGroup`).
#[derive(Clone, Debug)]
pub struct GridColumnGroup {
    pub id: String,
    pub title: Slot,
    pub children: Vec<GridColumnGroup>,
    pub column_ids: Vec<String>,
    pub pin: Option<GridPin>,
    pub align: Option<GridAlign>,
    pub open_by_default: bool,
}

impl GridColumnGroup {
    pub fn new(id: impl Into<String>, title: impl Into<Slot>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            children: Vec::new(),
            column_ids: Vec::new(),
            pin: None,
            align: None,
            open_by_default: true,
        }
    }

    pub fn open_by_default(mut self, open: bool) -> Self {
        self.open_by_default = open;
        self
    }

    pub fn child(mut self, group: GridColumnGroup) -> Self {
        self.children.push(group);
        self
    }

    pub fn column(mut self, col_id: impl Into<String>) -> Self {
        self.column_ids.push(col_id.into());
        self
    }

    pub fn columns(mut self, ids: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.column_ids.extend(ids.into_iter().map(Into::into));
        self
    }

    option_setters!(pin: GridPin, align: GridAlign);

    /// Maximum nesting depth of leaf rows below this group (`1` for a flat group).
    pub fn leaf_depth(&self) -> usize {
        if self.children.is_empty() {
            1
        } else {
            1 + self.children.iter().map(Self::leaf_depth).max().unwrap_or(0)
        }
    }

    /// Appends all leaf column IDs in this group subtree to `out`.
    pub(crate) fn collect_leaf_ids(&self, out: &mut Vec<String>) {
        out.extend(self.column_ids.iter().cloned());
        for child in &self.children {
            child.collect_leaf_ids(out);
        }
    }
}

/// Computes total header row depth across all root groups (minimum `1` when columns exist).
pub(crate) fn max_group_depth(groups: &[GridColumnGroup]) -> usize {
    groups.iter().map(GridColumnGroup::leaf_depth).max().unwrap_or(1).max(1)
}

/// Serialized column layout & sort snapshot (AG Grid `getColumnState` / `applyColumnState` parity).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct GridColumnState {
    pub columns: Vec<GridColumnStateEntry>,
    #[serde(default)]
    pub sort: Vec<super::GridSortState>,
}

/// One column entry inside [`GridColumnState`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GridColumnStateEntry {
    pub id: String,
    pub width: Option<f32>,
    pub hidden: bool,
    pub pin: GridPin,
    pub flex: Option<f32>,
    #[serde(default)]
    pub order: usize,
}

impl GridColumnState {
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }
}

/// Active horizontal column virtualization window over center (non-pinned) columns.
#[derive(Clone, Debug, Default)]
pub struct ColumnWindow {
    /// Horizontal scroll offset the active window was computed around.
    pub anchor_x: f32,
    /// Last observed live horizontal scroll offset (never read during normal build).
    pub live_x: std::rc::Rc<std::cell::Cell<f32>>,
    /// Last observed viewport width (used for hysteresis band).
    pub viewport_w: f32,
    /// Pinned active column ID (focus/editing/resize) kept mounted even outside window.
    pub pinned_col: Option<String>,
}

impl ColumnWindow {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn should_shift(&self, scroll_x: f32, viewport_w: f32, virtualized: bool) -> bool {
        if !virtualized {
            return false;
        }
        let vw = if viewport_w > 1.0 { viewport_w } else { self.viewport_w.max(360.0) };
        let band = (vw * 0.5).max(200.0);
        let lo = (self.anchor_x - band).max(0.0);
        let hi = self.anchor_x + vw + band;
        scroll_x < lo || scroll_x + vw > hi
    }

    pub fn live_x_handle(&self) -> std::rc::Rc<std::cell::Cell<f32>> {
        std::rc::Rc::clone(&self.live_x)
    }

    pub fn set_live_x(&self, x: f32) {
        self.live_x.set(x);
    }
}

/// Prefix-sum geometry helper for horizontal virtualization over resolved center columns.
#[derive(Clone, Debug, Default)]
pub struct CenterColumnLayout {
    pub prefix_x: Vec<f32>,
    pub total_w: f32,
}

impl CenterColumnLayout {
    pub(super) fn compute<T: 'static>(shared: &GridShared<T>) -> Self {
        let center = shared.center_columns();
        let mut prefix_x = Vec::with_capacity(center.len() + 1);
        let mut acc = 0.0_f32;
        prefix_x.push(0.0);
        for c in center {
            acc += c.width;
            prefix_x.push(acc);
        }
        Self { prefix_x, total_w: acc }
    }

    /// Computes visible inclusive `(start, end)` slice indices within `center_columns()`,
    /// accounting for scrollbar gutter and mandatory pinned column inclusion.
    pub fn visible_range(
        &self,
        scroll_x: f32,
        viewport_w: f32,
        overscan: f32,
        center_count: usize,
    ) -> (usize, usize) {
        if center_count == 0 {
            return (0, 0);
        }
        let vw = if viewport_w > 1.0 { viewport_w } else { 640.0 };
        let left = (scroll_x - overscan).max(0.0);
        let right = (scroll_x + vw + overscan).max(left);
        let start = self
            .prefix_x
            .partition_point(|&x| x <= left)
            .saturating_sub(1)
            .min(center_count.saturating_sub(1));
        let end = self
            .prefix_x
            .partition_point(|&x| x < right)
            .min(center_count)
            .max(start + 1);
        (start, end)
    }

    pub fn lead_width(&self, start: usize) -> f32 {
        self.prefix_x.get(start).copied().unwrap_or(0.0)
    }

    pub fn trail_width(&self, end: usize) -> f32 {
        self.total_w - self.prefix_x.get(end).copied().unwrap_or(self.total_w)
    }
}

/// Distributes remaining viewport width across `flex` columns proportionally to their weights,
/// respecting `min_width` / `max_width`, and writes resolved widths into `widths` / `flex_resolved`.
pub(crate) fn resolve_flex_widths<T: 'static>(
    columns: &mut [super::ResolvedColumn<T>],
    state: &super::GridStoreState,
    viewport_w: f32,
) {
    if viewport_w <= 1.0 {
        return;
    }
    // Columns pinned by explicit manual resize override or non-flex remain fixed.
    let mut fixed_sum = 0.0_f32;
    let mut total_weight = 0.0_f32;
    for col in columns.iter() {
        let manual = state.column_widths.contains_key(&col.def.id);
        let hidden = state.hidden_columns.contains(&col.def.id);
        if hidden {
            continue;
        }
        if let Some(w) = col.def.flex.filter(|_| !manual) {
            total_weight += w;
        } else {
            fixed_sum += col.width;
        }
    }
    if total_weight <= 0.0 {
        return;
    }
    let remaining = (viewport_w - fixed_sum).max(0.0);
    let mut extra_used = 0.0_f32;
    let mut flex_indices: Vec<usize> = Vec::new();
    for (idx, col) in columns.iter().enumerate() {
        let manual = state.column_widths.contains_key(&col.def.id);
        let hidden = state.hidden_columns.contains(&col.def.id);
        if !hidden && col.def.flex.is_some() && !manual {
            flex_indices.push(idx);
        }
    }
    let remaining_after_min = remaining;
    for (pos, &idx) in flex_indices.iter().enumerate() {
        let w = columns[idx].def.flex.unwrap_or(1.0);
        let share = if pos + 1 == flex_indices.len() {
            (remaining_after_min - extra_used).max(0.0)
        } else {
            (remaining_after_min * (w / total_weight)).max(0.0)
        };
        let clamped = share.clamp(columns[idx].def.min_width, columns[idx].def.max_width);
        columns[idx].width = clamped;
        extra_used += share;
    }
}


