//! Group header rows, footer/grand-total summary rows, and master/detail panel rows.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use rune::{Anim, Color, Cursor, El, Spring, Transition, TxHandler, el, row, text};
use antd_primitives::context::UiCtx;
use antd_primitives::icons::{AntIcon, CARET_DOWN, RIGHT};
use antd_tokens::locale::AntLocale;
use antd_tokens::theme::AntTheme;
use antd_tokens::types::ValidateStatus;
use crate::data_grid::interact::editing::edit_key_handler;
use crate::data_grid::interact::fill_series::fill_preview_rect;
use crate::data_grid::interact::ranges::{rect_contains, rect_is_single};
use crate::data_grid::model::value::GridAggEditStrategy;
use crate::data_grid::state::RangeDragState;
use crate::data_grid::types::RowBandMode;
use crate::data_grid::view::cell_render::{BandLayout, BandPointerCfg, attach_band_pointer_handlers, band_key_suffix, build_row_bands, cached_row_render_snap, push_range_outlines};
use crate::data_grid::view::row_group_panel::GridGroupDisplayType;
use crate::data_grid::view::virtual_body::GridScrollSyncHandles;
use crate::data_grid::{GridAlign, GridInfiniteGroup, GridPalette, GridShared, GridStoreState, ResolvedColumn, grid_row_element_key, grid_row_key_prefix};
use crate::inline_controls::{InlineChromeSpec, build_inline_chrome, build_inline_text_input};

#[allow(clippy::too_many_arguments)]
pub(in crate::data_grid) fn build_group_row<T: 'static>(
    cx: &UiCtx, shared: &Rc<GridShared<T>>, palette: &GridPalette, theme_rc: &Rc<AntTheme>,
    locale_rc: &Rc<AntLocale>, display_idx: usize, depth: u32, group_key: &str, group_label: &str,
    expanded: bool, child_count: usize, agg_values: &HashMap<String, String>, total_cols_w: f32, band: RowBandMode, sync: Option<&GridScrollSyncHandles>,
) -> El {
    if shared.group_config.display_type == GridGroupDisplayType::AlignedColumns {
        let suffix = &locale_rc.ext::<crate::locale::DesktopLocale>().data_grid.group_count_suffix;
        let show_count = shared.auto_group_column_def.as_ref().and_then(|d| d.show_leaf_count).unwrap_or(true);
        let heading = if show_count { format!("{group_label} ({child_count} {suffix})") } else { group_label.to_owned() };
        return build_aligned_summary_row(cx, shared, palette, theme_rc, display_idx, group_key.to_owned(), Some((group_key.to_owned(), expanded)), depth, heading, agg_values, palette.row_selected_bg, total_cols_w, false, band, sync);
    }
    build_group_row_inner(cx, shared, palette, theme_rc, locale_rc, display_idx, depth, group_key, group_key, group_label, expanded, child_count, agg_values, None, total_cols_w, sync)
}

#[allow(clippy::too_many_arguments)]
pub(in crate::data_grid) fn build_group_footer_row<T: 'static>(
    cx: &UiCtx, shared: &Rc<GridShared<T>>, palette: &GridPalette, theme_rc: &Rc<AntTheme>,
    locale_rc: &Rc<AntLocale>, display_idx: usize, depth: u32, group_key: &str, group_label: &str,
    agg_values: &HashMap<String, String>, total_cols_w: f32, band: RowBandMode, sync: Option<&GridScrollSyncHandles>,
) -> El {
    let prefix = &locale_rc.ext::<crate::locale::DesktopLocale>().data_grid.group_total_prefix;
    build_aligned_summary_row(cx, shared, palette, theme_rc, display_idx, format!("grp-total-{group_key}"), None, depth, format!("{prefix} {group_label}"), agg_values, palette.footer_bg, total_cols_w, true, band, sync)
}

#[allow(clippy::too_many_arguments)]
pub(in crate::data_grid) fn build_grand_total_row<T: 'static>(
    cx: &UiCtx, shared: &Rc<GridShared<T>>, palette: &GridPalette, theme_rc: &Rc<AntTheme>,
    locale_rc: &Rc<AntLocale>, display_idx: usize, agg_values: &HashMap<String, String>, total_cols_w: f32, band: RowBandMode, sync: Option<&GridScrollSyncHandles>,
) -> El {
    let label = locale_rc.ext::<crate::locale::DesktopLocale>().data_grid.grand_total_label.clone();
    build_aligned_summary_row(cx, shared, palette, theme_rc, display_idx, "grand-total".to_owned(), None, 0, label, agg_values, palette.header_bg, total_cols_w, true, band, sync)
}

