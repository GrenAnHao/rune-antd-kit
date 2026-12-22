//! Selection numeric aggregation (`Count / Sum / Avg / Min / Max`) for the grid status bar.

use rune::{El, el, row, text};

use antd_primitives::context::UiCtx;
use antd_tokens::theme::AntTheme;

use crate::locale::DataGridLocale;

use std::collections::BTreeSet;

use super::{GridShared, GridStoreState};

/// Aggregated numeric stats over selected numeric cells.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SelectionAgg {
    pub count: usize,
    pub sum: f64,
    pub avg: f64,
    pub min: f64,
    pub max: f64,
}

/// Computes numeric aggregates for the current cell range (capped to 20,000 cells for huge ranges).
pub(crate) fn compute_selection_agg<T: 'static>(
    shared: &GridShared<T>,
    state: &GridStoreState,
) -> Option<SelectionAgg> {
    if !shared.cell_selection {
        return None;
    }
    if let Some((rev, proj, cached)) = state.agg_cache
        && rev == state.revision
        && proj == shared.projection_hash
    {
        return cached;
    }
    let mut raw = state.normalized_cell_ranges();
    if raw.is_empty() {
        if let Some(c) = state.active_cell {
            raw.push((c, c));
        }
    }
    if raw.is_empty() || shared.display.is_empty() || shared.columns.is_empty() {
        return None;
    }
    let rects = super::ranges::clamped_normalized_ranges(
        &raw,
        shared.display.len(),
        shared.columns.len(),
    );
    if super::ranges::unique_cell_count(&rects) > 20_000 {
        return None;
    }
    let mut cells: BTreeSet<(usize, usize)> = BTreeSet::new();
    for ((r0, c0), (r1, c1)) in rects {
        for r in r0..=r1 {
            for c in c0..=c1 {
                cells.insert((r, c));
            }
        }
    }
    let mut vals: Vec<f64> = Vec::new();
    for (d_idx, ci) in cells {
        let Some(orig) = shared.display.orig_index(d_idx) else { continue };
        if let Some(n) = shared.rows.with_row(orig, |item| shared.columns[ci].def.extract_numeric(item, orig)).flatten() {
            vals.push(n);
        }
    }
    if vals.is_empty() {
        let proj = shared.projection_hash;
        shared.store.update_in_place_silent(&shared.scope, &shared.key, || GridStoreState::new(shared.selection_mode), |st| {
            st.agg_cache = Some((state.revision, proj, None));
        });
        return None;
    }
    let sum: f64 = vals.iter().sum();
    let min = vals.iter().copied().reduce(f64::min).unwrap_or(sum);
    let max = vals.iter().copied().reduce(f64::max).unwrap_or(sum);
    let count = vals.len();
    let agg = SelectionAgg { count, sum, avg: sum / count as f64, min, max };
    let proj = shared.projection_hash;
    shared.store.update_in_place_silent(&shared.scope, &shared.key, || GridStoreState::new(shared.selection_mode), |st| {
        st.agg_cache = Some((state.revision, proj, Some(agg)));
    });
    Some(agg)
}

/// Formats an integer with tabular thousands separators (e.g. `100000` -> `"100,000"`).
pub(crate) fn format_grouped_int(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// Builds the status-bar row counter: `"100,000 rows"`, or `"1,000 / 100,000 rows"` when filtered.
pub(crate) fn format_row_count(
    visible_rows: usize,
    total_rows: usize,
    infinite: bool,
    row_suffix: &str,
) -> String {
    let suffix = row_suffix.trim();
    let count = if !infinite && total_rows > visible_rows {
        format!(
            "{} / {}",
            format_grouped_int(visible_rows),
            format_grouped_int(total_rows)
        )
    } else {
        format_grouped_int(visible_rows)
    };
    if suffix.is_empty() {
        count
    } else {
        format!("{count} {suffix}")
    }
}

/// Builds the compact tabular aggregation strip rendered in the footer.
pub(crate) fn build_agg_strip(
    _cx: &UiCtx,
    theme: &AntTheme,
    agg: SelectionAgg,
    dl: &DataGridLocale,
) -> El {
    let item = |key: &str, label: &str, val: String| {
        row()
            .key(key.to_owned())
            .gap(4.0)
            .center_y()
            .child(
                text(label.to_owned())
                    .key(format!("{key}-label"))
                    .font(theme.font_sm())
                    .color(theme.color_text_tertiary),
            )
            .child(
                text(val)
                    .key(format!("{key}-value"))
                    .font(theme.font_tabular(theme.font_size_sm))
                    .color(theme.color_text),
            )
    };
    row()
        .key("grid-agg-strip")
        .gap(10.0)
        .center_y()
        .child(item("agg-count", &dl.aggregate_count, agg.count.to_string()))
        .child(item("agg-sum", &dl.aggregate_sum, super::row_model::format_number(agg.sum, 1e-4, 2)))
        .child(item("agg-avg", &dl.aggregate_avg, super::row_model::format_number(agg.avg, 1e-4, 2)))
        .child(item("agg-min", &dl.aggregate_min, super::row_model::format_number(agg.min, 1e-4, 2)))
        .child(item("agg-max", &dl.aggregate_max, super::row_model::format_number(agg.max, 1e-4, 2)))
        .child(el().w(0.0).h(0.0))
}

