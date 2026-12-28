//! Timeline window math, ruler step selection, multi-track row geometry, and locale-aware
//! timestamp formatting.

use crate::locale::TimeBarLocale;

use super::{TimeHotspot, TimeTrack};

pub(crate) const RULER_HEIGHT: f32 = 22.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TrackRowSpan {
    pub top: f32,
    pub height: f32,
}

/// Computes `(rows, total_track_height)` for a multi-track [`super::TimeBar`], positioning row `0`
/// flush beneath the `22px` top ruler strip.
pub(crate) fn compute_track_rows(tracks: &[TimeTrack], default_row_h: f32) -> (Vec<TrackRowSpan>, f32) {
    let base_h = default_row_h.max(22.0);
    let mut cur_y = RULER_HEIGHT;
    let mut rows = Vec::with_capacity(tracks.len());
    for tr in tracks {
        let h = tr.height.unwrap_or(base_h).max(22.0);
        rows.push(TrackRowSpan { top: cur_y, height: h });
        cur_y += h;
    }
    (rows, cur_y.max(RULER_HEIGHT + 18.0))
}

/// Resolves which track row index covers `local_y` (in `track`-local coordinates, where
/// `0.0..RULER_HEIGHT` is the top ruler).
pub(crate) fn track_index_at_y(rows: &[TrackRowSpan], local_y: f32) -> Option<usize> {
    if rows.is_empty() || !local_y.is_finite() || local_y < RULER_HEIGHT {
        return None;
    }
    for (idx, span) in rows.iter().enumerate() {
        if local_y >= span.top && local_y < span.top + span.height {
            return Some(idx);
        }
    }
    let last_idx = rows.len() - 1;
    let last = rows[last_idx];
    if local_y >= last.top && local_y <= last.top + last.height + 1.5 {
        Some(last_idx)
    } else {
        None
    }
}

/// Returns the widest sub-interval of `visible` that is not covered by any of `covers`.
///
/// Used to place a hotspot label only where the band is actually visible, i.e. not occluded by
/// later (higher z-order) hotspots drawn on top of it within the same row.
pub(crate) fn largest_uncovered_span<I>(visible: (i64, i64), covers: I) -> Option<(i64, i64)>
where
    I: IntoIterator<Item = (i64, i64)>,
{
    let (vs, ve) = visible;
    if ve <= vs {
        return None;
    }
    let mut cov: Vec<(i64, i64)> = covers
        .into_iter()
        .filter_map(|(a, b)| {
            let s = a.max(vs);
            let e = b.min(ve);
            (e > s).then_some((s, e))
        })
        .collect();
    cov.sort_unstable();

    fn consider(best: &mut Option<(i64, i64)>, s: i64, e: i64) {
        if e > s && best.is_none_or(|(bs, be)| e - s > be - bs) {
            *best = Some((s, e));
        }
    }

    let mut best = None;
    let mut cursor = vs;
    for (s, e) in cov {
        if s > cursor {
            consider(&mut best, cursor, s);
        }
        cursor = cursor.max(e);
    }
    consider(&mut best, cursor, ve);
    best
}

/// Label span for `list[idx]` inside the visible window: its clipped range minus every later
/// hotspot in the same row (later hotspots are drawn on top and occlude earlier ones).
pub(crate) fn hotspot_label_span(
    list: &[TimeHotspot],
    idx: usize,
    win_start: i64,
    win_end: i64,
) -> Option<(i64, i64)> {
    let hs = list.get(idx)?;
    let visible = (hs.start_ms.max(win_start), hs.end_ms.min(win_end));
    largest_uncovered_span(
        visible,
        list[idx + 1..].iter().map(|o| (o.start_ms, o.end_ms)),
    )
}

pub(crate) const SPAN_PRESETS_MS: &[i64] = &[
    10_000,          // 10s
    30_000,          // 30s
    60_000,          // 1m
    5 * 60_000,      // 5m
    15 * 60_000,     // 15m
    30 * 60_000,     // 30m
    3_600_000,       // 1h
    2 * 3_600_000,   // 2h
    4 * 3_600_000,   // 4h
    6 * 3_600_000,   // 6h
    12 * 3_600_000,  // 12h
    86_400_000,      // 1d
    3 * 86_400_000,  // 3d
    7 * 86_400_000,  // 7d
    30 * 86_400_000, // 30d
];

