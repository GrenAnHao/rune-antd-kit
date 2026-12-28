//! Data rows, `colSpan`/`rowSpan` merge bands, expandable rows, hierarchical `tree-data`,
//! virtualized rows, and summary rows for [`Table`](super::Table).

use std::rc::Rc;

use antd_primitives::dnd::{DndHandle, SortableDragStyle};
use rune::{Anim, Color, Cursor, El, ScrollPos, ScrollSpec, Transition, TxHandler, col, el, icon, row};
use rune::el::GrowthSpec;

use crate::context::UiCtx;
use crate::data_display::overlay_scrollbar::OverlayScrollBarHandles;
use crate::data_display::table_column::{
    ColumnWidth, TableCellSpan, TableColumn, TablePart, TableSelectionType,
};
use crate::data_display::tooltip::Tooltip;
use crate::data_entry::{Checkbox, Radio};
use crate::icons;
use crate::primitives::{MotionPrimitives, Slot};
use crate::types::Placement;

use super::table_drag::{apply_col_drag_cell_chrome, update_table_state};
use super::table_expand::{FlatRowEntry, TableExpandIconProps};
use super::table_header::{TableBodyEnv, render_unified_header_cells, slot_sized_el};
use super::table_sticky::{
    ResolvedColumnSlot, TableSlotKind, TableSummaryRow, apply_sticky_cell_chrome,
    build_summary_cell_el, slots_to_grid_tracks,
};

/// Renders one data row (plus optional expandable detail child row right beneath it).
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_data_row<T: 'static>(
    cx: &UiCtx,
    entry: &FlatRowEntry<'_, T>,
    row_idx: usize,
    slots: &[ResolvedColumnSlot<T>],
    env: &TableBodyEnv<T>,
) -> El {
    let theme = cx.theme();
    let rk = entry.key.clone();
    let is_sel = env.selected_keys.iter().any(|k| k == &rk);
    let is_exp = env.expanded_keys.iter().any(|k| k == &rk);
    let row_bg = if is_sel {
        theme.primary.bg
    } else {
        theme.color_bg_container
    };
    let row_disabled = env
        .selection_cfg
        .as_ref()
        .and_then(|s| s.get_disabled.as_ref())
        .is_some_and(|f| f(entry.item));

    let row_drag_active = env.draggable_rows && env.row_dnd.as_ref().is_some_and(DndHandle::is_dragging);

    let mut row_el = row()
        .key(format!("{}/row-{}", env.key, rk))
        .w_full()
        .min_h(env.row_min_h)
        .fill(row_bg)
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.color_border_secondary);
    if !row_drag_active {
        row_el = row_el.hover_fill(if is_sel {
            theme.primary.bg_hover
        } else {
            env.row_hover_bg
        });
    }

    let mut first_data_seen = false;
    let mut c_idx = 0usize;
    while c_idx < slots.len() {
        let slot = &slots[c_idx];
        let mut span = TableCellSpan::default();
        if let TableSlotKind::Data(col_def) = &slot.kind
            && let Some(on_cell) = &col_def.on_cell
        {
            span = on_cell(entry.item, row_idx);
        }
        if span.col_span == 0 || span.row_span == 0 {
            c_idx += 1;
            continue;
        }
        let end_idx = (c_idx + span.col_span).min(slots.len());
        let cell = render_cell_content(
            cx,
            entry,
            row_idx,
            slot,
            &slots[c_idx..end_idx],
            span,
            &mut first_data_seen,
            is_sel,
            is_exp,
            row_disabled,
            row_bg,
            false,
            env,
        );
        row_el = row_el.child(cell);
        c_idx = end_idx;
    }

    let styled_row = env.parts.apply_part(TablePart::Row, row_el, theme);
    let styled_row = if env.draggable_rows
        && let Some(ref sc) = env.row_sortable
    {
        let row_item = sc.item(&rk).drag_style(SortableDragStyle::Lift);
        if env.has_drag_handle_col {
            row_item.attach_node(styled_row, theme)
        } else {
            row_item.attach_draggable_node(styled_row, theme)
        }
    } else {
        styled_row
    };

    // Optional expandable detail row (`expandedRowRender`)
    let can_expand_detail = env.expandable.as_ref().is_some_and(|ex| {
        ex.expanded_row_render.is_some()
            && ex.row_expandable.as_ref().is_none_or(|pred| pred(entry.item))
    });
    if can_expand_detail
        && let Some(ex) = &env.expandable
        && let Some(render_fn) = &ex.expanded_row_render
    {
        let detail = if is_exp {
            el().key(format!("{}/exp-row-{}", env.key, rk))
                .w_full()
                .px(env.cell_pad_x + 24.0)
                .py(env.cell_pad_y)
                .fill(theme.color_fill_alter)
                .border_sides([0.0, 0.0, 1.0, 0.0], theme.color_border_secondary)
                .child(render_fn(entry.item, row_idx, cx))
        } else {
            el().w_full()
        };
        let disc = MotionPrimitives::animated_disclosure_box(detail, is_exp, theme)
            .key(format!("{}/exp-disc-{}", env.key, rk));
        return col().w_full().gap(0.0).child(styled_row).child(disc);
    }

    styled_row
}

