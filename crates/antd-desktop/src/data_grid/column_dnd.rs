//! Column drag-and-drop reordering (`SortableContext` + Portal `DragOverlay`) for
//! [`VirtualDataGrid`](super::VirtualDataGrid), partitioned by [`GridPin`] (`Left`/`None`/`Right`)
//! and isolated from `DragSession` column-width resize handles.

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

use super::{
    GridColumn, GridPalette, GridPin, GridShared, GridStoreState, ResolvedColumn,
    update_grid_state,
};

/// State-erased callback invoked after a column drag-and-drop reorder with the full ordered ID list.
pub type GridColumnReorderFn = Rc<dyn Fn(StateAccess<'_>, &[String], &mut Tx)>;

/// Per-frame column drag handles partitioned by horizontal pin group.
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

    pub(in crate::data_grid) fn is_dragging(&self) -> bool {
        self.dnd.is_dragging()
    }
}

pub(in crate::data_grid) const fn pin_zone_id(pin: GridPin) -> &'static str {
    match pin {
        GridPin::Left => "left",
        GridPin::None => "center",
        GridPin::Right => "right",
    }
}

pub(in crate::data_grid) fn column_ids_signature<T: 'static>(columns: &[GridColumn<T>]) -> u64 {
    let mut ids: Vec<&str> = columns.iter().map(|c| c.id.as_str()).collect();
    ids.sort_unstable();
    let mut h = DefaultHasher::new();
    ids.hash(&mut h);
    h.finish()
}

pub(in crate::data_grid) fn resolve_columns<T: 'static>(
    columns: &[GridColumn<T>],
    state: &GridStoreState,
) -> (Vec<ResolvedColumn<T>>, usize, usize, usize) {
    resolve_columns_with_hidden(columns, state, &std::collections::HashSet::new())
}

pub(in crate::data_grid) fn resolve_columns_with_hidden<T: 'static>(
    columns: &[GridColumn<T>],
    state: &GridStoreState,
    extra_hidden: &std::collections::HashSet<String>,
) -> (Vec<ResolvedColumn<T>>, usize, usize, usize) {
    let mut ordered_defs: Vec<&GridColumn<T>> = Vec::with_capacity(columns.len());
    if let Some(order) = &state.column_order {
        for id in order {
            if let Some(c) = columns.iter().find(|c| &c.id == id) {
                ordered_defs.push(c);
            }
        }
        for c in columns {
            if !ordered_defs.iter().any(|e| e.id == c.id) {
                ordered_defs.push(c);
            }
        }
    } else {
        ordered_defs.extend(columns.iter());
    }

    let mut left = Vec::new();
    let mut center = Vec::new();
    let mut right = Vec::new();
    for col in ordered_defs {
        if state.hidden_columns.contains(&col.id) || extra_hidden.contains(&col.id) {
            continue;
        }
        let pin = state.pins.get(&col.id).copied().unwrap_or(col.fixed);
        let raw_w = state.column_widths.get(&col.id).copied().unwrap_or(col.width);
        let entry = ResolvedColumn {
            def: col.clone(),
            width: raw_w.clamp(col.min_width, col.max_width),
            pin,
            visual_col: 0,
        };
        match pin {
            GridPin::Left => left.push(entry),
            GridPin::None => center.push(entry),
            GridPin::Right => right.push(entry),
        }
    }
    let (lc, cc, rc) = (left.len(), center.len(), right.len());
    let mut ordered = Vec::with_capacity(lc + cc + rc);
    ordered.extend(left);
    ordered.extend(center);
    ordered.extend(right);
    for (idx, col) in ordered.iter_mut().enumerate() {
        col.visual_col = idx;
    }
    (ordered, lc, cc, rc)
}

#[allow(clippy::too_many_arguments)]
pub(in crate::data_grid) fn open_grid_column_dnd<T: 'static>(
    cx: &UiCtx,
    grid_key: &str,
    store: &WidgetStore,
    scope: &str,
    selection_mode: SelectionMode,
    columns: &[ResolvedColumn<T>],
    controlled_order: bool,
    on_reorder: Option<GridColumnReorderFn>,
) -> GridColDnd {
    let all_ids: Vec<String> = columns.iter().map(|c| c.def.id.clone()).collect();
    let left_ids: Vec<String> = columns
        .iter()
        .filter(|c| c.pin == GridPin::Left)
        .map(|c| c.def.id.clone())
        .collect();
    let center_ids: Vec<String> = columns
        .iter()
        .filter(|c| c.pin == GridPin::None)
        .map(|c| c.def.id.clone())
        .collect();
    let right_ids: Vec<String> = columns
        .iter()
        .filter(|c| c.pin == GridPin::Right)
        .map(|c| c.def.id.clone())
        .collect();

    let st_c = store.clone();
    let sc_c = scope.to_owned();
    let gk_c = grid_key.to_owned();
    let ids_end = all_ids.clone();

    let dnd = DndContext::new(format!("{grid_key}/col-dnd"))
        .activation_distance(6.0)
        .collision_detection(CollisionDetection::ClosestCenterX)
        .modifier(DragModifier::RestrictToHorizontalAxis)
        .on_drag_end_erased(move |s, ev, tx| {
            let Some(ref over) = ev.over else {
                return;
            };
            if ev.active.data.container_id != over.data.container_id {
                return;
            }
            let Some((from, to)) = ev.sortable_indices(&ids_end) else {
                return;
            };
            let mut next = ids_end.clone();
            array_move(&mut next, from, to);
            if !controlled_order {
                update_grid_state(&st_c, &sc_c, &gk_c, selection_mode, |st| {
                    st.column_order = Some(next.clone());
                });
            }
            if let Some(cb) = &on_reorder {
                cb(s, &next, tx);
            }
        })
        .open(cx);

    let left = dnd
        .sortable(left_ids)
        .container_id(pin_zone_id(GridPin::Left))
        .strategy(SortingStrategy::Disabled);
    let center = dnd
        .sortable(center_ids)
        .container_id(pin_zone_id(GridPin::None))
        .strategy(SortingStrategy::Disabled);
    let right = dnd
        .sortable(right_ids)
        .container_id(pin_zone_id(GridPin::Right))
        .strategy(SortingStrategy::Disabled);

    GridColDnd { dnd, left, center, right }
}