pub(crate) fn step_span(current: i64, zoom_in: bool, min_span: i64, max_span: i64) -> i64 {
    let lo = min_span.max(1_000);
    let hi = max_span.max(lo);
    let next = if zoom_in {
        SPAN_PRESETS_MS
            .iter()
            .rev()
            .copied()
            .find(|&s| s < current && s >= lo)
            .unwrap_or_else(|| ((current as f64) * 0.65).round() as i64)
    } else {
        SPAN_PRESETS_MS
            .iter()
            .copied()
            .find(|&s| s > current && s <= hi)
            .unwrap_or_else(|| ((current as f64) / 0.65).round() as i64)
    };
    next.clamp(lo, hi)
}

pub(crate) fn clamp_window(start: i64, span: i64, bounds: Option<(i64, i64)>) -> (i64, i64) {
    let Some((b_min, b_max)) = bounds else {
        return (start, span);
    };
    let max_span = (b_max - b_min).max(1_000);
    let eff_span = span.clamp(1_000, max_span);
    let max_start = b_max.saturating_sub(eff_span).max(b_min);
    (start.clamp(b_min, max_start), eff_span)
}

pub(crate) fn tick_intervals(span_ms: i64) -> (i64, i64, bool, bool) {
    if span_ms <= 90_000 {
        (15_000, 3_000, true, false)
    } else if span_ms <= 10 * 60_000 {
        (60_000, 15_000, true, false)
    } else if span_ms <= 45 * 60_000 {
        (5 * 60_000, 60_000, true, false)
    } else if span_ms <= 2 * 3_600_000 {
        (15 * 60_000, 5 * 60_000, false, false)
    } else if span_ms <= 8 * 3_600_000 {
        (3_600_000, 15 * 60_000, false, false)
    } else if span_ms <= 24 * 3_600_000 {
        (3 * 3_600_000, 3_600_000, false, false)
    } else if span_ms <= 3 * 86_400_000 {
        (12 * 3_600_000, 3 * 3_600_000, false, true)
    } else {
        (86_400_000, 6 * 3_600_000, false, true)
    }
}

/// Howard Hinnant's civil-from-days conversion from Unix days since 1970-01-01.
pub(crate) fn civil_from_days(days_since_epoch: i64) -> (i64, u32, u32) {
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    let year = y + i64::from(m <= 2);
    (year, m, d)
}

pub(crate) fn format_timestamp(
    epoch_ms: i64,
    utc_offset_minutes: i32,
    include_seconds: bool,
    include_date: bool,
    is_zh: bool,
) -> String {
    let local_ms = epoch_ms.saturating_add(i64::from(utc_offset_minutes) * 60_000);
    let day_index = local_ms.div_euclid(86_400_000);
    let ms_of_day = local_ms.rem_euclid(86_400_000);
    let total_secs = ms_of_day / 1_000;
    let hour = total_secs / 3_600;
    let minute = (total_secs % 3_600) / 60;
    let second = total_secs % 60;

    let time_str = if include_seconds {
        format!("{hour:02}:{minute:02}:{second:02}")
    } else {
        format!("{hour:02}:{minute:02}")
    };
    if include_date && day_index > 0 {
        let (_y, m, d) = civil_from_days(day_index);
        if is_zh {
            format!("{m}月{d}日 {time_str}")
        } else {
            format!("{m:02}-{d:02} {time_str}")
        }
    } else {
        time_str
    }
}

pub(crate) fn format_span_badge(span_ms: i64, tl: &TimeBarLocale) -> String {
    if span_ms >= 86_400_000 {
        let d = (span_ms as f64 / 86_400_000.0).round() as i64;
        format!("{d}{}", tl.unit_day)
    } else if span_ms >= 3_600_000 {
        let h = (span_ms as f64 / 3_600_000.0).round() as i64;
        format!("{h}{}", tl.unit_hour)
    } else if span_ms >= 60_000 {
        let m = (span_ms as f64 / 60_000.0).round() as i64;
        format!("{m}{}", tl.unit_minute)
    } else {
        let s = (span_ms as f64 / 1_000.0).round().max(1.0) as i64;
        format!("{s}{}", tl.unit_second)
    }
}
