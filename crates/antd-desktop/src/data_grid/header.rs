//! Sticky multi-level merged header (`GridColumnGroup`), system columns (row drag handle,
//! tri-state select-all checkbox, row number), `Shift+Click` multi-sort priority badges,
//! floating filter row, and unified `ContextMenu` header menu.

use std::rc::Rc;

use rune::{
    Align, Cursor, El, StateAccess, Tx, TxHandler, col, el, row, text,
};

use antd_primitives::context::UiCtx;
use antd_primitives::icons::{AntIcon, CARET_DOWN, CARET_UP, MORE};

use crate::inline_controls::{
    InlineCheckState, InlineCheckboxSpec, build_inline_checkbox,
};

use super::column::{GridColumnGroup, max_group_depth};
use super::virtual_body::{GridScrollSyncHandles, wrap_center_strip};
use super::{
    GridAlign, GridPalette, GridPin, GridShared, GridSortOrder, GridStoreState, ResolvedColumn,
    update_grid_state,
};
use crate::locale::DataGridLocale;

/// Header row layout metadata returned alongside the rendered header element.
#[derive(Clone, Copy, Debug, Default)]
pub struct HeaderMetrics {
    pub header_height: f32,
    pub floating_filter_height: f32,
}

pub(crate) fn system_col_width(shared_row_number: bool, shared_checkbox: bool, shared_drag: bool) -> f32 {
    let mut w = 0.0;
    if shared_drag { w += 26.0; }
    if shared_checkbox { w += 34.0; }
    if shared_row_number { w += 46.0; }
    w
}

/// Builds the externally pinned top header stack: optional multi-level merged group rows,
/// leaf header row, and optional floating filter row. Center strips sync horizontally via `sync`
/// without nested sticky scopes.
pub(crate) fn build_header_stack<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    state: &GridStoreState,
    palette: &GridPalette,
    sync: &GridScrollSyncHandles,
    dl: &DataGridLocale,
) -> (El, HeaderMetrics) {
    let theme = cx.theme();
    let h = shared.header_height;
    let group_depth = if shared.column_groups.is_empty() {
        0
    } else {
        max_group_depth(&shared.column_groups)
    };
    let sys_w = system_col_width(shared.show_row_numbers, shared.show_checkbox_col, shared.draggable_rows);
    let center_w = (shared.resolved_total_width - shared.left_pinned_width - shared.right_pinned_width).max(0.0);
    let float_h = if shared.floating_filters {
        (theme.control_height_sm + 8.0).max(28.0)
    } else {
        0.0
    };

    let mut stack = col()
        .key(format!("{}-header-stack", shared.key))
        .w_full()
        .shrink_by(0.0);

    if group_depth > 0 {
        for level in 0..group_depth {
            let group_row = build_group_header_row(cx, shared, state, palette, dl, level, sys_w, sync, center_w);
            stack = stack.child(group_row);
        }
    }

    let leaf_hdr = build_leaf_header_row(cx, shared, state, palette, dl, h, sys_w, sync, center_w);
    stack = stack.child(leaf_hdr);

    if shared.floating_filters {
        let float_row = super::floating_filter::build_floating_filter_row(
            cx, shared, state, palette, dl, float_h, sys_w, sync, center_w,
        );
        stack = stack.child(float_row);
    }

    // Group header rows (0..group_depth) + one leaf header row + optional floating filter row.
    let header_h = h * (group_depth as f32 + 1.0) + float_h;
    if let Some(ref col_dnd) = shared.col_dnd {
        super::column_dnd::push_col_drag_overlay(cx, shared, palette, col_dnd);
    }
    (stack, HeaderMetrics { header_height: header_h, floating_filter_height: float_h })
}

