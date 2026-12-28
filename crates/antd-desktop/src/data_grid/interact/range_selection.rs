//! 2D range selection serialization (CSV/TSV), copy/cut/paste/clear, fill dispatch, and shared
//! cell mutation pipeline (`apply_cell_mutations`).

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::rc::Rc;

use rune::{StateAccess, TextEdit, Tx};
use rune_headless::table::{CellCoord, plan_tsv_paste_in_range};

use crate::data_grid::export::data::{cached_cell_text, push_csv_field, push_tsv_cell, with_text_cache};
use crate::data_grid::interact::clipboard::emit_copy_and_flash;
use crate::data_grid::interact::editing::{is_editable_cell, validate_draft};
use crate::data_grid::interact::fill_series::{FillAxis, perform_fill_2d};
use crate::data_grid::interact::ranges::{active_cell_ranges, clamped_normalized_ranges, export_sections};
use crate::data_grid::interact::undo_redo::{GridUndoAction, record_action, snapshot_cell_change, snapshot_selection};
use crate::data_grid::model::value::default_parse_value;
use crate::data_grid::query::search_cache::SearchTextCache;
use crate::data_grid::view::group_headers::build_group_header_rows;
use crate::data_grid::types::{GridCellEditRequest, GridEditSource};
use crate::data_grid::{GridBatchEdit, GridPasteError, GridShared, GridStoreState};

#[derive(Clone, Copy, PartialEq, Eq)]
enum ExportFormat {
    Csv,
    Tsv,
}

impl ExportFormat {
    fn push_delimited(self, out: &mut String, single: bool, text: &str) {
        if self == Self::Tsv && single && text.is_empty() {
            out.push_str("\"\"");
        } else if self == Self::Csv {
            push_csv_field(out, text);
        } else {
            push_tsv_cell(out, text);
        }
    }
}

fn begin_row(out: &mut String, written: &mut bool) {
    if *written { out.push('\n'); }
    *written = true;
}

#[allow(clippy::too_many_arguments)]
fn write_export_section<T: 'static>(
    shared: &GridShared<T>, rows: &[usize], cols: &[usize], include_headers: bool,
    include_group_headers: bool, fmt: ExportFormat, cache: Option<&SearchTextCache>,
    out: &mut String, written: &mut bool,
) {
    let valid_cols: Vec<usize> = cols.iter().copied().filter(|&ci| ci < shared.columns.len()).collect();
    let sep = if fmt == ExportFormat::Csv { ',' } else { '\t' };
    let single = valid_cols.len() == 1;
    if include_group_headers {
        for cells in build_group_header_rows(shared, cols) {
            begin_row(out, written);
            for (ci, cell) in cells.iter().enumerate() {
                if ci > 0 { out.push(sep); }
                fmt.push_delimited(out, cells.len() == 1, cell);
            }
        }
    }
    if include_headers && !cols.is_empty() {
        begin_row(out, written);
        for (vi, &ci) in valid_cols.iter().enumerate() {
            if vi > 0 { out.push(sep); }
            if let Some(col) = shared.columns.get(ci) {
                fmt.push_delimited(out, single, &col.def.resolved_header_text());
            }
        }
    }
    for &d_idx in rows {
        let Some(orig_idx) = shared.display.orig_index(d_idx) else { continue };
        shared.rows.with_row(orig_idx, |item| {
            begin_row(out, written);
            for (vi, &ci) in valid_cols.iter().enumerate() {
                if vi > 0 { out.push(sep); }
                let Some(col) = shared.columns.get(ci) else { continue };
                let raw = cached_cell_text(cache, &col.def, item, orig_idx, ci);
                let txt = if fmt == ExportFormat::Tsv && let Some(hook) = &shared.process_cell_for_clipboard {
                    let rid = shared.row_key_at(orig_idx, Some(item)).unwrap_or_else(|| orig_idx.to_string());
                    Cow::Owned(hook(&rid, &col.def.id, &raw))
                } else {
                    raw
                };
                fmt.push_delimited(out, single, &txt);
            }
        });
    }
}

