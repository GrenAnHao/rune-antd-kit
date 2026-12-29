//! Documentation pages for `DualAxes`/`Waterfall`/`Bullet`, `Radar`/`Scatter`/`BoxPlot`, and
//! `Rose`/`Funnel`/`Liquid`/`RadialBar`.

use antd_rune::charts::box_radial::RadialCenterMode;
use antd_rune::charts::funnel::FunnelShapeMode;
use antd_rune::charts::{
    BarSeries, BoxDatum, BoxPlot, BubbleChart, BulletChart, BulletItem, BulletOrientation,
    BulletRange, ChartAnnotation, CrosshairMode, DualAxesBarMode, DualAxesChart, FunnelChart,
    FunnelOrientation, FunnelStage, FunnelVariant, LineSeries, LiquidChart, LiquidShape,
    RadarChart, RadarGridShape, RadarSeries, RadialBarChart, RadialBarItem, RadialBarMode,
    RoseChart, RoseLayoutMode, RoseSeries, ScatterPoint, ScatterQuadrant, ScatterSeries,
    ScatterShape, WaterfallChart, WaterfallItem,
};
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use rune::{El, col, el, row};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::state::GalleryState;

#[inline(never)]
pub fn render_dual_bullet_waterfall(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());

    let dual = DualAxesChart::new(
        "doc-dual-axes",
        vec!["Q1", "Q2", "Q3", "Q4", "Q5", "Q6"].into_iter().map(String::from).collect(),
        vec![
            BarSeries::new("rev", if is_zh { "营收" } else { "Revenue" }, vec![120.0, 148.0, 162.0, 194.0, 182.0, 218.0]),
            BarSeries::new("cost", if is_zh { "成本" } else { "Cost" }, vec![84.0, 96.0, 108.0, 122.0, 118.0, 134.0]),
        ],
        vec![
            LineSeries::new("margin", if is_zh { "毛利率" } else { "Margin %" }, vec![30.0, 35.1, 33.3, 37.1, 35.2, 38.5]),
        ],
    )
    .title(if is_zh { "双 Y 轴：营收成本 vs 毛利率（双轴十字准星 + 标注）" } else { "DualAxes: Revenue vs Margin % (Synced Crosshair)" })
    .left_title(if is_zh { "金额 (M)" } else { "Amount (M)" })
    .right_title(if is_zh { "毛利率 (%)" } else { "Margin (%)" })
    .right_unit("%")
    .crosshair(CrosshairMode::XY)
    .element_select(true)
    .annotation(ChartAnnotation::line_y(180.0).with_label(if is_zh { "营收目标 180M" } else { "Rev Target 180M" }))
    .height(230.0)
    .build(cx);

    let wf = WaterfallChart::new(
        "doc-waterfall",
        vec![
            WaterfallItem::start(if is_zh { "期初" } else { "Start" }, 120.0),
            WaterfallItem::delta(if is_zh { "订阅增长" } else { "SaaS" }, 58.0),
            WaterfallItem::delta(if is_zh { "企业合同" } else { "Ent." }, 42.0),
            WaterfallItem::delta(if is_zh { "渠道返利" } else { "Rebate" }, -24.0),
            WaterfallItem::delta(if is_zh { "云成本" } else { "Cloud" }, -31.0),
            WaterfallItem::total(if is_zh { "期末净利" } else { "Net" }),
        ],
    )
    .title(if is_zh { "季度利润变动瀑布图" } else { "Quarterly Profit Waterfall" })
    .unit("M")
    .height(220.0)
    .build(cx);

    let bullet = BulletChart::new(
        "doc-bullet",
        vec![
            BulletItem::new(
                if is_zh { "新客收入" } else { "New ARR" },
                78.0,
                85.0,
                vec![BulletRange::new("Low", 40.0), BulletRange::new("Mid", 75.0), BulletRange::new("High", 100.0)],
            ),
            BulletItem::new(
                if is_zh { "客户留存" } else { "Retention" },
                92.0,
                90.0,
                vec![BulletRange::new("Low", 60.0), BulletRange::new("Mid", 85.0), BulletRange::new("High", 100.0)],
            ),
            BulletItem::new(
                if is_zh { "毛利率" } else { "Gross Margin" },
                64.0,
                70.0,
                vec![BulletRange::new("Low", 45.0), BulletRange::new("Mid", 65.0), BulletRange::new("High", 100.0)],
            ),
        ],
    )
    .title(if is_zh { "核心 OKR 达成子弹图" } else { "OKR Target BulletChart" })
    .unit("%")
    .build(cx);

    let dual_pareto = row()
        .w_full()
        .flex_wrap()
        .gap(12.0)
        .child(
            el().grow(1.0).min_w(260.0).child(
                DualAxesChart::new(
                    "doc-dual-pareto",
                    vec!["Timeout", "Auth", "Parse", "OOM", "Other"].into_iter().map(String::from).collect(),
                    vec![BarSeries::new("cnt", if is_zh { "故障数" } else { "Incidents" }, vec![42.0, 26.0, 14.0, 11.0, 7.0])],
                    Vec::new(),
                )
                .title(if is_zh { "帕累托双轴图（降序柱 + 累计% + 80%线）" } else { "Pareto DualAxes (80% Ref Line)" })
                .pareto(true)
                .height(215.0)
                .build(cx),
            ),
        )
        .child(
            el().grow(1.0).min_w(260.0).child(
                DualAxesChart::new(
                    "doc-dual-stacked",
                    vec!["Q1", "Q2", "Q3", "Q4"].into_iter().map(String::from).collect(),
                    vec![
                        BarSeries::new("a", "SaaS", vec![80.0, 96.0, 112.0, 128.0]),
                        BarSeries::new("b", "Ent", vec![40.0, 52.0, 48.0, 64.0]),
                    ],
                    vec![LineSeries::new("r", "Rate %", vec![18.0, 24.0, 22.0, 29.0])],
                )
                .title(if is_zh { "堆叠柱 + 折线双轴图" } else { "Stacked Column + Line DualAxes" })
                .bar_mode(DualAxesBarMode::Stacked)
                .right_unit("%")
                .height(215.0)
                .build(cx),
            ),
        );

    let bullet_wf_ext = row()
        .w_full()
        .flex_wrap()
        .gap(12.0)
        .child(
            el().grow(1.0).min_w(260.0).child(
                BulletChart::new(
                    "doc-bullet-vert",
                    vec![
                        BulletItem::new("Q1", 76.0, 80.0, vec![BulletRange::new("L", 40.0), BulletRange::new("M", 70.0), BulletRange::new("H", 100.0)]).measures(vec![62.0, 76.0]),
                        BulletItem::new("Q2", 88.0, 85.0, vec![BulletRange::new("L", 40.0), BulletRange::new("M", 70.0), BulletRange::new("H", 100.0)]).measures(vec![70.0, 88.0]),
                        BulletItem::new("Q3", 92.0, 90.0, vec![BulletRange::new("L", 40.0), BulletRange::new("M", 70.0), BulletRange::new("H", 100.0)]).measures(vec![78.0, 92.0]),
                    ],
                )
                .title(if is_zh { "纵向多度量分组子弹图" } else { "Vertical Multi-Measure Bullet" })
                .orientation(BulletOrientation::Vertical)
                .unit("%")
                .build(cx),
            ),
        )
        .child(
            el().grow(1.0).min_w(260.0).child(
                WaterfallChart::new(
                    "doc-waterfall-rev",
                    vec![
                        WaterfallItem::start("Total", 160.0),
                        WaterfallItem::delta("Tax", -24.0),
                        WaterfallItem::delta("Cloud", -32.0),
                        WaterfallItem::delta("Rebate", 18.0),
                        WaterfallItem::total("Net"),
                    ],
                )
                .title(if is_zh { "反向瀑布图（含连接虚线）" } else { "Reverse Waterfall" })
                .reverse(true)
                .show_connectors(true)
                .unit("M")
                .height(210.0)
                .build(cx),
            ),
        );

    let demos = vec![
        CodeBoxSpec::new("chart-dual-axes-demo", if is_zh { "DualAxesChart 双轴组合图" } else { "DualAxesChart" }, if is_zh { "柱状绑定左 Y 轴，折线绑定右 Y 轴，双图例支持点击显隐与悬停聚焦。" } else { "Bars mapped to left Y axis and lines to right Y axis with dual interactive legend." }, "DualAxesChart::new(\"da\", cats, bars, lines).right_unit(\"%\").build(cx)", dual),
        CodeBoxSpec::new("chart-dual-pareto", if is_zh { "帕累托与堆叠双轴变体" } else { "Pareto & Stacked DualAxes" }, if is_zh { "支持 pareto(true) 自动降序 + 累计百分比 + 80% 线，及 Stacked 堆叠柱双轴。" } else { "Pareto auto-sorting with cumulative % line and 80% threshold, plus stacked column dual-axes." }, "DualAxesChart::new(\"p\", cats, bars, vec![]).pareto(true).build(cx)", dual_pareto).full_width(true),
        CodeBoxSpec::new("chart-waterfall-demo", if is_zh { "WaterfallChart 瀑布图" } else { "WaterfallChart" }, if is_zh { "自动累加期初/增减/合计，附虚线连接线、涨跌偏差标签与点击选中（Esc 清除）。" } else { "Auto-accumulating start/delta/total bars with dashed connectors, variance labels, and click selection." }, "WaterfallChart::new(\"wf\", items).unit(\"M\").build(cx)", wf),
        CodeBoxSpec::new("chart-bullet-demo", if is_zh { "BulletChart 子弹图" } else { "BulletChart" }, if is_zh { "定性背景区间 + 实际柱 + 垂直目标刻度线 + 偏差数值与点击选中。" } else { "Qualitative background ranges, actual bar, target tick, variance delta, and click selection." }, "BulletChart::new(\"bl\", items).unit(\"%\").build(cx)", bullet),
        CodeBoxSpec::new("chart-bullet-waterfall-ext", if is_zh { "纵向多度量子弹图与反向瀑布图" } else { "Vertical Multi-Measure Bullet & Reverse Waterfall" }, if is_zh { "BulletOrientation::Vertical + measures() 与 WaterfallChart::reverse(true)。" } else { "Vertical multi-measure bullets and reverse-ordered waterfall bars." }, "BulletChart::new(\"bv\", items).orientation(BulletOrientation::Vertical).build(cx)", bullet_wf_ext).full_width(true),
    ];
    let api = vec![
        ApiRow::new("DualAxesChart", "BarSeries (left) + LineSeries (right)", "struct", "0-FPS idle"),
        ApiRow::new("WaterfallItemKind", "Start / Delta / Total", "enum", "Delta"),
        ApiRow::new("BulletRange", "Qualitative background band", "struct", "—"),
    ];
    let tokens = vec![TokenRow::new("chart_tooltip_surface", "Opaque elevated tooltip card", "Color", "theme")];
    render_doc_page(meta, s, cx, false, demos, api, tokens)
}