#[allow(clippy::too_many_arguments)]
fn build_group_header_row<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    state: &GridStoreState,
    palette: &GridPalette,
    _dl: &DataGridLocale,
    level: usize,
    sys_w: f32,
    sync: &GridScrollSyncHandles,
    center_w: f32,
) -> El {
    let h = shared.header_height;
    let mut hdr = row()
        .key(format!("{}-group-row-{level}", shared.key))
        .w_full()
        .h(h)
        .shrink_by(0.0)
        .fill(palette.header_bg)
        .border_sides([0.0, 0.0, 1.0, 0.0], palette.border_color);

    // Left system column spacer in group row.
    if sys_w > 0.0 {
        let mut left_sys = row()
            .key(format!("{}-grp-left-sys-{level}", shared.key))
            .w(sys_w)
            .h(h)
            .shrink_by(0.0)
            .fill(palette.header_bg)
            .border_sides([0.0, 1.0, 0.0, 0.0], palette.border_color);
        if shared.draggable_rows {
            left_sys = left_sys.child(el().w(26.0).h(h).shrink_by(0.0));
        }
        // The checkbox and row-number headers belong to the leaf row only.
        if shared.show_checkbox_col {
            left_sys = left_sys.child(el().w(34.0).h(h).shrink_by(0.0));
        }
        if shared.show_row_numbers {
            left_sys = left_sys.child(el().w(46.0).h(h).shrink_by(0.0));
        }
        hdr = hdr.child(left_sys);
    }

    // Left pinned group cells
    let left_groups = collect_level_groups(&shared.column_groups, shared, level, Some(GridPin::Left));
    if !left_groups.is_empty() {
        let mut grp = row()
            .key(format!("{}-grp-left-{level}", shared.key))
            .h(h)
            .shrink_by(0.0)
            .fill(palette.header_bg)
            .border_sides([0.0, 1.0, 0.0, 0.0], palette.border_color);
        for (g, span_w, col_span) in left_groups {
            grp = grp.child(render_group_cell(cx, shared, state, &g, "left", span_w, col_span, palette, None));
        }
        hdr = hdr.child(grp);
    }

    // Center groups + lead/trail virtual spacers (synced via `Live<[f32; 4]>`)
    let center_groups = collect_level_groups(&shared.column_groups, shared, level, Some(GridPin::None));
    let lead_w = if shared.virtual_columns { shared.center_lead_w } else { 0.0 };
    let trail_w = if shared.virtual_columns { shared.center_trail_w } else { 0.0 };
    let mut center = row().key(format!("{}-grp-center-{level}", shared.key)).h(h).shrink_by(0.0);
    if !center_groups.is_empty() || lead_w > 0.0 || trail_w > 0.0 {
        if lead_w > 0.0 {
            center = center.child(el().w(lead_w).h(h).shrink_by(0.0));
        }
        let mut cur_x = lead_w;
        for (g, span_w, col_span) in center_groups {
            let sticky_sync = shared.allow_h.then_some((sync, cur_x));
            center = center.child(render_group_cell(
                cx,
                shared,
                state,
                &g,
                "center",
                span_w,
                col_span,
                palette,
                sticky_sync,
            ));
            cur_x += span_w;
        }
        if trail_w > 0.0 {
            center = center.child(el().w(trail_w).h(h).shrink_by(0.0));
        }
    }
    hdr = hdr.child(wrap_center_strip(
        shared.allow_h,
        sync,
        center_w,
        h,
        center,
        format!("{}-grp-center-clip-{level}", shared.key),
    ));

    // Right pinned groups
    let right_groups = collect_level_groups(&shared.column_groups, shared, level, Some(GridPin::Right));
    if !right_groups.is_empty() {
        let mut grp = row()
            .key(format!("{}-grp-right-{level}", shared.key))
            .h(h)
            .shrink_by(0.0)
            .fill(palette.header_bg)
            .border_sides([1.0, 0.0, 0.0, 0.0], palette.border_color);
        for (g, span_w, col_span) in right_groups {
            grp = grp.child(render_group_cell(cx, shared, state, &g, "right", span_w, col_span, palette, None));
        }
        hdr = hdr.child(grp);
    }
    hdr
}

