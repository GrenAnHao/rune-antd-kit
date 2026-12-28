//! Server-Side / Infinite Row Model with bounded LRU block cache.

use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet, hash_map::DefaultHasher};
use std::fmt;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use rune::{StateAccess, Tx};

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::SelectionMode;
use antd_primitives::store::WidgetStore;

use crate::data_grid::model::row_model::GridAggFunc;
use crate::data_grid::model::transaction::{GridTransaction, GridTransactionResult, apply_transaction_to_vec};
use crate::data_grid::query::filter_expr::GridMultiFilter;
use crate::data_grid::state::GridStoreState;
use crate::data_grid::{GridRows, GridSortState, VirtualDataGrid};

pub(crate) const MAX_LOADED_BLOCKS: usize = 64;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GridInfiniteFilterModel {
    pub filters: HashMap<String, Vec<String>>,
    pub floating_filters: HashMap<String, String>,
    pub multi_filters: HashMap<String, GridMultiFilter>,
    pub advanced_filter: String,
    pub quick_filter: String,
}

impl GridInfiniteFilterModel {
    pub fn is_empty(&self) -> bool {
        self.filters.is_empty() && self.floating_filters.is_empty() && self.multi_filters.is_empty()
            && self.advanced_filter.trim().is_empty() && self.quick_filter.trim().is_empty()
    }
    pub(crate) fn from_state(state: &GridStoreState) -> Self {
        Self {
            filters: state.filters.iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| (k.clone(), v.clone())).collect(),
            floating_filters: state.floating_filters.iter().filter(|(_, v)| !v.trim().is_empty()).map(|(k, v)| (k.clone(), v.clone())).collect(),
            multi_filters: state.multi_filters.iter().filter(|(_, g)| !g.conditions.is_empty()).map(|(k, g)| (k.clone(), g.clone())).collect(),
            advanced_filter: state.advanced_filter.trim().to_owned(),
            quick_filter: state.quick_filter.trim().to_owned(),
        }
    }
    pub(crate) fn content_hash(&self, h: &mut impl Hasher) {
        hash_map_sorted(&self.filters, h);
        hash_map_sorted(&self.floating_filters, h);
        hash_map_sorted(&self.multi_filters, h);
        self.advanced_filter.hash(h);
        self.quick_filter.hash(h);
    }
}

