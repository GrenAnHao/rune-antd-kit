//! Frame-paced edge auto-scroll for cell-range drag-selection and 2D fill-handle dragging.
//!
//! Uses Rune's `Tx::drag_repeat_next_frame()` + `Tx::clock()` + `Tx::scroll_to_instant_f64()`
//! so dragging keeps scrolling smoothly even when the pointer leaves the viewport bounds (over
//! headers, pinned rows, footers, scroll gutters, or sibling pinned panes) and survives virtual
//! row unmounting via Rune's `virtual_drag_alive`.

use rune::{Drag, Tx};

use crate::data_grid::interact::editing::step_axis;
use crate::data_grid::model::row_heights::{RowHeightLayout, row_height_at};
use crate::data_grid::types::{grid_h_viewport_key, grid_viewport_key};
use crate::data_grid::{GridShared, GridStoreState, ResolvedColumn};

const EDGE_ZONE_Y: f32 = 24.0;
const EDGE_ZONE_X: f32 = 36.0;
const MAX_ZONE_FRAC: f32 = 0.20;
const MIN_SPEED: f32 = 80.0;
const EDGE_SPEED: f32 = 480.0;
const OUTSIDE_MAX_SPEED: f32 = 1600.0;
const OUTSIDE_RAMP: f32 = 120.0;
const MAX_DT: f64 = 0.05;
const LIMIT_EPS: f32 = 0.5;
const INTERIOR_GUARD_SLOP: f32 = 2.0;

/// Latest measured viewport sizes and scroll limits reported by `chain_scroll_offset`.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct GridScrollMetrics {
    pub viewport_w: f32,
    pub viewport_h: f32,
    pub max_y: f32,
    pub h_viewport_w: f32,
    pub max_x: f32,
    pub measured_v: bool,
    pub measured_h: bool,
}

/// Ephemeral window-space geometry captured on `Phase::Down` for one drag gesture.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DragScrollSession {
    pub vp_top: f32,
    pub vp_bottom: f32,
    pub vp_left: f32,
    pub h_left: f32,
    pub h_right: f32,
    pub down_win: [f32; 2],
    pub start_col: usize,
    pub entered_center: bool,
    pub engaged_x: bool,
    pub engaged_y: bool,
    pub last_tick_clock: Option<f64>,
}

/// Result of one `Phase::Move` / `DragRepeat` step.
#[derive(Clone, Copy, Debug)]
pub(in crate::data_grid) struct DragScrollOutput {
    pub target_row: usize,
    pub target_col: usize,
}

/// Signed auto-scroll velocity (points/sec) for `pointer` relative to `edge_start..edge_end`.
///
/// Dead zone inside the middle returns `0.0`; inside the edge band ramps quadratically from
/// `MIN_SPEED` to `EDGE_SPEED`; past the edge ramps linearly from `EDGE_SPEED` to
/// `OUTSIDE_MAX_SPEED` across `OUTSIDE_RAMP` points.
pub(crate) fn edge_scroll_speed(
    pointer: f32,
    edge_start: f32,
    edge_end: f32,
    edge_zone: f32,
    max_zone_frac: f32,
) -> f32 {
    if !pointer.is_finite()
        || !edge_start.is_finite()
        || !edge_end.is_finite()
        || !edge_zone.is_finite()
        || !max_zone_frac.is_finite()
    {
        return 0.0;
    }
    let extent = edge_end - edge_start;
    if extent <= 0.0 || edge_zone <= 0.0 || max_zone_frac <= 0.0 {
        return 0.0;
    }
    let zone = edge_zone.min(extent * max_zone_frac.clamp(0.0, 0.5));
    if zone <= 0.0 {
        return 0.0;
    }
    if pointer < edge_start {
        let extra = ((edge_start - pointer) / OUTSIDE_RAMP).clamp(0.0, 1.0);
        -(EDGE_SPEED + (OUTSIDE_MAX_SPEED - EDGE_SPEED) * extra)
    } else if pointer < edge_start + zone {
        let t = ((edge_start + zone - pointer) / zone).clamp(0.0, 1.0);
        -(MIN_SPEED + (EDGE_SPEED - MIN_SPEED) * t * t)
    } else if pointer > edge_end {
        let extra = ((pointer - edge_end) / OUTSIDE_RAMP).clamp(0.0, 1.0);
        EDGE_SPEED + (OUTSIDE_MAX_SPEED - EDGE_SPEED) * extra
    } else if pointer > edge_end - zone {
        let t = ((pointer - (edge_end - zone)) / zone).clamp(0.0, 1.0);
        MIN_SPEED + (EDGE_SPEED - MIN_SPEED) * t * t
    } else {
        0.0
    }
}

