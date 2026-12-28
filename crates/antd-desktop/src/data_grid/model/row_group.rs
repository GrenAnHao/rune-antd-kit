//! Row grouping projection: multi-level buckets, collapse state, and aggregation values.

use std::collections::{HashMap, hash_map::DefaultHasher};
use std::hash::{Hash, Hasher};

use crate::data_grid::model::column::GridColumn;
use crate::data_grid::model::row_model::{DisplayRowNode, GridAggFunc, GridRows, GroupFooterData, GroupRowData, format_number};
use crate::data_grid::model::value::GridAggEditStrategy;
use crate::data_grid::view::row_group_panel::GridTotalRowPosition;
use crate::data_grid::{GridShared, GridStoreState};

const MAX_GROUP_CACHE_ROWS: usize = 200_000;
const MAX_GROUP_CACHE_CELLS: usize = 2_000_000;

pub(crate) fn cacheable(row_count: usize, work_columns: usize) -> bool {
    row_count <= MAX_GROUP_CACHE_ROWS && row_count.saturating_mul(work_columns.max(1)) <= MAX_GROUP_CACHE_CELLS
}

#[derive(Debug, Default)]
pub(crate) struct GroupRowCache {
    key: u64,
    row_count: usize,
    group_ids: Vec<Vec<u32>>,
    group_labels: Vec<Vec<String>>,
    agg_values: Vec<Vec<Option<f64>>>,
}

impl GroupRowCache {
    fn clear(&mut self) { self.key = 0; self.row_count = 0; self.group_ids.clear(); self.group_labels.clear(); self.agg_values.clear(); }

    fn key_for<T: 'static>(shared: &GridShared<T>) -> u64 {
        if shared.search_cache_key == 0 { return 0; }
        let mut h = DefaultHasher::new();
        (shared.search_cache_key, &shared.effective_group_columns, &shared.effective_aggregations).hash(&mut h);
        h.finish()
    }

    fn ensure<T: 'static>(&mut self, key: u64, rows: &GridRows<T>, shared: &GridShared<T>, covered_rows: usize, group_cols: &[&GridColumn<T>]) -> bool {
        if key == 0 { self.clear(); return false; }
        let row_count = rows.len();
        if self.key == key && self.row_count == row_count { return true; }
        if !cacheable(row_count, group_cols.len().saturating_add(shared.effective_aggregations.len())) || covered_rows.saturating_mul(4) < row_count {
            self.clear(); return false;
        }
        self.key = key; self.row_count = row_count;
        self.group_ids = (0..group_cols.len()).map(|_| Vec::with_capacity(row_count)).collect();
        self.group_labels = (0..group_cols.len()).map(|_| Vec::new()).collect();
        self.agg_values = (0..shared.effective_aggregations.len()).map(|_| Vec::with_capacity(row_count)).collect();
        let agg_cols: Vec<Option<usize>> = shared.effective_aggregations.iter()
            .map(|a| shared.all_columns.iter().position(|c| c.id == a.column_id)).collect();
        let mut interners: Vec<HashMap<String, u32>> = (0..group_cols.len()).map(|_| HashMap::new()).collect();
        let mut buf = String::new();
        let intern_into = |gi: usize, val: &str, labels: &mut [Vec<String>], maps: &mut [HashMap<String, u32>], ids: &mut [Vec<u32>]| {
            let gid = match maps[gi].get(val) {
                Some(&id) => id,
                None => {
                    let id = labels[gi].len() as u32;
                    let owned = val.to_owned();
                    labels[gi].push(owned.clone());
                    maps[gi].insert(owned, id);
                    id
                }
            };
            ids[gi].push(gid);
        };
        let mut push_item = |i: usize, item: Option<&T>| {
            for (gi, gcol) in group_cols.iter().enumerate() {
                if let Some(it) = item { buf.clear(); gcol.write_text(it, i, &mut buf); intern_into(gi, &buf, &mut self.group_labels, &mut interners, &mut self.group_ids); }
                else { intern_into(gi, "", &mut self.group_labels, &mut interners, &mut self.group_ids); }
            }
            for (ai, col_idx) in agg_cols.iter().enumerate() {
                self.agg_values[ai].push(item.zip(*col_idx).and_then(|(it, ci)| shared.all_columns[ci].extract_numeric(it, i)));
            }
        };
        match rows {
            GridRows::Vec(v) => { for (i, item) in v.iter().enumerate() { push_item(i, Some(item)); } }
            GridRows::Slice(s) => { for (i, item) in s.iter().enumerate() { push_item(i, Some(item)); } }
            GridRows::Mutable(m) => m.with_slice(|v| { for (i, item) in v.iter().enumerate() { push_item(i, Some(item)); } }),
            _ => { for i in 0..row_count { if rows.with_row(i, |item| push_item(i, Some(item))).is_none() { push_item(i, None); } } }
        }
        true
    }
}