fn hash_map_sorted<V: Hash>(map: &HashMap<String, V>, h: &mut impl Hasher) {
    let mut keys: Vec<&String> = map.keys().collect();
    keys.sort();
    map.len().hash(h);
    for k in keys { k.hash(h); map[k].hash(h); }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GridInfiniteRequest {
    pub start_row: usize,
    pub end_row: usize,
    pub sort_model: Vec<GridSortState>,
    pub filter_model: GridInfiniteFilterModel,
    pub group_by: Vec<String>,
    pub group_keys: Vec<String>,
    pub pivot_mode: bool,
    pub pivot_cols: Vec<String>,
    pub value_cols: Vec<(String, GridAggFunc)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridInfiniteGroup {
    pub key: String,
    pub path: Vec<String>,
    pub label: String,
    pub child_count: usize,
    pub agg_values: HashMap<String, String>,
}
impl GridInfiniteGroup {
    pub fn new(path: Vec<String>, label: impl Into<String>, child_count: usize) -> Self {
        let key = if path.is_empty() { "grp:root".to_owned() } else { format!("grp:{}", path.join("/")) };
        Self { key, path, label: label.into(), child_count, agg_values: HashMap::new() }
    }
    pub fn agg(mut self, col_id: impl Into<String>, value: impl Into<String>) -> Self {
        self.agg_values.insert(col_id.into(), value.into()); self
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum GridInfiniteEntry<T> { Row(T), Group(GridInfiniteGroup) }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GridInfiniteGroupedResponse<T> {
    pub entries: Vec<GridInfiniteEntry<T>>,
    pub row_count: Option<usize>,
    pub last_block: bool,
    pub failed: bool,
    pub pinned_bottom_totals: Option<HashMap<String, String>>,
    pub pivot_result_columns: Vec<String>,
}
impl<T> GridInfiniteGroupedResponse<T> {
    pub fn new(entries: Vec<GridInfiniteEntry<T>>) -> Self {
        Self { entries, row_count: None, last_block: false, failed: false, pinned_bottom_totals: None, pivot_result_columns: Vec::new() }
    }
    named_option_setters!(with_row_count => row_count: usize);
    bool_setters!(last_block, failed);
    pub fn pinned_bottom_totals(mut self, totals: HashMap<String, String>) -> Self { self.pinned_bottom_totals = Some(totals); self }
    pub fn pivot_result_columns(mut self, cols: Vec<String>) -> Self { self.pivot_result_columns = cols; self }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GridInfiniteResponse<T> {
    pub rows: Vec<T>,
    pub row_count: Option<usize>,
    pub last_block: bool,
    pub failed: bool,
    pub pinned_bottom_totals: Option<HashMap<String, String>>,
    pub pivot_result_columns: Vec<String>,
}
impl<T> GridInfiniteResponse<T> {
    pub fn new(rows: Vec<T>) -> Self {
        Self { rows, row_count: None, last_block: false, failed: false, pinned_bottom_totals: None, pivot_result_columns: Vec::new() }
    }
    named_option_setters!(with_row_count => row_count: usize);
    bool_setters!(last_block, failed);
    pub fn pinned_bottom_totals(mut self, totals: HashMap<String, String>) -> Self { self.pinned_bottom_totals = Some(totals); self }
    pub fn pivot_result_columns(mut self, cols: Vec<String>) -> Self { self.pivot_result_columns = cols; self }
}

pub type GridInfiniteFetchFn<T> = Rc<dyn Fn(&GridInfiniteRequest) -> GridInfiniteResponse<T>>;
pub type GridInfiniteGroupedFetchFn<T> = Rc<dyn Fn(&GridInfiniteRequest) -> GridInfiniteGroupedResponse<T>>;

pub(crate) enum GridInfiniteFetch<T: 'static> { Flat(GridInfiniteFetchFn<T>), Grouped(GridInfiniteGroupedFetchFn<T>) }
impl<T: 'static> Clone for GridInfiniteFetch<T> {
    fn clone(&self) -> Self {
        match self { Self::Flat(f) => Self::Flat(Rc::clone(f)), Self::Grouped(f) => Self::Grouped(Rc::clone(f)) }
    }
}

pub(crate) enum CachedInfiniteEntry { Row(Rc<dyn Any>), Group(GridInfiniteGroup) }

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GridInfiniteStats {
    pub loaded_blocks: usize,
    pub loaded_rows: usize,
    pub fetch_count: usize,
    pub total_rows: Option<usize>,
    pub revision: u64,
    pub failed_block_count: usize,
    pub has_pinned_bottom_totals: bool,
    pub pivot_result_columns: Vec<String>,
}

pub(crate) struct GridInfiniteConfig<T: 'static> {
    pub block_size: usize,
    pub initial_count: Option<usize>,
    pub grouped: bool,
    pub fetch: GridInfiniteFetch<T>,
    pub row_getter: fn(&mut InfiniteCache, usize, &GridInfiniteModel, &GridInfiniteFetch<T>) -> Option<T>,
}
impl<T: 'static> GridInfiniteConfig<T> {
    pub(crate) fn new(
        block_size: usize, initial_count: Option<usize>, fetch: GridInfiniteFetch<T>,
        row_getter: fn(&mut InfiniteCache, usize, &GridInfiniteModel, &GridInfiniteFetch<T>) -> Option<T>,
    ) -> Self {
        Self { block_size: block_size.max(1), initial_count, grouped: matches!(fetch, GridInfiniteFetch::Grouped(_)), fetch, row_getter }
    }
}

impl<T: Clone + 'static> VirtualDataGrid<T> {
    pub fn infinite_row_model(mut self, block_size: usize, fetch: impl Fn(&GridInfiniteRequest) -> GridInfiniteResponse<T> + 'static) -> Self {
        self.infinite = Some(GridInfiniteConfig::new(block_size, self.infinite_initial_count, GridInfiniteFetch::Flat(Rc::new(fetch)), InfiniteCache::typed_get::<T>));
        self.infinite_grouped = false; self
    }
    pub fn server_side_row_model(self, block_size: usize, fetch: impl Fn(&GridInfiniteRequest) -> GridInfiniteResponse<T> + 'static) -> Self {
        self.infinite_row_model(block_size, fetch)
    }
    pub fn server_side_grouped_row_model(mut self, block_size: usize, fetch: impl Fn(&GridInfiniteRequest) -> GridInfiniteGroupedResponse<T> + 'static) -> Self {
        self.infinite = Some(GridInfiniteConfig::new(block_size, self.infinite_initial_count, GridInfiniteFetch::Grouped(Rc::new(fetch)), InfiniteCache::typed_get::<T>));
        self.infinite_grouped = true; self
    }
    pub fn infinite_grouped_row_model(self, block_size: usize, fetch: impl Fn(&GridInfiniteRequest) -> GridInfiniteGroupedResponse<T> + 'static) -> Self {
        self.server_side_grouped_row_model(block_size, fetch)
    }
    pub fn infinite_row_count(mut self, count: usize) -> Self {
        self.infinite_initial_count = Some(count);
        if let Some(cfg) = self.infinite.as_mut() { cfg.initial_count = Some(count); }
        self
    }
    pub fn infinite_datasource_id(mut self, id: u64) -> Self { self.infinite_datasource_id = id; self }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct GridInfiniteModel {
    pub sort_model: Vec<GridSortState>,
    pub filter_model: GridInfiniteFilterModel,
    pub group_by: Vec<String>,
    pub group_keys: Vec<String>,
    pub pivot_mode: bool,
    pub pivot_cols: Vec<String>,
    pub value_cols: Vec<(String, GridAggFunc)>,
}
impl GridInfiniteModel {
    pub(crate) fn from_state(state: &GridStoreState, group_by: &[String]) -> Self {
        Self {
            sort_model: state.sorts.clone(),
            filter_model: GridInfiniteFilterModel::from_state(state),
            group_by: group_by.to_vec(),
            group_keys: state.server_group_keys.clone(),
            pivot_mode: state.pivot_mode,
            pivot_cols: state.pivot_columns.clone(),
            value_cols: state.value_columns.iter().map(|v| (v.column_id.clone(), v.func.clone())).collect(),
        }
    }
    pub(crate) fn content_hash(&self) -> u64 {
        let mut h = DefaultHasher::new();
        self.sort_model.hash(&mut h); self.filter_model.content_hash(&mut h); self.group_by.hash(&mut h); self.group_keys.hash(&mut h);
        self.pivot_mode.hash(&mut h); self.pivot_cols.hash(&mut h);
        for (cid, f) in &self.value_cols { cid.hash(&mut h); f.hash(&mut h); }
        h.finish()
    }
}

pub(crate) struct InfiniteCache {
    type_id: TypeId, block_size: usize, grouped: bool, model_hash: u64,
    explicit_version: Option<u64>, datasource_id: u64, initial_count: Option<usize>,
    total: Option<usize>,
    loaded: HashMap<usize, Vec<CachedInfiniteEntry>>,
    lru_ticks: HashMap<usize, u64>,
    failed_blocks: HashSet<usize>,
    pinned_bottom_totals: Option<HashMap<String, String>>,
    pivot_result_columns: Vec<String>,
    route_versions: HashMap<Vec<String>, u64>,
    access_clock: u64,
    revision: u64, fetch_count: usize, last_block: bool,
}

impl fmt::Debug for InfiniteCache {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InfiniteCache").field("block_size", &self.block_size)
            .field("loaded_blocks", &self.loaded.len()).field("failed_blocks", &self.failed_blocks.len())
            .field("total", &self.total).field("revision", &self.revision).finish()
    }
}

impl InfiniteCache {
    pub(crate) fn new(type_id: TypeId, block_size: usize, grouped: bool, model_hash: u64, explicit_version: Option<u64>, datasource_id: u64, initial_count: Option<usize>) -> Self {
        Self {
            type_id, block_size: block_size.max(1), grouped, model_hash, explicit_version, datasource_id, initial_count,
            total: initial_count, loaded: HashMap::new(), lru_ticks: HashMap::new(), failed_blocks: HashSet::new(),
            pinned_bottom_totals: None, pivot_result_columns: Vec::new(), route_versions: HashMap::new(),
            access_clock: 0, revision: 1, fetch_count: 0, last_block: false,
        }
    }
    // Cache-key equality check across all fields identifying an infinite-scroll block store.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn matches(&self, type_id: TypeId, block_size: usize, grouped: bool, model_hash: u64, explicit_version: Option<u64>, datasource_id: u64, initial_count: Option<usize>) -> bool {
        self.type_id == type_id && self.block_size == block_size.max(1) && self.grouped == grouped && self.model_hash == model_hash
            && self.explicit_version == explicit_version && self.datasource_id == datasource_id && self.initial_count == initial_count
    }
    pub(crate) fn apply_initial_count(&mut self, count: Option<usize>) { if self.total.is_none() && count.is_some() { self.total = count; } }
    pub(crate) fn reset(&mut self) {
        self.loaded.clear(); self.lru_ticks.clear(); self.failed_blocks.clear();
        self.total = self.initial_count; self.last_block = false;
        self.pinned_bottom_totals = None; self.pivot_result_columns.clear();
        self.revision = self.revision.wrapping_add(1);
    }
    pub(crate) fn refresh_route(&mut self, route: Option<&[String]>, purge: bool) {
        if let Some(r) = route {
            let v = self.route_versions.entry(r.to_vec()).or_insert(0);
            *v = v.wrapping_add(1);
            if purge {
                self.loaded.clear();
                self.lru_ticks.clear();
                self.failed_blocks.clear();
                self.last_block = false;
            }
        } else if purge {
            self.reset();
            return;
        }
        self.revision = self.revision.wrapping_add(1);
    }
    pub(crate) fn retry_failed(&mut self) -> usize {
        let count = self.failed_blocks.len();
        for b in self.failed_blocks.drain() {
            self.loaded.remove(&b);
            self.lru_ticks.remove(&b);
        }
        if count > 0 { self.revision = self.revision.wrapping_add(1); }
        count
    }
    pub(crate) fn pinned_bottom_totals(&self) -> Option<&HashMap<String, String>> {
        self.pinned_bottom_totals.as_ref()
    }
    pub(crate) fn revision(&self) -> u64 { self.revision }
    pub(crate) fn is_row_loaded(&self, index: usize) -> bool {
        if self.total.is_some_and(|t| index >= t) { return false; }
        let block = index / self.block_size;
        self.loaded.get(&block).is_some_and(|rows| index - block.saturating_mul(self.block_size) < rows.len())
    }
    pub(crate) fn stats(&self) -> GridInfiniteStats {
        GridInfiniteStats {
            loaded_blocks: self.loaded.len(),
            loaded_rows: self.loaded.values().map(Vec::len).sum(),
            fetch_count: self.fetch_count,
            total_rows: self.total,
            revision: self.revision,
            failed_block_count: self.failed_blocks.len(),
            has_pinned_bottom_totals: self.pinned_bottom_totals.is_some(),
            pivot_result_columns: self.pivot_result_columns.clone(),
        }
    }
    pub(crate) fn apply_transaction<T: Clone + 'static>(&mut self, tx: GridTransaction<T>, row_key: &dyn Fn(&T) -> String) -> GridTransactionResult {
        if self.grouped { return GridTransactionResult::default(); }
        let mut keys: Vec<usize> = self.loaded.keys().copied().collect();
        keys.sort_unstable();
        if keys.is_empty() { return GridTransactionResult::default(); }
        let mut flat: Vec<T> = Vec::new();
        for &b in &keys {
            if let Some(entries) = self.loaded.get(&b) {
                for e in entries {
                    if let CachedInfiniteEntry::Row(r) = e && let Some(v) = (r.as_ref() as &dyn Any).downcast_ref::<T>() {
                        flat.push(v.clone());
                    }
                }
            }
        }
        let prev_len = flat.len();
        let res = apply_transaction_to_vec(&mut flat, tx, row_key);
        let delta = flat.len() as isize - prev_len as isize;
        let mut cursor = 0usize;
        for &b in &keys {
            if cursor >= flat.len() { self.loaded.remove(&b); self.lru_ticks.remove(&b); continue; }
            let end = (cursor + self.block_size).min(flat.len());
            let entries = flat[cursor..end].iter().cloned().map(|x| CachedInfiniteEntry::Row(Rc::new(x) as Rc<dyn Any>)).collect();
            self.loaded.insert(b, entries);
            cursor = end;
        }
        while cursor < flat.len() {
            let b = cursor / self.block_size;
            let end = (cursor + self.block_size).min(flat.len());
            let entries = flat[cursor..end].iter().cloned().map(|x| CachedInfiniteEntry::Row(Rc::new(x) as Rc<dyn Any>)).collect();
            self.insert_block(b, entries);
            cursor = end;
        }
        if let Some(t) = self.total {
            self.total = Some((t as isize + delta).max(0) as usize);
        }
        if !res.added_ids.is_empty() || !res.updated_ids.is_empty() || !res.removed_ids.is_empty() {
            self.revision = self.revision.wrapping_add(1);
        }
        res
    }
    pub(crate) fn loaded_rows_in_first_block(&self) -> usize { self.loaded.get(&0).map_or(0, Vec::len) }
    pub(crate) fn set_total_if_unknown(&mut self, total: usize) { if self.total.is_none() { self.total = Some(total); } }

    fn insert_block(&mut self, block: usize, entries: Vec<CachedInfiniteEntry>) {
        if !self.loaded.contains_key(&block) && self.loaded.len() >= MAX_LOADED_BLOCKS
            && let Some((&evict_key, _)) = self.lru_ticks.iter().min_by_key(|&(_, tick)| *tick) {
                self.loaded.remove(&evict_key);
                self.lru_ticks.remove(&evict_key);
            }
        self.access_clock = self.access_clock.wrapping_add(1);
        self.lru_ticks.insert(block, self.access_clock);
        self.loaded.insert(block, entries);
    }

    fn touch(&mut self, block: usize) {
        self.access_clock = self.access_clock.wrapping_add(1);
        self.lru_ticks.insert(block, self.access_clock);
    }

    fn load_block<T: 'static>(&mut self, block: usize, model: &GridInfiniteModel, fetch: &GridInfiniteFetch<T>) {
        if self.loaded.contains_key(&block) { self.touch(block); return; }
        let start = block.saturating_mul(self.block_size);
        if self.total.is_some_and(|t| start >= t) { self.insert_block(block, Vec::new()); return; }
        let end = self.total.map_or(start.saturating_add(self.block_size), |t| start.saturating_add(self.block_size).min(t.max(start)));
        if end == start { self.insert_block(block, Vec::new()); return; }
        let req = GridInfiniteRequest {
            start_row: start, end_row: end, sort_model: model.sort_model.clone(),
            filter_model: model.filter_model.clone(), group_by: model.group_by.clone(), group_keys: model.group_keys.clone(),
            pivot_mode: model.pivot_mode, pivot_cols: model.pivot_cols.clone(), value_cols: model.value_cols.clone(),
        };
        let (entries, row_count, last_block, failed, totals, pivot_cols) = match fetch {
            GridInfiniteFetch::Flat(f) => {
                let r = f(&req);
                let entries: Vec<CachedInfiniteEntry> = r.rows.into_iter().take(self.block_size).map(|x| CachedInfiniteEntry::Row(Rc::new(x) as Rc<dyn Any>)).collect();
                (entries, r.row_count, r.last_block, r.failed, r.pinned_bottom_totals, r.pivot_result_columns)
            }
            GridInfiniteFetch::Grouped(f) => {
                let r = f(&req);
                let entries: Vec<CachedInfiniteEntry> = r.entries.into_iter().take(self.block_size).map(|e| match e {
                    GridInfiniteEntry::Row(x) => CachedInfiniteEntry::Row(Rc::new(x) as Rc<dyn Any>),
                    GridInfiniteEntry::Group(g) => CachedInfiniteEntry::Group(g),
                }).collect();
                (entries, r.row_count, r.last_block, r.failed, r.pinned_bottom_totals, r.pivot_result_columns)
            }
        };
        self.fetch_count = self.fetch_count.wrapping_add(1);
        if failed {
            self.failed_blocks.insert(block);
            self.insert_block(block, Vec::new());
            self.revision = self.revision.wrapping_add(1);
            return;
        }
        self.failed_blocks.remove(&block);
        if let Some(t) = totals { self.pinned_bottom_totals = Some(t); }
        if !pivot_cols.is_empty() { self.pivot_result_columns = pivot_cols; }
        let inferred_end = start.saturating_add(entries.len());
        if let Some(count) = row_count { self.total = Some(count); }
        else if last_block || entries.len() < self.block_size {
            self.total = Some(self.total.map_or(inferred_end, |k| k.min(inferred_end)));
        }
        if last_block { self.last_block = true; }
        self.insert_block(block, entries);
        self.revision = self.revision.wrapping_add(1);
    }

    fn ensure_block_loaded<T: 'static>(&mut self, index: usize, model: &GridInfiniteModel, fetch: &GridInfiniteFetch<T>) -> Option<(usize, usize)> {
        if self.total.is_some_and(|t| index >= t) { return None; }
        let block = index / self.block_size;
        if !self.loaded.contains_key(&block) { self.load_block::<T>(block, model, fetch); } else { self.touch(block); }
        Some((block, index - block.saturating_mul(self.block_size)))
    }

    pub(crate) fn typed_get<T: Clone + 'static>(&mut self, index: usize, model: &GridInfiniteModel, fetch: &GridInfiniteFetch<T>) -> Option<T> {
        let (block, pos) = self.ensure_block_loaded::<T>(index, model, fetch)?;
        match self.loaded.get(&block)?.get(pos)? {
            CachedInfiniteEntry::Row(row) => (row.as_ref() as &dyn Any).downcast_ref::<T>().cloned(),
            CachedInfiniteEntry::Group(_) => None,
        }
    }

    pub(crate) fn typed_group<T: 'static>(&mut self, index: usize, model: &GridInfiniteModel, fetch: &GridInfiniteFetch<T>) -> Option<GridInfiniteGroup> {
        let (block, pos) = self.ensure_block_loaded::<T>(index, model, fetch)?;
        match self.loaded.get(&block)?.get(pos)? {
            CachedInfiniteEntry::Group(g) => Some(g.clone()),
            CachedInfiniteEntry::Row(_) => None,
        }
    }
}

