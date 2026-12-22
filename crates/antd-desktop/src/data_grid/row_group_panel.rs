//! AG Grid Enterprise Dynamic Row Grouping Panel (`rowGroupPanelShow`), column-aligned group
//! display mode, group total footers, and auto-computed grand total rows (`grandTotalRow`).

use std::collections::HashMap;
use std::rc::Rc;

use rune::{Cursor, El, StateAccess, Tx, TxHandler, col, el, row, text};

use antd_primitives::context::UiCtx;
use antd_primitives::icons;
use antd_primitives::primitives::SelectionMode;

use crate::context_menu::ContextMenuItem;
use crate::locale::DataGridLocale;

use super::row_model::{GridAggFunc, GridAggregation};
use super::state::update_grid_state;
use super::{DataGridPart, GridPalette, GridShared, GridStoreState};

/// Visibility policy for the top row-group chip panel (`rowGroupPanelShow` parity with AG Grid).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GridRowGroupPanelShow {
    #[default]
    Never,
    OnlyWhenGrouping,
    Always,
}

/// Group header row layout mode (`groupDisplayType` parity with AG Grid).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GridGroupDisplayType {
    /// Existing full-width summary banner (default to preserve Batches 1–35 layout).
    #[default]
    FullWidth,
    /// Column-aligned group row aligning each aggregation directly beneath its column.
    AlignedColumns,
}

/// Position for per-group subtotal footer rows (`groupTotalRow` parity with AG Grid).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GridTotalRowPosition {
    #[default]
    None,
    Top,
    Bottom,
}

/// Position for auto-computed grand total row (`grandTotalRow` parity with AG Grid).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GridGrandTotalPosition {
    #[default]
    None,
    Top,
    Bottom,
    PinnedTop,
    PinnedBottom,
}

/// State-erased callback fired when dynamic row-group columns change.
pub type GridRowGroupChangeFn = Rc<dyn Fn(StateAccess<'_>, &[String], &mut Tx)>;

/// Replaces the active row-group columns for `grid_key`.
pub fn set_row_group_columns(cx: &UiCtx, grid_key: &str, cols: Vec<String>, tx: &mut Tx) {
    update_grid_state(cx.store(), cx.scope(), grid_key, SelectionMode::Multiple, |st| {
        st.row_group_columns = Some(cols);
        st.cached_projection = None;
    });
    tx.scroll_to_instant_f64(super::grid_viewport_key(grid_key), 0.0, 0.0);
    tx.instant();
}

/// Returns the active row-group columns for `grid_key`.
pub fn row_group_columns(cx: &UiCtx, grid_key: &str) -> Vec<String> {
    cx.store()
        .read_with::<GridStoreState, _>(cx.scope(), grid_key, |st| {
            st.row_group_columns.clone().unwrap_or_default()
        })
        .unwrap_or_default()
}

/// Resolves the effective row-group column IDs (dynamic store state overrides builder config).
pub(crate) fn effective_group_columns(
    configured: &[String],
    state: &GridStoreState,
) -> Vec<String> {
    state
        .row_group_columns
        .clone()
        .unwrap_or_else(|| configured.to_vec())
}

/// Merges builder `group_config.aggregations`, column-level `col.agg_func`, and runtime overrides
/// from the Columns tool panel.
pub(crate) fn effective_aggregations<T: 'static>(
    configured: &[GridAggregation],
    all_columns: &[super::column::GridColumn<T>],
    state: &GridStoreState,
) -> Vec<GridAggregation> {
    let mut out: Vec<GridAggregation> = configured.to_vec();
    for col in all_columns {
        let func = state
            .column_agg_funcs
            .get(&col.id)
            .copied()
            .or(col.agg_func);
        if let Some(func) = func {
            if let Some(existing) = out.iter_mut().find(|a| a.column_id == col.id) {
                existing.func = func;
            } else {
                out.push(GridAggregation::new(col.id.clone(), func));
            }
        }
    }
    for (cid, func) in &state.column_agg_funcs {
        if let Some(existing) = out.iter_mut().find(|a| a.column_id == *cid) {
            existing.func = *func;
        } else {
            out.push(GridAggregation::new(cid.clone(), *func));
        }
    }
    out
}