#[allow(clippy::too_many_arguments)]
fn render_cell_content<T: 'static>(
    cx: &UiCtx,
    entry: &FlatRowEntry<'_, T>,
    row_idx: usize,
    slot: &ResolvedColumnSlot<T>,
    span_slots: &[ResolvedColumnSlot<T>],
    span: TableCellSpan,
    first_data_seen: &mut bool,
    is_sel: bool,
    is_exp: bool,
    row_disabled: bool,
    row_bg: Color,
    grid_mode: bool,
    env: &TableBodyEnv<T>,
) -> El {
    let theme = cx.theme();
    let table_loc = &cx.locale().table;
    let rk = entry.key.clone();
    let row_drag_active =
        env.draggable_rows && env.row_dnd.as_ref().is_some_and(DndHandle::is_dragging);
    let hover_bg = if is_sel {
        theme.primary.bg_hover
    } else {
        env.row_hover_bg
    };

    let mut cell = if grid_mode {
        row().min_h(env.row_min_h)
    } else {
        slot_sized_el(slot, span_slots, env.has_flex_without_scroll)
    }
    .px(env.cell_pad_x)
    .py(env.cell_pad_y)
    .center_y();
    if span.col_span > 1 {
        cell = cell.column_span(span.col_span);
    }
    if span.row_span > 1 {
        cell = cell.row_span(span.row_span);
    }
    if grid_mode {
        cell = cell
            .border_sides(
                [0.0, if env.bordered { 1.0 } else { 0.0 }, 1.0, 0.0],
                theme.color_border_secondary,
            )
            .border_layout()
            .transition(Transition::none())
            .frame_motion(Anim::INSTANT);
        if span.row_span == 1 && !row_drag_active {
            cell = cell.hover_fill(hover_bg);
        }
    } else if env.bordered {
        cell = cell.border_sides([0.0, 1.0, 0.0, 0.0], theme.color_border_secondary);
    }

    match &slot.kind {
        TableSlotKind::Expand => {
            let can_expand = entry.has_children
                || env.expandable.as_ref().is_some_and(|ex| {
                    ex.expanded_row_render.is_some()
                        && ex.row_expandable.as_ref().is_none_or(|pred| pred(entry.item))
                });
            if grid_mode {
                cell = cell.fill(row_bg);
            }
            cell = cell.center();
            if can_expand {
                let btn = build_expand_button(cx, &rk, entry.depth, is_exp, true, env);
                cell = cell.child(btn);
            }
            cell = apply_sticky_cell_chrome(cell, slot, row_bg, theme, true, env.bordered);
            env.parts.apply_part(TablePart::Cell, cell, theme)
        }
        TableSlotKind::Selection => {
            let is_radio = env
                .selection_cfg
                .as_ref()
                .is_some_and(|s| s.selection_type == TableSelectionType::Radio);
            let check_strictly = env
                .selection_cfg
                .as_ref()
                .is_none_or(|s| s.check_strictly);
            let indeterminate = if !is_radio && !check_strictly && !entry.descendant_keys.is_empty()
            {
                let any_desc = entry
                    .descendant_keys
                    .iter()
                    .any(|dk| env.selected_keys.iter().any(|sk| sk == dk));
                let all_desc = entry
                    .descendant_keys
                    .iter()
                    .all(|dk| env.selected_keys.iter().any(|sk| sk == dk));
                (!is_sel && any_desc) || (is_sel && !all_desc)
            } else {
                false
            };

            let ctrl = if is_radio {
                let mut rd = Radio::new(format!("{}/sel-{}", env.key, rk), "", is_sel)
                    .disabled(row_disabled);
                if !row_disabled {
                    rd = rd.on_press_handler(make_row_selection_handler(
                        rk.clone(),
                        entry.descendant_keys.clone(),
                        true,
                        env,
                    ));
                }
                rd.build(cx).label(rk)
            } else {
                let mut cb = Checkbox::new(format!("{}/sel-{}", env.key, rk), is_sel)
                    .indeterminate(indeterminate)
                    .disabled(row_disabled)
                    .aria_label(rk);
                if !row_disabled {
                    cb = cb.on_press_handler(make_row_selection_handler(
                        entry.key.clone(),
                        entry.descendant_keys.clone(),
                        false,
                        env,
                    ));
                }
                cb.build(cx)
            };

            if grid_mode {
                cell = cell.fill(row_bg);
            }
            cell = cell.center().child(ctrl);
            cell = apply_sticky_cell_chrome(cell, slot, row_bg, theme, true, env.bordered);
            let c_part = env.parts.apply_part(TablePart::SelectionCell, cell, theme);
            env.parts.apply_part(TablePart::Cell, c_part, theme)
        }
        TableSlotKind::Data(col_def) => {
            if col_def.drag_handle {
                let mut handle = el()
                    .key(format!("{}/drag-handle-{}", env.key, rk))
                    .size(24.0, 24.0)
                    .center()
                    .radius(theme.border_radius_sm)
                    .hover_fill(theme.color_fill_tertiary)
                    .child(icon(&icons::MENU, 14.0).color(theme.color_text_tertiary));
                if env.draggable_rows
                    && let Some(ref sc) = env.row_sortable
                {
                    handle = sc
                        .item(&rk)
                        .drag_style(SortableDragStyle::Lift)
                        .attach_handle(handle);
                }
                if grid_mode {
                    cell = cell.fill(row_bg);
                }
                cell = cell.center().child(handle);
                cell = apply_sticky_cell_chrome(cell, slot, row_bg, theme, true, env.bordered);
                return env.parts.apply_part(TablePart::Cell, cell, theme);
            }

            let is_grid_auto = grid_mode && matches!(slot.width, ColumnWidth::Auto);
            let mut content = (col_def.render)(entry.item, row_idx, cx);
            if env.draggable_rows && !env.has_drag_handle_col {
                content = content.selectable(false);
            }
            if let Some(tip_fn) = &col_def.ellipsis_tooltip {
                let tip_el = tip_fn(entry.item, row_idx, cx);
                let mut tip = Tooltip::new(
                    format!("{}/cell-tip-{}-{}", env.key, col_def.key, rk),
                    Slot::render(move |_| tip_el.clone()),
                    content,
                )
                .placement(Placement::Top)
                .build(cx);
                if !is_grid_auto {
                    tip = tip.grow(1.0).min_w(0.0);
                }
                content = tip;
            } else if col_def.ellipsis
                && col_def.ellipsis_show_title
                && let Some(s) = col_def.text_sort_key.as_ref()
            {
                let mut tip = Tooltip::new(
                    format!("{}/cell-tip-{}-{}", env.key, col_def.key, rk),
                    s(entry.item),
                    content,
                )
                .placement(Placement::Top)
                .build(cx);
                if !is_grid_auto {
                    tip = tip.grow(1.0).min_w(0.0);
                }
                content = tip;
            }

            if !*first_data_seen && env.has_tree_data {
                *first_data_seen = true;
                let indent = el().w(entry.depth as f32 * env.indent_size).h(1.0);
                let tree_exp = if entry.has_children {
                    build_expand_button(cx, &rk, entry.depth, is_exp, true, env)
                } else {
                    el().w(22.0).h(22.0)
                };
                let content_wrap = if is_grid_auto {
                    el().shrink_by(0.0).child(content)
                } else {
                    el().grow(1.0).min_w(0.0).child(content)
                };
                cell = cell
                    .gap(4.0)
                    .child(indent)
                    .child(tree_exp)
                    .child(content_wrap);
            } else {
                cell = cell.child(content);
            }
            let is_sorted_col = env.multi_sorts.iter().any(|s| s.column_key == col_def.key);
            let cell_bg = if is_sorted_col && !is_sel {
                theme.color_fill_alter
            } else {
                row_bg
            };
            if grid_mode || (is_sorted_col && !is_sel) {
                cell = cell.fill(cell_bg);
            }
            let _ = table_loc;
            cell = apply_sticky_cell_chrome(cell, slot, cell_bg, theme, true, env.bordered);
            if env.draggable_columns {
                cell = apply_col_drag_cell_chrome(
                    cell,
                    &env.key,
                    &col_def.key,
                    false,
                    cell_bg,
                    env.col_sortable.as_ref(),
                    &env.visible_col_keys,
                    theme,
                );
            }
            env.parts.apply_part(TablePart::Cell, cell, theme)
        }
    }
}

