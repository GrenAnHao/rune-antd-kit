//! Virtual row and cell rendering: data rows, spanning cells, band-level pointer delegation,
//! system columns, visual cells, and inline cell editors.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use rune::{
    Align, Anim, Beat, Color, Cursor, Drag, DragHandler, Easing, El, Phase, PointerHandler,
    Sequence, Spring, TextStyle, Transition, Tx, TxHandler, el, row, text,
};
use antd_primitives::context::UiCtx;
use antd_primitives::icons::{AntIcon, CARET_DOWN, MINUS, PLUS, RIGHT};
use antd_tokens::locale::AntLocale;
use antd_tokens::theme::AntTheme;
use antd_tokens::types::alpha_over;
use crate::data_grid::formula::dag::A1Coord;
use crate::data_grid::interact::editing::{
    build_inline_cell_editor, handle_cell_click, handle_cell_range_drag, handle_fill_drag, start_edit_cell,
};
use crate::data_grid::interact::fill_series::fill_preview_rect;
use crate::data_grid::interact::range_selection::perform_fill;
use crate::data_grid::interact::ranges::{rect_contains, rect_is_single};
use crate::data_grid::model::row_heights::row_height_at;
use crate::data_grid::model::row_model::DisplayRowRef;
use crate::data_grid::state::RangeDragState;
use crate::data_grid::types::{GridCellClickEvent, GridRowClickEvent, RowBandMode, RowRenderSnap};
use crate::data_grid::view::cell_rows::{
    build_detail_row, build_grand_total_row, build_group_footer_row, build_group_row, build_server_group_row,
};
use crate::data_grid::view::system_cells::{build_drag_handle_cell, build_row_checkbox_cell};
use crate::data_grid::view::virtual_body::{GridScrollSyncHandles, RowFonts, wrap_center_strip};
use crate::data_grid::view::visual_cells::render_visual_cell;
use crate::data_grid::{
    DataGridPart, GridAlign, GridPalette, GridShared, GridStoreState, ResolvedColumn,
    grid_cell_key, grid_cell_pair_key, grid_row_element_key, normalized_cell_range,
};

#[derive(Clone, Copy)]
pub(in crate::data_grid) enum RowGroupKind { Left, Center, Right }

pub(in crate::data_grid) enum BandLayout<'a> {
    Body { band: RowBandMode, total_cols_w: f32, sync: Option<&'a GridScrollSyncHandles> },
    PinnedStrip { sync: &'a GridScrollSyncHandles, center_w: f32, clip_key: &'a str },
}

#[derive(Clone)]
pub(in crate::data_grid) struct BandPointerCfg {
    pub display_idx: usize,
    pub orig_idx: Option<usize>,
    pub is_disabled: bool,
    pub is_summary: bool,
    pub skip_col0: bool,
    pub can_edit_agg: bool,
    pub agg_cols: Option<Rc<HashSet<usize>>>,
    pub editing_col: Option<usize>,
    pub editing_full_row: bool,
}

pub(in crate::data_grid) struct RowCellCtx<'a, T: 'static> {
    pub(in crate::data_grid) cx: &'a UiCtx,
    pub(in crate::data_grid) shared: &'a Rc<GridShared<T>>,
    pub(in crate::data_grid) palette: &'a GridPalette,
    pub(in crate::data_grid) font_base: &'a TextStyle,
    pub(in crate::data_grid) font_base_bold: &'a TextStyle,
    pub(in crate::data_grid) font_tabular: &'a TextStyle,
    pub(in crate::data_grid) font_tabular_bold: &'a TextStyle,
    pub(in crate::data_grid) font_tabular_sm: &'a TextStyle,
    pub(in crate::data_grid) row_cx: Option<&'a UiCtx>,
    pub(in crate::data_grid) row_item: &'a T,
    pub(in crate::data_grid) row_id: &'a str,
    pub(in crate::data_grid) display_idx: usize,
    pub(in crate::data_grid) orig_idx: usize,
    pub(in crate::data_grid) active_cell: Option<(usize, usize)>,
    pub(in crate::data_grid) cell_ranges: &'a [((usize, usize), (usize, usize))],
    pub(in crate::data_grid) is_disabled: bool,
    pub(in crate::data_grid) row_style_fg: Option<Color>,
    pub(in crate::data_grid) row_style_bold: Option<bool>,
    pub(in crate::data_grid) is_editing: bool,
    pub(in crate::data_grid) editing_col: Option<&'a str>,
    pub(in crate::data_grid) grid_editing: bool,
    pub(in crate::data_grid) range_drag: &'a RangeDragState,
    pub(in crate::data_grid) menu_open: bool,
    pub(in crate::data_grid) active_formula_refs: &'a [(A1Coord, A1Coord)],
    pub(in crate::data_grid) row_selected: bool,
    pub(in crate::data_grid) batch_non_empty: bool,
    pub(in crate::data_grid) copy_flash_active: bool,
    pub(in crate::data_grid) col0_text: RefCell<Option<String>>,
    pub(in crate::data_grid) row_h: f32,
    pub(in crate::data_grid) depth: u32,
    pub(in crate::data_grid) has_children: bool,
    pub(in crate::data_grid) expanded: bool,
}

pub(in crate::data_grid) fn band_key_suffix<T>(shared: &GridShared<T>, band: RowBandMode) -> &'static str {
    match band {
        RowBandMode::Left if !shared.center_columns().is_empty() => "-L",
        RowBandMode::Right if !shared.center_columns().is_empty() || shared.sys_w > 0.0 || !shared.left_columns().is_empty() => "-R",
        _ => "",
    }
}

pub(in crate::data_grid) fn effective_cell_text<T: 'static>(
    shared: &GridShared<T>, col: &ResolvedColumn<T>, row_item: &T, orig_idx: usize, batch_non_empty: bool,
) -> (String, bool) {
    let pending = batch_non_empty.then(|| {
        shared.batch_edits.borrow().get(&orig_idx).and_then(|cols| cols.get(&col.def.id)).map(|e| e.text.clone())
    }).flatten();
    if let Some(res) = shared.formula_eval.as_ref().and_then(|m| m.get(&(orig_idx, col.def.id.clone()))) {
        return match res { Ok(val) => (val.as_text(), false), Err(err) => (err.as_str().to_owned(), true) };
    }
    (pending.unwrap_or_else(|| col.def.extract_display_text(row_item, orig_idx)), false)
}

