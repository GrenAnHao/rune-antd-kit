//! Dynamic row-height prefix-sum geometry, sticky group intervals, and scroll-to-target APIs.

use std::rc::Rc;

use rune::Tx;

use antd_primitives::context::UiCtx;

use crate::data_grid::model::row_model::DisplayRowRef;
use crate::data_grid::{GridShared, GridStoreState, grid_viewport_key};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GridScrollAlign { #[default] Nearest, Top, Middle, Bottom }

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GridScrollTarget { Index(usize), RowId(String) }

pub fn estimate_wrapped_row_height(text: &str, col_width: f32, pad_x: f32, font_size: f32, base_row_h: f32) -> f32 {
    if text.is_empty() { return base_row_h; }
    let avail = (col_width - 2.0 * pad_x).max(font_size.max(8.0));
    let (cw_lat, cw_cjk) = ((font_size * 0.56).max(4.0), font_size.max(8.0));
    let mut lines = 0usize;
    for raw_line in text.split('\n') {
        let (mut line_w, mut wrapped) = (0.0_f32, 1usize);
        for ch in raw_line.chars() {
            let cw = if ch.is_ascii() { cw_lat } else { cw_cjk };
            if line_w > 0.0 && line_w + cw > avail { wrapped += 1; line_w = cw; } else { line_w += cw; }
        }
        lines += wrapped;
    }
    (lines as f32 * (font_size * 1.45).max(16.0) + 10.0).max(base_row_h)
}

#[derive(Clone, Debug, Default)]
pub struct RowHeightLayout { pub heights: Vec<f32>, pub prefix_y: Vec<f32>, pub total_h: f32 }
impl RowHeightLayout {
    pub(crate) fn compute<T: 'static>(shared: &GridShared<T>) -> Option<Self> {
        let has_dynamic = shared.row_height_fn.is_some() || shared.detail_height_fn.is_some()
            || shared.has_auto_height_cols || shared.display.has_variable_rows(shared.row_height, shared.group_row_height);
        if !has_dynamic { return None; }
        let n = shared.display.len();
        let (mut heights, mut prefix_y, mut acc) = (Vec::with_capacity(n), Vec::with_capacity(n + 1), 0.0_f32);
        prefix_y.push(0.0);
        for i in 0..n { let h = row_height_at(shared, i); heights.push(h); acc += h; prefix_y.push(acc); }
        Some(Self { heights, prefix_y, total_h: acc })
    }
    pub fn row_top(&self, idx: usize) -> f32 { self.prefix_y.get(idx).copied().unwrap_or(self.total_h) }
    pub fn row_height(&self, idx: usize, fallback: f32) -> f32 { self.heights.get(idx).copied().unwrap_or(fallback) }
    pub fn row_at_y(&self, y: f32) -> usize {
        if self.heights.is_empty() { return 0; }
        self.prefix_y.partition_point(|&off| off <= y.max(0.0)).saturating_sub(1).min(self.heights.len() - 1)
    }
}

pub(crate) fn row_height_at<T: 'static>(shared: &GridShared<T>, display_idx: usize) -> f32 {
    let custom_h = |orig_idx: usize| {
        shared.row_height_fn.as_ref().and_then(|f| shared.rows.with_row(orig_idx, |it| f(it, orig_idx)))
            .filter(|v| v.is_finite() && *v >= 16.0).unwrap_or(shared.row_height)
    };
    match shared.display.node_at(display_idx) {
        Some(DisplayRowRef::Group(_)) => shared.group_row_height,
        Some(DisplayRowRef::GroupFooter(_) | DisplayRowRef::GrandTotal(_)) | None => shared.row_height,
        Some(DisplayRowRef::FullWidth { orig_idx }) => custom_h(orig_idx),
        Some(DisplayRowRef::Detail { orig_idx, height }) => shared.detail_height_fn.as_ref()
            .and_then(|f| shared.rows.with_row(orig_idx, |it| f(it, orig_idx)))
            .filter(|h| h.is_finite() && *h >= 24.0).unwrap_or(height),
        Some(DisplayRowRef::Data { orig_idx, .. }) => {
            let h = custom_h(orig_idx);
            if !shared.has_auto_height_cols { return h; }
            shared.rows.with_row(orig_idx, |item| {
                let mut best = h;
                for col in &shared.columns {
                    if col.def.auto_height {
                        let est = estimate_wrapped_row_height(&col.def.extract_display_text(item, orig_idx), col.width, shared.cell_pad_x, shared.font_size, shared.row_height);
                        best = best.max(est);
                    }
                }
                best
            }).unwrap_or(h)
        }
    }
}

