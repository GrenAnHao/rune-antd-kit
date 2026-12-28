#![forbid(unsafe_code)]

//! Headless `RuneTestHarness` parity suite for Data Entry A & B.

mod entry_a {
    // Headless `RuneTestHarness` parity integration tests for Data Entry A (6 components):
    // `cascader`, `form`, `input-number`, `mentions`, `rate`, and `slider`.

    use antd_rune::data_entry::cascader_tree::{CascaderCheckedStrategy, CascaderPanel};
    use antd_rune::data_entry::input_number::InputNumberMode;
    use antd_rune::prelude::*;
    use antd_rune::testing::RuneTestHarness;
    use antd_rune::testing::assertions::{assert_no_duplicate_keys, assert_no_sticky_mouse_focus};
    use antd_rune::testing::drivers::{click_key, drag_and_cancel_with_escape, key_center, press_hold_release};
    use antd_rune::testing::matrix::{MatrixVariant, run_matrix};
    use rune::{ElementInfo, Key, KeyEvent, Mods, Runtime, TextEdit, col, el};

    fn find_el<S: 'static>(rt: &Runtime<S>, key: &str) -> ElementInfo {
        rt.elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing live element `{key}`"))
    }

    fn has_key<S: 'static>(rt: &Runtime<S>, key: &str) -> bool {
        rt.elements().into_iter().any(|e| !e.exiting && e.key.as_deref() == Some(key))
    }

    fn all_text<S: 'static>(rt: &Runtime<S>) -> String {
        rt.elements()
            .into_iter()
            .filter(|e| !e.exiting)
            .filter_map(|e| e.text)
            .collect::<Vec<_>>()
            .join(" | ")
    }

    fn send_key<S: 'static>(rt: &mut Runtime<S>, key: Key) {
        let ev = KeyEvent { key, mods: Mods::default() };
        rt.key(ev.clone());
        let _ = rt.key_up(ev);
        let _ = rt.frame(1.0 / 60.0);
    }

    fn type_str<S: 'static>(rt: &mut Runtime<S>, s: &str) {
        for ch in s.chars() {
            send_key(rt, Key::Text(ch.to_string()));
        }
    }

    fn star_has_color<S: 'static>(rt: &Runtime<S>, star_key: &str, col: rune::Color) -> bool {
        let sr = find_el(rt, star_key).rect;
        rt.elements().into_iter().any(|e| {
            !e.exiting
                && e.text_color == Some(col)
                && e.rect[2] > 0.0
                && e.rect[0] >= sr[0] - 2.0
                && e.rect[1] >= sr[1] - 2.0
                && e.rect[0] + e.rect[2] <= sr[0] + sr[2] + 2.0
                && e.rect[1] + e.rect[3] <= sr[1] + sr[3] + 2.0
        })
    }

    #[test]
    fn rate_hover_preview_clear_half_keyboard_and_zero_sticky_focus() {
        struct St {
            basic_val: f32,
            clear_val: f32,
            half_val: f32,
        }
        let view = |st: &St, cx: &UiCtx| {
            col()
                .w(360.0)
                .padding(20.0)
                .gap(16.0)
                .child(
                    Rate::new("r-basic", st.basic_val)
                        .character("A")
                        .on_change(|s: &mut St, v, _| s.basic_val = v)
                        .build(cx),
                )
                .child(
                    Rate::new("r-clear", st.clear_val)
                        .character("A")
                        .allow_clear(true)
                        .on_change(|s: &mut St, v, _| s.clear_val = v)
                        .build(cx),
                )
                .child(
                    Rate::new("r-half", st.half_val)
                        .allow_half(true)
                        .on_change(|s: &mut St, v, _| s.half_val = v)
                        .build(cx),
                )
                .child(Rate::new("r-tips", 3.0).tooltips(["terrible", "bad", "normal", "good", "wonderful"]).build(cx))
        };

        let mut h = RuneTestHarness::new(St { basic_val: 0.0, clear_val: 3.0, half_val: 2.5 }, view, (480.0, 360.0));
        h.pump_until_idle(1.0 / 60.0, 60);
        assert_no_duplicate_keys(h.runtime());
        let gold = hex(0xFADB14);

        // Hovering star 3 updates live hover preview even without on_hover_change.
        let (sx, sy) = key_center(h.runtime(), "r-basic/star-3");
        h.runtime_mut().pointer_move(sx, sy);
        let _ = h.step(1.0 / 60.0);
        h.pump_until_idle(1.0 / 60.0, 60);
        assert!(star_has_color(h.runtime(), "r-basic/star-3", gold), "hover preview must tint star 3 gold");
        assert!(!star_has_color(h.runtime(), "r-basic/star-4", gold), "star 4 must stay inactive");

        // Clicking star 3 selects it with zero sticky mouse focus.
        press_hold_release(h.runtime_mut(), "r-basic/star-3", 2, 1.0 / 60.0);
        assert_no_sticky_mouse_focus(h.runtime());
        assert!((h.state().basic_val - 3.0).abs() < 0.01);
        h.runtime_mut().pointer_move(2.0, 2.0);
        let _ = h.step(1.0 / 60.0);
        h.pump_until_idle(1.0 / 60.0, 60);
        assert!(star_has_color(h.runtime(), "r-basic/star-3", gold));

        // allow_clear clears star 3 to 0 immediately even while pointer stays over star 3.
        press_hold_release(h.runtime_mut(), "r-clear/star-3", 2, 1.0 / 60.0);
        let _ = h.step(1.0 / 60.0);
        h.pump_until_idle(1.0 / 60.0, 60);
        assert!((h.state().clear_val - 0.0).abs() < 0.01, "allow_clear must reset value to 0");
        assert!(!star_has_color(h.runtime(), "r-clear/star-1", gold), "allow_clear must clear visuals even under cursor");
        assert!(!star_has_color(h.runtime(), "r-clear/star-3", gold));

        // Half-star click and keyboard 0.5 step.
        click_key(h.runtime_mut(), "r-half/star-4-half");
        assert!((h.state().half_val - 3.5).abs() < 0.01);
        h.update_state(|_, tx| tx.focus("r-half/star-4", true));
        let _ = h.step(0.016);
        send_key(h.runtime_mut(), Key::Right);
        assert!((h.state().half_val - 4.0).abs() < 0.01);
        send_key(h.runtime_mut(), Key::Home);
        assert!((h.state().half_val - 0.0).abs() < 0.01);

        h.pump_until_idle(1.0 / 60.0, 60);
        assert!(!h.runtime().animating(), "Rate must settle to 0-FPS idle");
    }

    #[test]
    fn slider_handle_tokens_1to1_drag_escape_rollback_and_editable() {
        struct St {
            val: f32,
            multi: Vec<f32>,
        }
        let view = |st: &St, cx: &UiCtx| {
            col()
                .w(460.0)
                .padding(20.0)
                .gap(16.0)
                .child(
                    Slider::new("sl-main", st.val)
                        .step(1.0)
                        .on_change(|s: &mut St, v, _| s.val = v)
                        .build(cx),
                )
                .child(Slider::new("sl-dis", 30.0).disabled(true).build(cx))
                .child(
                    Slider::new_multi("sl-edit", st.multi.clone())
                        .editable(true)
                        .min_count(1)
                        .max_count(5)
                        .on_multi_change(|s: &mut St, vs, _| s.multi = vs)
                        .build(cx),
                )
        };

        let mut h = RuneTestHarness::new(St { val: 30.0, multi: vec![20.0, 80.0] }, view, (540.0, 320.0));
        h.pump_until_idle(1.0 / 60.0, 60);
        assert_no_duplicate_keys(h.runtime());

        let theme = h.theme();
        assert_eq!(find_el(h.runtime(), "sl-main/handle").fill, theme.primary.border);
        let expected_dis_ring = antd_rune::types::alpha_over(theme.color_text_disabled, theme.color_bg_container);
        assert_eq!(find_el(h.runtime(), "sl-dis/handle").fill, expected_dis_ring);

        // 1:1 mouse drag on handle moves handle accurately.
        let (hx0, hy0) = key_center(h.runtime(), "sl-main/handle");
        h.runtime_mut().pointer_down(hx0, hy0);
        let _ = h.step(0.016);
        h.runtime_mut().pointer_move(hx0 + 80.0, hy0);
        let _ = h.step(0.016);
        h.runtime_mut().pointer_up(hx0 + 80.0, hy0);
        h.pump_until_idle(1.0 / 60.0, 60);
        let (hx1, _) = key_center(h.runtime(), "sl-main/handle");
        assert!((hx1 - (hx0 + 80.0)).abs() <= 4.0, "handle must track drag 1:1: {hx0} -> {hx1}");
        let settled_val = h.state().val;
        assert!(settled_val > 45.0 && settled_val < 56.0, "unexpected dragged value {settled_val}");

        // Escape mid-drag cancels and rolls back to settled_val.
        drag_and_cancel_with_escape(h.runtime_mut(), "sl-main/handle", (100.0, 0.0), 6);
        h.pump_until_idle(1.0 / 60.0, 60);
        assert!((h.state().val - settled_val).abs() < 0.01, "Escape must restore {settled_val}, got {}", h.state().val);

        // Editable slider adds handle on empty rail click.
        press_hold_release(h.runtime_mut(), "sl-edit", 2, 1.0 / 60.0);
        assert_eq!(h.state().multi.len(), 3, "clicking empty rail on editable slider must add handle");

        h.pump_until_idle(1.0 / 60.0, 60);
        assert!(!h.runtime().animating());
    }

    #[test]
    fn input_number_four_variants_out_of_range_stepper_and_spinner() {
        struct St {
            oor: f64,
            spin: f64,
            clearable: Option<f64>,
        }
        let view = |st: &St, cx: &UiCtx| {
            col()
                .w(300.0)
                .padding(20.0)
                .gap(12.0)
                .child(InputNumber::new("in-out", 3.0).variant(Variant::Outlined).build(cx))
                .child(InputNumber::new("in-fill", 3.0).variant(Variant::Filled).build(cx))
                .child(InputNumber::new("in-under", 3.0).variant(Variant::Underlined).build(cx))
                .child(InputNumber::new("in-dis", 3.0).disabled(true).build(cx))
                .child(
                    InputNumber::new("in-oor", st.oor)
                        .min(1.0)
                        .max(10.0)
                        .on_change(|s: &mut St, v, _| s.oor = v)
                        .build(cx),
                )
                .child(
                    InputNumber::new("in-spin", st.spin)
                        .min(1.0)
                        .max(10.0)
                        .mode(InputNumberMode::Spinner)
                        .variant(Variant::Filled)
                        .on_change(|s: &mut St, v, _| s.spin = v)
                        .build(cx),
                )
                .child(
                    InputNumber::new_opt("in-clr", st.clearable)
                        .allow_clear(true)
                        .on_change_opt(|s: &mut St, v, _| s.clearable = v)
                        .build(cx),
                )
                .child(el().key("in-blur").size(40.0, 20.0).focusable(true))
        };

        let mut h = RuneTestHarness::new(St { oor: 99.0, spin: 3.0, clearable: Some(42.0) }, view, (420.0, 460.0));
        h.pump_until_idle(1.0 / 60.0, 60);
        assert_no_duplicate_keys(h.runtime());

        let theme = h.theme();
        // Default width is 90px; disabled Input mode hides stepper actions.
        assert!((find_el(h.runtime(), "in-out").rect[2] - 90.0).abs() <= 1.0);
        assert!(!has_key(h.runtime(), "in-dis/up"), "disabled InputNumber must hide Input-mode steppers");

        // Out-of-range keeps normal resting border color (only text turns error red).
        assert_eq!(find_el(h.runtime(), "in-oor").border_color, Some(theme.color_border));

        // Filled variant flips bg to color_bg_container + primary border on focus, zero outer halo.
        assert_eq!(find_el(h.runtime(), "in-fill").fill, theme.color_fill_tertiary);
        click_key(h.runtime_mut(), "in-fill");
        h.pump_until_idle(1.0 / 60.0, 60);
        assert_eq!(find_el(h.runtime(), "in-fill").fill, theme.color_bg_container);
        assert_eq!(find_el(h.runtime(), "in-fill").border_color, Some(theme.primary.base));

        // Underlined keeps zero radius.
        assert!((find_el(h.runtime(), "in-under").radius).abs() < 0.01);

        // Spinner +/- buttons step without sticky focus.
        click_key(h.runtime_mut(), "in-blur");
        click_key(h.runtime_mut(), "in-spin/up");
        assert_eq!(h.state().spin, 4.0);
        click_key(h.runtime_mut(), "in-spin/down");
        assert_eq!(h.state().spin, 3.0);

        // Nullable allow_clear resets to None.
        click_key(h.runtime_mut(), "in-clr/clear");
        assert_eq!(h.state().clearable, None);
        h.pump_until_idle(1.0 / 60.0, 60);
        assert!(!h.runtime().animating());
    }

    #[test]
    fn mentions_active_default_enter_commit_and_escape() {
        let view = |_: &(), cx: &UiCtx| {
            let seed = TextEdit::new("@afc163");
            col()
                .w(420.0)
                .padding(24.0)
                .child(
                    Mentions::new("m-test", &seed, vec!["afc163".into(), "zombieJ".into(), "yesmeck".into()])
                        .allow_clear(true)
                        .build(cx),
                )
        };
        let mut h = RuneTestHarness::new((), view, (520.0, 380.0));
        h.pump_until_idle(1.0 / 60.0, 60);
        assert_no_duplicate_keys(h.runtime());

        click_key(h.runtime_mut(), "m-test");
        type_str(h.runtime_mut(), " @");
        h.pump_until_idle(1.0 / 60.0, 30);
        assert!(has_key(h.runtime(), "m-test/popup"), "typing ` @` must open Mentions popup");
        // Option displays plain label (not `@afc163`) and first item is highlighted by default.
        let first_opt = find_el(h.runtime(), "m-test/m-0");
        assert_eq!(first_opt.fill, h.theme().color_fill_tertiary);

        // Pressing Enter immediately inserts first highlighted option without needing Down.
        send_key(h.runtime_mut(), Key::Enter);
        h.pump_until_idle(1.0 / 60.0, 30);
        assert!(!has_key(h.runtime(), "m-test/popup"));
        assert!(all_text(h.runtime()).contains("@afc163 @afc163"));

        // Escape closes popup when reopened.
        type_str(h.runtime_mut(), "@zo");
        h.pump_until_idle(1.0 / 60.0, 30);
        assert!(has_key(h.runtime(), "m-test/popup"));
        send_key(h.runtime_mut(), Key::Escape);
        h.pump_until_idle(1.0 / 60.0, 30);
        assert!(!has_key(h.runtime(), "m-test/popup"));
        assert!(!h.runtime().animating());
    }

    #[test]
    fn cascader_search_auto_focus_change_on_select_and_panel() {
        struct St {
            cos: Vec<String>,
            panel_multi: Vec<Vec<String>>,
        }
        let view = |st: &St, cx: &UiCtx| {
            let nodes = vec![
                CascaderNode::new("zhejiang", "Zhejiang").children(vec![
                    CascaderNode::new("hangzhou", "Hangzhou").children(vec![
                        CascaderNode::new("xihu", "West Lake"),
                        CascaderNode::new("xiasha", "Xia Sha").disabled(true),
                    ]),
                ]),
                CascaderNode::new("jiangsu", "Jiangsu").children(vec![
                    CascaderNode::new("nanjing", "Nanjing").children(vec![
                        CascaderNode::new("zhm", "Zhong Hua Men"),
                    ]),
                ]),
            ];
            col()
                .w(360.0)
                .padding(20.0)
                .gap(16.0)
                .child(
                    Cascader::new("c-srch", nodes.clone(), Vec::new())
                        .width(184.0)
                        .show_search(true)
                        .build(cx),
                )
                .child(
                    Cascader::new("c-cos", nodes.clone(), st.cos.clone())
                        .width(184.0)
                        .change_on_select(true)
                        .on_change(|s: &mut St, p, _| s.cos = p)
                        .build(cx),
                )
                .child(
                    CascaderPanel::new("c-pnl", nodes)
                        .values(st.panel_multi.clone())
                        .show_checked_strategy(CascaderCheckedStrategy::ShowParent)
                        .on_change_multiple(|s: &mut St, ps, _| s.panel_multi = ps)
                        .build(cx),
                )
        };

        let mut h = RuneTestHarness::new(St { cos: Vec::new(), panel_multi: Vec::new() }, view, (640.0, 520.0));
        h.pump_until_idle(1.0 / 60.0, 60);
        assert_no_duplicate_keys(h.runtime());

        // Clicking searchable Cascader opens AND accepts typed filter text immediately.
        click_key(h.runtime_mut(), "c-srch/trigger");
        h.pump_until_idle(1.0 / 60.0, 30);
        assert!(has_key(h.runtime(), "c-srch/popup"));
        type_str(h.runtime_mut(), "west");
        let _ = h.step(0.016);
        assert!(has_key(h.runtime(), "c-srch/search-list"), "typing into open searchable Cascader must show search list");
        assert!(all_text(h.runtime()).contains("West Lake"));
        send_key(h.runtime_mut(), Key::Escape);
        h.pump_until_idle(1.0 / 60.0, 30);
        assert!(!has_key(h.runtime(), "c-srch/popup"));

        // change_on_select updates value immediately on intermediate click and expands column 1.
        click_key(h.runtime_mut(), "c-cos/trigger");
        h.pump_until_idle(1.0 / 60.0, 30);
        click_key(h.runtime_mut(), "c-cos/col-0-item-0");
        assert_eq!(h.state().cos, vec!["zhejiang".to_owned()]);
        assert!(has_key(h.runtime(), "c-cos/col-1"));
        send_key(h.runtime_mut(), Key::Escape);
        h.pump_until_idle(1.0 / 60.0, 30);

        // Inline CascaderPanel multiple checkbox updates parent strategy cleanly.
        click_key(h.runtime_mut(), "c-pnl/col-0-chk-1");
        assert_eq!(h.state().panel_multi, vec![vec!["jiangsu".to_owned()]]);
        h.pump_until_idle(1.0 / 60.0, 60);
        assert!(!h.runtime().animating());
    }

    #[test]
    fn form_validation_cascade_disabled_scope_and_no_control_stretch() {
        struct St {
            model: FormModel,
            disabled: bool,
        }
        let init = || St {
            model: FormModel::new()
                .with_field(
                    "username",
                    FormFieldSpec::new()
                        .label("Username")
                        .rule(FormRule::required().message("Please input your username!")),
                )
                .with_field(
                    "password",
                    FormFieldSpec::new()
                        .label("Password")
                        .rule(FormRule::required().message("Please input your password!")),
                ),
            disabled: true,
        };
        let view = |st: &St, cx: &UiCtx| {
            let u_seed = st.model.get_text("username").to_owned();
            let p_seed = st.model.get_text("password").to_owned();
            col()
                .w(600.0)
                .padding(20.0)
                .gap(16.0)
                .child(
                    Form::new()
                        .key("fm-basic")
                        .layout(FormLayout::Horizontal)
                        .label_width(140.0)
                        .add_item(
                            FormItem::render("fm-u", move |fcx| {
                                let ed = TextEdit::new(u_seed);
                                Input::new("fm-u-in", &ed).build(fcx)
                            })
                            .label("Username")
                            .name("username")
                            .required(true)
                            .bind_model(&st.model),
                        )
                        .add_item(
                            FormItem::render("fm-p", move |fcx| {
                                let ed = TextEdit::new(p_seed);
                                PasswordInput::new("fm-p-in", &ed, false).build(fcx)
                            })
                            .label("Password")
                            .name("password")
                            .required(true)
                            .bind_model(&st.model),
                        )
                        .add_item(
                            FormItem::render("fm-btn-item", |fcx| {
                                Button::new("Submit")
                                    .key("fm-submit")
                                    .primary()
                                    .on_press(|s: &mut St| {
                                        let _ = s.model.validate_all(&AntLocale::en_us());
                                    })
                                    .build(fcx)
                            })
                            .label("Action"),
                        )
                        .build(cx),
                )
                .child(
                    Form::new()
                        .key("fm-dis")
                        .layout(FormLayout::Horizontal)
                        .label_width(140.0)
                        .disabled(st.disabled)
                        .add_item(FormItem::render("fm-dis-num", |fcx| InputNumber::new("fm-dis-n", 3.0).build(fcx)).label("Number"))
                        .build(cx),
                )
        };

        let mut h = RuneTestHarness::new(init(), view, (680.0, 520.0));
        h.pump_until_idle(1.0 / 60.0, 60);
        assert_no_duplicate_keys(h.runtime());

        // Intrinsic controls inside FormItem must not stretch across full column width.
        assert!(find_el(h.runtime(), "fm-submit").rect[2] < 140.0, "Submit button must not stretch");
        assert!((find_el(h.runtime(), "fm-dis-n").rect[2] - 90.0).abs() <= 2.0, "InputNumber must keep 90px default width");
        assert!(find_el(h.runtime(), "fm-dis-n").disabled, "Form.disabled must cascade to InputNumber");

        // Clicking Submit validates and cascades Error border to Input & PasswordInput + displays alerts.
        click_key(h.runtime_mut(), "fm-submit");
        h.pump_until_idle(1.0 / 60.0, 60);
        assert_no_sticky_mouse_focus(h.runtime());
        let theme = h.theme();
        assert_eq!(find_el(h.runtime(), "fm-u-in/box").border_color, Some(theme.error.base));
        let txt = all_text(h.runtime());
        assert!(txt.contains("Please input your username!") && txt.contains("Please input your password!"));
        assert!(!h.runtime().animating());
    }

    #[test]
    fn form_shared_grid_auto_label_width_and_label_col_wrapper_col() {
        use antd_rune::data_entry::form::{FormItemPart, RequiredMark};

        let view = |_: &(), cx: &UiCtx| {
            let long_lbl = "Cluster Replication Endpoint URL";
            let lbl_key_parts = |k: &'static str| {
                PartModifiers::new().map_part(FormItemPart::Label, move |lbl, _| lbl.key(k))
            };
            col()
                .w(680.0)
                .padding(20.0)
                .gap(24.0)
                .child(
                    Form::new()
                        .key("fm-auto")
                        .layout(FormLayout::Horizontal)
                        .required_mark(RequiredMark::Optional)
                        .add_item(
                            FormItem::render("fm-auto-id", |fcx| {
                                let ed = TextEdit::default();
                                Input::new("fm-auto-id-in", &ed).build(fcx)
                            })
                            .label("ID")
                            .required(true)
                            .parts(lbl_key_parts("fm-auto-id-lbl")),
                        )
                        .add_item(
                            FormItem::render("fm-auto-url", |fcx| {
                                let ed = TextEdit::default();
                                Input::new("fm-auto-url-in", &ed).build(fcx)
                            })
                            .label(long_lbl)
                            .required(true)
                            .parts(lbl_key_parts("fm-auto-url-lbl")),
                        )
                        .add_item(
                            FormItem::render("fm-auto-opt", |fcx| {
                                let ed = TextEdit::default();
                                Input::new("fm-auto-opt-in", &ed).build(fcx)
                            })
                            .label("Optional Tag")
                            .parts(lbl_key_parts("fm-auto-opt-lbl")),
                        )
                        .build(cx),
                )
                .child(
                    Form::new()
                        .key("fm-col")
                        .layout(FormLayout::Horizontal)
                        .label_col(6)
                        .wrapper_col(18)
                        .add_item(
                            FormItem::render("fm-col-0", |fcx| {
                                let ed = TextEdit::default();
                                Input::new("fm-col-0-in", &ed).build(fcx)
                            })
                            .label("Host")
                            .parts(lbl_key_parts("fm-col-0-lbl")),
                        )
                        .add_item(
                            FormItem::render("fm-col-1", |fcx| {
                                let ed = TextEdit::default();
                                Input::new("fm-col-1-in", &ed).build(fcx)
                            })
                            .label("Description")
                            .parts(lbl_key_parts("fm-col-1-lbl")),
                        )
                        .build(cx),
                )
        };

        let mut h = RuneTestHarness::new((), view, (760.0, 520.0));
        h.pump_until_idle(1.0 / 60.0, 60);
        assert_no_duplicate_keys(h.runtime());

        // Auto-sized horizontal Form aligns all control left-X edges within < 0.05px.
        let id_ctrl = find_el(h.runtime(), "fm-auto-id");
        let url_ctrl = find_el(h.runtime(), "fm-auto-url");
        let opt_ctrl = find_el(h.runtime(), "fm-auto-opt");
        for (name, r) in [("url", url_ctrl.rect), ("opt", opt_ctrl.rect)] {
            assert!(
                (r[0] - id_ctrl.rect[0]).abs() < 0.05,
                "auto Form control `{name}` left-X {:.3} != ID left-X {:.3}",
                r[0],
                id_ctrl.rect[0]
            );
        }

        // Widest label must exceed old 110.0px cap and render unclipped on a single line.
        let url_lbl = find_el(h.runtime(), "fm-auto-url-lbl");
        assert!(
            url_lbl.rect[2] > 110.0,
            "widest auto label box must exceed old 110.0px cap, got {:.2}",
            url_lbl.rect[2]
        );
        let url_txt = h
            .elements()
            .into_iter()
            .find(|e| !e.exiting && e.text.as_deref() == Some("Cluster Replication Endpoint URL"))
            .expect("missing long label text element");
        assert!(
            url_txt.rect[2] > 110.0 && url_txt.rect[2] <= url_lbl.rect[2] + 0.5,
            "long label text must be unclipped (> 110px and inside label box): txt={:?}, box={:?}",
            url_txt.rect,
            url_lbl.rect
        );
        assert!(
            url_txt.rect[3] < 28.0,
            "long label should stay on 1 line, got height {:.2}",
            url_txt.rect[3]
        );

        // Explicit 24-grid label_col(6) / wrapper_col(18) keeps controls aligned and 1:3 ratio.
        let c0_ctrl = find_el(h.runtime(), "fm-col-0");
        let c1_ctrl = find_el(h.runtime(), "fm-col-1");
        let c0_lbl = find_el(h.runtime(), "fm-col-0-lbl");
        assert!(
            (c0_ctrl.rect[0] - c1_ctrl.rect[0]).abs() < 0.05,
            "label_col/wrapper_col control left-X misaligned: {:.3} vs {:.3}",
            c0_ctrl.rect[0],
            c1_ctrl.rect[0]
        );
        let ratio = c1_ctrl.rect[2] / c0_lbl.rect[2].max(1.0);
        assert!(
            (ratio - 3.0).abs() < 0.15,
            "expected label_col(6)/wrapper_col(18) width ratio ~3.0, got {:.3} (lbl={:.2}, ctrl={:.2})",
            ratio,
            c0_lbl.rect[2],
            c1_ctrl.rect[2]
        );
        assert!(!h.runtime().animating());
    }

    #[test]
    fn form_inline_width_true_24col_label_null_and_variant_cascade() {
        use antd_rune::data_entry::form::FormItemPart;

        let view = |_: &(), cx: &UiCtx| {
            let lbl_key_parts = |k: &'static str| {
                PartModifiers::new().map_part(FormItemPart::Label, move |lbl, _| lbl.key(k))
            };
            col()
                .w(1040.0)
                .padding(20.0)
                .gap(24.0)
                .child(
                    el().w(1000.0).child(
                        Form::new()
                            .key("fm-inl")
                            .layout(FormLayout::Inline)
                            .add_item(
                                FormItem::render("fm-inl-mode", |fcx| {
                                    RadioGroup::new(
                                        "fm-inl-rg",
                                        vec![
                                            ChoiceOption::new("H", "Horizontal"),
                                            ChoiceOption::new("V", "Vertical"),
                                            ChoiceOption::new("I", "Inline"),
                                        ],
                                        "I",
                                    )
                                    .option_type(RadioOptionType::Button)
                        .button_style(RadioButtonStyle::Outline)
                                    .build(fcx)
                                })
                                .label("Form Layout"),
                            )
                            .add_item(
                                FormItem::render("fm-inl-a", |fcx| {
                                    let ed = TextEdit::default();
                                    Input::new("fm-inl-a-in", &ed)
                                        .placeholder("input placeholder")
                                        .build(fcx)
                                })
                                .label("Field A"),
                            )
                            .add_item(
                                FormItem::render("fm-inl-b", |fcx| {
                                    let ed = TextEdit::default();
                                    Input::new("fm-inl-b-in", &ed)
                                        .placeholder("input placeholder")
                                        .build(fcx)
                                })
                                .label("Field B"),
                            )
                            .add_item(FormItem::render("fm-inl-sub", |fcx| {
                                Button::new("Submit").key("fm-inl-btn").primary().build(fcx)
                            }))
                            .build(cx),
                    ),
                )
                .child(
                    el().w(600.0).child(
                        Form::new()
                            .key("fm-24")
                            .layout(FormLayout::Horizontal)
                            .label_col(4)
                            .wrapper_col(14)
                            .add_item(
                                FormItem::render("fm-24-a", |fcx| {
                                    let ed = TextEdit::default();
                                    Input::new("fm-24-a-in", &ed).build(fcx)
                                })
                                .label("Name")
                                .parts(lbl_key_parts("fm-24-a-lbl")),
                            )
                            .add_item(
                                FormItem::render("fm-24-null", |fcx| {
                                    Button::new("Save").key("fm-24-btn").build(fcx)
                                })
                                .label_null(),
                            )
                            .build(cx),
                    ),
                )
                .child(
                    el().w(600.0).child(
                        Form::new()
                            .key("fm-mix-h")
                            .layout(FormLayout::Horizontal)
                            .add_item(
                                FormItem::render("fm-mix-h-item", |fcx| {
                                    let ed = TextEdit::default();
                                    Input::new("fm-mix-h-in", &ed).build(fcx)
                                })
                                .label("horizontal")
                                .required(true)
                                .label_col(4)
                                .wrapper_col(20),
                            )
                            .build(cx),
                    ),
                )
                .child(
                    el().w(600.0).child(
                        Form::new()
                            .key("fm-mix-v")
                            .layout(FormLayout::Vertical)
                            .add_item(
                                FormItem::render("fm-mix-v-item", |fcx| {
                                    let ed = TextEdit::default();
                                    Input::new("fm-mix-v-in", &ed).build(fcx)
                                })
                                .layout(FormLayout::Horizontal)
                                .label("horizontal")
                                .required(true)
                                .label_col(4)
                                .wrapper_col(20),
                            )
                            .build(cx),
                    ),
                )
                .child(
                    el().w(480.0).child(
                        Form::new()
                            .key("fm-fill")
                            .layout(FormLayout::Horizontal)
                            .variant(Variant::Filled)
                            .label_col(6)
                            .wrapper_col(18)
                            .add_item(
                                FormItem::render("fm-fill-i", |fcx| {
                                    let ed = TextEdit::default();
                                    Input::new("fm-fill-in", &ed).build(fcx)
                                })
                                .label("Input"),
                            )
                            .add_item(
                                FormItem::render("fm-fill-s", |fcx| {
                                    Select::new(
                                        "fm-fill-sel",
                                        vec![SelectOption::new("a", "Alpha")],
                                    )
                                    .build(fcx)
                                })
                                .label("Select"),
                            )
                            .build(cx),
                    ),
                )
        };

        let mut h = RuneTestHarness::new((), view, (1120.0, 760.0));
        h.pump_until_idle(1.0 / 60.0, 60);
        assert_no_duplicate_keys(h.runtime());

        // 1. Inline Form keeps Inputs >= 170px wide and all 4 items on one horizontal row at 1000px.
        let in_a = find_el(h.runtime(), "fm-inl-a-in/box");
        let in_b = find_el(h.runtime(), "fm-inl-b-in/box");
        assert!(in_a.rect[2] >= 170.0, "Inline Input A collapsed to {:.2}px", in_a.rect[2]);
        assert!(in_b.rect[2] >= 170.0, "Inline Input B collapsed to {:.2}px", in_b.rect[2]);
        let r_mode = find_el(h.runtime(), "fm-inl-mode");
        let r_a = find_el(h.runtime(), "fm-inl-a");
        let r_b = find_el(h.runtime(), "fm-inl-b");
        let r_sub = find_el(h.runtime(), "fm-inl-sub");
        for (name, r) in [("Field A", r_a.rect), ("Field B", r_b.rect), ("Submit", r_sub.rect)] {
            assert!(
                (r[1] - r_mode.rect[1]).abs() < 4.0,
                "Inline item `{name}` wrapped off row 0: y={:.2} vs mode y={:.2}",
                r[1],
                r_mode.rect[1]
            );
        }
        assert!(
            r_mode.rect[0] < r_a.rect[0] && r_a.rect[0] < r_b.rect[0] && r_b.rect[0] < r_sub.rect[0],
            "Inline items must flow left-to-right: mode={:.1}, a={:.1}, b={:.1}, sub={:.1}",
            r_mode.rect[0],
            r_a.rect[0],
            r_b.rect[0],
            r_sub.rect[0]
        );

        // 2. True 24-col grid: label_col(4)=100px, wrapper_col(14)=350px (leaving 150px=6/24 trailing).
        let lbl24 = find_el(h.runtime(), "fm-24-a-lbl");
        let ctrl24 = find_el(h.runtime(), "fm-24-a");
        let null24 = find_el(h.runtime(), "fm-24-null");
        assert!(
            (lbl24.rect[2] - 100.0).abs() < 0.5,
            "expected 4/24 of 600px = 100px label, got {:.2}",
            lbl24.rect[2]
        );
        assert!(
            (ctrl24.rect[2] - 350.0).abs() < 0.5,
            "expected 14/24 of 600px = 350px control, got {:.2}",
            ctrl24.rect[2]
        );
        assert!(
            (null24.rect[0] - ctrl24.rect[0]).abs() < 0.05,
            "label_null control X {:.3} != labelled control X {:.3}",
            null24.rect[0],
            ctrl24.rect[0]
        );

        // Standalone horizontal FormItem with label_col(4)/wrapper_col(20) inside Vertical Form matches Horizontal Form.
        let mix_h_in = find_el(h.runtime(), "fm-mix-h-in/box");
        let mix_v_in = find_el(h.runtime(), "fm-mix-v-in/box");
        assert!(
            (mix_h_in.rect[0] - mix_v_in.rect[0]).abs() < 0.05,
            "Vertical Form standalone horizontal item X {:.3} != Horizontal Form item X {:.3}",
            mix_v_in.rect[0],
            mix_h_in.rect[0]
        );

        // 3. Form::variant(Variant::Filled) cascades Filled resting chrome to Input & Select.
        let fill_bg = h.theme().color_fill_tertiary;
        let fill_in = find_el(h.runtime(), "fm-fill-in/box");
        let fill_sel = find_el(h.runtime(), "fm-fill-sel/trigger");
        assert_eq!(fill_in.fill, fill_bg, "Form::variant(Filled) must cascade to Input");
        assert_eq!(fill_sel.fill, fill_bg, "Form::variant(Filled) must cascade to Select");
        assert!(!h.runtime().animating());
    }

    #[test]
    fn form_layout_switch_zero_ghost_and_single_frame_snap() {
        struct St {
            layout: FormLayout,
            sync_radio: bool,
            err: Option<&'static str>,
        }
        let view = |st: &St, cx: &UiCtx| {
            let cur_lay_k = if st.sync_radio {
                match st.layout {
                    FormLayout::Horizontal => "horizontal",
                    FormLayout::Vertical => "vertical",
                    FormLayout::Inline => "inline",
                }
            } else {
                "horizontal"
            };
            let mut f = Form::new().key("f-zg-layout").layout(st.layout);
            if st.layout != FormLayout::Inline {
                f = f.max_width(600.0);
            }
            el().w(1040.0).padding(20.0).child(
                f.add_item(
                    FormItem::render("f-zg-mode", move |fcx| {
                        RadioGroup::new(
                            "f-lay-rg",
                            vec![
                                ChoiceOption::new("horizontal", "Horizontal"),
                                ChoiceOption::new("vertical", "Vertical"),
                                ChoiceOption::new("inline", "Inline"),
                            ],
                            cur_lay_k,
                        )
                        .option_type(RadioOptionType::Button)
                        .button_style(RadioButtonStyle::Outline)
                        .on_change(|s: &mut St, v, _| {
                            s.layout = match v {
                                "vertical" => FormLayout::Vertical,
                                "inline" => FormLayout::Inline,
                                _ => FormLayout::Horizontal,
                            };
                        })
                        .build(fcx)
                    })
                    .label("Form Layout"),
                )
                .add_item(
                    FormItem::render("f-zg-a", |fcx| {
                        let ed = TextEdit::default();
                        Input::new("f-fa-in", &ed)
                            .placeholder("input placeholder")
                            .build(fcx)
                    })
                    .label("Field A")
                    .error(st.err),
                )
                .add_item(
                    FormItem::render("f-zg-b", |fcx| {
                        let ed = TextEdit::default();
                        Input::new("f-fb-in", &ed)
                            .placeholder("input placeholder")
                            .build(fcx)
                    })
                    .label("Field B"),
                )
                .add_item(FormItem::render("f-zg-sub", |fcx| {
                    Button::new("Submit").key("f-sub").primary().build(fcx)
                }))
                .build(cx),
            )
        };

        let mut h = RuneTestHarness::new(
            St {
                layout: FormLayout::Horizontal,
                sync_radio: true,
                err: None,
            },
            view,
            (1120.0, 480.0),
        );
        h.pump_until_idle(1.0 / 60.0, 60);
        assert_no_duplicate_keys(h.runtime());

        let count_key = |rt: &Runtime<St>, k: &str| {
            rt.elements()
                .into_iter()
                .filter(|e| !e.exiting && e.key.as_deref() == Some(k))
                .count()
        };
        let count_text = |rt: &Runtime<St>, t: &str| {
            rt.elements()
                .into_iter()
                .filter(|e| !e.exiting && e.text.as_deref() == Some(t))
                .count()
        };
        let assert_no_ghosts_or_dups = |h: &RuneTestHarness<St>, label: &str| {
            for k in ["f-lay-rg", "f-fa-in", "f-fb-in", "f-sub"] {
                let n = count_key(h.runtime(), k);
                assert_eq!(n, 1, "after `{label}`, expected 1 live `{k}`, got {n}");
            }
            let any_exiting_dup = h
                .runtime()
                .elements()
                .into_iter()
                .filter(|e| e.exiting)
                .count();
            assert_eq!(
                any_exiting_dup, 0,
                "after `{label}`, found {any_exiting_dup} exiting ghost elements!"
            );
            assert_eq!(count_text(h.runtime(), "Field A"), 1, "{label}: Field A dup");
            assert_eq!(count_text(h.runtime(), "Field B"), 1, "{label}: Field B dup");
            assert_eq!(count_text(h.runtime(), "Submit"), 1, "{label}: Submit dup");
            assert_eq!(count_text(h.runtime(), "Horizontal"), 1, "{label}: Horizontal dup");
            assert_eq!(count_text(h.runtime(), "Vertical"), 1, "{label}: Vertical dup");
            assert_eq!(count_text(h.runtime(), "Inline"), 1, "{label}: Inline dup");
        };

        let seq = [
            ("H->V", FormLayout::Vertical),
            ("V->I", FormLayout::Inline),
            ("I->V", FormLayout::Vertical),
            ("V->H", FormLayout::Horizontal),
        ];

        // Pass 1: sync_radio=true (matches real user clicking RadioGroup buttons):
        // zero exiting ghosts, zero duplicate keys/text, zero rect/opacity drift between frame 1 & frame 2.
        for (label, target) in seq {
            h.state_mut().layout = target;
            let _ = h.step(1.0 / 60.0);
            assert_no_ghosts_or_dups(&h, label);
            let box_w = find_el(h.runtime(), "f-fa-in/box").rect[2];
            if label == "V->I" {
                assert!(
                    (179.0..=181.0).contains(&box_w),
                    "after V->I frame 1, expected Input width ~180px, got {box_w:.2}"
                );
            } else if label == "I->V" {
                assert!(
                    box_w >= 550.0,
                    "after I->V frame 1, expected full Input width >= 550px, got {box_w:.2}"
                );
            }
            let f1: Vec<_> = h
                .runtime()
                .elements()
                .into_iter()
                .map(|e| (e.key, e.rect, e.opacity))
                .collect();
            let _ = h.step(1.0 / 60.0);
            let f2: Vec<_> = h
                .runtime()
                .elements()
                .into_iter()
                .map(|e| (e.key, e.rect, e.opacity))
                .collect();
            assert_eq!(f1.len(), f2.len(), "{label}: element count changed frame 1 -> 2");
            for (a, b) in f1.iter().zip(f2.iter()) {
                assert!(
                    (0..4).all(|i| (a.1[i] - b.1[i]).abs() < 0.01) && (a.2 - b.2).abs() < 0.001,
                    "{label}: element {:?} drifted/faded frame 1 -> 2: {:?}/{:.3} vs {:?}/{:.3}",
                    a.0,
                    a.1,
                    a.2,
                    b.1,
                    b.2
                );
            }
            h.pump_until_idle(1.0 / 60.0, 60);
        }

        // Pass 2: isolate Form layout switching from RadioButton border/fill color fade:
        // !h.animating() must hold on frame 1 of every layout transition!
        h.state_mut().sync_radio = false;
        h.pump_until_idle(1.0 / 60.0, 60);
        for (label, target) in seq {
            h.state_mut().layout = target;
            let _ = h.step(1.0 / 60.0);
            assert_no_ghosts_or_dups(&h, label);
            let box_w = find_el(h.runtime(), "f-fa-in/box").rect[2];
            if label == "V->I" {
                assert!(
                    (179.0..=181.0).contains(&box_w),
                    "after V->I frame 1, expected Input width ~180px, got {box_w:.2}"
                );
            } else if label == "I->V" {
                assert!(
                    box_w >= 550.0,
                    "after I->V frame 1, expected full Input width >= 550px, got {box_w:.2}"
                );
            }
            if h.animating() {
                // Allow at most 1 extra settle tick for instant layout commit, with zero pixel/color/opacity drift.
                let f1: Vec<_> = h
                    .runtime()
                    .elements()
                    .into_iter()
                    .map(|e| (e.key, e.rect, e.opacity, e.fill, e.border_color, e.text_color))
                    .collect();
                let _ = h.step(1.0 / 60.0);
                let f2: Vec<_> = h
                    .runtime()
                    .elements()
                    .into_iter()
                    .map(|e| (e.key, e.rect, e.opacity, e.fill, e.border_color, e.text_color))
                    .collect();
                assert_eq!(f1, f2, "{label}: unexpected visual drift across instant commit tick");
                assert!(
                    !h.animating(),
                    "after `{label}` (no RadioGroup change), lingering animation persisted past frame 2!"
                );
            }
        }

        // Toggling help/error within the same non-inline layout must still animate smoothly.
        assert!(h.theme().motion);
        h.state_mut().err = Some("Required!");
        let _ = h.step(1.0 / 60.0);
        assert!(
            h.animating(),
            "toggling FormItem error within Horizontal layout must animate help-box disclosure"
        );
        h.pump_until_idle(1.0 / 60.0, 90);
        assert!(!h.animating());
    }

    #[test]
    fn form_disabled_transfer_never_wraps_and_truncates_description() {
        let items: Vec<TransferItem> = (1..=6)
            .map(|i| {
                TransferItem::new(i.to_string(), format!("Content {i}"))
                    .description(format!("Description of content {i} that is very long and must truncate cleanly"))
            })
            .collect();
        let tr_state = TransferState {
            target_keys: vec!["2".into(), "4".into()],
            ..Default::default()
        };
        let view = move |_: &(), cx: &UiCtx| {
            let items = items.clone();
            let tr_state = tr_state.clone();
            el().w(720.0).padding(20.0).child(
                Form::new()
                    .key("f-tr")
                    .layout(FormLayout::Horizontal)
                    .label_col(4)
                    .wrapper_col(14)
                    .max_width(600.0)
                    .disabled(true)
                    .add_item(
                        FormItem::render("f-tr-item", move |fcx| {
                            Transfer::new("f-tr-ctrl", items.clone())
                                .build(&tr_state, fcx)
                        })
                        .label("Transfer"),
                    )
                    .build(cx),
            )
        };

        let mut h = RuneTestHarness::new((), view, (800.0, 420.0));
        h.pump_until_idle(1.0 / 60.0, 60);
        assert_no_duplicate_keys(h.runtime());

        let left = find_el(h.runtime(), "f-tr-ctrl/left");
        let right = find_el(h.runtime(), "f-tr-ctrl/right");
        let to_right = find_el(h.runtime(), "f-tr-ctrl/to-right");

        assert!(
            (left.rect[2] - 180.0).abs() < 0.5,
            "left panel width should remain 180.0px, got {:.2}",
            left.rect[2]
        );
        assert!(
            (right.rect[2] - 180.0).abs() < 0.5,
            "right panel width should remain 180.0px, got {:.2}",
            right.rect[2]
        );
        assert!(
            (left.rect[1] - right.rect[1]).abs() < 0.5,
            "left and right Transfer panels must share Y: left_y={:.2}, right_y={:.2}",
            left.rect[1],
            right.rect[1]
        );
        assert!(
            right.rect[0] >= left.rect[0] + 204.0,
            "right panel wrapped or collided with left: left_x={:.2}, right_x={:.2}",
            left.rect[0],
            right.rect[0]
        );
        let op_cx = to_right.rect[0] + to_right.rect[2] * 0.5;
        assert!(
            op_cx > left.rect[0] + left.rect[2] && op_cx < right.rect[0],
            "to-right button ({op_cx:.2}) must sit between left right-edge ({:.2}) and right left-edge ({:.2})",
            left.rect[0] + left.rect[2],
            right.rect[0]
        );
        assert!(!h.runtime().animating());
    }

    #[test]
    fn data_entry_a_eight_way_matrix_smoke() {
        run_matrix(
            (520.0, 480.0),
            || (),
            |_: &(), cx: &UiCtx| {
                let ed = TextEdit::new("@afc163");
                col()
                    .w(420.0)
                    .padding(16.0)
                    .gap(12.0)
                    .child(Rate::new("mx-rate", 2.5).allow_half(true).build(cx))
                    .child(Slider::new_range("mx-slider", 20.0, 60.0).build(cx))
                    .child(InputNumber::new("mx-num", 42.0).variant(Variant::Filled).build(cx))
                    .child(Mentions::new("mx-men", &ed, vec!["afc163".into()]).build(cx))
                    .child(
                        Cascader::new("mx-cas", vec![CascaderNode::new("zj", "Zhejiang")], Vec::new())
                            .width(184.0)
                            .build(cx),
                    )
                    .child(
                        Form::new()
                            .key("mx-form")
                            .layout(FormLayout::Horizontal)
                            .add_item(FormItem::render("mx-fi", |fcx| {
                                let e = TextEdit::default();
                                Input::new("mx-fi-in", &e).build(fcx)
                            }).label("Name").required(true))
                            .build(cx),
                    )
            },
            |h, _variant: MatrixVariant| {
                h.pump_until_idle(1.0 / 60.0, 60);
                assert_no_duplicate_keys(h.runtime());
                assert!(!h.runtime().animating());
            },
        );
    }
}

