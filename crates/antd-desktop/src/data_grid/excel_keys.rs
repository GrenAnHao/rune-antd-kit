//! Excel-grade spreadsheet keyboard shortcuts, robust cross-platform chord matching,
//! 2D cell scroll-into-view, data-boundary jumping (`Ctrl+Arrow`), in-range `Tab` cycling,
//! `Ctrl+D`/`Ctrl+R` fill, `Ctrl+Space`/`Shift+Space` selection, `Ctrl+;` today stamp,
//! and `Ctrl+Enter` batch-fill commit while inline editing.

use std::collections::BTreeSet;
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use rune::{Key, KeyEvent, StateAccess, Tx};

use super::editing::{mark_edit_error, validate_draft};
use super::range_selection;
use super::undo_redo::{self, GridUndoAction};
use super::{
    GridShared, GridStoreState, grid_cell_key, grid_focus_key, grid_row_element_key,
};

/// Folds ASCII C0 control characters (`U+0001..=U+001A`) back to `'a'..='z'` and lowercases ASCII.
pub(super) fn fold_ctrl_char(ch: char) -> char {
    if matches!(ch, '\u{01}'..='\u{1a}') {
        char::from(ch as u8 + 0x60)
    } else {
        ch.to_ascii_lowercase()
    }
}

/// Robustly matches `Ctrl`/`Cmd` + `ch` across Windows, Linux, and macOS (including CapsLock and
/// C0 control-code `Key::Text` / `Key::Command` inputs).
pub(super) fn is_primary_char(ev: &KeyEvent, ch: char) -> bool {
    let target = ch.to_ascii_lowercase();
    if ev.is_command(target) {
        return true;
    }
    match &ev.key {
        Key::Command(k) => fold_ctrl_char(*k) == target,
        Key::Text(t) if (ev.mods.ctrl || ev.mods.cmd) => {
            let mut chars = t.chars();
            matches!((chars.next(), chars.next()), (Some(c), None) if fold_ctrl_char(c) == target)
        }
        _ => false,
    }
}

/// Matches the Space key in both normal (`Key::Text(" ")`) and command (`Key::Command(' ')`) forms.
pub(super) fn is_space_key(ev: &KeyEvent) -> bool {
    matches!(&ev.key, Key::Command(' ')) || matches!(&ev.key, Key::Text(t) if t == " ")
}

/// Scrolls the exact 2D cell `(display_row, visual_col)` into view when possible, falling back to
/// the row key for non-data rows (group headers, totals, detail panels).
pub(super) fn scroll_cell_into_view<T: 'static>(
    shared: &GridShared<T>,
    display_row: usize,
    visual_col: usize,
    tx: &mut Tx,
) {
    let Some(orig) = shared.display.orig_index(display_row) else {
        return;
    };
    let Some(row_id) = shared.row_key_at(orig, None) else {
        return;
    };
    if let Some(col_res) = shared.columns.get(visual_col) {
        tx.scroll_into_view(grid_cell_key(&shared.key, &row_id, &col_res.def.id));
    } else {
        tx.scroll_into_view(grid_row_element_key(&shared.key, &row_id));
    }
}

fn cell_text_at<T: 'static>(
    shared: &GridShared<T>,
    display_row: usize,
    visual_col: usize,
) -> Option<String> {
    let orig = shared.display.orig_index(display_row)?;
    let col_res = shared.columns.get(visual_col)?;
    if let Some(pending) = shared
        .batch_edits
        .borrow()
        .get(&orig)
        .and_then(|cols| cols.get(&col_res.def.id))
    {
        return Some(pending.text.clone());
    }
    shared
        .rows
        .with_row(orig, |item| col_res.def.extract_text(item, orig))
}

fn cell_non_empty<T: 'static>(
    shared: &GridShared<T>,
    display_row: usize,
    visual_col: usize,
) -> bool {
    cell_text_at(shared, display_row, visual_col).is_some_and(|t| !t.trim().is_empty())
}

