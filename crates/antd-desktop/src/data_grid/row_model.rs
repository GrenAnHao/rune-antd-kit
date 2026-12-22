//! Virtual row data sources (`GridRows`), multi-column sorting, typed filter conditions,
//! global quick filter, row grouping with aggregations, tree flattening, master-detail expansion,
//! and version-hashed display projection cache.

use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use rune::El;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::SelectionMode;
use antd_primitives::store::WidgetStore;

use super::column::GridColumn;
use super::row_group::project_grouped;
use super::{
    GridShared, GridSortOrder, GridSortState, GridStoreState,
};

/// Row identity function type returning a stable key for display index `usize`.
pub type GridRowKeyFn = Rc<dyn Fn(usize) -> String>;
/// Tree parent lookup returning `(parent_orig_index, has_children)` for row `orig_index`.
pub type GridTreeParentFn<T> = Rc<dyn Fn(&T, usize) -> Option<(usize, bool)>>;
/// Master/detail row content renderer (`(&T, orig_index, &UiCtx) -> El`).
pub type GridDetailRenderFn<T> = Rc<dyn Fn(&T, usize, &UiCtx) -> El>;

/// Result emitted when row or cell selection changes inside [`VirtualDataGrid`](super::VirtualDataGrid).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GridSelectionUpdate {
    pub selected_indices: Vec<usize>,
    pub active_cell: Option<(usize, usize)>,
}

pub use super::rows::GridRows;

/// Typed per-column filter condition parsed from floating filter inputs and column menus.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum GridFilterCondition {
    #[default]
    None,
    /// Multi-select set filter from column header filter menu.
    Set(Vec<String>),
    /// Case-insensitive substring match.
    Contains(String),
    /// Case-insensitive prefix match.
    Prefix(String),
    /// Case-insensitive exact match.
    Equals(String),
    /// Numeric `>` comparison.
    NumGt(String),
    /// Numeric `>=` comparison.
    NumGe(String),
    /// Numeric `<` comparison.
    NumLt(String),
    /// Numeric `<=` comparison.
    NumLe(String),
    /// Numeric `=` comparison.
    NumEq(String),
    /// Numeric inclusive range `"lo..hi"`.
    NumRange(String),
}

impl GridFilterCondition {
    pub fn is_empty(&self) -> bool {
        match self {
            Self::None => true,
            Self::Set(v) => v.is_empty(),
            Self::Contains(s)
            | Self::Prefix(s)
            | Self::Equals(s)
            | Self::NumGt(s)
            | Self::NumGe(s)
            | Self::NumLt(s)
            | Self::NumLe(s)
            | Self::NumEq(s)
            | Self::NumRange(s) => s.trim().is_empty(),
        }
    }

    /// Parses a floating-filter input string into a typed condition (supports `>10`, `<5`, `=42`, `10..50`, `=txt`, `^pre`, plain contains).
    pub fn parse_floating(raw: &str, numeric_col: bool) -> Self {
        let s = raw.trim();
        if s.is_empty() {
            return Self::None;
        }
        if let Some(rest) = s.strip_prefix(">=") {
            return Self::NumGe(rest.trim().to_owned());
        }
        if let Some(rest) = s.strip_prefix('>') {
            return Self::NumGt(rest.trim().to_owned());
        }
        if let Some(rest) = s.strip_prefix("<=") {
            return Self::NumLe(rest.trim().to_owned());
        }
        if let Some(rest) = s.strip_prefix('<') {
            return Self::NumLt(rest.trim().to_owned());
        }
        if let Some(rest) = s.strip_prefix('=') {
            return if numeric_col {
                Self::NumEq(rest.trim().to_owned())
            } else {
                Self::Equals(rest.trim().to_owned())
            };
        }
        if let Some((lo, hi)) = s.split_once("..") {
            return Self::NumRange(format!("{}..{}", lo.trim(), hi.trim()));
        }
        if let Some(rest) = s.strip_prefix('^') {
            return Self::Prefix(rest.trim().to_owned());
        }
        Self::Contains(s.to_owned())
    }