pub(in crate::data_grid) fn decorate_header_dnd<T: 'static>(
    content: El,
    cell: El,
    grid_key: &str,
    col_res: &ResolvedColumn<T>,
    col_dnd: &GridColDnd,
    theme: &AntTheme,
) -> (El, El, Option<El>) {
    let sc = col_dnd.sortable_for(col_res.pin);
    let item = sc
        .item(&col_res.def.id)
        .cursor(Cursor::Grab, Cursor::Grabbing);
    let content = item.attach_handle(content.selectable(false));
    let mut cell = item.attach_droppable(cell);
    let mut indicator = None;

    if let Some(active) = col_dnd.dnd.active().filter(|a| a.active) {
        let same_zone = active.data.container_id.as_deref() == Some(pin_zone_id(col_res.pin));
        if same_zone {
            if active.id == col_res.def.id {
                cell = cell.opacity(0.45);
            } else if active.over_id.as_deref() == Some(col_res.def.id.as_str())
                && let (Some(from_idx), Some(to_idx)) = (sc.active_index(), sc.over_index())
                && from_idx != to_idx
            {
                let on_right = to_idx > from_idx;
                let mut bar = el()
                    .key(format!("{grid_key}-col-drop-{}", col_res.def.id))
                    .w(2.0)
                    .fill(theme.primary.base)
                    .inert()
                    .instant_changes();
                bar = if on_right {
                    bar.pin(None, Some(0.0), Some(0.0), Some(0.0))
                } else {
                    bar.pin(Some(0.0), Some(0.0), None, Some(0.0))
                };
                indicator = Some(bar);
            }
        }
    }
    (content, cell, indicator)
}

pub(in crate::data_grid) fn push_col_drag_overlay<T: 'static>(
    cx: &UiCtx,
    shared: &GridShared<T>,
    palette: &GridPalette,
    col_dnd: &GridColDnd,
) {
    let theme = cx.theme();
    let pad_x = shared.cell_pad_x;
    let columns = &shared.columns;
    DragOverlay::new(&col_dnd.dnd)
        .key(format!("{}-col-drag-overlay", shared.key))
        .style(DragOverlayStyle::Raw)
        .push(cx, |active| {
            let label = columns
                .iter()
                .find(|c| c.def.id == active.id)
                .and_then(|c| c.def.title.search_text())
                .unwrap_or(&active.id)
                .to_owned();
            let shadow_c = Color::BLACK.alpha(if theme.dark { 0.42 } else { 0.14 });
            let bg = alpha_over(palette.header_bg, theme.color_bg_elevated);
            row()
                .w_full()
                .h_full()
                .px(pad_x)
                .center_y()
                .fill(bg)
                .border(1.0, theme.primary.border)
                .radius(theme.border_radius_sm)
                .box_shadow(Shadow {
                    y: 6.0,
                    blur: 16.0,
                    color: shadow_c,
                    ..Shadow::default()
                })
                .child(
                    text(label)
                        .font(theme.font_strong())
                        .color(theme.color_text)
                        .truncate(),
                )
        });
}

#[cfg(test)]
mod tests {
    use rune::{Key, KeyEvent, Mods};

    use antd_primitives::testing::drivers::key_center;
    use antd_primitives::testing::{RuneTestHarness, assertions, run_matrix};

    use crate::data_grid::{GridColumn, GridPin, GridRows, GridSortState, VirtualDataGrid};

    #[derive(Clone)]
    struct Row {
        id: String,
        a: String,
        b: String,
        c: String,
        pin_r: String,
    }

    fn make_rows() -> GridRows<Row> {
        GridRows::from(vec![
            Row { id: "r0".into(), a: "A0".into(), b: "B0".into(), c: "C0".into(), pin_r: "R0".into() },
            Row { id: "r1".into(), a: "A1".into(), b: "B1".into(), c: "C1".into(), pin_r: "R1".into() },
        ])
    }

