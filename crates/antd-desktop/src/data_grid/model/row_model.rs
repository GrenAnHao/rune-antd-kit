//! Display row projection, typed filter conditions, Schwartzian columnar sorting, and cache.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet, hash_map::DefaultHasher};
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use rune::El;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::SelectionMode;
use antd_primitives::store::WidgetStore;

use crate::data_grid::model::column::GridColumn;
use crate::data_grid::model::row_group::project_grouped;
use crate::data_grid::model::tree_model::GridTreeFilterMode;
use crate::data_grid::model::value::{GridBlankFilterPolicy, GridCellValue, GridFilterType, GridNullsOrder, parse_iso_date};
use crate::data_grid::query::filter_expr::{AdvancedFilterExpr, GridMultiFilter};
use crate::data_grid::view::row_group_panel::{GridGrandTotalPosition, GridTotalRowPosition};
use crate::data_grid::{GridShared, GridSortOrder, GridSortState, GridStoreState};

pub use crate::data_grid::model::rows::GridRows;

pub type GridRowKeyFn = Rc<dyn Fn(usize) -> String>;
pub type GridTreeParentFn<T> = Rc<dyn Fn(&T, usize) -> Option<(usize, bool)>>;
pub type GridDetailRenderFn<T> = Rc<dyn Fn(&T, usize, &UiCtx) -> El>;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GridSelectionUpdate { pub selected_indices: Vec<usize>, pub active_cell: Option<(usize, usize)> }

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GridFilterCondition {
    #[default] None,
    Set(Vec<String>),
    Contains(String), NotContains(String), Prefix(String), EndsWith(String), Equals(String), NotEquals(String),
    IsBlank, IsNotBlank,
    NumGt(String), NumGe(String), NumLt(String), NumLe(String), NumEq(String), NumNe(String), NumRange(String),
    DateEq(String), DateNe(String), DateBefore(String), DateAfter(String), DateRange(String),
}

impl GridFilterCondition {
    pub fn is_empty(&self) -> bool {
        match self {
            Self::None => true,
            Self::IsBlank | Self::IsNotBlank => false,
            Self::Set(v) => v.is_empty(),
            Self::Contains(s) | Self::NotContains(s) | Self::Prefix(s) | Self::EndsWith(s) | Self::Equals(s)
            | Self::NotEquals(s) | Self::NumGt(s) | Self::NumGe(s) | Self::NumLt(s) | Self::NumLe(s)
            | Self::NumEq(s) | Self::NumNe(s) | Self::NumRange(s) | Self::DateEq(s) | Self::DateNe(s)
            | Self::DateBefore(s) | Self::DateAfter(s) | Self::DateRange(s) => s.trim().is_empty(),
        }
    }

    pub fn parse_floating_for_type(raw: &str, ft: GridFilterType) -> Self {
        let s = raw.trim();
        if s.is_empty() { return Self::None; }
        let lower = s.to_ascii_lowercase();
        if matches!(lower.as_str(), "=blank" | "is:blank") { return Self::IsBlank; }
        if matches!(lower.as_str(), "!=blank" | "is:notblank") { return Self::IsNotBlank; }
        let (is_date, is_num) = (ft == GridFilterType::Date, ft == GridFilterType::Number);
        if let Some(r) = s.strip_prefix("!~") { return Self::NotContains(r.trim().to_owned()); }
        if let Some(r) = s.strip_prefix("!=") {
            let r = r.trim();
            return if is_date { Self::DateNe(r.to_owned()) } else if is_num { Self::NumNe(r.to_owned()) } else { Self::NotEquals(r.to_owned()) };
        }
        for (pfx, df, nf) in [
            (">=", (|r: &str| Self::DateRange(format!("{r}.."))) as fn(&str) -> Self, (|r: &str| Self::NumGe(r.to_owned())) as fn(&str) -> Self),
            (">", |r| Self::DateAfter(r.to_owned()), |r| Self::NumGt(r.to_owned())),
            ("<=", |r| Self::DateRange(format!("..{r}")), |r| Self::NumLe(r.to_owned())),
            ("<", |r| Self::DateBefore(r.to_owned()), |r| Self::NumLt(r.to_owned())),
        ] {
            if let Some(r) = s.strip_prefix(pfx) { let r = r.trim(); return if is_date { df(r) } else { nf(r) }; }
        }
        if let Some(r) = s.strip_prefix('=') {
            let r = r.trim();
            return if is_date { Self::DateEq(r.to_owned()) } else if is_num { Self::NumEq(r.to_owned()) } else { Self::Equals(r.to_owned()) };
        }
        if let Some((lo, hi)) = s.split_once("..") {
            let (lo, hi) = (lo.trim(), hi.trim());
            return if is_date || (!lo.is_empty() && parse_iso_date(lo).is_some()) || (!hi.is_empty() && parse_iso_date(hi).is_some()) {
                Self::DateRange(format!("{lo}..{hi}"))
            } else { Self::NumRange(format!("{lo}..{hi}")) };
        }
        if let Some(r) = s.strip_prefix('^') { return Self::Prefix(r.trim().to_owned()); }
        if let Some(r) = s.strip_prefix('$') { return Self::EndsWith(r.trim().to_owned()); }
        if is_date && parse_iso_date(s).is_some() { return Self::DateEq(s.to_owned()); }
        Self::Contains(s.to_owned())
    }

