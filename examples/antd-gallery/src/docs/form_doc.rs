//! Dedicated 1:1 Official Ant Design v6 documentation for `Form`.

use antd_rune::prelude::*;
use rune::{El, TextEdit, col, el, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::docs::{mutate_doc, read_doc};
use crate::state::GalleryState;

#[derive(Clone)]
struct FormDocLocal {
    layout: FormLayout,
    req_mark: RequiredMark,
    fb_status: ValidateStatus,
    form_disabled: bool,
    variant: Variant,
    size: ComponentSize,
    basic_model: FormModel,
    basic_submitted: String,
    hooks_model: FormModel,
    warning_model: FormModel,
    watch_model: FormModel,
    trigger_model: FormModel,
    path_model: FormModel,
    list_state: FormListState<String>,
    drag_list_state: FormListState<String>,
    complex_list_state: FormListState<(String, String)>,
    pub(super) nest_model: FormModel,
    pub(super) custom_price: f64,
    pub(super) custom_currency: String,
    pub(super) global_model: FormModel,
    pub(super) context_users: Vec<String>,
    pub(super) context_modal_open: bool,
    pub(super) inline_login_model: FormModel,
    pub(super) login_model: FormModel,
    pub(super) deps_model: FormModel,
    pub(super) adv_search_expand: bool,
    pub(super) in_modal_open: bool,
    pub(super) in_modal_result: String,
    pub(super) without_num: f64,
    pub(super) dyn_rule_required: bool,
    pub(super) dyn_rule_model: FormModel,
    pub(super) scroll_model: FormModel,
    pub(super) normalize_model: FormModel,
}

impl Default for FormDocLocal {
    fn default() -> Self {
        let basic_model = FormModel::new()
            .with_initial_text("username", "")
            .with_initial_text("password", "")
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
            );

        let hooks_model = FormModel::new()
            .with_field("note", FormFieldSpec::new().label("Note").rule(FormRule::required()));

        let warning_model = FormModel::new()
            .with_field(
                "url",
                FormFieldSpec::new()
                    .label("URL")
                    .rule(FormRule::url().warning_only(true))
                    .rule(FormRule::min_len(6).warning_only(true)),
            );

        let watch_model = FormModel::new()
            .with_initial_text("name", "Ant Design Rune")
            .with_initial_text("age", "6");

        let trigger_model = FormModel::new()
            .with_field(
                "field_a",
                FormFieldSpec::new()
                    .label("OnBlur Field")
                    .validate_trigger(vec![ValidateTrigger::OnBlur])
                    .rule(FormRule::min_len(3)),
            )
            .with_field(
                "field_b",
                FormFieldSpec::new()
                    .label("OnChange Field")
                    .validate_trigger(vec![ValidateTrigger::OnChange])
                    .rule(FormRule::required()),
            );

        let path_model = FormModel::new()
            .with_initial_text("user.name.first", "Alice")
            .with_initial_text("user.name.last", "Wang");

        let nest_model = FormModel::new()
            .with_messages(
                ValidateMessages::default()
                    .required("${label} is required!")
                    .email("${label} is not a valid email!"),
            )
            .with_field("name", FormFieldSpec::new().label("Name").rule(FormRule::required()))
            .with_field("email", FormFieldSpec::new().label("Email").rule(FormRule::email()));

        let global_model = FormModel::new().with_initial_text("username", "ant-rune");

        let inline_login_model = FormModel::new()
            .with_field("username", FormFieldSpec::new().label("Username").rule(FormRule::required()))
            .with_field("password", FormFieldSpec::new().label("Password").rule(FormRule::required()));

        let login_model = inline_login_model.clone();

        let deps_model = FormModel::new()
            .with_field("email", FormFieldSpec::new().label("E-mail").rule(FormRule::required()).rule(FormRule::email()))
            .with_field("password", FormFieldSpec::new().label("Password").rule(FormRule::required()))
            .with_field(
                "confirm",
                FormFieldSpec::new()
                    .label("Confirm Password")
                    .dependencies(vec!["password".into()])
                    .rule(FormRule::required())
                    .rule(FormRule::validator(|m, val| {
                        let pwd = m.get_text("password");
                        if val.as_str() == pwd {
                            Ok(())
                        } else {
                            Err("The new password that you entered do not match!".into())
                        }
                    })),
            );

        let scroll_model = FormModel::new()
            .with_initial_text("f1", "Filled")
            .with_field("f1", FormFieldSpec::new().label("Top Field").rule(FormRule::required()))
            .with_field("f2", FormFieldSpec::new().label("Target Error Field").rule(FormRule::required()));

        let normalize_model = FormModel::new()
            .with_initial_text("code", "ANTD")
            .with_field(
                "code",
                FormFieldSpec::new().normalize(|v| FormValue::Text(v.as_str().trim().to_ascii_uppercase())),
            );

        Self {
            layout: FormLayout::Horizontal,
            req_mark: RequiredMark::Optional,
            fb_status: ValidateStatus::Success,
            form_disabled: true,
            variant: Variant::Outlined,
            size: ComponentSize::Middle,
            basic_model,
            basic_submitted: String::new(),
            hooks_model,
            warning_model,
            watch_model,
            trigger_model,
            path_model,
            list_state: FormListState::new(["Passenger A".to_owned(), "Passenger B".to_owned()]),
            drag_list_state: FormListState::new([
                "First Field".to_owned(),
                "Second Field".to_owned(),
                "Third Field".to_owned(),
            ]),
            complex_list_state: FormListState::new([
                ("Hangzhou".to_owned(), "240".to_owned()),
                ("Shanghai".to_owned(), "320".to_owned()),
            ]),
            nest_model,
            custom_price: 100.0,
            custom_currency: "RMB".into(),
            global_model,
            context_users: vec!["Ada".into(), "Linus".into()],
            context_modal_open: false,
            inline_login_model,
            login_model,
            deps_model,
            adv_search_expand: false,
            in_modal_open: false,
            in_modal_result: "None".into(),
            without_num: 11.0,
            dyn_rule_required: true,
            dyn_rule_model: FormModel::new(),
            scroll_model,
            normalize_model,
        }
    }
}

fn build_bound_in(
    input_key: &'static str,
    field: &'static str,
    placeholder: &str,
    model: &FormModel,
    pick: fn(&mut FormDocLocal) -> &mut FormModel,
    cx: &UiCtx,
) -> El {
    let seed = TextEdit::new(model.get_text(field));
    Input::new(input_key, &seed)
        .placeholder(placeholder)
        .on_change(move |st: &mut GalleryState, _| {
            let txt = read_uncontrolled_input(&st.store, "doc/form", input_key);
            mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                pick(l).on_value_change(field, FormValue::Text(txt), &AntLocale::en_us());
            });
        })
        .build(cx)
}