#[allow(clippy::too_many_arguments)]
fn render_group_cell<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    state: &GridStoreState,
    group: &GridColumnGroup,
    segment: &'static str,
    width: f32,
    col_span: usize,
    palette: &GridPalette,
    sticky_label_sync: Option<(&GridScrollSyncHandles, f32)>,
) -> El {
    let grid_key = &shared.key;
    let theme = cx.theme();
    let align = group.align.unwrap_or(GridAlign::Center);
    let cell_key = if segment == "center" {
        format!("{grid_key}-grp-{}", group.id)
    } else {
        format!("{grid_key}-grp-{}-{segment}", group.id)
    };
    let mut cell = row()
        .key(cell_key)
        .w(width)
        .h_full()
        .shrink_by(0.0)
        .px(8.0)
        .center_y()
        .clip_x()
        .fill(palette.header_bg)
        .border_sides([0.0, 1.0, 1.0, 0.0], palette.border_color)
        .role("columnheader")
        .column_span(col_span);
    cell = match align {
        GridAlign::Left => cell.justify_start(),
        GridAlign::Center => cell.justify_center(),
        GridAlign::Right => cell.justify_end(),
    };
    let mut style = theme.font_strong();
    style.size = theme.font_size_sm;
    let max_label_w = (width - 16.0).max(0.0);
    let mut label_box = row()
        .key(format!("{grid_key}-grp-label-{}-{segment}", group.id))
        .w_fit()
        .max_w(max_label_w)
        .shrink_by(0.0)
        .gap(4.0)
        .items_center();
    if let Some((sync, cell_x0)) = sticky_label_sync {
        let (live, label_w) = sync.next_group_label(cell_x0, width, align);
        label_box = label_box
            .live_offset(live.smooth(rune::Spring::NONE))
            .on_layout_any(move |rect, tx| {
                if rect[2] > 0.0 && (rect[2] - label_w.get()).abs() > 0.25 {
                    label_w.set(rect[2]);
                }
                tx.live_only();
            });
    }
    if super::group_headers::is_group_expandable(group, &shared.all_columns) {
        let is_open = super::group_headers::group_is_open(group, state);
        let sh_g = Rc::clone(shared);
        let gid = group.id.clone();
        let tog = el()
            .key(format!("{grid_key}-grp-tog-{}", group.id))
            .role("button")
            .label(group.id.clone())
            .size(16.0, 16.0)
            .center()
            .shrink_by(0.0)
            .radius(theme.border_radius_xs)
            .hover_fill(theme.color_bg_text_hover)
            .cursor(Cursor::Pointer)
            .focusable(true)
            .keyboard_focus_only()
            .press_on_return()
            .on_press(TxHandler::from_erased(move |_, tx| {
                sh_g.update(|st| {
                    st.column_group_opened.insert(gid.clone(), !is_open);
                });
                tx.instant();
            }))
            .child(
                AntIcon::new(if is_open { &CARET_DOWN } else { &antd_primitives::icons::RIGHT })
                    .size(10.0)
                    .color(theme.color_text_secondary)
                    .build(cx),
            );
        label_box = label_box.child(tog);
    }
    let label = label_box.child(
        group
            .title
            .render_styled(cx, style, theme.color_text)
            .truncate()
            .min_w(0.0),
    );
    let mut label_row = row().w_full().h_full().items_center();
    label_row = match align {
        GridAlign::Left => label_row.justify_start(),
        GridAlign::Center => label_row.justify_center(),
        GridAlign::Right => label_row.justify_end(),
    };
    cell.child(label_row.child(label))
}

