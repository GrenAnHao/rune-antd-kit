//! Multi-range cell selection geometry and public range APIs (AG Grid Enterprise multi-range
//! `RangeService` parity): disjoint rectangles, intersection splitting, merge detection for
//! clipboard export, and `getCellRanges` / `addCellRange` / `setCellRanges` / `clearRangeSelection`.

use rune::Tx;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::SelectionMode;

use super::{GridStoreState, normalized_cell_range, update_grid_state};

/// One 2D cell range `(anchor, focus)` in display-row / visual-column coordinates.
pub type GridCellRange = ((usize, usize), (usize, usize));

pub(crate) fn ranges_of(state: &GridStoreState) -> Vec<GridCellRange> {
    if !state.cell_ranges.is_empty() {
        state.cell_ranges.clone()
    } else {
        state.cell_range.into_iter().collect()
    }
}

pub(crate) fn normalized_ranges_of(state: &GridStoreState) -> Vec<GridCellRange> {
    ranges_of(state)
        .into_iter()
        .map(|(a, b)| normalized_cell_range(a, b))
        .collect()
}

/// Returns normalized cell ranges when cell-range copy should take precedence over row selection
/// (AG Grid clipboard priority: Range > Row > Focus; single active cell with multiple selected rows
/// lets row selection win, matching previous behavior).
pub(crate) fn active_cell_ranges(
    state: &GridStoreState,
    cell_selection: bool,
) -> Option<Vec<GridCellRange>> {
    if !cell_selection {
        return None;
    }
    let normalized = normalized_ranges_of(state);
    if normalized.is_empty() {
        return None;
    }
    let single_cell = normalized.len() == 1 && rect_is_single(normalized[0]);
    if single_cell && state.selection.selected().len() > 1 {
        return None;
    }
    Some(normalized)
}

/// Builds export sections `(display_rows, visual_cols)`. Mergeable ranges collapse to one sorted
/// union section (AG Grid `buildDataFromMergedRanges`), otherwise each range is its own section
/// in selection order (`buildDataFromRanges`).
pub(crate) fn export_sections(
    raw: &[GridCellRange],
    rows: usize,
    cols: usize,
) -> Vec<(Vec<usize>, Vec<usize>)> {
    let clamped = clamped_normalized_ranges(raw, rows, cols);
    if clamped.is_empty() {
        return Vec::new();
    }
    if rects_mergeable(&clamped) {
        let (r, c) = union_rows_cols(&clamped);
        vec![(r, c)]
    } else {
        clamped
            .into_iter()
            .map(|((r0, c0), (r1, c1))| ((r0..=r1).collect(), (c0..=c1).collect()))
            .collect()
    }
}

/// Normalizes and clamps every selected range to the current display rows/columns.
pub(crate) fn clamped_normalized_ranges(
    raw: &[GridCellRange],
    rows: usize,
    cols: usize,
) -> Vec<GridCellRange> {
    if rows == 0 || cols == 0 {
        return Vec::new();
    }
    let max_r = rows - 1;
    let max_c = cols - 1;
    raw.iter()
        .filter_map(|&(a, b)| {
            let ((r0, c0), (r1, c1)) = normalized_cell_range(a, b);
            // Entirely out-of-bounds ranges are ignored instead of collapsing onto the last cell.
            if r0 >= rows || c0 >= cols {
                return None;
            }
            Some((
                (r0, c0),
                (r1.min(max_r), c1.min(max_c)),
            ))
        })
        .collect()
}

pub(crate) fn rect_contains(rect: GridCellRange, row: usize, col: usize) -> bool {
    let ((r0, c0), (r1, c1)) = rect;
    row >= r0 && row <= r1 && col >= c0 && col <= c1
}

pub(crate) fn rect_is_single(rect: GridCellRange) -> bool {
    rect.0 == rect.1
}

