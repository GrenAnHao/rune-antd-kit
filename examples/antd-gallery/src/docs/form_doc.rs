//! Dedicated 1:1 Official Ant Design v6 documentation for `Form` (all 35 mapped demos
//! in exact `index.zh-CN.md` order).

use antd_rune::prelude::*;
use rune::{El, TextEdit, col, el, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::docs::{mutate_doc, read_doc};
use crate::state::GalleryState;

#[derive(Clone)]
struct ComplexCardItem {
    name: String,
    sub_items: FormListState<(String, String)>,
}

#[derive(Clone)]
struct FormDocLocal {
    // basic
    basic_model: FormModel,
    basic_remember: bool,
    basic_submitted: String,
    // control-hooks
    hooks_model: FormModel,
    hooks_gender: Option<String>,
    hooks_submitted: String,
    // layout
    layout: FormLayout,
    layout_submitted: String,
    // disabled
    form_disabled: bool,
    disabled_transfer: TransferState,
    // variant
    variant: Variant,
    // required-mark
    req_mark: RequiredMark,
    // size
    size: ComponentSize,
    // warning-only
    warning_model: FormModel,
    warning_feedback: String,
    // useWatch
    watch_model: FormModel,
    watch_age: Option<f64>,
    // validate-trigger
    trigger_model: FormModel,
    // validate-only
    validate_only_model: FormModel,
    validate_only_msg: String,
    // form-item-path
    path_model: FormModel,
    path_submitted: String,
    // dynamic lists
    dyn_users: FormListState<(String, String)>,
    drag_users: FormListState<(String, String)>,
    complex_cards: FormListState<ComplexCardItem>,
    // nest-messages
    nest_model: FormModel,
    nest_age: Option<f64>,
    nest_submitted: String,
    // complex-form-control
    complex_ctrl_province: Option<String>,
    complex_ctrl_model: FormModel,
    complex_ctrl_msg: String,
    // customized-form-controls
    custom_price: f64,
    custom_currency: String,
    custom_submitted: String,
    // global-state
    global_model: FormModel,
    // form-context
    context_group: String,
    context_users: Vec<(String, String)>,
    context_modal_open: bool,
    context_modal_age: Option<f64>,
    context_submitted: String,
    // inline-login
    inline_login_model: FormModel,
    inline_login_msg: String,
    // login
    login_model: FormModel,
    login_remember: bool,
    login_msg: String,
    // register
    reg_model: FormModel,
    reg_phone_prefix: String,
    reg_donation: Option<f64>,
    reg_donation_currency: String,
    reg_gender: Option<String>,
    reg_agreement: bool,
    reg_website: String,
    reg_msg: String,
    // advanced-search
    adv_search_expand: bool,
    adv_search_msg: String,
    // form-in-modal
    in_modal_open: bool,
    in_modal_modifier: String,
    in_modal_result: String,
    // time-related-controls
    time_submitted: String,
    // without-form-create
    without_num: f64,
    // dynamic-rule
    dyn_rule_required: bool,
    dyn_rule_model: FormModel,
    dyn_rule_msg: String,
    // form-dependencies
    deps_model: FormModel,
    // validate-scroll-to-field
    scroll_model: FormModel,
    scroll_occupation: Option<String>,
    scroll_msg: String,
    // validate-other
    other_country: Option<String>,
    other_colors: Vec<String>,
    other_num: f64,
    other_switch: bool,
    other_slider: f32,
    other_radio: String,
    other_radio_btn: String,
    other_checks: Vec<String>,
    other_rate: f32,
    other_msg: String,
    // getValueProps-normalize
    normalize_date: Option<CalendarDate>,
    normalize_msg: String,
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
            .with_field(
                "note",
                FormFieldSpec::new().label("Note").rule(FormRule::required()),
            )
            .with_field(
                "gender",
                FormFieldSpec::new().label("Gender").rule(FormRule::required()),
            )
            .with_field(
                "customizeGender",
                FormFieldSpec::new().label("Customize Gender"),
            );

        let warning_model = FormModel::new().with_field(
            "url",
            FormFieldSpec::new()
                .label("URL")
                .rule(FormRule::required())
                .rule(FormRule::url().warning_only(true))
                .rule(FormRule::min_len(6)),
        );

        let watch_model = FormModel::new().with_initial_text("name", "");

        let trigger_model = FormModel::new()
            .with_field(
                "field_a",
                FormFieldSpec::new()
                    .label("Field A")
                    .validate_trigger(vec![ValidateTrigger::OnBlur])
                    .rule(FormRule::max_len(3)),
            )
            .with_field(
                "field_b",
                FormFieldSpec::new()
                    .label("Field B")
                    .validate_trigger(vec![ValidateTrigger::OnChange])
                    .rule(FormRule::max_len(3)),
            )
            .with_field(
                "field_c",
                FormFieldSpec::new()
                    .label("Field C")
                    .validate_first(true)
                    .rule(FormRule::max_len(6))
                    .rule(
                        FormRule::max_len(3)
                            .message("Continue input to exceed 6 chars"),
                    ),
            );

        let validate_only_model = FormModel::new()
            .with_field(
                "name",
                FormFieldSpec::new().label("Name").rule(FormRule::required()),
            )
            .with_field(
                "age",
                FormFieldSpec::new().label("Age").rule(FormRule::required()),
            );

        let path_model = FormModel::new()
            .with_initial_text("user.name.firstName", "")
            .with_initial_text("user.name.lastName", "")
            .with_initial_text("user.age", "");

        let nest_model = FormModel::new()
            .with_messages(
                ValidateMessages::default()
                    .required("${label} is required!")
                    .email("${label} is not a valid email!")
                    .number_min("${label} must be between 0 and 99")
                    .number_max("${label} must be between 0 and 99"),
            )
            .with_field(
                "name",
                FormFieldSpec::new().label("Name").rule(FormRule::required()),
            )
            .with_field(
                "email",
                FormFieldSpec::new().label("Email").rule(FormRule::email()),
            )
            .with_field(
                "age",
                FormFieldSpec::new()
                    .label("Age")
                    .rule(FormRule::min(0.0))
                    .rule(FormRule::max(99.0)),
            )
            .with_field("website", FormFieldSpec::new().label("Website"))
            .with_field("introduction", FormFieldSpec::new().label("Introduction"));

        let complex_ctrl_model = FormModel::new()
            .with_field(
                "username",
                FormFieldSpec::new()
                    .label("Username")
                    .rule(FormRule::required().message("Username is required")),
            )
            .with_field(
                "street",
                FormFieldSpec::new()
                    .label("Street")
                    .rule(FormRule::required().message("Street is required")),
            )
            .with_field(
                "year",
                FormFieldSpec::new().label("Year").rule(FormRule::required()),
            )
            .with_field(
                "month",
                FormFieldSpec::new().label("Month").rule(FormRule::required()),
            );

        let global_model = FormModel::new()
            .with_initial_text("username", "Ant Design")
            .with_initial_text("profile.email", "antd@example.com")
            .with_field(
                "username",
                FormFieldSpec::new()
                    .label("Username")
                    .rule(FormRule::required().message("Username is required!")),
            );

        let inline_login_model = FormModel::new()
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

        let login_model = FormModel::new()
            .with_field(
                "username",
                FormFieldSpec::new()
                    .label("Username")
                    .rule(FormRule::required().message("Please input your Username!")),
            )
            .with_field(
                "password",
                FormFieldSpec::new()
                    .label("Password")
                    .rule(FormRule::required().message("Please input your Password!")),
            );

        let reg_model = FormModel::new()
            .with_field(
                "email",
                FormFieldSpec::new()
                    .label("E-mail")
                    .rule(FormRule::required().message("Please input your E-mail!"))
                    .rule(FormRule::email().message("The input is not valid E-mail!")),
            )
            .with_field(
                "password",
                FormFieldSpec::new()
                    .label("Password")
                    .rule(FormRule::required().message("Please input your password!")),
            )
            .with_field(
                "confirm",
                FormFieldSpec::new()
                    .label("Confirm Password")
                    .dependencies(vec!["password".into()])
                    .rule(FormRule::required().message("Please confirm your password!"))
                    .rule(FormRule::validator(|m, val| {
                        let pwd = m.get_text("password");
                        if val.is_empty() || val.as_str() == pwd {
                            Ok(())
                        } else {
                            Err("The new password that you entered do not match!".into())
                        }
                    })),
            )
            .with_field(
                "nickname",
                FormFieldSpec::new()
                    .label("Nickname")
                    .rule(FormRule::required().message("Please input your nickname!")),
            )
            .with_field(
                "phone",
                FormFieldSpec::new()
                    .label("Phone Number")
                    .rule(FormRule::required().message("Please input your phone number!")),
            )
            .with_field(
                "website",
                FormFieldSpec::new()
                    .label("Website")
                    .rule(FormRule::required().message("Please input website!")),
            )
            .with_field(
                "intro",
                FormFieldSpec::new()
                    .label("Intro")
                    .rule(FormRule::required().message("Please input Intro")),
            )
            .with_field(
                "captcha",
                FormFieldSpec::new()
                    .label("Captcha")
                    .rule(FormRule::required().message("Please input the captcha you got!")),
            );

        let dyn_rule_model = FormModel::new()
            .with_field(
                "username",
                FormFieldSpec::new()
                    .label("Name")
                    .rule(FormRule::required().message("Please input your name")),
            )
            .with_field("nickname", FormFieldSpec::new().label("Nickname"));

        let deps_model = FormModel::new()
            .with_field(
                "password",
                FormFieldSpec::new()
                    .label("Password")
                    .rule(FormRule::required()),
            )
            .with_field(
                "password2",
                FormFieldSpec::new()
                    .label("Confirm Password")
                    .dependencies(vec!["password".into()])
                    .rule(FormRule::required())
                    .rule(FormRule::validator(|m, val| {
                        let pwd = m.get_text("password");
                        if val.is_empty() || val.as_str() == pwd {
                            Ok(())
                        } else {
                            Err("The new password that you entered do not match!".into())
                        }
                    })),
            );

        let scroll_model = FormModel::new()
            .with_field(
                "username",
                FormFieldSpec::new()
                    .label("UserName")
                    .rule(FormRule::required()),
            )
            .with_field(
                "bio",
                FormFieldSpec::new().label("Bio").rule(FormRule::required()),
            );

        let disabled_transfer = TransferState {
            target_keys: vec!["1".into(), "3".into(), "5".into()],
            ..TransferState::default()
        };

        let first_card = ComplexCardItem {
            name: String::new(),
            sub_items: FormListState::new([("".to_owned(), "".to_owned())]),
        };

        Self {
            basic_model,
            basic_remember: true,
            basic_submitted: String::new(),
            hooks_model,
            hooks_gender: None,
            hooks_submitted: String::new(),
            layout: FormLayout::Horizontal,
            layout_submitted: String::new(),
            form_disabled: true,
            disabled_transfer,
            variant: Variant::Filled,
            req_mark: RequiredMark::Optional,
            size: ComponentSize::Middle,
            warning_model,
            warning_feedback: String::new(),
            watch_model,
            watch_age: None,
            trigger_model,
            validate_only_model,
            validate_only_msg: String::new(),
            path_model,
            path_submitted: String::new(),
            dyn_users: FormListState::new([("".to_owned(), "".to_owned())]),
            drag_users: FormListState::new([
                ("Alice".to_owned(), "Wang".to_owned()),
                ("Bob".to_owned(), "Chen".to_owned()),
                ("Carol".to_owned(), "Li".to_owned()),
            ]),
            complex_cards: FormListState::new([first_card]),
            nest_model,
            nest_age: None,
            nest_submitted: String::new(),
            complex_ctrl_province: None,
            complex_ctrl_model,
            complex_ctrl_msg: String::new(),
            custom_price: 0.0,
            custom_currency: "rmb".into(),
            custom_submitted: String::new(),
            global_model,
            context_group: String::new(),
            context_users: Vec::new(),
            context_modal_open: false,
            context_modal_age: None,
            context_submitted: String::new(),
            inline_login_model,
            inline_login_msg: String::new(),
            login_model,
            login_remember: true,
            login_msg: String::new(),
            reg_model,
            reg_phone_prefix: "86".into(),
            reg_donation: None,
            reg_donation_currency: "USD".into(),
            reg_gender: Some("male".into()),
            reg_agreement: false,
            reg_website: String::new(),
            reg_msg: String::new(),
            adv_search_expand: false,
            adv_search_msg: String::new(),
            in_modal_open: false,
            in_modal_modifier: "public".into(),
            in_modal_result: String::new(),
            time_submitted: String::new(),
            without_num: 11.0,
            dyn_rule_required: false,
            dyn_rule_model,
            dyn_rule_msg: String::new(),
            deps_model,
            scroll_model,
            scroll_occupation: None,
            scroll_msg: String::new(),
            other_country: None,
            other_colors: Vec::new(),
            other_num: 3.0,
            other_switch: false,
            other_slider: 0.0,
            other_radio: String::new(),
            other_radio_btn: String::new(),
            other_checks: vec!["A".into(), "B".into()],
            other_rate: 3.5,
            other_msg: String::new(),
            normalize_date: Some(CalendarDate::new(2024, 1, 1)),
            normalize_msg: String::new(),
        }
    }
}

fn sync_model(
    st: &mut GalleryState,
    pick: fn(&mut FormDocLocal) -> &mut FormModel,
    input_key: &str,
    field: &str,
) {
    let txt = read_uncontrolled_input(&st.store, "doc/form", input_key);
    mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
        pick(l).on_value_change(field, FormValue::Text(txt), &AntLocale::en_us());
    });
}

fn bound_input(
    input_key: &'static str,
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
    inp.build(cx)
}

fn bound_password(
    input_key: &'static str,
    field: &'static str,
    placeholder: &str,
    prefix: Option<&'static rune::Icon>,
    model: &FormModel,
    pick: fn(&mut FormDocLocal) -> &mut FormModel,
    cx: &UiCtx,
) -> El {
    let seed = TextEdit::new(model.get_text(field));
    let mut inp = PasswordInput::new(input_key, &seed, false)
        .placeholder(placeholder)
        .on_change(move |st: &mut GalleryState, _| sync_model(st, pick, input_key, field));
    if let Some(ic) = prefix {
        inp = inp.prefix_icon(ic);
    }
    inp.build(cx)
}

fn code_pre_box(content: String, max_w: Option<f32>, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let mut card = el()
        .w_full()
        .padding(12.0)
        .radius(theme.border_radius)
        .fill(theme.color_fill_alter)
        .child(
            text(content)
                .font(theme.font_code())
                .color(theme.color_text_secondary),
        );
    if let Some(mw) = max_w {
        card = card.max_w(mw);
    }
    card
}

fn status_note(msg: &str, cx: &UiCtx) -> Option<El> {
    let theme = cx.theme();
    (!msg.is_empty()).then(|| {
        text(msg.to_owned())
            .font(theme.font_sm())
            .color(theme.color_text_secondary)
    })
}

fn sample_residences() -> Vec<CascaderNode> {
    vec![
        CascaderNode::new("zhejiang", "Zhejiang").children(vec![
            CascaderNode::new("hangzhou", "Hangzhou").children(vec![
                CascaderNode::new("xihu", "West Lake"),
            ]),
        ]),
        CascaderNode::new("jiangsu", "Jiangsu").children(vec![
            CascaderNode::new("nanjing", "Nanjing").children(vec![
                CascaderNode::new("zhonghuamen", "Zhong Hua Men"),
            ]),
        ]),
    ]
}

fn sample_tree_select_data() -> Vec<TreeNode> {
    vec![
        TreeNode::new("light", "Light")
            .children(vec![TreeNode::new("bamboo", "Bamboo")]),
    ]
}

fn sample_transfer_items() -> Vec<TransferItem> {
    (0..20)
        .map(|i| TransferItem::new(i.to_string(), format!("Content {}", i + 1)))
        .collect()
}

fn sample_disabled_tree() -> Vec<TreeNode> {
    vec![
        TreeNode::new("0-0", "Parent 1").children(vec![
            TreeNode::new("0-0-0", "Child 1-1").children(vec![
                TreeNode::new("0-0-0-0", "Grandchild 1-1-1"),
            ]),
            TreeNode::new("0-0-1", "Child 1-2"),
        ]),
        TreeNode::new("0-1", "Parent 2").children(vec![
            TreeNode::new("0-1-0", "Child 2-1"),
        ]),
    ]
}

