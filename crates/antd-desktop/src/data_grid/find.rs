//! AG Grid Enterprise Find parity: full-grid text search across displayed data cells with
//! multi-match-per-cell counting, case sensitivity, wrap-around navigation, active-match
//! highlighting (`TextHighlight`), cache invalidation, and the optional localized Find bar
//! modeled on `agFindToolbarItem` / `FindService`.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use rune::{Color, El, TextHighlight, Tx};

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::SelectionMode;
use antd_tokens::theme::AntTheme;

mod bar;
pub(crate) use bar::{build_find_bar, build_find_search_input};

use super::{
    GridShared, GridStoreState, grid_row_element_key, grid_viewport_key, update_grid_state,
};

/// Find options mirroring AG Grid `findOptions` (case sensitivity).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct GridFindOptions {
    pub case_sensitive: bool,
}

impl GridFindOptions {
    pub const fn new() -> Self {
        Self { case_sensitive: false }
    }

    pub const fn case_sensitive(mut self, case_sensitive: bool) -> Self {
        self.case_sensitive = case_sensitive;
        self
    }
}

/// One find match location, equivalent to AG Grid `FindMatch`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridFindMatch {
    pub display_row: usize,
    pub orig_index: usize,
    pub col_index: usize,
    pub column_id: String,
    pub row_id: String,
    pub num_in_match: usize,
    pub num_overall: usize,
}

/// Snapshot of the current find state for a grid (`findGetState` parity).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GridFindState {
    pub search_value: String,
    pub case_sensitive: bool,
    pub total_matches: usize,
    pub active_match: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct FindCacheKey {
    query: String,
    case_sensitive: bool,
    projection_hash: u64,
    columns_hash: u64,
    loaded_revision: u64,
    version: u64,
}

#[derive(Clone, Debug)]
pub(crate) struct ActiveFind {
    pub(crate) matched: GridFindMatch,
    pub(crate) cell_key: String,
}

#[derive(Clone, Debug)]
struct FindCellMatch {
    display_row: usize,
    orig_index: usize,
    col_index: usize,
    column_id: String,
    row_id: String,
    cell_key: String,
    count: usize,
    start_overall: usize,
}

#[derive(Clone, Debug)]
struct FindIndex {
    query: String,
    case_sensitive: bool,
    cells: Vec<FindCellMatch>,
    total_matches: usize,
}

impl FindIndex {
    fn cell_at(&self, display_row: usize, col_index: usize) -> Option<&FindCellMatch> {
        let idx = self
            .cells
            .binary_search_by_key(&(display_row, col_index), |c| (c.display_row, c.col_index))
            .ok()?;
        Some(&self.cells[idx])
    }

    fn match_at(&self, num: usize) -> Option<ActiveFind> {
        if num == 0 || num > self.total_matches {
            return None;
        }
        let idx = self
            .cells
            .partition_point(|c| c.start_overall <= num)
            .checked_sub(1)?;
        let cell = self.cells.get(idx)?;
        if num >= cell.start_overall && num < cell.start_overall + cell.count {
            return Some(ActiveFind {
                matched: GridFindMatch {
                    display_row: cell.display_row,
                    orig_index: cell.orig_index,
                    col_index: cell.col_index,
                    column_id: cell.column_id.clone(),
                    row_id: cell.row_id.clone(),
                    num_in_match: num - cell.start_overall + 1,
                    num_overall: num,
                },
                cell_key: cell.cell_key.clone(),
            });
        }
        None
    }

    fn relocate(&self, active: &ActiveFind) -> Option<ActiveFind> {
        let old = &active.matched;
        let cell = self.cells.iter().find(|c| {
            c.row_id == old.row_id && c.column_id == old.column_id && c.count >= old.num_in_match
        })?;
        Some(ActiveFind {
            matched: GridFindMatch {
                display_row: cell.display_row,
                orig_index: cell.orig_index,
                col_index: cell.col_index,
                column_id: cell.column_id.clone(),
                row_id: cell.row_id.clone(),
                num_in_match: old.num_in_match,
                num_overall: cell.start_overall + old.num_in_match - 1,
            },
            cell_key: cell.cell_key.clone(),
        })
    }
}