pub fn doc_form(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let loc = read_doc::<FormDocLocal>(cx, "form");
    let empty_ed = TextEdit::default();

    // 1. form-layout
    let cur_lay_k = match loc.layout { FormLayout::Vertical => "vertical", FormLayout::Inline => "inline", FormLayout::Horizontal => "horizontal" };
    let d_layout = Form::new()
        .key("f-doc-layout").layout(loc.layout).label_width(96.0).max_width(600.0)
        .add_item(
            FormItem::render("f-doc-lay-sel", move |fcx| {
                RadioGroup::new("f-doc-lay-rg", vec![ChoiceOption::new("horizontal", "Horizontal"), ChoiceOption::new("vertical", "Vertical"), ChoiceOption::new("inline", "Inline")], cur_lay_k)
                    .option_type(RadioOptionType::Button)
                    .on_change(|st: &mut GalleryState, v, _| mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                        l.layout = match v { "vertical" => FormLayout::Vertical, "inline" => FormLayout::Inline, _ => FormLayout::Horizontal };
                    }))
                    .build(fcx)
            })
            .label("Form Layout"),
        )
        .add_item(FormItem::render("f-doc-fa", |fcx| { let ed = TextEdit::default(); Input::new("f-doc-fa-in", &ed).placeholder("input placeholder").build(fcx) }).label("Field A"))
        .add_item(FormItem::render("f-doc-fb-l", |fcx| { let ed = TextEdit::default(); Input::new("f-doc-fb-l-in", &ed).placeholder("input placeholder").build(fcx) }).label("Field B"))
        .item(row().pl(if loc.layout == FormLayout::Horizontal { 96.0 } else { 0.0 }).child(Button::new("Submit").primary().build(cx)))
        .build(cx);

    // 2. form-required-mark
    let cur_rm_k = match loc.req_mark { RequiredMark::Default => "default", RequiredMark::Optional => "optional", RequiredMark::Hidden => "hidden", RequiredMark::Customize => "customize" };
    let d_req_mark = Form::new()
        .key("f-doc-req").layout(FormLayout::Vertical).required_mark(loc.req_mark).max_width(600.0)
        .add_item(
            FormItem::render("f-rm-mode", move |fcx| {
                RadioGroup::new("f-rm-rg", vec![ChoiceOption::new("default", "Default"), ChoiceOption::new("optional", "Optional"), ChoiceOption::new("hidden", "Hidden"), ChoiceOption::new("customize", "Customize")], cur_rm_k)
                    .option_type(RadioOptionType::Button)
                    .on_change(|st: &mut GalleryState, v, _| mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                        l.req_mark = match v { "optional" => RequiredMark::Optional, "hidden" => RequiredMark::Hidden, "customize" => RequiredMark::Customize, _ => RequiredMark::Default };
                    }))
                    .build(fcx)
            })
            .label("Required Mark"),
        )
        .add_item(FormItem::render("f-rm-a", |fcx| { let ed = TextEdit::default(); Input::new("f-rm-a-in", &ed).placeholder("input placeholder").build(fcx) }).label("Field A").required(true).tooltip("This is a required field"))
        .add_item(FormItem::render("f-rm-b", |fcx| { let ed = TextEdit::default(); Input::new("f-rm-b-in", &ed).placeholder("input placeholder").build(fcx) }).label("Field B").required(false).tooltip("Tooltip with customize icon"))
        .item(row().child(Button::new("Submit").primary().build(cx)))
        .build(cx);

    // 3. Existing form-validation
    let d_validation = col().w_full().gap(10.0)
        .child(row().flex_wrap().gap(8.0).children([("Success", ValidateStatus::Success), ("Warning", ValidateStatus::Warning), ("Error", ValidateStatus::Error), ("Validating", ValidateStatus::Validating)].into_iter().map(|(lbl, st_val)| {
            Button::new(lbl).size(ComponentSize::Small).on_press(move |st: &mut GalleryState| mutate_doc::<FormDocLocal>(st, "form", "form", |l| l.fb_status = st_val)).build(cx)
        })))
        .child(FormItem::new("f-doc-fb", Input::new("f-doc-fb-in", &empty_ed).placeholder("Feedback preview").status(loc.fb_status).build(cx)).label("Validation").has_feedback(true).status(loc.fb_status).help("Animated disclosure alert feedback").build(cx));

    // 4. form-disabled (FieldScope cascade)
    let d_disabled = col()
        .w_full()
        .max_w(600.0)
        .gap(12.0)
        .child(
            Checkbox::new("f-doc-dis-chk", loc.form_disabled)
                .label("Form disabled")
                .on_change(|st: &mut GalleryState| {
                    mutate_doc::<FormDocLocal>(st, "form", "form", |l| l.form_disabled = !l.form_disabled);
                })
                .build(cx),
        )
        .child(
            Form::new()
                .key("f-doc-dis")
                .layout(FormLayout::Horizontal)
                .label_width(104.0)
                .disabled(loc.form_disabled)
                .add_item(FormItem::render("f-dis-chk", |fcx| Checkbox::new("f-dis-c", false).label("Checkbox").build(fcx)).label("Checkbox"))
                .add_item(FormItem::render("f-dis-rad", |fcx| {
                    RadioGroup::new("f-dis-r", vec![ChoiceOption::new("apple", "Apple"), ChoiceOption::new("pear", "Pear")], "").build(fcx)
                }).label("Radio"))
                .add_item(FormItem::render("f-dis-in", |fcx| {
                    let ed = TextEdit::default();
                    Input::new("f-dis-i", &ed).build(fcx)
                }).label("Input"))
                .add_item(FormItem::render("f-dis-sel", |fcx| {
                    Select::new("f-dis-se", vec![SelectOption::new("demo", "Demo")]).build(fcx)
                }).label("Select"))
                .add_item(FormItem::render("f-dis-cas", |fcx| {
                    Cascader::new("f-dis-ca", vec![CascaderNode::new("zhejiang", "Zhejiang")], Vec::new()).build(fcx)
                }).label("Cascader"))
                .add_item(FormItem::render("f-dis-num", |fcx| InputNumber::new_opt("f-dis-n", None).build(fcx)).label("InputNumber"))
                .add_item(FormItem::render("f-dis-sw", |fcx| Switch::new("f-dis-s", false).build(fcx)).label("Switch"))
                .build(cx),
        );

    // 5. Existing form-variant-size
    let d_var_sz = col()
        .w_full()
        .gap(10.0)
        .child(
            row()
                .flex_wrap()
                .gap(8.0)
                .children([
                    ("Outlined", Variant::Outlined),
                    ("Filled", Variant::Filled),
                    ("Borderless", Variant::Borderless),
                    ("Underlined", Variant::Underlined),
                ]
                .into_iter()
                .map(|(lbl, v)| {
                    Button::new(lbl)
                        .size(ComponentSize::Small)
                        .on_press(move |st: &mut GalleryState| {
                            mutate_doc::<FormDocLocal>(st, "form", "form", |l| l.variant = v);
                        })
                        .build(cx)
                })),
        )
        .child(
            Form::new()
                .key("f-doc-var")
                .size(loc.size)
                .add_item({
                    let cur_var = loc.variant;
                    FormItem::render("f-vs-in", move |fcx| {
                        let ed = TextEdit::default();
                        Input::new("f-vs-in-ctrl", &ed)
                            .variant(cur_var)
                            .placeholder("Cascaded size + variant")
                            .build(fcx)
                    })
                    .label("Field")
                })
                .build(cx),
        );

    // 6. form-basic
    let basic_u_seed = loc.basic_model.get_text("username").to_owned();
    let basic_p_seed = loc.basic_model.get_text("password").to_owned();
    let d_basic = col()
        .w_full()
        .max_w(600.0)
        .gap(8.0)
        .child(
            Form::new()
                .key("f-basic")
                .layout(FormLayout::Horizontal)
                .label_width(180.0)
                .add_item(
                    FormItem::render("f-b-u", move |fcx| {
                        let seed = TextEdit::new(basic_u_seed);
                        Input::new("f-b-u-in", &seed)
                            .on_change(|st: &mut GalleryState, _| {
                                let txt = read_uncontrolled_input(&st.store, "doc/form", "f-b-u-in");
                                mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                    l.basic_model.on_value_change("username", FormValue::Text(txt), &AntLocale::en_us());
                                });
                            })
                            .build(fcx)
                    })
                    .label("Username")
                    .name("username")
                    .required(true)
                    .bind_model(&loc.basic_model),
                )
                .add_item(
                    FormItem::render("f-b-p", move |fcx| {
                        let seed = TextEdit::new(basic_p_seed);
                        PasswordInput::new("f-b-p-in", &seed, false)
                            .on_change(|st: &mut GalleryState, _| {
                                let txt = read_uncontrolled_input(&st.store, "doc/form", "f-b-p-in");
                                mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                    l.basic_model.on_value_change("password", FormValue::Text(txt), &AntLocale::en_us());
                                });
                            })
                            .build(fcx)
                    })
                    .label("Password")
                    .name("password")
                    .required(true)
                    .bind_model(&loc.basic_model),
                )
                .item(
                    row().pl(180.0).pb(24.0).child(
                        Checkbox::new("f-b-rem", true).label("Remember me").build(cx),
                    ),
                )
                .item(
                    row().pl(180.0).child(
                        Button::new("Submit")
                            .key("f-basic-submit")
                            .primary()
                            .on_press(|st: &mut GalleryState| {
                                mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                    l.basic_submitted = match l.basic_model.validate_all(&AntLocale::en_us()) {
                                        Ok(()) => format!("Submitted: {}", l.basic_model.get_text("username")),
                                        Err(_) => String::new(),
                                    };
                                });
                            })
                            .build(cx),
                    ),
                )
                .build(cx),
        )
        .children((!loc.basic_submitted.is_empty()).then(|| {
            text(loc.basic_submitted.clone()).font(theme.font_sm()).color(theme.color_text_secondary)
        }));

    // 7. form-control-hooks
    let d_hooks = Form::new()
        .key("f-hooks")
        .layout(FormLayout::Horizontal)
        .label_width(90.0)
        .add_item(
            FormItem::new(
                "f-hk-note",
                build_bound_in("f-hk-note-in", "note", "Enter note", &loc.hooks_model, |l| &mut l.hooks_model, cx),
            )
            .label("Note")
            .name("note")
            .required(true)
            .bind_model(&loc.hooks_model),
        )
        .item(
            row()
                .pl(90.0)
                .gap(8.0)
                .child(
                    Button::new("Submit")
                        .primary()
                        .size(ComponentSize::Small)
                        .on_press(|st: &mut GalleryState| {
                            mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                let _ = l.hooks_model.validate_all(&AntLocale::en_us());
                            });
                        })
                        .build(cx),
                )
                .child(
                    Button::new("Fill form")
                        .size(ComponentSize::Small)
                        .on_press(|st: &mut GalleryState| {
                            write_uncontrolled_input(&st.store, "doc/form", "f-hk-note-in", "Hello world!");
                            mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                l.hooks_model.on_value_change("note", FormValue::Text("Hello world!".into()), &AntLocale::en_us());
                            });
                        })
                        .build(cx),
                )
                .child(
                    Button::new("Reset")
                        .size(ComponentSize::Small)
                        .on_press(|st: &mut GalleryState| {
                            write_uncontrolled_input(&st.store, "doc/form", "f-hk-note-in", "");
                            mutate_doc::<FormDocLocal>(st, "form", "form", |l| l.hooks_model.reset_fields());
                        })
                        .build(cx),
                ),
        )
        .build(cx);

    // 8. form-layout-multiple & 9. form-layout-can-wrap
    let d_layout_multi = col()
        .w_full()
        .gap(8.0)
        .child(
            Form::new()
                .key("f-multi-layout")
                .layout(FormLayout::Horizontal)
                .label_width(96.0)
                .add_item(FormItem::new("f-ml-1", Input::new("f-ml-1-in", &empty_ed).build(cx)).label("horizontal").required(true))
                .add_item(FormItem::new("f-ml-2", Input::new("f-ml-2-in", &empty_ed).build(cx)).label("vertical").required(true).layout(FormLayout::Vertical))
                .add_item(FormItem::new("f-ml-3", Input::new("f-ml-3-in", &empty_ed).build(cx)).label("vertical2").required(true).layout(FormLayout::Vertical))
                .build(cx),
        )
        .child(Divider::new().margin(8.0).build(cx))
        .child(
            Form::new()
                .key("f-multi-layout-2")
                .layout(FormLayout::Vertical)
                .label_width(96.0)
                .add_item(FormItem::new("f-ml-4", Input::new("f-ml-4-in", &empty_ed).build(cx)).label("vertical").required(true))
                .add_item(FormItem::new("f-ml-5", Input::new("f-ml-5-in", &empty_ed).build(cx)).label("vertical2").required(true))
                .add_item(FormItem::new("f-ml-6", Input::new("f-ml-6-in", &empty_ed).build(cx)).label("horizontal").required(true).layout(FormLayout::Horizontal))
                .build(cx),
        );

    let d_label_wrap = Form::new()
        .key("f-wrap")
        .layout(FormLayout::Horizontal)
        .label_width(120.0)
        .label_wrap(true)
        .add_item(
            FormItem::new("f-wr-1", Input::new("f-wr-1-in", &empty_ed).placeholder("Wrapped label").build(cx))
                .label("Very long label that wraps cleanly over lines")
                .required(true),
        )
        .build(cx);

    // 10. form-warning-only
    let d_warning = Form::new()
        .key("f-warn")
        .layout(FormLayout::Vertical)
        .add_item(
            FormItem::new(
                "f-wn-url",
                build_bound_in("f-wn-url-in", "url", "https://ant.design", &loc.warning_model, |l| &mut l.warning_model, cx),
            )
            .label("URL")
            .name("url")
            .bind_model(&loc.warning_model),
        )
        .build(cx);

    // 11. form-useWatch
    let d_watch = col()
        .w_full()
        .gap(8.0)
        .child(
            Form::new()
                .key("f-watch")
                .layout(FormLayout::Inline)
                .add_item(
                    FormItem::new("f-wt-n", build_bound_in("f-wt-n-in", "name", "Name", &loc.watch_model, |l| &mut l.watch_model, cx))
                        .label("Name")
                        .name("name"),
                )
                .build(cx),
        )
        .child(
            text(format!("Watched Name: {}", loc.watch_model.get_text("name")))
                .font(theme.font_sm())
                .color(theme.primary.base),
        );

    // 12. form-validate-trigger
    let d_trigger = Form::new()
        .key("f-trig")
        .layout(FormLayout::Vertical)
        .add_item(
            FormItem::new(
                "f-tr-a",
                Input::new("f-tr-a-in", &TextEdit::new(loc.trigger_model.get_text("field_a")))
                    .placeholder("Validates onBlur (min 3)")
                    .on_blur(|st: &mut GalleryState, _| {
                        let txt = read_uncontrolled_input(&st.store, "doc/form", "f-tr-a-in");
                        mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                            l.trigger_model.set_text("field_a", txt);
                            l.trigger_model.on_field_blur("field_a", &AntLocale::en_us());
                        });
                    })
                    .build(cx),
            )
            .label("Validate onBlur (min 3)")
            .name("field_a")
            .bind_model(&loc.trigger_model),
        )
        .add_item(
            FormItem::new(
                "f-tr-b",
                build_bound_in("f-tr-b-in", "field_b", "Validates onChange", &loc.trigger_model, |l| &mut l.trigger_model, cx),
            )
            .label("Validate onChange")
            .name("field_b")
            .bind_model(&loc.trigger_model),
        )
        .build(cx);

    // 13. form-item-path
    let d_item_path = col()
        .w_full()
        .gap(8.0)
        .child(
            Form::new()
                .key("f-path")
                .layout(FormLayout::Inline)
                .add_item(FormItem::new("f-pt-f", build_bound_in("f-pt-f-in", "user.name.first", "First", &loc.path_model, |l| &mut l.path_model, cx)).label("First"))
                .add_item(FormItem::new("f-pt-l", build_bound_in("f-pt-l-in", "user.name.last", "Last", &loc.path_model, |l| &mut l.path_model, cx)).label("Last"))
                .build(cx),
        )
        .child(
            text(loc.path_model.snapshot_json_pretty())
                .font(theme.font_code())
                .color(theme.color_text_tertiary),
        );

    // 14. form-dynamic-form-items & 15. form-dynamic-form-items-drag-sorting & 16. complex
    let d_dyn_items = FormList::new(
        "f-list-basic",
        &loc.list_state,
        || "New Passenger".to_owned(),
        |fcx, row_ctx| {
            let ed = TextEdit::new(row_ctx.value.clone());
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(el().grow(1.0).min_w(0.0).child(Input::new(format!("f-lb-in-{}", row_ctx.row_key), &ed).placeholder("Passenger name").build(fcx)))
                .child(row_ctx.remove_button)
        },
    )
    .add_label("Add field")
    .insert_at_head_label("Add field at head")
    .on_add(|st: &mut GalleryState, at, item, _| {
        mutate_doc::<FormDocLocal>(st, "form", "form", |l| match at {
            Some(i) => { l.list_state.insert(i, item); }
            None => { l.list_state.add(item); }
        });
    })
    .on_remove(|st: &mut GalleryState, idx, _| {
        mutate_doc::<FormDocLocal>(st, "form", "form", |l| { l.list_state.remove(idx); });
    })
    .build(cx);

    let d_drag_list = FormList::new(
        "f-list-drag",
        &loc.drag_list_state,
        || "Added Field".to_owned(),
        |fcx, row_ctx| {
            let ed = TextEdit::new(row_ctx.value.clone());
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .children(row_ctx.drag_handle)
                .child(el().grow(1.0).min_w(0.0).child(Input::new(format!("f-ld-in-{}", row_ctx.row_key), &ed).placeholder("Drag to sort").build(fcx)))
                .child(row_ctx.remove_button)
        },
    )
    .draggable(true)
    .on_add(|st: &mut GalleryState, at, item, _| {
        mutate_doc::<FormDocLocal>(st, "form", "form", |l| match at {
            Some(i) => { l.drag_list_state.insert(i, item); }
            None => { l.drag_list_state.add(item); }
        });
    })
    .on_remove(|st: &mut GalleryState, idx, _| {
        mutate_doc::<FormDocLocal>(st, "form", "form", |l| { l.drag_list_state.remove(idx); });
    })
    .on_move(|st: &mut GalleryState, from, to, _| {
        mutate_doc::<FormDocLocal>(st, "form", "form", |l| l.drag_list_state.move_row(from, to));
    })
    .build(cx);

    let d_complex_list = FormList::new(
        "f-list-complex",
        &loc.complex_list_state,
        || ("New City".to_owned(), "100".to_owned()),
        |fcx, row_ctx| {
            let e1 = TextEdit::new(row_ctx.value.0.clone());
            let e2 = TextEdit::new(row_ctx.value.1.clone());
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(el().grow(1.0).min_w(0.0).child(Input::new(format!("f-lc-city-{}", row_ctx.row_key), &e1).placeholder("Sight").build(fcx)))
                .child(el().w(100.0).child(Input::new(format!("f-lc-price-{}", row_ctx.row_key), &e2).placeholder("Price").build(fcx)))
                .child(row_ctx.remove_button)
        },
    )
    .add_label("Add Sight")
    .on_add(|st: &mut GalleryState, at, item, _| {
        mutate_doc::<FormDocLocal>(st, "form", "form", |l| match at {
            Some(i) => { l.complex_list_state.insert(i, item); }
            None => { l.complex_list_state.add(item); }
        });
    })
    .on_remove(|st: &mut GalleryState, idx, _| {
        mutate_doc::<FormDocLocal>(st, "form", "form", |l| { l.complex_list_state.remove(idx); });
    })
    .build(cx);

    let mut specs = vec![
        CodeBoxSpec::new("form-basic", "基本使用", "基本的表单数据域控制展示，包含布局、初始化、验证与提交。", "Form::new().layout(FormLayout::Horizontal).add_item(...).build(cx)", d_basic),
        CodeBoxSpec::new("form-control-hooks", "表单方法调用", "通过 FormModel 在表单外部完成 Fill 与 Reset 状态编程控制。", "model.on_value_change(...); model.reset_fields();", d_hooks),
        CodeBoxSpec::new("form-layout", "表单布局与实时校验播报", "支持 Horizontal / Vertical / Inline 三种排列模式。", "Form::new().layout(layout).add_item(...).build(cx)", d_layout),
        CodeBoxSpec::new("form-layout-multiple", "混合表单布局", "整表 Vertical 与单个 FormItem::layout(Horizontal) 混排。", "FormItem::new(...).layout(FormLayout::Horizontal)", d_layout_multi),
        CodeBoxSpec::new("form-layout-can-wrap", "标签超长换行 (labelWrap)", "开启 label_wrap(true) 自动优雅折行。", "Form::new().label_wrap(true).build(cx)", d_label_wrap),
        CodeBoxSpec::new("form-required-mark", "必选样式 (requiredMark)", "默认红星、可选标识、自定义 Tag 或隐藏。", "Form::new().required_mark(mark).build(cx)", d_req_mark),
        CodeBoxSpec::new("form-warning-only", "校验警告 (warningOnly)", "仅提示黄色告警而不阻止提交。", "FormRule::url().warning_only(true)", d_warning),
        CodeBoxSpec::new("form-useWatch", "字段监听 (useWatch)", "监听字段变更并实时驱动派生 UI 展示。", "model.get_text(\"name\")", d_watch),
        CodeBoxSpec::new("form-validate-trigger", "校验时机 (validateTrigger)", "分别控制 OnBlur 与 OnChange 校验触发时机。", "FormFieldSpec::new().validate_trigger(vec![ValidateTrigger::OnBlur])", d_trigger),
        CodeBoxSpec::new("form-item-path", "字段嵌套路径", "扁平化嵌套字段路径展示在 FormModel 快照中。", "model.with_initial_text(\"user.name.first\", \"Alice\")", d_item_path),
        CodeBoxSpec::new("form-disabled", "表单禁用 (FieldScope 级联)", "Form.disabled 自动通过 FieldScope 向下禁用所有子控件。", "Form::new().disabled(true).build(cx)", d_disabled),
        CodeBoxSpec::new("form-variant-size", "表单变体与尺寸级联", "Form.size 通过 FieldScope 级联到所有子控件。", "Form::new().size(size).build(cx)", d_var_sz).ribbon("5.13+"),
        CodeBoxSpec::new("form-dynamic-form-items", "动态增减表单项 (FormList)", "动态追加、头部插入与移除行。", "FormList::new(\"f-list\", &state, default_fn, render_fn).build(cx)", d_dyn_items),
        CodeBoxSpec::new("form-dynamic-form-items-drag-sorting", "动态表单项拖拽排序", "集成 HolderOutlined 拖拽手柄，支持 Escape 取消回滚。", "FormList::new(...).draggable(true).on_move(...).build(cx)", d_drag_list),
        CodeBoxSpec::new("form-dynamic-form-items-complex", "动态增减嵌套表单项", "每行内部包含 Sight 与 Price 复合输入控件。", "FormList::new(...).build(cx)", d_complex_list),
        CodeBoxSpec::new("form-validation", "自定义校验状态与反馈图标", "Success / Warning / Error / Validating 四态动画展开。", "FormItem::new(...).has_feedback(true).status(status).build(cx)", d_validation),
    ];
    specs.extend(extra_form_demos(&loc, cx));

    render_doc_page(
        meta,
        s,
        cx,
        false,
        specs,
        vec![
            ApiRow::new("layout / label_wrap", "表单布局模式与标签超长换行", "FormLayout / bool", "Vertical / false"),
            ApiRow::new("FormList::draggable", "启用 FormList 拖拽排序与 Escape 回滚", "bool", "false"),
            ApiRow::new("FormFieldSpec::dependencies", "关联依赖字段变更触发重新校验", "Vec<String>", "[]"),
            ApiRow::new("Form::submit_and_scroll", "校验并平滑滚动聚焦首个失败字段", "Result", "-"),
            ApiRow::new("parts", "FormPart / FormItemPart 插槽扩展", "PartModifiers", "默认空"),
        ],
        vec![
            TokenRow::new("labelColor", "表单项标签颜色", "Color", "rgba(0,0,0,0.88)"),
            TokenRow::new("itemMarginBottom", "表单项底部间距", "f32", "24"),
        ],
    )
}

