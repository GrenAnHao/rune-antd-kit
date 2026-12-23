//! Sticky multi-level merged header (`GridColumnGroup`), system columns, multi-sort badges,
//! floating filter row, and column menu trigger.

use std::rc::Rc;

use rune::{Align, Cursor, El, StateAccess, Tx, TxHandler, col, el, row, text};

use antd_primitives::context::UiCtx;
use antd_primitives::icons::{AntIcon, CARET_DOWN, CARET_UP, MORE};

use crate::data_grid::model::column::{GridColumnGroup, max_group_depth};
use crate::data_grid::view::virtual_body::{GridScrollSyncHandles, wrap_center_strip};
use crate::data_grid::{GridAlign, GridPalette, GridPin, GridShared, GridSortOrder, GridStoreState, ResolvedColumn, update_grid_state};
use crate::inline_controls::{InlineCheckState, InlineCheckboxSpec, build_inline_checkbox};
use crate::locale::DataGridLocale;

#[derive(Clone, Copy, Debug, Default)]
pub struct HeaderMetrics { pub header_height: f32, pub floating_filter_height: f32 }

pub(crate) fn system_col_width(row_num: bool, checkbox: bool, drag: bool) -> f32 {
    (if drag { 26.0 } else { 0.0 }) + (if checkbox { 34.0 } else { 0.0 }) + (if row_num { 46.0 } else { 0.0 })
}

pub(crate) fn build_header_stack<T: 'static>(
    cx: &UiCtx, shared: &Rc<GridShared<T>>, state: &GridStoreState,
    palette: &GridPalette, sync: &GridScrollSyncHandles, dl: &DataGridLocale,
) -> (El, HeaderMetrics) {
    let theme = cx.theme();
    let h = shared.header_height;
    let group_depth = if shared.column_groups.is_empty() { 0 } else { max_group_depth(&shared.column_groups) };
    let group_h = shared.group_header_height.unwrap_or(h);
    let sys_w = system_col_width(shared.show_row_numbers, shared.show_checkbox_col, shared.draggable_rows);
    let center_w = (shared.resolved_total_width - shared.left_pinned_width - shared.right_pinned_width).max(0.0);
    let float_h = if shared.floating_filters {
        shared.floating_filters_height.unwrap_or_else(|| (theme.control_height_sm + 8.0).max(28.0))
    } else { 0.0 };

    let mut stack = col().key(format!("{}-header-stack", shared.key)).w_full().shrink_by(0.0);
    for level in 0..group_depth {
        stack = stack.child(build_group_header_row(cx, shared, state, palette, level, sys_w, sync, center_w, group_h));
    }
    stack = stack.child(build_leaf_header_row(cx, shared, state, palette, dl, h, sys_w, sync, center_w));
    if shared.floating_filters {
        stack = stack.child(crate::data_grid::query::floating_filter::build_floating_filter_row(cx, shared, state, palette, dl, float_h, sys_w, sync, center_w));
    }
    if let Some(ref col_dnd) = shared.col_dnd {
        crate::data_grid::interact::column_dnd::push_col_drag_overlay(cx, shared, palette, col_dnd);
    }
    (stack, HeaderMetrics { header_height: group_h * group_depth as f32 + h + float_h, floating_filter_height: float_h })
}

