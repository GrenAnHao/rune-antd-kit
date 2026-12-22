//! Virtual row and cell rendering: data rows, group rows, master-detail panels, system columns
//! (drag handle, checkbox, row number), typed cells, visual cells, and inline cell templates.

use std::cell::RefCell;
use std::rc::Rc;

use rune::{
    Align, Anim, Beat, Color, Cursor, Drag, DragHandler, Easing, El, Sequence, TextStyle,
    Transition, Tx, TxHandler, el, row, text,
};

use antd_primitives::context::UiCtx;
use antd_primitives::icons::{AntIcon, CARET_DOWN, PLUS, RIGHT};
use antd_tokens::theme::AntTheme;

use super::editing::{
    build_inline_cell_editor, handle_cell_click, handle_cell_range_drag, handle_fill_drag,
    start_edit_cell,
};
use super::row_model::DisplayRowRef;
use super::state::RangeDragState;
use super::system_cells::{build_drag_handle_cell, build_row_checkbox_cell};
use super::types::RowRenderSnap;
use super::virtual_body::RowFonts;
use super::visual_cells::render_visual_cell;
use super::{
    DataGridPart, GridAlign, GridPalette, GridShared, GridStoreState, ResolvedColumn,
    grid_cell_key, grid_cell_pair_key, grid_row_element_key, normalized_cell_range,
};

fn cached_row_render_snap<T: 'static>(shared: &GridShared<T>) -> Rc<RowRenderSnap> {
    let rev = shared.store.scope_revision(&shared.scope);
    if let Some((cached_rev, snap)) = shared.row_render_snap.borrow().as_ref()
        && *cached_rev == rev
    {
        return Rc::clone(snap);
    }
    let snap = shared
        .store
        .read_with::<GridStoreState, _>(&shared.scope, &shared.key, |st| {
            let ranges: Rc<[((usize, usize), (usize, usize))]> =
                if shared.cell_selection && (st.cell_range.is_some() || !st.cell_ranges.is_empty()) {
                    Rc::from(st.normalized_cell_ranges())
                } else {
                    Rc::from([])
                };
            let drag = st.range_drag.active.then(|| st.range_drag.clone());
            RowRenderSnap {
                selection_empty: st.selection.is_selection_empty(),
                active_cell: st.active_cell,
                cell_ranges: ranges,
                editing: st.editing.as_ref().map(|e| (e.display_row, Rc::from(e.column_id.as_str()))),
                row_edit_row: st.row_editing.as_ref().map(|r| r.display_row),
                range_drag: drag,
                menu_open: st.open_context_menu.is_some() || st.open_column_menu.is_some(),
            }
        })
        .unwrap_or_else(|| RowRenderSnap {
            selection_empty: true,
            active_cell: None,
            cell_ranges: Rc::from([]),
            editing: None,
            row_edit_row: None,
            range_drag: None,
            menu_open: false,
        });
    let rc = Rc::new(snap);
    *shared.row_render_snap.borrow_mut() = Some((rev, Rc::clone(&rc)));
    rc
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_virtual_row<T: 'static>(
    base_cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    palette: &GridPalette,
    theme_rc: &Rc<AntTheme>,
    locale_rc: &Rc<antd_tokens::locale::AntLocale>,
    fonts: &RowFonts,
    display_idx: usize,
    total_cols_w: f32,
) -> El {
    let Some(node) = shared.display.node_at(display_idx) else {
        return el().h(shared.row_height).w_full();
    };
    // Server-side grouped infinite rows resolve Group entries lazily from cached blocks.
    if let Some(lookup) = &shared.infinite_group_lookup
        && let Some(group) = lookup(display_idx)
    {
        let expanded = shared
            .store
            .read_with::<GridStoreState, _>(&shared.scope, &shared.key, |st| {
                st.server_group_keys.len() >= group.path.len()
                    && st.server_group_keys[..group.path.len()] == group.path[..]
            })
            .unwrap_or(false);
        let row_key_id = shared
            .row_key_at(display_idx, None)
            .unwrap_or_else(|| format!("i{display_idx}"));
        let rendered = super::cell_rows::build_server_group_row(
            base_cx, shared, palette, theme_rc, locale_rc, display_idx, &row_key_id, &group,
            expanded, total_cols_w,
        );
        return shared.parts.apply_part(DataGridPart::Row, rendered, theme_rc);
    }
    let rendered = match node {
        DisplayRowRef::Group(g) => {
            super::cell_rows::build_group_row(
                base_cx, shared, palette, theme_rc, locale_rc, display_idx, g.depth,
                &g.group_key, &g.group_label, g.expanded, g.child_count, &g.agg_values, total_cols_w,
            )
        }
        DisplayRowRef::GroupFooter(f) => {
            super::cell_rows::build_group_footer_row(
                base_cx, shared, palette, theme_rc, locale_rc, display_idx, f.depth,
                &f.group_key, &f.group_label, &f.agg_values, total_cols_w,
            )
        }
        DisplayRowRef::GrandTotal(agg_values) => {
            super::cell_rows::build_grand_total_row(
                base_cx, shared, palette, theme_rc, locale_rc, display_idx, agg_values, total_cols_w,
            )
        }
        DisplayRowRef::Detail { orig_idx, height } => {
            super::cell_rows::build_detail_row(base_cx, shared, palette, orig_idx, display_idx, height, total_cols_w)
        }
        DisplayRowRef::Data { orig_idx, depth, has_children, expanded, tree_parent } => {
            build_data_row(
                base_cx, shared, palette, fonts, display_idx, orig_idx,
                depth, has_children, expanded, tree_parent, total_cols_w,
            )
        }
    };
    shared.parts.apply_part(DataGridPart::Row, rendered, theme_rc)
}

