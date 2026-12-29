//! Upgraded docs for `LineAreaChart` + `Tiny*`/`RingProgress`, `BarChart`/`ColumnChart`
//! (including `RangeColumn`/`RangeBar`), `PieDonutChart` (2-segment Spider + pull-out),
//! and `Heatmap` (Matrix & Calendar + interactive color-scale filter stops).

use antd_rune::charts::plot_kit::{
    ChartAnnotation, ChartLegendPosition, CrosshairMode, DataLabelPlacement,
};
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

    let show_line_labels = s.charts.line_show_labels;
    let label_bar = row()
        .w_full()
        .min_w(0.0)
        .gap(8.0)
        .center_y()
        .justify_end()
        .child(
            Button::new(if is_zh { "重播动画" } else { "Replay" })
                .key("doc-line-replay")
                .size(ComponentSize::Small)
                .on_press(|st: &mut GalleryState| {
                    st.charts.line_replay = st.charts.line_replay.wrapping_add(1);
                })
                .build(cx),
        )
        .child(
            text(if is_zh { "显示点数值标签" } else { "Point labels" })
                .font(theme.font_sm())
                .color(theme.color_text_secondary),
        )
        .child(
            Switch::new("doc-line-labels-sw", show_line_labels)
                .label(if is_zh { "显示折线点标签" } else { "Toggle line point labels" })
                .on_change(|st: &mut GalleryState| {
                    st.charts.line_show_labels = !st.charts.line_show_labels;
                })
                .build(cx),
        );

    let line_chart = LineAreaChart::new(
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
    .title(if is_zh { "折线/堆叠/100% 归一化面积 + BrushX + 注解" } else { "Line / Stacked / 100% Area + BrushX + Annotations" })
    .default_curve(LineCurveMode::Smooth)
    .default_area_mode(LineAreaMode::Standard)
    .show_curve_toggle(true)
    .show_area_mode_toggle(true)
    .show_dots(true)
    .show_slider(true)
    .brush_x_filter(true)
    .element_select(true)
    .crosshair(CrosshairMode::XY)
    .data_labels(if show_line_labels {
        DataLabelPlacement::Top
    } else {
        DataLabelPlacement::None
    })
    .legend_position(ChartLegendPosition::Top)
    .unit("M")
    .reference_line(ChartReferenceLine::new(80.0).label(if is_zh { "年度目标" } else { "Goal" }).color(theme.warning.base))
    .region_annotation(ChartRegionAnnotation::new(60.0, 90.0).label(if is_zh { "健康区间" } else { "Target Band" }).color(theme.success.base))
    .annotation(ChartAnnotation::region_x_labeled(0.50, 0.75, if is_zh { "旺季窗口" } else { "Peak Window" }).with_color(theme.info.base))
    .annotation(ChartAnnotation::line_x_labeled(6.0, if is_zh { "发布节点" } else { "Launch" }).with_color(theme.primary.base))
    .annotation(ChartAnnotation::point(11, 118.0, if is_zh { "峰值 118M" } else { "Peak 118M" }).with_color(theme.primary.base))
    .replay_token(s.charts.line_replay)
    .height(235.0)
    .build(cx);

    let line = col().w_full().min_w(0.0).gap(8.0).child(label_bar).child(line_chart);

    let pct_area = LineAreaChart::new(
        "doc-line-pct",
        vec!["Q1", "Q2", "Q3", "Q4", "Q5", "Q6"]
            .into_iter()
            .map(String::from)
            .collect(),
        vec![
            LineSeries::new("cloud", if is_zh { "云服务" } else { "Cloud" }, vec![45.0, 52.0, 61.0, 68.0, 74.0, 82.0]).area(true),
            LineSeries::new("edge", if is_zh { "边缘节点" } else { "Edge" }, vec![25.0, 28.0, 26.0, 24.0, 22.0, 20.0]).area(true),
            LineSeries::new("ent", if is_zh { "私有部署" } else { "On-Prem" }, vec![30.0, 20.0, 13.0, 8.0, 4.0, 6.0]).area(true),
        ],
    )
    .title(if is_zh { "100% 归一化堆叠面积（PercentStacked 别名）" } else { "100% PercentStacked Area Chart" })
    .area_mode(LineAreaMode::PercentStacked)
    .crosshair(CrosshairMode::X)
    .legend_position(ChartLegendPosition::Bottom)
    .height(190.0)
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
        CodeBoxSpec::new("chart-line-basic", if is_zh { "多序列折线/堆叠面积、BrushX 框选与注解" } else { "LineAreaChart with BrushX, Crosshair & Annotations" }, if is_zh { "默认保持曲线整洁无遮挡（可点击右上开关按需开启点数值标签）；在绘图区拖拽可框选缩放（Escape/双击重置）；Shift+点击或双击图例可独显单个系列。" } else { "Defaults to clean uncluttered curves (toggle point labels on demand above); drag on plot to brush-zoom (Escape/double-click resets); Shift-click or double-click legend pills to solo." }, "LineAreaChart::new(\"line\", labels, series).brush_x_filter(true).crosshair(CrosshairMode::XY).data_labels(DataLabelPlacement::None).build(cx)", line),
        CodeBoxSpec::new("chart-line-percent", if is_zh { "100% 归一化堆叠面积" } else { "PercentStacked 100% Area" }, if is_zh { "支持 LineAreaMode::PercentStacked 别名与图例独显联动。" } else { "Supports LineAreaMode::PercentStacked alias and solo legend isolation." }, "LineAreaChart::new(\"pct\", labels, series).area_mode(LineAreaMode::PercentStacked).build(cx)", pct_area),
        CodeBoxSpec::new("chart-sparkline-basic", if is_zh { "TinyLine / TinyArea / TinyColumn / RingProgress" } else { "Tiny Micro-Charts & RingProgress" }, if is_zh { "对齐 Ant Design Charts 常用微图 API，严格 0 FPS 静止。" } else { "Ergonomic Ant Design Charts micro-chart wrappers with strict 0-FPS idle." }, "RingProgress::new(\"cpu\", 0.78).label(\"CPU\").build(cx)", spark_row),
    ];
    let api = vec![
        ApiRow::new("LineAreaMode", "Standard / Stacked / Normalized (PercentStacked)", "enum", "Standard"),
        ApiRow::new("ChartAnnotation", "LineX / LineY / Region / RegionX / Point / Text", "enum", "—"),
        ApiRow::new("CrosshairMode", "None / X / Y / XY with axis capsule badges", "enum", "X"),
        ApiRow::new("DataLabelPlacement", "None / Top / Inside / Auto (collision-free)", "enum", "None"),
        ApiRow::new("ChartLegendPosition", "Top / Bottom / Left / Right (Shift/dbl-click solo)", "enum", "Bottom"),
        ApiRow::new("brush_x_filter", "Drag-to-zoom X range (Escape / double-click reset)", "bool", "false"),
    ];
    let tokens = vec![TokenRow::new("chart_palette_10", "10-color categorical palette", "[Color; 10]", "theme")];
    render_doc_page(meta, s, cx, false, demos, api, tokens)
}

