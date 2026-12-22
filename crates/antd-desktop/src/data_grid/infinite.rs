//! AG Grid Enterprise Server-Side / Infinite Row Model support.
//!
//! A data source callback receives [`GridInfiniteRequest`] block windows (`start_row..end_row`)
//! together with the active sort/filter model and returns [`GridInfiniteResponse`] rows plus an
//! optional total `row_count`. Blocks are cached per grid so scrolling back to a previously
//! visited region never refetches; changing sort/filter/quick-filter invalidates the cache and
//! refetches lazily only the visible blocks.

use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use rune::Tx;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::SelectionMode;
use antd_primitives::store::WidgetStore;

use super::filter_expr::GridMultiFilter;
use super::state::GridStoreState;
use super::{GridRows, GridSortState, VirtualDataGrid};

/// Filter model snapshot sent to a server-side data source alongside each block request.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GridInfiniteFilterModel {
    pub filters: HashMap<String, Vec<String>>,
    pub floating_filters: HashMap<String, String>,
    pub multi_filters: HashMap<String, GridMultiFilter>,
    pub advanced_filter: String,
    pub quick_filter: String,
}

impl GridInfiniteFilterModel {
    /// True when no filter condition is active.
    pub fn is_empty(&self) -> bool {
        self.filters.is_empty()
            && self.floating_filters.is_empty()
            && self.multi_filters.is_empty()
            && self.advanced_filter.trim().is_empty()
            && self.quick_filter.trim().is_empty()
    }

    pub(crate) fn from_state(state: &GridStoreState) -> Self {
        let filters = state
            .filters
            .iter()
            .filter(|(_, v)| !v.is_empty())
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let floating_filters = state
            .floating_filters
            .iter()
            .filter(|(_, v)| !v.trim().is_empty())
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let multi_filters = state
            .multi_filters
            .iter()
            .filter(|(_, g)| !g.conditions.is_empty())
            .map(|(k, g)| (k.clone(), g.clone()))
            .collect();
        Self {
            filters,
            floating_filters,
            multi_filters,
            advanced_filter: state.advanced_filter.trim().to_owned(),
            quick_filter: state.quick_filter.trim().to_owned(),
        }
    }

    pub(crate) fn content_hash(&self, h: &mut impl Hasher) {
        hash_map_in_order(&self.filters, h);
        hash_map_in_order(&self.floating_filters, h);
        hash_map_in_order(&self.multi_filters, h);
        self.advanced_filter.hash(h);
        self.quick_filter.hash(h);
    }
}

fn hash_map_in_order<V: Hash>(map: &HashMap<String, V>, h: &mut impl Hasher) {
    let mut keys: Vec<&String> = map.keys().collect();
    keys.sort();
    map.len().hash(h);
    for k in keys {
        k.hash(h);
        map[k].hash(h);
    }
}

/// Block request passed to an infinite/server-side data source callback.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GridInfiniteRequest {
    /// Inclusive first row index of the requested block.
    pub start_row: usize,
    /// Exclusive end row index of the requested block.
    pub end_row: usize,
    pub sort_model: Vec<GridSortState>,
    pub filter_model: GridInfiniteFilterModel,
    /// Row-group column IDs configured via `GridGroupConfig` (server-side grouping protocol).
    pub group_by: Vec<String>,
    /// Expanded group path values from root (`groupKeys` parity).
    pub group_keys: Vec<String>,
}

/// Group header row returned by a server-side grouped row model.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridInfiniteGroup {
    /// Unique DOM/group key (derived from `path`, e.g. `"grp:East"`).
    pub key: String,
    /// Group value path from root (`["East"]`, `["East", "Q1"]`, ...) sent back as `groupKeys`.
    pub path: Vec<String>,
    pub label: String,
    pub child_count: usize,
    /// Preformatted aggregation values keyed by column ID.
    pub agg_values: HashMap<String, String>,
}

impl GridInfiniteGroup {
    pub fn new(
        path: Vec<String>,
        label: impl Into<String>,
        child_count: usize,
    ) -> Self {
        let key = if path.is_empty() {
            "grp:root".to_owned()
        } else {
            format!("grp:{}", path.join("/"))
        };
        Self {
            key,
            path,
            label: label.into(),
            child_count,
            agg_values: HashMap::new(),
        }
    }

