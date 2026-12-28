//! Pivot module: flat single-pass pivoting with live in-grid pivot view.

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet, hash_map::DefaultHasher};
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::SelectionMode;
use rune::{El, Tx};

use crate::data_grid::model::column::{GridColumn, GridColumnGroup};
use crate::data_grid::model::row_group::AggAcc;
use crate::data_grid::model::row_model::{GridAggFunc, GridAggregation, ProjectedRows, format_number};
use crate::data_grid::view::row_group_panel::GridGrandTotalPosition;
use crate::data_grid::{GridAlign, GridShared, GridStoreState, VirtualDataGrid};
use crate::locale::DataGridLocale;

const MAX_OVERFLOW_PIVOT_KEYS: usize = 1000;

pub struct GridPivotField<T: 'static> { pub id: String, pub title: String, pub extract: Rc<dyn Fn(&T) -> String>, pub width: f32 }
impl<T: 'static> GridPivotField<T> {
    pub fn new(id: impl Into<String>, title: impl Into<String>, extract: impl Fn(&T) -> String + 'static) -> Self {
        Self { id: id.into(), title: title.into(), extract: Rc::new(extract), width: 110.0 }
    }
    pub fn width(mut self, w: f32) -> Self { if w.is_finite() && w > 0.0 { self.width = w; } self }
}

type PivotValueExtractFn<T> = Rc<dyn Fn(&T) -> Option<f64>>;
type PivotFilterFn<T> = Rc<dyn Fn(&T) -> bool>;
type PivotGroupEntry = (Vec<String>, Vec<String>);
type PivotAggKey = (usize, usize);
type PivotAggMap = HashMap<PivotAggKey, AggAcc>;

pub struct GridPivotValue<T: 'static> { pub id: String, pub title: String, pub extract: PivotValueExtractFn<T>, pub agg: GridAggFunc, pub width: f32, pub decimals: Option<usize> }
impl<T: 'static> GridPivotValue<T> {
    pub fn new(id: impl Into<String>, title: impl Into<String>, extract: impl Fn(&T) -> Option<f64> + 'static, agg: GridAggFunc) -> Self {
        Self { id: id.into(), title: title.into(), extract: Rc::new(extract), agg, width: 110.0, decimals: None }
    }
    pub fn width(mut self, w: f32) -> Self { if w.is_finite() && w > 0.0 { self.width = w; } self }
    pub fn decimals(mut self, d: usize) -> Self { self.decimals = Some(d); self }
}