fn collect_level_groups<T: 'static>(
    groups: &[GridColumnGroup],
    shared: &GridShared<T>,
    target_depth: usize,
    pin_filter: Option<GridPin>,
) -> Vec<(GridColumnGroup, f32, usize)> {
    fn walk<T: 'static>(
        g: &GridColumnGroup,
        depth: usize,
        target_depth: usize,
        shared: &GridShared<T>,
        pin_filter: Option<GridPin>,
        out: &mut Vec<(GridColumnGroup, f32, usize)>,
    ) {
        let mut leaf_cols = Vec::new();
        g.collect_leaf_ids(&mut leaf_cols);
        let mut span_w = 0.0;
        let mut col_span = 0usize;
        for id in &leaf_cols {
            if let Some(col) = shared.columns.iter().find(|c| &c.def.id == id) {
                if pin_filter.is_some_and(|p| p != col.pin) {
                    continue;
                }
                span_w += col.width;
                col_span += 1;
            }
        }
        if col_span == 0 {
            return;
        }
        if depth == target_depth {
            out.push((g.clone(), span_w, col_span));
        } else {
            for child in &g.children {
                walk(child, depth + 1, target_depth, shared, pin_filter, out);
            }
        }
    }
    let mut out = Vec::new();
    for g in groups {
        walk(g, 0, target_depth, shared, pin_filter, &mut out);
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn build_leaf_header_row<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    state: &GridStoreState,
    palette: &GridPalette,
    dl: &DataGridLocale,
    h: f32,
    sys_w: f32,
    sync: &GridScrollSyncHandles,
    center_w: f32,
) -> El {
    let mut hdr = row()
        .key(format!("{}-header", shared.key))
        .w_full()
        .h(h)
        .shrink_by(0.0)
        .fill(palette.header_bg)
        .border_sides([0.0, 0.0, 1.0, 0.0], palette.border_color);

    if sys_w > 0.0 {
        hdr = hdr.child(build_system_header_group(cx, shared, state, palette, dl, h, sys_w));
    }

    let left_cols = shared.left_columns();
    if !left_cols.is_empty() {
        hdr = hdr.child(build_pinned_header_group(cx, shared, state, palette, dl, left_cols, true, h));
    }

    let center_cols = shared.visible_center_columns();
    let mut center_group = row().key(format!("{}-hdr-center", shared.key)).h(h).shrink_by(0.0);
    if !center_cols.is_empty() || (shared.virtual_columns && !shared.center_columns().is_empty()) {
        if shared.virtual_columns {
            center_group = center_group.child(el().w(shared.center_lead_w).h(h).shrink_by(0.0));
        }
        for c in center_cols {
            center_group = center_group.child(build_header_cell(cx, shared, state, c, palette, dl, h));
        }
        if shared.virtual_columns {
            center_group = center_group.child(el().w(shared.center_trail_w).h(h).shrink_by(0.0));
        }
    }
    hdr = hdr.child(wrap_center_strip(
        shared.allow_h,
        sync,
        center_w,
        h,
        center_group,
        format!("{}-hdr-center-clip", shared.key),
    ));
    let right_cols = shared.right_columns();
    if !right_cols.is_empty() {
        hdr = hdr.child(build_pinned_header_group(cx, shared, state, palette, dl, right_cols, false, h));
    }
    hdr
}