    fn make_cols() -> Vec<GridColumn<Row>> {
        vec![
            GridColumn::text("id", "ID", |r: &Row| r.id.clone()).width(80.0).fixed(GridPin::Left),
            GridColumn::text("a", "Col A", |r: &Row| r.a.clone()).width(110.0).sortable(true),
            GridColumn::text("b", "Col B", |r: &Row| r.b.clone()).width(110.0).sortable(true),
            GridColumn::text("c", "Col C", |r: &Row| r.c.clone()).width(110.0),
            GridColumn::text("r", "Right", |r: &Row| r.pin_r.clone()).width(80.0).fixed(GridPin::Right),
        ]
    }

    fn find_rect<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> [f32; 4] {
        h.elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing key {key}"))
            .rect
    }

    fn has_key<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> bool {
        h.elements()
            .into_iter()
            .any(|e| !e.exiting && e.key.as_deref() == Some(key))
    }

    #[test]
    fn column_drag_reorder_portal_overlay_escape_cancel_resize_isolation_and_pin_guard() {
        #[derive(Default)]
        struct St {
            reorders: Vec<Vec<String>>,
            sorts: Vec<Option<GridSortState>>,
        }

        let mut h = RuneTestHarness::new(
            St::default(),
            |_, cx| {
                VirtualDataGrid::new("dg", make_cols(), make_rows(), |r| r.id.clone())
                    .draggable_columns(true)
                    .on_column_reorder::<St>(|s, ids, _| s.reorders.push(ids.to_vec()))
                    .on_sort::<St>(|s, sort, _| s.sorts.push(sort.cloned()))
                    .build(cx)
            },
            (600.0, 260.0),
        );
        h.settle_all();
        assertions::assert_no_duplicate_keys(h.runtime());

        let ax0 = find_rect(&h, "dg-hdr-cell-a")[0];
        let cx0 = find_rect(&h, "dg-hdr-cell-c")[0];
        assert!(ax0 < cx0);

        let (sx, sy) = key_center(h.runtime(), "dg-hdr-content-a");
        let (tx, _) = key_center(h.runtime(), "dg-hdr-content-c");
        h.runtime_mut().pointer_move(sx, sy);
        h.pump_frames(1, 1.0 / 60.0);
        h.runtime_mut().pointer_down(sx, sy);
        h.pump_frames(1, 1.0 / 60.0);
        h.runtime_mut().pointer_move(tx, sy);
        h.pump_frames(2, 1.0 / 60.0);
        assert!(has_key(&h, "dg-col-drag-overlay"), "Portal DragOverlay must render mid-drag");
        assert!(has_key(&h, "dg-col-drop-c"), "Target drop indicator must render mid-drag");

        let esc = KeyEvent { key: Key::Escape, mods: Mods::default() };
        h.runtime_mut().key(esc.clone());
        let _ = h.runtime_mut().key_up(esc);
        h.pump_frames(1, 1.0 / 60.0);
        h.runtime_mut().pointer_up(tx, sy);
        h.settle_all();
        assert!(h.state().reorders.is_empty(), "Escape must cancel reorder");
        assert!(!has_key(&h, "dg-col-drag-overlay"));

        h.drag_key("dg-hdr-content-a", (tx - sx, 0.0), 6);
        h.settle_all();
        assert_eq!(
            h.state().reorders.last().map(Vec::as_slice),
            Some(["id", "b", "c", "a", "r"].map(str::to_owned).as_slice())
        );
        assert!(h.state().sorts.is_empty(), "Drag must not trigger click-to-sort");
        assert!(find_rect(&h, "dg-hdr-cell-c")[0] < find_rect(&h, "dg-hdr-cell-a")[0]);

        let before_len = h.state().reorders.len();
        let (ix, _) = key_center(h.runtime(), "dg-hdr-content-id");
        let (bx, _) = key_center(h.runtime(), "dg-hdr-content-b");
        h.drag_key("dg-hdr-content-id", (bx - ix, 0.0), 6);
        h.settle_all();
        assert_eq!(h.state().reorders.len(), before_len, "Pinned column must not cross partition");

        let w_before = find_rect(&h, "dg-hdr-cell-b")[2];
        h.drag_key("dg-resize-b", (40.0, 0.0), 4);
        h.settle_all();
        assert!(find_rect(&h, "dg-hdr-cell-b")[2] > w_before + 30.0);

        h.click_key("dg-hdr-content-b");
        h.settle_all();
        assert_eq!(h.state().sorts.len(), 1);
        assertions::assert_no_sticky_mouse_focus(h.runtime());
        assert!(h.next_wake().is_none());
    }

    #[test]
    fn draggable_columns_passes_eight_way_matrix() {
        run_matrix(
            (560.0, 220.0),
            || (),
            |_, cx| {
                VirtualDataGrid::new("dg-m", make_cols(), make_rows(), |r| r.id.clone())
                    .draggable_columns(true)
                    .build(cx)
            },
            |h, _case| {
                h.settle_all();
                assertions::assert_no_duplicate_keys(h.runtime());
                assert!(h.next_wake().is_none());
            },
        );
    }
}
