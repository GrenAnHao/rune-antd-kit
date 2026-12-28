//! Column drag-and-drop reordering, Escape cancel, resize isolation, and pin guard tests.

use rune::{Key, KeyEvent, Mods};

use antd_primitives::testing::drivers::key_center;
use antd_primitives::testing::{RuneTestHarness, assertions, run_matrix};

use antd_desktop::data_grid::{GridColumn, GridPin, GridRows, GridSortState, VirtualDataGrid};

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
                .on_sort::<St>(|s, sort, _| s.sorts.push(sort.first().cloned()))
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
