//! AG Grid Enterprise 2D Fill Handle (`fillHandleDirection` = `x`/`y`/`xy`) and least-squares
//! smart numeric series extrapolation (preserving prefixes, suffixes, and decimal precision).

use std::rc::Rc;

use rune::{Drag, Phase, StateAccess, Tx};

use super::range_selection;
use super::state::RangeDragState;
use super::undo_redo::{self, GridUndoAction};
use super::{GridShared, GridStoreState, normalized_cell_range};

/// Permitted fill-handle drag directions (`fillHandleDirection` parity with AG Grid).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GridFillHandleDirection {
    Vertical,
    Horizontal,
    #[default]
    Both,
}

/// Active axis resolved during a 2D fill-handle drag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FillAxis {
    Vertical,
    Horizontal,
}

/// Least-squares linear regression over `values` indexed by `0..values.len()`.
/// Returns `(slope, intercept, max_decimals)`.
pub(crate) fn find_line_by_least_squares(values: &[f64]) -> (f64, f64, usize) {
    let len = values.len();
    if len <= 1 {
        return (0.0, values.first().copied().unwrap_or(0.0), 0);
    }
    let mut max_decimals = 0usize;
    for &v in values {
        if v.fract().abs() > 1e-12 {
            let s = format!("{v}");
            if let Some((_, frac)) = s.split_once('.') {
                max_decimals = max_decimals.max(frac.len());
            }
        }
    }
    let n = len as f64;
    let mut sum_x = 0.0;
    let mut sum_y = 0.0;
    let mut sum_xy = 0.0;
    let mut sum_xx = 0.0;
    for (i, &y) in values.iter().enumerate() {
        let x = i as f64;
        sum_x += x;
        sum_y += y;
        sum_xx += x * x;
        sum_xy += x * y;
    }
    let denom = n * sum_xx - sum_x * sum_x;
    if denom.abs() < 1e-12 {
        return (0.0, values[0], max_decimals);
    }
    let m = (n * sum_xy - sum_x * sum_y) / denom;
    let b = sum_y / n - (m * sum_x) / n;
    (m, b, max_decimals)
}

#[derive(Clone, Debug, PartialEq)]
struct NumericToken {
    prefix: String,
    value: f64,
    suffix: String,
    decimals: usize,
}

fn parse_decorated_number(raw: &str) -> Option<NumericToken> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let bytes = trimmed.as_bytes();
    let mut start = None;
    for (i, &b) in bytes.iter().enumerate() {
        if b.is_ascii_digit()
            || ((b == b'-' || b == b'+')
                && bytes.get(i + 1).is_some_and(|n| n.is_ascii_digit() || *n == b'.'))
        {
            start = Some(i);
            break;
        }
    }
    let start = start?;
    let mut end = start;
    let mut seen_dot = false;
    while end < bytes.len() {
        let b = bytes[end];
        if b.is_ascii_digit() || (end == start && (b == b'-' || b == b'+')) {
            end += 1;
        } else if b == b'.' && !seen_dot {
            seen_dot = true;
            end += 1;
        } else {
            break;
        }
    }
    let num_str = &trimmed[start..end];
    let value = num_str.parse::<f64>().ok().filter(|v| v.is_finite())?;
    let decimals = num_str
        .split_once('.')
        .map_or(0, |(_, frac)| frac.len());
    Some(NumericToken {
        prefix: trimmed[..start].to_owned(),
        value,
        suffix: trimmed[end..].to_owned(),
        decimals,
    })
}

/// Generates `steps` extrapolated values from `src`. When `smart` is `true` and `src.len() >= 2`
/// with uniform `(prefix, suffix)` numeric tokens, applies least-squares linear extrapolation;
/// otherwise cycles through `src` verbatim.
pub(crate) fn extrapolate_series(
    src: &[String],
    steps: usize,
    reverse: bool,
    smart: bool,
) -> Vec<String> {
    if src.is_empty() || steps == 0 {
        return Vec::new();
    }
    if smart && src.len() >= 2 {
        let tokens: Option<Vec<NumericToken>> = src
            .iter()
            .map(|s| parse_decorated_number(s))
            .collect();
        if let Some(tokens) = tokens {
            let prefix = &tokens[0].prefix;
            let suffix = &tokens[0].suffix;
            if tokens.iter().all(|t| t.prefix == *prefix && t.suffix == *suffix) {
                let vals: Vec<f64> = tokens.iter().map(|t| t.value).collect();
                let (m, b, ls_dec) = find_line_by_least_squares(&vals);
                let dec = tokens.iter().map(|t| t.decimals).max().unwrap_or(0).max(ls_dec);
                let mut out = Vec::with_capacity(steps);
                for i in 0..steps {
                    let x = if reverse {
                        -(i as f64 + 1.0)
                    } else {
                        (vals.len() + i) as f64
                    };
                    let mut v = x * m + b;
                    if v.abs() < 1e-12 {
                        v = 0.0;
                    }
                    let formatted = if dec == 0 && (v - v.round()).abs() < 1e-9 {
                        format!("{}", v.round() as i64)
                    } else {
                        format!("{v:.dec$}")
                    };
                    out.push(format!("{prefix}{formatted}{suffix}"));
                }
                return out;
            }
        }
    }
    let len = src.len();
    (0..steps)
        .map(|i| {
            let idx = if reverse {
                len - 1 - (i % len)
            } else {
                i % len
            };
            src[idx].clone()
        })
        .collect()
}