fn sync_model(st: &mut GalleryState, pick: fn(&mut FormDocLocal) -> &mut FormModel, key: &str, field: &str) {
    let txt = read_uncontrolled_input(&st.store, "doc/form", key);
    mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
        let m = pick(l);
        m.on_value_change(field, FormValue::Text(txt), &AntLocale::en_us());
    });
}

#[allow(clippy::too_many_arguments)]
fn build_bound_input(
    input_key: &'static str,
    control_key: Option<&'static str>,
    field: &'static str,
    placeholder: &str,
    prefix: Option<&'static rune::Icon>,
    model: &FormModel,
    pick: fn(&mut FormDocLocal) -> &mut FormModel,
    cx: &UiCtx,
) -> El {
    let seed = TextEdit::new(model.get_text(field));
    let mut inp = Input::new(input_key, &seed)
        .placeholder(placeholder)
        .on_change(move |st: &mut GalleryState, _| sync_model(st, pick, input_key, field));
    if let Some(ic) = prefix {
        inp = inp.prefix_icon(ic);
    }
    let _ = control_key;
    inp.build(cx)
}

fn build_bound_input_dyn(
    input_key: String,
    field: &'static str,
    placeholder: &str,
    model: &FormModel,
    pick: fn(&mut FormDocLocal) -> &mut FormModel,
    cx: &UiCtx,
) -> El {
    let seed = TextEdit::new(model.get_text(field));
    let k_cb = input_key.clone();
    Input::new(input_key, &seed)
        .placeholder(placeholder)
        .on_change(move |st: &mut GalleryState, _| sync_model(st, pick, &k_cb, field))
        .build(cx)
}