    /// Returns `true` if the cell text/numeric value matches this condition.
    pub fn matches(&self, text: &str, numeric: Option<f64>) -> bool {
        match self {
            Self::None => true,
            Self::Set(vals) => vals.is_empty() || vals.iter().any(|v| v == text),
            Self::Contains(pat) => contains_ascii_ci(text, pat),
            Self::Prefix(pre) => starts_with_ascii_ci(text, pre),
            Self::Equals(eq) => {
                if text.is_ascii() && eq.is_ascii() {
                    text.eq_ignore_ascii_case(eq)
                } else {
                    text.to_lowercase() == eq.to_lowercase()
                }
            }
            Self::NumGt(rhs) => rhs.parse::<f64>().ok().is_some_and(|r| numeric.is_some_and(|n| n > r)),
            Self::NumGe(rhs) => rhs.parse::<f64>().ok().is_some_and(|r| numeric.is_some_and(|n| n >= r)),
            Self::NumLt(rhs) => rhs.parse::<f64>().ok().is_some_and(|r| numeric.is_some_and(|n| n < r)),
            Self::NumLe(rhs) => rhs.parse::<f64>().ok().is_some_and(|r| numeric.is_some_and(|n| n <= r)),
            Self::NumEq(rhs) => rhs.parse::<f64>().ok().is_some_and(|r| numeric.is_some_and(|n| (n - r).abs() < 1e-6)),
            Self::NumRange(r) => {
                let Some((lo, hi)) = r.split_once("..") else { return false };
                let parse_bound = |s: &str| -> Result<Option<f64>, ()> {
                    let t = s.trim();
                    if t.is_empty() {
                        Ok(None)
                    } else {
                        t.parse::<f64>().map(Some).map_err(|_| ())
                    }
                };
                let (Ok(lo), Ok(hi)) = (parse_bound(lo), parse_bound(hi)) else {
                    return false;
                };
                numeric.is_some_and(|n| {
                    lo.is_none_or(|l| n >= l) && hi.is_none_or(|h| n <= h)
                })
            }
        }
    }
}

/// Allocation-free ASCII case-insensitive substring check (Unicode falls back to lowercasing).
pub(crate) fn contains_ascii_ci(hay: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    if hay.is_ascii() && needle.is_ascii() {
        let (h, n) = (hay.as_bytes(), needle.as_bytes());
        if n.len() > h.len() {
            return false;
        }
        let last = h.len() - n.len();
        let first = n[0].to_ascii_lowercase();
        let mut i = 0;
        while i <= last {
            if h[i].to_ascii_lowercase() == first {
                let mut j = 1;
                while j < n.len() && h[i + j].to_ascii_lowercase() == n[j].to_ascii_lowercase() {
                    j += 1;
                }
                if j == n.len() {
                    return true;
                }
            }
            i += 1;
        }
        return false;
    }
    hay.to_lowercase().contains(&needle.to_lowercase())
}

/// Formats a number as an integer when within `int_eps` of a whole number, else fixed decimals.
pub(crate) fn format_number(v: f64, int_eps: f64, decimals: usize) -> String {
    if (v - v.round()).abs() < int_eps {
        format!("{}", v.round() as i64)
    } else {
        format!("{v:.decimals$}")
    }
}

pub(crate) fn starts_with_ascii_ci(hay: &str, prefix: &str) -> bool {
    if hay.is_ascii() && prefix.is_ascii() {
        let (h, p) = (hay.as_bytes(), prefix.as_bytes());
        h.len() >= p.len() && h[..p.len()].iter().zip(p).all(|(a, b)| a.eq_ignore_ascii_case(b))
    } else {
        hay.to_lowercase().starts_with(&prefix.to_lowercase())
    }
}

/// Aggregation function computed over grouped rows or summary columns.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GridAggFunc {
    #[default]
    Count,
    Sum,
    Avg,
    Min,
    Max,
    First,
    Last,
}

impl GridAggFunc {
    pub fn compute(self, values: &[f64]) -> Option<f64> {
        match self {
            Self::Count => Some(values.len() as f64),
            Self::Sum => (!values.is_empty()).then(|| values.iter().sum()),
            Self::Avg => (!values.is_empty()).then(|| values.iter().sum::<f64>() / values.len() as f64),
            Self::Min => values.iter().copied().reduce(f64::min),
            Self::Max => values.iter().copied().reduce(f64::max),
            Self::First => values.first().copied(),
            Self::Last => values.last().copied(),
        }
    }
}

/// Column aggregation binding for row grouping and pinned summary rows.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct GridAggregation {
    pub column_id: String,
    pub func: GridAggFunc,
}

impl GridAggregation {
    pub fn new(column_id: impl Into<String>, func: GridAggFunc) -> Self {
        Self { column_id: column_id.into(), func }
    }
}

