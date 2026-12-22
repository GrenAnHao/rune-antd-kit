//! Row grouping projection: multi-level buckets, collapse state, and aggregation values.

use std::collections::HashMap;

use super::column::GridColumn;
use super::row_model::{DisplayRowNode, GridAggFunc, GridRows, GroupFooterData, GroupRowData};
use super::{GridShared, GridStoreState};

const MAX_GROUP_CACHE_ROWS: usize = 200_000;
const MAX_GROUP_CACHE_CELLS: usize = 2_000_000;

/// Returns whether a grouped projection of `row_count` rows requiring `work_columns` extracted
/// values per row stays within the bounded row-cache budget.
pub(crate) fn cacheable(row_count: usize, work_columns: usize) -> bool {
    row_count <= MAX_GROUP_CACHE_ROWS
        && row_count.saturating_mul(work_columns.max(1)) <= MAX_GROUP_CACHE_CELLS
}

#[derive(Debug, Default)]
pub(crate) struct GroupRowCache {
    key: u64,
    row_count: usize,
    group_texts: Vec<Vec<String>>,
    agg_values: Vec<Vec<Option<f64>>>,
}

impl GroupRowCache {
    fn clear(&mut self) {
        self.key = 0;
        self.row_count = 0;
        self.group_texts.clear();
        self.agg_values.clear();
    }

    fn key_for<T: 'static>(shared: &GridShared<T>) -> u64 {
        if shared.search_cache_key == 0 {
            return 0;
        }
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};
        let mut h = DefaultHasher::new();
        shared.search_cache_key.hash(&mut h);
        shared.effective_group_columns.hash(&mut h);
        shared.effective_aggregations.hash(&mut h);
        h.finish()
    }

    fn ensure<T: 'static>(
        &mut self,
        key: u64,
        rows: &GridRows<T>,
        shared: &GridShared<T>,
        covered_rows: usize,
        group_cols: &[(usize, &GridColumn<T>)],
    ) -> bool {
        if key == 0 {
            self.clear();
            return false;
        }
        let row_count = rows.len();
        if self.key == key && self.row_count == row_count {
            return true;
        }
        let work_columns = group_cols
            .len()
            .saturating_add(shared.effective_aggregations.len());
        if !cacheable(row_count, work_columns) || covered_rows.saturating_mul(4) < row_count {
            self.clear();
            return false;
        }
        self.key = key;
        self.row_count = row_count;
        // Each buffer needs its own capacity; cloned Vecs would start with capacity 0.
        self.group_texts = (0..group_cols.len())
            .map(|_| Vec::with_capacity(row_count))
            .collect();
        self.agg_values = (0..shared.effective_aggregations.len())
            .map(|_| Vec::with_capacity(row_count))
            .collect();
        let agg_cols: Vec<Option<usize>> = shared
            .effective_aggregations
            .iter()
            .map(|agg| shared.columns.iter().position(|c| c.def.id == agg.column_id))
            .collect();
        for i in 0..row_count {
            let placed = rows.with_row(i, |item| {
                for (gi, (ci, _)) in group_cols.iter().enumerate() {
                    self.group_texts[gi].push(shared.columns[*ci].def.extract_text(item, i));
                }
                for (ai, col_idx) in agg_cols.iter().enumerate() {
                    let val = col_idx.and_then(|ci| shared.columns[ci].def.extract_numeric(item, i));
                    self.agg_values[ai].push(val);
                }
            });
            if placed.is_none() {
                for group in &mut self.group_texts {
                    group.push(String::new());
                }
                for agg in &mut self.agg_values {
                    agg.push(None);
                }
            }
        }
        true
    }
}

#[derive(Clone, Copy, Default)]
struct AggAcc {
    count: usize,
    sum: f64,
    min: f64,
    max: f64,
    first: Option<f64>,
    last: Option<f64>,
}

impl AggAcc {
    fn push(&mut self, n: f64) {
        if self.count == 0 {
            self.min = n;
            self.max = n;
            self.first = Some(n);
        } else {
            self.min = f64::min(self.min, n);
            self.max = f64::max(self.max, n);
        }
        self.last = Some(n);
        self.count += 1;
        self.sum += n;
    }

