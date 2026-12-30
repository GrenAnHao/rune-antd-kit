use std::cell::RefCell;
use std::rc::Rc;

use rune::Key;

use antd_primitives::testing::RuneTestHarness;
use antd_primitives::testing::drivers::key_center;
use antd_tokens::locale::AntLocale;
use antd_tokens::theme::ThemeConfig;

use antd_desktop::data_grid::view::header_resize::compute_auto_fit_width;
use antd_desktop::data_grid::{GridColumn, GridRows, GridSortOrder, GridSortState, VirtualDataGrid};
use antd_desktop::locale::DesktopLocale;

#[derive(Clone)]
struct Item {
    id: String,
    name: String,
    score: i32,
}

fn sample_rows() -> GridRows<Item> {
    GridRows::from(vec![
        Item { id: "r0".into(), name: "VeryLongServiceEndpointIdentifierNameForAutoFitCheck".into(), score: 20 },
        Item { id: "r1".into(), name: "Beta".into(), score: 5 },
        Item { id: "r2".into(), name: "Gamma".into(), score: 50 },
    ])
}

#[test]
fn auto_fit_width_respects_content_and_clamp() {
    let rows = sample_rows();
    let col = GridColumn::text("name", "Name", |r: &Item| r.name.clone())
        .sortable(true)
        .min_width(60.0)
        .max_width(360.0);
    let fitted = compute_auto_fit_width(&col, &rows, 14.0, 8.0);
    assert!(fitted > 240.0 && fitted <= 360.0, "unexpected auto-fit {fitted}");

    let tight = GridColumn::text("id", "ID", |r: &Item| r.id.clone()).min_width(80.0).max_width(90.0);
    assert_eq!(compute_auto_fit_width(&tight, &rows, 14.0, 8.0), 80.0);
}