impl<T: 'static> VirtualDataGrid<T> {
    pub(crate) fn prepare_infinite(&mut self, store: &WidgetStore, scope: &str, grid_key: &str, state: &GridStoreState) -> bool {
        let Some(cfg) = self.infinite.take() else { return false };
        let grouped = cfg.grouped;
        let model = GridInfiniteModel::from_state(state, &self.cfg.group_config.columns);
        let (model_hash, type_id, explicit_version, datasource_id, sel_mode) = (model.content_hash(), TypeId::of::<T>(), self.rows_version, self.infinite_datasource_id, self.cfg.selection_mode);
        let cache_rc = store.read_with::<GridStoreState, _>(scope, grid_key, |st| {
            let c = st.infinite_cache.as_ref()?;
            let b = c.borrow();
            (b.matches(type_id, cfg.block_size, cfg.grouped, model_hash, explicit_version, datasource_id, cfg.initial_count)
                && (b.total.is_some() || cfg.initial_count.is_none())).then(|| Rc::clone(c))
        }).flatten().or_else(|| store.update(scope, grid_key, || GridStoreState::new(sel_mode), |st| {
            let reuse = st.infinite_cache.as_ref().is_some_and(|c| c.borrow().matches(type_id, cfg.block_size, cfg.grouped, model_hash, explicit_version, datasource_id, cfg.initial_count));
            if !reuse {
                st.infinite_cache = Some(Rc::new(RefCell::new(InfiniteCache::new(type_id, cfg.block_size, cfg.grouped, model_hash, explicit_version, datasource_id, cfg.initial_count))));
                st.find_cache_version = st.find_cache_version.wrapping_add(1);
                st.cached_projection = None;
            } else if let Some(c) = &st.infinite_cache { c.borrow_mut().apply_initial_count(cfg.initial_count); }
        }).infinite_cache.clone());
        let Some(cache_rc) = cache_rc else { return false };
        let model_rc = Rc::new(model);
        {
            let mut cache = cache_rc.borrow_mut();
            cache.apply_initial_count(cfg.initial_count);
            if cache.total.is_none() && !cache.loaded.contains_key(&0) { cache.load_block::<T>(0, &model_rc, &cfg.fetch); }
            // Cap unknown-count probing to the LRU budget so block 0 stays resident.
            let mut next_block = 1usize;
            while cache.total.is_none() && !cache.last_block && next_block < MAX_LOADED_BLOCKS {
                cache.load_block::<T>(next_block, &model_rc, &cfg.fetch);
                next_block += 1;
            }
            if cache.total.is_none() {
                let loaded = cache.stats().loaded_rows.max(cache.loaded_rows_in_first_block());
                cache.set_total_if_unknown(loaded);
            }
        }
        let total = cache_rc.borrow().total.unwrap_or(0);
        let (cg, fg, getter, mr) = (Rc::clone(&cache_rc), cfg.fetch.clone(), cfg.row_getter, Rc::clone(&model_rc));
        self.rows = GridRows::dynamic(total, move |i| getter(&mut cg.borrow_mut(), i, &mr, &fg))
            .with_key_fn(|index, out| { use std::fmt::Write as _; let _ = write!(out, "i{index}"); });
        self.cfg.infinite_group_lookup = grouped.then(|| {
            let (cl, ml, fl) = (Rc::clone(&cache_rc), Rc::clone(&model_rc), cfg.fetch.clone());
            Rc::new(move |i| cl.borrow_mut().typed_group::<T>(i, &ml, &fl)) as Rc<dyn Fn(usize) -> Option<GridInfiniteGroup>>
        });
        self.rows_version = Some(0);
        true
    }
}

