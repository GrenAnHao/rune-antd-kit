//! AG Grid Enterprise Find parity: full-grid text search, regex/whole-word/case options,
//! wrap-around navigation, and `TextHighlight`.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use rune::{Color, El, TextHighlight, Tx};
use antd_primitives::context::UiCtx;
use antd_primitives::primitives::SelectionMode;
use antd_tokens::theme::AntTheme;
use crate::data_grid::model::row_model::DisplayRowRef;
use crate::data_grid::query::regex_lite::{RegexScratch, SafeRegex, is_whole_word_boundary};
use crate::data_grid::query::search_cache::ensure_orig_for_shared;
use crate::data_grid::state::update_grid_state_in_place;
use crate::data_grid::{GridShared, GridStoreState, grid_cell_key, grid_focus_key, grid_row_element_key, grid_viewport_key, update_grid_state};

mod bar;
pub(crate) use bar::{build_find_bar, build_find_search_input};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct GridFindOptions { pub case_sensitive: bool, pub whole_word: bool, pub regex: bool, pub include_group_rows: bool, pub include_pinned_rows: bool }
impl GridFindOptions {
    pub const fn new() -> Self { Self { case_sensitive: false, whole_word: false, regex: false, include_group_rows: false, include_pinned_rows: false } }
    pub const fn case_sensitive(mut self, v: bool) -> Self { self.case_sensitive = v; self }
    pub const fn whole_word(mut self, v: bool) -> Self { self.whole_word = v; self }
    pub const fn regex(mut self, v: bool) -> Self { self.regex = v; self }
    pub const fn include_group_rows(mut self, v: bool) -> Self { self.include_group_rows = v; self }
    pub const fn include_pinned_rows(mut self, v: bool) -> Self { self.include_pinned_rows = v; self }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridFindMatch { pub display_row: usize, pub orig_index: usize, pub col_index: usize, pub column_id: String, pub row_id: String, pub num_in_match: usize, pub num_overall: usize }
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GridFindState { pub search_value: String, pub case_sensitive: bool, pub total_matches: usize, pub active_match: Option<usize> }
#[derive(Clone, Debug, PartialEq, Eq)]
struct FindCacheKey { query: String, options: GridFindOptions, projection_hash: u64, columns_hash: u64, loaded_revision: u64, version: u64 }
#[derive(Clone, Debug)] pub(crate) struct ActiveFind { pub(crate) matched: GridFindMatch, pub(crate) cell_key: String }
#[derive(Clone, Debug)]
struct FindCellMatch { display_row: usize, orig_index: usize, col_index: usize, column_id: String, row_id: String, cell_key: String, count: usize, start_overall: usize }
#[derive(Clone, Debug)]
struct FindIndex { query: String, options: GridFindOptions, compiled_regex: Option<Rc<SafeRegex>>, cells: Vec<FindCellMatch>, total_matches: usize }

impl FindIndex {
    fn cell_at(&self, display_row: usize, col_index: usize) -> Option<&FindCellMatch> {
        self.cells.get(self.cells.binary_search_by_key(&(display_row, col_index), |c| (c.display_row, c.col_index)).ok()?)
    }
    fn match_at(&self, num: usize) -> Option<ActiveFind> {
        if num == 0 || num > self.total_matches { return None; }
        let cell = self.cells.get(self.cells.partition_point(|c| c.start_overall <= num).checked_sub(1)?)?;
        (num >= cell.start_overall && num < cell.start_overall + cell.count).then(|| ActiveFind {
            matched: GridFindMatch { display_row: cell.display_row, orig_index: cell.orig_index, col_index: cell.col_index, column_id: cell.column_id.clone(), row_id: cell.row_id.clone(), num_in_match: num - cell.start_overall + 1, num_overall: num },
            cell_key: cell.cell_key.clone(),
        })
    }
    fn relocate(&self, active: &ActiveFind) -> Option<ActiveFind> {
        let old = &active.matched;
        let cell = self.cells.iter().find(|c| c.row_id == old.row_id && c.column_id == old.column_id && c.count >= old.num_in_match)?;
        Some(ActiveFind {
            matched: GridFindMatch { display_row: cell.display_row, orig_index: cell.orig_index, col_index: cell.col_index, column_id: cell.column_id.clone(), row_id: cell.row_id.clone(), num_in_match: old.num_in_match, num_overall: cell.start_overall + old.num_in_match - 1 },
            cell_key: cell.cell_key.clone(),
        })
    }
}

#[derive(Debug, Default)] pub(crate) struct FindCache { key: Option<FindCacheKey>, index: Option<Rc<FindIndex>>, pub(crate) active: Option<ActiveFind> }
impl FindCache { pub(crate) fn match_counts(&self) -> (usize, usize) { (self.active.as_ref().map_or(0, |a| a.matched.num_overall), self.index.as_ref().map_or(0, |i| i.total_matches)) } }
pub(crate) struct FindRender { index: Rc<FindIndex>, active_overall: Option<usize> }

impl FindRender {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn apply_text_highlights(&self, text_el: El, value: &str, display_row: usize, col_index: usize, cell_key: &str, theme: &AntTheme) -> El {
        let Some(cell) = self.index.cell_at(display_row, col_index) else { return text_el };
        let ranges = find_match_ranges(value, &self.index.query, self.index.options, self.index.compiled_regex.as_deref());
        if ranges.is_empty() { return text_el; }
        let active_in_cell = self.active_overall.filter(|&n| n >= cell.start_overall && n < cell.start_overall + cell.count).map(|n| n - cell.start_overall + 1);
        let (match_bg, active_bg, fg) = if theme.dark { (Color::srgb(0xFFF04D), Color::srgb(0xFFA500), theme.color_bg_container) } else { (Color::srgb(0xFFFF00), Color::srgb(0xFFA500), theme.color_text) };
        let highlights: Vec<_> = ranges.into_iter().enumerate().map(|(idx, (s, e))| {
            let active = active_in_cell == Some(idx + 1);
            let hl = TextHighlight::new(s..e, if active { active_bg } else { match_bg }).color(fg).pad(1.0).radius(2.0).vpad(0.5).key(find_highlight_key(cell_key, idx));
            if active { hl.ring(theme.primary.base, 1.0) } else { hl }
        }).collect();
        text_el.text_highlights(highlights)
    }
}

pub(crate) fn find_highlight_key(cell_key: &str, index: usize) -> String { format!("{cell_key}-find-{index}") }
fn columns_hash<T: 'static>(shared: &GridShared<T>) -> u64 { let mut h = DefaultHasher::new(); for c in &shared.columns { c.def.id.hash(&mut h); } h.finish() }

fn find_match_ranges(text: &str, query: &str, opts: GridFindOptions, compiled_regex: Option<&SafeRegex>) -> Vec<(usize, usize)> {
    if query.is_empty() || text.is_empty() { return Vec::new(); }
    let mut ranges = if opts.regex {
        let own;
        let re = match compiled_regex { Some(r) => r, None => match SafeRegex::compile(query, opts.case_sensitive) { Ok(r) => { own = r; &own } Err(_) => return Vec::new() } };
        re.find_all(text)
    } else if opts.case_sensitive { substr_ranges(text, query) }
    else if query.is_ascii() && text.is_ascii() { substr_ranges(&text.to_ascii_lowercase(), &query.to_ascii_lowercase()) }
    else { unicode_ci_ranges(text, query) };
    if opts.whole_word { ranges.retain(|&(s, e)| is_whole_word_boundary(text, s, e)); }
    ranges
}

fn substr_ranges(hay: &str, needle: &str) -> Vec<(usize, usize)> {
    let (mut out, mut pos) = (Vec::new(), 0usize);
    while let Some(off) = hay[pos..].find(needle) { let s = pos + off; let e = s + needle.len(); out.push((s, e)); pos = e; }
    out
}

fn unicode_ci_ranges(text: &str, query: &str) -> Vec<(usize, usize)> {
    let (folded_q, mut folded, mut map) = (query.to_lowercase(), String::with_capacity(text.len()), Vec::with_capacity(text.len() + 1));
    for (orig_i, ch) in text.char_indices() {
        let (orig_end, lower) = (orig_i + ch.len_utf8(), ch.to_lowercase().collect::<String>());
        if lower.is_empty() { continue; }
        let start_f = folded.len(); folded.push_str(&lower);
        map.resize(start_f + 1, orig_i); map[start_f] = orig_i;
        let mut fpos = start_f;
        for lc in lower.chars() { fpos += lc.len_utf8(); map.resize(fpos + 1, orig_end); map[fpos] = orig_end; }
    }
    map.resize(folded.len() + 1, text.len()); map[folded.len()] = text.len();
    substr_ranges(&folded, &folded_q).into_iter().filter_map(|(fs, fe)| {
        let (s, e) = (map.get(fs).copied().unwrap_or(0), map.get(fe).copied().unwrap_or(text.len())); (s < e).then_some((s, e))
    }).collect()
}

fn count_matches(text: &str, query: &str, folded_q: &str, opts: GridFindOptions, compiled_regex: Option<&SafeRegex>, scratch: &mut Option<RegexScratch>) -> usize {
    if query.is_empty() || text.is_empty() { return 0; }
    if opts.regex { return match (compiled_regex, scratch.as_mut()) { (Some(re), Some(sc)) => re.count_with_scratch(text, opts.whole_word, sc), _ => 0 }; }
    if opts.whole_word { return find_match_ranges(text, query, opts, None).len(); }
    if opts.case_sensitive { return substr_count(text, query); }
    if query.is_ascii() && text.is_ascii() {
        let (h, n) = (text.as_bytes(), folded_q.as_bytes());
        if h.len() < n.len() { return 0; }
        let (mut count, mut i) = (0usize, 0usize);
        while i + n.len() <= h.len() {
            if h[i].to_ascii_lowercase() == n[0] && h[i + 1..i + n.len()].iter().zip(&n[1..]).all(|(a, b)| a.to_ascii_lowercase() == *b) { count += 1; i += n.len(); } else { i += 1; }
        }
        return count;
    }
    substr_count(&text.to_lowercase(), folded_q)
}

fn substr_count(hay: &str, needle: &str) -> usize {
    if needle.is_empty() || hay.len() < needle.len() { return 0; }
    let (mut count, mut pos) = (0usize, 0usize);
    while let Some(off) = hay[pos..].find(needle) { count += 1; pos += off + needle.len(); }
    count
}

#[allow(clippy::too_many_arguments)]
fn push_cell_match(cells: &mut Vec<FindCellMatch>, total: &mut usize, grid_key: &str, display_row: usize, orig_index: usize, col_index: usize, column_id: &str, row_id: &str, count: usize) {
    if count == 0 { return; }
    cells.push(FindCellMatch { display_row, orig_index, col_index, column_id: column_id.to_owned(), row_id: row_id.to_owned(), cell_key: grid_cell_key(grid_key, row_id, column_id), count, start_overall: *total + 1 });
    *total += count;
}

fn build_index<T: 'static>(shared: &GridShared<T>, query: &str, opts: GridFindOptions) -> FindIndex {
    if let Some(hook) = &shared.on_server_find {
        let remote = hook(query, &opts);
        let (mut cells, mut total) = (Vec::with_capacity(remote.len()), 0usize);
        for m in remote { push_cell_match(&mut cells, &mut total, &shared.key, m.display_row, m.orig_index, m.col_index, &m.column_id, &m.row_id, 1); }
        return FindIndex { query: query.to_owned(), options: opts, compiled_regex: None, cells, total_matches: total };
    }
    let compiled_regex = opts.regex.then(|| SafeRegex::compile(query, opts.case_sensitive).ok().map(Rc::new)).flatten();
    let mut scratch = compiled_regex.as_ref().map(|_| RegexScratch::new(64));
    let folded_q = if opts.case_sensitive { query.to_owned() } else { query.to_lowercase() };
    let cache_guard = (shared.search_cache_key != 0).then(|| shared.search_cache.borrow_mut()).and_then(|mut c| ensure_orig_for_shared(shared, &mut c).then_some(c));
    let cached = cache_guard.as_deref();
    let (mut cells, mut total, mut row_matches, mut buf) = (Vec::new(), 0usize, Vec::new(), String::new());
    for display_row in 0..shared.display.len() {
        if opts.include_group_rows && let Some(DisplayRowRef::Group(g)) = shared.display.node_at(display_row) {
            if let Some(c0) = shared.columns.first() { push_cell_match(&mut cells, &mut total, &shared.key, display_row, usize::MAX, c0.visual_col, &c0.def.id, &g.group_key, count_matches(&g.group_label, query, &folded_q, opts, compiled_regex.as_deref(), &mut scratch)); }
            for col in shared.columns.iter().skip(1) {
                if let Some(val) = g.agg_values.get(&col.def.id) { push_cell_match(&mut cells, &mut total, &shared.key, display_row, usize::MAX, col.visual_col, &col.def.id, &g.group_key, count_matches(val, query, &folded_q, opts, compiled_regex.as_deref(), &mut scratch)); }
            }
            continue;
        }
        let Some(orig_idx) = shared.display.data_orig_index(display_row) else { continue };
        if !shared.is_find_row_available(orig_idx) { continue; }
        row_matches.clear();
        let row_id = if let Some(cache) = cached && shared.get_find_text.is_none() {
            if orig_idx >= cache.len() { continue; }
            for ci in 0..shared.columns.len() {
                if let Some(t) = cache.cell(orig_idx, ci) { let c = count_matches(t, query, &folded_q, opts, compiled_regex.as_deref(), &mut scratch); if c > 0 { row_matches.push((ci, c)); } }
            }
            if row_matches.is_empty() { continue; }
            shared.row_key_at(orig_idx, None)
        } else {
            let mut rid_opt = None;
            shared.rows.with_row(orig_idx, |row_item| {
                for (ci, col) in shared.columns.iter().enumerate() {
                    buf.clear();
                    if let Some(gf) = &shared.get_find_text {
                        buf.push_str(&gf(row_item, orig_idx, &col.def.id));
                    } else {
                        col.def.write_text(row_item, orig_idx, &mut buf);
                    }
                    let c = count_matches(&buf, query, &folded_q, opts, compiled_regex.as_deref(), &mut scratch);
                    if c > 0 { if rid_opt.is_none() { rid_opt = shared.row_key_at(orig_idx, Some(row_item)); } row_matches.push((ci, c)); }
                }
            });
            if row_matches.is_empty() { continue; }
            rid_opt
        };
        if let Some(rid) = row_id {
            for &(ci, count) in &row_matches { if let Some(col) = shared.columns.get(ci) { push_cell_match(&mut cells, &mut total, &shared.key, display_row, orig_idx, col.visual_col, &col.def.id, &rid, count); } }
        }
    }
    if opts.include_pinned_rows {
        let base_row = shared.display.len();
        for (pi, &orig_idx) in shared.pinned_top_data_orig.iter().chain(shared.pinned_bottom_data_orig.iter()).enumerate() {
            shared.rows.with_row(orig_idx, |row_item| {
                let rid = shared.row_key_at(orig_idx, Some(row_item)).unwrap_or_else(|| orig_idx.to_string());
                for col in &shared.columns {
                    buf.clear(); col.def.write_text(row_item, orig_idx, &mut buf);
                    push_cell_match(&mut cells, &mut total, &shared.key, base_row + pi, orig_idx, col.visual_col, &col.def.id, &rid, count_matches(&buf, query, &folded_q, opts, compiled_regex.as_deref(), &mut scratch));
                }
            });
        }
    }
    cells.sort_by_key(|c| (c.display_row, c.col_index));
    FindIndex { query: query.to_owned(), options: opts, compiled_regex, cells, total_matches: total }
}