    pub fn parse_floating(raw: &str, numeric_col: bool) -> Self {
        Self::parse_floating_for_type(raw, if numeric_col { GridFilterType::Number } else { GridFilterType::Text })
    }

    pub fn matches(&self, text: &str, numeric: Option<f64>) -> bool {
        let raw = if text.trim().is_empty() && numeric.is_none() { GridCellValue::Blank }
            else if let Some(n) = numeric { GridCellValue::Number(n) } else { GridCellValue::Text(text.to_owned()) };
        self.matches_with_policy(&raw, text, numeric, GridBlankFilterPolicy::Exclude)
    }

    pub fn matches_with_policy(&self, raw: &GridCellValue, text: &str, numeric: Option<f64>, blank_policy: GridBlankFilterPolicy) -> bool {
        let is_blank = raw.is_blank() && text.trim().is_empty();
        let num_op = |rhs: &str, f: fn(f64, f64) -> bool| rhs.parse::<f64>().ok().is_some_and(|r| numeric.is_some_and(|n| f(n, r)));
        let date_op = |rhs: &str, f: fn((i32, u8, u8), (i32, u8, u8)) -> bool| {
            parse_iso_date(rhs).is_some_and(|r| raw.as_date().or_else(|| parse_iso_date(text)).is_some_and(|d| f(d, r)))
        };
        match self {
            Self::None => true,
            Self::IsBlank => is_blank,
            Self::IsNotBlank => !is_blank,
            Self::Set(vals) if is_blank && !vals.is_empty() => vals.iter().any(String::is_empty),
            _ if is_blank => blank_policy == GridBlankFilterPolicy::Include,
            Self::Set(vals) => vals.is_empty() || vals.iter().any(|v| v == text),
            Self::Contains(p) => contains_ascii_ci(text, p),
            Self::NotContains(p) => !contains_ascii_ci(text, p),
            Self::Prefix(p) => starts_with_ascii_ci(text, p),
            Self::EndsWith(p) => ends_with_ascii_ci(text, p),
            Self::Equals(p) => eq_ascii_ci(text, p),
            Self::NotEquals(p) => !eq_ascii_ci(text, p),
            Self::NumGt(r) => num_op(r, |a, b| a > b),
            Self::NumGe(r) => num_op(r, |a, b| a >= b),
            Self::NumLt(r) => num_op(r, |a, b| a < b),
            Self::NumLe(r) => num_op(r, |a, b| a <= b),
            Self::NumEq(r) => num_op(r, |a, b| (a - b).abs() < 1e-6),
            Self::NumNe(r) => num_op(r, |a, b| (a - b).abs() >= 1e-6),
            Self::NumRange(r) => range_match(r, |s| s.parse::<f64>().ok(), numeric),
            Self::DateEq(r) => date_op(r, |a, b| a == b),
            Self::DateNe(r) => date_op(r, |a, b| a != b),
            Self::DateBefore(r) => date_op(r, |a, b| a < b),
            Self::DateAfter(r) => date_op(r, |a, b| a > b),
            Self::DateRange(r) => range_match(r, parse_iso_date, raw.as_date().or_else(|| parse_iso_date(text))),
        }
    }
}

fn range_match<T: PartialOrd>(r: &str, parse: fn(&str) -> Option<T>, val: Option<T>) -> bool {
    let Some((lo, hi)) = r.split_once("..") else { return false };
    let parse_b = |s: &str| { let t = s.trim(); if t.is_empty() { Ok(None) } else { parse(t).map(Some).ok_or(()) } };
    let (Ok(lo), Ok(hi)) = (parse_b(lo), parse_b(hi)) else { return false };
    val.is_some_and(|v| lo.is_none_or(|l| v >= l) && hi.is_none_or(|h| v <= h))
}

