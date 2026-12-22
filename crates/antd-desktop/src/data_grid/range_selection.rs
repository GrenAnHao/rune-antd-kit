//! Spreadsheet-style 2D range selection helpers: TSV/CSV serialization, copy/cut/paste/clear,
//! fill-handle replication, and cell change dispatch using `rune_headless` TSV planners.

use std::collections::BTreeSet;
use std::rc::Rc;

use rune::{StateAccess, Tx};

use rune_headless::table::{CellCoord, plan_tsv_paste_in_range};

use super::{GridShared, GridStoreState, normalized_cell_range};

fn selected_bounds(shared: &GridShared<impl Sized>, state: &GridStoreState) -> Option<((usize, usize), (usize, usize))> {
    if shared.cell_selection && let Some((a, b)) = state.cell_range {
        let ((r0, c0), (r1, c1)) = normalized_cell_range(a, b);
        let max_r = shared.display.len().saturating_sub(1);
        let max_c = shared.columns.len().saturating_sub(1);
        if shared.display.is_empty() || shared.columns.is_empty() {
            return None;
        }
        return Some(((r0.min(max_r), c0.min(max_c)), (r1.min(max_r), c1.min(max_c))));
    }
    let rows: Vec<usize> = state.selection.selected().iter().copied().filter(|&i| i < shared.display.len()).collect();
    if rows.is_empty() {
        return None;
    }
    let max_c = shared.columns.len().saturating_sub(1);
    Some(((*rows.first().unwrap(), 0), (*rows.last().unwrap(), max_c)))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ExportFormat {
    Csv,
    Tsv,
}

impl ExportFormat {
    fn push_cell(self, out: &mut String, text: &str) {
        match self {
            Self::Csv => super::export_data::push_csv_field(out, text),
            Self::Tsv => super::export_data::push_tsv_cell(out, text),
        }
    }
}

fn begin_row(out: &mut String, rows_written: &mut bool) {
    if *rows_written {
        out.push('\n');
    }
    *rows_written = true;
}

fn write_export_section<T: 'static>(
    shared: &GridShared<T>,
    rows: &[usize],
    cols: &[usize],
    include_headers: bool,
    include_group_headers: bool,
    fmt: ExportFormat,
    cache: Option<&super::search_cache::SearchTextCache>,
    out: &mut String,
    rows_written: &mut bool,
) {
    let valid_cols: Vec<usize> = cols
        .iter()
        .copied()
        .filter(|&ci| ci < shared.columns.len())
        .collect();
    let sep = match fmt {
        ExportFormat::Csv => ',',
        ExportFormat::Tsv => '\t',
    };
    let single = valid_cols.len() == 1;
    if include_group_headers {
        for cells in super::group_headers::build_group_header_rows(shared, cols) {
            begin_row(out, rows_written);
            let single_cell = cells.len() == 1;
            for (ci, cell) in cells.iter().enumerate() {
                if ci > 0 {
                    out.push(sep);
                }
                if fmt == ExportFormat::Tsv && single_cell && cell.is_empty() {
                    out.push_str("\"\"");
                } else {
                    fmt.push_cell(out, cell);
                }
            }
        }
    }
    if include_headers && !cols.is_empty() {
        begin_row(out, rows_written);
        for (vi, ci) in valid_cols.iter().enumerate() {
            if vi > 0 {
                out.push(sep);
            }
            if let Some(col) = shared.columns.get(*ci) {
                let title = col.def.title.search_text().unwrap_or(col.def.id.as_str());
                if fmt == ExportFormat::Tsv && single && title.is_empty() {
                    out.push_str("\"\"");
                } else {
                    fmt.push_cell(out, title);
                }
            }
        }
    }
    for &d_idx in rows {
        let Some(orig_idx) = shared.display.orig_index(d_idx) else {
            continue;
        };
        shared.rows.with_row(orig_idx, |item| {
            begin_row(out, rows_written);
            for (vi, ci) in valid_cols.iter().enumerate() {
                if vi > 0 {
                    out.push(sep);
                }
                let Some(col) = shared.columns.get(*ci) else {
                    continue;
                };
                let text = super::export_data::cached_cell_text(
                    cache,
                    &col.def,
                    item,
                    orig_idx,
                    *ci,
                );
                if fmt == ExportFormat::Tsv && single && text.is_empty() {
                    out.push_str("\"\"");
                } else {
                    fmt.push_cell(out, &text);
                }
            }
        });
    }
}

