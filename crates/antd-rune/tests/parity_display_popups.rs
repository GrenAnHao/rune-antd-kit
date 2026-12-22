#![forbid(unsafe_code)]

//! Split portion of headless `Runtime` real-pointer & keyboard parity suite for Data Display
//! components (`Popover`, `Tooltip`, `Tour`, `QRCode`, `Segmented`, `Tag`, `Timeline`, `Tree`,
//! and responsive `Table` columns / `scroll_x`).

use std::rc::Rc;

use antd_rune::icons;
use antd_rune::prelude::*;
use rune::{Cx, El, Env, Key, KeyEvent, Runtime, col, row, text};

fn rect_of<S: 'static>(rt: &Runtime<S>, key: &str) -> [f32; 4] {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing element with key `{key}`"))
        .rect
}

fn has_key<S: 'static>(rt: &Runtime<S>, key: &str) -> bool {
    rt.elements().into_iter().any(|e| !e.exiting && e.key.as_deref() == Some(key))
}

fn click_key<S: 'static>(rt: &mut Runtime<S>, key: &str) {
    let r = rect_of(rt, key);
    let x = r[0] + r[2] * 0.5;
    let y = r[1] + r[3] * 0.5;
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.016);
}

#[test]
fn parity_popover_tooltip_tour_qrcode_segmented_tag_timeline_tree() {
    struct State {
        tour_open: bool,
        tour_step: usize,
        store: WidgetStore,
    }

    fn view(s: &State, cx: &mut Cx<State>) -> El {
        let theme = ConfigProvider::new().resolve();
        configure_cx(cx, &theme);
        let ui_cx = UiCtx::new(
            theme,
            AntLocale::en_us(),
            s.store.clone(),
            Rc::new(antd_rune::HeadlessHost::new()),
        );

        let body = col()
            .w_full()
            .h_full()
            .padding(24.0)
            .gap(14.0)
            .child(
                row()
                    .gap(16.0)
                    .center_y()
                    .child(
                        Popover::new(
                            "u-pop",
                            Button::new("Auto Popover").key("u-pop-btn").build(&ui_cx),
                            text("Uncontrolled Popover Body"),
                        )
                        .title("Auto Pop")
                        .placement(Placement::BottomLeft)
                        .build(&ui_cx),
                    )
                    .child(
                        Tooltip::new(
                            "u-tip",
                            "Colorful Tooltip",
                            Button::new("Color Tip").key("u-tip-btn").build(&ui_cx),
                        )
                        .color(PresetColor::Cyan.seed())
                        .placement(Placement::Bottom)
                        .click_toggle(true)
                        .build(&ui_cx),
                    )
                    .child(
                        Button::new("Open Non-Modal Tour")
                            .key("u-tour-btn")
                            .on_press(|st: &mut State| {
                                st.tour_open = true;
                                st.tour_step = 0;
                            })
                            .build(&ui_cx),
                    ),
            )
            .child(
                row()
                    .gap(16.0)
                    .center_y()
                    .child(
                        QrCode::new("u-qr-ic", "https://ant.design")
                            .size(120.0)
                            .icon(&icons::ANT_DESIGN)
                            .error_level(QrErrorLevel::H)
                            .build(&ui_cx),
                    )
                    .child(
                        QrCode::new("u-qr-exp", "https://ant.design")
                            .size(120.0)
                            .status(QrStatus::Expired)
                            .build(&ui_cx),
                    )
                    .child(
                        Segmented::new(
                            "u-seg-v",
                            vec![
                                SegmentedOption::icon_only("list", &icons::UNORDERED_LIST),
                                SegmentedOption::icon_only("grid", &icons::APPSTORE),
                            ],
                            "list",
                        )
                        .vertical(true)
                        .build(&ui_cx),
                    )
                    .child(
                        Segmented::new(
                            "u-seg-round",
                            vec![
                                SegmentedOption::new("a", "Round A"),
                                SegmentedOption::new("b", "Round B"),
                            ],
                            "a",
                        )
                        .shape(SegmentedShape::Round)
                        .build(&ui_cx),
                    ),
            )
            .child(
                row()
                    .gap(10.0)
                    .center_y()
                    .child(Tag::new("Auto Close").key("u-tag-c").closable(true).variant(TagVariant::Solid).build(&ui_cx))
                    .child(Tag::new("Disabled Close").key("u-tag-d").closable(true).disabled(true).build(&ui_cx))
                    .child(CheckableTag::new("u-ctag", "Filter", false).build(&ui_cx)),
            )
            .child(
                row()
                    .w_full()
                    .gap(16.0)
                    .items_start()
                    .child(
                        Timeline::new(vec![
                            TimelineItem::new("First").label("09:00").color(TimelineColor::Green),
                            TimelineItem::new("Second").label("12:00").color(TimelineColor::Custom(hex(0x722ED1))),
                        ])
                        .key("u-tl-alt")
                        .mode(TimelineMode::Alternate)
                        .reverse(true)
                        .build(&ui_cx)
                        .w(320.0),
                    )
                    .child(
                        Tree::new(
                            "u-tree-line",
                            vec![TreeNode::new("r", "Root").children(vec![
                                TreeNode::new("c1", "Child 1"),
                                TreeNode::new("c2", "Child 2").disable_checkbox(true),
                            ])],
                        )
                        .checkable(true)
                        .show_line(true)
                        .directory(true)
                        .expanded(vec!["r".into()])
                        .build(&ui_cx)
                        .w(320.0),
                    ),
            )
            .child(
                Tour::new(
                    "u-tour",
                    s.tour_open,
                    s.tour_step,
                    vec![
                        TourStep::new("Non-Modal Step 1", "No dark mask.")
                            .target("u-tour-btn")
                            .placement(Placement::Bottom)
                            .step_type(TourType::Primary),
                        TourStep::new("Step 2", "Second step."),
                    ],
                )
                .mask(false)
                .focus_return("u-tour-btn")
                .on_step(|st: &mut State, idx, _| st.tour_step = idx)
                .on_close(|st: &mut State, _| st.tour_open = false)
                .build(&ui_cx),
            );

        AntApp::new(body).build(&ui_cx)
    }

    let mut rt = Runtime::new(
        State { tour_open: false, tour_step: 0, store: WidgetStore::new() },
        view,
        (960.0, 960.0),
        Env::new(true, 1.0),
    );
    rt.frame(0.0);
    assert!(rt.duplicate_keys().is_empty());

    // 1. Uncontrolled Popover opens via click, fits below trigger, closes via Escape
    click_key(&mut rt, "u-pop/trigger");
    assert!(has_key(&rt, "u-pop/card"), "Uncontrolled Popover must open on click");
    let pop_t = rect_of(&rt, "u-pop/trigger");
    let pop_c = rect_of(&rt, "u-pop/card");
    assert!(pop_c[1] >= pop_t[1] + pop_t[3] - 1.0, "BottomLeft popover must sit below trigger");
    rt.key(KeyEvent::from(Key::Escape));
    rt.frame(0.4);
    assert!(!has_key(&rt, "u-pop/card"), "Escape must close uncontrolled Popover");

    // 2. Click-toggle colorful Tooltip opens & closes on Escape
    click_key(&mut rt, "u-tip/trigger");
    assert!(has_key(&rt, "u-tip/tip"), "click_toggle Tooltip must open");
    rt.key(KeyEvent::from(Key::Escape));
    rt.frame(0.4);
    assert!(!has_key(&rt, "u-tip/tip"), "Escape must dismiss Tooltip");

    // 3. Non-modal Tour has NO mask, advances step, closes on Escape
    click_key(&mut rt, "u-tour-btn");
    assert!(has_key(&rt, "u-tour/card") && !has_key(&rt, "u-tour/mask"), "mask(false) tour must omit backdrop mask");
    click_key(&mut rt, "u-tour/next");
    assert_eq!(rt.state.tour_step, 1);
    rt.key(KeyEvent::from(Key::Escape));
    rt.frame(0.4);
    assert!(!rt.state.tour_open);

    // 4. QrCode icon badge + uncontrolled Expired -> Refresh
    assert!(has_key(&rt, "u-qr-ic/icon"));
    assert!(has_key(&rt, "u-qr-exp/refresh"));
    click_key(&mut rt, "u-qr-exp/refresh");
    assert!(!has_key(&rt, "u-qr-exp/refresh"), "Uncontrolled QrCode refresh must transition Expired -> Active");

    // 5. Vertical Segmented stacks items vertically (y1 > y0) & uncontrolled switch works without sticky focus
    let sv0 = rect_of(&rt, "u-seg-v/list");
    let sv1 = rect_of(&rt, "u-seg-v/grid");
    assert!(sv1[1] > sv0[1] + 15.0 && (sv1[0] - sv0[0]).abs() < 2.0, "Vertical Segmented must stack vertically: {sv0:?} vs {sv1:?}");
    click_key(&mut rt, "u-seg-round/b");
    assert!(!rt.has_focus(), "Segmented click must not sticky focus");

    // 6. Uncontrolled Tag close vs disabled Tag close + CheckableTag uncontrolled toggle
    click_key(&mut rt, "u-tag-c-close");
    assert!(!has_key(&rt, "u-tag-c"), "Uncontrolled closable Tag must self-hide on close");
    click_key(&mut rt, "u-tag-d-close");
    assert!(has_key(&rt, "u-tag-d"), "Disabled Tag must ignore close clicks");
    click_key(&mut rt, "u-ctag");
    assert!(!rt.has_focus());

    // 7. Uncontrolled Tree with show_line: collapse hides children, expand shows them, click selects without sticky focus
    assert!(has_key(&rt, "u-tree-line/node-c1"));
    click_key(&mut rt, "u-tree-line/exp-r");
    assert!(!has_key(&rt, "u-tree-line/node-c1"), "Uncontrolled Tree collapse must hide children");
    click_key(&mut rt, "u-tree-line/exp-r");
    assert!(has_key(&rt, "u-tree-line/node-c1"), "Uncontrolled Tree expand must show children");
    click_key(&mut rt, "u-tree-line/title-c2");
    assert!(!rt.has_focus(), "Tree node selection must not leave sticky focus");
}