pub fn doc_form(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let loc = read_doc::<FormDocLocal>(cx, "form");
    let mut specs = Vec::with_capacity(35);
    specs.extend(build_group_layout(&loc, cx));
    specs.extend(build_group_validation(&loc, cx));
    specs.extend(build_group_dynamic(&loc, cx));
    specs.extend(build_group_realworld(&loc, cx));
    specs.extend(build_group_final(&loc, cx));

    render_doc_page(
        meta,
        s,
        cx,
        false,
        specs,
        vec![
            ApiRow::new("layout", "表单布局模式，horizontal 在窄屏 (<576px) 自动转为 vertical", "FormLayout (Horizontal | Vertical | Inline)", "Horizontal"),
            ApiRow::new("label_col / wrapper_col", "24 栅格列宽配置（Form 默认或 FormItem 覆写）", "u8 (1..=24)", "-"),
            ApiRow::new("wrapper_offset", "控件列左侧偏移栅格数（匹配 wrapperCol.offset）", "u8 (0..=23)", "0"),
            ApiRow::new("label_null", "等同官方 label={null}，无标签时自动对齐控件列", "bool", "false"),
            ApiRow::new("label_width", "固定标签列像素宽度（优先级高于 label_col）", "f32", "-"),
            ApiRow::new("label_align / label_wrap", "标签文本对齐方式与超长自动换行", "FormLabelAlign / bool", "End / false"),
            ApiRow::new("colon", "是否显示水平布局标签后的冒号（自动去除重复冒号）", "bool", "true"),
            ApiRow::new("variant", "表单控件变体并向下级联到 15 类录入控件", "Variant (Outlined | Filled | Borderless | Underlined)", "Outlined"),
            ApiRow::new("size / disabled", "通过 FieldScope 向下级联尺寸与禁用状态", "ComponentSize / bool", "Middle / false"),
            ApiRow::new("required_mark", "必选/可选/隐藏/自定义标签标记样式", "RequiredMark", "Default"),
            ApiRow::new("max_width", "表单容器最大宽度", "f32", "-"),
            ApiRow::new("scroll_height / scroll_to_first_error", "内置滚动容器及校验失败平滑滚动至首个错误字段", "f32 / bool", "- / false"),
            ApiRow::new("FormItem::render", "延迟构建控件以继承 Form 变体、尺寸、禁用与 Inline 宽度", "FnOnce(&UiCtx) -> El", "-"),
            ApiRow::new("FormList::draggable", "启用 FormList 拖拽排序与 Escape 回滚", "bool", "false"),
            ApiRow::new("FormFieldSpec::dependencies", "关联依赖字段变更触发重新校验", "Vec<String>", "[]"),
            ApiRow::new("parts", "FormPart / FormItemPart 插槽扩展", "PartModifiers", "默认空"),
        ],
        vec![
            TokenRow::new("labelColor", "表单项标签颜色（colorTextHeading）", "Color", "rgba(0,0,0,0.88)"),
            TokenRow::new("labelFontSize", "标签字号", "f32", "14"),
            TokenRow::new("labelHeight", "标签行高", "f32", "32"),
            TokenRow::new("itemMarginBottom", "表单项底部间距", "f32", "24"),
            TokenRow::new("labelColonMarginInlineEnd", "冒号右侧间距", "f32", "8"),
            TokenRow::new("verticalLabelPadding", "垂直布局标签内边距", "f32", "0 0 8px"),
        ],
    )
}

// 1-9: Basic, Control Hooks, Layout, Multiple, Disabled, Variant, Required Mark, Size, Label Wrap
fn build_group_layout(loc: &FormDocLocal, cx: &UiCtx) -> Vec<CodeBoxSpec> {
    // 1. form-basic
    let b_u = loc.basic_model.clone();
    let b_p = loc.basic_model.clone();
    let b_rem = loc.basic_remember;
    let d_basic = col()
        .w_full()
        .gap(8.0)
        .child(
            Form::new()
                .key("f-basic")
                .layout(FormLayout::Horizontal)
                .label_col(8)
                .wrapper_col(16)
                .max_width(600.0)
                .add_item(
                    FormItem::render("f-b-u", move |fcx| {
                        bound_input("f-b-u-in", "username", "", None, &b_u, |l| &mut l.basic_model, fcx)
                    })
                    .label("Username")
                    .name("username")
                    .required(true)
                    .bind_model(&loc.basic_model),
                )
                .add_item(
                    FormItem::render("f-b-p", move |fcx| {
                        bound_password("f-b-p-in", "password", "", None, &b_p, |l| &mut l.basic_model, fcx)
                    })
                    .label("Password")
                    .name("password")
                    .required(true)
                    .bind_model(&loc.basic_model),
                )
                .add_item(
                    FormItem::render("f-b-rem-item", move |fcx| {
                        Checkbox::new("f-b-rem", b_rem)
                            .label("Remember me")
                            .on_change(|st: &mut GalleryState| {
                                mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                    l.basic_remember = !l.basic_remember;
                                });
                            })
                            .build(fcx)
                    })
                    .label_null(),
                )
                .add_item(
                    FormItem::render("f-b-sub-item", |fcx| {
                        Button::new("Submit")
                            .key("f-basic-submit")
                            .primary()
                            .on_press(|st: &mut GalleryState| {
                                mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                    l.basic_submitted = match l.basic_model.validate_all(&AntLocale::en_us()) {
                                        Ok(()) => format!(
                                            "Success: username={}, remember={}",
                                            l.basic_model.get_text("username"),
                                            l.basic_remember
                                        ),
                                        Err(_) => "Failed: please check required fields.".into(),
                                    };
                                });
                            })
                            .build(fcx)
                    })
                    .label_null(),
                )
                .build(cx),
        )
        .children(status_note(&loc.basic_submitted, cx));

    // 2. form-control-hooks
    let h_note = loc.hooks_model.clone();
    let h_gender = loc.hooks_gender.clone();
    let h_cust = loc.hooks_model.clone();
    let is_other_gender = loc.hooks_gender.as_deref() == Some("other");
    let mut f_hooks = Form::new()
        .key("f-hooks")
        .layout(FormLayout::Horizontal)
        .label_col(8)
        .wrapper_col(16)
        .max_width(600.0)
        .add_item(
            FormItem::render("f-hk-note", move |fcx| {
                bound_input("f-hk-note-in", "note", "", None, &h_note, |l| &mut l.hooks_model, fcx)
            })
            .label("Note")
            .name("note")
            .required(true)
            .bind_model(&loc.hooks_model),
        )
        .add_item(
            FormItem::render("f-hk-gender", move |fcx| {
                Select::new(
                    "f-hk-gender-sel",
                    vec![
                        SelectOption::new("male", "male"),
                        SelectOption::new("female", "female"),
                        SelectOption::new("other", "other"),
                    ],
                )
                .value(h_gender.as_deref())
                .allow_clear(true)
                .placeholder("Select a option and change input text above")
                .on_choose(|st: &mut GalleryState, val, _| {
                    let note = match val {
                        "male" => "Hi, man!",
                        "female" => "Hi, lady!",
                        "other" => "Hi there!",
                        _ => "",
                    };
                    if !note.is_empty() {
                        write_uncontrolled_input(&st.store, "doc/form", "f-hk-note-in", note);
                    }
                    let v_owned = val.to_owned();
                    mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                        l.hooks_gender = Some(v_owned.clone());
                        l.hooks_model.on_value_change("gender", FormValue::Text(v_owned), &AntLocale::en_us());
                        if !note.is_empty() {
                            l.hooks_model.on_value_change("note", FormValue::Text(note.into()), &AntLocale::en_us());
                        }
                    });
                })
                .on_clear(|st: &mut GalleryState, _| {
                    mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                        l.hooks_gender = None;
                        l.hooks_model.on_value_change("gender", FormValue::Empty, &AntLocale::en_us());
                    });
                })
                .build(fcx)
            })
            .label("Gender")
            .name("gender")
            .required(true)
            .bind_model(&loc.hooks_model),
        );
    if is_other_gender {
        f_hooks = f_hooks.add_item(
            FormItem::render("f-hk-cust", move |fcx| {
                bound_input(
                    "f-hk-cust-in",
                    "customizeGender",
                    "",
                    None,
                    &h_cust,
                    |l| &mut l.hooks_model,
                    fcx,
                )
            })
            .label("Customize Gender")
            .name("customizeGender")
            .required(true)
            .bind_model(&loc.hooks_model),
        );
    }
    let d_hooks = col()
        .w_full()
        .gap(8.0)
        .child(
            f_hooks
                .add_item(
                    FormItem::render("f-hk-actions", |fcx| {
                        row()
                            .gap(8.0)
                            .center_y()
                            .child(
                                Button::new("Submit")
                                    .key("f-hk-submit")
                                    .primary()
                                    .on_press(|st: &mut GalleryState| {
                                        mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                            if l.hooks_gender.as_deref() == Some("other") {
                                                l.hooks_model.register_field(
                                                    "customizeGender",
                                                    FormFieldSpec::new()
                                                        .label("Customize Gender")
                                                        .rule(FormRule::required()),
                                                );
                                            } else {
                                                l.hooks_model.register_field(
                                                    "customizeGender",
                                                    FormFieldSpec::new().label("Customize Gender"),
                                                );
                                            }
                                            l.hooks_submitted = match l.hooks_model.validate_all(&AntLocale::en_us()) {
                                                Ok(()) => format!(
                                                    "Submitted: note=\"{}\", gender={}",
                                                    l.hooks_model.get_text("note"),
                                                    l.hooks_gender.as_deref().unwrap_or("")
                                                ),
                                                Err(_) => "Please complete required fields.".into(),
                                            };
                                        });
                                    })
                                    .build(fcx),
                            )
                            .child(
                                Button::new("Reset")
                                    .key("f-hk-reset")
                                    .on_press(|st: &mut GalleryState| {
                                        write_uncontrolled_input(&st.store, "doc/form", "f-hk-note-in", "");
                                        write_uncontrolled_input(&st.store, "doc/form", "f-hk-cust-in", "");
                                        mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                            l.hooks_gender = None;
                                            l.hooks_model.reset_fields();
                                            l.hooks_submitted.clear();
                                        });
                                    })
                                    .build(fcx),
                            )
                            .child(
                                Button::new("Fill form")
                                    .key("f-hk-fill")
                                    .link_btn()
                                    .on_press(|st: &mut GalleryState| {
                                        write_uncontrolled_input(&st.store, "doc/form", "f-hk-note-in", "Hello world!");
                                        mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                            l.hooks_gender = Some("male".into());
                                            l.hooks_model.on_value_change("note", FormValue::Text("Hello world!".into()), &AntLocale::en_us());
                                            l.hooks_model.on_value_change("gender", FormValue::Text("male".into()), &AntLocale::en_us());
                                            l.hooks_submitted.clear();
                                        });
                                    })
                                    .build(fcx),
                            )
                    })
                    .wrapper_offset(8)
                    .wrapper_col(16),
                )
                .build(cx),
        )
        .children(status_note(&loc.hooks_submitted, cx));

    // 3. form-layout
    let cur_lay_k = match loc.layout {
        FormLayout::Vertical => "vertical",
        FormLayout::Inline => "inline",
        FormLayout::Horizontal => "horizontal",
    };
    let mut f_layout = Form::new().key("f-doc-layout").layout(loc.layout);
    if loc.layout != FormLayout::Inline {
        f_layout = f_layout.max_width(600.0);
    }
    let d_layout = col()
        .w_full()
        .gap(8.0)
        .child(
            f_layout
                .add_item(
                    FormItem::render("f-doc-lay-sel", move |fcx| {
                        RadioGroup::new(
                            "f-doc-lay-rg",
                            vec![
                                ChoiceOption::new("horizontal", "Horizontal"),
                                ChoiceOption::new("vertical", "Vertical"),
                                ChoiceOption::new("inline", "Inline"),
                            ],
                            cur_lay_k,
                        )
                        .option_type(RadioOptionType::Button)
                        .on_change(|st: &mut GalleryState, v, _| {
                            mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                l.layout = match v {
                                    "vertical" => FormLayout::Vertical,
                                    "inline" => FormLayout::Inline,
                                    _ => FormLayout::Horizontal,
                                };
                            });
                        })
                        .build(fcx)
                    })
                    .label("Form Layout"),
                )
                .add_item(
                    FormItem::render("f-doc-fa", |fcx| {
                        let ed = TextEdit::default();
                        Input::new("f-doc-fa-in", &ed)
                            .placeholder("input placeholder")
                            .build(fcx)
                    })
                    .label("Field A"),
                )
                .add_item(
                    FormItem::render("f-doc-fb", |fcx| {
                        let ed = TextEdit::default();
                        Input::new("f-doc-fb-in", &ed)
                            .placeholder("input placeholder")
                            .build(fcx)
                    })
                    .label("Field B"),
                )
                .add_item(FormItem::render("f-doc-sub", |fcx| {
                    Button::new("Submit")
                        .key("f-doc-lay-submit")
                        .primary()
                        .on_press(|st: &mut GalleryState| {
                            let fa = read_uncontrolled_input(&st.store, "doc/form", "f-doc-fa-in");
                            let fb = read_uncontrolled_input(&st.store, "doc/form", "f-doc-fb-in");
                            mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                l.layout_submitted = format!("Layout={:?}, A=\"{fa}\", B=\"{fb}\"", l.layout);
                            });
                        })
                        .build(fcx)
                }))
                .build(cx),
        )
        .children(status_note(&loc.layout_submitted, cx));

    // 4. form-layout-multiple
    let d_layout_multi = col()
        .w_full()
        .gap(8.0)
        .child(
            Form::new()
                .key("f-multi-layout-h")
                .layout(FormLayout::Horizontal)
                .add_item(
                    FormItem::render("f-ml-1", |fcx| {
                        let ed = TextEdit::default();
                        Input::new("f-ml-1-in", &ed).build(fcx)
                    })
                    .label("horizontal")
                    .required(true)
                    .label_col(4)
                    .wrapper_col(20),
                )
                .add_item(
                    FormItem::render("f-ml-2", |fcx| {
                        let ed = TextEdit::default();
                        Input::new("f-ml-2-in", &ed).build(fcx)
                    })
                    .layout(FormLayout::Vertical)
                    .label("vertical")
                    .required(true),
                )
                .add_item(
                    FormItem::render("f-ml-3", |fcx| {
                        let ed = TextEdit::default();
                        Input::new("f-ml-3-in", &ed).build(fcx)
                    })
                    .layout(FormLayout::Vertical)
                    .label("vertical2")
                    .required(true),
                )
                .build(cx),
        )
        .child(Divider::new().build(cx))
        .child(
            Form::new()
                .key("f-multi-layout-v")
                .layout(FormLayout::Vertical)
                .add_item(
                    FormItem::render("f-ml-4", |fcx| {
                        let ed = TextEdit::default();
                        Input::new("f-ml-4-in", &ed).build(fcx)
                    })
                    .label("vertical")
                    .required(true),
                )
                .add_item(
                    FormItem::render("f-ml-5", |fcx| {
                        let ed = TextEdit::default();
                        Input::new("f-ml-5-in", &ed).build(fcx)
                    })
                    .label("vertical2")
                    .required(true),
                )
                .add_item(
                    FormItem::render("f-ml-6", |fcx| {
                        let ed = TextEdit::default();
                        Input::new("f-ml-6-in", &ed).build(fcx)
                    })
                    .layout(FormLayout::Horizontal)
                    .label("horizontal")
                    .required(true)
                    .label_col(4)
                    .wrapper_col(20),
                )
                .build(cx),
        );

    // 5. form-disabled
    let dis_tr_state = loc.disabled_transfer.clone();
    let d_disabled = col()
        .w_full()
        .max_w(600.0)
        .gap(12.0)
        .child(
            Checkbox::new("f-doc-dis-chk", loc.form_disabled)
                .label("Form disabled")
                .on_change(|st: &mut GalleryState| {
                    mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                        l.form_disabled = !l.form_disabled;
                    });
                })
                .build(cx),
        )
        .child(
            Form::new()
                .key("f-doc-dis")
                .layout(FormLayout::Horizontal)
                .label_col(4)
                .wrapper_col(14)
                .max_width(600.0)
                .disabled(loc.form_disabled)
                .add_item(
                    FormItem::render("f-dis-chk", |fcx| {
                        Checkbox::new("f-dis-c", false).label("Checkbox").build(fcx)
                    })
                    .label("Checkbox"),
                )
                .add_item(
                    FormItem::render("f-dis-rad", |fcx| {
                        RadioGroup::new(
                            "f-dis-r",
                            vec![ChoiceOption::new("apple", "Apple"), ChoiceOption::new("pear", "Pear")],
                            "",
                        )
                        .build(fcx)
                    })
                    .label("Radio"),
                )
                .add_item(
                    FormItem::render("f-dis-in", |fcx| {
                        let ed = TextEdit::default();
                        Input::new("f-dis-i", &ed).build(fcx)
                    })
                    .label("Input"),
                )
                .add_item(
                    FormItem::render("f-dis-sel", |fcx| {
                        Select::new("f-dis-se", vec![SelectOption::new("demo", "Demo")]).build(fcx)
                    })
                    .label("Select"),
                )
                .add_item(
                    FormItem::render("f-dis-ts", |fcx| {
                        TreeSelect::new("f-dis-ts-ctrl", sample_tree_select_data()).build(fcx)
                    })
                    .label("TreeSelect"),
                )
                .add_item(
                    FormItem::render("f-dis-cas", |fcx| {
                        Cascader::new("f-dis-ca", sample_residences(), Vec::new()).build(fcx)
                    })
                    .label("Cascader"),
                )
                .add_item(
                    FormItem::render("f-dis-dp", |fcx| {
                        DatePicker::new("f-dis-dp-ctrl", None, CalendarDate::new(2026, 12, 15))
                            .build(fcx)
                    })
                    .label("DatePicker"),
                )
                .add_item(
                    FormItem::render("f-dis-rp", |fcx| {
                        RangePicker::new("f-dis-rp-ctrl", None, None, CalendarDate::new(2026, 12, 15))
                            .build(fcx)
                    })
                    .label("RangePicker"),
                )
                .add_item(
                    FormItem::render("f-dis-num", |fcx| {
                        InputNumber::new_opt("f-dis-n", None).build(fcx)
                    })
                    .label("InputNumber"),
                )
                .add_item(
                    FormItem::render("f-dis-ta", |fcx| {
                        let ed = TextEdit::default();
                        TextArea::new("f-dis-ta-ctrl", &ed).rows(4).build(fcx)
                    })
                    .label("TextArea"),
                )
                .add_item(
                    FormItem::render("f-dis-sw", |fcx| {
                        Switch::new("f-dis-s", false).build(fcx)
                    })
                    .label("Switch"),
                )
                .add_item(
                    FormItem::render("f-dis-up", |fcx| {
                        Upload::new("f-dis-up-ctrl", Vec::new())
                            .picture_card()
                            .show_upload_list(false)
                            .button_text("Upload")
                            .build(fcx)
                    })
                    .label("Upload"),
                )
                .add_item(
                    FormItem::render("f-dis-btn", |fcx| {
                        Button::new("Button").key("f-dis-btn-ctrl").build(fcx)
                    })
                    .label("Button"),
                )
                .add_item(
                    FormItem::render("f-dis-sld", |fcx| {
                        Slider::new("f-dis-sld-ctrl", 0.0).build(fcx)
                    })
                    .label("Slider"),
                )
                .add_item(
                    FormItem::render("f-dis-cp", |fcx| {
                        ColorPicker::new("f-dis-cp-ctrl", fcx.theme().primary.base).build(fcx)
                    })
                    .label("ColorPicker"),
                )
                .add_item(
                    FormItem::render("f-dis-rate", |fcx| {
                        Rate::new("f-dis-rate-ctrl", 0.0).build(fcx)
                    })
                    .label("Rate"),
                )
                .add_item(
                    FormItem::render("f-dis-men", |fcx| {
                        let ed = TextEdit::new("@afc163");
                        Mentions::new("f-dis-men-ctrl", &ed, vec!["afc163".into(), "zombieJ".into()])
                            .build(fcx)
                    })
                    .label("Mentions"),
                )
                .add_item(
                    FormItem::render("f-dis-tr", move |fcx| {
                        Transfer::new("f-dis-tr-ctrl", sample_transfer_items())
                            .on_toggle_item(|st: &mut GalleryState, right, k, _| {
                                mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                    if right {
                                        l.disabled_transfer.toggle_right(k);
                                    } else {
                                        l.disabled_transfer.toggle_left(k);
                                    }
                                });
                            })
                            .on_move(|st: &mut GalleryState, to_right, _| {
                                mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                    if to_right {
                                        l.disabled_transfer.move_to_right();
                                    } else {
                                        l.disabled_transfer.move_to_left();
                                    }
                                });
                            })
                            .build(&dis_tr_state, fcx)
                    })
                    .label("Transfer"),
                )
                .add_item(
                    FormItem::render("f-dis-tree", |fcx| {
                        Tree::new("f-dis-tree-ctrl", sample_disabled_tree())
                            .checkable(true)
                            .expanded(vec!["0-0".into(), "0-1".into()])
                            .selected_keys(vec!["0-0-0".into(), "0-1-0".into()])
                            .checked(vec!["0-0-0-0".into(), "0-1-0".into()])
                            .build(fcx)
                    })
                    .label("Tree"),
                )
                .build(cx),
        );

    // 6. form-variant (cascade Form::variant to all child fields!)
    let cur_var_k = match loc.variant {
        Variant::Outlined => "outlined",
        Variant::Filled => "filled",
        Variant::Borderless => "borderless",
        Variant::Underlined => "underlined",
    };
    let d_variant = Form::new()
        .key("f-doc-var")
        .layout(FormLayout::Horizontal)
        .label_col(6)
        .wrapper_col(14)
        .max_width(600.0)
        .variant(loc.variant)
        .add_item(
            FormItem::render("f-var-seg-item", move |fcx| {
                Segmented::new(
                    "f-var-seg",
                    vec![
                        SegmentedOption::new("outlined", "outlined"),
                        SegmentedOption::new("filled", "filled"),
                        SegmentedOption::new("borderless", "borderless"),
                        SegmentedOption::new("underlined", "underlined"),
                    ],
                    cur_var_k,
                )
                .on_change(|st: &mut GalleryState, v, _| {
                    mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                        l.variant = match v {
                            "outlined" => Variant::Outlined,
                            "borderless" => Variant::Borderless,
                            "underlined" => Variant::Underlined,
                            _ => Variant::Filled,
                        };
                    });
                })
                .build(fcx)
            })
            .label("Form variant"),
        )
        .add_item(
            FormItem::render("f-var-in", |fcx| {
                let ed = TextEdit::default();
                Input::new("f-var-in-ctrl", &ed).build(fcx)
            })
            .label("Input")
            .required(true),
        )
        .add_item(
            FormItem::render("f-var-num", |fcx| {
                InputNumber::new_opt("f-var-num-ctrl", None).block(true).build(fcx)
            })
            .label("InputNumber")
            .required(true),
        )
        .add_item(
            FormItem::render("f-var-ta", |fcx| {
                let ed = TextEdit::default();
                TextArea::new("f-var-ta-ctrl", &ed).build(fcx)
            })
            .label("TextArea")
            .required(true),
        )
        .add_item(
            FormItem::render("f-var-men", |fcx| {
                let ed = TextEdit::default();
                Mentions::new("f-var-men-ctrl", &ed, vec!["afc163".into(), "zombieJ".into()])
                    .build(fcx)
            })
            .label("Mentions")
            .required(true),
        )
        .add_item(
            FormItem::render("f-var-sel", |fcx| {
                Select::new("f-var-sel-ctrl", vec![SelectOption::new("demo", "Demo")]).build(fcx)
            })
            .label("Select")
            .required(true),
        )
        .add_item(
            FormItem::render("f-var-cas", |fcx| {
                Cascader::new("f-var-cas-ctrl", sample_residences(), Vec::new()).build(fcx)
            })
            .label("Cascader")
            .required(true),
        )
        .add_item(
            FormItem::render("f-var-ts", |fcx| {
                TreeSelect::new("f-var-ts-ctrl", sample_tree_select_data()).build(fcx)
            })
            .label("TreeSelect")
            .required(true),
        )
        .add_item(
            FormItem::render("f-var-dp", |fcx| {
                DatePicker::new("f-var-dp-ctrl", None, CalendarDate::new(2026, 12, 15)).build(fcx)
            })
            .label("DatePicker")
            .required(true),
        )
        .add_item(
            FormItem::render("f-var-rp", |fcx| {
                RangePicker::new("f-var-rp-ctrl", None, None, CalendarDate::new(2026, 12, 15))
                    .build(fcx)
            })
            .label("RangePicker")
            .required(true),
        )
        .add_item(
            FormItem::render("f-var-sub", |fcx| {
                Button::new("Submit").key("f-var-submit").primary().build(fcx)
            })
            .label_null(),
        )
        .build(cx);

    // 7. form-required-mark
    let cur_rm_k = match loc.req_mark {
        RequiredMark::Default => "default",
        RequiredMark::Optional => "optional",
        RequiredMark::Hidden => "hidden",
        RequiredMark::Customize => "customize",
    };
    let d_req_mark = Form::new()
        .key("f-doc-req")
        .layout(FormLayout::Vertical)
        .required_mark(loc.req_mark)
        .add_item(
            FormItem::render("f-rm-mode", move |fcx| {
                RadioGroup::new(
                    "f-rm-rg",
                    vec![
                        ChoiceOption::new("default", "Default"),
                        ChoiceOption::new("optional", "Optional"),
                        ChoiceOption::new("hidden", "Hidden"),
                        ChoiceOption::new("customize", "Customize"),
                    ],
                    cur_rm_k,
                )
                .option_type(RadioOptionType::Button)
                .on_change(|st: &mut GalleryState, v, _| {
                    mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                        l.req_mark = match v {
                            "optional" => RequiredMark::Optional,
                            "hidden" => RequiredMark::Hidden,
                            "customize" => RequiredMark::Customize,
                            _ => RequiredMark::Default,
                        };
                    });
                })
                .build(fcx)
            })
            .label("Required Mark"),
        )
        .add_item(
            FormItem::render("f-rm-a", |fcx| {
                let ed = TextEdit::default();
                Input::new("f-rm-a-in", &ed)
                    .placeholder("input placeholder")
                    .build(fcx)
            })
            .label("Field A")
            .required(true)
            .tooltip("This is a required field"),
        )
        .add_item(
            FormItem::render("f-rm-b", |fcx| {
                let ed = TextEdit::default();
                Input::new("f-rm-b-in", &ed)
                    .placeholder("input placeholder")
                    .build(fcx)
            })
            .label("Field B")
            .required(false)
            .tooltip("Tooltip with customize icon"),
        )
        .add_item(FormItem::render("f-rm-sub", |fcx| {
            Button::new("Submit").key("f-rm-submit").primary().build(fcx)
        }))
        .build(cx);

    // 8. form-size
    let cur_sz_k = match loc.size {
        ComponentSize::Small => "small",
        ComponentSize::Large => "large",
        ComponentSize::Middle => "medium",
    };
    let d_size = Form::new()
        .key("f-doc-size")
        .layout(FormLayout::Horizontal)
        .label_col(4)
        .wrapper_col(14)
        .max_width(600.0)
        .size(loc.size)
        .add_item(
            FormItem::render("f-sz-mode", move |fcx| {
                RadioGroup::new(
                    "f-sz-rg",
                    vec![
                        ChoiceOption::new("small", "Small"),
                        ChoiceOption::new("medium", "Medium"),
                        ChoiceOption::new("large", "Large"),
                    ],
                    cur_sz_k,
                )
                .option_type(RadioOptionType::Button)
                .on_change(|st: &mut GalleryState, v, _| {
                    mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                        l.size = match v {
                            "small" => ComponentSize::Small,
                            "large" => ComponentSize::Large,
                            _ => ComponentSize::Middle,
                        };
                    });
                })
                .build(fcx)
            })
            .label("Form Size"),
        )
        .add_item(
            FormItem::render("f-sz-in", |fcx| {
                let ed = TextEdit::default();
                Input::new("f-sz-in-ctrl", &ed).build(fcx)
            })
            .label("Input"),
        )
        .add_item(
            FormItem::render("f-sz-sel", |fcx| {
                Select::new("f-sz-sel-ctrl", vec![SelectOption::new("demo", "Demo")]).build(fcx)
            })
            .label("Select"),
        )
        .add_item(
            FormItem::render("f-sz-ts", |fcx| {
                TreeSelect::new("f-sz-ts-ctrl", sample_tree_select_data()).build(fcx)
            })
            .label("TreeSelect"),
        )
        .add_item(
            FormItem::render("f-sz-cas", |fcx| {
                Cascader::new("f-sz-cas-ctrl", sample_residences(), Vec::new()).build(fcx)
            })
            .label("Cascader"),
        )
        .add_item(
            FormItem::render("f-sz-dp", |fcx| {
                DatePicker::new("f-sz-dp-ctrl", None, CalendarDate::new(2026, 12, 15)).build(fcx)
            })
            .label("DatePicker"),
        )
        .add_item(
            FormItem::render("f-sz-num", |fcx| {
                InputNumber::new_opt("f-sz-num-ctrl", None).build(fcx)
            })
            .label("InputNumber"),
        )
        .add_item(
            FormItem::render("f-sz-sw", |fcx| {
                Switch::new("f-sz-sw-ctrl", false).build(fcx)
            })
            .label("Switch"),
        )
        .add_item(
            FormItem::render("f-sz-btn", |fcx| {
                Button::new("Button").key("f-sz-btn-ctrl").build(fcx)
            })
            .label("Button"),
        )
        .build(cx);

    // 9. form-layout-can-wrap
    let d_label_wrap = Form::new()
        .key("f-wrap")
        .layout(FormLayout::Horizontal)
        .label_width(110.0)
        .label_align(FormLabelAlign::Start)
        .label_wrap(true)
        .colon(false)
        .max_width(600.0)
        .add_item(
            FormItem::render("f-wr-1", |fcx| {
                let ed = TextEdit::default();
                Input::new("f-wr-1-in", &ed).build(fcx)
            })
            .label("Normal label")
            .required(true),
        )
        .add_item(
            FormItem::render("f-wr-2", |fcx| {
                let ed = TextEdit::default();
                Input::new("f-wr-2-in", &ed).build(fcx)
            })
            .label("A super long label text")
            .required(true),
        )
        .add_item(
            FormItem::render("f-wr-3", |fcx| {
                let ed = TextEdit::default();
                Input::new("f-wr-3-in", &ed).build(fcx)
            })
            .label("A super long label text"),
        )
        .add_item(
            FormItem::render("f-wr-sub", |fcx| {
                Button::new("Submit").key("f-wr-submit").primary().build(fcx)
            })
            .label(" "),
        )
        .build(cx);

    vec![
        CodeBoxSpec::new(
            "form-basic",
            "基本使用",
            "基本的表单数据域控制展示，包含布局、初始化、验证、提交与 label={null} 对齐。",
            "Form::new().layout(FormLayout::Horizontal).label_col(8).wrapper_col(16).max_width(600.0)",
            d_basic,
        ),
        CodeBoxSpec::new(
            "form-control-hooks",
            "表单方法调用",
            "通过 FormModel 实现下拉联动、条件字段显示、重置与填充表单值。",
            "model.on_value_change(...); model.reset_fields();",
            d_hooks,
        ),
        CodeBoxSpec::new(
            "form-layout",
            "表单布局",
            "表单有三种布局。horizontal 布局默认会在视口宽度不超过 575px 时将标签和控件上下排列，以适应窄屏。",
            "Form::new().layout(layout).add_item(FormItem::render(...)).build(cx)",
            d_layout,
        ),
        CodeBoxSpec::new(
            "form-layout-multiple",
            "表单混合布局",
            "支持整体 Horizontal 内嵌入 Vertical 项，或整体 Vertical 内嵌入带 label_col/wrapper_col 的 Horizontal 项。",
            "FormItem::render(...).layout(FormLayout::Horizontal).label_col(4).wrapper_col(20)",
            d_layout_multi,
        ),
        CodeBoxSpec::new(
            "form-disabled",
            "表单禁用",
            "设置表单 disabled，通过 FieldScope 向下级联禁用所有录入控件。",
            "Form::new().label_col(4).wrapper_col(14).disabled(disabled).build(cx)",
            d_disabled,
        ),
        CodeBoxSpec::new(
            "form-variant",
            "表单变体",
            "通过 Form::variant 统一设置表单内所有控件的视觉变体（Outlined / Filled / Borderless / Underlined）。",
            "Form::new().variant(variant).label_col(6).wrapper_col(14).build(cx)",
            d_variant,
        )
        .ribbon("5.13.0"),
        CodeBoxSpec::new(
            "form-required-mark",
            "必选样式",
            "通过 requiredMark 切换必选红星、可选标识、隐藏或自定义标签样式。",
            "Form::new().layout(FormLayout::Vertical).required_mark(mark).build(cx)",
            d_req_mark,
        ),
        CodeBoxSpec::new(
            "form-size",
            "表单尺寸",
            "设置表单组件尺寸（small / medium / large），自动级联到子控件。",
            "Form::new().label_col(4).wrapper_col(14).size(size).build(cx)",
            d_size,
        ),
        CodeBoxSpec::new(
            "form-layout-can-wrap",
            "表单标签可换行",
            "开启 label_wrap(true) 并配合固定 label_width 与 label_align(Start) 实现长标签折行。",
            "Form::new().label_width(110.0).label_align(FormLabelAlign::Start).label_wrap(true).colon(false)",
            d_label_wrap,
        ),
    ]
}