#[inline(never)]
pub fn render_radar_scatter_box(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());

    let radar = RadarChart::new(
        "doc-radar",
        vec![
            if is_zh { "性能" } else { "Perf" },
            if is_zh { "稳定" } else { "Reliability" },
            if is_zh { "易用" } else { "UX" },
            if is_zh { "覆盖" } else { "Coverage" },
            if is_zh { "安全" } else { "Security" },
            if is_zh { "效率" } else { "Efficiency" },
        ]
        .into_iter()
        .map(String::from)
        .collect(),
        vec![
            RadarSeries::new("rune", "Ant Design Rune", vec![95.0, 92.0, 90.0, 94.0, 96.0, 93.0]),
            RadarSeries::new("dom", "Web DOM Baseline", vec![68.0, 82.0, 88.0, 92.0, 78.0, 72.0]),
        ],
    )
    .title(if is_zh { "多维能力评估雷达图" } else { "Capability RadarChart" })
    .default_grid_shape(RadarGridShape::Polygon)
    .show_grid_toggle(true)
    .annotation(ChartAnnotation::line_y(80.0).with_label(if is_zh { "基准 80" } else { "Bench 80" }))
    .element_select(true)
    .size(248.0)
    .build(cx);

    let scatter = BubbleChart::new(
        "doc-scatter",
        vec![
            ScatterSeries::new(
                "core",
                if is_zh { "核心" } else { "Core" },
                vec![
                    ScatterPoint::new(72.0, 86.0).size(42.0).label("DataGrid"),
                    ScatterPoint::new(64.0, 78.0).size(28.0).label("FlowCanvas"),
                    ScatterPoint::new(82.0, 92.0).size(36.0).label("Charts"),
                ],
            ),
            ScatterSeries::new(
                "apps",
                if is_zh { "场景" } else { "Apps" },
                vec![
                    ScatterPoint::new(38.0, 74.0).size(22.0).label("SCADA"),
                    ScatterPoint::new(28.0, 42.0).size(18.0).label("Legacy"),
                    ScatterPoint::new(66.0, 34.0).size(30.0).label("BatchCLI"),
                ],
            ),
        ],
    )
    .title(if is_zh { "四象限气泡散点图（BubbleChart）" } else { "Quadrant Bubble / ScatterChart" })
    .x_label(if is_zh { "活跃度" } else { "Adoption" })
    .y_label(if is_zh { "满意度" } else { "Satisfaction" })
    .quadrant(ScatterQuadrant::new(
        50.0,
        55.0,
        if is_zh { ["潜力区", "明星区", "观察区", "现金牛"] } else { ["Potential", "Leaders", "Watch", "Steady"] },
    ))
    .show_trendline(true)
    .brush_x_filter(true)
    .crosshair(CrosshairMode::XY)
    .element_select(true)
    .height(230.0)
    .build(cx);

    let boxplot = BoxPlot::new(
        "doc-boxplot",
        vec![
            BoxDatum::new("API-A", 8.0, 14.0, 19.0, 26.0, 38.0).outliers(vec![44.0]),
            BoxDatum::new("API-B", 6.0, 10.0, 14.0, 18.0, 24.0),
            BoxDatum::new("GPU", 2.0, 4.0, 6.2, 8.8, 12.0).outliers(vec![16.0]),
            BoxDatum::new("DB", 12.0, 18.0, 25.0, 34.0, 46.0),
        ],
    )
    .title(if is_zh { "服务延迟五数概括箱线图" } else { "Latency Distribution BoxPlot" })
    .unit("ms")
    .height(220.0)
    .build(cx);

    let radar_variants = RadarChart::new(
        "doc-radar-smooth",
        vec!["A", "B", "C", "D", "E", "F"].into_iter().map(String::from).collect(),
        vec![
            RadarSeries::new("s1", "Target", vec![90.0, 78.0, 86.0, 74.0, 88.0, 92.0]),
            RadarSeries::new("s2", "Actual", vec![72.0, 84.0, 68.0, 82.0, 76.0, 80.0]),
        ],
    )
    .title(if is_zh { "平滑曲线 + 斑马纹同心圆背景雷达图" } else { "Smooth Radar (Alternating Rings)" })
    .default_grid_shape(RadarGridShape::Circle)
    .alternating_rings(true)
    .smooth(true)
    .radial_area(true)
    .size(236.0)
    .build(cx);

    let scatter_variants = row()
        .w_full()
        .flex_wrap()
        .gap(12.0)
        .child(
            el().grow(1.0).min_w(260.0).child(
                ScatterChart::new(
                    "doc-scatter-shapes",
                    vec![
                        ScatterSeries::new("tri", "Triangle", vec![ScatterPoint::new(18.0, 62.0).size(18.0), ScatterPoint::new(34.0, 76.0).size(26.0)]).shape(ScatterShape::Triangle),
                        ScatterSeries::new("dia", "Diamond", vec![ScatterPoint::new(56.0, 44.0).size(22.0), ScatterPoint::new(72.0, 84.0).size(30.0)]).shape(ScatterShape::Diamond),
                        ScatterSeries::new("sq", "Square", vec![ScatterPoint::new(42.0, 28.0).size(20.0), ScatterPoint::new(66.0, 64.0).size(24.0)]).shape(ScatterShape::Square),
                    ],
                )
                .title(if is_zh { "多形状着色四象限散点（对数气泡 + 回归线）" } else { "Multi-Shape Tinted Quadrant Scatter" })
                .quadrant(ScatterQuadrant::new(50.0, 50.0, ["Q2", "Q1", "Q3", "Q4"]).tinted(true))
                .bubble_log_scale(true)
                .show_trendline(true)
                .height(215.0)
                .build(cx),
            ),
        )
        .child(
            el().grow(1.0).min_w(260.0).child(
                ScatterChart::new(
                    "doc-scatter-strip",
                    vec![ScatterSeries::new("s", "Latency", vec![
                        ScatterPoint::new(12.0, 0.0), ScatterPoint::new(16.0, 0.0),
                        ScatterPoint::new(18.0, 0.0), ScatterPoint::new(28.0, 0.0),
                        ScatterPoint::new(34.0, 0.0), ScatterPoint::new(48.0, 0.0),
                    ]).shape(ScatterShape::Plus)],
                )
                .title(if is_zh { "一维带状抖动散点（1D Strip Scatter）" } else { "1D Strip Scatter" })
                .strip_1d(true)
                .height(215.0)
                .build(cx),
            ),
        );

    let box_polar = BoxPlot::new(
        "doc-boxplot-polar",
        vec![
            BoxDatum::new("A", 10.0, 16.0, 22.0, 30.0, 42.0).outliers(vec![48.0]).group("g1"),
            BoxDatum::new("B", 12.0, 18.0, 24.0, 32.0, 44.0).group("g2"),
            BoxDatum::new("C", 8.0, 14.0, 20.0, 26.0, 36.0).outliers(vec![44.0]).group("g1"),
            BoxDatum::new("D", 14.0, 20.0, 28.0, 36.0, 46.0).group("g2"),
        ],
    )
    .title(if is_zh { "分组与极坐标箱线图（Polar BoxPlot）" } else { "Grouped Polar BoxPlot" })
    .show_outliers(true)
    .polar(true)
    .unit("ms")
    .height(240.0)
    .build(cx);

    let demos = vec![
        CodeBoxSpec::new("chart-radar-demo", if is_zh { "RadarChart 多维雷达图" } else { "RadarChart" }, if is_zh { "支持多边形/圆形网格切换、图例显隐聚焦与极坐标顶点 Tooltip。" } else { "Polygon/circle grid toggle, legend focus/toggle, and polar vertex tooltip." }, "RadarChart::new(\"r\", indicators, series).show_grid_toggle(true).build(cx)", radar),
        CodeBoxSpec::new("chart-radar-variants", if is_zh { "平滑雷达与交替同心背景环" } else { "Smooth Radar & Alternating Rings" }, if is_zh { "启用 alternating_rings(true)、smooth(true) 与 radial_area(true)。" } else { "Alternating concentric bands, smooth closed curves, and radial area fill." }, "RadarChart::new(\"rs\", ind, s).alternating_rings(true).smooth(true).build(cx)", radar_variants),
        CodeBoxSpec::new("chart-scatter-demo", "ScatterChart / BubbleChart", if is_zh { "四象限参考线 + 第三维气泡半径映射 + 最近点悬停高亮。" } else { "4-quadrant reference lines, bubble radius mapping, and nearest-point hover tooltip." }, "BubbleChart::new(\"sc\", series).quadrant(q).build(cx)", scatter),
        CodeBoxSpec::new("chart-scatter-variants", if is_zh { "多形状散点 / 着色象限 / 1D 带状图" } else { "Multi-Shape / Tinted Quadrant / 1D Strip" }, if is_zh { "覆盖 Circle/Square/Triangle/Diamond/Plus/Cross、对数气泡、着色四象限与 1D Strip 分布。" } else { "6 marker shapes, log bubble scale, tinted quadrants, regression trendline, and 1D strip scatter." }, "ScatterChart::new(\"s\", series).strip_1d(true).build(cx)", scatter_variants).full_width(true),
        CodeBoxSpec::new("chart-boxplot-demo", if is_zh { "BoxPlot 箱线图" } else { "BoxPlot" }, if is_zh { "展示 Min / Q1 / Median / Q3 / Max 五数概括、IQR 四分位距、悬停十字准星与离群点。" } else { "Five-number summary whiskers, IQR tooltip readout, hover crosshair, and outlier markers." }, "BoxPlot::new(\"bx\", data).unit(\"ms\").build(cx)", boxplot),
        CodeBoxSpec::new("chart-boxplot-grouped-polar", if is_zh { "分组与极坐标箱线图" } else { "Grouped & Polar BoxPlot" }, if is_zh { "支持 BoxDatum::group、离群点开关与 polar(true) 极坐标展开。" } else { "Grouped boxplots with outlier toggle and polar radial projection." }, "BoxPlot::new(\"bp\", data).polar(true).build(cx)", box_polar),
    ];
    let api = vec![
        ApiRow::new("RadarGridShape", "Polygon / Circle", "enum", "Polygon"),
        ApiRow::new("BubbleChart", "Alias for ScatterChart", "type", "ScatterChart"),
        ApiRow::new("BoxDatum", "min, q1, median, q3, max, outliers", "struct", "—"),
    ];
    let tokens = vec![TokenRow::new("chart_palette_10", "Category color palette", "[Color; 10]", "theme")];
    render_doc_page(meta, s, cx, false, demos, api, tokens)
}

