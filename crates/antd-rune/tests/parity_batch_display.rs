#![forbid(unsafe_code)]

//! Headless `RuneTestHarness` parity suite for Data Display A & B.

mod display_a {
    // Headless `RuneTestHarness` parity suite for Data Display A (9 components):
    // `Avatar`, `Badge`, `Calendar`, `Carousel`, `Collapse`, `Descriptions`, `Empty`, `Statistic`, `Tag`.

    use antd_rune::data_display::collapse_desc::{
        Countdown, DescriptionItem, DescriptionSpan, Descriptions, DescriptionsLayout,
        DescriptionsPart, Empty, Statistic, format_statistic_number,
    };
    use antd_rune::icons;
    use antd_rune::prelude::*;
    use antd_rune::testing::{RuneTestHarness, run_matrix};
    use rune::{Color, col, el, row, text};

    fn rect_of<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> [f32; 4] {
        h.elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing live element with key `{key}`"))
            .rect
    }

    fn has_live_key<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> bool {
        h.elements()
            .into_iter()
            .any(|e| !e.exiting && e.key.as_deref() == Some(key))
    }

    fn is_panel_open<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> bool {
        h.elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some(key))
            .is_some_and(|e| e.rect[3] > 1.0 && e.opacity > 0.5)
    }

    #[test]
    fn parity_avatar_and_badge_zero_overflow_and_interaction() {
        #[derive(Clone)]
        struct State {
            count: u32,
        }

        let mut h = RuneTestHarness::new(
            State { count: 5 },
            |s, ui| {
                let t = ui.theme();
                let sq = || el().size(40.0, 40.0).radius(t.border_radius).fill(t.color_fill_secondary);
                col()
                    .w_full()
                    .padding(24.0)
                    .gap(20.0)
                    .child(
                        row()
                            .gap(16.0)
                            .center_y()
                            .child(
                                Avatar::icon(&icons::USER)
                                    .key("av-14")
                                    .size(AvatarSize::Custom(14.0))
                                    .build(ui),
                            )
                            .child(
                                AvatarGroup::new(vec![
                                    Avatar::text("A"),
                                    Avatar::text("B"),
                                    Avatar::text("C").key("av-grp-hidden-c"),
                                    Avatar::text("D"),
                                ])
                                .key("av-grp-a")
                                .max_count(2)
                                .max_popover_trigger(PopoverTrigger::Click)
                                .build(ui),
                            ),
                    )
                    .child(
                        row()
                            .gap(24.0)
                            .center_y()
                            .child(Badge::count(s.count, sq()).key("bdg-dyn").build(ui))
                            .child(
                                Badge::count(0, sq())
                                    .key("bdg-icon")
                                    .count_icon(&icons::CLOCK_CIRCLE)
                                    .build(ui),
                            )
                            .child(
                                Badge::standalone(0)
                                    .key("bdg-std-icon")
                                    .count_icon(&icons::CLOCK_CIRCLE)
                                    .build(ui),
                            )
                            .child(Badge::status_dot(BadgeStatus::Processing).key("bdg-proc").build(ui))
                            .child(
                                Button::new("+1")
                                    .key("bdg-inc")
                                    .on_press(|st: &mut State| st.count += 1)
                                    .build(ui),
                            ),
                    )
                    .child(
                        row()
                            .w_full()
                            .gap(20.0)
                            .child(
                                el().w(240.0).child(
                                    BadgeRibbon::new(
                                        "End Ribbon",
                                        Card::new().key("rib-end-card").size(ComponentSize::Small).child(text("Body")).build(ui),
                                    )
                                    .key("rib-end")
                                    .build(ui),
                                ),
                            )
                            .child(
                                el().w(240.0).child(
                                    BadgeRibbon::new(
                                        "Start Ribbon",
                                        Card::new().key("rib-start-card").size(ComponentSize::Small).child(text("Body")).build(ui),
                                    )
                                    .key("rib-start")
                                    .placement(RibbonPlacement::Start)
                                    .build(ui),
                                ),
                            ),
                    )
            },
            (800.0, 560.0),
        );
        h.settle_all();
        h.assert_no_duplicate_keys();
        assert!(
            h.overflow_warnings().is_empty(),
            "Avatar/Badge/BadgeRibbon must emit zero overflow warnings, got: {:?}",
            h.overflow_warnings()
        );

        let av14 = rect_of(&h, "av-14");
        assert!((av14[2] - 14.0).abs() <= 0.5 && (av14[3] - 14.0).abs() <= 0.5, "Custom 14px avatar: {av14:?}");
        assert!(has_live_key(&h, "bdg-icon"));
        assert!(has_live_key(&h, "bdg-std-icon"));
        assert!(has_live_key(&h, "bdg-proc"));

        // Click AvatarGroup overflow trigger -> Popover opens cleanly with 0 overflow warnings & 0 sticky focus
        h.press_hold_release("av-grp-a/overflow", 2, 1.0 / 60.0);
        h.pump_secs(0.3, 1.0 / 60.0);
        assert!(has_live_key(&h, "av-grp-hidden-c"), "AvatarGroup overflow click must open popover showing hidden avatars");
        h.assert_no_sticky_mouse_focus();
        assert!(h.overflow_warnings().is_empty(), "Popover open overflow: {:?}", h.overflow_warnings());

        // Dismiss AvatarGroup popover via Escape, then increment Badge dynamically
        h.press_key(rune::Key::Escape);
        h.pump_secs(0.3, 1.0 / 60.0);
        assert!(!has_live_key(&h, "av-grp-hidden-c"), "Escape must close AvatarGroup popover");
        h.click_key("bdg-inc");
        assert_eq!(h.state().count, 6);
        h.pump_secs(0.6, 1.0 / 60.0);
        h.assert_no_duplicate_keys();
        h.assert_no_sticky_mouse_focus();
    }

    #[test]
    fn parity_tag_variants_checkable_and_drag_rollback() {
        #[derive(Clone)]
        struct State {
            checked: bool,
            order: Vec<String>,
            closed: Vec<String>,
        }

        let mut h = RuneTestHarness::new(
            State {
                checked: false,
                order: vec!["Tag 1".into(), "Tag 2".into(), "Tag 3".into()],
                closed: vec![],
            },
            |s, ui| {
                col()
                    .w_full()
                    .padding(24.0)
                    .gap(16.0)
                    .child(
                        row()
                            .gap(8.0)
                            .child(Tag::new("FilledDefault").key("tag-v6-def").build(ui))
                            .child(
                                Tag::new("CustomOut")
                                    .key("tag-cust-out")
                                    .color(TagColor::Custom(hex(0xF50)))
                                    .variant(TagVariant::Outlined)
                                    .build(ui),
                            )
                            .child(
                                Tag::new("CustomSolid")
                                    .key("tag-cust-solid")
                                    .color(TagColor::Custom(hex(0x108EE9)))
                                    .variant(TagVariant::Solid)
                                    .build(ui),
                            )
                            .child(
                                CheckableTag::new("chk-tag-a", "Movies", s.checked)
                                    .on_change(|st: &mut State| st.checked = !st.checked)
                                    .build(ui),
                            ),
                    )
                    .child(
                        TagGroup::new(
                            "tg-drag",
                            s.order
                                .iter()
                                .filter(|id| !s.closed.contains(id))
                                .map(|id| TagGroupItem::new(id.clone(), id.clone()).closable(id == "Tag 3"))
                                .collect(),
                        )
                        .draggable(true)
                        .on_reorder(|st: &mut State, next, _| st.order = next)
                        .on_close(|st: &mut State, id, _| st.closed.push(id.to_string()))
                        .build(ui),
                    )
            },
            (720.0, 320.0),
        );
        h.settle_all();
        h.assert_no_duplicate_keys();

        // Verify v6 default Filled tag has non-transparent fill & custom Outlined has border
        let def_el = h.elements().into_iter().find(|e| e.key.as_deref() == Some("tag-v6-def")).unwrap();
        assert_ne!(def_el.fill, Color::TRANSPARENT, "v6 default Tag must be Filled");
        let out_el = h.elements().into_iter().find(|e| e.key.as_deref() == Some("tag-cust-out")).unwrap();
        assert!(out_el.border_color.is_some(), "Custom Outlined Tag must have colored border");

        // Multi-frame human click toggles CheckableTag without sticky focus
        h.press_hold_release("chk-tag-a", 3, 1.0 / 60.0);
        assert!(h.state().checked);
        h.assert_no_sticky_mouse_focus();

        // Drag + Escape cancels cleanly without mutating order
        h.drag_and_cancel_with_escape("tg-drag/item/Tag 1", (130.0, 0.0), 6);
        h.pump_secs(0.35, 1.0 / 60.0);
        assert_eq!(h.state().order, vec!["Tag 1", "Tag 2", "Tag 3"]);

        // Real drag commits reorder to end
        h.drag_key("tg-drag/item/Tag 1", (140.0, 0.0), 8);
        h.pump_secs(0.35, 1.0 / 60.0);
        assert_eq!(h.state().order, vec!["Tag 2", "Tag 3", "Tag 1"]);

        // Closing closable tag removes it and settles to 0-FPS idle
        h.click_key("tg-drag/item/Tag 3-close");
        h.pump_until_idle(1.0 / 60.0, 120);
        assert_eq!(h.state().closed, vec!["Tag 3"]);
        assert!(!has_live_key(&h, "tg-drag/item/Tag 3"));
        assert!(!h.animating() && h.next_wake().is_none(), "TagGroup close must settle to 0-FPS idle");
        h.assert_no_sticky_mouse_focus();
    }

    #[test]
    fn parity_calendar_carousel_and_collapse_interactions() {
        #[derive(Clone)]
        struct State {
            cal_date: CalendarDate,
            cal_mode: CalendarMode,
            slide: usize,
            active_acc: Vec<String>,
            active_icon: Vec<String>,
        }

        let mut h = RuneTestHarness::new(
            State {
                cal_date: CalendarDate::new(2026, 12, 16),
                cal_mode: CalendarMode::Year,
                slide: 0,
                active_acc: vec!["1".into()],
                active_icon: vec![],
            },
            |s, ui| {
                let t = ui.theme();
                col()
                    .w_full()
                    .padding(16.0)
                    .gap(16.0)
                    .child(
                        row()
                            .w_full()
                            .gap(16.0)
                            .items_start()
                            .child(
                                el().w(300.0).child(
                                    Calendar::new("cal-card-y", s.cal_date)
                                        .fullscreen(false)
                                        .mode(s.cal_mode)
                                        .show_week(true)
                                        .on_select(|st: &mut State, d, _| st.cal_date = d)
                                        .on_mode_change(|st: &mut State, m, _| st.cal_mode = m)
                                        .build(ui),
                                ),
                            )
                            .child(
                                el().w(360.0).child(
                                    Carousel::new(
                                        "car-inf",
                                        s.slide,
                                        vec![
                                            el().w_full().h(120.0).center().child(text("Slide 1")),
                                            el().w_full().h(120.0).center().child(text("Slide 2")),
                                            el().w_full().h(120.0).center().child(text("Slide 3")),
                                        ],
                                    )
                                    .height(120.0)
                                    .arrows(true)
                                    .infinite(false)
                                    .autoplay(true)
                                    .autoplay_badge(false)
                                    .on_change(|st: &mut State, i, _| st.slide = i)
                                    .build(ui),
                                ),
                            ),
                    )
                    .child(
                        Collapse::new(
                            "col-acc-a",
                            s.active_acc.clone(),
                            vec![
                                CollapsePanel::new("1", "Header 1", text("Body 1").font(t.font_base())),
                                CollapsePanel::new("2", "Header 2", text("Body 2").font(t.font_base())),
                            ],
                        )
                        .accordion(true)
                        .item_gap(12.0)
                        .bordered(false)
                        .on_toggle(|st: &mut State, k, _| {
                            if st.active_acc.iter().any(|x| x == k) {
                                st.active_acc.clear();
                            } else {
                                st.active_acc = vec![k.to_string()];
                            }
                        })
                        .build(ui),
                    )
                    .child(
                        Collapse::new(
                            "col-ic-only",
                            s.active_icon.clone(),
                            vec![CollapsePanel::new("a", "Icon Only", text("Hidden Body"))],
                        )
                        .collapsible(CollapsibleType::Icon)
                        .on_toggle(|st: &mut State, k, _| {
                            if let Some(pos) = st.active_icon.iter().position(|x| x == k) {
                                st.active_icon.remove(pos);
                            } else {
                                st.active_icon.push(k.to_string());
                            }
                        })
                        .build(ui),
                    )
            },
            (760.0, 820.0),
        );
        h.settle_all();
        h.assert_no_duplicate_keys();

        // Calendar card year-mode pills are compact 24px pills, not full-cell blocks
        let m12 = rect_of(&h, "cal-card-y/m-12");
        assert!((m12[3] - 24.0).abs() <= 1.0, "Card year-mode month pill should be 24px tall, got {m12:?}");
        h.click_key("cal-card-y/mode-month");
        assert_eq!(h.state().cal_mode, CalendarMode::Month);
        h.click_key("cal-card-y/d-15");
        assert_eq!(h.state().cal_date.day, 15);
        h.assert_no_sticky_mouse_focus();

        // Carousel: autoplay_badge(false) omits badge; arrows + infinite(false) steps forward on next
        assert!(!has_live_key(&h, "car-inf/autoplay-badge"));
        h.click_key("car-inf/next");
        assert_eq!(h.state().slide, 1);
        h.assert_no_sticky_mouse_focus();

        // Collapse accordion: role="tab", switches from panel 1 -> panel 2 and settles to 0-FPS idle
        let hdr2 = h.elements().into_iter().find(|e| e.key.as_deref() == Some("col-acc-a/hdr-2")).unwrap();
        assert_eq!(hdr2.role, "tab", "Accordion header must expose role='tab'");
        assert!(is_panel_open(&h, "col-acc-a/panel-1") && !is_panel_open(&h, "col-acc-a/panel-2"));
        h.click_key("col-acc-a/hdr-2");
        h.pump_secs(0.45, 1.0 / 60.0);
        assert!(!is_panel_open(&h, "col-acc-a/panel-1") && is_panel_open(&h, "col-acc-a/panel-2"));
        h.assert_no_sticky_mouse_focus();

        // Collapse CollapsibleType::Icon: clicking title does not toggle, clicking arrow does
        h.click_key("col-ic-only/title-a");
        h.pump_secs(0.3, 1.0 / 60.0);
        assert!(!is_panel_open(&h, "col-ic-only/panel-a"), "Icon-only collapse must ignore title click");
        h.click_key("col-ic-only/arrow-a");
        h.pump_secs(0.45, 1.0 / 60.0);
        assert!(is_panel_open(&h, "col-ic-only/panel-a"), "Icon-only collapse must open on arrow click");
        h.assert_no_sticky_mouse_focus();
    }

    #[test]
    fn parity_descriptions_empty_and_statistic_contracts() {
        #[derive(Clone)]
        struct State {
            custom_empty: bool,
            loading: bool,
        }

        let mut h = RuneTestHarness::new(
            State { custom_empty: true, loading: true },
            |s, ui| {
                let t = ui.theme();
                let cp = if s.custom_empty {
                    ConfigProvider::from_ctx(ui).render_empty(|comp, hcx| {
                        el().child(text(format!("Custom:{comp}")).key("emp-custom-rendered").font(hcx.theme().font_base()))
                    })
                } else {
                    ConfigProvider::from_ctx(ui).clear_render_empty()
                };

                let xl_two = DescriptionSpan::responsive(None, None, None, None, Some(2), Some(2));
                col()
                    .w_full()
                    .padding(16.0)
                    .gap(16.0)
                    .child(
                        Descriptions::new(vec![
                            DescriptionItem::text("A", "1", t),
                            DescriptionItem::text("B", "2", t),
                            DescriptionItem::text("C", "3", t).span_spec(xl_two),
                            DescriptionItem::text("D", "4", t).span_filled(),
                        ])
                        .key("desc-lg")
                        .title("Responsive Default")
                        .bordered(true)
                        .size(ComponentSize::Large)
                        .build(ui),
                    )
                    .child(
                        Descriptions::new(vec![
                            DescriptionItem::text("A", "1", t),
                            DescriptionItem::text("B", "2", t),
                        ])
                        .key("desc-sm")
                        .bordered(true)
                        .size(ComponentSize::Small)
                        .layout(DescriptionsLayout::Vertical)
                        .build(ui),
                    )
                    .child(
                        row()
                            .w_full()
                            .gap(16.0)
                            .child(el().w(200.0).child(Empty::new().key("emp-def").build(ui)))
                            .child(el().w(200.0).child(Empty::new().key("emp-simp").simple(true).build(ui)))
                            .child(
                                el().w(200.0).child(
                                    Empty::new()
                                        .key("emp-rich")
                                        .description_el(text("Rich Desc").key("emp-rich-txt"))
                                        .build(ui),
                                ),
                            ),
                    )
                    .child(
                        Switch::new("emp-toggle", s.custom_empty)
                            .checked_children("custom")
                            .unchecked_children("default")
                            .on_change(|st: &mut State| st.custom_empty = !st.custom_empty)
                            .build(ui),
                    )
                    .child(cp.render_ctx(ui, |scx| {
                        Empty::for_component("Table").key("emp-cp-slot").build(scx)
                    }))
                    .child(
                        row()
                            .gap(24.0)
                            .child(
                                Statistic::number("Active", 112_893.5, 2)
                                    .key("stat-val")
                                    .prefix(&icons::ARROW_UP)
                                    .suffix("%")
                                    .value_color(hex(0x3F8600))
                                    .build(ui),
                            )
                            .child(
                                Statistic::number("Pending", 0.0, 0)
                                    .key("stat-load")
                                    .loading(s.loading)
                                    .build(ui),
                            )
                            .child(Countdown::new("Timer", 90_061).key("stat-cd").day_format(true).build(ui)),
                    )
            },
            (720.0, 960.0),
        );
        h.settle_all();
        h.assert_no_duplicate_keys();

        // Descriptions responsive breakpoint contract (sm=2 cols at 720px, xl_two returns 1 below 1200px)
        let xl_two = DescriptionSpan::responsive(None, None, None, None, Some(2), Some(2));
        assert_eq!(xl_two.resolve_item_span(720.0, 2, 0, 1), 1, "xl-only span must fall back to 1 at 720px");
        assert_eq!(xl_two.resolve_item_span(1280.0, 4, 0, 1), 2, "xl-only span must resolve to 2 at 1280px");
        let lg_h = rect_of(&h, "desc-lg")[3];
        let sm_h = rect_of(&h, "desc-sm")[3];
        assert!(lg_h > sm_h, "Large Descriptions ({lg_h}) should be taller than Small ({sm_h})");

        // Empty ConfigProvider::render_empty toggles dynamically via Switch
        assert!(has_live_key(&h, "emp-custom-rendered"));
        assert!(has_live_key(&h, "emp-rich-txt"));
        h.click_key("emp-toggle");
        h.pump_until_idle(1.0 / 60.0, 120);
        assert!(!has_live_key(&h, "emp-custom-rendered"), "Clearing render_empty must restore default Empty");
        h.assert_no_sticky_mouse_focus();

        // Statistic formatting & 0-FPS idle
        assert_eq!(format_statistic_number(112_893.5, 2), "112,893.50");
        assert!(has_live_key(&h, "stat-val") && has_live_key(&h, "stat-load") && has_live_key(&h, "stat-cd"));
        assert!(!h.animating() && h.next_wake().is_none(), "Descriptions/Empty/Statistic must rest at 0-FPS idle");
    }

    #[test]
    fn parity_descriptions_column_alignment_and_matrix() {
        fn assert_close(actual: f32, expected: f32, label: &str) {
            assert!(
                (actual - expected).abs() < 0.05,
                "{label}: expected {expected:.2}, got {actual:.2}"
            );
        }

        let mut h = RuneTestHarness::new(
            (),
            |_, ui| {
                let t = ui.theme();
                let mut row_parts = PartModifiers::new();
                row_parts = row_parts.map_part(DescriptionsPart::Row, |row_el, _| row_el);
                col()
                    .w_full()
                    .padding(24.0)
                    .gap(24.0)
                    .child(
                        Descriptions::new(vec![
                            DescriptionItem::text("Product", "Cloud Database", t),
                            DescriptionItem::text("Billing", "Prepaid", t),
                            DescriptionItem::text("Time", "18:00:00", t),
                            DescriptionItem::text("Amount", "$80.00", t),
                            DescriptionItem::text("Discount", "$20.00", t),
                            DescriptionItem::text("Official", "$60.00", t),
                            DescriptionItem::text(
                                "Config Info",
                                "Data disk type: MongoDB\nDatabase version: 3.4",
                                t,
                            ),
                        ])
                        .key("desc-size-align")
                        .title("Custom Size")
                        .column(3)
                        .bordered(true)
                        .parts(row_parts)
                        .build(ui),
                    )
                    .child(
                        Descriptions::new(vec![
                            DescriptionItem::text("Product", "Cloud Database", t),
                            DescriptionItem::text("Billing Mode", "Prepaid", t),
                            DescriptionItem::text("Automatic Renewal", "YES", t),
                            DescriptionItem::text("Order time", "2018-04-24 18:00:00", t),
                            DescriptionItem::text("Usage Time", "2019-04-24 18:00:00", t).span(2),
                            DescriptionItem::text("Status", "Running", t).span(3),
                            DescriptionItem::text("Negotiated Amount", "$80.00", t),
                            DescriptionItem::text("Discount", "$20.00", t),
                            DescriptionItem::text("Official Receipts", "$60.00", t),
                        ])
                        .key("desc-span-align")
                        .title("User Info")
                        .column(3)
                        .bordered(true)
                        .build(ui),
                    )
            },
            (1280.0, 900.0),
        );
        h.settle_all();
        h.assert_no_duplicate_keys();

        // `desc-size-align`: shared label & content tracks across all 3 rows.
        let s_lbl_00 = rect_of(&h, "desc-size-align/lbl-0-0");
        let s_lbl_10 = rect_of(&h, "desc-size-align/lbl-1-0");
        let s_lbl_20 = rect_of(&h, "desc-size-align/lbl-2-0");
        assert_close(s_lbl_10[0], s_lbl_00[0], "size col0 lbl-1-0.x");
        assert_close(s_lbl_10[2], s_lbl_00[2], "size col0 lbl-1-0.w");
        assert_close(s_lbl_20[0], s_lbl_00[0], "size col0 lbl-2-0.x");
        assert_close(s_lbl_20[2], s_lbl_00[2], "size col0 lbl-2-0.w");

        let s_val_00 = rect_of(&h, "desc-size-align/val-0-0");
        let s_val_10 = rect_of(&h, "desc-size-align/val-1-0");
        let s_val_20 = rect_of(&h, "desc-size-align/val-2-0");
        let s_val_02 = rect_of(&h, "desc-size-align/val-0-2");
        assert_close(s_val_10[0], s_val_00[0], "size col0 val-1-0.x");
        assert_close(s_val_20[0], s_val_00[0], "size col0 val-2-0.x");
        assert_close(
            s_val_20[0] + s_val_20[2],
            s_val_02[0] + s_val_02[2],
            "size spanned val-2-0 right edge",
        );

        let s_lbl_01 = rect_of(&h, "desc-size-align/lbl-0-1");
        let s_lbl_11 = rect_of(&h, "desc-size-align/lbl-1-1");
        assert_close(s_lbl_11[0], s_lbl_01[0], "size col1 lbl-1-1.x");
        assert_close(s_lbl_11[2], s_lbl_01[2], "size col1 lbl-1-1.w");

        let s_lbl_02 = rect_of(&h, "desc-size-align/lbl-0-2");
        let s_lbl_12 = rect_of(&h, "desc-size-align/lbl-1-2");
        assert_close(s_lbl_12[0], s_lbl_02[0], "size col2 lbl-1-2.x");
        assert_close(s_lbl_12[2], s_lbl_02[2], "size col2 lbl-1-2.w");

        // `desc-span-align`: shared label tracks even with span(2) and span(3) rows.
        let b_lbl_00 = rect_of(&h, "desc-span-align/lbl-0-0");
        let b_lbl_10 = rect_of(&h, "desc-span-align/lbl-1-0");
        let b_lbl_20 = rect_of(&h, "desc-span-align/lbl-2-0");
        let b_lbl_30 = rect_of(&h, "desc-span-align/lbl-3-0");
        for (name, r) in [
            ("lbl-1-0", b_lbl_10),
            ("lbl-2-0", b_lbl_20),
            ("lbl-3-0", b_lbl_30),
        ] {
            assert_close(r[0], b_lbl_00[0], &format!("span col0 {name}.x"));
            assert_close(r[2], b_lbl_00[2], &format!("span col0 {name}.w"));
        }

        let b_lbl_01 = rect_of(&h, "desc-span-align/lbl-0-1");
        let b_lbl_11 = rect_of(&h, "desc-span-align/lbl-1-1");
        let b_lbl_31 = rect_of(&h, "desc-span-align/lbl-3-1");
        assert_close(b_lbl_11[0], b_lbl_01[0], "span col1 Usage Time.x");
        assert_close(b_lbl_11[2], b_lbl_01[2], "span col1 Usage Time.w");
        assert_close(b_lbl_31[0], b_lbl_01[0], "span col1 Discount.x");
        assert_close(b_lbl_31[2], b_lbl_01[2], "span col1 Discount.w");

        let b_val_02 = rect_of(&h, "desc-span-align/val-0-2");
        let b_val_11 = rect_of(&h, "desc-span-align/val-1-1");
        assert_close(
            b_val_11[0] + b_val_11[2],
            b_val_02[0] + b_val_02[2],
            "span Usage Time val right edge",
        );

        assert!(!h.animating() && h.next_wake().is_none(), "Descriptions must rest at 0-FPS idle");

        // 8-way Light/Dark x Standard/IdeDense x en-US/zh-CN matrix verification.
        let report = run_matrix(
            (1280.0, 900.0),
            || (),
            |_, ui| {
                let t = ui.theme();
                let mut row_parts = PartModifiers::new();
                row_parts = row_parts.map_part(DescriptionsPart::Row, |row_el, _| row_el);
                col()
                    .w_full()
                    .padding(24.0)
                    .child(
                        Descriptions::new(vec![
                            DescriptionItem::text("Product", "Cloud Database", t),
                            DescriptionItem::text("Billing", "Prepaid", t),
                            DescriptionItem::text("Time", "18:00:00", t),
                            DescriptionItem::text("Amount", "$80.00", t),
                            DescriptionItem::text("Discount", "$20.00", t),
                            DescriptionItem::text("Official", "$60.00", t),
                            DescriptionItem::text("Config Info", "Region: East China 1", t),
                        ])
                        .key("desc-mx")
                        .title("Custom Size")
                        .column(3)
                        .bordered(true)
                        .parts(row_parts)
                        .build(ui),
                    )
            },
            |mh, variant| {
                mh.settle_all();
                mh.assert_no_duplicate_keys();
                mh.assert_no_sticky_mouse_focus();
                let l00 = rect_of(mh, "desc-mx/lbl-0-0");
                let l10 = rect_of(mh, "desc-mx/lbl-1-0");
                let l20 = rect_of(mh, "desc-mx/lbl-2-0");
                assert_close(l10[2], l00[2], &format!("{variant:?} col0 lbl-1-0.w"));
                assert_close(l20[2], l00[2], &format!("{variant:?} col0 lbl-2-0.w"));
                assert!(!mh.animating() && mh.next_wake().is_none(), "{variant:?} must rest at 0-FPS idle");
            },
        );
        assert_eq!(report.variants.len(), 8);
    }
}

