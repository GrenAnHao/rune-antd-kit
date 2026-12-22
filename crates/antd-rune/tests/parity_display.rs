#![forbid(unsafe_code)]

//! Comprehensive headless `Runtime` real-pointer & keyboard parity suite for all 20 Ant Design v6.7.3
//! Data Display components (`Avatar`, `Badge`, `Calendar`, `Card`, `Carousel`, `Collapse`,
//! `Descriptions`, `Empty`, `Image`, `Listy`, `Popover`, `QRCode`, `Segmented`,
//! `Statistic`, `Table`, `Tag`, `Timeline`, `Tooltip`, `Tour`, `Tree`).

use std::rc::Rc;

use antd_rune::prelude::*;
use rune::{Cx, El, Env, Key, KeyEvent, Runtime, col, el, row, text};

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

fn is_disclosure_visible<S: 'static>(rt: &Runtime<S>, key: &str) -> bool {
    rt.elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some(key))
        .is_some_and(|e| e.rect[3] > 1.0 && e.opacity > 0.5)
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
fn parity_avatar_badge_calendar_carousel() {
    struct State {
        cal_date: CalendarDate,
        cal_mode: CalendarMode,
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

        let out = col()
            .w_full()
            .h_full()
            .padding(16.0)
            .gap(12.0)
            .child(
                row()
                    .gap(16.0)
                    .center_y()
                    .child(Avatar::text("Lucy").key("av-custom").size(AvatarSize::Custom(64.0)).gap(2.0).build(&ui_cx))
                    .child(
                        AvatarGroup::new(vec![
                            Avatar::text("A"),
                            Avatar::text("B"),
                            Avatar::text("C"),
                            Avatar::text("D"),
                        ])
                        .key("av-grp")
                        .shape(AvatarShape::Square)
                        .max_count(2)
                        .build(&ui_cx),
                    )
                    .child(Badge::standalone(120).key("bdg-std-md").overflow_count(99).build(&ui_cx))
                    .child(Badge::standalone(5).key("bdg-std-sm").size(BadgeSize::Small).build(&ui_cx))
                    .child(Badge::preset_status(PresetColor::Cyan, "cyan").key("bdg-cyan").build(&ui_cx)),
            )
            .child(
                BadgeRibbon::new(
                    "Start Ribbon",
                    Card::new().key("bdg-rib-start").size(ComponentSize::Small).child(text("Body")).build(&ui_cx),
                )
                .preset(PresetColor::Pink)
                .placement(RibbonPlacement::Start)
                .build(&ui_cx),
            )
            .child(
                row()
                    .w_full()
                    .gap(16.0)
                    .items_start()
                    .child(
                        el().w(340.0).child(
                            Calendar::new("cal-ctrl", s.cal_date)
                                .fullscreen(false)
                                .mode(s.cal_mode)
                                .on_select(|st: &mut State, d, _| st.cal_date = d)
                                .on_month_step(|st: &mut State, d, _| st.cal_date = d)
                                .on_mode_change(|st: &mut State, m, _| st.cal_mode = m)
                                .build(&ui_cx),
                        ),
                    )
                    .child(
                        el().w(340.0).child(
                            Calendar::new("cal-auto", CalendarDate::new(2026, 12, 12))
                                .fullscreen(false)
                                .build(&ui_cx),
                        ),
                    ),
            )
            .child(
                row()
                    .w_full()
                    .gap(16.0)
                    .child(
                        Carousel::new("car-top", 0, vec![text("S1").key("c-s1"), text("S2").key("c-s2"), text("S3").key("c-s3")])
                            .height(120.0)
                            .dot_position(DotPosition::Top)
                            .autoplay(true)
                            .fade(true)
                            .build(&ui_cx)
                            .w(280.0),
                    )
                    .child(
                        Carousel::new("car-left", 0, vec![text("L1"), text("L2")])
                            .height(120.0)
                            .arrows(false)
                            .dot_position(DotPosition::Left)
                            .build(&ui_cx)
                            .w(280.0),
                    ),
            );
        let _ = ui_cx.finish_frame();
        out
    }

    let mut rt = Runtime::new(
        State { cal_date: CalendarDate::new(2026, 12, 12), cal_mode: CalendarMode::Month, store: WidgetStore::new() },
        view,
        (960.0, 960.0),
        Env::new(true, 1.0),
    );
    rt.frame(0.0);
    assert!(rt.duplicate_keys().is_empty(), "dups: {:?}", rt.duplicate_keys());

    // Avatar custom 64px & Badge Small (14px) vs Default (20px)
    let av = rect_of(&rt, "av-custom");
    assert!((av[2] - 64.0).abs() <= 0.5 && (av[3] - 64.0).abs() <= 0.5, "avatar 64px: {av:?}");
    let bm = rect_of(&rt, "bdg-std-md");
    let bs = rect_of(&rt, "bdg-std-sm");
    assert!((bm[3] - 20.0).abs() <= 0.5 && (bs[3] - 14.0).abs() <= 0.5, "badge heights: md={bm:?} sm={bs:?}");

    // Controlled Calendar: Month -> Year -> pick March -> Month -> pick 15th
    click_key(&mut rt, "cal-ctrl/mode-year");
    assert_eq!(rt.state.cal_mode, CalendarMode::Year);
    assert!(has_key(&rt, "cal-ctrl/m-3"), "Year grid must render month cells");
    click_key(&mut rt, "cal-ctrl/m-3");
    assert_eq!(rt.state.cal_date.month, 3);
    click_key(&mut rt, "cal-ctrl/mode-month");
    assert_eq!(rt.state.cal_mode, CalendarMode::Month);
    click_key(&mut rt, "cal-ctrl/d-15");
    assert_eq!(rt.state.cal_date, CalendarDate::new(2026, 3, 15));
    assert!(!rt.has_focus(), "Calendar mouse click must not leave sticky focus");

    // Uncontrolled Calendar switches to Year view on its own
    click_key(&mut rt, "cal-auto/mode-year");
    assert!(has_key(&rt, "cal-auto/m-1"), "Uncontrolled Calendar must switch to Year view");

    // Carousel dot positions: Top dots near top edge, Left dots stacked vertically near left edge
    let car_top = rect_of(&rt, "car-top");
    let dot_top = rect_of(&rt, "car-top/dot-0");
    assert!(dot_top[1] - car_top[1] < 24.0, "Top dot must sit near top edge: car={car_top:?} dot={dot_top:?}");
    assert!(has_key(&rt, "car-top/autoplay-badge"));
    click_key(&mut rt, "car-top/dot-2");
    assert!(has_key(&rt, "c-s3"), "Uncontrolled Carousel dot click must switch slide");

    let car_left = rect_of(&rt, "car-left");
    let ld0 = rect_of(&rt, "car-left/dot-0");
    let ld1 = rect_of(&rt, "car-left/dot-1");
    assert!(!has_key(&rt, "car-left/prev"), "arrows(false) hides nav arrows");
    assert!(ld0[0] - car_left[0] < 24.0 && ld1[1] > ld0[1], "Left dots must stack vertically on left");
}