/// Computes the Excel `Ctrl+Arrow` data-boundary jump target from `(row, col)`.
/// When current and immediate next cell are both non-empty, jumps to the last non-empty cell
/// before a gap (or grid edge); otherwise jumps to the next non-empty cell (or grid edge).
pub(super) fn jump_data_boundary<T: 'static>(
    shared: &GridShared<T>,
    row: usize,
    col: usize,
    key: Key,
) -> (usize, usize) {
    let rows = shared.display.len();
    let cols = shared.columns.len();
    if rows == 0 || cols == 0 {
        return (row, col);
    }
    let (dr, dc): (isize, isize) = match key {
        Key::Left => (0, -1),
        Key::Right => (0, 1),
        Key::Up => (-1, 0),
        Key::Down => (1, 0),
        _ => return (row, col),
    };
    let step = |r: usize, c: usize| -> Option<(usize, usize)> {
        let nr = r as isize + dr;
        let nc = c as isize + dc;
        if nr < 0 || nc < 0 || nr >= rows as isize || nc >= cols as isize {
            None
        } else {
            Some((nr as usize, nc as usize))
        }
    };
    let Some((mut nr, mut nc)) = step(row, col) else {
        return (row, col);
    };
    let cur_filled = cell_non_empty(shared, row, col);
    let next_filled = cell_non_empty(shared, nr, nc);
    if cur_filled && next_filled {
        let mut last = (nr, nc);
        while let Some((tr, tc)) = step(nr, nc) {
            if !cell_non_empty(shared, tr, tc) {
                break;
            }
            nr = tr;
            nc = tc;
            last = (nr, nc);
        }
        last
    } else {
        while !cell_non_empty(shared, nr, nc) {
            let Some((tr, tc)) = step(nr, nc) else {
                return (nr, nc);
            };
            nr = tr;
            nc = tc;
        }
        (nr, nc)
    }
}

/// Cycles `(r, c)` left-to-right, top-to-bottom within the inclusive rectangle `bounds`.
pub(super) fn next_cell_in_range(
    bounds: ((usize, usize), (usize, usize)),
    cur: (usize, usize),
    backwards: bool,
) -> (usize, usize) {
    let ((r0, c0), (r1, c1)) = bounds;
    let r = cur.0.clamp(r0, r1);
    let c = cur.1.clamp(c0, c1);
    if backwards {
        if c > c0 {
            (r, c - 1)
        } else if r > r0 {
            (r - 1, c1)
        } else {
            (r1, c1)
        }
    } else if c < c1 {
        (r, c + 1)
    } else if r < r1 {
        (r + 1, c0)
    } else {
        (r0, c0)
    }
}

fn active_single_bounds<T: 'static>(
    shared: &GridShared<T>,
    state: &GridStoreState,
) -> Option<((usize, usize), (usize, usize))> {
    let rows = shared.display.len();
    let cols = shared.columns.len();
    if rows == 0 || cols == 0 {
        return None;
    }
    let ((r0, c0), (r1, c1)) = state
        .normalized_cell_ranges()
        .last()
        .copied()
        .or_else(|| {
            state
                .active_cell
                .map(|p| (p, p))
        })?;
    Some(((r0.min(rows - 1), c0.min(cols - 1)), (r1.min(rows - 1), c1.min(cols - 1))))
}