fn export_layout<T: 'static>(
    shared: &GridShared<T>,
    state: &GridStoreState,
) -> Vec<(Vec<usize>, Vec<usize>)> {
    if let Some(raw) = super::ranges::active_cell_ranges(state, shared.cell_selection) {
        return super::ranges::export_sections(&raw, shared.display.len(), shared.columns.len());
    }
    let cols: Vec<usize> = (0..shared.columns.len()).collect();
    let rows: Vec<usize> = state
        .selection
        .selected()
        .iter()
        .copied()
        .filter(|&i| i < shared.display.len())
        .collect();
    vec![(rows, cols)]
}

fn serialize_selection_delimited<T: 'static>(
    shared: &GridShared<T>,
    state: &GridStoreState,
    fmt: ExportFormat,
    include_headers: bool,
    include_group_headers: bool,
) -> String {
    if shared.columns.is_empty() {
        return String::new();
    }
    let layout = export_layout(shared, state);
    let work_cells: usize = layout
        .iter()
        .map(|(rows, cols)| rows.len().saturating_mul(cols.len()))
        .sum();
    super::export_data::with_text_cache(shared, work_cells, |cache| {
        let mut out = String::new();
        let mut rows_written = false;
        for (rows, cols) in layout {
            if cols.is_empty() {
                continue;
            }
            write_export_section(
                shared,
                &rows,
                &cols,
                include_headers,
                include_group_headers,
                fmt,
                cache,
                &mut out,
                &mut rows_written,
            );
        }
        out
    })
}

/// Serializes selected rows or all selected cell ranges to CSV (RFC 4180 quoting), optionally
/// prepending nested column-group header rows and/or leaf column headers per range section.
pub(crate) fn serialize_selection_csv<T: 'static>(
    shared: &GridShared<T>,
    state: &GridStoreState,
    include_headers: bool,
    include_group_headers: bool,
) -> String {
    serialize_selection_delimited(
        shared,
        state,
        ExportFormat::Csv,
        include_headers,
        include_group_headers,
    )
}

pub(crate) fn serialize_selection_tsv_for<T: 'static>(
    shared: &GridShared<T>,
    state: &GridStoreState,
    include_headers: bool,
    include_group_headers: bool,
) -> String {
    serialize_selection_delimited(
        shared,
        state,
        ExportFormat::Tsv,
        include_headers,
        include_group_headers,
    )
}

pub(crate) fn perform_copy_with_headers<T: 'static>(
    shared: &Rc<GridShared<T>>,
    include_headers: bool,
    include_group_headers: bool,
    sa: StateAccess<'_>,
    tx: &mut Tx,
) -> Option<String> {
    let state = shared.store.get::<GridStoreState>(&shared.scope, &shared.key)
        .unwrap_or_else(|| GridStoreState::new(shared.selection_mode));
    let tsv = serialize_selection_tsv_for(shared, &state, include_headers, include_group_headers);
    if tsv.is_empty() { return None; }
    let _ = shared.host.write_clipboard_text(&tsv);
    if let Some(cb) = &shared.callbacks.on_copy { cb(sa, &tsv, tx); }
    super::clipboard::flash_copied_cells(shared, tx);
    Some(tsv)
}

fn refresh_active_edit(st: &mut GridStoreState, display_idx: usize, col_id: &str, new_text: &str) {
    if let Some(edit) = st.editing.as_mut()
        && edit.display_row == display_idx && edit.column_id == col_id {
        edit.initial_text = new_text.to_owned();
        edit.draft = rune::TextEdit::new(new_text);
        edit.error = None;
    }
}