    pub fn agg(mut self, column_id: impl Into<String>, value: impl Into<String>) -> Self {
        self.agg_values.insert(column_id.into(), value.into());
        self
    }
}

/// Entry in a server-side grouped block response: either a group row or a leaf data row.
#[derive(Clone, Debug, PartialEq)]
pub enum GridInfiniteEntry<T> {
    Row(T),
    Group(GridInfiniteGroup),
}

/// Grouped block response for [`VirtualDataGrid::server_side_grouped_row_model`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GridInfiniteGroupedResponse<T> {
    pub entries: Vec<GridInfiniteEntry<T>>,
    pub row_count: Option<usize>,
    pub last_block: bool,
}

impl<T> GridInfiniteGroupedResponse<T> {
    pub fn new(entries: Vec<GridInfiniteEntry<T>>) -> Self {
        Self { entries, row_count: None, last_block: false }
    }

    named_option_setters!(with_row_count => row_count: usize);
    bool_setters!(last_block);
}

/// Rows returned for one block request.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GridInfiniteResponse<T> {
    pub rows: Vec<T>,
    /// Authoritative row count (required on the first response unless the request ends the data).
    pub row_count: Option<usize>,
    /// Set when this is the final block; used to infer `row_count` when omitted.
    pub last_block: bool,
}

impl<T> GridInfiniteResponse<T> {
    pub fn new(rows: Vec<T>) -> Self {
        Self { rows, row_count: None, last_block: false }
    }

    named_option_setters!(with_row_count => row_count: usize);
    bool_setters!(last_block);
}

/// Type-erased block fetch callback (`GridInfiniteDatasource` parity).
pub type GridInfiniteFetchFn<T> = Rc<dyn Fn(&GridInfiniteRequest) -> GridInfiniteResponse<T>>;
/// Type-erased grouped block fetch callback.
pub type GridInfiniteGroupedFetchFn<T> =
    Rc<dyn Fn(&GridInfiniteRequest) -> GridInfiniteGroupedResponse<T>>;

pub(crate) enum GridInfiniteFetch<T: 'static> {
    Flat(GridInfiniteFetchFn<T>),
    Grouped(GridInfiniteGroupedFetchFn<T>),
}

impl<T: 'static> Clone for GridInfiniteFetch<T> {
    fn clone(&self) -> Self {
        match self {
            Self::Flat(f) => Self::Flat(Rc::clone(f)),
            Self::Grouped(f) => Self::Grouped(Rc::clone(f)),
        }
    }
}

pub(crate) enum CachedInfiniteEntry {
    Row(Rc<dyn Any>),
    Group(GridInfiniteGroup),
}

/// Runtime statistics for the grid's infinite row cache.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GridInfiniteStats {
    pub loaded_blocks: usize,
    pub loaded_rows: usize,
    pub fetch_count: usize,
    pub total_rows: Option<usize>,
    pub revision: u64,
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
        block_size: usize,
        initial_count: Option<usize>,
        fetch: GridInfiniteFetch<T>,
        row_getter: fn(&mut InfiniteCache, usize, &GridInfiniteModel, &GridInfiniteFetch<T>) -> Option<T>,
    ) -> Self {
        let grouped = matches!(fetch, GridInfiniteFetch::Grouped(_));
        Self { block_size: block_size.max(1), initial_count, grouped, fetch, row_getter }
    }
}