#[inline]
fn row_top_at<T: 'static>(
    shared: &GridShared<T>,
    layout: Option<&RowHeightLayout>,
    row: usize,
) -> f32 {
    if let Some(l) = layout {
        l.row_top(row)
    } else {
        row as f32 * shared.row_height.max(1.0)
    }
}

#[inline]
fn row_at_content_y<T: 'static>(
    shared: &GridShared<T>,
    layout: Option<&RowHeightLayout>,
    y: f32,
) -> usize {
    let len = shared.display.len();
    if len == 0 {
        return 0;
    }
    if let Some(l) = layout {
        l.row_at_y(y).min(len - 1)
    } else {
        ((y.max(0.0) / shared.row_height.max(1.0)).floor() as usize).min(len - 1)
    }
}

fn col_in_slice<T>(cols: &[ResolvedColumn<T>], x: f32) -> Option<usize> {
    let first = cols.first()?;
    if x < 0.0 {
        return Some(first.visual_col);
    }
    let mut acc = 0.0_f32;
    for col in cols {
        acc += col.width.max(1.0);
        if x < acc {
            return Some(col.visual_col);
        }
    }
    cols.last().map(|c| c.visual_col)
}

#[inline]
fn advance_axis(cur: f32, speed: f32, dt: f32, max: f32) -> f32 {
    if speed == 0.0 || dt <= 0.0 {
        return cur;
    }
    let raw = cur + speed * dt;
    if speed > 0.0 {
        if max - raw <= LIMIT_EPS { max } else { raw.clamp(0.0, max) }
    } else if raw <= LIMIT_EPS {
        0.0
    } else {
        raw.clamp(0.0, max)
    }
}

#[inline]
fn has_room(cur: f32, speed: f32, max: f32) -> bool {
    (speed > 0.0 && cur < max - LIMIT_EPS) || (speed < 0.0 && cur > LIMIT_EPS)
}

/// Captures the viewport rectangle in window space at drag start.
pub(in crate::data_grid) fn begin_drag_scroll_session<T: 'static>(
    shared: &GridShared<T>,
    start_row: usize,
    start_col: usize,
    cell_local_x: f32,
    cell_local_y: f32,
    win_pt: [f32; 2],
) {
    let Some((scroll_y0, scroll_x0, m, fallback_vp_w, fallback_vp_h, layout, session_cell)) =
        shared.store.read_with::<GridStoreState, _>(&shared.scope, &shared.key, |st| {
            (
                st.live_scroll_y.get().max(0.0),
                st.col_window.live_x.get().max(0.0),
                st.scroll_metrics.get(),
                st.col_window.viewport_w,
                st.viewport_h,
                st.row_height_cache.as_ref().map(|(_, l)| std::rc::Rc::clone(l)),
                std::rc::Rc::clone(&st.drag_scroll),
            )
        })
    else {
        return;
    };
    let vp_h = if m.measured_v && m.viewport_h > 1.0 { m.viewport_h } else { fallback_vp_h };
    let vp_w = if m.measured_v && m.viewport_w > 1.0 { m.viewport_w } else { fallback_vp_w };
    if vp_h <= 1.0 || vp_w <= 1.0 {
        session_cell.set(None);
        return;
    }
    let h_vp_w = if m.measured_h && m.h_viewport_w > 1.0 {
        m.h_viewport_w
    } else {
        (vp_w - shared.left_pinned_width - shared.right_pinned_width).max(0.0)
    };
    let press_vp_y = (row_top_at(shared, layout.as_deref(), start_row) + cell_local_y) - scroll_y0;
    let vp_top = win_pt[1] - press_vp_y;
    let vp_bottom = vp_top + vp_h;

    let left_count = shared.left_count;
    let center_end = left_count + shared.center_count;
    let start_col_clamped = start_col.min(shared.columns.len().saturating_sub(1));
    let press_vp_x = if start_col_clamped < left_count {
        let off: f32 = shared.columns[..start_col_clamped].iter().map(|c| c.width).sum();
        shared.sys_w + off + cell_local_x
    } else if start_col_clamped < center_end {
        let off: f32 = shared.columns[left_count..start_col_clamped].iter().map(|c| c.width).sum();
        shared.left_pinned_width + off + cell_local_x - if shared.allow_h { scroll_x0 } else { 0.0 }
    } else {
        let off: f32 = shared.columns[center_end..start_col_clamped].iter().map(|c| c.width).sum();
        (vp_w - shared.right_pinned_width) + off + cell_local_x
    };
    let vp_left = win_pt[0] - press_vp_x;
    let vp_right = vp_left + vp_w;
    let h_left = vp_left + shared.left_pinned_width;
    let h_right = (vp_right - shared.right_pinned_width).max(h_left).min(h_left + h_vp_w.max(vp_w));
    let entered_center = (start_col >= left_count && start_col < center_end) || shared.center_count == 0;

    session_cell.set(Some(DragScrollSession {
        vp_top,
        vp_bottom,
        vp_left,
        h_left,
        h_right,
        down_win: win_pt,
        start_col,
        entered_center,
        engaged_x: false,
        engaged_y: false,
        last_tick_clock: None,
    }));
}