fn build_expand_button<T: 'static>(
    cx: &UiCtx,
    rk: &str,
    depth: usize,
    is_exp: bool,
    expandable: bool,
    env: &TableBodyEnv<T>,
) -> El {
    let theme = cx.theme();
    let table_loc = &cx.locale().table;
    let base = if let Some(custom_fn) = env.expandable.as_ref().and_then(|ex| ex.expand_icon.as_ref()) {
        custom_fn(
            &TableExpandIconProps {
                expanded: is_exp,
                expandable,
                row_key: rk.to_owned(),
                depth,
            },
            cx,
        )
    } else {
        el().size(18.0, 18.0)
            .center()
            .radius(theme.border_radius_sm)
            .border(1.0, theme.color_border)
            .fill(theme.color_bg_container)
            .child(
                icon(
                    if is_exp { &icons::MINUS } else { &icons::PLUS },
                    10.0,
                )
                .color(theme.color_text_secondary),
            )
    };

    let st_e = env.store.clone();
    let sc_e = env.scope.clone();
    let tk_e = env.key.clone();
    let rk_e = rk.to_owned();
    let on_exp = env.expandable.as_ref().and_then(|ex| ex.on_expand.clone());
    let on_chg = env
        .expandable
        .as_ref()
        .and_then(|ex| ex.on_expanded_rows_change.clone());
    let controlled = env
        .expandable
        .as_ref()
        .is_some_and(|ex| ex.expanded_row_keys.is_some());

    let btn = base
        .key(format!("{}/exp-btn-{}", env.key, rk))
        .role("button")
        .label(if is_exp {
            table_loc.collapse.clone()
        } else {
            table_loc.expand.clone()
        })
        .expanded(is_exp)
        .focusable(true)
        .keyboard_focus_only()
        .cursor(Cursor::Pointer)
        .on_press(TxHandler::from_erased(move |mut s, tx| {
            let next_keys = update_table_state(&st_e, &sc_e, &tk_e, |st| {
                st.seeded_expand = true;
                if !controlled {
                    if let Some(pos) = st.expanded_keys.iter().position(|k| k == &rk_e) {
                        st.expanded_keys.remove(pos);
                    } else {
                        st.expanded_keys.push(rk_e.clone());
                    }
                }
                st.expanded_keys.clone()
            });
            if let Some(f) = &on_exp {
                f(s.reborrow(), !is_exp, &rk_e, tx);
            }
            if let Some(f) = &on_chg {
                f(s, &next_keys, tx);
            }
        }));
    env.parts.apply_part(TablePart::ExpandIcon, btn, theme)
}