/// Row grouping configuration (single or multi-column grouping with aggregations).
#[derive(Clone, Debug, Default)]
pub struct GridGroupConfig {
    pub columns: Vec<String>,
    pub aggregations: Vec<GridAggregation>,
    pub group_row_height: Option<f32>,
    pub display_type: super::row_group_panel::GridGroupDisplayType,
    pub group_total_row: super::row_group_panel::GridTotalRowPosition,
}

impl GridGroupConfig {
    pub fn new(columns: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            columns: columns.into_iter().map(Into::into).collect(),
            aggregations: Vec::new(),
            group_row_height: None,
            display_type: super::row_group_panel::GridGroupDisplayType::FullWidth,
            group_total_row: super::row_group_panel::GridTotalRowPosition::None,
        }
    }

    pub fn aggregations(mut self, aggs: impl IntoIterator<Item = GridAggregation>) -> Self {
        self.aggregations = aggs.into_iter().collect();
        self
    }

    pub fn group_row_height(mut self, h: f32) -> Self {
        if h.is_finite() && h >= 20.0 { self.group_row_height = Some(h); }
        self
    }

    pub fn display_type(mut self, display_type: super::row_group_panel::GridGroupDisplayType) -> Self {
        self.display_type = display_type;
        self
    }

    pub fn group_total_row(mut self, pos: super::row_group_panel::GridTotalRowPosition) -> Self {
        self.group_total_row = pos;
        self
    }
}

/// Payload for a collapsible group header row (`DisplayRowNode::Group`).
#[derive(Clone, Debug)]
pub struct GroupRowData {
    pub group_key: String,
    pub group_label: String,
    pub depth: u32,
    pub expanded: bool,
    pub child_count: usize,
    /// Aggregated values keyed by column ID (preformatted strings).
    pub agg_values: HashMap<String, String>,
}

/// Payload for a per-group subtotal row (`DisplayRowNode::GroupFooter`).
#[derive(Clone, Debug)]
pub struct GroupFooterData {
    pub group_key: String,
    pub group_label: String,
    pub depth: u32,
    pub agg_values: HashMap<String, String>,
}

/// Flattened display row projection entry supporting flat, grouped, tree, and master-detail rows.
#[derive(Clone, Debug)]
pub enum DisplayRowNode {
    /// Regular data row pointing to `orig_idx` in the backing `GridRows`.
    Data {
        orig_idx: usize,
        depth: u32,
        has_children: bool,
        expanded: bool,
        tree_parent: Option<usize>,
    },
    /// Collapsible group header row (`group_key` e.g. `"hz-1"` or nested `"hz-1 / gpu-compositor"`).
    Group(Box<GroupRowData>),
    /// Expanded master-detail sub-panel rendered beneath its master row.
    Detail {
        orig_idx: usize,
        height: f32,
    },
    /// Per-group subtotal row emitted when `group_total_row` is `Top` or `Bottom`.
    GroupFooter(Box<GroupFooterData>),
    /// Auto-computed grand total row emitted when `grand_total_row` is `Top` or `Bottom`.
    GrandTotal(Box<HashMap<String, String>>),
}

