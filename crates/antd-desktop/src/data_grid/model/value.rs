//! Platform-agnostic typed value pipeline (`GridCellValue`, `GridCellDataType`,
//! `GridDefaultColDef`, and parsers/formatters).

use std::cmp::Ordering;
use std::fmt;
use std::rc::Rc;

use rune::Color;

use crate::data_grid::model::column::{GridCellEditorKind, GridCellValidator, parse_leading_f64};
use crate::data_grid::model::row_model::GridAggFunc;
use crate::data_grid::types::{GridAlign, GridPin, GridSortOrder};

/// Typed cell value separating raw data semantics from display formatting.
#[derive(Clone, Debug, Default)]
pub enum GridCellValue {
    #[default]
    Blank,
    Text(String),
    Number(f64),
    Bool(bool),
    Date(String),
    Object(String),
}

impl PartialEq for GridCellValue {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Blank, Self::Blank) => true,
            (Self::Text(a), Self::Text(b)) | (Self::Date(a), Self::Date(b)) | (Self::Object(a), Self::Object(b)) => a == b,
            (Self::Number(a), Self::Number(b)) => a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan()),
            (Self::Bool(a), Self::Bool(b)) => a == b,
            _ => false,
        }
    }
}

impl fmt::Display for GridCellValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Blank => Ok(()),
            Self::Text(s) | Self::Date(s) | Self::Object(s) => f.write_str(s),
            Self::Bool(b) => f.write_str(if *b { "true" } else { "false" }),
            Self::Number(n) if !n.is_finite() => Ok(()),
            Self::Number(n) if (n - n.round()).abs() < 1e-9 && n.abs() < 1e15 => write!(f, "{}", n.round() as i64),
            Self::Number(n) => {
                let s = format!("{n:.6}");
                f.write_str(s.trim_end_matches('0').trim_end_matches('.'))
            }
        }
    }
}