    fn finish(&self, func: GridAggFunc) -> Option<f64> {
        match func {
            GridAggFunc::Count => Some(self.count as f64),
            GridAggFunc::Sum => (self.count > 0).then_some(self.sum),
            GridAggFunc::Avg => (self.count > 0).then(|| self.sum / self.count as f64),
            GridAggFunc::Min => (self.count > 0).then_some(self.min),
            GridAggFunc::Max => (self.count > 0).then_some(self.max),
            GridAggFunc::First => self.first,
            GridAggFunc::Last => self.last,
        }
    }
}

struct GroupBucket {
    label: String,
    acc: Vec<AggAcc>,
}

fn bucket_for(
    buckets: &mut Vec<GroupBucket>,
    bucket_index: &mut HashMap<String, usize>,
    counts: &mut Vec<usize>,
    row_buckets: &mut Vec<usize>,
    label: &str,
    agg_len: usize,
) -> usize {
    let bi = match bucket_index.get(label) {
        Some(&bi) => {
            counts[bi] += 1;
            bi
        }
        None => {
            let bi = buckets.len();
            bucket_index.insert(label.to_owned(), bi);
            buckets.push(GroupBucket {
                label: label.to_owned(),
                acc: vec![AggAcc::default(); agg_len],
            });
            counts.push(1);
            bi
        }
    };
    row_buckets.push(bi);
    bi
}