#[test]
fn drag_resize_escape_rollback_and_double_click_autofit() {
    #[derive(Default)]
    struct State {
        events: Rc<RefCell<Vec<(String, f32)>>>,
    }
    let events = Rc::new(RefCell::new(Vec::new()));
    let mut h = RuneTestHarness::with_config(
        State { events: Rc::clone(&events) },
        |_, cx| {
            let cols = vec![
                GridColumn::text("name", "Name", |r: &Item| r.name.clone())
                    .width(100.0)
                    .min_width(60.0)
                    .max_width(420.0),
                GridColumn::text("score", "Score", |r: &Item| r.score.to_string()).width(90.0),
            ];
            VirtualDataGrid::new("dg", cols, sample_rows(), |r| r.id.clone())
                .on_column_resize::<State>(|s, id, w, _| {
                    s.events.borrow_mut().push((id.to_owned(), w));
                })
                .build(cx)
        },
        (600.0, 320.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h.pump_frames(2, 0.016);

    let w0 = h.runtime().elements().into_iter().find(|e| e.key.as_deref() == Some("dg-hdr-cell-name")).unwrap().rect[2];
    assert!((w0 - 100.0).abs() < 0.5);

    let (hx, hy) = key_center(h.runtime(), "dg-resize-name");
    h.runtime_mut().pointer_move(hx, hy);
    h.step(0.016);
    h.runtime_mut().pointer_down(hx, hy);
    h.step(0.016);
    h.runtime_mut().pointer_move(hx + 65.0, hy);
    h.step(0.016);
    let mid_w = h.runtime().elements().into_iter().find(|e| e.key.as_deref() == Some("dg-hdr-cell-name")).unwrap().rect[2];
    assert!(mid_w > 155.0, "expected live drag > 155, got {mid_w}");

    h.press_key(Key::Escape);
    h.step(0.016);
    h.runtime_mut().pointer_up(hx + 65.0, hy);
    h.pump_frames(2, 0.016);
    let rolled_w = h.runtime().elements().into_iter().find(|e| e.key.as_deref() == Some("dg-hdr-cell-name")).unwrap().rect[2];
    assert!((rolled_w - 100.0).abs() < 0.5, "expected rollback to 100.0, got {rolled_w}");

    h.drag_key("dg-resize-name", (70.0, 0.0), 4);
    h.pump_frames(2, 0.016);
    let dragged_w = h.runtime().elements().into_iter().find(|e| e.key.as_deref() == Some("dg-hdr-cell-name")).unwrap().rect[2];
    assert!(dragged_w > 160.0, "expected committed drag > 160, got {dragged_w}");

    h.click_key("dg-resize-name");
    h.click_key("dg-resize-name");
    h.pump_frames(2, 0.016);
    let fitted_w = h.runtime().elements().into_iter().find(|e| e.key.as_deref() == Some("dg-hdr-cell-name")).unwrap().rect[2];
    assert!(fitted_w > 240.0, "expected double-click auto-fit > 240, got {fitted_w}");
    assert!(!events.borrow().is_empty());
}

#[test]
fn sort_cycle_and_localized_column_menu() {
    #[derive(Default)]
    struct State {
        sorts: Rc<RefCell<Vec<Option<GridSortState>>>>,
    }
    let sorts = Rc::new(RefCell::new(Vec::new()));
    let mut h = RuneTestHarness::with_config(
        State { sorts: Rc::clone(&sorts) },
        |_, cx| {
            let cols = vec![
                GridColumn::text("name", "Name", |r: &Item| r.name.clone()).width(140.0),
                GridColumn::text("score", "Score", |r: &Item| r.score.to_string())
                    .sorter(|a, b| a.score.cmp(&b.score))
                    .width(120.0),
            ];
            VirtualDataGrid::new("dg", cols, sample_rows(), |r| r.id.clone())
                .on_sort::<State>(|s, sort, _| s.sorts.borrow_mut().push(sort.first().cloned()))
                .build(cx)
        },
        (500.0, 320.0),
        ThemeConfig::default(),
        AntLocale::zh_cn(),
    );
    h.pump_frames(2, 0.016);

    h.click_key("dg-hdr-content-score");
    h.pump_frames(2, 0.016);
    let top_asc = h.runtime().elements().into_iter().find(|e| e.key.as_deref() == Some(antd_desktop::data_grid::grid_row_element_key("dg", "r1").as_str())).unwrap().rect[1];
    let bot_asc = h.runtime().elements().into_iter().find(|e| e.key.as_deref() == Some(antd_desktop::data_grid::grid_row_element_key("dg", "r2").as_str())).unwrap().rect[1];
    assert!(top_asc < bot_asc, "ascending sort must place score 5 before 50");

    h.click_key("dg-hdr-content-score");
    h.pump_frames(2, 0.016);
    let top_desc = h.runtime().elements().into_iter().find(|e| e.key.as_deref() == Some(antd_desktop::data_grid::grid_row_element_key("dg", "r2").as_str())).unwrap().rect[1];
    let bot_desc = h.runtime().elements().into_iter().find(|e| e.key.as_deref() == Some(antd_desktop::data_grid::grid_row_element_key("dg", "r1").as_str())).unwrap().rect[1];
    assert!(top_desc < bot_desc, "descending sort must place score 50 before 5");

    h.click_key("dg-hdr-content-score");
    h.pump_frames(2, 0.016);
    assert_eq!(
        sorts.borrow().as_slice(),
        &[
            Some(GridSortState::new("score", GridSortOrder::Ascend)),
            Some(GridSortState::new("score", GridSortOrder::Descend)),
            None,
        ]
    );

    h.right_click_key("dg-hdr-cell-score");
    h.pump_frames(2, 0.016);
    let pin_row = h.runtime().elements().into_iter()
        .find(|e| e.key.as_deref() == Some("dg-col-menu-score/d0/pin"))
        .expect("pin column submenu").rect;
    h.runtime_mut().pointer_move(pin_row[0] + pin_row[2] * 0.5, pin_row[1] + pin_row[3] * 0.5);
    for _ in 0..6 {
        h.step(0.016);
    }
    let zh = AntLocale::zh_cn();
    let zh_dl = &zh.ext::<DesktopLocale>().data_grid;
    let texts: Vec<String> = h.runtime().elements().into_iter().filter_map(|e| e.text).collect();
    assert!(texts.iter().any(|t| t == &zh_dl.pin_left), "missing zh pin_left in {texts:?}");
}