impl<T: Clone + 'static> VirtualDataGrid<T> {
    /// Enables the AG Grid Enterprise Infinite / Server-Side Row Model.
    ///
    /// The callback is invoked lazily per visible block with the active sort/filter model; results
    /// are cached until the model changes, `rows_version` changes, or [`infinite_refresh`] is
    /// called. Rows should include `row_count` on the first response (or `.infinite_row_count(n)`).
    pub fn infinite_row_model(
        mut self,
        block_size: usize,
        fetch: impl Fn(&GridInfiniteRequest) -> GridInfiniteResponse<T> + 'static,
    ) -> Self {
        self.infinite = Some(GridInfiniteConfig::new(
            block_size,
            self.infinite_initial_count,
            GridInfiniteFetch::Flat(Rc::new(fetch)),
            InfiniteCache::typed_get::<T>,
        ));
        self.infinite_grouped = false;
        self
    }

    /// Alias for [`infinite_row_model`](Self::infinite_row_model) matching AG Grid's server-side
    /// row model naming.
    pub fn server_side_row_model(
        self,
        block_size: usize,
        fetch: impl Fn(&GridInfiniteRequest) -> GridInfiniteResponse<T> + 'static,
    ) -> Self {
        self.infinite_row_model(block_size, fetch)
    }

    /// Enables server-side grouping: fetch returns mixed [`GridInfiniteEntry::Group`] and
    /// [`GridInfiniteEntry::Row`] entries; requests carry `group_by` and expanded `group_keys`.
    pub fn server_side_grouped_row_model(
        mut self,
        block_size: usize,
        fetch: impl Fn(&GridInfiniteRequest) -> GridInfiniteGroupedResponse<T> + 'static,
    ) -> Self {
        self.infinite = Some(GridInfiniteConfig::new(
            block_size,
            self.infinite_initial_count,
            GridInfiniteFetch::Grouped(Rc::new(fetch)),
            InfiniteCache::typed_get::<T>,
        ));
        self.infinite_grouped = true;
        self
    }

    /// Alias for [`server_side_grouped_row_model`](Self::server_side_grouped_row_model).
    pub fn infinite_grouped_row_model(
        self,
        block_size: usize,
        fetch: impl Fn(&GridInfiniteRequest) -> GridInfiniteGroupedResponse<T> + 'static,
    ) -> Self {
        self.server_side_grouped_row_model(block_size, fetch)
    }

    /// Sets an upfront total row count so block 0 does not need to report `row_count`.
    /// Can be called before or after [`infinite_row_model`](Self::infinite_row_model).
    pub fn infinite_row_count(mut self, count: usize) -> Self {
        self.infinite_initial_count = Some(count);
        if let Some(cfg) = self.infinite.as_mut() {
            cfg.initial_count = Some(count);
        }
        self
    }

    /// Explicit data-source identity included in cache validation. Bump this (or `rows_version`)
    /// when the backing server data changes while sort/filter/page config stays identical.
    pub fn infinite_datasource_id(mut self, id: u64) -> Self {
        self.infinite_datasource_id = id;
        self
    }
}

/// Internal server request model (hashable snapshot of client sort/filter/group state).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct GridInfiniteModel {
    pub sort_model: Vec<GridSortState>,
    pub filter_model: GridInfiniteFilterModel,
    pub group_by: Vec<String>,
    pub group_keys: Vec<String>,
}

impl GridInfiniteModel {
    pub(crate) fn from_state(state: &GridStoreState, group_by: &[String]) -> Self {
        Self {
            sort_model: state.sorts.clone(),
            filter_model: GridInfiniteFilterModel::from_state(state),
            group_by: group_by.to_vec(),
            group_keys: state.server_group_keys.clone(),
        }
    }

    pub(crate) fn content_hash(&self) -> u64 {
        let mut h = DefaultHasher::new();
        self.sort_model.hash(&mut h);
        self.filter_model.content_hash(&mut h);
        self.group_by.hash(&mut h);
        self.group_keys.hash(&mut h);
        h.finish()
    }
}

/// Type-erased block cache stored per grid in `GridStoreState`.
pub(crate) struct InfiniteCache {
    type_id: TypeId,
    block_size: usize,
    grouped: bool,
    model_hash: u64,
    explicit_version: Option<u64>,
    datasource_id: u64,
    initial_count: Option<usize>,
    total: Option<usize>,
    loaded: HashMap<usize, Vec<CachedInfiniteEntry>>,
    revision: u64,
    fetch_count: usize,
    last_block: bool,
}

impl fmt::Debug for InfiniteCache {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InfiniteCache")
            .field("block_size", &self.block_size)
            .field("loaded_blocks", &self.loaded.len())
            .field("total", &self.total)
            .field("revision", &self.revision)
            .finish()
    }
}

impl InfiniteCache {
    pub(crate) fn new(
        type_id: TypeId,
        block_size: usize,
        grouped: bool,
        model_hash: u64,
        explicit_version: Option<u64>,
        datasource_id: u64,
        initial_count: Option<usize>,
    ) -> Self {
        Self {
            type_id,
            block_size: block_size.max(1),
            grouped,
            model_hash,
            explicit_version,
            datasource_id,
            initial_count,
            total: initial_count,
            loaded: HashMap::new(),
            revision: 1,
            fetch_count: 0,
            last_block: false,
        }
    }