#[allow(clippy::too_many_arguments)]
fn build_system_header_group<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    state: &GridStoreState,
    palette: &GridPalette,
    dl: &DataGridLocale,
    h: f32,
    sys_w: f32,
) -> El {
    let theme = cx.theme();
    let mut group = row()
        .key(format!("{}-hdr-sys", shared.key))
        .h(h)
        .w(sys_w)
        .shrink_by(0.0)
        .fill(palette.header_bg)
        .border_sides([0.0, 1.0, 0.0, 0.0], palette.border_color);

    if shared.draggable_rows {
        let mut bars = col().gap(2.0).items_center();
        for _ in 0..3 {
            bars = bars.child(el().w(8.0).h(1.5).radius(0.75).fill(theme.color_text_quaternary).inert());
        }
        group = group.child(el().w(26.0).h(h).shrink_by(0.0).center().child(bars));
    }
    if shared.show_checkbox_col {
        let total = shared.display.len();
        let has_disabled = shared.is_row_disabled.is_some();
        let (selectable_len, selected_count) = if state.selection.is_selection_empty() {
            (0, 0)
        } else if has_disabled {
            let selected = state
                .selection
                .selected()
                .iter()
                .filter(|&&i| i < total && !shared.is_display_row_disabled(i))
                .count();
            let selectable = if selected == 0 {
                0
            } else if let Some((h, count)) = state.cached_selectable_count
                && h == shared.projection_hash
            {
                count
            } else {
                let mut count = 0usize;
                for i in 0..total {
                    if !shared.is_display_row_disabled(i) {
                        count += 1;
                    }
                }
                let proj_hash = shared.projection_hash;
                shared.update_silent(|st| {
                    st.cached_selectable_count = Some((proj_hash, count));
                });
                count
            };
            (selectable, selected)
        } else {
            let selected = state
                .selection
                .selected()
                .iter()
                .filter(|&&i| i < total)
                .count();
            (total, selected)
        };
        let check_state = if selected_count == 0 || selectable_len == 0 {
            InlineCheckState::Unchecked
        } else if selected_count == selectable_len {
            InlineCheckState::Checked
        } else {
            InlineCheckState::Indeterminate
        };
        let (st, sc, gk) = (shared.store.clone(), shared.scope.clone(), shared.key.clone());
        let sh_cb = Rc::clone(shared);
        let all_selected = selectable_len > 0 && selected_count == selectable_len;
        let on_press = TxHandler::from_erased(move |sa, tx| {
            let mut next = Vec::new();
            update_grid_state(&st, &sc, &gk, sh_cb.selection_mode, |s| {
                if all_selected {
                    s.selection.clear();
                } else {
                    let total = sh_cb.display.len();
                    let indices: Vec<usize> = if sh_cb.is_row_disabled.is_none() {
                        (0..total).collect()
                    } else {
                        (0..total)
                            .filter(|&i| !sh_cb.is_display_row_disabled(i))
                            .collect()
                    };
                    if sh_cb.selection_mode == antd_primitives::primitives::SelectionMode::Multiple {
                        s.selection.set_selected(indices.iter().copied());
                    } else if let Some(&first) = indices.first() {
                        s.selection.set_selected([first]);
                    }
                    next = s.selection.selected().iter().copied().collect();
                }
                s.clear_cell_ranges();
            });
            if let Some(cb) = &sh_cb.callbacks.on_selection_change {
                cb(sa, &next, tx);
            }
        });
        group = group.child(
            el().w(34.0).h(h).shrink_by(0.0).center().child(build_inline_checkbox(
                cx,
                InlineCheckboxSpec {
                    key: format!("{}-select-all-cb", shared.key),
                    label: dl.select_all_rows.clone(),
                    state: check_state,
                    disabled: false,
                    dense: true,
                    on_press: Some(on_press),
                },
            )),
        );
    }
    if shared.show_row_numbers {
        group = group.child(
            el().w(46.0)
                .h(h)
                .shrink_by(0.0)
                .center()
                .child(text(dl.row_number_header.clone()).font(theme.font_sm()).color(theme.color_text_tertiary)),
        );
    }
    group
}

#[allow(clippy::too_many_arguments)]
fn build_pinned_header_group<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    state: &GridStoreState,
    palette: &GridPalette,
    dl: &DataGridLocale,
    cols: &[ResolvedColumn<T>],
    left: bool,
    h: f32,
) -> El {
    let tag = if left { "left" } else { "right" };
    let mut group = row()
        .key(format!("{}-hdr-{tag}", shared.key))
        .h(h)
        .shrink_by(0.0)
        .fill(palette.header_bg);
    if left {
        group = group.border_sides([0.0, 1.0, 0.0, 0.0], palette.border_color);
    } else {
        group = group.border_sides([1.0, 0.0, 0.0, 0.0], palette.border_color);
    }
    for c in cols {
        group = group.child(build_header_cell(cx, shared, state, c, palette, dl, h));
    }
    group
}