pub struct GridPivotSpec<T: 'static> {
    pub row_fields: Vec<GridPivotField<T>>,
    pub pivot_fields: Vec<GridPivotField<T>>,
    pub values: Vec<GridPivotValue<T>>,
    pub filter: Option<PivotFilterFn<T>>,
    pub include_totals: bool,
    pub remove_pivot_header_row_when_single_value: bool,
    pub max_generated_columns: Option<usize>,
}
impl<T: 'static> Default for GridPivotSpec<T> {
    fn default() -> Self {
        Self { row_fields: Vec::new(), pivot_fields: Vec::new(), values: Vec::new(), filter: None, include_totals: false, remove_pivot_header_row_when_single_value: false, max_generated_columns: None }
    }
}
impl<T: 'static> GridPivotSpec<T> {
    pub fn new() -> Self { Self::default() }
    pub fn row_field(mut self, id: impl Into<String>, title: impl Into<String>, extract: impl Fn(&T) -> String + 'static) -> Self { self.row_fields.push(GridPivotField::new(id, title, extract)); self }
    pub fn row_field_def(mut self, f: GridPivotField<T>) -> Self { self.row_fields.push(f); self }
    pub fn pivot_field(mut self, id: impl Into<String>, title: impl Into<String>, extract: impl Fn(&T) -> String + 'static) -> Self { self.pivot_fields.push(GridPivotField::new(id, title, extract)); self }
    pub fn pivot_field_def(mut self, f: GridPivotField<T>) -> Self { self.pivot_fields.push(f); self }
    pub fn remove_pivot_header_row_when_single_value(mut self, v: bool) -> Self { self.remove_pivot_header_row_when_single_value = v; self }
    pub fn value(mut self, v: GridPivotValue<T>) -> Self { self.values.push(v); self }
    pub fn filter(mut self, f: impl Fn(&T) -> bool + 'static) -> Self { self.filter = Some(Rc::new(f)); self }
    pub fn totals(mut self, v: bool) -> Self { self.include_totals = v; self }
    pub fn max_generated_columns(mut self, max: Option<usize>) -> Self { self.max_generated_columns = max; self }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GridPivotRow { pub id: String, pub row_values: Vec<String>, pub values: HashMap<String, f64>, pub is_total_row: bool }

pub struct GridPivotResult {
    pub rows: Vec<GridPivotRow>,
    pub columns: Vec<GridColumn<GridPivotRow>>,
    pub column_groups: Vec<GridColumnGroup>,
    pub pivot_keys: Vec<String>,
    pub value_columns: Vec<String>,
    pub truncated_pivot_keys: usize,
    pub truncated_pivot_keys_capped: bool,
}

pub(crate) struct CachedLivePivot {
    hash: u64,
    rows: Rc<Vec<GridPivotRow>>,
    columns: Vec<GridColumn<GridPivotRow>>,
    column_groups: Vec<GridColumnGroup>,
    truncated_pivot_keys: usize,
    truncated_pivot_keys_capped: bool,
}
impl std::fmt::Debug for CachedLivePivot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CachedLivePivot").field("hash", &self.hash).field("rows", &self.rows.len()).field("columns", &self.columns.len()).finish()
    }
}

fn unique_col_id(desired: &str, seed: usize, used: &mut HashSet<String>) -> String {
    if !desired.is_empty() && used.insert(desired.to_owned()) { return desired.to_owned(); }
    let mut n = seed;
    loop {
        let cand = format!("{desired}_{n}");
        if used.insert(cand.clone()) { return cand; }
        n = n.saturating_add(1);
    }
}

fn build_nested_groups(entries: &[PivotGroupEntry], depth: usize, prefix: &str) -> Vec<GridColumnGroup> {
    let mut by_key: BTreeMap<String, Vec<PivotGroupEntry>> = BTreeMap::new();
    for (p, ids) in entries {
        if let Some(seg) = p.get(depth) { by_key.entry(seg.clone()).or_default().push((p.clone(), ids.clone())); }
    }
    by_key.into_iter().enumerate().map(|(i, (seg, items))| {
        let gid = format!("{prefix}_{depth}_{i}");
        let mut group = GridColumnGroup::new(gid.clone(), seg);
        if items.iter().any(|(p, _)| p.len() > depth + 1) {
            for ch in build_nested_groups(&items, depth + 1, &gid) { group = group.child(ch); }
        } else {
            for (_, ids) in items { group = group.columns(ids); }
        }
        group
    }).collect()
}

fn build_pivot_core<T: 'static>(spec: &GridPivotSpec<T>, mut for_each: impl FnMut(&mut dyn FnMut(&T))) -> GridPivotResult {
    let pivot_enabled = !spec.pivot_fields.is_empty();
    let eff_values = match spec.max_generated_columns {
        Some(max) if spec.values.len() > max.max(1) => &spec.values[..max.max(1)],
        _ => &spec.values[..],
    };
    let values_len = eff_values.len();
    let max_pivot_groups = spec.max_generated_columns.map(|m| (m.max(1) / values_len.max(1)).max(1));
    let want_totals = spec.include_totals && !spec.row_fields.is_empty();

    let (mut grouped, mut global): (HashMap<Vec<String>, PivotAggMap>, PivotAggMap) = (HashMap::new(), HashMap::new());
    let mut pivot_path_map: HashMap<Vec<String>, usize> = HashMap::new();
    let mut pivot_paths_raw: Vec<Vec<String>> = if pivot_enabled { Vec::new() } else { vec![Vec::new()] };
    let (mut overflow_keys, mut capped, mut any_data) = (HashSet::new(), false, false);
    let (mut pk_buf, mut rk_buf) = (Vec::with_capacity(spec.pivot_fields.len()), Vec::with_capacity(spec.row_fields.len()));

    for_each(&mut |item: &T| {
        if let Some(f) = &spec.filter && !f(item) { return; }
        let raw_pi = if pivot_enabled {
            pk_buf.clear();
            for f in &spec.pivot_fields { pk_buf.push((f.extract)(item)); }
            if let Some(&idx) = pivot_path_map.get(&pk_buf) { idx }
            else if max_pivot_groups.is_none_or(|cap| pivot_paths_raw.len() < cap) {
                let idx = pivot_paths_raw.len();
                let owned = pk_buf.clone();
                pivot_paths_raw.push(owned.clone());
                pivot_path_map.insert(owned, idx);
                idx
            } else {
                if !capped {
                    if overflow_keys.len() >= MAX_OVERFLOW_PIVOT_KEYS { capped = true; }
                    else if !overflow_keys.contains(&pk_buf) { overflow_keys.insert(pk_buf.clone()); }
                }
                return;
            }
        } else { 0 };
        any_data = true;
        rk_buf.clear();
        for f in &spec.row_fields { rk_buf.push((f.extract)(item)); }
        let entry = match grouped.get_mut(&rk_buf) { Some(e) => e, None => grouped.entry(rk_buf.clone()).or_default() };
        for (vi, val) in eff_values.iter().enumerate() {
            if let Some(n) = (val.extract)(item) && n.is_finite() {
                entry.entry((raw_pi, vi)).or_default().push(n);
                if want_totals { global.entry((raw_pi, vi)).or_default().push(n); }
            }
        }
    });

    let truncated_pivot_keys = overflow_keys.len();
    let mut order: Vec<usize> = (0..pivot_paths_raw.len()).collect();
    order.sort_by(|&a, &b| pivot_paths_raw[a].cmp(&pivot_paths_raw[b]));
    let (mut raw_to_sorted, mut pivot_paths) = (vec![0usize; pivot_paths_raw.len()], Vec::with_capacity(pivot_paths_raw.len()));
    for (si, ri) in order.into_iter().enumerate() { raw_to_sorted[ri] = si; pivot_paths.push(std::mem::take(&mut pivot_paths_raw[ri])); }
    let pivot_keys: Vec<String> = pivot_paths.iter().map(|p| p.join(" / ")).collect();

    let mut used_ids = HashSet::with_capacity(spec.row_fields.len() + pivot_keys.len() * values_len);
    let mut columns: Vec<GridColumn<GridPivotRow>> = Vec::with_capacity(spec.row_fields.len() + pivot_keys.len() * values_len);
    for (ri, field) in spec.row_fields.iter().enumerate() {
        let col_id = unique_col_id(&field.id, ri, &mut used_ids);
        columns.push(GridColumn::text(col_id, field.title.clone(), move |r: &GridPivotRow| r.row_values.get(ri).cloned().unwrap_or_default()).width(field.width));
    }

    let collapse_single = pivot_enabled && spec.remove_pivot_header_row_when_single_value && values_len == 1 && spec.pivot_fields.len() == 1;
    let (mut value_columns, mut value_col_ids, mut group_entries) = (Vec::new(), Vec::with_capacity(pivot_keys.len()), Vec::new());
    for (pi, pk) in pivot_keys.iter().enumerate() {
        let (mut grp_ids, mut ids_pk) = (Vec::new(), Vec::with_capacity(values_len));
        for (vi, val) in eff_values.iter().enumerate() {
            let col_id = unique_col_id(&format!("pv_{vi}_{pi}"), 1, &mut used_ids);
            ids_pk.push(col_id.clone());
            value_columns.push(col_id.clone());
            if pivot_enabled { grp_ids.push(col_id.clone()); }
            let (dec, cid_t, cid_n, cid_s) = (val.decimals, col_id.clone(), col_id.clone(), col_id.clone());
            columns.push(GridColumn::new(col_id, if collapse_single { pk.clone() } else { val.title.clone() })
                .width(val.width).numeric(true).align(GridAlign::Right)
                .cell_text(move |r: &GridPivotRow, _| r.values.get(&cid_t).map_or_else(String::new, |v| {
                    if !v.is_finite() { "#NUM!".into() } else if let Some(d) = dec { format!("{v:.d$}") } else { format_number(*v, 1e-6, 2) }
                }))
                .numeric_value(move |r: &GridPivotRow, _| r.values.get(&cid_n).copied())
                .sorter(move |a: &GridPivotRow, b: &GridPivotRow| match (a.values.get(&cid_s), b.values.get(&cid_s)) {
                    (Some(x), Some(y)) => x.total_cmp(y), (Some(_), None) => Ordering::Less, (None, Some(_)) => Ordering::Greater, (None, None) => Ordering::Equal,
                }));
        }
        value_col_ids.push(ids_pk);
        if pivot_enabled && !collapse_single && !grp_ids.is_empty() { group_entries.push((pivot_paths[pi].clone(), grp_ids)); }
    }
    let column_groups = if pivot_enabled && !collapse_single { build_nested_groups(&group_entries, 0, "pivot_grp") } else { Vec::new() };
    let mut grouped_vec: Vec<_> = grouped.into_iter().collect();
    grouped_vec.sort_by(|a, b| a.0.cmp(&b.0));

    let finish_map = |map: HashMap<(usize, usize), AggAcc>| -> HashMap<String, f64> {
        map.into_iter().filter_map(|((rpi, vi), acc)| {
            (acc.count > 0).then(|| acc.finish(&eff_values[vi].agg).map(|v| (value_col_ids[raw_to_sorted[rpi]][vi].clone(), v))).flatten()
        }).collect()
    };
    let mut rows: Vec<GridPivotRow> = grouped_vec.into_iter().enumerate().map(|(ri, (row_values, map))| GridPivotRow {
        id: format!("pivot-{ri}"), row_values, values: finish_map(map), is_total_row: false,
    }).collect();
    if want_totals && any_data {
        rows.push(GridPivotRow { id: "pivot-total".into(), row_values: vec!["Total".into(); spec.row_fields.len()], values: finish_map(global), is_total_row: true });
    }
    GridPivotResult { rows, columns, column_groups, pivot_keys, value_columns, truncated_pivot_keys, truncated_pivot_keys_capped: capped }
}