pub(in crate::data_grid) fn cached_row_render_snap<T: 'static>(shared: &GridShared<T>) -> Rc<RowRenderSnap> {
    let rev = shared.store.scope_revision(&shared.scope);
    if let Some((cached_rev, snap)) = shared.row_render_snap.borrow().as_ref() && *cached_rev == rev {
        return Rc::clone(snap);
    }
    let snap = shared.store.read_with::<GridStoreState, _>(&shared.scope, &shared.key, |st| RowRenderSnap {
        selected_ids: (shared.selectable && !st.row_selection.is_empty()).then(|| st.row_selection.selected_ids_rc()),
        active_cell: st.active_cell,
        cell_ranges: if shared.cell_selection && (st.cell_range.is_some() || !st.cell_ranges.is_empty()) {
            Rc::from(st.normalized_cell_ranges())
        } else { Rc::from([]) },
        editing: st.editing.as_ref().map(|e| (e.display_row, Rc::from(e.column_id.as_str()))),
        row_edit_row: st.row_editing.as_ref().map(|r| r.display_row),
        range_drag: st.range_drag.active.then(|| st.range_drag.clone()),
        menu_open: st.open_context_menu.is_some() || st.open_column_menu.is_some(),
        active_formula_refs: if st.active_formula_refs.is_empty() { Rc::from([]) } else { Rc::from(st.active_formula_refs.as_slice()) },
    }).unwrap_or_else(|| RowRenderSnap {
        selected_ids: None, active_cell: None, cell_ranges: Rc::from([]), editing: None,
        row_edit_row: None, range_drag: None, menu_open: false, active_formula_refs: Rc::from([]),
    });
    let rc = Rc::new(snap);
    *shared.row_render_snap.borrow_mut() = Some((rev, Rc::clone(&rc)));
    rc
}

#[allow(clippy::too_many_arguments)]
pub(in crate::data_grid) fn build_row_bands<T: 'static>(
    mut row_el: El, shared: &Rc<GridShared<T>>, palette: &GridPalette, row_h: f32,
    pinned_bg: Option<Color>, layout: BandLayout<'_>,
    left_key: Option<String>, center_key: Option<String>, right_key: Option<String>,
    left_sys: Vec<El>,
    mut fill_left: impl FnMut(&[ResolvedColumn<T>], El) -> El,
    mut fill_center: impl FnMut(&[ResolvedColumn<T>], El) -> El,
    mut fill_right: impl FnMut(&[ResolvedColumn<T>], El) -> El,
    mut wrap_band: impl FnMut(RowGroupKind, f32, El) -> El,
) -> El {
    let (inc_l, inc_c, inc_r, pin_sync, pinned_strip) = match layout {
        BandLayout::Body { band, total_cols_w, sync } => {
            if matches!(band, RowBandMode::Full | RowBandMode::Center) { row_el = row_el.min_w(total_cols_w); }
            (matches!(band, RowBandMode::Full | RowBandMode::Left),
             matches!(band, RowBandMode::Full | RowBandMode::Center),
             matches!(band, RowBandMode::Full | RowBandMode::Right),
             (band == RowBandMode::Full && shared.allow_h).then_some(sync).flatten(), None)
        }
        BandLayout::PinnedStrip { sync, center_w, clip_key } => (true, true, true, None, Some((sync, center_w, clip_key))),
    };
    let (sys_w, left_cols, right_cols) = (shared.sys_w, shared.left_columns(), shared.right_columns());
    let has_left = inc_l && (sys_w > 0.0 || !left_cols.is_empty());
    let has_right = inc_r && !right_cols.is_empty();
    let left_el = has_left.then(|| {
        let mut grp = row().h(row_h).shrink_by(0.0).border_sides([0.0, 1.0, 0.0, 0.0], palette.border_color);
        if let Some(k) = left_key { grp = grp.key(k); }
        if let Some(bg) = pinned_bg { grp = grp.fill(bg); }
        if sys_w > 0.0 {
            if left_sys.is_empty() { grp = grp.child(el().w(sys_w).h(row_h).shrink_by(0.0)); }
            else { for s in left_sys { grp = grp.child(s); } }
        }
        wrap_band(RowGroupKind::Left, sys_w, fill_left(left_cols, grp))
    });
    let left_overlay = if pin_sync.is_some() {
        if has_left { row_el = row_el.child(el().w(shared.left_pinned_width).h(row_h).shrink_by(0.0)); }
        left_el
    } else {
        if let Some(l) = left_el { row_el = row_el.child(l); }
        None
    };
    let center_cols = shared.visible_center_columns();
    let has_center = !center_cols.is_empty() || (shared.virtual_columns && !shared.center_columns().is_empty());
    let center_lead = if shared.virtual_columns { shared.center_lead_w } else { 0.0 };
    if inc_c && (has_center || pinned_strip.is_some()) {
        let mut grp = row().h(row_h).shrink_by(0.0);
        if let Some(k) = center_key { grp = grp.key(k); }
        if has_center && center_lead > 0.0 { grp = grp.child(el().w(center_lead).h(row_h).shrink_by(0.0)); }
        if has_center { grp = fill_center(center_cols, grp); }
        if has_center && shared.virtual_columns && shared.center_trail_w > 0.0 {
            grp = grp.child(el().w(shared.center_trail_w).h(row_h).shrink_by(0.0));
        }
        if has_center { grp = wrap_band(RowGroupKind::Center, center_lead, grp); }
        row_el = row_el.child(match pinned_strip {
            Some((sync, center_w, clip_key)) => wrap_center_strip(shared.allow_h, sync, center_w, row_h, grp, clip_key.to_owned()),
            None => grp,
        });
    }
    if inc_c && pinned_strip.is_none() { row_el = row_el.child(el().grow(1.0).min_w(0.0).h(row_h)); }
    let right_el = has_right.then(|| {
        let mut grp = row().h(row_h).shrink_by(0.0).border_sides([1.0, 0.0, 0.0, 0.0], palette.border_color);
        if let Some(k) = right_key { grp = grp.key(k); }
        if let Some(bg) = pinned_bg { grp = grp.fill(bg); }
        wrap_band(RowGroupKind::Right, 0.0, fill_right(right_cols, grp))
    });
    if let Some(sync) = pin_sync {
        if has_right { row_el = row_el.child(el().w(shared.right_pinned_width).h(row_h).shrink_by(0.0)); }
        if let Some(l) = left_overlay { row_el = row_el.child(l.pin(Some(0.0), Some(0.0), None, Some(0.0)).live_offset(sync.pinned_left_x.smooth(Spring::NONE))); }
        if let Some(r) = right_el { row_el = row_el.child(r.pin(None, Some(0.0), Some(0.0), Some(0.0)).live_offset(sync.pinned_right_x.smooth(Spring::NONE))); }
    } else if let Some(r) = right_el {
        row_el = row_el.child(r);
    }
    row_el
}