pub(crate) fn compute_group_intervals<T: 'static>(shared: &GridShared<T>) -> Vec<(usize, usize, u32)> {
    let mut intervals: Vec<(usize, usize, u32)> = Vec::new();
    let mut stack: Vec<(u32, usize)> = Vec::new();
    let len = shared.display.len();
    for i in 0..len {
        match shared.display.node_at(i) {
            Some(DisplayRowRef::Group(g)) => {
                while stack.last().is_some_and(|&(d, _)| d >= g.depth) { intervals[stack.pop().unwrap().1].1 = i; }
                if g.expanded { stack.push((g.depth, intervals.len())); intervals.push((i, len, g.depth)); }
            }
            Some(DisplayRowRef::GroupFooter(f)) => {
                while stack.last().is_some_and(|&(d, _)| d >= f.depth) { intervals[stack.pop().unwrap().1].1 = i; }
            }
            _ => {}
        }
    }
    intervals
}

pub(crate) fn sticky_group_rows_at<T: 'static>(shared: &GridShared<T>, layout: Option<&RowHeightLayout>, scroll_y: f32) -> Vec<usize> {
    if !shared.group_row_sticky || shared.effective_group_columns.is_empty() || scroll_y <= 1.0 { return Vec::new(); }
    let anchor = layout.map_or_else(|| (scroll_y / shared.row_height.max(1.0)).floor().max(0.0) as usize, |l| l.row_at_y(scroll_y))
        .min(shared.display.len().saturating_sub(1));
    let intervals = shared.store.read_with::<GridStoreState, _>(&shared.scope, &shared.key, |st| {
        st.group_intervals_cache.as_ref().filter(|(h, _)| *h == shared.projection_hash).map(|(_, rc)| Rc::clone(rc))
    }).flatten().unwrap_or_else(|| {
        let rc = Rc::new(compute_group_intervals(shared));
        let (h, save) = (shared.projection_hash, Rc::clone(&rc));
        shared.update_silent(|st| st.group_intervals_cache = Some((h, save)));
        rc
    });
    let upto = intervals.partition_point(|&(start, _, _)| start < anchor);
    let (mut found, mut min_depth) = (Vec::new(), u32::MAX);
    for &(start, end, depth) in intervals[..upto].iter().rev() {
        if end > anchor && depth < min_depth { found.push(start); min_depth = depth; if depth == 0 { break; } }
    }
    found.reverse();
    found
}

pub fn ensure_row_visible(cx: &UiCtx, grid_key: &str, target: GridScrollTarget, align: GridScrollAlign, tx: &mut Tx) -> bool {
    let Some(st) = cx.store().get::<GridStoreState>(cx.scope(), grid_key) else { return false };
    let display_idx = match target {
        GridScrollTarget::Index(i) if i < st.last_display_len => i,
        GridScrollTarget::RowId(id) => match st.row_id_to_display.get(&id).copied() {
            Some(i) => i,
            None => match st.row_id_lookup.as_ref().and_then(|lk| (lk.0)(&id)) { Some(i) => i, None => return false },
        },
        _ => return false,
    };
    let rh_fallback = st.last_row_height.max(16.0);
    let (row_top, row_h) = st.row_height_cache.as_ref()
        .map(|(_, l)| (l.row_top(display_idx), l.row_height(display_idx, rh_fallback)))
        .unwrap_or((display_idx as f32 * rh_fallback, rh_fallback));
    let (vp_h, cur_y) = (st.viewport_h.max(row_h), st.live_scroll_y.get());
    let target_y = match align {
        GridScrollAlign::Top => row_top,
        GridScrollAlign::Middle => (row_top - (vp_h - row_h) * 0.5).max(0.0),
        GridScrollAlign::Bottom => (row_top + row_h - vp_h).max(0.0),
        GridScrollAlign::Nearest if row_top < cur_y => row_top,
        GridScrollAlign::Nearest if row_top + row_h > cur_y + vp_h => (row_top + row_h - vp_h).max(0.0),
        GridScrollAlign::Nearest => cur_y,
    };
    let cur_x = if st.h_scroll_split { 0.0 } else { st.col_window.live_x.get() };
    tx.scroll_to_instant_f64(grid_viewport_key(grid_key), cur_x as f64, target_y as f64);
    tx.instant();
    true
}

pub fn ensure_column_visible(cx: &UiCtx, grid_key: &str, col_id: &str, tx: &mut Tx) -> bool {
    let Some(st) = cx.store().get::<GridStoreState>(cx.scope(), grid_key) else { return false };
    let Some(&(x0, w)) = st.last_center_col_bounds.get(col_id) else { return false };
    let (vw, cur_x) = (st.col_window.viewport_w.max(w), st.col_window.live_x.get());
    let target_x = if x0 < cur_x { x0 } else if x0 + w > cur_x + vw { (x0 + w - vw).max(0.0) } else { cur_x };
    let (vp_key, cur_y) = if st.h_scroll_split {
        (crate::data_grid::types::grid_h_viewport_key(grid_key), 0.0)
    } else {
        (grid_viewport_key(grid_key), st.live_scroll_y.get())
    };
    tx.scroll_to_instant_f64(vp_key, target_x as f64, cur_y as f64);
    tx.instant();
    true
}