fn make_row_selection_handler<T: 'static>(
    rk: String,
    descendants: Vec<String>,
    is_radio: bool,
    env: &TableBodyEnv<T>,
) -> TxHandler {
    if let Some(th) = &env.on_toggle_row {
        let th = th.clone();
        let rk_cb = rk;
        return TxHandler::from_erased(move |s, tx| th(s, &rk_cb, tx));
    }
    let st_s = env.store.clone();
    let sc_s = env.scope.clone();
    let tk_s = env.key.clone();
    let check_strictly = env.selection_cfg.as_ref().is_none_or(|c| c.check_strictly);
    let on_chg = env.selection_cfg.as_ref().and_then(|c| c.on_change.clone());

    TxHandler::from_erased(move |s, tx| {
        let next = update_table_state(&st_s, &sc_s, &tk_s, |st| {
            st.seeded_selection = true;
            if is_radio {
                st.selected_keys = vec![rk.clone()];
            } else if !check_strictly && !descendants.is_empty() {
                let currently_on = st.selected_keys.iter().any(|k| k == &rk);
                let mut group = vec![rk.clone()];
                group.extend(descendants.iter().cloned());
                if currently_on {
                    st.selected_keys.retain(|k| !group.iter().any(|g| g == k));
                } else {
                    for g in group {
                        if !st.selected_keys.iter().any(|k| k == &g) {
                            st.selected_keys.push(g);
                        }
                    }
                }
            } else if let Some(pos) = st.selected_keys.iter().position(|k| k == &rk) {
                st.selected_keys.remove(pos);
            } else {
                st.selected_keys.push(rk.clone());
            }
            st.selected_keys.clone()
        });
        if let Some(f) = &on_chg {
            f(s, &next, tx);
        }
    })
}

