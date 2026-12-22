#![forbid(unsafe_code)]

//! Headless real-pointer & keyboard parity integration tests for Data Entry.

mod entry_part1 {
    // Headless real-pointer & keyboard parity integration tests for Data Entry Part 1 (9 components):
    // `AutoComplete`, `Cascader`, `Checkbox`, `ColorPicker`, `DatePicker`/`RangePicker`,
    // `Form`, `Input` (+Search/Password/TextArea/OTP), `InputNumber`, and `Mentions`.


    use std::rc::Rc;

    use antd_rune::data_entry::form::{FormLabelAlign, RequiredMark};
    use antd_rune::prelude::*;
    use rune::{Color, Cx, El, Env, Key, KeyEvent, Runtime, TextEdit, col, row};

    fn has_key<S: 'static>(rt: &Runtime<S>, key: &str) -> bool {
        rt.elements().into_iter().any(|e| e.key.as_deref() == Some(key))
    }

    fn rect_of<S: 'static>(rt: &Runtime<S>, key: &str) -> [f32; 4] {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("expected element with key `{key}`"))
            .rect
    }

    fn label_of<S: 'static>(rt: &Runtime<S>, key: &str) -> String {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .and_then(|e| e.label)
            .unwrap_or_default()
    }

    fn all_text<S: 'static>(rt: &Runtime<S>) -> String {
        rt.elements().into_iter().filter_map(|e| e.text).collect::<Vec<_>>().join(" | ")
    }

    fn click_key<S: 'static>(rt: &mut Runtime<S>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("expected clickable key `{key}`"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.016);
    }

    fn type_str<S: 'static>(rt: &mut Runtime<S>, s: &str) {
        for ch in s.chars() {
            rt.key(KeyEvent::from(Key::Text(ch.to_string())));
            rt.frame(0.016);
        }
    }

    #[test]
    fn parity_auto_complete_groups_case_clear_and_keyboard() {
        #[derive(Default)]
        struct State {
            store: WidgetStore,
        }
        fn view(s: &State, cx: &mut Cx<State>) -> El {
            let theme = ConfigProvider::new().resolve();
            configure_cx(cx, &theme);
            let ui_cx = UiCtx::new(theme, AntLocale::en_us(), s.store.clone(), Rc::new(antd_rune::HeadlessHost::new()));
            let seed = TextEdit::default();
            let body = col().w(320.0).padding(24.0).gap(12.0).child(
                AutoComplete::new("pa-ac", &seed, Vec::new())
                    .groups(vec![
                        ("Topics".into(), vec!["AntDesign".into(), "AntDesign UI".into()]),
                        ("Questions".into(), vec!["AntDesign UI FAQ".into(), "Rune FAQ".into()]),
                    ])
                    .case_sensitive(false)
                    .not_found_content("No match")
                    .allow_clear(true)
                    .build(&ui_cx),
            );
            AntApp::new(body).build(&ui_cx)
        }

        let mut rt = Runtime::new(State::default(), view, (640.0, 520.0), Env::new(true, 1.0));
        rt.frame(0.0);

        click_key(&mut rt, "pa-ac");
        rt.frame(0.35);
        assert!(has_key(&rt, "pa-ac/popup"), "clicking uncontrolled AutoComplete opens grouped popup");
        assert!(all_text(&rt).contains("Topics") && all_text(&rt).contains("Questions"));

        type_str(&mut rt, "faq");
        rt.frame(0.05);
        assert!(all_text(&rt).contains("AntDesign UI FAQ") && all_text(&rt).contains("Rune FAQ"));

        // Keyboard Down -> Down -> Enter picks second match ("Rune FAQ") and closes popup
        rt.key(KeyEvent::from(Key::Down));
        rt.frame(0.016);
        rt.key(KeyEvent::from(Key::Down));
        rt.frame(0.016);
        rt.key(KeyEvent::from(Key::Enter));
        rt.frame(0.4);
        assert!(!has_key(&rt, "pa-ac/popup"), "Enter commits AutoComplete selection and closes popup");
        assert!(all_text(&rt).contains("Rune FAQ"));

        // Clear button resets text
        click_key(&mut rt, "pa-ac/clear");
        assert!(!all_text(&rt).contains("Rune FAQ"));

        // Non-matching query displays not_found_content and closes on Escape
        click_key(&mut rt, "pa-ac");
        type_str(&mut rt, "zzzz");
        rt.frame(0.35);
        assert!(all_text(&rt).contains("No match"));
        rt.key(KeyEvent::from(Key::Escape));
        rt.frame(0.4);
        assert!(!has_key(&rt, "pa-ac/popup"), "Escape closes AutoComplete popup");
    }

    #[test]
    fn parity_cascader_change_on_select_multiple_and_disabled() {
        struct State {
            store: WidgetStore,
            cos_path: Vec<String>,
            multi_paths: Vec<Vec<String>>,
        }

        fn view(s: &State, cx: &mut Cx<State>) -> El {
            let theme = ConfigProvider::new().resolve();
            configure_cx(cx, &theme);
            let ui_cx = UiCtx::new(theme, AntLocale::en_us(), s.store.clone(), Rc::new(antd_rune::HeadlessHost::new()));
            let nodes = vec![
                CascaderNode::new("zj", "Zhejiang").children(vec![
                    CascaderNode::new("hz", "Hangzhou").children(vec![CascaderNode::new("xh", "West Lake")]),
                    CascaderNode::new("nb", "Ningbo").disabled(true),
                ]),
                CascaderNode::new("js", "Jiangsu").disabled(true).children(vec![CascaderNode::new("nj", "Nanjing")]),
            ];
            let body = col()
                .w(340.0).padding(24.0).gap(16.0)
                .child(
                    Cascader::new("pa-cos", nodes.clone(), s.cos_path.clone())
                        .change_on_select(true)
                        .allow_clear(true)
                        .on_change(|st: &mut State, p, _| st.cos_path = p)
                        .build(&ui_cx),
                )
                .child(
                    Cascader::new("pa-mul", nodes, Vec::new())
                        .values(s.multi_paths.clone())
                        .allow_clear(true)
                        .on_change_multiple(|st: &mut State, ps, _| st.multi_paths = ps)
                        .build(&ui_cx),
                );
            AntApp::new(body).build(&ui_cx)
        }

        let mut rt = Runtime::new(
            State { store: WidgetStore::new(), cos_path: Vec::new(), multi_paths: Vec::new() },
            view,
            (760.0, 560.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);

        // 1. change_on_select + disabled option
        click_key(&mut rt, "pa-cos/trigger");
        rt.frame(0.35);
        // Clicking disabled "Jiangsu" does nothing
        click_key(&mut rt, "pa-cos/col-0-item-1");
        assert!(rt.state.cos_path.is_empty(), "disabled CascaderNode must not select");
        assert!(!has_key(&rt, "pa-cos/col-1"), "disabled CascaderNode must not expand");

        // Clicking parent "Zhejiang" immediately commits partial path and expands col-1
        click_key(&mut rt, "pa-cos/col-0-item-0");
        assert_eq!(rt.state.cos_path, vec!["zj".to_owned()]);
        assert!(has_key(&rt, "pa-cos/popup") && has_key(&rt, "pa-cos/col-1"));

        // Clicking disabled child "Ningbo" does nothing
        click_key(&mut rt, "pa-cos/col-1-item-1");
        assert_eq!(rt.state.cos_path, vec!["zj".to_owned()]);

        // Clicking leaf closes popup and commits full path
        click_key(&mut rt, "pa-cos/col-1-item-0");
        assert_eq!(rt.state.cos_path, vec!["zj".to_owned(), "hz".to_owned()]);
        click_key(&mut rt, "pa-cos/col-2-item-0");
        rt.frame(0.4);
        assert!(!has_key(&rt, "pa-cos/popup"));
        assert_eq!(rt.state.cos_path, vec!["zj".to_owned(), "hz".to_owned(), "xh".to_owned()]);

        // 2. Multiple mode: checking parent selects non-disabled descendant leaves; tag-x removes it
        click_key(&mut rt, "pa-mul/trigger");
        rt.frame(0.35);
        click_key(&mut rt, "pa-mul/col-0-chk-0");
        assert_eq!(rt.state.multi_paths, vec![vec!["zj".to_owned(), "hz".to_owned(), "xh".to_owned()]]);
        assert!(has_key(&rt, "pa-mul/popup"), "multiple Cascader keeps popup open on check");
        rt.key(KeyEvent::from(Key::Escape));
        rt.frame(0.4);
        assert!(!has_key(&rt, "pa-mul/popup"));
        click_key(&mut rt, "pa-mul/tag-x-0");
        assert!(rt.state.multi_paths.is_empty(), "tag-x removes selected Cascader path");
    }

    #[test]
    fn parity_color_picker_formats_custom_presets_and_clear() {
        struct State {
            store: WidgetStore,
            color: Color,
            fmt: ColorFormat,
            cleared: usize,
        }

        fn view(s: &State, cx: &mut Cx<State>) -> El {
            let theme = ConfigProvider::new().resolve();
            configure_cx(cx, &theme);
            let ui_cx = UiCtx::new(theme, AntLocale::en_us(), s.store.clone(), Rc::new(antd_rune::HeadlessHost::new()));
            let body = col().w(360.0).padding(24.0).child(
                ColorPicker::new("pa-cp", s.color)
                    .format(s.fmt)
                    .custom_text("Brand Color")
                    .allow_clear(true)
                    .presets(vec![
                        ("Brand".into(), vec![hex(0x1677FF), hex(0x722ED1)]),
                        ("Alert".into(), vec![hex(0xF5222D), hex(0x52C41A)]),
                    ])
                    .on_change(|st: &mut State, c, _| st.color = c)
                    .on_format_change(|st: &mut State, f, _| st.fmt = f)
                    .on_clear(|st: &mut State, _| st.cleared += 1)
                    .build(&ui_cx),
            );
            AntApp::new(body).build(&ui_cx)
        }

        let mut rt = Runtime::new(
            State { store: WidgetStore::new(), color: hex(0x1677FF), fmt: ColorFormat::Hsb, cleared: 0 },
            view,
            (720.0, 620.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        assert!(all_text(&rt).contains("Brand Color"));

        click_key(&mut rt, "pa-cp/trigger");
        rt.frame(0.35);
        assert!(has_key(&rt, "pa-cp/popup"));
        assert!(all_text(&rt).contains("Brand") && all_text(&rt).contains("Alert"));

        // Format cycle: HSB -> HEX -> RGB
        click_key(&mut rt, "pa-cp/fmt");
        assert_eq!(rt.state.fmt, ColorFormat::Hex);
        click_key(&mut rt, "pa-cp/fmt");
        assert_eq!(rt.state.fmt, ColorFormat::Rgb);

        // Custom preset pick updates color and keeps popup open
        click_key(&mut rt, "pa-cp/preset-1-0");
        assert_eq!(antd_rune::to_hex(rt.state.color), "#F5222D");
        assert!(has_key(&rt, "pa-cp/popup"));

        // Clear resets to transparent and invokes on_clear
        click_key(&mut rt, "pa-cp/clear");
        assert!(rt.state.color.a <= 0.001 && rt.state.cleared == 1);

        rt.key(KeyEvent::from(Key::Escape));
        rt.frame(0.4);
        assert!(!has_key(&rt, "pa-cp/popup"));
    }

    #[test]
    fn parity_date_and_range_picker_presets_bounds_and_confirm() {
        struct State {
            store: WidgetStore,
            date: Option<CalendarDate>,
            view_m: CalendarDate,
            r_start: Option<CalendarDate>,
            r_end: Option<CalendarDate>,
            r_view: CalendarDate,
        }

        fn view(s: &State, cx: &mut Cx<State>) -> El {
            let theme = ConfigProvider::new().resolve();
            configure_cx(cx, &theme);
            let ui_cx = UiCtx::new(theme, AntLocale::en_us(), s.store.clone(), Rc::new(antd_rune::HeadlessHost::new()));
            let today = CalendarDate::new(2026, 12, 12);
            let body = col()
                .w(320.0).padding(24.0).gap(16.0)
                .child(
                    DatePicker::new("pa-dp", s.date, s.view_m)
                        .today(today)
                        .min_date(CalendarDate::new(2026, 12, 5))
                        .max_date(CalendarDate::new(2026, 12, 25))
                        .need_confirm(true)
                        .presets(vec![
                            ("Yesterday".into(), today.add_days(-1)),
                            ("Last Week".into(), today.add_days(-7)),
                        ])
                        .on_change(|st: &mut State, d, _| st.date = d)
                        .on_view_change(|st: &mut State, m, _| st.view_m = m)
                        .build(&ui_cx),
                )
                .child(
                    RangePicker::new("pa-rp", s.r_start, s.r_end, s.r_view)
                        .presets(vec![("Last 7 Days".into(), today.add_days(-7), today)])
                        .on_range_change(|st: &mut State, a, b, _| {
                            st.r_start = a;
                            st.r_end = b;
                        })
                        .on_view_change(|st: &mut State, m, _| st.r_view = m)
                        .build(&ui_cx),
                );
            AntApp::new(body).build(&ui_cx)
        }

        let mut rt = Runtime::new(
            State {
                store: WidgetStore::new(),
                date: None,
                view_m: CalendarDate::new(2026, 12, 1),
                r_start: None,
                r_end: None,
                r_view: CalendarDate::new(2026, 12, 1),
            },
            view,
            (960.0, 680.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);

        // DatePicker bounds + need_confirm
        click_key(&mut rt, "pa-dp/trigger");
        rt.frame(0.35);
        click_key(&mut rt, "pa-dp/d-2"); // before min_date -> ignored
        click_key(&mut rt, "pa-dp/ok");
        rt.frame(0.4);
        assert_eq!(rt.state.date, None, "disabled out-of-range date must not commit");

        click_key(&mut rt, "pa-dp/trigger");
        rt.frame(0.35);
        click_key(&mut rt, "pa-dp/d-15");
        assert_eq!(rt.state.date, None, "need_confirm must stage without committing until OK");
        assert!(has_key(&rt, "pa-dp/panel"));
        click_key(&mut rt, "pa-dp/ok");
        rt.frame(0.4);
        assert!(!has_key(&rt, "pa-dp/panel"));
        assert_eq!(rt.state.date, Some(CalendarDate::new(2026, 12, 15)));

        // DatePicker preset commits immediately and closes
        click_key(&mut rt, "pa-dp/trigger");
        rt.frame(0.35);
        click_key(&mut rt, "pa-dp/preset-0");
        rt.frame(0.4);
        assert!(!has_key(&rt, "pa-dp/panel"));
        assert_eq!(rt.state.date, Some(CalendarDate::new(2026, 12, 11)));

        // RangePicker preset commits both bounds atomically and closes
        click_key(&mut rt, "pa-rp/trigger");
        rt.frame(0.35);
        click_key(&mut rt, "pa-rp/preset-0");
        rt.frame(0.4);
        assert!(!has_key(&rt, "pa-rp/popup"));
        assert_eq!(rt.state.r_start, Some(CalendarDate::new(2026, 12, 5)));
        assert_eq!(rt.state.r_end, Some(CalendarDate::new(2026, 12, 12)));
        click_key(&mut rt, "pa-rp/clear");
        assert!(rt.state.r_start.is_none() && rt.state.r_end.is_none());
    }

    #[test]
    fn parity_form_required_mark_feedback_and_narrow_wrap() {
        #[derive(Default)]
        struct State {
            store: WidgetStore,
        }
        fn view(s: &State, cx: &mut Cx<State>) -> El {
            let theme = ConfigProvider::new().resolve().with_viewport(cx.window_size().0);
            configure_cx(cx, &theme);
            let ui_cx = UiCtx::new(theme, AntLocale::en_us(), s.store.clone(), Rc::new(antd_rune::HeadlessHost::new()));
            let ed = TextEdit::new("val");
            let body = col().w_full().padding(16.0).child(
                Form::new()
                    .layout(FormLayout::Horizontal)
                    .item(
                        FormItem::new("f-cust", Input::new("f-cust-in", &ed).build(&ui_cx))
                            .label("Field A")
                            .required(true)
                            .required_mark(RequiredMark::Customize)
                            .tooltip("Tip A")
                            .has_feedback(true)
                            .error(Some("Required error"))
                            .layout(FormLayout::Horizontal)
                            .build(&ui_cx),
                    )
                    .item(
                        FormItem::new("f-opt", Input::new("f-opt-in", &ed).build(&ui_cx))
                            .label("Field B")
                            .required_mark(RequiredMark::Optional)
                            .label_align(FormLabelAlign::Start)
                            .has_feedback(true)
                            .success(Some("Looks good"))
                            .layout(FormLayout::Horizontal)
                            .build(&ui_cx),
                    )
                    .build(&ui_cx),
            );
            AntApp::new(body).build(&ui_cx)
        }

        // Wide desktop: horizontal row keeps label & input side-by-side
        let mut rt_wide = Runtime::new(State::default(), view, (900.0, 480.0), Env::new(true, 1.0));
        rt_wide.frame(0.0);
        let txt = all_text(&rt_wide);
        assert!(txt.contains("Required") && txt.contains("(optional)") && txt.contains("Looks good"));
        assert!(has_key(&rt_wide, "f-cust/feedback") && has_key(&rt_wide, "f-cust/tooltip"));
        assert!(has_key(&rt_wide, "f-opt/feedback"));

        // Narrow mobile (<576px): horizontal FormItem automatically stacks vertically
        let mut rt_narrow = Runtime::new(State::default(), view, (480.0, 600.0), Env::new(true, 1.0));
        rt_narrow.frame(0.0);
        let r_item = rect_of(&rt_narrow, "f-cust");
        let r_in = rect_of(&rt_narrow, "f-cust-in/box");
        assert!(r_in[1] > r_item[1] + 18.0, "narrow <576px horizontal FormItem must stack label above input: item={r_item:?}, in={r_in:?}");
    }

    #[test]
    fn parity_input_compounds_uncontrolled_count_loading_and_otp() {
        struct State {
            store: WidgetStore,
            searches: usize,
        }

        fn view(s: &State, cx: &mut Cx<State>) -> El {
            let theme = ConfigProvider::new().resolve();
            configure_cx(cx, &theme);
            let ui_cx = UiCtx::new(theme, AntLocale::en_us(), s.store.clone(), Rc::new(antd_rune::HeadlessHost::new()));
            let empty = TextEdit::default();
            let pwd_seed = TextEdit::new("secret");
            let body = col()
                .w(360.0).padding(20.0).gap(12.0)
                .child(Input::new("pa-in", &empty).count_max(5).allow_clear(true).build(&ui_cx))
                .child(PasswordInput::new("pa-pwd", &pwd_seed, false).build(&ui_cx))
                .child(
                    SearchInput::new("pa-srch-load", &empty)
                        .enter_button("Search")
                        .loading(true)
                        .on_search(|st: &mut State, _| st.searches += 1)
                        .build(&ui_cx),
                )
                .child(TextArea::new("pa-ta", &empty).allow_clear(true).show_count(true).build(&ui_cx))
                .child(OtpInput::new("pa-otp", &empty).length(4).uppercase(true).separator("-").variant(Variant::Filled).build(&ui_cx));
            AntApp::new(body).build(&ui_cx)
        }

        let mut rt = Runtime::new(State { store: WidgetStore::new(), searches: 0 }, view, (640.0, 680.0), Env::new(true, 1.0));
        rt.frame(0.0);

        // Uncontrolled Input typing + soft count_max + clear
        click_key(&mut rt, "pa-in");
        type_str(&mut rt, "HelloWorld");
        let t = all_text(&rt);
        assert!(t.contains("HelloWorld") && t.contains("10 / 5"), "expected HelloWorld & 10 / 5, got: {t}");
        click_key(&mut rt, "pa-in/clear");
        assert!(!all_text(&rt).contains("HelloWorld"));

        // Uncontrolled PasswordInput eye toggle without sticky focus
        assert_eq!(label_of(&rt, "pa-pwd/eye"), "Show password");
        click_key(&mut rt, "pa-pwd/eye");
        assert_eq!(label_of(&rt, "pa-pwd/eye"), "Hide password");
        assert!(!rt.has_focus(), "PasswordInput eye click must not leave sticky focus");

        // Loading SearchInput ignores button click
        click_key(&mut rt, "pa-srch-load/btn");
        assert_eq!(rt.state.searches, 0, "loading SearchInput must ignore clicks");

        // Uncontrolled TextArea typing + clear
        click_key(&mut rt, "pa-ta");
        type_str(&mut rt, "Line1");
        assert!(all_text(&rt).contains("Line1"));
        click_key(&mut rt, "pa-ta/clear");
        assert!(!all_text(&rt).contains("Line1"));

        // Uncontrolled OtpInput uppercase + separator
        click_key(&mut rt, "pa-otp/cell-0");
        type_str(&mut rt, "ab12");
        let otp_txt = all_text(&rt);
        assert!(otp_txt.contains("A") && otp_txt.contains("B") && otp_txt.contains("-"), "OTP uppercase/sep mismatch: {otp_txt}");
    }

    #[test]
    fn parity_input_number_uncontrolled_keyboard_formatter_and_clear() {
        struct State {
            store: WidgetStore,
            kb_val: f64,
            kb_on: bool,
        }

        fn view(s: &State, cx: &mut Cx<State>) -> El {
            let theme = ConfigProvider::new().resolve();
            configure_cx(cx, &theme);
            let ui_cx = UiCtx::new(theme, AntLocale::en_us(), s.store.clone(), Rc::new(antd_rune::HeadlessHost::new()));
            let body = col()
                .w(320.0).padding(20.0).gap(12.0)
                .child(
                    InputNumber::new("pa-num-uc", 100.0)
                        .min(0.0).max(500.0).step(10.0)
                        .formatter(|v| format!("$ {v:.0}"))
                        .allow_clear(true)
                        .build(&ui_cx),
                )
                .child(
                    InputNumber::new("pa-num-kb", s.kb_val)
                        .min(0.0).max(20.0).keyboard(s.kb_on)
                        .on_change(|st: &mut State, v, _| st.kb_val = v)
                        .build(&ui_cx),
                )
                .child(
                    Checkbox::new("pa-num-kb-chk", s.kb_on)
                        .label("Toggle keyboard")
                        .on_change(|st: &mut State| st.kb_on = !st.kb_on)
                        .build(&ui_cx),
                );
            AntApp::new(body).build(&ui_cx)
        }

        let mut rt = Runtime::new(State { store: WidgetStore::new(), kb_val: 5.0, kb_on: false }, view, (640.0, 480.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(all_text(&rt).contains("$ 100"));

        // Uncontrolled stepper + zero sticky focus + clear
        click_key(&mut rt, "pa-num-uc/up");
        assert!(all_text(&rt).contains("$ 110"));
        assert!(!rt.has_focus(), "InputNumber stepper click must not leave sticky focus");
        click_key(&mut rt, "pa-num-uc/clear");
        assert!(all_text(&rt).contains("$ 0"));

        // keyboard(false) ignores Up arrow; keyboard(true) steps on Up arrow
        click_key(&mut rt, "pa-num-kb");
        rt.key(KeyEvent::from(Key::Up));
        rt.frame(0.016);
        assert_eq!(rt.state.kb_val, 5.0, "keyboard(false) must ignore Up arrow");
        click_key(&mut rt, "pa-num-kb-chk");
        assert!(rt.state.kb_on);
        click_key(&mut rt, "pa-num-kb");
        rt.key(KeyEvent::from(Key::Up));
        rt.frame(0.016);
        assert_eq!(rt.state.kb_val, 6.0, "keyboard(true) must step on Up arrow");
    }

    #[test]
    fn parity_mentions_custom_prefix_top_placement_clear_and_escape() {
        #[derive(Default)]
        struct State {
            store: WidgetStore,
        }
        fn view(s: &State, cx: &mut Cx<State>) -> El {
            let theme = ConfigProvider::new().resolve();
            configure_cx(cx, &theme);
            let ui_cx = UiCtx::new(theme, AntLocale::en_us(), s.store.clone(), Rc::new(antd_rune::HeadlessHost::new()));
            let seed = TextEdit::default();
            let body = col().w(360.0).pt(240.0).px(24.0).child(
                Mentions::new("pa-men", &seed, vec!["afc163".into(), "rune-gpu".into()])
                    .prefixes(vec!["@".into(), "#".into()])
                    .placement_top(true)
                    .allow_clear(true)
                    .build(&ui_cx),
            );
            AntApp::new(body).build(&ui_cx)
        }

        let mut rt = Runtime::new(State::default(), view, (680.0, 520.0), Env::new(true, 1.0));
        rt.frame(0.0);

        click_key(&mut rt, "pa-men");
        type_str(&mut rt, "tag #ru");
        rt.frame(0.35);
        assert!(has_key(&rt, "pa-men/popup"), "typing custom # prefix opens Mentions popup");
        let box_r = rect_of(&rt, "pa-men/box");
        let pop_r = rect_of(&rt, "pa-men/popup");
        assert!(pop_r[1] + pop_r[3] <= box_r[1] + 2.0, "placement_top must anchor popup above input: pop={pop_r:?}, box={box_r:?}");

        click_key(&mut rt, "pa-men/m-0");
        rt.frame(0.4);
        assert!(!has_key(&rt, "pa-men/popup"));
        assert!(all_text(&rt).contains("tag #rune-gpu"));

        // Escape dismisses popup cleanly
        click_key(&mut rt, "pa-men");
        type_str(&mut rt, "@a");
        rt.frame(0.35);
        assert!(has_key(&rt, "pa-men/popup"));
        rt.key(KeyEvent::from(Key::Escape));
        rt.frame(0.4);
        assert!(!has_key(&rt, "pa-men/popup"), "Escape must dismiss Mentions popup");

        // Clear empties buffer
        click_key(&mut rt, "pa-men/clear");
        assert!(!all_text(&rt).contains("rune-gpu"));
    }

    #[test]
    fn parity_checkbox_group_indeterminate_and_disabled() {
        struct State {
            store: WidgetStore,
            vals: Vec<String>,
        }

        fn view(s: &State, cx: &mut Cx<State>) -> El {
            let theme = ConfigProvider::new().resolve();
            configure_cx(cx, &theme);
            let ui_cx = UiCtx::new(theme, AntLocale::en_us(), s.store.clone(), Rc::new(antd_rune::HeadlessHost::new()));
            let all = s.vals.len() == 2;
            let indet = !s.vals.is_empty() && !all;
            let body = col()
                .padding(20.0).gap(10.0)
                .child(
                    Checkbox::new("pa-cb-all", all)
                        .indeterminate(indet)
                        .label("All")
                        .on_change(|st: &mut State| {
                            if st.vals.len() == 2 {
                                st.vals.clear();
                            } else {
                                st.vals = vec!["a".into(), "b".into()];
                            }
                        })
                        .build(&ui_cx),
                )
                .child(
                    row().child(
                        CheckboxGroup::new(
                            "pa-cb-grp",
                            vec![
                                ChoiceOption::new("a", "Apple"),
                                ChoiceOption::new("b", "Pear"),
                                ChoiceOption::new("c", "Orange").disabled(true),
                            ],
                            s.vals.clone(),
                        )
                        .on_toggle(|st: &mut State, v, _| {
                            if let Some(p) = st.vals.iter().position(|x| x == v) {
                                st.vals.remove(p);
                            } else {
                                st.vals.push(v.to_owned());
                            }
                        })
                        .build(&ui_cx),
                    ),
                );
            AntApp::new(body).build(&ui_cx)
        }

        let mut rt = Runtime::new(State { store: WidgetStore::new(), vals: vec!["a".into()] }, view, (640.0, 400.0), Env::new(true, 1.0));
        rt.frame(0.0);

        click_key(&mut rt, "pa-cb-grp/c"); // disabled -> no change
        assert_eq!(rt.state.vals, vec!["a".to_owned()]);
        click_key(&mut rt, "pa-cb-all"); // indeterminate -> selects all
        assert_eq!(rt.state.vals, vec!["a".to_owned(), "b".to_owned()]);
        assert!(!rt.has_focus(), "Checkbox click must not leave sticky focus");
        click_key(&mut rt, "pa-cb-all"); // all -> clears all
        assert!(rt.state.vals.is_empty());
    }
}

mod entry_part2 {
    // Official Ant Design v6.7.3 parity headless `Runtime` tests for Data Entry Part 2:
    // Radio, Rate, Select, Slider (dual-thumb range / draggable track / vertical / reverse / marks_only),
    // Switch, TimePicker (12h / steps / 224px column), Transfer (search / one-way), TreeSelect
    // (checkable / search / max_count), and Upload (picture-card / max_count / preview).


    use std::rc::Rc;

    use antd_rune::icons;
    use antd_rune::prelude::*;
    use rune::{Cx, El, Env, Key, KeyEvent, Runtime, col, el, row};

    fn rect_of<S: 'static>(rt: &Runtime<S>, key: &str) -> [f32; 4] {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("expected element with key `{key}`"))
            .rect
    }

    fn has_key<S: 'static>(rt: &Runtime<S>, key: &str) -> bool {
        rt.elements().into_iter().any(|e| e.key.as_deref() == Some(key))
    }

    fn cx_of(r: [f32; 4]) -> f32 { r[0] + r[2] * 0.5 }
    fn cy_of(r: [f32; 4]) -> f32 { r[1] + r[3] * 0.5 }

    fn click_key<S: 'static>(rt: &mut Runtime<S>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("expected clickable key `{key}`"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.016);
    }

    #[test]
    fn slider_dual_thumb_range_drag_vertical_reverse_marks_only_and_escape_cancel() {
        struct State {
            store: WidgetStore,
            rng: (f32, f32),
            drag_rng: (f32, f32),
            vert_rng: (f32, f32),
            rev_val: f32,
            marks_val: f32,
        }

        fn view(s: &State, cx: &mut Cx<State>) -> El {
            let theme = ConfigProvider::new().resolve();
            configure_cx(cx, &theme);
            let ui_cx = UiCtx::new(theme, AntLocale::en_us(), s.store.clone(), Rc::new(antd_rune::HeadlessHost::new()));
            let out = col()
                .w_full()
                .h_full()
                .padding(24.0)
                .gap(20.0)
                .child(
                    el().w(414.0).child(
                        Slider::new_range("pb-rng", s.rng.0, s.rng.1)
                            .range(0.0, 100.0)
                            .step(1.0)
                            .on_range_change(|st: &mut State, lo, hi, _| st.rng = (lo, hi))
                            .build(&ui_cx),
                    ),
                )
                .child(
                    el().w(414.0).child(
                        Slider::new_range("pb-dt", s.drag_rng.0, s.drag_rng.1)
                            .range(0.0, 100.0)
                            .step(1.0)
                            .draggable_track(true)
                            .on_range_change(|st: &mut State, lo, hi, _| st.drag_rng = (lo, hi))
                            .build(&ui_cx),
                    ),
                )
                .child(
                    Slider::new("pb-rev", s.rev_val)
                        .width(314.0)
                        .reverse(true)
                        .on_change(|st: &mut State, v, _| st.rev_val = v)
                        .build(&ui_cx),
                )
                .child(
                    Slider::new("pb-mo", s.marks_val)
                        .width(314.0)
                        .marks(vec![(0.0, "0"), (26.0, "26"), (37.0, "37"), (100.0, "100")])
                        .marks_only(true)
                        .on_change(|st: &mut State, v, _| st.marks_val = v)
                        .build(&ui_cx),
                )
                .child(
                    Slider::new_range("pb-vert", s.vert_rng.0, s.vert_rng.1)
                        .vertical(true)
                        .height(214.0)
                        .step(1.0)
                        .on_range_change(|st: &mut State, lo, hi, _| st.vert_rng = (lo, hi))
                        .build(&ui_cx),
                );
            let _ = ui_cx.finish_frame();
            out
        }

        let mut rt = Runtime::new(
            State {
                store: WidgetStore::new(),
                rng: (20.0, 60.0),
                drag_rng: (20.0, 50.0),
                vert_rng: (20.0, 60.0),
                rev_val: 30.0,
                marks_val: 0.0,
            },
            view,
            (720.0, 680.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        rt.frame(0.016);

        // 1. Dual-thumb horizontal drag (414px bar => 400px usable rail => 4px per 1.0 unit)
        let h1_before = rect_of(&rt, "pb-rng/handle-1");
        let mid_y = cy_of(h1_before);
        let start_x = cx_of(h1_before);
        rt.pointer_down(start_x, mid_y);
        rt.frame(0.016);
        rt.pointer_move(start_x + 80.0, mid_y); // +20 units => 80.0
        rt.frame(0.016);
        rt.pointer_up(start_x + 80.0, mid_y);
        rt.frame(0.016);
        assert!((rt.state.rng.0 - 20.0).abs() <= 0.5 && (rt.state.rng.1 - 80.0).abs() <= 1.0, "got {:?}", rt.state.rng);

        // Drag low thumb across high thumb -> stays sorted!
        let h0 = rect_of(&rt, "pb-rng/handle-0");
        rt.pointer_down(cx_of(h0), mid_y);
        rt.frame(0.016);
        rt.pointer_move(cx_of(h0) + 280.0, mid_y); // +70 units -> 90 > 80 -> sorted (80, 90)
        rt.frame(0.016);
        rt.pointer_up(cx_of(h0) + 280.0, mid_y);
        rt.frame(0.016);
        assert!(rt.state.rng.0 <= rt.state.rng.1 && rt.state.rng.1 >= 88.0, "crossing failed: {:?}", rt.state.rng);

        // Escape mid-drag reverts BOTH thumbs cleanly
        let saved = rt.state.rng;
        let h1_cur = rect_of(&rt, "pb-rng/handle-1");
        rt.pointer_down(cx_of(h1_cur), mid_y);
        rt.frame(0.016);
        rt.pointer_move(cx_of(h1_cur) - 200.0, mid_y);
        rt.frame(0.016);
        assert_ne!(rt.state.rng, saved);
        rt.key(KeyEvent::from(Key::Escape));
        rt.frame(0.016);
        assert_eq!(rt.state.rng, saved, "Escape must restore exact range tuple");

        // 2. Draggable track shifts both thumbs together keeping span = 30
        let dt_h0 = rect_of(&rt, "pb-dt/handle-0");
        let dt_h1 = rect_of(&rt, "pb-dt/handle-1");
        let track_mid_x = (cx_of(dt_h0) + cx_of(dt_h1)) * 0.5;
        let track_mid_y = cy_of(dt_h0);
        rt.pointer_down(track_mid_x, track_mid_y);
        rt.frame(0.016);
        rt.pointer_move(track_mid_x + 80.0, track_mid_y); // +20 units => (40, 70)
        rt.frame(0.016);
        rt.pointer_up(track_mid_x + 80.0, track_mid_y);
        rt.frame(0.016);
        assert!(
            (rt.state.drag_rng.0 - 40.0).abs() <= 1.5 && (rt.state.drag_rng.1 - 70.0).abs() <= 1.5,
            "draggable track expected (40, 70), got {:?}",
            rt.state.drag_rng
        );

        // 3. Reversed slider: clicking near left edge sets high value (~90+)
        let rev_bar = rect_of(&rt, "pb-rev");
        rt.pointer_down(rev_bar[0] + 15.0, cy_of(rev_bar));
        rt.pointer_up(rev_bar[0] + 15.0, cy_of(rev_bar));
        rt.frame(0.016);
        assert!(rt.state.rev_val >= 90.0, "reversed slider left-click expected >= 90, got {}", rt.state.rev_val);

        // 4. marks_only (step = null) snaps strictly to mark value (37.0)
        let mo_bar = rect_of(&rt, "pb-mo");
        let click_40pct = mo_bar[0] + 7.0 + (mo_bar[2] - 14.0) * 0.40;
        rt.pointer_down(click_40pct, cy_of(mo_bar));
        rt.pointer_up(click_40pct, cy_of(mo_bar));
        rt.frame(0.016);
        assert!((rt.state.marks_val - 37.0).abs() < 0.01, "marks_only expected 37.0, got {}", rt.state.marks_val);

        // 5. Vertical dual-thumb slider: dragging handle-1 UP (smaller y) increases high value
        let v_bar = rect_of(&rt, "pb-vert");
        assert!((v_bar[3] - 214.0).abs() <= 1.0, "vertical slider height mismatch: {v_bar:?}");
        let vh1 = rect_of(&rt, "pb-vert/handle-1");
        rt.pointer_down(cx_of(vh1), cy_of(vh1));
        rt.frame(0.016);
        rt.pointer_move(cx_of(vh1), cy_of(vh1) - 50.0); // 200px usable => +25 units => 85.0
        rt.frame(0.016);
        rt.pointer_up(cx_of(vh1), cy_of(vh1) - 50.0);
        rt.frame(0.016);
        assert!(rt.state.vert_rng.1 >= 82.0, "vertical slider expected high >= 82, got {:?}", rt.state.vert_rng);
    }

    #[test]
    fn radio_block_disabled_switch_icons_and_rate_clear_custom_chars() {
        struct State {
            store: WidgetStore,
            rad: String,
            dis_rad: String,
            dis_chk: Vec<String>,
            sw: bool,
            rate_clr: f32,
            rate_noclr: f32,
        }

        fn view(s: &State, cx: &mut Cx<State>) -> El {
            let theme = ConfigProvider::new().resolve();
            configure_cx(cx, &theme);
            let ui_cx = UiCtx::new(theme, AntLocale::en_us(), s.store.clone(), Rc::new(antd_rune::HeadlessHost::new()));
            let opts = || {
                vec![
                    ChoiceOption::new("a", "Apple"),
                    ChoiceOption::new("b", "Pear"),
                    ChoiceOption::new("c", "Orange"),
                ]
            };
            let out = col()
                .w(420.0)
                .padding(20.0)
                .gap(14.0)
                .child(
                    RadioGroup::new("pb-rad-blk", opts(), s.rad.clone())
                        .option_type(RadioOptionType::Button)
                        .button_style(RadioButtonStyle::Solid)
                        .block(true)
                        .on_change(|st: &mut State, v, _| st.rad = v.to_owned())
                        .build(&ui_cx),
                )
                .child(
                    RadioGroup::new("pb-rad-dis", opts(), s.dis_rad.clone())
                        .disabled(true)
                        .on_change(|st: &mut State, v, _| st.dis_rad = v.to_owned())
                        .build(&ui_cx),
                )
                .child(
                    CheckboxGroup::new("pb-chk-dis", opts(), s.dis_chk.clone())
                        .disabled(true)
                        .on_toggle(|st: &mut State, v, _| st.dis_chk.push(v.to_owned()))
                        .build(&ui_cx),
                )
                .child(
                    Switch::new("pb-sw-ic", s.sw)
                        .checked_icon(&icons::SMILE)
                        .checked_children("Happy")
                        .unchecked_icon(&icons::DISLIKE)
                        .unchecked_children("Sad")
                        .on_change(|st: &mut State| st.sw = !st.sw)
                        .build(&ui_cx),
                )
                .child(
                    row()
                        .gap(16.0)
                        .child(
                            Rate::new("pb-rate-clr", s.rate_clr)
                                .allow_half(true)
                                .allow_clear(true)
                                .tooltips(["terrible", "bad", "normal", "good", "wonderful"])
                                .character("好")
                                .on_change(|st: &mut State, v, _| st.rate_clr = v)
                                .build(&ui_cx),
                        )
                        .child(
                            Rate::new("pb-rate-noclr", s.rate_noclr)
                                .allow_clear(false)
                                .character_icon(&icons::HEART_FILLED)
                                .on_change(|st: &mut State, v, _| st.rate_noclr = v)
                                .build(&ui_cx),
                        ),
                );
            let _ = ui_cx.finish_frame();
            out
        }

        let mut rt = Runtime::new(
            State {
                store: WidgetStore::new(),
                rad: "a".into(),
                dis_rad: "a".into(),
                dis_chk: vec!["a".into()],
                sw: true,
                rate_clr: 0.0,
                rate_noclr: 3.0,
            },
            view,
            (560.0, 420.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);

        // RadioGroup block equal-width buttons
        let ra = rect_of(&rt, "pb-rad-blk/a");
        let rb = rect_of(&rt, "pb-rad-blk/b");
        let rc = rect_of(&rt, "pb-rad-blk/c");
        assert!((ra[2] - rb[2]).abs() <= 1.5 && (rb[2] - rc[2]).abs() <= 1.5, "block buttons unequal: {ra:?} {rb:?} {rc:?}");
        click_key(&mut rt, "pb-rad-blk/b");
        assert_eq!(rt.state.rad, "b");
        assert!(!rt.has_focus(), "Radio button click must not leave sticky focus");

        // Disabled RadioGroup & CheckboxGroup ignore clicks
        click_key(&mut rt, "pb-rad-dis/b");
        assert_eq!(rt.state.dis_rad, "a");
        click_key(&mut rt, "pb-chk-dis/b");
        assert_eq!(rt.state.dis_chk, vec!["a"]);

        // Switch icon + text auto-expands beyond 44px and toggles without sticky focus
        let sw_r = rect_of(&rt, "pb-sw-ic");
        assert!(sw_r[2] > 60.0, "icon+text Switch should expand width, got {sw_r:?}");
        click_key(&mut rt, "pb-sw-ic");
        assert!(!rt.state.sw);
        assert!(!rt.has_focus(), "Switch click must not leave sticky focus");

        // Rate allow_half + allow_clear + tooltips + custom character
        click_key(&mut rt, "pb-rate-clr/star-4-half");
        assert!((rt.state.rate_clr - 3.5).abs() < 0.01);
        click_key(&mut rt, "pb-rate-clr/star-4-half");
        assert!((rt.state.rate_clr - 0.0).abs() < 0.01, "allow_clear must clear to 0.0");

        // Rate allow_clear(false) keeps 3.0 on repeat click
        click_key(&mut rt, "pb-rate-noclr/star-3");
        assert!((rt.state.rate_noclr - 3.0).abs() < 0.01);
    }

    #[test]
    fn select_tags_max_count_max_tag_count_groups_and_keyboard() {
        struct State {
            store: WidgetStore,
            multi: Vec<String>,
            multi_open: bool,
        }

        fn view(s: &State, cx: &mut Cx<State>) -> El {
            let theme = ConfigProvider::new().resolve();
            configure_cx(cx, &theme);
            let ui_cx = UiCtx::new(theme, AntLocale::en_us(), s.store.clone(), Rc::new(antd_rune::HeadlessHost::new()));
            let opts = vec![
                SelectOption::new("a", "Alpha").group("Core"),
                SelectOption::new("b", "Beta").group("Core"),
                SelectOption::new("c", "Gamma").group("Extra"),
            ];

            let body = col()
                .w(320.0)
                .padding(20.0)
                .gap(14.0)
                .child(
                    Select::new("pb-sel-tags", opts.clone())
                        .mode(SelectMode::Tags)
                        .allow_clear(true)
                        .build(&ui_cx),
                )
                .child(
                    Select::new("pb-sel-max", opts)
                        .mode(SelectMode::Multiple)
                        .values(s.multi.clone())
                        .open(s.multi_open)
                        .max_count(2)
                        .max_tag_count(1)
                        .allow_clear(true)
                        .on_toggle(|st: &mut State| st.multi_open = !st.multi_open)
                        .on_close(|st: &mut State, _| st.multi_open = false)
                        .on_clear(|st: &mut State, _| st.multi.clear())
                        .on_choose(|st: &mut State, v, _| {
                            if let Some(p) = st.multi.iter().position(|x| x == v) {
                                st.multi.remove(p);
                            } else {
                                st.multi.push(v.to_owned());
                            }
                        })
                        .build(&ui_cx),
                );
            AntApp::new(body).build(&ui_cx)
        }

        let mut rt = Runtime::new(
            State { store: WidgetStore::new(), multi: vec!["a".into()], multi_open: false },
            view,
            (600.0, 480.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        rt.frame(0.016);

        // Tags mode: open, focus built-in search, type custom tag + Enter -> creates chip!
        click_key(&mut rt, "pb-sel-tags/trigger");
        rt.frame(0.016);
        assert!(has_key(&rt, "pb-sel-tags/popup"));
        click_key(&mut rt, "pb-sel-tags/search");
        rt.key(KeyEvent::from(Key::Text("RuneTag".into())));
        rt.frame(0.016);
        rt.key(KeyEvent::from(Key::Enter));
        rt.frame(0.016);
        assert!(has_key(&rt, "pb-sel-tags/chip-RuneTag"), "Tags mode must create new chip on Enter");
        rt.key(KeyEvent::from(Key::Escape));
        rt.frame(0.4);
        assert!(!has_key(&rt, "pb-sel-tags/popup"), "Escape must close Tags Select");

        // Multiple max_count(2) + max_tag_count(1)
        click_key(&mut rt, "pb-sel-max/trigger");
        rt.frame(0.016);
        click_key(&mut rt, "pb-sel-max/opt-1"); // pick Beta -> len = 2
        assert_eq!(rt.state.multi, vec!["a", "b"]);
        assert!(has_key(&rt, "pb-sel-max/tag-rest"), "max_tag_count(1) must render +1 ... badge");
        // 3rd option is now disabled by max_count(2)
        click_key(&mut rt, "pb-sel-max/opt-2");
        assert_eq!(rt.state.multi.len(), 2, "max_count(2) must block selecting a 3rd item");
        rt.key(KeyEvent::from(Key::Escape));
        rt.frame(0.016);
        assert!(!rt.state.multi_open);
        click_key(&mut rt, "pb-sel-max/clear");
        assert!(rt.state.multi.is_empty(), "allow_clear must empty selection");
    }

    #[test]
    fn time_picker_12h_steps_and_tree_select_checkable_search() {
        struct State {
            store: WidgetStore,
            t: Option<TimeValue>,
            t_open: bool,
        }

        fn view(s: &State, cx: &mut Cx<State>) -> El {
            let theme = ConfigProvider::new().resolve();
            configure_cx(cx, &theme);
            let ui_cx = UiCtx::new(theme, AntLocale::en_us(), s.store.clone(), Rc::new(antd_rune::HeadlessHost::new()));
            let tree = vec![TreeNode::new("p1", "Parent 1").children(vec![
                TreeNode::new("l1", "Leaf Alpha"),
                TreeNode::new("l2", "Leaf Beta"),
            ])];

            let body = col()
                .w(300.0)
                .padding(20.0)
                .gap(16.0)
                .child(
                    TimePicker::new("pb-tp12", s.t)
                        .open(s.t_open)
                        .use_12_hours(true)
                        .minute_step(15)
                        .on_toggle(|st: &mut State| st.t_open = !st.t_open)
                        .on_close(|st: &mut State, _| st.t_open = false)
                        .on_change(|st: &mut State, v, _| st.t = Some(v))
                        .on_clear(|st: &mut State, _| st.t = None)
                        .build(&ui_cx),
                )
                .child(
                    TreeSelect::new("pb-ts-chk", tree)
                        .tree_checkable(true)
                        .tree_default_expand_all(true)
                        .searchable(true)
                        .allow_clear(true)
                        .build(&ui_cx),
                );
            AntApp::new(body).build(&ui_cx)
        }

        let mut rt = Runtime::new(
            State { store: WidgetStore::new(), t: Some(TimeValue::new(9, 0, 0)), t_open: false },
            view,
            (640.0, 540.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);

        // TimePicker 12h + minute_step(15) + 56px official column width
        click_key(&mut rt, "pb-tp12/trigger");
        rt.frame(0.4);
        let hr_col = rect_of(&rt, "pb-tp12/hr");
        assert!((hr_col[2] - 56.0).abs() <= 1.0, "TimePicker column width must match official 56px, got {hr_col:?}");
        assert!(!has_key(&rt, "pb-tp12/min-1"), "minute_step(15) must skip minute 1");
        click_key(&mut rt, "pb-tp12/min-30");
        click_key(&mut rt, "pb-tp12/mer-1"); // PM: 9 -> 21
        click_key(&mut rt, "pb-tp12/ok");
        rt.frame(0.4);
        assert!(!rt.state.t_open);
        assert_eq!(rt.state.t, Some(TimeValue::new(21, 30, 0)));

        // TreeSelect checkable cascading + clear + search + Escape
        click_key(&mut rt, "pb-ts-chk/trigger");
        rt.frame(0.4);
        assert!(has_key(&rt, "pb-ts-chk/popup"));
        click_key(&mut rt, "pb-ts-chk/tree/chk-p1");
        assert!(has_key(&rt, "pb-ts-chk/chip-l1") && has_key(&rt, "pb-ts-chk/chip-l2"), "checking parent must cascade to both leaves");
        click_key(&mut rt, "pb-ts-chk/search");
        rt.key(KeyEvent::from(Key::Text("Beta".into())));
        rt.frame(0.016);
        assert!(!has_key(&rt, "pb-ts-chk/tree/node-l1") && has_key(&rt, "pb-ts-chk/tree/node-l2"), "search must filter tree nodes");
        rt.key(KeyEvent::from(Key::Escape));
        rt.frame(0.4);
        assert!(!has_key(&rt, "pb-ts-chk/popup"));
        click_key(&mut rt, "pb-ts-chk/clear");
        rt.frame(0.4);
        assert!(!has_key(&rt, "pb-ts-chk/chip-l1"));
    }

    #[test]
    fn transfer_search_oneway_and_upload_picture_card_max_count() {
        struct State {
            store: WidgetStore,
            ow: TransferState,
            files: Vec<UploadFile>,
            previewed: Option<String>,
        }

        fn view(s: &State, cx: &mut Cx<State>) -> El {
            let theme = ConfigProvider::new().resolve();
            configure_cx(cx, &theme);
            let ui_cx = UiCtx::new(theme, AntLocale::en_us(), s.store.clone(), Rc::new(antd_rune::HeadlessHost::new()));
            let items = vec![
                TransferItem::new("k1", "Button"),
                TransferItem::new("k2", "Select"),
                TransferItem::new("k3", "Table"),
            ];
            let out = col()
                .w_full()
                .padding(20.0)
                .gap(16.0)
                .child(
                    Transfer::new("pb-tr-ow", items)
                        .show_search(true)
                        .one_way(true)
                        .on_toggle_item(|st: &mut State, r, k, _| if r { st.ow.toggle_right(k) } else { st.ow.toggle_left(k) })
                        .on_move(|st: &mut State, to_r, _| if to_r { st.ow.move_to_right() })
                        .on_remove_target(|st: &mut State, k, _| st.ow.remove_from_right(k))
                        .build(&s.ow, &ui_cx),
                )
                .child(
                    Upload::new("pb-up-card", s.files.clone())
                        .picture_card()
                        .max_count(2)
                        .on_trigger(|st: &mut State, _| {
                            let n = st.files.len() + 1;
                            st.files.push(UploadFile { uid: format!("u{n}"), name: format!("img-{n}.png"), status: UploadStatus::Done });
                        })
                        .on_remove(|st: &mut State, uid, _| st.files.retain(|f| f.uid != uid))
                        .on_preview(|st: &mut State, uid, _| st.previewed = Some(uid.to_owned()))
                        .build(&ui_cx),
                );
            let _ = ui_cx.finish_frame();
            out
        }

        let mut rt = Runtime::new(
            State {
                store: WidgetStore::new(),
                ow: TransferState { target_keys: vec!["k3".into()], left_checked: Vec::new(), right_checked: Vec::new() },
                files: vec![UploadFile { uid: "u1".into(), name: "img-1.png".into(), status: UploadStatus::Done }],
                previewed: None,
            },
            view,
            (760.0, 620.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);

        // Transfer one_way hides to-left button and supports per-item delete on target panel
        assert!(!has_key(&rt, "pb-tr-ow/to-left"), "one_way must hide to-left button");
        click_key(&mut rt, "pb-tr-ow/right-del-k3");
        assert!(rt.state.ow.target_keys.is_empty(), "one_way delete must return item to source");

        // Transfer live search filters source items
        click_key(&mut rt, "pb-tr-ow/left-search");
        rt.key(KeyEvent::from(Key::Text("Sel".into())));
        rt.frame(0.016);
        assert!(has_key(&rt, "pb-tr-ow/left-row-k2") && !has_key(&rt, "pb-tr-ow/left-row-k1"));
        click_key(&mut rt, "pb-tr-ow/left-search-clear");
        assert!(has_key(&rt, "pb-tr-ow/left-row-k1"));

        // Upload picture_card size = 102x102 + max_count(2) hides trigger + preview & remove work
        let tile = rect_of(&rt, "pb-up-card/file-u1");
        assert!((tile[2] - 102.0).abs() <= 1.0 && (tile[3] - 102.0).abs() <= 1.0, "picture_card must be 102x102, got {tile:?}");
        click_key(&mut rt, "pb-up-card/preview-u1");
        assert_eq!(rt.state.previewed.as_deref(), Some("u1"));
        click_key(&mut rt, "pb-up-card/card-trigger");
        rt.frame(0.4);
        assert_eq!(rt.state.files.len(), 2);
        assert!(!has_key(&rt, "pb-up-card/card-trigger"), "max_count(2) must hide upload tile once full");
        click_key(&mut rt, "pb-up-card/del-u1");
        assert_eq!(rt.state.files.len(), 1);
        assert!(has_key(&rt, "pb-up-card/card-trigger"), "removing file must restore upload tile");
    }
}
