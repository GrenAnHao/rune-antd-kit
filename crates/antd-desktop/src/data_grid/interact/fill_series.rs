//! 2D Fill Handle (`x`/`y`/`xy`) and least-squares smart numeric series extrapolation.

use std::collections::HashMap;
use std::rc::Rc;

use rune::{Drag, Phase, StateAccess, Tx};

use crate::data_grid::interact::drag_scroll::{begin_drag_scroll_session, clear_drag_scroll_session, step_drag_scroll};
use crate::data_grid::interact::editing::{is_editable_cell, validate_draft};
use crate::data_grid::interact::range_selection::apply_cell_mutations;
use crate::data_grid::interact::ranges::rect_contains;
use crate::data_grid::interact::undo_redo::snapshot_selection;
use crate::data_grid::model::row_heights::row_height_at;
use crate::data_grid::state::RangeDragState;
use crate::data_grid::{GridShared, GridStoreState, grid_focus_key, normalized_cell_range};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GridFillHandleDirection {
    Vertical,
    Horizontal,
    #[default]
    Both,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FillAxis {
    Vertical,
    Horizontal,
    Both,
}

pub(crate) fn find_line_by_least_squares(values: &[f64]) -> (f64, f64, usize) {
    let len = values.len();
    if len <= 1 {
        return (0.0, values.first().copied().unwrap_or(0.0), 0);
    }
    let max_decimals = values.iter().filter(|v| v.fract().abs() > 1e-12)
        .filter_map(|v| format!("{v}").split_once('.').map(|(_, f)| f.len())).max().unwrap_or(0);
    let (n, mut sx, mut sy, mut sxy, mut sxx) = (len as f64, 0.0, 0.0, 0.0, 0.0);
    for (i, &y) in values.iter().enumerate() {
        let x = i as f64;
        sx += x; sy += y; sxx += x * x; sxy += x * y;
    }
    let denom = n * sxx - sx * sx;
    if denom.abs() < 1e-12 {
        return (0.0, values[0], max_decimals);
    }
    let m = (n * sxy - sx * sy) / denom;
    (m, (sy - m * sx) / n, max_decimals)
}

struct NumericToken { prefix: String, value: f64, suffix: String, decimals: usize }

fn parse_decorated_number(raw: &str) -> Option<NumericToken> {
    let t = raw.trim();
    let b = t.as_bytes();
    let start = (0..b.len()).find(|&i| {
        b[i].is_ascii_digit() || ((b[i] == b'-' || b[i] == b'+') && b.get(i + 1).is_some_and(|n| n.is_ascii_digit() || *n == b'.'))
    })?;
    let (mut end, mut seen_dot) = (start, false);
    while end < b.len() {
        if b[end].is_ascii_digit() || (end == start && (b[end] == b'-' || b[end] == b'+')) { end += 1; }
        else if b[end] == b'.' && !seen_dot { seen_dot = true; end += 1; }
        else { break; }
    }
    let num = &t[start..end];
    let value = num.parse::<f64>().ok().filter(|v| v.is_finite())?;
    Some(NumericToken {
        prefix: t[..start].to_owned(),
        value,
        suffix: t[end..].to_owned(),
        decimals: num.split_once('.').map_or(0, |(_, f)| f.len()),
    })
}

pub(crate) fn extrapolate_series(src: &[String], steps: usize, reverse: bool, smart: bool) -> Vec<String> {
    if src.is_empty() || steps == 0 {
        return Vec::new();
    }
    if smart && src.len() >= 2 && let Some(tokens) = src.iter().map(|s| parse_decorated_number(s)).collect::<Option<Vec<_>>>() {
        let (prefix, suffix) = (&tokens[0].prefix, &tokens[0].suffix);
        if tokens.iter().all(|t| t.prefix == *prefix && t.suffix == *suffix) {
            let vals: Vec<f64> = tokens.iter().map(|t| t.value).collect();
            let (m, b, ls_dec) = find_line_by_least_squares(&vals);
            let dec = tokens.iter().map(|t| t.decimals).max().unwrap_or(0).max(ls_dec);
            return (0..steps)
                .map(|i| {
                    let x = if reverse { -(i as f64 + 1.0) } else { (vals.len() + i) as f64 };
                    let v = x * m + b;
                    let v = if v.abs() < 1e-12 { 0.0 } else { v };
                    let num = if dec == 0 && (v - v.round()).abs() < 1e-9 { format!("{}", v.round() as i64) } else { format!("{v:.dec$}") };
                    format!("{prefix}{num}{suffix}")
                })
                .collect();
        }
    }
    let len = src.len();
    (0..steps).map(|i| src[if reverse { len - 1 - (i % len) } else { i % len }].clone()).collect()
}

fn axis_target_span(s0: usize, s1: usize, t: usize) -> (usize, usize) {
    if t > s1 { (s0, t) } else if t < s0 { (t, s1) } else { (s0, t) }
}

pub(in crate::data_grid) fn compute_fill_target_rect(
    src: ((usize, usize), (usize, usize)), target: (usize, usize), axis: FillAxis,
) -> ((usize, usize), (usize, usize)) {
    let ((sr0, sc0), (sr1, sc1)) = src;
    match axis {
        FillAxis::Vertical => {
            let (r0, r1) = axis_target_span(sr0, sr1, target.0);
            ((r0, sc0), (r1, sc1))
        }
        FillAxis::Horizontal => {
            let (c0, c1) = axis_target_span(sc0, sc1, target.1);
            ((sr0, c0), (sr1, c1))
        }
        FillAxis::Both => {
            let (r0, r1) = axis_target_span(sr0, sr1, target.0);
            let (c0, c1) = axis_target_span(sc0, sc1, target.1);
            ((r0, c0), (r1, c1))
        }
    }
}

pub(in crate::data_grid) fn fill_preview_rect(
    drag: &RangeDragState,
) -> Option<((usize, usize), (usize, usize))> {
    let (true, Some(src), Some(target)) = (drag.fill_active, drag.fill_initial_range, drag.fill_target) else {
        return None;
    };
    Some(compute_fill_target_rect(src, target, drag.fill_axis.unwrap_or(FillAxis::Both)))
}

#[allow(dead_code)]
pub(in crate::data_grid) fn is_in_fill_preview(
    drag: &RangeDragState, display_idx: usize, visual_col: usize,
) -> bool {
    let (Some(preview), Some(src)) = (fill_preview_rect(drag), drag.fill_initial_range) else {
        return false;
    };
    rect_contains(preview, display_idx, visual_col) && !rect_contains(src, display_idx, visual_col)
}

pub(in crate::data_grid) fn handle_fill_drag_2d<T: 'static>(
    shared: &Rc<GridShared<T>>, start_row: usize, start_col: usize, d: &mut Drag,
    mut sa: StateAccess<'_>, tx: &mut Tx,
) {
    match d.phase {
        Phase::Down => {
            let src = shared.store.get::<GridStoreState>(&shared.scope, &shared.key)
                .and_then(|s| s.cell_range).map(|(a, b)| normalized_cell_range(a, b))
                .unwrap_or(((start_row, start_col), (start_row, start_col)));
            let initial_axis = match shared.fill_handle_direction {
                GridFillHandleDirection::Vertical => FillAxis::Vertical,
                GridFillHandleDirection::Horizontal => FillAxis::Horizontal,
                GridFillHandleDirection::Both => FillAxis::Both,
            };
            // The 7x7 fill handle is pinned at right: 0.0, bottom: 0.0 inside `(start_row, start_col)`.
            let cell_w = shared.columns.get(start_col).map_or(0.0, |c| c.width);
            let cell_h = row_height_at(shared, start_row);
            let cell_x0 = ((cell_w - 7.0) + d.start_x).clamp(0.0, (cell_w - 0.5).max(0.0));
            let cell_y0 = ((cell_h - 7.0) + d.start_y).clamp(0.0, (cell_h - 0.5).max(0.0));
            d.set_data_xy([cell_x0, cell_y0]);
            begin_drag_scroll_session(shared, start_row, start_col, cell_x0, cell_y0, d.window);
            shared.update(|st| {
                st.range_drag = RangeDragState {
                    active: true, fill_active: true, fill_anchor: Some((start_row, start_col)),
                    fill_initial_range: Some(src), fill_target: Some(src.1),
                    fill_axis: Some(initial_axis), fill_alt: d.press_mods().alt, ..Default::default()
                };
            });
            tx.focus(grid_focus_key(&shared.key), false);
            tx.live_only();
        }
        Phase::Move => {
            let Some((src, prev_target, prev_axis, fill_alt)) = shared.store.read_with::<GridStoreState, _>(&shared.scope, &shared.key, |s| {
                s.range_drag.fill_initial_range.map(|r| (r, s.range_drag.fill_target, s.range_drag.fill_axis, s.range_drag.fill_alt))
            }).flatten() else { return };
            let (rows, cols) = (shared.display.len(), shared.columns.len());
            if rows == 0 || cols == 0 { return; }
            let [cell_x0, cell_y0] = d.data_xy;
            let past_slop = prev_target != Some(src.1) || tx.drag_repeat() || d.dx.abs() >= 3.0 || d.dy.abs() >= 3.0;
            let (allow_x, allow_y) = match shared.fill_handle_direction {
                GridFillHandleDirection::Vertical => (false, true),
                GridFillHandleDirection::Horizontal => (true, false),
                GridFillHandleDirection::Both => (true, true),
            };
            let out = step_drag_scroll(shared, start_row, start_col, cell_x0, cell_y0, d, allow_x && past_slop, allow_y && past_slop, tx);
            let (raw_tr, raw_tc) = (out.target_row, out.target_col);
            let (axis, target) = match shared.fill_handle_direction {
                GridFillHandleDirection::Vertical => (FillAxis::Vertical, (raw_tr, src.1.1)),
                GridFillHandleDirection::Horizontal => (FillAxis::Horizontal, (src.1.0, raw_tc)),
                GridFillHandleDirection::Both => (FillAxis::Both, (raw_tr, raw_tc)),
            };
            let next_alt = fill_alt || tx.mods().alt;
            if prev_target == Some(target) && prev_axis == Some(axis) && fill_alt == next_alt {
                tx.live_only();
                return;
            }
            shared.update(|st| {
                st.range_drag.fill_axis = Some(axis);
                st.range_drag.fill_target = Some(target);
                st.range_drag.fill_alt = next_alt;
            });
            tx.instant();
        }
        Phase::Up => {
            clear_drag_scroll_session(shared);
            let snap = shared.store.get::<GridStoreState>(&shared.scope, &shared.key).map(|s| s.range_drag.clone()).unwrap_or_default();
            shared.update(|st| st.range_drag = RangeDragState::default());
            if !d.cancelled() && let (Some(src), Some(target)) = (snap.fill_initial_range, snap.fill_target) {
                let axis = snap.fill_axis.unwrap_or(FillAxis::Both);
                let smart = shared.fill_handle_smart_series && !snap.fill_alt;
                if let Some((a, b)) = perform_fill_2d(shared, src, target, axis, smart, sa.reborrow(), tx) {
                    shared.update(|st| {
                        st.set_single_cell_range(a, b);
                        st.active_cell = Some(target);
                    });
                }
            }
            tx.instant();
        }
    }
}