#[derive(Clone, Copy)]
enum RowGroupKind {
    Left,
    Center,
    Right,
}

fn resolve_col_at_x<'a, T>(
    cols: &'a [ResolvedColumn<T>],
    lead_offset: f32,
    local_x: f32,
) -> Option<(usize, &'a ResolvedColumn<T>)> {
    if local_x < lead_offset {
        return None;
    }
    let mut x = lead_offset;
    for col in cols {
        let next_x = x + col.width;
        if local_x < next_x {
            return Some((col.visual_col, col));
        }
        x = next_x;
    }
    None
}

fn group_columns<T>(shared: &GridShared<T>, kind: RowGroupKind) -> &[ResolvedColumn<T>] {
    match kind {
        RowGroupKind::Left => shared.left_columns(),
        RowGroupKind::Center => shared.visible_center_columns(),
        RowGroupKind::Right => shared.right_columns(),
    }
}

#[allow(clippy::too_many_arguments)]
fn attach_group_context_menu<T: 'static>(
    mut group: El,
    shared: &Rc<GridShared<T>>,
    display_idx: usize,
    is_disabled: bool,
    group_kind: RowGroupKind,
    lead_offset: f32,
) -> El {
    if is_disabled {
        return group;
    }
    if (shared.selectable || shared.cell_selection) && shared.builtin_context_menu {
        let sh_ctx = Rc::clone(shared);
        group = group.on_secondary_press_local_handler(rune::PointerHandler::from_erased(move |_, ev, _| {
            let cols = group_columns(&sh_ctx, group_kind);
            let Some((col_idx, col_res)) = resolve_col_at_x(cols, lead_offset, ev.x) else {
                return;
            };
            let cid_ctx = col_res.def.id.clone();
            let win = ev.window();
            sh_ctx.update(|st| {
                st.context_cell = Some((display_idx, col_idx));
                st.open_context_menu = Some((display_idx, col_idx, cid_ctx.clone(), win.x, win.y));
                if sh_ctx.cell_selection {
                    let inside = st.cell_in_any_range(display_idx, col_idx);
                    if !inside && !sh_ctx.is_display_row_disabled(display_idx) {
                        st.active_cell = Some((display_idx, col_idx));
                        st.set_single_cell_range((display_idx, col_idx), (display_idx, col_idx));
                    }
                } else if sh_ctx.selectable
                    && !st.selection.is_selected(display_idx)
                    && !sh_ctx.is_display_row_disabled(display_idx)
                {
                    st.selection.select_only(display_idx);
                }
            });
        }));
    }
    group
}