#[allow(clippy::too_many_arguments)]
pub(in crate::data_grid) fn build_virtual_row<T: 'static>(
    base_cx: &UiCtx, shared: &Rc<GridShared<T>>, palette: &GridPalette,
    theme_rc: &Rc<AntTheme>, locale_rc: &Rc<AntLocale>, fonts: &RowFonts,
    display_idx: usize, total_cols_w: f32, band: RowBandMode, sync: &GridScrollSyncHandles,
) -> El {
    let Some(node) = shared.display.node_at(display_idx) else { return el().h(shared.row_height).w_full(); };
    if let Some(lookup) = &shared.infinite_group_lookup && let Some(group) = lookup(display_idx) {
        let expanded = shared.store.read_with::<GridStoreState, _>(&shared.scope, &shared.key, |st| {
            st.server_group_keys.len() >= group.path.len() && st.server_group_keys[..group.path.len()] == group.path[..]
        }).unwrap_or(false);
        let row_key_id = shared.row_key_at(display_idx, None).unwrap_or_else(|| format!("i{display_idx}"));
        let rendered = build_server_group_row(base_cx, shared, palette, theme_rc, locale_rc, display_idx, &row_key_id, &group, expanded, total_cols_w, Some(sync));
        return shared.parts.apply_part(DataGridPart::Row, rendered, theme_rc);
    }
    let rendered = match node {
        DisplayRowRef::Group(g) => build_group_row(base_cx, shared, palette, theme_rc, locale_rc, display_idx, g.depth, &g.group_key, &g.group_label, g.expanded, g.child_count, &g.agg_values, total_cols_w, band, Some(sync)),
        DisplayRowRef::GroupFooter(f) => build_group_footer_row(base_cx, shared, palette, theme_rc, locale_rc, display_idx, f.depth, &f.group_key, &f.group_label, &f.agg_values, total_cols_w, band, Some(sync)),
        DisplayRowRef::GrandTotal(agg) => build_grand_total_row(base_cx, shared, palette, theme_rc, locale_rc, display_idx, agg, total_cols_w, band, Some(sync)),
        DisplayRowRef::Detail { orig_idx, height } => build_detail_row(base_cx, shared, palette, orig_idx, display_idx, height, total_cols_w),
        DisplayRowRef::Data { orig_idx, depth, has_children, expanded, .. } => build_data_row(base_cx, shared, palette, fonts, display_idx, orig_idx, depth, has_children, expanded, total_cols_w, band, sync),
        DisplayRowRef::FullWidth { orig_idx } => {
            let row_h = row_height_at(shared, display_idx);
            match &shared.full_width_render {
                Some(render) => shared.rows.with_row(orig_idx, |item| {
                    let cell_cx = base_cx.with_scope(&format!("fw-{orig_idx}"));
                    row().key(format!("{}-fw-{orig_idx}", shared.key)).w(total_cols_w).h(row_h).shrink_by(0.0)
                        .fill(palette.row_bg).border_sides([0.0, 0.0, 1.0, 0.0], palette.border_color)
                        .child(render(item, orig_idx, &cell_cx))
                }).unwrap_or_else(|| el().w(total_cols_w).h(row_h)),
                None => el().key(format!("{}-fw-{display_idx}", shared.key)).w(total_cols_w).h(row_h),
            }
        }
    };
    shared.parts.apply_part(DataGridPart::Row, rendered, theme_rc)
}

fn group_columns<T>(shared: &GridShared<T>, kind: RowGroupKind) -> &[ResolvedColumn<T>] {
    match kind { RowGroupKind::Left => shared.left_columns(), RowGroupKind::Center => shared.visible_center_columns(), RowGroupKind::Right => shared.right_columns() }
}

fn resolve_col_at_x_spanned<'a, T: 'static>(
    shared: &GridShared<T>, cols: &'a [ResolvedColumn<T>], lead_offset: f32, local_x: f32, orig_idx: Option<usize>,
) -> Option<(usize, &'a ResolvedColumn<T>, f32)> {
    if local_x < lead_offset { return None; }
    let has_span = orig_idx.is_some() && cols.iter().any(|c| c.def.col_span_fn.is_some());
    let (mut x, mut i) = (lead_offset, 0usize);
    while i < cols.len() {
        let col = &cols[i];
        let span = if has_span && let Some(oi) = orig_idx && col.def.col_span_fn.is_some() {
            shared.rows.with_row(oi, |item| compute_partition_col_span(col, item, oi, cols.len() - i)).unwrap_or(1)
        } else { 1 };
        let w = if span > 1 { cols[i..i + span].iter().map(|c| c.width).sum() } else { col.width };
        if local_x < x + w { return Some((col.visual_col, col, local_x - x)); }
        x += w; i += span;
    }
    None
}