/// Returns whether `(display_idx, visual_col)` falls inside the active 2D fill preview region.
pub(super) fn is_in_fill_preview(
    drag: &RangeDragState,
    display_idx: usize,
    visual_col: usize,
) -> bool {
    if !drag.fill_active {
        return false;
    }
    let (Some(src), Some(target)) = (drag.fill_initial_range, drag.fill_target) else {
        return false;
    };
    let ((sr0, sc0), (sr1, sc1)) = src;
    match drag.fill_axis.unwrap_or(FillAxis::Vertical) {
        FillAxis::Vertical => {
            if target.0 > sr1 {
                ((sr1 + 1)..=target.0).contains(&display_idx) && (sc0..=sc1).contains(&visual_col)
            } else if target.0 < sr0 {
                (target.0..sr0).contains(&display_idx) && (sc0..=sc1).contains(&visual_col)
            } else {
                false
            }
        }
        FillAxis::Horizontal => {
            if target.1 > sc1 {
                (sr0..=sr1).contains(&display_idx) && ((sc1 + 1)..=target.1).contains(&visual_col)
            } else if target.1 < sc0 {
                (sr0..=sr1).contains(&display_idx) && (target.1..sc0).contains(&visual_col)
            } else {
                false
            }
        }
    }
}

fn target_col_from_dx<T: 'static>(shared: &GridShared<T>, start_col: usize, dx: f32) -> usize {
    let cols = shared.columns.len();
    if cols == 0 {
        return 0;
    }
    let mut tc = start_col.min(cols - 1);
    if dx > 0.0 {
        let mut rem = dx;
        while tc + 1 < cols && rem > shared.columns[tc + 1].width * 0.5 {
            rem -= shared.columns[tc + 1].width;
            tc += 1;
        }
    } else if dx < 0.0 {
        let mut rem = -dx;
        while tc > 0 && rem > shared.columns[tc - 1].width * 0.5 {
            rem -= shared.columns[tc - 1].width;
            tc -= 1;
        }
    }
    tc
}