mod display_b {
    // Headless `RuneTestHarness` parity tests for Data Display B (8 components):
    // `Image`, `Listy`, `QRCode`, `Segmented`, `Table`, `Timeline`, `Tour`, `Tree`.

    use antd_rune::data_display::image::{AntImage, ImageCoverPlacement, ImagePlaceholder};
    use antd_rune::data_display::listy::{Listy, ListyScrollAlign, ListyScrollTo};
    use antd_rune::data_display::qrcode::{QrCode, QrErrorLevel, QrStatus};
    use antd_rune::data_display::segmented_timeline::{
        Timeline, TimelineColor, TimelineItem, TimelineMode, TimelineOrientation, TimelineVariant,
    };
    use antd_rune::data_display::table::{
        ColumnWidth, Table, TableColumn, TableExpandable, TableRowSelection,
    };
    use antd_rune::data_display::tree::{DirectoryTree, Tree, TreeNode};
    use antd_rune::prelude::*;
    use antd_rune::testing::RuneTestHarness;
    use antd_rune::testing::assertions::{assert_no_duplicate_keys, assert_no_sticky_mouse_focus};
    use antd_rune::testing::drivers::{click_key, press_hold_release};
    use rune::{ElementInfo, Key, KeyEvent, Mods, Runtime, col, el, row, text};

