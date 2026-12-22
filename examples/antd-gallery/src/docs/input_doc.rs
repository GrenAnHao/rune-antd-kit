//! Dedicated Ant Design v6 documentation page for `Input` (all 18 official visible demos).

use antd_rune::icons;
use antd_rune::prelude::*;
use rune::{El, TextEdit, TextStyle, col, el, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::state::GalleryState;

fn title_l5(label: &str, theme: &AntTheme) -> El {
    text(label)
        .font(TextStyle::new(16.0, 600.0).lh(24.0))
        .color(theme.color_text)
}

pub fn render(
    meta: &ComponentMeta,
    s: &GalleryState,
    cx: &UiCtx,
) -> El {
    let theme = cx.theme();
    let empty_ed = TextEdit::default();
    let compact_code_seed = TextEdit::new("0571");
    let compact_tel_seed = TextEdit::new("26888888");
    let compact_btn_seed = TextEdit::new("Combine input and button");
    let compact_addr_seed = TextEdit::new("Xihu District, Hangzhou");

    let r = theme.border_radius;
    let r_lg = theme.border_radius_lg;

    // 1. basic.tsx
    let d_basic = Input::new("inp-doc-basic", &empty_ed)
        .placeholder("Basic usage")
        .build(cx);

    // 2. size.tsx
    let d_size = col()
        .gap(16.0)
        .child(
            Input::new("inp-doc-size-lg", &empty_ed)
                .size(ComponentSize::Large)
                .placeholder("large size")
                .prefix_icon(&icons::USER)
                .build(cx),
        )
        .child(
            Input::new("inp-doc-size-md", &empty_ed)
                .size(ComponentSize::Middle)
                .placeholder("default size")
                .prefix_icon(&icons::USER)
                .build(cx),
        )
        .child(
            Input::new("inp-doc-size-sm", &empty_ed)
                .size(ComponentSize::Small)
                .placeholder("small size")
                .prefix_icon(&icons::USER)
                .build(cx),
        );

    // 3. variant.tsx
    let d_variants = col()
        .gap(12.0)
        .child(Input::new("inp-doc-v-outlined", &empty_ed).variant(Variant::Outlined).placeholder("Outlined").build(cx))
        .child(
            Input::new("inp-doc-v-filled", &empty_ed)
                .variant(Variant::Filled)
                .placeholder("Filled")
                .build(cx),
        )
        .child(Input::new("inp-doc-v-borderless", &empty_ed).variant(Variant::Borderless).placeholder("Borderless").build(cx))
        .child(Input::new("inp-doc-v-underlined", &empty_ed).variant(Variant::Underlined).placeholder("Underlined").build(cx))
        .child(SearchInput::new("inp-doc-v-search-filled", &empty_ed).variant(Variant::Filled).placeholder("Filled").build(cx));

    // 4. compact-style.tsx
    let d_compact = col()
        .w_full()
        .gap(16.0)
        .child(
            SpaceCompact::new()
                .block(true)
                .child(Input::new("inp-doc-cmp-1", &compact_tel_seed).build(cx))
                .build(cx),
        )
        .child(
            SpaceCompact::new()
                .block(true)
                .child(
                    Input::new("inp-doc-cmp-2a", &compact_code_seed)
                        .corners([r, 0.0, 0.0, r])
                        .border_sides([1.0, 0.0, 1.0, 1.0])
                        .build(cx)
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(
                    Input::new("inp-doc-cmp-2b", &compact_tel_seed)
                        .corners([0.0, r, r, 0.0])
                        .build(cx)
                        .grow(4.0)
                        .min_w(0.0),
                )
                .build(cx),
        )
        .child(
            SpaceCompact::new()
                .block(true)
                .child(
                    SpaceAddon::new("https://")
                        .corners([r, 0.0, 0.0, r])
                        .border_sides([1.0, 0.0, 1.0, 1.0])
                        .build(cx),
                )
                .child(
                    SearchInput::new("inp-doc-cmp-3", &empty_ed)
                        .placeholder("input search text")
                        .allow_clear(true)
                        .corners([0.0, r, r, 0.0])
                        .build(cx)
                        .grow(1.0)
                        .min_w(0.0),
                )
                .build(cx),
        )
        .child(
            SpaceCompact::new()
                .block(true)
                .child(
                    Input::new("inp-doc-cmp-4", &compact_btn_seed)
                        .corners([r, 0.0, 0.0, r])
                        .border_sides([1.0, 0.0, 1.0, 1.0])
                        .build(cx)
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(
                    Button::new("Submit")
                        .key("inp-doc-cmp-4-btn")
                        .primary()
                        .corners([0.0, r, r, 0.0])
                        .build(cx),
                )
                .build(cx),
        )
        .child(
            SpaceCompact::new()
                .block(true)
                .child(
                    Select::new(
                        "inp-doc-cmp-5-sel",
                        vec![
                            SelectOption::new("zhejiang", "Zhejiang"),
                            SelectOption::new("jiangsu", "Jiangsu"),
                        ],
                    )
                    .value(s.inp_compact_sel.as_deref())
                    .open(s.inp_compact_sel_open)
                    .width(106.0)
                    .corners([r, 0.0, 0.0, r])
                    .border_sides([1.0, 0.0, 1.0, 1.0])
                    .on_toggle(|st: &mut GalleryState| st.inp_compact_sel_open = !st.inp_compact_sel_open)
                    .on_close(|st: &mut GalleryState, _| st.inp_compact_sel_open = false)
                    .on_choose(|st: &mut GalleryState, v, _| st.inp_compact_sel = Some(v.to_owned()))
                    .build(cx),
                )
                .child(
                    Input::new("inp-doc-cmp-5-in", &compact_addr_seed)
                        .corners([0.0, r, r, 0.0])
                        .build(cx)
                        .grow(1.0)
                        .min_w(0.0),
                )
                .build(cx),
        )
        .child(
            SpaceCompact::new()
                .block(true)
                .child(
                    SpaceAddon::icon(&icons::SEARCH)
                        .size(ComponentSize::Large)
                        .corners([r_lg, 0.0, 0.0, r_lg])
                        .border_sides([1.0, 0.0, 1.0, 1.0])
                        .build(cx),
                )
                .child(
                    Input::new("inp-doc-cmp-6a", &empty_ed)
                        .size(ComponentSize::Large)
                        .placeholder("large size")
                        .corners([0.0; 4])
                        .border_sides([1.0, 0.0, 1.0, 1.0])
                        .build(cx)
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(
                    Input::new("inp-doc-cmp-6b", &empty_ed)
                        .size(ComponentSize::Large)
                        .placeholder("another input")
                        .corners([0.0, r_lg, r_lg, 0.0])
                        .build(cx)
                        .grow(1.0)
                        .min_w(0.0),
                )
                .build(cx),
        );

    // 5. search-input.tsx
    let d_search = col()
        .w_full()
        .gap(8.0)
        .child(
            SearchInput::new("inp-doc-srch-1", &empty_ed)
                .width(200.0)
                .placeholder("input search text")
                .on_search(|st: &mut GalleryState, _| {
                    st.search_query_count += 1;
                    st.feedback.message.info(format!("搜索触发 #{}", st.search_query_count));
                })
                .build(cx),
        )
        .child(
            SearchInput::new("inp-doc-srch-2", &empty_ed)
                .width(200.0)
                .placeholder("input search text")
                .allow_clear(true)
                .on_search(|st: &mut GalleryState, _| {
                    st.search_query_count += 1;
                    st.feedback.message.info(format!("搜索/清空 #{}", st.search_query_count));
                })
                .build(cx),
        )
        .child(
            SpaceCompact::new()
                .block(true)
                .child(
                    SpaceAddon::new("https://")
                        .corners([r, 0.0, 0.0, r])
                        .border_sides([1.0, 0.0, 1.0, 1.0])
                        .build(cx),
                )
                .child(
                    SearchInput::new("inp-doc-srch-3", &empty_ed)
                        .placeholder("input search text")
                        .allow_clear(true)
                        .corners([0.0, r, r, 0.0])
                        .on_search(|st: &mut GalleryState, _| {
                            st.search_query_count += 1;
                            st.feedback.message.info(format!("搜索触发 #{}", st.search_query_count));
                        })
                        .build(cx)
                        .grow(1.0)
                        .min_w(0.0),
                )
                .build(cx),
        )
        .child(
            SearchInput::new("inp-doc-srch-4", &empty_ed)
                .placeholder("input search text")
                .enter_button_icon(true)
                .on_search(|st: &mut GalleryState, _| {
                    st.search_query_count += 1;
                    st.feedback.message.info(format!("主按钮图标搜索 #{}", st.search_query_count));
                })
                .build(cx),
        )
        .child(
            SearchInput::new("inp-doc-srch-5", &s.search_input)
                .placeholder("input search text")
                .allow_clear(true)
                .enter_button("Search")
                .size(ComponentSize::Large)
                .on_edit(|st: &mut GalleryState| &mut st.search_input)
                .on_search(|st: &mut GalleryState, _| {
                    st.search_query_count += 1;
                    st.feedback.message.info(format!("Search: {}", st.search_input.text));
                })
                .build(cx),
        )
        .child(
            SearchInput::new("inp-doc-srch-6", &empty_ed)
                .placeholder("input search text")
                .enter_button("Search")
                .size(ComponentSize::Large)
                .suffix(AntIcon::new(&icons::AUDIO).size(16.0).color(theme.primary.base).build(cx))
                .on_search(|st: &mut GalleryState, _| {
                    st.search_query_count += 1;
                    st.feedback.message.info(format!("语音搜索 #{}", st.search_query_count));
                })
                .build(cx),
        );

    // 6. search-input-loading.tsx
    let d_search_loading = col()
        .w_full()
        .gap(16.0)
        .child(SearchInput::new("inp-doc-srch-load-1", &empty_ed).placeholder("input search loading default").loading(true).build(cx))
        .child(SearchInput::new("inp-doc-srch-load-2", &empty_ed).placeholder("input search loading with enterButton").enter_button_icon(true).loading(true).build(cx))
        .child(SearchInput::new("inp-doc-srch-load-3", &empty_ed).placeholder("input search text").enter_button("Search").size(ComponentSize::Large).loading(true).build(cx));

    // 7. textarea.tsx
    let d_textarea = col()
        .w_full()
        .gap(16.0)
        .child(TextArea::new("inp-doc-ta-1", &empty_ed).rows(4).build(cx))
        .child(TextArea::new("inp-doc-ta-2", &empty_ed).rows(4).placeholder("maxLength is 6").max_length(6).build(cx));

    // 8. autosize-textarea.tsx
    let d_autosize = col()
        .w_full()
        .gap(24.0)
        .child(TextArea::new("inp-doc-as-1", &empty_ed).placeholder("Autosize height based on content lines").auto_size_bool(true).build(cx))
        .child(TextArea::new("inp-doc-as-2", &empty_ed).placeholder("Autosize height with minimum and maximum number of lines").auto_size(2, 6).build(cx))
        .child(
            TextArea::new("inp-doc-as-3", &s.inp_autosize_edit)
                .placeholder("Controlled autosize")
                .auto_size(3, 5)
                .on_edit(|st: &mut GalleryState| &mut st.inp_autosize_edit)
                .build(cx),
        );

    // 9. otp.tsx
    let blue_c = hex(0x1677FF);
    let red_c = hex(0xFF4D4F);
    let d_otp = col()
        .w_full()
        .gap(16.0)
        .items_start()
        .child(title_l5("With formatter (Upcase)", theme))
        .child(OtpInput::new("inp-doc-otp-1", &empty_ed).uppercase(true).build(cx))
        .child(title_l5("With Disabled", theme))
        .child(OtpInput::new("inp-doc-otp-2", &empty_ed).disabled(true).build(cx))
        .child(title_l5("With Length (8)", theme))
        .child(OtpInput::new("inp-doc-otp-3", &empty_ed).length(8).build(cx))
        .child(title_l5("With variant", theme))
        .child(OtpInput::new("inp-doc-otp-4", &empty_ed).variant(Variant::Filled).build(cx))
        .child(title_l5("With custom display character", theme))
        .child(OtpInput::new("inp-doc-otp-5", &empty_ed).mask_char("🔒").build(cx))
        .child(title_l5("With custom ReactNode separator", theme))
        .child(OtpInput::new("inp-doc-otp-6", &empty_ed).separator("/").build(cx))
        .child(title_l5("With custom function separator", theme))
        .child({
            let sep_font = theme.font_base();
            OtpInput::new("inp-doc-otp-7", &empty_ed)
                .separator_fn(move |i| {
                    Some(
                        text("—")
                            .font(sep_font)
                            .color(if i & 1 != 0 { red_c } else { blue_c }),
                    )
                })
                .build(cx)
        });

    let mut demos = vec![
        CodeBoxSpec::new(
            "inp-basic",
            "基本使用",
            "基本使用。",
            "Input::new(\"in\", &s.text).placeholder(\"Basic usage\").on_edit(|st: &mut S| &mut st.text).build(&theme)",
            d_basic,
        ),
        CodeBoxSpec::new(
            "inp-size",
            "三种大小",
            "我们为 Input 输入框定义了三种尺寸（大、中、小），高度分别为 40px、32px 和 24px。",
            "Input::new(\"lg\", &ed).size(ComponentSize::Large).placeholder(\"large size\").prefix_icon(&icons::USER).build(&theme)",
            d_size,
        ),
        CodeBoxSpec::new(
            "inp-variants",
            "形态变体",
            "Input 形态变体，可选 outlined、filled、borderless、underlined 四种形态。",
            "Input::new(\"in\", &ed).variant(Variant::Filled).placeholder(\"Filled\").build(&theme)",
            d_variants,
        )
        .ribbon("5.13.0"),
        CodeBoxSpec::new(
            "inp-compact",
            "紧凑模式",
            "使用 Space.Compact 创建紧凑模式，支持 Input、Select、SearchInput、Button 与 SpaceAddon 无缝拼接。",
            "SpaceCompact::new().block(true).child(SpaceAddon::new(\"https://\").build(cx)).child(SearchInput::new(\"s\", &ed).build(cx)).build(cx)",
            d_compact,
        ),
        CodeBoxSpec::new(
            "inp-search",
            "搜索框",
            "带有搜索按钮的输入框，支持默认图标按钮、主按钮图标 enter_button_icon(true)、主按钮文案 enterButton、前置前缀与 allowClear。",
            "SearchInput::new(\"s\", &ed).enter_button(\"Search\").size(ComponentSize::Large).allow_clear(true).build(cx)",
            d_search,
        ),
        CodeBoxSpec::new(
            "inp-search-loading",
            "搜索框 loading",
            "用于 onSearch 的时候展示 loading。",
            "SearchInput::new(\"s\", &ed).enter_button(\"Search\").size(ComponentSize::Large).loading(true).build(cx)",
            d_search_loading,
        ),
        CodeBoxSpec::new(
            "inp-textarea",
            "文本域",
            "用于多行输入。",
            "TextArea::new(\"ta\", &ed).rows(4).max_length(6).build(&theme)",
            d_textarea,
        ),
        CodeBoxSpec::new(
            "inp-autosize",
            "适应文本高度的文本域",
            "autoSize 属性适用于 textarea 节点，并且只有高度会自动变化。另外 auto_size 可以指定最小行数和最大行数。",
            "TextArea::new(\"ta\", &ed).auto_size(2, 6).build(&theme)",
            d_autosize,
        ),
        CodeBoxSpec::new(
            "inp-otp",
            "一次性密码框",
            "一次性密码输入框，支持逐格焦点、方向键切换、整串粘贴、formatter、mask 与自定义 separatorFn。",
            "OtpInput::new(\"otp\", &s.otp).length(6).uppercase(true).separator(\"/\").build(&theme)",
            d_otp,
        )
        .ribbon("5.16.0"),
    ];
    demos.extend(demos_part_b(s, cx));

    render_doc_page(
        meta,
        s,
        cx,
        true,
        demos,
        vec![
            ApiRow::new("variant / size / status", "形态变体 / 三档尺寸 / 校验状态", "Variant / ComponentSize / ValidateStatus", "Outlined / Middle / None"),
            ApiRow::new("prefix / suffix / allow_clear / clear_icon", "前缀与后缀节点 / 清除按钮与自定义图标", "Option<El> / bool / Option<&Icon>", "false / None"),
            ApiRow::new("count / show_count / max_length / count_max", "CountConfig 定制计数 / 字数展示 / 硬截断 / 软上限", "CountConfig / bool / Option<usize>", "None / false"),
            ApiRow::new("styles / styles_fn", "自定义各语义化结构样式（对象或状态函数）", "InputStyles / TextAreaStyles / SearchStyles / OtpStyles", "None"),
            ApiRow::new("SearchInput::enter_button / enter_button_icon / loading", "主按钮确认文案 / 蓝底图标按钮 / 加载旋转态", "String / bool / bool", "Default / false"),
            ApiRow::new("PasswordInput::visibility_toggle / icon_render / suffix", "显隐切换 / 自定义图标渲染 / 5.27+ 后缀", "bool / Fn(bool)->El / Option<El>", "true / None"),
            ApiRow::new("TextArea::rows / auto_size / auto_size_bool / resizable", "固定行数 / 自适应行高区间 / 是否允许拖拽调高", "usize / (usize, usize) / bool", "(3, 6) / true for rows"),
            ApiRow::new("OtpInput::length / formatter / mask / separator / separator_fn", "验证码长度 / 格式化 / 掩码字符 / 分隔符或索引函数", "usize / Fn(&str)->String / String / Fn(usize)", "6 / None"),
            ApiRow::new("focus_edit / focus_uncontrolled_input", "编程式聚焦与选区定位 (Start / End / All)", "FocusCursor", "-"),
        ],
        vec![
            TokenRow::new("paddingInline / paddingInlineSM", "输入框水平内边距", "f32", "11.0 / 7.0"),
            TokenRow::new("paddingBlock / paddingBlockLG", "输入框垂直内边距", "f32", "4.0 / 7.0"),
            TokenRow::new("addonBg", "前后置拼接标签底色", "Color", "rgba(0,0,0,0.02)"),
            TokenRow::new("hoverBorderColor / activeBorderColor", "悬浮态与激活态边框色", "Color", "#4096FF / #1677FF"),
            TokenRow::new("activeShadow / errorActiveShadow", "激活态与错误态焦点光晕", "Shadow", "0 0 0 2px rgba(5,145,255,0.1)"),
        ],
    )
}

fn sanitize_numeric_str(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut has_dot = false;
    for (i, ch) in raw.chars().enumerate() {
        if ch == '-' && i == 0 {
            out.push(ch);
        } else if ch.is_ascii_digit() {
            out.push(ch);
        } else if ch == '.' && !has_dot {
            has_dot = true;
            out.push(ch);
        }
    }
    out
}

fn format_numeric_tooltip(raw: &str) -> String {
    if raw.is_empty() {
        return "Input a number".into();
    }
    if raw == "-" {
        return "-".into();
    }
    let (neg, rest) = match raw.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, raw),
    };
    let (int_part, frac_part) = match rest.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (rest, None),
    };
    let int_digits = if int_part.is_empty() { "0" } else { int_part };
    let mut grouped_rev = String::with_capacity(int_digits.len() + 6);
    for (idx, ch) in int_digits.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            grouped_rev.push(',');
        }
        grouped_rev.push(ch);
    }
    let grouped: String = grouped_rev.chars().rev().collect();
    let mut res = if neg { format!("-{grouped}") } else { grouped };
    if let Some(frac) = frac_part && !frac.is_empty() {
        res.push('.');
        res.push_str(frac);
    }
    res
}