#[allow(clippy::too_many_arguments)]
fn build_header_cell<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    state: &GridStoreState,
    col_res: &ResolvedColumn<T>,
    palette: &GridPalette,
    dl: &DataGridLocale,
    h: f32,
) -> El {
    let theme = cx.theme();
    let col_id = col_res.def.id.clone();
    let sort_idx = state.sorts.iter().position(|s| s.column_id == col_id);
    let active_sort = sort_idx.map(|i| state.sorts[i].order);
    let active_filters = state.filters.get(&col_id).cloned().unwrap_or_default();
    let filter_active = !active_filters.is_empty()
        || state.floating_filters.get(&col_id).is_some_and(|v| !v.trim().is_empty());
    let menu_open = state.open_column_menu.as_deref() == Some(col_id.as_str());
    // Every column header ends with a "more" button that opens the column menu (AG Grid).
    let menu_trig = format!("{}-col-menu-trig-{}", shared.key, col_id);
    // Hover tooltips are suspended while a grid menu is open so they never cover it.
    let any_menu_open = state.open_context_menu.is_some() || state.open_column_menu.is_some();

    let mut title_style = theme.font_strong();
    title_style.size = theme.font_size_sm;
    let mut title_el = col_res
        .def
        .title
        .render_styled(cx, title_style, theme.color_text)
        .truncate()
        .shrink_by(0.0)
        .clip_x()
        .grow(1.0)
        .min_w(0.0);
    match col_res.def.effective_align() {
        GridAlign::Left => {}
        GridAlign::Center => title_el = title_el.align(Align::Center),
        GridAlign::Right => title_el = title_el.align(Align::End),
    }

    let col_label = col_res.def.title.search_text().unwrap_or(&col_id).to_owned();
    let mut content = row()
        .key(format!("{}-hdr-content-{}", shared.key, col_id))
        .w_full()
        .h_full()
        .items_center()
        .gap(4.0)
        .pl(shared.cell_pad_x)
        .pr(shared.cell_pad_x + if col_res.def.resizable { 4.0 } else { 0.0 })
        .hover_group_pointer()
        .role("columnheader")
        .label(col_label)
        .child(title_el);

    if col_res.def.sortable {
        // A sorted header shows its direction; an unsorted one only reveals the sort glyph
        // while the header is hovered (AG Grid column header behaviour).
        let sort_key = format!("{}-sort-icons-{}", shared.key, col_id);
        let mut sort_box = if let Some(order) = active_sort {
            let arrow = if order.is_ascending() {
                AntIcon::new(&CARET_UP).size(10.0).color(theme.primary.base).build(cx)
            } else {
                AntIcon::new(&CARET_DOWN).size(10.0).color(theme.primary.base).build(cx)
            };
            row().key(sort_key).items_center().gap(2.0).shrink_by(0.0).child(arrow)
        } else {
            col().key(sort_key).items_center().justify_center().shrink_by(0.0)
                .group_opacity(0.0, 1.0)
                .child(AntIcon::new(&CARET_UP).size(8.0).color(theme.color_text_quaternary).build(cx))
                .child(AntIcon::new(&CARET_DOWN).size(8.0).color(theme.color_text_quaternary).build(cx))
        };
        if state.sorts.len() > 1
            && let Some(idx) = sort_idx
        {
            sort_box = sort_box.child(
                text(format!("{}", idx + 1))
                    .key(format!("{}-sort-prio-{}", shared.key, col_id))
                    .font(theme.font_tabular(9.5))
                    .color(theme.primary.base),
            );
        }
        content = content.child(sort_box);
        let tip = col_res.def.header_tooltip.clone().unwrap_or_else(|| match active_sort {
            None => dl.sort_asc.clone(),
            Some(GridSortOrder::Ascend) => dl.sort_desc.clone(),
            Some(GridSortOrder::Descend) => dl.cancel_sort.clone(),
        });
        let sh = Rc::clone(shared);
        let cid = col_id.clone();
        content = content.sorted(active_sort.map(GridSortOrder::is_ascending));
        if !any_menu_open {
            content = content.help(tip);
        }
        content = content
            .cursor(Cursor::Pointer)
            .focusable(true)
            .keyboard_focus_only()
            .press_on_return()
            .hover_fill(theme.color_bg_text_hover)
            .on_press(TxHandler::from_erased(move |sa, tx| toggle_sort(&sh, &cid, sa, tx)));
    }

    let sh = Rc::clone(shared);
    let cid = col_id.clone();
    let mut more_btn = row()
        .key(menu_trig.clone())
        .role("button")
        .size(20.0, 20.0)
        .center()
        .shrink_by(0.0)
        .radius(theme.border_radius_xs)
        .hover_fill(theme.color_bg_text_hover)
        .label(dl.column_menu.clone())
        .cursor(Cursor::Pointer)
        .focusable(true)
        .keyboard_focus_only()
        .press_on_return()
        .on_press(TxHandler::from_erased(move |_, _| {
            sh.update(|st| {
                st.open_column_menu = if st.open_column_menu.as_deref() == Some(cid.as_str()) {
                    None
                } else {
                    Some(cid.clone())
                };
            });
        }));
    if !any_menu_open {
        more_btn = more_btn.help(dl.column_menu.clone());
    }
    let more_color = if filter_active || menu_open { theme.primary.base } else { theme.color_text_secondary };
    content = content.child(more_btn.child(AntIcon::new(&MORE).size(16.0).color(more_color).build(cx)));

    let mut cell = row()
        .key(format!("{}-hdr-cell-{}", shared.key, col_id))
        .w(col_res.width)
        .h(h)
        .shrink_by(0.0)
        .frame_motion(rune::Anim::INSTANT)
        .clip_x();
    if shared.cell_borders {
        cell = cell.border_sides([0.0, 1.0, 0.0, 0.0], palette.border_color);
    }
    let mut drop_bar = None;
    if let Some(ref col_dnd) = shared.col_dnd {
        (content, cell, drop_bar) = super::column_dnd::decorate_header_dnd(content, cell, &shared.key, col_res, col_dnd, theme);
    }
    cell = cell.child(content);
    if let Some(bar) = drop_bar {
        cell = cell.child(bar);
    }

    let sh_ctx = Rc::clone(shared);
    let cid_ctx = col_id.clone();
    cell = cell.on_secondary_press_local_handler(rune::PointerHandler::from_erased(move |_, _, _| {
        sh_ctx.update(|st| {
        st.open_column_menu = Some(cid_ctx.clone());
    });
    }));

    if col_res.def.resizable {
        cell = cell.child(super::header_resize::build_resize_handle(shared, col_res, theme.primary.base, theme.color_border));
    }
    if menu_open {
        super::header_resize::push_column_menu_popup(cx, shared, col_res, &active_filters, &menu_trig, dl);
    }
    cell
}