// 10-14: Warning Only, useWatch, Validate Trigger, Validate Only, Form Item Path
fn build_group_validation(loc: &FormDocLocal, cx: &UiCtx) -> Vec<CodeBoxSpec> {
    // 10. form-warning-only
    let w_model = loc.warning_model.clone();
    let d_warning = col()
        .w_full()
        .gap(8.0)
        .child(
            Form::new()
                .key("f-warn")
                .layout(FormLayout::Vertical)
                .add_item(
                    FormItem::render("f-wn-url", move |fcx| {
                        bound_input("f-wn-url-in", "url", "input placeholder", None, &w_model, |l| &mut l.warning_model, fcx)
                    })
                    .label("URL")
                    .name("url")
                    .required(true)
                    .bind_model(&loc.warning_model),
                )
                .add_item(FormItem::render("f-wn-acts", |fcx| {
                    row()
                        .gap(8.0)
                        .child(
                            Button::new("Submit")
                                .key("f-wn-submit")
                                .primary()
                                .on_press(|st: &mut GalleryState| {
                                    mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                        l.warning_feedback = match l.warning_model.validate_all(&AntLocale::en_us()) {
                                            Ok(()) => "Submit success!".into(),
                                            Err(_) => "Submit failed!".into(),
                                        };
                                    });
                                })
                                .build(fcx),
                        )
                        .child(
                            Button::new("Fill")
                                .key("f-wn-fill")
                                .on_press(|st: &mut GalleryState| {
                                    write_uncontrolled_input(&st.store, "doc/form", "f-wn-url-in", "https://ant.design/");
                                    mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                        l.warning_model.on_value_change("url", FormValue::Text("https://ant.design/".into()), &AntLocale::en_us());
                                        l.warning_feedback.clear();
                                    });
                                })
                                .build(fcx),
                        )
                }))
                .build(cx),
        )
        .children(status_note(&loc.warning_feedback, cx));

    // 11. form-useWatch
    let wt_model = loc.watch_model.clone();
    let wt_age = loc.watch_age;
    let watched_name = loc.watch_model.get_text("name").to_owned();
    let d_watch = col()
        .w_full()
        .gap(8.0)
        .child(
            Form::new()
                .key("f-watch")
                .layout(FormLayout::Vertical)
                .add_item(
                    FormItem::render("f-wt-n", move |fcx| {
                        bound_input("f-wt-n-in", "name", "", None, &wt_model, |l| &mut l.watch_model, fcx)
                    })
                    .label("Name (Watch to trigger rerender)")
                    .name("name"),
                )
                .add_item(
                    FormItem::render("f-wt-age", move |fcx| {
                        let mut inp = if let Some(v) = wt_age {
                            InputNumber::new("f-wt-age-in", v)
                        } else {
                            InputNumber::new_opt("f-wt-age-in", None)
                        };
                        inp = inp.block(true).on_change_opt(|st: &mut GalleryState, v, _| {
                            mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                l.watch_age = v;
                            });
                        });
                        inp.build(fcx)
                    })
                    .label("Age (Not Watch)")
                    .name("age"),
                )
                .build(cx),
        )
        .child(code_pre_box(
            format!("Name Value: {watched_name}\nCustom Value: name: {watched_name}"),
            None,
            cx,
        ));

    // 12. form-validate-trigger
    let tr_a = loc.trigger_model.clone();
    let tr_b = loc.trigger_model.clone();
    let tr_c = loc.trigger_model.clone();
    let d_trigger = Form::new()
        .key("f-trig")
        .layout(FormLayout::Vertical)
        .max_width(600.0)
        .item(
            el().pb(16.0).child(
                Alert::new("Use 'max' rule, continue type chars to see it")
                    .info()
                    .show_icon(true)
                    .build(cx),
            ),
        )
        .add_item(
            FormItem::render("f-tr-a", move |fcx| {
                let seed = TextEdit::new(tr_a.get_text("field_a"));
                Input::new("f-tr-a-in", &seed)
                    .placeholder("Validate required onBlur")
                    .on_blur(|st: &mut GalleryState, _| {
                        let txt = read_uncontrolled_input(&st.store, "doc/form", "f-tr-a-in");
                        mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                            l.trigger_model.set_text("field_a", txt);
                            l.trigger_model.on_field_blur("field_a", &AntLocale::en_us());
                        });
                    })
                    .build(fcx)
            })
            .label("Field A")
            .name("field_a")
            .has_feedback(true)
            .bind_model(&loc.trigger_model),
        )
        .add_item(
            FormItem::render("f-tr-b", move |fcx| {
                bound_input("f-tr-b-in", "field_b", "Validate required debounce after 1s", None, &tr_b, |l| &mut l.trigger_model, fcx)
            })
            .label("Field B")
            .name("field_b")
            .has_feedback(true)
            .bind_model(&loc.trigger_model),
        )
        .add_item(
            FormItem::render("f-tr-c", move |fcx| {
                bound_input("f-tr-c-in", "field_c", "Validate one by one", None, &tr_c, |l| &mut l.trigger_model, fcx)
            })
            .label("Field C")
            .name("field_c")
            .has_feedback(true)
            .bind_model(&loc.trigger_model),
        )
        .build(cx);

    // 13. form-validate-only
    let vo_name = loc.validate_only_model.clone();
    let vo_age = loc.validate_only_model.clone();
    let submittable = loc.validate_only_model.is_submittable(cx.locale());
    let d_validate_only = col()
        .w_full()
        .gap(8.0)
        .child(
            Form::new()
                .key("f-val-only")
                .layout(FormLayout::Vertical)
                .add_item(
                    FormItem::render("f-vo-name", move |fcx| {
                        bound_input("f-vo-name-in", "name", "", None, &vo_name, |l| &mut l.validate_only_model, fcx)
                    })
                    .label("Name")
                    .name("name")
                    .required(true),
                )
                .add_item(
                    FormItem::render("f-vo-age", move |fcx| {
                        bound_input("f-vo-age-in", "age", "", None, &vo_age, |l| &mut l.validate_only_model, fcx)
                    })
                    .label("Age")
                    .name("age")
                    .required(true),
                )
                .add_item(FormItem::render("f-vo-acts", move |fcx| {
                    row()
                        .gap(8.0)
                        .child(
                            Button::new("Submit")
                                .key("f-vo-submit")
                                .primary()
                                .disabled(!submittable)
                                .on_press(|st: &mut GalleryState| {
                                    mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                        l.validate_only_msg = format!(
                                            "Submitted: name={}, age={}",
                                            l.validate_only_model.get_text("name"),
                                            l.validate_only_model.get_text("age")
                                        );
                                    });
                                })
                                .build(fcx),
                        )
                        .child(
                            Button::new("Reset")
                                .key("f-vo-reset")
                                .on_press(|st: &mut GalleryState| {
                                    write_uncontrolled_input(&st.store, "doc/form", "f-vo-name-in", "");
                                    write_uncontrolled_input(&st.store, "doc/form", "f-vo-age-in", "");
                                    mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                        l.validate_only_model.reset_fields();
                                        l.validate_only_msg.clear();
                                    });
                                })
                                .build(fcx),
                        )
                }))
                .build(cx),
        )
        .children(status_note(&loc.validate_only_msg, cx));

    // 14. form-item-path
    let pt_f = loc.path_model.clone();
    let pt_l = loc.path_model.clone();
    let pt_a = loc.path_model.clone();
    let d_item_path = col()
        .w_full()
        .gap(10.0)
        .child(
            Form::new()
                .key("f-path")
                .layout(FormLayout::Vertical)
                .add_item(
                    FormItem::render("f-pt-f", move |fcx| {
                        bound_input("f-pt-f-in", "user.name.firstName", "", None, &pt_f, |l| &mut l.path_model, fcx)
                    })
                    .label("First Name")
                    .name("user.name.firstName"),
                )
                .add_item(
                    FormItem::render("f-pt-l", move |fcx| {
                        bound_input("f-pt-l-in", "user.name.lastName", "", None, &pt_l, |l| &mut l.path_model, fcx)
                    })
                    .label("Last Name")
                    .name("user.name.lastName"),
                )
                .add_item(
                    FormItem::render("f-pt-a", move |fcx| {
                        bound_input("f-pt-a-in", "user.age", "", None, &pt_a, |l| &mut l.path_model, fcx)
                    })
                    .label("Age")
                    .name("user.age"),
                )
                .item(
                    Button::new("Submit")
                        .key("f-pt-submit")
                        .primary()
                        .on_press(|st: &mut GalleryState| {
                            mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                l.path_submitted = l.path_model.snapshot_json_pretty();
                            });
                        })
                        .build(cx),
                )
                .build(cx),
        )
        .child(code_pre_box(
            if loc.path_submitted.is_empty() {
                loc.path_model.snapshot_json_pretty()
            } else {
                loc.path_submitted.clone()
            },
            None,
            cx,
        ));

    vec![
        CodeBoxSpec::new(
            "form-warning-only",
            "非阻塞校验",
            "rule 添加 warningOnly 后，校验仅提示警告信息而不阻塞表单提交。",
            "FormRule::url().warning_only(true)",
            d_warning,
        ),
        CodeBoxSpec::new(
            "form-useWatch",
            "字段监听 Hooks",
            "实时监听指定字段变化并驱动派生展示区域更新。",
            "model.get_text(\"name\")",
            d_watch,
        ),
        CodeBoxSpec::new(
            "form-validate-trigger",
            "校验时机",
            "分别控制失焦校验、防抖校验与 validateFirst 顺序校验。",
            "FormFieldSpec::new().validate_trigger(vec![ValidateTrigger::OnBlur])",
            d_trigger,
        ),
        CodeBoxSpec::new(
            "form-validate-only",
            "仅校验",
            "仅校验内容而不渲染错误提示，用于动态启用或禁用提交按钮。",
            "model.is_submittable(cx.locale())",
            d_validate_only,
        ),
        CodeBoxSpec::new(
            "form-item-path",
            "字段路径前缀",
            "将嵌套路径前缀组织到 FormModel 中并输出 JSON 快照。",
            "model.with_initial_text(\"user.name.firstName\", ...)",
            d_item_path,
        ),
    ]
}