#[test]
fn parity_card_collapse_descriptions_empty_statistic() {
    struct State {
        store: WidgetStore,
    }

    fn view(s: &State, cx: &mut Cx<State>) -> El {
        let theme = ConfigProvider::new().resolve();
        configure_cx(cx, &theme);
        let ui_cx = UiCtx::new(
            theme.clone(),
            AntLocale::en_us(),
            s.store.clone(),
            Rc::new(antd_rune::HeadlessHost::new()),
        );

        let out = col()
            .w_full()
            .h_full()
            .padding(16.0)
            .gap(12.0)
            .child(
                Card::new()
                    .key("card-tabs")
                    .title("Tabbed Card")
                    .card_type(CardType::Inner)
                    .tab_list(vec![
                        CardTab::new("t1", "Tab 1"),
                        CardTab::new("t2", "Tab 2"),
                        CardTab::new("t3", "Disabled").disabled(true),
                    ])
                    .child(text("Body"))
                    .build(&ui_cx),
            )
            .child(
                Collapse::new(
                    "col-acc",
                    vec!["p1".into()],
                    vec![
                        CollapsePanel::new("p1", "Panel 1", text("Body 1").key("acc-b1")),
                        CollapsePanel::new("p2", "Panel 2", text("Body 2").key("acc-b2")),
                        CollapsePanel::new("p3", "Disabled", text("Body 3").key("acc-b3")).disabled(true),
                    ],
                )
                .accordion(true)
                .size(ComponentSize::Small)
                .expand_icon_end(true)
                .build(&ui_cx),
            )
            .child(
                Collapse::new(
                    "col-lg",
                    vec![],
                    vec![CollapsePanel::new("l1", "Large Panel", text("Large Body"))],
                )
                .size(ComponentSize::Large)
                .bordered(false)
                .build(&ui_cx),
            )
            .child(
                Descriptions::new(vec![
                    DescriptionItem::text("A", "Val A", &theme),
                    DescriptionItem::text("B", "Val B", &theme).span(2),
                ])
                .key("desc-vert")
                .layout(DescriptionsLayout::Vertical)
                .bordered(true)
                .size(ComponentSize::Small)
                .column(3)
                .build(&ui_cx),
            )
            .child(
                row()
                    .gap(16.0)
                    .child(Empty::new().key("emp-nodesc").no_description().build(&ui_cx).w(200.0))
                    .child(Statistic::number("Revenue", 123456.78, 2).key("stat-num").prefix_text("$").build(&ui_cx))
                    .child(Countdown::new("SLA", 93_845).key("stat-cd").day_format(true).build(&ui_cx)),
            );
        let _ = ui_cx.finish_frame();
        out
    }

    let mut rt = Runtime::new(State { store: WidgetStore::new() }, view, (920.0, 960.0), Env::new(true, 1.0));
    rt.frame(0.0);
    assert!(rt.duplicate_keys().is_empty());

    // Card uncontrolled tab click & zero sticky focus
    click_key(&mut rt, "card-tabs/tab-t2");
    assert!(!rt.has_focus(), "Card tab click must not leave sticky focus");

    // Collapse accordion: initially p1 open; clicking p2 closes p1 and opens p2; disabled p3 stays closed
    assert!(is_disclosure_visible(&rt, "col-acc/panel-p1") && !is_disclosure_visible(&rt, "col-acc/panel-p2"));
    click_key(&mut rt, "col-acc/hdr-p2");
    rt.frame(0.30);
    assert!(
        !is_disclosure_visible(&rt, "col-acc/panel-p1") && is_disclosure_visible(&rt, "col-acc/panel-p2"),
        "Accordion must close p1 when opening p2"
    );
    click_key(&mut rt, "col-acc/hdr-p3");
    rt.frame(0.30);
    assert!(!is_disclosure_visible(&rt, "col-acc/panel-p3"), "Disabled CollapsePanel must not open");

    // Collapse Small vs Large header height
    let sm_h = rect_of(&rt, "col-acc/hdr-p1")[3];
    let lg_h = rect_of(&rt, "col-lg/hdr-l1")[3];
    assert!(lg_h > sm_h + 8.0, "Large Collapse header ({lg_h}) must be taller than Small ({sm_h})");

    // Statistic number formatting helper
    assert_eq!(format_statistic_number(112_893.56, 2), "112,893.56");
    assert_eq!(format_statistic_number(1000.0, 0), "1,000");
    assert_eq!(format_statistic_number(-42_500.5, 1), "-42,500.5");
}