#[allow(clippy::too_many_arguments)]
fn build_data_row<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    palette: &GridPalette,
    fonts: &RowFonts,
    display_idx: usize,
    orig_idx: usize,
    depth: u32,
    has_children: bool,
    expanded: bool,
    _tree_parent: Option<usize>,
    total_cols_w: f32,
) -> El {
    let idle_drag = RangeDragState::default();
    let snap = cached_row_render_snap(shared);
    let is_selected = if shared.selectable && !snap.selection_empty {
        shared
            .store
            .read_with::<GridStoreState, _>(&shared.scope, &shared.key, |st| {
                st.selection.is_selected(display_idx)
            })
            .unwrap_or(false)
    } else {
        false
    };
    let range_drag = snap.range_drag.as_ref().unwrap_or(&idle_drag);
    let is_editing = snap.editing.is_some() || snap.row_edit_row.is_some();
    let editing_row = snap.row_edit_row.or_else(|| snap.editing.as_ref().map(|(r, _)| *r));
    let editing_col_id = if snap.row_edit_row.is_some() {
        None
    } else {
        snap.editing.as_ref().map(|(_, c)| c.as_ref())
    };
    let batch_non_empty = !shared.batch_edits.borrow().is_empty();
    let copy_flash_active = shared.copy_flash.borrow().is_active();

    shared
        .rows
        .with_row(orig_idx, |row_item| {
            let row_id = shared.row_key_at(orig_idx, Some(row_item)).unwrap_or_default();
            let is_disabled = shared
                .is_row_disabled
                .as_ref()
                .is_some_and(|pred| pred(row_item, orig_idx));
            let row_style = shared.row_style.as_ref().and_then(|f| f(row_item, orig_idx));

            let base_bg = if is_disabled {
                palette.row_disabled_bg
            } else if is_selected {
                palette.row_selected_bg
            } else if shared.striped && display_idx % 2 == 1 {
                palette.row_striped_bg
            } else {
                palette.row_bg
            };
            let eff_bg = row_style.and_then(|s| s.bg).unwrap_or(base_bg);
            let pinned_bg = if eff_bg.a < 0.999 {
                antd_tokens::types::alpha_over(eff_bg, palette.row_bg)
            } else {
                eff_bg
            };
            let hover_bg = if is_disabled {
                eff_bg
            } else if is_selected {
                palette.row_selected_hover_bg
            } else {
                palette.row_hover_bg
            };

            let row_h = shared.row_height;
            let row_cx = shared.has_render_cols.then(|| cx.with_scope(&format!("row-{row_id}")));

            let (row_label, col0_text) = match shared.columns.first() {
                None => (String::new(), None),
                Some(col0) => {
                    if col0.def.render.is_some() && !col0.def.enable_cell_change_flash {
                        (row_id.clone(), None)
                    } else {
                        let txt = col0.def.extract_text(row_item, orig_idx);
                        (txt.clone(), Some(txt))
                    }
                }
            };

            let mut row_el = row()
                .key(grid_row_element_key(&shared.key, &row_id))
                .min_w(total_cols_w)
                .w_full()
                .h(row_h)
                .shrink_by(0.0)
                .fill(eff_bg)
                .transition(Transition::none())
                .frame_motion(Anim::INSTANT)
                .hover_group_pointer()
                .role("row")
                .label(row_label)
                .row_index(display_idx)
                .a11y_selected(is_selected)
                .disabled(is_disabled);
            if !is_disabled {
                row_el = row_el.hover_fill(hover_bg);
            }
            if shared.bordered {
                row_el = row_el.border_sides([0.0, 0.0, 1.0, 0.0], palette.border_color);
            }

            let ctx = RowCellCtx {
                cx,
                shared,
                palette,
                font_base: &fonts.base,
                font_base_bold: &fonts.base_bold,
                font_tabular: &fonts.tabular,
                font_tabular_bold: &fonts.tabular_bold,
                font_tabular_sm: &fonts.tabular_sm,
                row_cx: row_cx.as_ref(),
                row_item,
                row_id: &row_id,
                display_idx,
                orig_idx,
                active_cell: snap.active_cell,
                cell_ranges: snap.cell_ranges.as_ref(),
                is_disabled,
                row_style_fg: row_style.and_then(|s| s.fg),
                row_style_bold: row_style.and_then(|s| s.bold),
                is_editing: is_editing && editing_row == Some(display_idx),
                editing_col: editing_col_id,
                grid_editing: is_editing,
                range_drag,
                menu_open: snap.menu_open,
                row_selected: is_selected,
                batch_non_empty,
                copy_flash_active,
                col0_text: RefCell::new(col0_text),
                row_h,
                depth,
                has_children,
                expanded,
            };
            let sortable_item = shared
                .row_dnd
                .as_ref()
                .map(|(_, sc)| sc.item(&orig_idx.to_string()));

            let sys_w = shared.sys_w;
            let left_cols = shared.left_columns();
            if sys_w > 0.0 || !left_cols.is_empty() {
                let mut left_group = row()
                    .key(format!("{}-r-{row_id}-left", shared.key))
                    .h(row_h)
                    .shrink_by(0.0)
                    .fill(pinned_bg)
                    .border_sides([0.0, 1.0, 0.0, 0.0], palette.border_color);
                if shared.allow_h {
                    left_group = left_group.sticky_left(0.0);
                }
                if sys_w > 0.0 {
                    if shared.draggable_rows {
                        let handle = build_drag_handle_cell(cx, shared, display_idx, row_h, pinned_bg, palette);
                        left_group = left_group.child(match &sortable_item {
                            Some(it) => it.attach_handle(handle),
                            None => handle,
                        });
                    }
                    if shared.show_checkbox_col {
                        left_group = left_group.child(build_row_checkbox_cell(cx, shared, display_idx, is_selected, is_disabled, row_h));
                    }
                    if shared.show_row_numbers {
                        left_group = left_group.child(
                            row()
                                .key(format!("{}-rn-{row_id}", shared.key))
                                .w(46.0)
                                .h(row_h)
                                .shrink_by(0.0)
                                .center()
                                .fill(pinned_bg)
                                .child(
                                    text(format!("{}", shared.pagination_page_offset + display_idx + 1))
                                        .font(fonts.tabular_sm.clone())
                                        .color(cx.theme().color_text_tertiary),
                                ),
                        );
                    }
                }
                for c in left_cols {
                    left_group = left_group.child(build_body_cell(&ctx, c));
                }
                left_group = attach_group_context_menu(
                    left_group,
                    shared,
                    display_idx,
                    is_disabled,
                    RowGroupKind::Left,
                    sys_w,
                );
                row_el = row_el.child(left_group);
            }

            let center_cols = shared.visible_center_columns();
            let has_center = !center_cols.is_empty() || (shared.virtual_columns && !shared.center_columns().is_empty());
            if has_center {
                let mut center_group = row()
                    .key(format!("{}-r-{row_id}-center", shared.key))
                    .h(row_h)
                    .shrink_by(0.0);
                let center_lead = if shared.virtual_columns { shared.center_lead_w } else { 0.0 };
                if shared.virtual_columns && shared.center_lead_w > 0.0 {
                    center_group = center_group.child(el().w(shared.center_lead_w).h(row_h).shrink_by(0.0));
                }
                for c in center_cols {
                    center_group = center_group.child(build_body_cell(&ctx, c));
                }
                if shared.virtual_columns && shared.center_trail_w > 0.0 {
                    center_group = center_group.child(el().w(shared.center_trail_w).h(row_h).shrink_by(0.0));
                }
                center_group = attach_group_context_menu(
                    center_group,
                    shared,
                    display_idx,
                    is_disabled,
                    RowGroupKind::Center,
                    center_lead,
                );
                row_el = row_el.child(center_group);
            }
            row_el = row_el.child(el().key(format!("{}-r-{row_id}-spacer", shared.key)).grow(1.0).min_w(0.0).h(row_h));

            let right_cols = shared.right_columns();
            if !right_cols.is_empty() {
                let mut right_group = row()
                    .key(format!("{}-r-{row_id}-right", shared.key))
                    .h(row_h)
                    .shrink_by(0.0)
                    .fill(pinned_bg)
                    .border_sides([1.0, 0.0, 0.0, 0.0], palette.border_color);
                if shared.allow_h {
                    right_group = right_group.sticky_right(0.0);
                }
                for c in right_cols {
                    right_group = right_group.child(build_body_cell(&ctx, c));
                }
                right_group = attach_group_context_menu(
                    right_group,
                    shared,
                    display_idx,
                    is_disabled,
                    RowGroupKind::Right,
                    0.0,
                );
                row_el = row_el.child(right_group);
            }
            match &sortable_item {
                Some(it) => it.attach_droppable(row_el),
                None => row_el,
            }
        })
        .unwrap_or_else(|| el().h(shared.row_height).w_full())
}