// 15-17: Dynamic Form Items, Drag Sorting, Complex Nested Cards
fn build_group_dynamic(loc: &FormDocLocal, cx: &UiCtx) -> Vec<CodeBoxSpec> {
    // 15. form-dynamic-form-items
    let d_dyn_items = col()
        .w_full()
        .max_w(600.0)
        .gap(8.0)
        .child(
            FormList::new(
                "f-list-basic",
                &loc.dyn_users,
                || ("".to_owned(), "".to_owned()),
                |fcx, row_ctx| {
                    let e1 = TextEdit::new(row_ctx.value.0.clone());
                    let e2 = TextEdit::new(row_ctx.value.1.clone());
                    let idx = row_ctx.index;
                    let k1 = format!("f-lb-first-{}", row_ctx.row_key);
                    let k2 = format!("f-lb-last-{}", row_ctx.row_key);
                    let k1_cb = k1.clone();
                    let k2_cb = k2.clone();
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(
                            el().grow(1.0).min_w(0.0).child(
                                Input::new(k1, &e1)
                                    .placeholder("First Name")
                                    .on_change(move |st: &mut GalleryState, _| {
                                        let v = read_uncontrolled_input(&st.store, "doc/form", &k1_cb);
                                        mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                            if let Some(entry) = l.dyn_users.get_mut(idx) {
                                                entry.0 = v;
                                            }
                                        });
                                    })
                                    .build(fcx),
                            ),
                        )
                        .child(
                            el().grow(1.0).min_w(0.0).child(
                                Input::new(k2, &e2)
                                    .placeholder("Last Name")
                                    .on_change(move |st: &mut GalleryState, _| {
                                        let v = read_uncontrolled_input(&st.store, "doc/form", &k2_cb);
                                        mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                            if let Some(entry) = l.dyn_users.get_mut(idx) {
                                                entry.1 = v;
                                            }
                                        });
                                    })
                                    .build(fcx),
                            ),
                        )
                        .child(row_ctx.remove_button)
                },
            )
            .add_label("Add field")
            .on_add(|st: &mut GalleryState, at, item, _| {
                mutate_doc::<FormDocLocal>(st, "form", "form", |l| match at {
                    Some(i) => {
                        l.dyn_users.insert(i, item);
                    }
                    None => {
                        l.dyn_users.add(item);
                    }
                });
            })
            .on_remove(|st: &mut GalleryState, idx, _| {
                mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                    l.dyn_users.remove(idx);
                });
            })
            .build(cx),
        )
        .child(Button::new("Submit").key("f-lb-submit").primary().build(cx));

    // 16. form-dynamic-form-items-drag-sorting
    let d_drag_list = col()
        .w_full()
        .max_w(600.0)
        .gap(8.0)
        .child(
            FormList::new(
                "f-list-drag",
                &loc.drag_users,
                || ("".to_owned(), "".to_owned()),
                |fcx, row_ctx| {
                    let e1 = TextEdit::new(row_ctx.value.0.clone());
                    let e2 = TextEdit::new(row_ctx.value.1.clone());
                    let idx = row_ctx.index;
                    let k1 = format!("f-ld-first-{}", row_ctx.row_key);
                    let k2 = format!("f-ld-last-{}", row_ctx.row_key);
                    let k1_cb = k1.clone();
                    let k2_cb = k2.clone();
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .children(row_ctx.drag_handle)
                        .child(
                            el().grow(1.0).min_w(0.0).child(
                                Input::new(k1, &e1)
                                    .placeholder("First Name")
                                    .on_change(move |st: &mut GalleryState, _| {
                                        let v = read_uncontrolled_input(&st.store, "doc/form", &k1_cb);
                                        mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                            if let Some(entry) = l.drag_users.get_mut(idx) {
                                                entry.0 = v;
                                            }
                                        });
                                    })
                                    .build(fcx),
                            ),
                        )
                        .child(
                            el().grow(1.0).min_w(0.0).child(
                                Input::new(k2, &e2)
                                    .placeholder("Last Name")
                                    .on_change(move |st: &mut GalleryState, _| {
                                        let v = read_uncontrolled_input(&st.store, "doc/form", &k2_cb);
                                        mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                            if let Some(entry) = l.drag_users.get_mut(idx) {
                                                entry.1 = v;
                                            }
                                        });
                                    })
                                    .build(fcx),
                            ),
                        )
                        .child(row_ctx.remove_button)
                },
            )
            .draggable(true)
            .add_label("Add field")
            .on_add(|st: &mut GalleryState, at, item, _| {
                mutate_doc::<FormDocLocal>(st, "form", "form", |l| match at {
                    Some(i) => {
                        l.drag_users.insert(i, item);
                    }
                    None => {
                        l.drag_users.add(item);
                    }
                });
            })
            .on_remove(|st: &mut GalleryState, idx, _| {
                mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                    l.drag_users.remove(idx);
                });
            })
            .on_move(|st: &mut GalleryState, from, to, _| {
                mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                    l.drag_users.move_row(from, to);
                });
            })
            .build(cx),
        )
        .child(Button::new("Submit").key("f-ld-submit").primary().build(cx));

    // 17. form-dynamic-form-items-complex
    let mut complex_json_parts = Vec::new();
    let mut cards_col = col().w_full().max_w(600.0).gap(16.0);
    for (ci, entry) in loc.complex_cards.entries().iter().enumerate() {
        let card_key = entry.key;
        let item_name = entry.value.name.clone();
        let sub_state = entry.value.sub_items.clone();
        let name_in_key = format!("f-lc-name-{card_key}");
        let name_in_cb = name_in_key.clone();
        let sub_json: Vec<String> = sub_state
            .entries()
            .iter()
            .map(|se| format!("{{\"first\":\"{}\",\"second\":\"{}\"}}", se.value.0, se.value.1))
            .collect();
        complex_json_parts.push(format!(
            "  {{\n    \"name\": \"{}\",\n    \"list\": [{}]\n  }}",
            item_name,
            sub_json.join(", ")
        ));
        let card_form = Form::new()
            .key(format!("f-lc-form-{card_key}"))
            .layout(FormLayout::Horizontal)
            .label_col(6)
            .wrapper_col(18)
            .add_item(
                FormItem::render(format!("f-lc-nm-{card_key}"), move |fcx| {
                    let ed = TextEdit::new(item_name.clone());
                    Input::new(name_in_key.clone(), &ed)
                        .on_change(move |st: &mut GalleryState, _| {
                            let v = read_uncontrolled_input(&st.store, "doc/form", &name_in_cb);
                            mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                if let Some(card) = l.complex_cards.get_mut(ci) {
                                    card.name = v;
                                }
                            });
                        })
                        .build(fcx)
                })
                .label("Name"),
            )
            .add_item(
                FormItem::render(format!("f-lc-sub-{card_key}"), move |fcx| {
                    FormList::new(
                        format!("f-lc-sublist-{card_key}"),
                        &sub_state,
                        || ("".to_owned(), "".to_owned()),
                        move |sfcx, sctx| {
                            let sidx = sctx.index;
                            let e1 = TextEdit::new(sctx.value.0.clone());
                            let e2 = TextEdit::new(sctx.value.1.clone());
                            let sk1 = format!("f-lcs-1-{card_key}-{}", sctx.row_key);
                            let sk2 = format!("f-lcs-2-{card_key}-{}", sctx.row_key);
                            let sk1_cb = sk1.clone();
                            let sk2_cb = sk2.clone();
                            row()
                                .w_full()
                                .gap(8.0)
                                .center_y()
                                .child(
                                    el().grow(1.0).min_w(0.0).child(
                                        Input::new(sk1, &e1)
                                            .placeholder("first")
                                            .on_change(move |st: &mut GalleryState, _| {
                                                let v = read_uncontrolled_input(&st.store, "doc/form", &sk1_cb);
                                                mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                                    if let Some(card) = l.complex_cards.get_mut(ci)
                                                        && let Some(sub) = card.sub_items.get_mut(sidx)
                                                    {
                                                        sub.0 = v;
                                                    }
                                                });
                                            })
                                            .build(sfcx),
                                    ),
                                )
                                .child(
                                    el().grow(1.0).min_w(0.0).child(
                                        Input::new(sk2, &e2)
                                            .placeholder("second")
                                            .on_change(move |st: &mut GalleryState, _| {
                                                let v = read_uncontrolled_input(&st.store, "doc/form", &sk2_cb);
                                                mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                                    if let Some(card) = l.complex_cards.get_mut(ci)
                                                        && let Some(sub) = card.sub_items.get_mut(sidx)
                                                    {
                                                        sub.1 = v;
                                                    }
                                                });
                                            })
                                            .build(sfcx),
                                    ),
                                )
                                .child(sctx.remove_button)
                        },
                    )
                    .add_label("+ Add Sub Item")
                    .on_add(move |st: &mut GalleryState, at, item, _| {
                        mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                            if let Some(card) = l.complex_cards.get_mut(ci) {
                                match at {
                                    Some(i) => {
                                        card.sub_items.insert(i, item);
                                    }
                                    None => {
                                        card.sub_items.add(item);
                                    }
                                }
                            }
                        });
                    })
                    .on_remove(move |st: &mut GalleryState, sidx, _| {
                        mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                            if let Some(card) = l.complex_cards.get_mut(ci) {
                                card.sub_items.remove(sidx);
                            }
                        });
                    })
                    .build(fcx)
                })
                .label("List"),
            )
            .build(cx);
        cards_col = cards_col.child(
            Card::new()
                .key(format!("f-lc-card-{card_key}"))
                .size(ComponentSize::Small)
                .title(format!("Item {}", ci + 1))
                .extra(
                    Button::new("")
                        .key(format!("f-lc-rm-{card_key}"))
                        .text_btn()
                        .size(ComponentSize::Small)
                        .icon(&icons::CLOSE)
                        .on_press(move |st: &mut GalleryState| {
                            mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                l.complex_cards.remove(ci);
                            });
                        })
                        .build(cx),
                )
                .child(card_form)
                .build(cx),
        );
    }
    let d_complex_list = cards_col
        .child(
            Button::new("+ Add Item")
                .key("f-lc-add-card")
                .dashed()
                .block(true)
                .on_press(|st: &mut GalleryState| {
                    mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                        l.complex_cards.add(ComplexCardItem {
                            name: String::new(),
                            sub_items: FormListState::new([("".to_owned(), "".to_owned())]),
                        });
                    });
                })
                .build(cx),
        )
        .child(code_pre_box(
            format!("{{\n  \"items\": [\n{}\n  ]\n}}", complex_json_parts.join(",\n")),
            Some(600.0),
            cx,
        ));

    vec![
        CodeBoxSpec::new(
            "form-dynamic-form-items",
            "动态增减嵌套字段",
            "动态增加、减少包含 First Name 与 Last Name 的嵌套表单项。",
            "FormList::new(\"f-list-basic\", &state, default_fn, render_fn).build(cx)",
            d_dyn_items,
        ),
        CodeBoxSpec::new(
            "form-dynamic-form-items-drag-sorting",
            "拖拽排序",
            "集成 HolderOutlined 拖拽手柄，支持 1:1 拖拽排序与 Escape 回滚。",
            "FormList::new(...).draggable(true).on_move(...).build(cx)",
            d_drag_list,
        ),
        CodeBoxSpec::new(
            "form-dynamic-form-items-complex",
            "复杂的动态增减表单项",
            "在卡片中嵌套双层 FormList，并实时输出 JSON 数据快照。",
            "Card::new().child(Form::new().label_col(6).wrapper_col(18)...)",
            d_complex_list,
        ),
    ]
}

