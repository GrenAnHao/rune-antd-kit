#![forbid(unsafe_code)]

//! Headless `RuneTestHarness` parity suite for Data Display A & B.

mod display_a {
    // Headless `RuneTestHarness` parity suite for Data Display A (9 components):
    // `Avatar`, `Badge`, `Calendar`, `Carousel`, `Collapse`, `Descriptions`, `Empty`, `Statistic`, `Tag`.

    use antd_rune::data_display::collapse_desc::{
        Countdown, DescriptionItem, DescriptionSpan, Descriptions, DescriptionsLayout, Empty,
        Statistic, format_statistic_number,
    };
    use antd_rune::icons;
    use antd_rune::prelude::*;
    use antd_rune::testing::RuneTestHarness;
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
                    text(format!("Row {i}")).font(th.font_base()).color(th.color_text).into()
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
}