fn serialize_selection_delimited<T: 'static>(
    shared: &GridShared<T>, state: &GridStoreState, fmt: ExportFormat,
    include_headers: bool, include_group_headers: bool,
) -> String {
    if shared.columns.is_empty() {
        return String::new();
    }
    let layout = if let Some(raw) = active_cell_ranges(state, shared.cell_selection) {
        export_sections(&raw, shared.display.len(), shared.columns.len())
    } else {
        vec![(shared.selected_display_rows(state).to_vec(), (0..shared.columns.len()).collect())]
    };
    let work_cells: usize = layout.iter().map(|(r, c)| r.len().saturating_mul(c.len())).sum();
    with_text_cache(shared, work_cells, |cache| {
        let (mut out, mut written) = (String::new(), false);
        for (rows, cols) in layout {
            if !cols.is_empty() {
                write_export_section(shared, &rows, &cols, include_headers, include_group_headers, fmt, cache, &mut out, &mut written);
            }
        }
        out
    })
}

pub(crate) fn serialize_selection_csv<T: 'static>(
    shared: &GridShared<T>, state: &GridStoreState, include_headers: bool, include_group_headers: bool,
) -> String {
    serialize_selection_delimited(shared, state, ExportFormat::Csv, include_headers, include_group_headers)
}

pub(crate) fn serialize_selection_tsv_for<T: 'static>(
    shared: &GridShared<T>, state: &GridStoreState, include_headers: bool, include_group_headers: bool,
) -> String {
    serialize_selection_delimited(shared, state, ExportFormat::Tsv, include_headers, include_group_headers)
}

pub(crate) fn perform_copy_with_headers<T: 'static>(
    shared: &Rc<GridShared<T>>, include_headers: bool, include_group_headers: bool,
    sa: StateAccess<'_>, tx: &mut Tx,
) -> Option<String> {
    let state = shared.store.get::<GridStoreState>(&shared.scope, &shared.key)
        .unwrap_or_else(|| GridStoreState::new(shared.selection_mode));
    emit_copy_and_flash(shared, serialize_selection_tsv_for(shared, &state, include_headers, include_group_headers), sa, tx)
}

fn refresh_active_edit(st: &mut GridStoreState, display_idx: usize, col_id: &str, new_text: &str) {
    if let Some(edit) = st.editing.as_mut()
        && edit.display_row == display_idx && edit.column_id == col_id
    {
        edit.initial_text = new_text.to_owned();
        edit.draft = TextEdit::new(new_text);
        edit.error = None;
    }
}

pub(crate) fn emit_cell_change_with_source<T: 'static>(
    shared: &Rc<GridShared<T>>, display_idx: usize, col_idx: usize, new_text: &str,
    source: GridEditSource, sa: StateAccess<'_>, tx: &mut Tx,
) {
    let (Some(orig_idx), Some(col_res)) = (shared.display.orig_index(display_idx), shared.columns.get(col_idx)) else {
        return;
    };
    if shared.is_display_row_disabled(display_idx) {
        return;
    }
    let col_id = col_res.def.id.clone();
    let row_id = shared.row_key_at(orig_idx, None).unwrap_or_else(|| orig_idx.to_string());
    let old_value = shared.rows.with_row(orig_idx, |item| col_res.def.extract_text(item, orig_idx)).unwrap_or_default();
    let mapped_new = col_res.def.reverse_lookup_ref_data(new_text).unwrap_or_else(|| new_text.to_owned());
    let new_text = mapped_new.as_str();
    if shared.read_only_edit {
        if let Some(cb) = &shared.callbacks.on_cell_edit_request {
            let req = GridCellEditRequest {
                orig_idx,
                display_row: display_idx,
                row_id,
                column_id: col_id,
                old_value,
                new_value: new_text.to_owned(),
                source,
            };
            cb(sa, &req, tx);
        }
        tx.instant();
        return;
    }
    let is_batch = shared.store.read_with::<GridStoreState, _>(&shared.scope, &shared.key, |st| st.batch_editing).unwrap_or(false);
    if col_res.def.enable_cell_change_flash {
        shared.cell_changes.borrow_mut().mark_flash(&row_id, &col_id);
    }
    if shared.enable_cell_formulas && col_res.def.allow_formula {
        shared.update(|st| st.sync_cell_formula(orig_idx, &col_id, new_text));
    } else if shared.enable_cell_formulas {
        shared.update(GridStoreState::bump_cell_formulas_rev);
    }
    if is_batch {
        let original = old_value;
        let origs = shared.store.read_with::<GridStoreState, _>(&shared.scope, &shared.key, |st| Rc::clone(&st.batch_originals));
        let mut map = shared.batch_edits.borrow_mut();
        if new_text == original {
            if let Some(cols) = map.get_mut(&orig_idx) {
                cols.remove(&col_id);
                if cols.is_empty() { map.remove(&orig_idx); }
            }
            if let Some(o) = &origs { o.borrow_mut().remove(&(orig_idx, col_id.clone())); }
        } else {
            if let Some(o) = &origs { o.borrow_mut().entry((orig_idx, col_id.clone())).or_insert(original); }
            map.entry(orig_idx).or_default().insert(col_id.clone(), GridBatchEdit {
                row_id, orig_idx, column_id: col_id.clone(), text: new_text.to_owned(),
            });
        }
        drop(map);
        shared.update(|st| {
            st.find_cache_version = st.find_cache_version.wrapping_add(1);
            refresh_active_edit(st, display_idx, &col_id, new_text);
        });
        tx.instant();
        return;
    }
    shared.update(|st| {
        st.find_cache_version = st.find_cache_version.wrapping_add(1);
        st.cached_projection = None;
        refresh_active_edit(st, display_idx, &col_id, new_text);
    });
    if let Some(mutable) = shared.rows.mutable_handle()
        && let Some(setter) = &col_res.def.value_setter
    {
        let parsed = col_res.def.value_parser.as_ref().map_or_else(
            || default_parse_value(&col_res.def.cell_data_type, new_text).ok(),
            |p| p(new_text).ok(),
        );
        if let Some(val) = parsed {
            let _ = mutable.with_row_mut(orig_idx, |row| setter(row, &val));
        }
    }
    if let Some(cb) = &shared.callbacks.on_cell_change {
        cb(sa, orig_idx, &col_id, new_text, tx);
    }
}