#[allow(clippy::too_many_arguments)]
fn build_aligned_summary_row<T: 'static>(
    cx: &UiCtx, shared: &Rc<GridShared<T>>, palette: &GridPalette, theme_rc: &Rc<AntTheme>,
    display_idx: usize, row_key_id: String, toggle_group_key: Option<(String, bool)>, depth: u32,
    label_text: String, agg_values: &HashMap<String, String>, bg: Color, total_cols_w: f32,
    is_total: bool, band: RowBandMode, sync: Option<&GridScrollSyncHandles>,
) -> El {
    let (row_h, snap, idle_drag) = (if toggle_group_key.is_some() { shared.group_row_height } else { shared.row_height }, cached_row_render_snap(shared), RangeDragState::default());
    let (cell_ranges, range_drag) = (snap.cell_ranges.as_ref(), snap.range_drag.as_ref().unwrap_or(&idle_drag));
    let editing_snap = snap.editing.as_ref().is_some_and(|(r, _)| *r == display_idx).then(|| {
        shared.store.read_with::<GridStoreState, _>(&shared.scope, &shared.key, |st| st.editing.clone().filter(|e| e.display_row == display_idx)).flatten()
    }).flatten();
    let can_edit_agg = toggle_group_key.is_some() && !matches!(shared.agg_edit_strategy, GridAggEditStrategy::None);
    let agg_cols = (can_edit_agg && !agg_values.is_empty()).then(|| Rc::new(shared.columns.iter().filter(|c| agg_values.contains_key(&c.def.id)).map(|c| c.visual_col).collect::<HashSet<_>>()));
    let is_multi = shared.cell_selection && (cell_ranges.len() > 1 || cell_ranges.iter().any(|&r| !rect_is_single(r)));
    let fill_rect = fill_preview_rect(range_drag);
    let ptr_cfg = BandPointerCfg { display_idx, orig_idx: None, is_disabled: false, is_summary: true, skip_col0: toggle_group_key.is_some(), can_edit_agg, agg_cols, editing_col: editing_snap.as_ref().map(|e| e.visual_col), editing_full_row: false };
    let fill_cells = |cols: &[ResolvedColumn<T>], mut grp: El| {
        for col_res in cols {
            let (vc, cell_key) = (col_res.visual_col, format!("{}-{row_key_id}-{}", shared.key, col_res.def.id));
            let is_active = shared.cell_selection && snap.active_cell == Some((display_idx, vc));
            let in_range = shared.cell_selection && cell_ranges.iter().any(|&r| rect_contains(r, display_idx, vc));
            let mut cell = row().key(cell_key.clone()).w(col_res.width).h(row_h).shrink_by(0.0).px(shared.cell_pad_x).center_y().clip_x().role("gridcell").column_index(vc).a11y_selected(is_active || in_range);
            if shared.cell_borders { cell = cell.border_sides([0.0, 1.0, 0.0, 0.0], palette.border_color); }
            if let Some(frect) = fill_rect {
                let in_frect = rect_contains(frect, display_idx, vc);
                let in_fill_src = range_drag.fill_initial_range.is_some_and(|s| rect_contains(s, display_idx, vc));
                let frect_multi = !rect_is_single(frect);
                if in_frect && !in_fill_src { cell = cell.fill(theme_rc.primary.bg); }
                else if in_frect && frect_multi { cell = cell.fill(theme_rc.primary.base.alpha(0.2)); }
                if in_frect && !frect_multi { cell = cell.border(1.0, palette.cell_active_border); }
            } else {
                if in_range && is_multi { cell = cell.fill(theme_rc.primary.base.alpha(0.2)); }
                if is_active && !is_multi { cell = cell.border(1.0, palette.cell_active_border); }
            }
            cell = if vc == 0 {
                let mut inner = row().w_full().h_full().pl((depth as f32) * 14.0).gap(4.0).center_y();
                if let Some((ref gk, expanded)) = toggle_group_key {
                    let (sh, gk_c) = (Rc::clone(shared), gk.clone());
                    inner = inner.key(format!("{}-grp-lbl-{gk}", shared.key)).cursor(Cursor::Pointer)
                        .on_press(TxHandler::from_erased(move |sa, tx| {
                            let mut now_open = false;
                            sh.update(|st| {
                                if !st.expanded_groups.remove(&gk_c) { st.expanded_groups.insert(gk_c.clone()); now_open = true; }
                                st.cached_projection = None;
                            });
                            if let Some(cb) = &sh.callbacks.on_row_group_opened { cb(sa, &gk_c, now_open, tx); }
                        }))
                        .child(AntIcon::new(if expanded { &CARET_DOWN } else { &RIGHT }).size(10.0).color(theme_rc.primary.base).build(cx));
                }
                let mut font = theme_rc.font_strong(); font.size = shared.font_size_sm;
                cell.child(inner.child(text(label_text.clone()).font(font).color(theme_rc.color_text).truncate().grow(1.0).min_w(0.0)))
            } else if let Some(ref edit) = editing_snap && edit.column_id == col_res.def.id {
                let gk_id = toggle_group_key.as_ref().map_or("grp", |(k, _)| k.as_str());
                let field = build_inline_text_input(cx, format!("{}-grp-edit-{gk_id}-{}", shared.key, col_res.def.id), col_res.def.id.clone(), &edit.draft, theme_rc.font_tabular(shared.font_size_sm), None, false, false)
                    .on_input_key_handler(edit_key_handler(Rc::clone(shared)));
                cell.child(build_inline_chrome(cx, InlineChromeSpec { key: format!("{}-grp-chrome-{gk_id}-{}", shared.key, col_res.def.id), height: (row_h - 6.0).max(20.0), disabled: false, read_only: false, status: edit.error.as_ref().map(|_| ValidateStatus::Error), focused: Some(true) }, field))
            } else {
                cell = match col_res.def.effective_align() { GridAlign::Left => cell.justify_start(), GridAlign::Center => cell.justify_center(), GridAlign::Right => cell.justify_end() };
                let mut font = theme_rc.font_tabular(shared.font_size_sm); if is_total { font.weight = 600.0; }
                cell.child(text(agg_values.get(&col_res.def.id).cloned().unwrap_or_default()).font(font).color(theme_rc.color_text).truncate().min_w(0.0))
            };
            if let Some(frect) = fill_rect {
                if !rect_is_single(frect) {
                    cell = push_range_outlines(cell, shared, &cell_key, &[frect], display_idx, vc, theme_rc.primary.base);
                }
            } else if is_multi {
                cell = push_range_outlines(cell, shared, &cell_key, cell_ranges, display_idx, vc, theme_rc.primary.base);
            }
            grp = grp.child(cell);
        }
        grp
    };
    let r = row().key(format!("{}{}", grid_row_element_key(&shared.key, &row_key_id), band_key_suffix(shared, band))).w_full().h(row_h).shrink_by(0.0).fill(bg)
        .transition(Transition::none()).frame_motion(Anim::INSTANT).role("row").row_index(display_idx)
        .border_sides(if is_total { [1.0, 0.0, 1.0, 0.0] } else { [0.0, 0.0, 1.0, 0.0] }, palette.border_color);
    build_row_bands(r, shared, palette, row_h, Some(bg), BandLayout::Body { band, total_cols_w, sync },
        Some(format!("{}-{row_key_id}-left", shared.key)), Some(format!("{}-{row_key_id}-center", shared.key)), Some(format!("{}-{row_key_id}-right", shared.key)),
        Vec::new(), |c, g| fill_cells(c, g), |c, g| fill_cells(c, g), |c, g| fill_cells(c, g),
        |kind, lead, grp| attach_band_pointer_handlers(grp, shared, kind, lead, &ptr_cfg))
}