pub fn infinite_refresh(cx: &UiCtx, grid_key: &str, tx: &mut Tx) {
    let _ = cx.store().update(cx.scope(), grid_key, || GridStoreState::new(SelectionMode::Multiple), |st| {
        if let Some(c) = &st.infinite_cache { c.borrow_mut().reset(); }
        st.cached_projection = None;
        st.find_cache_version = st.find_cache_version.wrapping_add(1);
    });
    tx.instant();
}

/// Refreshes the SSRM store (optionally scoped to `route` and optionally purging cached blocks)
/// and fires `on_store_refreshed` if bound.
pub fn refresh_server_side(
    cx: &UiCtx,
    grid_key: &str,
    route: Option<&[String]>,
    purge: bool,
    sa: StateAccess<'_>,
    tx: &mut Tx,
) {
    let cb = cx.store().update(cx.scope(), grid_key, || GridStoreState::new(SelectionMode::Multiple), |st| {
        if let Some(c) = &st.infinite_cache { c.borrow_mut().refresh_route(route, purge); }
        st.cached_projection = None;
        st.find_cache_version = st.find_cache_version.wrapping_add(1);
    }).runtime_bridge.and_then(|b| b.fire_store_refreshed);
    if let Some(cb) = cb {
        cb(sa, route, tx);
    }
    tx.instant();
}

