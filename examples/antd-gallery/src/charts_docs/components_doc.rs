//! Upgraded docs for `LineAreaChart` + `Tiny*`/`RingProgress`, `BarChart`/`ColumnChart`,
//! `PieDonutChart`, and `Heatmap` (Matrix & Calendar).

use antd_rune::charts::{
    BarChart, BarLayoutMode, BarOrientation, BarSeries, CalendarCell, ChartReferenceLine,
    ChartRegionAnnotation, ColumnChart, Heatmap, HeatmapMode, HeatmapScale, LineAreaChart,
    LineAreaMode, LineCurveMode, LineSeries, PieDonutChart, PieLabelMode, PieSlice, RingProgress,
    Sparkline, SparklineKind, TinyArea, TinyColumn, TinyLine,
};
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use rune::{Color, El, col, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::state::GalleryState;

#[inline(never)]
pub fn render_line_area(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let theme = cx.theme();

    let line = LineAreaChart::new(
        "doc-line-area",
        vec!["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]
            .into_iter()
            .map(String::from)
            .collect(),
        vec![
            LineSeries::new("rev", if is_zh { "收入" } else { "Revenue" }, vec![32.0, 48.0, 44.0, 62.0, 74.0, 68.0, 89.0, 94.0, 82.0, 96.0, 108.0, 118.0])
                .area(true),
            LineSeries::new("cost", if is_zh { "成本" } else { "Cost" }, vec![24.0, 29.0, 31.0, 38.0, 42.0, 40.0, 45.0, 48.0, 46.0, 52.0, 54.0, 58.0])
                .area(true)
                .area_opacity(0.18),
            LineSeries::new("ops", if is_zh { "研发" } else { "R&D" }, vec![14.0, 18.0, 19.0, 22.0, 25.0, 24.0, 27.0, 31.0, 28.0, 33.0, 36.0, 39.0])
                .dashed(true),
        ],
    )
    .title(if is_zh { "折线/堆叠/100% 归一化面积 + ChartSlider" } else { "Line / Stacked / 100% Area + ChartSlider" })
    .default_curve(LineCurveMode::Smooth)
    .default_area_mode(LineAreaMode::Standard)
    .show_curve_toggle(true)
    .show_area_mode_toggle(true)
    .show_dots(true)
    .show_slider(true)
    .unit("M")
    .reference_line(ChartReferenceLine::new(80.0).label(if is_zh { "年度目标" } else { "Goal" }).color(theme.warning.base))
    .region_annotation(ChartRegionAnnotation::new(60.0, 90.0).label(if is_zh { "健康区间" } else { "Target Band" }).color(theme.success.base))
    .height(230.0)
    .build(cx);

    let spark_row = row()
        .w_full()
        .flex_wrap()
        .gap(20.0)
        .center_y()
        .child(
            col().gap(4.0).child(text("TinyLine").font(theme.font_sm()).color(theme.color_text_secondary)).child(
                TinyLine::new("doc-sp-line", vec![12.0, 18.0, 11.0, 24.0, 19.0, 29.0, 26.0, 31.0])
                    .size(144.0, 38.0)
                    .show_extrema(true)
                    .show_baseline(true)
                    .build(cx),
            ),
        )
        .child(
            col().gap(4.0).child(text("TinyArea").font(theme.font_sm()).color(theme.color_text_secondary)).child(
                TinyArea::new("doc-sp-area", vec![4.0, 8.0, 6.0, 14.0, 11.0, 19.0, 22.0, 20.0])
                    .color(theme.success.base)
                    .size(144.0, 38.0)
                    .build(cx),
            ),
        )
        .child(
            col().gap(4.0).child(text("TinyColumn").font(theme.font_sm()).color(theme.color_text_secondary)).child(
                TinyColumn::new("doc-sp-bar", vec![5.0, 12.0, 8.0, 15.0, 11.0, 19.0, 7.0, 22.0, 16.0])
                    .color(Color::srgb(0x9270CA))
                    .size(144.0, 38.0)
                    .show_extrema(true)
                    .build(cx),
            ),
        )
        .child(
            col().gap(4.0).items_center().child(text("RingProgress").font(theme.font_sm()).color(theme.color_text_secondary)).child(
                RingProgress::new("doc-ring-prog", 0.78)
                    .size(64.0)
                    .color(theme.primary.base)
                    .label("CPU")
                    .build(cx),
            ),
        )
        .child(
            col().gap(4.0).child(text("Sparkline").font(theme.font_sm()).color(theme.color_text_secondary)).child(
                Sparkline::new("doc-sp-raw", vec![8.0, 14.0, 10.0, 18.0, 15.0, 24.0])
                    .kind(SparklineKind::Line)
                    .size(120.0, 38.0)
                    .build(cx),
            ),
        );

    let demos = vec![
        CodeBoxSpec::new("chart-line-basic", if is_zh { "多序列折线/堆叠面积与 ChartSlider 缩放" } else { "LineAreaChart with Slider & Annotations" }, if is_zh { "悬停图例可高亮聚焦当前系列并淡化其余系列；底部 ChartSlider 支持拖拽手柄或窗口缩放范围并支持 Escape 回滚。" } else { "Hover legend pills to focus a series and dim siblings; drag ChartSlider handles or window to zoom with Escape rollback." }, "LineAreaChart::new(\"line\", labels, series).show_area_mode_toggle(true).show_slider(true).build(cx)", line),
        CodeBoxSpec::new("chart-sparkline-basic", if is_zh { "TinyLine / TinyArea / TinyColumn / RingProgress" } else { "Tiny Micro-Charts & RingProgress" }, if is_zh { "对齐 Ant Design Charts 常用微图 API，严格 0 FPS 静止。" } else { "Ergonomic Ant Design Charts micro-chart wrappers with strict 0-FPS idle." }, "RingProgress::new(\"cpu\", 0.78).label(\"CPU\").build(cx)", spark_row),
    ];
    let api = vec![
        ApiRow::new("LineAreaMode", "Standard / Stacked / Normalized (100%)", "enum", "Standard"),
        ApiRow::new("ChartRegionAnnotation", "Translucent horizontal band annotation", "struct", "—"),
        ApiRow::new("show_slider", "Enable linked ChartSlider X-axis zoom", "bool", "false"),
        ApiRow::new("RingProgress", "4× RGSS circular_arc KPI ring", "struct", "0.0..=1.0"),
    ];
    let tokens = vec![TokenRow::new("chart_palette_10", "10-color categorical palette", "[Color; 10]", "theme")];
    render_doc_page(meta, s, cx, false, demos, api, tokens)
}

#[inline(never)]
pub fn render_bar(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let cats: Vec<String> = vec!["Q1", "Q2", "Q3", "Q4", "Q5"].into_iter().map(String::from).collect();

    let vertical = ColumnChart::new(
        "doc-bar-v",
        cats,
        vec![
            BarSeries::new("s1", if is_zh { "华东" } else { "East" }, vec![120.0, 148.0, 112.0, 195.0, 164.0]),
            BarSeries::new("s2", if is_zh { "华南" } else { "South" }, vec![86.0, 102.0, 94.0, 134.0, 128.0]),
            BarSeries::new("s3", if is_zh { "华北" } else { "North" }, vec![64.0, 78.0, 82.0, 108.0, 96.0]),
        ],
    )
    .title(if is_zh { "ColumnChart（分组 / 堆叠 / 100% / 排序 / 背景轨）" } else { "Interactive ColumnChart" })
    .default_mode(BarLayoutMode::Grouped)
    .show_mode_toggle(true)
    .show_orientation_toggle(true)
    .show_sort_toggle(true)
    .show_background_track(true)
    .show_values(false)
    .height(230.0)
    .build(cx);

    let horizontal = BarChart::new(
        "doc-bar-h",
        vec!["Rust", "WGSL", "TypeScript", "Python"].into_iter().map(String::from).collect(),
        vec![
            BarSeries::new("loc", if is_zh { "核心" } else { "Core" }, vec![84.0, 26.0, 42.0, 31.0]),
            BarSeries::new("test", if is_zh { "测试" } else { "Tests" }, vec![38.0, 12.0, 18.0, 16.0]),
        ],
    )
    .title(if is_zh { "水平 100% 堆叠占比条形图" } else { "Horizontal 100% Stacked Bars" })
    .default_orientation(BarOrientation::Horizontal)
    .default_mode(BarLayoutMode::StackedPercent)
    .show_background_track(true)
    .height(200.0)
    .build(cx);

    let demos = vec![
        CodeBoxSpec::new("chart-bar-interactive", if is_zh { "分组 / 堆叠 / 100% / 排序" } else { "Grouped / Stacked / 100% / Sort" }, if is_zh { "支持背景轨道条、升/降序动态重排、图例显隐与悬停聚焦。" } else { "Background tracks, dynamic asc/desc category sorting, legend toggle, and hover series focus." }, "ColumnChart::new(\"bar\", cats, series).show_mode_toggle(true).show_sort_toggle(true).build(cx)", vertical),
        CodeBoxSpec::new("chart-bar-horizontal", if is_zh { "水平 100% 堆叠" } else { "Horizontal 100% Stacked" }, if is_zh { "展示相对构成百分比。" } else { "Shows relative composition across categories." }, "BarChart::new(\"h\", cats, series).default_mode(BarLayoutMode::StackedPercent).build(cx)", horizontal),
    ];
    let api = vec![
        ApiRow::new("BarLayoutMode", "Grouped / Stacked / StackedPercent", "enum", "Grouped"),
        ApiRow::new("BarSortOrder", "None / Asc / Desc", "enum", "None"),
        ApiRow::new("show_background_track", "Render recessed background tracks", "bool", "false"),
    ];
    let tokens = vec![TokenRow::new("ColumnChart", "Type alias for BarChart", "type", "BarChart")];
    render_doc_page(meta, s, cx, false, demos, api, tokens)
}

#[inline(never)]
pub fn render_pie_donut(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let slices = vec![
        PieSlice::new("w", if is_zh { "核心组件" } else { "Widgets" }, 71.0),
        PieSlice::new("d", if is_zh { "桌面套件" } else { "Desktop" }, 15.0),
        PieSlice::new("a", if is_zh { "AI 套件" } else { "AI Suite" }, 8.0),
        PieSlice::new("i", if is_zh { "工控仪表" } else { "SCADA" }, 6.0),
        PieSlice::new("c", if is_zh { "图表画布" } else { "Charts" }, 23.0),
    ];

    let donut = PieDonutChart::new("doc-donut-main", slices.clone())
        .title(if is_zh { "环形图（1px 背景分隔线 + 蜘蛛折线标签）" } else { "Donut with 1px Dividers & Spider Labels" })
        .center_label(if is_zh { "总路由" } else { "Routes" })
        .size(184.0)
        .label_mode(PieLabelMode::Spider)
        .donut()
        .build(cx);

    let pie = PieDonutChart::new("doc-pie-solid", slices)
        .title(if is_zh { "实心饼图（点击扇区外移高亮）" } else { "Solid Pie (Click / Hover Explode)" })
        .size(178.0)
        .label_mode(PieLabelMode::Inside)
        .pie()
        .build(cx);

    let demos = vec![
        CodeBoxSpec::new("chart-donut-demo", if is_zh { "环形图与蜘蛛折线标签" } else { "Donut & Spider Labels" }, if is_zh { "采用 1px 背景色径向分隔线与防重叠双遍松弛蜘蛛折线标签，并在暗黑冷启动首帧自动使用 CPU 回退。" } else { "Crisp 1px background dividers, collision-relaxed spider leader labels, and cold-start CPU fallback." }, "PieDonutChart::new(\"donut\", slices).donut().label_mode(PieLabelMode::Spider).build(cx)", donut),
        CodeBoxSpec::new("chart-pie-demo", if is_zh { "实心饼图与内部百分比" } else { "Solid Pie & Inside Labels" }, if is_zh { "支持点击或悬停扇区外移高亮，点击图例实时重算占比。" } else { "Click or hover slices to explode; toggle legend pills to recalculate percentages." }, "PieDonutChart::new(\"pie\", slices).pie().label_mode(PieLabelMode::Inside).build(cx)", pie),
    ];
    let api = vec![
        ApiRow::new("PieLabelMode", "None / Spider / Inside", "enum", "Spider"),
        ApiRow::new("show_spider_labels", "Shortcut for PieLabelMode::Spider", "bool", "true"),
    ];
    let tokens = vec![TokenRow::new("circular_arc", "4× RGSS WGSL arc shader + CPU fallback", "ShaderSpec", "prewarmed")];
    render_doc_page(meta, s, cx, false, demos, api, tokens)
}

#[inline(never)]
pub fn render_heatmap(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let cal_data: Vec<CalendarCell> = (0..112)
        .map(|i| {
            let v = ((i * 7 + (i / 5) * 3) % 13) as f64;
            let val = if i % 9 == 0 { 0.0 } else { v };
            CalendarCell::new(format!("2026-W{:02}-D{}", i / 7 + 1, i % 7 + 1), val)
        })
        .collect();

    let seq = Heatmap::new(
        "doc-heat-seq",
        vec!["us-east", "eu-west", "ap-sh", "ap-hz"].into_iter().map(String::from).collect(),
        vec!["00", "04", "08", "12", "16", "20"].into_iter().map(String::from).collect(),
        vec![
            vec![18.0, 22.0, 48.0, 74.0, 82.0, 56.0],
            vec![34.0, 41.0, 66.0, 79.0, 64.0, 42.0],
            vec![14.0, 28.0, 62.0, 91.0, 86.0, 68.0],
            vec![20.0, 31.0, 55.0, 88.0, 95.0, 72.0],
        ],
    )
    .title(if is_zh { "矩阵 / 日历热力图（一键切换）" } else { "Matrix / Calendar Heatmap Toggle" })
    .calendar_data(cal_data.clone())
    .show_mode_toggle(true)
    .scale(HeatmapScale::SequentialBlue)
    .build(cx);

    let cal = Heatmap::new("doc-heat-cal", Vec::new(), Vec::new(), Vec::new())
        .title(if is_zh { "贡献日历热力图" } else { "Contribution Calendar Heatmap" })
        .default_mode(HeatmapMode::Calendar)
        .calendar_data(cal_data)
        .scale(HeatmapScale::SequentialGreen)
        .build(cx);

    let demos = vec![
        CodeBoxSpec::new("chart-heat-seq", if is_zh { "Matrix / Calendar 切换" } else { "Matrix / Calendar Switch" }, if is_zh { "点击右上角切换矩阵热力图与日历贡献网格，自动满足 WCAG AA 对比度。" } else { "Switch seamlessly between matrix heatmap and contribution calendar grid with AA contrast." }, "Heatmap::new(\"hm\", rows, cols, matrix).calendar_data(days).show_mode_toggle(true).build(cx)", seq),
        CodeBoxSpec::new("chart-heat-div", if is_zh { "贡献日历热力图" } else { "Contribution Calendar" }, if is_zh { "5 档离散绿阶，悬停查看日期与计数。" } else { "5-level discrete green ramp with hover date readout." }, "Heatmap::new(\"cal\", vec![], vec![], vec![]).default_mode(HeatmapMode::Calendar).calendar_data(days).build(cx)", cal),
    ];
    let api = vec![
        ApiRow::new("HeatmapMode", "Matrix / Calendar", "enum", "Matrix"),
        ApiRow::new("CalendarCell", "{ date, value } day entry", "struct", "—"),
    ];
    let tokens = vec![TokenRow::new("best_contrast_ink", "Auto WCAG AA foreground selector", "fn", ">= 4.5:1")];
    render_doc_page(meta, s, cx, false, demos, api, tokens)
}