fn normalize_numeric_blur(raw: &str) -> String {
    let trimmed = raw.trim_end_matches('.');
    if trimmed == "-" || trimmed.is_empty() {
        return String::new();
    }
    let (neg, body) = match trimmed.strip_prefix('-') {
        Some(b) => (true, b),
        None => (false, trimmed),
    };
    let clean_body = match body.split_once('.') {
        Some((i, f)) => {
            let i_clean = i.trim_start_matches('0');
            let i_norm = if i_clean.is_empty() { "0" } else { i_clean };
            if f.is_empty() { i_norm.to_owned() } else { format!("{i_norm}.{f}") }
        }
        None => {
            let clean = body.trim_start_matches('0');
            if clean.is_empty() { "0".to_owned() } else { clean.to_owned() }
        }
    };
    if neg && clean_body != "0" { format!("-{clean_body}") } else { clean_body }
}

fn demos_part_b(
    s: &GalleryState,
    cx: &UiCtx,
) -> Vec<CodeBoxSpec> {
    let theme = cx.theme();
    let empty_ed = TextEdit::default();
    let exceed_seed = TextEdit::new("Hello, antd!");
    let emoji_seed = TextEdit::new("🔥🔥🔥");
    let capped_emoji_seed = TextEdit::new("🔥 antd");
    let ta_style_seed = TextEdit::new("TextArea");
    let pwd_style_seed = TextEdit::new("Password");

    // 10. tooltip.tsx
    let num_tip_title = format_numeric_tooltip(&s.inp_tooltip_edit.text);
    let num_inp = Input::new("inp-doc-tooltip-num", &s.inp_tooltip_edit)
        .width(120.0)
        .placeholder("Input a number")
        .max_length(16)
        .on_edit(|st: &mut GalleryState| &mut st.inp_tooltip_edit)
        .on_focus_change(|st: &mut GalleryState, foc, _| st.inp_tooltip_focused = foc)
        .on_change(|st: &mut GalleryState, _| {
            let clean = sanitize_numeric_str(&st.inp_tooltip_edit.text);
            if clean != st.inp_tooltip_edit.text {
                st.inp_tooltip_edit = TextEdit::new(clean);
            }
        })
        .on_blur(|st: &mut GalleryState, _| {
            let normalized = normalize_numeric_blur(&st.inp_tooltip_edit.text);
            if normalized != st.inp_tooltip_edit.text {
                st.inp_tooltip_edit = TextEdit::new(normalized);
            }
        })
        .build(cx);
    let d_tooltip = Tooltip::new("inp-doc-num-tip", num_tip_title, num_inp)
        .placement(Placement::TopLeft)
        .open(s.inp_tooltip_focused)
        .build(cx);

    // 11. presuffix.tsx
    let info_tip = Tooltip::new(
        "inp-doc-pre-info-tip",
        "Extra information",
        AntIcon::new(&icons::INFO_CIRCLE)
            .size(14.0)
            .color(theme.color_text_tertiary)
            .build(cx),
    )
    .build(cx);
    let d_presuffix = col()
        .gap(16.0)
        .child(
            Input::new("inp-doc-pre-user", &empty_ed)
                .placeholder("Enter your username")
                .prefix(AntIcon::new(&icons::USER).size(14.0).color(theme.color_text_quaternary).build(cx))
                .suffix(info_tip)
                .build(cx),
        )
        .child(
            Input::new("inp-doc-pre-rmb", &empty_ed)
                .prefix(text("￥").font(theme.font_base()).color(theme.color_text))
                .suffix(text("RMB").font(theme.font_base()).color(theme.color_text))
                .build(cx),
        )
        .child(
            Input::new("inp-doc-pre-rmb-dis", &empty_ed)
                .prefix(text("￥").font(theme.font_base()))
                .suffix(text("RMB").font(theme.font_base()))
                .disabled(true)
                .build(cx),
        )
        .child(
            PasswordInput::new("inp-doc-pre-pwd", &empty_ed, false)
                .placeholder("input password support suffix")
                .suffix(AntIcon::new(&icons::LOCK).size(14.0).color(theme.color_text_tertiary).build(cx))
                .build(cx),
        );

    // 12. password-input.tsx
    let pwd_eye_c = theme.color_text_tertiary;
    let d_password = col()
        .gap(8.0)
        .child(PasswordInput::new("inp-doc-pwd-1", &empty_ed, false).placeholder("input password").build(cx))
        .child(
            PasswordInput::new("inp-doc-pwd-icon", &empty_ed, false)
                .placeholder("input password")
                .icon_render(move |visible| {
                    if visible {
                        rune::icon(&icons::EYE_TWO_TONE, 14.0)
                    } else {
                        rune::icon(&icons::EYE_INVISIBLE, 14.0).color(pwd_eye_c)
                    }
                })
                .build(cx),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    PasswordInput::new("inp-doc-pwd-ctrl", &empty_ed, s.inp_pwd_visible)
                        .placeholder("input password")
                        .on_toggle_visible(|st: &mut GalleryState| st.inp_pwd_visible = !st.inp_pwd_visible)
                        .build(cx)
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(
                    el().w(80.0).child(
                        Button::new(if s.inp_pwd_visible { "Hide" } else { "Show" })
                            .key("inp-doc-pwd-btn")
                            .block(true)
                            .on_press(|st: &mut GalleryState| st.inp_pwd_visible = !st.inp_pwd_visible)
                            .build(cx),
                    ),
                ),
        )
        .child(
            PasswordInput::new("inp-doc-pwd-dis", &empty_ed, false)
                .disabled(true)
                .placeholder("disabled input password")
                .build(cx),
        );

    // 13. allowClear.tsx
    let d_allow_clear = col()
        .gap(16.0)
        .child(
            Input::new("inp-doc-clr-in", &empty_ed)
                .placeholder("input with clear icon")
                .allow_clear(true)
                .build(cx),
        )
        .child(
            TextArea::new("inp-doc-clr-ta", &empty_ed)
                .placeholder("textarea with clear icon")
                .rows(2)
                .allow_clear(true)
                .build(cx),
        );

    // 14. show-count.tsx
    let d_show_count = col()
        .gap(24.0)
        .child(Input::new("inp-doc-cnt-in", &empty_ed).show_count(true).max_length(20).build(cx))
        .child(
            TextArea::new("inp-doc-cnt-ta", &empty_ed)
                .show_count(true)
                .max_length(100)
                .rows(2)
                .resizable(true)
                .placeholder("can resize")
                .build(cx),
        )
        .child(
            TextArea::new("inp-doc-cnt-ta-fixed", &empty_ed)
                .show_count(true)
                .max_length(100)
                .height(120.0)
                .resizable(false)
                .placeholder("disable resize")
                .build(cx),
        );

    // 15. advance-count.tsx
    let d_advance_count = col()
        .gap(16.0)
        .child(
            col().gap(6.0).child(title_l5("Exceed Max", theme)).child(
                Input::new("inp-doc-adv-exceed", &exceed_seed)
                    .count(CountConfig::new().show(true).max(10))
                    .build(cx),
            ),
        )
        .child(
            col().gap(6.0).child(title_l5("Emoji count as length 1", theme)).child(
                Input::new("inp-doc-adv-emoji", &emoji_seed)
                    .count(CountConfig::new().show(true).strategy(count_graphemes))
                    .build(cx),
            ),
        )
        .child(
            col().gap(6.0).child(title_l5("Not exceed max", theme)).child(
                Input::new("inp-doc-adv-cap", &capped_emoji_seed)
                    .count(
                        CountConfig::new()
                            .show(true)
                            .max(6)
                            .strategy(count_graphemes)
                            .exceed_formatter(truncate_graphemes),
                    )
                    .build(cx),
            ),
        );

    // 16. status.tsx
    let d_status = col()
        .gap(8.0)
        .child(Input::new("inp-doc-err", &empty_ed).status(ValidateStatus::Error).placeholder("Error").build(cx))
        .child(Input::new("inp-doc-warn", &empty_ed).status(ValidateStatus::Warning).placeholder("Warning").build(cx))
        .child(Input::new("inp-doc-err-pre", &empty_ed).status(ValidateStatus::Error).prefix_icon(&icons::CLOCK_CIRCLE).placeholder("Error with prefix").build(cx))
        .child(Input::new("inp-doc-warn-pre", &empty_ed).status(ValidateStatus::Warning).prefix_icon(&icons::CLOCK_CIRCLE).placeholder("Warning with prefix").build(cx));

    // 17. focus.tsx
    let d_focus = col()
        .w_full()
        .gap(16.0)
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(8.0)
                .center_y()
                .child(
                    Button::new("Focus at first")
                        .key("inp-doc-focus-first")
                        .on_press_tx(|st: &mut GalleryState, tx| {
                            focus_edit(&mut st.inp_focus_edit, "inp-doc-focus-target", FocusCursor::Start, tx);
                        })
                        .build(cx),
                )
                .child(
                    Button::new("Focus at last")
                        .key("inp-doc-focus-last")
                        .on_press_tx(|st: &mut GalleryState, tx| {
                            focus_edit(&mut st.inp_focus_edit, "inp-doc-focus-target", FocusCursor::End, tx);
                        })
                        .build(cx),
                )
                .child(
                    Button::new("Focus to select all")
                        .key("inp-doc-focus-all")
                        .on_press_tx(|st: &mut GalleryState, tx| {
                            focus_edit(&mut st.inp_focus_edit, "inp-doc-focus-target", FocusCursor::All, tx);
                        })
                        .build(cx),
                )
                .child(
                    Button::new("Focus prevent scroll")
                        .key("inp-doc-focus-ps")
                        .on_press_tx(|_: &mut GalleryState, tx| {
                            tx.focus("inp-doc-focus-target", false);
                        })
                        .build(cx),
                )
                .child(
                    Switch::new("inp-doc-focus-sw", s.inp_focus_is_input)
                        .checked_children("Input")
                        .unchecked_children("TextArea")
                        .on_change(|st: &mut GalleryState| st.inp_focus_is_input = !st.inp_focus_is_input)
                        .build(cx),
                ),
        )
        .child(if s.inp_focus_is_input {
            Input::new("inp-doc-focus-target", &s.inp_focus_edit)
                .on_edit(|st: &mut GalleryState| &mut st.inp_focus_edit)
                .build(cx)
        } else {
            TextArea::new("inp-doc-focus-target", &s.inp_focus_edit)
                .rows(2)
                .on_edit(|st: &mut GalleryState| &mut st.inp_focus_edit)
                .build(cx)
        });

    // 18. style-class.tsx
    let d_style_class = col()
        .gap(20.0)
        .child(Input::new("inp-doc-sc-obj", &empty_ed).placeholder("Object").build(cx))
        .child(
            Input::new("inp-doc-sc-fn", &empty_ed)
                .placeholder("Function")
                .size(ComponentSize::Middle)
                .styles_fn(|info| {
                    if info.size == ComponentSize::Middle {
                        InputStyles::default().root_border_color(hex(0x696FC7))
                    } else {
                        InputStyles::default()
                    }
                })
                .build(cx),
        )
        .child(
            TextArea::new("inp-doc-sc-ta", &ta_style_seed)
                .show_count(true)
                .rows(2)
                .styles_fn(|info| {
                    if info.show_count {
                        TextAreaStyles::default()
                            .root_border_color(hex(0xBDE3C3))
                            .resizable(false)
                            .count_color(hex(0xBDE3C3))
                    } else {
                        TextAreaStyles::default()
                    }
                })
                .build(cx),
        )
        .child(
            PasswordInput::new("inp-doc-sc-pwd", &pwd_style_seed, false)
                .size(ComponentSize::Middle)
                .styles_fn(|info| {
                    if info.size == ComponentSize::Middle {
                        InputStyles::default().root_border_color(hex(0xF5D3C4))
                    } else {
                        InputStyles::default()
                    }
                })
                .build(cx),
        )
        .child(
            OtpInput::new("inp-doc-sc-otp", &empty_ed)
                .size(ComponentSize::Middle)
                .length(6)
                .separator("*")
                .styles_fn(|info| {
                    if info.size == ComponentSize::Middle {
                        OtpStyles::default()
                            .root_border_width(1.0)
                            .input_border_color(hex(0x6E8CFB))
                            .input_width(32.0)
                    } else {
                        OtpStyles::default()
                    }
                })
                .build(cx),
        )
        .child(
            SearchInput::new("inp-doc-sc-search", &empty_ed)
                .size(ComponentSize::Large)
                .placeholder("Search")
                .styles_fn(|info| {
                    if info.size == ComponentSize::Large {
                        let c = hex(0x4DA8DA);
                        SearchStyles::default()
                            .input_color(c)
                            .input_border_color(c)
                            .prefix_color(c)
                            .suffix_color(c)
                            .count_color(c)
                            .button_color(c)
                            .button_border_color(c)
                            .button_icon_color(c)
                    } else {
                        SearchStyles::default()
                    }
                })
                .build(cx),
        );

    vec![
        CodeBoxSpec::new(
            "inp-tooltip",
            "输入时格式化展示",
            "结合 Tooltip 组件，实现一个数值输入框，方便内容超长时的全量展现。",
            "Tooltip::new(\"tip\", fmt(&s.val), Input::new(\"num\", &s.val).width(120.0).on_focus_change(...).build(cx)).open(s.focused).placement(Placement::TopLeft).build(cx)",
            d_tooltip,
        ),
        CodeBoxSpec::new(
            "inp-presuffix",
            "前缀和后缀",
            "在输入框上添加前缀或后缀图标。注意：Input.Password 的 suffix 属性在 >=5.27.0 版本支持。",
            "Input::new(\"in\", &ed).prefix_icon(&icons::USER).suffix(tip).build(cx)",
            d_presuffix,
        ),
        CodeBoxSpec::new(
            "inp-password",
            "密码框",
            "密码框，支持自定义切换图标 iconRender 与受控 visibilityToggle。",
            "PasswordInput::new(\"pwd\", &s.pwd, s.vis).on_toggle_visible(...).build(cx)",
            d_password,
        ),
        CodeBoxSpec::new(
            "inp-allow-clear",
            "带移除图标",
            "带移除图标的输入框，点击图标删除所有内容。Input 和 TextArea 均支持通过 allowClear 配置清除按钮。",
            "Input::new(\"in\", &ed).allow_clear(true).build(cx)",
            d_allow_clear,
        ),
        CodeBoxSpec::new(
            "inp-show-count",
            "带字数提示",
            "展示字数提示，支持 TextArea 拖拽调高与禁用拖拽。",
            "TextArea::new(\"ta\", &ed).show_count(true).max_length(100).rows(2).resizable(true).build(cx)",
            d_show_count,
        ),
        CodeBoxSpec::new(
            "inp-advance-count",
            "定制计数能力",
            "通过 CountConfig 定制字数统计策略（如 emoji 以 1 计算）、超过 max 标红提示及 exceedFormatter 截断。",
            "Input::new(\"in\", &ed).count(CountConfig::new().show(true).max(6).strategy(count_graphemes).exceed_formatter(truncate_graphemes)).build(cx)",
            d_advance_count,
        )
        .ribbon(">= 5.10.0"),
        CodeBoxSpec::new(
            "inp-status",
            "自定义状态",
            "使用 status 为 Input 添加状态，可选 error 或者 warning。",
            "Input::new(\"err\", &ed).status(ValidateStatus::Error).prefix_icon(&icons::CLOCK_CIRCLE).build(cx)",
            d_status,
        ),
        CodeBoxSpec::new(
            "inp-focus",
            "聚焦",
            "通过 focus_edit(..., FocusCursor::Start | End | All) 控制输入框聚焦位置与全选，支持切换 Input / TextArea。",
            "focus_edit(&mut s.edit, \"target\", FocusCursor::All, tx)",
            d_focus,
        ),
        CodeBoxSpec::new(
            "inp-style-class",
            "自定义语义结构的样式和类",
            "通过 styles / styles_fn 传入对象或函数，自定义 Input、TextArea、PasswordInput、OtpInput 与 SearchInput 的各语义化结构样式。",
            "Input::new(\"in\", &ed).styles_fn(|info| InputStyles::default().root_border_color(hex(0x696FC7))).build(cx)",
            d_style_class,
        )
        .ribbon("6.0.0"),
    ]
}