#[test]
fn table_responsive_columns_and_scroll_x_prevent_narrow_crushing() {
    #[derive(Clone)]
    struct RowData {
        id: &'static str,
        name: &'static str,
        age: u32,
        address: &'static str,
        tag: &'static str,
    }
    struct S {
        store: WidgetStore,
    }

    fn view(s: &S, cx: &mut Cx<S>) -> El {
        let theme = AntTheme::light().with_viewport(cx.window_size().0);
        configure_cx(cx, &theme);
        let ui_cx = UiCtx::new(
            theme.clone(),
            AntLocale::en_us(),
            s.store.clone(),
            Rc::new(antd_rune::HeadlessHost::new()),
        );
        let scr = theme.screens();
        let rows = vec![
            RowData { id: "r1", name: "John Brown", age: 32, address: "New York No. 1 Lake Park", tag: "DEVELOPER" },
            RowData { id: "r2", name: "Alice Zhang", age: 30, address: "Hangzhou West Lake Campus", tag: "MAINTAINER" },
        ];
        let sel = vec!["r1".to_owned()];

        let t_resp = Table::new(
            "resp-tbl",
            vec![
                TableColumn::text(
                    "name",
                    "Name",
                    if scr.xs { ColumnWidth::Flex(1.2) } else { ColumnWidth::Fixed(140.0) },
                    |r: &RowData| r.name.into(),
                )
                .sortable(true),
                TableColumn::text("age", "Age", ColumnWidth::Fixed(if scr.xs { 82.0 } else { 90.0 }), |r: &RowData| {
                    r.age.to_string()
                })
                .sortable(true),
                TableColumn::ellipsis_text("address", "Address (Ellipsis)", ColumnWidth::Flex(1.5), |r: &RowData| {
                    r.address.into()
                })
                .sortable(true)
                .responsive([Breakpoint::Sm]),
                TableColumn::text("tag", "Tags", ColumnWidth::Fixed(if scr.xs { 126.0 } else { 130.0 }), |r: &RowData| {
                    r.tag.into()
                }),
            ],
            &rows,
            |r| r.id.into(),
        )
        .row_selection(&sel)
        .build(&ui_cx);

        let t_scroll = Table::new(
            "scroll-tbl",
            vec![
                TableColumn::text("name", "Name", ColumnWidth::Fixed(140.0), |r: &RowData| r.name.into()).sortable(true),
                TableColumn::text("age", "Age", ColumnWidth::Fixed(90.0), |r: &RowData| r.age.to_string()).sortable(true),
                TableColumn::ellipsis_text("address", "Address (Ellipsis)", ColumnWidth::Flex(1.5), |r: &RowData| {
                    r.address.into()
                })
                .sortable(true),
                TableColumn::text("tag", "Tags", ColumnWidth::Fixed(130.0), |r: &RowData| r.tag.into()),
            ],
            &rows,
            |r| r.id.into(),
        )
        .row_selection(&sel)
        .scroll_x(600.0)
        .build(&ui_cx);

        let out = col().w_full().padding(32.0).gap(16.0).child(t_resp).child(t_scroll);
        let _ = ui_cx.finish_frame();
        out
    }

    // 1. Narrow 480px viewport (416px inner): responsive column hides cleanly; scroll_x preserves full 600px inner table
    let mut rt_narrow = Runtime::new(S { store: WidgetStore::new() }, view, (480.0, 720.0), Env::new(true, 1.0));
    rt_narrow.frame(0.0);
    assert!(rt_narrow.duplicate_keys().is_empty());
    assert!(!has_key(&rt_narrow, "resp-tbl/col-address"), "responsive([Sm]) column must hide at 480px");
    let r_name = rect_of(&rt_narrow, "resp-tbl/col-name");
    let r_age = rect_of(&rt_narrow, "resp-tbl/col-age");
    let r_tag = rect_of(&rt_narrow, "resp-tbl/col-tag");
    assert!(r_name[2] >= 120.0, "Name col must stay spacious at 480px: {r_name:?}");
    assert!(r_age[2] >= 78.0, "Age col must not crush at 480px: {r_age:?}");
    assert!(r_tag[2] >= 120.0, "Tags col must not crush at 480px: {r_tag:?}");

    let s_vp = rect_of(&rt_narrow, "scroll-tbl/scroll-x");
    let s_inner = rect_of(&rt_narrow, "scroll-tbl/scroll-inner");
    let s_addr = rect_of(&rt_narrow, "scroll-tbl/col-address");
    let s_hbar = rt_narrow
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some("scroll-tbl/h-scrollbar"))
        .expect("missing scroll-tbl/h-scrollbar at 480px");
    assert!(s_vp[2] <= 420.0, "scroll_x viewport must fit narrow container: {s_vp:?}");
    assert!(s_inner[2] >= 598.0, "scroll_x inner must honor min_w(600): {s_inner:?}");
    assert!(s_addr[2] >= 160.0, "Address col inside scroll_x(600) must never crush: {s_addr:?}");
    assert!(
        (s_hbar.rect[3] - 8.0).abs() < 0.5 && s_hbar.opacity > 0.99,
        "h-scrollbar must show when overflowing at 480px: rect={:?}, op={}",
        s_hbar.rect,
        s_hbar.opacity
    );

    // 2. Medium 720px viewport (656px inner): responsive([Sm]) column reappears spaciously and scroll_x fills full width
    let mut rt_mid = Runtime::new(S { store: WidgetStore::new() }, view, (720.0, 720.0), Env::new(true, 1.0));
    rt_mid.frame(0.0);
    assert!(rt_mid.duplicate_keys().is_empty());
    assert!(has_key(&rt_mid, "resp-tbl/col-address"), "responsive([Sm]) column must appear at 720px");
    let mid_addr = rect_of(&rt_mid, "resp-tbl/col-address");
    assert!(mid_addr[2] >= 200.0, "Address col at 720px must be wide and readable: {mid_addr:?}");
    let mid_inner = rect_of(&rt_mid, "scroll-tbl/scroll-inner");
    assert!(mid_inner[2] >= 650.0, "scroll_x inner must expand to fill wider 720px viewport: {mid_inner:?}");
    let mid_hbar = rt_mid
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some("scroll-tbl/h-scrollbar"))
        .expect("missing scroll-tbl/h-scrollbar node at 720px");
    assert!(
        mid_hbar.opacity <= 0.01 && mid_hbar.rect[2] <= 0.5,
        "h-scrollbar must hide when 720px fits min_w(600): rect={:?}, op={}",
        mid_hbar.rect,
        mid_hbar.opacity
    );
}