// 18-27: Nest Messages, Complex Control, Customized, Global State, Form Context,
// Inline Login, Login, Register, Advanced Search, Form In Modal
fn build_group_realworld(loc: &FormDocLocal, cx: &UiCtx) -> Vec<CodeBoxSpec> {
    let theme = cx.theme();

    // 18. form-nest-messages
    let nm_n = loc.nest_model.clone();
    let nm_e = loc.nest_model.clone();
    let nm_w = loc.nest_model.clone();
    let nm_i = loc.nest_model.clone();
    let nm_age = loc.nest_age;
    let d_nest_msgs = col()
        .w_full()
        .gap(8.0)
        .child(
            Form::new()
                .key("f-nest-msgs")
                .layout(FormLayout::Horizontal)
                .label_col(8)
                .wrapper_col(16)
                .max_width(600.0)
                .add_item(
                    FormItem::render("f-nm-n", move |fcx| {
                        bound_input("f-nm-n-in", "name", "", None, &nm_n, |l| &mut l.nest_model, fcx)
                    })
                    .label("Name")
                    .name("name")
                    .required(true)
                    .bind_model(&loc.nest_model),
                )
                .add_item(
                    FormItem::render("f-nm-e", move |fcx| {
                        bound_input("f-nm-e-in", "email", "", None, &nm_e, |l| &mut l.nest_model, fcx)
                    })
                    .label("Email")
                    .name("email")
                    .bind_model(&loc.nest_model),
                )
                .add_item(
                    FormItem::render("f-nm-a", move |fcx| {
                        let inp = if let Some(v) = nm_age {
                            InputNumber::new("f-nm-a-in", v)
                        } else {
                            InputNumber::new_opt("f-nm-a-in", None)
                        };
                        inp.min(0.0)
                            .max(99.0)
                            .on_change_opt(|st: &mut GalleryState, v, _| {
                                mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                    l.nest_age = v;
                                    l.nest_model.on_value_change("age", FormValue::Number(v), &AntLocale::en_us());
                                });
                            })
                            .build(fcx)
                    })
                    .label("Age")
                    .name("age")
                    .bind_model(&loc.nest_model),
                )
                .add_item(
                    FormItem::render("f-nm-w", move |fcx| {
                        bound_input("f-nm-w-in", "website", "", None, &nm_w, |l| &mut l.nest_model, fcx)
                    })
                    .label("Website")
                    .name("website"),
                )
                .add_item(
                    FormItem::render("f-nm-i", move |fcx| {
                        let ed = TextEdit::new(nm_i.get_text("introduction"));
                        TextArea::new("f-nm-i-in", &ed)
                            .on_change(|st: &mut GalleryState, _| {
                                sync_model(st, |l| &mut l.nest_model, "f-nm-i-in", "introduction");
                            })
                            .build(fcx)
                    })
                    .label("Introduction")
                    .name("introduction"),
                )
                .add_item(
                    FormItem::render("f-nm-sub", |fcx| {
                        Button::new("Submit")
                            .key("f-nm-submit")
                            .primary()
                            .on_press(|st: &mut GalleryState| {
                                mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                    l.nest_submitted = match l.nest_model.validate_all(&AntLocale::en_us()) {
                                        Ok(()) => format!("Valid user: {}", l.nest_model.get_text("name")),
                                        Err(_) => "Validation failed.".into(),
                                    };
                                });
                            })
                            .build(fcx)
                    })
                    .label_null(),
                )
                .build(cx),
        )
        .children(status_note(&loc.nest_submitted, cx));

    // 19. form-complex-form-control
    let cc_u = loc.complex_ctrl_model.clone();
    let cc_prov = loc.complex_ctrl_province.clone();
    let cc_str = loc.complex_ctrl_model.clone();
    let cc_yr = loc.complex_ctrl_model.clone();
    let cc_mo = loc.complex_ctrl_model.clone();
    let d_complex_ctrl = col()
        .w_full()
        .gap(8.0)
        .child(
            Form::new()
                .key("f-complex-ctrl")
                .layout(FormLayout::Horizontal)
                .label_col(8)
                .wrapper_col(16)
                .max_width(600.0)
                .add_item(
                    FormItem::render("f-cc-user", move |fcx| {
                        let seed = TextEdit::new(cc_u.get_text("username"));
                        row()
                            .gap(8.0)
                            .center_y()
                            .child(
                                Input::new("f-cc-u", &seed)
                                    .width(160.0)
                                    .placeholder("Please input")
                                    .on_change(|st: &mut GalleryState, _| {
                                        sync_model(st, |l| &mut l.complex_ctrl_model, "f-cc-u", "username");
                                    })
                                    .build(fcx),
                            )
                            .child(
                                Tooltip::new(
                                    "f-cc-help-tip",
                                    "Useful information",
                                    text("Need Help?")
                                        .font(fcx.theme().font_sm())
                                        .color(fcx.theme().primary.text),
                                )
                                .build(fcx),
                            )
                    })
                    .label("Username")
                    .name("username")
                    .bind_model(&loc.complex_ctrl_model),
                )
                .add_item(
                    FormItem::render("f-cc-addr", move |fcx| {
                        let radius = fcx.theme().border_radius;
                        let st_ed = TextEdit::new(cc_str.get_text("street"));
                        SpaceCompact::new()
                            .block(true)
                            .child(
                                Select::new(
                                    "f-cc-prov",
                                    vec![
                                        SelectOption::new("Zhejiang", "Zhejiang"),
                                        SelectOption::new("Jiangsu", "Jiangsu"),
                                    ],
                                )
                                .value(cc_prov.as_deref())
                                .placeholder("Select province")
                                .width(140.0)
                                .corners([radius, 0.0, 0.0, radius])
                                .on_choose(|st: &mut GalleryState, v, _| {
                                    let owned = v.to_owned();
                                    mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                        l.complex_ctrl_province = Some(owned);
                                    });
                                })
                                .build(fcx),
                            )
                            .child(
                                el().grow(1.0).min_w(0.0).child(
                                    Input::new("f-cc-street", &st_ed)
                                        .placeholder("Input street")
                                        .corners([0.0, radius, radius, 0.0])
                                        .border_sides([1.0, 1.0, 1.0, 0.0])
                                        .on_change(|st: &mut GalleryState, _| {
                                            sync_model(st, |l| &mut l.complex_ctrl_model, "f-cc-street", "street");
                                        })
                                        .build(fcx),
                                ),
                            )
                            .build(fcx)
                    })
                    .label("Address"),
                )
                .add_item(
                    FormItem::render("f-cc-birth", move |fcx| {
                        let yr_ed = TextEdit::new(cc_yr.get_text("year"));
                        let mo_ed = TextEdit::new(cc_mo.get_text("month"));
                        row()
                            .w_full()
                            .gap(8.0)
                            .child(
                                el().grow(1.0).min_w(0.0).child(
                                    Input::new("f-cc-yr", &yr_ed)
                                        .placeholder("Input birth year")
                                        .on_change(|st: &mut GalleryState, _| {
                                            sync_model(st, |l| &mut l.complex_ctrl_model, "f-cc-yr", "year");
                                        })
                                        .build(fcx),
                                ),
                            )
                            .child(
                                el().grow(1.0).min_w(0.0).child(
                                    Input::new("f-cc-mo", &mo_ed)
                                        .placeholder("Input birth month")
                                        .on_change(|st: &mut GalleryState, _| {
                                            sync_model(st, |l| &mut l.complex_ctrl_model, "f-cc-mo", "month");
                                        })
                                        .build(fcx),
                                ),
                            )
                    })
                    .label("BirthDate"),
                )
                .add_item(
                    FormItem::render("f-cc-sub", |fcx| {
                        Button::new("Submit")
                            .key("f-cc-submit")
                            .primary()
                            .on_press(|st: &mut GalleryState| {
                                mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                    l.complex_ctrl_msg = match l.complex_ctrl_model.validate_all(&AntLocale::en_us()) {
                                        Ok(()) => format!(
                                            "Submitted: user={}, province={}",
                                            l.complex_ctrl_model.get_text("username"),
                                            l.complex_ctrl_province.as_deref().unwrap_or("")
                                        ),
                                        Err(_) => "Please fill all required fields.".into(),
                                    };
                                });
                            })
                            .build(fcx)
                    })
                    .label_null(),
                )
                .build(cx),
        )
        .children(status_note(&loc.complex_ctrl_msg, cx));

    // 20. form-customized-form-controls
    let cur_price = loc.custom_price;
    let cur_currency = loc.custom_currency.clone();
    let d_customized = col()
        .w_full()
        .gap(8.0)
        .child(
            Form::new()
                .key("f-custom-ctrl")
                .layout(FormLayout::Inline)
                .add_item(
                    FormItem::render("f-cust-price", move |fcx| {
                        row()
                            .gap(8.0)
                            .center_y()
                            .child(
                                InputNumber::new("f-cust-num", cur_price)
                                    .min(0.0)
                                    .width(100.0)
                                    .on_change(|st: &mut GalleryState, v, _| {
                                        mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                            l.custom_price = v;
                                        });
                                    })
                                    .build(fcx),
                            )
                            .child(
                                Select::new(
                                    "f-cust-cur",
                                    vec![
                                        SelectOption::new("rmb", "RMB"),
                                        SelectOption::new("dollar", "Dollar"),
                                    ],
                                )
                                .value(Some(cur_currency.as_str()))
                                .width(80.0)
                                .on_choose(|st: &mut GalleryState, v, _| {
                                    mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                        l.custom_currency = v.to_owned();
                                    });
                                })
                                .build(fcx),
                            )
                    })
                    .label("Price")
                    .status_opt((loc.custom_price <= 0.0).then_some(ValidateStatus::Error))
                    .error((loc.custom_price <= 0.0).then_some("Price must be greater than zero!")),
                )
                .add_item(FormItem::render("f-cust-sub", |fcx| {
                    Button::new("Submit")
                        .key("f-cust-submit")
                        .primary()
                        .on_press(|st: &mut GalleryState| {
                            mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                if l.custom_price > 0.0 {
                                    l.custom_submitted = format!(
                                        "Received: {} {}",
                                        l.custom_price, l.custom_currency
                                    );
                                } else {
                                    l.custom_submitted = "Price must be greater than zero!".into();
                                }
                            });
                        })
                        .build(fcx)
                }))
                .build(cx),
        )
        .children(status_note(&loc.custom_submitted, cx));

    // 21. form-global-state
    let gl_u = loc.global_model.clone();
    let gl_e = loc.global_model.clone();
    let d_global_state = col()
        .w_full()
        .gap(16.0)
        .child(
            Form::new()
                .key("f-global")
                .layout(FormLayout::Inline)
                .add_item(
                    FormItem::render("f-gl-user", move |fcx| {
                        bound_input("f-gl-user-in", "username", "", None, &gl_u, |l| &mut l.global_model, fcx)
                    })
                    .label("Username")
                    .name("username")
                    .required(true)
                    .bind_model(&loc.global_model),
                )
                .add_item(
                    FormItem::render("f-gl-email", move |fcx| {
                        bound_input("f-gl-email-in", "profile.email", "", None, &gl_e, |l| &mut l.global_model, fcx)
                    })
                    .label("Email")
                    .name("profile.email"),
                )
                .build(cx),
        )
        .child(code_pre_box(loc.global_model.snapshot_json_pretty(), Some(440.0), cx));

    // 22. form-form-context
    if loc.context_modal_open {
        let m_age = loc.context_modal_age;
        let modal_form = Form::new()
            .key("f-ctx-modal-form")
            .layout(FormLayout::Vertical)
            .add_item(
                FormItem::render("f-ctx-m-name", |fcx| {
                    let ed = TextEdit::default();
                    Input::new("f-ctx-m-name-in", &ed).build(fcx)
                })
                .label("User Name")
                .required(true),
            )
            .add_item(
                FormItem::render("f-ctx-m-age", move |fcx| {
                    let inp = if let Some(v) = m_age {
                        InputNumber::new("f-ctx-m-age-in", v)
                    } else {
                        InputNumber::new_opt("f-ctx-m-age-in", None)
                    };
                    inp.block(true)
                        .on_change_opt(|st: &mut GalleryState, v, _| {
                            mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                l.context_modal_age = v;
                            });
                        })
                        .build(fcx)
                })
                .label("User Age")
                .required(true),
            )
            .build(cx);
        let _ = Modal::new("f-ctx-modal", true, "Basic Drawer", modal_form)
            .width(420.0)
            .on_ok(|st: &mut GalleryState, _| {
                let n = read_uncontrolled_input(&st.store, "doc/form", "f-ctx-m-name-in");
                write_uncontrolled_input(&st.store, "doc/form", "f-ctx-m-name-in", "");
                mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                    if !n.trim().is_empty() {
                        let age_s = l
                            .context_modal_age
                            .map(|v| format!("{}", v as i64))
                            .unwrap_or_else(|| "0".into());
                        l.context_users.push((n.trim().to_owned(), age_s));
                    }
                    l.context_modal_age = None;
                    l.context_modal_open = false;
                });
            })
            .on_cancel(|st: &mut GalleryState, _| {
                mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                    l.context_modal_age = None;
                    l.context_modal_open = false;
                });
            })
            .build(cx);
    }
    let ctx_grp = loc.context_group.clone();
    let ctx_users = loc.context_users.clone();
    let d_context = col()
        .w_full()
        .gap(8.0)
        .child(
            Form::new()
                .key("f-ctx")
                .layout(FormLayout::Horizontal)
                .label_col(8)
                .wrapper_col(16)
                .max_width(600.0)
                .add_item(
                    FormItem::render("f-ctx-grp", move |fcx| {
                        let ed = TextEdit::new(ctx_grp.clone());
                        Input::new("f-ctx-grp-in", &ed)
                            .on_change(|st: &mut GalleryState, _| {
                                let v = read_uncontrolled_input(&st.store, "doc/form", "f-ctx-grp-in");
                                mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                    l.context_group = v;
                                });
                            })
                            .build(fcx)
                    })
                    .label("Group Name")
                    .required(true),
                )
                .add_item(
                    FormItem::render("f-ctx-list", move |fcx| {
                        if ctx_users.is_empty() {
                            row()
                                .gap(4.0)
                                .center_y()
                                .child(text("(").font(fcx.theme().font_base()).color(fcx.theme().color_text_secondary))
                                .child(
                                    AntIcon::new(&icons::SMILE)
                                        .size(14.0)
                                        .color(fcx.theme().color_text_secondary)
                                        .build(fcx),
                                )
                                .child(text("No user yet. )").font(fcx.theme().font_base()).color(fcx.theme().color_text_secondary))
                        } else {
                            col().gap(8.0).children(ctx_users.iter().map(|(u, age)| {
                                row()
                                    .gap(8.0)
                                    .center_y()
                                    .child(Avatar::icon(&icons::USER).size(AvatarSize::Default).build(fcx))
                                    .child(text(format!("{u} - {age}")).font(fcx.theme().font_base()).color(fcx.theme().color_text))
                            }))
                        }
                    })
                    .label("User List"),
                )
                .add_item(
                    FormItem::render("f-ctx-acts", |fcx| {
                        row()
                            .gap(8.0)
                            .child(
                                Button::new("Submit")
                                    .key("f-ctx-submit")
                                    .primary()
                                    .on_press(|st: &mut GalleryState| {
                                        mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                            l.context_submitted = format!(
                                                "Group=\"{}\", users={}",
                                                l.context_group,
                                                l.context_users.len()
                                            );
                                        });
                                    })
                                    .build(fcx),
                            )
                            .child(
                                Button::new("Add User")
                                    .key("f-ctx-add")
                                    .on_press(|st: &mut GalleryState| {
                                        mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                            l.context_modal_open = true;
                                        });
                                    })
                                    .build(fcx),
                            )
                    })
                    .wrapper_offset(8)
                    .wrapper_col(16),
                )
                .build(cx),
        )
        .children(status_note(&loc.context_submitted, cx));

    // 23. form-inline-login
    let il_u = loc.inline_login_model.clone();
    let il_p = loc.inline_login_model.clone();
    let inline_ok = loc.inline_login_model.is_submittable(cx.locale());
    let d_inline_login = col()
        .w_full()
        .gap(8.0)
        .child(
            Form::new()
                .key("f-inline-login")
                .layout(FormLayout::Inline)
                .add_item(
                    FormItem::render("f-il-user", move |fcx| {
                        bound_input("f-il-user-in", "username", "Username", Some(&icons::USER), &il_u, |l| &mut l.inline_login_model, fcx)
                    })
                    .name("username")
                    .bind_model(&loc.inline_login_model),
                )
                .add_item(
                    FormItem::render("f-il-pwd", move |fcx| {
                        bound_password("f-il-pwd-in", "password", "Password", Some(&icons::LOCK), &il_p, |l| &mut l.inline_login_model, fcx)
                    })
                    .name("password")
                    .bind_model(&loc.inline_login_model),
                )
                .add_item(FormItem::render("f-il-sub", move |fcx| {
                    Button::new("Log in")
                        .key("f-il-submit")
                        .primary()
                        .disabled(!inline_ok)
                        .on_press(|st: &mut GalleryState| {
                            mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                l.inline_login_msg = format!(
                                    "Logged in as {}",
                                    l.inline_login_model.get_text("username")
                                );
                            });
                        })
                        .build(fcx)
                }))
                .build(cx),
        )
        .children(status_note(&loc.inline_login_msg, cx));

    // 24. form-login
    let lg_u = loc.login_model.clone();
    let lg_p = loc.login_model.clone();
    let lg_rem = loc.login_remember;
    let d_login = col()
        .w_full()
        .gap(8.0)
        .child(
            Form::new()
                .key("f-login")
                .layout(FormLayout::Vertical)
                .max_width(360.0)
                .add_item(
                    FormItem::render("f-lg-u", move |fcx| {
                        bound_input("f-lg-u-in", "username", "Username", Some(&icons::USER), &lg_u, |l| &mut l.login_model, fcx)
                    })
                    .name("username")
                    .bind_model(&loc.login_model),
                )
                .add_item(
                    FormItem::render("f-lg-p", move |fcx| {
                        bound_password("f-lg-p-in", "password", "Password", Some(&icons::LOCK), &lg_p, |l| &mut l.login_model, fcx)
                    })
                    .name("password")
                    .bind_model(&loc.login_model),
                )
                .add_item(FormItem::render("f-lg-row", move |fcx| {
                    row()
                        .w_full()
                        .justify_between()
                        .center_y()
                        .child(
                            Checkbox::new("f-lg-rem", lg_rem)
                                .label("Remember me")
                                .on_change(|st: &mut GalleryState| {
                                    mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                        l.login_remember = !l.login_remember;
                                    });
                                })
                                .build(fcx),
                        )
                        .child(
                            text("Forgot password")
                                .font(fcx.theme().font_sm())
                                .color(fcx.theme().primary.text),
                        )
                }))
                .add_item(FormItem::render("f-lg-sub", |fcx| {
                    col()
                        .w_full()
                        .gap(8.0)
                        .child(
                            Button::new("Log in")
                                .key("f-lg-submit")
                                .primary()
                                .block(true)
                                .on_press(|st: &mut GalleryState| {
                                    mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                        l.login_msg = match l.login_model.validate_all(&AntLocale::en_us()) {
                                            Ok(()) => format!(
                                                "Logged in: {}",
                                                l.login_model.get_text("username")
                                            ),
                                            Err(_) => "Please enter username and password.".into(),
                                        };
                                    });
                                })
                                .build(fcx),
                        )
                        .child(
                            row()
                                .gap(4.0)
                                .child(text("or").font(fcx.theme().font_sm()).color(fcx.theme().color_text))
                                .child(text("Register now!").font(fcx.theme().font_sm()).color(fcx.theme().primary.text)),
                        )
                }))
                .build(cx),
        )
        .children(status_note(&loc.login_msg, cx));

    // 25. form-register
    let r_em = loc.reg_model.clone();
    let r_pw = loc.reg_model.clone();
    let r_cf = loc.reg_model.clone();
    let r_nk = loc.reg_model.clone();
    let r_ph_pref = loc.reg_phone_prefix.clone();
    let r_ph = loc.reg_model.clone();
    let r_don = loc.reg_donation;
    let r_don_cur = loc.reg_donation_currency.clone();
    let r_web_val = loc.reg_website.clone();
    let r_intro = loc.reg_model.clone();
    let r_gen = loc.reg_gender.clone();
    let r_cap = loc.reg_model.clone();
    let r_agree = loc.reg_agreement;
    let d_register = col()
        .w_full()
        .gap(8.0)
        .child(
            Form::new()
                .key("f-reg")
                .layout(FormLayout::Horizontal)
                .label_col(8)
                .wrapper_col(16)
                .max_width(600.0)
                .add_item(
                    FormItem::render("f-reg-email", move |fcx| {
                        bound_input("f-reg-em-in", "email", "", None, &r_em, |l| &mut l.reg_model, fcx)
                    })
                    .label("E-mail")
                    .name("email")
                    .required(true)
                    .bind_model(&loc.reg_model),
                )
                .add_item(
                    FormItem::render("f-reg-pwd", move |fcx| {
                        bound_password("f-reg-pw-in", "password", "", None, &r_pw, |l| &mut l.reg_model, fcx)
                    })
                    .label("Password")
                    .name("password")
                    .required(true)
                    .has_feedback(true)
                    .bind_model(&loc.reg_model),
                )
                .add_item(
                    FormItem::render("f-reg-cfm", move |fcx| {
                        bound_password("f-reg-cf-in", "confirm", "", None, &r_cf, |l| &mut l.reg_model, fcx)
                    })
                    .label("Confirm Password")
                    .name("confirm")
                    .required(true)
                    .has_feedback(true)
                    .bind_model(&loc.reg_model),
                )
                .add_item(
                    FormItem::render("f-reg-nick", move |fcx| {
                        bound_input("f-reg-nk-in", "nickname", "", None, &r_nk, |l| &mut l.reg_model, fcx)
                    })
                    .label("Nickname")
                    .name("nickname")
                    .tooltip("What do you want others to call you?")
                    .required(true)
                    .bind_model(&loc.reg_model),
                )
                .add_item(
                    FormItem::render("f-reg-res", |fcx| {
                        Cascader::new(
                            "f-reg-res-ctrl",
                            sample_residences(),
                            vec!["zhejiang".into(), "hangzhou".into(), "xihu".into()],
                        )
                        .build(fcx)
                    })
                    .label("Habitual Residence")
                    .required(true),
                )
                .add_item(
                    FormItem::render("f-reg-phone", move |fcx| {
                        let radius = fcx.theme().border_radius;
                        let ed = TextEdit::new(r_ph.get_text("phone"));
                        SpaceCompact::new()
                            .block(true)
                            .child(
                                Select::new(
                                    "f-reg-ph-pref",
                                    vec![SelectOption::new("86", "+86"), SelectOption::new("87", "+87")],
                                )
                                .value(Some(r_ph_pref.as_str()))
                                .width(72.0)
                                .corners([radius, 0.0, 0.0, radius])
                                .on_choose(|st: &mut GalleryState, v, _| {
                                    let owned = v.to_owned();
                                    mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                        l.reg_phone_prefix = owned;
                                    });
                                })
                                .build(fcx),
                            )
                            .child(
                                el().grow(1.0).min_w(0.0).child(
                                    Input::new("f-reg-ph-in", &ed)
                                        .corners([0.0, radius, radius, 0.0])
                                        .border_sides([1.0, 1.0, 1.0, 0.0])
                                        .on_change(|st: &mut GalleryState, _| {
                                            sync_model(st, |l| &mut l.reg_model, "f-reg-ph-in", "phone");
                                        })
                                        .build(fcx),
                                ),
                            )
                            .build(fcx)
                    })
                    .label("Phone Number")
                    .name("phone")
                    .required(true)
                    .bind_model(&loc.reg_model),
                )
                .add_item(
                    FormItem::render("f-reg-don", move |fcx| {
                        let radius = fcx.theme().border_radius;
                        let num = if let Some(v) = r_don {
                            InputNumber::new("f-reg-don-in", v)
                        } else {
                            InputNumber::new_opt("f-reg-don-in", None)
                        };
                        row()
                            .w_full()
                            .gap(0.0)
                            .child(
                                el().grow(1.0).min_w(0.0).child(
                                    num.block(true)
                                        .corners([radius, 0.0, 0.0, radius])
                                        .on_change_opt(|st: &mut GalleryState, v, _| {
                                            mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                                l.reg_donation = v;
                                            });
                                        })
                                        .build(fcx),
                                ),
                            )
                            .child(
                                Select::new(
                                    "f-reg-don-cur",
                                    vec![SelectOption::new("USD", "$"), SelectOption::new("CNY", "¥")],
                                )
                                .value(Some(r_don_cur.as_str()))
                                .width(72.0)
                                .corners([0.0, radius, radius, 0.0])
                                .border_sides([1.0, 1.0, 1.0, 0.0])
                                .on_choose(|st: &mut GalleryState, v, _| {
                                    let owned = v.to_owned();
                                    mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                        l.reg_donation_currency = owned;
                                    });
                                })
                                .build(fcx),
                            )
                    })
                    .label("Donation")
                    .required(true),
                )
                .add_item(
                    FormItem::render("f-reg-web", move |fcx| {
                        let ed = TextEdit::new(r_web_val.clone());
                        let opts = if r_web_val.is_empty() {
                            Vec::new()
                        } else {
                            [".com", ".org", ".net"]
                                .into_iter()
                                .map(|d| format!("{r_web_val}{d}"))
                                .collect()
                        };
                        AutoComplete::new("f-reg-web-in", &ed, opts)
                            .placeholder("website")
                            .on_change(|st: &mut GalleryState, _| {
                                let v = read_uncontrolled_input(&st.store, "doc/form", "f-reg-web-in");
                                mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                    l.reg_website = v.clone();
                                    l.reg_model.on_value_change("website", FormValue::Text(v), &AntLocale::en_us());
                                });
                            })
                            .build(fcx)
                    })
                    .label("Website")
                    .name("website")
                    .required(true)
                    .bind_model(&loc.reg_model),
                )
                .add_item(
                    FormItem::render("f-reg-intro", move |fcx| {
                        let ed = TextEdit::new(r_intro.get_text("intro"));
                        TextArea::new("f-reg-intro-in", &ed)
                            .show_count(true)
                            .max_length(100)
                            .on_change(|st: &mut GalleryState, _| {
                                sync_model(st, |l| &mut l.reg_model, "f-reg-intro-in", "intro");
                            })
                            .build(fcx)
                    })
                    .label("Intro")
                    .name("intro")
                    .required(true)
                    .bind_model(&loc.reg_model),
                )
                .add_item(
                    FormItem::render("f-reg-gender", move |fcx| {
                        Select::new(
                            "f-reg-gen-sel",
                            vec![
                                SelectOption::new("male", "Male"),
                                SelectOption::new("female", "Female"),
                                SelectOption::new("other", "Other"),
                            ],
                        )
                        .value(r_gen.as_deref())
                        .placeholder("select your gender")
                        .on_choose(|st: &mut GalleryState, v, _| {
                            let owned = v.to_owned();
                            mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                l.reg_gender = Some(owned);
                            });
                        })
                        .build(fcx)
                    })
                    .label("Gender")
                    .required(true),
                )
                .add_item(
                    FormItem::render("f-reg-captcha", move |fcx| {
                        let ed = TextEdit::new(r_cap.get_text("captcha"));
                        row()
                            .w_full()
                            .gap(8.0)
                            .child(
                                el().grow(1.0).min_w(0.0).child(
                                    Input::new("f-reg-cap-in", &ed)
                                        .on_change(|st: &mut GalleryState, _| {
                                            sync_model(st, |l| &mut l.reg_model, "f-reg-cap-in", "captcha");
                                        })
                                        .build(fcx),
                                ),
                            )
                            .child(Button::new("Get captcha").key("f-reg-get-cap").build(fcx))
                    })
                    .label("Captcha")
                    .name("captcha")
                    .extra("We must make sure that your are a human.")
                    .bind_model(&loc.reg_model),
                )
                .add_item(
                    FormItem::render("f-reg-agree", move |fcx| {
                        row()
                            .gap(4.0)
                            .center_y()
                            .child(
                                Checkbox::new("f-reg-agree-chk", r_agree)
                                    .label("I have read the")
                                    .on_change(|st: &mut GalleryState| {
                                        mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                            l.reg_agreement = !l.reg_agreement;
                                        });
                                    })
                                    .build(fcx),
                            )
                            .child(
                                text("agreement")
                                    .font(fcx.theme().font_base())
                                    .color(fcx.theme().primary.text),
                            )
                    })
                    .wrapper_offset(8)
                    .wrapper_col(16),
                )
                .add_item(
                    FormItem::render("f-reg-sub", |fcx| {
                        Button::new("Register")
                            .key("f-reg-submit")
                            .primary()
                            .on_press(|st: &mut GalleryState| {
                                mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                    l.reg_msg = match l.reg_model.validate_all(&AntLocale::en_us()) {
                                        Ok(()) if l.reg_agreement => "Registration submitted!".into(),
                                        Ok(()) => "Should accept agreement".into(),
                                        Err(_) => "Please complete required registration fields.".into(),
                                    };
                                });
                            })
                            .build(fcx)
                    })
                    .wrapper_offset(8)
                    .wrapper_col(16),
                )
                .build(cx),
        )
        .children(status_note(&loc.reg_msg, cx));

    // 26. form-advanced-search
    let count_fields = if loc.adv_search_expand { 10 } else { 6 };
    let mut adv_grid = el()
        .w_full()
        .equal_columns(3)
        .gaps(0.0, 24.0)
        .instant_changes()
        .instant_entrances()
        .child_exit(rune::Transition::none())
        .transition(rune::Transition::none())
        .frame_motion(rune::Anim::INSTANT);
    for i in 0..count_fields {
        let cell = if i % 3 != 1 {
            let k = format!("f-as-in-{i}");
            FormItem::render(format!("f-as-{i}"), move |fcx| {
                let ed = TextEdit::default();
                Input::new(k.clone(), &ed).placeholder("placeholder").build(fcx)
            })
            .layout(FormLayout::Horizontal)
            .label(format!("Field {i}"))
            .required(true)
            .build(cx)
        } else {
            let k = format!("f-as-sel-{i}");
            FormItem::render(format!("f-as-{i}"), move |fcx| {
                Select::new(
                    k.clone(),
                    vec![
                        SelectOption::new(
                            "1",
                            "longlonglonglonglonglonglonglonglonglonglonglonglonglonglonglonglonglonglonglonglonglonglonglonglonglonglonglonglonglonglonglong",
                        ),
                        SelectOption::new("2", "222"),
                    ],
                )
                .value(Some("1"))
                .build(fcx)
            })
            .layout(FormLayout::Horizontal)
            .label(format!("Field {i}"))
            .required(true)
            .build(cx)
        };
        adv_grid = adv_grid.child(cell.grid_place(i % 3, 1, i / 3, 1).min_w(0.0));
    }
    let expand_icon = if loc.adv_search_expand { &icons::UP } else { &icons::DOWN };
    let d_adv_search = col()
        .w_full()
        .child(
            col()
                .w_full()
                .padding(24.0)
                .fill(theme.color_fill_alter)
                .radius(theme.border_radius_lg)
                .child(adv_grid)
                .child(
                    row()
                        .w_full()
                        .justify_end()
                        .gap(8.0)
                        .center_y()
                        .child(
                            Button::new("Search")
                                .key("f-as-search")
                                .primary()
                                .on_press(|st: &mut GalleryState| {
                                    mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                        l.adv_search_msg = format!(
                                            "Searched {} fields",
                                            if l.adv_search_expand { 10 } else { 6 }
                                        );
                                    });
                                })
                                .build(cx),
                        )
                        .child(
                            Button::new("Clear")
                                .key("f-as-clear")
                                .on_press(|st: &mut GalleryState| {
                                    for i in 0..10 {
                                        write_uncontrolled_input(&st.store, "doc/form", &format!("f-as-in-{i}"), "");
                                    }
                                    mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                        l.adv_search_msg.clear();
                                    });
                                })
                                .build(cx),
                        )
                        .child(
                            Button::new("Collapse")
                                .key("f-as-toggle")
                                .link_btn()
                                .size(ComponentSize::Small)
                                .icon(expand_icon)
                                .on_press(|st: &mut GalleryState| {
                                    mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                        l.adv_search_expand = !l.adv_search_expand;
                                    });
                                })
                                .build(cx),
                        ),
                ),
        )
        .child(
            el().w_full()
                .h(200.0)
                .mt(16.0)
                .fill(theme.color_fill_alter)
                .radius(theme.border_radius_lg)
                .center()
                .child(
                    text(if loc.adv_search_msg.is_empty() {
                        "Search Result List".to_owned()
                    } else {
                        format!("Search Result List — {}", loc.adv_search_msg)
                    })
                    .font(theme.font_base())
                    .color(theme.color_text_secondary),
                ),
        );

    // 27. form-form-in-modal
    if loc.in_modal_open {
        let cur_mod = loc.in_modal_modifier.clone();
        let body = Form::new()
            .key("f-modal-form")
            .layout(FormLayout::Vertical)
            .add_item(
                FormItem::render("f-mf-title", |fcx| {
                    let ed = TextEdit::default();
                    Input::new("f-mf-title-in", &ed).build(fcx)
                })
                .label("Title")
                .required(true),
            )
            .add_item(
                FormItem::render("f-mf-desc", |fcx| {
                    let ed = TextEdit::default();
                    TextArea::new("f-mf-desc-in", &ed).rows(2).build(fcx)
                })
                .label("Description"),
            )
            .add_item(FormItem::render("f-mf-mod", move |fcx| {
                RadioGroup::new(
                    "f-mf-mod-rg",
                    vec![
                        ChoiceOption::new("public", "Public"),
                        ChoiceOption::new("private", "Private"),
                    ],
                    cur_mod.as_str(),
                )
                .on_change(|st: &mut GalleryState, v, _| {
                    let owned = v.to_owned();
                    mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                        l.in_modal_modifier = owned;
                    });
                })
                .build(fcx)
            }))
            .build(cx);
        let _ = Modal::new("f-create-modal", true, "Create a new collection", body)
            .width(460.0)
            .ok_text("Create")
            .on_ok(|st: &mut GalleryState, _| {
                let t = read_uncontrolled_input(&st.store, "doc/form", "f-mf-title-in");
                let d = read_uncontrolled_input(&st.store, "doc/form", "f-mf-desc-in");
                write_uncontrolled_input(&st.store, "doc/form", "f-mf-title-in", "");
                write_uncontrolled_input(&st.store, "doc/form", "f-mf-desc-in", "");
                mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                    l.in_modal_result = format!(
                        "{{\n  \"title\": \"{}\",\n  \"description\": \"{}\",\n  \"modifier\": \"{}\"\n}}",
                        t.trim(),
                        d.trim(),
                        l.in_modal_modifier
                    );
                    l.in_modal_open = false;
                });
            })
            .on_cancel(|st: &mut GalleryState, _| {
                mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                    l.in_modal_open = false;
                });
            })
            .build(cx);
    }
    let d_in_modal = col()
        .w_full()
        .gap(12.0)
        .child(
            row().child(
                Button::new("New Collection")
                    .key("f-in-modal-open")
                    .primary()
                    .on_press(|st: &mut GalleryState| {
                        mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                            l.in_modal_open = true;
                        });
                    })
                    .build(cx),
            ),
        )
        .children(
            (!loc.in_modal_result.is_empty()).then(|| code_pre_box(loc.in_modal_result.clone(), None, cx)),
        );

    vec![
        CodeBoxSpec::new(
            "form-nest-messages",
            "嵌套结构与校验信息",
            "嵌套数据结构与自定义 validateMessages 校验提示模板。",
            "FormModel::new().with_messages(ValidateMessages::default().required(...))",
            d_nest_msgs,
        ),
        CodeBoxSpec::new(
            "form-complex-form-control",
            "复杂一点的控件",
            "单个表单域内组合多个录入控件、Tooltip 与 Space.Compact 地址输入框。",
            "Form::new().label_col(8).wrapper_col(16).add_item(...)",
            d_complex_ctrl,
        ),
        CodeBoxSpec::new(
            "form-customized-form-controls",
            "自定义表单控件",
            "自定义价格+币种组合控件接入内联 FormItem 与校验。",
            "Form::new().layout(FormLayout::Inline).add_item(...)",
            d_customized,
        ),
        CodeBoxSpec::new(
            "form-global-state",
            "表单数据存储于上层组件",
            "使用 Inline 表单实时将字段状态同步到上层并输出 JSON 快照。",
            "Form::new().layout(FormLayout::Inline).build(cx)",
            d_global_state,
        ),
        CodeBoxSpec::new(
            "form-form-context",
            "多表单联动",
            "通过弹窗子表单添加成员并实时回填至主表单用户列表。",
            "Modal::new(\"f-ctx-modal\", true, ..., Form::new().layout(Vertical)...)",
            d_context,
        ),
        CodeBoxSpec::new(
            "form-inline-login",
            "内联登录栏",
            "水平登录栏，仅当用户名与密码均有效时启用登录按钮。",
            "Form::new().layout(FormLayout::Inline).build(cx)",
            d_inline_login,
        ),
        CodeBoxSpec::new(
            "form-login",
            "登录框",
            "经典 360px 垂直登录表单，含前缀图标、记住密码与全宽按钮。",
            "Form::new().layout(FormLayout::Vertical).max_width(360.0)",
            d_login,
        ),
        CodeBoxSpec::new(
            "form-register",
            "注册新用户",
            "完整用户注册表单，覆盖密码确认依赖、Cascader、Space.Compact、AutoComplete 与验证码。",
            "Form::new().label_col(8).wrapper_col(16).max_width(600.0)",
            d_register,
        ),
        CodeBoxSpec::new(
            "form-advanced-search",
            "高级搜索",
            "三列栅格搜索面板，支持展开/收起 6 或 10 个字段与结果列表区域。",
            "el().equal_columns(3).gaps(0.0, 24.0)",
            d_adv_search,
        ),
        CodeBoxSpec::new(
            "form-form-in-modal",
            "弹出层中的新建表单",
            "在 Modal 对话框中渲染新建集合表单并输出提交结果 JSON。",
            "Modal::new(\"f-create-modal\", open, title, Form::new()...).build(cx)",
            d_in_modal,
        ),
    ]
}