fn toggle_sort<T: 'static>(
    shared: &GridShared<T>,
    col_id: &str,
    sa: StateAccess<'_>,
    tx: &mut Tx,
) {
    if shared.col_dnd.as_ref().is_some_and(super::column_dnd::GridColDnd::is_dragging) {
        return;
    }
    let multi = tx.mods().shift || tx.mods().ctrl || tx.mods().cmd;
    let next_sorts = shared.update_clone(|st| {
    let cur_idx = st.sorts.iter().position(|s| s.column_id == col_id);
    let cur_dir = cur_idx.map(|i| st.sorts[i].order);
    let next_dir = GridSortOrder::cycle(cur_dir);
    if multi {
        if let Some(idx) = cur_idx {
            match next_dir {
                Some(order) => st.sorts[idx].order = order,
                None => { st.sorts.remove(idx); }
            }
        } else if let Some(order) = next_dir {
            st.sorts.push(super::GridSortState::new(col_id, order));
        }
    } else {
        st.sorts.clear();
        if let Some(order) = next_dir {
            st.sorts.push(super::GridSortState::new(col_id, order));
        }
    }
    st.cached_projection = None;
}).sorts;
    if let Some(cb) = &shared.callbacks.on_sort {
        cb(sa, next_sorts.first(), tx);
    }
}