#[allow(clippy::too_many_arguments)]
fn build_group_header_row<T: 'static>(
    cx: &UiCtx, shared: &Rc<GridShared<T>>, state: &GridStoreState, palette: &GridPalette,
    level: usize, sys_w: f32, sync: &GridScrollSyncHandles, center_w: f32, h: f32,
) -> El {
    let mut hdr = row().key(format!("{}-group-row-{level}", shared.key)).w_full().h(h).shrink_by(0.0)
        .fill(palette.header_bg).border_sides([0.0, 0.0, 1.0, 0.0], palette.border_color);
    if sys_w > 0.0 {
        hdr = hdr.child(row().key(format!("{}-grp-left-sys-{level}", shared.key)).w(sys_w).h(h).shrink_by(0.0)
            .fill(palette.header_bg).border_sides([0.0, 1.0, 0.0, 0.0], palette.border_color));
    }
    for (pin, seg, border, attach_sync) in [
        (GridPin::Left, "left", [0.0, 1.0, 0.0, 0.0], false),
        (GridPin::None, "center", [0.0, 0.0, 0.0, 0.0], true),
        (GridPin::Right, "right", [1.0, 0.0, 0.0, 0.0], false),
    ] {
        let items = collect_level_items(&shared.column_groups, shared, level, pin);
        let (lead_w, trail_w) = if attach_sync && shared.virtual_columns { (shared.center_lead_w, shared.center_trail_w) } else { (0.0, 0.0) };
        if !attach_sync && items.is_empty() { continue; }
        let mut grp = row().key(format!("{}-grp-{seg}-{level}", shared.key)).h(h).shrink_by(0.0);
        if !attach_sync { grp = grp.fill(palette.header_bg).border_sides(border, palette.border_color); }
        if lead_w > 0.0 { grp = grp.child(el().w(lead_w).h(h).shrink_by(0.0)); }
        let mut cur_x = lead_w;
        for item in items {
            match item {
                HeaderGroupItem::Spacer(w) => {
                    if attach_sync {
                        grp = grp.child(el().w(w).h(h).shrink_by(0.0).fill(palette.header_bg).border_sides([0.0, 0.0, 1.0, 0.0], palette.border_color));
                    } else {
                        grp = grp.child(el().w(w).h(h).shrink_by(0.0));
                    }
                    cur_x += w;
                }
                HeaderGroupItem::Group(g, span_w, col_span) => {
                    let s = (attach_sync && shared.allow_h).then_some((sync, cur_x));
                    grp = grp.child(render_group_cell(cx, shared, state, &g, seg, span_w, col_span, palette, s));
                    cur_x += span_w;
                }
            }
        }
        if trail_w > 0.0 { grp = grp.child(el().w(trail_w).h(h).shrink_by(0.0)); }
        hdr = hdr.child(if attach_sync { wrap_center_strip(shared.allow_h, sync, center_w, h, grp, format!("{}-grp-center-clip-{level}", shared.key)) } else { grp });
    }
    hdr
}

#[allow(clippy::too_many_arguments)]
fn render_group_cell<T: 'static>(
    cx: &UiCtx, shared: &Rc<GridShared<T>>, state: &GridStoreState, group: &GridColumnGroup,
    segment: &'static str, width: f32, col_span: usize, palette: &GridPalette, sticky_label_sync: Option<(&GridScrollSyncHandles, f32)>,
) -> El {
    let theme = cx.theme();
    let align = group.align.unwrap_or(GridAlign::Center);
    let cell_key = if segment == "center" { format!("{}-grp-{}", shared.key, group.id) } else { format!("{}-grp-{}-{segment}", shared.key, group.id) };
    let mut style = theme.font_strong();
    style.size = theme.font_size_sm;
    let mut label_box = row().key(format!("{}-grp-label-{}-{segment}", shared.key, group.id))
        .w_fit().max_w((width - 16.0).max(0.0)).shrink_by(0.0).gap(4.0).items_center();
    if let Some((sync, cell_x0)) = sticky_label_sync {
        let (live, label_w) = sync.next_group_label(cell_x0, width, align);
        label_box = label_box.live_offset(live.smooth(rune::Spring::NONE)).on_layout_any(move |rect, tx| {
            if rect[2] > 0.0 && (rect[2] - label_w.get()).abs() > 0.25 { label_w.set(rect[2]); }
            tx.live_only();
        });
    }
    if crate::data_grid::view::group_headers::is_group_expandable(group, &shared.all_columns) {
        let is_open = crate::data_grid::view::group_headers::group_is_open(group, state);
        let (sh_g, gid) = (Rc::clone(shared), group.id.clone());
        let tog_key = if segment == "center" { format!("{}-grp-tog-{}", shared.key, group.id) } else { format!("{}-grp-tog-{}-{segment}", shared.key, group.id) };
        label_box = label_box.child(
            el().key(tog_key).role("button").label(group.id.clone()).size(16.0, 16.0).center().shrink_by(0.0)
                .radius(theme.border_radius_xs).hover_fill(theme.color_bg_text_hover).cursor(Cursor::Pointer)
                .focusable(true).keyboard_focus_only().press_on_return()
                .on_press(TxHandler::from_erased(move |sa, tx| {
                    let next_open = !is_open;
                    sh_g.update(|st| { st.column_group_opened.insert(gid.clone(), next_open); });
                    if let Some(cb) = &sh_g.callbacks.on_column_group_opened { cb(sa, &gid, next_open, tx); }
                    tx.instant();
                }))
                .child(AntIcon::new(if is_open { &CARET_DOWN } else { &antd_primitives::icons::RIGHT }).size(10.0).color(theme.color_text_secondary).build(cx)),
        );
    }
    let label = label_box.child(group.title.render_styled(cx, style, theme.color_text).truncate().min_w(0.0));
    let align_fn = |r: El| match align { GridAlign::Left => r.justify_start(), GridAlign::Center => r.justify_center(), GridAlign::Right => r.justify_end() };
    align_fn(row().key(cell_key).w(width).h_full().shrink_by(0.0).px(8.0).center_y().clip_x()
        .fill(palette.header_bg).border_sides([0.0, 1.0, 1.0, 0.0], palette.border_color)
        .role("columnheader").column_span(col_span))
        .child(align_fn(row().w_full().h_full().items_center()).child(label))
}