pub(super) struct RowCellCtx<'a, T: 'static> {
    pub(super) cx: &'a UiCtx,
    pub(super) shared: &'a Rc<GridShared<T>>,
    pub(super) palette: &'a GridPalette,
    pub(super) font_base: &'a TextStyle,
    pub(super) font_base_bold: &'a TextStyle,
    pub(super) font_tabular: &'a TextStyle,
    pub(super) font_tabular_bold: &'a TextStyle,
    pub(super) font_tabular_sm: &'a TextStyle,
    pub(super) row_cx: Option<&'a UiCtx>,
    pub(super) row_item: &'a T,
    pub(super) row_id: &'a str,
    pub(super) display_idx: usize,
    pub(super) orig_idx: usize,
    pub(super) active_cell: Option<(usize, usize)>,
    pub(super) cell_ranges: &'a [((usize, usize), (usize, usize))],
    pub(super) is_disabled: bool,
    pub(super) row_style_fg: Option<Color>,
    pub(super) row_style_bold: Option<bool>,
    pub(super) is_editing: bool,
    pub(super) editing_col: Option<&'a str>,
    pub(super) grid_editing: bool,
    pub(super) range_drag: &'a RangeDragState,
    /// Suspends hover tooltips while a grid menu is open so they never cover it.
    pub(super) menu_open: bool,
    pub(super) row_selected: bool,
    pub(super) batch_non_empty: bool,
    pub(super) copy_flash_active: bool,
    pub(super) col0_text: RefCell<Option<String>>,
    pub(super) row_h: f32,
    pub(super) depth: u32,
    pub(super) has_children: bool,
    pub(super) expanded: bool,
}