#[test]
fn tooltip_flip_preserves_gap_arrow_side_and_hover_bridge() {
    use antd_rune::data_display::tooltip::TooltipPart;
    use antd_rune::testing::RuneTestHarness;
    use antd_rune::testing::drivers::key_center;

    let mut h = RuneTestHarness::new(
        (),
        |_, ui_cx| {
            col()
                .w_full()
                .h_full()
                .padding(8.0)
                .gap(16.0)
                .child(
                    Tooltip::new(
                        "hov-tip",
                        "Hover Flipped Tooltip",
                        Button::new("Top Edge").key("hov-btn").build(ui_cx),
                    )
                    .placement(Placement::Top)
                    .mouse_enter_delay(0.05)
                    .mouse_leave_delay(0.15)
                    .map_part(TooltipPart::Arrow, |e, _| e.key("hov-arrow"))
                    .build(ui_cx),
                )
                .child(
                    col()
                        .key("shift-pane")
                        .w(280.0)
                        .h(140.0)
                        .padding(12.0)
                        .justify_between()
                        .child(
                            Tooltip::new(
                                "shift-tip",
                                "Clamped inside pane bounds",
                                Button::new("Shift Inside Bounds").key("shift-btn").build(ui_cx),
                            )
                            .placement(Placement::TopLeft)
                            .boundary_key("shift-pane")
                            .open(true)
                            .map_part(TooltipPart::Arrow, |e, _| e.key("shift-arrow"))
                            .build(ui_cx),
                        )
                        .child(text("Container footer")),
                )
        },
        (480.0, 320.0),
    );
    h.pump_rendered_frames(4, 0.016);

    // 1. Controlled TopLeft + boundary_key flipped to BottomLeft must keep 10px gap and upward top-edge arrow.
    let elems = h.elements();
    let find_live = |k: &str| {
        elems
            .iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some(k))
            .unwrap_or_else(|| panic!("missing live `{k}`"))
            .rect
    };
    let pane = find_live("shift-pane");
    let shift_trig = find_live("shift-btn");
    let shift_tip = find_live("shift-tip/tip");
    let shift_arrow = find_live("shift-arrow");
    assert!(
        shift_tip[1] >= shift_trig[1] + shift_trig[3] + 9.0,
        "flipped controlled tooltip must preserve 10px gap: trig={shift_trig:?}, tip={shift_tip:?}"
    );
    assert!(
        shift_tip[0] >= pane[0] && shift_tip[1] + shift_tip[3] <= pane[1] + pane[3] + 0.5,
        "flipped tooltip must stay inside pane bounds: pane={pane:?}, tip={shift_tip:?}"
    );
    assert!(
        shift_arrow[1] <= shift_tip[1] + 1.0,
        "flipped tooltip arrow must sit on top edge facing trigger: tip={shift_tip:?}, arrow={shift_arrow:?}"
    );

    // 2. Uncontrolled hover Top tooltip near viewport top flips to Bottom with flipped hover bridge & arrow.
    let (hx, hy) = key_center(h.runtime(), "hov-tip/trigger");
    h.runtime_mut().pointer_move(hx, hy);
    h.pump_secs(0.10, 0.016);
    h.pump_rendered_frames(3, 0.016);
    let hov_elems = h.elements();
    let find_hov = |k: &str| {
        hov_elems
            .iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some(k))
            .unwrap_or_else(|| panic!("missing live `{k}`"))
            .rect
    };
    let hov_trig = find_hov("hov-btn");
    let hov_tip = find_hov("hov-tip/tip");
    let hov_arrow = find_hov("hov-arrow");
    assert!(
        hov_tip[1] >= hov_trig[1] + hov_trig[3] + 9.0,
        "flipped hover tooltip must sit 10px below trigger: trig={hov_trig:?}, tip={hov_tip:?}"
    );
    assert!(
        hov_arrow[1] <= hov_tip[1] + 1.0,
        "flipped hover arrow must sit on top edge facing trigger: tip={hov_tip:?}, arrow={hov_arrow:?}"
    );

    // Cross the flipped 10px gap and pause longer than mouse_leave_delay (0.15s); bridge keeps hover open.
    h.runtime_mut()
        .pointer_move(hov_trig[0] + hov_trig[2] * 0.5, hov_trig[1] + hov_trig[3] + 5.0);
    h.pump_secs(0.25, 0.016);
    assert!(
        has_key(h.runtime(), "hov-tip/tip"),
        "flipped hover bridge must keep tooltip open across bottom gap"
    );

    // Enter tooltip bubble itself, verify open, then leave cleanly to 0-FPS idle.
    h.runtime_mut()
        .pointer_move(hov_tip[0] + hov_tip[2] * 0.5, hov_tip[1] + hov_tip[3] * 0.5);
    h.pump_secs(0.25, 0.016);
    assert!(has_key(h.runtime(), "hov-tip/tip"));

    h.runtime_mut().pointer_move(440.0, 280.0);
    h.pump_secs(0.50, 0.016);
    assert!(!has_key(h.runtime(), "hov-tip/tip"), "hover leave must dismiss tooltip");
    assert!(!h.animating(), "dismissed tooltip must settle back to 0-FPS idle");
}

