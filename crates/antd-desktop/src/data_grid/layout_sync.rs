//! Horizontal column virtualization window, column metadata snapshots, pinned data row
//! collection, formula DAG evaluation cache, and totals/pagination attachment.

use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use crate::data_grid::formula::dag::{A1Coord, FormulaError, evaluate_formula_dag};
use crate::data_grid::model::column::{CenterColumnLayout, GridColumn, GridColumnStateEntry};
use crate::data_grid::model::row_model::{DisplayRowNode, GridAggregation, GridGroupConfig, ProjectedRows};
use crate::data_grid::model::value::{GridCellValue, GridRowPin};
use crate::data_grid::view::pagination::PageSlice;
use crate::data_grid::view::row_group_panel::{
    GridGrandTotalPosition, build_grand_total_pinned_row, compute_grand_totals,
};
use super::{GridShared, GridStoreState};

#[derive(Clone, Copy, Debug)]
pub(super) struct CenterWindowMetrics { pub lead_w: f32, pub trail_w: f32, pub vis_start: usize, pub vis_end: usize }

pub(super) fn compute_center_window<T: 'static>(shared: &GridShared<T>, state: &GridStoreState, est_vp_w: f32) -> CenterWindowMetrics {
    let center_count = shared.center_count;
    if !shared.virtual_columns || center_count == 0 {
        return CenterWindowMetrics { lead_w: 0.0, trail_w: 0.0, vis_start: 0, vis_end: center_count };
    }
    let layout = CenterColumnLayout::compute(shared);
    let (mut vis_start, mut vis_end) = layout.visible_range(state.col_window.anchor_x.max(0.0), est_vp_w, (est_vp_w * 0.6).max(320.0), center_count);
    let mut pin_ids: Vec<&str> = Vec::with_capacity(5);
    if let Some(pid) = state.col_window.pinned_col.as_deref() { pin_ids.push(pid); }
    if let Some(ed) = state.editing.as_ref() { pin_ids.push(&ed.column_id); }
    if let Some(re) = state.row_editing.as_ref() { pin_ids.push(&re.focused_col); }
    if let Some((_, ac)) = state.active_cell && let Some(col) = shared.columns.get(ac) { pin_ids.push(&col.def.id); }
    if let Some((_, fc)) = state.range_drag.fill_anchor && let Some(col) = shared.columns.get(fc) { pin_ids.push(&col.def.id); }
    let active_find = state.find_cache.borrow().active.as_ref().map(|a| a.matched.column_id.clone());
    if let Some(fid) = active_find.as_deref() { pin_ids.push(fid); }
    for pid in pin_ids {
        if let Some(ci) = shared.center_columns().iter().position(|c| c.def.id == pid) {
            vis_start = vis_start.min(ci);
            if ci >= vis_end { vis_end = ci + 1; }
        }
    }
    CenterWindowMetrics { lead_w: layout.lead_width(vis_start), trail_w: layout.trail_width(vis_end), vis_start, vis_end }
}

pub(super) fn build_column_meta<T: 'static>(shared: &GridShared<T>, state: &GridStoreState) -> Vec<GridColumnStateEntry> {
    let mut ordered_defs: Vec<&GridColumn<T>> = Vec::with_capacity(shared.all_columns.len());
    if let Some(order) = &state.column_order {
        for id in order { if let Some(c) = shared.all_columns.iter().find(|c| &c.id == id) { ordered_defs.push(c); } }
        for c in &shared.all_columns { if !ordered_defs.iter().any(|e| e.id == c.id) { ordered_defs.push(c); } }
    } else {
        ordered_defs.extend(shared.all_columns.iter());
    }
    ordered_defs.iter().enumerate().map(|(i, c)| GridColumnStateEntry {
        id: c.id.clone(),
        width: Some(state.column_widths.get(&c.id).copied().unwrap_or(c.width).clamp(c.min_width, c.max_width)),
        hidden: state.hidden_columns.contains(&c.id),
        pin: state.pins.get(&c.id).copied().unwrap_or(c.fixed),
        flex: c.flex,
        order: i,
    }).collect()
}

#[allow(clippy::too_many_arguments)]
pub(super) fn mix_projection_config_hash(
    rows_hash: u64, col_sig: u64, default_expanded_depth: u32, detail_height: f32,
    has_tree: bool, has_detail: bool, group_config: &GridGroupConfig,
    effective_group_cols: &[String], effective_aggs: &[GridAggregation],
    grand_total_row: GridGrandTotalPosition, server_group_keys: &[String],
) -> u64 {
    let mut h = DefaultHasher::new();
    "proj-config".hash(&mut h); col_sig.hash(&mut h); default_expanded_depth.hash(&mut h);
    detail_height.max(40.0).to_bits().hash(&mut h); has_tree.hash(&mut h); has_detail.hash(&mut h);
    group_config.display_type.hash(&mut h); group_config.group_total_row.hash(&mut h);
    effective_group_cols.hash(&mut h); effective_aggs.hash(&mut h);
    grand_total_row.hash(&mut h); server_group_keys.hash(&mut h);
    rows_hash ^ h.finish()
}