/// Handles 2D fill-handle drag preview and commit (`Escape` cancels with zero callbacks).
pub(super) fn handle_fill_drag_2d<T: 'static>(
    shared: &Rc<GridShared<T>>,
    start_row: usize,
    start_col: usize,
    d: &mut Drag,
    mut sa: StateAccess<'_>,
    tx: &mut Tx,
) {
    match d.phase {
        Phase::Down => {
            let src = shared
                .store
                .get::<GridStoreState>(&shared.scope, &shared.key)
                .and_then(|s| s.cell_range)
                .map(|(a, b)| normalized_cell_range(a, b))
                .unwrap_or(((start_row, start_col), (start_row, start_col)));
            let initial_axis = match shared.fill_handle_direction {
                GridFillHandleDirection::Horizontal => FillAxis::Horizontal,
                GridFillHandleDirection::Vertical | GridFillHandleDirection::Both => FillAxis::Vertical,
            };
            let fill_alt = d.press_mods().alt;
            shared.update(|st| {
                st.range_drag = RangeDragState {
                    active: true,
                    fill_active: true,
                    fill_anchor: Some((start_row, start_col)),
                    fill_initial_range: Some(src),
                    fill_target: Some((src.1.0, src.1.1)),
                    fill_axis: Some(initial_axis),
                    fill_alt,
                    ..Default::default()
                };
            });
            tx.focus(super::grid_focus_key(&shared.key), false);
            tx.live_only();
        }
        Phase::Move => {
            let Some((src, fill_alt)) = shared
                .store
                .read_with::<GridStoreState, _>(&shared.scope, &shared.key, |s| {
                    s.range_drag.fill_initial_range.map(|r| (r, s.range_drag.fill_alt))
                })
                .flatten()
            else {
                return;
            };
            let rows = shared.display.len();
            let cols = shared.columns.len();
            if rows == 0 || cols == 0 {
                return;
            }
            let axis = match shared.fill_handle_direction {
                GridFillHandleDirection::Vertical => FillAxis::Vertical,
                GridFillHandleDirection::Horizontal => FillAxis::Horizontal,
                GridFillHandleDirection::Both => {
                    if d.dx.abs() > d.dy.abs() {
                        FillAxis::Horizontal
                    } else {
                        FillAxis::Vertical
                    }
                }
            };
            let target = match axis {
                FillAxis::Vertical => {
                    let delta = (d.dy / shared.row_height.max(1.0)).round() as isize;
                    let base = if delta >= 0 { src.1.0 } else { src.0.0 };
                    let target_row = (base as isize + delta).clamp(0, rows as isize - 1) as usize;
                    (target_row, src.1.1)
                }
                FillAxis::Horizontal => {
                    let base = if d.dx >= 0.0 { src.1.1 } else { src.0.1 };
                    let target_col = target_col_from_dx(shared, base, d.dx);
                    (src.1.0, target_col)
                }
            };
            shared.update(|st| {
                st.range_drag.fill_axis = Some(axis);
                st.range_drag.fill_target = Some(target);
                st.range_drag.fill_alt = fill_alt || tx.mods().alt;
            });
            tx.instant();
        }
        Phase::Up => {
            let snap = shared
                .store
                .get::<GridStoreState>(&shared.scope, &shared.key)
                .map(|s| s.range_drag.clone())
                .unwrap_or_default();
            shared.update(|st| {
                st.range_drag = RangeDragState::default();
            });
            if d.cancelled() {
                tx.instant();
                return;
            }
            if let (Some(src), Some(target)) = (snap.fill_initial_range, snap.fill_target) {
                let axis = snap.fill_axis.unwrap_or(FillAxis::Vertical);
                let smart = shared.fill_handle_smart_series && !snap.fill_alt;
                let final_range = perform_fill_2d(
                    shared,
                    src,
                    target,
                    axis,
                    smart,
                    sa.reborrow(),
                    tx,
                );
                if let Some((a, b)) = final_range {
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

/// Executes a vertical or horizontal fill operation and records ONE atomic undo transaction.
#[allow(clippy::too_many_arguments)]
pub(super) fn perform_fill_2d<T: 'static>(
    shared: &Rc<GridShared<T>>,
    src: ((usize, usize), (usize, usize)),
    target: (usize, usize),
    axis: FillAxis,
    smart: bool,
    mut sa: StateAccess<'_>,
    tx: &mut Tx,
) -> Option<((usize, usize), (usize, usize))> {
    let ((sr0, sc0), (sr1, sc1)) = src;
    let (init_range, init_active) = undo_redo::snapshot_selection(shared);
    let mut planned: Vec<(usize, usize, String)> = Vec::new();
    let final_range = match axis {
        FillAxis::Vertical => {
            let (reverse, target_rows): (bool, Vec<usize>) = if target.0 > sr1 {
                (false, ((sr1 + 1)..=target.0).collect())
            } else if target.0 < sr0 {
                (true, (target.0..sr0).rev().collect())
            } else {
                return None;
            };
            let steps = target_rows.len();
            let mut col_fills: Vec<(usize, Vec<String>)> = Vec::with_capacity(sc1 - sc0 + 1);
            for ci in sc0..=sc1 {
                if !shared.columns.get(ci).is_some_and(|c| c.def.is_editable()) {
                    continue;
                }
                let src_vals: Vec<String> = (sr0..=sr1)
                    .map(|r| {
                        shared
                            .display
                            .orig_index(r)
                            .and_then(|orig| {
                                shared
                                    .rows
                                    .with_row(orig, |item| shared.columns[ci].def.extract_text(item, orig))
                            })
                            .unwrap_or_default()
                    })
                    .collect();
                let filled = extrapolate_series(&src_vals, steps, reverse, smart);
                col_fills.push((ci, filled));
            }
            for (step_idx, &tr) in target_rows.iter().enumerate() {
                if shared.display.orig_index(tr).is_none() {
                    continue;
                }
                for (ci, vals) in &col_fills {
                    if let Some(val) = vals.get(step_idx) {
                        planned.push((tr, *ci, val.clone()));
                    }
                }
            }
            let r0 = sr0.min(target.0);
            let r1 = sr1.max(target.0);
            Some(((r0, sc0), (r1, sc1)))
        }
        FillAxis::Horizontal => {
            let (reverse, target_cols): (bool, Vec<usize>) = if target.1 > sc1 {
                (false, ((sc1 + 1)..=target.1).collect())
            } else if target.1 < sc0 {
                (true, (target.1..sc0).rev().collect())
            } else {
                return None;
            };
            let steps = target_cols.len();
            for r in sr0..=sr1 {
                let Some(orig) = shared.display.orig_index(r) else {
                    continue;
                };
                let src_vals: Vec<String> = (sc0..=sc1)
                    .map(|ci| {
                        shared
                            .rows
                            .with_row(orig, |item| shared.columns[ci].def.extract_text(item, orig))
                            .unwrap_or_default()
                    })
                    .collect();
                let filled = extrapolate_series(&src_vals, steps, reverse, smart);
                for (tc, val) in target_cols.iter().copied().zip(filled) {
                    if shared.columns.get(tc).is_some_and(|c| c.def.is_editable()) {
                        planned.push((r, tc, val));
                    }
                }
            }
            let c0 = sc0.min(target.1);
            let c1 = sc1.max(target.1);
            Some(((sr0, c0), (sr1, c1)))
        }
    };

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
                final_range,
                initial_active: init_active,
                final_active: Some(target),
            },
        );
    }
    final_range
}