#[inline(never)]
pub fn render_rose_funnel_liquid(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let theme = cx.theme();

    let rose = RoseChart::new(
        "doc-rose",
        vec!["Q1", "Q2", "Q3", "Q4", "Q5", "Q6"].into_iter().map(String::from).collect(),
        vec![
            RoseSeries::new("a", if is_zh { "直营" } else { "Direct" }, vec![42.0, 58.0, 48.0, 74.0, 62.0, 86.0]),
            RoseSeries::new("b", if is_zh { "渠道" } else { "Partner" }, vec![24.0, 32.0, 38.0, 44.0, 48.0, 52.0]),
        ],
    )
    .title(if is_zh { "南丁格尔玫瑰图（分组/堆叠）" } else { "Nightingale RoseChart" })
    .show_mode_toggle(true)
    .size(232.0)
    .build(cx);

    let funnel = FunnelChart::new(
        "doc-funnel",
        vec![
            FunnelStage::new(if is_zh { "访问" } else { "Visit" }, 10000.0),
            FunnelStage::new(if is_zh { "注册" } else { "Signup" }, 6200.0),
            FunnelStage::new(if is_zh { "试用" } else { "Trial" }, 3400.0),
            FunnelStage::new(if is_zh { "付费" } else { "Paid" }, 1480.0),
        ],
    )
    .title(if is_zh { "转化漏斗图（标准 / 金字塔 / 动态高度）" } else { "Conversion FunnelChart" })
    .default_orientation(FunnelOrientation::Vertical)
    .default_shape_mode(FunnelShapeMode::Standard)
    .show_shape_toggle(true)
    .show_orientation_toggle(true)
    .height(230.0)
    .build(cx);

    let liquids = row()
        .w_full()
        .flex_wrap()
        .gap(12.0)
        .child(
            el().grow(1.0).min_w(210.0).child(
                LiquidChart::new("doc-liquid-circle", 0.68)
                    .title(if is_zh { "水波球（六种容器 + 默认静止 0 FPS）" } else { "LiquidChart (6 Shapes, Static 0 FPS)" })
                    .subtitle(if is_zh { "磁盘水位" } else { "Disk Usage" })
                    .default_shape(LiquidShape::Circle)
                    .show_wave_toggle(true)
                    .show_shape_toggle(true)
                    .size(176.0)
                    .build(cx),
            ),
        )
        .child(
            el().grow(1.0).min_w(210.0).child(
                LiquidChart::new("doc-liquid-pin", 0.58)
                    .title(if is_zh { "水滴容器（Pin）" } else { "Pin Liquid" })
                    .subtitle(if is_zh { "冷却水位" } else { "Coolant" })
                    .default_shape(LiquidShape::Pin)
                    .color(theme.success.base)
                    .size(176.0)
                    .build(cx),
            ),
        );

    let radial = RadialBarChart::new(
        "doc-radial",
        vec![
            RadialBarItem::new("rust", "Rust", 94.0),
            RadialBarItem::new("wgsl", "WGSL", 78.0),
            RadialBarItem::new("ts", "TypeScript", 64.0),
            RadialBarItem::new("py", "Python", 52.0),
        ],
    )
    .title(if is_zh { "玉珏图（圆角弧帽 + 中心汇总）" } else { "Concentric RadialBarChart" })
    .center_mode(RadialCenterMode::Average)
    .size(236.0)
    .build(cx);

    let rose_wind = RoseChart::new(
        "doc-rose-wind",
        vec!["N", "NE", "E", "SE", "S", "SW", "W", "NW"].into_iter().map(String::from).collect(),
        vec![
            RoseSeries::new("calm", if is_zh { "低风速" } else { "Calm" }, vec![18.0, 14.0, 10.0, 12.0, 16.0, 22.0, 14.0, 16.0]),
            RoseSeries::new("gust", if is_zh { "阵风" } else { "Gust" }, vec![12.0, 16.0, 8.0, 6.0, 10.0, 14.0, 12.0, 18.0]),
        ],
    )
    .title(if is_zh { "风向玫瑰图（堆叠环形 + 罗盘方位）" } else { "Wind Rose (Stacked Donut + Compass)" })
    .mode(RoseLayoutMode::Stacked)
    .inner_ratio(0.32)
    .wind_rose(true)
    .size(236.0)
    .build(cx);

    let funnel_mirror = FunnelChart::new(
        "doc-funnel-mirror",
        vec![
            FunnelStage::new(if is_zh { "曝光" } else { "Impr." }, 12000.0),
            FunnelStage::new(if is_zh { "点击" } else { "Click" }, 6800.0),
            FunnelStage::new(if is_zh { "注册" } else { "Signup" }, 3400.0),
            FunnelStage::new(if is_zh { "付费" } else { "Paid" }, 1400.0),
        ],
    )
    .compare_stages(vec![
        FunnelStage::new(if is_zh { "曝光" } else { "Impr." }, 10400.0),
        FunnelStage::new(if is_zh { "点击" } else { "Click" }, 5200.0),
        FunnelStage::new(if is_zh { "注册" } else { "Signup" }, 2900.0),
        FunnelStage::new(if is_zh { "付费" } else { "Paid" }, 1180.0),
    ])
    .variant(FunnelVariant::Mirror)
    .title(if is_zh { "镜像对比漏斗图（Mirror Comparative Funnel）" } else { "Mirror Comparative Funnel" })
    .height(230.0)
    .build(cx);

    let liquid_shapes = row()
        .w_full()
        .flex_wrap()
        .gap(12.0)
        .child(
            el().grow(1.0).min_w(160.0).child(
                LiquidChart::new("doc-liquid-star", 0.72)
                    .title(if is_zh { "星形容器（Star）" } else { "Star Liquid" })
                    .subtitle("WGSL SDF")
                    .shape(LiquidShape::Star)
                    .color(theme.warning.base)
                    .size(152.0)
                    .build(cx),
            ),
        )
        .child(
            el().grow(1.0).min_w(160.0).child(
                LiquidChart::new("doc-liquid-diamond", 0.61)
                    .title(if is_zh { "菱形容器（Diamond）" } else { "Diamond Liquid" })
                    .subtitle("0 FPS idle")
                    .shape(LiquidShape::Diamond)
                    .color(theme.info.base)
                    .size(152.0)
                    .build(cx),
            ),
        )
        .child(
            el().grow(1.0).min_w(160.0).child(
                LiquidChart::new("doc-liquid-rect", 0.54)
                    .title(if is_zh { "矩形容器（Rect）" } else { "Rect Liquid" })
                    .subtitle("Water Level")
                    .shape(LiquidShape::RoundedRect)
                    .color(theme.primary.base)
                    .size(152.0)
                    .build(cx),
            ),
        );

    let activity_ring = RadialBarChart::new(
        "doc-radial-activity",
        vec![
            RadialBarItem::new("move", if is_zh { "活动" } else { "Move" }, 92.0).color(theme.error.base),
            RadialBarItem::new("ex", if is_zh { "锻炼" } else { "Exercise" }, 76.0).color(theme.success.base),
            RadialBarItem::new("stand", if is_zh { "站立" } else { "Stand" }, 64.0).color(theme.info.base),
        ],
    )
    .title(if is_zh { "活动圆环（Activity Ring）" } else { "Activity Ring RadialBar" })
    .mode(RadialBarMode::ActivityRing)
    .size(236.0)
    .build(cx);

    let _ = col();
    let demos = vec![
        CodeBoxSpec::new("chart-rose-demo", if is_zh { "RoseChart 玫瑰图" } else { "RoseChart" }, if is_zh { "等角不等半径极坐标扇区，支持分组与堆叠切换。" } else { "Equal-angle unequal-radius polar chart supporting grouped and stacked modes." }, "RoseChart::new(\"rs\", cats, series).show_mode_toggle(true).build(cx)", rose),
        CodeBoxSpec::new("chart-rose-wind-donut", if is_zh { "风向玫瑰与堆叠环形玫瑰" } else { "Wind Rose & Stacked Donut Rose" }, if is_zh { "wind_rose(true) 绘制八方位罗盘外环与堆叠空心扇区。" } else { "Compass ring labels paired with stacked donut rose sectors." }, "RoseChart::new(\"wr\", dirs, s).wind_rose(true).inner_ratio(0.32).build(cx)", rose_wind),
        CodeBoxSpec::new("chart-funnel-demo", if is_zh { "FunnelChart 漏斗图" } else { "FunnelChart" }, if is_zh { "显示阶段占比与相邻步骤转化率箭头，支持垂直/水平切换。" } else { "Shows stage shares and adjacent step conversion badges with vertical/horizontal toggle." }, "FunnelChart::new(\"fn\", stages).show_orientation_toggle(true).build(cx)", funnel),
        CodeBoxSpec::new("chart-funnel-mirror", if is_zh { "镜像对比漏斗图" } else { "Mirror Comparative Funnel" }, if is_zh { "FunnelVariant::Mirror 并排对比左右两组转化阶段及差值。" } else { "Side-by-side comparative funnel with center stage labels and conversion deltas." }, "FunnelChart::new(\"fm\", left).compare_stages(right).variant(FunnelVariant::Mirror).build(cx)", funnel_mirror),
        CodeBoxSpec::new("chart-liquid-demo", if is_zh { "LiquidChart 水波球" } else { "LiquidChart" }, if is_zh { "支持圆形/菱形/圆角矩形外框与 WGSL 双波浪；默认静止 0 FPS，点击波浪开启动画，关闭立即回落 0 FPS。" } else { "Circle/Diamond/RoundedRect WGSL dual sine-wave gauge; static 0 FPS by default with wave toggle." }, "LiquidChart::new(\"lq\", 0.68).show_wave_toggle(true).show_shape_toggle(true).build(cx)", liquids),
        CodeBoxSpec::new("chart-liquid-shapes", if is_zh { "星形 / 菱形 / 矩形水波容器" } else { "Star / Diamond / Rect Liquid Shapes" }, if is_zh { "完整 6 种外框 SDF（Circle / Pin / Diamond / Star / RoundedRect / Triangle）+ 精确 CPU 回退。" } else { "Full liquid SDF container suite including 5-point Star with exact CPU fallback." }, "LiquidChart::new(\"st\", 0.72).shape(LiquidShape::Star).build(cx)", liquid_shapes).full_width(true),
        CodeBoxSpec::new("chart-radial-demo", if is_zh { "RadialBarChart 玉珏图" } else { "RadialBarChart" }, if is_zh { "复用 4× RGSS circular_arc 圆弧着色器与自动 CPU 回退。" } else { "Reuses 4× RGSS circular_arc shader with automatic CPU fallback." }, "RadialBarChart::new(\"rb\", items).build(cx)", radial),
        CodeBoxSpec::new("chart-radial-activity-ring", if is_zh { "活动圆环与多模式玉珏图" } else { "Activity Ring RadialBar" }, if is_zh { "RadialBarMode::ActivityRing 圆角端点 360° 背景轨道活动环。" } else { "Apple Watch-style full-circle rounded-cap activity rings with recessed tracks." }, "RadialBarChart::new(\"ar\", items).mode(RadialBarMode::ActivityRing).build(cx)", activity_ring),
    ];
    let api = vec![
        ApiRow::new("LiquidShape", "Circle / Diamond / RoundedRect / Triangle / Pin", "enum", "Circle"),
        ApiRow::new("FunnelShapeMode", "Standard / Pyramid / DynamicHeight", "enum", "Standard"),
        ApiRow::new("RadialCenterMode", "Average / Max / Total", "enum", "Average"),
        ApiRow::new("animated", "Opt-in GPU wave clock (default false = 0 FPS)", "bool", "false"),
        ApiRow::new("FunnelOrientation", "Vertical / Horizontal", "enum", "Vertical"),
    ];
    let tokens = vec![TokenRow::new("liquid_shader_spec", "Registered in builtin_shaders()", "ShaderSpec", "4× RGSS")];
    render_doc_page(meta, s, cx, false, demos, api, tokens)
}