enum HeaderGroupItem { Group(GridColumnGroup, f32, usize), Spacer(f32) }

fn collect_level_items<T: 'static>(
    groups: &[GridColumnGroup], shared: &GridShared<T>, target_depth: usize, pin: GridPin,
) -> Vec<HeaderGroupItem> {
    let cols: &[ResolvedColumn<T>] = match pin {
        GridPin::Left => shared.left_columns(),
        GridPin::None if shared.virtual_columns => shared.visible_center_columns(),
        GridPin::None => shared.center_columns(),
        GridPin::Right => shared.right_columns(),
    };
    fn collect_at_depth(g: &GridColumnGroup, depth: usize, target: usize, out: &mut Vec<(GridColumnGroup, Vec<String>)>) {
        if depth == target {
            let mut leaves = Vec::new();
            g.collect_leaf_ids(&mut leaves);
            out.push((g.clone(), leaves));
        } else {
            for ch in &g.children { collect_at_depth(ch, depth + 1, target, out); }
        }
    }
    let mut flat = Vec::new();
    for g in groups { collect_at_depth(g, 0, target_depth, &mut flat); }
    let (mut items, mut i) = (Vec::new(), 0usize);
    while i < cols.len() {
        if let Some((grp, leaves)) = flat.iter().find(|(_, ls)| ls.contains(&cols[i].def.id)) {
            let (mut span_w, mut span_c) = (0.0_f32, 0usize);
            while i < cols.len() && leaves.contains(&cols[i].def.id) { span_w += cols[i].width; span_c += 1; i += 1; }
            items.push(HeaderGroupItem::Group(grp.clone(), span_w, span_c));
        } else {
            let mut sp_w = 0.0_f32;
            while i < cols.len() && !flat.iter().any(|(_, ls)| ls.contains(&cols[i].def.id)) { sp_w += cols[i].width; i += 1; }
            if sp_w > 0.0 { items.push(HeaderGroupItem::Spacer(sp_w)); }
        }
    }
    items
}

