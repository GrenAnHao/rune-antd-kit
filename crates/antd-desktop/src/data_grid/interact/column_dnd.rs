//! Column drag-and-drop reordering partitioned by `GridPin`, preserving hidden column IDs.

use std::collections::HashSet;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use rune::{Color, Cursor, El, Shadow, StateAccess, Tx, el, row, text};

use antd_primitives::context::UiCtx;
use antd_primitives::dnd::{
    CollisionDetection, DndContext, DndHandle, DragModifier, DragOverlay, DragOverlayStyle,
    SortableContext, SortingStrategy, array_move,
};
use antd_primitives::primitives::SelectionMode;
use antd_primitives::store::WidgetStore;
use antd_tokens::theme::AntTheme;
use antd_tokens::types::alpha_over;

use crate::data_grid::{GridColumn, GridPalette, GridPin, GridShared, GridStoreState, ResolvedColumn, update_grid_state};

pub type GridColumnReorderFn = Rc<dyn Fn(StateAccess<'_>, &[String], &mut Tx)>;

#[derive(Clone)]
pub(crate) struct GridColDnd {
    pub dnd: DndHandle,
    pub left: SortableContext,
    pub center: SortableContext,
    pub right: SortableContext,
}

impl GridColDnd {
    pub(in crate::data_grid) fn sortable_for(&self, pin: GridPin) -> &SortableContext {
        match pin {
            GridPin::Left => &self.left,
            GridPin::None => &self.center,
            GridPin::Right => &self.right,
        }
    }
    pub(in crate::data_grid) fn is_dragging(&self) -> bool { self.dnd.is_dragging() }
}

pub(in crate::data_grid) const fn pin_zone_id(pin: GridPin) -> &'static str {
    match pin { GridPin::Left => "left", GridPin::None => "center", GridPin::Right => "right" }
}

pub(in crate::data_grid) fn column_ids_signature<T: 'static>(columns: &[GridColumn<T>]) -> u64 {
    let mut ids: Vec<&str> = columns.iter().map(|c| c.id.as_str()).collect();
    ids.sort_unstable();
    let mut h = DefaultHasher::new();
    ids.hash(&mut h);
    h.finish()
}

pub(in crate::data_grid) fn resolve_columns<T: 'static>(
    columns: &[GridColumn<T>], state: &GridStoreState,
) -> (Vec<ResolvedColumn<T>>, usize, usize, usize) {
    resolve_columns_with_hidden(columns, state, &HashSet::new())
}

pub(in crate::data_grid) fn resolve_columns_with_hidden<T: 'static>(
    columns: &[GridColumn<T>], state: &GridStoreState, extra_hidden: &HashSet<String>,
) -> (Vec<ResolvedColumn<T>>, usize, usize, usize) {
    let mut ordered_defs: Vec<&GridColumn<T>> = Vec::with_capacity(columns.len());
    if let Some(order) = &state.column_order {
        for id in order {
            if let Some(c) = columns.iter().find(|c| &c.id == id) { ordered_defs.push(c); }
        }
        for c in columns {
            if !ordered_defs.iter().any(|e| e.id == c.id) { ordered_defs.push(c); }
        }
    } else {
        ordered_defs.extend(columns.iter());
    }
    let (mut left, mut center, mut right) = (Vec::new(), Vec::new(), Vec::new());
    for col in ordered_defs {
        if state.hidden_columns.contains(&col.id) || extra_hidden.contains(&col.id) { continue; }
        let pin = col.lock_position.unwrap_or_else(|| state.pins.get(&col.id).copied().unwrap_or(col.fixed));
        let entry = ResolvedColumn {
            def: col.clone(),
            width: state.column_widths.get(&col.id).copied().unwrap_or(col.width).clamp(col.min_width, col.max_width),
            pin,
            visual_col: 0,
        };
        match pin { GridPin::Left => left.push(entry), GridPin::None => center.push(entry), GridPin::Right => right.push(entry) }
    }
    let (lc, cc, rc) = (left.len(), center.len(), right.len());
    let mut ordered = Vec::with_capacity(lc + cc + rc);
    ordered.extend(left); ordered.extend(center); ordered.extend(right);
    for (idx, col) in ordered.iter_mut().enumerate() { col.visual_col = idx; }
    (ordered, lc, cc, rc)
}

pub(in crate::data_grid) fn splice_visible_order(existing: Option<&[String]>, all_ids: &[String], visible_next: &[String]) -> Vec<String> {
    let visible_set: HashSet<&str> = visible_next.iter().map(String::as_str).collect();
    let mut full: Vec<String> = existing.map_or_else(|| all_ids.to_vec(), |e| {
        let mut v = e.to_vec();
        for id in all_ids {
            if !v.contains(id) { v.push(id.clone()); }
        }
        v
    });
    let mut slot = 0usize;
    for id in &mut full {
        if visible_set.contains(id.as_str()) && let Some(next_id) = visible_next.get(slot) {
            *id = next_id.clone();
            slot += 1;
        }
    }
    full
}