#[derive(Clone, Copy, Default)]
pub(in crate::data_grid) struct AggAcc {
    pub(in crate::data_grid) count: usize,
    sum: f64, min: f64, max: f64, first: Option<f64>, last: Option<f64>,
}

impl AggAcc {
    pub(in crate::data_grid) fn push(&mut self, n: f64) {
        if !n.is_finite() { return; }
        if self.count == 0 { self.min = n; self.max = n; self.first = Some(n); }
        else { self.min = f64::min(self.min, n); self.max = f64::max(self.max, n); }
        self.last = Some(n); self.count += 1; self.sum += n;
    }
    pub(in crate::data_grid) fn finish(&self, func: &GridAggFunc) -> Option<f64> {
        match func {
            GridAggFunc::Count => Some(self.count as f64),
            GridAggFunc::Sum => (self.count > 0).then_some(self.sum),
            GridAggFunc::Avg => (self.count > 0).then(|| self.sum / self.count as f64),
            GridAggFunc::Min => (self.count > 0).then_some(self.min),
            GridAggFunc::Max => (self.count > 0).then_some(self.max),
            GridAggFunc::First => self.first,
            GridAggFunc::Last => self.last,
            GridAggFunc::Custom(_) => None,
        }
    }
}

pub fn distribute_agg_edit(strategy: &GridAggEditStrategy, orig_indices: &[usize], col_id: &str, target: f64, current: &[f64]) -> Vec<f64> {
    if current.is_empty() || !target.is_finite() { return current.to_vec(); }
    match strategy {
        GridAggEditStrategy::None => current.to_vec(),
        GridAggEditStrategy::Equal => vec![target / current.len() as f64; current.len()],
        GridAggEditStrategy::Proportional => {
            let sum: f64 = current.iter().sum();
            if sum.abs() < 1e-12 { vec![target / current.len() as f64; current.len()] }
            else { let f = target / sum; current.iter().map(|v| v * f).collect() }
        }
        GridAggEditStrategy::DeltaToFirst => {
            let sum: f64 = current.iter().sum();
            let mut next = current.to_vec(); next[0] += target - sum; next
        }
        GridAggEditStrategy::Custom(f) => f(orig_indices, col_id, target, current),
    }
}

