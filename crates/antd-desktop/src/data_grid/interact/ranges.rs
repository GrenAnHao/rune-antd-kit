//! Multi-range cell selection geometry and public range APIs (`RangeService` parity).

use rune::Tx;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::SelectionMode;

use crate::data_grid::{GridStoreState, normalized_cell_range, update_grid_state};

pub type GridCellRange = ((usize, usize), (usize, usize));

pub(crate) fn ranges_of(state: &GridStoreState) -> Vec<GridCellRange> {
    if !state.cell_ranges.is_empty() { state.cell_ranges.clone() } else { state.cell_range.into_iter().collect() }
}

pub(crate) fn normalized_ranges_of(state: &GridStoreState) -> Vec<GridCellRange> {
    ranges_of(state).into_iter().map(|(a, b)| normalized_cell_range(a, b)).collect()
}

pub(crate) fn active_cell_ranges(state: &GridStoreState, cell_selection: bool) -> Option<Vec<GridCellRange>> {
    if !cell_selection { return None; }
    let normalized = normalized_ranges_of(state);
    if normalized.is_empty() || (normalized.len() == 1 && rect_is_single(normalized[0]) && state.row_selection.len() > 1) {
        None
    } else {
        Some(normalized)
    }
}

pub(crate) fn export_sections(raw: &[GridCellRange], rows: usize, cols: usize) -> Vec<(Vec<usize>, Vec<usize>)> {
    let clamped = clamped_normalized_ranges(raw, rows, cols);
    if clamped.is_empty() {
        return Vec::new();
    }
    if rects_mergeable(&clamped) {
        vec![union_rows_cols(&clamped)]
    } else {
        clamped.into_iter().map(|((r0, c0), (r1, c1))| ((r0..=r1).collect(), (c0..=c1).collect())).collect()
    }
}

