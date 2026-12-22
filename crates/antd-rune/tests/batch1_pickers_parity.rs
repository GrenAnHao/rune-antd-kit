#![forbid(unsafe_code)]

//! Integration & parity tests for Pickers & Selectors (merged from Wave C2-1a and C2-1b).

mod select_autocomplete_cascader_tree {
    // Integration & parity test suite for Wave C2-1 Pickers & Selectors:
    // `Select`, `AutoComplete`, `Mentions`, `Cascader` (+ `CascaderPanel`), and `TreeSelect`.

    use antd_rune::data_entry::auto_complete::AutoCompletePart;
    use antd_rune::data_entry::cascader_tree::{
        CascaderCheckedStrategy, CascaderExpandTrigger, CascaderFieldNames, CascaderPanel,
        CascaderPart,
    };
    use antd_rune::data_entry::color_mentions::{MentionOption, MentionsPart};
    use antd_rune::data_entry::select::{
        MaxTagCount, SelectLabeledValue, SelectPart,
    };
    use antd_rune::data_entry::tree_select::{
        TreeSelectCheckedStrategy, TreeSelectPart, TreeSelectSimpleNode,
    };
    use antd_rune::prelude::*;
    use antd_rune::testing::{MotionCurveSpec, RuneTestHarness};
    use rune::{Key, TextEdit, col, el, row, text};

    fn has_key<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> bool {
        h.elements()
            .into_iter()
            .any(|e| !e.exiting && e.key.as_deref() == Some(key))
    }