/// Persistent per-grid find cache, stored behind `Rc<RefCell<_>>` like the cell flash tracker so
/// search scans never bump store epochs and active-match changes stay render-local.
#[derive(Debug, Default)]
pub(crate) struct FindCache {
    key: Option<FindCacheKey>,
    index: Option<Rc<FindIndex>>,
    pub(crate) active: Option<ActiveFind>,
}

impl FindCache {
    /// Returns `(active_match_overall, total_matches)` for toolbar/status rendering.
    pub(crate) fn match_counts(&self) -> (usize, usize) {
        let total = self.index.as_ref().map_or(0, |idx| idx.total_matches);
        let active = self.active.as_ref().map_or(0, |a| a.matched.num_overall);
        (active, total)
    }
}

/// Render-time view of find state attached to [`GridShared`](super::GridShared).
pub(crate) struct FindRender {
    index: Rc<FindIndex>,
    active_overall: Option<usize>,
}

impl FindRender {
    /// Applies AG Grid-style paint-only match highlights (`TextHighlight`) to a cell's text.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn apply_text_highlights(
        &self,
        text_el: El,
        value: &str,
        display_row: usize,
        col_index: usize,
        cell_key: &str,
        theme: &AntTheme,
    ) -> El {
        let Some(cell) = self.index.cell_at(display_row, col_index) else {
            return text_el;
        };
        let ranges = match_byte_ranges(value, &self.index.query, self.index.case_sensitive);
        if ranges.is_empty() {
            return text_el;
        }
        let active_in_cell = self.active_overall.and_then(|n| {
            if n >= cell.start_overall && n < cell.start_overall + cell.count {
                Some(n - cell.start_overall + 1)
            } else {
                None
            }
        });
        let (match_bg, active_bg, fg) = if theme.dark {
            (
                Color::srgb(0xFFF04D),
                Color::srgb(0xFFA500),
                theme.color_bg_container,
            )
        } else {
            (
                Color::srgb(0xFFFF00),
                Color::srgb(0xFFA500),
                theme.color_text,
            )
        };
        let highlights = ranges
            .iter()
            .enumerate()
            .map(|(idx, &(start, end))| {
                let active = active_in_cell == Some(idx + 1);
                let mut hl = TextHighlight::new(start..end, if active { active_bg } else { match_bg })
                    .color(fg)
                    .pad(1.0)
                    .radius(2.0)
                    .vpad(0.5)
                    .key(find_highlight_key(cell_key, idx));
                if active {
                    hl = hl.ring(theme.primary.base, 1.0);
                }
                hl
            })
            .collect::<Vec<_>>();
        text_el.text_highlights(highlights)
    }
}

pub(crate) fn find_highlight_key(cell_key: &str, index: usize) -> String {
    format!("{cell_key}-find-{index}")
}

fn columns_hash<T: 'static>(shared: &GridShared<T>) -> u64 {
    let mut h = DefaultHasher::new();
    for c in &shared.columns {
        c.def.id.hash(&mut h);
    }
    h.finish()
}

fn folded_query(query: &str, case_sensitive: bool) -> String {
    if case_sensitive {
        query.to_owned()
    } else {
        query.to_lowercase()
    }
}

fn count_substr(hay: &str, needle: &str) -> usize {
    if needle.is_empty() || hay.len() < needle.len() {
        return 0;
    }
    let mut count = 0;
    let mut pos = 0;
    while let Some(off) = hay[pos..].find(needle) {
        count += 1;
        pos += off + needle.len();
        if pos > hay.len() {
            break;
        }
    }
    count
}