fn build_body_cell<T: 'static>(ctx: &RowCellCtx<'_, T>, col_res: &ResolvedColumn<T>) -> El {
    let cx = ctx.cx;
    let theme = cx.theme();
    let shared = ctx.shared;
    let palette = ctx.palette;
    let visual_col = col_res.visual_col;
    let is_active = shared.cell_selection && ctx.active_cell == Some((ctx.display_idx, visual_col));
    let has_ranges = shared.cell_selection && !ctx.cell_ranges.is_empty();
    let in_range = has_ranges
        && ctx.cell_ranges.iter().any(|&rect| super::ranges::rect_contains(rect, ctx.display_idx, visual_col));
    let single_bounds = (has_ranges && ctx.cell_ranges.len() == 1).then(|| ctx.cell_ranges[0]);
    let is_range_end = single_bounds.is_some_and(|(_, (r1, c1))| ctx.display_idx == r1 && visual_col == c1);
    let is_multi_selection = has_ranges
        && (ctx.cell_ranges.len() > 1
            || ctx.cell_ranges.iter().any(|&rect| !super::ranges::rect_is_single(rect)));
    let editing_this = ctx.is_editing
        && match ctx.editing_col {
            Some(cid) => cid == col_res.def.id,
            None => col_res.def.is_editable(),
        };
    let pending_text = if ctx.batch_non_empty {
        shared
            .batch_edits
            .borrow()
            .get(&ctx.orig_idx)
            .and_then(|cols| cols.get(&col_res.def.id))
            .map(|edit| edit.text.clone())
    } else {
        None
    };
    let is_batch_dirty = pending_text.is_some();
    let needs_raw_text = is_batch_dirty
        || editing_this
        || col_res.def.render.is_none()
        || col_res.def.enable_cell_change_flash;
    let raw_value = match pending_text {
        Some(t) => t,
        None if needs_raw_text => {
            if visual_col == 0
                && let Some(cached) = ctx.col0_text.borrow_mut().take()
            {
                cached
            } else {
                col_res.def.extract_text(ctx.row_item, ctx.orig_idx)
            }
        }
        None => String::new(),
    };
    let flash_nonce = if col_res.def.enable_cell_change_flash {
        shared.cell_changes.borrow_mut().observe(
            ctx.row_id,
            &col_res.def.id,
            &raw_value,
            true,
        )
    } else {
        None
    };
    let cell_key = grid_cell_key(&shared.key, ctx.row_id, &col_res.def.id);
    let fill_preview = super::fill_series::is_in_fill_preview(ctx.range_drag, ctx.display_idx, visual_col);

    let cell_style = shared.cell_style.as_ref().and_then(|f| f(ctx.row_item, ctx.orig_idx, &col_res.def.id));
    let cell_bg = cell_style.and_then(|s| s.bg);
    let cell_fg = cell_style.and_then(|s| s.fg).or(ctx.row_style_fg);
    let cell_bold = cell_style.and_then(|s| s.bold).or(ctx.row_style_bold).unwrap_or(false);
    // Copy acknowledgement: a cell inside the copied range (or a selected row for a row copy)
    // flashes once right after the copy (AG Grid copy flash: hold 0.5s, fade over 1s).
    let copy_flash_nonce = if ctx.copy_flash_active
        && (in_range || (ctx.cell_ranges.is_empty() && ctx.row_selected))
    {
        shared
            .copy_flash
            .borrow_mut()
            .take((ctx.row_id.to_owned(), col_res.def.id.clone()))
    } else {
        None
    };

    let mut cell = row()
        .w(col_res.width)
        .h(ctx.row_h)
        .shrink_by(0.0)
        .px(shared.cell_pad_x)
        .items_center()
        .clip_x()
        .role("gridcell")
        .column_index(visual_col)
        .a11y_selected(is_active || in_range);
    if shared.cell_borders {
        cell = cell.border_sides([0.0, 1.0, 0.0, 0.0], palette.border_color);
    }
    if fill_preview {
        cell = cell.fill(theme.primary.bg);
    } else if let Some(bg) = cell_bg {
        cell = cell.fill(bg);
    } else if in_range && is_multi_selection {
        // AG Grid: the range tint is the accent colour mixed 20% into whatever the row shows
        // underneath (row selection, striping), so overlapping states stay distinguishable.
        cell = cell.fill(theme.primary.base.alpha(0.2));
    }
    if is_active && !is_multi_selection {
        // AG Grid draws the focused cell border at `rangeSelectionBorderWidth` (1px). Inside a
        // multi-cell range the focused cell shows no extra inner box — only the range outline.
        cell = cell.border(1.0, palette.cell_active_border);
    }
    if is_batch_dirty {
        // AG Grid `.ag-cell-batch-edit` style: tinted background + inset accent outline.
        cell = cell.fill(theme.warning.bg.alpha(0.55));
        cell = cell.child(
            el()
                .key(format!("{cell_key}-batch-dirty"))
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .border(1.0, theme.warning.border)
                .inert(),
        );
    }
    if let Some(nonce) = flash_nonce {
        static FLASH_BEATS: &[Beat] = &[
            Beat::new(0.0).opacity(1.0),
            Beat::new(0.32).opacity(0.0).easing(Easing::EASE_OUT),
        ];
        let flash_bg = if theme.dark {
            Color::srgb(0x5C4A14)
        } else {
            Color::srgb(0xFFF3C0)
        };
        cell = cell.child(
            el()
                .key(format!("{cell_key}-flash-{nonce}"))
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .fill(flash_bg.alpha(0.85))
                .inert()
                .sequence(Sequence::new(FLASH_BEATS)),
        );
    }
    if let Some(nonce) = copy_flash_nonce {
        // AG Grid copy flash: hold the highlight, then fade back to the selection colour.
        static COPY_FLASH_BEATS: &[Beat] = &[
            Beat::new(0.0).opacity(1.0),
            Beat::new(0.5).opacity(1.0),
            Beat::new(1.5).opacity(0.0),
        ];
        cell = cell.child(
            el()
                .key(format!("{cell_key}-copy-flash-{nonce}"))
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .fill(theme.primary.base.alpha(0.5))
                .inert()
                .sequence(Sequence::new(COPY_FLASH_BEATS)),
        );
    }

    let text_align = match col_res.def.effective_align() {
        GridAlign::Left => {
            cell = cell.justify_start();
            Align::Start
        }
        GridAlign::Center => {
            cell = cell.justify_center();
            Align::Center
        }
        GridAlign::Right => {
            cell = cell.justify_end();
            Align::End
        }
    };

    let mut overlays = Vec::new();
    if editing_this {
        let editor_el = build_inline_cell_editor(ctx, col_res);
        cell = cell.child(editor_el);
    } else if let (Some(render), Some(rcx)) = (&col_res.def.render, ctx.row_cx) {
        let cell_cx = rcx.with_scope(&col_res.def.id);
        let child = render(ctx.row_item, ctx.orig_idx, &cell_cx);
        overlays = cell_cx.drain_overlay_elements();
        cell = cell.child(child);
    } else {
        let display: std::borrow::Cow<'_, str> = if ctx.depth > 0 && col_res.visual_col == 0 {
            std::borrow::Cow::Owned(format!(
                "{}{}",
                " ".repeat((ctx.depth as usize) * 3),
                raw_value
            ))
        } else {
            std::borrow::Cow::Borrowed(raw_value.as_str())
        };
        let numeric = if col_res.def.visual.is_some() {
            col_res
                .def
                .extract_numeric_with_text(ctx.row_item, ctx.orig_idx, &raw_value)
        } else {
            None
        };
        let color = if ctx.is_disabled {
            theme.color_text_disabled
        } else {
            cell_fg.unwrap_or(theme.color_text)
        };
        let visual = render_visual_cell(
            cx,
            &col_res.def,
            &raw_value,
            numeric,
            ctx.font_tabular_sm,
            text_align,
            col_res.width,
            shared.cell_pad_x,
            ctx.row_h,
            color,
            &cell_key,
        );
        if let Some((vis_bg, vis_el)) = visual {
            if let Some(bg) = vis_bg {
                cell = cell.fill(bg);
            }
            cell = cell.child(vis_el);
        } else {
            let font = match (col_res.def.numeric, cell_bold) {
                (true, true) => ctx.font_tabular_bold,
                (true, false) => ctx.font_tabular,
                (false, true) => ctx.font_base_bold,
                (false, false) => ctx.font_base,
            };
            let mut t = text(display.as_ref())
                .font(font.clone())
                .color(color)
                .align(text_align)
                .truncate()
                .grow(1.0)
                .min_w(0.0);
            if let Some(find) = shared.find.as_deref() {
                t = find.apply_text_highlights(t, display.as_ref(), ctx.display_idx, visual_col, &cell_key, theme);
            }
            if col_res.def.show_overflow_tooltip && !ctx.menu_open {
                t = t.help(raw_value);
            }
            cell = cell.child(t);
        }
    }

    if ctx.has_children && col_res.visual_col == 0 {
        let sh_t = Rc::clone(shared);
        let rk = ctx.row_id.to_owned();
        let was_expanded = ctx.expanded;
        let toggle = el()
            .key(format!("{}-tree-tog-{}", shared.key, rk))
            .role("button")
            .label(rk.clone())
            .size(16.0, 16.0)
            .center()
            .cursor(Cursor::Pointer)
            .on_press(TxHandler::from_erased(move |_, _| {
                sh_t.update(|st| {
                if was_expanded {
                    st.expanded_tree.remove(&rk);
                    st.collapsed_tree.insert(rk.clone());
                } else {
                    st.collapsed_tree.remove(&rk);
                    st.expanded_tree.insert(rk.clone());
                }
                st.cached_projection = None;
            });
            }))
            .child(
                AntIcon::new(if ctx.expanded { &CARET_DOWN } else { &RIGHT })
                    .size(10.0)
                    .color(theme.color_text_secondary)
                    .build(cx),
            );
        cell = cell.child(toggle);
    }

    if shared.detail_render.is_some() && col_res.visual_col == 0 {
        let sh_d = Rc::clone(shared);
        let rk = ctx.row_id.to_owned();
        let btn = el()
            .key(format!("{}-det-tog-{}", shared.key, rk))
            .role("button")
            .label(rk.clone())
            .size(18.0, 18.0)
            .center()
            .radius(theme.border_radius_xs)
            .hover_fill(theme.color_bg_text_hover)
            .cursor(Cursor::Pointer)
            .on_press(TxHandler::from_erased(move |_, _| {
                sh_d.update(|st| {
                if !st.expanded_detail.remove(&rk) {
                    st.expanded_detail.insert(rk.clone());
                }
                st.cached_projection = None;
            });
            }))
            .child(
                AntIcon::new(&PLUS)
                    .size(10.0)
                    .color(theme.color_text_secondary)
                    .build(cx),
            );
        cell = cell.child(btn);
    }

    if is_multi_selection {
        let mut slot = 0usize;
        for &((r0, c0), (r1, c1)) in ctx.cell_ranges {
            if !super::ranges::rect_contains(((r0, c0), (r1, c1)), ctx.display_idx, visual_col) {
                continue;
            }
            let sides = shared.range_outline_sides(((r0, c0), (r1, c1)), ctx.display_idx, visual_col);
            let outline_key = if slot == 0 {
                format!("{cell_key}-range-outline")
            } else {
                format!("{cell_key}-range-outline-{slot}")
            };
            cell = cell.child(
                el()
                    .key(outline_key)
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .border_sides(sides, theme.primary.base)
                    .transition(rune::Transition::none())
                    .inert(),
            );
            slot += 1;
        }
    }

    if shared.cell_selection
        && ctx.cell_ranges.len() == 1
        && is_range_end
        && !ctx.grid_editing
        && !ctx.is_disabled
    {
        let sh_fill = Rc::clone(shared);
        let sh_dbl = Rc::clone(shared);
        let dr = ctx.display_idx;
        let dc = visual_col;
        let handle = el()
            .key(format!(
                "{}-fill-handle-{}",
                shared.key,
                grid_cell_pair_key(ctx.row_id, &col_res.def.id)
            ))
            .role("button")
            .label("fill handle")
            .size(8.0, 8.0)
            .radius(1.0)
            .fill(theme.primary.base)
            .border(1.0, theme.color_bg_container)
            .cursor(Cursor::Crosshair)
            .pin(None, None, Some(-2.0), Some(-2.0))
            .transition(rune::Transition::none())
            .on_press(TxHandler::from_erased(|_, tx: &mut Tx| tx.live_only()))
            .on_drag_handler(DragHandler::from_erased(move |sa, d: &mut Drag, tx: &mut Tx| {
                handle_fill_drag(&sh_fill, dr, dc, d, sa, tx);
            }))
            .on_double_press(TxHandler::from_erased(move |mut sa, tx| {
                let Some(st) = sh_dbl
                    .store
                    .get::<GridStoreState>(&sh_dbl.scope, &sh_dbl.key)
                else {
                    return;
                };
                let Some((a, b)) = st.cell_range else { return };
                let src = normalized_cell_range(a, b);
                let Some(last_row) = sh_dbl.display.last_data_row() else {
                    return;
                };
                if last_row <= src.1.0 {
                    return;
                }
                super::range_selection::perform_fill(
                    &sh_dbl,
                    src,
                    (last_row, src.1.1),
                    sa.reborrow(),
                    tx,
                );
                sh_dbl.update(|st| {
                st.active_cell = Some((last_row, src.1.1));
                st.set_single_cell_range((src.0.0, src.0.1), (last_row, src.1.1));
            });
                tx.instant();
            }));
        cell = cell.child(handle);
    }

    if !ctx.is_disabled && (shared.selectable || shared.cell_selection) {
        let sh = Rc::clone(shared);
        let display_idx = ctx.display_idx;
        let col_idx = visual_col;
        let editable = col_res.def.is_editable();
        cell = cell
            .cursor(Cursor::Pointer)
            .on_press(TxHandler::from_erased(move |sa, tx| {
                handle_cell_click(&sh, display_idx, col_idx, tx.mods(), sa, tx);
            }));
        if editable {
            let sh_edit = Rc::clone(shared);
            cell = cell.on_double_press(TxHandler::from_erased(move |sa, tx| {
                if super::excel_keys::consume_double_click_edit(&sh_edit) {
                    start_edit_cell(&sh_edit, display_idx, col_idx, None, sa, tx);
                }
            }));
        }
        if shared.cell_selection && !editing_this {
            let sh_drag = Rc::clone(shared);
            cell = cell.on_drag_handler(DragHandler::from_erased(move |_sa, d: &mut Drag, tx: &mut Tx| {
                handle_cell_range_drag(&sh_drag, display_idx, col_idx, d, tx);
            }));
        }
    }

    if !editing_this
        && let Some(indicator) = super::notes::note_indicator(
            cx,
            shared,
            &cell_key,
            ctx.row_id,
            &col_res.def.id,
        )
    {
        cell = cell.child(indicator);
    }

    for ov in overlays {
        cell = cell.portal(shared.overlay_target.clone(), ov);
    }

    cell = cell.key(cell_key);
    shared.parts.apply_part(DataGridPart::Cell, cell, theme)
}

