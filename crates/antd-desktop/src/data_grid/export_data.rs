//! Shared export data extraction and default host Save-to-File helper used by CSV/TSV
//! clipboard, Excel, and PDF writers.

use std::rc::Rc;

use rune::{StateAccess, Tx};

use antd_primitives::host::{DesktopHost, FileDialogOptions, FileFilter, HostState};

use super::column::GridColumn;
use super::{GridShared, ResolvedColumn};

pub(crate) fn column_title<T: 'static>(col: &ResolvedColumn<T>) -> String {
    col.def
        .title
        .search_text()
        .unwrap_or(col.def.id.as_str())
        .to_owned()
}

pub(crate) fn column_titles<T: 'static>(shared: &GridShared<T>) -> Vec<String> {
    shared.columns.iter().map(column_title).collect()
}

pub(crate) fn display_work_cells<T: 'static>(shared: &GridShared<T>) -> usize {
    shared
        .display
        .len()
        .saturating_mul(shared.columns.len().max(1))
}

/// Returns cached cell text when available, otherwise extracts and owns the cell text.
pub(crate) fn cached_cell_text<'a, T: 'static>(
    cache: Option<&'a super::search_cache::SearchTextCache>,
    col: &GridColumn<T>,
    item: &T,
    orig_idx: usize,
    ci: usize,
) -> std::borrow::Cow<'a, str> {
    match cache.and_then(|c| c.cell(orig_idx, ci)) {
        Some(s) => std::borrow::Cow::Borrowed(s),
        None => std::borrow::Cow::Owned(col.extract_text(item, orig_idx)),
    }
}

/// Runs `f` with the grid's original-case cell text cache populated when the grid is cacheable
/// (bounded 200k rows / 2M cells). A cache already valid for this grid is always reused; a cold
/// cache is only built when the requested export covers a meaningful share of the grid so small
/// selections never trigger a full-grid extraction pass.
pub(crate) fn with_text_cache<T: 'static, R>(
    shared: &GridShared<T>,
    work_cells: usize,
    f: impl FnOnce(Option<&super::search_cache::SearchTextCache>) -> R,
) -> R {
    let key = shared.search_cache_key;
    if key == 0 {
        shared.search_cache.borrow_mut().invalidate();
        return f(None);
    }
    if key != 0 {
        let mut cache = shared.search_cache.borrow_mut();
        let ready = cache.is_orig_ready(key);
        let full_cells = shared
            .rows
            .len()
            .saturating_mul(shared.columns.len().max(1));
        if ready || work_cells.saturating_mul(4) >= full_cells {
            if super::search_cache::ensure_orig_for_shared(shared, &mut cache) {
                return f(Some(&cache));
            }
        }
    }
    f(None)
}

/// Streams visible display data rows one at a time (no intermediate row/column matrix).
pub(crate) fn visit_display_rows<T: 'static>(
    shared: &GridShared<T>,
    mut visit: impl FnMut(&T, usize),
) {
    shared.display.for_each_data_orig(|orig_idx| {
        shared.rows.with_row(orig_idx, |item| visit(item, orig_idx));
    });
}

pub(crate) fn push_csv_field(out: &mut String, s: &str) {
    if s.contains([',', '"', '\n', '\r']) {
        out.push('"');
        for ch in s.chars() {
            if ch == '"' {
                out.push('"');
            }
            out.push(ch);
        }
        out.push('"');
    } else {
        out.push_str(s);
    }
}

/// Appends a spreadsheet-compatible TSV cell, quoting tabs/newlines/quotes with doubled quotes.
pub(crate) fn push_tsv_cell(out: &mut String, s: &str) {
    if s.contains(['\t', '\n', '\r', '"']) {
        out.push('"');
        for ch in s.chars() {
            if ch == '"' {
                out.push_str("\"\"");
            } else {
                out.push(ch);
            }
        }
        out.push('"');
    } else {
        out.push_str(s);
    }
}

/// Encodes CSV text as UTF-8 with BOM so spreadsheet apps (including Excel on Windows) open CJK
/// headers and cells without mojibake.
pub(crate) fn csv_with_utf8_bom(csv: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(3 + csv.len());
    bytes.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
    bytes.extend_from_slice(csv.as_bytes());
    bytes
}

fn sanitize_export_stem(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' { ch } else { '_' })
        .collect();
    let trimmed = cleaned.trim_matches('_');
    if trimmed.is_empty() { "export".to_owned() } else { trimmed.to_owned() }
}

/// Default context-menu export path when no `on_export_*` callback is registered: opens the host
/// save dialog first and only builds/writes the payload after the user confirms a destination.
#[allow(clippy::too_many_arguments)]
pub(crate) fn save_export_via_host(
    host: &Rc<dyn DesktopHost>,
    sa: StateAccess<'_>,
    tx: &mut Tx,
    title: String,
    grid_key: &str,
    ext: &'static str,
    filter_name: &'static str,
    build_payload: impl FnOnce() -> Vec<u8> + 'static,
) {
    let opts = FileDialogOptions::new()
        .title(title)
        .file_name(format!("{}.{ext}", sanitize_export_stem(grid_key)))
        .filter(FileFilter::new(filter_name, [ext]));
    host.request_save_file(
        HostState::Access(sa),
        &opts,
        tx,
        Box::new(move |_st, path, tx| {
            let Some(mut path) = path else { return };
            if path.extension().is_none() {
                path.set_extension(ext);
            }
            let payload = build_payload();
            let _ = std::fs::write(&path, &payload);
            tx.instant();
        }),
    );
}