pub(super) fn collect_pinned_data_rows<T: 'static>(shared: &mut GridShared<T>, state: &GridStoreState) {
    if shared.is_row_pinned.is_none() && state.pinned_data_rows.is_empty() { return; }
    let (mut top, mut bottom) = (Vec::new(), Vec::new());
    if shared.is_row_pinned.is_none() {
        let id_map = shared.ensure_id_to_orig(state);
        let mut pairs: Vec<(usize, GridRowPin)> = state.pinned_data_rows.iter()
            .filter_map(|(rid, &pin)| id_map.get(rid).copied().map(|idx| (idx, pin))).collect();
        pairs.sort_unstable_by_key(|&(idx, _)| idx);
        for (idx, pin) in pairs { match pin { GridRowPin::Top => top.push(idx), GridRowPin::Bottom => bottom.push(idx) } }
    } else {
        for i in 0..shared.rows.len() {
            let slot = shared.rows.with_row(i, |item| {
                let rid = shared.row_key_at(i, Some(item)).unwrap_or_default();
                state.pinned_data_rows.get(&rid).copied().or_else(|| shared.is_row_pinned.as_ref().and_then(|f| f(item, i)))
            }).flatten();
            match slot { Some(GridRowPin::Top) => top.push(i), Some(GridRowPin::Bottom) => bottom.push(i), None => {} }
        }
    }
    shared.pinned_top_data_orig = top;
    shared.pinned_bottom_data_orig = bottom;
}

pub(super) fn resolve_formula_eval<T: 'static>(
    shared: &GridShared<T>, state: &GridStoreState, data_identity_hash: u64, col_sig: u64,
) -> Option<Rc<HashMap<(usize, String), Result<GridCellValue, FormulaError>>>> {
    if !shared.enable_cell_formulas || state.cell_formulas.is_empty() { return None; }
    let cache_key = (data_identity_hash, state.cell_formulas_rev, col_sig);
    if let Some((k, rc)) = &state.formula_eval_cache && *k == cache_key { return Some(Rc::clone(rc)); }
    let col_to_idx: HashMap<String, usize> = shared.all_columns.iter().enumerate().map(|(i, c)| (c.id.clone(), i)).collect();
    let col_ids: Vec<String> = shared.all_columns.iter().map(|c| c.id.clone()).collect();
    let a1_formulas: HashMap<A1Coord, String> = state.cell_formulas.iter()
        .filter_map(|(&(orig, ref cid), raw)| col_to_idx.get(cid).map(|&ci| (A1Coord { row: orig, col: ci }, raw.clone()))).collect();
    let eval_a1 = evaluate_formula_dag(&a1_formulas, &col_to_idx, shared.rows.len(), col_ids.len(), |coord| {
        shared.all_columns.get(coord.col)
            .and_then(|c| shared.rows.with_row(coord.row, |item| c.extract_raw_value(item, coord.row)))
            .unwrap_or(GridCellValue::Blank)
    });
    let eval_map: HashMap<_, _> = eval_a1.into_iter()
        .filter_map(|(coord, val)| col_ids.get(coord.col).map(|cid| ((coord.row, cid.clone()), val))).collect();
    let rc = Rc::new(eval_map);
    let rc_save = Rc::clone(&rc);
    shared.update_silent(|st| st.formula_eval_cache = Some((cache_key, rc_save)));
    Some(rc)
}

pub(super) fn attach_totals_and_paginate<T: 'static>(
    base: &mut GridShared<T>, mut final_proj: ProjectedRows, state: &GridStoreState,
    grand_total_label: &str, row_h: f32, is_infinite: bool,
) -> ProjectedRows {
    if !is_infinite && base.grand_total_row != GridGrandTotalPosition::None {
        let orig_ids = final_proj.filtered_orig.as_deref().cloned().unwrap_or_else(|| final_proj.collect_data_orig());
        let agg = compute_grand_totals(base, &orig_ids);
        match base.grand_total_row {
            GridGrandTotalPosition::PinnedTop => base.pinned_top_rows.insert(0, build_grand_total_pinned_row(base, &agg, grand_total_label)),
            GridGrandTotalPosition::PinnedBottom => {
                base.pinned_bottom_rows.push(build_grand_total_pinned_row(base, &agg, grand_total_label));
                base.pinned_bottom_h = base.pinned_bottom_rows.len() as f32 * row_h;
            }
            GridGrandTotalPosition::Top | GridGrandTotalPosition::Bottom => {
                let mut nodes = final_proj.to_owned_nodes();
                let item = DisplayRowNode::GrandTotal(Box::new(agg));
                if base.grand_total_row == GridGrandTotalPosition::Top { nodes.insert(0, item); } else { nodes.push(item); }
                final_proj = ProjectedRows::from_nodes(final_proj.hash, nodes, final_proj.filtered_orig);
            }
            GridGrandTotalPosition::None => {}
        }
    }
    if base.pagination {
        let slice = PageSlice::compute(final_proj.len(), state.pagination_page, base.pagination_page_size);
        let page_data_offset = final_proj.data_rows_before(slice.start);
        base.pagination_page_offset = slice.start;
        base.pagination_data_offset = page_data_offset;
        base.pagination_total_nodes = slice.total_nodes;
        base.pagination_current_page = slice.page;
        base.pagination_total_pages = slice.total_pages;
        base.pagination_page_size = slice.page_size;
        let page_hash = final_proj.hash ^ (slice.page as u64).rotate_left(17) ^ (slice.page_size as u64).rotate_left(31);
        if final_proj.filtered_orig.is_none() { final_proj.filtered_orig = Some(Rc::new(final_proj.collect_data_orig())); }
        final_proj = final_proj.slice(slice.start, slice.end, page_hash);
        if state.pagination_page != slice.page || state.pagination_total_pages != slice.total_pages || state.pagination_total_rows != slice.total_nodes {
            base.update_silent(|st| {
                st.pagination_page = slice.page;
                st.pagination_total_pages = slice.total_pages;
                st.pagination_total_rows = slice.total_nodes;
            });
        }
    }
    final_proj
}