#[test]
fn tooltip_unified_surface_toggle_group_glide_shift_tracking_and_dark_contrast() {
    use antd_rune::data_display::tooltip::{TooltipGroup, TooltipPart};
    use antd_rune::testing::RuneTestHarness;
    use antd_rune::testing::drivers::key_center;
    use antd_rune::types::relative_luminance;
    use rune::el;

    struct St {
        show_arrow: bool,
    }

    let mut h = RuneTestHarness::new(
        St { show_arrow: true },
        |s, ui_cx| {
            let dark_cx = ui_cx.with_theme(AntTheme::dark());
            let grp = TooltipGroup::new("grp-2d")
                .mouse_enter_delay(0.02)
                .mouse_leave_delay(0.12);
            col()
                .w_full()
                .h_full()
                .padding(24.0)
                .gap(36.0)
                .child(
                    row()
                        .pt(48.0)
                        .gap(24.0)
                        .child(
                            Tooltip::new(
                                "dyn-tip",
                                "Unified Surface Arrow Toggle",
                                Button::new("Toggle Target").key("dyn-btn").build(ui_cx),
                            )
                            .placement(Placement::Top)
                            .arrow(s.show_arrow)
                            .open(true)
                            .build(ui_cx),
                        )
                        .child(
                            Tooltip::new(
                                "dark-hi-tip",
                                "High Luminance Yellow",
                                Button::new("Dark Yellow").key("dark-hi-btn").build(&dark_cx),
                            )
                            .color(hex(0xFFEC3D))
                            .open(true)
                            .build(&dark_cx),
                        ),
                )
                .child(
                    row()
                        .key("hshift-pane")
                        .w(240.0)
                        .h(120.0)
                        .padding(8.0)
                        .items_end()
                        .child(
                            Tooltip::new(
                                "hshift-tip",
                                "Wide bubble shifted inside left boundary",
                                el().key("hshift-btn").w(36.0).h(28.0).fill(hex(0x1677FF)),
                            )
                            .placement(Placement::Top)
                            .boundary_key("hshift-pane")
                            .open(true)
                            .map_part(TooltipPart::Arrow, |e, _| e.key("hshift-arrow"))
                            .build(ui_cx),
                        ),
                )
                .child(
                    row()
                        .gap(80.0)
                        .child(
                            grp.tooltip(
                                "g1",
                                "First Action",
                                Button::new("Action One").key("g1-btn").build(ui_cx),
                            )
                            .build(ui_cx),
                        )
                        .child(
                            grp.tooltip(
                                "g2",
                                "Second Action",
                                Button::new("Action Two").key("g2-btn").build(ui_cx),
                            )
                            .build(ui_cx),
                        ),
                )
        },
        (760.0, 520.0),
    );
    h.pump_rendered_frames(4, 0.016);
    h.pump_until_idle(0.016, 40);
    assert!(has_key(h.runtime(), "dyn-tip/surface"), "unified PopupSurface must mount");

    // 1. Toggling `.arrow(true -> false -> true)` never shifts content slot or spawns ghost text.
    let y0 = rect_of(h.runtime(), "dyn-tip/content")[1];
    h.runtime_mut().update(|s, tx| {
        s.show_arrow = false;
        tx.animated();
    });
    h.pump_rendered_frames(2, 0.016);
    let content_count = h
        .elements()
        .iter()
        .filter(|e| e.key.as_deref() == Some("dyn-tip/content"))
        .count();
    let y1 = rect_of(h.runtime(), "dyn-tip/content")[1];
    assert_eq!(content_count, 1, "toggling arrow must never duplicate content node");
    assert!((y1 - y0).abs() <= 0.6, "content Y must remain stable when arrow toggles: y0={y0}, y1={y1}");

    // 2. Dark-mode high-luminance custom color uses dark ink for legibility.
    let hi_txt = h
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some("dark-hi-tip/content"))
        .expect("dark-hi-tip/content")
        .text_color
        .expect("text_color present");
    assert!(
        relative_luminance(hi_txt) < 0.20,
        "high-luminance yellow tooltip in dark mode must use dark ink: {hi_txt:?}"
    );

    // 3. Horizontal `boundary_key` shift clamps bubble inside pane while arrow tracks trigger center.
    let pane_r = rect_of(h.runtime(), "hshift-pane");
    let btn_r = rect_of(h.runtime(), "hshift-btn");
    let tip_r = rect_of(h.runtime(), "hshift-tip/tip");
    let arr_r = rect_of(h.runtime(), "hshift-arrow");
    assert!(tip_r[0] >= pane_r[0] - 0.5, "bubble must shift inside left boundary");
    let btn_cx = btn_r[0] + btn_r[2] * 0.5;
    let arr_cx = arr_r[0] + arr_r[2] * 0.5;
    assert!(
        (arr_cx - btn_cx).abs() <= 2.0,
        "shifted arrow must still point at trigger center: arr_cx={arr_cx}, btn_cx={btn_cx}"
    );

    // 4. `TooltipGroup` glides smoothly across intermediate X positions and settles to 0-FPS idle.
    let (g1x, g1y) = key_center(h.runtime(), "g1/trigger");
    h.runtime_mut().pointer_move(g1x, g1y);
    h.pump_secs(0.08, 0.016);
    h.pump_until_idle(0.016, 40);
    let x_start = rect_of(h.runtime(), "grp-2d/tip")[0];

    let (g2x, g2y) = key_center(h.runtime(), "g2/trigger");
    h.runtime_mut().pointer_move(g2x, g2y);
    h.pump_secs(0.07, 0.016);
    let x_mid = rect_of(h.runtime(), "grp-2d/tip")[0];
    h.pump_until_idle(0.016, 40);
    let x_end = rect_of(h.runtime(), "grp-2d/tip")[0];
    assert!(
        x_mid > x_start + 4.0 && x_mid < x_end - 4.0,
        "TooltipGroup bubble must interpolate smoothly across intermediate X: start={x_start}, mid={x_mid}, end={x_end}"
    );
    assert!(!h.animating(), "settled TooltipGroup must return to 0-FPS idle");
}