impl GridCellValue {
    pub fn is_blank(&self) -> bool {
        match self {
            Self::Blank => true,
            Self::Text(s) | Self::Date(s) | Self::Object(s) => s.trim().is_empty(),
            Self::Number(n) => !n.is_finite(),
            Self::Bool(_) => false,
        }
    }
    pub fn as_text(&self) -> String { self.to_string() }
    pub fn as_number(&self) -> Option<f64> {
        match self {
            Self::Number(n) if n.is_finite() => Some(*n),
            Self::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
            Self::Text(s) => parse_leading_f64(s),
            _ => None,
        }
    }
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            Self::Text(s) => match s.trim().to_ascii_lowercase().as_str() {
                "true" | "1" | "yes" | "on" => Some(true),
                "false" | "0" | "no" | "off" => Some(false),
                _ => None,
            },
            Self::Number(n) if n.is_finite() => Some(*n != 0.0),
            _ => None,
        }
    }
    pub fn as_date(&self) -> Option<(i32, u8, u8)> {
        match self { Self::Date(s) | Self::Text(s) => parse_iso_date(s), _ => None }
    }

    pub fn compare_for_sort(&self, other: &Self, order: GridSortOrder, nulls_order: GridNullsOrder, case_sensitive: bool) -> Ordering {
        match (self.is_blank(), other.is_blank()) {
            (true, true) => return Ordering::Equal,
            (true, false) => return if nulls_order == GridNullsOrder::First { Ordering::Less } else { Ordering::Greater },
            (false, true) => return if nulls_order == GridNullsOrder::First { Ordering::Greater } else { Ordering::Less },
            (false, false) => {}
        }
        let raw = match (self, other) {
            (Self::Number(a), Self::Number(b)) => a.total_cmp(b),
            (Self::Bool(a), Self::Bool(b)) => a.cmp(b),
            (Self::Date(a), Self::Date(b)) => match (parse_iso_date(a), parse_iso_date(b)) {
                (Some(da), Some(db)) => da.cmp(&db),
                _ => a.cmp(b),
            },
            _ => {
                let (sa, sb) = (self.as_text(), other.as_text());
                if case_sensitive { sa.cmp(&sb) } else if sa.is_ascii() && sb.is_ascii() {
                    sa.bytes().map(|c| c.to_ascii_lowercase()).cmp(sb.bytes().map(|c| c.to_ascii_lowercase()))
                } else {
                    sa.to_lowercase().cmp(&sb.to_lowercase())
                }
            }
        };
        order.apply(raw)
    }

    pub fn default_key(&self) -> String {
        match self {
            Self::Blank => String::new(),
            Self::Number(n) if n.is_finite() => {
                if (n - n.round()).abs() < 1e-9 && n.abs() < 1e15 { format!("{}", n.round() as i64) } else { format!("{n}") }
            }
            _ => self.to_string(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum GridCellDataType { #[default] Auto, Text, Number, Boolean, Date, Object, Custom(String) }
impl GridCellDataType {
    pub fn is_numeric(&self) -> bool { matches!(self, Self::Number) }
    pub fn default_align(&self) -> GridAlign {
        match self { Self::Number => GridAlign::Right, Self::Boolean => GridAlign::Center, _ => GridAlign::Left }
    }
    pub fn default_editor(&self) -> GridCellEditorKind {
        match self { Self::Number => GridCellEditorKind::Number, Self::Boolean => GridCellEditorKind::Switch, Self::Date => GridCellEditorKind::Date, _ => GridCellEditorKind::Text }
    }
    pub fn default_filter_type(&self) -> GridFilterType {
        match self { Self::Number => GridFilterType::Number, Self::Date => GridFilterType::Date, Self::Boolean => GridFilterType::Set, _ => GridFilterType::Text }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GridFilterType { #[default] Auto, Text, Number, Date, Set }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GridNullsOrder { #[default] Last, First }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GridBlankFilterPolicy { #[default] Exclude, Include }
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GridRowPin { Top, Bottom }

pub fn infer_data_type(samples: &[GridCellValue]) -> GridCellDataType {
    let (mut n, mut b, mut d, mut t, mut o) = (false, false, false, false, false);
    for v in samples {
        if v.is_blank() { continue; }
        match v {
            GridCellValue::Blank => {}
            GridCellValue::Number(_) => n = true,
            GridCellValue::Bool(_) => b = true,
            GridCellValue::Date(_) => d = true,
            GridCellValue::Object(_) => o = true,
            GridCellValue::Text(s) => if parse_iso_date(s).is_some() { d = true; } else { t = true; },
        }
    }
    if u8::from(n) + u8::from(b) + u8::from(d) + u8::from(t) + u8::from(o) != 1 { return GridCellDataType::Text; }
    if n { GridCellDataType::Number } else if b { GridCellDataType::Boolean } else if d { GridCellDataType::Date } else if o { GridCellDataType::Object } else { GridCellDataType::Text }
}

pub fn parse_iso_date(raw: &str) -> Option<(i32, u8, u8)> {
    let s = raw.trim();
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-'
        || !b[0..4].iter().chain(&b[5..7]).chain(&b[8..10]).all(u8::is_ascii_digit)
    { return None; }
    let (y, m, d): (i32, u8, u8) = (s[0..4].parse().ok()?, s[5..7].parse().ok()?, s[8..10].parse().ok()?);
    let leap = (y % 4 == 0 && y % 100 != 0) || (y % 400 == 0);
    let max_d = match m { 1 | 3 | 5 | 7 | 8 | 10 | 12 => 31, 4 | 6 | 9 | 11 => 30, 2 if leap => 29, 2 => 28, _ => return None };
    (d >= 1 && d <= max_d).then_some((y, m, d))
}

pub type GridValueGetter<T> = Rc<dyn Fn(&T, usize) -> GridCellValue>;
pub type GridValueFormatter<T> = Rc<dyn Fn(&GridCellValue, &T, usize) -> String>;
pub type GridValueParser = Rc<dyn Fn(&str) -> Result<GridCellValue, String>>;
pub type GridValueSetter<T> = Rc<dyn Fn(&mut T, &GridCellValue) -> bool>;
pub type GridKeyCreator = Rc<dyn Fn(&GridCellValue) -> String>;
pub type GridValueEquals = Rc<dyn Fn(&GridCellValue, &GridCellValue) -> bool>;
pub type GridEditableFn<T> = Rc<dyn Fn(&T, usize) -> bool>;
pub type GridColSpanFn<T> = Rc<dyn Fn(&T, usize) -> usize>;
pub type GridRowSpanFn<T> = Rc<dyn Fn(&T, usize) -> usize>;
pub type GridCustomSortFn<T> = Rc<dyn Fn(&T, &T) -> Ordering>;
pub type GridPostSortFn<T> = Rc<dyn Fn(&mut Vec<usize>, &crate::data_grid::GridRows<T>)>;
pub type GridExternalFilterPresentFn = Rc<dyn Fn() -> bool>;
pub type GridExternalFilterPassFn<T> = Rc<dyn Fn(&T, usize) -> bool>;
pub type GridQuickFilterTextFn<T> = Rc<dyn Fn(&T, usize) -> String>;
pub type GridRowHeightFn<T> = Rc<dyn Fn(&T, usize) -> f32>;
pub type GridFullWidthPredicate<T> = Rc<dyn Fn(&T, usize) -> bool>;
pub type GridRowMasterFn<T> = Rc<dyn Fn(&T, usize) -> bool>;
pub type GridDetailHeightFn<T> = Rc<dyn Fn(&T, usize) -> f32>;
pub type GridCustomAggFn = Rc<dyn Fn(&[GridCellValue]) -> GridCellValue>;
pub type GridClipboardCellHook = Rc<dyn Fn(&str, &str, &str) -> String>;
pub type GridRowPinFn<T> = Rc<dyn Fn(&T, usize) -> Option<GridRowPin>>;
pub type GridAggEditDistributeFn = Rc<dyn Fn(&[usize], &str, f64, &[f64]) -> Vec<f64>>;

#[derive(Clone, Default)]
pub enum GridAggEditStrategy {
    #[default]
    None,
    Proportional,
    Equal,
    DeltaToFirst,
    Custom(GridAggEditDistributeFn),
}
impl fmt::Debug for GridAggEditStrategy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self { Self::None => "None", Self::Proportional => "Proportional", Self::Equal => "Equal", Self::DeltaToFirst => "DeltaToFirst", Self::Custom(_) => "Custom(..)" })
    }
}

macro_rules! define_default_col_def {
    ($($field:ident : $ty:ty),* $(,)?) => {
        pub struct GridDefaultColDef<T: 'static> { $(pub $field: Option<$ty>,)* }
        impl<T: 'static> Clone for GridDefaultColDef<T> {
            fn clone(&self) -> Self { Self { $($field: self.$field.clone(),)* } }
        }
        impl<T: 'static> Default for GridDefaultColDef<T> {
            fn default() -> Self { Self { $($field: None,)* } }
        }
    };
}
define_default_col_def!(
    width: f32, min_width: f32, max_width: f32, flex: f32, resizable: bool, sortable: bool,
    sorting_order: Vec<Option<GridSortOrder>>, nulls_order: GridNullsOrder, sort_case_sensitive: bool,
    filterable: bool, filter_type: GridFilterType, include_blanks_in_filter: GridBlankFilterPolicy,
    editable: bool, editable_fn: GridEditableFn<T>, wrap_text: bool, auto_height: bool,
    align: GridAlign, cell_data_type: GridCellDataType, enable_cell_change_flash: bool,
    enable_row_group: bool, enable_pivot: bool, enable_value: bool, agg_func: GridAggFunc,
    show_overflow_tooltip: bool, lock_position: GridPin, lock_pinned: bool, suppress_movable: bool,
    validator: GridCellValidator, default_bg: Color,
);

impl<T: 'static> GridDefaultColDef<T> {
    pub fn new() -> Self { Self::default() }
    option_setters!(
        width: f32, min_width: f32, max_width: f32, flex: f32, resizable: bool, sortable: bool,
        nulls_order: GridNullsOrder, sort_case_sensitive: bool, filterable: bool,
        filter_type: GridFilterType, include_blanks_in_filter: GridBlankFilterPolicy,
        editable: bool, wrap_text: bool, auto_height: bool, align: GridAlign,
        cell_data_type: GridCellDataType, enable_cell_change_flash: bool,
        enable_row_group: bool, enable_pivot: bool, enable_value: bool, agg_func: GridAggFunc,
        show_overflow_tooltip: bool, lock_position: GridPin, lock_pinned: bool,
        suppress_movable: bool,
    );
    pub fn sorting_order(mut self, order: impl IntoIterator<Item = Option<GridSortOrder>>) -> Self {
        self.sorting_order = Some(order.into_iter().collect()); self
    }
    pub fn editable_fn(mut self, f: impl Fn(&T, usize) -> bool + 'static) -> Self {
        self.editable_fn = Some(Rc::new(f)); self
    }
    pub fn validator(mut self, f: impl Fn(&str) -> Option<String> + 'static) -> Self {
        self.validator = Some(Rc::new(f)); self
    }
}

/// Custom reusable data-type definition registered via `VirtualDataGrid::data_type_definitions`.
pub struct GridDataTypeDef<T: 'static> {
    pub base_data_type: GridCellDataType,
    pub extends: Option<String>,
    pub align: Option<GridAlign>,
    pub editor: Option<GridCellEditorKind>,
    pub filter_type: Option<GridFilterType>,
    pub value_formatter: Option<GridValueFormatter<T>>,
    pub value_parser: Option<GridValueParser>,
}