pub fn build_pivot<T: 'static>(spec: &GridPivotSpec<T>, data: &[T]) -> GridPivotResult {
    build_pivot_core(spec, |visit| { for item in data { visit(item); } })
}

pub fn set_pivot_mode(cx: &UiCtx, grid_key: &str, enabled: bool, tx: &mut Tx) {
    crate::data_grid::state::update_grid_state(cx.store(), cx.scope(), grid_key, SelectionMode::Multiple, |st| { st.pivot_mode = enabled; st.cached_projection = None; });
    tx.instant();
}
pub fn set_pivot_columns(cx: &UiCtx, grid_key: &str, cols: Vec<String>, tx: &mut Tx) {
    crate::data_grid::state::update_grid_state(cx.store(), cx.scope(), grid_key, SelectionMode::Multiple, |st| { st.pivot_columns = cols; st.cached_projection = None; });
    tx.instant();
}
pub fn set_value_columns(cx: &UiCtx, grid_key: &str, aggs: Vec<GridAggregation>, tx: &mut Tx) {
    crate::data_grid::state::update_grid_state(cx.store(), cx.scope(), grid_key, SelectionMode::Multiple, |st| { st.value_columns = aggs; st.cached_projection = None; });
    tx.instant();
}
pub fn is_pivot_mode(cx: &UiCtx, grid_key: &str) -> bool {
    cx.store().read_with::<GridStoreState, _>(cx.scope(), grid_key, |st| st.pivot_mode).unwrap_or(false)
}