pub(crate) fn emit_cell_change<T: 'static>(
    shared: &Rc<GridShared<T>>,
    display_idx: usize,
    col_idx: usize,
    new_text: &str,
    sa: StateAccess<'_>,
    tx: &mut Tx,
) {
    let Some(orig_idx) = shared.display.orig_index(display_idx) else { return };
    let Some(col_res) = shared.columns.get(col_idx) else { return };
    let col_id = col_res.def.id.clone();
    if shared.is_display_row_disabled(display_idx) { return; }
    let row_id = shared.row_key_at(orig_idx, None).unwrap_or_else(|| orig_idx.to_string());
    let is_batch = shared
        .store
        .read_with::<GridStoreState, _>(&shared.scope, &shared.key, |st| st.batch_editing)
        .unwrap_or(false);
    if col_res.def.enable_cell_change_flash {
        shared.cell_changes.borrow_mut().mark_flash(&row_id, &col_id);
    }
    if is_batch {
        let original = shared
            .rows
            .with_row(orig_idx, |item| col_res.def.extract_text(item, orig_idx))
            .unwrap_or_default();
        let originals_handle = shared
            .store
            .read_with::<GridStoreState, _>(&shared.scope, &shared.key, |st| {
                Rc::clone(&st.batch_originals)
            });
        {
            let mut map = shared.batch_edits.borrow_mut();
            if new_text == original {
                if let Some(cols) = map.get_mut(&orig_idx) {
                    cols.remove(&col_id);
                    if cols.is_empty() {
                        map.remove(&orig_idx);
                    }
                }
                if let Some(origs) = &originals_handle {
                    origs.borrow_mut().remove(&(orig_idx, col_id.clone()));
                }
            } else {
                if let Some(origs) = &originals_handle {
                    origs
                        .borrow_mut()
                        .entry((orig_idx, col_id.clone()))
                        .or_insert(original);
                }
                map.entry(orig_idx).or_default().insert(
                    col_id.clone(),
                    super::GridBatchEdit {
                        row_id: row_id.clone(),
                        orig_idx,
                        column_id: col_id.clone(),
                        text: new_text.to_owned(),
                    },
                );
            }
        }
        shared.update(|st| {
        st.find_cache_version = st.find_cache_version.wrapping_add(1);
        refresh_active_edit(st, display_idx, &col_id, new_text);
    });
        tx.instant();
        return;
    }
    shared.update(|st| {
    st.find_cache_version = st.find_cache_version.wrapping_add(1);
    // Row values changed: invalidate any sorted/filtered/grouped projection cache.
    st.cached_projection = None;
    refresh_active_edit(st, display_idx, &col_id, new_text);
});
    if let Some(cb) = &shared.callbacks.on_cell_change {
        cb(sa, orig_idx, &col_id, new_text, tx);
    }
}

/// Clears all editable cells inside every selected cell range or row selection (`Delete`/`Backspace`).
pub(crate) fn perform_clear<T: 'static>(
    shared: &Rc<GridShared<T>>,
    mut sa: StateAccess<'_>,
    tx: &mut Tx,
) {
    let state = shared
        .store
        .get::<GridStoreState>(&shared.scope, &shared.key)
        .unwrap_or_else(|| GridStoreState::new(shared.selection_mode));
    let mut cells: BTreeSet<(usize, usize)> = BTreeSet::new();
    if shared.cell_selection {
        let raw = state.normalized_cell_ranges();
        let clamped = super::ranges::clamped_normalized_ranges(
            &raw,
            shared.display.len(),
            shared.columns.len(),
        );
        for ((r0, c0), (r1, c1)) in clamped {
            for r in r0..=r1 {
                for c in c0..=c1 {
                    cells.insert((r, c));
                }
            }
        }
    }
    if cells.is_empty() {
        let Some(((r0, c0), (r1, c1))) = selected_bounds(shared, &state) else {
            return;
        };
        for r in r0..=r1 {
            for c in c0..=c1 {
                cells.insert((r, c));
            }
        }
    }
    let mut changes = Vec::new();
    let mut undo_changes = Vec::new();
    let (init_range, init_active) = super::undo_redo::snapshot_selection(shared);
    for (r, c) in cells {
        if !shared.display.is_data_row(r) {
            continue;
        }
        if shared.columns.get(c).is_some_and(|col| col.def.is_editable()) {
            if let Some(ch) = super::undo_redo::snapshot_cell_change(shared, r, c, "") {
                undo_changes.push(ch);
            }
            changes.push((r, c, String::new()));
        }
    }
    for (r, c, txt) in changes {
        emit_cell_change(shared, r, c, &txt, sa.reborrow(), tx);
    }
    if !undo_changes.is_empty() {
        super::undo_redo::record_action(
            shared,
            super::undo_redo::GridUndoAction {
                changes: undo_changes,
                initial_range: init_range,
                final_range: init_range,
                initial_active: init_active,
                final_active: init_active,
            },
        );
    }
    shared.update(|st| {
    st.cached_projection = None;
});
    tx.instant();
}