/// Checks if any cell across `entries` requests `row_span > 1` so we know whether span-band layout is needed.
pub(crate) fn body_has_row_spans<T: 'static>(
    entries: &[FlatRowEntry<'_, T>],
    slots: &[ResolvedColumnSlot<T>],
) -> bool {
    for (r_idx, e) in entries.iter().enumerate() {
        for slot in slots {
            if let TableSlotKind::Data(col_def) = &slot.kind
                && let Some(on_cell) = &col_def.on_cell
                && on_cell(e.item, r_idx).row_span > 1
            {
                return true;
            }
        }
    }
    false
}

/// Renders rows supporting arbitrary `colSpan` and `rowSpan` merging (`colspan-rowspan.tsx`)
/// on a shared CSS Grid so multi-line spanned cells distribute height cleanly across rows.
pub(crate) fn render_spanned_body<T: 'static>(
    cx: &UiCtx,
    entries: &[FlatRowEntry<'_, T>],
    slots: &[ResolvedColumnSlot<T>],
    env: &TableBodyEnv<T>,
) -> El {
    let theme = cx.theme();
    if slots.is_empty() {
        return el().w_full();
    }
    let tracks = slots_to_grid_tracks(slots);
    let grid = el()
        .w_full()
        .fill(theme.color_bg_container)
        .grid_columns(&tracks)
        .instant_changes()
        .instant_entrances()
        .child_exit(Transition::none())
        .transition(Transition::none())
        .frame_motion(Anim::INSTANT);
    let (grid, _) = append_grid_data_rows(cx, grid, entries, slots, 0, false, env);
    grid
}