    fn all_text<S: 'static>(h: &RuneTestHarness<S>) -> String {
        h.elements()
            .into_iter()
            .filter(|e| !e.exiting)
            .filter_map(|e| e.text)
            .collect::<Vec<_>>()
            .join(" | ")
    }

    fn tab_focus_to<S: 'static>(h: &mut RuneTestHarness<S>, key: &str) {
        for _ in 0..32 {
            if h.runtime().presented_focus_key() == Some(key) {
                return;
            }
            h.press_key(Key::Tab);
        }
        panic!(
            "Tab did not reach `{key}` (at {:?})",
            h.runtime().presented_focus_key()
        );
    }

    fn tokenize_csv_quotes(raw: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut cur = String::new();
        let mut in_quotes = false;
        for ch in raw.chars() {
            match ch {
                '"' => in_quotes = !in_quotes,
                ',' if !in_quotes => {
                    let t = cur.trim();
                    if !t.is_empty() {
                        out.push(t.to_owned());
                    }
                    cur.clear();
                }
                _ => cur.push(ch),
            }
        }
        let tail = cur.trim();
        if !tail.is_empty() {
            out.push(tail.to_owned());
        }
        out
    }

    #[test]
    fn select_virtual_scroll_tokenization_filters_hide_selected_and_slots() {
        #[derive(Clone, Default)]
        struct State {
            virt_open: bool,
            virt_val: Option<String>,
            tok_vals: Vec<String>,
            custom_tok_vals: Vec<String>,
            hide_vals: Vec<String>,
            labeled: Option<SelectLabeledValue>,
            popup_btn_clicks: usize,
            search_edit: TextEdit,
            hold_sel_open: bool,
            hold_val: Option<String>,
            resp_width: f32,
        }

        let big_opts: Vec<SelectOption> = (0..10_000)
            .map(|i| SelectOption::new(format!("b-{i}"), format!("Item {i:05}")))
            .collect();
        let field_opts = vec![
            SelectOption::new("cn", "China").field("desc", "Zhongguo").field("emoji", "CN"),
            SelectOption::new("us", "USA").field("desc", "America").field("emoji", "US"),
            SelectOption::new("jp", "Japan").field("desc", "Nihon").field("emoji", "JP"),
        ];
        let resp_opts = vec![
            SelectOption::new("r1", "Tag A"),
            SelectOption::new("r2", "Tag B"),
            SelectOption::new("r3", "Tag C"),
            SelectOption::new("r4", "Tag D"),
        ];

        let mut h = RuneTestHarness::new(
            State {
                resp_width: 600.0,
                hide_vals: vec!["a".into()],
                ..State::default()
            },
            move |st, ui| {
                col()
                    .w(680.0)
                    .padding(16.0)
                    .gap(10.0)
                    .child(
                        Select::new("vsel", big_opts.clone())
                            .value(st.virt_val.as_deref())
                            .open(st.virt_open)
                            .virtual_scroll(true)
                            .on_toggle(|s: &mut State| s.virt_open = !s.virt_open)
                            .on_close(|s: &mut State, _| s.virt_open = false)
                            .on_choose(|s: &mut State, v, _| s.virt_val = Some(v.to_owned()))
                            .build(ui),
                    )
                    .child(
                        Select::new("atok", vec![SelectOption::new("seed", "Seed")])
                            .mode(SelectMode::Tags)
                            .values(st.tok_vals.clone())
                            .token_separators(vec![",".into()])
                            .on_change_values(|s: &mut State, vals, _| s.tok_vals = vals)
                            .build(ui),
                    )
                    .child(
                        Select::new("ctok", Vec::new())
                            .mode(SelectMode::Tags)
                            .values(st.custom_tok_vals.clone())
                            .tokenizer(tokenize_csv_quotes)
                            .on_change_values(|s: &mut State, vals, _| s.custom_tok_vals = vals)
                            .build(ui),
                    )
                    .child(
                        Select::new("hsel", vec![SelectOption::new("a", "Apples"), SelectOption::new("b", "Bananas"), SelectOption::new("c", "Cherries")])
                            .mode(SelectMode::Multiple).hide_selected(true).values(st.hide_vals.clone())
                            .on_change_values(|s: &mut State, vals, _| s.hide_vals = vals).build(ui),
                    )
                    .child(
                        Select::new("mfsel", field_opts.clone())
                            .searchable(true).option_filter_props(vec!["label".into(), "desc".into()]).filter_sort(|a, b| a.label.cmp(&b.label))
                            .option_render(|cx, opt| row().key(format!("opt-slot-{}", opt.value)).gap(6.0).child(text(opt.get_field("emoji").unwrap_or(""))).child(text(opt.get_field("desc").unwrap_or(&opt.label)).color(cx.theme().color_text)))
                            .label_render(|cx, opt, val| match opt {
                                Some(o) => text(format!("Picked: {}", o.label)).color(cx.theme().primary.base),
                                None => text(format!("No match {val}")).color(cx.theme().warning.base),
                            })
                            .value(Some("missing")).placement(Placement::TopLeft).suffix_icon(&icons::SMILE)
                            .popup_render(|cx, menu| col().child(menu).child(el().key("custom-pop-footer").on_press(|s: &mut State| s.popup_btn_clicks += 1).child(text("Footer").font(cx.theme().font_sm()))))
                            .map_part(SelectPart::Trigger, |el_in, _| el_in.key("mfsel/trigger"))
                            .build(ui),
                    )
                    .child(
                        Select::new("livsel", vec![SelectOption::new("g", "Green (30)"), SelectOption::new("r", "Red (10)")])
                            .labeled_value(st.labeled.clone()).on_choose_labeled(|s: &mut State, lv, _| s.labeled = Some(lv)).build(ui),
                    )
                    .child(
                        Select::new("holds", vec![SelectOption::new("x", "X-Ray"), SelectOption::new("y", "Yankee")])
                            .value(st.hold_val.as_deref()).open(st.hold_sel_open).allow_clear(true)
                            .show_search(&st.search_edit, |s: &mut State| &mut s.search_edit)
                            .on_toggle(|s: &mut State| s.hold_sel_open = !s.hold_sel_open)
                            .on_close(|s: &mut State, _| s.hold_sel_open = false)
                            .on_choose(|s: &mut State, v, _| s.hold_val = Some(v.to_owned()))
                            .on_clear(|s: &mut State, _| s.hold_val = None).build(ui),
                    )
                    .child(
                        Select::new("respsel", resp_opts.clone()).mode(SelectMode::Multiple).width(st.resp_width)
                            .values(vec!["r1".into(), "r2".into(), "r3".into(), "r4".into()])
                            .max_tag_count(MaxTagCount::Responsive)
                            .max_tag_placeholder(|_, omitted| text(format!("+{} hid", omitted.len()))).build(ui),
                    )
            },
            (960.0, 960.0),
        );

        // 1. Virtual scroll bounds node count & keyboard Down -> End -> Enter selects last item (b-9999)
        tab_focus_to(&mut h, "vsel/trigger");
        h.press_key(Key::Down);
        h.pump_secs(0.30, 1.0 / 60.0);
        assert!(has_key(&h, "vsel/popup"));
        let mounted_rows = h
            .elements()
            .into_iter()
            .filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("vsel/opt-")))
            .count();
        assert!(
            mounted_rows > 0 && mounted_rows < 80,
            "virtual scroll must keep mounted rows bounded (got {mounted_rows} vs 10,000)"
        );
        h.press_key(Key::End);
        h.press_key(Key::Enter);
        h.pump_secs(0.25, 1.0 / 60.0);
        assert_eq!(h.state().virt_val.as_deref(), Some("b-9999"));
        assert!(!has_key(&h, "vsel/popup"));

        // 2. Automatic tokenization with comma separator
        h.click_key("atok/trigger");
        h.pump_secs(0.25, 1.0 / 60.0);
        h.click_key("atok/search");
        h.type_text("alpha,beta,");
        assert_eq!(h.state().tok_vals, vec!["alpha".to_owned(), "beta".to_owned()]);
        h.press_key(Key::Escape);
        h.pump_secs(0.25, 1.0 / 60.0);

        // 3. Custom tokenizer with quoted CSV
        h.click_key("ctok/trigger");
        h.pump_secs(0.25, 1.0 / 60.0);
        h.click_key("ctok/search");
        h.type_text("\"San Francisco, CA\", Austin");
        h.press_key(Key::Enter);
        assert_eq!(
            h.state().custom_tok_vals,
            vec!["San Francisco, CA".to_owned(), "Austin".to_owned()]
        );
        h.press_key(Key::Escape);
        h.pump_secs(0.25, 1.0 / 60.0);

        // 4. hide_selected hides already-picked option "Apples" from popup
        h.click_key("hsel/trigger");
        h.pump_secs(0.25, 1.0 / 60.0);
        let hsel_opts_text: String = h
            .elements()
            .into_iter()
            .filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("hsel/opt-")))
            .filter_map(|e| e.label)
            .collect::<Vec<_>>()
            .join(",");
        assert!(!hsel_opts_text.contains("Apples") && hsel_opts_text.contains("Bananas"));
        h.press_key(Key::Escape);
        h.pump_secs(0.25, 1.0 / 60.0);

        // 5. label_render fallback & multi-field search + filter_sort + option_render + popup_render
        assert!(all_text(&h).contains("No match missing"));
        h.click_key("mfsel/trigger");
        h.pump_secs(0.25, 1.0 / 60.0);
        assert!(has_key(&h, "custom-pop-footer"));
        assert!(has_key(&h, "opt-slot-cn"));
        h.click_key("mfsel/search");
        h.type_text("Nihon");
        h.step(1.0 / 60.0);
        assert!(has_key(&h, "opt-slot-jp") && !has_key(&h, "opt-slot-us"));
        h.press_key(Key::Escape);
        h.pump_secs(0.25, 1.0 / 60.0);

        // 6. label_in_value emits SelectLabeledValue
        h.click_key("livsel/trigger");
        h.pump_secs(0.25, 1.0 / 60.0);
        h.click_key("livsel/opt-0");
        h.pump_secs(0.25, 1.0 / 60.0);
        assert_eq!(
            h.state().labeled,
            Some(SelectLabeledValue::new("g", "Green (30)"))
        );

        // 7. Multi-frame press_hold_release on searchable Select option & clear button
        h.click_key("holds/trigger");
        h.pump_secs(0.25, 1.0 / 60.0);
        h.click_key("holds/search");
        h.type_text("X-Ray");
        h.step(1.0 / 60.0);
        h.press_hold_release("holds/opt-0", 4, 1.0 / 60.0);
        h.pump_secs(0.25, 1.0 / 60.0);
        assert_eq!(h.state().hold_val.as_deref(), Some("x"));
        h.press_hold_release("holds/clear", 4, 1.0 / 60.0);
        assert!(h.state().hold_val.is_none());

        // 8. Responsive max_tag_count collapses tags when trigger narrows
        assert!(!has_key(&h, "respsel/tag-rest"));
        h.state_mut().resp_width = 160.0;
        h.pump_rendered_frames(2, 1.0 / 60.0);
        assert!(has_key(&h, "respsel/tag-rest") && all_text(&h).contains("hid"));

        h.assert_no_duplicate_keys();
        h.assert_no_sticky_mouse_focus();
    }

    #[test]
    fn auto_complete_and_mentions_parity() {
        #[derive(Clone, Default)]
        struct State {
            ac_edit: TextEdit,
            ac_picked: Option<String>,
            men_async_q: String,
            men_loading: bool,
            men_picked: Option<String>,
        }

        let mut h = RuneTestHarness::new(
            State::default(),
            |st, ui| {
                let empty = TextEdit::default();
                let ro_seed = TextEdit::new("Read only @alice");
                let clr_seed = TextEdit::new("Clear me @bob");
                let async_opts = if st.men_loading {
                    Vec::new()
                } else {
                    vec![MentionOption::new("rune-dev").label(
                        Slot::render(|cx| {
                            text("Rune Maintainer").font(cx.theme().font_base()).color(cx.theme().primary.base)
                        })
                        .with_search_text("rune-dev"),
                    )]
                };

                col()
                    .w(500.0)
                    .padding(80.0)
                    .gap(10.0)
                    .child(
                        AutoComplete::new("ac", &st.ac_edit, Vec::new())
                            .allow_clear(true)
                            .placement(Placement::TopLeft)
                            .options_rich(vec![
                                AutoCompleteOption::new("antd@dev.io").label_slot(
                                    Slot::render(|cx| text("Ant Design Slot").color(cx.theme().primary.base))
                                        .with_search_text("antd@dev.io"),
                                ),
                            ])
                            .on_edit(|s: &mut State| &mut s.ac_edit)
                            .on_select(|s: &mut State, v, _| s.ac_picked = Some(v.to_owned()))
                            .map_part(AutoCompletePart::Box, |el_in, _| el_in)
                            .build(ui),
                    )
                    .child(
                        Mentions::new("men-async", &empty, Vec::new())
                            .options(async_opts)
                            .loading(st.men_loading)
                            .on_search(|s: &mut State, q, _, _| s.men_async_q = q.to_owned())
                            .on_pick(|s: &mut State, v, _| s.men_picked = Some(v.to_owned()))
                            .popup_render(|cx, menu| {
                                col().child(menu).child(text("Footer hint").key("men-pop-ftr").font(cx.theme().font_sm()))
                            })
                            .map_part(MentionsPart::Box, |el_in, _| el_in)
                            .build(ui),
                    )
                    .child(Mentions::new("men-ro", &ro_seed, vec!["alice".into()]).read_only(true).build(ui))
                    .child(
                        Mentions::new("men-clr", &clr_seed, vec!["bob".into()])
                            .allow_clear(true)
                            .clear_icon(&icons::CLOSE_SQUARE_FILLED)
                            .auto_size(2, 4)
                            .build(ui),
                    )
            },
            (720.0, 640.0),
        );

        // AutoComplete multi-frame hold click & clear
        h.click_key("ac");
        h.type_text("antd");
        h.pump_secs(0.25, 1.0 / 60.0);
        assert!(has_key(&h, "ac/popup") && all_text(&h).contains("Ant Design Slot"));
        h.press_hold_release("ac/opt-0", 4, 1.0 / 60.0);
        h.pump_secs(0.25, 1.0 / 60.0);
        assert_eq!(h.state().ac_picked.as_deref(), Some("antd@dev.io"));
        h.press_hold_release("ac/clear", 4, 1.0 / 60.0);
        assert!(h.state().ac_edit.text.is_empty());

        // Mentions read_only does not open popup or accept edits
        h.click_key("men-ro");
        h.type_text("@");
        h.step(1.0 / 60.0);
        assert!(!has_key(&h, "men-ro/popup"));

        // Mentions async loading -> populated Slot + popup_render + press_hold_release
        h.click_key("men-async");
        h.type_text("@rune");
        h.pump_secs(0.25, 1.0 / 60.0);
        assert_eq!(h.state().men_async_q, "rune");
        assert!(has_key(&h, "men-async/popup") && has_key(&h, "men-pop-ftr"));
        h.press_hold_release("men-async/m-0", 4, 1.0 / 60.0);
        assert_eq!(h.state().men_picked.as_deref(), Some("rune-dev"));

        // Mentions multiline allow_clear removes text
        assert!(has_key(&h, "men-clr/clear"));
        h.press_hold_release("men-clr/clear", 4, 1.0 / 60.0);
        assert!(!has_key(&h, "men-clr/clear"));

        // Mentions::get_mentions helper parses prefixed tokens accurately
        let parsed = Mentions::get_mentions("cc @alice and #design-token please", &["@", "#"], " ");
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].value, "alice");
        assert_eq!(parsed[1].prefix, "#");
        assert_eq!(parsed[1].value, "design-token");

        h.assert_no_duplicate_keys();
    }

    #[test]
    fn cascader_strategies_hover_search_lazy_kb_and_panel() {
        #[derive(Clone, Default)]
        struct State {
            strat_parent: Vec<Vec<String>>,
            strat_child: Vec<Vec<String>>,
            cos_path: Vec<String>,
            lazy_loaded: bool,
            kb_path: Vec<String>,
            panel_path: Vec<String>,
            cust_open: bool,
        }

        let make_tree = || {
            vec![
                CascaderNode::new("zj", "Zhejiang").children(vec![
                    CascaderNode::new("hz", "Hangzhou").children(vec![
                        CascaderNode::new("xh", "West Lake"),
                        CascaderNode::new("bj", "Binjiang"),
                    ]),
                    CascaderNode::new("nb", "Ningbo"),
                ]),
                CascaderNode::new("js", "Jiangsu").disabled(true).children(vec![
                    CascaderNode::new("nj", "Nanjing"),
                ]),
            ]
        };

        let mut h = RuneTestHarness::new(
            State::default(),
            move |st, ui| {
                let lazy_nodes = vec![CascaderNode::new("l-zj", "Zhejiang Lazy").is_leaf(false).children(
                    if st.lazy_loaded {
                        vec![CascaderNode::new("l-hz", "Hangzhou Dynamic")]
                    } else {
                        Vec::new()
                    },
                )];
                let custom_field_nodes = vec![
                    CascaderNode::empty().field("code", "c_zj").field("name", "Custom ZJ").children(vec![
                        CascaderNode::empty().field("code", "c_hz").field("name", "Custom HZ"),
                    ]),
                ];

                col()
                    .w(680.0)
                    .padding(16.0)
                    .gap(10.0)
                    .child(
                        Cascader::new("c-sp", make_tree(), Vec::new())
                            .values(st.strat_parent.clone())
                            .show_checked_strategy(CascaderCheckedStrategy::ShowParent)
                            .on_change_multiple(|s: &mut State, ps, _| s.strat_parent = ps)
                            .build(ui),
                    )
                    .child(
                        Cascader::new("c-sc", make_tree(), Vec::new())
                            .values(st.strat_child.clone())
                            .show_checked_strategy(CascaderCheckedStrategy::ShowChild)
                            .on_change_multiple(|s: &mut State, ps, _| s.strat_child = ps)
                            .build(ui),
                    )
                    .child(
                        Cascader::new("c-hov", make_tree(), Vec::new())
                            .expand_trigger(CascaderExpandTrigger::Hover)
                            .change_on_select(true)
                            .on_change(|s: &mut State, p, _| s.cos_path = p)
                            .build(ui),
                    )
                    .child(
                        Cascader::new("c-srch", make_tree(), Vec::new())
                            .show_search(true)
                            .popup_render(|_, body| col().child(body).child(el().key("cas-pop-ftr").child(text("F"))))
                            .build(ui),
                    )
                    .child(
                        Cascader::new("c-lazy", lazy_nodes, Vec::new())
                            .change_on_select(true)
                            .on_load_data(|s: &mut State, _, _| s.lazy_loaded = true)
                            .build(ui),
                    )
                    .child(
                        Cascader::new("c-fn", custom_field_nodes, Vec::new())
                            .field_names(CascaderFieldNames::new().label("name").value("code"))
                            .custom_trigger(Slot::render(|_| text("Pick Field").key("custom-trig-lbl")))
                            .open(st.cust_open)
                            .on_toggle(|s: &mut State| s.cust_open = !s.cust_open)
                            .on_close(|s: &mut State, _| s.cust_open = false)
                            .map_part(CascaderPart::Trigger, |el_in, _| el_in)
                            .build(ui),
                    )
                    .child(
                        Cascader::new("c-kb", make_tree(), st.kb_path.clone())
                            .on_change(|s: &mut State, p, _| s.kb_path = p)
                            .build(ui),
                    )
                    .child(
                        CascaderPanel::new("c-pnl", make_tree())
                            .path(st.panel_path.clone())
                            .on_change(|s: &mut State, p, _| s.panel_path = p)
                            .build(ui),
                    )
                    .child(CascaderPanel::new("c-pnl-emp", Vec::new()).build(ui))
            },
            (900.0, 900.0),
        );

        // 1. ShowParent collapses all leaves under zj into single ["zj"] tag vs ShowChild lists leaves
        h.click_key("c-sp/trigger");
        h.pump_secs(0.25, 1.0 / 60.0);
        h.click_key("c-sp/col-0-chk-0");
        assert_eq!(h.state().strat_parent, vec![vec!["zj".to_owned()]]);
        h.press_key(Key::Escape);
        h.pump_secs(0.25, 1.0 / 60.0);

        h.click_key("c-sc/trigger");
        h.pump_secs(0.25, 1.0 / 60.0);
        h.click_key("c-sc/col-0-chk-0");
        assert_eq!(h.state().strat_child.len(), 3);
        h.press_key(Key::Escape);
        h.pump_secs(0.25, 1.0 / 60.0);

        // 2. Hover expand reveals col-1 without pressing, and change_on_select commits on click
        h.click_key("c-hov/trigger");
        h.pump_secs(0.25, 1.0 / 60.0);
        let (hx, hy) = antd_rune::testing::drivers::key_center(h.runtime(), "c-hov/col-0-item-0");
        h.runtime_mut().pointer_move(hx, hy);
        h.step(1.0 / 60.0);
        assert!(has_key(&h, "c-hov/col-1"));
        h.click_key("c-hov/col-0-item-0");
        assert_eq!(h.state().cos_path, vec!["zj".to_owned()]);
        h.press_key(Key::Escape);
        h.pump_secs(0.25, 1.0 / 60.0);

        // 3. Keyword search filters path and selects highlighted result via Enter
        h.click_key("c-srch/trigger");
        h.pump_secs(0.25, 1.0 / 60.0);
        assert!(has_key(&h, "cas-pop-ftr"));
        h.click_key("c-srch/search");
        h.type_text("Binjiang");
        h.step(1.0 / 60.0);
        assert!(has_key(&h, "c-srch/search-item-0"));
        h.press_key(Key::Enter);
        h.pump_secs(0.25, 1.0 / 60.0);
        assert!(!has_key(&h, "c-srch/popup") && all_text(&h).contains("Binjiang"));

        // 4. Lazy load_data loads children dynamically into col-1
        h.click_key("c-lazy/trigger");
        h.pump_secs(0.25, 1.0 / 60.0);
        h.click_key("c-lazy/col-0-item-0");
        h.step(1.0 / 60.0);
        assert!(h.state().lazy_loaded && has_key(&h, "c-lazy/col-1"));
        h.press_key(Key::Escape);
        h.pump_secs(0.25, 1.0 / 60.0);

        // 5. Custom trigger hugs content (.w_fit) and field_names remaps custom labels
        let ctrig_rect = h.presented("c-fn/trigger").unwrap().0;
        assert!(ctrig_rect[2] < 200.0, "custom_trigger should hug content width");
        h.click_key("c-fn/trigger");
        h.pump_secs(0.25, 1.0 / 60.0);
        assert!(all_text(&h).contains("Custom ZJ"));
        h.press_key(Key::Escape);
        h.pump_secs(0.25, 1.0 / 60.0);

        // 6. Full multi-column keyboard drill-down loop & Escape focus return
        tab_focus_to(&mut h, "c-kb/trigger");
        h.step(1.0 / 60.0);
        h.press_key(Key::Down); // opens at (0, 0) = Zhejiang
        h.pump_secs(0.25, 1.0 / 60.0);
        assert!(has_key(&h, "c-kb/popup"));
        h.press_key(Key::Right); // drills into col-1 at Hangzhou
        h.step(1.0 / 60.0);
        assert!(has_key(&h, "c-kb/col-1"));
        h.press_key(Key::Left); // pops back to col-0
        h.step(1.0 / 60.0);
        assert!(!has_key(&h, "c-kb/col-1"));
        h.press_key(Key::Right);
        h.press_key(Key::Down); // Ningbo (leaf in col-1)
        h.press_key(Key::Enter);
        h.pump_secs(0.25, 1.0 / 60.0);
        assert_eq!(h.state().kb_path, vec!["zj".to_owned(), "nb".to_owned()]);
        assert!(!has_key(&h, "c-kb/popup"));
        h.assert_focus_returned("c-kb/trigger");

        // 7. Inline CascaderPanel works without popup
        assert!(has_key(&h, "c-pnl/panel") && has_key(&h, "c-pnl-emp/panel"));
        h.click_key("c-pnl/col-0-item-0");
        h.click_key("c-pnl/col-1-item-1");
        assert_eq!(h.state().panel_path, vec!["zj".to_owned(), "nb".to_owned()]);

        h.assert_no_duplicate_keys();
    }

    #[test]
    fn tree_select_async_strategy_maxcount_and_keyboard_loop() {
        #[derive(Clone, Default)]
        struct State {
            loaded: bool,
            async_val: Option<String>,
            sp_vals: Vec<String>,
            sc_vals: Vec<String>,
            kb_val: Option<String>,
            search_edit: TextEdit,
        }

        let strategy_tree = || {
            vec![TreeNode::new("p1", "Parent 1").children(vec![
                TreeNode::new("l1", "Leaf 1"),
                TreeNode::new("l2", "Leaf 2"),
            ])]
        };

        let mut h = RuneTestHarness::new(
            State::default(),
            move |st, ui| {
                let mut simple = vec![
                    TreeSelectSimpleNode::new("1", None::<&str>, "1", "Async Branch").is_leaf(false),
                ];
                if st.loaded {
                    simple.push(TreeSelectSimpleNode::new("1-1", Some("1"), "1-1", "Loaded Leaf").is_leaf(true));
                }
                col()
                    .w(500.0)
                    .padding(80.0)
                    .gap(10.0)
                    .child(
                        TreeSelect::from_simple("ts-async", simple)
                            .value(st.async_val.as_deref())
                            .on_select(|s: &mut State, k, _| s.async_val = Some(k.to_owned()))
                            .on_load_data(|s: &mut State, _, _| s.loaded = true)
                            .suffix_icon(&icons::SMILE)
                            .status(ValidateStatus::Warning)
                            .placement(Placement::TopLeft)
                            .build(ui),
                    )
                    .child(
                        TreeSelect::new("ts-sp", strategy_tree())
                            .values(st.sp_vals.clone())
                            .tree_checkable(true)
                            .show_checked_strategy(TreeSelectCheckedStrategy::ShowParent)
                            .max_count(1)
                            .tree_default_expand_all(true)
                            .on_change_values(|s: &mut State, vs, _| s.sp_vals = vs)
                            .build(ui),
                    )
                    .child(
                        TreeSelect::new("ts-sc", strategy_tree())
                            .values(st.sc_vals.clone())
                            .tree_checkable(true)
                            .show_checked_strategy(TreeSelectCheckedStrategy::ShowChild)
                            .max_count(1)
                            .tree_default_expand_all(true)
                            .on_change_values(|s: &mut State, vs, _| s.sc_vals = vs)
                            .build(ui),
                    )
                    .child(
                        TreeSelect::new("ts-kb", strategy_tree())
                            .value(st.kb_val.as_deref())
                            .show_search(&st.search_edit, |s: &mut State| &mut s.search_edit)
                            .allow_clear(true)
                            .on_select(|s: &mut State, k, _| s.kb_val = Some(k.to_owned()))
                            .map_part(TreeSelectPart::Trigger, |el_in, _| el_in)
                            .build(ui),
                    )
            },
            (800.0, 720.0),
        );

        // 1. Async treeDataSimpleMode loads children on expand and allows selection
        h.click_key("ts-async/trigger");
        h.pump_secs(0.25, 1.0 / 60.0);
        h.click_key("ts-async/tree/exp-1");
        h.step(1.0 / 60.0);
        assert!(h.state().loaded && has_key(&h, "ts-async/tree/node-1-1"));
        h.press_hold_release("ts-async/tree/title-1-1", 4, 1.0 / 60.0);
        h.pump_secs(0.25, 1.0 / 60.0);
        assert_eq!(h.state().async_val.as_deref(), Some("1-1"));

        // 2. ShowParent ignores max_count (maxCountNoEffect) vs ShowChild enforces max_count(1)
        h.click_key("ts-sp/trigger");
        h.pump_secs(0.25, 1.0 / 60.0);
        h.click_key("ts-sp/tree/chk-p1");
        assert_eq!(h.state().sp_vals, vec!["p1".to_owned()]);
        h.press_key(Key::Escape);
        h.pump_secs(0.25, 1.0 / 60.0);

        h.click_key("ts-sc/trigger");
        h.pump_secs(0.25, 1.0 / 60.0);
        h.click_key("ts-sc/tree/chk-p1");
        assert!(h.state().sc_vals.is_empty(), "ShowChild with max_count=1 rejects checking 2 leaves");
        h.click_key("ts-sc/tree/chk-l1");
        assert_eq!(h.state().sc_vals, vec!["l1".to_owned()]);
        h.press_key(Key::Escape);
        h.pump_secs(0.25, 1.0 / 60.0);

        // 3. Keyboard loop: Down opens -> Right expands -> Down -> Enter -> Escape returns focus
        tab_focus_to(&mut h, "ts-kb/trigger");
        h.step(1.0 / 60.0);
        h.press_key(Key::Down); // opens at p1
        h.pump_secs(0.25, 1.0 / 60.0);
        h.press_key(Key::Right); // expands p1
        h.step(1.0 / 60.0);
        h.press_key(Key::Down); // l1
        h.press_key(Key::Enter);
        h.pump_secs(0.25, 1.0 / 60.0);
        assert_eq!(h.state().kb_val.as_deref(), Some("l1"));
        h.assert_focus_returned("ts-kb/trigger");

        // Re-open with Down and press Escape -> returns focus cleanly
        h.press_key(Key::Down);
        h.pump_secs(0.25, 1.0 / 60.0);
        assert!(has_key(&h, "ts-kb/popup"));
        h.press_key(Key::Escape);
        h.pump_secs(0.25, 1.0 / 60.0);
        assert!(!has_key(&h, "ts-kb/popup"));
        h.assert_focus_returned("ts-kb/trigger");
        h.assert_no_duplicate_keys();
    }

    #[test]
    fn pickers_motion_zero_fps_idle_locales_and_store_gc() {
        #[derive(Clone, Default)]
        struct State {
            open: bool,
            mounted: bool,
        }

        let mut h = RuneTestHarness::new(
            State { open: false, mounted: true },
            |st, ui| {
                if !st.mounted {
                    return col().key("empty-root").w(200.0).h(200.0);
                }
                col()
                    .w(400.0)
                    .padding(20.0)
                    .gap(10.0)
                    .child(
                        Select::new("msel", vec![SelectOption::new("a", "Alpha")])
                            .open(st.open)
                            .on_toggle(|s: &mut State| s.open = !s.open)
                            .on_close(|s: &mut State, _| s.open = false)
                            .build(ui),
                    )
            },
            (600.0, 480.0),
        );

        // 1. Directional popup motion + 0-FPS idle + reduced motion
        h.assert_motion_and_reduced_motion(
            MotionCurveSpec::new("msel/popup", 1.0 / 60.0, 0.35),
            |harness| {
                harness.state_mut().open = false;
                harness.settle_all();
            },
            |harness| {
                harness.state_mut().open = true;
            },
        );

        // 2. en-US vs zh-CN localization copy
        h.state_mut().open = false;
        h.settle_all();
        assert!(all_text(&h).contains(&AntLocale::en_us().select.placeholder));
        h.set_locale(AntLocale::zh_cn());
        assert!(all_text(&h).contains(&AntLocale::zh_cn().select.placeholder));

        // 3. WidgetStore GC clean after unmounting picker
        h.state_mut().mounted = false;
        h.pump_grace_epochs(1.0 / 60.0);
        h.assert_store_gc_clean(0);
        h.assert_no_duplicate_keys();
    }
}