    pub(crate) fn matches(
        &self,
        type_id: TypeId,
        block_size: usize,
        grouped: bool,
        model_hash: u64,
        explicit_version: Option<u64>,
        datasource_id: u64,
        initial_count: Option<usize>,
    ) -> bool {
        self.type_id == type_id
            && self.block_size == block_size.max(1)
            && self.grouped == grouped
            && self.model_hash == model_hash
            && self.explicit_version == explicit_version
            && self.datasource_id == datasource_id
            && self.initial_count == initial_count
    }

    pub(crate) fn apply_initial_count(&mut self, count: Option<usize>) {
        if self.total.is_none() && count.is_some() {
            self.total = count;
        }
    }

    pub(crate) fn reset(&mut self) {
        self.loaded.clear();
        self.total = self.initial_count;
        self.last_block = false;
        self.revision = self.revision.wrapping_add(1);
    }

    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }

    pub(crate) fn is_row_loaded(&self, index: usize) -> bool {
        if let Some(total) = self.total
            && index >= total
        {
            return false;
        }
        let block = index / self.block_size;
        let Some(rows) = self.loaded.get(&block) else {
            return false;
        };
        let pos = index - block.saturating_mul(self.block_size);
        pos < rows.len()
    }

    pub(crate) fn stats(&self) -> GridInfiniteStats {
        GridInfiniteStats {
            loaded_blocks: self.loaded.len(),
            loaded_rows: self.loaded.values().map(Vec::len).sum(),
            fetch_count: self.fetch_count,
            total_rows: self.total,
            revision: self.revision,
        }
    }

    pub(crate) fn loaded_rows_in_first_block(&self) -> usize {
        self.loaded.get(&0).map_or(0, Vec::len)
    }

    pub(crate) fn set_total_if_unknown(&mut self, total: usize) {
        if self.total.is_none() {
            self.total = Some(total);
        }
    }

    fn load_block<T: 'static>(
        &mut self,
        block: usize,
        model: &GridInfiniteModel,
        fetch: &GridInfiniteFetch<T>,
    ) {
        if self.loaded.contains_key(&block) {
            return;
        }
        let start = block.saturating_mul(self.block_size);
        if let Some(total) = self.total
            && start >= total
        {
            self.loaded.insert(block, Vec::new());
            return;
        }
        let window_end = start.saturating_add(self.block_size);
        let end = match self.total {
            Some(total) => window_end.min(total.max(start)),
            None => window_end,
        };
        if end == start {
            self.loaded.insert(block, Vec::new());
            return;
        }
        let request = GridInfiniteRequest {
            start_row: start,
            end_row: end,
            sort_model: model.sort_model.clone(),
            filter_model: model.filter_model.clone(),
            group_by: model.group_by.clone(),
            group_keys: model.group_keys.clone(),
        };
        let (entries, row_count, last_block) = match fetch {
            GridInfiniteFetch::Flat(fetch) => {
                let response = fetch(&request);
                let entries: Vec<CachedInfiniteEntry> = response
                    .rows
                    .into_iter()
                    .take(self.block_size)
                    .map(|row| CachedInfiniteEntry::Row(Rc::new(row) as Rc<dyn Any>))
                    .collect();
                (entries, response.row_count, response.last_block)
            }
            GridInfiniteFetch::Grouped(fetch) => {
                let response = fetch(&request);
                let entries: Vec<CachedInfiniteEntry> = response
                    .entries
                    .into_iter()
                    .take(self.block_size)
                    .map(|entry| match entry {
                        GridInfiniteEntry::Row(row) => {
                            CachedInfiniteEntry::Row(Rc::new(row) as Rc<dyn Any>)
                        }
                        GridInfiniteEntry::Group(group) => CachedInfiniteEntry::Group(group),
                    })
                    .collect();
                (entries, response.row_count, response.last_block)
            }
        };
        self.fetch_count = self.fetch_count.wrapping_add(1);
        let rows_len = entries.len();
        let inferred_end = start.saturating_add(rows_len);
        if let Some(count) = row_count {
            self.total = Some(count);
        } else if last_block || rows_len < self.block_size {
            self.total = Some(match self.total {
                Some(known) => known.min(inferred_end),
                None => inferred_end,
            });
        }
        if last_block {
            self.last_block = true;
        }
        self.loaded.insert(block, entries);
        self.revision = self.revision.wrapping_add(1);
    }

    fn ensure_block_loaded<T: 'static>(
        &mut self,
        index: usize,
        model: &GridInfiniteModel,
        fetch: &GridInfiniteFetch<T>,
    ) -> Option<(usize, usize)> {
        if let Some(total) = self.total
            && index >= total
        {
            return None;
        }
        let block = index / self.block_size;
        if !self.loaded.contains_key(&block) {
            self.load_block::<T>(block, model, fetch);
        }
        let pos = index - block.saturating_mul(self.block_size);
        Some((block, pos))
    }

    pub(crate) fn typed_get<T: Clone + 'static>(
        &mut self,
        index: usize,
        model: &GridInfiniteModel,
        fetch: &GridInfiniteFetch<T>,
    ) -> Option<T> {
        let (block, pos) = self.ensure_block_loaded::<T>(index, model, fetch)?;
        match self.loaded.get(&block)?.get(pos)? {
            CachedInfiniteEntry::Row(row) => {
                (row.as_ref() as &dyn Any).downcast_ref::<T>().cloned()
            }
            CachedInfiniteEntry::Group(_) => None,
        }
    }

    pub(crate) fn typed_group<T: 'static>(
        &mut self,
        index: usize,
        model: &GridInfiniteModel,
        fetch: &GridInfiniteFetch<T>,
    ) -> Option<GridInfiniteGroup> {
        let (block, pos) = self.ensure_block_loaded::<T>(index, model, fetch)?;
        match self.loaded.get(&block)?.get(pos)? {
            CachedInfiniteEntry::Group(group) => Some(group.clone()),
            CachedInfiniteEntry::Row(_) => None,
        }
    }
}