/// Returns the portions of normalized rectangle `prev` left after removing `cut` (up to four
/// disjoint rectangles: top, middle-left, middle-right, bottom).
pub(crate) fn subtract_rect(prev: GridCellRange, cut: GridCellRange) -> Vec<GridCellRange> {
    let ((pr0, pc0), (pr1, pc1)) = prev;
    let ((cr0, cc0), (cr1, cc1)) = cut;
    let ir0 = pr0.max(cr0);
    let ic0 = pc0.max(cc0);
    let ir1 = pr1.min(cr1);
    let ic1 = pc1.min(cc1);
    if ir0 > ir1 || ic0 > ic1 {
        return vec![prev];
    }
    let mut out = Vec::with_capacity(4);
    if pr0 < ir0 {
        out.push(((pr0, pc0), (ir0 - 1, pc1)));
    }
    if pc0 < ic0 {
        out.push(((ir0, pc0), (ir1, ic0 - 1)));
    }
    if ic1 < pc1 {
        out.push(((ir0, ic1 + 1), (ir1, pc1)));
    }
    if ir1 < pr1 {
        out.push(((ir1 + 1, pc0), (pr1, pc1)));
    }
    out
}

/// Subtracts `new_range` from every earlier range (the newest range takes precedence) and appends
/// `new_range` last.
pub(crate) fn append_disjoint(
    previous: &[GridCellRange],
    new_range: GridCellRange,
) -> Vec<GridCellRange> {
    let cutter = normalized_cell_range(new_range.0, new_range.1);
    let mut next = Vec::with_capacity(previous.len() + 1);
    for &prev in previous {
        let prev_norm = normalized_cell_range(prev.0, prev.1);
        let pieces = subtract_rect(prev_norm, cutter);
        if pieces.len() == 1 && pieces[0] == prev_norm {
            next.push(prev);
        } else {
            next.extend(pieces);
        }
    }
    next.push(new_range);
    next
}

/// Counts unique selected cells across possibly overlapping rectangles using a sweep-line union
/// over rectangle bands (`O(R^2 log R)` instead of iterating every covered row/cell, so huge or
/// out-of-bounds ranges cannot hang or overflow).
pub(crate) fn unique_cell_count(rects: &[GridCellRange]) -> usize {
    if rects.is_empty() {
        return 0;
    }
    let mut row_bounds: Vec<u128> = Vec::with_capacity(rects.len() * 2);
    for &((r0, _), (r1, _)) in rects {
        row_bounds.push(r0 as u128);
        row_bounds.push(r1 as u128 + 1);
    }
    row_bounds.sort_unstable();
    row_bounds.dedup();
    let mut area: u128 = 0;
    for band in row_bounds.windows(2) {
        let (y0, y1) = (band[0], band[1]);
        if y1 <= y0 {
            continue;
        }
        let mut spans: Vec<(u128, u128)> = Vec::new();
        for &((r0, c0), (r1, c1)) in rects {
            if r0 as u128 <= y0 && y0 <= r1 as u128 {
                spans.push((c0 as u128, c1 as u128 + 1));
            }
        }
        if spans.is_empty() {
            continue;
        }
        spans.sort_unstable();
        let (mut cur_l, mut cur_h) = spans[0];
        let mut covered: u128 = 0;
        for &(l, h) in &spans[1..] {
            if l <= cur_h {
                if h > cur_h {
                    cur_h = h;
                }
            } else {
                covered += cur_h - cur_l;
                cur_l = l;
                cur_h = h;
            }
        }
        covered += cur_h - cur_l;
        area = area.saturating_add((y1 - y0).saturating_mul(covered));
        if area > usize::MAX as u128 {
            return usize::MAX;
        }
    }
    area as usize
}