/// Clears any active drag-scroll session on gesture end or cancel.
pub(in crate::data_grid) fn clear_drag_scroll_session<T: 'static>(shared: &GridShared<T>) {
    let _ = shared.store.read_with::<GridStoreState, _>(&shared.scope, &shared.key, |st| {
        st.drag_scroll.set(None);
    });
}

/// Steps edge auto-scroll and computes the scroll-compensated `(target_row, target_col)`.
#[allow(clippy::too_many_arguments)]
pub(in crate::data_grid) fn step_drag_scroll<T: 'static>(
    shared: &GridShared<T>,
    start_row: usize,
    start_col: usize,
    cell_local_x: f32,
    cell_local_y: f32,
    d: &Drag,
    allow_x: bool,
    allow_y: bool,
    tx: &mut Tx,
) -> DragScrollOutput {
    let (rows, cols) = (shared.display.len(), shared.columns.len());
    let Some((live_scroll_y, live_x, m, h_scroll_split, layout, session_cell)) =
        shared.store.read_with::<GridStoreState, _>(&shared.scope, &shared.key, |st| {
            (
                std::rc::Rc::clone(&st.live_scroll_y),
                std::rc::Rc::clone(&st.col_window.live_x),
                st.scroll_metrics.get(),
                st.h_scroll_split,
                st.row_height_cache.as_ref().map(|(_, l)| std::rc::Rc::clone(l)),
                std::rc::Rc::clone(&st.drag_scroll),
            )
        })
    else {
        return DragScrollOutput {
            target_row: step_axis(start_row, cell_local_y + d.dy, rows, |r| row_height_at(shared, r)),
            target_col: step_axis(start_col, cell_local_x + d.dx, cols, |c| shared.columns[c].width),
        };
    };

    let Some(mut session) = session_cell.get() else {
        return DragScrollOutput {
            target_row: step_axis(start_row, cell_local_y + d.dy, rows, |r| row_height_at(shared, r)),
            target_col: step_axis(start_col, cell_local_x + d.dx, cols, |c| shared.columns[c].width),
        };
    };

    let (win_x, win_y) = (d.window[0], d.window[1]);
    let cur_y = live_scroll_y.get().max(0.0);
    let cur_x = live_x.get().max(0.0);
    let max_y = m.max_y.max(0.0);
    let max_x = if shared.allow_h { m.max_x.max(0.0) } else { 0.0 };

    if !session.entered_center && shared.center_count > 0 && win_x >= session.h_left && win_x <= session.h_right {
        session.entered_center = true;
    }

    let speed_y = if !allow_y || max_y <= LIMIT_EPS {
        0.0
    } else {
        let raw = edge_scroll_speed(win_y, session.vp_top, session.vp_bottom, EDGE_ZONE_Y, MAX_ZONE_FRAC);
        let guard_down = raw > 0.0 && win_y <= session.vp_bottom && !session.engaged_y && win_y <= session.down_win[1] + INTERIOR_GUARD_SLOP;
        let guard_up = raw < 0.0 && win_y >= session.vp_top && !session.engaged_y && win_y >= session.down_win[1] - INTERIOR_GUARD_SLOP;
        if guard_down || guard_up { 0.0 } else { raw }
    };

    let left_count = shared.left_count;
    let center_end = left_count + shared.center_count;
    let out_of_center = !session.entered_center
        && ((session.start_col < left_count && win_x < session.h_left)
            || (session.start_col >= center_end && win_x > session.h_right));
    let speed_x = if !allow_x || !shared.allow_h || max_x <= LIMIT_EPS || shared.center_count == 0 || out_of_center {
        0.0
    } else {
        let raw = edge_scroll_speed(win_x, session.h_left, session.h_right, EDGE_ZONE_X, MAX_ZONE_FRAC);
        let guard_right = raw > 0.0 && win_x <= session.h_right && !session.engaged_x && win_x <= session.down_win[0] + INTERIOR_GUARD_SLOP;
        let guard_left = raw < 0.0 && win_x >= session.h_left && !session.engaged_x && win_x >= session.down_win[0] - INTERIOR_GUARD_SLOP;
        if guard_right || guard_left { 0.0 } else { raw }
    };

    let can_y = has_room(cur_y, speed_y, max_y);
    let can_x = has_room(cur_x, speed_x, max_x);
    let (mut next_y, mut next_x) = (cur_y, cur_x);
    let mut still_can_x = false;

    if can_y || can_x {
        let now = tx.clock();
        let dt = match session.last_tick_clock {
            Some(prev) if now > prev => (now - prev).clamp(0.0, MAX_DT) as f32,
            _ => 0.0,
        };
        session.last_tick_clock = Some(now);
        let (mut dy_moved, mut dx_moved) = (false, false);
        if can_y {
            session.engaged_y = true;
            next_y = advance_axis(cur_y, speed_y, dt, max_y);
            dy_moved = (next_y - cur_y).abs() > 1e-4;
        }
        if can_x {
            session.engaged_x = true;
            next_x = advance_axis(cur_x, speed_x, dt, max_x);
            dx_moved = (next_x - cur_x).abs() > 1e-4;
        }
        if dy_moved || dx_moved {
            if h_scroll_split {
                if dy_moved {
                    tx.scroll_to_instant_f64(grid_viewport_key(&shared.key), 0.0, next_y as f64);
                    live_scroll_y.set(next_y);
                }
                if dx_moved {
                    tx.scroll_to_instant_f64(grid_h_viewport_key(&shared.key), next_x as f64, 0.0);
                    live_x.set(next_x);
                }
            } else {
                tx.scroll_to_instant_f64(grid_viewport_key(&shared.key), next_x as f64, next_y as f64);
                if dy_moved {
                    live_scroll_y.set(next_y);
                }
                if dx_moved {
                    live_x.set(next_x);
                }
            }
        }
        let still_can_y = can_y && has_room(next_y, speed_y, max_y);
        still_can_x = can_x && has_room(next_x, speed_x, max_x);
        if still_can_y || still_can_x {
            tx.drag_repeat_next_frame();
        } else {
            session.last_tick_clock = None;
        }
    } else {
        session.last_tick_clock = None;
    }

    session_cell.set(Some(session));

    let vis_y = win_y.clamp(session.vp_top, (session.vp_bottom - 1.0).max(session.vp_top));
    let target_row = row_at_content_y(shared, layout.as_deref(), (vis_y - session.vp_top) + next_y);

    let target_col = if cols == 0 {
        0
    } else if still_can_x && speed_x < 0.0 && shared.center_count > 0 {
        col_in_slice(shared.center_columns(), next_x + 1.0).unwrap_or(0)
    } else if still_can_x && speed_x > 0.0 && shared.center_count > 0 {
        let edge_x = next_x + (session.h_right - session.h_left - 1.0).max(0.0);
        col_in_slice(shared.center_columns(), edge_x).unwrap_or(cols - 1)
    } else if shared.left_count > 0 && win_x < session.h_left {
        col_in_slice(shared.left_columns(), (win_x - session.vp_left) - shared.sys_w).unwrap_or(0)
    } else if shared.right_count > 0 && win_x >= session.h_right {
        col_in_slice(shared.right_columns(), win_x - session.h_right).unwrap_or(cols - 1)
    } else if shared.center_count > 0 {
        let cx = (win_x - session.h_left).max(0.0) + if shared.allow_h { next_x } else { 0.0 };
        col_in_slice(shared.center_columns(), cx).unwrap_or(0)
    } else if shared.left_count > 0 {
        shared.left_count - 1
    } else {
        0
    };

    DragScrollOutput {
        target_row,
        target_col,
    }
}