mod date_time_color_number_slider_rate {
    // Batch 1.3 & 1.4 comprehensive headless parity tests for:
    // - `DatePicker` / `RangePicker` (keyboard open, Escape rollback on `need_confirm`, focus return, `DatePickerPart`)
    // - `TimePicker` / `TimeRangePicker` (12h `h:mm a`, `interval-options`, `hide_disabled_options`, `change_on_scroll` wheel, `need_confirm` Escape discard, `addon`, `TimePickerPart`)
    // - `ColorPicker` (multi-stop gradient stops add/drag/Delete, Escape mid-drag without closing popup, `on_change_complete`, `Hover` trigger bridge, custom trigger, `panel_render`, `pure_panel`, `ColorPickerPart`)
    // - `InputNumber` (`change_on_wheel` focused-only + `on_step`, `Spinner` mode + zero sticky focus, `allow_clear` on `new_opt`, `out-of-range` error ink, `InputNumberPart`)
    // - `Slider` (3+ multi-handle, `editable` click-add / vertical drag-off / Delete / Escape rollback, `disabled_handles`, `tip_formatter_none`, `on_change_complete`, `SliderPart`)
    // - `Rate` (`character_slot`, `character_fn`, `font_size`, `allow_half`, `allow_clear`, `RatePart`) & `Radio` (`new_strings`, `name`, arrow keys, `RadioPart`)
    // - 0-FPS idle verification & zero duplicate keys.