/// Clears failed SSRM block markers so the next render retries fetching them; returns retried count.
pub fn retry_server_side_loads(cx: &UiCtx, grid_key: &str, tx: &mut Tx) -> usize {
    let mut retried = 0usize;
    let _ = cx.store().update(cx.scope(), grid_key, || GridStoreState::new(SelectionMode::Multiple), |st| {
        if let Some(c) = &st.infinite_cache {
            retried = c.borrow_mut().retry_failed();
        }
        if retried > 0 {
            st.cached_projection = None;
            st.find_cache_version = st.find_cache_version.wrapping_add(1);
        }
    });
    if retried > 0 { tx.instant(); }
    retried
}

/// Applies an in-place transaction (`add`/`update`/`remove`) to cached SSRM blocks without a full purge.
pub fn apply_server_side_transaction<T: Clone + 'static>(
    cx: &UiCtx,
    grid_key: &str,
    transaction: GridTransaction<T>,
    row_key: impl Fn(&T) -> String,
    tx: &mut Tx,
) -> GridTransactionResult {
    let mut res = GridTransactionResult::default();
    let _ = cx.store().update(cx.scope(), grid_key, || GridStoreState::new(SelectionMode::Multiple), |st| {
        if let Some(c) = &st.infinite_cache {
            res = c.borrow_mut().apply_transaction(transaction, &row_key);
        }
        if !res.added_ids.is_empty() || !res.updated_ids.is_empty() || !res.removed_ids.is_empty() {
            st.cached_projection = None;
            st.find_cache_version = st.find_cache_version.wrapping_add(1);
        }
    });
    tx.instant();
    res
}

pub fn infinite_stats(cx: &UiCtx, grid_key: &str) -> GridInfiniteStats {
    cx.store().get::<GridStoreState>(cx.scope(), grid_key).and_then(|s| s.infinite_cache).map(|c| c.borrow().stats()).unwrap_or_default()
}

pub fn set_server_group_keys(cx: &UiCtx, grid_key: &str, keys: &[String], tx: &mut Tx) {
    crate::data_grid::update_grid_state(cx.store(), cx.scope(), grid_key, SelectionMode::Multiple, |st| {
        if st.server_group_keys != keys {
            st.server_group_keys = keys.to_vec();
            st.cached_projection = None;
            st.find_cache_version = st.find_cache_version.wrapping_add(1);
        }
    });
    tx.instant();
}

pub fn server_group_keys(cx: &UiCtx, grid_key: &str) -> Vec<String> {
    cx.store().get::<GridStoreState>(cx.scope(), grid_key).map(|s| s.server_group_keys).unwrap_or_default()
}