// 28-35: Time Controls, Without Form Create, Validate Static, Dynamic Rule,
// Dependencies, Scroll To Field, Validate Other, getValueProps + normalize
fn build_group_final(loc: &FormDocLocal, cx: &UiCtx) -> Vec<CodeBoxSpec> {
    let seed_d = CalendarDate::new(2026, 12, 15);
    let seed_end = CalendarDate::new(2026, 12, 22);

    // 28. form-time-related-controls
    let d_time = col()
        .w_full()
        .gap(8.0)
        .child(
            Form::new()
                .key("f-time")
                .layout(FormLayout::Horizontal)
                .label_col(8)
                .wrapper_col(16)
                .max_width(600.0)
                .add_item(
                    FormItem::render("f-tm-dp", move |fcx| {
                        DatePicker::new("f-tm-dp-in", Some(seed_d), seed_d).build(fcx)
                    })
                    .label("DatePicker")
                    .required(true),
                )
                .add_item(
                    FormItem::render("f-tm-dtp", move |fcx| {
                        DatePicker::new("f-tm-dtp-in", Some(seed_d), seed_d)
                            .show_time(true)
                            .format("YYYY-MM-DD HH:mm:ss")
                            .build(fcx)
                    })
                    .label("DatePicker[showTime]")
                    .required(true),
                )
                .add_item(
                    FormItem::render("f-tm-mp", move |fcx| {
                        DatePicker::new("f-tm-mp-in", Some(seed_d), seed_d)
                            .picker(PickerMode::Month)
                            .build(fcx)
                    })
                    .label("MonthPicker")
                    .required(true),
                )
                .add_item(
                    FormItem::render("f-tm-rp", move |fcx| {
                        RangePicker::new("f-tm-rp-in", Some(seed_d), Some(seed_end), seed_d)
                            .build(fcx)
                    })
                    .label("RangePicker")
                    .required(true),
                )
                .add_item(
                    FormItem::render("f-tm-rtp", move |fcx| {
                        RangePicker::new("f-tm-rtp-in", Some(seed_d), Some(seed_end), seed_d)
                            .show_time(true)
                            .format("YYYY-MM-DD HH:mm:ss")
                            .build(fcx)
                    })
                    .label("RangePicker[showTime]")
                    .required(true),
                )
                .add_item(
                    FormItem::render("f-tm-tp", |fcx| {
                        TimePicker::new("f-tm-tp-in", Some(TimeValue::new(9, 30, 0))).build(fcx)
                    })
                    .label("TimePicker")
                    .required(true),
                )
                .add_item(
                    FormItem::render("f-tm-sub", |fcx| {
                        Button::new("Submit")
                            .key("f-tm-submit")
                            .primary()
                            .on_press(|st: &mut GalleryState| {
                                mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                    l.time_submitted = "Time fields submitted.".into();
                                });
                            })
                            .build(fcx)
                    })
                    .label_null(),
                )
                .build(cx),
        )
        .children(status_note(&loc.time_submitted, cx));

    // 29. form-without-form-create
    let is_prime_11 = (loc.without_num - 11.0).abs() < 1e-6;
    let d_without = Form::new()
        .key("f-without")
        .layout(FormLayout::Horizontal)
        .label_col(7)
        .wrapper_col(12)
        .max_width(600.0)
        .add_item(
            FormItem::render("f-wo-item", {
                let n = loc.without_num;
                move |fcx| {
                    InputNumber::new("f-wo-num", n)
                        .min(8.0)
                        .max(12.0)
                        .on_change(|st: &mut GalleryState, v, _| {
                            mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                l.without_num = v;
                            });
                        })
                        .build(fcx)
                }
            })
            .label("Prime between 8 & 12")
            .status(if is_prime_11 {
                ValidateStatus::Success
            } else {
                ValidateStatus::Error
            })
            .help(if is_prime_11 {
                "A prime is a natural number greater than 1 that has no positive divisors other than 1 and itself."
            } else {
                "The prime between 8 and 12 is 11!"
            }),
        )
        .build(cx);

    // 30. form-validate-static
    let d_validate_static = Form::new()
        .key("f-val-static")
        .layout(FormLayout::Horizontal)
        .label_col(6)
        .wrapper_col(14)
        .max_width(600.0)
        .add_item(
            FormItem::render("f-vs-fail", |fcx| {
                let ed = TextEdit::default();
                Input::new("f-vs-fail-in", &ed)
                    .placeholder("unavailable choice")
                    .build(fcx)
            })
            .label("Fail")
            .status(ValidateStatus::Error)
            .help("Should be combination of numbers & alphabets"),
        )
        .add_item(
            FormItem::render("f-vs-warn", |fcx| {
                let ed = TextEdit::default();
                Input::new("f-vs-warn-in", &ed)
                    .placeholder("Warning")
                    .prefix_icon(&icons::SMILE)
                    .build(fcx)
            })
            .label("Warning")
            .status(ValidateStatus::Warning),
        )
        .add_item(
            FormItem::render("f-vs-val", |fcx| {
                let ed = TextEdit::default();
                Input::new("f-vs-val-in", &ed)
                    .placeholder("I'm the content is being validated")
                    .build(fcx)
            })
            .label("Validating")
            .has_feedback(true)
            .status(ValidateStatus::Validating)
            .help("The information is being validated..."),
        )
        .add_item(
            FormItem::render("f-vs-ok", |fcx| {
                let ed = TextEdit::default();
                Input::new("f-vs-ok-in", &ed)
                    .placeholder("I'm the content")
                    .build(fcx)
            })
            .label("Success")
            .has_feedback(true)
            .status(ValidateStatus::Success),
        )
        .add_item(
            FormItem::render("f-vs-warn2", |fcx| {
                let ed = TextEdit::default();
                Input::new("f-vs-warn2-in", &ed)
                    .placeholder("Warning")
                    .build(fcx)
            })
            .label("Warning")
            .has_feedback(true)
            .status(ValidateStatus::Warning),
        )
        .add_item(
            FormItem::render("f-vs-fail2", |fcx| {
                let ed = TextEdit::default();
                Input::new("f-vs-fail2-in", &ed)
                    .placeholder("unavailable choice")
                    .build(fcx)
            })
            .label("Fail")
            .has_feedback(true)
            .status(ValidateStatus::Error)
            .help("Should be combination of numbers & alphabets"),
        )
        .add_item(
            FormItem::render("f-vs-dp", move |fcx| {
                DatePicker::new("f-vs-dp-in", None, seed_d).block(true).build(fcx)
            })
            .label("Success")
            .has_feedback(true)
            .status(ValidateStatus::Success),
        )
        .add_item(
            FormItem::render("f-vs-tp", |fcx| {
                TimePicker::new("f-vs-tp-in", None).block(true).build(fcx)
            })
            .label("Warning")
            .has_feedback(true)
            .status(ValidateStatus::Warning),
        )
        .add_item(
            FormItem::render("f-vs-rp", move |fcx| {
                RangePicker::new("f-vs-rp-in", None, None, seed_d).block(true).build(fcx)
            })
            .label("Error")
            .has_feedback(true)
            .status(ValidateStatus::Error),
        )
        .add_item(
            FormItem::render("f-vs-sel", |fcx| {
                Select::new(
                    "f-vs-sel-in",
                    vec![
                        SelectOption::new("1", "Option 1"),
                        SelectOption::new("2", "Option 2"),
                        SelectOption::new("3", "Option 3"),
                    ],
                )
                .value(Some("1"))
                .allow_clear(true)
                .placeholder("I'm Select")
                .build(fcx)
            })
            .label("Error")
            .has_feedback(true)
            .status(ValidateStatus::Error),
        )
        .add_item(
            FormItem::render("f-vs-cas", |fcx| {
                Cascader::new("f-vs-cas-in", vec![CascaderNode::new("xx", "xx")], Vec::new())
                    .placeholder("I'm Cascader")
                    .allow_clear(true)
                    .build(fcx)
            })
            .label("Validating")
            .has_feedback(true)
            .status(ValidateStatus::Error)
            .help("Something breaks the rule."),
        )
        .add_item(
            FormItem::render("f-vs-ts", |fcx| {
                TreeSelect::new("f-vs-ts-in", vec![TreeNode::new("xx", "xx")])
                    .placeholder("I'm TreeSelect")
                    .allow_clear(true)
                    .build(fcx)
            })
            .label("Warning")
            .has_feedback(true)
            .status(ValidateStatus::Warning)
            .help("Need to be checked"),
        )
        .add_item(
            FormItem::render("f-vs-num", |fcx| {
                InputNumber::new_opt("f-vs-num-in", None).block(true).build(fcx)
            })
            .label("Success")
            .has_feedback(true)
            .status(ValidateStatus::Success),
        )
        .add_item(
            FormItem::render("f-vs-clr", |fcx| {
                let ed = TextEdit::default();
                Input::new("f-vs-clr-in", &ed)
                    .allow_clear(true)
                    .placeholder("with allowClear")
                    .build(fcx)
            })
            .label("Success")
            .has_feedback(true)
            .status(ValidateStatus::Success),
        )
        .add_item(
            FormItem::render("f-vs-pw", |fcx| {
                let ed = TextEdit::default();
                PasswordInput::new("f-vs-pw-in", &ed, false)
                    .placeholder("with input password")
                    .build(fcx)
            })
            .label("Warning")
            .has_feedback(true)
            .status(ValidateStatus::Warning),
        )
        .add_item(
            FormItem::render("f-vs-pw2", |fcx| {
                let ed = TextEdit::default();
                PasswordInput::new("f-vs-pw2-in", &ed, false)
                    .allow_clear(true)
                    .placeholder("with input password and allowClear")
                    .build(fcx)
            })
            .label("Error")
            .has_feedback(true)
            .status(ValidateStatus::Error),
        )
        .add_item(
            FormItem::render("f-vs-otp-ok", |fcx| {
                let ed = TextEdit::default();
                OtpInput::new("f-vs-otp-ok-in", &ed).build(fcx)
            })
            .label("Success")
            .has_feedback(true)
            .status(ValidateStatus::Success),
        )
        .add_item(
            FormItem::render("f-vs-otp-w", |fcx| {
                let ed = TextEdit::default();
                OtpInput::new("f-vs-otp-w-in", &ed).build(fcx)
            })
            .label("Warning")
            .has_feedback(true)
            .status(ValidateStatus::Warning),
        )
        .add_item(
            FormItem::render("f-vs-otp-e", |fcx| {
                let ed = TextEdit::default();
                OtpInput::new("f-vs-otp-e-in", &ed).build(fcx)
            })
            .label("Error")
            .has_feedback(true)
            .status(ValidateStatus::Error),
        )
        .add_item(
            FormItem::render("f-vs-men", |fcx| {
                let ed = TextEdit::default();
                Mentions::new("f-vs-men-in", &ed, vec!["afc163".into()]).build(fcx)
            })
            .label("Fail")
            .has_feedback(true)
            .status(ValidateStatus::Error),
        )
        .add_item(
            FormItem::render("f-vs-ta", |fcx| {
                let ed = TextEdit::default();
                TextArea::new("f-vs-ta-in", &ed)
                    .allow_clear(true)
                    .show_count(true)
                    .build(fcx)
            })
            .label("Fail")
            .has_feedback(true)
            .status(ValidateStatus::Error)
            .help("Should have something"),
        )
        .build(cx);

    // 31. form-dynamic-rule
    let dr_name = loc.dyn_rule_model.clone();
    let dr_nick = loc.dyn_rule_model.clone();
    let dr_req = loc.dyn_rule_required;
    let d_dynamic_rule = col()
        .w_full()
        .gap(8.0)
        .child(
            Form::new()
                .key("f-dyn-rule")
                .layout(FormLayout::Horizontal)
                .label_col(4)
                .wrapper_col(8)
                .max_width(600.0)
                .add_item(
                    FormItem::render("f-dr-name", move |fcx| {
                        bound_input("f-dr-name-in", "username", "Please input your name", None, &dr_name, |l| &mut l.dyn_rule_model, fcx)
                    })
                    .label("Name")
                    .name("username")
                    .required(true)
                    .bind_model(&loc.dyn_rule_model),
                )
                .add_item(
                    FormItem::render("f-dr-nick", move |fcx| {
                        bound_input("f-dr-nick-in", "nickname", "Please input your nickname", None, &dr_nick, |l| &mut l.dyn_rule_model, fcx)
                    })
                    .label("Nickname")
                    .name("nickname")
                    .required(dr_req)
                    .bind_model(&loc.dyn_rule_model),
                )
                .add_item(
                    FormItem::render("f-dr-chk-item", move |fcx| {
                        Checkbox::new("f-dr-chk", dr_req)
                            .label("Nickname is required")
                            .on_change(|st: &mut GalleryState| {
                                mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                    l.dyn_rule_required = !l.dyn_rule_required;
                                    let spec = if l.dyn_rule_required {
                                        FormFieldSpec::new()
                                            .label("Nickname")
                                            .rule(FormRule::required().message("Please input your nickname"))
                                    } else {
                                        FormFieldSpec::new().label("Nickname")
                                    };
                                    l.dyn_rule_model.register_field("nickname", spec);
                                    let _ = l.dyn_rule_model.validate_field("nickname", &AntLocale::en_us());
                                });
                            })
                            .build(fcx)
                    })
                    .wrapper_offset(4)
                    .wrapper_col(8),
                )
                .add_item(
                    FormItem::render("f-dr-sub", |fcx| {
                        Button::new("Check")
                            .key("f-dr-check")
                            .primary()
                            .on_press(|st: &mut GalleryState| {
                                mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                    l.dyn_rule_msg = match l.dyn_rule_model.validate_all(&AntLocale::en_us()) {
                                        Ok(()) => "Success!".into(),
                                        Err(_) => "Failed!".into(),
                                    };
                                });
                            })
                            .build(fcx)
                    })
                    .wrapper_offset(4)
                    .wrapper_col(8),
                )
                .build(cx),
        )
        .children(status_note(&loc.dyn_rule_msg, cx));

    // 32. form-form-dependencies
    let dp_p1 = loc.deps_model.clone();
    let dp_p2 = loc.deps_model.clone();
    let d_dependencies = Form::new()
        .key("f-deps")
        .layout(FormLayout::Vertical)
        .max_width(600.0)
        .item(
            el().pb(16.0).child(
                Alert::new("Try modify Password2 and then modify Password")
                    .info()
                    .show_icon(true)
                    .build(cx),
            ),
        )
        .add_item(
            FormItem::render("f-dp-p1", move |fcx| {
                bound_input("f-dp-p1-in", "password", "", None, &dp_p1, |l| &mut l.deps_model, fcx)
            })
            .label("Password")
            .name("password")
            .required(true)
            .bind_model(&loc.deps_model),
        )
        .add_item(
            FormItem::render("f-dp-p2", move |fcx| {
                bound_input("f-dp-p2-in", "password2", "", None, &dp_p2, |l| &mut l.deps_model, fcx)
            })
            .label("Confirm Password")
            .name("password2")
            .required(true)
            .bind_model(&loc.deps_model),
        )
        .item(code_pre_box(loc.deps_model.snapshot_json_pretty(), None, cx))
        .build(cx);

    // 33. form-validate-scroll-to-field
    let sc_u = loc.scroll_model.clone();
    let sc_occ = loc.scroll_occupation.clone();
    let cx_scroll_bio = cx.clone();
    let cx_scroll_sub = cx.clone();
    let d_scroll = col()
        .w_full()
        .gap(8.0)
        .child(
            Form::new()
                .key("f-scroll-form")
                .scroll_height(260.0)
                .scroll_to_first_error(true)
                .layout(FormLayout::Horizontal)
                .label_col(6)
                .wrapper_col(14)
                .add_item(
                    FormItem::render("f-sc-jump", move |fcx| {
                        Button::new("Scroll to Bio")
                            .key("f-sc-to-bio")
                            .on_press_tx(move |_st: &mut GalleryState, tx| {
                                Form::scroll_to_field(
                                    &cx_scroll_bio,
                                    "f-scroll-form",
                                    "bio",
                                    FormScrollOptions::default(),
                                    tx,
                                );
                            })
                            .build(fcx)
                    })
                    .label_null(),
                )
                .add_item(
                    FormItem::render("f-sc-user", move |fcx| {
                        bound_input("f-sc-u-in", "username", "", None, &sc_u, |l| &mut l.scroll_model, fcx)
                    })
                    .label("UserName")
                    .name("username")
                    .control_key("f-sc-u-in")
                    .required(true)
                    .bind_model(&loc.scroll_model),
                )
                .add_item(
                    FormItem::render("f-sc-occ", move |fcx| {
                        Select::new(
                            "f-sc-occ-sel",
                            vec![
                                SelectOption::new("designer", "Designer"),
                                SelectOption::new("developer", "Developer"),
                                SelectOption::new("product-manager", "Product Manager"),
                            ],
                        )
                        .value(sc_occ.as_deref())
                        .on_choose(|st: &mut GalleryState, v, _| {
                            let owned = v.to_owned();
                            mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                l.scroll_occupation = Some(owned);
                            });
                        })
                        .build(fcx)
                    })
                    .label("Occupation"),
                )
                .add_item(
                    FormItem::render("f-sc-motto", |fcx| {
                        let ed = TextEdit::default();
                        TextArea::new("f-sc-motto-in", &ed).rows(4).build(fcx)
                    })
                    .label("Motto"),
                )
                .add_item(
                    FormItem::render("f-sc-bio", |fcx| {
                        let ed = TextEdit::default();
                        TextArea::new("f-sc-bio-in", &ed)
                            .rows(6)
                            .on_change(|st: &mut GalleryState, _| {
                                sync_model(st, |l| &mut l.scroll_model, "f-sc-bio-in", "bio");
                            })
                            .build(fcx)
                    })
                    .label("Bio")
                    .name("bio")
                    .control_key("f-sc-bio-in")
                    .required(true)
                    .bind_model(&loc.scroll_model),
                )
                .add_item(
                    FormItem::render("f-sc-acts", move |fcx| {
                        row()
                            .gap(8.0)
                            .child(
                                Button::new("Submit")
                                    .key("f-sc-submit")
                                    .primary()
                                    .on_press_tx(move |st: &mut GalleryState, tx| {
                                        mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                            let res = Form::submit_and_scroll(
                                                &cx_scroll_sub,
                                                "f-scroll-form",
                                                &mut l.scroll_model,
                                                FormScrollOptions::default(),
                                                tx,
                                            );
                                            l.scroll_msg = if res.is_ok() {
                                                "Submitted!".into()
                                            } else {
                                                "Scrolled to first error field.".into()
                                            };
                                        });
                                    })
                                    .build(fcx),
                            )
                            .child(
                                Button::new("Reset")
                                    .key("f-sc-reset")
                                    .danger(true)
                                    .on_press(|st: &mut GalleryState| {
                                        write_uncontrolled_input(&st.store, "doc/form", "f-sc-u-in", "");
                                        write_uncontrolled_input(&st.store, "doc/form", "f-sc-motto-in", "");
                                        write_uncontrolled_input(&st.store, "doc/form", "f-sc-bio-in", "");
                                        mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                            l.scroll_occupation = None;
                                            l.scroll_model.reset_fields();
                                            l.scroll_msg.clear();
                                        });
                                    })
                                    .build(fcx),
                            )
                    })
                    .label_null(),
                )
                .build(cx),
        )
        .children(status_note(&loc.scroll_msg, cx));

    // 34. form-validate-other
    let o_country = loc.other_country.clone();
    let o_colors = loc.other_colors.clone();
    let o_num = loc.other_num;
    let o_sw = loc.other_switch;
    let o_sld = loc.other_slider;
    let o_rad = loc.other_radio.clone();
    let o_rbtn = loc.other_radio_btn.clone();
    let o_chks = loc.other_checks.clone();
    let o_rate = loc.other_rate;
    let d_validate_other = col()
        .w_full()
        .gap(8.0)
        .child(
            Form::new()
                .key("f-val-other")
                .layout(FormLayout::Horizontal)
                .label_col(6)
                .wrapper_col(14)
                .max_width(600.0)
                .add_item(
                    FormItem::render("f-vo2-plain", |fcx| {
                        text("China")
                            .font(fcx.theme().font_base())
                            .color(fcx.theme().color_text)
                    })
                    .label("Plain Text"),
                )
                .add_item(
                    FormItem::render("f-vo2-sel", move |fcx| {
                        Select::new(
                            "f-vo2-sel-in",
                            vec![
                                SelectOption::new("china", "China"),
                                SelectOption::new("usa", "U.S.A"),
                            ],
                        )
                        .value(o_country.as_deref())
                        .placeholder("Please select a country")
                        .on_choose(|st: &mut GalleryState, v, _| {
                            let owned = v.to_owned();
                            mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                l.other_country = Some(owned);
                            });
                        })
                        .build(fcx)
                    })
                    .label("Select")
                    .has_feedback(true)
                    .required(true),
                )
                .add_item(
                    FormItem::render("f-vo2-msel", move |fcx| {
                        Select::new(
                            "f-vo2-msel-in",
                            vec![
                                SelectOption::new("red", "Red"),
                                SelectOption::new("green", "Green"),
                                SelectOption::new("blue", "Blue"),
                            ],
                        )
                        .mode(SelectMode::Multiple)
                        .values(o_colors.clone())
                        .placeholder("Please select favourite colors")
                        .on_change_values(|st: &mut GalleryState, vals, _| {
                            mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                l.other_colors = vals;
                            });
                        })
                        .build(fcx)
                    })
                    .label("Select[multiple]")
                    .required(true),
                )
                .add_item(
                    FormItem::render("f-vo2-num", move |fcx| {
                        row()
                            .gap(8.0)
                            .center_y()
                            .child(
                                InputNumber::new("f-vo2-num-in", o_num)
                                    .min(1.0)
                                    .max(10.0)
                                    .on_change(|st: &mut GalleryState, v, _| {
                                        mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                            l.other_num = v;
                                        });
                                    })
                                    .build(fcx),
                            )
                            .child(
                                text("machines")
                                    .font(fcx.theme().font_base())
                                    .color(fcx.theme().color_text),
                            )
                    })
                    .label("InputNumber"),
                )
                .add_item(
                    FormItem::render("f-vo2-sw", move |fcx| {
                        Switch::new("f-vo2-sw-in", o_sw)
                            .on_change(|st: &mut GalleryState| {
                                mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                    l.other_switch = !l.other_switch;
                                });
                            })
                            .build(fcx)
                    })
                    .label("Switch"),
                )
                .add_item(
                    FormItem::render("f-vo2-sld", move |fcx| {
                        Slider::new("f-vo2-sld-in", o_sld)
                            .marks(vec![
                                (0.0, "A"),
                                (20.0, "B"),
                                (40.0, "C"),
                                (60.0, "D"),
                                (80.0, "E"),
                                (100.0, "F"),
                            ])
                            .on_change(|st: &mut GalleryState, v, _| {
                                mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                    l.other_slider = v;
                                });
                            })
                            .build(fcx)
                    })
                    .label("Slider"),
                )
                .add_item(
                    FormItem::render("f-vo2-rg", move |fcx| {
                        RadioGroup::new(
                            "f-vo2-rg-in",
                            vec![
                                ChoiceOption::new("a", "item 1"),
                                ChoiceOption::new("b", "item 2"),
                                ChoiceOption::new("c", "item 3"),
                            ],
                            o_rad.as_str(),
                        )
                        .on_change(|st: &mut GalleryState, v, _| {
                            let owned = v.to_owned();
                            mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                l.other_radio = owned;
                            });
                        })
                        .build(fcx)
                    })
                    .label("Radio.Group"),
                )
                .add_item(
                    FormItem::render("f-vo2-rb", move |fcx| {
                        RadioGroup::new(
                            "f-vo2-rb-in",
                            vec![
                                ChoiceOption::new("a", "item 1"),
                                ChoiceOption::new("b", "item 2"),
                                ChoiceOption::new("c", "item 3"),
                            ],
                            o_rbtn.as_str(),
                        )
                        .option_type(RadioOptionType::Button)
                        .on_change(|st: &mut GalleryState, v, _| {
                            let owned = v.to_owned();
                            mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                l.other_radio_btn = owned;
                            });
                        })
                        .build(fcx)
                    })
                    .label("Radio.Button")
                    .required(true),
                )
                .add_item(
                    FormItem::render("f-vo2-cg", move |fcx| {
                        let items = [("A", false), ("B", true), ("C", false), ("D", false), ("E", false), ("F", false)];
                        let mut grid = el().w_full().equal_columns(3).gaps(4.0, 8.0);
                        for (idx, (lbl, dis)) in items.into_iter().enumerate() {
                            let checked = o_chks.iter().any(|c| c == lbl);
                            let val = lbl.to_owned();
                            let cb = Checkbox::new(format!("f-vo2-ck-{lbl}"), checked)
                                .label(lbl)
                                .disabled(dis)
                                .on_change(move |st: &mut GalleryState| {
                                    let v = val.clone();
                                    mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                        if let Some(pos) = l.other_checks.iter().position(|c| c == &v) {
                                            l.other_checks.remove(pos);
                                        } else {
                                            l.other_checks.push(v);
                                        }
                                    });
                                })
                                .build(fcx);
                            grid = grid.child(cb.grid_place(idx % 3, 1, idx / 3, 1));
                        }
                        grid
                    })
                    .label("Checkbox.Group"),
                )
                .add_item(
                    FormItem::render("f-vo2-rate", move |fcx| {
                        Rate::new("f-vo2-rate-in", o_rate)
                            .allow_half(true)
                            .on_change(|st: &mut GalleryState, v, _| {
                                mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                    l.other_rate = v;
                                });
                            })
                            .build(fcx)
                    })
                    .label("Rate"),
                )
                .add_item(
                    FormItem::render("f-vo2-up", |fcx| {
                        Upload::new("f-vo2-up-in", Vec::new())
                            .picture()
                            .button_text("Click to upload")
                            .build(fcx)
                    })
                    .label("Upload")
                    .extra("longgggggggggggggggggggggggggggggggggg"),
                )
                .add_item(
                    FormItem::render("f-vo2-drag", |fcx| {
                        Upload::new("f-vo2-drag-in", Vec::new())
                            .dragger(true)
                            .title("Click or drag file to this area to upload")
                            .hint("Support for a single or bulk upload.")
                            .build(fcx)
                    })
                    .label("Dragger"),
                )
                .add_item(
                    FormItem::render("f-vo2-cp", |fcx| {
                        ColorPicker::new("f-vo2-cp-in", fcx.theme().primary.base)
                            .allow_clear(true)
                            .build(fcx)
                    })
                    .label("ColorPicker")
                    .required(true),
                )
                .add_item(
                    FormItem::render("f-vo2-acts", |fcx| {
                        row()
                            .gap(8.0)
                            .child(
                                Button::new("Submit")
                                    .key("f-vo2-submit")
                                    .primary()
                                    .on_press(|st: &mut GalleryState| {
                                        mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                            l.other_msg = format!(
                                                "country={:?}, machines={}, switch={}, rate={}",
                                                l.other_country, l.other_num, l.other_switch, l.other_rate
                                            );
                                        });
                                    })
                                    .build(fcx),
                            )
                            .child(
                                Button::new("reset")
                                    .key("f-vo2-reset")
                                    .on_press(|st: &mut GalleryState| {
                                        mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                            l.other_country = None;
                                            l.other_colors.clear();
                                            l.other_num = 3.0;
                                            l.other_switch = false;
                                            l.other_slider = 0.0;
                                            l.other_radio.clear();
                                            l.other_radio_btn.clear();
                                            l.other_checks = vec!["A".into(), "B".into()];
                                            l.other_rate = 3.5;
                                            l.other_msg.clear();
                                        });
                                    })
                                    .build(fcx),
                            )
                    })
                    .label_null(),
                )
                .build(cx),
        )
        .children(status_note(&loc.other_msg, cx));

    // 35. form-getValueProps-normalize
    let norm_date = loc.normalize_date;
    let d_normalize = col()
        .w_full()
        .gap(8.0)
        .child(
            Form::new()
                .key("f-norm")
                .layout(FormLayout::Horizontal)
                .label_col(8)
                .wrapper_col(16)
                .max_width(600.0)
                .add_item(
                    FormItem::render("f-norm-date", move |fcx| {
                        DatePicker::new(
                            "f-norm-dp",
                            norm_date,
                            norm_date.unwrap_or(CalendarDate::new(2024, 1, 1)),
                        )
                        .on_change(|st: &mut GalleryState, d, _| {
                            mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                l.normalize_date = d;
                            });
                        })
                        .build(fcx)
                    })
                    .label("Date")
                    .required(true),
                )
                .add_item(
                    FormItem::render("f-norm-sub", |fcx| {
                        Button::new("Submit")
                            .key("f-norm-submit")
                            .primary()
                            .on_press(|st: &mut GalleryState| {
                                mutate_doc::<FormDocLocal>(st, "form", "form", |l| {
                                    l.normalize_msg = if let Some(d) = l.normalize_date {
                                        format!("Normalized value: \"{:04}-{:02}-{:02}\"", d.year, d.month, d.day)
                                    } else {
                                        "Normalized value: null".into()
                                    };
                                });
                            })
                            .build(fcx)
                    })
                    .label_null(),
                )
                .build(cx),
        )
        .children(status_note(&loc.normalize_msg, cx));

    vec![
        CodeBoxSpec::new(
            "form-time-related-controls",
            "时间类控件",
            "DatePicker、MonthPicker、RangePicker 与 TimePicker 表单集成示例。",
            "Form::new().label_col(8).wrapper_col(16).add_item(...)",
            d_time,
        ),
        CodeBoxSpec::new(
            "form-without-form-create",
            "自行处理表单数据",
            "自行维护字段数值并直接向 FormItem 传入校验状态与提示文案。",
            "FormItem::render(...).status(status).help(msg)",
            d_without,
        ),
        CodeBoxSpec::new(
            "form-validate-static",
            "自定义校验",
            "展示 Error、Warning、Validating、Success 静态状态与 hasFeedback 反馈图标。",
            "Form::new().label_col(6).wrapper_col(14).add_item(...has_feedback(true)...)",
            d_validate_static,
        ),
        CodeBoxSpec::new(
            "form-dynamic-rule",
            "动态校验规则",
            "根据复选框动态切换 Nickname 是否为必填项并立即重算校验。",
            "Form::new().label_col(4).wrapper_col(8).add_item(...wrapper_offset(4)...)",
            d_dynamic_rule,
        ),
        CodeBoxSpec::new(
            "form-form-dependencies",
            "校验与更新依赖",
            "修改 Password 后自动触发依赖字段 Confirm Password 的一致性重校验。",
            "FormFieldSpec::new().dependencies(vec![\"password\".into()])",
            d_dependencies,
        ),
        CodeBoxSpec::new(
            "form-validate-scroll-to-field",
            "滑动到错误字段",
            "点击 Scroll to Bio 或提交校验失败时平滑滚动至目标字段并聚焦。",
            "Form::submit_and_scroll(cx, key, &mut model, opts, tx)",
            d_scroll,
        ),
        CodeBoxSpec::new(
            "form-validate-other",
            "校验其他组件",
            "展示 Select、InputNumber、Switch、Slider、Radio、Checkbox、Rate、Upload、Dragger 与 ColorPicker 的综合校验表单。",
            "Form::new().label_col(6).wrapper_col(14).max_width(600.0)",
            d_validate_other,
        ),
        CodeBoxSpec::new(
            "form-getValueProps-normalize",
            "getValueProps + normalize",
            "将日期对象与归一化字符串格式在表单展示层和存储层之间双向转换。",
            "DatePicker::new(...).on_change(...)",
            d_normalize,
        ),
    ]
}