/// Shared batch mutation helper: snapshots undo entries, emits all changes, records one atomic
/// undo action, and invalidates cached projection.
#[allow(clippy::too_many_arguments)]
pub(in crate::data_grid) fn apply_cell_mutations<T: 'static>(
    shared: &Rc<GridShared<T>>,
    planned: Vec<(usize, usize, String)>,
    init_range: Option<((usize, usize), (usize, usize))>,
    final_range: Option<((usize, usize), (usize, usize))>,
    init_active: Option<(usize, usize)>,
    final_active: Option<(usize, usize)>,
    sa: StateAccess<'_>,
    tx: &mut Tx,
) -> bool {
    apply_cell_mutations_with_source(shared, planned, init_range, final_range, init_active, final_active, GridEditSource::Fill, sa, tx)
}

#[allow(clippy::too_many_arguments)]
pub(in crate::data_grid) fn apply_cell_mutations_with_source<T: 'static>(
    shared: &Rc<GridShared<T>>,
    planned: Vec<(usize, usize, String)>,
    init_range: Option<((usize, usize), (usize, usize))>,
    final_range: Option<((usize, usize), (usize, usize))>,
    init_active: Option<(usize, usize)>,
    final_active: Option<(usize, usize)>,
    source: GridEditSource,
    mut sa: StateAccess<'_>,
    tx: &mut Tx,
) -> bool {
    if planned.is_empty() {
        return false;
    }
    let undo_changes: Vec<_> = if shared.read_only_edit {
        Vec::new()
    } else {
        planned.iter().filter_map(|(r, c, v)| snapshot_cell_change(shared, *r, *c, v)).collect()
    };
    for (r, c, val) in planned {
        emit_cell_change_with_source(shared, r, c, &val, source, sa.reborrow(), tx);
    }
    if !undo_changes.is_empty() {
        record_action(shared, GridUndoAction {
            changes: undo_changes, initial_range: init_range, final_range,
            initial_active: init_active, final_active, ..Default::default()
        });
    }
    if !shared.read_only_edit {
        shared.update(|st| st.cached_projection = None);
    }
    tx.instant();
    true
}