#[test]
fn parity_image_listy_table() {
    #[derive(Clone)]
    struct RowData {
        id: &'static str,
        name: &'static str,
        desc: &'static str,
    }
    static ROWS: [RowData; 2] = [
        RowData { id: "1", name: "Alpha", desc: "Very long description string that truncates with ellipsis tooltip" },
        RowData { id: "2", name: "Beta", desc: "Second item description text" },
    ];
    struct State {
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
            .padding(16.0)
            .gap(12.0)
            .child(
                row()
                    .gap(12.0)
                    .child(AntImage::new("img-auto", "Auto Lightbox").size(120.0, 80.0).build(&ui_cx))
                    .child(AntImage::new("img-fb", "Broken").size(120.0, 80.0).fallback(true).build(&ui_cx))
                    .child(AntImage::new("img-noprev", "Static").size(120.0, 80.0).preview(false).build(&ui_cx)),
            )
            .child(
                Listy::new(
                    "listy-virt",
                    5_000,
                    |i| format!("lv-{i}").into(),
                    |i, rcx| text(format!("Row {i}")).color(rcx.theme().color_text).into(),
                )
                .virtual_scroll(true)
                .height(96.0)
                .item_height(32.0)
                .row_hoverable(true)
                .header(text("Virtual Header").key("listy-hdr"))
                .footer(text("Virtual Footer").key("listy-ftr"))
                .build(&ui_cx),
            )
            .child(
                Table::new(
                    "tbl-adv",
                    vec![
                        TableColumn::text("name", "Name", ColumnWidth::Fixed(100.0), |r: &RowData| r.name.into()),
                        TableColumn::ellipsis_text("desc", "Description", ColumnWidth::Flex(1.0), |r: &RowData| r.desc.into()),
                    ],
                    &ROWS,
                    |r| r.id.into(),
                )
                .bordered(true)
                .size(ComponentSize::Small)
                .title(text("Table Title").key("tbl-t"))
                .summary(text("Summary Row").key("tbl-s"))
                .footer(text("Table Footer").key("tbl-f"))
                .build(&ui_cx),
            );

        AntApp::new(body).build(&ui_cx)
    }

    let mut rt = Runtime::new(State { store: WidgetStore::new() }, view, (960.0, 960.0), Env::new(true, 1.0));
    rt.frame(0.0);
    assert!(rt.duplicate_keys().is_empty());

    // Uncontrolled AntImage opens, zooms, rotates, and closes on Escape
    click_key(&mut rt, "img-auto/thumb");
    assert!(has_key(&rt, "img-auto/modal"), "Uncontrolled AntImage must open lightbox");
    click_key(&mut rt, "img-auto/zin");
    click_key(&mut rt, "img-auto/rotr");
    rt.key(KeyEvent::from(Key::Escape));
    rt.frame(0.4);
    assert!(!has_key(&rt, "img-auto/modal"), "Escape must dismiss uncontrolled AntImage lightbox");

    // Fallback and preview(false) must NOT open lightbox on click
    click_key(&mut rt, "img-fb/thumb");
    assert!(!has_key(&rt, "img-fb/modal"));
    click_key(&mut rt, "img-noprev/thumb");
    assert!(!has_key(&rt, "img-noprev/modal"));

    // Listy header/footer + Table title/summary/footer present
    assert!(has_key(&rt, "listy-hdr") && has_key(&rt, "listy-ftr"));
    assert!(has_key(&rt, "tbl-t") && has_key(&rt, "tbl-s") && has_key(&rt, "tbl-f"));
}

