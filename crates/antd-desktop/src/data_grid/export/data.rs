//! Shared export data extraction and default host Save-to-File helper used by CSV/TSV
//! clipboard, Excel, and PDF writers.

use std::borrow::Cow;
use std::rc::Rc;

use rune::{StateAccess, Tx};

use antd_primitives::host::{DesktopHost, FileDialogOptions, FileFilter, HostState};

use crate::data_grid::model::column::GridColumn;
use crate::data_grid::query::search_cache::SearchTextCache;
use crate::data_grid::{GridShared, GridStoreState, ResolvedColumn};

pub(crate) fn column_title<T: 'static>(col: &ResolvedColumn<T>) -> String {
    col.def.resolved_header_text()
}

pub(crate) fn column_titles<T: 'static>(shared: &GridShared<T>) -> Vec<String> {
    shared.columns.iter().map(column_title).collect()
}

pub(crate) fn display_work_cells<T: 'static>(shared: &GridShared<T>) -> usize {
    shared.display.len().saturating_mul(shared.columns.len().max(1))
}

/// Returns cached cell text when available, otherwise extracts and owns the cell text.
pub(crate) fn cached_cell_text<'a, T: 'static>(
    cache: Option<&'a SearchTextCache>,
    col: &GridColumn<T>,
    item: &T,
    orig_idx: usize,
    ci: usize,
) -> Cow<'a, str> {
    match cache.and_then(|c| c.cell(orig_idx, ci)) {
        Some(s) => Cow::Borrowed(s),
        None => {
            let mut out = String::new();
            col.write_text(item, orig_idx, &mut out);
            Cow::Owned(out)
        }
    }
}

/// Returns effective cell text honoring staged `batch_edits` and evaluated `cell_formulas`.
pub(crate) fn effective_cell_text<'a, T: 'static>(
    shared: &GridShared<T>,
    state: &GridStoreState,
    cache: Option<&'a SearchTextCache>,
    col: &GridColumn<T>,
    item: &T,
    orig_idx: usize,
    ci: usize,
) -> Cow<'a, str> {
    if !state.batch_edits.borrow().is_empty()
        && let Some(edit) = state.batch_edits.borrow().get(&orig_idx).and_then(|m| m.get(&col.id))
    {
        return Cow::Owned(edit.text.clone());
    }
    if let Some(eval) = &shared.formula_eval
        && let Some(val) = eval.get(&(orig_idx, col.id.clone()))
    {
        return Cow::Owned(match val {
            Ok(v) => v.as_text(),
            Err(e) => e.as_str().to_owned(),
        });
    }
    cached_cell_text(cache, col, item, orig_idx, ci)
}

/// Runs `f` with the grid's original-case cell text cache populated when cacheable.
pub(crate) fn with_text_cache<T: 'static, R>(
    shared: &GridShared<T>,
    work_cells: usize,
    f: impl FnOnce(Option<&SearchTextCache>) -> R,
) -> R {
    let key = shared.search_cache_key;
    if key == 0 {
        shared.search_cache.borrow_mut().invalidate();
        return f(None);
    }
    let mut cache = shared.search_cache.borrow_mut();
    let full_cells = shared.rows.len().saturating_mul(shared.columns.len().max(1));
    if (cache.is_orig_ready(key) || work_cells.saturating_mul(4) >= full_cells)
        && crate::data_grid::query::search_cache::ensure_orig_for_shared(shared, &mut cache)
    {
        return f(Some(&cache));
    }
    f(None)
}

/// Streams visible display data rows one at a time (no intermediate row/column matrix).
pub(crate) fn visit_display_rows<T: 'static>(shared: &GridShared<T>, mut visit: impl FnMut(&T, usize)) {
    shared.display.for_each_data_orig(|orig_idx| {
        shared.rows.with_row(orig_idx, |item| visit(item, orig_idx));
    });
}

fn push_delimited(out: &mut String, s: &str, sep: char) {
    if s.contains([sep, '"', '\n', '\r']) {
        out.push('"');
        for ch in s.chars() {
            if ch == '"' { out.push('"'); }
            out.push(ch);
        }
        out.push('"');
    } else {
        out.push_str(s);
    }
}

pub(crate) fn push_csv_field(out: &mut String, s: &str) { push_delimited(out, s, ','); }
pub(crate) fn push_tsv_cell(out: &mut String, s: &str) { push_delimited(out, s, '\t'); }

/// Encodes CSV text as UTF-8 with BOM so spreadsheet apps open CJK text without mojibake.
pub(crate) fn csv_with_utf8_bom(csv: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(3 + csv.len());
    bytes.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
    bytes.extend_from_slice(csv.as_bytes());
    bytes
}

fn sanitize_export_stem(raw: &str) -> String {
    let cleaned: String = raw.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') { c } else { '_' }).collect();
    let trimmed = cleaned.trim_matches('_');
    if trimmed.is_empty() { "export".to_owned() } else { trimmed.to_owned() }
}

/// Opens the host save dialog first and only builds/writes the payload after confirmation.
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
            let _ = std::fs::write(&path, build_payload());
            tx.instant();
        }),
    );
}