fn eq_ascii_ci(a: &str, b: &str) -> bool {
    if a.is_ascii() && b.is_ascii() { a.eq_ignore_ascii_case(b) } else { a.to_lowercase() == b.to_lowercase() }
}
pub(crate) fn ends_with_ascii_ci(hay: &str, suffix: &str) -> bool {
    if hay.is_ascii() && suffix.is_ascii() {
        hay.len() >= suffix.len() && hay.as_bytes()[hay.len() - suffix.len()..].eq_ignore_ascii_case(suffix.as_bytes())
    } else { hay.to_lowercase().ends_with(&suffix.to_lowercase()) }
}
pub(crate) fn starts_with_ascii_ci(hay: &str, prefix: &str) -> bool {
    if hay.is_ascii() && prefix.is_ascii() {
        hay.len() >= prefix.len() && hay.as_bytes()[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes())
    } else { hay.to_lowercase().starts_with(&prefix.to_lowercase()) }
}
pub(crate) fn contains_ascii_ci(hay: &str, needle: &str) -> bool {
    if needle.is_empty() { return true; }
    if hay.is_ascii() && needle.is_ascii() {
        let (h, n) = (hay.as_bytes(), needle.as_bytes());
        if n.len() > h.len() { return false; }
        let (last, first) = (h.len() - n.len(), n[0].to_ascii_lowercase());
        for i in 0..=last {
            if h[i].to_ascii_lowercase() == first && h[i + 1..i + n.len()].iter().zip(&n[1..]).all(|(a, b)| a.to_ascii_lowercase() == b.to_ascii_lowercase()) {
                return true;
            }
        }
        return false;
    }
    hay.to_lowercase().contains(&needle.to_lowercase())
}
pub(crate) fn format_number(v: f64, int_eps: f64, decimals: usize) -> String {
    if !v.is_finite() { String::new() }
    else if v.abs() <= 1e15 && (v - v.round()).abs() < int_eps { format!("{}", v.round() as i64) }
    else if v.abs() > 1e15 { format!("{v}") }
    else { format!("{v:.decimals$}") }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GridAggFunc { #[default] Count, Sum, Avg, Min, Max, First, Last, Custom(String) }
impl GridAggFunc {
    pub fn compute(&self, v: &[f64]) -> Option<f64> {
        match self {
            Self::Count => Some(v.len() as f64),
            Self::Sum => (!v.is_empty()).then(|| v.iter().sum()),
            Self::Avg => (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64),
            Self::Min => v.iter().copied().reduce(f64::min),
            Self::Max => v.iter().copied().reduce(f64::max),
            Self::First => v.first().copied(),
            Self::Last => v.last().copied(),
            Self::Custom(_) => None,
        }
    }
    pub fn name(&self) -> &str {
        match self {
            Self::Count => "count", Self::Sum => "sum", Self::Avg => "avg", Self::Min => "min",
            Self::Max => "max", Self::First => "first", Self::Last => "last", Self::Custom(n) => n,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct GridAggregation { pub column_id: String, pub func: GridAggFunc }
impl GridAggregation { pub fn new(column_id: impl Into<String>, func: GridAggFunc) -> Self { Self { column_id: column_id.into(), func } } }

#[derive(Clone, Debug, Default)]
pub struct GridGroupConfig {
    pub columns: Vec<String>, pub aggregations: Vec<GridAggregation>, pub group_row_height: Option<f32>,
    pub display_type: crate::data_grid::view::row_group_panel::GridGroupDisplayType,
    pub group_total_row: GridTotalRowPosition,
}
impl GridGroupConfig {
    pub fn new(columns: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self { columns: columns.into_iter().map(Into::into).collect(), ..Self::default() }
    }
    pub fn aggregations(mut self, aggs: impl IntoIterator<Item = GridAggregation>) -> Self { self.aggregations = aggs.into_iter().collect(); self }
    pub fn group_row_height(mut self, h: f32) -> Self { if h.is_finite() && h >= 20.0 { self.group_row_height = Some(h); } self }
    pub fn display_type(mut self, dt: crate::data_grid::view::row_group_panel::GridGroupDisplayType) -> Self { self.display_type = dt; self }
    pub fn group_total_row(mut self, pos: GridTotalRowPosition) -> Self { self.group_total_row = pos; self }
}

#[derive(Clone, Debug)]
pub struct GroupRowData { pub group_key: String, pub group_label: String, pub depth: u32, pub expanded: bool, pub child_count: usize, pub agg_values: HashMap<String, String> }
#[derive(Clone, Debug)]
pub struct GroupFooterData { pub group_key: String, pub group_label: String, pub depth: u32, pub agg_values: HashMap<String, String> }

#[derive(Clone, Debug)]
pub enum DisplayRowNode {
    Data { orig_idx: usize, depth: u32, has_children: bool, expanded: bool, tree_parent: Option<usize> },
    Group(Box<GroupRowData>),
    Detail { orig_idx: usize, height: f32 },
    GroupFooter(Box<GroupFooterData>),
    GrandTotal(Box<HashMap<String, String>>),
    FullWidth { orig_idx: usize },
}
#[derive(Clone, Copy, Debug)]
pub enum DisplayRowRef<'a> {
    Data { orig_idx: usize, depth: u32, has_children: bool, expanded: bool, tree_parent: Option<usize> },
    Group(&'a GroupRowData), Detail { orig_idx: usize, height: f32 }, GroupFooter(&'a GroupFooterData),
    GrandTotal(&'a HashMap<String, String>), FullWidth { orig_idx: usize },
}
#[derive(Clone, Debug)]
pub enum ProjectedBacking { Identity { len: usize }, FlatIndices(Rc<[usize]>), Nodes(Rc<Vec<DisplayRowNode>>) }
#[derive(Clone, Debug)]
pub struct ProjectedRows { pub hash: u64, pub backing: ProjectedBacking, pub data_row_count: usize, pub data_ordinals: Option<Rc<[usize]>>, pub filtered_orig: Option<Rc<Vec<usize>>> }

impl ProjectedRows {
    pub fn identity(hash: u64, len: usize) -> Self { Self { hash, backing: ProjectedBacking::Identity { len }, data_row_count: len, data_ordinals: None, filtered_orig: None } }
    pub fn flat_indices(hash: u64, idx: Vec<usize>) -> Self { let len = idx.len(); Self { hash, backing: ProjectedBacking::FlatIndices(Rc::from(idx)), data_row_count: len, data_ordinals: None, filtered_orig: None } }
    pub fn from_nodes(hash: u64, nodes: Vec<DisplayRowNode>, filtered_orig: Option<Rc<Vec<usize>>>) -> Self {
        let mut data_row_count = 0usize;
        let mut has_non_data = false;
        for n in &nodes {
            if matches!(n, DisplayRowNode::Data { .. }) { data_row_count += 1; } else { has_non_data = true; }
        }
        let data_ordinals = has_non_data.then(|| {
            let mut ord = Vec::with_capacity(nodes.len());
            let mut seen = 0usize;
            for n in &nodes {
                ord.push(seen);
                if matches!(n, DisplayRowNode::Data { .. }) { seen += 1; }
            }
            Rc::from(ord)
        });
        Self { hash, backing: ProjectedBacking::Nodes(Rc::new(nodes)), data_row_count, data_ordinals, filtered_orig }
    }
    #[inline] pub fn data_row_ordinal(&self, display_idx: usize) -> usize {
        self.data_ordinals.as_ref().and_then(|v| v.get(display_idx).copied()).unwrap_or(display_idx)
    }
    #[inline] pub fn data_rows_before(&self, idx: usize) -> usize {
        match &self.backing {
            ProjectedBacking::Identity { len } => idx.min(*len),
            ProjectedBacking::FlatIndices(v) => idx.min(v.len()),
            ProjectedBacking::Nodes(n) => {
                let clamped = idx.min(n.len());
                if let Some(ord) = &self.data_ordinals {
                    if clamped < ord.len() { ord[clamped] } else { self.data_row_count }
                } else {
                    clamped
                }
            }
        }
    }
    #[inline] pub fn len(&self) -> usize { match &self.backing { ProjectedBacking::Identity { len } => *len, ProjectedBacking::FlatIndices(i) => i.len(), ProjectedBacking::Nodes(n) => n.len() } }
    #[inline] pub fn is_empty(&self) -> bool { self.len() == 0 }
    #[inline] pub fn data_row_count(&self) -> usize { self.data_row_count }
    #[inline] pub fn is_data_row(&self, idx: usize) -> bool {
        match &self.backing { ProjectedBacking::Identity { len } => idx < *len, ProjectedBacking::FlatIndices(i) => idx < i.len(), ProjectedBacking::Nodes(n) => matches!(n.get(idx), Some(DisplayRowNode::Data { .. })) }
    }
    #[inline] pub fn data_orig_index(&self, idx: usize) -> Option<usize> {
        match &self.backing {
            ProjectedBacking::Identity { len } => (idx < *len).then_some(idx),
            ProjectedBacking::FlatIndices(i) => i.get(idx).copied(),
            ProjectedBacking::Nodes(n) => match n.get(idx)? { DisplayRowNode::Data { orig_idx, .. } => Some(*orig_idx), _ => None },
        }
    }
    #[inline] pub fn orig_index(&self, idx: usize) -> Option<usize> {
        match &self.backing {
            ProjectedBacking::Identity { len } => (idx < *len).then_some(idx),
            ProjectedBacking::FlatIndices(i) => i.get(idx).copied(),
            ProjectedBacking::Nodes(n) => match n.get(idx)? {
                DisplayRowNode::Data { orig_idx, .. } | DisplayRowNode::Detail { orig_idx, .. } | DisplayRowNode::FullWidth { orig_idx } => Some(*orig_idx),
                _ => None,
            },
        }
    }
    #[inline] pub fn node_at(&self, idx: usize) -> Option<DisplayRowRef<'_>> {
        match &self.backing {
            ProjectedBacking::Identity { len } => (idx < *len).then_some(DisplayRowRef::Data { orig_idx: idx, depth: 0, has_children: false, expanded: false, tree_parent: None }),
            ProjectedBacking::FlatIndices(i) => i.get(idx).copied().map(|orig_idx| DisplayRowRef::Data { orig_idx, depth: 0, has_children: false, expanded: false, tree_parent: None }),
            ProjectedBacking::Nodes(nodes) => nodes.get(idx).map(|n| match n {
                DisplayRowNode::Data { orig_idx, depth, has_children, expanded, tree_parent } => DisplayRowRef::Data { orig_idx: *orig_idx, depth: *depth, has_children: *has_children, expanded: *expanded, tree_parent: *tree_parent },
                DisplayRowNode::Group(g) => DisplayRowRef::Group(g),
                DisplayRowNode::Detail { orig_idx, height } => DisplayRowRef::Detail { orig_idx: *orig_idx, height: *height },
                DisplayRowNode::GroupFooter(f) => DisplayRowRef::GroupFooter(f),
                DisplayRowNode::GrandTotal(t) => DisplayRowRef::GrandTotal(t),
                DisplayRowNode::FullWidth { orig_idx } => DisplayRowRef::FullWidth { orig_idx: *orig_idx },
            }),
        }
    }
    #[inline] pub fn last_data_row(&self) -> Option<usize> {
        match &self.backing { ProjectedBacking::Identity { len } => len.checked_sub(1), ProjectedBacking::FlatIndices(i) => i.len().checked_sub(1), ProjectedBacking::Nodes(n) => n.iter().rposition(|x| matches!(x, DisplayRowNode::Data { .. })) }
    }
    pub fn for_each_data_orig(&self, mut f: impl FnMut(usize)) {
        match &self.backing {
            ProjectedBacking::Identity { len } => { for i in 0..*len { f(i); } }
            ProjectedBacking::FlatIndices(i) => { for &x in i.iter() { f(x); } }
            ProjectedBacking::Nodes(n) => { for node in n.iter() { if let DisplayRowNode::Data { orig_idx, .. } = *node { f(orig_idx); } } }
        }
    }
    pub fn for_each_source_orig(&self, mut f: impl FnMut(usize)) {
        if let Some(o) = &self.filtered_orig { for &i in o.iter() { f(i); } } else { self.for_each_data_orig(f); }
    }
    pub fn collect_data_orig(&self) -> Vec<usize> { let mut out = Vec::with_capacity(self.data_row_count); self.for_each_data_orig(|i| out.push(i)); out }
    pub fn to_owned_nodes(&self) -> Vec<DisplayRowNode> {
        match &self.backing {
            ProjectedBacking::Identity { len } => (0..*len).map(|orig_idx| DisplayRowNode::Data { orig_idx, depth: 0, has_children: false, expanded: false, tree_parent: None }).collect(),
            ProjectedBacking::FlatIndices(i) => i.iter().map(|&orig_idx| DisplayRowNode::Data { orig_idx, depth: 0, has_children: false, expanded: false, tree_parent: None }).collect(),
            ProjectedBacking::Nodes(n) => (**n).clone(),
        }
    }
    pub fn has_variable_rows(&self, row_h: f32, group_h: f32) -> bool {
        match &self.backing {
            ProjectedBacking::Nodes(n) => n.iter().any(|x| match x {
                DisplayRowNode::Group(_) => (group_h - row_h).abs() > 0.5,
                DisplayRowNode::Detail { height, .. } => (*height - row_h).abs() > 0.5,
                _ => false,
            }),
            _ => false,
        }
    }
    pub fn slice(&self, start: usize, end: usize, hash: u64) -> Self {
        let (s, e) = (start.min(self.len()), end.min(self.len()).max(start.min(self.len())));
        match &self.backing {
            ProjectedBacking::Identity { .. } => { let v: Vec<usize> = (s..e).collect(); Self { hash, data_row_count: v.len(), backing: ProjectedBacking::FlatIndices(Rc::from(v)), data_ordinals: None, filtered_orig: self.filtered_orig.clone() } }
            ProjectedBacking::FlatIndices(idx) => { let v = idx[s..e].to_vec(); Self { hash, data_row_count: v.len(), backing: ProjectedBacking::FlatIndices(Rc::from(v)), data_ordinals: None, filtered_orig: self.filtered_orig.clone() } }
            ProjectedBacking::Nodes(n) => Self::from_nodes(hash, n[s..e].to_vec(), self.filtered_orig.clone()),
        }
    }
}