/// Returns the localized short label for an aggregation function.
pub(crate) fn agg_label(func: GridAggFunc, dl: &DataGridLocale) -> &str {
    match func {
        GridAggFunc::Count => &dl.aggregate_count,
        GridAggFunc::Sum => &dl.aggregate_sum,
        GridAggFunc::Avg => &dl.aggregate_avg,
        GridAggFunc::Min => &dl.aggregate_min,
        GridAggFunc::Max => &dl.aggregate_max,
        GridAggFunc::First => &dl.agg_first,
        GridAggFunc::Last => &dl.agg_last,
    }
}

/// Cycles to the next aggregation function (`Sum → Avg → Count → Min → Max → First → Last`).
pub(crate) fn next_agg_func(cur: GridAggFunc) -> GridAggFunc {
    match cur {
        GridAggFunc::Sum => GridAggFunc::Avg,
        GridAggFunc::Avg => GridAggFunc::Count,
        GridAggFunc::Count => GridAggFunc::Min,
        GridAggFunc::Min => GridAggFunc::Max,
        GridAggFunc::Max => GridAggFunc::First,
        GridAggFunc::First => GridAggFunc::Last,
        GridAggFunc::Last => GridAggFunc::Sum,
    }
}

/// Computes grand-total aggregated cell strings over the supplied display nodes / `orig_idx` list.
pub(crate) fn compute_grand_totals<T: 'static>(
    shared: &GridShared<T>,
    orig_indices: &[usize],
) -> HashMap<String, String> {
    let aggs = &shared.effective_aggregations;
    if aggs.is_empty() || orig_indices.is_empty() {
        return HashMap::new();
    }
    let mut result = HashMap::with_capacity(aggs.len());
    for agg in aggs {
        let Some(col) = shared
            .columns
            .iter()
            .find(|c| c.def.id == agg.column_id)
            .map(|c| &c.def)
            .or_else(|| shared.all_columns.iter().find(|c| c.id == agg.column_id))
        else {
            continue;
        };
        let mut vals = Vec::with_capacity(orig_indices.len().min(65536));
        for &orig_idx in orig_indices {
            if let Some(n) = shared
                .rows
                .with_row(orig_idx, |item| col.extract_numeric(item, orig_idx))
                .flatten()
            {
                vals.push(n);
            }
        }
        if let Some(v) = agg.func.compute(&vals) {
            result.insert(
                agg.column_id.clone(),
                super::row_model::format_number(v, if col.numeric { 1e-6 } else { 1e-4 }, 2),
            );
        }
    }
    result
}

/// Builds a synthetic `GridPinnedRow` for `PinnedTop` / `PinnedBottom` grand totals.
pub(crate) fn build_grand_total_pinned_row<T: 'static>(
    shared: &GridShared<T>,
    agg_values: &HashMap<String, String>,
    label: &str,
) -> super::GridPinnedRow {
    let mut prow = super::GridPinnedRow::new();
    let label_col = shared
        .columns
        .iter()
        .find(|c| !agg_values.contains_key(&c.def.id))
        .or_else(|| shared.columns.first());
    if let Some(col) = label_col {
        prow.cells.insert(col.def.id.clone(), label.to_owned());
    }
    for (cid, val) in agg_values {
        prow.cells.insert(cid.clone(), val.clone());
    }
    prow
}