/// Cuts the current selection: copies TSV and clears editable cells.
pub(crate) fn perform_cut<T: 'static>(
    shared: &Rc<GridShared<T>>,
    mut sa: StateAccess<'_>,
    tx: &mut Tx,
) {
    let _ = perform_copy_with_headers(shared, false, false, sa.reborrow(), tx);
    perform_clear(shared, sa, tx);
}

/// Pastes clipboard TSV at the active cell (or `1×1` fill across the selected range).
pub(crate) fn perform_paste<T: 'static>(
    shared: &Rc<GridShared<T>>,
    mut sa: StateAccess<'_>,
    tx: &mut Tx,
) {
    let Some(tsv) = shared.host.read_clipboard_text() else { return };
    if tsv.is_empty() { return; }
    let state = shared.store.get::<GridStoreState>(&shared.scope, &shared.key)
        .unwrap_or_else(|| GridStoreState::new(shared.selection_mode));
    let origin = state.active_cell.or_else(|| state.cell_range.map(|(a, _)| a)).unwrap_or((0, 0));
    let range = if shared.cell_selection { state.cell_range.map(|(a, b)| (CellCoord::new(a.0, a.1), CellCoord::new(b.0, b.1))) } else { None };
    let edits = plan_tsv_paste_in_range(
        CellCoord::new(origin.0, origin.1),
        range,
        shared.display.len(),
        shared.columns.len(),
        &tsv,
    );
    let mut undo_changes = Vec::new();
    let mut planned = Vec::new();
    let (init_range, init_active) = super::undo_redo::snapshot_selection(shared);
    for (coord, txt) in edits {
        let Some(col_res) = shared.columns.get(coord.col) else { continue };
        if !col_res.def.is_editable() { continue; }
        if !shared.display.is_data_row(coord.row) { continue; }
        if let Some(ch) = super::undo_redo::snapshot_cell_change(shared, coord.row, coord.col, &txt) {
            undo_changes.push(ch);
        }
        planned.push((coord.row, coord.col, txt));
    }
    let mut pasted_bounds: Option<((usize, usize), (usize, usize))> = None;
    for (r, c, txt) in planned {
        pasted_bounds = Some(match pasted_bounds {
            Some(((r0, c0), (r1, c1))) => ((r0.min(r), c0.min(c)), (r1.max(r), c1.max(c))),
            None => ((r, c), (r, c)),
        });
        emit_cell_change(shared, r, c, &txt, sa.reborrow(), tx);
    }
    if !undo_changes.is_empty() {
        super::undo_redo::record_action(
            shared,
            super::undo_redo::GridUndoAction {
                changes: undo_changes,
                initial_range: init_range,
                final_range: pasted_bounds.or(init_range),
                initial_active: init_active,
                final_active: init_active,
            },
        );
    }
    shared.update(|st| {
        if shared.cell_selection
            && let Some(((r0, c0), (r1, c1))) = pasted_bounds
            && (r0 != r1 || c0 != c1)
        {
            st.set_single_cell_range((r0, c0), (r1, c1));
        }
        st.cached_projection = None;
    });
    tx.instant();
}

/// Replicates the top row of a source range across target rows for fill-handle drag.
pub(crate) fn perform_fill<T: 'static>(
    shared: &Rc<GridShared<T>>,
    src: ((usize, usize), (usize, usize)),
    target: (usize, usize),
    sa: StateAccess<'_>,
    tx: &mut Tx,
) {
    let smart = shared.fill_handle_smart_series;
    let _ = super::fill_series::perform_fill_2d(
        shared,
        src,
        target,
        super::fill_series::FillAxis::Vertical,
        smart,
        sa,
        tx,
    );
}