pub(crate) fn build_live_pivot_view<T: 'static>(
    cx: &UiCtx, shared: &Rc<GridShared<T>>, state: &GridStoreState, source_proj: &ProjectedRows, dl: &DataGridLocale,
) -> El {
    let vals_src = if !state.value_columns.is_empty() { &state.value_columns[..] } else { &shared.effective_aggregations[..] };
    let max_columns = shared.pivot_max_generated_columns.max(1);
    let mut h = DefaultHasher::new();
    (shared.data_identity_hash, source_proj.hash, &shared.effective_group_columns, &state.pivot_columns, vals_src, std::mem::discriminant(&shared.grand_total_row), shared.remove_pivot_header_row_when_single_value, max_columns, &dl.aggregate_count).hash(&mut h);
    let cache_hash = h.finish();

    let (rows, columns, column_groups, truncated, capped) = {
        let hit = state.pivot_cache.borrow().as_ref().and_then(|c| (c.hash == cache_hash).then(|| (Rc::clone(&c.rows), c.columns.clone(), c.column_groups.clone(), c.truncated_pivot_keys, c.truncated_pivot_keys_capped)));
        if let Some(c) = hit { c } else {
            let mut spec = GridPivotSpec::<usize>::new()
                .totals(shared.grand_total_row != GridGrandTotalPosition::None)
                .remove_pivot_header_row_when_single_value(shared.remove_pivot_header_row_when_single_value)
                .max_generated_columns(Some(max_columns));
            for gid in &shared.effective_group_columns {
                if let Some(col) = shared.all_columns.iter().find(|c| &c.id == gid) {
                    let (c, rows) = (col.clone(), shared.rows.clone());
                    spec = spec.row_field(c.id.clone(), c.title.search_text().unwrap_or(&c.id).to_owned(), move |&i| rows.with_row(i, |it| c.extract_key(it, i)).unwrap_or_default());
                }
            }
            for pid in &state.pivot_columns {
                if let Some(col) = shared.all_columns.iter().find(|c| &c.id == pid) {
                    let (c, rows) = (col.clone(), shared.rows.clone());
                    spec = spec.pivot_field(c.id.clone(), c.title.search_text().unwrap_or(&c.id).to_owned(), move |&i| rows.with_row(i, |it| c.extract_key(it, i)).unwrap_or_default());
                }
            }
            for agg in vals_src {
                if let Some(col) = shared.all_columns.iter().find(|c| c.id == agg.column_id) {
                    let (c, rows, is_count) = (col.clone(), shared.rows.clone(), matches!(agg.func, GridAggFunc::Count));
                    spec = spec.value(GridPivotValue::new(c.id.clone(), c.title.search_text().unwrap_or(&c.id).to_owned(), move |&i| {
                        rows.with_row(i, |it| if is_count && !c.numeric {
                            (!c.extract_display_text(it, i).trim().is_empty()).then_some(1.0)
                        } else { c.extract_numeric(it, i) }).flatten()
                    }, agg.func.clone()));
                }
            }
            if spec.values.is_empty() {
                spec = spec.value(GridPivotValue::new("__count", dl.aggregate_count.clone(), |_| Some(1.0), GridAggFunc::Count));
            }
            let result = build_pivot_core(&spec, |visit| { source_proj.for_each_source_orig(|i| visit(&i)); });
            let rows = Rc::new(result.rows);
            let entry = CachedLivePivot {
                hash: cache_hash, rows: Rc::clone(&rows), columns: result.columns.clone(), column_groups: result.column_groups.clone(),
                truncated_pivot_keys: result.truncated_pivot_keys, truncated_pivot_keys_capped: result.truncated_pivot_keys_capped,
            };
            let out = (rows, entry.columns.clone(), entry.column_groups.clone(), entry.truncated_pivot_keys, entry.truncated_pivot_keys_capped);
            *state.pivot_cache.borrow_mut() = Some(entry);
            out
        }
    };
    let grid = VirtualDataGrid::<GridPivotRow>::new(format!("{}-live-pivot", shared.key), columns, rows, |r| r.id.clone())
        .rows_version(cache_hash).column_groups(column_groups).virtual_columns(true)
        .row_height(shared.row_height).header_height(shared.header_height)
        .fill_height(true).bordered(false).cell_borders(shared.cell_borders).striped(shared.striped).show_footer(false).build(cx);
    let mut wrap = rune::col().key(format!("{}-live-pivot-wrap", shared.key)).w_full().grow(1.0).min_w(0.0).min_h(0.0);
    if truncated > 0 {
        let theme = cx.theme();
        wrap = wrap.child(rune::row().key(format!("{}-live-pivot-trunc-banner", shared.key)).w_full().shrink_by(0.0).px(10.0).py(5.0).gap(6.0).center_y()
            .fill(theme.warning.bg).border_sides([0.0, 0.0, 1.0, 0.0], theme.warning.border)
            .child(rune::el().w(6.0).h(6.0).radius(3.0).shrink_by(0.0).fill(theme.warning.base))
            .child(rune::text(dl.format_pivot_columns_truncated(max_columns, truncated, capped)).font(theme.font_sm()).color(theme.color_text).truncate()));
    }
    wrap.child(grid)
}