fn ensure_find_index<T: 'static>(shared: &GridShared<T>, state: &GridStoreState, cache: &mut FindCache) -> Option<Rc<FindIndex>> {
    let query = state.find_search.trim().to_owned();
    if query.is_empty() { cache.key = None; cache.index = None; cache.active = None; return None; }
    let key = FindCacheKey { query: query.clone(), options: state.find_options, projection_hash: shared.projection_hash, columns_hash: columns_hash(shared), loaded_revision: shared.infinite_loaded_revision(), version: state.find_cache_version };
    let query_changed = cache.key.as_ref().is_none_or(|o| o.query != query || o.options != state.find_options);
    if query_changed { cache.active = None; }
    if cache.key.as_ref() == Some(&key) { return cache.index.clone(); }
    let index = Rc::new(build_index(shared, &query, state.find_options));
    if !query_changed && let Some(active) = cache.active.clone() { cache.active = index.relocate(&active); }
    cache.key = Some(key); cache.index = Some(Rc::clone(&index)); Some(index)
}

pub(crate) fn sync_find<T: 'static>(shared: &GridShared<T>, state: &GridStoreState) -> Option<Rc<FindRender>> {
    let mut cache = state.find_cache.borrow_mut();
    Some(Rc::new(FindRender { index: ensure_find_index(shared, state, &mut cache)?, active_overall: cache.active.as_ref().map(|a| a.matched.num_overall) }))
}