fn hash_sorted_map<V: Hash>(h: &mut DefaultHasher, map: &HashMap<String, V>, keep: impl Fn(&V) -> bool) {
    let mut keys: Vec<_> = map.iter().filter(|(_, v)| keep(v)).map(|(k, _)| k).collect();
    keys.sort();
    for k in keys { k.hash(h); map[k].hash(h); }
}
fn hash_sorted_set(h: &mut DefaultHasher, set: &HashSet<String>) {
    let mut v: Vec<_> = set.iter().collect(); v.sort(); v.hash(h);
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn compute_projection_hash(
    rows_hash: u64, sorts: &[GridSortState], filters: &HashMap<String, Vec<String>>,
    floating_filters: &HashMap<String, String>, multi_filters: &HashMap<String, GridMultiFilter>,
    advanced_filter: &str, quick_filter: &str, group_cols: &[String],
    expanded_groups: &HashSet<String>, expanded_tree: &HashSet<String>,
    collapsed_tree: &HashSet<String>, expanded_detail: &HashSet<String>, external_filter_active: bool,
) -> u64 {
    let mut h = DefaultHasher::new();
    (rows_hash, external_filter_active, sorts, advanced_filter.trim(), quick_filter.trim().to_lowercase(), group_cols).hash(&mut h);
    hash_sorted_map(&mut h, filters, |v| !v.is_empty());
    hash_sorted_map(&mut h, floating_filters, |v| !v.trim().is_empty());
    hash_sorted_map(&mut h, multi_filters, |g| !g.conditions.is_empty());
    hash_sorted_set(&mut h, expanded_groups);
    hash_sorted_set(&mut h, expanded_tree);
    hash_sorted_set(&mut h, collapsed_tree);
    hash_sorted_set(&mut h, expanded_detail);
    h.finish()
}

enum EffectiveSorter<'a, T: 'static> { Custom(&'a crate::data_grid::GridSorter<T>), Numeric, Text }

enum SortKey { Blank, Num(f64), Bool(bool), Date((i32, u8, u8)), Text(String) }
impl SortKey {
    fn from_value(v: GridCellValue, case_sensitive: bool) -> Self {
        if v.is_blank() { return Self::Blank; }
        match v {
            GridCellValue::Blank => Self::Blank,
            GridCellValue::Number(n) => Self::Num(n),
            GridCellValue::Bool(b) => Self::Bool(b),
            GridCellValue::Date(s) => match parse_iso_date(&s) { Some(d) => Self::Date(d), None => Self::Text(if case_sensitive { s } else { s.to_lowercase() }) },
            _ => { let s = v.as_text(); Self::Text(if case_sensitive { s } else { s.to_lowercase() }) }
        }
    }
    fn cmp_key(&self, other: &Self, order: GridSortOrder, nulls: GridNullsOrder) -> Ordering {
        match (matches!(self, Self::Blank), matches!(other, Self::Blank)) {
            (true, true) => return Ordering::Equal,
            (true, false) => return if nulls == GridNullsOrder::First { Ordering::Less } else { Ordering::Greater },
            (false, true) => return if nulls == GridNullsOrder::First { Ordering::Greater } else { Ordering::Less },
            (false, false) => {}
        }
        let raw = match (self, other) {
            (Self::Num(a), Self::Num(b)) => a.total_cmp(b),
            (Self::Bool(a), Self::Bool(b)) => a.cmp(b),
            (Self::Date(a), Self::Date(b)) => a.cmp(b),
            (Self::Text(a), Self::Text(b)) => a.cmp(b),
            _ => Ordering::Equal,
        };
        order.apply(raw)
    }
}

fn sort_schwartzian<T: 'static>(
    indices: &mut Vec<usize>,
    rows: &GridRows<T>,
    active_sorts: &[(&GridColumn<T>, GridSortOrder, EffectiveSorter<'_, T>)],
) {
    if active_sorts.is_empty() || indices.len() <= 1 { return; }
    // Fall back to direct comparator only when a custom sorter closure is present.
    if active_sorts.iter().any(|(_, _, eff)| matches!(eff, EffectiveSorter::Custom(_))) {
        let compare_pair = |ia: usize, a: &T, ib: usize, b: &T| {
            for (col, dir, cmp) in active_sorts {
                let ord = match cmp {
                    EffectiveSorter::Custom(f) => dir.apply(f(a, b)),
                    _ => col.extract_raw_value(a, ia).compare_for_sort(&col.extract_raw_value(b, ib), *dir, col.nulls_order, col.sort_case_sensitive),
                };
                if ord != Ordering::Equal { return ord; }
            }
            Ordering::Equal
        };
        match rows {
            GridRows::Vec(v) => indices.sort_by(|&a, &b| compare_pair(a, &v[a], b, &v[b])),
            GridRows::Slice(s) => indices.sort_by(|&a, &b| compare_pair(a, &s[a], b, &s[b])),
            GridRows::Mutable(m) => m.with_slice(|v| indices.sort_by(|&a, &b| compare_pair(a, &v[a], b, &v[b]))),
            GridRows::Lazy { get, .. } => {
                let mut pairs: Vec<(usize, T)> = indices.iter().map(|&i| (i, get(i))).collect();
                pairs.sort_by(|a, b| compare_pair(a.0, &a.1, b.0, &b.1));
                for (slot, (i, _)) in indices.iter_mut().zip(pairs) { *slot = i; }
            }
            _ => indices.sort_by(|&a, &b| rows.with_row(a, |ra| rows.with_row(b, |rb| compare_pair(a, ra, b, rb))).flatten().unwrap_or(Ordering::Equal)),
        }
        return;
    }

    // Fast path: single-column numeric sort extracts compact (usize, f64) pairs and partitions blanks in O(N).
    if active_sorts.len() == 1 && let (col, dir, EffectiveSorter::Numeric) = active_sorts[0] {
        let (mut non_null, mut nulls): (Vec<(usize, f64)>, Vec<usize>) = (Vec::with_capacity(indices.len()), Vec::new());
        let mut push_one = |orig: usize, item: &T| {
            match col.extract_raw_value(item, orig).as_number() {
                Some(n) if n.is_finite() => non_null.push((orig, n)),
                _ => nulls.push(orig),
            }
        };
        match rows {
            GridRows::Vec(v) => { for &i in indices.iter() { push_one(i, &v[i]); } }
            GridRows::Slice(s) => { for &i in indices.iter() { push_one(i, &s[i]); } }
            GridRows::Mutable(m) => m.with_slice(|v| { for &i in indices.iter() { push_one(i, &v[i]); } }),
            _ => {
                for &i in indices.iter() {
                    match rows.with_row(i, |it| col.extract_raw_value(it, i).as_number()).flatten() {
                        Some(n) if n.is_finite() => non_null.push((i, n)),
                        _ => nulls.push(i),
                    }
                }
            }
        }
        non_null.sort_by(|a, b| dir.apply(a.1.total_cmp(&b.1)));
        indices.clear();
        if col.nulls_order == GridNullsOrder::First { indices.extend(nulls); indices.extend(non_null.into_iter().map(|(i, _)| i)); }
        else { indices.extend(non_null.into_iter().map(|(i, _)| i)); indices.extend(nulls); }
        return;
    }

    // General Schwartzian columnar path: extract each sort column once in O(N), then sort index order.
    let n = indices.len();
    let cols_keys: Vec<Vec<SortKey>> = active_sorts.iter().map(|(col, _, _)| {
        let mut col_vec = Vec::with_capacity(n);
        match rows {
            GridRows::Vec(v) => { for &i in indices.iter() { col_vec.push(SortKey::from_value(col.extract_raw_value(&v[i], i), col.sort_case_sensitive)); } }
            GridRows::Slice(s) => { for &i in indices.iter() { col_vec.push(SortKey::from_value(col.extract_raw_value(&s[i], i), col.sort_case_sensitive)); } }
            GridRows::Mutable(m) => m.with_slice(|v| { for &i in indices.iter() { col_vec.push(SortKey::from_value(col.extract_raw_value(&v[i], i), col.sort_case_sensitive)); } }),
            _ => { for &i in indices.iter() { col_vec.push(rows.with_row(i, |it| SortKey::from_value(col.extract_raw_value(it, i), col.sort_case_sensitive)).unwrap_or(SortKey::Blank)); } }
        }
        col_vec
    }).collect();
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| {
        for (si, (col, dir, _)) in active_sorts.iter().enumerate() {
            let ord = cols_keys[si][a].cmp_key(&cols_keys[si][b], *dir, col.nulls_order);
            if ord != Ordering::Equal { return ord; }
        }
        Ordering::Equal
    });
    let orig_snapshot = std::mem::replace(indices, Vec::with_capacity(n));
    for pos in order { indices.push(orig_snapshot[pos]); }
}

fn collect_filtered<T: 'static>(rows: &GridRows<T>, filter: bool, mut matches_row: impl FnMut(usize, &T) -> bool) -> Vec<usize> {
    if !filter { return (0..rows.len()).collect(); }
    match rows {
        GridRows::Vec(v) => v.iter().enumerate().filter_map(|(i, r)| matches_row(i, r).then_some(i)).collect(),
        GridRows::Slice(s) => s.iter().enumerate().filter_map(|(i, r)| matches_row(i, r).then_some(i)).collect(),
        GridRows::Mutable(m) => m.with_slice(|s| s.iter().enumerate().filter_map(|(i, r)| matches_row(i, r).then_some(i)).collect()),
        _ => (0..rows.len()).filter(|&i| rows.with_row(i, |r| matches_row(i, r)).unwrap_or(false)).collect(),
    }
}

#[allow(clippy::too_many_arguments)]
pub(in crate::data_grid) fn resolve_projection<T: 'static>(
    store: &WidgetStore, scope: &str, grid_key: &str, proj_hash: u64,
    rows: &GridRows<T>, state: &GridStoreState, shared: &GridShared<T>,
) -> ProjectedRows {
    if let Some(cached) = &state.cached_projection && cached.hash == proj_hash { return cached.clone(); }
    let columns = &shared.columns;
    let active_sorts: Vec<_> = state.sorts.iter().filter_map(|s| {
        let col = &columns.iter().find(|c| c.def.id == s.column_id)?.def;
        let eff = if let Some(cmp) = col.sorter.as_ref() { EffectiveSorter::Custom(cmp) }
            else if col.sortable && col.numeric { EffectiveSorter::Numeric }
            else if col.sortable { EffectiveSorter::Text }
            else { return None; };
        Some((col, s.order, eff))
    }).collect();
    let active_filters: Vec<_> = columns.iter().filter_map(|c| state.filters.get(&c.def.id).filter(|v| !v.is_empty()).map(|v| (&c.def, v))).collect();
    let floating: Vec<_> = columns.iter().filter_map(|c| {
        let cond = GridFilterCondition::parse_floating_for_type(state.floating_filters.get(&c.def.id)?, c.def.effective_filter_type());
        (!cond.is_empty()).then_some((&c.def, cond))
    }).collect();
    let multi_filters: Vec<_> = columns.iter().filter_map(|c| state.multi_filters.get(&c.def.id).filter(|g| !g.conditions.is_empty()).map(|g| (&c.def, g))).collect();
    let advanced = AdvancedFilterExpr::parse(&state.advanced_filter).ok().flatten();
    let quick = state.quick_filter.trim().to_lowercase();
    let quick_terms: Vec<&str> = quick.split_whitespace().collect();
    let external_active = shared.is_external_filter_present.as_ref().is_some_and(|f| f());
    let has_tree = shared.tree_parent.is_some();
    let live_pivot = state.pivot_mode && !shared.is_infinite && (!state.pivot_columns.is_empty() || !shared.effective_group_columns.is_empty());
    let has_group = !shared.effective_group_columns.is_empty() && !live_pivot;
    let has_detail = shared.detail_render.is_some();
    let quick_guard = (!quick_terms.is_empty() && !shared.include_hidden_columns_in_quick_filter && shared.get_quick_filter_text.is_none() && shared.search_cache_key != 0).then(|| {
        let mut cache = shared.search_cache.borrow_mut();
        let ok = crate::data_grid::query::search_cache::ensure_lower_for_shared(shared, &mut cache);
        (cache, ok)
    });
    let quick_cached = quick_guard.as_ref().and_then(|(c, ok)| ok.then_some(&**c));
    let has_pin_filter = shared.is_row_pinned.is_some() || !state.pinned_data_rows.is_empty();

    let matches_row = |i: usize, item: &T| -> bool {
        if has_pin_filter {
            let rid = shared.row_key_at(i, Some(item)).unwrap_or_default();
            if state.pinned_data_rows.contains_key(&rid) || shared.is_row_pinned.as_ref().is_some_and(|f| f(item, i).is_some()) { return false; }
        }
        if external_active && shared.does_external_filter_pass.as_ref().is_some_and(|p| !p(item, i)) { return false; }
        for (col, sel) in &active_filters {
            let ok = if let Some(pred) = &col.on_filter { sel.iter().any(|v| pred(item, v)) } else { let k = col.extract_key(item, i); sel.iter().any(|v| *v == k) };
            if !ok { return false; }
        }
        for (col, cond) in &floating {
            let (raw, txt) = (col.extract_raw_value(item, i), col.extract_display_text(item, i));
            if !cond.matches_with_policy(&raw, &txt, col.extract_numeric_with_text(item, i, &txt), col.include_blanks_in_filter) { return false; }
        }
        for (col, grp) in &multi_filters {
            let (raw, txt) = (col.extract_raw_value(item, i), col.extract_display_text(item, i));
            if !grp.matches_with_policy(&raw, &txt, col.extract_numeric_with_text(item, i, &txt), col.include_blanks_in_filter) { return false; }
        }
        if let Some(expr) = &advanced && !expr.matches(&mut |cid| {
            columns.iter().find(|c| c.def.id == cid).map(|c| &c.def).or_else(|| shared.all_columns.iter().find(|c| c.id == cid))
                .map(|c| (c.extract_text(item, i), c.extract_numeric(item, i)))
        }) { return false; }
        if !quick_terms.is_empty() {
            let hit = if let Some(qfn) = &shared.get_quick_filter_text {
                let txt = qfn(item, i);
                quick_terms.iter().all(|t| contains_ascii_ci(&txt, t))
            } else if let Some(rt) = quick_cached.and_then(|c| c.lower_row(i)) {
                quick_terms.iter().all(|t| rt.contains(t))
            } else if shared.include_hidden_columns_in_quick_filter {
                quick_terms.iter().all(|t| shared.all_columns.iter().any(|c| contains_ascii_ci(&c.extract_text(item, i), t)))
            } else {
                quick_terms.iter().all(|t| columns.iter().any(|c| contains_ascii_ci(&c.def.extract_text(item, i), t)))
            };
            if !hit { return false; }
        }
        true
    };

    let has_full_width = shared.is_full_width_row.is_some();
    let has_row_filter = !(active_filters.is_empty() && floating.is_empty() && multi_filters.is_empty() && advanced.is_none() && quick_terms.is_empty() && !external_active && !has_pin_filter);
    let projected = if !has_tree && !has_group && !has_full_width && active_sorts.is_empty() && (!has_detail || state.expanded_detail.is_empty()) {
        if !has_row_filter { ProjectedRows::identity(proj_hash, rows.len()) }
        else { ProjectedRows::flat_indices(proj_hash, collect_filtered(rows, true, matches_row)) }
    } else {
        let mut sorted_orig = collect_filtered(rows, has_row_filter && !has_tree, matches_row);
        sort_schwartzian(&mut sorted_orig, rows, &active_sorts);
        if has_tree && has_row_filter && let Some(tree_fn) = &shared.tree_parent {
            let matched: HashSet<usize> = sorted_orig.iter().copied().filter(|&i| rows.with_row(i, |r| matches_row(i, r)).unwrap_or(false)).collect();
            let mut keep = matched.clone();
            let add_ancestors = |keep: &mut HashSet<usize>| {
                for &m in &matched {
                    let (mut cur, mut guard) = (m, 0usize);
                    while guard < rows.len() {
                        guard += 1;
                        match rows.with_row(cur, |r| tree_fn(r, cur)).flatten().map(|(p, _)| p) {
                            Some(p) if p != cur && keep.insert(p) => cur = p,
                            _ => break,
                        }
                    }
                }
            };
            match shared.tree_filter_mode {
                GridTreeFilterMode::PromoteOrphans => {}
                GridTreeFilterMode::IncludeAncestors => add_ancestors(&mut keep),
                GridTreeFilterMode::IncludeSubtree => {
                    let mut ch_map: HashMap<usize, Vec<usize>> = HashMap::new();
                    for &idx in &sorted_orig {
                        if let Some((p, _)) = rows.with_row(idx, |r| tree_fn(r, idx)).flatten() && p != idx { ch_map.entry(p).or_default().push(idx); }
                    }
                    let mut stack: Vec<usize> = matched.iter().copied().collect();
                    while let Some(cur) = stack.pop() {
                        if let Some(ch) = ch_map.get(&cur) { for &c in ch { if keep.insert(c) { stack.push(c); } } }
                    }
                    add_ancestors(&mut keep);
                }
            }
            sorted_orig.retain(|idx| keep.contains(idx));
        }
        if !active_sorts.is_empty() && let Some(post_sort) = &shared.post_sort_rows { post_sort(&mut sorted_orig, rows); }
        let filtered_orig = (((has_tree || has_group) && shared.grand_total_row != GridGrandTotalPosition::None) || (has_tree && live_pivot)).then(|| Rc::new(sorted_orig.clone()));
        if has_tree {
            ProjectedRows::from_nodes(proj_hash, crate::data_grid::model::tree_model::project_tree(rows, &sorted_orig, shared, state), filtered_orig)
        } else if has_group {
            ProjectedRows::from_nodes(proj_hash, project_grouped(rows, &sorted_orig, shared, state), filtered_orig)
        } else if !has_full_width && (!has_detail || state.expanded_detail.is_empty()) {
            ProjectedRows::flat_indices(proj_hash, sorted_orig)
        } else {
            let mut out = Vec::with_capacity(sorted_orig.len());
            for orig_idx in sorted_orig {
                if shared.is_full_width_row.as_ref().is_some_and(|f| rows.with_row(orig_idx, |it| f(it, orig_idx)).unwrap_or(false)) {
                    out.push(DisplayRowNode::FullWidth { orig_idx });
                    continue;
                }
                out.push(DisplayRowNode::Data { orig_idx, depth: 0, has_children: false, expanded: false, tree_parent: None });
                if has_detail && shared.is_row_master.as_ref().is_none_or(|f| rows.with_row(orig_idx, |it| f(it, orig_idx)).unwrap_or(false)) {
                    let key = shared.row_key_at(orig_idx, None).unwrap_or_else(|| orig_idx.to_string());
                    if state.expanded_detail.contains(&key) {
                        let height = shared.detail_height_fn.as_ref().and_then(|f| rows.with_row(orig_idx, |it| f(it, orig_idx)))
                            .filter(|h| h.is_finite() && *h >= 24.0).unwrap_or_else(|| shared.detail_height.max(40.0));
                        out.push(DisplayRowNode::Detail { orig_idx, height });
                    }
                }
            }
            ProjectedRows::from_nodes(proj_hash, out, filtered_orig)
        }
    };
    let rc = projected.clone();
    store.update_in_place_silent(scope, grid_key, || GridStoreState::new(SelectionMode::Multiple), |st| { st.cached_projection = Some(rc); });
    projected
}