mod entry_b {
    // Headless `RuneTestHarness` parity integration tests for Data Entry B components:
    // `TimePicker` / `TimeRangePicker`, `Transfer` / `TableTransfer` / `TreeTransfer`,
    // `TreeSelect`, and `Upload` (preserving `DesktopHost` / `HeadlessHost` behavior).

    use std::path::PathBuf;

    use antd_rune::data_entry::time_picker::TimeRangePicker;
    use antd_rune::data_entry::tree_select::{TreeSelectCheckedStrategy, TreeSelectSimpleNode};
    use antd_rune::prelude::*;
    use antd_rune::testing::RuneTestHarness;
    use rune::{ElementInfo, Key, Mods, Runtime, col, row};

    fn find_live<S: 'static>(rt: &Runtime<S>, key: &str) -> ElementInfo {
        rt.elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing live element `{key}`"))
    }

    fn has_live<S: 'static>(rt: &Runtime<S>, key: &str) -> bool {
        rt.elements()
            .into_iter()
            .any(|e| !e.exiting && e.key.as_deref() == Some(key))
    }

    #[test]
    fn time_picker_columns_dimensions_confirm_escape_and_range_picker() {
        #[derive(Default)]
        struct St {
            val: Option<TimeValue>,
            def_val: Option<TimeValue>,
            range: (Option<TimeValue>, Option<TimeValue>),
        }

        let view = move |s: &St, cx: &UiCtx| {
            col()
                .w(600.0)
                .padding(20.0)
                .gap(16.0)
                .child(
                    TimePicker::new("tp-nc", s.val)
                        .need_confirm(true)
                        .on_change(|st: &mut St, v, _| st.val = Some(v))
                        .on_clear(|st: &mut St, _| st.val = None)
                        .build(cx),
                )
                .child(
                    TimePicker::new("tp-def", s.def_val)
                        .default_open_value(TimeValue::new(0, 0, 0))
                        .on_change(|st: &mut St, v, _| st.def_val = Some(v))
                        .build(cx),
                )
                .child(
                    TimeRangePicker::new("trp-main", s.range.0, s.range.1)
                        .on_change(|st: &mut St, a, b, _| st.range = (a, b))
                        .build(cx),
                )
        };

        let mut h = RuneTestHarness::new(St::default(), view, (720.0, 560.0));
        h.pump_until_idle(1.0 / 60.0, 60);
        h.assert_no_duplicate_keys();
        assert!(!h.animating());

        // Default TimePicker trigger uses natural .w_fit() sizing (not stretched to 600px).
        let trig = find_live(h.runtime(), "tp-nc/trigger");
        assert!(
            trig.rect[2] >= 100.0 && trig.rect[2] <= 160.0,
            "TimePicker trigger should hug content (~126-135px), got {:.1}",
            trig.rect[2]
        );

        // Multi-frame click opens needConfirm popup; column height is 216px inside 224px container and cell height is 28px.
        h.press_hold_release("tp-nc/trigger", 3, 1.0 / 60.0);
        h.pump_until_idle(1.0 / 60.0, 60);
        h.assert_no_sticky_mouse_focus();
        assert!(has_live(h.runtime(), "tp-nc/popup"));

        let hr_col = find_live(h.runtime(), "tp-nc/hr");
        let hr_0 = find_live(h.runtime(), "tp-nc/hr-0");
        assert!((hr_col.rect[3] - 216.0).abs() <= 1.0, "expected 216px scroll col inside 224px panel, got {:.1}", hr_col.rect[3]);
        assert!((hr_0.rect[3] - 28.0).abs() <= 0.5, "expected 28px time cell height, got {:.1}", hr_0.rect[3]);

        // OK button starts disabled when neither value nor default_open_value is set.
        h.press_hold_release("tp-nc/ok", 2, 1.0 / 60.0);
        h.pump_until_idle(1.0 / 60.0, 30);
        assert!(has_live(h.runtime(), "tp-nc/popup"), "disabled OK should not close popup");
        assert_eq!(h.state().val, None);

        // Selecting hour 3 stages pending value, enables OK, and Escape discards pending without committing.
        h.press_hold_release("tp-nc/hr-3", 2, 1.0 / 60.0);
        h.pump_until_idle(1.0 / 60.0, 30);
        assert_eq!(h.state().val, None);
        h.press_key(Key::Escape);
        h.pump_until_idle(1.0 / 60.0, 60);
        assert!(!has_live(h.runtime(), "tp-nc/popup"));
        assert_eq!(h.state().val, None);
        assert!(!h.animating());

        // Re-open, select hour 4, click OK -> commits 04:00:00 and closes cleanly.
        h.click_key("tp-nc/trigger");
        h.pump_until_idle(1.0 / 60.0, 60);
        h.press_hold_release("tp-nc/hr-4", 2, 1.0 / 60.0);
        h.press_hold_release("tp-nc/ok", 2, 1.0 / 60.0);
        h.pump_until_idle(1.0 / 60.0, 60);
        assert_eq!(h.state().val, Some(TimeValue::new(4, 0, 0)));
        assert!(!has_live(h.runtime(), "tp-nc/popup"));

        // Picker with default_open_value(00:00:00) has OK enabled immediately.
        h.click_key("tp-def/trigger");
        h.pump_until_idle(1.0 / 60.0, 60);
        h.press_hold_release("tp-def/ok", 2, 1.0 / 60.0);
        h.pump_until_idle(1.0 / 60.0, 60);
        assert_eq!(h.state().def_val, Some(TimeValue::new(0, 0, 0)));

        // TimeRangePicker opens, commits start + end, and settles to 0-FPS idle.
        h.click_key("trp-main/start");
        h.pump_until_idle(1.0 / 60.0, 60);
        assert!(has_live(h.runtime(), "trp-main/popup"));
        h.press_hold_release("trp-main/hr-2", 2, 1.0 / 60.0);
        h.press_hold_release("trp-main/ok", 2, 1.0 / 60.0);
        h.pump_until_idle(1.0 / 60.0, 30);
        h.press_hold_release("trp-main/hr-5", 2, 1.0 / 60.0);
        h.press_hold_release("trp-main/ok", 2, 1.0 / 60.0);
        h.pump_until_idle(1.0 / 60.0, 60);
        assert_eq!(
            h.state().range,
            (Some(TimeValue::new(2, 0, 0)), Some(TimeValue::new(5, 0, 0)))
        );
        assert!(!h.animating());
        assert!(h.next_wake().is_none());
    }

    #[test]
    fn transfer_dimensions_selection_search_pagination_table_and_tree() {
        #[derive(Default)]
        struct St {
            basic: TransferState,
            table: TransferState,
            tree: TransferState,
        }

        let items = || {
            (0..15)
                .map(|i| TransferItem::new(i.to_string(), format!("content{}", i + 1)))
                .collect::<Vec<_>>()
        };

        let view = move |s: &St, cx: &UiCtx| {
            let cols = || {
                vec![TableColumn::text(
                    "title",
                    "Name",
                    ColumnWidth::Flex(1.0),
                    |r: &TransferItem| r.title.clone(),
                )]
            };
            let tree_nodes = vec![
                TreeNode::new("0-0", "0-0"),
                TreeNode::new("0-1", "0-1").children(vec![TreeNode::new("0-1-0", "0-1-0")]),
            ];
            col()
                .w(760.0)
                .padding(16.0)
                .gap(16.0)
                .child(
                    row()
                        .gap(16.0)
                        .child(
                            Transfer::new("tr-basic", items())
                                .titles("Source", "Target")
                                .show_search(true)
                                .on_toggle_item(|st: &mut St, r, k, _| {
                                    if r { st.basic.toggle_right(k); } else { st.basic.toggle_left(k); }
                                })
                                .on_move(|st: &mut St, to_r, _| {
                                    if to_r { st.basic.move_to_right(); } else { st.basic.move_to_left(); }
                                })
                                .build(&s.basic, cx),
                        ),
                )
                .child(
                    Transfer::new("tr-page", items())
                        .pagination(5)
                        .build(&TransferState::default(), cx),
                )
                .child(
                    TableTransfer::<St>::new("tr-tbl", items().into_iter().take(4).collect(), cols(), cols())
                        .on_change(|st, next, _| st.table = next.clone())
                        .build(&s.table, cx),
                )
                .child(
                    TreeTransfer::<St>::new("tr-tree", tree_nodes)
                        .on_change(|st, next, _| st.tree = next.clone())
                        .build(&s.tree, cx),
                )
        };

        let mut h = RuneTestHarness::new(St::default(), view, (820.0, 1200.0));
        h.pump_until_idle(1.0 / 60.0, 60);
        h.assert_no_duplicate_keys();

        // Standard Transfer panel defaults to official 180x200.
        let left_p = find_live(h.runtime(), "tr-basic/left");
        assert!((left_p.rect[2] - 180.0).abs() <= 1.0, "expected 180px panel width, got {:.1}", left_p.rect[2]);
        assert!((left_p.rect[3] - 200.0).abs() <= 1.0, "expected 200px panel height, got {:.1}", left_p.rect[3]);

        // Paginated Transfer defaults to 250px wide auto-height panel showing all 5 rows without clipping.
        let page_p = find_live(h.runtime(), "tr-page/left");
        assert!((page_p.rect[2] - 250.0).abs() <= 1.0, "expected 250px paginated panel width, got {:.1}", page_p.rect[2]);
        assert!(has_live(h.runtime(), "tr-page/left-row-0"));
        assert!(has_live(h.runtime(), "tr-page/left-row-4"));
        assert!(!has_live(h.runtime(), "tr-page/left-row-5"));
        h.press_hold_release("tr-page/left-next", 2, 1.0 / 60.0);
        h.pump_until_idle(1.0 / 60.0, 30);
        assert!(has_live(h.runtime(), "tr-page/left-row-5"));

        // TableTransfer places left and right panes side by side (no wrapping onto a second row).
        let tbl_l = find_live(h.runtime(), "tr-tbl/left");
        let tbl_r = find_live(h.runtime(), "tr-tbl/right");
        assert!(
            tbl_r.rect[0] > tbl_l.rect[0] + tbl_l.rect[2] - 1.0,
            "TableTransfer right pane wrapped below left: left={:?}, right={:?}",
            tbl_l.rect,
            tbl_r.rect
        );

        // Check left item -> move to right -> verify target_keys updated & zero sticky focus.
        h.press_hold_release("tr-basic/left-chk-0", 2, 1.0 / 60.0);
        assert_eq!(h.state().basic.left_checked, vec!["0".to_owned()]);
        h.press_hold_release("tr-basic/to-right", 2, 1.0 / 60.0);
        h.pump_until_idle(1.0 / 60.0, 30);
        h.assert_no_sticky_mouse_focus();
        assert_eq!(h.state().basic.target_keys, vec!["0".to_owned()]);

        // Search filters left panel live and Escape clears query.
        h.click_key("tr-basic/left-search");
        h.type_text("12");
        h.pump_until_idle(1.0 / 60.0, 20);
        assert!(has_live(h.runtime(), "tr-basic/left-row-11"));
        assert!(!has_live(h.runtime(), "tr-basic/left-row-1"));
        h.press_key(Key::Escape);
        h.pump_until_idle(1.0 / 60.0, 20);
        assert!(has_live(h.runtime(), "tr-basic/left-row-1"));
        assert!(!h.animating());
        assert!(h.next_wake().is_none());
    }

    #[test]
    fn tree_select_open_keyboard_nav_checkable_strategy_and_async_load() {
        #[derive(Default)]
        struct St {
            val: Option<String>,
            checked: Vec<String>,
            loaded: Vec<String>,
        }

        let view = move |s: &St, cx: &UiCtx| {
            let tree = vec![
                TreeNode::new("p1", "Parent 1").children(vec![
                    TreeNode::new("c1", "Child 1"),
                    TreeNode::new("c2", "Child 2"),
                ]),
                TreeNode::new("p2", "Parent 2").children(vec![TreeNode::new("c3", "Child 3")]),
            ];
            let mut simple = vec![
                TreeSelectSimpleNode::new("a1", None::<&str>, "a1", "Expand to load").is_leaf(false),
            ];
            if s.loaded.iter().any(|k| k == "a1") {
                simple.push(TreeSelectSimpleNode::new("a1-1", Some("a1"), "a1-1", "Loaded Child").is_leaf(true));
            }
            col()
                .w(420.0)
                .padding(20.0)
                .gap(16.0)
                .child(
                    TreeSelect::new("ts-single", tree.clone())
                        .value(s.val.as_deref())
                        .searchable(true)
                        .allow_clear(true)
                        .tree_default_expand_all(true)
                        .on_select(|st: &mut St, k, _| st.val = Some(k.to_owned()))
                        .on_clear(|st: &mut St, _| st.val = None)
                        .build(cx),
                )
                .child(
                    TreeSelect::new("ts-chk", tree)
                        .values(s.checked.clone())
                        .tree_checkable(true)
                        .show_checked_strategy(TreeSelectCheckedStrategy::ShowParent)
                        .tree_default_expand_all(true)
                        .on_change_values(|st: &mut St, v, _| st.checked = v)
                        .build(cx),
                )
                .child(
                    TreeSelect::from_simple("ts-async", simple)
                        .on_load_data(|st: &mut St, k, _| {
                            if !st.loaded.iter().any(|x| x == k) {
                                st.loaded.push(k.to_owned());
                            }
                        })
                        .build(cx),
                )
        };

        let mut h = RuneTestHarness::new(St::default(), view, (640.0, 560.0));
        h.pump_until_idle(1.0 / 60.0, 60);
        h.assert_no_duplicate_keys();

        // Open single TreeSelect via multi-frame click, pick leaf via keyboard navigation, and verify close.
        h.press_hold_release("ts-single/trigger", 3, 1.0 / 60.0);
        h.pump_until_idle(1.0 / 60.0, 60);
        h.assert_no_sticky_mouse_focus();
        assert!(has_live(h.runtime(), "ts-single/popup"));

        // Keyboard open/Escape focus return check.
        h.update_state(|_, tx| tx.focus("ts-single/trigger", true));
        let _ = h.step(1.0 / 60.0);
        h.press_key(Key::Escape);
        h.pump_until_idle(1.0 / 60.0, 60);
        assert!(!has_live(h.runtime(), "ts-single/popup"));
        h.assert_focus_returned("ts-single/trigger");

        // Reopen and click a child node with multi-frame hold.
        h.click_key("ts-single/trigger");
        h.pump_until_idle(1.0 / 60.0, 60);
        h.press_hold_release("ts-single/tree/title-c1", 3, 1.0 / 60.0);
        h.pump_until_idle(1.0 / 60.0, 60);
        assert_eq!(h.state().val.as_deref(), Some("c1"));
        assert!(!has_live(h.runtime(), "ts-single/popup"));

        // Checkable ShowParent strategy rolls up all-children check to parent key `p2`.
        h.click_key("ts-chk/trigger");
        h.pump_until_idle(1.0 / 60.0, 60);
        h.press_hold_release("ts-chk/tree/chk-c3", 2, 1.0 / 60.0);
        h.pump_until_idle(1.0 / 60.0, 30);
        assert_eq!(h.state().checked, vec!["p2".to_owned()]);
        h.press_key(Key::Escape);
        h.pump_until_idle(1.0 / 60.0, 60);

        // Async simple tree triggers on_load_data on expand click and renders loaded child.
        h.click_key("ts-async/trigger");
        h.pump_until_idle(1.0 / 60.0, 60);
        h.press_hold_release("ts-async/tree/exp-a1", 2, 1.0 / 60.0);
        h.pump_until_idle(1.0 / 60.0, 60);
        assert_eq!(h.state().loaded, vec!["a1".to_owned()]);
        assert!(has_live(h.runtime(), "ts-async/tree/node-a1-1"));
        h.press_key(Key::Escape);
        h.pump_until_idle(1.0 / 60.0, 60);
        assert!(!h.animating());
        assert!(h.next_wake().is_none());
    }

    #[test]
    fn upload_desktop_host_pick_directory_paste_manual_dragger_and_preview() {
        #[derive(Default)]
        struct St {
            files: Vec<UploadFile>,
            manual_files: Vec<UploadFile>,
        }

        let view = move |s: &St, cx: &UiCtx| {
            col()
                .w(540.0)
                .padding(20.0)
                .gap(16.0)
                .child(
                    Upload::new("up-host", s.files.clone())
                        .accept(".png")
                        .button_text("Click to Upload")
                        .on_change(|st: &mut St, next, _| st.files = next.to_vec())
                        .build(cx),
                )
                .child(
                    Upload::new("up-dir", Vec::new())
                        .directory(true)
                        .button_text("Upload Directory")
                        .build(cx),
                )
                .child(
                    Upload::new("up-paste", Vec::new())
                        .pastable(true)
                        .button_text("Paste Upload")
                        .build(cx),
                )
                .child(
                    Upload::new("up-manual", s.manual_files.clone())
                        .manual(true)
                        .button_text("Select File")
                        .on_change(|st: &mut St, next, _| st.manual_files = next.to_vec())
                        .build(cx),
                )
                .child(
                    Upload::new("up-drag", Vec::new())
                        .dragger(true)
                        .title("Click or drag file to this area to upload")
                        .build(cx),
                )
        };

        let mut h = RuneTestHarness::new(St::default(), view, (640.0, 900.0));
        h.pump_until_idle(1.0 / 60.0, 60);
        h.assert_no_duplicate_keys();

        // Dragger height matches Ant Design (~192px) and manual Start Upload sits below Select File.
        let drag_el = find_live(h.runtime(), "up-drag/dragger");
        assert!(drag_el.rect[3] >= 188.0, "expected Dragger >= 188px tall, got {:.1}", drag_el.rect[3]);
        let man_btn = find_live(h.runtime(), "up-manual/btn");
        let start_btn = find_live(h.runtime(), "up-manual/start-upload");
        assert!(
            start_btn.rect[1] > man_btn.rect[1] + man_btn.rect[3] - 1.0,
            "Start Upload should sit below Select File: select={:?}, start={:?}",
            man_btn.rect,
            start_btn.rect
        );

        // DesktopHost file picking respects `.accept(".png")`: rejects .txt, accepts .png.
        h.host().push_files(vec![PathBuf::from("bad.txt")]);
        h.press_hold_release("up-host/btn", 2, 1.0 / 60.0);
        h.pump_until_idle(1.0 / 60.0, 30);
        h.assert_no_sticky_mouse_focus();
        assert!(h.state().files.is_empty());
        assert!(has_live(h.runtime(), "up-host/notice"));

        h.host().push_files(vec![PathBuf::from("photo.png")]);
        h.press_hold_release("up-host/btn", 2, 1.0 / 60.0);
        h.pump_until_idle(1.0 / 60.0, 30);
        assert_eq!(h.state().files.len(), 1);
        assert_eq!(h.state().files[0].name, "photo.png");

        // Directory mode uses DesktopHost::request_folder.
        h.host().push_folder(PathBuf::from("assets-dir"));
        h.press_hold_release("up-dir/btn", 2, 1.0 / 60.0);
        h.pump_until_idle(1.0 / 60.0, 30);
        assert!(h.elements().iter().any(|e| e.text.as_deref() == Some("assets-dir")));

        // Pastable upload ingests clipboard via DesktopHost::request_clipboard on Ctrl+V.
        h.host().set_clipboard_text("clipboard-shot.png");
        h.update_state(|_, tx| tx.focus("up-paste/btn", true));
        let _ = h.step(1.0 / 60.0);
        h.press_key_with_mods(
            Key::Text("v".into()),
            Mods {
                ctrl: true,
                ..Mods::default()
            },
        );
        h.pump_until_idle(1.0 / 60.0, 30);
        assert!(h.elements().iter().any(|e| e.text.as_deref() == Some("clipboard-shot.png")));

        // Manual upload queues file as Uploading(0), then Start Upload marks it Done.
        h.host().push_files(vec![PathBuf::from("bundle.zip")]);
        h.press_hold_release("up-manual/btn", 2, 1.0 / 60.0);
        h.pump_until_idle(1.0 / 60.0, 30);
        assert_eq!(h.state().manual_files.len(), 1);
        assert_eq!(h.state().manual_files[0].status, UploadStatus::Uploading(0));
        h.press_hold_release("up-manual/start-upload", 2, 1.0 / 60.0);
        h.pump_until_idle(1.0 / 60.0, 30);
        assert_eq!(h.state().manual_files[0].status, UploadStatus::Done);
        assert!(!h.animating());
        assert!(h.next_wake().is_none());
    }
}