fn navigate_index(index: &FindIndex, current: Option<&ActiveFind>, backwards: bool) -> Option<ActiveFind> {
    let total = index.total_matches; if total == 0 { return None; }
    index.match_at(match (current, backwards) {
        (None, false) => 1, (None, true) => total,
        (Some(a), false) => if a.matched.num_overall >= total { 1 } else { a.matched.num_overall + 1 },
        (Some(a), true) => if a.matched.num_overall <= 1 { total } else { a.matched.num_overall - 1 },
    })
}

fn reveal_active(grid_key: &str, active: &ActiveFind, tx: &mut Tx) {
    tx.scroll_center_highlight_unless_visible_in_instant(grid_viewport_key(grid_key), grid_row_element_key(grid_key, &active.matched.row_id), find_highlight_key(&active.cell_key, active.matched.num_in_match.saturating_sub(1)));
}

pub(crate) fn navigate_shared<T: 'static>(shared: &Rc<GridShared<T>>, backwards: bool, tx: &mut Tx) {
    let state = shared.store.get::<GridStoreState>(&shared.scope, &shared.key).unwrap_or_else(|| GridStoreState::new(shared.selection_mode));
    let mut cache = state.find_cache.borrow_mut();
    let Some(index) = ensure_find_index(shared, &state, &mut cache) else { cache.active = None; drop(cache); tx.instant(); return; };
    let next = navigate_index(&index, cache.active.as_ref(), backwards);
    cache.active = next.clone(); drop(cache);
    shared.update(|_| {});
    if let Some(a) = next { reveal_active(&shared.key, &a, tx); }
    tx.instant();
}

