//! Lazy, bounded per-grid search text cache shared by quick-filter, find, and exports.

use crate::data_grid::model::rows::GridRows;
use crate::data_grid::{GridShared, ResolvedColumn};

const MAX_CACHE_ROWS: usize = 200_000;
const MAX_CACHE_CELLS: usize = 2_000_000;
pub(crate) const CELL_SEP: char = '\u{1F}';

#[derive(Debug, Default)]
pub(crate) struct SearchTextCache {
    key: u64,
    orig_ready: bool,
    lower_ready: bool,
    row_count: usize,
    col_count: usize,
    orig: String,
    lower: String,
    offsets: Vec<(u32, u32)>,
    lower_row_starts: Vec<u32>,
}

impl SearchTextCache {
    pub(crate) fn invalidate(&mut self) {
        *self = Self::default();
    }
    pub(crate) fn cell(&self, orig_idx: usize, col_index: usize) -> Option<&str> {
        if !self.orig_ready || orig_idx >= self.row_count || col_index >= self.col_count { return None; }
        let (s, e) = *self.offsets.get(orig_idx * self.col_count + col_index)?;
        self.orig.get(s as usize..e as usize)
    }
    pub(crate) fn lower_row(&self, orig_idx: usize) -> Option<&str> {
        if !self.lower_ready { return None; }
        let s = *self.lower_row_starts.get(orig_idx)? as usize;
        let e = *self.lower_row_starts.get(orig_idx + 1)? as usize;
        self.lower.get(s..e)
    }
    pub(crate) fn len(&self) -> usize { self.row_count }
    pub(crate) fn is_orig_ready(&self, key: u64) -> bool { self.key == key && self.orig_ready }
}

pub(crate) fn column_layout_key<T: 'static>(columns: &[ResolvedColumn<T>]) -> u64 {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut h = DefaultHasher::new();
    "search-cols".hash(&mut h);
    columns.len().hash(&mut h);
    for (i, col) in columns.iter().enumerate() {
        col.def.id.hash(&mut h);
        col.visual_col.hash(&mut h);
        i.hash(&mut h);
    }
    h.finish()
}

fn prepare_cache<T: 'static>(cache: &mut SearchTextCache, key: u64, rows: &GridRows<T>, columns: &[ResolvedColumn<T>]) -> Option<(usize, usize)> {
    let (rc, cc) = (rows.len(), columns.len());
    if key == 0 || (cc > 0 && (rc > MAX_CACHE_ROWS || rc.saturating_mul(cc) > MAX_CACHE_CELLS)) {
        cache.invalidate();
        return None;
    }
    if cache.key != key { cache.invalidate(); cache.key = key; }
    cache.row_count = rc;
    cache.col_count = cc;
    Some((rc, cc))
}

fn push_lower(dst: &mut Vec<u8>, src: &str) {
    if src.is_ascii() { dst.extend(src.bytes().map(|b| b.to_ascii_lowercase())); }
    else { dst.extend_from_slice(src.to_lowercase().as_bytes()); }
}

pub(crate) fn ensure_orig<T: 'static>(cache: &mut SearchTextCache, key: u64, rows: &GridRows<T>, columns: &[ResolvedColumn<T>]) -> bool {
    let Some((rc, cc)) = prepare_cache(cache, key, rows, columns) else { return false };
    if cache.orig_ready { return true; }
    if cc == 0 { cache.orig_ready = true; return true; }
    let (orig, offsets) = (&mut cache.orig, &mut cache.offsets);
    orig.clear();
    offsets.clear();
    orig.reserve(rc.saturating_mul(cc).saturating_mul(8));
    offsets.reserve(rc.saturating_mul(cc));
    let mut ok = true;
    for i in 0..rc {
        match rows.with_row(i, |item| {
            for (ci, col) in columns.iter().enumerate() {
                if ci > 0 { orig.push(CELL_SEP); }
                let s = orig.len();
                col.def.write_text(item, i, orig);
                let e = orig.len();
                if e > u32::MAX as usize { return false; }
                offsets.push((s as u32, e as u32));
            }
            true
        }) {
            Some(true) => {}
            Some(false) => { ok = false; break; }
            None => {
                let p = orig.len();
                if p > u32::MAX as usize { ok = false; break; }
                offsets.extend((0..cc).map(|_| (p as u32, p as u32)));
            }
        }
    }
    if !ok { cache.invalidate(); return false; }
    cache.orig_ready = true;
    true
}

pub(crate) fn ensure_lower<T: 'static>(cache: &mut SearchTextCache, key: u64, rows: &GridRows<T>, columns: &[ResolvedColumn<T>]) -> bool {
    let Some((rc, cc)) = prepare_cache(cache, key, rows, columns) else { return false };
    if cache.lower_ready { return true; }
    if cc == 0 { cache.lower_ready = true; return true; }
    let mut bytes = std::mem::take(&mut cache.lower).into_bytes();
    bytes.clear();
    let lower_row_starts = &mut cache.lower_row_starts;
    lower_row_starts.clear();
    lower_row_starts.reserve(rc + 1);
    lower_row_starts.push(0);
    let mut buf = String::with_capacity(64);
    let mut ok = true;
    for i in 0..rc {
        if cache.orig_ready {
            let base = i * cc;
            let (Some(&(s, _)), Some(&(_, e))) = (cache.offsets.get(base), cache.offsets.get(base + cc - 1)) else { ok = false; break; };
            let Some(row_text) = cache.orig.get(s as usize..e as usize) else { ok = false; break; };
            push_lower(&mut bytes, row_text);
        } else {
            let _ = rows.with_row(i, |item| {
                buf.clear();
                for (ci, col) in columns.iter().enumerate() {
                    if ci > 0 { buf.push(CELL_SEP); }
                    col.def.write_text(item, i, &mut buf);
                }
                push_lower(&mut bytes, &buf);
            });
        }
        if bytes.len() > u32::MAX as usize { ok = false; break; }
        lower_row_starts.push(bytes.len() as u32);
    }
    if !ok { cache.invalidate(); return false; }
    match String::from_utf8(bytes) {
        Ok(s) => { cache.lower = s; cache.lower_ready = true; true }
        Err(_) => { cache.invalidate(); false }
    }
}

pub(crate) fn ensure_lower_for_shared<T: 'static>(shared: &GridShared<T>, cache: &mut SearchTextCache) -> bool {
    ensure_lower(cache, shared.search_cache_key, &shared.rows, &shared.columns)
}

pub(crate) fn ensure_orig_for_shared<T: 'static>(shared: &GridShared<T>, cache: &mut SearchTextCache) -> bool {
    ensure_orig(cache, shared.search_cache_key, &shared.rows, &shared.columns)
}
