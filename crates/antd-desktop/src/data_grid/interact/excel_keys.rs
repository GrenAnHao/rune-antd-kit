//! Excel-grade spreadsheet shortcuts, chord matching, data-boundary jumps, in-range Tab,
//! fill-down/right, full row/col selection, today stamp, and Ctrl+Enter batch-fill commit.

use std::collections::BTreeSet;
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use rune::{Key, KeyEvent, Mods, StateAccess, Tx};

use crate::data_grid::interact::editing::{is_editable_cell, mark_edit_error, validate_draft};
use crate::data_grid::interact::range_selection::apply_cell_mutations;
use crate::data_grid::interact::ranges::clamped_normalized_ranges;
use crate::data_grid::{GridShared, GridStoreState, grid_cell_key, grid_focus_key, grid_row_element_key};

pub(in crate::data_grid) fn fold_ctrl_char(ch: char) -> char {
    if matches!(ch, '\u{01}'..='\u{1a}') { char::from(ch as u8 + 0x60) } else { ch.to_ascii_lowercase() }
}

pub(in crate::data_grid) fn is_primary_char(ev: &KeyEvent, ch: char) -> bool {
    let target = ch.to_ascii_lowercase();
    if ev.is_command(target) { return true; }
    match &ev.key {
        Key::Command(k) => fold_ctrl_char(*k) == target,
        Key::Text(t) if ev.mods.ctrl || ev.mods.cmd => {
            let mut chars = t.chars();
            matches!((chars.next(), chars.next()), (Some(c), None) if fold_ctrl_char(c) == target)
        }
        _ => false,
    }
}

pub(in crate::data_grid) fn is_space_key(ev: &KeyEvent) -> bool {
    matches!(&ev.key, Key::Command(' ')) || matches!(&ev.key, Key::Text(t) if t == " ")
}

pub(in crate::data_grid) fn scroll_cell_into_view<T: 'static>(
    shared: &GridShared<T>, display_row: usize, visual_col: usize, tx: &mut Tx,
) {
    let (Some(orig), Some(row_id)) = (shared.display.orig_index(display_row), shared.display.orig_index(display_row).and_then(|o| shared.row_key_at(o, None))) else {
        return;
    };
    let _ = orig;
    if let Some(col_res) = shared.columns.get(visual_col) {
        tx.scroll_into_view(grid_cell_key(&shared.key, &row_id, &col_res.def.id));
    } else {
        tx.scroll_into_view(grid_row_element_key(&shared.key, &row_id));
    }
}

fn cell_text_at<T: 'static>(shared: &GridShared<T>, display_row: usize, visual_col: usize) -> Option<String> {
    let (orig, col_res) = (shared.display.orig_index(display_row)?, shared.columns.get(visual_col)?);
    if let Some(p) = shared.batch_edits.borrow().get(&orig).and_then(|c| c.get(&col_res.def.id)) {
        return Some(p.text.clone());
    }
    shared.rows.with_row(orig, |item| col_res.def.extract_text(item, orig))
}

fn cell_non_empty<T: 'static>(shared: &GridShared<T>, r: usize, c: usize) -> bool {
    cell_text_at(shared, r, c).is_some_and(|t| !t.trim().is_empty())
}

pub(in crate::data_grid) fn jump_data_boundary<T: 'static>(
    shared: &GridShared<T>, row: usize, col: usize, key: Key,
) -> (usize, usize) {
    let (rows, cols) = (shared.display.len(), shared.columns.len());
    if rows == 0 || cols == 0 { return (row, col); }
    let (dr, dc): (isize, isize) = match key {
        Key::Left => (0, -1), Key::Right => (0, 1), Key::Up => (-1, 0), Key::Down => (1, 0),
        _ => return (row, col),
    };
    let step = |r: usize, c: usize| {
        let (nr, nc) = (r as isize + dr, c as isize + dc);
        (nr >= 0 && nc >= 0 && nr < rows as isize && nc < cols as isize).then_some((nr as usize, nc as usize))
    };
    let Some((mut nr, mut nc)) = step(row, col) else { return (row, col) };
    if cell_non_empty(shared, row, col) && cell_non_empty(shared, nr, nc) {
        while let Some((tr, tc)) = step(nr, nc) {
            if !cell_non_empty(shared, tr, tc) { break; }
            nr = tr; nc = tc;
        }
    } else {
        while !cell_non_empty(shared, nr, nc) {
            let Some((tr, tc)) = step(nr, nc) else { break };
            nr = tr; nc = tc;
        }
    }
    (nr, nc)
}