fn count_ascii_ci(hay: &str, needle_lower: &str) -> usize {
    let (h, n) = (hay.as_bytes(), needle_lower.as_bytes());
    if n.is_empty() || h.len() < n.len() {
        return 0;
    }
    let (first, mut count, mut i) = (n[0], 0, 0);
    while i + n.len() <= h.len() {
        if h[i].to_ascii_lowercase() == first {
            let mut j = 1;
            while j < n.len() && h[i + j].to_ascii_lowercase() == n[j] {
                j += 1;
            }
            if j == n.len() {
                count += 1;
                i += n.len();
                continue;
            }
        }
        i += 1;
    }
    count
}

fn count_matches(text: &str, query: &str, folded_q: &str, case_sensitive: bool) -> usize {
    if query.is_empty() || text.is_empty() {
        return 0;
    }
    if case_sensitive {
        return count_substr(text, query);
    }
    if query.is_ascii() && text.is_ascii() {
        return count_ascii_ci(text, folded_q);
    }
    let folded = text.to_lowercase();
    count_substr(&folded, folded_q)
}

fn match_byte_ranges(text: &str, query: &str, case_sensitive: bool) -> Vec<(usize, usize)> {
    if query.is_empty() || text.is_empty() {
        return Vec::new();
    }
    if case_sensitive {
        let mut out = Vec::new();
        let mut pos = 0;
        while let Some(off) = text[pos..].find(query) {
            let start = pos + off;
            let end = start + query.len();
            out.push((start, end));
            pos = end;
        }
        return out;
    }
    if query.is_ascii() && text.is_ascii() {
        let folded_q = query.to_ascii_lowercase();
        let folded_t = text.to_ascii_lowercase();
        let mut out = Vec::new();
        let mut pos = 0;
        while let Some(off) = folded_t[pos..].find(&folded_q) {
            let start = pos + off;
            let end = start + folded_q.len();
            out.push((start, end));
            pos = end;
        }
        return out;
    }
    let folded_q = query.to_lowercase();
    let mut folded = String::new();
    let mut boundaries: Vec<(usize, usize)> = Vec::new();
    for (orig_i, ch) in text.char_indices() {
        let orig_end = orig_i + ch.len_utf8();
        let start_f = folded.len();
        let lower: String = ch.to_lowercase().collect();
        let char_count = lower.chars().count();
        if char_count == 0 {
            continue;
        }
        folded.push_str(&lower);
        boundaries.push((start_f, orig_i));
        let mut fpos = start_f;
        for lc in lower.chars() {
            fpos += lc.len_utf8();
            boundaries.push((fpos, orig_end));
        }
    }
    boundaries.push((folded.len(), text.len()));
    let mut map = vec![0usize; folded.len() + 1];
    for (f, o) in boundaries {
        if f <= folded.len() {
            map[f] = o;
        }
    }
    let mut out = Vec::new();
    let mut pos = 0;
    while let Some(off) = folded[pos..].find(&folded_q) {
        let fs = pos + off;
        let fe = fs + folded_q.len();
        let start = map.get(fs).copied().unwrap_or(0);
        let end = map.get(fe).copied().unwrap_or(text.len());
        if start < end {
            out.push((start, end));
        }
        pos = fe;
    }
    out
}