fn apply_planned_changes<T: 'static>(
    shared: &Rc<GridShared<T>>,
    planned: Vec<(usize, usize, String)>,
    init_range: Option<((usize, usize), (usize, usize))>,
    init_active: Option<(usize, usize)>,
    mut sa: StateAccess<'_>,
    tx: &mut Tx,
) -> bool {
    if planned.is_empty() {
        return false;
    }
    let mut undo_changes = Vec::new();
    for (r, c, val) in &planned {
        if let Some(ch) = undo_redo::snapshot_cell_change(shared, *r, *c, val) {
            undo_changes.push(ch);
        }
    }
    for (r, c, val) in planned {
        range_selection::emit_cell_change(shared, r, c, &val, sa.reborrow(), tx);
    }
    if !undo_changes.is_empty() {
        undo_redo::record_action(
            shared,
            GridUndoAction {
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
    true
}

/// Excel `Ctrl+D`: fills top row of selection down (or row above into a single-row selection).
pub(super) fn perform_fill_down<T: 'static>(
    shared: &Rc<GridShared<T>>,
    sa: StateAccess<'_>,
    tx: &mut Tx,
) -> bool {
    let Some(state) = shared.store.get::<GridStoreState>(&shared.scope, &shared.key) else {
        return false;
    };
    let Some(((r0, c0), (r1, c1))) = active_single_bounds(shared, &state) else {
        return false;
    };
    let (src_row, dst_start) = if r0 < r1 {
        (r0, r0 + 1)
    } else if r0 > 0 {
        (r0 - 1, r0)
    } else {
        return false;
    };
    let (init_range, init_active) = (state.cell_range, state.active_cell);
    let mut planned = Vec::new();
    for r in dst_start..=r1 {
        if !shared.display.is_data_row(r)
            || shared.is_display_row_disabled(r)
        {
            continue;
        }
        for c in c0..=c1 {
            if !shared.columns.get(c).is_some_and(|col| col.def.is_editable()) {
                continue;
            }
            if let Some(val) = cell_text_at(shared, src_row, c) {
                planned.push((r, c, val));
            }
        }
    }
    apply_planned_changes(shared, planned, init_range, init_active, sa, tx)
}

/// Excel `Ctrl+R`: fills leftmost column of selection right (or column left into a single-col selection).
pub(super) fn perform_fill_right<T: 'static>(
    shared: &Rc<GridShared<T>>,
    sa: StateAccess<'_>,
    tx: &mut Tx,
) -> bool {
    let Some(state) = shared.store.get::<GridStoreState>(&shared.scope, &shared.key) else {
        return false;
    };
    let Some(((r0, c0), (r1, c1))) = active_single_bounds(shared, &state) else {
        return false;
    };
    let (src_col, dst_start) = if c0 < c1 {
        (c0, c0 + 1)
    } else if c0 > 0 {
        (c0 - 1, c0)
    } else {
        return false;
    };
    let (init_range, init_active) = (state.cell_range, state.active_cell);
    let mut planned = Vec::new();
    for r in r0..=r1 {
        if !shared.display.is_data_row(r)
            || shared.is_display_row_disabled(r)
        {
            continue;
        }
        let Some(val) = cell_text_at(shared, r, src_col) else {
            continue;
        };
        for c in dst_start..=c1 {
            if shared.columns.get(c).is_some_and(|col| col.def.is_editable()) {
                planned.push((r, c, val.clone()));
            }
        }
    }
    apply_planned_changes(shared, planned, init_range, init_active, sa, tx)
}

/// Excel `Ctrl+Space`: selects the entire height of the currently spanned column(s).
pub(super) fn select_entire_column<T: 'static>(shared: &GridShared<T>, tx: &mut Tx) -> bool {
    let rows = shared.display.len();
    let cols = shared.columns.len();
    if rows == 0 || cols == 0 {
        return false;
    }
    let mut changed = false;
    shared.update(|st| {
        if let Some(((_, c0), (_, c1))) = active_single_bounds(shared, st) {
            st.set_single_cell_range((0, c0), (rows - 1, c1));
            let active_r = st.active_cell.map_or(0, |(r, _)| r.min(rows - 1));
            st.active_cell = Some((active_r, c0));
            changed = true;
        }
    });
    if changed {
        tx.instant();
    }
    changed
}

/// Excel `Shift+Space`: selects the entire width of the currently spanned row(s).
pub(super) fn select_entire_row<T: 'static>(shared: &GridShared<T>, tx: &mut Tx) -> bool {
    let rows = shared.display.len();
    let cols = shared.columns.len();
    if rows == 0 || cols == 0 {
        return false;
    }
    let mut changed = false;
    shared.update(|st| {
        if let Some(((r0, _), (r1, _))) = active_single_bounds(shared, st) {
            st.set_single_cell_range((r0, 0), (r1, cols - 1));
            let active_c = st.active_cell.map_or(0, |(_, c)| c.min(cols - 1));
            st.active_cell = Some((r0, active_c));
            changed = true;
        }
    });
    if changed {
        tx.instant();
    }
    changed
}

/// Formats today's UTC calendar date as ISO `YYYY-MM-DD` (Howard Hinnant civil-from-days).
pub(super) fn today_iso_date() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let days = secs.div_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{year:04}-{m:02}-{d:02}")
}