#[inline(never)]
pub fn render_bar(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let theme = cx.theme();
    let cats: Vec<String> = vec!["Q1", "Q2", "Q3", "Q4", "Q5"].into_iter().map(String::from).collect();

    let vertical = col()
        .w_full()
        .min_w(0.0)
        .gap(8.0)
        .child(
            row().w_full().min_w(0.0).justify_end().child(
                Button::new(if is_zh { "重播动画" } else { "Replay" })
                    .key("doc-bar-replay")
                    .size(ComponentSize::Small)
                    .on_press(|st: &mut GalleryState| {
                        st.charts.bar_replay = st.charts.bar_replay.wrapping_add(1);
                    })
                    .build(cx),
            ),
        )
        .child(
            ColumnChart::new(
                "doc-bar-v",
                cats,
                vec![
                    BarSeries::new("s1", if is_zh { "华东" } else { "East" }, vec![120.0, 148.0, 112.0, 195.0, 164.0]),
                    BarSeries::new("s2", if is_zh { "华南" } else { "South" }, vec![86.0, 102.0, 94.0, 134.0, 128.0]),
                    BarSeries::new("s3", if is_zh { "华北" } else { "North" }, vec![64.0, 78.0, 82.0, 108.0, 96.0]),
                ],
            )
            .title(if is_zh { "ColumnChart（分组 / 堆叠 / 100% / 排序 / BrushX）" } else { "Interactive ColumnChart" })
            .default_mode(BarLayoutMode::Grouped)
            .show_mode_toggle(true)
            .show_orientation_toggle(true)
            .show_sort_toggle(true)
            .show_background_track(true)
            .brush_x_filter(true)
            .element_select(true)
            .annotation(ChartAnnotation::line_y_labeled(150.0, if is_zh { "预算线" } else { "Budget" }).with_color(theme.warning.base))
            .data_labels(DataLabelPlacement::Top)
            .legend_position(ChartLegendPosition::Top)
            .replay_token(s.charts.bar_replay)
            .height(230.0)
            .build(cx),
        );

    let range_col = ColumnChart::new(
        "doc-bar-range",
        vec!["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
            .into_iter()
            .map(String::from)
            .collect(),
        vec![BarSeries::range(
            "temp",
            if is_zh { "日温区间 (°C)" } else { "Temp Range (°C)" },
            vec![11.0, 13.0, 9.0, 12.0, 14.0, 16.0, 15.0],
            vec![23.0, 26.0, 21.0, 24.0, 29.0, 31.0, 27.0],
        )],
    )
    .title(if is_zh { "区间柱状图（RangeColumn / RangeBar）" } else { "RangeColumn / RangeBar" })
    .default_mode(BarLayoutMode::Range)
    .show_orientation_toggle(true)
    .show_values(true)
    .element_select(true)
    .annotation(ChartAnnotation::line_y_labeled(25.0, if is_zh { "舒适上限" } else { "Comfort Max" }).with_color(theme.error.base))
    .unit("°C")
    .height(210.0)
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
    .element_select(true)
    .height(200.0)
    .build(cx);

    let demos = vec![
        CodeBoxSpec::new("chart-bar-interactive", if is_zh { "分组 / 堆叠 / 100% / 排序 / BrushX" } else { "Grouped / Stacked / 100% / Sort / BrushX" }, if is_zh { "支持背景轨道条、升/降序动态重排、防重叠数值标签、拖拽框选缩放及 Shift/双击图例独显。" } else { "Background tracks, asc/desc sorting, collision-free labels, brush zoom, and solo legend isolation." }, "ColumnChart::new(\"bar\", cats, series).show_mode_toggle(true).brush_x_filter(true).build(cx)", vertical),
        CodeBoxSpec::new("chart-bar-range", if is_zh { "区间柱状/条形图（RangeColumn / RangeBar）" } else { "RangeColumn / RangeBar" }, if is_zh { "通过 BarSeries::range(id, label, low, high) 与 BarLayoutMode::Range 绘制浮动区间，支持横竖一键切换。" } else { "Build floating [low, high] intervals with BarSeries::range and BarLayoutMode::Range." }, "BarSeries::range(\"temp\", \"Temp\", lows, highs)", range_col),
        CodeBoxSpec::new("chart-bar-horizontal", if is_zh { "水平 100% 堆叠" } else { "Horizontal 100% Stacked" }, if is_zh { "展示相对构成百分比并支持元素点击选中高亮。" } else { "Shows relative composition across categories with element selection." }, "BarChart::new(\"h\", cats, series).default_mode(BarLayoutMode::StackedPercent).build(cx)", horizontal),
    ];
    let api = vec![
        ApiRow::new("BarLayoutMode", "Grouped / Stacked / StackedPercent / Range", "enum", "Grouped"),
        ApiRow::new("BarSeries::range", "Construct [low, high] interval bar series", "fn", "—"),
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

    let donut = col()
        .w_full()
        .min_w(0.0)
        .gap(8.0)
        .child(
            row().w_full().min_w(0.0).justify_end().child(
                Button::new(if is_zh { "重播动画" } else { "Replay" })
                    .key("doc-pie-replay")
                    .size(ComponentSize::Small)
                    .on_press(|st: &mut GalleryState| {
                        st.charts.pie_replay = st.charts.pie_replay.wrapping_add(1);
                    })
                    .build(cx),
            ),
        )
        .child(
            PieDonutChart::new("doc-donut-main", slices.clone())
                .title(if is_zh { "环形图（两段式防碰撞蜘蛛引线 + 外移高亮）" } else { "Donut (2-Segment Spider Callouts + Pull-out)" })
                .center_label(if is_zh { "总路由" } else { "Routes" })
                .size(184.0)
                .offset_pullout(9.0)
                .label_mode(PieLabelMode::Spider)
                .element_select(true)
                .replay_token(s.charts.pie_replay)
                .donut()
                .build(cx),
        );

    let pie = PieDonutChart::new("doc-pie-solid", slices)
        .title(if is_zh { "实心饼图（底部图例 + 点击外移）" } else { "Solid Pie (Bottom Legend + Explode)" })
        .size(192.0)
        .offset_pullout(10.0)
        .label_mode(PieLabelMode::Inside)
        .legend_position(ChartLegendPosition::Bottom)
        .pie()
        .build(cx);

    let demos = vec![
        CodeBoxSpec::new("chart-donut-demo", if is_zh { "环形图与两段式蜘蛛折线标签" } else { "Donut & 2-Segment Spider Callouts" }, if is_zh { "锚点圆点 + 两段式防重叠引导线，支持悬停与点击外移（offset_pullout）及 on_select 回调。" } else { "Anchor dots + 2-segment anti-collision leader lines with configurable offset_pullout and on_select." }, "PieDonutChart::new(\"donut\", slices).offset_pullout(9.0).label_mode(PieLabelMode::Spider).build(cx)", donut),
        CodeBoxSpec::new("chart-pie-demo", if is_zh { "实心饼图与底部图例" } else { "Solid Pie & Bottom Legend" }, if is_zh { "支持 ChartLegendPosition 布局切换与点击图例实时重算百分比。" } else { "Supports ChartLegendPosition docking and live percentage recalculation." }, "PieDonutChart::new(\"pie\", slices).legend_position(ChartLegendPosition::Bottom).pie().build(cx)", pie),
    ];
    let api = vec![
        ApiRow::new("PieLabelMode", "None / Spider / Inside", "enum", "Spider"),
        ApiRow::new("offset_pullout", "Outward radial offset (px) on hover/select", "f32", "7.0"),
        ApiRow::new("legend_position", "Top / Bottom / Left / Right", "enum", "Right"),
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
    .title(if is_zh { "矩阵 / 日历热力图（色阶分段筛选 + 数值开关）" } else { "Matrix / Calendar Heatmap (Scale Filter + Label Toggle)" })
    .calendar_data(cal_data.clone())
    .show_mode_toggle(true)
    .show_values_toggle(true)
    .element_select(true)
    .cell_height(38.0)
    .scale(HeatmapScale::SequentialBlue)
    .build(cx);

    let cal = Heatmap::new("doc-heat-cal", Vec::new(), Vec::new(), Vec::new())
        .title(if is_zh { "贡献日历热力图" } else { "Contribution Calendar Heatmap" })
        .default_mode(HeatmapMode::Calendar)
        .calendar_data(cal_data)
        .scale(HeatmapScale::SequentialGreen)
        .build(cx);

    let demos = vec![
        CodeBoxSpec::new("chart-heat-seq", if is_zh { "色阶分段筛选与数值标签开关" } else { "Scale Filter Stops & Label Toggle" }, if is_zh { "点击底部「低 / 中 / 高」色阶按钮可即时过滤热力单元格；右上角支持一键显隐数值与切换日历视图。" } else { "Click Low / Mid / High stop chips to filter heatmap cells; toggle numeric labels or switch to calendar view." }, "Heatmap::new(\"hm\", rows, cols, matrix).show_values_toggle(true).element_select(true).build(cx)", seq),
        CodeBoxSpec::new("chart-heat-div", if is_zh { "贡献日历热力图" } else { "Contribution Calendar" }, if is_zh { "5 档离散绿阶，悬停查看日期与计数。" } else { "5-level discrete green ramp with hover date readout." }, "Heatmap::new(\"cal\", vec![], vec![], vec![]).default_mode(HeatmapMode::Calendar).calendar_data(days).build(cx)", cal),
    ];
    let api = vec![
        ApiRow::new("HeatmapMode", "Matrix / Calendar", "enum", "Matrix"),
        ApiRow::new("show_values_toggle", "Show numeric label visibility chip", "bool", "true"),
        ApiRow::new("element_select", "Enable cell selection highlight + on_select", "bool", "false"),
        ApiRow::new("CalendarCell", "{ date, value } day entry", "struct", "—"),
    ];
    let tokens = vec![TokenRow::new("best_contrast_ink", "Auto WCAG AA foreground selector", "fn", ">= 4.5:1")];
    render_doc_page(meta, s, cx, false, demos, api, tokens)
}