/// Updates `state.row_group_columns` and fires `on_row_group_change`.
pub(super) fn apply_group_change<T: 'static>(
    shared: &GridShared<T>,
    next: Vec<String>,
    sa: StateAccess<'_>,
    tx: &mut Tx,
) {
    shared.update(|st| {
        st.row_group_columns = Some(next.clone());
        st.cached_projection = None;
    });
    tx.scroll_to_instant_f64(super::grid_viewport_key(&shared.key), 0.0, 0.0);
    tx.instant();
    if let Some(cb) = &shared.callbacks.on_row_group_change {
        cb(sa, &next, tx);
    }
}

/// Builds the top horizontal row-group chip strip (`rowGroupPanelShow`).
pub(super) fn build_row_group_panel<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    palette: &GridPalette,
    dl: &DataGridLocale,
) -> Option<El> {
    let active_cols = &shared.effective_group_columns;
    let visible = match shared.row_group_panel {
        GridRowGroupPanelShow::Never => false,
        GridRowGroupPanelShow::OnlyWhenGrouping => !active_cols.is_empty(),
        GridRowGroupPanelShow::Always => true,
    };
    if !visible {
        return None;
    }
    let theme = cx.theme();
    let mut strip = row()
        .key(format!("{}-rg-panel", shared.key))
        .role("toolbar")
        .label(dl.row_groups_title.clone())
        .w_full()
        .min_h(30.0)
        .shrink_by(0.0)
        .px(8.0)
        .py(4.0)
        .gap(6.0)
        .items_center()
        .flex_wrap()
        .fill(palette.header_bg)
        .border_sides([0.0, 0.0, 1.0, 0.0], palette.border_color);

    if active_cols.is_empty() {
        strip = strip.child(
            text(dl.row_group_panel_placeholder.clone())
                .key(format!("{}-rg-empty", shared.key))
                .font(theme.font_sm())
                .color(theme.color_text_tertiary),
        );
    } else {
        for (idx, col_id) in active_cols.iter().enumerate() {
            let title = shared
                .all_columns
                .iter()
                .find(|c| &c.id == col_id)
                .and_then(|c| c.title.search_text())
                .unwrap_or(col_id.as_str())
                .to_owned();
            let mut chip = row()
                .key(format!("{}-rg-chip-{col_id}", shared.key))
                .h(22.0)
                .px(6.0)
                .gap(4.0)
                .center_y()
                .radius(theme.border_radius_xs)
                .fill(theme.primary.bg)
                .border(1.0, theme.primary.border)
                .child(
                    text(title.clone())
                        .font(theme.font_sm())
                        .color(theme.primary.base),
                );
            if idx > 0 {
                let sh_l = Rc::clone(shared);
                let next_l = {
                    let mut v = active_cols.clone();
                    v.swap(idx - 1, idx);
                    v
                };
                chip = chip.child(
                    el().key(format!("{}-rg-left-{col_id}", shared.key))
                        .role("button")
                        .label("move left")
                        .size(14.0, 16.0)
                        .center()
                        .cursor(Cursor::Pointer)
                        .focusable(true)
                        .keyboard_focus_only()
                        .press_on_return()
                        .on_press(TxHandler::from_erased(move |sa, tx| {
                            apply_group_change(&sh_l, next_l.clone(), sa, tx);
                        }))
                        .child(text("‹").font(theme.font_sm()).color(theme.primary.base)),
                );
            }
            if idx + 1 < active_cols.len() {
                let sh_r = Rc::clone(shared);
                let next_r = {
                    let mut v = active_cols.clone();
                    v.swap(idx, idx + 1);
                    v
                };
                chip = chip.child(
                    el().key(format!("{}-rg-right-{col_id}", shared.key))
                        .role("button")
                        .label("move right")
                        .size(14.0, 16.0)
                        .center()
                        .cursor(Cursor::Pointer)
                        .focusable(true)
                        .keyboard_focus_only()
                        .press_on_return()
                        .on_press(TxHandler::from_erased(move |sa, tx| {
                            apply_group_change(&sh_r, next_r.clone(), sa, tx);
                        }))
                        .child(text("›").font(theme.font_sm()).color(theme.primary.base)),
                );
            }
            let sh_rm = Rc::clone(shared);
            let next_rm = {
                let mut v = active_cols.clone();
                v.remove(idx);
                v
            };
            chip = chip.child(
                el().key(format!("{}-rg-remove-{col_id}", shared.key))
                    .role("button")
                    .label(dl.ungroup_column.replace("{col}", &title))
                    .size(14.0, 16.0)
                    .center()
                    .cursor(Cursor::Pointer)
                    .focusable(true)
                    .keyboard_focus_only()
                    .press_on_return()
                    .on_press(TxHandler::from_erased(move |sa, tx| {
                        apply_group_change(&sh_rm, next_rm.clone(), sa, tx);
                    }))
                    .child(text("×").font(theme.font_sm()).color(theme.primary.base)),
            );
            strip = strip.child(chip);
        }
    }
    // Quick add chips for groupable columns not currently active.
    let available: Vec<_> = shared
        .all_columns
        .iter()
        .filter(|c| c.enable_row_group && !active_cols.contains(&c.id))
        .collect();
    if !available.is_empty() {
        strip = strip.child(el().grow(1.0).min_w(0.0));
        for col in available {
            let cid = col.id.clone();
            let title = col.title.search_text().unwrap_or(&cid).to_owned();
            let sh_add = Rc::clone(shared);
            let mut next = active_cols.clone();
            next.push(cid.clone());
            strip = strip.child(
                row()
                    .key(format!("{}-rg-add-{cid}", shared.key))
                    .role("button")
                    .label(dl.group_by_column.replace("{col}", &title))
                    .h(20.0)
                    .px(6.0)
                    .gap(2.0)
                    .center_y()
                    .radius(theme.border_radius_xs)
                    .border(1.0, theme.color_border)
                    .hover_fill(theme.color_bg_text_hover)
                    .cursor(Cursor::Pointer)
                    .focusable(true)
                    .keyboard_focus_only()
                    .press_on_return()
                    .on_press(TxHandler::from_erased(move |sa, tx| {
                        apply_group_change(&sh_add, next.clone(), sa, tx);
                    }))
                    .child(
                        text(format!("+ {title}"))
                            .font(theme.font_sm())
                            .color(theme.color_text_secondary),
                    ),
            );
        }
    }
    Some(shared.parts.apply_part(DataGridPart::RowGroupPanel, strip, theme))
}