/// Prepares the infinite cache and replaces `self.rows` with a dynamic provider over that cache.
impl<T: 'static> VirtualDataGrid<T> {
    pub(crate) fn prepare_infinite(
        &mut self,
        store: &WidgetStore,
        scope: &str,
        grid_key: &str,
        state: &GridStoreState,
    ) -> bool {
        let Some(cfg) = self.infinite.take() else {
            return false;
        };
        let grouped = cfg.grouped;
        let model = GridInfiniteModel::from_state(state, &self.group_config.columns);
        let model_hash = model.content_hash();
        let type_id = TypeId::of::<T>();
        let explicit_version = self.rows_version;
        let datasource_id = self.infinite_datasource_id;
        let selection_mode = self.selection_mode;
        let cached = store
            .read_with::<GridStoreState, _>(scope, grid_key, |st| {
                let cache = st.infinite_cache.as_ref()?;
                let borrowed = cache.borrow();
                let matches = borrowed.matches(
                    type_id,
                    cfg.block_size,
                    cfg.grouped,
                    model_hash,
                    explicit_version,
                    datasource_id,
                    cfg.initial_count,
                );
                if matches && (borrowed.total.is_some() || cfg.initial_count.is_none()) {
                    Some(Rc::clone(cache))
                } else {
                    None
                }
            })
            .flatten();
        let cache_rc = match cached {
            Some(c) => Some(c),
            None => store
                .update(scope, grid_key, || GridStoreState::new(selection_mode), |st| {
                    let reuse = st.infinite_cache.as_ref().is_some_and(|cache| {
                        cache.borrow().matches(
                            type_id,
                            cfg.block_size,
                            cfg.grouped,
                            model_hash,
                            explicit_version,
                            datasource_id,
                            cfg.initial_count,
                        )
                    });
                    if !reuse {
                        st.infinite_cache = Some(Rc::new(RefCell::new(InfiniteCache::new(
                            type_id,
                            cfg.block_size,
                            cfg.grouped,
                            model_hash,
                            explicit_version,
                            datasource_id,
                            cfg.initial_count,
                        ))));
                        st.find_cache_version = st.find_cache_version.wrapping_add(1);
                        st.cached_projection = None;
                    } else if let Some(cache) = &st.infinite_cache {
                        cache.borrow_mut().apply_initial_count(cfg.initial_count);
                    }
                })
                .infinite_cache
                .clone(),
        };
        let Some(cache_rc) = cache_rc else {
            return false;
        };
        let model_rc = Rc::new(model);
        {
            let mut cache = cache_rc.borrow_mut();
            cache.apply_initial_count(cfg.initial_count);
            if cache.total.is_none() && !cache.loaded.contains_key(&0) {
                cache.load_block::<T>(0, &model_rc, &cfg.fetch);
            }
            if cache.total.is_none() && !cache.last_block {
                // Unknown row count: probe following blocks until the server reports the final
                // (short / last_block / row_count) block, capped defensively.
                let mut next_block = 1usize;
                while cache.total.is_none() && !cache.last_block && next_block < 4096 {
                    cache.load_block::<T>(next_block, &model_rc, &cfg.fetch);
                    next_block += 1;
                }
            }
            if cache.total.is_none() {
                let loaded = cache.stats().loaded_rows.max(cache.loaded_rows_in_first_block());
                cache.set_total_if_unknown(loaded);
            }
        }
        let total = cache_rc.borrow().total.unwrap_or(0);
        let cache_get = Rc::clone(&cache_rc);
        let fetch_get = cfg.fetch.clone();
        let getter = cfg.row_getter;
        let model_rows = Rc::clone(&model_rc);
        let fetch_rows = fetch_get.clone();
        self.rows = GridRows::dynamic(total, move |i| {
            let mut cache = cache_get.borrow_mut();
            getter(&mut cache, i, &model_rows, &fetch_rows)
        })
        .with_key_fn(|index, out| {
            use std::fmt::Write as _;
            let _ = write!(out, "i{index}");
        });
        // Group rows are resolved lazily from cached blocks; leaf rows still flow through the
        // dynamic GridRows getter above.
        self.infinite_group_lookup = if grouped {
            let cache_lookup = Rc::clone(&cache_rc);
            let model_lookup = Rc::clone(&model_rc);
            let fetch_lookup = fetch_get.clone();
            Some(Rc::new(move |i: usize| {
                let mut cache = cache_lookup.borrow_mut();
                cache.typed_group::<T>(i, &model_lookup, &fetch_lookup)
            }))
        } else {
            None
        };
        // Identity projection only depends on the current total (part of `GridRows::len`); lazy
        // block loads must not invalidate the display-row mapping. Fresh builder instances are
        // created per frame, so the user's `rows_version` cache key is never mutated.
        self.rows_version = Some(0);
        true
    }
}