pub(crate) fn clamped_normalized_ranges(raw: &[GridCellRange], rows: usize, cols: usize) -> Vec<GridCellRange> {
    if rows == 0 || cols == 0 {
        return Vec::new();
    }
    let (max_r, max_c) = (rows - 1, cols - 1);
    raw.iter()
        .filter_map(|&(a, b)| {
            let ((r0, c0), (r1, c1)) = normalized_cell_range(a, b);
            (r0 < rows && c0 < cols).then_some(((r0, c0), (r1.min(max_r), c1.min(max_c))))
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

pub(crate) fn subtract_rect(prev: GridCellRange, cut: GridCellRange) -> Vec<GridCellRange> {
    let (((pr0, pc0), (pr1, pc1)), ((cr0, cc0), (cr1, cc1))) = (prev, cut);
    let (ir0, ic0, ir1, ic1) = (pr0.max(cr0), pc0.max(cc0), pr1.min(cr1), pc1.min(cc1));
    if ir0 > ir1 || ic0 > ic1 {
        return vec![prev];
    }
    let mut out = Vec::with_capacity(4);
    if pr0 < ir0 { out.push(((pr0, pc0), (ir0 - 1, pc1))); }
    if pc0 < ic0 { out.push(((ir0, pc0), (ir1, ic0 - 1))); }
    if ic1 < pc1 { out.push(((ir0, ic1 + 1), (ir1, pc1))); }
    if ir1 < pr1 { out.push(((ir1 + 1, pc0), (pr1, pc1))); }
    out
}

pub(crate) fn append_disjoint(previous: &[GridCellRange], new_range: GridCellRange) -> Vec<GridCellRange> {
    let cutter = normalized_cell_range(new_range.0, new_range.1);
    let mut next = Vec::with_capacity(previous.len() + 1);
    for &prev in previous {
        let prev_norm = normalized_cell_range(prev.0, prev.1);
        let pieces = subtract_rect(prev_norm, cutter);
        if pieces.len() == 1 && pieces[0] == prev_norm { next.push(prev); } else { next.extend(pieces); }
    }
    next.push(new_range);
    next
}

/// Shared `u128` row-band sweep-line yielding `(row_height, merged_col_spans)` for active bands.
fn for_each_row_band(rects: &[GridCellRange], mut f: impl FnMut(u128, Vec<(u128, u128)>) -> bool) {
    let mut bounds: Vec<u128> = Vec::with_capacity(rects.len() * 2);
    for &((r0, _), (r1, _)) in rects {
        if r0 <= r1 {
            bounds.push(r0 as u128);
            bounds.push(r1 as u128 + 1);
        }
    }
    bounds.sort_unstable();
    bounds.dedup();
    for band in bounds.windows(2) {
        let (y0, y1) = (band[0], band[1]);
        if y1 <= y0 { continue; }
        let mut spans = Vec::new();
        let mut any = false;
        for &((r0, c0), (r1, c1)) in rects {
            if r0 as u128 <= y0 && y0 <= r1 as u128 {
                any = true;
                if c0 <= c1 { spans.push((c0 as u128, c1 as u128 + 1)); }
            }
        }
        if !any { continue; }
        spans.sort_unstable();
        let mut merged: Vec<(u128, u128)> = Vec::with_capacity(spans.len());
        for (lo, hi) in spans {
            match merged.last_mut() {
                Some(last) if lo <= last.1 => last.1 = last.1.max(hi),
                _ => merged.push((lo, hi)),
            }
        }
        if !f(y1 - y0, merged) {
            break;
        }
    }
}

pub(crate) fn unique_cell_count(rects: &[GridCellRange]) -> usize {
    if rects.is_empty() { return 0; }
    let mut area: u128 = 0;
    for_each_row_band(rects, |h, merged| {
        let covered: u128 = merged.into_iter().map(|(l, r)| r - l).sum();
        area = area.saturating_add(h.saturating_mul(covered));
        area <= usize::MAX as u128
    });
    area.min(usize::MAX as u128) as usize
}

pub(crate) fn rects_mergeable(rects: &[GridCellRange]) -> bool {
    if rects.len() <= 1 { return true; }
    let mut expected: Option<Vec<(u128, u128)>> = None;
    let mut ok = true;
    for_each_row_band(rects, |_, merged| {
        match &expected {
            None => expected = Some(merged),
            Some(prev) if *prev != merged => { ok = false; return false; }
            _ => {}
        }
        true
    });
    ok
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
    for (lo, hi) in merged { out.extend(lo..=hi); }
    out
}

pub(crate) fn union_rows_cols(rects: &[GridCellRange]) -> (Vec<usize>, Vec<usize>) {
    if let [((r0, c0), (r1, c1))] = *rects {
        return ((r0..=r1).collect(), (c0..=c1).collect());
    }
    (
        union_axis(rects.iter().map(|&((r0, _), (r1, _))| (r0, r1))),
        union_axis(rects.iter().map(|&((_, c0), (_, c1))| (c0, c1))),
    )
}

impl GridStoreState {
    pub fn set_single_cell_range(&mut self, anchor: (usize, usize), focus: (usize, usize)) {
        self.cell_ranges.clear();
        self.cell_ranges.push((anchor, focus));
        self.cell_range = Some((anchor, focus));
    }
    pub fn clear_cell_ranges(&mut self) {
        self.cell_ranges.clear();
        self.cell_range = None;
    }
    pub fn append_cell_range(&mut self, anchor: (usize, usize), focus: (usize, usize)) {
        self.cell_ranges = append_disjoint(&self.cell_ranges, (anchor, focus));
        self.cell_range = Some((anchor, focus));
    }
    pub fn preview_latest_cell_range(&mut self, anchor: (usize, usize), focus: (usize, usize)) {
        if let Some(last) = self.cell_ranges.last_mut() {
            *last = (anchor, focus);
            self.cell_range = Some((anchor, focus));
        } else {
            self.set_single_cell_range(anchor, focus);
        }
    }
    pub fn set_latest_cell_range_disjoint(&mut self, anchor: (usize, usize), focus: (usize, usize)) {
        if self.cell_ranges.is_empty() {
            self.set_single_cell_range(anchor, focus);
            return;
        }
        let mut prefix = std::mem::take(&mut self.cell_ranges);
        prefix.pop();
        self.cell_ranges = append_disjoint(&prefix, (anchor, focus));
        self.cell_range = Some((anchor, focus));
    }
    pub fn commit_latest_cell_range_disjoint(&mut self) {
        if self.cell_ranges.len() <= 1 {
            self.cell_range = self.cell_ranges.last().copied();
            return;
        }
        let len = self.cell_ranges.len();
        let last = self.cell_ranges[len - 1];
        self.cell_ranges = append_disjoint(&self.cell_ranges[..len - 1].to_vec(), last);
        self.cell_range = Some(self.cell_ranges.last().copied().unwrap_or(last));
    }
    pub fn normalized_cell_ranges(&self) -> Vec<GridCellRange> {
        normalized_ranges_of(self)
    }
    pub fn range_count(&self) -> usize {
        if self.cell_ranges.is_empty() && self.cell_range.is_some() { 1 } else { self.cell_ranges.len() }
    }
    pub fn cell_in_any_range(&self, row: usize, col: usize) -> bool {
        self.normalized_cell_ranges().iter().any(|&rect| rect_contains(rect, row, col))
    }
}

pub fn cell_ranges(cx: &UiCtx, grid_key: &str) -> Vec<GridCellRange> {
    cx.store().get::<GridStoreState>(cx.scope(), grid_key).map(|st| normalized_ranges_of(&st)).unwrap_or_default()
}

pub fn add_cell_range(cx: &UiCtx, grid_key: &str, range: GridCellRange, tx: &mut Tx) {
    let ((r0, c0), (r1, c1)) = normalized_cell_range(range.0, range.1);
    update_grid_state(cx.store(), cx.scope(), grid_key, SelectionMode::Multiple, |st| {
        st.append_cell_range((r0, c0), (r1, c1));
        st.active_cell = Some((r1, c1));
    });
    tx.instant();
}

pub fn set_cell_ranges(cx: &UiCtx, grid_key: &str, ranges: &[GridCellRange], tx: &mut Tx) {
    update_grid_state(cx.store(), cx.scope(), grid_key, SelectionMode::Multiple, |st| {
        st.clear_cell_ranges();
        for &(a, b) in ranges {
            let ((r0, c0), (r1, c1)) = normalized_cell_range(a, b);
            st.append_cell_range((r0, c0), (r1, c1));
        }
        if let Some((_, b)) = st.cell_range {
            st.active_cell = Some(b);
        }
    });
    tx.instant();
}

pub fn clear_range_selection(cx: &UiCtx, grid_key: &str, tx: &mut Tx) {
    update_grid_state(cx.store(), cx.scope(), grid_key, SelectionMode::Multiple, GridStoreState::clear_cell_ranges);
    tx.instant();
}