fn cell_src_text<T: 'static>(shared: &GridShared<T>, r: usize, ci: usize) -> String {
    let Some(orig) = shared.display.data_orig_index(r) else { return String::new() };
    if let Some(p) = shared.batch_edits.borrow().get(&orig).and_then(|c| c.get(&shared.columns[ci].def.id)) {
        return p.text.clone();
    }
    shared.rows.with_row(orig, |item| shared.columns[ci].def.extract_text(item, orig)).unwrap_or_default()
}

#[allow(clippy::too_many_arguments)]
pub(in crate::data_grid) fn perform_fill_2d<T: 'static>(
    shared: &Rc<GridShared<T>>, src: ((usize, usize), (usize, usize)), target: (usize, usize),
    axis: FillAxis, smart: bool, sa: StateAccess<'_>, tx: &mut Tx,
) -> Option<((usize, usize), (usize, usize))> {
    let final_range = compute_fill_target_rect(src, target, axis);
    if final_range == src {
        return None;
    }
    let ((sr0, sc0), (sr1, sc1)) = src;
    let ((fr0, fc0), (fr1, fc1)) = final_range;
    let (init_range, init_active) = snapshot_selection(shared);
    let mut planned = Vec::new();
    let mut filled: HashMap<(usize, usize), String> = HashMap::new();

    // Pass 1: Vertical expansion across source columns retained in the target range.
    if fr1 > sr1 || fr0 < sr0 {
        let (reverse, target_rows): (bool, Vec<usize>) = if fr1 > sr1 {
            (false, ((sr1 + 1)..=fr1).collect())
        } else {
            (true, (fr0..sr0).rev().collect())
        };
        let col_end = sc1.min(fc1);
        let col_fills: Vec<(usize, Vec<String>)> = (sc0..=col_end)
            .filter(|&ci| shared.columns.get(ci).is_some_and(|c| c.def.is_editable()))
            .map(|ci| {
                let src_vals: Vec<String> = (sr0..=sr1).map(|r| cell_src_text(shared, r, ci)).collect();
                (ci, extrapolate_series(&src_vals, target_rows.len(), reverse, smart))
            })
            .collect();
        for (step, &tr) in target_rows.iter().enumerate() {
            if shared.display.data_orig_index(tr).is_none() { continue; }
            for (ci, vals) in &col_fills {
                if let Some(val) = vals.get(step)
                    && is_editable_cell(shared, tr, *ci)
                    && validate_draft(shared, &shared.columns[*ci].def.id, val).is_none()
                {
                    filled.insert((tr, *ci), val.clone());
                    planned.push((tr, *ci, val.clone()));
                }
            }
        }
    }

    // Pass 2: Horizontal expansion across all rows of the final range (using Pass 1 values).
    if fc1 > sc1 || fc0 < sc0 {
        let (reverse, target_cols): (bool, Vec<usize>) = if fc1 > sc1 {
            (false, ((sc1 + 1)..=fc1).collect())
        } else {
            (true, (fc0..sc0).rev().collect())
        };
        for r in fr0..=fr1 {
            if shared.display.data_orig_index(r).is_none() { continue; }
            let src_vals: Vec<String> = (sc0..=sc1)
                .map(|ci| filled.get(&(r, ci)).cloned().unwrap_or_else(|| cell_src_text(shared, r, ci)))
                .collect();
            for (tc, val) in target_cols.iter().copied().zip(extrapolate_series(&src_vals, target_cols.len(), reverse, smart)) {
                if is_editable_cell(shared, r, tc) && validate_draft(shared, &shared.columns[tc].def.id, &val).is_none() {
                    planned.push((r, tc, val));
                }
            }
        }
    }

    let _ = apply_cell_mutations(shared, planned, init_range, Some(final_range), init_active, Some(target), sa, tx);
    Some(final_range)
}