pub(in crate::data_grid) fn attach_band_pointer_handlers<T: 'static>(
    mut group: El, shared: &Rc<GridShared<T>>, kind: RowGroupKind, lead_offset: f32, cfg: &BandPointerCfg,
) -> El {
    let has_click_cb = shared.callbacks.on_cell_click.is_some()
        || shared.callbacks.on_row_click.is_some()
        || shared.callbacks.on_cell_double_click.is_some()
        || shared.callbacks.on_row_double_click.is_some();
    if cfg.is_disabled || !(shared.selectable || shared.cell_selection || has_click_cb) { return group; }
    let (sh_ptr, cfg_ptr) = (Rc::clone(shared), cfg.clone());
    group = group.cursor(Cursor::Pointer).on_drag_handler(DragHandler::from_erased(move |mut sa, d: &mut Drag, tx: &mut Tx| match d.phase {
        Phase::Down => {
            let Some((col_idx, _, cell_local_x)) = resolve_col_at_x_spanned(&sh_ptr, group_columns(&sh_ptr, kind), lead_offset, d.start_x, cfg_ptr.orig_idx) else {
                d.set_data_rect([-1.0, 0.0, 0.0, 0.0]); return;
            };
            if cfg_ptr.skip_col0 && col_idx == 0 { d.set_data_rect([-1.0, 0.0, 0.0, 0.0]); return; }
            let can_drag = sh_ptr.cell_selection && !(cfg_ptr.editing_full_row || cfg_ptr.editing_col == Some(col_idx));
            d.set_data_rect([col_idx as f32, cell_local_x, d.start_y, if can_drag { 1.0 } else { 0.0 }]);
            if can_drag { handle_cell_range_drag(&sh_ptr, cfg_ptr.display_idx, col_idx, cell_local_x, d.start_y, d, tx); } else { tx.live_only(); }
        }
        Phase::Move => {
            if d.data_rect[0] >= 0.0 && d.data_rect[3] >= 0.5 {
                handle_cell_range_drag(&sh_ptr, cfg_ptr.display_idx, d.data_rect[0] as usize, d.data_rect[1], d.data_rect[2], d, tx);
            }
        }
        Phase::Up => {
            if d.data_rect[0] < 0.0 { return; }
            let (col_idx, can_drag) = (d.data_rect[0] as usize, d.data_rect[3] > 0.5);
            let was_moved = can_drag && sh_ptr.store.read_with::<GridStoreState, _>(&sh_ptr.scope, &sh_ptr.key, |st| st.range_drag.moved).unwrap_or(false);
            if can_drag { handle_cell_range_drag(&sh_ptr, cfg_ptr.display_idx, col_idx, d.data_rect[1], d.data_rect[2], d, tx); }
            let inside = d.x >= 0.0 && d.x <= d.w && d.y >= 0.0 && d.y <= d.h;
            if !d.cancelled() && !was_moved && d.dx.abs() < 4.0 && d.dy.abs() < 4.0 && inside {
                let mods = d.press_mods();
                if sh_ptr.selectable || sh_ptr.cell_selection {
                    handle_cell_click(&sh_ptr, cfg_ptr.display_idx, col_idx, mods, sa.reborrow(), tx);
                }
                let col_res_opt = sh_ptr.columns.iter().find(|c| c.visual_col == col_idx);
                let col_id_ev = col_res_opt.map(|c| c.def.id.clone()).unwrap_or_default();
                let row_id_ev = cfg_ptr.orig_idx.and_then(|oi| sh_ptr.row_key_at(oi, None)).unwrap_or_default();
                if sh_ptr.callbacks.on_cell_click.is_some() || sh_ptr.callbacks.on_cell_double_click.is_some() {
                    let value = match (cfg_ptr.orig_idx, col_res_opt) {
                        (Some(oi), Some(c)) => sh_ptr.rows.with_row(oi, |it| c.def.extract_text(it, oi)).unwrap_or_default(),
                        _ => String::new(),
                    };
                    let cev = GridCellClickEvent {
                        orig_idx: cfg_ptr.orig_idx,
                        display_row: cfg_ptr.display_idx,
                        row_id: row_id_ev.clone(),
                        column_id: col_id_ev.clone(),
                        visual_col: col_idx,
                        value,
                        mods,
                        clicks: d.clicks as u8,
                    };
                    if let Some(cb) = &sh_ptr.callbacks.on_cell_click { cb(sa.reborrow(), &cev, tx); }
                    if d.clicks == 2 && let Some(cb) = &sh_ptr.callbacks.on_cell_double_click { cb(sa.reborrow(), &cev, tx); }
                }
                if sh_ptr.callbacks.on_row_click.is_some() || sh_ptr.callbacks.on_row_double_click.is_some() {
                    let rev = GridRowClickEvent {
                        orig_idx: cfg_ptr.orig_idx,
                        display_row: cfg_ptr.display_idx,
                        row_id: row_id_ev,
                        is_group: cfg_ptr.is_summary,
                        mods,
                        clicks: d.clicks as u8,
                    };
                    if let Some(cb) = &sh_ptr.callbacks.on_row_click { cb(sa.reborrow(), &rev, tx); }
                    if d.clicks == 2 && let Some(cb) = &sh_ptr.callbacks.on_row_double_click { cb(sa.reborrow(), &rev, tx); }
                }
                if d.clicks == 2 {
                    let ok = if cfg_ptr.is_summary {
                        cfg_ptr.can_edit_agg && cfg_ptr.agg_cols.as_deref().is_some_and(|cols| cols.contains(&col_idx))
                    } else {
                        col_res_opt.is_some_and(|c| c.def.is_editable())
                            && crate::data_grid::interact::excel_keys::consume_double_click_edit(&sh_ptr)
                    };
                    if ok { start_edit_cell(&sh_ptr, cfg_ptr.display_idx, col_idx, None, sa, tx); }
                }
            }
        }
    }));
    if !cfg.is_summary && shared.builtin_context_menu {
        let (sh_ctx, display_idx, orig_idx) = (Rc::clone(shared), cfg.display_idx, cfg.orig_idx);
        group = group.on_secondary_press_local_handler(PointerHandler::from_erased(move |_, ev, _| {
            let Some((col_idx, col_res, _)) = resolve_col_at_x_spanned(&sh_ctx, group_columns(&sh_ctx, kind), lead_offset, ev.x, orig_idx) else { return };
            let (cid_ctx, win) = (col_res.def.id.clone(), ev.window());
            sh_ctx.update(|st| {
                st.context_cell = Some((display_idx, col_idx));
                st.open_context_menu = Some((display_idx, col_idx, cid_ctx.clone(), win.x, win.y));
                if sh_ctx.cell_selection {
                    if !st.cell_in_any_range(display_idx, col_idx) && !sh_ctx.is_display_row_disabled(display_idx) {
                        st.active_cell = Some((display_idx, col_idx));
                        st.set_single_cell_range((display_idx, col_idx), (display_idx, col_idx));
                    }
                } else if sh_ctx.selectable && !sh_ctx.is_display_row_disabled(display_idx)
                    && let Some(row_id) = sh_ctx.display_row_id(display_idx) && !st.row_selection.is_selected(&row_id)
                {
                    st.row_selection.select_only(row_id);
                }
            });
        }));
    }
    group
}

fn cell_overlay_box(key: String, fill: Option<Color>, border: Option<Color>) -> El {
    let mut o = el().key(key).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).inert();
    if let Some(c) = fill { o = o.fill(c); }
    if let Some(b) = border { o = o.border(1.0, b); }
    o
}