#[allow(clippy::too_many_arguments)]
fn build_leaf_header_row<T: 'static>(
    cx: &UiCtx, shared: &Rc<GridShared<T>>, state: &GridStoreState, palette: &GridPalette,
    dl: &DataGridLocale, h: f32, sys_w: f32, sync: &GridScrollSyncHandles, center_w: f32,
) -> El {
    let mut hdr = row().key(format!("{}-header", shared.key)).w_full().h(h).shrink_by(0.0)
        .fill(palette.header_bg).border_sides([0.0, 0.0, 1.0, 0.0], palette.border_color);
    if sys_w > 0.0 { hdr = hdr.child(build_system_header_group(cx, shared, state, palette, dl, h, sys_w)); }
    let left_cols = shared.left_columns();
    if !left_cols.is_empty() { hdr = hdr.child(build_pinned_header_group(cx, shared, state, palette, dl, left_cols, true, h)); }
    let center_cols = shared.visible_center_columns();
    let mut center = row().key(format!("{}-hdr-center", shared.key)).h(h).shrink_by(0.0);
    if !center_cols.is_empty() || (shared.virtual_columns && !shared.center_columns().is_empty()) {
        if shared.virtual_columns { center = center.child(el().w(shared.center_lead_w).h(h).shrink_by(0.0)); }
        for c in center_cols { center = center.child(build_header_cell(cx, shared, state, c, palette, dl, h)); }
        if shared.virtual_columns { center = center.child(el().w(shared.center_trail_w).h(h).shrink_by(0.0)); }
    }
    hdr = hdr.child(wrap_center_strip(shared.allow_h, sync, center_w, h, center, format!("{}-hdr-center-clip", shared.key)));
    let right_cols = shared.right_columns();
    if !right_cols.is_empty() { hdr = hdr.child(build_pinned_header_group(cx, shared, state, palette, dl, right_cols, false, h)); }
    hdr
}

fn build_system_header_group<T: 'static>(
    cx: &UiCtx, shared: &Rc<GridShared<T>>, state: &GridStoreState, palette: &GridPalette, dl: &DataGridLocale, h: f32, sys_w: f32,
) -> El {
    let theme = cx.theme();
    let mut group = row().key(format!("{}-hdr-sys", shared.key)).h(h).w(sys_w).shrink_by(0.0)
        .fill(palette.header_bg).border_sides([0.0, 1.0, 0.0, 0.0], palette.border_color);
    if shared.draggable_rows {
        let mut bars = col().gap(2.0).items_center();
        for _ in 0..3 { bars = bars.child(el().w(8.0).h(1.5).radius(0.75).fill(theme.color_text_quaternary).inert()); }
        group = group.child(el().w(26.0).h(h).shrink_by(0.0).center().child(bars));
    }
    if shared.show_checkbox_col {
        let check_state = match shared.header_select_state(state, shared.select_all_scope) {
            crate::data_grid::interact::selection::CheckTriState::Unchecked => InlineCheckState::Unchecked,
            crate::data_grid::interact::selection::CheckTriState::Indeterminate => InlineCheckState::Indeterminate,
            crate::data_grid::interact::selection::CheckTriState::Checked => InlineCheckState::Checked,
        };
        let (st, sc, gk, sh_cb) = (shared.store.clone(), shared.scope.clone(), shared.key.clone(), Rc::clone(shared));
        group = group.child(el().w(34.0).h(h).shrink_by(0.0).center().child(build_inline_checkbox(cx, InlineCheckboxSpec {
            key: format!("{}-select-all-cb", shared.key), label: dl.select_all_rows.clone(),
            state: check_state, disabled: false, dense: true,
            on_press: Some(TxHandler::from_erased(move |sa, tx| {
                let candidates = sh_cb.selectable_candidate_ids(sh_cb.select_all_scope);
                let next_state = update_grid_state(&st, &sc, &gk, sh_cb.selection_mode, |s| {
                    s.row_selection.toggle_select_all(&candidates);
                    s.clear_cell_ranges();
                });
                if let Some(cb) = &sh_cb.callbacks.on_selection_change { cb(sa, &sh_cb.resolve_selection_snapshot(&next_state), tx); }
            })),
        })));
    }
    if shared.show_row_numbers {
        group = group.child(el().w(46.0).h(h).shrink_by(0.0).center()
            .child(text(dl.row_number_header.clone()).font(theme.font_sm()).color(theme.color_text_tertiary)));
    }
    group
}

#[allow(clippy::too_many_arguments)]
fn build_pinned_header_group<T: 'static>(
    cx: &UiCtx, shared: &Rc<GridShared<T>>, state: &GridStoreState, palette: &GridPalette,
    dl: &DataGridLocale, cols: &[ResolvedColumn<T>], left: bool, h: f32,
) -> El {
    let mut group = row().key(format!("{}-hdr-{}", shared.key, if left { "left" } else { "right" }))
        .h(h).shrink_by(0.0).fill(palette.header_bg)
        .border_sides(if left { [0.0, 1.0, 0.0, 0.0] } else { [1.0, 0.0, 0.0, 0.0] }, palette.border_color);
    for c in cols { group = group.child(build_header_cell(cx, shared, state, c, palette, dl, h)); }
    group
}