pub(in crate::data_grid) fn next_cell_in_range(
    bounds: ((usize, usize), (usize, usize)), cur: (usize, usize), backwards: bool,
) -> (usize, usize) {
    let (((r0, c0), (r1, c1)), r, c) = (bounds, cur.0.clamp(bounds.0.0, bounds.1.0), cur.1.clamp(bounds.0.1, bounds.1.1));
    if backwards {
        if c > c0 { (r, c - 1) } else if r > r0 { (r - 1, c1) } else { (r1, c1) }
    } else if c < c1 { (r, c + 1) } else if r < r1 { (r + 1, c0) } else { (r0, c0) }
}

fn active_single_bounds<T: 'static>(shared: &GridShared<T>, state: &GridStoreState) -> Option<((usize, usize), (usize, usize))> {
    let (rows, cols) = (shared.display.len(), shared.columns.len());
    if rows == 0 || cols == 0 { return None; }
    let ((r0, c0), (r1, c1)) = state.normalized_cell_ranges().last().copied().or_else(|| state.active_cell.map(|p| (p, p)))?;
    Some(((r0.min(rows - 1), c0.min(cols - 1)), (r1.min(rows - 1), c1.min(cols - 1))))
}

pub(in crate::data_grid) fn perform_fill_down<T: 'static>(shared: &Rc<GridShared<T>>, sa: StateAccess<'_>, tx: &mut Tx) -> bool {
    let Some(state) = shared.store.get::<GridStoreState>(&shared.scope, &shared.key) else { return false };
    let Some(((r0, c0), (r1, c1))) = active_single_bounds(shared, &state) else { return false };
    let (src_row, dst_start) = if r0 < r1 { (r0, r0 + 1) } else if r0 > 0 { (r0 - 1, r0) } else { return false };
    let mut planned = Vec::new();
    for r in dst_start..=r1 {
        for c in c0..=c1 {
            if is_editable_cell(shared, r, c) && let Some(v) = cell_text_at(shared, src_row, c)
                && validate_draft(shared, &shared.columns[c].def.id, &v).is_none()
            {
                planned.push((r, c, v));
            }
        }
    }
    apply_cell_mutations(shared, planned, state.cell_range, state.cell_range, state.active_cell, state.active_cell, sa, tx)
}

pub(in crate::data_grid) fn perform_fill_right<T: 'static>(shared: &Rc<GridShared<T>>, sa: StateAccess<'_>, tx: &mut Tx) -> bool {
    let Some(state) = shared.store.get::<GridStoreState>(&shared.scope, &shared.key) else { return false };
    let Some(((r0, c0), (r1, c1))) = active_single_bounds(shared, &state) else { return false };
    let (src_col, dst_start) = if c0 < c1 { (c0, c0 + 1) } else if c0 > 0 { (c0 - 1, c0) } else { return false };
    let mut planned = Vec::new();
    for r in r0..=r1 {
        let Some(v) = cell_text_at(shared, r, src_col) else { continue };
        for c in dst_start..=c1 {
            if is_editable_cell(shared, r, c) && validate_draft(shared, &shared.columns[c].def.id, &v).is_none() {
                planned.push((r, c, v.clone()));
            }
        }
    }
    apply_cell_mutations(shared, planned, state.cell_range, state.cell_range, state.active_cell, state.active_cell, sa, tx)
}

pub(in crate::data_grid) fn select_entire_column<T: 'static>(shared: &GridShared<T>, tx: &mut Tx) -> bool {
    let (rows, cols) = (shared.display.len(), shared.columns.len());
    if rows == 0 || cols == 0 { return false; }
    let mut changed = false;
    shared.update(|st| {
        if let Some(((_, c0), (_, c1))) = active_single_bounds(shared, st) {
            st.set_single_cell_range((0, c0), (rows - 1, c1));
            st.active_cell = Some((st.active_cell.map_or(0, |(r, _)| r.min(rows - 1)), c0));
            changed = true;
        }
    });
    if changed { tx.instant(); }
    changed
}