fn build_index<T: 'static>(shared: &GridShared<T>, query: &str, case_sensitive: bool) -> FindIndex {
    let folded_q = folded_query(query, case_sensitive);
    let cache_guard = if shared.search_cache_key != 0 {
        let mut cache = shared.search_cache.borrow_mut();
        if super::search_cache::ensure_orig_for_shared(shared, &mut cache) {
            Some(cache)
        } else {
            None
        }
    } else {
        None
    };
    let cached: Option<&super::search_cache::SearchTextCache> = cache_guard.as_deref();
    let mut cells = Vec::new();
    let mut total = 0usize;
    for display_row in 0..shared.display.len() {
        let Some(orig_idx) = shared.display.data_orig_index(display_row) else {
            continue;
        };
        if !shared.is_find_row_available(orig_idx) {
            continue;
        }
        let mut row_matches: Vec<(usize, usize)> = Vec::new();
        let row_id: Option<String>;
        if let Some(cache) = cached {
            if orig_idx >= cache.len() {
                continue;
            }
            for ci in 0..shared.columns.len() {
                let Some(text) = cache.cell(orig_idx, ci) else { continue };
                let count = count_matches(text, query, &folded_q, case_sensitive);
                if count > 0 {
                    row_matches.push((ci, count));
                }
            }
            if row_matches.is_empty() {
                continue;
            }
            row_id = shared.row_key_at(orig_idx, None);
        } else {
            let mut row_id_opt: Option<String> = None;
            shared.rows.with_row(orig_idx, |row_item| {
                for (ci, col_res) in shared.columns.iter().enumerate() {
                    let text = col_res.def.extract_text(row_item, orig_idx);
                    let count = count_matches(&text, query, &folded_q, case_sensitive);
                    if count > 0 {
                        if row_id_opt.is_none() {
                            row_id_opt = shared.row_key_at(orig_idx, Some(row_item));
                        }
                        row_matches.push((ci, count));
                    }
                }
            });
            if row_matches.is_empty() {
                continue;
            }
            row_id = row_id_opt;
        }
        let Some(row_id) = row_id else {
            continue;
        };
        for (ci, count) in row_matches {
            let Some(col_res) = shared.columns.get(ci) else {
                continue;
            };
            let cell_key = super::grid_cell_key(&shared.key, &row_id, &col_res.def.id);
            cells.push(FindCellMatch {
                display_row,
                orig_index: orig_idx,
                col_index: col_res.visual_col,
                column_id: col_res.def.id.clone(),
                row_id: row_id.clone(),
                cell_key,
                count,
                start_overall: total + 1,
            });
            total += count;
        }
    }
    cells.sort_by_key(|c| (c.display_row, c.col_index));
    FindIndex {
        query: query.to_owned(),
        case_sensitive,
        cells,
        total_matches: total,
    }
}

fn ensure_find_index<T: 'static>(
    shared: &GridShared<T>,
    state: &GridStoreState,
    cache: &mut FindCache,
) -> Option<Rc<FindIndex>> {
    let query = state.find_search.trim().to_owned();
    if query.is_empty() {
        cache.key = None;
        cache.index = None;
        cache.active = None;
        return None;
    }
    let key = FindCacheKey {
        query: query.clone(),
        case_sensitive: state.find_case_sensitive,
        projection_hash: shared.projection_hash,
        columns_hash: columns_hash(shared),
        loaded_revision: shared.infinite_loaded_revision(),
        version: state.find_cache_version,
    };
    let query_changed = cache.key.as_ref().is_none_or(|old| {
        old.query != query || old.case_sensitive != state.find_case_sensitive
    });
    if query_changed {
        cache.active = None;
    }
    if cache.key.as_ref() == Some(&key) {
        return cache.index.clone();
    }
    let index = Rc::new(build_index(shared, &query, state.find_case_sensitive));
    if !query_changed
        && let Some(active) = cache.active.clone()
    {
        cache.active = index.relocate(&active);
    }
    cache.key = Some(key);
    cache.index = Some(Rc::clone(&index));
    Some(index)
}

/// Synchronizes the find cache for the current build and returns the render-time handle.
pub(crate) fn sync_find<T: 'static>(
    shared: &GridShared<T>,
    state: &GridStoreState,
) -> Option<Rc<FindRender>> {
    let mut cache = state.find_cache.borrow_mut();
    let index = ensure_find_index(shared, state, &mut cache)?;
    let active_overall = cache.active.as_ref().map(|a| a.matched.num_overall);
    Some(Rc::new(FindRender { index, active_overall }))
}