fn build_header_cell<T: 'static>(
    cx: &UiCtx, shared: &Rc<GridShared<T>>, state: &GridStoreState, col_res: &ResolvedColumn<T>,
    palette: &GridPalette, dl: &DataGridLocale, h: f32,
) -> El {
    let theme = cx.theme();
    let col_id = col_res.def.id.clone();
    let sort_idx = state.sorts.iter().position(|s| s.column_id == col_id);
    let active_sort = sort_idx.map(|i| state.sorts[i].order);
    let active_filters = state.filters.get(&col_id).cloned().unwrap_or_default();
    let filter_active = !active_filters.is_empty()
        || state.floating_filters.get(&col_id).is_some_and(|v| !v.trim().is_empty())
        || state.multi_filters.get(&col_id).is_some_and(|g| !g.conditions.is_empty());
    let menu_open = state.open_column_menu.as_deref() == Some(col_id.as_str());
    let menu_trig = format!("{}-col-menu-trig-{}", shared.key, col_id);
    let any_menu_open = state.open_context_menu.is_some() || state.open_column_menu.is_some();

    let mut title_style = theme.font_strong();
    title_style.size = theme.font_size_sm;
    let header_label = col_res.def.resolved_header_text();
    let mut title_el = if col_res.def.header_value_getter.is_some() {
        text(header_label.clone()).font(title_style).color(theme.color_text)
    } else {
        col_res.def.title.render_styled(cx, title_style, theme.color_text)
    }.truncate().shrink_by(0.0).clip_x().grow(1.0).min_w(0.0);
    title_el = match col_res.def.effective_align() {
        GridAlign::Left => title_el,
        GridAlign::Center => title_el.align(Align::Center),
        GridAlign::Right => title_el.align(Align::End),
    };
    let mut content = row().key(format!("{}-hdr-content-{}", shared.key, col_id)).w_full().h_full().items_center().gap(4.0)
        .pl(shared.cell_pad_x).pr(shared.cell_pad_x + if col_res.def.resizable { 4.0 } else { 0.0 })
        .hover_group_pointer().role("columnheader")
        .label(header_label)
        .child(title_el);

    if col_res.def.sortable {
        let sort_key = format!("{}-sort-icons-{}", shared.key, col_id);
        let mut sort_box = if let Some(order) = active_sort {
            let icon = if order.is_ascending() { &CARET_UP } else { &CARET_DOWN };
            row().key(sort_key).items_center().gap(2.0).shrink_by(0.0).child(AntIcon::new(icon).size(10.0).color(theme.primary.base).build(cx))
        } else {
            col().key(sort_key).items_center().justify_center().shrink_by(0.0).group_opacity(0.0, 1.0)
                .child(AntIcon::new(&CARET_UP).size(8.0).color(theme.color_text_quaternary).build(cx))
                .child(AntIcon::new(&CARET_DOWN).size(8.0).color(theme.color_text_quaternary).build(cx))
        };
        if state.sorts.len() > 1 && let Some(idx) = sort_idx {
            sort_box = sort_box.child(text(format!("{}", idx + 1)).key(format!("{}-sort-prio-{}", shared.key, col_id)).font(theme.font_tabular(9.5)).color(theme.primary.base));
        }
        let tip = col_res.def.header_tooltip.clone().unwrap_or_else(|| match active_sort {
            None => dl.sort_asc.clone(), Some(GridSortOrder::Ascend) => dl.sort_desc.clone(), Some(GridSortOrder::Descend) => dl.cancel_sort.clone(),
        });
        let (sh, cid) = (Rc::clone(shared), col_id.clone());
        content = content.child(sort_box).sorted(active_sort.map(GridSortOrder::is_ascending));
        if !any_menu_open { content = content.help(tip); }
        content = content.cursor(Cursor::Pointer).focusable(true).keyboard_focus_only().press_on_return()
            .hover_fill(theme.color_bg_text_hover)
            .on_press(TxHandler::from_erased(move |sa, tx| toggle_sort(&sh, &cid, sa, tx)));
    }
    let (sh, cid) = (Rc::clone(shared), col_id.clone());
    let mut more_btn = crate::data_grid::types::icon_button(row().key(menu_trig.clone()).role("button").label(dl.column_menu.clone()), theme, 20.0)
        .shrink_by(0.0)
        .on_press(TxHandler::from_erased(move |_, _| sh.update(|st| {
            st.open_column_menu = if st.open_column_menu.as_deref() == Some(cid.as_str()) { None } else { Some(cid.clone()) };
        })));
    if !any_menu_open { more_btn = more_btn.help(dl.column_menu.clone()); }
    content = content.child(more_btn.child(AntIcon::new(&MORE).size(16.0).color(if filter_active || menu_open { theme.primary.base } else { theme.color_text_secondary }).build(cx)));

    let mut cell = row().key(format!("{}-hdr-cell-{}", shared.key, col_id)).w(col_res.width).h(h).shrink_by(0.0).frame_motion(rune::Anim::INSTANT).clip_x();
    if shared.cell_borders { cell = cell.border_sides([0.0, 1.0, 0.0, 0.0], palette.border_color); }
    let mut drop_bar = None;
    if let Some(ref col_dnd) = shared.col_dnd {
        (content, cell, drop_bar) = crate::data_grid::interact::column_dnd::decorate_header_dnd(content, cell, &shared.key, col_res, col_dnd, theme);
    }
    cell = cell.child(content);
    if let Some(bar) = drop_bar { cell = cell.child(bar); }
    let (sh_ctx, cid_ctx) = (Rc::clone(shared), col_id.clone());
    cell = cell.on_secondary_press_local_handler(rune::PointerHandler::from_erased(move |_, _, _| {
        sh_ctx.update(|st| st.open_column_menu = Some(cid_ctx.clone()));
    }));
    if col_res.def.resizable {
        cell = cell.child(crate::data_grid::view::header_resize::build_resize_handle(shared, col_res, theme.primary.base, theme.color_border));
    }
    if menu_open {
        crate::data_grid::view::header_resize::push_column_menu_popup(cx, shared, col_res, &active_filters, &menu_trig, dl);
    }
    cell
}