pub(in crate::data_grid) fn push_range_outlines<T: 'static>(
    mut cell: El, shared: &GridShared<T>, cell_key: &str,
    cell_ranges: &[((usize, usize), (usize, usize))], display_idx: usize, visual_col: usize, border_color: Color,
) -> El {
    let mut slot = 0usize;
    for &rect in cell_ranges {
        if !rect_contains(rect, display_idx, visual_col) { continue; }
        let key = if slot == 0 { format!("{cell_key}-range-outline") } else { format!("{cell_key}-range-outline-{slot}") };
        cell = cell.child(el().key(key).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .border_sides(shared.range_outline_sides(rect, display_idx, visual_col), border_color)
            .transition(Transition::none()).inert());
        slot += 1;
    }
    cell
}

#[allow(clippy::too_many_arguments)]
fn build_data_row<T: 'static>(
    cx: &UiCtx, shared: &Rc<GridShared<T>>, palette: &GridPalette, fonts: &RowFonts,
    display_idx: usize, orig_idx: usize, depth: u32, has_children: bool, expanded: bool,
    total_cols_w: f32, band: RowBandMode, sync: &GridScrollSyncHandles,
) -> El {
    let idle_drag = RangeDragState::default();
    let snap = cached_row_render_snap(shared);
    let range_drag = snap.range_drag.as_ref().unwrap_or(&idle_drag);
    let is_editing = snap.editing.is_some() || snap.row_edit_row.is_some();
    let editing_row = snap.row_edit_row.or_else(|| snap.editing.as_ref().map(|(r, _)| *r));
    let editing_col_id = (snap.row_edit_row.is_none()).then(|| snap.editing.as_ref().map(|(_, c)| c.as_ref())).flatten();
    let editing_this_row = is_editing && editing_row == Some(display_idx);
    let editing_visual_col = if editing_this_row && let Some(cid) = editing_col_id {
        shared.columns.iter().find(|c| c.def.id == cid).map(|c| c.visual_col)
    } else { None };
    let (batch_non_empty, copy_flash_active, suffix) =
        (!shared.batch_edits.borrow().is_empty(), shared.copy_flash.borrow().is_active(), band_key_suffix(shared, band));

    shared.rows.with_row(orig_idx, |row_item| {
        let row_id = shared.row_key_at(orig_idx, Some(row_item)).unwrap_or_default();
        let is_selected = snap.selected_ids.as_deref().is_some_and(|ids| ids.contains(&row_id));
        let is_disabled = shared.is_row_disabled.as_ref().is_some_and(|pred| pred(row_item, orig_idx));
        let row_style = shared.row_style.as_ref().and_then(|f| f(row_item, orig_idx));
        let base_bg = if is_disabled { palette.row_disabled_bg } else if is_selected { palette.row_selected_bg }
            else if shared.striped && display_idx % 2 == 1 { palette.row_striped_bg } else { palette.row_bg };
        let eff_bg = row_style.and_then(|s| s.bg).unwrap_or(base_bg);
        let pinned_bg = if eff_bg.a < 0.999 { alpha_over(eff_bg, palette.row_bg) } else { eff_bg };
        let hover_bg = if is_disabled { eff_bg } else if is_selected { palette.row_selected_hover_bg } else { palette.row_hover_bg };
        let row_h = if shared.row_height_fn.is_some() || shared.has_auto_height_cols { row_height_at(shared, display_idx) } else { shared.row_height };
        let row_cx = shared.has_render_cols.then(|| cx.with_scope(&format!("row-{row_id}")));
        let (row_label, col0_text) = match shared.columns.first() {
            None => (String::new(), None),
            Some(c0) if c0.def.render.is_some() && !c0.def.enable_cell_change_flash => (row_id.clone(), None),
            Some(c0) => { let t = c0.def.extract_text(row_item, orig_idx); (t.clone(), Some(t)) }
        };
        let mut row_el = row().key(format!("{}{suffix}", grid_row_element_key(&shared.key, &row_id)))
            .w_full().h(row_h).shrink_by(0.0).fill(eff_bg).transition(Transition::none()).frame_motion(Anim::INSTANT)
            .hover_group_pointer().role("row").label(row_label).row_index(display_idx).a11y_selected(is_selected).disabled(is_disabled);
        if !is_disabled { row_el = row_el.hover_fill(hover_bg); }
        if shared.bordered { row_el = row_el.border_sides([0.0, 0.0, 1.0, 0.0], palette.border_color); }

        let ctx = RowCellCtx {
            cx, shared, palette, font_base: &fonts.base, font_base_bold: &fonts.base_bold,
            font_tabular: &fonts.tabular, font_tabular_bold: &fonts.tabular_bold, font_tabular_sm: &fonts.tabular_sm,
            row_cx: row_cx.as_ref(), row_item, row_id: &row_id, display_idx, orig_idx,
            active_cell: snap.active_cell, cell_ranges: snap.cell_ranges.as_ref(), is_disabled,
            row_style_fg: row_style.and_then(|s| s.fg), row_style_bold: row_style.and_then(|s| s.bold),
            is_editing: editing_this_row, editing_col: editing_col_id, grid_editing: is_editing, range_drag,
            menu_open: snap.menu_open, active_formula_refs: snap.active_formula_refs.as_ref(),
            row_selected: is_selected, batch_non_empty, copy_flash_active,
            col0_text: RefCell::new(col0_text), row_h, depth, has_children, expanded,
        };
        let sortable_item = shared.row_dnd.as_ref().map(|(_, sc)| sc.item(&orig_idx.to_string()));
        let mut left_sys = Vec::new();
        if shared.sys_w > 0.0 {
            if shared.draggable_rows {
                let handle = build_drag_handle_cell(cx, shared, display_idx, row_h, pinned_bg, palette);
                left_sys.push(match &sortable_item { Some(it) => it.attach_handle(handle), None => handle });
            }
            if shared.show_checkbox_col { left_sys.push(build_row_checkbox_cell(cx, shared, display_idx, is_selected, is_disabled, row_h)); }
            if shared.show_row_numbers {
                let mut rn = row().key(format!("{}-rn-{row_id}", shared.key)).w(46.0).h(row_h).shrink_by(0.0).center().fill(pinned_bg)
                    .child(text(format!("{}", shared.pagination_data_offset + shared.display.data_row_ordinal(display_idx) + 1)).font(fonts.tabular_sm.clone()).color(cx.theme().color_text_tertiary));
                if shared.selectable && !is_disabled {
                    let (sh_rn, rid_rn) = (Rc::clone(shared), row_id.clone());
                    rn = rn.cursor(Cursor::Pointer).on_press(TxHandler::from_erased(move |sa, tx| {
                        let mods = tx.mods();
                        let ordered = if mods.shift { sh_rn.ordered_visible_row_ids() } else { Vec::new() };
                        let disabled = if mods.shift { sh_rn.disabled_row_ids() } else { HashSet::new() };
                        let mut changed = false;
                        let next_st = sh_rn.update_clone(|st| {
                            changed = st.row_selection.click(&rid_rn, mods.ctrl || mods.cmd, mods.shift, &ordered, &disabled);
                        });
                        if changed && let Some(cb) = &sh_rn.callbacks.on_selection_change {
                            cb(sa, &sh_rn.resolve_selection_snapshot(&next_st), tx);
                        }
                        tx.instant();
                    }));
                }
                left_sys.push(rn);
            }
        }
        let ptr_cfg = BandPointerCfg {
            display_idx, orig_idx: Some(orig_idx), is_disabled, is_summary: false, skip_col0: false,
            can_edit_agg: false, agg_cols: None, editing_col: editing_visual_col,
            editing_full_row: editing_this_row && editing_col_id.is_none(),
        };
        let fill_spanned = |cols: &[ResolvedColumn<T>], mut grp: El| {
            let mut i = 0usize;
            while i < cols.len() {
                let c = &cols[i];
                let span = compute_partition_col_span(c, row_item, orig_idx, cols.len() - i);
                let w_override = (span > 1).then(|| cols[i..i + span].iter().map(|s| s.width).sum());
                grp = grp.child(build_body_cell(&ctx, c, w_override));
                i += span;
            }
            grp
        };
        row_el = build_row_bands(
            row_el, shared, palette, row_h, Some(pinned_bg), BandLayout::Body { band, total_cols_w, sync: Some(sync) },
            Some(format!("{}-r-{row_id}-left", shared.key)),
            Some(format!("{}-r-{row_id}-center", shared.key)),
            Some(format!("{}-r-{row_id}-right", shared.key)),
            left_sys, |c, g| fill_spanned(c, g), |c, g| fill_spanned(c, g), |c, g| fill_spanned(c, g),
            |kind, lead, grp| attach_band_pointer_handlers(grp, shared, kind, lead, &ptr_cfg),
        );
        match &sortable_item { Some(it) => it.attach_droppable(row_el), None => row_el }
    }).unwrap_or_else(|| el().h(shared.row_height).w_full())
}