/// AG Grid `areAllRangesAbleToMerge`: every row touched by any range must cover the same column
/// set. Swept over row interval bands so huge ranges never expand into per-cell sets.
pub(crate) fn rects_mergeable(rects: &[GridCellRange]) -> bool {
    if rects.len() <= 1 {
        return true;
    }
    let mut boundaries: Vec<u128> = Vec::with_capacity(rects.len() * 2);
    for &((r0, _), (r1, _)) in rects {
        if r0 <= r1 {
            boundaries.push(r0 as u128);
            boundaries.push(r1 as u128 + 1);
        }
    }
    boundaries.sort_unstable();
    boundaries.dedup();
    let mut expected: Option<Vec<(u128, u128)>> = None;
    for band in boundaries.windows(2) {
        let (y0, y1) = (band[0], band[1]);
        if y1 <= y0 {
            continue;
        }
        let mut spans: Vec<(u128, u128)> = Vec::new();
        let mut any_active = false;
        for &((r0, c0), (r1, c1)) in rects {
            if r0 as u128 <= y0 && y0 <= r1 as u128 {
                any_active = true;
                if c0 <= c1 {
                    spans.push((c0 as u128, c1 as u128 + 1));
                }
            }
        }
        if !any_active {
            continue;
        }
        spans.sort_unstable();
        let mut merged: Vec<(u128, u128)> = Vec::new();
        for (lo, hi) in spans {
            match merged.last_mut() {
                Some(last) if lo <= last.1 => last.1 = last.1.max(hi),
                _ => merged.push((lo, hi)),
            }
        }
        match &expected {
            None => expected = Some(merged),
            Some(prev) if *prev != merged => return false,
            _ => {}
        }
    }
    true
}

fn union_axis(intervals: impl Iterator<Item = (usize, usize)>) -> Vec<usize> {
    let mut ranges: Vec<(usize, usize)> = intervals.filter(|&(lo, hi)| lo <= hi).collect();
    ranges.sort_unstable();
    let mut merged: Vec<(usize, usize)> = Vec::new();
    for (lo, hi) in ranges {
        match merged.last_mut() {
            Some(last) if lo <= last.1.saturating_add(1) => last.1 = last.1.max(hi),
            _ => merged.push((lo, hi)),
        }
    }
    let mut out = Vec::new();
    for (lo, hi) in merged {
        out.extend(lo..=hi);
    }
    out
}

/// Sorted union of rows and columns covered by `rects`.
pub(crate) fn union_rows_cols(rects: &[GridCellRange]) -> (Vec<usize>, Vec<usize>) {
    if let [((r0, c0), (r1, c1))] = *rects {
        return (
            (r0..=r1).collect(),
            (c0..=c1).collect(),
        );
    }
    (
        union_axis(rects.iter().map(|&((r0, _), (r1, _))| (r0, r1))),
        union_axis(rects.iter().map(|&((_, c0), (_, c1))| (c0, c1))),
    )
}

impl GridStoreState {
    /// Collapses all ranges into a single cell range and keeps `cell_range` in sync.
    pub fn set_single_cell_range(
        &mut self,
        anchor: (usize, usize),
        focus: (usize, usize),
    ) {
        self.cell_ranges.clear();
        self.cell_ranges.push((anchor, focus));
        self.cell_range = Some((anchor, focus));
    }

    /// Removes every cell range and clears the legacy `cell_range` mirror.
    pub fn clear_cell_ranges(&mut self) {
        self.cell_ranges.clear();
        self.cell_range = None;
    }

    /// Appends a new range, subtracting it from earlier ranges so committed ranges stay disjoint.
    pub fn append_cell_range(&mut self, anchor: (usize, usize), focus: (usize, usize)) {
        let next = append_disjoint(&self.cell_ranges, (anchor, focus));
        self.cell_ranges = next;
        self.cell_range = Some((anchor, focus));
    }

    /// Replaces the latest range's focus without touching earlier ranges (drag preview).
    pub fn preview_latest_cell_range(&mut self, anchor: (usize, usize), focus: (usize, usize)) {
        if let Some(last) = self.cell_ranges.last_mut() {
            *last = (anchor, focus);
            self.cell_range = Some((anchor, focus));
        } else {
            self.set_single_cell_range(anchor, focus);
        }
    }