pub(crate) fn perform_clear<T: 'static>(shared: &Rc<GridShared<T>>, sa: StateAccess<'_>, tx: &mut Tx) {
    let state = shared.store.get::<GridStoreState>(&shared.scope, &shared.key)
        .unwrap_or_else(|| GridStoreState::new(shared.selection_mode));
    let mut cells: BTreeSet<(usize, usize)> = BTreeSet::new();
    if shared.cell_selection {
        for ((r0, c0), (r1, c1)) in clamped_normalized_ranges(&state.normalized_cell_ranges(), shared.display.len(), shared.columns.len()) {
            for r in r0..=r1 {
                for c in c0..=c1 { cells.insert((r, c)); }
            }
        }
    }
    if cells.is_empty() {
        for &r in shared.selected_display_rows(&state).iter() {
            for c in 0..shared.columns.len() { cells.insert((r, c)); }
        }
    }
    let (init_range, init_active) = snapshot_selection(shared);
    let planned: Vec<_> = cells.into_iter().filter(|&(r, c)| is_editable_cell(shared, r, c)).map(|(r, c)| (r, c, String::new())).collect();
    let _ = apply_cell_mutations_with_source(shared, planned, init_range, init_range, init_active, init_active, GridEditSource::Clear, sa, tx);
}

pub(crate) fn perform_cut<T: 'static>(shared: &Rc<GridShared<T>>, mut sa: StateAccess<'_>, tx: &mut Tx) {
    let _ = perform_copy_with_headers(shared, false, false, sa.reborrow(), tx);
    perform_clear(shared, sa, tx);
}

pub(crate) fn perform_paste<T: 'static>(shared: &Rc<GridShared<T>>, mut sa: StateAccess<'_>, tx: &mut Tx) {
    let Some(tsv) = shared.host.read_clipboard_text().filter(|s| !s.is_empty()) else { return };
    let state = shared.store.get::<GridStoreState>(&shared.scope, &shared.key)
        .unwrap_or_else(|| GridStoreState::new(shared.selection_mode));
    let Some(origin) = state.active_cell.or_else(|| state.cell_range.map(|(a, _)| a)) else { return };
    let range = shared.cell_selection.then(|| state.cell_range.map(|(a, b)| (CellCoord::new(a.0, a.1), CellCoord::new(b.0, b.1)))).flatten();
    let edits = plan_tsv_paste_in_range(CellCoord::new(origin.0, origin.1), range, shared.display.len(), shared.columns.len(), &tsv);
    let (init_range, init_active) = snapshot_selection(shared);
    let (mut planned, mut paste_errors, mut bounds): (_, Vec<GridPasteError>, Option<crate::data_grid::types::CellRange>) =
        (Vec::new(), Vec::new(), None);
    for (coord, raw_txt) in edits {
        let Some(col_res) = shared.columns.get(coord.col) else { continue };
        if !is_editable_cell(shared, coord.row, coord.col) { continue; }
        let row_id = shared.display_row_id(coord.row).unwrap_or_else(|| coord.row.to_string());
        let txt = shared.process_cell_from_clipboard.as_ref().map_or(raw_txt.clone(), |h| h(&row_id, &col_res.def.id, &raw_txt));
        if let Some(err) = validate_draft(shared, &col_res.def.id, &txt) {
            paste_errors.push(GridPasteError { row_id, col_id: col_res.def.id.clone(), raw: txt, message: err });
            continue;
        }
        bounds = Some(match bounds {
            Some(((r0, c0), (r1, c1))) => ((r0.min(coord.row), c0.min(coord.col)), (r1.max(coord.row), c1.max(coord.col))),
            None => ((coord.row, coord.col), (coord.row, coord.col)),
        });
        planned.push((coord.row, coord.col, txt));
    }
    let _ = apply_cell_mutations_with_source(shared, planned, init_range, bounds.or(init_range), init_active, init_active, GridEditSource::Paste, sa.reborrow(), tx);
    if !paste_errors.is_empty() && let Some(cb) = &shared.on_paste_errors {
        cb(sa, &paste_errors, tx);
    }
    if shared.cell_selection && let Some(((r0, c0), (r1, c1))) = bounds && (r0 != r1 || c0 != c1) {
        shared.update(|st| st.set_single_cell_range((r0, c0), (r1, c1)));
    }
    tx.instant();
}

pub(crate) fn perform_fill<T: 'static>(
    shared: &Rc<GridShared<T>>, src: ((usize, usize), (usize, usize)), target: (usize, usize),
    sa: StateAccess<'_>, tx: &mut Tx,
) {
    let _ = perform_fill_2d(shared, src, target, FillAxis::Vertical, shared.fill_handle_smart_series, sa, tx);
}