pub(in crate::data_grid) fn project_grouped<T: 'static>(
    rows: &GridRows<T>,
    sorted_orig: &[usize],
    shared: &GridShared<T>,
    state: &GridStoreState,
) -> Vec<DisplayRowNode> {
    let group_cols: Vec<&GridColumn<T>> = shared.effective_group_columns.iter()
        .filter_map(|id| shared.all_columns.iter().find(|c| &c.id == id)).collect();
    if group_cols.is_empty() {
        return sorted_orig.iter().map(|&orig_idx| DisplayRowNode::Data { orig_idx, depth: 0, has_children: false, expanded: false, tree_parent: None }).collect();
    }
    let cache_ok = state.group_row_cache.borrow_mut().ensure(GroupRowCache::key_for(shared), rows, shared, sorted_orig.len(), &group_cols);
    let cache_ref = state.group_row_cache.borrow();
    let cache_opt = cache_ok.then_some(&*cache_ref);

    #[allow(clippy::too_many_arguments)]
    fn emit_level<T: 'static>(
        rows: &GridRows<T>, shared: &GridShared<T>, state: &GridStoreState,
        group_cols: &[&GridColumn<T>], cache: Option<&GroupRowCache>,
        level: usize, parent_key: &str, indices: &[usize], out: &mut Vec<DisplayRowNode>,
    ) {
        let col = group_cols[level];
        let agg_cols: Vec<(usize, &str, &GridColumn<T>, &GridAggFunc)> = shared.effective_aggregations.iter().enumerate()
            .filter_map(|(ai, agg)| shared.all_columns.iter().find(|c| c.id == agg.column_id).map(|c| (ai, agg.column_id.as_str(), c, &agg.func)))
            .collect();
        let agg_n = agg_cols.len();
        let total_pos = shared.group_config.group_total_row;
        let has_children_level = level + 1 < group_cols.len();
        let emit_bucket = |label: &str, acc: &[AggAcc], list: &[usize], out: &mut Vec<DisplayRowNode>| {
            let group_key = if parent_key.is_empty() { format!("grp:{label}") } else { format!("{parent_key}/{label}") };
            let expanded = !state.expanded_groups.contains(&group_key);
            let mut agg_values = HashMap::with_capacity(agg_n);
            if !list.is_empty() {
                for (ai, (_, cid, acol, func)) in agg_cols.iter().enumerate() {
                    if let GridAggFunc::Custom(name) = func && let Some(cf) = shared.agg_funcs.get(name) {
                        let raw_vals: Vec<_> = list.iter().filter_map(|&oi| rows.with_row(oi, |r| acol.extract_raw_value(r, oi))).collect();
                        agg_values.insert((*cid).to_owned(), cf(&raw_vals).as_text());
                    } else if let Some(v) = acc[ai].finish(func) {
                        agg_values.insert((*cid).to_owned(), format_number(v, if acol.numeric { 1e-6 } else { 1e-4 }, 2));
                    }
                }
            }
            let emit_group = !(shared.group_hide_open_parents && expanded && has_children_level);
            let emit_top = expanded && total_pos == GridTotalRowPosition::Top;
            let emit_bot = expanded && total_pos == GridTotalRowPosition::Bottom;
            let need_recurse = expanded && has_children_level;
            let consume_here = !expanded || (!emit_top && !emit_bot && !need_recurse);
            if emit_group {
                if consume_here {
                    out.push(DisplayRowNode::Group(Box::new(GroupRowData { group_key, group_label: label.to_owned(), depth: level as u32, expanded, child_count: list.len(), agg_values })));
                    if expanded {
                        out.extend(list.iter().map(|&orig_idx| DisplayRowNode::Data { orig_idx, depth: (level + 1) as u32, has_children: false, expanded: false, tree_parent: None }));
                    }
                    return;
                }
                out.push(DisplayRowNode::Group(Box::new(GroupRowData { group_key: group_key.clone(), group_label: label.to_owned(), depth: level as u32, expanded, child_count: list.len(), agg_values: agg_values.clone() })));
            }
            if expanded {
                if emit_top {
                    out.push(DisplayRowNode::GroupFooter(Box::new(GroupFooterData { group_key: group_key.clone(), group_label: label.to_owned(), depth: level as u32, agg_values: agg_values.clone() })));
                }
                if need_recurse { emit_level(rows, shared, state, group_cols, cache, level + 1, &group_key, list, out); }
                else {
                    out.extend(list.iter().map(|&orig_idx| DisplayRowNode::Data { orig_idx, depth: (level + 1) as u32, has_children: false, expanded: false, tree_parent: None }));
                }
                if emit_bot {
                    out.push(DisplayRowNode::GroupFooter(Box::new(GroupFooterData { group_key, group_label: label.to_owned(), depth: level as u32, agg_values })));
                }
            }
        };
        if let Some(c) = cache {
            let ids = &c.group_ids[level];
            let labels = &c.group_labels[level];
            let mut id_to_bucket = vec![u32::MAX; labels.len()];
            let mut bucket_gids: Vec<u32> = Vec::with_capacity(labels.len().min(indices.len()));
            let mut counts: Vec<usize> = Vec::with_capacity(labels.len().min(indices.len()));
            let mut acc_flat: Vec<AggAcc> = Vec::with_capacity(labels.len().min(indices.len()).saturating_mul(agg_n));
            let mut row_buckets: Vec<u32> = Vec::with_capacity(indices.len());
            for &orig_idx in indices {
                let gid = ids[orig_idx];
                let slot = &mut id_to_bucket[gid as usize];
                let bi = if *slot == u32::MAX {
                    let bi = bucket_gids.len();
                    *slot = bi as u32;
                    bucket_gids.push(gid);
                    counts.push(1);
                    acc_flat.resize(acc_flat.len() + agg_n, AggAcc::default());
                    bi
                } else {
                    let bi = *slot as usize;
                    counts[bi] += 1;
                    bi
                };
                row_buckets.push(bi as u32);
                let base = bi * agg_n;
                for (ai, (agg_idx, ..)) in agg_cols.iter().enumerate() {
                    if let Some(n) = c.agg_values[*agg_idx][orig_idx] { acc_flat[base + ai].push(n); }
                }
            }
            let starts: Vec<usize> = std::iter::once(0).chain(counts.iter().scan(0usize, |acc, &cnt| { *acc += cnt; Some(*acc) })).collect();
            let (mut cursor, mut ordered) = (starts[..counts.len()].to_vec(), vec![0usize; indices.len()]);
            for (k, &orig_idx) in indices.iter().enumerate() { let bi = row_buckets[k] as usize; ordered[cursor[bi]] = orig_idx; cursor[bi] += 1; }
            for (bi, &gid) in bucket_gids.iter().enumerate() {
                emit_bucket(&labels[gid as usize], &acc_flat[bi * agg_n..(bi + 1) * agg_n], &ordered[starts[bi]..starts[bi + 1]], out);
            }
            return;
        }
        type GroupBucketVec = Vec<(String, Vec<AggAcc>)>;
        let (mut buckets, mut bucket_idx, mut counts, mut row_buckets): (GroupBucketVec, HashMap<String, usize>, Vec<usize>, Vec<usize>) =
            (Vec::new(), HashMap::new(), Vec::new(), Vec::with_capacity(indices.len()));
        let assign = |label: &str, buckets: &mut GroupBucketVec, bucket_idx: &mut HashMap<String, usize>, counts: &mut Vec<usize>, row_buckets: &mut Vec<usize>| {
            let bi = match bucket_idx.get(label) {
                Some(&bi) => { counts[bi] += 1; bi }
                None => {
                    let bi = buckets.len();
                    bucket_idx.insert(label.to_owned(), bi);
                    buckets.push((label.to_owned(), vec![AggAcc::default(); agg_n]));
                    counts.push(1); bi
                }
            };
            row_buckets.push(bi); bi
        };
        for &orig_idx in indices {
            if rows.with_row(orig_idx, |r| {
                let bi = assign(&col.extract_text(r, orig_idx), &mut buckets, &mut bucket_idx, &mut counts, &mut row_buckets);
                for (ai, (_, _, acol, _)) in agg_cols.iter().enumerate() {
                    if let Some(n) = acol.extract_numeric(r, orig_idx) { buckets[bi].1[ai].push(n); }
                }
            }).is_none() {
                assign("", &mut buckets, &mut bucket_idx, &mut counts, &mut row_buckets);
            }
        }
        let starts: Vec<usize> = std::iter::once(0).chain(counts.iter().scan(0usize, |acc, &c| { *acc += c; Some(*acc) })).collect();
        let (mut cursor, mut ordered) = (starts[..counts.len()].to_vec(), vec![0usize; indices.len()]);
        for (k, &orig_idx) in indices.iter().enumerate() { let bi = row_buckets[k]; ordered[cursor[bi]] = orig_idx; cursor[bi] += 1; }
        for (bi, (label, acc)) in buckets.into_iter().enumerate() {
            emit_bucket(&label, &acc, &ordered[starts[bi]..starts[bi + 1]], out);
        }
    }
    let mut out = Vec::with_capacity(sorted_orig.len() + sorted_orig.len().min(4096));
    emit_level(rows, shared, state, &group_cols, cache_opt, 0, "", sorted_orig, &mut out);
    out
}