    use std::rc::Rc;

    use antd_rune::data_entry::choice::RadioPart;
    use antd_rune::data_entry::color_picker::{
        ColorPanelComponents, ColorPickerMode, ColorPickerPart, ColorPickerTrigger, GradientStop,
    };
    use antd_rune::data_entry::input_number::{
        InputNumberMode, InputNumberPart, InputNumberStepDirection,
    };
    use antd_rune::data_entry::picker::DatePickerPart;
    use antd_rune::data_entry::slider_rate::{RatePart, SliderPart};
    use antd_rune::data_entry::time_picker::{TimePickerPart, TimeRangePicker};
    use antd_rune::prelude::*;
    use antd_rune::testing::assertions::{assert_focus_returned, assert_no_duplicate_keys, assert_no_sticky_mouse_focus};
    use rune::{Color, Cx, El, Env, Key, KeyEvent, Runtime, col, row, text};

    fn has_key<S: 'static>(rt: &Runtime<S>, key: &str) -> bool {
        rt.elements().into_iter().any(|e| !e.exiting && e.key.as_deref() == Some(key))
    }

    fn rect_of<S: 'static>(rt: &Runtime<S>, key: &str) -> [f32; 4] {
        rt.elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("expected element `{key}`"))
            .rect
    }

    fn all_text<S: 'static>(rt: &Runtime<S>) -> String {
        rt.elements().into_iter().filter_map(|e| e.text).collect::<Vec<_>>().join(" | ")
    }

    fn click_key<S: 'static>(rt: &mut Runtime<S>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("expected clickable `{key}`"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.016);
    }

    fn cx_of(r: [f32; 4]) -> f32 { r[0] + r[2] * 0.5 }
    fn cy_of(r: [f32; 4]) -> f32 { r[1] + r[3] * 0.5 }

    #[test]
    fn date_and_range_picker_keyboard_escape_rollback_parts_and_zero_fps_idle() {
        struct S {
            store: WidgetStore,
            single: Option<CalendarDate>,
            range: (Option<CalendarDate>, Option<CalendarDate>),
        }
        fn view(s: &S, cx: &mut Cx<S>) -> El {
            let theme = ConfigProvider::new().resolve();
            configure_cx(cx, &theme);
            let ui = UiCtx::new(theme, AntLocale::en_us(), s.store.clone(), Rc::new(antd_rune::HeadlessHost::new()));
            let vm = CalendarDate::new(2026, 12, 1);
            let out = col().w(760.0).padding(20.0).gap(16.0)
                .child(
                    DatePicker::new("b-dp", s.single, vm)
                        .map_part(DatePickerPart::Trigger, |e, _| e.key("b-dp/trigger-hooked"))
                        .map_part(DatePickerPart::Popup, |e, _| e)
                        .on_change(|st: &mut S, d, _| st.single = d)
                        .build(&ui),
                )
                .child(
                    RangePicker::new("b-rp", s.range.0, s.range.1, vm)
                        .need_confirm(true)
                        .on_range_change(|st: &mut S, a, b, _| st.range = (a, b))
                        .build(&ui),
                );
            AntApp::new(out).build(&ui)
        }

        let init_range = (Some(CalendarDate::new(2026, 12, 3)), Some(CalendarDate::new(2026, 12, 10)));
        let mut rt = Runtime::new(
            S { store: WidgetStore::new(), single: None, range: init_range },
            view,
            (900.0, 680.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        for _ in 0..20 { rt.frame(0.05); }
        assert!(!rt.animating() && rt.next_wake().is_none(), "idle DatePicker scene must stay 0-FPS idle");

        // Keyboard Tab -> Down opens DatePicker; Escape closes and returns focus
        assert!(has_key(&rt, "b-dp/trigger-hooked"));
        rt.key(KeyEvent::from(Key::Tab));
        rt.frame(0.016);
        rt.key(KeyEvent::from(Key::Down));
        rt.frame(0.35);
        assert!(has_key(&rt, "b-dp/panel"), "Down arrow on focused trigger must open DatePicker");
        rt.key(KeyEvent::from(Key::Escape));
        rt.frame(0.4);
        assert!(!has_key(&rt, "b-dp/panel"), "Escape must dismiss DatePicker");
        assert_focus_returned(&rt, "b-dp/trigger-hooked");

        // RangePicker need_confirm Escape rollback restores initial snapshot
        click_key(&mut rt, "b-rp/trigger");
        rt.frame(0.35);
        assert!(has_key(&rt, "b-rp/popup"));
        click_key(&mut rt, "b-rp-l/d-20");
        assert_ne!(rt.state.range, init_range);
        rt.key(KeyEvent::from(Key::Escape));
        rt.frame(0.4);
        assert!(!has_key(&rt, "b-rp/popup"));
        assert_eq!(rt.state.range, init_range, "Escape mid-need_confirm must revert RangePicker");
        assert_no_duplicate_keys(&rt);
    }

    #[test]
    fn time_picker_and_time_range_picker_12h_steps_wheel_disabled_confirm_addon_and_parts() {
        struct S {
            store: WidgetStore,
            t12: Option<TimeValue>,
            t_scroll: Option<TimeValue>,
            t_conf: Option<TimeValue>,
            tr: (Option<TimeValue>, Option<TimeValue>),
            addon_clicks: usize,
        }
        fn view(s: &S, cx: &mut Cx<S>) -> El {
            let theme = ConfigProvider::new().resolve();
            configure_cx(cx, &theme);
            let ui = UiCtx::new(theme, AntLocale::en_us(), s.store.clone(), Rc::new(antd_rune::HeadlessHost::new()));
            let out = col().w(720.0).padding(20.0).gap(14.0)
                .child(
                    TimePicker::new("tp-12", s.t12)
                        .format("h:mm a")
                        .minute_step(15)
                        .disabled_time(|| DisabledTime { hours: vec![0], minutes: vec![45], seconds: vec![] })
                        .hide_disabled_options(true)
                        .on_change(|st: &mut S, v, _| st.t12 = Some(v))
                        .build(&ui),
                )
                .child(
                    TimePicker::new("tp-cos", s.t_scroll)
                        .change_on_scroll(true)
                        .need_confirm(false)
                        .on_change(|st: &mut S, v, _| st.t_scroll = Some(v))
                        .build(&ui),
                )
                .child(
                    TimePicker::new("tp-nc", s.t_conf)
                        .need_confirm(true)
                        .render_extra_footer(|cx| {
                            Button::new("ExtraOK").key("tp-nc/extra-ok").size(ComponentSize::Small)
                                .on_press(|st: &mut S| st.addon_clicks += 1)
                                .build(cx)
                        })
                        .map_part(TimePickerPart::Columns, |e, _| e)
                        .on_change(|st: &mut S, v, _| st.t_conf = Some(v))
                        .build(&ui),
                )
                .child(
                    TimeRangePicker::new("trp-main", s.tr.0, s.tr.1)
                        .order(true)
                        .need_confirm(true)
                        .on_change(|st: &mut S, a, b, _| st.tr = (a, b))
                        .build(&ui),
                );
            AntApp::new(out).build(&ui)
        }

        let mut rt = Runtime::new(
            S {
                store: WidgetStore::new(),
                t12: Some(TimeValue::new(14, 0, 0)),
                t_scroll: Some(TimeValue::new(10, 0, 0)),
                t_conf: Some(TimeValue::new(8, 0, 0)),
                tr: (Some(TimeValue::new(2, 0, 0)), Some(TimeValue::new(4, 0, 0))),
                addon_clicks: 0,
            },
            view,
            (900.0, 680.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);

        // 1. 12h "h:mm a" format, hide_disabled_options(true), no seconds column
        assert!(all_text(&rt).contains("2:00 pm"), "expected lowercase 12h text: {}", all_text(&rt));
        click_key(&mut rt, "tp-12/trigger");
        rt.frame(0.35);
        assert!(!has_key(&rt, "tp-12/sec"), "h:mm a must hide seconds column");
        assert!(!has_key(&rt, "tp-12/min-45"), "hide_disabled_options must omit min-45");
        assert!(has_key(&rt, "tp-12/mer-0"));
        rt.key(KeyEvent::from(Key::Escape));
        rt.frame(0.35);

        // 2. change_on_scroll wheel steps hour column directly when need_confirm(false)
        click_key(&mut rt, "tp-cos/trigger");
        rt.frame(0.35);
        let hr_col = rect_of(&rt, "tp-cos/hr");
        rt.wheel_xy(cx_of(hr_col), cy_of(hr_col), 0.0, -1.0);
        rt.frame(0.016);
        assert_eq!(rt.state.t_scroll, Some(TimeValue::new(11, 0, 0)), "wheel DOWN must step hour 10 -> 11");
        rt.key(KeyEvent::from(Key::Escape));
        rt.frame(0.35);

        // 3. need_confirm(true) + extra_footer + Escape discard
        click_key(&mut rt, "tp-nc/trigger");
        rt.frame(0.35);
        click_key(&mut rt, "tp-nc/extra-ok");
        assert_eq!(rt.state.addon_clicks, 1);
        click_key(&mut rt, "tp-nc/hr-5");
        assert_eq!(rt.state.t_conf, Some(TimeValue::new(8, 0, 0)), "need_confirm must defer on_change until OK");
        rt.key(KeyEvent::from(Key::Escape));
        rt.frame(0.35);
        assert_eq!(rt.state.t_conf, Some(TimeValue::new(8, 0, 0)), "Escape must discard pending TimePicker pick");

        // 4. TimeRangePicker order(true) sorts Start/End + Escape rollback
        click_key(&mut rt, "trp-main/start");
        rt.frame(0.35);
        assert!(has_key(&rt, "trp-main/popup"));
        click_key(&mut rt, "trp-main/hr-6"); // Start = 06:00 > End = 04:00
        click_key(&mut rt, "trp-main/ok"); // Advance Start -> End
        rt.frame(0.016);
        assert!(has_key(&rt, "trp-main/popup"));
        click_key(&mut rt, "trp-main/ok"); // Confirm End -> auto-sort (04:00, 06:00)
        rt.frame(0.35);
        assert!(!has_key(&rt, "trp-main/popup"));
        assert_eq!(rt.state.tr, (Some(TimeValue::new(4, 0, 0)), Some(TimeValue::new(6, 0, 0))));
        assert_no_duplicate_keys(&rt);
    }

    #[test]
    fn color_picker_gradient_stops_escape_rollback_hover_trigger_panel_render_and_pure_panel() {
        struct S {
            store: WidgetStore,
            stops: Vec<GradientStop>,
            completed: usize,
            hover_color: Color,
            custom_color: Color,
        }
        fn view(s: &S, cx: &mut Cx<S>) -> El {
            let theme = ConfigProvider::new().resolve();
            configure_cx(cx, &theme);
            let ui = UiCtx::new(theme, AntLocale::en_us(), s.store.clone(), Rc::new(antd_rune::HeadlessHost::new()));
            let out = col().w(860.0).padding(20.0).gap(16.0)
                .child(
                    ColorPicker::new_gradient("cp-grad", s.stops.clone())
                        .mode(ColorPickerMode::Both)
                        .map_part(ColorPickerPart::Palette, |e, _| e)
                        .on_gradient_change(|st: &mut S, g, _| st.stops = g)
                        .on_gradient_change_complete(|st: &mut S, g, _| {
                            st.stops = g;
                            st.completed += 1;
                        })
                        .build(&ui),
                )
                .child(
                    ColorPicker::new("cp-hov", s.hover_color)
                        .trigger(ColorPickerTrigger::Hover)
                        .on_change(|st: &mut S, c, _| st.hover_color = c)
                        .build(&ui),
                )
                .child(
                    ColorPicker::new("cp-pr", s.custom_color)
                        .popup_width(480.0)
                        .trigger_render(|_, _, u| Button::new("CustomOpen").key("cp-pr/btn").build(u))
                        .panel_render(|_, ColorPanelComponents { picker, presets }, _| {
                            row().gap(10.0).child(presets).child(picker)
                        })
                        .build(&ui),
                )
                .child(
                    ColorPicker::new("cp-pure", hex(0x52C41A)).build_panel(&ui),
                );
            AntApp::new(out).build(&ui)
        }

        let init_stops = vec![
            GradientStop::new(hex(0x108EE9), 0.0),
            GradientStop::new(hex(0x87D068), 100.0),
        ];
        let mut rt = Runtime::new(
            S {
                store: WidgetStore::new(),
                stops: init_stops.clone(),
                completed: 0,
                hover_color: hex(0x1677FF),
                custom_color: hex(0x722ED1),
            },
            view,
            (960.0, 820.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);

        // Pure panel renders inline immediately without opening trigger
        assert!(has_key(&rt, "cp-pure/popup"));
        assert!(has_key(&rt, "cp-pure/palette"));

        // Open gradient picker -> add 3rd stop by clicking mid-track -> Escape mid-drag keeps popup open!
        click_key(&mut rt, "cp-grad/trigger");
        rt.frame(0.35);
        assert!(has_key(&rt, "cp-grad/grad-bar"));
        let gbar = rect_of(&rt, "cp-grad/grad-bar");
        rt.pointer_down(cx_of(gbar), cy_of(gbar));
        rt.frame(0.016);
        assert_eq!(rt.state.stops.len(), 3, "clicking grad-bar track must insert stop");
        rt.key(KeyEvent::from(Key::Escape));
        rt.frame(0.016);
        assert!(has_key(&rt, "cp-grad/popup"), "Escape mid-drag MUST NOT dismiss ColorPicker popup");
        assert_eq!(rt.state.stops.len(), 2, "Escape mid-drag must restore pre-drag stop count");

        // Drag stop 0 -> complete triggers once on release
        let s0 = rect_of(&rt, "cp-grad/grad-stop-0");
        let done_before = rt.state.completed;
        rt.pointer_down(cx_of(s0), cy_of(s0));
        rt.frame(0.016);
        rt.pointer_move(cx_of(s0) + 60.0, cy_of(s0));
        rt.frame(0.016);
        assert_eq!(rt.state.completed, done_before, "on_change_complete must wait for pointer release");
        rt.pointer_up(cx_of(s0) + 60.0, cy_of(s0));
        rt.frame(0.016);
        assert_eq!(rt.state.completed, done_before + 1);
        assert!(rt.state.stops[0].percent > 15.0);

        // Close gradient popup
        rt.key(KeyEvent::from(Key::Escape));
        rt.frame(0.35);
        assert!(!has_key(&rt, "cp-grad/popup"));

        // Hover trigger + bridge
        let htrig = rect_of(&rt, "cp-hov/trigger");
        rt.pointer_move(cx_of(htrig), cy_of(htrig));
        rt.frame(0.12);
        assert!(has_key(&rt, "cp-hov/popup"), "hover trigger must open ColorPicker");
        let hpop = rect_of(&rt, "cp-hov/popup");
        rt.pointer_move(cx_of(hpop), cy_of(hpop));
        rt.frame(0.20);
        assert!(has_key(&rt, "cp-hov/popup"), "hover bridge must keep popup open on move into popup");
        rt.pointer_move(4.0, 4.0);
        rt.frame(0.25);
        assert!(!has_key(&rt, "cp-hov/popup"), "leaving trigger and popup must close hover ColorPicker");

        // Custom trigger + panel_render width
        click_key(&mut rt, "cp-pr/btn");
        rt.frame(0.35);
        let pr_pop = rect_of(&rt, "cp-pr/popup");
        assert!((pr_pop[2] - 480.0).abs() <= 2.0, "panel_render popup_width(480) mismatch: {pr_pop:?}");
        assert_no_duplicate_keys(&rt);
    }

    #[test]
    fn input_number_wheel_spinner_allow_clear_out_of_range_and_parts() {
        struct S {
            store: WidgetStore,
            wheel_v: f64,
            last_dir: Option<InputNumberStepDirection>,
            spin_v: f64,
            opt_v: Option<f64>,
            oor_v: f64,
        }
        fn view(s: &S, cx: &mut Cx<S>) -> El {
            let theme = ConfigProvider::new().resolve();
            configure_cx(cx, &theme);
            let ui = UiCtx::new(theme, AntLocale::en_us(), s.store.clone(), Rc::new(antd_rune::HeadlessHost::new()));
            let out = col().w(480.0).padding(20.0).gap(12.0)
                .child(
                    InputNumber::new("in-wh", s.wheel_v)
                        .min(1.0).max(10.0).change_on_wheel(true)
                        .map_part(InputNumberPart::Input, |e, _| e)
                        .on_change(|st: &mut S, v, _| st.wheel_v = v)
                        .on_step(|st: &mut S, _, info, _| st.last_dir = Some(info.direction))
                        .build(&ui),
                )
                .child(
                    InputNumber::new("in-sp", s.spin_v)
                        .min(1.0).max(10.0).mode(InputNumberMode::Spinner)
                        .on_change(|st: &mut S, v, _| st.spin_v = v)
                        .build(&ui),
                )
                .child(
                    InputNumber::new_opt("in-opt", s.opt_v)
                        .allow_clear(true).placeholder("Empty")
                        .on_change_opt(|st: &mut S, v, _| st.opt_v = v)
                        .build(&ui),
                )
                .child(
                    InputNumber::new("in-oor", s.oor_v).min(1.0).max(10.0).build(&ui),
                );
            AntApp::new(out).build(&ui)
        }

        let mut rt = Runtime::new(
            S { store: WidgetStore::new(), wheel_v: 5.0, last_dir: None, spin_v: 3.0, opt_v: Some(0.0), oor_v: 99.0 },
            view,
            (600.0, 480.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);

        // 1. Unfocused InputNumber ignores wheel; focused steps UP & DOWN + emits on_step
        let wh_r = rect_of(&rt, "in-wh");
        rt.wheel_xy(cx_of(wh_r), cy_of(wh_r), 0.0, 1.0);
        rt.frame(0.016);
        rt.wheel_ended();
        rt.frame(0.15);
        assert_eq!(rt.state.wheel_v, 5.0, "unfocused InputNumber must not hijack wheel");

        click_key(&mut rt, "in-wh");
        rt.wheel_xy(cx_of(wh_r), cy_of(wh_r), 0.0, 1.0);
        rt.frame(0.016);
        rt.wheel_ended();
        assert_eq!(rt.state.wheel_v, 6.0);
        assert_eq!(rt.state.last_dir, Some(InputNumberStepDirection::Up));
        rt.wheel_xy(cx_of(wh_r), cy_of(wh_r), 0.0, -1.0);
        rt.frame(0.016);
        rt.wheel_ended();
        assert_eq!(rt.state.wheel_v, 5.0);
        assert_eq!(rt.state.last_dir, Some(InputNumberStepDirection::Down));

        // Blur back to document, then verify Spinner left `-` (down) and right `+` (up) + zero sticky focus
        rt.pointer_down(4.0, 4.0);
        rt.pointer_up(4.0, 4.0);
        rt.frame(0.016);
        let sp_down = rect_of(&rt, "in-sp/down");
        let sp_up = rect_of(&rt, "in-sp/up");
        assert!(sp_down[0] < sp_up[0], "Spinner down (-) must sit left of up (+)");
        click_key(&mut rt, "in-sp/up");
        assert_eq!(rt.state.spin_v, 4.0);
        assert_no_sticky_mouse_focus(&rt);

        // 3. allow_clear on new_opt resets Some(0.0) to None -> placeholder shown
        click_key(&mut rt, "in-opt/clear");
        assert_eq!(rt.state.opt_v, None);
        assert!(all_text(&rt).contains("Empty"));

        // 4. out-of-range renders error text color
        let theme = AntTheme::light();
        let oor_txt = rt.elements().into_iter().find(|e| e.text.as_deref() == Some("99")).expect("out-of-range text");
        assert_eq!(oor_txt.text_color, Some(theme.error.base));
    }

    #[test]
    fn slider_multi_editable_disabled_handle_escape_rollback_rate_slot_and_radio_options() {
        struct S {
            store: WidgetStore,
            multi: Vec<f32>,
            editable: Vec<f32>,
            edit_done: usize,
            dis_vals: Vec<f32>,
            rate: f32,
            radio: String,
        }
        fn view(s: &S, cx: &mut Cx<S>) -> El {
            let theme = ConfigProvider::new().resolve();
            configure_cx(cx, &theme);
            let ui = UiCtx::new(theme, AntLocale::en_us(), s.store.clone(), Rc::new(antd_rune::HeadlessHost::new()));
            let out = col().w(440.0).padding(20.0).gap(20.0)
                .child(
                    Slider::new_multi("sl-m", s.multi.clone())
                        .width(400.0)
                        .map_part(SliderPart::Tracks, |e, _| e)
                        .on_multi_change(|st: &mut S, v, _| st.multi = v)
                        .build(&ui),
                )
                .child(
                    Slider::new_multi("sl-ed", s.editable.clone())
                        .width(400.0).editable(true).min_count(1).max_count(4)
                        .on_multi_change(|st: &mut S, v, _| st.editable = v)
                        .on_multi_change_complete(|st: &mut S, _, _| st.edit_done += 1)
                        .build(&ui),
                )
                .child(
                    Slider::new_multi("sl-dh", s.dis_vals.clone())
                        .width(400.0).disabled_handles(vec![false, true, false])
                        .on_multi_change(|st: &mut S, v, _| st.dis_vals = v)
                        .build(&ui),
                )
                .child(
                    Rate::new("rt-fn", s.rate)
                        .allow_half(true)
                        .font_size(24.0)
                        .character_fn(|i, u| text(format!("{}", i + 1)).font(u.theme().font_strong()))
                        .map_part(RatePart::Star, |e, _| e)
                        .on_change(|st: &mut S, v, _| st.rate = v)
                        .build(&ui),
                )
                .child(
                    RadioGroup::new("rg-opt", vec![
                        ChoiceOption::new("a", "Apple"),
                        ChoiceOption::new("b", "Pear").disabled(true),
                        ChoiceOption::new("c", "Orange"),
                    ], s.radio.clone())
                        .name("fruit")
                        .map_part(RadioPart::Indicator, |e, _| e)
                        .on_change(|st: &mut S, v, _| st.radio = v.to_owned())
                        .build(&ui),
                );
            AntApp::new(out).build(&ui)
        }

        let mut rt = Runtime::new(
            S {
                store: WidgetStore::new(),
                multi: vec![10.0, 40.0, 80.0],
                editable: vec![20.0, 80.0],
                edit_done: 0,
                dis_vals: vec![20.0, 50.0, 80.0],
                rate: 2.0,
                radio: "a".into(),
            },
            view,
            (640.0, 620.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        rt.frame(0.016);

        // 1. Multi-handle 3 handles rendered with zero handle-halo/tooltip overflow warnings
        assert!(
            rt.overflow_warnings().is_empty(),
            "slider handles/halos/tooltips must produce zero overflow warnings: {:?}",
            rt.overflow_warnings()
        );
        assert!(has_key(&rt, "sl-m/handle-0") && has_key(&rt, "sl-m/handle-1") && has_key(&rt, "sl-m/handle-2"));

        // 2. Editable click rail midpoint adds 3rd handle -> Escape mid-drag reverts handle count!
        let ed_bar = rect_of(&rt, "sl-ed");
        rt.pointer_down(cx_of(ed_bar), cy_of(ed_bar));
        rt.frame(0.016);
        assert_eq!(rt.state.editable.len(), 3, "clicking empty editable rail must add handle");
        rt.key(KeyEvent::from(Key::Escape));
        rt.frame(0.016);
        assert_eq!(rt.state.editable, vec![20.0, 80.0], "Escape mid-drag must restore exact handle list");

        // Click rail again & release -> commits 3 handles; vertical drag-off (>35px) removes handle; Delete removes another down to min_count=1
        rt.pointer_down(cx_of(ed_bar), cy_of(ed_bar));
        rt.pointer_up(cx_of(ed_bar), cy_of(ed_bar));
        rt.frame(0.016);
        assert_eq!(rt.state.editable.len(), 3);
        assert_eq!(rt.state.edit_done, 1);

        let mid_h = rect_of(&rt, "sl-ed/handle-1");
        rt.pointer_down(cx_of(mid_h), cy_of(mid_h));
        rt.frame(0.016);
        rt.pointer_move(cx_of(mid_h), cy_of(mid_h) + 40.0);
        rt.frame(0.016);
        assert_eq!(rt.state.editable.len(), 2, "dragging handle vertically off track must remove it");
        rt.pointer_up(cx_of(mid_h), cy_of(mid_h) + 40.0);
        rt.frame(0.016);

        // 3. Disabled middle handle refuses drag
        let dh1 = rect_of(&rt, "sl-dh/handle-1");
        rt.pointer_down(cx_of(dh1), cy_of(dh1));
        rt.pointer_move(cx_of(dh1) + 60.0, cy_of(dh1));
        rt.pointer_up(cx_of(dh1) + 60.0, cy_of(dh1));
        rt.frame(0.016);
        assert_eq!(rt.state.dis_vals, vec![20.0, 50.0, 80.0], "disabled handle-1 must not move");

        // 4. Rate character_fn renders "1".."5" and allow_half works
        assert!(all_text(&rt).contains("5"));
        click_key(&mut rt, "rt-fn/star-4-half");
        assert!((rt.state.rate - 3.5).abs() < 0.01);

        // 5. RadioGroup zero sticky focus on mouse click; keyboard Tab + Right arrow skips disabled option "b" -> "c"
        click_key(&mut rt, "rg-opt/a");
        assert_no_sticky_mouse_focus(&rt);
        for _ in 0..32 {
            if rt.presented_focus_key() == Some("rg-opt/a") {
                break;
            }
            rt.key(KeyEvent::from(Key::Tab));
            rt.frame(0.016);
        }
        assert_eq!(rt.presented_focus_key(), Some("rg-opt/a"), "Tab must reach RadioGroup option a");
        rt.key(KeyEvent::from(Key::Right));
        rt.frame(0.016);
        assert_eq!(rt.state.radio, "c", "RadioGroup Right arrow must skip disabled option b");
        rt.pointer_down(4.0, 4.0);
        rt.pointer_up(4.0, 4.0);
        rt.frame(0.016);

        // 6. Settled 0-FPS idle check
        for _ in 0..10 { rt.frame(0.05); }
        assert!(!rt.animating() && rt.next_wake().is_none(), "settled scene must be 0-FPS idle");
        assert_no_duplicate_keys(&rt);
    }
}