/// Clears cached server-side blocks and forces the grid to refetch from block 0 on the next build.
pub fn infinite_refresh(cx: &UiCtx, grid_key: &str, tx: &mut Tx) {
    let store = cx.store().clone();
    let scope = cx.scope().to_owned();
    let key = grid_key.to_owned();
    let _ = store.update(&scope, &key, || GridStoreState::new(SelectionMode::Multiple), |st| {
        if let Some(cache) = &st.infinite_cache {
            cache.borrow_mut().reset();
        }
        st.cached_projection = None;
        st.find_cache_version = st.find_cache_version.wrapping_add(1);
    });
    tx.instant();
}

/// Returns cache statistics for a grid using [`infinite_row_model`](VirtualDataGrid::infinite_row_model).
pub fn infinite_stats(cx: &UiCtx, grid_key: &str) -> GridInfiniteStats {
    cx.store()
        .get::<GridStoreState>(cx.scope(), grid_key)
        .and_then(|st| st.infinite_cache)
        .map(|cache| cache.borrow().stats())
        .unwrap_or_default()
}

/// Sets the expanded server group path (`groupKeys`), refetching grouped blocks lazily.
pub fn set_server_group_keys(cx: &UiCtx, grid_key: &str, keys: &[String], tx: &mut Tx) {
    crate::data_grid::update_grid_state(
        cx.store(),
        cx.scope(),
        grid_key,
        SelectionMode::Multiple,
        |st| {
            if st.server_group_keys != keys {
                st.server_group_keys = keys.to_vec();
                st.cached_projection = None;
                st.find_cache_version = st.find_cache_version.wrapping_add(1);
            }
        },
    );
    tx.instant();
}

/// Returns the current expanded server group path.
pub fn server_group_keys(cx: &UiCtx, grid_key: &str) -> Vec<String> {
    cx.store()
        .get::<GridStoreState>(cx.scope(), grid_key)
        .map(|st| st.server_group_keys)
        .unwrap_or_default()
}
