//! Documentation page for **Chart Animations & Advanced Interactions** (`chart-interactions`),
//! showcasing all 5 official `/components/examples/` scenarios:
//! 1. Bidirectional linked tooltip & crosshair sync (`ChartLinkGroup`)
//! 2. Element states (`selected` / `unselected` / `active`), `default_selected`, `default_tooltip`,
//!    and live capped event log (`on_hover` + `on_select`)
//! 3. Enter animation replay stage (`growInX`, `scaleInY`, `sectorIn`, `zoomIn`, `gaugeSweep`)
//! 4. Rich `ChartAnnotation` shapes (`LineX`, `LineY`, `Region`, `RegionX`, `Point`, `Text`) and
//!    `MixChart` multi-view composition

use antd_rune::charts::plot_kit::{
    ChartAnimate, ChartAnnotation, ChartLegendPosition, CrosshairMode, HighlightMode,
};
use antd_rune::charts::{
    BarSeries, BrushPoint, ChartWatermark, ColumnChart, FacetPanel, FacetPoint, FacetRectChart,
    GaugeChart, GaugeRange, IntervalTargetAnnotation, LineAreaChart, LineBadgeAnnotation,
    LineSeries, MixChart, MixLayout, MixView, PieDonutChart, PieLabelMode, PieSlice,
    RadialBarChart, RadialBarItem, ScatterChart, ScatterMatrixChart, ScatterPoint, ScatterQuadrant,
    ScatterSeries, SplomDimension, TinyArea, TinyColumn, TinyLine, ChartBrushRegion,
};
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use rune::{El, col, el, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::state::GalleryState;

#[inline(never)]
pub fn render(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let theme = cx.theme();
    let cats: Vec<String> = vec!["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug"]
        .into_iter()
        .map(String::from)
        .collect();

    // 1. Bidirectional ChartLinkGroup (LineArea <-> Column)
    let linked_pair = row()
        .w_full()
        .flex_wrap()
        .gap(12.0)
        .child(
            el().grow(1.0).min_w(260.0).child(
                LineAreaChart::new(
                    "doc-link-line",
                    cats.clone(),
                    vec![
                        LineSeries::new(
                            "orders",
                            if is_zh { "订单量" } else { "Orders" },
                            vec![128.0, 152.0, 144.0, 178.0, 196.0, 184.0, 212.0, 226.0],
                        )
                        .area(true),
                        LineSeries::new(
                            "refunds",
                            if is_zh { "退款单" } else { "Refunds" },
                            vec![18.0, 22.0, 16.0, 24.0, 21.0, 19.0, 25.0, 20.0],
                        )
                        .dashed(true),
                    ],
                )
                .title(if is_zh {
                    "联动折线图（悬停同步右侧柱图）"
                } else {
                    "Linked Line (syncs Column)"
                })
                .link_group(s.charts.link_group.clone())
                .crosshair(CrosshairMode::X)
                .show_dots(true)
                .height(210.0)
                .build(cx),
            ),
        )
        .child(
            el().grow(1.0).min_w(260.0).child(
                ColumnChart::new(
                    "doc-link-col",
                    cats.clone(),
                    vec![
                        BarSeries::new(
                            "gmv",
                            if is_zh { "成交额" } else { "GMV" },
                            vec![42.0, 56.0, 48.0, 64.0, 72.0, 68.0, 81.0, 86.0],
                        ),
                        BarSeries::new(
                            "cost",
                            if is_zh { "营销投入" } else { "Spend" },
                            vec![14.0, 18.0, 16.0, 22.0, 24.0, 21.0, 26.0, 28.0],
                        ),
                    ],
                )
                .title(if is_zh {
                    "联动柱状图（悬停同步左侧折线）"
                } else {
                    "Linked Column (syncs Line)"
                })
                .link_group(s.charts.link_group.clone())
                .unit("k")
                .height(210.0)
                .build(cx),
            ),
        );

    // 2. Interaction States, default_selected, default_tooltip & Live Event Log
    let states_col = ColumnChart::new(
        "doc-states-col",
        vec!["Q1", "Q2", "Q3", "Q4", "Q5"]
            .into_iter()
            .map(String::from)
            .collect(),
        vec![
            BarSeries::new(
                "east",
                if is_zh { "华东" } else { "East" },
                vec![142.0, 186.0, 164.0, 218.0, 198.0],
            ),
            BarSeries::new(
                "south",
                if is_zh { "华南" } else { "South" },
                vec![96.0, 124.0, 118.0, 152.0, 136.0],
            ),
        ],
    )
    .title(if is_zh {
        "默认选中 Q2 + 默认提示 + 高亮状态"
    } else {
        "Default Selected Q2 + Default Tooltip + Highlight"
    })
    .element_select(true)
    .element_highlight(true)
    .highlight_mode(HighlightMode::ByX)
    .default_selected("east:1")
    .default_tooltip(1)
    .unit("M")
    .on_hover::<GalleryState>(|st, ev, _| {
        if let Some(info) = ev {
            let sid = info.series_id.as_deref().unwrap_or("-");
            let val = info
                .value
                .map(|v| format!("{v:.1}"))
                .unwrap_or_else(|| "—".into());
            st.charts.push_event(format!(
                "hover  idx={} cat={} series={sid} val={val}",
                info.index, info.category
            ));
        } else {
            st.charts.push_event("hover  leave".into());
        }
    })
    .on_select::<GalleryState>(|st, ev, _| {
        st.charts.push_event(format!(
            "select idx={} cat={} series={} val={:.1}",
            ev.index, ev.category, ev.series_id, ev.value
        ));
    })
    .height(220.0)
    .build(cx);

    let log_items: Vec<El> = if s.charts.event_log.is_empty() {
        vec![
            text(if is_zh {
                "悬停或点击柱体查看实时回调事件..."
            } else {
                "Hover or click bars to inspect live events..."
            })
            .font(theme.font_tabular(12.0))
            .color(theme.color_text_secondary),
        ]
    } else {
        s.charts
            .event_log
            .iter()
            .enumerate()
            .map(|(i, line)| {
                let row_bg = if i == 0 {
                    theme.color_fill_secondary
                } else {
                    theme.color_bg_container
                };
                el().w_full()
                    .min_w(0.0)
                    .px(8.0)
                    .py(3.0)
                    .radius(4.0)
                    .fill(row_bg)
                    .child(
                        text(line.clone())
                            .font(theme.font_tabular(11.5))
                            .color(theme.color_text)
                            .truncate(),
                    )
            })
            .collect()
    };

    let event_log_card = col()
        .key("doc-event-log")
        .w_full()
        .min_w(0.0)
        .padding(12.0)
        .gap(6.0)
        .radius(theme.border_radius_lg)
        .fill(theme.color_bg_container)
        .border(1.0, theme.color_border_secondary)
        .child(
            row()
                .w_full()
                .min_w(0.0)
                .justify_between()
                .center_y()
                .child(
                    text(if is_zh {
                        "实时事件日志（最近 12 条）"
                    } else {
                        "Live Event Log (latest 12)"
                    })
                    .font(theme.font_strong())
                    .color(theme.color_text),
                )
                .child(
                    text(format!("{} / 12", s.charts.event_log.len()))
                        .font(theme.font_tabular(12.0))
                        .color(theme.color_text_secondary),
                ),
        )
        .children(log_items);

    let states_demo = row()
        .w_full()
        .flex_wrap()
        .gap(12.0)
        .items_start()
        .child(el().grow(1.4).min_w(260.0).child(states_col))
        .child(el().grow(1.0).min_w(240.0).child(event_log_card));

    // 3. Full Enter Animation Replay Stage (6 chart families synchronized)
    let replay_tok = s.charts.anim_replay_all;
    let replay_bar = row()
        .w_full()
        .min_w(0.0)
        .flex_wrap()
        .gap(10.0)
        .justify_between()
        .center_y()
        .child(
            text(if is_zh {
                format!("当前回放计数：{replay_tok} · 有限时长完成后严格回归 0 FPS 静止")
            } else {
                format!("Replay token: {replay_tok} · settles strictly to 0 FPS idle")
            })
            .font(theme.font_tabular(12.5))
            .color(theme.color_text_secondary)
            .grow(1.0)
            .min_w(0.0),
        )
        .child(
            Button::new(if is_zh {
                "重播全部入场动画"
            } else {
                "Replay All Animations"
            })
            .key("doc-anim-replay-all")
            .primary()
            .size(ComponentSize::Small)
            .on_press(|st: &mut GalleryState| {
                st.charts.anim_replay_all = st.charts.anim_replay_all.wrapping_add(1);
            })
            .build(cx),
        );

    let anim_stage = col()
        .w_full()
        .min_w(0.0)
        .gap(12.0)
        .child(replay_bar)
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(12.0)
                .child(
                    col().grow(1.0).min_w(260.0).child(
                        LineAreaChart::new(
                            "doc-anim-line",
                            vec!["M", "T", "W", "T", "F", "S"]
                                .into_iter()
                                .map(String::from)
                                .collect(),
                            vec![LineSeries::new(
                                "s1",
                                if is_zh { "趋势" } else { "Trend" },
                                vec![18.0, 32.0, 26.0, 44.0, 39.0, 52.0],
                            )
                            .area(true)],
                        )
                        .title("LineArea · growInX")
                        .animate(ChartAnimate::grow_in_x())
                        .replay_token(replay_tok)
                        .show_legend(false)
                        .height(175.0)
                        .build(cx),
                    ),
                )
                .child(
                    col().grow(1.0).min_w(260.0).child(
                        ColumnChart::new(
                            "doc-anim-col",
                            vec!["A", "B", "C", "D", "E"]
                                .into_iter()
                                .map(String::from)
                                .collect(),
                            vec![BarSeries::new(
                                "v",
                                if is_zh { "销量" } else { "Sales" },
                                vec![28.0, 54.0, 42.0, 68.0, 51.0],
                            )],
                        )
                        .title("Column · scaleInY")
                        .animate(ChartAnimate::scale_in_y())
                        .replay_token(replay_tok)
                        .show_legend(false)
                        .height(175.0)
                        .build(cx),
                    ),
                )
                .child(
                    col().grow(1.0).min_w(260.0).child(
                        PieDonutChart::new(
                            "doc-anim-pie",
                            vec![
                                PieSlice::new("a", "Web", 44.0),
                                PieSlice::new("b", "Desktop", 32.0),
                                PieSlice::new("c", "Edge", 24.0),
                            ],
                        )
                        .title("PieDonut · sectorIn")
                        .animate(ChartAnimate::sector_in())
                        .replay_token(replay_tok)
                        .label_mode(PieLabelMode::Inside)
                        .legend_position(ChartLegendPosition::Bottom)
                        .size(144.0)
                        .donut()
                        .build(cx),
                    ),
                ),
        )
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(12.0)
                .child(
                    el().grow(1.0).min_w(260.0).child(
                        RadialBarChart::new(
                            "doc-anim-radial",
                            vec![
                                RadialBarItem::new("r1", "Rust", 92.0),
                                RadialBarItem::new("r2", "WGSL", 78.0),
                                RadialBarItem::new("r3", "DX12", 64.0),
                            ],
                        )
                        .title("RadialBar · sectorIn")
                        .animate(ChartAnimate::sector_in())
                        .replay_token(replay_tok)
                        .size(170.0)
                        .build(cx),
                    ),
                )
                .child(
                    el().grow(1.0).min_w(260.0).child(
                        ScatterChart::new(
                            "doc-anim-scatter",
                            vec![ScatterSeries::new(
                                "g1",
                                if is_zh { "节点" } else { "Nodes" },
                                vec![
                                    ScatterPoint::new(18.0, 42.0).size(7.0).label("A"),
                                    ScatterPoint::new(36.0, 68.0).size(11.0).label("B"),
                                    ScatterPoint::new(62.0, 54.0).size(9.0).label("C"),
                                    ScatterPoint::new(78.0, 82.0).size(13.0).label("D"),
                                    ScatterPoint::new(50.0, 30.0).size(8.0).label("E"),
                                ],
                            )],
                        )
                        .title("Scatter · zoomIn")
                        .quadrant(ScatterQuadrant::new(50.0, 55.0, ["TL", "TR", "BL", "BR"]))
                        .animate(ChartAnimate::zoom_in())
                        .replay_token(replay_tok)
                        .show_legend(false)
                        .height(175.0)
                        .build(cx),
                    ),
                )
                .child(
                    el().grow(1.0).min_w(260.0).child(
                        GaugeChart::new("doc-anim-gauge", 82.5)
                            .title("Gauge · gaugeSweep")
                            .unit("%")
                            .ranges(vec![
                                GaugeRange::new(if is_zh { "低" } else { "Low" }, 50.0),
                                GaugeRange::new(if is_zh { "良" } else { "Good" }, 80.0),
                                GaugeRange::new(if is_zh { "优" } else { "Peak" }, 100.0),
                            ])
                            .animate(ChartAnimate::gauge_sweep())
                            .replay_token(replay_tok)
                            .size(170.0)
                            .build(cx),
                    ),
                ),
        );

    // 4. Annotation Shapes + MixChart Composite View
    let anno_line = LineAreaChart::new(
        "doc-anno-line",
        vec!["01", "02", "03", "04", "05", "06", "07", "08", "09", "10"]
            .into_iter()
            .map(String::from)
            .collect(),
        vec![LineSeries::new(
            "lat",
            if is_zh { "P95 延迟" } else { "P95 Latency" },
            vec![36.0, 42.0, 38.0, 64.0, 82.0, 74.0, 48.0, 39.0, 34.0, 31.0],
        )
        .area(true)],
    )
    .title(if is_zh {
        "全类型图形标注（LineX / LineY / Region / RegionX / Point / Text）"
    } else {
        "Annotation Shapes (LineX / LineY / Region / RegionX / Point / Text)"
    })
    .unit("ms")
    .show_dots(true)
    .annotation(
        ChartAnnotation::line_x_labeled(4.0, if is_zh { "发布窗口" } else { "Rollout" })
            .with_color(theme.primary.base),
    )
    .annotation(
        ChartAnnotation::line_y_labeled(70.0, if is_zh { "告警阈值 70ms" } else { "SLA 70ms" })
            .with_color(theme.error.base),
    )
    .annotation(
        ChartAnnotation::region_labeled(25.0, 50.0, if is_zh { "健康带" } else { "Healthy Band" })
            .with_color(theme.success.base),
    )
    .annotation(
        ChartAnnotation::region_x_labeled(0.32, 0.60, if is_zh { "流量高峰" } else { "Peak Traffic" })
            .with_color(theme.warning.base),
    )
    .annotation(
        ChartAnnotation::point(4, 82.0, if is_zh { "峰值 82ms" } else { "Peak 82ms" })
            .with_color(theme.error.base),
    )
    .annotation(
        ChartAnnotation::text(0.84, 0.24, if is_zh { "回滚后恢复" } else { "Recovered" })
            .with_color(theme.color_text),
    )
    .height(235.0)
    .build(cx);

    let mix_comp = MixChart::new(
        "doc-anno-mix",
        vec![
            MixView::new(
                "tl",
                if is_zh { "吞吐曲线" } else { "Throughput" },
                TinyLine::new("doc-mix-tl", vec![18.0, 26.0, 22.0, 38.0, 34.0, 46.0])
                    .show_extrema(true)
                    .size(210.0, 62.0)
                    .build(cx),
            ),
            MixView::new(
                "ta",
                if is_zh { "缓存命中率" } else { "Cache Hit" },
                TinyArea::new("doc-mix-ta", vec![74.0, 78.0, 81.0, 79.0, 85.0, 88.0])
                    .color(theme.success.base)
                    .size(210.0, 62.0)
                    .build(cx),
            ),
            MixView::new(
                "tc",
                if is_zh { "节点负载" } else { "Node Load" },
                TinyColumn::new("doc-mix-tc", vec![32.0, 48.0, 40.0, 62.0, 54.0, 45.0])
                    .color(theme.warning.base)
                    .show_extrema(true)
                    .size(210.0, 62.0)
                    .build(cx),
            ),
        ],
    )
    .default_layout(MixLayout::Grid(3))
    .show_layout_toggle(true)
    .show_focus_toggle(true)
    .build(cx);

    let anno_and_mix = col().w_full().min_w(0.0).gap(12.0).child(anno_line).child(mix_comp);

    let facet_panels = vec![
        FacetPanel::new(
            "north",
            if is_zh { "华北区" } else { "North" },
            vec![
                FacetPoint::new(10.0, 24.0).label("M1"),
                FacetPoint::new(22.0, 38.0).label("M2"),
                FacetPoint::new(34.0, 46.0).label("M3"),
                FacetPoint::new(48.0, 62.0).label("M4"),
            ],
        ),
        FacetPanel::new(
            "east",
            if is_zh { "华东区" } else { "East" },
            vec![
                FacetPoint::new(12.0, 31.0).label("M1"),
                FacetPoint::new(26.0, 49.0).label("M2"),
                FacetPoint::new(38.0, 58.0).label("M3"),
                FacetPoint::new(52.0, 74.0).label("M4"),
            ],
        ),
        FacetPanel::new(
            "south",
            if is_zh { "华南区" } else { "South" },
            vec![
                FacetPoint::new(8.0, 18.0).label("M1"),
                FacetPoint::new(20.0, 34.0).label("M2"),
                FacetPoint::new(32.0, 42.0).label("M3"),
                FacetPoint::new(44.0, 55.0).label("M4"),
            ],
        ),
    ];
    let facet_rect = FacetRectChart::new("doc-facet-rect", facet_panels)
        .title(if is_zh { "分面小多图（FacetRectChart · 共享坐标）" } else { "FacetRectChart (Shared Scales)" })
        .cols(3)
        .shared_scales(true)
        .panel_height(145.0)
        .x_label("Load")
        .y_label("QPS")
        .build(cx);

    let splom = ScatterMatrixChart::new(
        "doc-splom",
        vec![
            SplomDimension::new("cpu", "CPU", vec![22.0, 34.0, 48.0, 62.0, 74.0, 38.0, 54.0, 68.0]),
            SplomDimension::new("mem", "MEM", vec![35.0, 42.0, 58.0, 66.0, 81.0, 44.0, 61.0, 72.0]),
            SplomDimension::new("lat", "LAT", vec![18.0, 21.0, 29.0, 42.0, 56.0, 24.0, 35.0, 48.0]),
        ],
    )
    .title(if is_zh { "散点矩阵（SPLOM · 对角核密度 + 类着色）" } else { "ScatterMatrixChart (SPLOM + Diagonal KDE)" })
    .classes(vec!["A", "A", "B", "B", "C", "A", "B", "C"].into_iter().map(String::from).collect())
    .show_kde(true)
    .height(320.0)
    .build(cx);

    let facet_and_splom = col().w_full().min_w(0.0).gap(12.0).child(facet_rect).child(splom);

    let brush_pts = vec![
        BrushPoint::new("p1", 12.0, 28.0).label("GW-01").group("core"),
        BrushPoint::new("p2", 24.0, 42.0).label("GW-02").group("core"),
        BrushPoint::new("p3", 38.0, 64.0).label("API-1").group("edge"),
        BrushPoint::new("p4", 52.0, 58.0).label("API-2").group("edge"),
        BrushPoint::new("p5", 66.0, 82.0).label("DB-1").group("data"),
        BrushPoint::new("p6", 78.0, 74.0).label("DB-2").group("data"),
        BrushPoint::new("p7", 86.0, 48.0).label("JOB-1").group("edge"),
    ];
    let brush_widget = ChartBrushRegion::new("doc-brush-region", brush_pts)
        .title(if is_zh { "二维拖拽刷选过滤与高亮（Esc 回滚 / 一键重置）" } else { "2D Drag-Brush Filter & Highlight (Esc Rollback)" })
        .x_label("CPU %")
        .y_label("P95 ms")
        .height(220.0)
        .build(cx);
    let annotated_brush = el()
        .w_full()
        .min_w(0.0)
        .child(brush_widget)
        .child(ChartWatermark::new("Ant Design Rune").sub_text("0 FPS idle").opacity(0.06).build(theme))
        .child(
            IntervalTargetAnnotation::new("doc-int-target", 44.0, 220.0, 68.0)
                .label(if is_zh { "目标 SLA 区间" } else { "Target SLA" })
                .dashed(true)
                .color(theme.warning.base)
                .build_overlay(theme),
        )
        .child(
            LineBadgeAnnotation::new("doc-line-badge", if is_zh { "刷选可高亮" } else { "Drag to Brush" }, 20.0, 204.0)
                .color(theme.primary.base)
                .build(theme),
        );

    let demos = vec![
        CodeBoxSpec::new(
            "chart-inter-link",
            if is_zh {
                "跨图表提示框联动（ChartLinkGroup）"
            } else {
                "Linked Tooltip Sync (ChartLinkGroup)"
            },
            if is_zh {
                "共享同一 ChartLinkGroup 实例即可在 LineAreaChart 与 ColumnChart 之间双向同步准星与平滑滑翔 Tooltip，鼠标移出后同步清除。"
            } else {
                "Sharing a ChartLinkGroup syncs hover crosshair and gliding tooltips bidirectionally between LineAreaChart and ColumnChart, clearing both on leave."
            },
            "LineAreaChart::new(\"l\", cats, s1).link_group(lg.clone()).build(cx)\nColumnChart::new(\"c\", cats, s2).link_group(lg).build(cx)",
            linked_pair,
        )
        .full_width(true),
        CodeBoxSpec::new(
            "chart-inter-states",
            if is_zh {
                "交互状态、默认选中、默认提示与事件日志"
            } else {
                "States, Default Selection, Default Tooltip & Event Log"
            },
            if is_zh {
                "配置 element_select / element_highlight / highlight_mode(ByX) / default_selected / default_tooltip，并通过 on_hover 与 on_select 实时输出事件流。"
            } else {
                "Configures element_select, element_highlight, highlight_mode(ByX), default_selected, and default_tooltip while streaming on_hover and on_select callbacks."
            },
            "ColumnChart::new(\"c\", cats, series).element_select(true).element_highlight(true).highlight_mode(HighlightMode::ByX).default_selected(\"east:1\").default_tooltip(1).build(cx)",
            states_demo,
        )
        .full_width(true),
        CodeBoxSpec::new(
            "chart-inter-replay",
            if is_zh {
                "全套入场动画回放台"
            } else {
                "Enter Animation Replay Stage"
            },
            if is_zh {
                "点击按钮递增 replay_token，同时重播 LineArea (growInX)、Column (scaleInY)、PieDonut (sectorIn)、RadialBar (sectorIn)、Scatter (zoomIn) 与 Gauge (gaugeSweep)，完成后严格回归 0 FPS 静止。"
            } else {
                "Increments replay_token to replay LineArea (growInX), Column (scaleInY), PieDonut (sectorIn), RadialBar (sectorIn), Scatter (zoomIn), and Gauge (gaugeSweep), settling strictly to 0 FPS idle."
            },
            "LineAreaChart::new(...).animate(ChartAnimate::grow_in_x()).replay_token(tok).build(cx)",
            anim_stage,
        )
        .full_width(true),
        CodeBoxSpec::new(
            "chart-inter-annotations",
            if is_zh {
                "图形标注与复合视图（Annotation & MixChart）"
            } else {
                "Annotation Shapes & MixChart Composition"
            },
            if is_zh {
                "完整叠加 LineX / LineY / Region / RegionX / Point / Text 六类标注，并搭配支持网格切换与单图聚焦的 MixChart 多视图容器。"
            } else {
                "Combines LineX, LineY, Region, RegionX, Point, and Text annotations alongside a layout-switchable, focusable MixChart multi-view container."
            },
            "chart.annotation(ChartAnnotation::region_x_labeled(0.32, 0.60, \"Peak\")).annotation(ChartAnnotation::point(4, 82.0, \"82ms\"))",
            anno_and_mix,
        )
        .full_width(true),
        CodeBoxSpec::new(
            "chart-facet-matrix",
            if is_zh { "分面小多图与散点矩阵（FacetRect & SPLOM）" } else { "FacetRectChart & ScatterMatrixChart (SPLOM)" },
            if is_zh { "多面板共享比例尺联动与 N×N 散点矩阵（对角线直方图 + KDE 曲线，悬停平滑滑翔提示框）。" } else { "Multi-panel shared-scale small multiples and N×N SPLOM with diagonal histogram/KDE and gliding tooltip." },
            "FacetRectChart::new(\"fr\", panels).shared_scales(true).build(cx)\nScatterMatrixChart::new(\"sm\", dims).show_kde(true).build(cx)",
            facet_and_splom,
        )
        .full_width(true),
        CodeBoxSpec::new(
            "chart-brush-filter",
            if is_zh { "二维刷选过滤与水印/区间目标标注" } else { "2D Brush Region & Watermark / Interval Annotations" },
            if is_zh { "在画布拖拽框选高亮样本并显示选中计数（Escape 回滚 / Reset 重置），叠加 ChartWatermark、LineBadgeAnnotation 与 IntervalTargetAnnotation。" } else { "Drag to brush-filter scatter points with count badge and Reset (Esc rollback), overlaid with ChartWatermark, LineBadgeAnnotation, and IntervalTargetAnnotation." },
            "ChartBrushRegion::new(\"br\", pts).build(cx)",
            annotated_brush,
        )
        .full_width(true),
    ];

    let api = vec![
        ApiRow::new("ChartLinkGroup", "Shared WidgetStore-free bidirectional focus/tooltip sync group", "struct", "—"),
        ApiRow::new("ChartAnimate", "grow_in_x / scale_in_y / sector_in / zoom_in / gauge_sweep / disabled", "struct", "per chart"),
        ApiRow::new("replay_token", "Increment to deterministically replay finite enter animation", "u64", "0"),
        ApiRow::new("HighlightMode", "None / Single / ByX / ByColor active-inactive highlight scope", "enum", "None"),
        ApiRow::new("default_selected / default_tooltip", "Initial selected element key and tooltip index", "Option", "None"),
        ApiRow::new("on_hover / on_select", "Type-erased live hover and click selection callbacks", "fn", "None"),
        ApiRow::new("ChartAnnotation", "LineX / LineY / Region / RegionX / Point / Text overlays", "enum", "—"),
        ApiRow::new("MixChart", "Multi-view container with layout toggle and single-view focus", "struct", "—"),
    ];
    let tokens = vec![
        TokenRow::new("enter-reveal", "Fixed-topology animation wrapper key ({key}/enter-reveal)", "key", "0 FPS idle"),
        TokenRow::new("g2-tooltip", "Gliding opaque tooltip with 120ms critically-damped chase", "surface", "theme"),
    ];
    render_doc_page(meta, s, cx, false, demos, api, tokens)
}