fn compute_partition_col_span<T: 'static>(col_res: &ResolvedColumn<T>, row_item: &T, orig_idx: usize, remaining: usize) -> usize {
    col_res.def.col_span_fn.as_ref().map_or(1, |f| f(row_item, orig_idx).max(1).min(remaining.max(1)))
}

fn is_row_span_continuation<T: 'static>(shared: &GridShared<T>, col_res: &ResolvedColumn<T>, display_idx: usize, row_item: &T, orig_idx: usize) -> bool {
    if display_idx == 0 { return false; }
    if col_res.def.auto_merge_row_span {
        let cur_key = col_res.def.extract_key(row_item, orig_idx);
        if !cur_key.is_empty() && let Some(prev_orig) = shared.display.data_orig_index(display_idx - 1)
            && shared.rows.with_row(prev_orig, |p| col_res.def.extract_key(p, prev_orig)) == Some(cur_key)
        {
            return true;
        }
    }
    if let Some(span_fn) = &col_res.def.row_span_fn {
        for d in 1..=display_idx.min(128) {
            let Some(p_orig) = shared.display.data_orig_index(display_idx - d) else { break };
            if shared.rows.with_row(p_orig, |p| span_fn(p, p_orig)).unwrap_or(1) > d { return true; }
        }
    }
    false
}

