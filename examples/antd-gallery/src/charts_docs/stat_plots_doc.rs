//! Documentation pages for Statistical & Composite charts:
//! - [`render_violin_histogram`]: `ViolinChart` & `HistogramChart`
//! - [`render_bidirectional_mix`]: `BidirectionalBarChart`, `MixChart`, and 5-piece `Tiny*` suite
//!   (`TinyLine`, `TinyArea`, `TinyColumn`, `TinyProgress`, `RingProgress` / `TinyRing`).

use antd_rune::charts::plot_kit::{
    ChartAnnotation, ChartLegendPosition, CrosshairMode, DataLabelPlacement,
};
use antd_rune::charts::{
    BarChart, BarSeries, BidirectionalBarChart, BidirectionalBarItem, BidirectionalOrientation,
    HistogramBinning, HistogramChart, HistogramMode, LineAreaChart, LineSeries, MixChart,
    MixLayout, MixView, RingProgress, TinyArea, TinyColumn, TinyLine, TinyProgress, ViolinChart,
    ViolinGroup,
};
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use rune::{El, col, el, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::state::GalleryState;

#[inline(never)]
pub fn render_violin_histogram(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let theme = cx.theme();

    let violin = ViolinChart::new(
        "doc-violin-latency",
        vec![
            ViolinGroup::new(
                "auth",
                if is_zh { "鉴权服务" } else { "Auth" },
                vec![
                    8.0, 9.2, 10.1, 10.8, 11.4, 12.0, 12.5, 13.1, 13.8, 14.2, 15.6, 16.2, 18.0,
                    22.4, 24.1, 25.3,
                ],
            ),
            ViolinGroup::new(
                "gateway",
                if is_zh { "网关节点" } else { "Gateway" },
                vec![
                    14.2, 15.8, 16.5, 17.9, 18.3, 19.0, 19.4, 20.1, 21.6, 22.8, 24.5, 26.2, 27.9,
                    31.0, 34.2, 36.8,
                ],
            ),
            ViolinGroup::new(
                "search",
                if is_zh { "检索集群" } else { "Search" },
                vec![
                    11.5, 12.4, 13.2, 13.9, 14.6, 15.8, 26.4, 28.0, 29.5, 30.8, 32.1, 33.4, 35.0,
                    38.2, 41.0, 44.5,
                ],
            ),
            ViolinGroup::new(
                "billing",
                if is_zh { "账务核心" } else { "Billing" },
                vec![
                    18.5, 19.8, 20.4, 21.2, 22.1, 23.0, 23.8, 24.5, 25.0, 25.9, 26.4, 27.8, 29.1,
                    30.5, 32.4, 34.0,
                ],
            ),
        ],
    )
    .title(if is_zh {
        "微服务延迟分布小提琴图（SLO 注解 + 十字准星 + 选中高亮）"
    } else {
        "Service Latency ViolinChart (SLO Annotation + Crosshair)"
    })
    .annotation(
        ChartAnnotation::line_y_labeled(30.0, "P95 SLO 30ms")
            .with_color(theme.warning.base),
    )
    .crosshair(CrosshairMode::XY)
    .data_labels(DataLabelPlacement::None)
    .element_select(true)
    .legend_position(ChartLegendPosition::Bottom)
    .unit("ms")
    .decimals(1)
    .height(250.0)
    .build(cx);

    let latency_samples = vec![
        12.4, 14.1, 15.2, 16.0, 16.8, 17.4, 18.0, 18.3, 18.9, 19.2, 19.5, 20.1, 20.4, 20.8, 21.2,
        21.6, 22.0, 22.3, 22.9, 23.1, 23.8, 24.4, 25.0, 25.6, 26.1, 26.8, 27.4, 28.2, 29.0, 29.8,
        30.5, 31.6, 32.4, 33.8, 35.2, 36.7, 38.1, 39.6, 41.2, 43.0, 44.8, 46.5, 48.2, 51.0, 54.6,
        58.2, 62.0, 67.4, 71.2, 74.8,
    ];
    let hist_fd = HistogramChart::new("doc-hist-fd", latency_samples)
        .title(if is_zh {
            "请求耗时直方图（Freedman-Diaconis + 注解 + 十字准星）"
        } else {
            "Request Duration Histogram (FD + Annotations + Crosshair)"
        })
        .binning(HistogramBinning::AutoFreedmanDiaconis)
        .default_mode(HistogramMode::Density)
        .show_curve(true)
        .crosshair(CrosshairMode::XY)
        .data_labels(DataLabelPlacement::None)
        .element_select(true)
        .annotation(
            ChartAnnotation::line_x_labeled(50.0, if is_zh { "超时阈值" } else { "SLA 50ms" })
                .with_color(theme.error.base),
        )
        .unit("ms")
        .decimals(1)
        .height(235.0)
        .build(cx);

    let score_samples = vec![
        42.0, 51.0, 55.0, 58.0, 61.0, 63.0, 65.0, 67.0, 69.0, 71.0, 72.0, 73.0, 74.0, 75.0, 76.0,
        77.0, 78.0, 79.0, 80.0, 81.0, 82.0, 83.0, 84.0, 85.0, 86.0, 87.0, 88.0, 89.0, 91.0, 93.0,
        95.0, 97.0,
    ];
    let hist_width = HistogramChart::new("doc-hist-width", score_samples)
        .title(if is_zh {
            "质量评分固定步长直方图（Width = 10）"
        } else {
            "Quality Score Histogram (Width = 10)"
        })
        .binning(HistogramBinning::Width(10.0))
        .color(theme.success.base)
        .curve_color(theme.primary.base)
        .show_curve(true)
        .decimals(0)
        .height(215.0)
        .build(cx);

    let violin_polar = ViolinChart::new(
        "doc-violin-polar",
        vec![
            ViolinGroup::new("a", "Cluster A", vec![8.0, 10.0, 12.0, 14.0, 18.0, 22.0, 24.0]),
            ViolinGroup::new("b", "Cluster B", vec![12.0, 15.0, 16.0, 19.0, 21.0, 26.0, 29.0]),
            ViolinGroup::new("c", "Cluster C", vec![6.0, 9.0, 11.0, 17.0, 20.0, 23.0, 27.0]),
            ViolinGroup::new("d", "Cluster D", vec![10.0, 13.0, 15.0, 18.0, 22.0, 25.0, 28.0]),
        ],
    )
    .title(if is_zh { "极坐标小提琴分布图（Polar Violin）" } else { "Polar ViolinChart" })
    .polar(true)
    .unit("ms")
    .height(250.0)
    .build(cx);

    let demos = vec![
        CodeBoxSpec::new(
            "chart-violin-demo",
            if is_zh {
                "ViolinChart 小提琴分布图"
            } else {
                "ViolinChart Distribution"
            },
            if is_zh {
                "基于 Silverman 带宽高斯核密度估计与内嵌四分位箱线，支持组合 / 小提琴 / 箱线切换、SLO 参考线、XY 十字准星胶囊与 Shift/双击图例独显。"
            } else {
                "Silverman-bandwidth Gaussian KDE lobes with embedded IQR box, SLO annotation, XY crosshair capsules, and solo legend isolation."
            },
            "ViolinChart::new(\"v\", groups).crosshair(CrosshairMode::XY).element_select(true).build(cx)",
            violin,
        ),
        CodeBoxSpec::new(
            "chart-violin-polar",
            if is_zh { "极坐标小提琴图（Polar Violin）" } else { "Polar ViolinChart" },
            if is_zh { "在极坐标系中放射状展开多组 KDE 核密度轮廓并保留内嵌 IQR 箱线。" } else { "Radial polar KDE density lobes with embedded IQR boxplot overlay." },
            "ViolinChart::new(\"vp\", groups).polar(true).build(cx)",
            violin_polar,
        ),
        CodeBoxSpec::new(
            "chart-histogram-fd",
            if is_zh {
                "HistogramChart 自动分箱与 KDE 曲线"
            } else {
                "HistogramChart Auto-Binning & KDE"
            },
            if is_zh {
                "支持 Sturges 与 Freedman-Diaconis 自动分箱、频数/概率密度切换、整洁无堆叠柱形（默认隐藏顶部标签）、平滑 KDE 叠加、阈值竖线与均值虚线。"
            } else {
                "Supports Sturges and Freedman-Diaconis binning, frequency/density toggle, uncluttered bars (DataLabelPlacement::None default), KDE curve, and threshold line."
            },
            "HistogramChart::new(\"h\", samples).binning(HistogramBinning::AutoFreedmanDiaconis).show_curve(true).build(cx)",
            hist_fd,
        ),
        CodeBoxSpec::new(
            "chart-histogram-width",
            if is_zh {
                "HistogramChart 固定宽度分箱"
            } else {
                "HistogramChart Fixed Bin Width"
            },
            if is_zh {
                "自定义区间步长与柱体/曲线配色，悬停显示 [lo, hi) 区间、频数、占比与密度。"
            } else {
                "Custom interval width and series colors with [lo, hi) hover tooltip."
            },
            "HistogramChart::new(\"hw\", samples).binning(HistogramBinning::Width(10.0)).show_curve(true).build(cx)",
            hist_width,
        ),
    ];

    let api = vec![
        ApiRow::new("ViolinGroup", "id, label, samples, color, visible", "struct", "—"),
        ApiRow::new("ViolinStats", "count, min, q1, median, mean, q3, max, std_dev, bandwidth", "struct", "from_samples"),
        ApiRow::new("ViolinDisplayMode", "Both / Violin / Box", "enum", "Both"),
        ApiRow::new("HistogramBinning", "AutoSturges / AutoFreedmanDiaconis / Count(n) / Width(w)", "enum", "AutoSturges"),
        ApiRow::new("HistogramMode", "Frequency / Density", "enum", "Frequency"),
        ApiRow::new("annotations / crosshair", "Declarative ChartAnnotation & CrosshairMode", "Vec / enum", "—"),
    ];
    let tokens = vec![
        TokenRow::new("chart_palette_10", "10-color Light/Dark categorical palette", "[Color; 10]", "theme"),
        TokenRow::new("chart_surface", "Opaque chart card surface", "Color", "theme"),
        TokenRow::new("chart_tooltip_surface", "Opaque elevated tooltip background", "Color", "theme"),
    ];

    render_doc_page(meta, s, cx, false, demos, api, tokens)
}

#[inline(never)]
pub fn render_bidirectional_mix(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let theme = cx.theme();

    let bi_bar = BidirectionalBarChart::new(
        "doc-bibar-cohort",
        vec![
            BidirectionalBarItem::new("18–24", 46.0, 52.0),
            BidirectionalBarItem::new("25–34", 128.0, 142.0),
            BidirectionalBarItem::new("35–44", 114.0, 106.0),
            BidirectionalBarItem::new("45–54", 82.0, 74.0),
            BidirectionalBarItem::new("55–64", 54.0, 59.0),
            BidirectionalBarItem::new("65+", 28.0, 34.0),
        ],
    )
    .title(if is_zh {
        "用户年龄结构对称条形对比（千人）"
    } else {
        "Active User Cohort Comparison (k)"
    })
    .left_label(if is_zh { "2025 基期" } else { "2025 Base" })
    .right_label(if is_zh { "2026 本期" } else { "2026 Current" })
    .default_orientation(BidirectionalOrientation::Horizontal)
    .show_orientation_toggle(true)
    .element_select(true)
    .crosshair(CrosshairMode::Y)
    .annotation(
        ChartAnnotation::text(0.84, 0.06, if is_zh { "主力人群 25–34" } else { "Core: 25–34" })
            .with_color(theme.primary.base),
    )
    .unit("k")
    .height(264.0)
    .build(cx);

    let mix_traffic = LineAreaChart::new(
        "doc-mix-traffic",
        vec!["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
            .into_iter()
            .map(String::from)
            .collect(),
        vec![
            LineSeries::new(
                "req",
                if is_zh { "请求量" } else { "Requests" },
                vec![142.0, 168.0, 159.0, 194.0, 212.0, 148.0, 136.0],
            )
            .area(true),
            LineSeries::new(
                "ok",
                if is_zh { "成功响应" } else { "Succeeded" },
                vec![139.0, 165.0, 156.0, 190.0, 208.0, 146.0, 134.0],
            )
            .dashed(true),
        ],
    )
    .show_legend(true)
    .unit("k")
    .height(175.0)
    .build(cx);

    let mix_region = BarChart::new(
        "doc-mix-region",
        vec![
            if is_zh { "华东" } else { "East" },
            if is_zh { "华南" } else { "South" },
            if is_zh { "华北" } else { "North" },
            if is_zh { "西南" } else { "West" },
        ]
        .into_iter()
        .map(String::from)
        .collect(),
        vec![
            BarSeries::new("q1", "Q1", vec![82.0, 64.0, 58.0, 41.0]),
            BarSeries::new("q2", "Q2", vec![96.0, 74.0, 66.0, 49.0]),
        ],
    )
    .show_legend(true)
    .height(175.0)
    .build(cx);

    let mix_health = row()
        .w_full()
        .min_w(0.0)
        .flex_wrap()
        .gap(16.0)
        .center_y()
        .child(
            RingProgress::new("doc-mix-ring", 0.94)
                .size(72.0)
                .stroke_width(7.0)
                .color(theme.success.base)
                .label("SLA")
                .build(cx),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(160.0)
                .gap(8.0)
                .child(
                    row()
                        .w_full()
                        .min_w(0.0)
                        .justify_between()
                        .center_y()
                        .gap(8.0)
                        .child(text(if is_zh { "CPU 配额" } else { "CPU Quota" }).font(theme.font_sm()).color(theme.color_text_secondary))
                        .child(TinyProgress::new("doc-mix-tp-cpu", 0.72).size(120.0, 10.0).target(0.80).build(cx)),
                )
                .child(
                    row()
                        .w_full()
                        .min_w(0.0)
                        .justify_between()
                        .center_y()
                        .gap(8.0)
                        .child(text(if is_zh { "内存水位" } else { "Memory" }).font(theme.font_sm()).color(theme.color_text_secondary))
                        .child(TinyProgress::new("doc-mix-tp-mem", 0.61).size(120.0, 10.0).color(theme.warning.base).target(0.75).build(cx)),
                )
                .child(
                    row()
                        .w_full()
                        .min_w(0.0)
                        .justify_between()
                        .center_y()
                        .gap(8.0)
                        .child(text(if is_zh { "磁盘可用" } else { "Storage" }).font(theme.font_sm()).color(theme.color_text_secondary))
                        .child(TinyProgress::new("doc-mix-tp-disk", 0.43).size(120.0, 10.0).color(theme.success.base).build(cx)),
                ),
        );

    let mix_chart = MixChart::new(
        "doc-mix-dashboard",
        vec![
            MixView::new(
                "traffic",
                if is_zh { "周请求趋势" } else { "Weekly Traffic" },
                mix_traffic,
            )
            .subtitle(if is_zh { "核心网关" } else { "Edge Gateway" })
            .span(2),
            MixView::new(
                "region",
                if is_zh { "区域吞吐分布" } else { "Regional Throughput" },
                mix_region,
            )
            .subtitle(if is_zh { "季度对比" } else { "QoQ Comparison" }),
            MixView::new(
                "health",
                if is_zh { "节点健康水位" } else { "Cluster Health" },
                mix_health,
            )
            .subtitle(if is_zh { "目标 SLA 99%" } else { "Target SLA 99%" }),
        ],
    )
    .title(if is_zh {
        "MixChart 多视图组合看板（可切换布局与聚焦）"
    } else {
        "MixChart Composite Dashboard"
    })
    .default_layout(MixLayout::MasterDetail)
    .show_layout_toggle(true)
    .show_focus_toggle(true)
    .build(cx);

    let tiny_showcase = row()
        .w_full()
        .min_w(0.0)
        .flex_wrap()
        .gap(16.0)
        .center_y()
        .child(
            col()
                .min_w(136.0)
                .gap(6.0)
                .child(text("TinyLine").font(theme.font_sm()).color(theme.color_text_secondary))
                .child(
                    TinyLine::new("doc-tiny-5-line", vec![18.0, 24.0, 19.0, 31.0, 27.0, 36.0, 32.0, 40.0])
                        .size(136.0, 36.0)
                        .show_extrema(true)
                        .show_baseline(true)
                        .build(cx),
                ),
        )
        .child(
            col()
                .min_w(136.0)
                .gap(6.0)
                .child(text("TinyArea").font(theme.font_sm()).color(theme.color_text_secondary))
                .child(
                    TinyArea::new("doc-tiny-5-area", vec![6.0, 12.0, 10.0, 18.0, 16.0, 24.0, 22.0, 29.0])
                        .size(136.0, 36.0)
                        .color(theme.success.base)
                        .build(cx),
                ),
        )
        .child(
            col()
                .min_w(136.0)
                .gap(6.0)
                .child(text("TinyColumn").font(theme.font_sm()).color(theme.color_text_secondary))
                .child(
                    TinyColumn::new("doc-tiny-5-col", vec![8.0, 15.0, 11.0, 21.0, 14.0, 26.0, 19.0, 23.0])
                        .size(136.0, 36.0)
                        .color(theme.warning.base)
                        .show_extrema(true)
                        .build(cx),
                ),
        )
        .child(
            col()
                .min_w(168.0)
                .gap(6.0)
                .child(text("TinyProgress").font(theme.font_sm()).color(theme.color_text_secondary))
                .child(
                    TinyProgress::new("doc-tiny-5-prog", 0.68)
                        .size(128.0, 12.0)
                        .target(0.82)
                        .label("Sprint")
                        .build(cx),
                )
                .child(
                    TinyProgress::new("doc-tiny-5-prog2", 91.0)
                        .size(128.0, 10.0)
                        .color(theme.success.base)
                        .label("Pass")
                        .build(cx),
                ),
        )
        .child(
            col()
                .min_w(84.0)
                .gap(4.0)
                .items_center()
                .child(text("TinyRing").font(theme.font_sm()).color(theme.color_text_secondary))
                .child(
                    RingProgress::new("doc-tiny-5-ring", 0.84)
                        .size(56.0)
                        .stroke_width(6.0)
                        .color(theme.primary.base)
                        .label("OK")
                        .build(cx),
                ),
        );

    let demos = vec![
        CodeBoxSpec::new(
            "chart-bibar-demo",
            if is_zh {
                "BidirectionalBarChart 对称条形图"
            } else {
                "BidirectionalBarChart Comparison"
            },
            if is_zh {
                "共享对称比例尺绘制背靠背条形，支持横向/纵向切换、交互图例独显、选中高亮以及差值/比值 Tooltip。"
            } else {
                "Shared symmetric scale back-to-back bars with Horizontal/Vertical toggle, solo legend, element selection, and delta/ratio tooltip."
            },
            "BidirectionalBarChart::new(\"bb\", items).element_select(true).crosshair(CrosshairMode::Y).build(cx)",
            bi_bar,
        ),
        CodeBoxSpec::new(
            "chart-mix-demo",
            if is_zh {
                "MixChart 多视图组合看板"
            } else {
                "MixChart Multi-View Composite"
            },
            if is_zh {
                "组合 LineAreaChart、BarChart、RingProgress 与 TinyProgress，支持 4 种布局切换及单视图聚焦（Esc 还原）。"
            } else {
                "Composes real charts across Grid/Row/Column/MasterDetail layouts with focus maximize and Esc restore."
            },
            "MixChart::new(\"mix\", views).default_layout(MixLayout::MasterDetail).build(cx)",
            mix_chart,
        ),
        CodeBoxSpec::new(
            "chart-tiny-suite",
            if is_zh {
                "Tiny 五件套微图展示"
            } else {
                "Tiny 5-Piece Micro-Chart Suite"
            },
            if is_zh {
                "涵盖 TinyLine、TinyArea、TinyColumn、TinyProgress（带目标刻度）及 RingProgress / TinyRing 别名，严格 0 FPS 静止。"
            } else {
                "Full TinyLine, TinyArea, TinyColumn, TinyProgress (with target tick), and RingProgress / TinyRing suite."
            },
            "TinyProgress::new(\"p\", 0.68).target(0.82).build(cx)",
            el().w_full().min_w(0.0).child(tiny_showcase),
        ),
    ];

    let api = vec![
        ApiRow::new("BidirectionalBarItem", "category, left, right", "struct", "—"),
        ApiRow::new("BidirectionalOrientation", "Horizontal / Vertical", "enum", "Horizontal"),
        ApiRow::new("MixLayout", "Grid(cols) / Row / Column / MasterDetail", "enum", "Grid(2)"),
        ApiRow::new("MixView", "id, title, subtitle, span, content: El", "struct", "span=1"),
        ApiRow::new("TinyProgress", "0.0..=1.0 or 0.0..=100.0 horizontal progress bar with target()", "struct", "0-FPS idle"),
        ApiRow::new("TinyRing", "Alias for RingProgress (4× RGSS circular_arc)", "type", "RingProgress"),
    ];
    let tokens = vec![
        TokenRow::new("chart_palette_10", "Default left/right series colors", "[Color; 10]", "theme"),
        TokenRow::new("chart_recessed", "Recessed chip & track background", "Color", "theme"),
    ];

    render_doc_page(meta, s, cx, false, demos, api, tokens)
}
