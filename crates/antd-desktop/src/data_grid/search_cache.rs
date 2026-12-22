//! Lazy, bounded per-grid search text cache shared by quick-filter, find, and exports.
//!
//! Quick-filter builds only the lowercased row buffers, find/exports build only the
//! original-case cell buffers, and each side reuses the other when already available.

use super::rows::GridRows;
use super::{GridShared, ResolvedColumn};

const MAX_CACHE_ROWS: usize = 200_000;
const MAX_CACHE_CELLS: usize = 2_000_000;
/// Cell separator inside cached row strings (unlikely to appear in user cell text).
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
    /// Invalidates cached text (e.g. for benchmarks/tests forcing a cold rebuild).
    pub(crate) fn invalidate(&mut self) {
        self.key = 0;
        self.orig_ready = false;
        self.lower_ready = false;
        self.row_count = 0;
        self.col_count = 0;
        self.orig.clear();
        self.lower.clear();
        self.offsets.clear();
        self.lower_row_starts.clear();
    }

    /// Original-case text slice for `(orig_idx, column_index)`; `None` when not cached.
    pub(crate) fn cell(&self, orig_idx: usize, col_index: usize) -> Option<&str> {
        if !self.orig_ready || orig_idx >= self.row_count || col_index >= self.col_count {
            return None;
        }
        let (start, end) = *self.offsets.get(orig_idx * self.col_count + col_index)?;
        self.orig.get(start as usize..end as usize)
    }

    /// Lowercased concatenated row text used by quick filter substring checks.
    pub(crate) fn lower_row(&self, orig_idx: usize) -> Option<&str> {
        if !self.lower_ready {
            return None;
        }
        let start = *self.lower_row_starts.get(orig_idx)? as usize;
        let end = *self.lower_row_starts.get(orig_idx + 1)? as usize;
        self.lower.get(start..end)
    }

    pub(crate) fn len(&self) -> usize {
        self.row_count
    }

    pub(crate) fn is_orig_ready(&self, key: u64) -> bool {
        self.key == key && self.orig_ready
    }
}

/// Hash of the resolved column layout order/IDs for cache invalidation.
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

fn prepare_cache<T: 'static>(
    cache: &mut SearchTextCache,
    key: u64,
    rows: &GridRows<T>,
    columns: &[ResolvedColumn<T>],
) -> Option<(usize, usize)> {
    if key == 0 {
        cache.invalidate();
        return None;
    }
    let row_count = rows.len();
    let col_count = columns.len();
    if col_count > 0 {
        let cell_count = row_count.saturating_mul(col_count);
        if row_count > MAX_CACHE_ROWS || cell_count > MAX_CACHE_CELLS {
            cache.invalidate();
            return None;
        }
    }
    if cache.key != key {
        cache.invalidate();
        cache.key = key;
    }
    cache.row_count = row_count;
    cache.col_count = col_count;
    Some((row_count, col_count))
}

/// Builds/refreshes the original-case text cache if needed. Returns `false` when caching is
/// disabled/too large/malformed.
pub(crate) fn ensure_orig<T: 'static>(
    cache: &mut SearchTextCache,
    key: u64,
    rows: &GridRows<T>,
    columns: &[ResolvedColumn<T>],
) -> bool {
    let Some((row_count, col_count)) = prepare_cache(cache, key, rows, columns) else {
        return false;
    };
    if cache.orig_ready {
        return true;
    }
    if col_count == 0 {
        cache.orig_ready = true;
        return true;
    }
    let cell_count = row_count.saturating_mul(col_count);
    let ok = {
        let SearchTextCache { orig, offsets, .. } = cache;
        orig.clear();
        offsets.clear();
        orig.reserve(cell_count.saturating_mul(8));
        offsets.reserve(cell_count);
        let mut ok = true;
        for i in 0..row_count {
            let row_ok = rows.with_row(i, |item| {
                for (ci, col_res) in columns.iter().enumerate() {
                    if ci > 0 {
                        orig.push(CELL_SEP);
                    }
                    let txt = col_res.def.extract_text(item, i);
                    let start = orig.len();
                    orig.push_str(&txt);
                    let end = orig.len();
                    if end > u32::MAX as usize {
                        return false;
                    }
                    offsets.push((start as u32, end as u32));
                }
                true
            });
            match row_ok {
                Some(true) => {}
                Some(false) => { ok = false; break; }
                None => {
                    // Missing dynamic rows are blank placeholders with empty cached cells.
                    let pos = orig.len();
                    if pos > u32::MAX as usize { ok = false; break; }
                    offsets.extend((0..col_count).map(|_| (pos as u32, pos as u32)));
                }
            }
        }
        ok
    };
    if !ok {
        cache.invalidate();
        return false;
    }
    cache.orig_ready = true;
    true
}

