//! Column definitions, multi-level header groups, flex widths, and `ColumnWindow`.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::rc::Rc;

use serde::{Deserialize, Serialize};

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::Slot;
use rune::{Color, El};

use crate::data_grid::model::row_model::GridAggFunc;
use crate::data_grid::model::rows::GridRows;
use crate::data_grid::model::value::{
    GridBlankFilterPolicy, GridCellDataType, GridCellValue, GridColSpanFn, GridDataTypeDef,
    GridDefaultColDef, GridEditableFn, GridFilterType, GridKeyCreator, GridNullsOrder,
    GridRowSpanFn, GridValueEquals, GridValueFormatter, GridValueGetter, GridValueParser,
    GridValueSetter, infer_data_type, parse_iso_date,
};
use crate::data_grid::{GridAlign, GridPin, GridShared, GridSortOrder};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct GridFilterOption { pub text: String, pub value: String }
impl GridFilterOption {
    pub fn new(text: impl Into<String>, value: impl Into<String>) -> Self {
        Self { text: text.into(), value: value.into() }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GridPinSerde { #[default] None, Left, Right }

pub type GridCellRender<T> = Rc<dyn Fn(&T, usize, &UiCtx) -> El>;
pub type GridTextFn<T> = Rc<dyn Fn(&T, usize) -> String>;
pub type GridTextWriterFn<T> = Rc<dyn Fn(&T, usize, &mut String)>;
pub type GridNumericFn<T> = Rc<dyn Fn(&T, usize) -> Option<f64>>;
pub type GridSorter<T> = Rc<dyn Fn(&T, &T) -> Ordering>;
pub type GridFilterFn<T> = Rc<dyn Fn(&T, &str) -> bool>;
pub type GridRowDisabledFn<T> = Rc<dyn Fn(&T, usize) -> bool>;
pub type GridCellValidator = Rc<dyn Fn(&str) -> Option<String>>;
pub type GridRowStyleFn<T> = Rc<dyn Fn(&T, usize) -> Option<GridCellStyle>>;
pub type GridCellStyleFn<T> = Rc<dyn Fn(&T, usize, &str) -> Option<GridCellStyle>>;
pub type GridColumnEditorSelector<T> = Rc<dyn Fn(&T, usize) -> Option<GridCellEditorKind>>;
pub(crate) type GridCustomEditorFn = Rc<dyn Fn(&str, &UiCtx) -> El>;
pub type GridHeaderValueGetter = Rc<dyn Fn(&str) -> String>;

/// Automatic column-sizing strategy applied when grid width or data changes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum GridAutoSizeStrategy {
    #[default]
    None,
    FitGridWidth,
    FitProvidedWidth(f32),
    FitCellContents { skip_header: bool, continuous: bool },
}

/// Default configuration for synthesized auto-group columns.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GridAutoGroupColumnDef {
    pub header_name: Option<String>,
    pub width: Option<f32>,
    pub min_width: Option<f32>,
    pub pinned: Option<GridPin>,
    pub show_leaf_count: Option<bool>,
}
impl GridAutoGroupColumnDef {
    pub fn new() -> Self { Self::default() }
    pub fn header_name(mut self, name: impl Into<String>) -> Self { self.header_name = Some(name.into()); self }
    option_setters!(width: f32, min_width: f32, pinned: GridPin, show_leaf_count: bool);
}

/// Default configuration inherited by [`GridColumnGroup`] nodes when not explicitly overridden.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GridDefaultColGroupDef {
    pub open_by_default: Option<bool>,
    pub marry_children: Option<bool>,
    pub header_tooltip: Option<String>,
}
impl GridDefaultColGroupDef {
    pub fn new() -> Self { Self::default() }
    option_setters!(open_by_default: bool, marry_children: bool);
    pub fn header_tooltip(mut self, tip: impl Into<String>) -> Self { self.header_tooltip = Some(tip.into()); self }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GridCellStyle { pub bg: Option<Color>, pub fg: Option<Color>, pub bold: Option<bool> }
impl GridCellStyle {
    pub const fn bg(color: Color) -> Self { Self { bg: Some(color), fg: None, bold: None } }
    pub const fn fg(color: Color) -> Self { Self { bg: None, fg: Some(color), bold: None } }
    pub const fn bold(mut self, bold: bool) -> Self { self.bold = Some(bold); self }
}

#[derive(Clone, Debug, PartialEq)]
pub enum GridVisualCell {
    DataBar { max: f64, color: Color },
    HeatColor { min: f64, max: f64, low: Color, high: Color },
    Progress { max: f64, color: Color },
    Sparkline { color: Color },
    SparklineLine { color: Color },
    SparklineArea { color: Color, baseline: Option<f64>, highlight_extrema: bool },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GridColumnGroupShow { #[default] Always, Open, Closed }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GridLargeTextEditorSpec { pub rows: usize, pub max_length: Option<usize> }
impl Default for GridLargeTextEditorSpec { fn default() -> Self { Self { rows: 5, max_length: None } } }

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GridDateEditorSpec { pub min: Option<String>, pub max: Option<String> }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GridCellEditorKind { #[default] None, Text, Number, Select, Switch, Custom, RichSelect, LargeText, Date }

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridEditorOption { pub value: String, pub label: String }
impl GridEditorOption {
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self { value: value.into(), label: label.into() }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GridNumberEditorSpec { pub min: Option<f64>, pub max: Option<f64>, pub step: f64, pub precision: Option<usize> }

/// Column definition for [`VirtualDataGrid`](crate::data_grid::VirtualDataGrid).
pub struct GridColumn<T: 'static> {
    pub id: String, pub title: Slot, pub width: f32, pub min_width: f32, pub max_width: f32,
    pub flex: Option<f32>, pub resizable: bool, pub fixed: GridPin, pub align: Option<GridAlign>,
    pub numeric: bool, pub cell_data_type: GridCellDataType,
    pub value_getter: Option<GridValueGetter<T>>, pub value_formatter: Option<GridValueFormatter<T>>,
    pub value_parser: Option<GridValueParser>, pub value_setter: Option<GridValueSetter<T>>,
    pub key_creator: Option<GridKeyCreator>, pub equals: Option<GridValueEquals>,
    pub sortable: bool, pub sorter: Option<GridSorter<T>>,
    pub sorting_order: Option<Vec<Option<GridSortOrder>>>, pub nulls_order: GridNullsOrder,
    pub sort_case_sensitive: bool, pub filterable: bool, pub filter_type: GridFilterType,
    pub include_blanks_in_filter: GridBlankFilterPolicy, pub filters: Vec<GridFilterOption>,
    pub on_filter: Option<GridFilterFn<T>>, pub cell_text: Option<GridTextFn<T>>,
    pub text_writer: Option<GridTextWriterFn<T>>, pub numeric_value: Option<GridNumericFn<T>>,
    pub render: Option<GridCellRender<T>>, pub visual: Option<GridVisualCell>,
    pub editor: GridCellEditorKind, pub editable_override: Option<bool>,
    pub editable_fn: Option<GridEditableFn<T>>, pub allow_formula: bool,
    pub wrap_text: bool, pub auto_height: bool,
    pub col_span_fn: Option<GridColSpanFn<T>>, pub row_span_fn: Option<GridRowSpanFn<T>>,
    pub auto_merge_row_span: bool, pub custom_editor: Option<GridCustomEditorFn>,
    pub editor_options: Vec<GridEditorOption>, pub number_editor: GridNumberEditorSpec,
    pub large_text_editor: GridLargeTextEditorSpec, pub date_editor: GridDateEditorSpec,
    pub validator: Option<GridCellValidator>, pub show_overflow_tooltip: bool,
    pub header_tooltip: Option<String>, pub enable_cell_change_flash: bool,
    pub enable_row_group: bool, pub enable_pivot: bool, pub enable_value: bool,
    pub agg_func: Option<GridAggFunc>, pub column_group_show: GridColumnGroupShow,
    pub lock_position: Option<GridPin>, pub lock_pinned: bool, pub suppress_movable: bool,
    pub col_types: Vec<String>, pub data_type_name: Option<String>,
    pub ref_data: Option<HashMap<String, String>>, pub lock_visible: bool,
    pub header_value_getter: Option<GridHeaderValueGetter>,
    pub cell_editor_selector: Option<GridColumnEditorSelector<T>>,
    explicit_mask: u64,
}

const EXP_WIDTH: u64 = 1 << 0; const EXP_MIN_WIDTH: u64 = 1 << 1; const EXP_MAX_WIDTH: u64 = 1 << 2;
const EXP_FLEX: u64 = 1 << 3; const EXP_RESIZABLE: u64 = 1 << 4; const EXP_SORTABLE: u64 = 1 << 5;
const EXP_SORTING_ORDER: u64 = 1 << 6; const EXP_NULLS_ORDER: u64 = 1 << 7; const EXP_SORT_CS: u64 = 1 << 8;
const EXP_FILTERABLE: u64 = 1 << 9; const EXP_FILTER_TYPE: u64 = 1 << 10; const EXP_BLANKS_FILTER: u64 = 1 << 11;
const EXP_EDITABLE: u64 = 1 << 12; const EXP_WRAP_TEXT: u64 = 1 << 13; const EXP_AUTO_HEIGHT: u64 = 1 << 14;
const EXP_ALIGN: u64 = 1 << 15; const EXP_DATA_TYPE: u64 = 1 << 16; const EXP_FLASH: u64 = 1 << 17;
const EXP_ROW_GROUP: u64 = 1 << 18; const EXP_PIVOT: u64 = 1 << 19; const EXP_VALUE: u64 = 1 << 20;
const EXP_AGG: u64 = 1 << 21; const EXP_OVERFLOW_TIP: u64 = 1 << 22; const EXP_LOCK_POS: u64 = 1 << 23;
const EXP_LOCK_PIN: u64 = 1 << 24; const EXP_SUPPRESS_MOVE: u64 = 1 << 25; const EXP_VALIDATOR: u64 = 1 << 26;
const EXP_EDITOR: u64 = 1 << 27; const EXP_VALUE_FMT: u64 = 1 << 28; const EXP_VALUE_PARSER: u64 = 1 << 29;
const EXP_LOCK_VISIBLE: u64 = 1 << 30;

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
    id, title, width, min_width, max_width, flex, resizable, fixed, align, numeric,
    cell_data_type, value_getter, value_formatter, value_parser, value_setter, key_creator,
    equals, sortable, sorter, sorting_order, nulls_order, sort_case_sensitive, filterable,
    filter_type, include_blanks_in_filter, filters, on_filter, cell_text, text_writer, numeric_value,
    render, visual, editor, editable_override, editable_fn, allow_formula, wrap_text,
    auto_height, col_span_fn, row_span_fn, auto_merge_row_span, custom_editor, editor_options,
    number_editor, large_text_editor, date_editor, validator, show_overflow_tooltip,
    header_tooltip, enable_cell_change_flash, enable_row_group, enable_pivot, enable_value,
    agg_func, column_group_show, lock_position, lock_pinned, suppress_movable,
    col_types, data_type_name, ref_data, lock_visible, header_value_getter, cell_editor_selector,
    explicit_mask,
);

macro_rules! mask_setters {
    ($($name:ident : $ty:ty => $flag:ident),* $(,)?) => {
        $(pub fn $name(mut self, v: $ty) -> Self { self.$name = v; self.explicit_mask |= $flag; self })*
    };
}
macro_rules! opt_mask_setters {
    ($($name:ident : $ty:ty => $flag:ident),* $(,)?) => {
        $(pub fn $name(mut self, v: $ty) -> Self { self.$name = Some(v); self.explicit_mask |= $flag; self })*
    };
}

macro_rules! rc_setters {
    ($($name:ident : $ty:ty => $field:ident),* $(,)?) => {
        $(pub fn $name(mut self, f: $ty) -> Self { self.$field = Some(Rc::new(f)); self })*
    };
}
impl<T: 'static> GridColumn<T> {
    pub fn new(id: impl Into<String>, title: impl Into<Slot>) -> Self {
        Self {
            id: id.into(), title: title.into(), width: 140.0, min_width: 60.0, max_width: 640.0,
            resizable: true, number_editor: GridNumberEditorSpec { min: None, max: None, step: 1.0, precision: None },
            enable_cell_change_flash: true, allow_formula: true, ..Self::defaults()
        }
    }
    pub fn text(id: impl Into<String>, title: impl Into<Slot>, extract: impl Fn(&T) -> String + 'static) -> Self {
        Self::new(id, title).cell_text_rc(Rc::new(move |item, _| extract(item)))
    }
    pub fn number(id: impl Into<String>, title: impl Into<Slot>, extract: impl Fn(&T) -> Option<f64> + 'static) -> Self {
        Self::new(id, title).numeric(true).cell_data_type(GridCellDataType::Number)
            .value_getter(move |item, _| match extract(item) { Some(n) if n.is_finite() => GridCellValue::Number(n), _ => GridCellValue::Blank })
    }
    pub fn boolean(id: impl Into<String>, title: impl Into<Slot>, extract: impl Fn(&T) -> bool + 'static) -> Self {
        Self::new(id, title).cell_data_type(GridCellDataType::Boolean).value_getter(move |item, _| GridCellValue::Bool(extract(item)))
    }
    pub fn date(id: impl Into<String>, title: impl Into<Slot>, extract: impl Fn(&T) -> Option<String> + 'static) -> Self {
        Self::new(id, title).cell_data_type(GridCellDataType::Date)
            .value_getter(move |item, _| match extract(item) { Some(s) if !s.trim().is_empty() => GridCellValue::Date(s), _ => GridCellValue::Blank })
    }
    pub fn width(mut self, w: f32) -> Self { if w.is_finite() && w > 0.0 { self.width = w; self.explicit_mask |= EXP_WIDTH; } self }
    pub fn min_width(mut self, w: f32) -> Self {
        if w.is_finite() && w > 0.0 { self.min_width = w; self.max_width = self.max_width.max(w); self.explicit_mask |= EXP_MIN_WIDTH; } self
    }
    pub fn max_width(mut self, w: f32) -> Self {
        if w.is_finite() && w > 0.0 { self.max_width = w.max(self.min_width); self.explicit_mask |= EXP_MAX_WIDTH; } self
    }
    pub fn flex(mut self, w: f32) -> Self { if w.is_finite() && w > 0.0 { self.flex = Some(w); self.explicit_mask |= EXP_FLEX; } self }
    mask_setters!(
        resizable: bool => EXP_RESIZABLE, sortable: bool => EXP_SORTABLE,
        nulls_order: GridNullsOrder => EXP_NULLS_ORDER, sort_case_sensitive: bool => EXP_SORT_CS,
        filterable: bool => EXP_FILTERABLE, filter_type: GridFilterType => EXP_FILTER_TYPE,
        include_blanks_in_filter: GridBlankFilterPolicy => EXP_BLANKS_FILTER,
        wrap_text: bool => EXP_WRAP_TEXT, auto_height: bool => EXP_AUTO_HEIGHT,
        show_overflow_tooltip: bool => EXP_OVERFLOW_TIP, enable_cell_change_flash: bool => EXP_FLASH,
        enable_row_group: bool => EXP_ROW_GROUP, enable_pivot: bool => EXP_PIVOT,
        enable_value: bool => EXP_VALUE, lock_pinned: bool => EXP_LOCK_PIN,
        suppress_movable: bool => EXP_SUPPRESS_MOVE, lock_visible: bool => EXP_LOCK_VISIBLE,
    );
    opt_mask_setters!(align: GridAlign => EXP_ALIGN, agg_func: GridAggFunc => EXP_AGG);
    pub fn numeric(mut self, value: bool) -> Self {
        self.numeric = value;
        if value && self.explicit_mask & EXP_DATA_TYPE == 0 { self.cell_data_type = GridCellDataType::Number; self.explicit_mask |= EXP_DATA_TYPE; }
        self
    }
    pub fn fixed(mut self, pin: GridPin) -> Self { self.fixed = pin; self }
    pub fn cell_data_type(mut self, dt: GridCellDataType) -> Self {
        self.numeric = dt.is_numeric(); self.cell_data_type = dt; self.explicit_mask |= EXP_DATA_TYPE; self
    }
    pub fn data_type_name(mut self, name: impl Into<String>) -> Self {
        let name = name.into();
        self.data_type_name = Some(name.clone());
        if self.explicit_mask & EXP_DATA_TYPE == 0 {
            self.cell_data_type = GridCellDataType::Custom(name);
            self.explicit_mask |= EXP_DATA_TYPE;
        }
        self
    }
    pub fn col_type(mut self, name: impl Into<String>) -> Self { self.col_types.push(name.into()); self }
    pub fn col_types(mut self, names: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.col_types.extend(names.into_iter().map(Into::into)); self
    }
    pub fn ref_data(mut self, map: HashMap<String, String>) -> Self { self.ref_data = Some(map); self }
    pub fn header_value_getter(mut self, f: impl Fn(&str) -> String + 'static) -> Self {
        self.header_value_getter = Some(Rc::new(f)); self
    }
    pub fn cell_editor_selector(mut self, f: impl Fn(&T, usize) -> Option<GridCellEditorKind> + 'static) -> Self {
        self.cell_editor_selector = Some(Rc::new(f)); self
    }
    pub fn lock_position(mut self, pin: GridPin) -> Self {
        self.lock_position = Some(pin); self.fixed = pin; self.explicit_mask |= EXP_LOCK_POS; self
    }
    pub fn editable(mut self, enabled: bool) -> Self { self.editable_override = Some(enabled); self.explicit_mask |= EXP_EDITABLE; self }
    pub fn sorting_order(mut self, order: impl IntoIterator<Item = Option<GridSortOrder>>) -> Self {
        self.sorting_order = Some(order.into_iter().collect()); self.explicit_mask |= EXP_SORTING_ORDER; self
    }
    pub fn value_formatter(mut self, f: impl Fn(&GridCellValue, &T, usize) -> String + 'static) -> Self {
        self.value_formatter = Some(Rc::new(f)); self.explicit_mask |= EXP_VALUE_FMT; self
    }
    pub fn value_parser(mut self, f: impl Fn(&str) -> Result<GridCellValue, String> + 'static) -> Self {
        self.value_parser = Some(Rc::new(f)); self.explicit_mask |= EXP_VALUE_PARSER; self
    }
    rc_setters!(
        value_getter: impl Fn(&T, usize) -> GridCellValue + 'static => value_getter,
        value_setter: impl Fn(&mut T, &GridCellValue) -> bool + 'static => value_setter,
        key_creator: impl Fn(&GridCellValue) -> String + 'static => key_creator,
        equals: impl Fn(&GridCellValue, &GridCellValue) -> bool + 'static => equals,
        editable_fn: impl Fn(&T, usize) -> bool + 'static => editable_fn,
        col_span: impl Fn(&T, usize) -> usize + 'static => col_span_fn,
        row_span: impl Fn(&T, usize) -> usize + 'static => row_span_fn,
        cell_text: impl Fn(&T, usize) -> String + 'static => cell_text,
        text_writer: impl Fn(&T, usize, &mut String) + 'static => text_writer,
        numeric_value: impl Fn(&T, usize) -> Option<f64> + 'static => numeric_value,
        render: impl Fn(&T, usize, &UiCtx) -> El + 'static => render,
    );
    pub fn allow_formula(mut self, enabled: bool) -> Self { self.allow_formula = enabled; self }
    pub fn auto_merge_row_span(mut self, enabled: bool) -> Self { self.auto_merge_row_span = enabled; self }
    pub fn sorter(mut self, s: impl Fn(&T, &T) -> Ordering + 'static) -> Self { self.sortable = true; self.sorter = Some(Rc::new(s)); self }
    pub fn filters(mut self, filters: impl IntoIterator<Item = GridFilterOption>) -> Self { self.filters = filters.into_iter().collect(); if !self.filters.is_empty() { self.filterable = true; } self }
    pub fn on_filter(mut self, p: impl Fn(&T, &str) -> bool + 'static) -> Self { self.on_filter = Some(Rc::new(p)); self.filterable = true; self }
    fn cell_text_rc(mut self, f: GridTextFn<T>) -> Self { self.cell_text = Some(f); self }
    pub fn render_rc(mut self, f: GridCellRender<T>) -> Self { self.render = Some(f); self }
    pub fn visual(mut self, v: GridVisualCell) -> Self { self.visual = Some(v); self }
    pub fn editor(mut self, kind: GridCellEditorKind) -> Self { self.editor = kind; self.explicit_mask |= EXP_EDITOR; self }
    pub fn custom_editor(mut self, f: impl Fn(&str, &UiCtx) -> El + 'static) -> Self {
        self.editor = GridCellEditorKind::Custom; self.custom_editor = Some(Rc::new(f)); self
    }
    pub fn editor_options(mut self, opts: impl IntoIterator<Item = GridEditorOption>) -> Self {
        self.editor_options = opts.into_iter().collect();
        if self.editor == GridCellEditorKind::None && !self.editor_options.is_empty() { self.editor = GridCellEditorKind::Select; }
        self
    }
    pub fn rich_select(mut self, opts: impl IntoIterator<Item = GridEditorOption>) -> Self {
        self.editor = GridCellEditorKind::RichSelect; self.editor_options = opts.into_iter().collect(); self
    }
    pub fn number_editor(mut self, min: Option<f64>, max: Option<f64>, step: f64, precision: Option<usize>) -> Self {
        self.number_editor = GridNumberEditorSpec { min, max, step: if step.is_finite() && step > 0.0 { step } else { 1.0 }, precision }; self
    }
    pub fn large_text_editor(mut self, rows: usize, max_length: Option<usize>) -> Self {
        self.editor = GridCellEditorKind::LargeText; self.large_text_editor = GridLargeTextEditorSpec { rows: rows.max(2), max_length }; self
    }
    pub fn date_editor(mut self, min: Option<String>, max: Option<String>) -> Self {
        self.editor = GridCellEditorKind::Date; self.date_editor = GridDateEditorSpec { min, max }; self
    }
    pub fn column_group_show(mut self, show: GridColumnGroupShow) -> Self { self.column_group_show = show; self }
    pub fn validator(mut self, f: impl Fn(&str) -> Option<String> + 'static) -> Self {
        self.validator = Some(Rc::new(f)); self.explicit_mask |= EXP_VALIDATOR; self
    }
    pub fn header_tooltip(mut self, tip: impl Into<String>) -> Self { self.header_tooltip = Some(tip.into()); self }

    pub(in crate::data_grid) fn effective_align(&self) -> GridAlign {
        self.align.unwrap_or_else(|| if self.numeric { GridAlign::Right } else { self.cell_data_type.default_align() })
    }
    pub(in crate::data_grid) fn extract_raw_value(&self, item: &T, orig_index: usize) -> GridCellValue {
        if let Some(getter) = &self.value_getter { return getter(item, orig_index); }
        if let Some(nf) = &self.numeric_value && let Some(n) = nf(item, orig_index) { return GridCellValue::Number(n); }
        let text = self.cell_text.as_ref().map_or_else(String::new, |f| f(item, orig_index));
        if text.trim().is_empty() { return GridCellValue::Blank; }
        match self.cell_data_type {
            GridCellDataType::Number => parse_leading_f64(&text).map(GridCellValue::Number).unwrap_or(GridCellValue::Text(text)),
            GridCellDataType::Boolean => match text.trim().to_ascii_lowercase().as_str() {
                "true" | "1" | "yes" | "on" => GridCellValue::Bool(true),
                "false" | "0" | "no" | "off" => GridCellValue::Bool(false),
                _ => GridCellValue::Text(text),
            },
            GridCellDataType::Date => if parse_iso_date(&text).is_some() { GridCellValue::Date(text.trim().to_owned()) } else { GridCellValue::Text(text) },
            GridCellDataType::Object => GridCellValue::Object(text),
            _ if self.numeric => parse_leading_f64(&text).map(GridCellValue::Number).unwrap_or(GridCellValue::Text(text)),
            _ => GridCellValue::Text(text),
        }
    }
    pub(in crate::data_grid) fn resolved_header_text(&self) -> String {
        if let Some(getter) = &self.header_value_getter {
            return getter(&self.id);
        }
        self.title.search_text().unwrap_or(&self.id).to_owned()
    }
    pub(in crate::data_grid) fn effective_editor_for(&self, item: &T, orig_index: usize) -> GridCellEditorKind {
        self.cell_editor_selector.as_ref().and_then(|f| f(item, orig_index)).unwrap_or(self.editor)
    }
    #[allow(dead_code)]
    pub(in crate::data_grid) fn effective_editor_options(&self) -> Vec<GridEditorOption> {
        if !self.editor_options.is_empty() { return self.editor_options.clone(); }
        let Some(ref map) = self.ref_data else { return Vec::new() };
        let mut opts: Vec<GridEditorOption> = map.iter().map(|(k, v)| GridEditorOption::new(k.clone(), v.clone())).collect();
        opts.sort_by(|a, b| a.value.cmp(&b.value));
        opts
    }
    #[allow(dead_code)]
    pub(in crate::data_grid) fn effective_filter_options(&self) -> Vec<GridFilterOption> {
        if !self.filters.is_empty() { return self.filters.clone(); }
        let Some(ref map) = self.ref_data else { return Vec::new() };
        let mut opts: Vec<GridFilterOption> = map.iter().map(|(k, v)| GridFilterOption::new(v.clone(), k.clone())).collect();
        opts.sort_by(|a, b| a.value.cmp(&b.value));
        opts
    }
    pub(in crate::data_grid) fn reverse_lookup_ref_data(&self, input: &str) -> Option<String> {
        let map = self.ref_data.as_ref()?;
        if map.contains_key(input) { return None; }
        map.iter().find(|(_, label)| label.as_str() == input).map(|(k, _)| k.clone())
    }
    pub(in crate::data_grid) fn extract_display_text(&self, item: &T, orig_index: usize) -> String {
        if let Some(fmt) = &self.value_formatter { return fmt(&self.extract_raw_value(item, orig_index), item, orig_index); }
        let raw = if let Some(f) = &self.cell_text {
            f(item, orig_index)
        } else if self.value_getter.is_some() || self.numeric_value.is_some() {
            self.extract_raw_value(item, orig_index).as_text()
        } else {
            String::new()
        };
        if let Some(ref map) = self.ref_data && let Some(label) = map.get(&raw) {
            return label.clone();
        }
        raw
    }
    pub(in crate::data_grid) fn extract_key(&self, item: &T, orig_index: usize) -> String {
        if let Some(kc) = &self.key_creator { return kc(&self.extract_raw_value(item, orig_index)); }
        if self.value_getter.is_some() { return self.extract_raw_value(item, orig_index).default_key(); }
        self.extract_display_text(item, orig_index)
    }
    pub(in crate::data_grid) fn extract_text(&self, item: &T, orig_index: usize) -> String { self.extract_display_text(item, orig_index) }
    #[inline]
    pub(in crate::data_grid) fn write_text(&self, item: &T, orig_index: usize, out: &mut String) {
        if let Some(writer) = &self.text_writer { writer(item, orig_index, out); } else { out.push_str(&self.extract_display_text(item, orig_index)); }
    }
    pub(in crate::data_grid) fn extract_numeric(&self, item: &T, orig_index: usize) -> Option<f64> {
        if let Some(f) = &self.numeric_value { return f(item, orig_index); }
        if let Some(g) = &self.value_getter { return g(item, orig_index).as_number(); }
        self.numeric.then(|| parse_leading_f64(&self.extract_display_text(item, orig_index))).flatten()
    }
    pub(in crate::data_grid) fn extract_numeric_with_text(&self, item: &T, orig_index: usize, text: &str) -> Option<f64> {
        if let Some(f) = &self.numeric_value { return f(item, orig_index); }
        if let Some(g) = &self.value_getter { return g(item, orig_index).as_number(); }
        self.numeric.then(|| parse_leading_f64(text)).flatten()
    }
    pub(in crate::data_grid) fn extract_value(&self, item: &T, orig_index: usize) -> (String, Option<f64>) {
        let text = self.extract_display_text(item, orig_index);
        let numeric = self.extract_numeric_with_text(item, orig_index, &text);
        (text, numeric)
    }
    pub(in crate::data_grid) fn is_editable(&self) -> bool {
        self.editable_override.unwrap_or_else(|| self.editor != GridCellEditorKind::None || self.render.is_none() || self.value_setter.is_some())
    }
    pub(in crate::data_grid) fn is_editable_at(&self, item: &T, orig_index: usize) -> bool {
        self.editable_fn.as_ref().map_or_else(|| self.is_editable(), |f| f(item, orig_index))
    }
    pub(in crate::data_grid) fn effective_filter_type(&self) -> GridFilterType {
        match self.filter_type {
            GridFilterType::Auto if !self.filters.is_empty() => GridFilterType::Set,
            GridFilterType::Auto if self.numeric => GridFilterType::Number,
            GridFilterType::Auto => self.cell_data_type.default_filter_type(),
            explicit => explicit,
        }
    }
}

#[cfg(test)]
pub(in crate::data_grid) fn apply_default_col_def_and_infer_types<T: 'static>(
    columns: &mut [GridColumn<T>],
    default_def: Option<&GridDefaultColDef<T>>,
    rows: &GridRows<T>,
) {
    apply_column_composition(columns, default_def, None, None, rows);
}

fn apply_single_default_def<T: 'static>(col: &mut GridColumn<T>, def: &GridDefaultColDef<T>) {
    macro_rules! inherit_copy {
        ($col:ident, $m:ident, $def:ident; $($field:ident => $flag:ident),* $(,)?) => {
            $(if $m & $flag == 0 && let Some(v) = $def.$field { $col.$field = v; })*
        };
    }
    macro_rules! inherit_opt_clone {
        ($col:ident, $m:ident, $def:ident; $($field:ident => $flag:ident),* $(,)?) => {
            $(if $m & $flag == 0 && let Some(v) = &$def.$field { $col.$field = Some(v.clone()); })*
        };
    }
    let m = col.explicit_mask;
    if m & EXP_WIDTH == 0 && let Some(v) = def.width && v.is_finite() && v > 0.0 { col.width = v; }
    if m & EXP_MIN_WIDTH == 0 && let Some(v) = def.min_width && v.is_finite() && v > 0.0 { col.min_width = v; col.max_width = col.max_width.max(v); }
    if m & EXP_MAX_WIDTH == 0 && let Some(v) = def.max_width && v.is_finite() && v > 0.0 { col.max_width = v.max(col.min_width); }
    if m & EXP_FLEX == 0 && let Some(v) = def.flex && v.is_finite() && v > 0.0 { col.flex = Some(v); }
    inherit_copy!(
        col, m, def;
        resizable => EXP_RESIZABLE, sortable => EXP_SORTABLE, nulls_order => EXP_NULLS_ORDER,
        sort_case_sensitive => EXP_SORT_CS, filterable => EXP_FILTERABLE, filter_type => EXP_FILTER_TYPE,
        include_blanks_in_filter => EXP_BLANKS_FILTER, wrap_text => EXP_WRAP_TEXT, auto_height => EXP_AUTO_HEIGHT,
        enable_cell_change_flash => EXP_FLASH, enable_row_group => EXP_ROW_GROUP, enable_pivot => EXP_PIVOT,
        enable_value => EXP_VALUE, show_overflow_tooltip => EXP_OVERFLOW_TIP, lock_pinned => EXP_LOCK_PIN,
        suppress_movable => EXP_SUPPRESS_MOVE,
    );
    inherit_opt_clone!(col, m, def; sorting_order => EXP_SORTING_ORDER, align => EXP_ALIGN, agg_func => EXP_AGG);
    if m & EXP_EDITABLE == 0 && let Some(v) = def.editable { col.editable_override = Some(v); }
    if col.editable_fn.is_none() && let Some(f) = &def.editable_fn { col.editable_fn = Some(Rc::clone(f)); }
    if m & EXP_DATA_TYPE == 0 && let Some(v) = &def.cell_data_type {
        col.cell_data_type = v.clone();
        if v.is_numeric() { col.numeric = true; }
    }
    if m & EXP_LOCK_POS == 0 && let Some(v) = def.lock_position { col.lock_position = Some(v); col.fixed = v; }
    if m & EXP_VALIDATOR == 0 && let Some(v) = &def.validator { col.validator = Some(Rc::clone(v)); }
}

fn apply_data_type_chain<T: 'static>(
    col: &mut GridColumn<T>,
    data_type_defs: &HashMap<String, GridDataTypeDef<T>>,
) {
    let dt_name = col.data_type_name.clone().or_else(|| match &col.cell_data_type {
        GridCellDataType::Custom(name) => Some(name.clone()),
        _ => None,
    });
    let Some(mut cur_name) = dt_name else { return };
    // Collect inheritance chain root -> leaf (cycle-bounded to 8 hops).
    let mut chain = Vec::with_capacity(4);
    let mut visited = Vec::with_capacity(4);
    for _ in 0..8 {
        if visited.iter().any(|v| v == &cur_name) { break; }
        let Some(def) = data_type_defs.get(&cur_name) else { break };
        visited.push(cur_name);
        chain.push(def);
        let Some(parent) = def.extends.as_deref() else { break };
        cur_name = parent.to_owned();
    }
    let m = col.explicit_mask;
    for def in chain.into_iter().rev() {
        col.cell_data_type = def.base_data_type.clone();
        if def.base_data_type.is_numeric() { col.numeric = true; }
        if m & EXP_ALIGN == 0 && let Some(a) = def.align { col.align = Some(a); }
        if m & EXP_EDITOR == 0 && let Some(e) = def.editor { col.editor = e; }
        if m & EXP_FILTER_TYPE == 0 && let Some(ft) = def.filter_type { col.filter_type = ft; }
        if m & EXP_VALUE_FMT == 0 && let Some(fmt) = &def.value_formatter { col.value_formatter = Some(Rc::clone(fmt)); }
        if m & EXP_VALUE_PARSER == 0 && let Some(p) = &def.value_parser { col.value_parser = Some(Rc::clone(p)); }
    }
}

/// Composes column definitions in priority order:
/// `default_col_def` -> `data_type_definitions` (`extends` chain) -> `column_types` -> explicit column fields.
pub(in crate::data_grid) fn apply_column_composition<T: 'static>(
    columns: &mut [GridColumn<T>],
    default_def: Option<&GridDefaultColDef<T>>,
    column_types: Option<&HashMap<String, GridDefaultColDef<T>>>,
    data_type_defs: Option<&HashMap<String, GridDataTypeDef<T>>>,
    rows: &GridRows<T>,
) {
    for col in columns.iter_mut() {
        if let Some(def) = default_def {
            apply_single_default_def(col, def);
        }
        if let Some(dt_defs) = data_type_defs {
            apply_data_type_chain(col, dt_defs);
        }
        if let Some(types) = column_types && !col.col_types.is_empty() {
            let names = col.col_types.clone();
            for name in names {
                if let Some(def) = types.get(&name) {
                    apply_single_default_def(col, def);
                }
            }
        }
        // Populate editor/filter options from ref_data when explicit lists are absent.
        if col.ref_data.is_some() {
            if col.editor_options.is_empty() {
                col.editor_options = col.effective_editor_options();
            }
            if col.filters.is_empty() {
                col.filters = col.effective_filter_options();
            }
        }
    }
    let is_virtual = matches!(rows, GridRows::Lazy { .. } | GridRows::Dynamic { .. });
    let infer_cols: Vec<usize> = columns.iter().enumerate().filter_map(|(ci, c)| {
        (c.cell_data_type == GridCellDataType::Auto && !c.numeric
            && (!is_virtual || c.value_getter.is_some())
            && (c.value_getter.is_some() || c.cell_text.is_some())).then_some(ci)
    }).collect();
    for col in columns.iter_mut() {
        if col.cell_data_type == GridCellDataType::Auto && col.numeric { col.cell_data_type = GridCellDataType::Number; }
    }
    let sample_n = rows.len().min(32);
    if infer_cols.is_empty() || sample_n == 0 { return; }
    let mut per_col: Vec<Vec<GridCellValue>> = (0..infer_cols.len()).map(|_| Vec::with_capacity(sample_n)).collect();
    for i in 0..sample_n {
        let _ = rows.with_row(i, |item| {
            for (slot, &ci) in infer_cols.iter().enumerate() { per_col[slot].push(columns[ci].extract_raw_value(item, i)); }
        });
    }
    for (slot, &ci) in infer_cols.iter().enumerate() {
        let inferred = infer_data_type(&per_col[slot]);
        if inferred != GridCellDataType::Auto {
            columns[ci].cell_data_type = inferred;
            if columns[ci].cell_data_type.is_numeric() { columns[ci].numeric = true; }
        }
    }
}