/// Renders header, top/bottom summary rows, and body (or empty state) on a single shared CSS Grid.
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_unified_grid_table<T: 'static>(
    cx: &UiCtx,
    raw_columns: &[TableColumn<T>],
    slots: &[ResolvedColumnSlot<T>],
    show_header: bool,
    top_summaries: &[TableSummaryRow],
    entries: &[FlatRowEntry<'_, T>],
    empty_el: Option<El>,
    bottom_summaries: &[TableSummaryRow],
    total_col_w: f32,
    env: &TableBodyEnv<T>,
) -> El {
    let theme = cx.theme();
    let n_cols = slots.len();
    if n_cols == 0 {
        return empty_el.unwrap_or_else(|| el().w_full());
    }
    let tracks = slots_to_grid_tracks(slots);
    let mut grid = el()
        .w_full()
        .fill(theme.color_bg_container)
        .grid_columns(&tracks)
        .instant_changes()
        .instant_entrances()
        .child_exit(Transition::none())
        .transition(Transition::none())
        .frame_motion(Anim::INSTANT);
    if total_col_w > 0.0 {
        grid = grid.min_w(total_col_w);
    }
    if env.draggable_columns
        && let Some(ref col_dnd) = env.col_dnd
    {
        grid = col_dnd.attach_container(grid);
    }

    let mut next_row = 0usize;
    if show_header {
        let (g, hdr_rows) = render_unified_header_cells(cx, grid, raw_columns, slots, env);
        grid = g;
        next_row = hdr_rows;
    }
    if !top_summaries.is_empty() {
        let (g, r) = append_grid_summary_rows(cx, grid, top_summaries, slots, next_row, env);
        grid = g;
        next_row = r;
    }
    if let Some(empty_node) = empty_el {
        grid = grid.child(
            empty_node
                .transition(Transition::none())
                .frame_motion(Anim::INSTANT)
                .grid_place(0, n_cols, next_row, 1),
        );
        next_row += 1;
    } else {
        let (g, r) = append_grid_data_rows(cx, grid, entries, slots, next_row, true, env);
        grid = g;
        next_row = r;
    }
    if !bottom_summaries.is_empty() {
        let (g, _) = append_grid_summary_rows(cx, grid, bottom_summaries, slots, next_row, env);
        grid = g;
    }
    grid
}