pub(in crate::data_grid) fn select_entire_row<T: 'static>(shared: &GridShared<T>, tx: &mut Tx) -> bool {
    let (rows, cols) = (shared.display.len(), shared.columns.len());
    if rows == 0 || cols == 0 { return false; }
    let mut changed = false;
    shared.update(|st| {
        if let Some(((r0, _), (r1, _))) = active_single_bounds(shared, st) {
            st.set_single_cell_range((r0, 0), (r1, cols - 1));
            st.active_cell = Some((r0, st.active_cell.map_or(0, |(_, c)| c.min(cols - 1))));
            changed = true;
        }
    });
    if changed { tx.instant(); }
    changed
}

pub(in crate::data_grid) fn today_iso_date() -> String {
    let days = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64).div_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:04}-{m:02}-{d:02}", yoe as i64 + era * 400 + i64::from(m <= 2))
}

pub(in crate::data_grid) fn perform_insert_today<T: 'static>(shared: &Rc<GridShared<T>>, sa: StateAccess<'_>, tx: &mut Tx) -> bool {
    let Some(state) = shared.store.get::<GridStoreState>(&shared.scope, &shared.key) else { return false };
    let Some(((r0, c0), (r1, c1))) = active_single_bounds(shared, &state) else { return false };
    let today = today_iso_date();
    let mut planned = Vec::new();
    for r in r0..=r1 {
        for c in c0..=c1 {
            if let Some(col_res) = shared.columns.get(c) && is_editable_cell(shared, r, c) && validate_draft(shared, &col_res.def.id, &today).is_none() {
                planned.push((r, c, today.clone()));
            }
        }
    }
    apply_cell_mutations(shared, planned, state.cell_range, state.cell_range, state.active_cell, state.active_cell, sa, tx)
}

pub(in crate::data_grid) fn commit_edit_fill_range<T: 'static>(shared: &Rc<GridShared<T>>, sa: StateAccess<'_>, tx: &mut Tx) -> bool {
    let Some(state) = shared.store.get::<GridStoreState>(&shared.scope, &shared.key) else { return false };
    let Some(edit) = state.editing.clone() else { return false };
    let new_text = edit.draft.text.clone();
    if let Some(err) = validate_draft(shared, &edit.column_id, &new_text) {
        mark_edit_error(shared, &err, tx);
        return false;
    }
    let mut targets: BTreeSet<(usize, usize)> = BTreeSet::new();
    for ((r0, c0), (r1, c1)) in clamped_normalized_ranges(&state.normalized_cell_ranges(), shared.display.len(), shared.columns.len()) {
        for r in r0..=r1 {
            for c in c0..=c1 { targets.insert((r, c)); }
        }
    }
    targets.insert((edit.display_row, edit.visual_col));
    shared.update(|st| {
        st.editing = None;
        st.pending_edit_scroll = None;
        st.col_window.pinned_col = None;
        st.active_formula_refs.clear();
    });
    let planned: Vec<_> = targets.into_iter().filter(|&(r, c)| {
        let Some(col_res) = shared.columns.get(c) else { return false };
        is_editable_cell(shared, r, c) && ((r == edit.display_row && c == edit.visual_col) || validate_draft(shared, &col_res.def.id, &new_text).is_none())
    }).map(|(r, c)| (r, c, new_text.clone())).collect();
    let _ = apply_cell_mutations(shared, planned, state.cell_range, state.cell_range, state.active_cell, state.active_cell, sa, tx);
    tx.focus(grid_focus_key(&shared.key), false);
    tx.instant();
    true
}

pub(in crate::data_grid) fn note_cell_click(st: &mut GridStoreState, row: usize, col: usize, mods: Mods) {
    let plain = !mods.shift && !mods.ctrl && !mods.cmd && !mods.alt;
    st.double_click_eligible = plain && st.last_click_cell == Some((row, col));
    st.last_click_cell = plain.then_some((row, col));
}

pub(in crate::data_grid) fn consume_double_click_edit<T: 'static>(shared: &GridShared<T>) -> bool {
    let mut ok = false;
    shared.update(|st| {
        ok = st.double_click_eligible;
        st.double_click_eligible = false;
        if ok { st.last_click_cell = None; }
    });
    ok
}

pub(in crate::data_grid) fn clear_double_click_arm<T: 'static>(shared: &GridShared<T>) {
    if shared.store.read_with::<GridStoreState, _>(&shared.scope, &shared.key, |st| st.last_click_cell.is_some() || st.double_click_eligible).unwrap_or(false) {
        shared.update(|st| { st.last_click_cell = None; st.double_click_eligible = false; });
    }
}