pub(in crate::data_grid) fn apply_default_col_group_def(
    groups: &mut [GridColumnGroup],
    def: &GridDefaultColGroupDef,
) {
    for g in groups.iter_mut() {
        if !g.open_by_default_explicit && let Some(open) = def.open_by_default {
            g.open_by_default = open;
        }
        if !g.marry_children_explicit && let Some(marry) = def.marry_children {
            g.marry_children = marry;
        }
        if g.header_tooltip.is_none() && let Some(tip) = &def.header_tooltip {
            g.header_tooltip = Some(tip.clone());
        }
        apply_default_col_group_def(&mut g.children, def);
    }
}

/// Parses the first numeric token (e.g. `"142 ms"`, `"$1,280.5"`, `".5"`, `"1e5"`),
/// rejecting non-numeric prefixes like `"foo-bar 42"` and stopping at interior whitespace.
pub(crate) fn parse_leading_f64(text: &str) -> Option<f64> {
    let s = text.trim().trim_start_matches(['$', '€', '£', '¥']).trim_start();
    if s.is_empty() { return None; }
    let (mut chars, mut token) = (s.chars().peekable(), String::with_capacity(24));
    if let Some(&c @ ('-' | '+')) = chars.peek() { token.push(c); chars.next(); }
    let (mut seen_digit, mut seen_dot) = (false, false);
    while let Some(&c) = chars.peek() {
        if c.is_ascii_digit() { seen_digit = true; token.push(c); chars.next(); }
        else if c == ',' && seen_digit { chars.next(); }
        else if c == '.' && !seen_dot { seen_dot = true; token.push(c); chars.next(); }
        else { break; }
    }
    if !seen_digit { return None; }
    if let Some(&('e' | 'E')) = chars.peek() {
        let (mut look, mut exp, mut exp_digits) = (chars.clone(), String::new(), false);
        exp.push(look.next().unwrap());
        if let Some(&sign @ ('+' | '-')) = look.peek() { exp.push(sign); look.next(); }
        while let Some(&d) = look.peek() {
            if d.is_ascii_digit() { exp_digits = true; exp.push(d); look.next(); } else { break; }
        }
        if exp_digits { token.push_str(&exp); }
    }
    token.parse::<f64>().ok().filter(|v| v.is_finite())
}