fn navigate_index(
    index: &FindIndex,
    current: Option<&ActiveFind>,
    backwards: bool,
) -> Option<ActiveFind> {
    let total = index.total_matches;
    if total == 0 {
        return None;
    }
    let next = match (current, backwards) {
        (None, false) => 1,
        (None, true) => total,
        (Some(active), false) => {
            if active.matched.num_overall >= total {
                1
            } else {
                active.matched.num_overall + 1
            }
        }
        (Some(active), true) => {
            if active.matched.num_overall <= 1 {
                total
            } else {
                active.matched.num_overall - 1
            }
        }
    };
    index.match_at(next)
}

fn reveal_active_keys(grid_key: &str, active: &ActiveFind, tx: &mut Tx) {
    let viewport_key = grid_viewport_key(grid_key);
    let row_key = grid_row_element_key(grid_key, &active.matched.row_id);
    let hl_key = find_highlight_key(&active.cell_key, active.matched.num_in_match.saturating_sub(1));
    tx.scroll_center_highlight_unless_visible_in_instant(viewport_key, row_key, hl_key);
}

/// Navigates to the next/previous find match using a live [`GridShared`] handle (used by the
/// Find bar input and buttons, where the cache can be recomputed on demand).
pub(crate) fn navigate_shared<T: 'static>(
    shared: &Rc<GridShared<T>>,
    backwards: bool,
    tx: &mut Tx,
) {
    let state = shared
        .store
        .get::<GridStoreState>(&shared.scope, &shared.key)
        .unwrap_or_else(|| GridStoreState::new(shared.selection_mode));
    let mut cache = state.find_cache.borrow_mut();
    let Some(index) = ensure_find_index(shared, &state, &mut cache) else {
        cache.active = None;
        drop(cache);
        tx.instant();
        return;
    };
    let next = navigate_index(&index, cache.active.as_ref(), backwards);
    cache.active = next.clone();
    drop(cache);
    if let Some(active) = next {
        reveal_active_keys(&shared.key, &active, tx);
    }
    tx.instant();
}

/// Closes the find bar, optionally clearing the search query, and returns focus to the grid.
pub(crate) fn close_find_shared<T: 'static>(
    shared: &Rc<GridShared<T>>,
    clear_search: bool,
    tx: &mut Tx,
) {
    shared.update(|st| {
        st.find_bar_open = false;
        if clear_search {
            st.find_search.clear();
            st.invalidate_find();
        }
    });
    tx.focus(super::grid_focus_key(&shared.key), false);
    tx.instant();
}

fn state_snapshot(cx: &UiCtx, grid_key: &str) -> Option<GridStoreState> {
    cx.store().get::<GridStoreState>(cx.scope(), grid_key)
}

fn navigate_store(cx: &UiCtx, grid_key: &str, backwards: bool, tx: &mut Tx) -> Option<ActiveFind> {
    let state = state_snapshot(cx, grid_key)?;
    let mut cache = state.find_cache.borrow_mut();
    let Some(index) = cache.index.clone() else {
        cache.active = None;
        drop(cache);
        return None;
    };
    if index.total_matches == 0 {
        cache.active = None;
        drop(cache);
        tx.instant();
        return None;
    }
    let next = navigate_index(&index, cache.active.as_ref(), backwards);
    cache.active = next.clone();
    drop(cache);
    if let Some(ref active) = next {
        reveal_active_keys(grid_key, active, tx);
    }
    tx.instant();
    next
}

/// Moves to the next find match (wrapping around), equivalent to AG Grid `findNext`.
pub fn find_next(cx: &UiCtx, grid_key: &str, tx: &mut Tx) {
    let _ = navigate_store(cx, grid_key, false, tx);
}

/// Moves to the previous find match (wrapping around), equivalent to AG Grid `findPrevious`.
pub fn find_previous(cx: &UiCtx, grid_key: &str, tx: &mut Tx) {
    let _ = navigate_store(cx, grid_key, true, tx);
}