fn append_grid_data_rows<T: 'static>(
    cx: &UiCtx,
    mut grid: El,
    entries: &[FlatRowEntry<'_, T>],
    slots: &[ResolvedColumnSlot<T>],
    start_grid_row: usize,
    allow_expand_detail: bool,
    env: &TableBodyEnv<T>,
) -> (El, usize) {
    let theme = cx.theme();
    let n_cols = slots.len();
    let n_entries = entries.len();

    let mut entry_grid_rows = Vec::with_capacity(n_entries);
    let mut cursor = start_grid_row;
    for entry in entries {
        entry_grid_rows.push(cursor);
        cursor += 1;
        if allow_expand_detail
            && env.expandable.as_ref().is_some_and(|ex| {
                ex.expanded_row_render.is_some()
                    && ex.row_expandable.as_ref().is_none_or(|pred| pred(entry.item))
            })
        {
            cursor += 1;
        }
    }

    for (r_idx, entry) in entries.iter().enumerate() {
        let rk = &entry.key;
        let grid_row = entry_grid_rows[r_idx];
        let is_sel = env.selected_keys.iter().any(|k| k == rk);
        let is_exp = env.expanded_keys.iter().any(|k| k == rk);
        let row_bg = if is_sel {
            theme.primary.bg
        } else {
            theme.color_bg_container
        };
        let row_disabled = env
            .selection_cfg
            .as_ref()
            .and_then(|s| s.get_disabled.as_ref())
            .is_some_and(|f| f(entry.item));

        let row_underlay = env.parts.apply_part(
            TablePart::Row,
            el().key(format!("{}/row-{}", env.key, rk))
                .min_h(env.row_min_h)
                .fill(row_bg)
                .border_sides([0.0, 0.0, 1.0, 0.0], theme.color_border_secondary)
                .border_layout()
                .transition(Transition::none())
                .frame_motion(Anim::INSTANT)
                .grid_place(0, n_cols, grid_row, 1),
            theme,
        );
        grid = grid.child(row_underlay);

        let mut first_data_seen = false;
        let mut c_idx = 0usize;
        while c_idx < n_cols {
            let slot = &slots[c_idx];
            let mut span = TableCellSpan::default();
            if let TableSlotKind::Data(col_def) = &slot.kind
                && let Some(on_cell) = &col_def.on_cell
            {
                span = on_cell(entry.item, r_idx);
            }
            if span.col_span == 0 || span.row_span == 0 {
                c_idx += 1;
                continue;
            }
            let end_c = (c_idx + span.col_span).min(n_cols);
            let col_span = (end_c - c_idx).max(1);
            let eff_rs = span.row_span.min(n_entries - r_idx).max(1);
            let end_entry = (r_idx + eff_rs - 1).min(n_entries - 1);
            let grid_row_span = (entry_grid_rows[end_entry] + 1) - grid_row;

            let cell = render_cell_content(
                cx,
                entry,
                r_idx,
                slot,
                &slots[c_idx..end_c],
                TableCellSpan::new(col_span, eff_rs),
                &mut first_data_seen,
                is_sel,
                is_exp,
                row_disabled,
                row_bg,
                true,
                env,
            )
            .grid_place(c_idx, col_span, grid_row, grid_row_span);
            grid = grid.child(cell);
            c_idx = end_c;
        }

        if allow_expand_detail
            && let Some(ex) = &env.expandable
            && let Some(render_fn) = &ex.expanded_row_render
            && ex.row_expandable.as_ref().is_none_or(|pred| pred(entry.item))
        {
            let detail = if is_exp {
                el().key(format!("{}/exp-row-{}", env.key, rk))
                    .w_full()
                    .px(env.cell_pad_x + 24.0)
                    .py(env.cell_pad_y)
                    .fill(theme.color_fill_alter)
                    .border_sides([0.0, 0.0, 1.0, 0.0], theme.color_border_secondary)
                    .border_layout()
                    .child(render_fn(entry.item, r_idx, cx))
            } else {
                el().w_full()
            };
            let disc = MotionPrimitives::animated_disclosure_box(detail, is_exp, theme)
                .key(format!("{}/exp-disc-{}", env.key, rk))
                .grid_place(0, n_cols, grid_row + 1, 1);
            grid = grid.child(disc);
        }
    }

    (grid, cursor)
}

fn append_grid_summary_rows<T: 'static>(
    cx: &UiCtx,
    mut grid: El,
    rows: &[TableSummaryRow],
    slots: &[ResolvedColumnSlot<T>],
    mut grid_row: usize,
    env: &TableBodyEnv<T>,
) -> (El, usize) {
    let theme = cx.theme();
    let bg = theme.color_fill_alter;
    let n_cols = slots.len();
    for srow in rows {
        let underlay = env.parts.apply_part(
            TablePart::Summary,
            el().fill(bg)
                .border_sides([1.0, 0.0, 0.0, 0.0], theme.color_border_secondary)
                .border_layout()
                .transition(Transition::none())
                .frame_motion(Anim::INSTANT)
                .grid_place(0, n_cols, grid_row, 1),
            theme,
        );
        grid = grid.child(underlay);
        let mut col_cursor = 0usize;
        for c in &srow.cells {
            if col_cursor >= n_cols {
                break;
            }
            let span = c.col_span.max(1).min(n_cols - col_cursor);
            let el_c = build_summary_cell_el(
                c,
                col_cursor,
                slots,
                false,
                env.cell_pad_x,
                env.cell_pad_y,
                env.bordered,
                bg,
                true,
                cx,
            )
            .grid_place(col_cursor, span, grid_row, 1);
            grid = grid.child(el_c);
            col_cursor += span;
        }
        grid_row += 1;
    }
    (grid, grid_row)
}