impl<T: 'static> Clone for GridDataTypeDef<T> {
    fn clone(&self) -> Self {
        Self {
            base_data_type: self.base_data_type.clone(),
            extends: self.extends.clone(),
            align: self.align,
            editor: self.editor,
            filter_type: self.filter_type,
            value_formatter: self.value_formatter.clone(),
            value_parser: self.value_parser.clone(),
        }
    }
}

impl<T: 'static> Default for GridDataTypeDef<T> {
    fn default() -> Self {
        Self {
            base_data_type: GridCellDataType::Text,
            extends: None,
            align: None,
            editor: None,
            filter_type: None,
            value_formatter: None,
            value_parser: None,
        }
    }
}

impl<T: 'static> GridDataTypeDef<T> {
    pub fn new(base_data_type: GridCellDataType) -> Self {
        Self { base_data_type, ..Self::default() }
    }
    pub fn extends(mut self, parent: impl Into<String>) -> Self {
        self.extends = Some(parent.into()); self
    }
    option_setters!(align: GridAlign, editor: GridCellEditorKind, filter_type: GridFilterType);
    pub fn value_formatter(mut self, f: impl Fn(&GridCellValue, &T, usize) -> String + 'static) -> Self {
        self.value_formatter = Some(Rc::new(f)); self
    }
    pub fn value_parser(mut self, f: impl Fn(&str) -> Result<GridCellValue, String> + 'static) -> Self {
        self.value_parser = Some(Rc::new(f)); self
    }
}