fn toggle_sort<T: 'static>(shared: &GridShared<T>, col_id: &str, mut sa: StateAccess<'_>, tx: &mut Tx) {
    if shared.col_dnd.as_ref().is_some_and(crate::data_grid::interact::column_dnd::GridColDnd::is_dragging) { return; }
    let multi = tx.mods().shift || tx.mods().ctrl || tx.mods().cmd;
    let custom_order = shared.columns.iter().find(|c| c.def.id == col_id).and_then(|c| c.def.sorting_order.as_deref()).filter(|o| !o.is_empty());
    let next_sorts = shared.update_clone(|st| {
        let cur_idx = st.sorts.iter().position(|s| s.column_id == col_id);
        let cur_dir = cur_idx.map(|i| st.sorts[i].order);
        let next_dir = match custom_order {
            Some(cycle) => cycle.iter().position(|&d| d == cur_dir).map_or(cycle[0], |i| cycle[(i + 1) % cycle.len()]),
            None => GridSortOrder::cycle(cur_dir),
        };
        if multi {
            if let Some(idx) = cur_idx {
                match next_dir { Some(order) => st.sorts[idx].order = order, None => { st.sorts.remove(idx); } }
            } else if let Some(order) = next_dir { st.sorts.push(crate::data_grid::GridSortState::new(col_id, order)); }
        } else {
            st.sorts.clear();
            if let Some(order) = next_dir { st.sorts.push(crate::data_grid::GridSortState::new(col_id, order)); }
        }
        st.cached_projection = None;
    }).sorts;
    if let Some(cb) = &shared.callbacks.on_sort { cb(sa.reborrow(), &next_sorts, tx); }
    crate::data_grid::handle::fire_state_updated_if_bound(&shared.store, &shared.scope, &shared.key, sa, tx);
}