#[allow(clippy::too_many_arguments)]
pub(in crate::data_grid) fn open_grid_column_dnd<T: 'static>(
    cx: &UiCtx, grid_key: &str, store: &WidgetStore, scope: &str, selection_mode: SelectionMode,
    columns: &[ResolvedColumn<T>], all_col_ids: Vec<String>, controlled_order: bool,
    on_reorder: Option<GridColumnReorderFn>,
) -> GridColDnd {
    let ids_for = |pin| columns.iter().filter(|c| c.pin == pin).map(|c| c.def.id.clone()).collect::<Vec<_>>();
    let visible_ids: Vec<String> = columns.iter().map(|c| c.def.id.clone()).collect();
    let (left_ids, center_ids, right_ids) = (ids_for(GridPin::Left), ids_for(GridPin::None), ids_for(GridPin::Right));
    let locked_ids: HashSet<String> = columns.iter().filter(|c| c.def.suppress_movable || c.def.lock_position.is_some()).map(|c| c.def.id.clone()).collect();
    let (st_c, sc_c, gk_c, ids_end) = (store.clone(), scope.to_owned(), grid_key.to_owned(), visible_ids);
    let dnd = DndContext::new(format!("{grid_key}/col-dnd"))
        .activation_distance(6.0)
        .collision_detection(CollisionDetection::ClosestCenterX)
        .modifier(DragModifier::RestrictToHorizontalAxis)
        .on_drag_end_erased(move |s, ev, tx| {
            let Some(ref over) = ev.over else { return };
            if ev.active.data.container_id != over.data.container_id
                || locked_ids.contains(&ev.active.id) || locked_ids.contains(&over.id)
            {
                return;
            }
            let Some((from, to)) = ev.sortable_indices(&ids_end) else { return };
            let mut next_vis = ids_end.clone();
            array_move(&mut next_vis, from, to);
            let existing = st_c.read_with::<GridStoreState, _>(&sc_c, &gk_c, |st| st.column_order.clone()).flatten();
            let merged = splice_visible_order(existing.as_deref(), &all_col_ids, &next_vis);
            if !controlled_order {
                update_grid_state(&st_c, &sc_c, &gk_c, selection_mode, |st| st.column_order = Some(merged.clone()));
            }
            if let Some(cb) = &on_reorder { cb(s, &merged, tx); }
        })
        .open(cx);
    GridColDnd {
        left: dnd.sortable(left_ids).container_id(pin_zone_id(GridPin::Left)).strategy(SortingStrategy::Disabled),
        center: dnd.sortable(center_ids).container_id(pin_zone_id(GridPin::None)).strategy(SortingStrategy::Disabled),
        right: dnd.sortable(right_ids).container_id(pin_zone_id(GridPin::Right)).strategy(SortingStrategy::Disabled),
        dnd,
    }
}

pub(in crate::data_grid) fn decorate_header_dnd<T: 'static>(
    content: El, mut cell: El, grid_key: &str, col_res: &ResolvedColumn<T>,
    col_dnd: &GridColDnd, theme: &AntTheme,
) -> (El, El, Option<El>) {
    if col_res.def.suppress_movable || col_res.def.lock_position.is_some() {
        return (content.selectable(false), cell, None);
    }
    let sc = col_dnd.sortable_for(col_res.pin);
    let item = sc.item(&col_res.def.id).cursor(Cursor::Grab, Cursor::Grabbing);
    let content = item.attach_handle(content.selectable(false));
    cell = item.attach_droppable(cell);
    let mut indicator = None;
    if let Some(active) = col_dnd.dnd.active().filter(|a| a.active)
        && active.data.container_id.as_deref() == Some(pin_zone_id(col_res.pin))
    {
        if active.id == col_res.def.id {
            cell = cell.opacity(0.45);
        } else if active.over_id.as_deref() == Some(col_res.def.id.as_str())
            && let (Some(from_idx), Some(to_idx)) = (sc.active_index(), sc.over_index())
            && from_idx != to_idx
        {
            let bar = el().key(format!("{grid_key}-col-drop-{}", col_res.def.id)).w(2.0).fill(theme.primary.base).inert().instant_changes();
            indicator = Some(if to_idx > from_idx { bar.pin(None, Some(0.0), Some(0.0), Some(0.0)) } else { bar.pin(Some(0.0), Some(0.0), None, Some(0.0)) });
        }
    }
    (content, cell, indicator)
}

pub(in crate::data_grid) fn push_col_drag_overlay<T: 'static>(
    cx: &UiCtx, shared: &GridShared<T>, palette: &GridPalette, col_dnd: &GridColDnd,
) {
    let (theme, pad_x, columns) = (cx.theme(), shared.cell_pad_x, &shared.columns);
    DragOverlay::new(&col_dnd.dnd).key(format!("{}-col-drag-overlay", shared.key)).style(DragOverlayStyle::Raw).push(cx, |active| {
        let label = columns.iter().find(|c| c.def.id == active.id).and_then(|c| c.def.title.search_text()).unwrap_or(&active.id).to_owned();
        row().w_full().h_full().px(pad_x).center_y()
            .fill(alpha_over(palette.header_bg, theme.color_bg_elevated))
            .border(1.0, theme.primary.border).radius(theme.border_radius_sm)
            .box_shadow(Shadow { y: 6.0, blur: 16.0, color: Color::BLACK.alpha(if theme.dark { 0.42 } else { 0.14 }), ..Shadow::default() })
            .child(text(label).font(theme.font_strong()).color(theme.color_text).truncate())
    });
}