fn build_body_cell<T: 'static>(ctx: &RowCellCtx<'_, T>, col_res: &ResolvedColumn<T>, width_override: Option<f32>) -> El {
    let (cx, theme, shared, palette, visual_col, cell_w) = (ctx.cx, ctx.cx.theme(), ctx.shared, ctx.palette, col_res.visual_col, width_override.unwrap_or(col_res.width));
    let cell_key = grid_cell_key(&shared.key, ctx.row_id, &col_res.def.id);
    if (col_res.def.auto_merge_row_span || col_res.def.row_span_fn.is_some())
        && is_row_span_continuation(shared, col_res, ctx.display_idx, ctx.row_item, ctx.orig_idx)
    {
        let blank = el().key(cell_key).w(cell_w).h(ctx.row_h).shrink_by(0.0);
        return if shared.cell_borders { blank.border_sides([0.0, 1.0, 0.0, 0.0], palette.border_color) } else { blank };
    }
    let is_active = shared.cell_selection && ctx.active_cell == Some((ctx.display_idx, visual_col));
    let has_ranges = shared.cell_selection && !ctx.cell_ranges.is_empty();
    let in_range = has_ranges && ctx.cell_ranges.iter().any(|&r| rect_contains(r, ctx.display_idx, visual_col));
    let is_range_end = has_ranges && ctx.cell_ranges.len() == 1 && ctx.cell_ranges[0].1 == (ctx.display_idx, visual_col);
    let is_multi = has_ranges && (ctx.cell_ranges.len() > 1 || ctx.cell_ranges.iter().any(|&r| !rect_is_single(r)));
    let editing_this = ctx.is_editing && ctx.editing_col.map_or_else(|| col_res.def.is_editable(), |cid| cid == col_res.def.id);
    let pending_text = ctx.batch_non_empty.then(|| {
        shared.batch_edits.borrow().get(&ctx.orig_idx).and_then(|cols| cols.get(&col_res.def.id)).map(|e| e.text.clone())
    }).flatten();
    let is_batch_dirty = pending_text.is_some();
    let needs_raw = is_batch_dirty || editing_this || col_res.def.render.is_none() || col_res.def.enable_cell_change_flash;
    let raw_value = match pending_text {
        Some(t) => t,
        None if needs_raw => (visual_col == 0).then(|| ctx.col0_text.borrow_mut().take()).flatten()
            .unwrap_or_else(|| col_res.def.extract_text(ctx.row_item, ctx.orig_idx)),
        None => String::new(),
    };
    let flash_nonce = col_res.def.enable_cell_change_flash.then(|| {
        shared.cell_changes.borrow_mut().observe(ctx.row_id, &col_res.def.id, &raw_value, true)
    }).flatten();
    let cell_style = shared.cell_style.as_ref().and_then(|f| f(ctx.row_item, ctx.orig_idx, &col_res.def.id));
    let (cell_bg, cell_fg, cell_bold) = (cell_style.and_then(|s| s.bg), cell_style.and_then(|s| s.fg).or(ctx.row_style_fg), cell_style.and_then(|s| s.bold).or(ctx.row_style_bold).unwrap_or(false));
    let copy_flash_nonce = (ctx.copy_flash_active && (in_range || (ctx.cell_ranges.is_empty() && ctx.row_selected)))
        .then(|| shared.copy_flash.borrow_mut().take((ctx.row_id.to_owned(), col_res.def.id.clone()))).flatten();

    let fill_rect = fill_preview_rect(ctx.range_drag);
    let mut cell = row().w(cell_w).h(ctx.row_h).shrink_by(0.0).px(shared.cell_pad_x).items_center().clip_x()
        .role("gridcell").column_index(visual_col).a11y_selected(is_active || in_range);
    if shared.cell_borders { cell = cell.border_sides([0.0, 1.0, 0.0, 0.0], palette.border_color); }
    if let Some(frect) = fill_rect {
        let in_frect = rect_contains(frect, ctx.display_idx, visual_col);
        let in_fill_src = ctx.range_drag.fill_initial_range.is_some_and(|s| rect_contains(s, ctx.display_idx, visual_col));
        let frect_multi = !rect_is_single(frect);
        if in_frect && !in_fill_src { cell = cell.fill(theme.primary.bg); }
        else if let Some(bg) = cell_bg { cell = cell.fill(bg); }
        else if in_frect && frect_multi { cell = cell.fill(theme.primary.base.alpha(0.2)); }
        if in_frect && !frect_multi { cell = cell.border(1.0, palette.cell_active_border); }
    } else {
        if let Some(bg) = cell_bg { cell = cell.fill(bg); }
        else if in_range && is_multi { cell = cell.fill(theme.primary.base.alpha(0.2)); }
        if is_active && !is_multi { cell = cell.border(1.0, palette.cell_active_border); }
    }
    if !ctx.active_formula_refs.is_empty() && ctx.active_formula_refs.iter().any(|&(a, b)| {
        ctx.orig_idx >= a.row.min(b.row) && ctx.orig_idx <= a.row.max(b.row) && visual_col >= a.col.min(b.col) && visual_col <= a.col.max(b.col)
    }) {
        cell = cell.child(cell_overlay_box(format!("{cell_key}-fref"), Some(theme.info.bg.alpha(0.35)), Some(theme.info.border)));
    }
    if is_batch_dirty {
        cell = cell.fill(theme.warning.bg.alpha(0.55)).child(cell_overlay_box(format!("{cell_key}-batch-dirty"), None, Some(theme.warning.border)));
    }
    if let Some(nonce) = flash_nonce {
        static FLASH_FAST: &[Beat] = &[Beat::new(0.0).opacity(1.0), Beat::new(0.2).opacity(0.0).easing(Easing::EASE_OUT)];
        static FLASH_DEFAULT: &[Beat] = &[Beat::new(0.0).opacity(1.0), Beat::new(0.32).opacity(0.0).easing(Easing::EASE_OUT)];
        static FLASH_MED: &[Beat] = &[Beat::new(0.0).opacity(1.0), Beat::new(0.6).opacity(0.0).easing(Easing::EASE_OUT)];
        static FLASH_SLOW: &[Beat] = &[Beat::new(0.0).opacity(1.0), Beat::new(1.0).opacity(0.0).easing(Easing::EASE_OUT)];
        static FLASH_LONG: &[Beat] = &[Beat::new(0.0).opacity(1.0), Beat::new(1.8).opacity(0.0).easing(Easing::EASE_OUT)];
        let beats = match shared.cell_fade_duration_ms {
            0..=250 => FLASH_FAST,
            251..=450 => FLASH_DEFAULT,
            451..=800 => FLASH_MED,
            801..=1400 => FLASH_SLOW,
            _ => FLASH_LONG,
        };
        let bg = if theme.dark { Color::srgb(0x5C4A14) } else { Color::srgb(0xFFF3C0) };
        cell = cell.child(cell_overlay_box(format!("{cell_key}-flash-{nonce}"), Some(bg.alpha(0.85)), None).sequence(Sequence::new(beats)));
    }
    if let Some(nonce) = copy_flash_nonce {
        static COPY_BEATS: &[Beat] = &[Beat::new(0.0).opacity(1.0), Beat::new(0.5).opacity(1.0), Beat::new(1.5).opacity(0.0)];
        cell = cell.child(cell_overlay_box(format!("{cell_key}-copy-flash-{nonce}"), Some(theme.primary.base.alpha(0.5)), None).sequence(Sequence::new(COPY_BEATS)));
    }
    let text_align = match col_res.def.effective_align() {
        GridAlign::Left => { cell = cell.justify_start(); Align::Start }
        GridAlign::Center => { cell = cell.justify_center(); Align::Center }
        GridAlign::Right => { cell = cell.justify_end(); Align::End }
    };

    let mut overlays = Vec::new();
    if !editing_this && visual_col == 0 {
        if ctx.depth > 0 && (shared.tree_parent.is_some() || col_res.def.render.is_none()) {
            let indent_px = (ctx.depth as f32) * if shared.tree_parent.is_some() { 16.0 } else { 14.0 };
            cell = cell.child(el().w(indent_px).h(1.0).shrink_by(0.0));
        }
        if shared.tree_parent.is_some() {
            if ctx.has_children {
                let (sh_t, rk, was_exp) = (Rc::clone(shared), ctx.row_id.to_owned(), ctx.expanded);
                cell = cell.child(el().key(format!("{}-tree-tog-{}", shared.key, rk)).role("button").label(rk.clone())
                    .size(16.0, 16.0).mr(4.0).shrink_by(0.0).center().radius(theme.border_radius_xs)
                    .hover_fill(theme.color_bg_text_hover).cursor(Cursor::Pointer)
                    .on_press(TxHandler::from_erased(move |sa, tx| {
                        let next_open = !was_exp;
                        sh_t.update(|st| {
                            if was_exp { st.expanded_tree.remove(&rk); st.collapsed_tree.insert(rk.clone()); }
                            else { st.collapsed_tree.remove(&rk); st.expanded_tree.insert(rk.clone()); }
                            st.cached_projection = None;
                        });
                        if let Some(cb) = &sh_t.callbacks.on_row_group_opened { cb(sa, &rk, next_open, tx); }
                    }))
                    .child(AntIcon::new(if ctx.expanded { &CARET_DOWN } else { &RIGHT }).size(10.0).color(theme.color_text_secondary).build(cx)));
            } else {
                cell = cell.child(el().size(16.0, 16.0).mr(4.0).shrink_by(0.0));
            }
        }
        if shared.detail_render.is_some() && shared.is_row_master.as_ref().is_none_or(|f| f(ctx.row_item, ctx.orig_idx)) {
            let (sh_d, rk) = (Rc::clone(shared), ctx.row_id.to_owned());
            let detail_open = matches!(shared.display.node_at(ctx.display_idx + 1), Some(DisplayRowRef::Detail { orig_idx: d_orig, .. }) if d_orig == ctx.orig_idx);
            cell = cell.child(el().key(format!("{}-det-tog-{}", shared.key, rk)).role("button").label(rk.clone())
                .size(18.0, 18.0).mr(4.0).shrink_by(0.0).center().radius(theme.border_radius_xs)
                .hover_fill(theme.color_bg_text_hover).cursor(Cursor::Pointer)
                .on_press(TxHandler::from_erased(move |sa, tx| {
                    let mut next_open = false;
                    sh_d.update(|st| {
                        if !st.expanded_detail.remove(&rk) { st.expanded_detail.insert(rk.clone()); next_open = true; }
                        st.cached_projection = None;
                    });
                    if let Some(cb) = &sh_d.callbacks.on_row_group_opened { cb(sa, &rk, next_open, tx); }
                }))
                .child(AntIcon::new(if detail_open { &MINUS } else { &PLUS }).size(10.0).color(if detail_open { theme.primary.base } else { theme.color_text_secondary }).build(cx)));
        }
    }
    if editing_this {
        cell = cell.child(build_inline_cell_editor(ctx, col_res));
    } else if let (Some(render), Some(rcx)) = (&col_res.def.render, ctx.row_cx) {
        let cell_cx = rcx.with_scope(&col_res.def.id);
        let child = render(ctx.row_item, ctx.orig_idx, &cell_cx);
        overlays = cell_cx.drain_overlay_elements();
        cell = cell.child(child);
    } else {
        let formula_override = shared.formula_eval.as_ref().and_then(|m| m.get(&(ctx.orig_idx, col_res.def.id.clone())))
            .map(|res| match res { Ok(v) => (v.as_text(), false), Err(e) => (e.as_str().to_owned(), true) });
        let (eff_text, is_formula_err) = formula_override.as_ref().map_or((raw_value.as_str(), false), |(s, e)| (s.as_str(), *e));
        let display: Cow<'_, str> = Cow::Borrowed(eff_text);
        let numeric = col_res.def.visual.is_some().then(|| col_res.def.extract_numeric_with_text(ctx.row_item, ctx.orig_idx, eff_text)).flatten();
        let color = if ctx.is_disabled { theme.color_text_disabled } else if is_formula_err { theme.error.base } else { cell_fg.unwrap_or(theme.color_text) };
        if let Some((vis_bg, vis_el)) = render_visual_cell(cx, &col_res.def, &raw_value, numeric, ctx.font_tabular_sm, text_align, col_res.width, shared.cell_pad_x, ctx.row_h, color, &cell_key) {
            if let Some(bg) = vis_bg { cell = cell.fill(bg); }
            cell = cell.child(vis_el);
        } else {
            let font = match (col_res.def.numeric, cell_bold) {
                (true, true) => ctx.font_tabular_bold, (true, false) => ctx.font_tabular,
                (false, true) => ctx.font_base_bold, (false, false) => ctx.font_base,
            };
            let mut t = text(display.as_ref()).font(font.clone()).color(color).align(text_align).grow(1.0).min_w(0.0);
            if !col_res.def.wrap_text { t = t.truncate(); }
            if let Some(find) = shared.find.as_deref() { t = find.apply_text_highlights(t, display.as_ref(), ctx.display_idx, visual_col, &cell_key, theme); }
            if col_res.def.show_overflow_tooltip && !ctx.menu_open { t = t.help(raw_value); }
            cell = cell.child(t);
        }
    }

    if let Some(frect) = fill_rect {
        if !rect_is_single(frect) {
            cell = push_range_outlines(cell, shared, &cell_key, &[frect], ctx.display_idx, visual_col, theme.primary.base);
        }
    } else if is_multi {
        cell = push_range_outlines(cell, shared, &cell_key, ctx.cell_ranges, ctx.display_idx, visual_col, theme.primary.base);
    }
    if shared.cell_selection && is_range_end && !ctx.grid_editing && !ctx.is_disabled {
        let (sh_fill, sh_dbl, dr, dc) = (Rc::clone(shared), Rc::clone(shared), ctx.display_idx, visual_col);
        cell = cell.child(el().key(format!("{}-fill-handle-{}", shared.key, grid_cell_pair_key(ctx.row_id, &col_res.def.id)))
            .role("button").label("fill handle").size(7.0, 7.0).radius(1.0).fill(theme.primary.base)
            .border(1.0, theme.color_bg_container).cursor(Cursor::Crosshair).pin(None, None, Some(0.0), Some(0.0))
            .transition(Transition::none()).on_press(TxHandler::from_erased(|_, tx: &mut Tx| tx.live_only()))
            .on_drag_handler(DragHandler::from_erased(move |sa, d: &mut Drag, tx: &mut Tx| handle_fill_drag(&sh_fill, dr, dc, d, sa, tx)))
            .on_double_press(TxHandler::from_erased(move |mut sa, tx| {
                let Some(st) = sh_dbl.store.get::<GridStoreState>(&sh_dbl.scope, &sh_dbl.key) else { return };
                let (Some((a, b)), Some(last_row)) = (st.cell_range, sh_dbl.display.last_data_row()) else { return };
                let src = normalized_cell_range(a, b);
                if last_row <= src.1.0 { return; }
                perform_fill(&sh_dbl, src, (last_row, src.1.1), sa.reborrow(), tx);
                sh_dbl.update(|st| { st.active_cell = Some((last_row, src.1.1)); st.set_single_cell_range((src.0.0, src.0.1), (last_row, src.1.1)); });
                tx.instant();
            })));
    }
    if !editing_this && let Some(ind) = crate::data_grid::interact::notes::note_indicator(cx, shared, &cell_key, ctx.row_id, &col_res.def.id) {
        cell = cell.child(ind);
    }
    for ov in overlays { cell = cell.portal(shared.overlay_target.clone(), ov); }
    shared.parts.apply_part(DataGridPart::Cell, cell.key(cell_key), theme)
}