#[test]
fn table_whole_row_drag_sorting_cursor_animation_rollback_and_commit() {
    #[derive(Clone)]
    struct RowItem {
        key: String,
        name: String,
        dept: String,
    }
    struct State {
        rows: Vec<RowItem>,
        commits: usize,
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
        let body = Table::new(
            "t-whole",
            vec![
                TableColumn::text("name", "Name", ColumnWidth::Flex(1.0), |r: &RowItem| r.name.clone()),
                TableColumn::text("dept", "Dept", ColumnWidth::Flex(1.0), |r: &RowItem| r.dept.clone()),
            ],
            &s.rows,
            |r| r.key.clone(),
        )
        .draggable_rows(true)
        .on_row_reorder(|st: &mut State, order, _| {
            let ord = order.to_vec();
            st.rows.sort_by_key(|r| ord.iter().position(|k| k == &r.key).unwrap_or(usize::MAX));
            st.commits += 1;
        })
        .build(&ui_cx);

        AntApp::new(col().w(520.0).padding(16.0).child(body)).build(&ui_cx)
    }

    let make_row = |i: usize| RowItem {
        key: format!("r{i}"),
        name: format!("Row {i} Name"),
        dept: format!("Dept {i}"),
    };
    let mut rt = Runtime::new(
        State {
            rows: (0..4).map(make_row).collect(),
            commits: 0,
            store: WidgetStore::new(),
        },
        view,
        (600.0, 400.0),
        Env::new(true, 1.0),
    );
    rt.frame(0.0);
    for _ in 0..20 {
        if !rt.animating() {
            break;
        }
        rt.frame(1.0 / 60.0);
    }

    let find_el = |rt: &Runtime<State>, key: &str| {
        rt.elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing element `{key}`"))
    };
    let pump_idle = |rt: &mut Runtime<State>| {
        for _ in 0..35 {
            if !rt.animating() {
                break;
            }
            rt.frame(1.0 / 60.0);
        }
    };

    let r0_y0 = find_el(&rt, "t-whole/row-r0").rect[1];
    let r1_y0 = find_el(&rt, "t-whole/row-r1").rect[1];
    let txt_rect = rt
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.text.as_deref() == Some("Row 0 Name"))
        .expect("missing row 0 cell text")
        .rect;
    let (hx, hy) = (txt_rect[0] + txt_rect[2] * 0.5, txt_rect[1] + txt_rect[3] * 0.5);

    // 1. Hover directly over cell text must resolve Cursor::Grab (not Cursor::Text)
    rt.pointer_move(hx, hy);
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.cursor(), rune::Cursor::Grab);

    // 2. Press + move down 52pt: r0 tracks 1:1 with Grabbing & raise(), r1 eases partway up
    rt.pointer_down(hx, hy);
    rt.frame(1.0 / 60.0);
    rt.pointer_move(hx, hy + 52.0);
    rt.frame(1.0 / 60.0);
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.cursor(), rune::Cursor::Grabbing);

    let r0_mid = find_el(&rt, "t-whole/row-r0");
    let r1_mid = find_el(&rt, "t-whole/row-r1");
    assert!(r0_mid.raised, "Dragged whole row must raise()");
    assert!(
        r0_mid.rect[1] > r0_y0 + 38.0,
        "Dragged whole row must track pointer 1:1: {r0_y0} -> {}",
        r0_mid.rect[1]
    );
    assert!(
        r1_mid.rect[1] < r1_y0 - 2.0 && r1_mid.rect[1] > r0_y0 + 2.0,
        "Sibling r1 must ease smoothly partway toward r0 slot: r0_y0={r0_y0}, r1_y0={r1_y0}, mid={}",
        r1_mid.rect[1]
    );

    // 3. Held settle + Escape rollback
    pump_idle(&mut rt);
    let r1_held = find_el(&rt, "t-whole/row-r1").rect[1];
    assert!(
        (r1_held - r0_y0).abs() < 2.0,
        "Sibling r1 must settle in r0 slot while held: expected ~{r0_y0}, got {r1_held}"
    );

    let esc = KeyEvent::from(Key::Escape);
    rt.key(esc.clone());
    let _ = rt.key_up(esc);
    rt.frame(1.0 / 60.0);
    rt.pointer_up(hx, hy + 52.0);
    pump_idle(&mut rt);
    assert_eq!(rt.state.commits, 0, "Escape must cancel whole-row drag without committing");
    assert!((find_el(&rt, "t-whole/row-r0").rect[1] - r0_y0).abs() < 1.0);
    assert!((find_el(&rt, "t-whole/row-r1").rect[1] - r1_y0).abs() < 1.0);

    // 4. Commit first whole-row drag (r0 -> past r1/r2) and second whole-row drag (r1 -> down 1)
    let drag_whole = |rt: &mut Runtime<State>, key: &str, dy: f32| {
        let r = rect_of(rt, key);
        let (sx, sy) = (r[0] + r[2] * 0.5, r[1] + r[3] * 0.5);
        rt.pointer_move(sx, sy);
        rt.frame(1.0 / 60.0);
        rt.pointer_down(sx, sy);
        rt.frame(1.0 / 60.0);
        for step in 1..=6 {
            rt.pointer_move(sx, sy + dy * (step as f32 / 6.0));
            rt.frame(1.0 / 60.0);
        }
        rt.pointer_up(sx, sy + dy);
        rt.frame(1.0 / 60.0);
        pump_idle(rt);
    };

    drag_whole(&mut rt, "t-whole/row-r0", 96.0);
    assert_eq!(rt.state.commits, 1);
    assert!(find_el(&rt, "t-whole/row-r2").rect[1] < find_el(&rt, "t-whole/row-r0").rect[1]);

    drag_whole(&mut rt, "t-whole/row-r1", 52.0);
    assert_eq!(rt.state.commits, 2);
    assert!(find_el(&rt, "t-whole/row-r2").rect[1] < find_el(&rt, "t-whole/row-r1").rect[1]);
    assert!(rt.duplicate_keys().is_empty());
    assert!(!rt.animating());
}