#[test]
fn tour_unified_surface_single_card_center_glide_gap_clearance_and_primary_buttons() {
    use antd_rune::data_display::tour::TourGap;
    use antd_rune::testing::RuneTestHarness;
    use antd_rune::testing::drivers::key_center;
    use rune::{Color, el};

    struct St {
        open: bool,
        step: usize,
    }

    let mut h = RuneTestHarness::new(
        St { open: true, step: 0 },
        |s, cx| {
            let cov = el().w_full().h(72.0).fill(cx.theme().primary.base);
            Tour::new(
                "u-tour-g",
                s.open,
                s.step,
                vec![
                    TourStep::new("Upload", "First step with cover")
                        .target("tg-a")
                        .placement(Placement::BottomLeft)
                        .cover(cov),
                    TourStep::new("Save", "Primary step without cover")
                        .target("tg-b")
                        .placement(Placement::BottomLeft)
                        .step_type(TourType::Primary),
                    TourStep::new("Centered", "Untargeted center step"),
                ],
            )
            .gap(TourGap::default().offset(14.0).radius(12.0))
            .on_step(|st: &mut St, idx, _| st.step = idx)
            .on_close(|st: &mut St, _| st.open = false)
            .build(cx);

            row()
                .padding(32.0)
                .gap(140.0)
                .child(Tour::bind_target(cx, "tg-a", Button::new("Upload").key("tg-a").build(cx)))
                .child(Tour::bind_target(cx, "tg-b", Button::new("Save").key("tg-b").build(cx)))
        },
        (720.0, 520.0),
    );
    h.pump_rendered_frames(3, 0.016);
    h.pump_until_idle(0.016, 45);

    // 1. Unified PopupSurface + TourGap(14.0): card sits cleanly outside expanded spotlight hole.
    assert!(has_key(h.runtime(), "u-tour-g/surface"));
    let spot0 = rect_of(h.runtime(), "u-tour-g/spotlight");
    let card0 = rect_of(h.runtime(), "u-tour-g/card");
    assert!(
        card0[1] >= spot0[1] + spot0[3] + 6.5,
        "Tour card must stay outside 14px TourGap spotlight cutout: spot0={spot0:?}, card0={card0:?}"
    );

    // 2. Step 0 (cover) -> Step 1 (no cover, Primary): cover unmounts immediately with zero ghost,
    //    and BOTH spotlight and card glide together across intermediate X coordinates.
    click_key(h.runtime_mut(), "u-tour-g/next");
    assert!(
        !h.elements().iter().any(|e| e.key.as_deref() == Some("u-tour-g/cover")),
        "previous step cover must not linger over next step text"
    );
    h.pump_secs(0.06, 0.016);
    let spot_mid = rect_of(h.runtime(), "u-tour-g/spotlight")[0];
    let card_mid = rect_of(h.runtime(), "u-tour-g/card")[0];
    h.pump_until_idle(0.016, 45);
    let spot1 = rect_of(h.runtime(), "u-tour-g/spotlight")[0];
    let card1 = rect_of(h.runtime(), "u-tour-g/card")[0];
    assert!(
        spot_mid > spot0[0] + 4.0 && spot_mid < spot1 - 4.0,
        "spotlight must glide smoothly: s0={}, mid={spot_mid}, s1={spot1}",
        spot0[0]
    );
    assert!(
        card_mid > card0[0] + 4.0 && card_mid < card1 - 4.0,
        "Tour card must glide in lockstep with spotlight: c0={}, mid={card_mid}, c1={card1}",
        card0[0]
    );

    // 3. `.ant-tour-primary` footer buttons keep pure white contrast even while `prev` is hovered.
    let (px, py) = key_center(h.runtime(), "u-tour-g/prev");
    h.runtime_mut().pointer_move(px, py);
    h.pump_secs(0.20, 0.016);
    let next_btn = h.elements().into_iter().find(|e| !e.exiting && e.key.as_deref() == Some("u-tour-g/next")).expect("u-tour-g/next");
    assert_eq!(next_btn.fill, Color::WHITE, "Primary Tour next button must have solid white surface");
    let pr = rect_of(h.runtime(), "u-tour-g/prev");
    let prev_txt = h
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.text_color.is_some() && e.rect[0] >= pr[0] && e.rect[0] < pr[0] + pr[2] && e.rect[1] >= pr[1])
        .expect("prev button text");
    assert_eq!(prev_txt.text_color, Some(Color::WHITE), "hovered Primary prev text must stay white");

    // 4. Step 1 (targeted) -> Step 2 (center untargeted): strictly ONE card node (zero dual-card ghosting).
    click_key(h.runtime_mut(), "u-tour-g/next");
    h.pump_secs(0.05, 0.016);
    let card_instances = h.elements().iter().filter(|e| e.key.as_deref() == Some("u-tour-g/card")).count();
    assert_eq!(card_instances, 1, "targeted <-> centered Tour must keep a single card node");
    h.pump_until_idle(0.016, 45);
    let center_card = rect_of(h.runtime(), "u-tour-g/card");
    assert!((center_card[0] - 200.0).abs() <= 2.0, "center Tour card X expected ~200: {center_card:?}");
    assert!(!h.animating(), "settled Tour must return to 0-FPS idle");
}