#[allow(clippy::too_many_arguments)]
pub(in crate::data_grid) fn build_server_group_row<T: 'static>(
    cx: &UiCtx, shared: &Rc<GridShared<T>>, palette: &GridPalette, theme_rc: &Rc<AntTheme>,
    locale_rc: &Rc<AntLocale>, display_idx: usize, row_key_id: &str, group: &GridInfiniteGroup, expanded: bool, total_cols_w: f32, sync: Option<&GridScrollSyncHandles>,
) -> El {
    build_group_row_inner(cx, shared, palette, theme_rc, locale_rc, display_idx, group.path.len().saturating_sub(1) as u32, &group.key, row_key_id, &group.label, expanded, group.child_count, &group.agg_values, Some(&group.path), total_cols_w, sync)
}

#[allow(clippy::too_many_arguments)]
fn build_group_row_inner<T: 'static>(
    cx: &UiCtx, shared: &Rc<GridShared<T>>, palette: &GridPalette, theme_rc: &Rc<AntTheme>,
    locale_rc: &Rc<AntLocale>, display_idx: usize, depth: u32, group_key: &str, row_key_id: &str,
    group_label: &str, expanded: bool, child_count: usize, agg_values: &HashMap<String, String>,
    server_path: Option<&[String]>, total_cols_w: f32, sync: Option<&GridScrollSyncHandles>,
) -> El {
    let (row_h, is_server) = (shared.group_row_height, server_path.is_some());
    let (sh_click, gk, sp) = (Rc::clone(shared), group_key.to_owned(), server_path.map(<[String]>::to_vec));
    let toggle_group = TxHandler::from_erased(move |sa, tx| {
        let mut now_open = false;
        sh_click.update(|st| {
            if let Some(path) = &sp {
                if st.server_group_keys.len() >= path.len() && st.server_group_keys[..path.len()] == path[..] {
                    st.server_group_keys.truncate(path.len().saturating_sub(1));
                } else { st.server_group_keys = path.clone(); now_open = true; }
            } else if !st.expanded_groups.remove(&gk) { st.expanded_groups.insert(gk.clone()); now_open = true; }
            st.cached_projection = None;
        });
        if let Some(cb) = &sh_click.callbacks.on_row_group_opened { cb(sa, &gk, now_open, tx); }
        if is_server { tx.instant(); }
    });
    let count_suffix = &locale_rc.ext::<crate::locale::DesktopLocale>().data_grid.group_count_suffix;
    let mut label_cell = row().key(format!("{}-grp-lbl-{group_key}", shared.key)).h(row_h).px(10.0 + (depth as f32) * 14.0).gap(6.0).center_y().fill(palette.row_selected_bg).on_press(toggle_group.clone());
    if shared.allow_h && let Some(s) = sync { label_cell = label_cell.live_offset(s.pinned_left_x.smooth(Spring::NONE)); }
    let show_count = shared.auto_group_column_def.as_ref().and_then(|d| d.show_leaf_count).unwrap_or(true);
    let heading = if show_count { format!("{group_label} ({child_count} {count_suffix})") } else { group_label.to_owned() };
    label_cell = label_cell.child(AntIcon::new(if expanded { &CARET_DOWN } else { &RIGHT }).size(11.0).color(theme_rc.primary.base).build(cx))
        .child(text(heading).font(theme_rc.font_strong()).color(theme_rc.color_text));
    for agg in &shared.group_config.aggregations {
        if let Some(val) = agg_values.get(&agg.column_id) {
            let label = shared.columns.iter().find(|c| c.def.id == agg.column_id).and_then(|c| c.def.title.search_text()).unwrap_or(&agg.column_id);
            label_cell = label_cell.child(text(format!("{label}: {val}")).font(theme_rc.font_tabular(shared.font_size_sm)).color(theme_rc.color_text_secondary));
        }
    }
    row().key(grid_row_element_key(&shared.key, row_key_id)).min_w(total_cols_w).w_full().h(row_h).shrink_by(0.0)
        .fill(palette.row_selected_bg).hover_fill(palette.row_selected_hover_bg).hover_group_pointer()
        .transition(Transition::none()).frame_motion(Anim::INSTANT).role("row").row_index(display_idx)
        .border_sides([0.0, 0.0, 1.0, 0.0], palette.border_color).on_press(toggle_group).child(label_cell)
}