#[derive(Clone, Debug)]
pub struct GridColumnGroup {
    pub id: String, pub title: Slot, pub children: Vec<GridColumnGroup>, pub column_ids: Vec<String>,
    pub pin: Option<GridPin>, pub align: Option<GridAlign>, pub open_by_default: bool,
    pub marry_children: bool, pub header_tooltip: Option<String>,
    open_by_default_explicit: bool, marry_children_explicit: bool,
}
impl GridColumnGroup {
    pub fn new(id: impl Into<String>, title: impl Into<Slot>) -> Self {
        Self {
            id: id.into(), title: title.into(), children: Vec::new(), column_ids: Vec::new(),
            pin: None, align: None, open_by_default: true, marry_children: false,
            header_tooltip: None, open_by_default_explicit: false, marry_children_explicit: false,
        }
    }
    pub fn open_by_default(mut self, open: bool) -> Self {
        self.open_by_default = open; self.open_by_default_explicit = true; self
    }
    pub fn marry_children(mut self, marry: bool) -> Self {
        self.marry_children = marry; self.marry_children_explicit = true; self
    }
    pub fn header_tooltip(mut self, tip: impl Into<String>) -> Self {
        self.header_tooltip = Some(tip.into()); self
    }
    pub fn child(mut self, group: GridColumnGroup) -> Self { self.children.push(group); self }
    pub fn column(mut self, id: impl Into<String>) -> Self { self.column_ids.push(id.into()); self }
    pub fn columns(mut self, ids: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.column_ids.extend(ids.into_iter().map(Into::into)); self
    }
    option_setters!(pin: GridPin, align: GridAlign);
    pub fn leaf_depth(&self) -> usize {
        if self.children.is_empty() { 1 } else { 1 + self.children.iter().map(Self::leaf_depth).max().unwrap_or(0) }
    }
    pub(crate) fn collect_leaf_ids(&self, out: &mut Vec<String>) {
        out.extend(self.column_ids.iter().cloned());
        for child in &self.children { child.collect_leaf_ids(out); }
    }
}
pub(crate) fn max_group_depth(groups: &[GridColumnGroup]) -> usize {
    groups.iter().map(GridColumnGroup::leaf_depth).max().unwrap_or(1).max(1)
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct GridColumnState { pub columns: Vec<GridColumnStateEntry>, #[serde(default)] pub sort: Vec<crate::data_grid::GridSortState> }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GridColumnStateEntry { pub id: String, pub width: Option<f32>, pub hidden: bool, pub pin: GridPin, pub flex: Option<f32>, #[serde(default)] pub order: usize }
impl GridColumnState {
    pub fn to_json(&self) -> Result<String, serde_json::Error> { serde_json::to_string(self) }
    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> { serde_json::from_str(json) }
}

#[derive(Clone, Debug, Default)]
pub struct ColumnWindow {
    pub anchor_x: f32,
    pub live_x: std::rc::Rc<std::cell::Cell<f32>>,
    pub viewport_w: f32,
    pub pinned_col: Option<String>,
}
impl ColumnWindow {
    pub fn new() -> Self { Self::default() }
    pub fn should_shift(&self, scroll_x: f32, viewport_w: f32, virtualized: bool) -> bool {
        if !virtualized { return false; }
        let vw = if viewport_w > 1.0 { viewport_w } else { self.viewport_w.max(360.0) };
        let band = (vw * 0.5).max(200.0);
        scroll_x < (self.anchor_x - band).max(0.0) || scroll_x + vw > self.anchor_x + vw + band
    }
    pub fn live_x_handle(&self) -> std::rc::Rc<std::cell::Cell<f32>> { std::rc::Rc::clone(&self.live_x) }
    pub fn set_live_x(&self, x: f32) { self.live_x.set(x); }
}

#[derive(Clone, Debug, Default)]
pub struct CenterColumnLayout { pub prefix_x: Vec<f32>, pub total_w: f32 }
impl CenterColumnLayout {
    pub(in crate::data_grid) fn compute<T: 'static>(shared: &GridShared<T>) -> Self {
        let center = shared.center_columns();
        let (mut prefix_x, mut acc) = (Vec::with_capacity(center.len() + 1), 0.0_f32);
        prefix_x.push(0.0);
        for c in center { acc += c.width; prefix_x.push(acc); }
        Self { prefix_x, total_w: acc }
    }
    pub fn visible_range(&self, scroll_x: f32, viewport_w: f32, overscan: f32, center_count: usize) -> (usize, usize) {
        if center_count == 0 { return (0, 0); }
        let vw = if viewport_w > 1.0 { viewport_w } else { 640.0 };
        let left = (scroll_x - overscan).max(0.0);
        let right = (scroll_x + vw + overscan).max(left);
        let start = self.prefix_x.partition_point(|&x| x <= left).saturating_sub(1).min(center_count - 1);
        let end = self.prefix_x.partition_point(|&x| x < right).min(center_count).max(start + 1);
        (start, end)
    }
    pub fn lead_width(&self, start: usize) -> f32 { self.prefix_x.get(start).copied().unwrap_or(0.0) }
    pub fn trail_width(&self, end: usize) -> f32 { self.total_w - self.prefix_x.get(end).copied().unwrap_or(self.total_w) }
}

pub(crate) fn resolve_flex_widths<T: 'static>(
    columns: &mut [crate::data_grid::ResolvedColumn<T>],
    state: &crate::data_grid::GridStoreState,
    viewport_w: f32,
) {
    if viewport_w <= 1.0 { return; }
    let (mut fixed_sum, mut active) = (0.0_f32, Vec::new());
    for (idx, col) in columns.iter().enumerate() {
        if state.hidden_columns.contains(&col.def.id) { continue; }
        if let Some(w) = col.def.flex.filter(|_| !state.column_widths.contains_key(&col.def.id)) {
            active.push((idx, w.max(0.0)));
        } else {
            fixed_sum += col.width;
        }
    }
    if active.is_empty() { return; }
    let mut remaining = (viewport_w - fixed_sum).max(0.0);
    loop {
        let total_weight: f32 = active.iter().map(|&(_, w)| w).sum();
        if active.is_empty() || total_weight <= 0.0 { break; }
        let mut froze_any = false;
        let mut next_active = Vec::with_capacity(active.len());
        for &(idx, w) in &active {
            let share = (remaining * (w / total_weight)).max(0.0);
            let lo = columns[idx].def.min_width;
            let hi = columns[idx].def.max_width;
            if share < lo {
                columns[idx].width = lo;
                remaining = (remaining - lo).max(0.0);
                froze_any = true;
            } else if share > hi {
                columns[idx].width = hi;
                remaining = (remaining - hi).max(0.0);
                froze_any = true;
            } else {
                next_active.push((idx, w));
            }
        }
        if !froze_any {
            let mut used = 0.0_f32;
            let last = active.len() - 1;
            for (pos, &(idx, w)) in active.iter().enumerate() {
                let share = if pos == last {
                    (remaining - used).max(0.0)
                } else {
                    (remaining * (w / total_weight)).max(0.0)
                };
                let clamped = share.clamp(columns[idx].def.min_width, columns[idx].def.max_width);
                columns[idx].width = clamped;
                used += clamped;
            }
            break;
        }
        active = next_active;
    }
}