#[allow(clippy::too_many_arguments)]
pub(in crate::data_grid) fn open_row_dnd<T: 'static>(
    cx: &UiCtx, grid_key: &str, store: &WidgetStore, scope: &str, selection_mode: SelectionMode,
    rows: &crate::data_grid::model::row_model::GridRows<T>, row_key: &Rc<dyn Fn(&T) -> String>,
    tree_parent: &Option<crate::data_grid::model::row_model::GridTreeParentFn<T>>,
    row_drag_managed: bool, multi_drag: bool,
    on_row_reorder: Option<crate::data_grid::GridRowReorderFn>,
    on_tree_move: Option<crate::data_grid::GridTreeMoveFn>,
) -> (DndHandle, SortableContext) {
    let (row_count, drag_rows, rk, tree_fn) = (rows.len(), rows.clone(), Rc::clone(row_key), tree_parent.clone());
    let managed = row_drag_managed.then(|| rows.mutable_handle().cloned()).flatten();
    let (st_d, sc_d, gk_d) = (store.clone(), scope.to_owned(), grid_key.to_owned());
    let dnd = DndContext::new(format!("{grid_key}/row-dnd"))
        .activation_distance(6.0)
        .collision_detection(CollisionDetection::ClosestCenterY)
        .modifier(DragModifier::RestrictToVerticalAxis)
        .on_drag_end_erased(move |s, ev, tx| {
            let ids_end: Vec<String> = (0..row_count).map(|i| i.to_string()).collect();
            let Some((from, to)) = ev.sortable_indices(&ids_end) else {
                if let Some(ref over) = ev.over
                    && let Some(idx) = ev.active.id.parse::<usize>().ok()
                    && let Some(drag_id) = drag_rows.with_row(idx, |r| rk(r))
                {
                    let _ = crate::data_grid::handle::dispatch_row_drop_to_zone(
                        &st_d, &gk_d, &over.id, &[drag_id], s, tx,
                    );
                }
                return;
            };
            if let (Some(tree_cb), Some(tfn)) = (&on_tree_move, &tree_fn) {
                if from != to
                    && let Some(drag_id) = drag_rows.with_row(from, |r| rk(r))
                    && let Some(target_id) = drag_rows.with_row(to, |r| rk(r))
                    && !crate::data_grid::model::tree_model::would_create_tree_cycle(&drag_rows, tfn, from, Some(to))
                {
                    tree_cb(s, &drag_id, Some(&target_id), tx);
                }
                return;
            }
            let mut next_idx: Vec<usize> = (0..ids_end.len()).collect();
            if multi_drag
                && let Some(st) = st_d.get::<GridStoreState>(&sc_d, &gk_d)
                && st.row_selection.len() > 1
                && let Some(dragged_key) = drag_rows.with_row(from, |r| rk(r))
                && st.row_selection.is_selected(&dragged_key)
            {
                let (mut moving, mut staying) = (Vec::new(), Vec::new());
                for i in 0..ids_end.len() {
                    if drag_rows.with_row(i, |r| st.row_selection.is_selected(&rk(r))).unwrap_or(false) {
                        moving.push(i);
                    } else {
                        staying.push(i);
                    }
                }
                // Count staying rows before target slot (inclusive when dragging downward) to match array_move.
                let insert_at = if from < to {
                    staying.iter().filter(|&&i| i <= to).count()
                } else {
                    staying.iter().filter(|&&i| i < to).count()
                };
                next_idx.clear();
                next_idx.extend_from_slice(&staying[..insert_at]);
                next_idx.extend_from_slice(&moving);
                next_idx.extend_from_slice(&staying[insert_at..]);
            } else {
                let mut next = ids_end;
                array_move(&mut next, from, to);
                next_idx = next.iter().filter_map(|x| x.parse().ok()).collect();
            }
            if let Some(ref m) = managed && m.reorder_by_indices(&next_idx) {
                let mut inv = vec![0usize; next_idx.len()];
                for (pos, &orig) in next_idx.iter().enumerate() { if orig < inv.len() { inv[orig] = pos; } }
                let next_clone = next_idx.clone();
                st_d.update_in_place(&sc_d, &gk_d, || GridStoreState::new(selection_mode), |st| {
                    st.cached_projection = None;
                    st.agg_cache = None;
                    st.invalidate_find();
                    crate::data_grid::interact::undo_redo::push_action(st, crate::data_grid::interact::undo_redo::GridUndoAction {
                        row_reorder: Some((inv, next_clone)), ..Default::default()
                    });
                });
                tx.instant();
            }
            if let Some(cb) = &on_row_reorder { cb(s, &next_idx, tx); }
        })
        .open(cx);
    let sortable = dnd.sortable((0..row_count.min(2048)).map(|i| i.to_string()).collect())
        .container_id("rows").strategy(SortingStrategy::Disabled);
    (dnd, sortable)
}
