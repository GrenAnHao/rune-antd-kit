//! Dedicated Ant Design v6 documentation page for `DatePicker` (all 25 official visible demos).

use antd_rune::icons;
use antd_rune::prelude::*;
use rune::{Cursor, El, TextStyle, col, el, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::docs::{mutate_doc, read_doc};
use crate::state::GalleryState;

#[derive(Clone)]
struct DatePickerDemoState {
    pub switch_mode: String,
    pub switch_open: bool,
    pub size_mode: ComponentSize,
    pub placement: Placement,
    pub comp_slider_day: f32,
    pub comp_open: bool,
    pub comp_val: Option<CalendarDate>,
    pub ext_dd_open: bool,
    pub ext_panel_open: bool,
    pub ext_date: CalendarDate,
    pub ext_rdd_open: bool,
    pub ext_rpanel_open: bool,
    pub ext_rstart: Option<CalendarDate>,
    pub ext_rend: Option<CalendarDate>,
    pub ext_rview: CalendarDate,
    pub ext_rsel_start: Option<CalendarDate>,
    pub ext_rsel_end: Option<CalendarDate>,
}

impl Default for DatePickerDemoState {
    fn default() -> Self {
        let today = CalendarDate::today();
        Self {
            switch_mode: "time".into(),
            switch_open: false,
            size_mode: ComponentSize::Middle,
            placement: Placement::TopLeft,
            comp_slider_day: 0.0,
            comp_open: false,
            comp_val: None,
            ext_dd_open: false,
            ext_panel_open: false,
            ext_date: today,
            ext_rdd_open: false,
            ext_rpanel_open: false,
            ext_rstart: Some(today),
            ext_rend: Some(today.add_days(1)),
            ext_rview: today.first_of_month(),
            ext_rsel_start: Some(today),
            ext_rsel_end: Some(today.add_days(1)),
        }
    }
}

pub fn render(
    meta: &ComponentMeta,
    s: &GalleryState,
    cx: &UiCtx,
) -> El {
    let today = CalendarDate::today();
    let view = s.date_view;
    let dp: DatePickerDemoState = read_doc(cx, "state");
    let (sw_mode, sw_open) = (dp.switch_mode, dp.switch_open);

    // 1. basic.tsx
    let d_basic = col()
        .w_full()
        .gap(8.0)
        .child(
            DatePicker::new("dp-basic-date", s.date_val, view)
                .open(s.date_open)
                .on_toggle(|st: &mut GalleryState| st.date_open = !st.date_open)
                .on_close(|st: &mut GalleryState, _| st.date_open = false)
                .on_change(|st: &mut GalleryState, d, _| st.date_val = d)
                .on_view_change(|st: &mut GalleryState, m, _| st.date_view = m)
                .build(cx),
        )
        .child(DatePicker::new("dp-basic-week", None, view).picker(PickerMode::Week).build(cx))
        .child(DatePicker::new("dp-basic-month", None, view).picker(PickerMode::Month).build(cx))
        .child(DatePicker::new("dp-basic-quarter", None, view).picker(PickerMode::Quarter).build(cx))
        .child(DatePicker::new("dp-basic-year", None, view).picker(PickerMode::Year).build(cx));

    // 2. range-picker.tsx
    let d_range_picker = col()
        .w_full()
        .min_w(0.0)
        .gap(12.0)
        .child(RangePicker::new("dp-rp-date", None, None, view).build(cx))
        .child(RangePicker::new("dp-rp-time", None, None, view).show_time(true).build(cx))
        .child(RangePicker::new("dp-rp-week", None, None, view).picker(PickerMode::Week).build(cx))
        .child(RangePicker::new("dp-rp-month", None, None, view).picker(PickerMode::Month).build(cx))
        .child(RangePicker::new("dp-rp-quarter", None, None, view).picker(PickerMode::Quarter).build(cx))
        .child(
            RangePicker::new("dp-rp-year", None, None, view)
                .picker(PickerMode::Year)
                .ids("startInput", "endInput")
                .build(cx),
        );

    // 3. multiple.tsx
    let mul_defaults = vec![
        CalendarDate::new(2000, 1, 1),
        CalendarDate::new(2000, 1, 3),
        CalendarDate::new(2000, 1, 5),
    ];
    let mul_view = CalendarDate::new(2000, 1, 1);
    let d_multiple = col()
        .w_full()
        .gap(8.0)
        .child(
            DatePicker::new("dp-mul-sm", None, mul_view)
                .multiple(true)
                .values(mul_defaults.clone())
                .max_tag_count_responsive(true)
                .size(ComponentSize::Small)
                .build(cx),
        )
        .child(
            DatePicker::new("dp-mul-md", None, mul_view)
                .multiple(true)
                .values(mul_defaults.clone())
                .max_tag_count_responsive(true)
                .build(cx),
        )
        .child(
            DatePicker::new("dp-mul-lg", None, mul_view)
                .multiple(true)
                .values(mul_defaults)
                .max_tag_count_responsive(true)
                .size(ComponentSize::Large)
                .build(cx),
        );

    // 4. needConfirm.tsx
    let d_need_confirm = DatePicker::new("dp-nc", None, view)
        .need_confirm(true)
        .build(cx);

    // 5. switchable.tsx
    let sw_opts = vec![
        SelectOption::new("time", "Time"),
        SelectOption::new("date", "Date"),
        SelectOption::new("week", "Week"),
        SelectOption::new("month", "Month"),
        SelectOption::new("quarter", "Quarter"),
        SelectOption::new("year", "Year"),
    ];
    let sw_picker = match sw_mode.as_str() {
        "time" => TimePicker::new("dp-sw-time", None).build(cx),
        "week" => DatePicker::new("dp-sw-week", None, view).picker(PickerMode::Week).build(cx),
        "month" => DatePicker::new("dp-sw-month", None, view).picker(PickerMode::Month).build(cx),
        "quarter" => DatePicker::new("dp-sw-quarter", None, view).picker(PickerMode::Quarter).build(cx),
        "year" => DatePicker::new("dp-sw-year", None, view).picker(PickerMode::Year).build(cx),
        _ => DatePicker::new("dp-sw-date", None, view).build(cx),
    };
    let d_switchable = row()
        .w_full()
        .flex_wrap()
        .gap(8.0)
        .center_y()
        .child(
            Select::new("dp-sw-select", sw_opts)
                .value(Some(&sw_mode))
                .open(sw_open)
                .on_toggle(|st: &mut GalleryState| mutate_doc::<DatePickerDemoState>(st, "date-picker", "state", |l| l.switch_open = !l.switch_open))
                .on_close(|st: &mut GalleryState, _| mutate_doc::<DatePickerDemoState>(st, "date-picker", "state", |l| l.switch_open = false))
                .on_choose(|st: &mut GalleryState, v, _| mutate_doc::<DatePickerDemoState>(st, "date-picker", "state", |l| l.switch_mode = v.to_owned()))
                .build(cx),
        )
        .child(sw_picker);

    // 6. format.tsx
    let d2015 = CalendarDate::new(2015, 1, 1);
    let d_format = col()
        .w_full()
        .min_w(0.0)
        .gap(12.0)
        .child(
            DatePicker::new("dp-fmt-1", Some(d2015), d2015)
                .format("YYYY/MM/DD")
                .build(cx),
        )
        .child(
            DatePicker::new("dp-fmt-2", Some(d2015), d2015)
                .format_list(vec!["DD/MM/YYYY".into(), "DD/MM/YY".into(), "DD-MM-YYYY".into(), "DD-MM-YY".into()])
                .build(cx),
        )
        .child(
            DatePicker::new("dp-fmt-3", Some(d2015), d2015)
                .picker(PickerMode::Month)
                .format("YYYY/MM")
                .build(cx),
        )
        .child(
            DatePicker::new("dp-fmt-4", Some(today), view)
                .picker(PickerMode::Week)
                .format_fn(|d, _| {
                    let s = d.start_of_week().format_pattern("MM/DD", None, false);
                    let e = d.end_of_week().format_pattern("MM/DD", None, false);
                    format!("{s} ~ {e}")
                })
                .build(cx),
        )
        .child(
            RangePicker::new("dp-fmt-5", Some(d2015), Some(d2015), d2015)
                .format("YYYY/MM/DD")
                .build(cx),
        )
        .child(
            DatePicker::new("dp-fmt-6", Some(d2015), d2015)
                .format_fn(|d, _| format!("custom format: {}", d.format_pattern("YYYY/MM/DD", None, false)))
                .build(cx),
        );

    // 7. time.tsx
    let d_time = col()
        .w_full()
        .min_w(0.0)
        .gap(12.0)
        .child(DatePicker::new("dp-time-single", None, view).show_time(true).build(cx))
        .child(
            RangePicker::new("dp-time-range", None, None, view)
                .show_time_config(ShowTimeConfig::hm())
                .format("YYYY-MM-DD HH:mm")
                .build(cx),
        );

    // 8. mask.tsx
    let d_mask = col()
        .w_full()
        .gap(8.0)
        .child(DatePicker::new("dp-mask-date", None, view).format_mask("YYYY-MM-DD").build(cx))
        .child(
            DatePicker::new("dp-mask-dt", None, view)
                .format_mask("YYYY-MM-DD HH:mm:ss")
                .build(cx),
        );

    // 9. date-range.tsx
    let d_date_range = DatePicker::new(
        "dp-dr-limit",
        Some(CalendarDate::new(2019, 9, 3)),
        CalendarDate::new(2019, 9, 1),
    )
    .min_date(CalendarDate::new(2019, 8, 1))
    .max_date(CalendarDate::new(2020, 10, 31))
    .build(cx);

    let mut demos = vec![
        CodeBoxSpec::new("dp-basic", "基本", "最简单的用法，在浮层中可以选择或者输入日期（支持 Date / Week / Month / Quarter / Year）。", "DatePicker::new(\"dp\", val, view).picker(PickerMode::Week).build(&theme, &mut layer)", d_basic),
        CodeBoxSpec::new("dp-range-picker", "范围选择器", "通过 RangePicker 设置范围选择器，支持日期、日期时间、周、月、季度及年份范围选择。", "RangePicker::new(\"rp\", start, end, view).picker(PickerMode::Month).build(&theme, &mut layer)", d_range_picker),
        CodeBoxSpec::new("dp-multiple", "多选", "多选模式，通过 multiple(true) 启用并配合 max_tag_count_responsive 自适应折叠。", "DatePicker::new(\"dp\", None, view).multiple(true).values(list).max_tag_count_responsive(true).build(&theme, &mut layer)", d_multiple).ribbon("5.14.0"),
        CodeBoxSpec::new("dp-need-confirm", "选择确认", "通过 need_confirm(true) 要求用户点击 OK 按钮后才确认所选值。", "DatePicker::new(\"dp\", val, view).need_confirm(true).build(&theme, &mut layer)", d_need_confirm).ribbon("5.14.0"),
        CodeBoxSpec::new("dp-switchable", "切换不同的选择器", "提供选择器，自由切换不同类型的日期选择器（Time / Date / Week / Month / Quarter / Year）。", "Select::new(\"type\", opts).on_change(...) + DatePicker::new(...).picker(mode)", d_switchable),
        CodeBoxSpec::new("dp-format", "日期格式", "使用 format 属性自定义日期显示格式，或传入 format_fn 返回自定义文案。", "DatePicker::new(\"dp\", Some(d), d).format(\"YYYY/MM/DD\").build(&theme, &mut layer)", d_format),
        CodeBoxSpec::new("dp-time", "日期时间选择", "增加选择时间功能，当 show_time 启用时，RangePicker / DatePicker 需要点击 OK 确认。", "DatePicker::new(\"dp\", val, view).show_time(true).build(&theme, &mut layer)", d_time),
        CodeBoxSpec::new("dp-mask", "格式对齐", "通过 format_mask 配置掩码输入格式，支持键盘输入日期与日历面板双向联动。", "DatePicker::new(\"dp\", None, view).format_mask(\"YYYY-MM-DD\").build(&theme, &mut layer)", d_mask).ribbon("5.14.0"),
        CodeBoxSpec::new("dp-date-range", "日期限定范围", "使用 min_date 和 max_date 限定可选择的起止边界日期。", "DatePicker::new(\"dp\", Some(d), v).min_date(lo).max_date(hi).build(&theme, &mut layer)", d_date_range).ribbon("5.14.0"),
    ];
    demos.extend(demos_part_b(cx));
    demos.extend(demos_part_c(cx));

    render_doc_page(
        meta,
        s,
        cx,
        true,
        demos,
        vec![
            ApiRow::new("picker", "设置选择器类型 (Date / Week / Month / Quarter / Year)", "PickerMode", "Date"),
            ApiRow::new("multiple / max_tag_count_responsive", "开启多选 Tag 模式 / 响应式折叠溢出 Tag", "bool / bool", "false / false"),
            ApiRow::new("show_time / need_confirm / show_now", "增加时间选择 / 是否需点击 OK 确认 / 展示 Now 链接", "bool / ShowTimeConfig / Option<bool>", "false / None / true"),
            ApiRow::new("format / format_mask / buddhist_era", "自定义展示格式、掩码输入或佛历 (+543 年)", "String / Fn / bool", "YYYY-MM-DD / false"),
            ApiRow::new("min_date / max_date / disabled_date / disabled_time", "限制可选边界、禁用特定日期 (含 info.from) 与禁用时刻", "Option<CalendarDate> / Fn", "None"),
            ApiRow::new("cell_render / custom_panel / extra_footer", "定制日期单元格内容、整套自定义面板或额外页脚", "Fn / El", "None"),
            ApiRow::new("presets / preset_items / DatePanel", "左侧快捷预设栏 / 可独立嵌入的日历面板组件", "Vec<DatePreset> / Vec<RangePreset>", "[]"),
            ApiRow::new("RangePicker::disabled_pair / allow_empty / separator", "双侧独立禁用 / 允许单端留空 / 分隔符 (默认 SwapRightOutlined)", "[bool; 2] / El", "[false, false]"),
            ApiRow::new("variant / size / status / placement", "形态变体 / 三档尺寸 / 校验状态 / 四角弹出位置", "Variant / ComponentSize / ValidateStatus / Placement", "Outlined / Middle / BottomLeft"),
            ApiRow::new("prefix / suffix / styles / parts", "自定义前后缀、语义结构样式及 DatePickerPart 定制", "El / PickerStyles / PartModifiers<DatePickerPart>", "None"),
        ],
        vec![
            TokenRow::new("cellWidth / cellHeight", "日期单元格宽与选中徽章高度", "f32", "36.0 / 24.0"),
            TokenRow::new("cellHoverBg / cellActiveWithRangeBg", "悬浮单元格背景 / 区间选中底带色", "Color", "rgba(0,0,0,0.04) / #E6F4FF"),
            TokenRow::new("cellBgDisabled / withoutTimeCellHeight", "禁用日背景 / 月年面板行高", "Color / f32", "rgba(0,0,0,0.04) / 66.0"),
            TokenRow::new("timeColumnWidth / timeColumnHeight / timeCellHeight", "时间选择列宽、高与行高", "f32", "56.0 / 224.0 / 28.0"),
            TokenRow::new("presetsWidth / presetsMaxWidth", "预设边栏最小与最大宽度", "f32", "120.0 / 200.0"),
        ],
    )
}

fn demos_part_b(cx: &UiCtx) -> Vec<crate::code_box::CodeBoxSpec> {
    let theme = cx.theme();
    let (today, now_time) = CalendarDate::now_local();
    let view = today.first_of_month();

    // 10. disabled.tsx
    let d15 = CalendarDate::new(2015, 6, 6);
    let d_disabled = col()
        .w_full()
        .gap(12.0)
        .child(DatePicker::new("dp-dis-1", Some(d15), d15).disabled(true).build(cx))
        .child(DatePicker::new("dp-dis-2", Some(d15), d15).picker(PickerMode::Month).format("YYYY-MM").disabled(true).build(cx))
        .child(RangePicker::new("dp-dis-3", Some(d15), Some(d15), d15).disabled(true).build(cx))
        .child(
            RangePicker::new(
                "dp-dis-4",
                Some(CalendarDate::new(2019, 9, 3)),
                Some(CalendarDate::new(2019, 11, 22)),
                CalendarDate::new(2019, 9, 1),
            )
            .disabled_pair([false, true])
            .build(cx),
        )
        .child(
            DatePicker::new(
                "dp-dis-5",
                Some(CalendarDate::new(2019, 9, 3)),
                CalendarDate::new(2019, 9, 1),
            )
            .min_date(CalendarDate::new(2019, 6, 1))
            .max_date(CalendarDate::new(2020, 6, 30))
            .build(cx),
        );

    // 11. disabled-date.tsx
    let dis_before_eq_today = move |d: CalendarDate, _| d <= today;
    let dis_before_month = move |d: CalendarDate, _| d.month_index() < today.month_index();
    let d_disabled_date = col()
        .w_full()
        .gap(12.0)
        .child(
            DatePicker::new("dp-dd-1", None, view)
                .format("YYYY-MM-DD HH:mm:ss")
                .disabled_date(dis_before_eq_today)
                .disabled_time(|_| DisabledTime {
                    hours: (4..24).collect(),
                    minutes: (30..60).collect(),
                    seconds: vec![55, 56],
                })
                .show_time_config(ShowTimeConfig::hms().default_open_value(TimeValue::new(0, 0, 0)))
                .build(cx),
        )
        .child(
            DatePicker::new("dp-dd-2", None, view)
                .picker(PickerMode::Month)
                .disabled_date(dis_before_month)
                .build(cx),
        )
        .child(
            RangePicker::new("dp-dd-3", None, None, view)
                .disabled_date(dis_before_eq_today)
                .build(cx),
        )
        .child(
            RangePicker::new("dp-dd-4", None, None, view)
                .disabled_date(dis_before_eq_today)
                .disabled_time(|_, part| match part {
                    RangePart::Start => DisabledTime {
                        hours: (4..24).collect(),
                        minutes: (30..60).collect(),
                        seconds: vec![55, 56],
                    },
                    RangePart::End => DisabledTime {
                        hours: (20..24).collect(),
                        minutes: (0..31).collect(),
                        seconds: vec![55, 56],
                    },
                })
                .show_time_config(
                    ShowTimeConfig::hms()
                        .hide_disabled_options(true)
                        .default_range_open_values(TimeValue::new(0, 0, 0), TimeValue::new(11, 59, 59)),
                )
                .format("YYYY-MM-DD HH:mm:ss")
                .build(cx),
        );

    // 12. allow-empty.tsx
    let d_allow_empty = RangePicker::new("dp-ae", None, None, view)
        .placeholders("Start Date", "Till Now")
        .allow_empty([false, true])
        .build(cx);

    // 13. select-in-range.tsx
    let d_select_in_range = col()
        .w_full()
        .gap(8.0)
        .child(text("7 days range").font(TextStyle::new(16.0, 600.0).lh(24.0)).color(theme.color_text))
        .child(
            RangePicker::new("dp-sir-7d", None, None, view)
                .disabled_date(|cur, info| {
                    let Some(from) = info.from else { return false; };
                    let min_d = from.add_days(-6);
                    let max_d = from.add_days(6);
                    match info.mode {
                        PickerPanelMode::Year => cur.year < min_d.year || cur.year > max_d.year,
                        PickerPanelMode::Month => {
                            cur.month_index() < min_d.month_index() || cur.month_index() > max_d.month_index()
                        }
                        _ => cur.diff_days(from).abs() >= 7,
                    }
                })
                .build(cx),
        )
        .child(text("6 months range").font(TextStyle::new(16.0, 600.0).lh(24.0)).color(theme.color_text))
        .child(
            RangePicker::new("dp-sir-6m", None, None, view)
                .picker(PickerMode::Month)
                .disabled_date(|cur, info| {
                    let Some(from) = info.from else { return false; };
                    let min_d = from.add_months(-5);
                    let max_d = from.add_months(5);
                    match info.mode {
                        PickerPanelMode::Year => cur.year < min_d.year || cur.year > max_d.year,
                        _ => cur.month_index() < min_d.month_index() || cur.month_index() > max_d.month_index(),
                    }
                })
                .build(cx),
        );

    // 14. preset-ranges.tsx
    let range_presets = vec![
        RangePreset::new("Last 7 Days", today.add_days(-7), today),
        RangePreset::new("Last 14 Days", today.add_days(-14), today),
        RangePreset::new("Last 30 Days", today.add_days(-30), today),
        RangePreset::new("Last 90 Days", today.add_days(-90), today),
    ];
    let mut time_presets = vec![
        RangePreset::new("Now ~ EOD", today, today)
            .with_times(now_time, TimeValue::new(23, 59, 59)),
    ];
    time_presets.extend(range_presets.clone());
    let d_presets = col()
        .w_full()
        .gap(12.0)
        .child(
            DatePicker::new("dp-pre-single", None, view)
                .presets(vec![
                    ("Yesterday".into(), today.add_days(-1)),
                    ("Last Week".into(), today.add_days(-7)),
                    ("Last Month".into(), today.add_months(-1)),
                ])
                .build(cx),
        )
        .child(
            RangePicker::new("dp-pre-range", None, None, view)
                .preset_items(range_presets)
                .build(cx),
        )
        .child(
            RangePicker::new("dp-pre-range-time", None, None, view)
                .preset_items(time_presets)
                .show_time(true)
                .format("YYYY/MM/DD HH:mm:ss")
                .build(cx),
        );

    // 15. extra-footer.tsx
    let d_extra_footer = col()
        .w_full()
        .gap(12.0)
        .child(DatePicker::new("dp-ef-1", None, view).extra_footer_text("extra footer").build(cx))
        .child(DatePicker::new("dp-ef-2", None, view).extra_footer_text("extra footer").show_time(true).build(cx))
        .child(RangePicker::new("dp-ef-3", None, None, view).extra_footer_text("extra footer").build(cx))
        .child(RangePicker::new("dp-ef-4", None, None, view).extra_footer_text("extra footer").show_time(true).build(cx))
        .child(DatePicker::new("dp-ef-5", None, view).picker(PickerMode::Month).extra_footer_text("extra footer").build(cx));

    // 16. size.tsx
    let sz_mode = read_doc::<DatePickerDemoState>(cx, "state").size_mode;
    let sz_key = match sz_mode {
        ComponentSize::Large => "large",
        ComponentSize::Small => "small",
        ComponentSize::Middle => "medium",
    };
    let d_size = col()
        .w_full()
        .gap(12.0)
        .child(
            RadioGroup::new(
                "dp-size-rg",
                vec![
                    ChoiceOption::new("large", "Large"),
                    ChoiceOption::new("medium", "Medium"),
                    ChoiceOption::new("small", "Small"),
                ],
                sz_key,
            )
            .option_type(RadioOptionType::Button)
            .on_change(|st: &mut GalleryState, v, _| {
                mutate_doc::<DatePickerDemoState>(st, "date-picker", "state", |l| {
                    l.size_mode = match v {
                        "large" => ComponentSize::Large,
                        "small" => ComponentSize::Small,
                        _ => ComponentSize::Middle,
                    };
                });
            })
            .build(cx),
        )
        .child(DatePicker::new("dp-sz-1", None, view).size(sz_mode).build(cx))
        .child(DatePicker::new("dp-sz-2", None, view).size(sz_mode).picker(PickerMode::Month).build(cx))
        .child(RangePicker::new("dp-sz-3", None, None, view).size(sz_mode).build(cx))
        .child(DatePicker::new("dp-sz-4", None, view).size(sz_mode).picker(PickerMode::Week).build(cx));

    // 17. cell-render.tsx
    let render_day1 = |d: CalendarDate, info: PickerCellInfo, origin: El, t: &AntTheme| -> El {
        if info.mode != PickerPanelMode::Date || d.day != 1 {
            return origin;
        }
        let inner_fill = if info.selected {
            t.primary.base
        } else {
            t.color_bg_elevated
        };
        let fg = if info.selected {
            t.color_text_light_solid
        } else if info.disabled || !info.in_view {
            t.color_text_disabled
        } else {
            t.color_text
        };
        el().w(24.0)
            .h(24.0)
            .center()
            .radius(999.0)
            .fill(t.primary.base)
            .child(
                el().w(22.0)
                    .h(22.0)
                    .center()
                    .radius(999.0)
                    .fill(inner_fill)
                    .child(text(d.day.to_string()).font(t.font_base()).color(fg)),
            )
    };
    let d_cell_render = col()
        .w_full()
        .gap(12.0)
        .child(DatePicker::new("dp-cr-1", None, view).cell_render(render_day1).build(cx))
        .child(RangePicker::new("dp-cr-2", None, None, view).cell_render(render_day1).build(cx));

    // 18. components.tsx
    let dp = read_doc::<DatePickerDemoState>(cx, "state");
    let (comp_slider_day, comp_open, comp_val) = (dp.comp_slider_day, dp.comp_open, dp.comp_val);
    let jan1_this_year = CalendarDate::new(today.year, 1, 1);
    let panel_cx = cx.clone();
    let d_components = DatePicker::new("dp-comp-dp", comp_val, jan1_this_year)
        .open(comp_open)
        .show_now(false)
        .on_toggle(|st: &mut GalleryState| mutate_doc::<DatePickerDemoState>(st, "date-picker", "state", |l| l.comp_open = !l.comp_open))
        .on_close(|st: &mut GalleryState, _| mutate_doc::<DatePickerDemoState>(st, "date-picker", "state", |l| l.comp_open = false))
        .on_change(|st: &mut GalleryState, v, _| mutate_doc::<DatePickerDemoState>(st, "date-picker", "state", |l| l.comp_val = v))
        .custom_panel(move |ctx, t| {
            let pick_date = jan1_this_year.add_days(comp_slider_day.round() as i32);
            let p_cx = panel_cx.with_theme(t.clone());
            col()
                .w(288.0)
                .padding(16.0)
                .gap(10.0)
                .child(text("The BEST Picker Panel").font(TextStyle::new(18.0, 600.0).lh(26.0)).color(t.color_text))
                .child(
                    Slider::new("dp-comp-slider", comp_slider_day)
                        .min(0.0)
                        .max(364.0)
                        .on_change(|st: &mut GalleryState, v, _| mutate_doc::<DatePickerDemoState>(st, "date-picker", "state", |l| l.comp_slider_day = v))
                        .build(&p_cx),
                )
                .child(
                    Button::new("That's It!")
                        .key("dp-comp-btn")
                        .primary()
                        .on_press_handler(ctx.select_handler(pick_date))
                        .build(&p_cx),
                )
        })
        .build(cx);

    vec![
        crate::code_box::CodeBoxSpec::new("dp-disabled", "禁用", "选择框的不可用状态。你也可以通过数组单独禁用 RangePicker 的其中一项。", "RangePicker::new(\"rp\", a, b, view).disabled_pair([false, true]).build(&theme, &mut layer)", d_disabled),
        crate::code_box::CodeBoxSpec::new("dp-disabled-date", "不可选择日期和时间", "可用 disabled_date 和 disabled_time 分别禁止选择部分日期和时间，支持 hide_disabled_options。", "DatePicker::new(\"dp\", None, v).disabled_date(...).disabled_time(...).show_time(true)", d_disabled_date),
        crate::code_box::CodeBoxSpec::new("dp-allow-empty", "允许留空", "在 RangePicker 范围选择中，可通过 allow_empty 单独控制起始或结束日期是否允许留空。", "RangePicker::new(\"rp\", None, None, v).placeholders(\"Start Date\", \"Till Now\").allow_empty([false, true])", d_allow_empty),
        crate::code_box::CodeBoxSpec::new("dp-select-in-range", "选择不超过一定的范围", "使用 disabled_date 结合参数中的 info.from 动态限定用户可选择的日期或月份跨度。", "RangePicker::new(\"rp\", None, None, v).disabled_date(|cur, info| ...)", d_select_in_range),
        crate::code_box::CodeBoxSpec::new("dp-presets", "预设范围", "可以预设常用的日期或日期范围以提高用户体验，支持函数式及时间范围预设。", "RangePicker::new(\"rp\", None, None, v).preset_items(presets).build(&theme, &mut layer)", d_presets),
        crate::code_box::CodeBoxSpec::new("dp-extra-footer", "额外的页脚", "在浮层中加入额外的页脚，以满足某些定制信息的需求。", "DatePicker::new(\"dp\", None, v).extra_footer_text(\"extra footer\").build(&theme, &mut layer)", d_extra_footer),
        crate::code_box::CodeBoxSpec::new("dp-size", "三种大小", "三种大小的输入框，若不设置，则为 Medium (32px)。", "DatePicker::new(\"dp\", None, v).size(ComponentSize::Large).build(&theme, &mut layer)", d_size),
        crate::code_box::CodeBoxSpec::new("dp-cell-render", "定制单元格", "使用 cell_render 可以自定义日期单元格的内容和样式（如为每月 1 日绘制主色圆环）。", "DatePicker::new(\"dp\", None, v).cell_render(|d, info, origin, t| ...)", d_cell_render),
        crate::code_box::CodeBoxSpec::new("dp-components", "定制面板", "支持通过 custom_panel 完全替换弹出面板内部控件与确认交互。", "DatePicker::new(\"dp\", val, v).custom_panel(|ctx, theme| ...).build(&theme, &mut layer)", d_components).ribbon("5.14.0"),
    ]
}

fn dp_edit(any: rune::StateAccess<'_>, f: impl FnOnce(&mut DatePickerDemoState)) {
    mutate_doc::<DatePickerDemoState>(any.downcast::<GalleryState>(), "date-picker", "state", f);
}

fn demos_part_c(cx: &UiCtx) -> Vec<crate::code_box::CodeBoxSpec> {
    let theme = cx.theme();
    let today = CalendarDate::today();
    let view = today.first_of_month();

    // 19. external-panel.tsx
    let st: DatePickerDemoState = read_doc(cx, "state");
    let (ext_dd, ext_panel, ext_date, ext_rdd, ext_rpanel, ext_rs, ext_re, ext_rv, ext_sel_s, _ext_sel_e) = (
        st.ext_dd_open,
        st.ext_panel_open,
        st.ext_date,
        st.ext_rdd_open,
        st.ext_rpanel_open,
        st.ext_rstart,
        st.ext_rend,
        st.ext_rview,
        st.ext_rsel_start,
        st.ext_rsel_end,
    );

    let menu_item_btn = |key: &str, lbl: &str, on_press: rune::TxHandler| {
        row()
            .key(key.to_owned())
            .role("menuitem")
            .label(lbl.to_owned())
            .w_full()
            .h(32.0)
            .px(12.0)
            .center_y()
            .radius(theme.border_radius_sm)
            .hover_fill(theme.color_fill_tertiary)
            .cursor(Cursor::Pointer)
            .keyboard_focus_only()
            .on_press(on_press)
            .child(text(lbl.to_owned()).font(theme.font_base()).color(theme.color_text))
    };

    if ext_dd {
        let mut dd_col = col().w(140.0).padding(4.0).gap(2.0)
            .child(menu_item_btn("dp-ext-today", "Today", rune::TxHandler::from_erased(|any, _| {
                let t = CalendarDate::today();
                dp_edit(any, |st| { st.ext_date = t; st.ext_dd_open = false; st.ext_panel_open = false; });
            })))
            .child(menu_item_btn("dp-ext-tomorrow", "Tomorrow", rune::TxHandler::from_erased(|any, _| {
                let t = CalendarDate::today();
                dp_edit(any, |st| { st.ext_date = t.add_days(1); st.ext_dd_open = false; st.ext_panel_open = false; });
            })))
            .child(menu_item_btn("dp-ext-custom", "Customize", rune::TxHandler::from_erased(|any, _| {
                dp_edit(any, |st| { st.ext_panel_open = true; });
            })));
        if ext_panel {
            dd_col = dd_col.child(
                DatePanel::new("dp-ext-panel-inner", Some(ext_date))
                    .on_select(|st: &mut GalleryState, picked, _| {
                        mutate_doc::<DatePickerDemoState>(st, "date-picker", "state", |l| {
                            l.ext_date = picked;
                            l.ext_panel_open = false;
                            l.ext_dd_open = false;
                        });
                    })
                    .build(cx),
            );
        }
        push_external_panel(
            cx,
            "dp-ext-dp-trig",
            "dp-ext-dp-scrim",
            dd_col,
            rune::TxHandler::from_erased(|any, _| {
                dp_edit(any, |st| { st.ext_dd_open = false; st.ext_panel_open = false; });
            }),
        );
    }

    if ext_rdd {
        let mut rdd_col = col().w(160.0).padding(4.0).gap(2.0)
            .child(menu_item_btn("dp-ext-7d", "7 days", rune::TxHandler::from_erased(|any, _| {
                let t = CalendarDate::today();
                dp_edit(any, |st| {
                    st.ext_rstart = Some(t);
                    st.ext_rend = Some(t.add_days(7));
                    st.ext_rdd_open = false;
                    st.ext_rpanel_open = false;
                });
            })))
            .child(menu_item_btn("dp-ext-30d", "30 days", rune::TxHandler::from_erased(|any, _| {
                let t = CalendarDate::today();
                dp_edit(any, |st| {
                    st.ext_rstart = Some(t);
                    st.ext_rend = Some(t.add_days(30));
                    st.ext_rdd_open = false;
                    st.ext_rpanel_open = false;
                });
            })))
            .child(menu_item_btn("dp-ext-rcustom", "Customize", rune::TxHandler::from_erased(|any, _| {
                dp_edit(any, |st| st.ext_rpanel_open = true);
            })));
        if ext_rpanel {
            rdd_col = rdd_col.child(
                DatePanel::new("dp-ext-rpanel-inner", ext_sel_s.or(Some(today)))
                    .view_month(ext_rv)
                    .on_select(|st: &mut GalleryState, picked, _| {
                        mutate_doc::<DatePickerDemoState>(st, "date-picker", "state", |l| {
                            l.ext_rstart = Some(picked);
                            l.ext_rend = Some(picked.add_days(3));
                            l.ext_rsel_start = l.ext_rstart;
                            l.ext_rsel_end = l.ext_rend;
                            l.ext_rpanel_open = false;
                            l.ext_rdd_open = false;
                        });
                    })
                    .build(cx),
            );
        }
        push_external_panel(
            cx,
            "dp-ext-rp-trig",
            "dp-ext-rp-scrim",
            rdd_col,
            rune::TxHandler::from_erased(|any, _| {
                dp_edit(any, |st| { st.ext_rdd_open = false; st.ext_rpanel_open = false; });
            }),
        );
    }

    let range_lbl = match (ext_rs, ext_re) {
        (Some(a), Some(b)) => format!("{} ~ {}", a.format_iso(), b.format_iso()),
        _ => "Select range".into(),
    };
    let d_external_panel = row()
        .w_full()
        .flex_wrap()
        .gap(32.0)
        .child(
            col().gap(10.0)
                .child(text("DatePicker").font(theme.font_base()).color(theme.color_text))
                .child(
                    row()
                        .key("dp-ext-dp-trig")
                        .role("button")
                        .label(ext_date.format_iso())
                        .gap(6.0)
                        .center_y()
                        .cursor(Cursor::Pointer)
                        .keyboard_focus_only()
                        .on_press(rune::TxHandler::from_erased(|any, _| {
                            dp_edit(any, |st| { st.ext_dd_open = !st.ext_dd_open; });
                        }))
                        .child(text(ext_date.format_iso()).font(theme.font_base()).color(theme.color_text))
                        .child(AntIcon::new(&icons::DOWN).size(12.0).color(theme.color_text_tertiary).build(cx)),
                ),
        )
        .child(
            col().gap(10.0)
                .child(text("RangePicker").font(theme.font_base()).color(theme.color_text))
                .child(
                    row()
                        .key("dp-ext-rp-trig")
                        .role("button")
                        .label(range_lbl.clone())
                        .gap(6.0)
                        .center_y()
                        .cursor(Cursor::Pointer)
                        .keyboard_focus_only()
                        .on_press(rune::TxHandler::from_erased(|any, _| {
                            dp_edit(any, |st| { st.ext_rdd_open = !st.ext_rdd_open; });
                        }))
                        .child(text(range_lbl).font(theme.font_base()).color(theme.color_text))
                        .child(AntIcon::new(&icons::DOWN).size(12.0).color(theme.color_text_tertiary).build(cx)),
                ),
        );

    // 20. buddhist-era.tsx
    let d2024 = CalendarDate::new(2024, 1, 1);
    let h4 = |lbl: &str| {
        el().mt(4.0)
            .mb(4.0)
            .child(text(lbl).font(TextStyle::new(20.0, 600.0).lh(28.0)).color(theme.color_text))
    };
    let d_buddhist = col()
        .w_full()
        .gap(8.0)
        .child(h4("By locale props"))
        .child(DatePicker::new("dp-be-1", Some(d2024), d2024).buddhist_era(true).build(cx))
        .child(DatePicker::new("dp-be-2", Some(d2024), d2024).buddhist_era(true).show_time(true).build(cx))
        .child(h4("By ConfigProvider"))
        .child(DatePicker::new("dp-be-3", Some(d2024), d2024).buddhist_era(true).build(cx))
        .child(DatePicker::new("dp-be-4", Some(d2024), d2024).buddhist_era(true).show_time(true).build(cx));

    // 21. status.tsx
    let d_status = col()
        .w_full()
        .gap(12.0)
        .child(DatePicker::new("dp-st-err", None, view).status(ValidateStatus::Error).block(true).build(cx))
        .child(DatePicker::new("dp-st-warn", None, view).status(ValidateStatus::Warning).block(true).build(cx))
        .child(RangePicker::new("dp-st-rerr", None, None, view).status(ValidateStatus::Error).block(true).build(cx))
        .child(RangePicker::new("dp-st-rwarn", None, None, view).status(ValidateStatus::Warning).block(true).build(cx));

    // 22. variant.tsx
    let var_row = |id_s: &str, id_r: &str, var: Variant, ph_s: &str, ph_rs: &str, ph_re: &str| {
        row()
            .w_full()
            .flex_wrap()
            .gap(8.0)
            .child(DatePicker::new(id_s, None, view).placeholder(ph_s).variant(var).build(cx))
            .child(RangePicker::new(id_r, None, None, view).placeholders(ph_rs, ph_re).variant(var).build(cx))
    };
    let d_variants = col()
        .w_full()
        .min_w(0.0)
        .gap(12.0)
        .child(var_row("dp-var-out", "dp-rvar-out", Variant::Outlined, "Outlined", "Outlined Start", "Outlined End"))
        .child(var_row("dp-var-fill", "dp-rvar-fill", Variant::Filled, "Filled", "Filled Start", "Filled End"))
        .child(var_row("dp-var-none", "dp-rvar-none", Variant::Borderless, "Borderless", "Borderless Start", "Borderless End"))
        .child(var_row("dp-var-under", "dp-rvar-under", Variant::Underlined, "Underlined", "Underlined Start", "Underlined End"));

    // 23. style-class.tsx
    let obj_styles = PickerStyles::default()
        .root_border_color(theme.primary.base)
        .root_width(200.0)
        .input_italic(true)
        .suffix_opacity(0.85);
    let purple = hex(0x722ED1);
    let fn_primary = theme.primary.base;
    let d_style_class = col()
        .w_full()
        .gap(12.0)
        .child(
            DatePicker::new("dp-sc-obj", None, view)
                .placeholder("Object")
                .styles(obj_styles)
                .build(cx),
        )
        .child(
            DatePicker::new("dp-sc-fn", None, view)
                .placeholder("Function")
                .size(ComponentSize::Large)
                .styles_fn(move |info| {
                    if info.size == ComponentSize::Large {
                        PickerStyles::default()
                            .root_border_color(purple)
                            .root_width(200.0)
                            .popup(
                                PickerPopupStyles::default()
                                    .container_border_color(purple)
                                    .container_radius(8.0),
                            )
                    } else {
                        PickerStyles::default().root_border_color(fn_primary).root_width(200.0)
                    }
                })
                .build(cx),
        );

    // 24. placement.tsx
    let cur_pl = read_doc::<DatePickerDemoState>(cx, "state").placement;
    let pl_key = match cur_pl {
        Placement::TopRight => "topRight",
        Placement::BottomLeft => "bottomLeft",
        Placement::BottomRight => "bottomRight",
        _ => "topLeft",
    };
    let d_placement = col()
        .w_full()
        .gap(16.0)
        .child(
            RadioGroup::new(
                "dp-pl-rg",
                vec![
                    ChoiceOption::new("topLeft", "topLeft"),
                    ChoiceOption::new("topRight", "topRight"),
                    ChoiceOption::new("bottomLeft", "bottomLeft"),
                    ChoiceOption::new("bottomRight", "bottomRight"),
                ],
                pl_key,
            )
            .option_type(RadioOptionType::Button)
            .on_change(|st: &mut GalleryState, v, _| {
                mutate_doc::<DatePickerDemoState>(st, "date-picker", "state", |l| {
                    l.placement = match v {
                        "topRight" => Placement::TopRight,
                        "bottomLeft" => Placement::BottomLeft,
                        "bottomRight" => Placement::BottomRight,
                        _ => Placement::TopLeft,
                    };
                });
            })
            .build(cx),
        )
        .child(DatePicker::new("dp-pl-single", None, view).placement(cur_pl).build(cx))
        .child(RangePicker::new("dp-pl-range", None, None, view).placement(cur_pl).build(cx));

    // 25. suffix.tsx
    let d_suffix = col()
        .w_full()
        .min_w(0.0)
        .gap(12.0)
        .child(DatePicker::new("dp-suf-1", None, view).suffix_icon(&icons::SMILE).build(cx))
        .child(DatePicker::new("dp-suf-2", None, view).suffix_icon(&icons::SMILE).picker(PickerMode::Month).build(cx))
        .child(RangePicker::new("dp-suf-3", None, None, view).suffix_icon(&icons::SMILE).build(cx))
        .child(DatePicker::new("dp-suf-4", None, view).suffix_icon(&icons::SMILE).picker(PickerMode::Week).build(cx))
        .child(DatePicker::new("dp-suf-5", None, view).suffix_text("ab").build(cx))
        .child(DatePicker::new("dp-suf-6", None, view).suffix_text("ab").picker(PickerMode::Month).build(cx))
        .child(RangePicker::new("dp-suf-7", None, None, view).suffix_text("ab").build(cx))
        .child(DatePicker::new("dp-suf-8", None, view).suffix_text("ab").picker(PickerMode::Week).build(cx))
        .child(DatePicker::new("dp-suf-9", None, view).prefix_icon(&icons::SMILE).picker(PickerMode::Week).build(cx))
        .child(DatePicker::new("dp-suf-10", None, view).prefix_text("Event Period").picker(PickerMode::Week).build(cx))
        .child(RangePicker::new("dp-suf-11", None, None, view).prefix_icon(&icons::SMILE).picker(PickerMode::Week).build(cx))
        .child(RangePicker::new("dp-suf-12", None, None, view).prefix_text("Event Period").picker(PickerMode::Week).build(cx));

    vec![
        crate::code_box::CodeBoxSpec::new("dp-external-panel", "外部使用面板", "可通过 DatePanel 与 push_external_panel 在下拉菜单或外部容器内按需展示与驱动日历面板。", "Dropdown + DatePanel::new(\"panel\", Some(date)).on_select(...).build(&theme)", d_external_panel),
        crate::code_box::CodeBoxSpec::new("dp-buddhist-era", "佛历格式", "开启 buddhist_era(true) 后使用佛历年份 (公元年份 + 543) 展示与解析。", "DatePicker::new(\"dp\", Some(d), d).buddhist_era(true).show_time(true).build(&theme, &mut layer)", d_buddhist).ribbon("5.14.0"),
        crate::code_box::CodeBoxSpec::new("dp-status", "自定义状态", "使用 status 为 DatePicker / RangePicker 添加 Error 或 Warning 校验状态。", "DatePicker::new(\"dp\", None, v).status(ValidateStatus::Error).block(true).build(&theme, &mut layer)", d_status),
        crate::code_box::CodeBoxSpec::new("dp-variants", "形态变体", "支持 Outlined / Filled / Borderless / Underlined 四种 Ant Design v6 形态。", "RangePicker::new(\"rp\", None, None, v).variant(Variant::Filled).build(&theme, &mut layer)", d_variants).ribbon("5.13.0"),
        crate::code_box::CodeBoxSpec::new("dp-style-class", "自定义语义结构的样式和类", "通过 styles 对象或 styles_fn 状态函数精细定制触发器与弹出容器边框、圆角和文本样式。", "DatePicker::new(\"dp\", None, v).styles_fn(|info| ...).build(&theme, &mut layer)", d_style_class).ribbon("6.0.0"),
        crate::code_box::CodeBoxSpec::new("dp-placement", "弹出位置", "可以通过 placement 手动指定弹出的位置（topLeft / topRight / bottomLeft / bottomRight）。", "RangePicker::new(\"rp\", None, None, v).placement(Placement::TopLeft).build(&theme, &mut layer)", d_placement),
        crate::code_box::CodeBoxSpec::new("dp-suffix", "前后缀", "自定义选择器前缀 (prefix) 与后缀 (suffix) 图标或文案。", "DatePicker::new(\"dp\", None, v).prefix_text(\"Event Period\").picker(PickerMode::Week).build(&theme, &mut layer)", d_suffix).ribbon("6.7.0"),
    ]
}