/// Renders virtualized rows via `El::virtual_rows_erased` with optional `scroll_to`.
pub(crate) fn render_virtual_body<T: 'static>(
    row_keys: Vec<String>,
    row_els: Vec<El>,
    scroll_height: f32,
    scroll_to_req: Option<(String, u64)>,
    sb_handles: Option<&Rc<OverlayScrollBarHandles>>,
    env: &TableBodyEnv<T>,
) -> El {
    let keys_rc = Rc::new(row_keys);
    let els_rc = Rc::new(row_els);
    let len = els_rc.len();
    let row_h = env.row_min_h.max(32.0);
    let tk = env.key.clone();
    let keys_k = keys_rc.clone();
    let els_b = els_rc.clone();

    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    keys_rc.hash(&mut h);
    env.selected_keys.hash(&mut h);
    env.expanded_keys.hash(&mut h);
    let ver = h.finish();

    let vlist = col()
        .w_full()
        .growth(GrowthSpec::default())
        .virtual_rows_erased(
            len,
            row_h,
            move |_, i| {
                let rk = keys_k.get(i).map_or("", String::as_str);
                std::borrow::Cow::Owned(format!("{tk}/row-{rk}"))
            },
            move |_, i| els_b.get(i).cloned().unwrap_or_else(|| el().w_full().h(row_h)),
        )
        .virtual_rows_version(ver)
        .virtual_overscan(0.5, 0.25);

    let vp_key = format!("{}/virtual-body", env.key);
    let mut scroller = col()
        .key(vp_key)
        .w_full()
        .h(scroll_height)
        .scroll(ScrollSpec { stick_bottom: false });

    if let Some((target, seq)) = scroll_to_req
        && !target.is_empty()
    {
        let st_s = env.store.clone();
        let sc_s = env.scope.clone();
        let tk_s = env.key.clone();
        let sentinel = el()
            .key(format!("{}/scroll-req-{seq}", env.key))
            .size(0.0, 0.0)
            .on_layout_any(move |_, tx| {
                let jump = update_table_state(&st_s, &sc_s, &tk_s, |st| {
                    let req = Some((target.clone(), seq));
                    if st.last_scroll_req != req {
                        st.last_scroll_req = req;
                        true
                    } else {
                        false
                    }
                });
                if jump {
                    tx.scroll_key_to(format!("{tk_s}/row-{target}"), 0.0);
                } else {
                    tx.live_only();
                }
            });
        scroller = scroller.child(sentinel);
    }
    scroller = scroller.child(vlist);

    if let Some(h) = sb_handles {
        let hs = Rc::clone(h);
        let hl = Rc::clone(h);
        scroller = scroller
            .chain_scroll_offset(move |pos: ScrollPos| hs.sync_v(pos))
            .on_layout_any(move |r, tx| {
                hl.set_body_rect(r);
                tx.live_only();
            });
    }

    scroller
}

/// Builds summary rows (`TableSummaryRow`).
pub(crate) fn render_summary_rows<T: 'static>(
    cx: &UiCtx,
    rows: &[TableSummaryRow],
    slots: &[ResolvedColumnSlot<T>],
    env: &TableBodyEnv<T>,
) -> Vec<El> {
    let theme = cx.theme();
    let bg = theme.color_fill_alter;
    let mut out = Vec::with_capacity(rows.len());
    for srow in rows {
        let mut r = row().w_full().fill(bg);
        let mut col_cursor = 0usize;
        for c in &srow.cells {
            if col_cursor >= slots.len() {
                break;
            }
            let el_c = build_summary_cell_el(
                c,
                col_cursor,
                slots,
                !env.has_flex_without_scroll,
                env.cell_pad_x,
                env.cell_pad_y,
                env.bordered,
                bg,
                false,
                cx,
            );
            col_cursor += c.col_span.max(1);
            r = r.child(el_c);
        }
        out.push(env.parts.apply_part(TablePart::Summary, r, theme));
    }
    out
}