fn extra_form_demos(loc: &FormDocLocal, cx: &UiCtx) -> Vec<CodeBoxSpec> {
    let theme = cx.theme();
    let empty_ed = TextEdit::default();

    // 17. form-nest-messages
    let d_nest_msgs = Form::new()
        .key("f-nest-msgs")
        .layout(FormLayout::Horizontal)
        .label_width(90.0)
        .add_item(
            FormItem::new("f-nm-n", build_bound_input("f-nm-n-in", None, "name", "Name", None, &loc.nest_model, |l| &mut l.nest_model, cx))
                .label("Name")
                .name("name")
                .required(true)
                .bind_model(&loc.nest_model),
        )
        .add_item(
            FormItem::new("f-nm-e", build_bound_input("f-nm-e-in", None, "email", "Invalid triggers message", None, &loc.nest_model, |l| &mut l.nest_model, cx))
                .label("Email")
                .name("email")
                .bind_model(&loc.nest_model),
        )
        .item(
            row().pl(90.0).child(
                Button::new("Validate")
                    .size(ComponentSize::Small)
                    .primary()
                    .on_press(|st: &mut GalleryState| {
                        mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                            let _ = l.nest_model.validate_all(&AntLocale::en_us());
                        });
                    })
                    .build(cx),
            ),
        )
        .build(cx);

    // 18. form-complex-form-control
    let d_complex_ctrl = Form::new()
        .key("f-complex-ctrl")
        .layout(FormLayout::Horizontal)
        .label_width(96.0)
        .add_item(
            FormItem::render("f-cc-multi", |fcx| {
                let e = TextEdit::default();
                row()
                    .gap(8.0)
                    .center_y()
                    .child(el().w(160.0).child(Input::new("f-cc-u", &e).placeholder("Username").build(fcx)))
                    .child(text("Need help?").font(fcx.theme().font_sm()).color(fcx.theme().primary.base))
            })
            .label("Username")
            .required(true),
        )
        .add_item(
            FormItem::render("f-cc-birth", |fcx| {
                let e = TextEdit::default();
                row()
                    .gap(8.0)
                    .center_y()
                    .child(el().w(100.0).child(Input::new("f-cc-yr", &e).placeholder("Year").build(fcx)))
                    .child(el().w(100.0).child(Input::new("f-cc-mo", &e).placeholder("Month").build(fcx)))
            })
            .label("BirthDate"),
        )
        .build(cx);

    // 19. form-customized-form-controls (compound Price + Currency inside FormItem)
    let cur_price = loc.custom_price;
    let cur_currency = loc.custom_currency.clone();
    let d_customized = Form::new()
        .key("f-custom-ctrl")
        .layout(FormLayout::Inline)
        .add_item(
            FormItem::render("f-cc-price", move |fcx| {
                row()
                    .gap(8.0)
                    .center_y()
                    .child(
                        InputNumber::new("f-cc-num", cur_price)
                            .min(0.0)
                            .width(100.0)
                            .on_change(|st: &mut GalleryState, v, _| {
                                mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                    l.custom_price = v;
                                });
                            })
                            .build(fcx),
                    )
                    .child(el().w(104.0).child(
                        Select::new(
                            "f-cc-cur",
                            vec![SelectOption::new("RMB", "RMB"), SelectOption::new("Dollar", "Dollar")],
                        )
                        .value(Some(cur_currency.as_str()))
                        .on_choose(|st: &mut GalleryState, v, _| {
                            mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                l.custom_currency = v.to_owned();
                            });
                        })
                        .build(fcx),
                    ))
            })
            .label("Price")
            .status_opt((loc.custom_price <= 0.0).then_some(ValidateStatus::Error))
            .error((loc.custom_price <= 0.0).then_some("Price must be greater than zero!"))
            .extra(format!(
                "Value: {} {}",
                loc.custom_price, loc.custom_currency
            )),
        )
        .build(cx);

    // 20. form-global-state
    let d_global_state = col()
        .w_full()
        .gap(10.0)
        .child(
            Form::new()
                .key("f-global")
                .layout(FormLayout::Horizontal)
                .label_width(92.0)
                .add_item(
                    FormItem::new(
                        "f-gl-user",
                        build_bound_input("f-gl-user-in", None, "username", "Account name", None, &loc.global_model, |l| &mut l.global_model, cx),
                    )
                    .label("Username")
                    .name("username")
                    .bind_model(&loc.global_model),
                )
                .build(cx),
        )
        .child(
            el().w_full()
                .padding(10.0)
                .radius(theme.border_radius)
                .fill(theme.color_fill_alter)
                .child(
                    text(loc.global_model.snapshot_json_pretty())
                        .font(theme.font_code())
                        .color(theme.color_text_secondary),
                ),
        );

    // 21. form-form-context
    if loc.context_modal_open {
        let modal_form = Form::new()
            .key("f-ctx-modal-form")
            .layout(FormLayout::Vertical)
            .add_item(
                FormItem::new(
                    "f-ctx-m-name",
                    Input::new("f-ctx-m-name-in", &empty_ed).placeholder("New user name").build(cx),
                )
                .label("User Name")
                .required(true),
            )
            .build(cx);
        let modal = Modal::new("f-ctx-modal", true, "Create New User", modal_form)
            .width(380.0)
            .ok_text("Add User")
            .on_ok(|st: &mut GalleryState, _| {
                let n = read_uncontrolled_input(&st.store, "doc/form", "f-ctx-m-name-in");
                write_uncontrolled_input(&st.store, "doc/form", "f-ctx-m-name-in", "");
                mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                    if !n.trim().is_empty() {
                        l.context_users.push(n.trim().to_owned());
                    }
                    l.context_modal_open = false;
                });
            })
            .on_cancel(|st: &mut GalleryState, _| {
                mutate_doc::<FormDocLocal>(st, "form", "form", |l| l.context_modal_open = false);
            })
            .build(cx);
        cx.push_modal(modal);
    }
    let d_context = col()
        .w_full()
        .gap(10.0)
        .child(
            Form::new()
                .key("f-ctx")
                .layout(FormLayout::Horizontal)
                .label_width(116.0)
                .add_item(
                    FormItem::new(
                        "f-ctx-grp",
                        Input::new("f-ctx-grp-in", &empty_ed).placeholder("Group name").build(cx),
                    )
                    .label("Group Name")
                    .required(true),
                )
                .add_item(
                    FormItem::new(
                        "f-ctx-list",
                        row()
                            .flex_wrap()
                            .gap(6.0)
                            .center_y()
                            .children(loc.context_users.iter().map(|u| Tag::new(u.clone()).preset(PresetColor::Blue).build(cx)))
                            .child(
                                Button::new("Add User")
                                    .size(ComponentSize::Small)
                                    .on_press(|st: &mut GalleryState| {
                                        mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                            l.context_modal_open = true;
                                        });
                                    })
                                    .build(cx),
                            ),
                    )
                    .label("User List"),
                )
                .build(cx),
        );

    // 22. form-inline-login
    let inline_ok = loc.inline_login_model.is_submittable(cx.locale());
    let d_inline_login = Form::new()
        .key("f-inline-login")
        .layout(FormLayout::Inline)
        .add_item(
            FormItem::new(
                "f-il-user",
                build_bound_input("f-il-user-in", None, "username", "Username", Some(&icons::USER), &loc.inline_login_model, |l| &mut l.inline_login_model, cx),
            )
            .name("username")
            .bind_model(&loc.inline_login_model),
        )
        .add_item(
            FormItem::new(
                "f-il-pwd",
                build_bound_input("f-il-pwd-in", None, "password", "Password", Some(&icons::LOCK), &loc.inline_login_model, |l| &mut l.inline_login_model, cx),
            )
            .name("password")
            .bind_model(&loc.inline_login_model),
        )
        .add_item(
            FormItem::new(
                "f-il-sub",
                Button::new("Log in")
                    .primary()
                    .disabled(!inline_ok)
                    .on_press(|st: &mut GalleryState| {
                        mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                            let _ = l.inline_login_model.validate_all(&AntLocale::en_us());
                        });
                    })
                    .build(cx),
            ),
        )
        .build(cx);

    // 23. form-login
    let d_login = Form::new()
        .key("f-login")
        .max_width(340.0)
        .layout(FormLayout::Vertical)
        .add_item(
            FormItem::new(
                "f-lg-u",
                build_bound_input("f-lg-u-in", None, "username", "Username", Some(&icons::USER), &loc.login_model, |l| &mut l.login_model, cx),
            )
            .name("username")
            .bind_model(&loc.login_model),
        )
        .add_item(
            FormItem::new(
                "f-lg-p",
                build_bound_input("f-lg-p-in", None, "password", "Password", Some(&icons::LOCK), &loc.login_model, |l| &mut l.login_model, cx),
            )
            .name("password")
            .bind_model(&loc.login_model),
        )
        .item(
            row()
                .w_full()
                .pb(12.0)
                .justify_between()
                .center_y()
                .child(Checkbox::new("f-lg-rem", true).label("Remember me").build(cx))
                .child(text("Forgot password").font(theme.font_sm()).color(theme.primary.base)),
        )
        .item(
            Button::new("Log in")
                .primary()
                .block(true)
                .on_press(|st: &mut GalleryState| {
                    mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                        let _ = l.login_model.validate_all(&AntLocale::en_us());
                    });
                })
                .build(cx),
        )
        .build(cx);

    // 24. form-register & 30. form-form-dependencies (`password` + `confirm` with dependencies)
    let make_dep_form = |fkey: &'static str| {
        Form::new()
            .key(fkey)
            .layout(FormLayout::Horizontal)
            .label_width(136.0)
            .max_width(480.0)
            .add_item(
                FormItem::new(
                    format!("{fkey}-email"),
                    build_bound_input_dyn(format!("{fkey}-em-in"), "email", "name@example.com", &loc.deps_model, |l| &mut l.deps_model, cx),
                )
                .label("E-mail")
                .name("email")
                .required(true)
                .bind_model(&loc.deps_model),
            )
            .add_item(
                FormItem::new(
                    format!("{fkey}-pwd"),
                    build_bound_input_dyn(format!("{fkey}-pw-in"), "password", "Password", &loc.deps_model, |l| &mut l.deps_model, cx),
                )
                .label("Password")
                .name("password")
                .required(true)
                .bind_model(&loc.deps_model),
            )
            .add_item(
                FormItem::new(
                    format!("{fkey}-cfm"),
                    build_bound_input_dyn(format!("{fkey}-cf-in"), "confirm", "Confirm password", &loc.deps_model, |l| &mut l.deps_model, cx),
                )
                .label("Confirm Password")
                .name("confirm")
                .required(true)
                .bind_model(&loc.deps_model),
            )
            .item(
                row().pl(136.0).child(
                    Button::new("Validate Dependencies")
                        .primary()
                        .on_press(|st: &mut GalleryState| {
                            mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                let _ = l.deps_model.validate_all(&AntLocale::en_us());
                            });
                        })
                        .build(cx),
                ),
            )
            .build(cx)
    };
    let d_register = make_dep_form("f-reg");
    let d_dependencies = make_dep_form("f-deps");

    // 25. form-advanced-search
    let count_fields = if loc.adv_search_expand { 6 } else { 3 };
    let mut grid_rows = col().w_full().gap(8.0);
    for chunk_start in (0..count_fields).step_by(3) {
        let mut r = row().w_full().flex_wrap().gap(12.0);
        for idx in chunk_start..(chunk_start + 3).min(count_fields) {
            r = r.child(
                el().w(160.0).child(
                    FormItem::new(
                        format!("f-as-{idx}"),
                        Input::new(format!("f-as-in-{idx}"), &empty_ed)
                            .placeholder(format!("Field {}", idx + 1))
                            .build(cx),
                    )
                    .label(format!("Field {}", idx + 1))
                    .layout(FormLayout::Vertical)
                    .build(cx),
                ),
            );
        }
        grid_rows = grid_rows.child(r);
    }
    let d_adv_search = col()
        .w_full()
        .gap(8.0)
        .child(grid_rows)
        .child(
            row()
                .w_full()
                .justify_end()
                .gap(8.0)
                .center_y()
                .child(Button::new("Search").primary().size(ComponentSize::Small).build(cx))
                .child(Button::new("Clear").size(ComponentSize::Small).build(cx))
                .child(
                    Button::new(if loc.adv_search_expand { "Collapse" } else { "Expand" })
                        .link_btn()
                        .size(ComponentSize::Small)
                        .on_press(|st: &mut GalleryState| {
                            mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                l.adv_search_expand = !l.adv_search_expand;
                            });
                        })
                        .build(cx),
                ),
        );

    // 26. form-form-in-modal
    if loc.in_modal_open {
        let body = Form::new()
            .key("f-modal-form")
            .layout(FormLayout::Vertical)
            .add_item(
                FormItem::new(
                    "f-mf-title",
                    Input::new("f-mf-title-in", &empty_ed).placeholder("Collection title").build(cx),
                )
                .label("Title")
                .required(true),
            )
            .add_item(
                FormItem::new(
                    "f-mf-desc",
                    Input::new("f-mf-desc-in", &empty_ed).placeholder("Description").build(cx),
                )
                .label("Description"),
            )
            .build(cx);
        let modal = Modal::new("f-create-modal", true, "Create a new collection", body)
            .width(420.0)
            .ok_text("Create")
            .on_ok(|st: &mut GalleryState, _| {
                let t = read_uncontrolled_input(&st.store, "doc/form", "f-mf-title-in");
                mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                    l.in_modal_result = if t.trim().is_empty() {
                        "Public Collection".into()
                    } else {
                        t.trim().to_owned()
                    };
                    l.in_modal_open = false;
                });
            })
            .on_cancel(|st: &mut GalleryState, _| {
                mutate_doc::<FormDocLocal>(st, "form", "form", |l| l.in_modal_open = false);
            })
            .build(cx);
        cx.push_modal(modal);
    }
    let d_in_modal = row()
        .gap(12.0)
        .center_y()
        .child(
            Button::new("New Collection")
                .primary()
                .on_press(|st: &mut GalleryState| {
                    mutate_doc::<FormDocLocal>(st, "form", "form", |l| l.in_modal_open = true);
                })
                .build(cx),
        )
        .child(
            text(format!("Last created: {}", loc.in_modal_result))
                .font(theme.font_sm())
                .color(theme.color_text_secondary),
        );

    // 27. form-time-related-controls
    let seed_d = CalendarDate::new(2026, 12, 15);
    let d_time = Form::new()
        .key("f-time")
        .layout(FormLayout::Horizontal)
        .label_width(120.0)
        .add_item(
            FormItem::render("f-tm-dp", move |fcx| {
                DatePicker::new("f-tm-dp-in", Some(seed_d), seed_d).build(fcx)
            })
            .label("DatePicker"),
        )
        .add_item(
            FormItem::render("f-tm-rp", move |fcx| {
                RangePicker::new("f-tm-rp-in", Some(seed_d), Some(CalendarDate::new(2026, 12, 22)), seed_d).build(fcx)
            })
            .label("RangePicker"),
        )
        .add_item(
            FormItem::render("f-tm-tp", |fcx| {
                TimePicker::new("f-tm-tp-in", Some(TimeValue::new(9, 30, 0))).build(fcx)
            })
            .label("TimePicker"),
        )
        .build(cx);

    // 28. form-without-form-create
    let no_form_err = (loc.without_num < 8.0 || loc.without_num > 12.0)
        .then_some("Prime between 8 & 12 is 11!");
    let d_without = FormItem::new(
        "f-wo-item",
        InputNumber::new("f-wo-num", loc.without_num)
            .min(8.0)
            .max(12.0)
            .on_change(|st: &mut GalleryState, v, _| {
                mutate_doc::<FormDocLocal>(st, "form", "form", |l| l.without_num = v);
            })
            .build(cx),
    )
    .label("Number")
    .status(if no_form_err.is_some() {
        ValidateStatus::Error
    } else {
        ValidateStatus::Success
    })
    .error(no_form_err)
    .help("A prime is a natural number greater than 1.")
    .build(cx);

    // 29. form-dynamic-rule
    let dyn_err = (loc.dyn_rule_required && loc.dyn_rule_model.get_text("nickname").trim().is_empty())
        .then_some("Please input your nickname");
    let d_dynamic_rule = Form::new()
        .key("f-dyn-rule")
        .layout(FormLayout::Horizontal)
        .label_width(110.0)
        .add_item(
            FormItem::new(
                "f-dr-name",
                Input::new("f-dr-name-in", &empty_ed).placeholder("Please input your name").build(cx),
            )
            .label("Name")
            .required(true),
        )
        .add_item(
            FormItem::new(
                "f-dr-nick",
                build_bound_input("f-dr-nick-in", None, "nickname", "Please input your nickname", None, &loc.dyn_rule_model, |l| &mut l.dyn_rule_model, cx),
            )
            .label("Nickname")
            .required(loc.dyn_rule_required)
            .error(dyn_err),
        )
        .item(
            row().pl(110.0).child(
                Checkbox::new("f-dr-chk", loc.dyn_rule_required)
                    .label("Nickname is required")
                    .on_change(|st: &mut GalleryState| {
                        mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                            l.dyn_rule_required = !l.dyn_rule_required;
                        });
                    })
                    .build(cx),
            ),
        )
        .build(cx);

    // 31. form-validate-scroll-to-field
    let cx_scroll = cx.clone();
    let d_scroll = col()
        .w_full()
        .gap(10.0)
        .child(
            Form::new()
                .key("f-scroll-form")
                .scroll_height(180.0)
                .scroll_to_first_error(true)
                .layout(FormLayout::Vertical)
                .add_item(
                    FormItem::new(
                        "f-sc-1",
                        build_bound_input("f-sc-1-in", None, "f1", "First field", None, &loc.scroll_model, |l| &mut l.scroll_model, cx),
                    )
                    .name("f1")
                    .control_key("f-sc-1-in")
                    .label("Top Field")
                    .required(true)
                    .bind_model(&loc.scroll_model),
                )
                .item(el().w_full().h(120.0).fill(theme.color_fill_alter).radius(theme.border_radius).center().child(text("Scroll spacer section").font(theme.font_sm()).color(theme.color_text_tertiary)))
                .add_item(
                    FormItem::new(
                        "f-sc-2",
                        build_bound_input("f-sc-2-in", None, "f2", "Bottom required field", None, &loc.scroll_model, |l| &mut l.scroll_model, cx),
                    )
                    .name("f2")
                    .control_key("f-sc-2-in")
                    .label("Target Error Field")
                    .required(true)
                    .bind_model(&loc.scroll_model),
                )
                .build(cx),
        )
        .child(
            Button::new("Validate & Scroll to First Error")
                .primary()
                .on_press_tx(move |st: &mut GalleryState, tx| {
                    mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                        let _ = Form::submit_and_scroll(
                            &cx_scroll,
                            "f-scroll-form",
                            &mut l.scroll_model,
                            FormScrollOptions::default(),
                            tx,
                        );
                    });
                })
                .build(cx),
        );

    // 32. form-getValueProps-normalize
    let norm_val = loc.normalize_model.get_text("code").to_owned();
    let d_normalize = col()
        .w_full()
        .gap(8.0)
        .child(
            Form::new()
                .key("f-norm")
                .layout(FormLayout::Horizontal)
                .label_width(110.0)
                .add_item(
                    FormItem::new(
                        "f-norm-code",
                        build_bound_input("f-norm-in", None, "code", "Type lowercase (normalized UPPER)", None, &loc.normalize_model, |l| &mut l.normalize_model, cx),
                    )
                    .label("Normalized")
                    .name("code")
                    .bind_model(&loc.normalize_model),
                )
                .build(cx),
        )
        .child(
            text(format!("Stored normalized value: \"{norm_val}\""))
                .font(theme.font_sm())
                .color(theme.color_text_secondary),
        );

    vec![
        CodeBoxSpec::new("form-nest-messages", "自定义校验模板 (ValidateMessages)", "使用 ValidateMessages 自定义必选与格式异常提示模板。", "FormModel::new().with_messages(ValidateMessages::default().required(...))", d_nest_msgs),
        CodeBoxSpec::new("form-complex-form-control", "复杂表单控件组合", "单个 FormItem 内嵌入多个子输入框与行内提示。", "FormItem::render(\"id\", |cx| row()...).build(cx)", d_complex_ctrl),
        CodeBoxSpec::new("form-customized-form-controls", "自定义表单控件", "自定义数值+币种组合控件接入 FormItem。", "FormItem::render(\"price\", ...).label(\"Price\").build(cx)", d_customized),
        CodeBoxSpec::new("form-global-state", "表单数据存储于上层状态", "实时将 FormModel 状态同步展示为 JSON 快照。", "model.snapshot_json_pretty()", d_global_state),
        CodeBoxSpec::new("form-form-context", "多表单联动", "弹窗子表单新增成员后回填至主表单展示。", "Form::new().add_item(...).build(cx)", d_context),
        CodeBoxSpec::new("form-inline-login", "内联登录栏", "当账户或密码未满足规则时自动禁用登录按钮。", "Form::new().layout(FormLayout::Inline).build(cx)", d_inline_login),
        CodeBoxSpec::new("form-login", "登录框", "经典带前缀图标、记住密码与登录按钮表单。", "Form::new().max_width(340.0).build(cx)", d_login),
        CodeBoxSpec::new("form-register", "注册新用户", "包含邮箱校验与密码一致性联动校验。", "FormModel::with_field(\"confirm\", FormFieldSpec::new().dependencies(...))", d_register),
        CodeBoxSpec::new("form-advanced-search", "高级搜索", "多列搜索网格，支持展开/收起更多条件字段。", "Form::new().build(cx)", d_adv_search),
        CodeBoxSpec::new("form-form-in-modal", "弹出层中的新建表单", "点击按钮打开内置表单的 Modal 对话框。", "Modal::new(\"m\", open, title, Form::new()...).build(cx)", d_in_modal),
        CodeBoxSpec::new("form-time-related-controls", "时间类控件", "DatePicker、RangePicker、TimePicker 继承 Form 字段尺寸上下文。", "Form::new().add_item(...).build(cx)", d_time),
        CodeBoxSpec::new("form-without-form-create", "自行处理表单数据", "直接使用 FormItem 包装受控控件与提示信息。", "FormItem::new(\"k\", input).status(status).error(err).build(cx)", d_without),
        CodeBoxSpec::new("form-dynamic-rule", "动态校验规则", "勾选框动态切换字段必选属性与实时错误提示。", "FormItem::new(...).required(required).error(err).build(cx)", d_dynamic_rule),
        CodeBoxSpec::new("form-form-dependencies", "校验与字段依赖 (Dependencies)", "密码变更时自动重新验证确认密码依赖规则。", "FormFieldSpec::new().dependencies(vec![\"password\".into()])", d_dependencies),
        CodeBoxSpec::new("form-validate-scroll-to-field", "校验滑动到对应字段 (scrollToFirstError)", "提交验证失败时使用平滑弹簧滚动至首个错误字段并自动聚焦。", "Form::submit_and_scroll(cx, key, &mut model, opts, tx)", d_scroll),
        CodeBoxSpec::new("form-getValueProps-normalize", "字段归一化 (Normalize)", "输入通过 FormFieldSpec::normalize 自动清洗并转为大写存储。", "FormFieldSpec::new().normalize(|v| ...)", d_normalize),
    ]
}