/// Builds a `"Group by <col>"` / `"Ungroup <col>"` context menu item when grouping is enabled.
pub(super) fn group_menu_item<T: 'static>(
    shared: &Rc<GridShared<T>>,
    col_id: &str,
    col_title: &str,
    enable_row_group: bool,
    prefix: &str,
    dl: &DataGridLocale,
) -> Option<ContextMenuItem> {
    if shared.row_group_panel == GridRowGroupPanelShow::Never && !enable_row_group {
        return None;
    }
    let grouped = shared.effective_group_columns.iter().any(|id| id == col_id);
    let label = if grouped {
        dl.ungroup_column.replace("{col}", col_title)
    } else {
        dl.group_by_column.replace("{col}", col_title)
    };
    let sh = Rc::clone(shared);
    let mut next = shared.effective_group_columns.clone();
    if grouped {
        next.retain(|id| id != col_id);
    } else {
        next.push(col_id.to_owned());
    }
    Some(
        ContextMenuItem::new(format!("{prefix}-group-by-{col_id}"), label)
            .icon(&icons::GROUP)
            .on_press_any(TxHandler::from_erased(move |sa, tx| {
                apply_group_change(&sh, next.clone(), sa, tx);
            })),
    )
}

/// Builds the compact `"Row Groups"` & aggregation-function cycler section inside the Columns
/// tool panel when any column opts into `enable_row_group` or `row_group_panel != Never`.
pub(super) fn build_panel_row_group_section<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    state: &GridStoreState,
    dl: &DataGridLocale,
) -> Option<El> {
    let has_groupable = shared.row_group_panel != GridRowGroupPanelShow::Never
        || shared.all_columns.iter().any(|c| c.enable_row_group);
    let numeric_cols: Vec<_> = shared
        .all_columns
        .iter()
        .filter(|c| c.numeric || c.agg_func.is_some())
        .collect();
    if !has_groupable && numeric_cols.is_empty() {
        return None;
    }
    let theme = cx.theme();
    let mut section = col()
        .key(format!("{}-cp-rg-section", shared.key))
        .w_full()
        .gap(4.0)
        .pt(6.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], theme.color_border_secondary)
        .child(
            text(dl.row_groups_title.clone())
                .font(theme.font_strong())
                .color(theme.color_text),
        );
    if has_groupable {
        let active = &shared.effective_group_columns;
        for c in shared.all_columns.iter().filter(|c| c.enable_row_group) {
            let is_on = active.contains(&c.id);
            let cid = c.id.clone();
            let title = c.title.search_text().unwrap_or(&cid).to_owned();
            let sh = Rc::clone(shared);
            let mut next = active.clone();
            if is_on {
                next.retain(|id| id != &cid);
            } else {
                next.push(cid.clone());
            }
            section = section.child(
                row()
                    .key(format!("{}-cp-rg-tog-{cid}", shared.key))
                    .role("button")
                    .label(title.clone())
                    .h(22.0)
                    .px(4.0)
                    .gap(4.0)
                    .center_y()
                    .radius(theme.border_radius_xs)
                    .fill(if is_on { theme.primary.bg } else { rune::Color::TRANSPARENT })
                    .hover_fill(theme.color_bg_text_hover)
                    .cursor(Cursor::Pointer)
                    .focusable(true)
                    .keyboard_focus_only()
                    .press_on_return()
                    .on_press(TxHandler::from_erased(move |sa, tx| {
                        apply_group_change(&sh, next.clone(), sa, tx);
                    }))
                    .child(
                        text(if is_on { format!("✓ {title}") } else { format!("+ {title}") })
                            .font(theme.font_sm())
                            .color(if is_on { theme.primary.base } else { theme.color_text_secondary })
                            .truncate(),
                    ),
            );
        }
    }
    for c in numeric_cols {
        let cur = state
            .column_agg_funcs
            .get(&c.id)
            .copied()
            .or_else(|| {
                shared
                    .effective_aggregations
                    .iter()
                    .find(|a| a.column_id == c.id)
                    .map(|a| a.func)
            })
            .unwrap_or(GridAggFunc::Sum);
        let next = next_agg_func(cur);
        let cid = c.id.clone();
        let title = c.title.search_text().unwrap_or(&cid).to_owned();
        let sh = Rc::clone(shared);
        section = section.child(
            row()
                .key(format!("{}-cp-agg-{cid}", shared.key))
                .role("button")
                .label(format!("{title}: {}", agg_label(cur, dl)))
                .h(22.0)
                .px(4.0)
                .gap(4.0)
                .center_y()
                .radius(theme.border_radius_xs)
                .hover_fill(theme.color_bg_text_hover)
                .cursor(Cursor::Pointer)
                .focusable(true)
                .keyboard_focus_only()
                .press_on_return()
                .on_press(TxHandler::from_erased(move |_, tx| {
                    sh.update(|st| {
                        st.column_agg_funcs.insert(cid.clone(), next);
                        st.cached_projection = None;
                    });
                    tx.instant();
                }))
                .child(
                    text(title)
                        .font(theme.font_sm())
                        .color(theme.color_text_secondary)
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(
                    text(agg_label(cur, dl).to_owned())
                        .font(theme.font_tabular(theme.font_size_sm))
                        .color(theme.primary.base),
                ),
        );
    }
    Some(section)
}