/// Borrowed view of one entry inside [`ProjectedRows`].
#[derive(Clone, Copy, Debug)]
pub enum DisplayRowRef<'a> {
    Data {
        orig_idx: usize,
        depth: u32,
        has_children: bool,
        expanded: bool,
        tree_parent: Option<usize>,
    },
    Group(&'a GroupRowData),
    Detail {
        orig_idx: usize,
        height: f32,
    },
    GroupFooter(&'a GroupFooterData),
    GrandTotal(&'a HashMap<String, String>),
}

/// Backing storage for [`ProjectedRows`]: zero-alloc identity for unsorted/unfiltered flat grids,
/// compact `usize` index slice for sorted/filtered flat grids, or boxed-cold node list for
/// grouped/tree/detail/grand-total grids.
#[derive(Clone, Debug)]
pub enum ProjectedBacking {
    Identity { len: usize },
    FlatIndices(Rc<[usize]>),
    Nodes(Rc<Vec<DisplayRowNode>>),
}

/// Compact cached display projection stored inside `GridStoreState`.
#[derive(Clone, Debug)]
pub struct ProjectedRows {
    pub hash: u64,
    pub backing: ProjectedBacking,
    pub data_row_count: usize,
    /// Full filtered row indices before group/tree collapse (populated only for grand totals).
    pub filtered_orig: Option<Rc<Vec<usize>>>,
}

impl ProjectedRows {
    pub fn identity(hash: u64, len: usize) -> Self {
        Self {
            hash,
            backing: ProjectedBacking::Identity { len },
            data_row_count: len,
            filtered_orig: None,
        }
    }

    pub fn flat_indices(hash: u64, indices: Vec<usize>) -> Self {
        let len = indices.len();
        Self {
            hash,
            backing: ProjectedBacking::FlatIndices(Rc::from(indices)),
            data_row_count: len,
            filtered_orig: None,
        }
    }

    pub fn from_nodes(
        hash: u64,
        nodes: Vec<DisplayRowNode>,
        filtered_orig: Option<Rc<Vec<usize>>>,
    ) -> Self {
        let data_row_count = nodes
            .iter()
            .filter(|n| matches!(n, DisplayRowNode::Data { .. }))
            .count();
        Self {
            hash,
            backing: ProjectedBacking::Nodes(Rc::new(nodes)),
            data_row_count,
            filtered_orig,
        }
    }

    #[inline]
    pub fn len(&self) -> usize {
        match &self.backing {
            ProjectedBacking::Identity { len } => *len,
            ProjectedBacking::FlatIndices(idx) => idx.len(),
            ProjectedBacking::Nodes(nodes) => nodes.len(),
        }
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    #[inline]
    pub fn data_row_count(&self) -> usize {
        self.data_row_count
    }

    #[inline]
    pub fn is_data_row(&self, display_idx: usize) -> bool {
        match &self.backing {
            ProjectedBacking::Identity { len } => display_idx < *len,
            ProjectedBacking::FlatIndices(idx) => display_idx < idx.len(),
            ProjectedBacking::Nodes(nodes) => matches!(nodes.get(display_idx), Some(DisplayRowNode::Data { .. })),
        }
    }

    #[inline]
    pub fn data_orig_index(&self, display_idx: usize) -> Option<usize> {
        match &self.backing {
            ProjectedBacking::Identity { len } => (display_idx < *len).then_some(display_idx),
            ProjectedBacking::FlatIndices(idx) => idx.get(display_idx).copied(),
            ProjectedBacking::Nodes(nodes) => match nodes.get(display_idx)? {
                DisplayRowNode::Data { orig_idx, .. } => Some(*orig_idx),
                _ => None,
            },
        }
    }

    #[inline]
    pub fn orig_index(&self, display_idx: usize) -> Option<usize> {
        match &self.backing {
            ProjectedBacking::Identity { len } => (display_idx < *len).then_some(display_idx),
            ProjectedBacking::FlatIndices(idx) => idx.get(display_idx).copied(),
            ProjectedBacking::Nodes(nodes) => match nodes.get(display_idx)? {
                DisplayRowNode::Data { orig_idx, .. } | DisplayRowNode::Detail { orig_idx, .. } => Some(*orig_idx),
                DisplayRowNode::Group(_) | DisplayRowNode::GroupFooter(_) | DisplayRowNode::GrandTotal(_) => None,
            },
        }
    }

    #[inline]
    pub fn node_at(&self, display_idx: usize) -> Option<DisplayRowRef<'_>> {
        match &self.backing {
            ProjectedBacking::Identity { len } => (display_idx < *len).then_some(DisplayRowRef::Data {
                orig_idx: display_idx,
                depth: 0,
                has_children: false,
                expanded: false,
                tree_parent: None,
            }),
            ProjectedBacking::FlatIndices(idx) => idx.get(display_idx).copied().map(|orig_idx| DisplayRowRef::Data {
                orig_idx,
                depth: 0,
                has_children: false,
                expanded: false,
                tree_parent: None,
            }),
            ProjectedBacking::Nodes(nodes) => nodes.get(display_idx).map(|n| match n {
                DisplayRowNode::Data { orig_idx, depth, has_children, expanded, tree_parent } => {
                    DisplayRowRef::Data {
                        orig_idx: *orig_idx,
                        depth: *depth,
                        has_children: *has_children,
                        expanded: *expanded,
                        tree_parent: *tree_parent,
                    }
                }
                DisplayRowNode::Group(g) => DisplayRowRef::Group(g),
                DisplayRowNode::Detail { orig_idx, height } => DisplayRowRef::Detail { orig_idx: *orig_idx, height: *height },
                DisplayRowNode::GroupFooter(f) => DisplayRowRef::GroupFooter(f),
                DisplayRowNode::GrandTotal(t) => DisplayRowRef::GrandTotal(t),
            }),
        }
    }

    #[inline]
    pub fn last_data_row(&self) -> Option<usize> {
        match &self.backing {
            ProjectedBacking::Identity { len } => len.checked_sub(1),
            ProjectedBacking::FlatIndices(idx) => idx.len().checked_sub(1),
            ProjectedBacking::Nodes(nodes) => nodes.iter().rposition(|n| matches!(n, DisplayRowNode::Data { .. })),
        }
    }

    pub fn for_each_data_orig(&self, mut f: impl FnMut(usize)) {
        match &self.backing {
            ProjectedBacking::Identity { len } => {
                for i in 0..*len {
                    f(i);
                }
            }
            ProjectedBacking::FlatIndices(idx) => {
                for &i in idx.iter() {
                    f(i);
                }
            }
            ProjectedBacking::Nodes(nodes) => {
                for n in nodes.iter() {
                    if let DisplayRowNode::Data { orig_idx, .. } = *n {
                        f(orig_idx);
                    }
                }
            }
        }
    }

    pub fn collect_data_orig(&self) -> Vec<usize> {
        let mut out = Vec::with_capacity(self.data_row_count);
        self.for_each_data_orig(|i| out.push(i));
        out
    }

    pub fn to_owned_nodes(&self) -> Vec<DisplayRowNode> {
        match &self.backing {
            ProjectedBacking::Identity { len } => (0..*len)
                .map(|orig_idx| DisplayRowNode::Data {
                    orig_idx,
                    depth: 0,
                    has_children: false,
                    expanded: false,
                    tree_parent: None,
                })
                .collect(),
            ProjectedBacking::FlatIndices(idx) => idx
                .iter()
                .map(|&orig_idx| DisplayRowNode::Data {
                    orig_idx,
                    depth: 0,
                    has_children: false,
                    expanded: false,
                    tree_parent: None,
                })
                .collect(),
            ProjectedBacking::Nodes(nodes) => (**nodes).clone(),
        }
    }

    pub fn slice(&self, start: usize, end: usize, hash: u64) -> Self {
        let start = start.min(self.len());
        let end = end.min(self.len()).max(start);
        match &self.backing {
            ProjectedBacking::Identity { .. } => {
                let indices: Vec<usize> = (start..end).collect();
                Self {
                    hash,
                    data_row_count: indices.len(),
                    backing: ProjectedBacking::FlatIndices(Rc::from(indices)),
                    filtered_orig: self.filtered_orig.clone(),
                }
            }
            ProjectedBacking::FlatIndices(idx) => {
                let sub: Vec<usize> = idx[start..end].to_vec();
                Self {
                    hash,
                    data_row_count: sub.len(),
                    backing: ProjectedBacking::FlatIndices(Rc::from(sub)),
                    filtered_orig: self.filtered_orig.clone(),
                }
            }
            ProjectedBacking::Nodes(nodes) => {
                Self::from_nodes(hash, nodes[start..end].to_vec(), self.filtered_orig.clone())
            }
        }
    }
}

/// Synchronizes controlled selection without rebuilding the internal `BTreeSet` when identical.
pub(crate) fn sync_controlled_selection(sel: &mut antd_primitives::primitives::SelectionModel, indices: &[usize]) {
    let matches = match sel.mode() {
        SelectionMode::Single => match indices.first() {
            Some(&first) => sel.selected().len() == 1 && sel.is_selected(first),
            None => sel.is_selection_empty(),
        },
        SelectionMode::Multiple => {
            sel.selected().len() == indices.len()
                && (sel.selected().iter().copied().eq(indices.iter().copied())
                    || indices.iter().all(|i| sel.is_selected(*i)))
        }
    };
    if !matches {
        sel.set_selected(indices.iter().copied());
    }
}

/// Computes the version hash covering rows identity, sorts, filters, quick filter, grouping,
/// tree expansion, and master-detail expansion.
pub(crate) fn compute_projection_hash(
    rows_hash: u64,
    sorts: &[GridSortState],
    filters: &HashMap<String, Vec<String>>,
    floating_filters: &HashMap<String, String>,
    multi_filters: &HashMap<String, super::filter_expr::GridMultiFilter>,
    advanced_filter: &str,
    quick_filter: &str,
    group_cols: &[String],
    expanded_groups: &HashSet<String>,
    expanded_tree: &HashSet<String>,
    collapsed_tree: &HashSet<String>,
    expanded_detail: &HashSet<String>,
) -> u64 {
    let mut h = DefaultHasher::new();
    rows_hash.hash(&mut h);
    sorts.hash(&mut h);
    let mut keys: Vec<&String> = filters.iter().filter(|(_, v)| !v.is_empty()).map(|(k, _)| k).collect();
    keys.sort();
    for k in keys {
        k.hash(&mut h);
        filters[k].hash(&mut h);
    }
    let mut fkeys: Vec<&String> = floating_filters.iter().filter(|(_, v)| !v.trim().is_empty()).map(|(k, _)| k).collect();
    fkeys.sort();
    for k in fkeys {
        k.hash(&mut h);
        floating_filters[k].hash(&mut h);
    }
    let mut mkeys: Vec<&String> = multi_filters
        .iter()
        .filter(|(_, group)| !group.conditions.is_empty())
        .map(|(k, _)| k)
        .collect();
    mkeys.sort();
    for k in mkeys {
        k.hash(&mut h);
        multi_filters[k].hash(&mut h);
    }
    advanced_filter.trim().hash(&mut h);
    quick_filter.trim().to_lowercase().hash(&mut h);
    group_cols.hash(&mut h);
    let mut eg: Vec<&String> = expanded_groups.iter().collect();
    eg.sort();
    eg.hash(&mut h);
    let mut et: Vec<&String> = expanded_tree.iter().collect();
    et.sort();
    et.hash(&mut h);
    let mut ct: Vec<&String> = collapsed_tree.iter().collect();
    ct.sort();
    ct.hash(&mut h);
    let mut ed: Vec<&String> = expanded_detail.iter().collect();
    ed.sort();
    ed.hash(&mut h);
    h.finish()
}

/// Resolves filtered, sorted, grouped, and tree-flattened display nodes with caching.
#[allow(clippy::too_many_arguments)]
pub(in crate::data_grid) fn resolve_projection<T: 'static>(
    store: &WidgetStore,
    scope: &str,
    grid_key: &str,
    proj_hash: u64,
    rows: &GridRows<T>,
    state: &GridStoreState,
    shared: &GridShared<T>,
) -> ProjectedRows {
    if let Some(cached) = &state.cached_projection
        && cached.hash == proj_hash
    {
        return cached.clone();
    }
    let columns = &shared.columns;

    let active_sorts: Vec<(&GridColumn<T>, GridSortOrder, EffectiveSorter<'_, T>)> = state
        .sorts
        .iter()
        .filter_map(|s| {
            let col = &columns.iter().find(|c| c.def.id == s.column_id)?.def;
            let eff = if let Some(cmp) = col.sorter.as_ref() {
                EffectiveSorter::Custom(cmp)
            } else if col.sortable && col.numeric {
                EffectiveSorter::Numeric(col)
            } else if col.sortable {
                EffectiveSorter::Text(col)
            } else {
                return None;
            };
            Some((col, s.order, eff))
        })
        .collect();
    let active_filters: Vec<(&GridColumn<T>, &Vec<String>)> = columns
        .iter()
        .filter_map(|c| state.filters.get(&c.def.id).filter(|v| !v.is_empty()).map(|vals| (&c.def, vals)))
        .collect();
    let floating: Vec<(&GridColumn<T>, GridFilterCondition)> = columns
        .iter()
        .filter_map(|c| {
            let raw = state.floating_filters.get(&c.def.id)?;
            let cond = GridFilterCondition::parse_floating(raw, c.def.numeric);
            (!cond.is_empty()).then_some((&c.def, cond))
        })
        .collect();
    let multi_filters: Vec<(&GridColumn<T>, &super::filter_expr::GridMultiFilter)> = columns
        .iter()
        .filter_map(|c| {
            state
                .multi_filters
                .get(&c.def.id)
                .filter(|group| !group.conditions.is_empty())
                .map(|group| (&c.def, group))
        })
        .collect();
    let advanced = super::filter_expr::AdvancedFilterExpr::parse(&state.advanced_filter)
        .ok()
        .flatten();
    let quick = state.quick_filter.trim().to_lowercase();
    let has_tree = shared.tree_parent.is_some();
    let has_group = !shared.effective_group_columns.is_empty();
    let has_detail = shared.detail_render.is_some();
    let quick_cache_guard = if !quick.is_empty() && shared.search_cache_key != 0 {
        let mut cache = shared.search_cache.borrow_mut();
        let ok = super::search_cache::ensure_lower_for_shared(shared, &mut cache);
        Some((cache, ok))
    } else {
        None
    };
    let quick_cached: Option<&super::search_cache::SearchTextCache> = match &quick_cache_guard {
        Some((cache, true)) => Some(&**cache),
        _ => None,
    };

    let matches_row = |i: usize, item: &T| -> bool {
        for (col, selected) in &active_filters {
            let ok = if let Some(pred) = &col.on_filter {
                selected.iter().any(|val| pred(item, val))
            } else {
                let txt = col.extract_text(item, i);
                selected.iter().any(|val| txt == *val)
            };
            if !ok {
                return false;
            }
        }
        for (col, cond) in &floating {
            let txt = col.extract_text(item, i);
            let num = col.extract_numeric(item, i);
            if !cond.matches(&txt, num) {
                return false;
            }
        }
        for (col, group) in &multi_filters {
            let txt = col.extract_text(item, i);
            let num = col.extract_numeric(item, i);
            if !group.matches(&txt, num) {
                return false;
            }
        }
        if let Some(expr) = &advanced {
            let ok = expr.matches(&mut |col_id| {
                let col = shared
                    .columns
                    .iter()
                    .find(|c| c.def.id == col_id)
                    .map(|c| &c.def)
                    .or_else(|| shared.all_columns.iter().find(|c| c.id == col_id));
                col.map(|c| (c.extract_text(item, i), c.extract_numeric(item, i)))
            });
            if !ok {
                return false;
            }
        }
        if !quick.is_empty() {
            let hit = match quick_cached.and_then(|cache| cache.lower_row(i)) {
                Some(row_text) => row_text.contains(&quick),
                None => columns.iter().any(|col| {
                    let txt = col.def.extract_text(item, i);
                    contains_ascii_ci(&txt, &quick)
                }),
            };
            if !hit {
                return false;
            }
        }
        true
    };

    let has_row_filter = !(active_filters.is_empty()
        && floating.is_empty()
        && multi_filters.is_empty()
        && advanced.is_none()
        && quick.is_empty());
    let flat_fast = !has_tree && !has_group && active_sorts.is_empty()
        && (!has_detail || state.expanded_detail.is_empty());
    let projected = if flat_fast {
        if !has_row_filter {
            ProjectedRows::identity(proj_hash, rows.len())
        } else {
            let mut out = Vec::with_capacity((rows.len() / 4).max(16));
            for i in 0..rows.len() {
                let keep = match rows {
                    GridRows::Vec(v) => matches_row(i, &v[i]),
                    GridRows::Slice(s) => matches_row(i, &s[i]),
                    _ => rows.with_row(i, |row| matches_row(i, row)).unwrap_or(false),
                };
                if keep {
                    out.push(i);
                }
            }
            ProjectedRows::flat_indices(proj_hash, out)
        }
    } else {
    let sorted_orig: Vec<usize> = match (rows, active_sorts.is_empty()) {
        (GridRows::Vec(v), is_unsorted) => {
            let mut indices = collect_slice_indices(v.as_slice(), has_row_filter, |i, row| matches_row(i, row));
            if !is_unsorted {
                indices.sort_by(|&a, &b| compare_multi(&active_sorts, a, &v[a], b, &v[b]));
            }
            indices
        }
        (GridRows::Slice(s), is_unsorted) => {
            let mut indices = collect_slice_indices(s.as_ref(), has_row_filter, |i, row| matches_row(i, row));
            if !is_unsorted {
                indices.sort_by(|&a, &b| compare_multi(&active_sorts, a, &s[a], b, &s[b]));
            }
            indices
        }
        (GridRows::Lazy { len, get, .. }, false) => {
            let mut pairs: Vec<(usize, T)> = Vec::with_capacity(if !has_row_filter {
                *len
            } else {
                (*len / 4).max(16)
            });
            for i in 0..*len {
                let item = get(i);
                if matches_row(i, &item) {
                    pairs.push((i, item));
                }
            }
            pairs.sort_by(|a, b| compare_multi(&active_sorts, a.0, &a.1, b.0, &b.1));
            pairs.into_iter().map(|(i, _)| i).collect()
        }
        (_, is_unsorted) => {
            let mut indices: Vec<usize> = if !has_row_filter {
                (0..rows.len()).collect()
            } else {
                (0..rows.len())
                    .filter(|&i| rows.with_row(i, |row| matches_row(i, row)).unwrap_or(false))
                    .collect()
            };
            if !is_unsorted {
                indices.sort_by(|&a, &b| {
                    rows.with_row(a, |ra| {
                        rows.with_row(b, |rb| compare_multi(&active_sorts, a, ra, b, rb))
                    })
                    .flatten()
                    .unwrap_or(std::cmp::Ordering::Equal)
                });
            }
            indices
        }
    };

    let filtered_orig_for_total = ((has_tree || has_group)
        && shared.grand_total_row != super::row_group_panel::GridGrandTotalPosition::None)
        .then(|| Rc::new(sorted_orig.clone()));
    if has_tree {
        let nodes = super::tree_model::project_tree(rows, &sorted_orig, shared, state);
        ProjectedRows::from_nodes(proj_hash, nodes, filtered_orig_for_total)
    } else if has_group {
        let nodes = project_grouped(rows, &sorted_orig, shared, state);
        ProjectedRows::from_nodes(proj_hash, nodes, filtered_orig_for_total)
    } else if !has_detail || state.expanded_detail.is_empty() {
        ProjectedRows::flat_indices(proj_hash, sorted_orig)
    } else {
        let mut out = Vec::with_capacity(sorted_orig.len());
        for orig_idx in sorted_orig {
            out.push(DisplayRowNode::Data {
                orig_idx, depth: 0, has_children: false, expanded: false, tree_parent: None,
            });
            let key = shared.row_key_at(orig_idx, None).unwrap_or_else(|| orig_idx.to_string());
            if state.expanded_detail.contains(&key) {
                out.push(DisplayRowNode::Detail {
                    orig_idx,
                    height: shared.detail_height.max(40.0),
                });
            }
        }
        ProjectedRows::from_nodes(proj_hash, out, filtered_orig_for_total)
    }
    };
    let rc = projected.clone();
    store.update_in_place_silent(scope, grid_key, || GridStoreState::new(SelectionMode::Multiple), |st| {
        st.cached_projection = Some(rc);
    });
    projected
}

fn collect_slice_indices<T>(
    items: &[T],
    filter: bool,
    mut keep: impl FnMut(usize, &T) -> bool,
) -> Vec<usize> {
    if !filter {
        return (0..items.len()).collect();
    }
    let mut out = Vec::with_capacity((items.len() / 4).max(16));
    for (i, item) in items.iter().enumerate() {
        if keep(i, item) {
            out.push(i);
        }
    }
    out
}

enum EffectiveSorter<'a, T: 'static> {
    Custom(&'a super::GridSorter<T>),
    Numeric(&'a GridColumn<T>),
    Text(&'a GridColumn<T>),
}

fn compare_multi<T: 'static>(
    sorts: &[(&GridColumn<T>, GridSortOrder, EffectiveSorter<'_, T>)],
    ia: usize,
    a: &T,
    ib: usize,
    b: &T,
) -> std::cmp::Ordering {
    for (_, dir, cmp) in sorts {
        let raw = match cmp {
            EffectiveSorter::Custom(f) => f(a, b),
            EffectiveSorter::Numeric(col) => {
                match (col.extract_numeric(a, ia), col.extract_numeric(b, ib)) {
                    (Some(x), Some(y)) => x.total_cmp(&y),
                    (Some(_), None) => std::cmp::Ordering::Less,
                    (None, Some(_)) => std::cmp::Ordering::Greater,
                    (None, None) => std::cmp::Ordering::Equal,
                }
            }
            EffectiveSorter::Text(col) => {
                let ta = col.extract_text(a, ia);
                let tb = col.extract_text(b, ib);
                if ta.is_ascii() && tb.is_ascii() {
                    ta.to_ascii_lowercase().cmp(&tb.to_ascii_lowercase()).then_with(|| ta.cmp(&tb))
                } else {
                    ta.to_lowercase().cmp(&tb.to_lowercase()).then_with(|| ta.cmp(&tb))
                }
            }
        };
        let ord = dir.apply(raw);
        if ord != std::cmp::Ordering::Equal {
            return ord;
        }
    }
    std::cmp::Ordering::Equal
}

