//! Selection numeric aggregation (`Count / Sum / Avg / Min / Max`) for the grid status bar.

use std::collections::BTreeSet;

use rune::{El, el, row, text};

use antd_primitives::context::UiCtx;
use antd_tokens::theme::AntTheme;

use crate::data_grid::interact::ranges::{clamped_normalized_ranges, unique_cell_count};
use crate::data_grid::model::row_model::format_number;
use crate::data_grid::{GridShared, GridStoreState};
use crate::locale::DataGridLocale;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SelectionAgg { pub count: usize, pub sum: f64, pub avg: f64, pub min: f64, pub max: f64 }

pub(crate) fn compute_selection_agg<T: 'static>(shared: &GridShared<T>, state: &GridStoreState) -> Option<SelectionAgg> {
    if !shared.cell_selection { return None; }
    if let Some((rev, proj, cached)) = state.agg_cache && rev == state.revision && proj == shared.projection_hash {
        return cached;
    }
    let mut raw = state.normalized_cell_ranges();
    if raw.is_empty() && let Some(c) = state.active_cell { raw.push((c, c)); }
    if raw.is_empty() || shared.display.is_empty() || shared.columns.is_empty() { return None; }
    let rects = clamped_normalized_ranges(&raw, shared.display.len(), shared.columns.len());
    if unique_cell_count(&rects) > 20_000 { return None; }
    let mut cells = BTreeSet::new();
    for ((r0, c0), (r1, c1)) in rects {
        for r in r0..=r1 {
            for c in c0..=c1 { cells.insert((r, c)); }
        }
    }
    let vals: Vec<f64> = cells.into_iter().filter_map(|(di, ci)| {
        let orig = shared.display.orig_index(di)?;
        shared.rows.with_row(orig, |item| shared.columns[ci].def.extract_numeric(item, orig)).flatten()
    }).collect();
    let agg = (!vals.is_empty()).then(|| {
        let sum: f64 = vals.iter().sum();
        SelectionAgg {
            count: vals.len(), sum, avg: sum / vals.len() as f64,
            min: vals.iter().copied().reduce(f64::min).unwrap_or(sum),
            max: vals.iter().copied().reduce(f64::max).unwrap_or(sum),
        }
    });
    let proj = shared.projection_hash;
    shared.store.update_in_place_silent(&shared.scope, &shared.key, || GridStoreState::new(shared.selection_mode), |st| {
        st.agg_cache = Some((state.revision, proj, agg));
    });
    agg
}

pub(crate) fn format_grouped_int(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) { out.push(','); }
        out.push(ch);
    }
    out
}

pub(crate) fn format_row_count(visible_rows: usize, total_rows: usize, infinite: bool, row_suffix: &str) -> String {
    let count = if !infinite && total_rows > visible_rows {
        format!("{} / {}", format_grouped_int(visible_rows), format_grouped_int(total_rows))
    } else { format_grouped_int(visible_rows) };
    let suffix = row_suffix.trim();
    if suffix.is_empty() { count } else { format!("{count} {suffix}") }
}

pub(crate) fn build_agg_strip(_cx: &UiCtx, grid_key: &str, theme: &AntTheme, agg: SelectionAgg, dl: &DataGridLocale) -> El {
    let item = |suffix: &str, label: &str, val: String| {
        let key = format!("{grid_key}-{suffix}");
        row().key(key.clone()).gap(4.0).center_y()
            .child(text(label.to_owned()).key(format!("{key}-label")).font(theme.font_sm()).color(theme.color_text_tertiary))
            .child(text(val).key(format!("{key}-value")).font(theme.font_tabular(theme.font_size_sm)).color(theme.color_text))
    };
    row().key(format!("{grid_key}-agg-strip")).gap(10.0).center_y()
        .child(item("agg-count", &dl.aggregate_count, agg.count.to_string()))
        .child(item("agg-sum", &dl.aggregate_sum, format_number(agg.sum, 1e-4, 2)))
        .child(item("agg-avg", &dl.aggregate_avg, format_number(agg.avg, 1e-4, 2)))
        .child(item("agg-min", &dl.aggregate_min, format_number(agg.min, 1e-4, 2)))
        .child(item("agg-max", &dl.aggregate_max, format_number(agg.max, 1e-4, 2)))
        .child(el().w(0.0).h(0.0))
}