    /// Extends/updates the latest range and subtracts it from earlier ranges.
    pub fn set_latest_cell_range_disjoint(
        &mut self,
        anchor: (usize, usize),
        focus: (usize, usize),
    ) {
        if self.cell_ranges.is_empty() {
            self.set_single_cell_range(anchor, focus);
            return;
        }
        let mut prefix = std::mem::take(&mut self.cell_ranges);
        prefix.pop();
        let next = append_disjoint(&prefix, (anchor, focus));
        self.cell_ranges = next;
        self.cell_range = Some((anchor, focus));
    }

    /// Re-applies intersection subtraction after a drag commits, keeping the newest range last.
    pub fn commit_latest_cell_range_disjoint(&mut self) {
        if self.cell_ranges.len() <= 1 {
            self.cell_range = self.cell_ranges.last().copied();
            return;
        }
        let len = self.cell_ranges.len();
        let last = self.cell_ranges[len - 1];
        let prefix = self.cell_ranges[..len - 1].to_vec();
        self.cell_ranges = append_disjoint(&prefix, last);
        self.cell_range = Some(self.cell_ranges.last().copied().unwrap_or(last));
    }

    /// Normalized selected ranges, including a fallback for legacy `cell_range` writes.
    pub fn normalized_cell_ranges(&self) -> Vec<GridCellRange> {
        normalized_ranges_of(self)
    }

    pub fn range_count(&self) -> usize {
        if self.cell_ranges.is_empty() && self.cell_range.is_some() {
            1
        } else {
            self.cell_ranges.len()
        }
    }

    pub fn cell_in_any_range(&self, row: usize, col: usize) -> bool {
        self.normalized_cell_ranges()
            .iter()
            .any(|&rect| rect_contains(rect, row, col))
    }
}

/// Returns the normalized selected cell ranges (`getCellRanges` parity).
pub fn cell_ranges(cx: &UiCtx, grid_key: &str) -> Vec<GridCellRange> {
    cx.store()
        .get::<GridStoreState>(cx.scope(), grid_key)
        .map(|st| normalized_ranges_of(&st))
        .unwrap_or_default()
}

/// Appends a disjoint range to the current cell selection (`addCellRange` parity).
pub fn add_cell_range(cx: &UiCtx, grid_key: &str, range: GridCellRange, tx: &mut Tx) {
    let ((r0, c0), (r1, c1)) = normalized_cell_range(range.0, range.1);
    update_grid_state(
        cx.store(),
        cx.scope(),
        grid_key,
        SelectionMode::Multiple,
        |st| {
            st.append_cell_range((r0, c0), (r1, c1));
            st.active_cell = Some((r1, c1));
        },
    );
    tx.instant();
}

/// Replaces all selected cell ranges with `ranges` (`setCellRanges` parity), keeping them disjoint.
pub fn set_cell_ranges(
    cx: &UiCtx,
    grid_key: &str,
    ranges: &[GridCellRange],
    tx: &mut Tx,
) {
    update_grid_state(
        cx.store(),
        cx.scope(),
        grid_key,
        SelectionMode::Multiple,
        |st| {
            st.clear_cell_ranges();
            for &(a, b) in ranges {
                let ((r0, c0), (r1, c1)) = normalized_cell_range(a, b);
                st.append_cell_range((r0, c0), (r1, c1));
            }
            if let Some((_, b)) = st.cell_range {
                st.active_cell = Some(b);
            }
        },
    );
    tx.instant();
}

/// Clears all selected cell ranges (`clearRangeSelection` parity).
pub fn clear_range_selection(cx: &UiCtx, grid_key: &str, tx: &mut Tx) {
    update_grid_state(
        cx.store(),
        cx.scope(),
        grid_key,
        SelectionMode::Multiple,
        |st| {
            st.clear_cell_ranges();
        },
    );
    tx.instant();
}