/// Groups sorted rows by `group_config.columns` (recursively for multi-level grouping),
/// computing aggregations and respecting collapse state.
pub(in crate::data_grid) fn project_grouped<T: 'static>(
    rows: &GridRows<T>,
    sorted_orig: &[usize],
    shared: &GridShared<T>,
    state: &GridStoreState,
) -> Vec<DisplayRowNode> {
    let columns = &shared.columns;
    let group_cols: Vec<(usize, &GridColumn<T>)> = shared
        .effective_group_columns
        .iter()
        .filter_map(|id| {
            columns
                .iter()
                .position(|c| &c.def.id == id)
                .map(|ci| (ci, &columns[ci].def))
        })
        .collect();
    if group_cols.is_empty() {
        return sorted_orig.iter().map(|&orig_idx| DisplayRowNode::Data {
            orig_idx, depth: 0, has_children: false, expanded: false, tree_parent: None,
        }).collect();
    }
    let cache_key = GroupRowCache::key_for(shared);
    let cache_available = {
        let mut cache = state.group_row_cache.borrow_mut();
        cache.ensure(cache_key, rows, shared, sorted_orig.len(), &group_cols)
    };
    let cache_ref = state.group_row_cache.borrow();
    let cache_opt = cache_available.then_some(&*cache_ref);
    #[allow(clippy::too_many_arguments)]
    fn emit_level<T: 'static>(
        rows: &GridRows<T>,
        shared: &GridShared<T>,
        state: &GridStoreState,
        group_cols: &[(usize, &GridColumn<T>)],
        cache: Option<&GroupRowCache>,
        level: usize,
        parent_key: &str,
        indices: &[usize],
        out: &mut Vec<DisplayRowNode>,
    ) {
        let (_, col) = group_cols[level];
        let agg_cols: Vec<(usize, &str, &GridColumn<T>, GridAggFunc, bool)> = shared
            .effective_aggregations
            .iter()
            .enumerate()
            .filter_map(|(ai, agg)| {
                let acol = shared.columns.iter().find(|c| c.def.id == agg.column_id)?;
                Some((ai, agg.column_id.as_str(), &acol.def, agg.func, acol.def.numeric))
            })
            .collect();
        let mut buckets: Vec<GroupBucket> = Vec::new();
        let mut bucket_index: HashMap<String, usize> = HashMap::new();
        let mut counts: Vec<usize> = Vec::new();
        let mut row_buckets: Vec<usize> = Vec::with_capacity(indices.len());
        for &orig_idx in indices {
            if let Some(c) = cache {
                let label = &c.group_texts[level][orig_idx];
                let bi = bucket_for(&mut buckets, &mut bucket_index, &mut counts, &mut row_buckets, label, agg_cols.len());
                for (ai, (agg_idx, _, _, _, _)) in agg_cols.iter().enumerate() {
                    if let Some(n) = c.agg_values[*agg_idx].get(orig_idx).copied().flatten() {
                        buckets[bi].acc[ai].push(n);
                    }
                }
                continue;
            }
            let placed = rows.with_row(orig_idx, |r| {
                let label = col.extract_text(r, orig_idx);
                let bi = bucket_for(&mut buckets, &mut bucket_index, &mut counts, &mut row_buckets, &label, agg_cols.len());
                for (ai, (_, _, acol, _, _)) in agg_cols.iter().enumerate() {
                    if let Some(n) = acol.extract_numeric(r, orig_idx) {
                        buckets[bi].acc[ai].push(n);
                    }
                }
            });
            if placed.is_none() {
                bucket_for(&mut buckets, &mut bucket_index, &mut counts, &mut row_buckets, "", agg_cols.len());
            }
        }
        // Contiguous per-bucket member slices via counting sort (no per-group Vec allocations).
        let starts: Vec<usize> = std::iter::once(0)
            .chain(counts.iter().scan(0usize, |acc, &c| { *acc += c; Some(*acc) }))
            .collect();
        let mut cursor = starts[..counts.len()].to_vec();
        let mut ordered: Vec<usize> = vec![0; indices.len()];
        for (k, &orig_idx) in indices.iter().enumerate() {
            let bi = row_buckets[k];
            ordered[cursor[bi]] = orig_idx;
            cursor[bi] += 1;
        }
        for (bi, GroupBucket { label, acc }) in buckets.into_iter().enumerate() {
            let list = &ordered[starts[bi]..starts[bi + 1]];
            let group_key = if parent_key.is_empty() {
                format!("grp:{label}")
            } else {
                format!("{parent_key}/{label}")
            };
            let expanded = !state.expanded_groups.contains(&group_key);
            let mut agg_values = HashMap::with_capacity(agg_cols.len());
            if !agg_cols.is_empty() && !list.is_empty() {
                for (ai, (_, cid, _, func, numeric)) in agg_cols.iter().enumerate() {
                    if let Some(v) = acc[ai].finish(*func) {
                        agg_values.insert(
                            (*cid).to_owned(),
                            super::row_model::format_number(v, if *numeric { 1e-6 } else { 1e-4 }, 2),
                        );
                    }
                }
            }
            out.push(DisplayRowNode::Group(Box::new(GroupRowData {
                group_key: group_key.clone(),
                group_label: label.clone(),
                depth: level as u32,
                expanded,
                child_count: list.len(),
                agg_values: agg_values.clone(),
            })));
            if expanded {
                if shared.group_config.group_total_row == super::row_group_panel::GridTotalRowPosition::Top {
                    out.push(DisplayRowNode::GroupFooter(Box::new(GroupFooterData {
                        group_key: group_key.clone(),
                        group_label: label.clone(),
                        depth: level as u32,
                        agg_values: agg_values.clone(),
                    })));
                }
                if level + 1 < group_cols.len() {
                    emit_level(
                        rows, shared, state, group_cols, cache, level + 1, &group_key, list, out,
                    );
                } else {
                    for &orig_idx in list {
                        out.push(DisplayRowNode::Data {
                            orig_idx,
                            depth: (level + 1) as u32,
                            has_children: false,
                            expanded: false,
                            tree_parent: None,
                        });
                    }
                }
                if shared.group_config.group_total_row == super::row_group_panel::GridTotalRowPosition::Bottom {
                    out.push(DisplayRowNode::GroupFooter(Box::new(GroupFooterData {
                        group_key,
                        group_label: label,
                        depth: level as u32,
                        agg_values,
                    })));
                }
            }
        }
    }
    let mut out = Vec::with_capacity(
        sorted_orig.len() + sorted_orig.len().min(4096),
    );
    emit_level(rows, shared, state, &group_cols, cache_opt, 0, "", sorted_orig, &mut out);
    out
}