pub(crate) fn close_find_shared<T: 'static>(shared: &Rc<GridShared<T>>, clear_search: bool, tx: &mut Tx) {
    shared.update(|st| { st.find_bar_open = false; if clear_search { st.find_search.clear(); st.invalidate_find(); } });
    tx.focus(grid_focus_key(&shared.key), false); tx.instant();
}

fn state_snap(cx: &UiCtx, grid_key: &str) -> Option<GridStoreState> { cx.store().get::<GridStoreState>(cx.scope(), grid_key) }
fn navigate_store(cx: &UiCtx, grid_key: &str, backwards: bool, tx: &mut Tx) {
    let Some(state) = state_snap(cx, grid_key) else { return };
    let mut cache = state.find_cache.borrow_mut();
    let Some(index) = cache.index.clone() else { cache.active = None; return };
    let next = navigate_index(&index, cache.active.as_ref(), backwards);
    cache.active = next.clone(); drop(cache);
    update_grid_state_in_place(cx.store(), cx.scope(), grid_key, SelectionMode::Multiple, |_| {});
    if let Some(ref a) = next { reveal_active(grid_key, a, tx); }
    tx.instant();
}

pub fn find_next(cx: &UiCtx, grid_key: &str, tx: &mut Tx) { navigate_store(cx, grid_key, false, tx); }
pub fn find_previous(cx: &UiCtx, grid_key: &str, tx: &mut Tx) { navigate_store(cx, grid_key, true, tx); }
pub fn find_total_matches(cx: &UiCtx, grid_key: &str) -> usize { state_snap(cx, grid_key).and_then(|s| s.find_cache.borrow().index.as_ref().map(|i| i.total_matches)).unwrap_or(0) }
pub fn find_active_match(cx: &UiCtx, grid_key: &str) -> Option<GridFindMatch> { state_snap(cx, grid_key)?.find_cache.borrow().active.as_ref().map(|a| a.matched.clone()) }
pub fn find_go_to(cx: &UiCtx, grid_key: &str, match_num: usize, tx: &mut Tx) -> bool {
    let Some(state) = state_snap(cx, grid_key) else { return false };
    let mut cache = state.find_cache.borrow_mut();
    let Some(active) = cache.index.as_ref().and_then(|i| i.match_at(match_num)) else { return false };
    cache.active = Some(active.clone()); drop(cache);
    update_grid_state_in_place(cx.store(), cx.scope(), grid_key, SelectionMode::Multiple, |_| {});
    reveal_active(grid_key, &active, tx); tx.instant(); true
}
pub fn find_clear_active(cx: &UiCtx, grid_key: &str, tx: &mut Tx) {
    if let Some(s) = state_snap(cx, grid_key) {
        s.find_cache.borrow_mut().active = None;
        update_grid_state_in_place(cx.store(), cx.scope(), grid_key, SelectionMode::Multiple, |_| {});
        tx.instant();
    }
}
pub fn find_state(cx: &UiCtx, grid_key: &str) -> GridFindState {
    let Some(s) = state_snap(cx, grid_key) else { return GridFindState::default() };
    let (active, total) = s.find_cache.borrow().match_counts();
    GridFindState { search_value: s.find_search.clone(), case_sensitive: s.find_options.case_sensitive, total_matches: total, active_match: (active > 0).then_some(active) }
}
pub fn find_set_search_value(cx: &UiCtx, grid_key: &str, search_value: impl Into<String>, tx: &mut Tx) {
    let value = search_value.into();
    update_grid_state(cx.store(), cx.scope(), grid_key, SelectionMode::Multiple, |st| { if st.find_search != value { st.find_search = value; st.invalidate_find(); } });
    tx.instant();
}
pub fn find_set_options(cx: &UiCtx, grid_key: &str, options: GridFindOptions, tx: &mut Tx) {
    update_grid_state(cx.store(), cx.scope(), grid_key, SelectionMode::Multiple, |st| { if st.find_options != options { st.find_options = options; st.invalidate_find(); } });
    tx.instant();
}
pub fn find_refresh(cx: &UiCtx, grid_key: &str, tx: &mut Tx) {
    update_grid_state(cx.store(), cx.scope(), grid_key, SelectionMode::Multiple, |st| st.find_cache_version = st.find_cache_version.wrapping_add(1));
    tx.instant();
}