fn finish_lower(lower: &mut String, bytes: Vec<u8>, ok: bool) -> bool {
    if !ok {
        lower.clear();
        return false;
    }
    match String::from_utf8(bytes) {
        Ok(text) => { *lower = text; true }
        Err(_) => false,
    }
}

/// Builds/refreshes the lowercased row cache used by quick-filter. Reuses original-case cache
/// when available, otherwise extracts rows directly without allocating the original buffer.
pub(crate) fn ensure_lower<T: 'static>(
    cache: &mut SearchTextCache,
    key: u64,
    rows: &GridRows<T>,
    columns: &[ResolvedColumn<T>],
) -> bool {
    let Some((row_count, col_count)) = prepare_cache(cache, key, rows, columns) else {
        return false;
    };
    if cache.lower_ready {
        return true;
    }
    if col_count == 0 {
        cache.lower_ready = true;
        return true;
    }
    if cache.orig_ready {
        let ok = {
            let SearchTextCache {
                orig,
                lower,
                offsets,
                lower_row_starts,
                ..
            } = cache;
            let mut bytes = std::mem::take(lower).into_bytes();
            bytes.clear();
            lower_row_starts.clear();
            lower_row_starts.reserve(row_count.saturating_add(1));
            lower_row_starts.push(0);
            let mut ok = true;
            for i in 0..row_count {
                let cell_base = i.saturating_mul(col_count);
                let Some(&(start, _)) = offsets.get(cell_base) else {
                    ok = false;
                    break;
                };
                let Some(&(_, end)) = offsets.get(cell_base + col_count - 1) else {
                    ok = false;
                    break;
                };
                let Some(row_text) = orig.get(start as usize..end as usize) else {
                    ok = false;
                    break;
                };
                if row_text.is_ascii() {
                    bytes.extend(row_text.bytes().map(|b| b.to_ascii_lowercase()));
                } else {
                    bytes.extend_from_slice(row_text.to_lowercase().as_bytes());
                }
                if bytes.len() > u32::MAX as usize {
                    ok = false;
                    break;
                }
                lower_row_starts.push(bytes.len() as u32);
            }
            finish_lower(lower, bytes, ok)
        };
        if !ok {
            cache.lower.clear();
            cache.lower_row_starts.clear();
            return false;
        }
    } else {
        let ok = {
            let SearchTextCache {
                lower,
                lower_row_starts,
                ..
            } = cache;
            let mut bytes = std::mem::take(lower).into_bytes();
            bytes.clear();
            lower_row_starts.clear();
            lower_row_starts.reserve(row_count.saturating_add(1));
            lower_row_starts.push(0);
            let mut row_buf = String::with_capacity(64);
            let mut ok = true;
            for i in 0..row_count {
                let row_ok = rows.with_row(i, |item| {
                    row_buf.clear();
                    for (ci, col_res) in columns.iter().enumerate() {
                        if ci > 0 {
                            row_buf.push(CELL_SEP);
                        }
                        row_buf.push_str(&col_res.def.extract_text(item, i));
                        if row_buf.len() > u32::MAX as usize {
                            return false;
                        }
                    }
                    if row_buf.is_ascii() {
                        bytes.extend(row_buf.bytes().map(|b| b.to_ascii_lowercase()));
                    } else {
                        bytes.extend_from_slice(row_buf.to_lowercase().as_bytes());
                    }
                    if bytes.len() > u32::MAX as usize {
                        return false;
                    }
                    lower_row_starts.push(bytes.len() as u32);
                    true
                });
                match row_ok {
                    Some(true) => {}
                    Some(false) => { ok = false; break; }
                    None => lower_row_starts.push(bytes.len() as u32),
                }
            }
            finish_lower(lower, bytes, ok)
        };
        if !ok {
            cache.invalidate();
            return false;
        }
    }
    cache.lower_ready = true;
    true
}

/// Lowercase-only cache wrapper used by quick-filter.
pub(crate) fn ensure_lower_for_shared<T: 'static>(
    shared: &GridShared<T>,
    cache: &mut SearchTextCache,
) -> bool {
    ensure_lower(cache, shared.search_cache_key, &shared.rows, &shared.columns)
}

/// Original-case cache wrapper used by find and exports (does not build the lowercase pass).
pub(crate) fn ensure_orig_for_shared<T: 'static>(
    shared: &GridShared<T>,
    cache: &mut SearchTextCache,
) -> bool {
    ensure_orig(cache, shared.search_cache_key, &shared.rows, &shared.columns)
}