pub fn default_parse_value(data_type: &GridCellDataType, raw: &str) -> Result<GridCellValue, String> {
    let t = raw.trim();
    if t.is_empty() { return Ok(GridCellValue::Blank); }
    match data_type {
        GridCellDataType::Number => t.replace([',', ' '], "").parse::<f64>().ok()
            .filter(|v| v.is_finite()).map(GridCellValue::Number).ok_or_else(|| format!("invalid number: {raw}")),
        GridCellDataType::Boolean => match t.to_ascii_lowercase().as_str() {
            "true" | "1" | "yes" | "on" => Ok(GridCellValue::Bool(true)),
            "false" | "0" | "no" | "off" => Ok(GridCellValue::Bool(false)),
            _ => Err(format!("invalid boolean: {raw}")),
        },
        GridCellDataType::Date => parse_iso_date(t)
            .map(|(y, m, d)| GridCellValue::Date(format!("{y:04}-{m:02}-{d:02}")))
            .ok_or_else(|| format!("invalid date (expected YYYY-MM-DD): {raw}")),
        GridCellDataType::Object => Ok(GridCellValue::Object(raw.to_owned())),
        GridCellDataType::Auto | GridCellDataType::Text | GridCellDataType::Custom(_) => Ok(GridCellValue::Text(raw.to_owned())),
    }
}