/// Excel `Ctrl+;`: inserts today's `YYYY-MM-DD` date into all valid editable cells in selection.
pub(super) fn perform_insert_today<T: 'static>(
    shared: &Rc<GridShared<T>>,
    sa: StateAccess<'_>,
    tx: &mut Tx,
) -> bool {
    let Some(state) = shared.store.get::<GridStoreState>(&shared.scope, &shared.key) else {
        return false;
    };
    let Some(bounds) = active_single_bounds(shared, &state) else {
        return false;
    };
    let today = today_iso_date();
    let ((r0, c0), (r1, c1)) = bounds;
    let mut planned = Vec::new();
    for r in r0..=r1 {
        if !shared.display.is_data_row(r)
            || shared.is_display_row_disabled(r)
        {
            continue;
        }
        for c in c0..=c1 {
            let Some(col_res) = shared.columns.get(c) else { continue };
            if !col_res.def.is_editable() {
                continue;
            }
            if validate_draft(shared, &col_res.def.id, &today).is_none() {
                planned.push((r, c, today.clone()));
            }
        }
    }
    apply_planned_changes(shared, planned, state.cell_range, state.active_cell, sa, tx)
}

/// Excel `Ctrl+Enter` while inline editing: commits the draft across every editable cell in all
/// active selection ranges in one undo transaction while preserving the selection rectangle.
pub(super) fn commit_edit_fill_range<T: 'static>(
    shared: &Rc<GridShared<T>>,
    sa: StateAccess<'_>,
    tx: &mut Tx,
) -> bool {
    let Some(state) = shared.store.get::<GridStoreState>(&shared.scope, &shared.key) else {
        return false;
    };
    let Some(edit) = state.editing.clone() else {
        return false;
    };
    let new_text = edit.draft.text.clone();
    if let Some(err) = validate_draft(shared, &edit.column_id, &new_text) {
        mark_edit_error(shared, &err, tx);
        return false;
    }
    let mut targets: BTreeSet<(usize, usize)> = BTreeSet::new();
    let raw = state.normalized_cell_ranges();
    let clamped = super::ranges::clamped_normalized_ranges(
        &raw,
        shared.display.len(),
        shared.columns.len(),
    );
    for ((r0, c0), (r1, c1)) in clamped {
        for r in r0..=r1 {
            for c in c0..=c1 {
                targets.insert((r, c));
            }
        }
    }
    targets.insert((edit.display_row, edit.visual_col));

    let init_range = state.cell_range;
    let init_active = state.active_cell;
    shared.update(|st| {
        st.editing = None;
        st.pending_edit_scroll = None;
        st.col_window.pinned_col = None;
    });

    let mut planned = Vec::new();
    for (r, c) in targets {
        if !shared.display.is_data_row(r)
            || shared.is_display_row_disabled(r)
        {
            continue;
        }
        let Some(col_res) = shared.columns.get(c) else { continue };
        if !col_res.def.is_editable() {
            continue;
        }
        let is_origin = r == edit.display_row && c == edit.visual_col;
        if is_origin || validate_draft(shared, &col_res.def.id, &new_text).is_none() {
            planned.push((r, c, new_text.clone()));
        }
    }
    let _ = apply_planned_changes(shared, planned, init_range, init_active, sa, tx);
    tx.focus(grid_focus_key(&shared.key), false);
    tx.instant();
    true
}

/// Records a cell click so only two consecutive plain clicks on the same cell arm double-click
/// inline editing (ignoring clicks separated by keyboard navigation or modifiers).
pub(super) fn note_cell_click(
    st: &mut GridStoreState,
    row: usize,
    col: usize,
    mods: rune::Mods,
) {
    let plain = !mods.shift && !mods.ctrl && !mods.cmd && !mods.alt;
    st.double_click_eligible = plain && st.last_click_cell == Some((row, col));
    st.last_click_cell = plain.then_some((row, col));
}

/// Consumes double-click edit eligibility. When `false`, preserves `last_click_cell` so a first
/// click after keyboard navigation remains armed for a genuine follow-up double-click.
pub(super) fn consume_double_click_edit<T: 'static>(shared: &GridShared<T>) -> bool {
    let mut ok = false;
    shared.update(|st| {
        ok = st.double_click_eligible;
        st.double_click_eligible = false;
        if ok {
            st.last_click_cell = None;
        }
    });
    ok
}

/// Disarms double-click edit tracking on grid-level keystrokes without bumping the store when
/// already unarmed.
pub(super) fn clear_double_click_arm<T: 'static>(shared: &GridShared<T>) {
    let armed = shared
        .store
        .read_with::<GridStoreState, _>(&shared.scope, &shared.key, |st| {
            st.last_click_cell.is_some() || st.double_click_eligible
        })
        .unwrap_or(false);
    if armed {
        shared.update(|st| {
            st.last_click_cell = None;
            st.double_click_eligible = false;
        });
    }
}