/// Returns the total number of find matches in the cached grid search (`findGetTotalMatches`).
pub fn find_total_matches(cx: &UiCtx, grid_key: &str) -> usize {
    state_snapshot(cx, grid_key)
        .and_then(|st| st.find_cache.borrow().index.as_ref().map(|idx| idx.total_matches))
        .unwrap_or(0)
}

/// Returns the active find match, if any (`findGetActiveMatch`).
pub fn find_active_match(cx: &UiCtx, grid_key: &str) -> Option<GridFindMatch> {
    let state = state_snapshot(cx, grid_key)?;
    let cache = state.find_cache.borrow();
    cache.active.as_ref().map(|a| a.matched.clone())
}

/// Navigates to a 1-based overall match number, equivalent to AG Grid `findGoTo`.
/// Returns `true` when the match number exists and became active.
pub fn find_go_to(cx: &UiCtx, grid_key: &str, match_num: usize, tx: &mut Tx) -> bool {
    let Some(state) = state_snapshot(cx, grid_key) else {
        return false;
    };
    let mut cache = state.find_cache.borrow_mut();
    let Some(index) = cache.index.clone() else {
        return false;
    };
    let Some(active) = index.match_at(match_num) else {
        return false;
    };
    cache.active = Some(active.clone());
    drop(cache);
    reveal_active_keys(grid_key, &active, tx);
    tx.instant();
    true
}

/// Clears the active match highlight without changing the search value (`findClearActive`).
pub fn find_clear_active(cx: &UiCtx, grid_key: &str, tx: &mut Tx) {
    let Some(state) = state_snapshot(cx, grid_key) else {
        return;
    };
    state.find_cache.borrow_mut().active = None;
    tx.instant();
}

/// Returns a snapshot of the grid find state (`findGetState`).
pub fn find_state(cx: &UiCtx, grid_key: &str) -> GridFindState {
    let Some(state) = state_snapshot(cx, grid_key) else {
        return GridFindState::default();
    };
    let cache = state.find_cache.borrow();
    GridFindState {
        search_value: state.find_search.clone(),
        case_sensitive: state.find_case_sensitive,
        total_matches: cache.index.as_ref().map_or(0, |idx| idx.total_matches),
        active_match: cache.active.as_ref().map(|a| a.matched.num_overall),
    }
}

/// Sets the find search query programmatically (`findSearchValue` parity), wiping active match.
pub fn find_set_search_value(
    cx: &UiCtx,
    grid_key: &str,
    search_value: impl Into<String>,
    tx: &mut Tx,
) {
    let value = search_value.into();
    update_grid_state(
        cx.store(),
        cx.scope(),
        grid_key,
        SelectionMode::Multiple,
        |st| {
            if st.find_search != value {
                st.find_search = value;
                st.invalidate_find();
            }
        },
    );
    tx.instant();
}

/// Updates find options programmatically (`findOptions` parity), wiping active match.
pub fn find_set_options(cx: &UiCtx, grid_key: &str, options: GridFindOptions, tx: &mut Tx) {
    update_grid_state(
        cx.store(),
        cx.scope(),
        grid_key,
        SelectionMode::Multiple,
        |st| {
            if st.find_case_sensitive != options.case_sensitive {
                st.find_case_sensitive = options.case_sensitive;
                st.invalidate_find();
            }
        },
    );
    tx.instant();
}

/// Forces a rescan of the find matches while keeping the active match when still valid
/// (`findRefresh` parity).
pub fn find_refresh(cx: &UiCtx, grid_key: &str, tx: &mut Tx) {
    update_grid_state(
        cx.store(),
        cx.scope(),
        grid_key,
        SelectionMode::Multiple,
        |st| {
            st.find_cache_version = st.find_cache_version.wrapping_add(1);
        },
    );
    tx.instant();
}