pub(in crate::data_grid) fn build_detail_row<T: 'static>(cx: &UiCtx, shared: &Rc<GridShared<T>>, palette: &GridPalette, orig_idx: usize, display_idx: usize, height: f32, total_cols_w: f32) -> El {
    let Some(render) = &shared.detail_render else { return el().h(height).min_w(total_cols_w).w_full() };
    let master_row_id = shared.row_key_at(orig_idx, None).unwrap_or_else(|| orig_idx.to_string());
    let prev_parent = crate::data_grid::handle::push_active_detail_parent(
        &shared.store, shared.scope.clone(), shared.key.clone(), master_row_id,
    );
    let content = shared.rows.with_row(orig_idx, |item| render(item, orig_idx, cx)).unwrap_or_else(el);
    crate::data_grid::handle::restore_active_detail_parent(&shared.store, prev_parent);
    let mut out = row().key(format!("{}detail-{display_idx}", grid_row_key_prefix(&shared.key))).min_w(total_cols_w).w_full().h(height).shrink_by(0.0)
        .fill(palette.row_striped_bg).border_sides([0.0, 0.0, 1.0, 0.0], palette.border_color).child(content);
    for ov in cx.drain_overlay_elements() { out = out.portal(shared.overlay_target.clone(), ov); }
    out
}