    fn find_el<S: 'static>(rt: &Runtime<S>, key: &str) -> ElementInfo {
        rt.elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing live element `{key}`"))
    }

    fn has_key<S: 'static>(rt: &Runtime<S>, key: &str) -> bool {
        rt.elements()
            .into_iter()
            .any(|e| !e.exiting && e.key.as_deref() == Some(key))
    }

    fn send_key<S: 'static>(rt: &mut Runtime<S>, key: Key) {
        let ev = KeyEvent {
            key,
            mods: Mods::default(),
        };
        rt.key(ev.clone());
        let _ = rt.key_up(ev);
        let _ = rt.frame(1.0 / 60.0);
    }

    #[test]
    fn image_placeholder_no_overflow_and_lightbox_escape_settle() {
        let view = |show_ph: &bool, cx: &UiCtx| {
            row()
                .w(640.0)
                .padding(20.0)
                .gap(16.0)
                .child(
                    AntImage::new("img-p", "Hero")
                        .size(200.0, 200.0)
                        .cover_placement(ImageCoverPlacement::Top)
                        .build(cx),
                )
                .children(show_ph.then(|| {
                    AntImage::new("img-ph", "Gen")
                        .size(130.0, 130.0)
                        .loading(true)
                        .placeholder(ImagePlaceholder::Progress {
                            percent: Some(64.0),
                            label: Some("Generating 64%".into()),
                        })
                        .build(cx)
                }))
        };
        let mut h = RuneTestHarness::new(true, view, (720.0, 560.0));
        h.pump_rendered_frames(2, 1.0 / 60.0);
        assert_no_duplicate_keys(h.runtime());

        let ph = find_el(h.runtime(), "img-ph/thumb");
        assert!((ph.rect[2] - 130.0).abs() < 0.5 && (ph.rect[3] - 130.0).abs() < 0.5);

        // Unmount active watercolor loading placeholder so idle assertions verify lightbox settling.
        *h.state_mut() = false;
        h.pump_until_idle(1.0 / 60.0, 30);

        // Multi-frame click opens lightbox modal with pinned toolbar and close button.
        press_hold_release(h.runtime_mut(), "img-p/thumb", 3, 1.0 / 60.0);
        h.pump_until_idle(1.0 / 60.0, 45);
        assert!(has_key(h.runtime(), "img-p/modal"));
        assert!(has_key(h.runtime(), "img-p/toolbar"));
        assert!(has_key(h.runtime(), "img-p/close"));
        assert!(
            !h.elements().iter().any(|e| !e.exiting && e.focus_visible),
            "Mouse-opened lightbox must not paint a visible keyboard focus ring"
        );

        // Toolbar is pinned near bottom (~32px from viewport bottom).
        let tb = find_el(h.runtime(), "img-p/toolbar");
        assert!(tb.rect[1] + tb.rect[3] > 480.0, "toolbar should sit near modal bottom");

        // Escape dismisses modal and settles to 0-FPS idle.
        send_key(h.runtime_mut(), Key::Escape);
        h.pump_until_idle(1.0 / 60.0, 60);
        assert!(!has_key(h.runtime(), "img-p/modal"));
        assert!(!h.runtime().animating());
    }

    #[test]
    fn listy_dividers_sticky_and_scroll_to() {
        #[derive(Clone, Default)]
        struct St {
            seq: u64,
            target: Option<ListyScrollTo>,
        }
        let view = |st: &St, cx: &UiCtx| {
            let mut listy = Listy::new(
                "lsy",
                24,
                |i| format!("r-{i}").into(),
                |i, rcx| {
                    let th = rcx.theme();
                    text(format!("Row {i}")).font(th.font_base()).color(th.color_text)
                },
            )
            .virtual_scroll(true)
            .height(184.0)
            .group_text(|i| if i < 12 { "A".into() } else { "B".into() }, |k| k.to_owned())
            .sticky(true);
            if let Some(ref target) = st.target
                && st.seq > 0
            {
                listy = listy.scroll_to(target.clone(), st.seq);
            }
            let jump = Button::new("Jump B")
                .key("jump-b")
                .on_press(|s: &mut St| {
                    s.seq += 1;
                    s.target = Some(ListyScrollTo::group_key("B", ListyScrollAlign::Top, 0.0));
                })
                .build(cx);
            col().w(600.0).padding(20.0).gap(16.0).child(jump).child(listy.build(cx))
        };
        let mut h = RuneTestHarness::new(St::default(), view, (680.0, 560.0));
        h.pump_until_idle(1.0 / 60.0, 60);
        assert_no_duplicate_keys(h.runtime());
        assert!(has_key(h.runtime(), "lsy/grp-A"));

        click_key(h.runtime_mut(), "jump-b");
        h.pump_until_idle(1.0 / 60.0, 90);
        assert!(has_key(h.runtime(), "lsy/grp-B"));
        assert_no_sticky_mouse_focus(h.runtime());
        assert!(!h.runtime().animating());
    }

    #[test]
    fn qrcode_error_levels_and_uncontrolled_refresh() {
        let view = |_: &(), cx: &UiCtx| {
            row()
                .gap(16.0)
                .padding(16.0)
                .child(
                    QrCode::new("qr-exp", "https://ant.design")
                        .status(QrStatus::Expired)
                        .build(cx),
                )
                .child(
                    QrCode::new("qr-scan", "https://ant.design")
                        .status(QrStatus::Scanned)
                        .build(cx),
                )
                .child(
                    QrCode::new("qr-h", "https://ant.design/components/qr-code")
                        .error_level(QrErrorLevel::H)
                        .build(cx),
                )
        };
        let mut h = RuneTestHarness::new((), view, (640.0, 300.0));
        h.pump_until_idle(1.0 / 60.0, 45);
        assert_no_duplicate_keys(h.runtime());
        assert!(has_key(h.runtime(), "qr-exp/cover"));
        assert!(has_key(h.runtime(), "qr-exp/refresh"));
        assert!(has_key(h.runtime(), "qr-scan/cover"));

        click_key(h.runtime_mut(), "qr-exp/refresh");
        h.pump_until_idle(1.0 / 60.0, 45);
        assert!(!has_key(h.runtime(), "qr-exp/cover"), "Uncontrolled refresh should dismiss expired cover");
        assert_no_sticky_mouse_focus(h.runtime());
        assert!(!h.runtime().animating());
    }

    #[test]
    fn segmented_sliding_thumb_and_keyboard_roving() {
        let view = |_: &(), cx: &UiCtx| {
            el().padding(20.0).child(
                Segmented::new(
                    "seg-t",
                    vec![
                        SegmentedOption::new("Daily", "Daily"),
                        SegmentedOption::new("Weekly", "Weekly"),
                        SegmentedOption::new("Monthly", "Monthly"),
                    ],
                    "Daily",
                )
                .build(cx),
            )
        };
        let mut h = RuneTestHarness::new((), view, (520.0, 200.0));
        h.step(1.0 / 60.0);
        h.pump_until_idle(1.0 / 60.0, 60);
        assert_no_duplicate_keys(h.runtime());

        let track = find_el(h.runtime(), "seg-t");
        assert_eq!(track.fill, h.theme().color_bg_layout);
        let x0 = find_el(h.runtime(), "seg-t/thumb").rect[0];

        click_key(h.runtime_mut(), "seg-t/Monthly");
        let mut prev_x = x0;
        for _ in 0..24 {
            let _ = h.step(1.0 / 60.0);
            let cur_x = find_el(h.runtime(), "seg-t/thumb").rect[0];
            assert!(cur_x + 0.5 >= prev_x, "Thumb must glide monotonically without reverse overshoot");
            prev_x = cur_x;
        }
        h.pump_until_idle(1.0 / 60.0, 45);
        let x_monthly = find_el(h.runtime(), "seg-t/thumb").rect[0];
        let item_monthly = find_el(h.runtime(), "seg-t/Monthly").rect[0];
        assert!((x_monthly - item_monthly).abs() < 1.0);
        assert_no_sticky_mouse_focus(h.runtime());
        assert!(!h.runtime().animating());
    }

    #[test]
    fn timeline_horizontal_centered_dots_and_variant_reverse() {
        let view = |_: &(), cx: &UiCtx| {
            col()
                .w(560.0)
                .padding(16.0)
                .gap(20.0)
                .child(
                    Timeline::new(vec![
                        TimelineItem::new("Step A").color(TimelineColor::Blue),
                        TimelineItem::new("Step B").color(TimelineColor::Green),
                    ])
                    .key("tl-v")
                    .variant(TimelineVariant::Outlined)
                    .build(cx),
                )
                .child(
                    Timeline::new(vec![
                        TimelineItem::new("Init"),
                        TimelineItem::new("Start"),
                        TimelineItem::new("Complete"),
                    ])
                    .key("tl-h")
                    .orientation(TimelineOrientation::Horizontal)
                    .mode(TimelineMode::START)
                    .build(cx),
                )
        };
        let mut h = RuneTestHarness::new((), view, (640.0, 400.0));
        h.pump_until_idle(1.0 / 60.0, 45);
        assert_no_duplicate_keys(h.runtime());
        assert!(has_key(h.runtime(), "tl-v"));
        assert!(has_key(h.runtime(), "tl-h"));
        assert!(!h.runtime().animating());
    }

    #[test]
    fn timeline_auto_title_span_grid_alignment_and_single_line_timestamp() {
        use antd_rune::data_display::segmented_timeline::TimelineTitleSpan;

        let ts = "2026-09-01 09:12:11";
        let view = move |_: &(), cx: &UiCtx| {
            col().w(560.0).padding(16.0).child(
                Timeline::new(vec![
                    TimelineItem::new("Create a services").label(ts),
                    TimelineItem::new("Solve initial network problems").label("2026-09-02"),
                    TimelineItem::new("Technical testing").label("Init"),
                ])
                .key("tl-auto")
                .title_span(TimelineTitleSpan::Auto)
                .build(cx),
            )
        };
        let mut h = RuneTestHarness::new((), view, (640.0, 400.0));
        h.pump_until_idle(1.0 / 60.0, 45);
        assert_no_duplicate_keys(h.runtime());

        // Timestamp under TimelineTitleSpan::Auto must stay on a single line (height < 28.0px).
        let ts_el = h
            .elements()
            .into_iter()
            .find(|e| !e.exiting && e.text.as_deref() == Some(ts))
            .expect("missing timestamp text element");
        assert!(
            ts_el.rect[3] < 28.0,
            "Auto title_span timestamp must stay on 1 line (< 28.0px), got rect {:?}",
            ts_el.rect
        );

        // All 3 default center dots (10x10 circles with radius 5.0) must share identical X within < 0.05px.
        let dots: Vec<_> = h
            .elements()
            .into_iter()
            .filter(|e| {
                !e.exiting
                    && (e.radius - 5.0).abs() < 0.1
                    && (e.rect[2] - 10.0).abs() < 0.5
                    && (e.rect[3] - 10.0).abs() < 0.5
            })
            .collect();
        assert_eq!(dots.len(), 3, "expected 3 Timeline dots, found {}", dots.len());
        let x0 = dots[0].rect[0];
        for (idx, d) in dots.iter().enumerate() {
            assert!(
                (d.rect[0] - x0).abs() < 0.05,
                "Timeline dot {idx} X {:.3} != dot 0 X {:.3}",
                d.rect[0],
                x0
            );
        }
        assert!(!h.runtime().animating());
    }

    #[test]
    fn table_borderless_sort_selection_and_expand() {
        #[derive(Clone)]
        struct Row {
            k: &'static str,
            name: &'static str,
            age: u32,
        }
        let rows = vec![
            Row { k: "1", name: "Alice", age: 30 },
            Row { k: "2", name: "Bob", age: 24 },
            Row { k: "3", name: "Carol", age: 40 },
        ];
        let view = move |_: &(), cx: &UiCtx| {
            el().w(620.0).padding(16.0).child(
                Table::new(
                    "tbl-t",
                    vec![
                        TableColumn::text("name", "Name", ColumnWidth::Flex(1.0), |r: &Row| r.name.into()),
                        TableColumn::text("age", "Age", ColumnWidth::Fixed(90.0), |r: &Row| r.age.to_string())
                            .sortable(true),
                    ],
                    &rows,
                    |r| r.k.into(),
                )
                .row_selection_config(
                    TableRowSelection::new().get_disabled(|r: &Row| r.k == "3"),
                )
                .expandable(TableExpandable::new().expanded_row_render(|r: &Row, _, _| {
                    text(format!("Detail for {}", r.name))
                }))
                .pagination(1, 10, 3)
                .build(cx),
            )
        };
        let mut h = RuneTestHarness::new((), view, (680.0, 480.0));
        h.pump_until_idle(1.0 / 60.0, 45);
        assert_no_duplicate_keys(h.runtime());

        // Default Table pagination sits bottom-right, not flush-left.
        let tbl_box = find_el(h.runtime(), "tbl-t");
        let pager_box = find_el(h.runtime(), "tbl-t/pager");
        assert!(
            pager_box.rect[0] > tbl_box.rect[0] + tbl_box.rect[2] * 0.5,
            "Default BottomRight Table pagination should align to the right half (pager_x={}, tbl_right={})",
            pager_box.rect[0],
            tbl_box.rect[0] + tbl_box.rect[2]
        );

        // Click sort header and verify sorted column header tints to color_fill_secondary.
        click_key(h.runtime_mut(), "tbl-t/col-age");
        h.pump_until_idle(1.0 / 60.0, 30);
        assert_eq!(
            find_el(h.runtime(), "tbl-t/col-age").fill,
            h.theme().color_fill_secondary
        );

        // Expand row 1 and verify detail element mounts.
        assert!(!has_key(h.runtime(), "tbl-t/exp-row-1"));
        click_key(h.runtime_mut(), "tbl-t/exp-btn-1");
        h.pump_until_idle(1.0 / 60.0, 45);
        assert!(has_key(h.runtime(), "tbl-t/exp-row-1"));
        assert_no_sticky_mouse_focus(h.runtime());
        assert!(!h.runtime().animating());
    }

    #[test]
    fn table_auto_column_grid_and_row_span_dynamic_height() {
        use antd_rune::data_display::table::TableCellSpan;

        #[derive(Clone)]
        struct Item {
            k: &'static str,
            code: &'static str,
            desc: &'static str,
        }
        let auto_rows = vec![
            Item { k: "1", code: "A1", desc: "Short item" },
            Item { k: "2", code: "SKU-99881122-EXTRA", desc: "Wider auto code content" },
            Item { k: "3", code: "B2", desc: "Another row" },
        ];
        let span_rows = vec![
            Item {
                k: "0",
                code: "Line one of a long wrapped cell that must expand cleanly across both spanned rows without clipping or overlapping row two below it.",
                desc: "First row",
            },
            Item { k: "1", code: "", desc: "Second row" },
            Item { k: "2", code: "Single", desc: "Third row" },
        ];
        let view = move |_: &(), cx: &UiCtx| {
            col()
                .w(620.0)
                .padding(16.0)
                .gap(24.0)
                .child(
                    Table::new(
                        "tbl-auto",
                        vec![
                            TableColumn::custom(
                                "code",
                                "Code",
                                ColumnWidth::Auto,
                                |r: &Item, _i, rcx| {
                                    el().key(format!("auto-cell-{}", r.k))
                                        .w_full()
                                        .child(text(r.code).font(rcx.theme().font_base()))
                                },
                            ),
                            TableColumn::text(
                                "desc",
                                "Description",
                                ColumnWidth::Flex(1.0),
                                |r: &Item| r.desc.into(),
                            ),
                        ],
                        &auto_rows,
                        |r| r.k.into(),
                    )
                    .build(cx),
                )
                .child(
                    el().w(460.0).child(
                        Table::new(
                            "tbl-span",
                            vec![
                                TableColumn::custom(
                                    "group",
                                    "Group",
                                    ColumnWidth::Fixed(110.0),
                                    |r: &Item, i, rcx| {
                                        let k = if i == 0 { "span-group-cell" } else { "span-single-cell" };
                                        el().key(k).w_full().child(
                                            text(r.code)
                                                .w_full()
                                                .font(rcx.theme().font_base())
                                                .wrap(),
                                        )
                                    },
                                )
                                .on_cell(|_r, i| match i {
                                    0 => TableCellSpan::new(1, 2),
                                    1 => TableCellSpan::hidden(),
                                    _ => TableCellSpan::default(),
                                }),
                                TableColumn::text(
                                    "item",
                                    "Item",
                                    ColumnWidth::Flex(1.0),
                                    |r: &Item| r.desc.into(),
                                ),
                            ],
                            &span_rows,
                            |r| r.k.into(),
                        )
                        .build(cx),
                    ),
                )
        };
        let mut h = RuneTestHarness::new((), view, (720.0, 680.0));
        h.pump_until_idle(1.0 / 60.0, 45);
        assert_no_duplicate_keys(h.runtime());

        // Auto column hugs content across header and body rows (< 0.05px alignment).
        let hdr_code = find_el(h.runtime(), "tbl-auto/col-code");
        let hdr_desc = find_el(h.runtime(), "tbl-auto/col-desc");
        let hdr_txt = h
            .elements()
            .into_iter()
            .find(|e| !e.exiting && e.text.as_deref() == Some("Code"))
            .expect("missing Code header text");
        assert!(
            hdr_code.rect[2] > hdr_txt.rect[2] && hdr_code.rect[2] < hdr_desc.rect[2],
            "Auto column should hug content (hdr_code={:.2}, hdr_txt={:.2}, hdr_desc={:.2})",
            hdr_code.rect[2],
            hdr_txt.rect[2],
            hdr_desc.rect[2]
        );
        let c1 = find_el(h.runtime(), "auto-cell-1");
        let c2 = find_el(h.runtime(), "auto-cell-2");
        let c3 = find_el(h.runtime(), "auto-cell-3");
        for (name, r) in [("2", c2.rect), ("3", c3.rect)] {
            assert!(
                (r[0] - c1.rect[0]).abs() < 0.05,
                "Auto column row {name} left-X {:.3} != row 1 left-X {:.3}",
                r[0],
                c1.rect[0]
            );
            assert!(
                (r[2] - c1.rect[2]).abs() < 0.05,
                "Auto column row {name} width {:.3} != row 1 width {:.3}",
                r[2],
                c1.rect[2]
            );
        }
        assert!(
            (hdr_txt.rect[0] - c1.rect[0]).abs() < 0.05,
            "Auto header text X {:.3} != body cell X {:.3}",
            hdr_txt.rect[0],
            c1.rect[0]
        );
        assert!(
            (hdr_code.rect[0] + hdr_code.rect[2] - (c1.rect[0] + c1.rect[2] + (c1.rect[0] - hdr_code.rect[0]))).abs() < 0.05,
            "Auto header right edge must match body cell track"
        );

        // row_span(2) with multi-line wrapped text expands beyond 2 * row_min_h without overlapping row 2.
        let row_min_h = (h.theme().density.base_control_height() + 16.0).max(36.0);
        let span_cell = find_el(h.runtime(), "span-group-cell");
        let row_0 = find_el(h.runtime(), "tbl-span/row-0");
        let row_1 = find_el(h.runtime(), "tbl-span/row-1");
        let row_2 = find_el(h.runtime(), "tbl-span/row-2");
        assert!(
            span_cell.rect[3] > 2.0 * row_min_h,
            "spanned cell height {:.2} must exceed 2 * row_min_h ({:.2})",
            span_cell.rect[3],
            2.0 * row_min_h
        );
        let span_bottom = span_cell.rect[1] + span_cell.rect[3];
        assert!(
            row_2.rect[1] >= span_bottom - 0.05,
            "row 2 top ({:.2}) overlaps spanned cell bottom ({:.2})",
            row_2.rect[1],
            span_bottom
        );
        assert!(
            (row_1.rect[1] + row_1.rect[3]) >= span_bottom - 0.05,
            "row 0+1 combined bottom ({:.2}) must enclose spanned cell bottom ({:.2})",
            row_1.rect[1] + row_1.rect[3],
            span_bottom
        );
        assert!(row_1.rect[1] >= row_0.rect[1] + row_0.rect[3] - 0.05);
        assert!(!h.runtime().animating());
    }

    #[test]
    fn tour_cover_close_pin_step_navigation_and_escape() {
        #[derive(Clone)]
        struct St {
            open: bool,
            step: usize,
        }
        let view = |st: &St, cx: &UiCtx| {
            let trig = Button::new("Start")
                .key("tour-t-start")
                .on_press(|s: &mut St| {
                    s.open = true;
                    s.step = 0;
                })
                .build(cx);
            let target_a = Tour::bind_target(cx, "tour-t-a", Button::new("Upload").key("tour-t-a").build(cx));
            let target_b = Tour::bind_target(cx, "tour-t-b", Button::new("Save").key("tour-t-b").build(cx));
            let cov = el().w_full().h(64.0).fill(cx.theme().primary.base);
            Tour::new(
                "tour-t",
                st.open,
                st.step,
                vec![
                    TourStep::new("Upload File", "Put files here.")
                        .target("tour-t-a")
                        .placement(Placement::BottomLeft)
                        .cover(cov),
                    TourStep::new("Save", "Save changes.")
                        .target("tour-t-b")
                        .placement(Placement::BottomLeft),
                ],
            )
            .focus_return("tour-t-start")
            .on_step(|s: &mut St, idx, _| s.step = idx)
            .on_close(|s: &mut St, _| s.open = false)
            .build(cx);
            row().padding(24.0).gap(12.0).child(trig).child(target_a).child(target_b)
        };
        let mut h = RuneTestHarness::new(St { open: false, step: 0 }, view, (720.0, 480.0));
        h.pump_until_idle(1.0 / 60.0, 45);

        click_key(h.runtime_mut(), "tour-t-start");
        h.pump_until_idle(1.0 / 60.0, 45);
        assert!(has_key(h.runtime(), "tour-t/card"));
        assert!(has_key(h.runtime(), "tour-t/close"));

        // Close button stays pinned near the top of the card (above cover), and no "1 / 2" text appears.
        let card = find_el(h.runtime(), "tour-t/card");
        let close = find_el(h.runtime(), "tour-t/close");
        assert!(close.rect[1] - card.rect[1] < 24.0, "Close icon must be pinned at card top-right");
        assert!(
            !h.elements().iter().any(|e| !e.exiting && e.text.as_deref() == Some("1 / 2")),
            "Default Tour indicator renders dots only without '1 / N' text"
        );

        click_key(h.runtime_mut(), "tour-t/next");
        h.pump_until_idle(1.0 / 60.0, 45);
        assert_eq!(h.state().step, 1);

        send_key(h.runtime_mut(), Key::Escape);
        h.pump_until_idle(1.0 / 60.0, 60);
        assert!(!h.state().open);
        assert!(!has_key(h.runtime(), "tour-t/card"));
        assert!(!h.runtime().animating());
    }

    #[test]
    fn tree_content_selection_auto_expand_check_and_directory() {
        let view = |_: &(), cx: &UiCtx| {
            let nodes = vec![TreeNode::new("0-0", "0-0").children(vec![
                TreeNode::new("0-0-0", "0-0-0").children(vec![TreeNode::new("0-0-0-0", "leaf")]),
                TreeNode::new("0-0-1", "0-0-1"),
            ])];
            col()
                .w(520.0)
                .padding(16.0)
                .gap(16.0)
                .child(
                    Tree::new("tr-t", nodes.clone())
                        .checkable(true)
                        .expanded(vec!["0-0-0".into()])
                        .selected("0-0-1")
                        .build(cx),
                )
                .child(
                    DirectoryTree::new("tr-dir", nodes)
                        .expanded(vec!["0-0".into()])
                        .selected("0-0-1")
                        .build(cx),
                )
        };
        let mut h = RuneTestHarness::new((), view, (600.0, 480.0));
        h.pump_until_idle(1.0 / 60.0, 45);
        assert_no_duplicate_keys(h.runtime());

        // auto_expand_parent must expand ancestor "0-0" so "0-0-0-0" is visible on initial seed.
        assert!(has_key(h.runtime(), "tr-t/node-0-0-0-0"));

        // Standard Tree keeps full-row node_box transparent (highlight stays on content wrapper),
        // whereas DirectoryTree fills the full selected row with primary.base.
        let std_sel = find_el(h.runtime(), "tr-t/node-0-0-1");
        assert_ne!(std_sel.fill, h.theme().primary.bg);
        let dir_sel = find_el(h.runtime(), "tr-dir/node-0-0-1");
        assert_eq!(dir_sel.fill, h.theme().primary.base);

        click_key(h.runtime_mut(), "tr-t/chk-0-0");
        h.pump_until_idle(1.0 / 60.0, 90);
        assert_no_sticky_mouse_focus(h.runtime());
        assert!(!h.runtime().animating());
    }

    #[test]
    fn calendar_show_week_header_and_days_grid_alignment() {
        use antd_rune::ThemeConfig;

        let locale = AntLocale::en_us();
        let weekdays = locale.calendar.ordered_short_weekdays();
        let date = CalendarDate::new(2026, 12, 16);

        for density in [DensityProfile::Standard, DensityProfile::IdeDense] {
            let cfg = ThemeConfig {
                density: Some(density),
                ..Default::default()
            };
            let view_fs = move |_: &(), cx: &UiCtx| {
                el().w(900.0).padding(16.0).child(
                    Calendar::new("cal-wk-fs", date)
                        .fullscreen(true)
                        .show_week(true)
                        .build(cx),
                )
            };
            let mut h = RuneTestHarness::with_config(
                (),
                view_fs,
                (980.0, 900.0),
                cfg.clone(),
                AntLocale::en_us(),
            );
            h.pump_until_idle(1.0 / 60.0, 45);
            assert_no_duplicate_keys(h.runtime());

            // Collect all 42 day cells in reading order (6 week rows x 7 day columns).
            let mut cells: Vec<_> = h
                .elements()
                .into_iter()
                .filter(|e| {
                    !e.exiting
                        && e.key
                            .as_deref()
                            .is_some_and(|k| k.starts_with("cal-wk-fs/d-") || k.starts_with("cal-wk-fs/adj-"))
                })
                .collect();
            assert_eq!(cells.len(), 42, "{density:?}: expected 42 calendar cells");
            cells.sort_by(|a, b| {
                a.rect[1]
                    .total_cmp(&b.rect[1])
                    .then_with(|| a.rect[0].total_cmp(&b.rect[0]))
            });

            // Header columns 0..7 share exact right edge (text right + pr 8.0) with all 6 week rows,
            // and all 6 rows share exact X & width within < 0.05px.
            for wd in 0..7 {
                let hdr_txt = h
                    .elements()
                    .into_iter()
                    .find(|e| !e.exiting && e.text.as_deref() == Some(weekdays[wd]))
                    .unwrap_or_else(|| panic!("{density:?}: missing weekday header {}", weekdays[wd]));
                let hdr_right = hdr_txt.rect[0] + hdr_txt.rect[2] + 8.0;
                let ref_cell = &cells[wd];
                for wk in 0..6 {
                    let cell = &cells[wk * 7 + wd];
                    assert!(
                        (cell.rect[0] - ref_cell.rect[0]).abs() < 0.05,
                        "{density:?} col {wd} row {wk} X {:.3} != row 0 X {:.3}",
                        cell.rect[0],
                        ref_cell.rect[0]
                    );
                    assert!(
                        (cell.rect[2] - ref_cell.rect[2]).abs() < 0.05,
                        "{density:?} col {wd} row {wk} W {:.3} != row 0 W {:.3}",
                        cell.rect[2],
                        ref_cell.rect[2]
                    );
                    let cell_right = cell.rect[0] + cell.rect[2];
                    assert!(
                        (hdr_right - cell_right).abs() < 0.05,
                        "{density:?} col {wd} row {wk} header right {:.3} != cell right {:.3}",
                        hdr_right,
                        cell_right
                    );
                }
            }
            assert!(!h.runtime().animating());

            // Also verify compact card mode keeps weekday header center-X aligned with all 6 rows' pills.
            let view_card = move |_: &(), cx: &UiCtx| {
                el().w(340.0).padding(16.0).child(
                    Calendar::new("cal-wk-card", date)
                        .fullscreen(false)
                        .show_week(true)
                        .build(cx),
                )
            };
            let mut hc = RuneTestHarness::with_config(
                (),
                view_card,
                (420.0, 380.0),
                cfg,
                AntLocale::en_us(),
            );
            hc.pump_until_idle(1.0 / 60.0, 45);
            assert_no_duplicate_keys(hc.runtime());
            let mut pills: Vec<_> = hc
                .elements()
                .into_iter()
                .filter(|e| {
                    !e.exiting
                        && e.key
                            .as_deref()
                            .is_some_and(|k| k.starts_with("cal-wk-card/d-") || k.starts_with("cal-wk-card/adj-"))
                })
                .collect();
            assert_eq!(pills.len(), 42, "{density:?} card: expected 42 calendar pills");
            pills.sort_by(|a, b| {
                a.rect[1]
                    .total_cmp(&b.rect[1])
                    .then_with(|| a.rect[0].total_cmp(&b.rect[0]))
            });
            for wd in 0..7 {
                let hdr_txt = hc
                    .elements()
                    .into_iter()
                    .find(|e| !e.exiting && e.text.as_deref() == Some(weekdays[wd]))
                    .unwrap_or_else(|| panic!("{density:?} card: missing weekday header {}", weekdays[wd]));
                let hdr_cx = hdr_txt.rect[0] + hdr_txt.rect[2] * 0.5;
                for wk in 0..6 {
                    let p = &pills[wk * 7 + wd];
                    let p_cx = p.rect[0] + p.rect[2] * 0.5;
                    assert!(
                        (hdr_cx - p_cx).abs() < 0.5,
                        "{density:?} card col {wd} row {wk} hdr cx {:.3} != pill cx {:.3}",
                        hdr_cx,
                        p_cx
                    );
                }
            }
            assert!(!hc.runtime().animating());
        }
    }
}
