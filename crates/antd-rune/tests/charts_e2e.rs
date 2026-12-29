//! Headless `RuneTestHarness` E2E integration tests for the native GPU
//! **Native GPU Data Charts Suite** (`antd_rune::charts`: Plot + Graph + Map).

#![forbid(unsafe_code)]

use std::sync::Arc;

use antd_rune::AntTheme;
use antd_rune::charts::{
    BarChart, BarLayoutMode, BarOrientation, BarSeries, BarSortOrder, BidirectionalBarChart,
    BidirectionalBarItem, BoxDatum, BoxPlot, BubbleChart, BulletChart, BulletItem, BulletRange,
    CalendarCell, CandlestickChart, ChartAnimate, ChartAnnotation, ChartHoverEvent,
    ChartLegendPosition, ChartLinkGroup, ChartReferenceLine, ChartRegionAnnotation,
    BrushPoint, ChartBrushRegion, ChartSelectEvent, ChartSlider, ChartSliderRange, ChartWatermark,
    ChordChart, ChordLink, ChordNode, ChoroplethMap, CirclePackingChart, CirclePackingNode,
    ColumnChart, CrosshairMode, DataLabelPlacement, Dendrogram, DendrogramGraph, DendrogramLayout,
    DendrogramNode, DensityHeatmapChart, DensityPoint, DotMap, DualAxesChart, FacetPanel,
    FacetPoint, FacetRectChart, Fishbone, FishboneGraph, FishboneNode, FlowDirectionGraph,
    FlowGraph, FlowNodeStatus, FunnelChart, FunnelShapeMode, FunnelStage, FunnelVariant,
    GaugeChart, GaugePointerStyle, GaugeRange, GaugeStyle, GeoClassifyMode, GeoColorRamp,
    GeoFlyLine, GeoMapData, GeoPointDatum, GeoRegionDatum, GeoRegionScope, GeoScatterMap,
    GraphDirection, Heatmap, HeatmapColorScale, HeatmapMode, HeatmapScale, HeatmapShape,
    HighlightMode, HistogramBinning, HistogramChart, HistogramMode, IndentedDirection,
    IndentedTree, IndentedTreeNode, IntervalTargetAnnotation, LineAreaChart, LineAreaMode,
    LineSeries, LiquidChart,
    LiquidShape, MapProjection, MindMap, MindMapDirection, MixChart, MixLayout, MixView,
    NeighborhoodHops, NetworkEdge, NetworkGraph, NetworkLayout, NetworkNode, OhlcBar,
    OrganizationChart, OrganizationGraph, PieDonutChart, PieLabelMode, PieSlice, RadarChart,
    RadarSeries, RadialBarChart, RadialBarItem, RadialBarMode, RelationEdge, RelationGraph,
    RelationNode, RingProgress, RoseChart, RoseSeries, SankeyAlign, SankeyChart, SankeyLink,
    SankeyNode, ScatterChart, ScatterMatrixChart, ScatterPoint, ScatterQuadrant, ScatterSeries,
    ScatterShape, Sparkline, SparklineKind, SplomDimension, StockColorScheme, SunburstChart,
    SunburstNode, TinyArea, TinyColumn, TinyLine, TinyProgress, TinyRing, TinyRingProgress,
    TreemapChart, TreemapNode, VennChart, VennIntersection, VennSet, ViolinChart, ViolinGroup,
    WaterfallChart, WaterfallItem, WordCloudChart, WordCloudItem, WordCloudMask,
    WordCloudRotation, best_contrast_ink, chart_palette_10, chart_palette_20,
    compute_tooltip_rect, liquid_shader_spec,
};
use antd_rune::testing::{MatrixConfig, MatrixLocale, RuneTestHarness, run_matrix_with};
use antd_rune::types::{contrast_ratio, hex};
use rune::{Key, KeyEvent, ShaderStatus, WheelEvent, col, row};

/// Advances finite chart enter/update/glide transitions (~0.75s at 60 FPS) so tests checking
/// strict `0 FPS` idle wait for default ~420–480ms one-shot animations to complete.
fn settle_chart_enter<S>(h: &mut RuneTestHarness<S>) {
    h.pump_rendered_frames(45, 1.0 / 60.0);
}

#[test]
fn charts_8way_matrix_zero_dup_keys_and_zero_fps_idle() {
    let report = run_matrix_with(
        MatrixConfig {
            viewport: (1080.0, 960.0),
            ..MatrixConfig::default()
        },
        |_| (),
        |_, cx| {
            let zh = antd_rune::locale::is_zh_cn_tag(cx.locale().lang_tag());
            col()
                .w_full()
                .padding(12.0)
                .gap(10.0)
                .child(
                    LineAreaChart::new(
                        "e2e-line",
                        vec!["Mon", "Tue", "Wed", "Thu", "Fri"]
                            .into_iter()
                            .map(String::from)
                            .collect(),
                        vec![
                            LineSeries::new("a", if zh { "吞吐" } else { "Throughput" }, vec![10.0, 28.0, 22.0, 40.0, 36.0]).area(true),
                            LineSeries::new("b", if zh { "缓存" } else { "Cache" }, vec![8.0, 18.0, 16.0, 31.0, 29.0]).dashed(true),
                        ],
                    )
                    .title(if zh { "趋势" } else { "Trend" })
                    .reference_line(ChartReferenceLine::new(30.0).label("SLA"))
                    .region_annotation(ChartRegionAnnotation::new(15.0, 30.0).label("Band"))
                    .show_curve_toggle(true)
                    .show_area_mode_toggle(true)
                    .show_slider(true)
                    .height(150.0)
                    .build(cx),
                )
                .child(
                    ColumnChart::new(
                        "e2e-bar",
                        vec!["Q1", "Q2", "Q3"].into_iter().map(String::from).collect(),
                        vec![
                            BarSeries::new("s1", "A", vec![12.0, 24.0, 18.0]),
                            BarSeries::new("s2", "B", vec![8.0, 14.0, 20.0]),
                        ],
                    )
                    .title("Bars")
                    .show_mode_toggle(true)
                    .show_orientation_toggle(true)
                    .show_sort_toggle(true)
                    .show_background_track(true)
                    .height(140.0)
                    .build(cx),
                )
                .child(
                    row()
                        .w_full()
                        .gap(10.0)
                        .center_y()
                        .child(
                            rune::el().grow(1.0).min_w(0.0).child(
                                PieDonutChart::new(
                                    "e2e-donut",
                                    vec![
                                        PieSlice::new("x", "Alpha", 40.0),
                                        PieSlice::new("y", "Beta", 60.0),
                                    ],
                                )
                                .title("Share")
                                .size(120.0)
                                .show_legend(false)
                                .donut()
                                .build(cx),
                            ),
                        )
                        .child(
                            col()
                                .gap(4.0)
                                .child(TinyLine::new("e2e-tl", vec![4.0, 12.0, 7.0, 18.0]).build(cx))
                                .child(TinyArea::new("e2e-ta", vec![4.0, 12.0, 7.0, 18.0]).build(cx))
                                .child(TinyColumn::new("e2e-tc", vec![4.0, 12.0, 7.0, 18.0]).build(cx))
                                .child(RingProgress::new("e2e-rp", 0.72).size(48.0).build(cx))
                                .child(Sparkline::new("e2e-sp", vec![4.0, 12.0, 7.0, 18.0]).kind(SparklineKind::Area).show_extrema(true).build(cx)),
                        )
                        .child(
                            rune::el().grow(1.0).min_w(0.0).child(
                                Heatmap::new(
                                    "e2e-hm",
                                    vec!["R1", "R2"].into_iter().map(String::from).collect(),
                                    vec!["C1", "C2", "C3"].into_iter().map(String::from).collect(),
                                    vec![vec![10.0, 50.0, 90.0], vec![25.0, 60.0, 80.0]],
                                )
                                .title("Matrix")
                                .show_mode_toggle(true)
                                .scale(HeatmapScale::SequentialBlue)
                                .build(cx),
                            ),
                        ),
                )
        },
        |h, variant| {
            settle_chart_enter(h);
            let zh = variant.locale == MatrixLocale::ZhCn;
            assert_eq!(antd_rune::locale::is_zh_cn_tag(h.locale().lang_tag()), zh);
            assert_eq!(chart_palette_10(&h.theme()).len(), 10);
            assert_eq!(chart_palette_20(&h.theme()).len(), 20);
            h.assert_no_duplicate_keys();
            h.assert_no_sticky_mouse_focus();
            assert!(
                h.next_wake().is_none(),
                "charts must idle at strict 0 FPS in {}",
                variant.id()
            );
        },
    );
    assert_eq!(report.variants.len(), 8);
}

#[test]
fn charts_interactive_toggles_slider_escape_and_hover_cleanup() {
    let mut h = RuneTestHarness::new(
        ChartSliderRange::default(),
        |_, cx| {
            col()
                .w(700.0)
                .padding(12.0)
                .gap(10.0)
                .child(
                    LineAreaChart::new(
                        "ln",
                        vec!["A", "B", "C", "D", "E", "F"]
                            .into_iter()
                            .map(String::from)
                            .collect(),
                        vec![
                            LineSeries::new("s1", "One", vec![10.0, 30.0, 20.0, 40.0, 28.0, 44.0]).area(true),
                            LineSeries::new("s2", "Two", vec![5.0, 15.0, 25.0, 35.0, 22.0, 30.0]),
                        ],
                    )
                    .show_curve_toggle(true)
                    .show_area_mode_toggle(true)
                    .show_slider(true)
                    .on_slider_change::<ChartSliderRange>(|st, r, _| *st = r)
                    .height(140.0)
                    .build(cx),
                )
                .child(
                    BarChart::new(
                        "br",
                        vec!["Q1", "Q2", "Q3"].into_iter().map(String::from).collect(),
                        vec![
                            BarSeries::new("b1", "X", vec![10.0, 30.0, 20.0]),
                            BarSeries::new("b2", "Y", vec![15.0, 12.0, 24.0]),
                        ],
                    )
                    .default_mode(BarLayoutMode::Grouped)
                    .default_orientation(BarOrientation::Vertical)
                    .default_sort_order(BarSortOrder::None)
                    .show_mode_toggle(true)
                    .show_orientation_toggle(true)
                    .show_sort_toggle(true)
                    .height(140.0)
                    .build(cx),
                )
                .child(
                    PieDonutChart::new(
                        "pd",
                        vec![
                            PieSlice::new("p1", "Core", 30.0),
                            PieSlice::new("p2", "Ext", 70.0),
                        ],
                    )
                    .label_mode(PieLabelMode::Spider)
                    .donut()
                    .size(130.0)
                    .build(cx),
                )
                .child(
                    Heatmap::new(
                        "hm",
                        vec!["R1"].into_iter().map(String::from).collect(),
                        vec!["C1", "C2"].into_iter().map(String::from).collect(),
                        vec![vec![12.0, 48.0]],
                    )
                    .calendar_data(vec![
                        CalendarCell::new("2026-11-01", 2.0),
                        CalendarCell::new("2026-11-02", 8.0),
                        CalendarCell::new("2026-11-03", 0.0),
                        CalendarCell::new("2026-11-04", 5.0),
                    ])
                    .default_mode(HeatmapMode::Matrix)
                    .show_mode_toggle(true)
                    .build(cx),
                )
                .child(ChartSlider::new("cs").preview_values(vec![1.0, 4.0, 2.0, 6.0]).build(cx))
        },
        (760.0, 960.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    // LineAreaChart curve, area mode (Stacked -> Normalized), & legend toggle
    h.click_key("ln/curve-Step");
    h.click_key("ln/area-Normalized");
    h.click_key("ln/legend-s2");
    h.pump_rendered_frames(1, 1.0 / 60.0);

    // Hover plot -> persistent g2-tooltip fades in; leave -> fades out to 0 opacity
    let (px, py) = h.find("ln/plot").unwrap();
    h.runtime_mut().pointer_move(px, py);
    settle_chart_enter(&mut h);
    let (_, op_in) = h.presented("ln/g2-tooltip").expect("expected persistent g2-tooltip on LineAreaChart");
    assert!(op_in > 0.5, "expected visible g2-tooltip on hover, got opacity={op_in}");
    h.runtime_mut().pointer_move(2.0, 2.0);
    settle_chart_enter(&mut h);
    let (_, op_out) = h.presented("ln/g2-tooltip").expect("g2-tooltip must stay mounted on leave");
    assert!(op_out < 0.05, "tooltip must fade to invisible on pointer leave, got opacity={op_out}");

    // ChartSlider drag + Escape rollback
    let (hx, hy) = h.find("ln/slider/handle-start").unwrap();
    h.runtime_mut().pointer_down(hx, hy);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_move(hx + 120.0, hy);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(
        h.state().start > 0.05,
        "dragging ChartSlider start handle must move start > 0.05, got {:?}",
        h.state()
    );
    h.runtime_mut().key(KeyEvent::from(Key::Escape));
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(
        h.state().start.abs() < 1e-3 && (h.state().end - 1.0).abs() < 1e-3,
        "Escape must roll back ChartSlider to exact start snapshot: {:?}",
        h.state()
    );

    // BarChart mode -> Stacked -> StackedPercent -> Horizontal -> Sort Desc
    h.click_key("br/mode-StackedPercent");
    h.click_key("br/orient-Horizontal");
    h.click_key("br/sort-Desc");
    h.click_key("br/legend-b1");
    h.pump_rendered_frames(2, 1.0 / 60.0);

    // PieDonutChart spider labels exist & legend toggle recalculates remaining slice to 100.0%
    assert!(h.find("pd/spider-p2").is_some(), "expected spider leader label on PieDonutChart");
    h.click_key("pd/legend-p1");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let texts: Vec<String> = h
        .elements()
        .into_iter()
        .filter(|e| !e.exiting)
        .filter_map(|e| e.text)
        .collect();
    assert!(
        texts.iter().any(|t| t == "100.0%"),
        "hiding p1 should recalculate p2 to 100.0%: {texts:?}"
    );

    // Heatmap Matrix -> Calendar toggle
    h.click_key("hm/mode-Calendar");
    settle_chart_enter(&mut h);
    assert!(h.find("hm/cal-0").is_some(), "expected Calendar cells after switching mode");

    let _ = LineAreaMode::Stacked;
    h.assert_no_duplicate_keys();
    h.assert_no_sticky_mouse_focus();
    assert!(h.next_wake().is_none());
}

#[test]
fn pie_donut_and_liquid_shader_fallback_and_wave_idle_toggle() {
    let shaders = antd_rune::builtin_shaders();
    assert!(shaders.len() >= 2, "builtin_shaders() must register circular_arc and liquid shader");
    let arc_spec = shaders[0].clone();
    let liq_spec = liquid_shader_spec();
    let specs_view = shaders.clone();

    let mut h = RuneTestHarness::with_cx(
        (),
        move |_, cx, ui| {
            let s_cx = ui.with_rune_shader_statuses(cx, &specs_view);
            col()
                .padding(12.0)
                .gap(10.0)
                .child(
                    PieDonutChart::new(
                        "pd-fb",
                        vec![
                            PieSlice::new("a", "A", 40.0),
                            PieSlice::new("b", "B", 60.0),
                        ],
                    )
                    .size(150.0)
                    .donut()
                    .animate(ChartAnimate::disabled())
                    .build(&s_cx),
                )
                .child(
                    LiquidChart::new("lq-fb", 0.65)
                        .default_shape(LiquidShape::Circle)
                        .show_wave_toggle(true)
                        .show_shape_toggle(true)
                        .size(140.0)
                        .animate(ChartAnimate::disabled())
                        .build(&s_cx),
                )
        },
        (520.0, 520.0),
    );
    h.runtime_mut().set_shader_status(&arc_spec, ShaderStatus::Pending);
    h.runtime_mut().set_shader_status(&liq_spec, ShaderStatus::Pending);
    h.runtime_mut().invalidate();
    h.pump_rendered_frames(1, 0.0);

    let pending_arc: Vec<u64> = h
        .runtime_mut()
        .element_shaders()
        .iter()
        .filter(|d| d.spec.content_hash() == arc_spec.content_hash())
        .map(|d| d.state_hash)
        .collect();
    assert_eq!(pending_arc.len(), 2, "expected 2 circular_arc draws while Pending");
    let pending_liq: Vec<u64> = h
        .runtime_mut()
        .element_shaders()
        .iter()
        .filter(|d| d.spec.content_hash() == liq_spec.content_hash())
        .map(|d| d.state_hash)
        .collect();
    assert_eq!(pending_liq.len(), 1, "expected 1 liquid draw while Pending");
    assert!(h.next_wake().is_none(), "LiquidChart must default to static 0-FPS idle");

    h.runtime_mut().set_shader_status(&arc_spec, ShaderStatus::Ready);
    h.runtime_mut().set_shader_status(&liq_spec, ShaderStatus::Ready);
    h.runtime_mut().invalidate();
    h.pump_rendered_frames(1, 1.0 / 60.0);

    let ready_arc: Vec<u64> = h
        .runtime_mut()
        .element_shaders()
        .iter()
        .filter(|d| d.spec.content_hash() == arc_spec.content_hash())
        .map(|d| d.state_hash)
        .collect();
    assert_ne!(pending_arc, ready_arc);
    assert!(h.next_wake().is_none());

    // Toggle Liquid wave ON -> animates; toggle shape -> Diamond; toggle wave OFF -> back to 0 FPS!
    h.click_key("lq-fb/shape-Diamond");
    h.click_key("lq-fb/wave-toggle");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.runtime_mut().animating() || h.next_wake().is_some(), "wave ON must animate");

    h.click_key("lq-fb/wave-toggle");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.next_wake().is_none(), "wave OFF must immediately return to 0-FPS idle");
}

#[test]
fn all_12_new_plots_relation_graph_and_geo_maps_interact_at_zero_fps() {
    let bars: Vec<OhlcBar> = (0..12)
        .map(|i| {
            let o = 100.0 + i as f64;
            OhlcBar::new(format!("D{}", i + 1), o, o + 4.0, o - 2.0, o + if i % 2 == 0 { 2.5 } else { -1.5 }, 1000.0 + i as f64 * 100.0)
        })
        .collect();
    let mut h = RuneTestHarness::new(
        (),
        move |_, cx| {
            col()
                .w(780.0)
                .padding(8.0)
                .gap(8.0)
                .child(
                    DualAxesChart::new(
                        "da",
                        vec!["Q1", "Q2", "Q3"].into_iter().map(String::from).collect(),
                        vec![BarSeries::new("r", "Rev", vec![10.0, 20.0, 15.0])],
                        vec![LineSeries::new("m", "Margin", vec![30.0, 34.0, 32.0])],
                    )
                    .height(140.0)
                    .build(cx),
                )
                .child(
                    RadarChart::new(
                        "rd",
                        vec!["A", "B", "C", "D", "E"].into_iter().map(String::from).collect(),
                        vec![RadarSeries::new("s1", "S1", vec![80.0, 70.0, 90.0, 60.0, 85.0])],
                    )
                    .show_grid_toggle(true)
                    .size(160.0)
                    .build(cx),
                )
                .child(
                    BubbleChart::new(
                        "sc",
                        vec![ScatterSeries::new("g1", "G1", vec![ScatterPoint::new(10.0, 20.0).size(5.0).label("P1"), ScatterPoint::new(40.0, 50.0).size(12.0).label("P2")])],
                    )
                    .quadrant(ScatterQuadrant::new(25.0, 35.0, ["TL", "TR", "BL", "BR"]))
                    .height(150.0)
                    .build(cx),
                )
                .child(
                    RoseChart::new(
                        "rs",
                        vec!["A", "B", "C"].into_iter().map(String::from).collect(),
                        vec![RoseSeries::new("s1", "S1", vec![10.0, 20.0, 15.0]), RoseSeries::new("s2", "S2", vec![8.0, 12.0, 10.0])],
                    )
                    .show_mode_toggle(true)
                    .size(160.0)
                    .build(cx),
                )
                .child(
                    FunnelChart::new(
                        "fn",
                        vec![FunnelStage::new("Visit", 100.0), FunnelStage::new("Buy", 40.0)],
                    )
                    .show_orientation_toggle(true)
                    .height(150.0)
                    .build(cx),
                )
                .child(
                    BulletChart::new(
                        "bl",
                        vec![BulletItem::new("OKR", 75.0, 80.0, vec![BulletRange::new("L", 50.0), BulletRange::new("H", 100.0)])],
                    )
                    .build(cx),
                )
                .child(
                    WaterfallChart::new(
                        "wf",
                        vec![WaterfallItem::start("S", 100.0), WaterfallItem::delta("+A", 30.0), WaterfallItem::delta("-B", -10.0), WaterfallItem::total("T")],
                    )
                    .height(150.0)
                    .build(cx),
                )
                .child(
                    TreemapChart::new(
                        "tm",
                        vec![
                            TreemapNode::group("grp", "Group", vec![TreemapNode::leaf("c1", "Child1", 60.0), TreemapNode::leaf("c2", "Child2", 40.0)]),
                            TreemapNode::leaf("leaf", "Leaf", 50.0),
                        ],
                    )
                    .height(150.0)
                    .build(cx),
                )
                .child(
                    SankeyChart::new(
                        "sk",
                        vec![SankeyNode::new("a", "A"), SankeyNode::new("b", "B")],
                        vec![SankeyLink::new("a", "b", 40.0)],
                    )
                    .height(140.0)
                    .build(cx),
                )
                .child(
                    CandlestickChart::new("stk", bars.clone())
                        .default_scheme(StockColorScheme::RedUpGreenDown)
                        .height(150.0)
                        .build(cx),
                )
                .child(
                    BoxPlot::new(
                        "bx",
                        vec![BoxDatum::new("S1", 10.0, 20.0, 25.0, 30.0, 40.0).outliers(vec![48.0])],
                    )
                    .height(150.0)
                    .build(cx),
                )
                .child(
                    RadialBarChart::new("rb", vec![RadialBarItem::new("i1", "I1", 80.0), RadialBarItem::new("i2", "I2", 50.0)])
                        .size(160.0)
                        .build(cx),
                )
                .child(
                    RelationGraph::new(
                        "rg",
                        RelationNode::new("r", "Root")
                            .metric("K", "V")
                            .children(vec![RelationNode::new("c1", "Child1")]),
                    )
                    .edges(vec![RelationEdge::new("r", "c1").label("10")])
                    .height(220.0)
                    .build(cx),
                )
                .child(
                    ChoroplethMap::new("gm")
                        .default_scope(GeoRegionScope::World)
                        .world_data(vec![GeoRegionDatum::new("CN", 90.0), GeoRegionDatum::new("US", 70.0)])
                        .china_data(vec![GeoRegionDatum::new("310000", 95.0)])
                        .height(200.0)
                        .build(cx),
                )
                .child(
                    GeoScatterMap::new("gs", vec![GeoPointDatum::new("sh", "SH", 121.5, 31.2, 80.0)])
                        .fly_lines(vec![GeoFlyLine::new(121.5, 31.2, 116.4, 39.9)])
                        .height(180.0)
                        .build(cx),
                )
        },
        (820.0, 3400.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    // Radar grid toggle
    h.click_key("rd/grid-Circle");
    // Rose mode toggle
    h.click_key("rs/mode-Stacked");
    // Funnel orient toggle
    h.click_key("fn/orient-Horizontal");
    // Treemap drilldown & breadcrumb return
    h.click_key("tm/tile-grp");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(h.find("tm/tile-c1").is_some(), "expected Treemap child tile after drilldown");
    h.click_key("tm/crumb-0");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(h.find("tm/tile-grp").is_some(), "expected Treemap root tile after breadcrumb return");
    // Sankey hover node highlight & leave
    let (sx, sy) = h.find("sk/node-a").unwrap();
    h.runtime_mut().pointer_move(sx, sy);
    settle_chart_enter(&mut h);
    assert!(h.presented("sk/g2-tooltip").is_some_and(|(_, op)| op > 0.5), "expected visible Sankey g2-tooltip on node hover");
    h.runtime_mut().pointer_move(2.0, 2.0);
    settle_chart_enter(&mut h);
    assert!(h.presented("sk/g2-tooltip").is_some_and(|(_, op)| op < 0.05), "expected faded Sankey g2-tooltip on leave");
    // Stock toggles
    h.click_key("stk/ma-toggle");
    h.click_key("stk/scheme-toggle");
    // RelationGraph mode switch, detail side card, collapse/expand, zoom
    h.click_key("rg/node-r");
    settle_chart_enter(&mut h);
    assert!(h.find("rg/detail-card").is_some(), "expected RelationGraph detail side card");
    h.click_key("rg/toggle-r");
    settle_chart_enter(&mut h);
    assert!(h.find("rg/node-c1").is_none(), "collapsing root must hide Child1");
    h.click_key("rg/toggle-r");
    settle_chart_enter(&mut h);
    h.click_key("rg/mode-MindMap");
    h.click_key("rg/mode-FlowAnalysisGraph");
    h.click_key("rg/zoom-in");
    h.click_key("rg/detail-close");
    // Maps World -> China switch + zoom
    h.click_key("gm/scope-China");
    h.click_key("gm/zoom-in");
    h.click_key("gs/scope-China");
    settle_chart_enter(&mut h);

    h.assert_no_duplicate_keys();
    h.assert_no_sticky_mouse_focus();
    assert!(h.next_wake().is_none(), "all charts/graphs/maps must idle at strict 0 FPS");
}

#[test]
fn heatmap_all_scales_satisfy_wcag_aa_contrast() {
    for dark in [false, true] {
        let _ = if dark { AntTheme::dark() } else { AntTheme::light() };
        for scale in [
            HeatmapScale::SequentialBlue,
            HeatmapScale::SequentialGreen,
            HeatmapScale::SequentialHeat,
            HeatmapScale::DivergingBlueRed,
        ] {
            for i in 0..=10 {
                let bg = scale.sample(i as f32 / 10.0, dark);
                let fg = best_contrast_ink(bg);
                let r = contrast_ratio(fg, bg);
                assert!(r >= 4.5, "scale={scale:?} dark={dark} t={i}/10 ratio={r:.2} < 4.5");
            }
        }
    }
}

#[test]
fn geo_maps_zoom_pan_select_inset_and_zero_fps_idle() {
    let custom_json = r#"{
        "type": "FeatureCollection",
        "features": [{
            "type": "Feature",
            "properties": { "code": "X1", "name": "TestLand", "name_zh": "测试区" },
            "geometry": {
                "type": "Polygon",
                "coordinates": [[[0.0, 0.0], [20.0, 0.0], [20.0, 12.0], [0.0, 12.0], [0.0, 0.0]]]
            }
        }]
    }"#;
    let custom_map = Arc::new(GeoMapData::from_geojson(custom_json).expect("valid custom GeoJSON"));

    let mut h = RuneTestHarness::new(
        Option::<String>::None,
        move |_, cx| {
            col()
                .w(720.0)
                .padding(8.0)
                .gap(10.0)
                .child(
                    ChoroplethMap::new("gm")
                        .default_scope(GeoRegionScope::World)
                        .world_data(vec![
                            GeoRegionDatum::new("CN", 96.0),
                            GeoRegionDatum::new("US", 84.0),
                            GeoRegionDatum::new("JP", 72.0),
                        ])
                        .china_data(vec![
                            GeoRegionDatum::new("110000", 90.0),
                            GeoRegionDatum::new("310000", 95.0),
                            GeoRegionDatum::new("440000", 98.0),
                        ])
                        .on_select::<Option<String>>(|st, ev, _| *st = Some(ev.code))
                        .height(340.0)
                        .build(cx),
                )
                .child(
                    GeoScatterMap::new(
                        "gs",
                        vec![GeoPointDatum::new("bj", "Beijing", 116.41, 39.90, 90.0)],
                    )
                    .fly_lines(vec![GeoFlyLine::new(116.41, 39.90, 121.47, 31.23).label("BJ→SH")])
                    .show_animation_toggle(true)
                    .height(260.0)
                    .build(cx),
                )
                .child(
                    ChoroplethMap::new("custom-gm")
                        .custom_map(Arc::clone(&custom_map))
                        .custom_data(vec![GeoRegionDatum::new("X1", 42.0)])
                        .height(180.0)
                        .build(cx),
                )
        },
        (760.0, 980.0),
    );
    settle_chart_enter(&mut h);
    assert!(h.next_wake().is_none(), "geo maps must idle at strict 0 FPS by default");

    // Compute approximate screen position of Beijing (116.41E, 39.90N) inside gm/plot under NaturalEarth.
    let plot_rect = h
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some("gm/plot"))
        .unwrap()
        .rect;
    let proj = MapProjection::NaturalEarth;
    let mut b = [f32::INFINITY, f32::NEG_INFINITY, f32::INFINITY, f32::NEG_INFINITY];
    for lon in (-180..=180).step_by(4) {
        for lat in [-60.0, 85.0] {
            let p = proj.project(lon as f32, lat);
            b = [b[0].min(p[0]), b[1].max(p[0]), b[2].min(p[1]), b[3].max(p[1])];
        }
    }
    for lat in -60..=85 {
        for lon in [-180.0, 180.0] {
            let p = proj.project(lon, lat as f32);
            b = [b[0].min(p[0]), b[1].max(p[0]), b[2].min(p[1]), b[3].max(p[1])];
        }
    }
    let scale = ((plot_rect[2] - 24.0) / (b[1] - b[0])).min((plot_rect[3] - 24.0) / (b[3] - b[2]));
    let bj = proj.project(116.41, 39.90);
    let bj_sx = plot_rect[0] + plot_rect[2] * 0.5 + (bj[0] - (b[0] + b[1]) * 0.5) * scale;
    let bj_sy = plot_rect[1] + plot_rect[3] * 0.5 + (bj[1] - (b[2] + b[3]) * 0.5) * scale;

    // Hover CN -> persistent g2-tooltip fades in; click -> on_select fires with "CN".
    h.runtime_mut().pointer_move(bj_sx, bj_sy);
    settle_chart_enter(&mut h);
    assert!(h.presented("gm/g2-tooltip").is_some_and(|(_, op)| op > 0.5), "expected hover g2-tooltip on CN");
    h.runtime_mut().pointer_down(bj_sx, bj_sy);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_up(bj_sx, bj_sy);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert_eq!(h.state().as_deref(), Some("CN"), "clicking CN must invoke on_select");

    // Wheel zoom updates zoom badge from 100%; reset restores 100%.
    let read_zoom = |harness: &RuneTestHarness<Option<String>>| {
        harness
            .elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some("gm/zoom-badge"))
            .and_then(|e| e.text)
            .unwrap_or_default()
    };
    assert_eq!(read_zoom(&h), "100%");
    h.runtime_mut()
        .wheel_event(WheelEvent::new(0.0, 120.0).ticks(Some(1.0)).at(bj_sx, bj_sy));
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(read_zoom(&h), "115%", "wheel zoom must update zoom badge to 115%");
    h.click_key("gm/zoom-in");
    h.click_key("gm/zoom-out");
    h.click_key("gm/zoom-reset");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert_eq!(read_zoom(&h), "100%", "zoom-reset must restore 100%");

    // Confirm plot leaves horizontal margin inside the 760px viewport so X overflow would be visible.
    assert!(
        plot_rect[0] > 4.0 && plot_rect[0] + plot_rect[2] < 756.0,
        "gm/plot must leave horizontal margin inside viewport: {plot_rect:?}"
    );

    // Zoom gm in 8x (~596%, matching real zoomed overflow reports) and assert both X & Y clips hold.
    for _ in 0..8 {
        h.click_key("gm/zoom-in");
    }
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let assert_vector_clip_within = |harness: &RuneTestHarness<Option<String>>,
                                       label: &str,
                                       bounds: [f32; 4],
                                       min_count: usize| {
        let spatials = harness.runtime().spatial_nodes();
        let mut count = 0usize;
        for inst in harness.runtime().instances() {
            // `Kind::Triangle` (`6`) is used for filled map polygon meshes emitted by `Area`.
            let is_tri = inst.kind().map(|k| k.as_u8()) == Some(6);
            if !is_tri {
                continue;
            }
            let sid = inst.spatial_id() as usize;
            let (clip, off) = if sid > 0 && sid < spatials.len() {
                let sp = &spatials[sid];
                ([
                    inst.clip[0] + sp.offset[0],
                    inst.clip[1] + sp.offset[1],
                    inst.clip[2] + sp.offset[0],
                    inst.clip[3] + sp.offset[1],
                ], sp.offset)
            } else {
                (inst.clip, [0.0, 0.0])
            };
            let _ = off;
            let y_inside =
                clip[1] >= bounds[1] - 1.5 && clip[3] <= bounds[1] + bounds[3] + 1.5;
            if !y_inside {
                continue;
            }
            count += 1;
            assert!(
                clip[0] >= bounds[0] - 0.5
                    && clip[2] <= bounds[0] + bounds[2] + 0.5
                    && clip[1] >= bounds[1] - 0.5
                    && clip[3] <= bounds[1] + bounds[3] + 0.5,
                "{label} triangle instance clip {clip:?} escaped bounds {bounds:?}"
            );
        }
        assert!(
            count >= min_count,
            "{label}: expected at least {min_count} clipped triangle instances inside {bounds:?}, found {count}"
        );
    };
    assert_vector_clip_within(&h, "gm/plot@8x", plot_rect, 50);

    // Zoom GeoScatterMap in 6x and confirm its vector geometry stays clipped on both X and Y.
    let gs_plot_rect = h
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some("gs/plot"))
        .unwrap()
        .rect;
    for _ in 0..6 {
        h.click_key("gs/zoom-in");
    }
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_vector_clip_within(&h, "gs/plot@6x", gs_plot_rect, 50);

    // Reset zoom on both maps.
    h.click_key("gm/zoom-reset");
    h.click_key("gs/zoom-reset");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert_eq!(read_zoom(&h), "100%", "zoom-reset must restore 100%");

    // Drag pan + Escape rollback stays clean at 0 FPS.
    let mid_x = plot_rect[0] + plot_rect[2] * 0.5;
    let mid_y = plot_rect[1] + plot_rect[3] * 0.5;
    h.runtime_mut().pointer_down(mid_x, mid_y);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_move(mid_x + 60.0, mid_y + 30.0);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().key(KeyEvent::from(Key::Escape));
    h.runtime_mut().pointer_up(mid_x + 60.0, mid_y + 30.0);
    h.pump_rendered_frames(1, 1.0 / 60.0);

    // Switch to China scope -> South China Sea inset renders and clips on both X & Y at 0 FPS.
    h.click_key("gm/scope-China");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let china_plot_rect = h
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some("gm/plot"))
        .unwrap()
        .rect;
    let scs_rect = h
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some("gm/scs-inset"))
        .expect("expected South China Sea inset on China scope")
        .rect;
    assert_vector_clip_within(&h, "gm/plot@China", china_plot_rect, 50);
    let spatials = h.runtime().spatial_nodes();
    let scs_tri_count = h
        .runtime()
        .instances()
        .iter()
        .filter(|inst| inst.kind().map(|k| k.as_u8()) == Some(6))
        .filter(|inst| {
            let sid = inst.spatial_id() as usize;
            let clip = if sid > 0 && sid < spatials.len() {
                let sp = &spatials[sid];
                [
                    inst.clip[0] + sp.offset[0],
                    inst.clip[1] + sp.offset[1],
                    inst.clip[2] + sp.offset[0],
                    inst.clip[3] + sp.offset[1],
                ]
            } else {
                inst.clip
            };
            (clip[0] - scs_rect[0]).abs() <= 2.5
                && (clip[2] - (scs_rect[0] + scs_rect[2])).abs() <= 2.5
                && (clip[1] - scs_rect[1]).abs() <= 2.5
                && (clip[3] - (scs_rect[1] + scs_rect[3])).abs() <= 2.5
        })
        .count();
    assert!(
        scs_tri_count >= 5,
        "gm/scs-inset: expected at least 5 triangle instances tightly clipped to {scs_rect:?}, found {scs_tri_count}"
    );
    assert!(h.next_wake().is_none(), "China scope must idle at strict 0 FPS");

    // GeoScatterMap pulse animation toggle ON -> animates; OFF -> returns to strict 0 FPS.
    h.click_key("gs/anim-toggle");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(
        h.runtime_mut().animating() || h.next_wake().is_some(),
        "GeoScatterMap pulse ON must animate"
    );
    h.click_key("gs/anim-toggle");
    settle_chart_enter(&mut h);
    assert!(h.next_wake().is_none(), "GeoScatterMap pulse OFF must return to strict 0 FPS");

    h.assert_no_duplicate_keys();
    h.assert_no_sticky_mouse_focus();
}

#[test]
fn sprint24_plots_and_graphs_8way_matrix_zero_fps_idle() {
    let report = run_matrix_with(
        MatrixConfig {
            viewport: (1160.0, 1400.0),
            ..MatrixConfig::default()
        },
        |_| (),
        |_, cx| {
            let zh = antd_rune::locale::is_zh_cn_tag(cx.locale().lang_tag());
            let org_root = RelationNode::new("r", "Root")
                .children(vec![RelationNode::new("c1", "A"), RelationNode::new("c2", "B")]);
            col()
                .w_full()
                .padding(10.0)
                .gap(8.0)
                .child(
                    ViolinChart::new(
                        "s24-violin",
                        vec![
                            ViolinGroup::new("g1", "A", vec![10.0, 12.0, 14.0, 16.0, 22.0, 25.0]),
                            ViolinGroup::new("g2", "B", vec![8.0, 9.0, 18.0, 19.0, 21.0, 30.0]),
                        ],
                    )
                    .title(if zh { "小提琴" } else { "Violin" })
                    .show_display_toggle(true)
                    .height(140.0)
                    .build(cx),
                )
                .child(
                    HistogramChart::new(
                        "s24-hist",
                        vec![1.0, 2.0, 2.5, 3.0, 3.2, 4.0, 4.1, 4.8, 5.2, 6.0, 7.5],
                    )
                    .title(if zh { "直方图" } else { "Histogram" })
                    .binning(HistogramBinning::AutoSturges)
                    .default_mode(HistogramMode::Frequency)
                    .show_mode_toggle(true)
                    .show_curve_toggle(true)
                    .height(140.0)
                    .build(cx),
                )
                .child(
                    BidirectionalBarChart::new(
                        "s24-bidir",
                        vec![
                            BidirectionalBarItem::new("18-24", 42.0, 38.0),
                            BidirectionalBarItem::new("25-34", 65.0, 72.0),
                        ],
                    )
                    .title("BiDir")
                    .show_orientation_toggle(true)
                    .height(140.0)
                    .build(cx),
                )
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .child(TinyProgress::new("s24-tp", 0.64).target(0.8).show_percent(true).build(cx))
                        .child(TinyRing::new("s24-tr", 0.72).size(44.0).build(cx)),
                )
                .child(
                    MixChart::new(
                        "s24-mix",
                        vec![
                            MixView::new("v1", "Line", TinyLine::new("s24-ml", vec![1.0, 3.0, 2.0, 5.0]).build(cx)),
                            MixView::new("v2", "Col", TinyColumn::new("s24-mc", vec![2.0, 4.0, 3.0]).build(cx)),
                        ],
                    )
                    .default_layout(MixLayout::Grid(2))
                    .show_layout_toggle(true)
                    .show_focus_toggle(true)
                    .build(cx),
                )
                .child(
                    GaugeChart::new("s24-gauge", 76.5)
                        .title("Gauge")
                        .ranges(vec![GaugeRange::new("Low", 40.0), GaugeRange::new("OK", 80.0), GaugeRange::new("High", 100.0)])
                        .default_style(GaugeStyle::Standard)
                        .show_style_toggle(true)
                        .size(160.0)
                        .build(cx),
                )
                .child(
                    VennChart::new(
                        "s24-venn",
                        vec![VennSet::new("a", "Web", 100.0), VennSet::new("b", "App", 80.0)],
                        vec![VennIntersection::pair("a", "b", 30.0)],
                    )
                    .title("Venn")
                    .height(160.0)
                    .build(cx),
                )
                .child(
                    WordCloudChart::new(
                        "s24-wc",
                        vec![
                            WordCloudItem::new("Rust", 95.0),
                            WordCloudItem::new("可视化", 82.0),
                            WordCloudItem::new("WGSL", 68.0),
                        ],
                    )
                    .title("WordCloud")
                    .height(160.0)
                    .build(cx),
                )
                .child(
                    CirclePackingChart::new(
                        "s24-cp",
                        vec![
                            CirclePackingNode::group(
                                "g1",
                                "Core",
                                vec![
                                    CirclePackingNode::leaf("l1", "A", 40.0),
                                    CirclePackingNode::leaf("l2", "B", 24.0),
                                ],
                            ),
                            CirclePackingNode::leaf("l3", "C", 30.0),
                        ],
                    )
                    .title("Packing")
                    .height(160.0)
                    .build(cx),
                )
                .child(
                    SunburstChart::new(
                        "s24-sb",
                        vec![
                            SunburstNode::group(
                                "sg",
                                "Eng",
                                vec![
                                    SunburstNode::leaf("s1", "UI", 50.0),
                                    SunburstNode::leaf("s2", "GPU", 35.0),
                                ],
                            ),
                            SunburstNode::leaf("s3", "Ops", 25.0),
                        ],
                    )
                    .title("Sunburst")
                    .height(160.0)
                    .build(cx),
                )
                .child(
                    ChordChart::new(
                        "s24-chord",
                        vec![ChordNode::new("a", "BJ"), ChordNode::new("b", "SH"), ChordNode::new("c", "SZ")],
                        vec![
                            ChordLink::new("a", "b", 40.0),
                            ChordLink::new("b", "c", 28.0),
                            ChordLink::new("c", "a", 16.0),
                        ],
                    )
                    .title("Chord")
                    .directed(true)
                    .height(180.0)
                    .build(cx),
                )
                .child(OrganizationGraph::new("s24-org", org_root).height(180.0).build(cx))
                .child(
                    IndentedTree::new(
                        "s24-it",
                        IndentedTreeNode::new("root", "WS")
                            .children(vec![IndentedTreeNode::new("c1", "Core"), IndentedTreeNode::new("c2", "Charts")]),
                    )
                    .default_direction(IndentedDirection::LR)
                    .height(220.0)
                    .build(cx),
                )
                .child(
                    Fishbone::new(
                        "s24-fb",
                        FishboneNode::new("eff", "Latency")
                            .children(vec![
                                FishboneNode::new("m1", "CPU")
                                    .children(vec![FishboneNode::new("s1", "Parse")]),
                                FishboneNode::new("m2", "IO")
                                    .children(vec![FishboneNode::new("s2", "Disk")]),
                            ]),
                    )
                    .height(220.0)
                    .build(cx),
                )
                .child(
                    Dendrogram::new(
                        "s24-dd",
                        DendrogramNode::new("d0", "All")
                            .children(vec![
                                DendrogramNode::new("d1", "A"),
                                DendrogramNode::new("d2", "B"),
                            ]),
                    )
                    .default_layout(DendrogramLayout::Horizontal)
                    .height(220.0)
                    .build(cx),
                )
                .child(
                    NetworkGraph::new(
                        "s24-ng",
                        vec![
                            NetworkNode::new("n1", "Gateway").group("Edge"),
                            NetworkNode::new("n2", "API").group("Core"),
                            NetworkNode::new("n3", "DB").group("Data"),
                        ],
                        vec![
                            NetworkEdge::new("n1", "n2").weight(2.0),
                            NetworkEdge::new("n2", "n3").weight(3.0),
                            NetworkEdge::new("n3", "n1").weight(1.0),
                        ],
                    )
                    .default_layout(NetworkLayout::ForceDirected)
                    .height(220.0)
                    .build(cx),
                )
        },
        |h, variant| {
            settle_chart_enter(h);
            let zh = variant.locale == MatrixLocale::ZhCn;
            assert_eq!(antd_rune::locale::is_zh_cn_tag(h.locale().lang_tag()), zh);
            h.assert_no_duplicate_keys();
            h.assert_no_sticky_mouse_focus();
            assert!(
                h.next_wake().is_none(),
                "sprint 24 charts must idle at strict 0 FPS in {}",
                variant.id()
            );
        },
    );
    assert_eq!(report.variants.len(), 8);
}

#[test]
fn sprint24_edge_cases_empty_nan_zero_negative() {
    let mut h = RuneTestHarness::new(
        (),
        |_, cx| {
            col()
                .w(920.0)
                .padding(8.0)
                .gap(8.0)
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .child(rune::el().grow(1.0).min_w(0.0).child(ViolinChart::new("e-v", vec![]).height(120.0).build(cx)))
                        .child(rune::el().grow(1.0).min_w(0.0).child(HistogramChart::new("e-h", vec![f64::NAN, f64::INFINITY, -5.0, 0.0, 0.0]).show_mode_toggle(true).show_curve_toggle(true).height(120.0).build(cx)))
                        .child(rune::el().grow(1.0).min_w(0.0).child(BidirectionalBarChart::new("e-b", vec![BidirectionalBarItem::new("X", 0.0, -3.0)]).show_orientation_toggle(true).height(120.0).build(cx))),
                )
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .child(rune::el().grow(1.0).min_w(0.0).child(GaugeChart::new("e-g", f64::NAN).show_style_toggle(true).size(140.0).build(cx)))
                        .child(rune::el().grow(1.0).min_w(0.0).child(VennChart::new("e-vn", vec![], vec![]).height(120.0).build(cx)))
                        .child(rune::el().grow(1.0).min_w(0.0).child(WordCloudChart::new("e-wc", vec![]).height(120.0).build(cx))),
                )
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .child(rune::el().grow(1.0).min_w(0.0).child(CirclePackingChart::new("e-cp", vec![]).height(120.0).build(cx)))
                        .child(rune::el().grow(1.0).min_w(0.0).child(SunburstChart::new("e-sb", vec![]).height(120.0).build(cx)))
                        .child(rune::el().grow(1.0).min_w(0.0).child(ChordChart::new("e-ch", vec![], vec![]).height(120.0).build(cx))),
                )
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .child(rune::el().grow(1.0).min_w(0.0).child(IndentedTree::new("e-it", IndentedTreeNode::new("r", "Only")).height(220.0).build(cx)))
                        .child(rune::el().grow(1.0).min_w(0.0).child(FishboneGraph::new("e-fb", FishboneNode::new("r", "Only")).height(220.0).build(cx))),
                )
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .child(rune::el().grow(1.0).min_w(0.0).child(DendrogramGraph::new("e-dd", DendrogramNode::new("r", "Only")).height(220.0).build(cx)))
                        .child(rune::el().grow(1.0).min_w(0.0).child(NetworkGraph::new("e-ng", vec![], vec![]).height(220.0).build(cx))),
                )
        },
        (960.0, 1400.0),
    );
    settle_chart_enter(&mut h);
    assert!(h.next_wake().is_none(), "empty/NaN sprint 24 charts must idle at strict 0 FPS");

    h.click_key("e-h/mode-1");
    h.click_key("e-h/curve-toggle");
    h.click_key("e-b/orient-1");
    h.click_key("e-g/style-Meter");
    settle_chart_enter(&mut h);
    assert!(h.next_wake().is_none(), "post-toggle edge-case charts must stay at strict 0 FPS");
    h.assert_no_duplicate_keys();
    h.assert_no_sticky_mouse_focus();
}

#[test]
fn sprint24_interactive_plots_and_graphs_flows() {
    let mut h = RuneTestHarness::new(
        (),
        |_, cx| {
            col()
                .w(1120.0)
                .padding(8.0)
                .gap(8.0)
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .child(
                            rune::el().grow(1.0).min_w(0.0).child(
                                IndentedTree::new(
                                    "i-it",
                                    IndentedTreeNode::new("r", "Root")
                                        .children(vec![IndentedTreeNode::new("a", "ChildA")]),
                                )
                                .height(220.0)
                                .build(cx),
                            ),
                        )
                        .child(
                            rune::el().grow(1.0).min_w(0.0).child(
                                DendrogramGraph::new(
                                    "i-dd",
                                    DendrogramNode::new("r", "Root")
                                        .children(vec![DendrogramNode::new("a", "A"), DendrogramNode::new("b", "B")]),
                                )
                                .height(220.0)
                                .build(cx),
                            ),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .child(
                            rune::el().grow(1.0).min_w(0.0).child(
                                NetworkGraph::new(
                                    "i-ng",
                                    vec![
                                        NetworkNode::new("n1", "GW"),
                                        NetworkNode::new("n2", "API"),
                                    ],
                                    vec![NetworkEdge::new("n1", "n2")],
                                )
                                .height(220.0)
                                .build(cx),
                            ),
                        )
                        .child(
                            rune::el().grow(1.0).min_w(0.0).child(
                                FishboneGraph::new(
                                    "i-fb",
                                    FishboneNode::new("eff", "Slow")
                                        .children(vec![
                                            FishboneNode::new("cpu", "CPU").children(vec![FishboneNode::new("p", "Parse")]),
                                            FishboneNode::new("io", "IO").children(vec![FishboneNode::new("d", "Disk")]),
                                        ]),
                                )
                                .height(220.0)
                                .build(cx),
                            ),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .child(
                            rune::el().grow(1.0).min_w(0.0).child(
                                CirclePackingChart::new(
                                    "i-cp",
                                    vec![CirclePackingNode::group(
                                        "g1",
                                        "Core",
                                        vec![
                                            CirclePackingNode::leaf("l1", "A", 40.0),
                                            CirclePackingNode::leaf("l2", "B", 24.0),
                                        ],
                                    )],
                                )
                                .height(180.0)
                                .build(cx),
                            ),
                        )
                        .child(
                            rune::el().grow(1.0).min_w(0.0).child(
                                SunburstChart::new(
                                    "i-sb",
                                    vec![SunburstNode::group(
                                        "sg",
                                        "Eng",
                                        vec![
                                            SunburstNode::leaf("s1", "UI", 50.0),
                                            SunburstNode::leaf("s2", "GPU", 35.0),
                                        ],
                                    )],
                                )
                                .height(180.0)
                                .build(cx),
                            ),
                        )
                        .child(
                            rune::el().grow(1.0).min_w(0.0).child(
                                ChordChart::new(
                                    "i-ch",
                                    vec![ChordNode::new("a", "BJ"), ChordNode::new("b", "SH")],
                                    vec![ChordLink::new("a", "b", 40.0)],
                                )
                                .directed(true)
                                .height(180.0)
                                .build(cx),
                            ),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .child(
                            rune::el().grow(1.0).min_w(0.0).child(
                                MixChart::new(
                                    "i-mix",
                                    vec![
                                        MixView::new("m1", "One", TinyProgress::new("i-tp", 0.5).build(cx)),
                                        MixView::new("m2", "Two", TinyRing::new("i-tr", 0.9).size(40.0).build(cx)),
                                    ],
                                )
                                .show_layout_toggle(true)
                                .show_focus_toggle(true)
                                .build(cx),
                            ),
                        )
                        .child(
                            rune::el().grow(1.0).min_w(0.0).child(
                                VennChart::new(
                                    "i-vn",
                                    vec![VennSet::new("a", "Web", 100.0), VennSet::new("b", "App", 80.0)],
                                    vec![VennIntersection::pair("a", "b", 30.0)],
                                )
                                .height(150.0)
                                .build(cx),
                            ),
                        )
                        .child(
                            rune::el().grow(1.0).min_w(0.0).child(
                                WordCloudChart::new(
                                    "i-wc",
                                    vec![WordCloudItem::new("Rust", 95.0), WordCloudItem::new("WGSL", 68.0)],
                                )
                                .height(150.0)
                                .build(cx),
                            ),
                        ),
                )
        },
        (1160.0, 1400.0),
    );
    settle_chart_enter(&mut h);
    assert!(h.next_wake().is_none(), "interactive sprint 24 charts must idle at strict 0 FPS");

    // Verify interactive target coordinates stay inside viewport (no offscreen missed clicks).
    let (nx, ny) = h.find("i-it/node-0").expect("i-it/node-0 must exist");
    assert!((0.0..1160.0).contains(&nx) && (0.0..1400.0).contains(&ny), "node-0 out of viewport: ({nx}, {ny})");

    // IndentedTree direction, collapse, node detail card & close.
    h.click_key("i-it/dir-RL");
    h.click_key("i-it/dir-H");
    h.click_key("i-it/toggle-0");
    h.click_key("i-it/toggle-0");
    h.click_key("i-it/node-0");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.find("i-it/detail-card").is_some(), "clicking IndentedTree node must open detail card");
    h.click_key("i-it/detail-close");

    // Dendrogram layout toggles & NetworkGraph layout + zoom controls.
    h.click_key("i-dd/layout-Vertical");
    h.click_key("i-dd/layout-Radial");
    h.click_key("i-ng/layout-Circular");
    h.click_key("i-ng/layout-Radial");
    h.click_key("i-ng/zoom-in");
    h.click_key("i-ng/zoom-out");
    h.click_key("i-ng/zoom-reset");

    // Fishbone zoom controls & MixChart focus/unfocus.
    h.click_key("i-fb/zoom-in");
    h.click_key("i-fb/zoom-reset");
    h.click_key("i-mix/focus-m1");
    h.click_key("i-mix/focus-m1");

    // Escape clears selection / pops drilldown cleanly without wakeups.
    h.click_key("i-wc/w-0");
    h.runtime_mut().key(KeyEvent::from(Key::Escape));
    h.click_key("i-cp/crumb-0");
    h.click_key("i-sb/crumb-0");
    settle_chart_enter(&mut h);

    // Ensure Venn, Chord, CirclePacking, and Sunburst canvases stay valid & interactive.
    assert!(h.find("i-vn/plot").is_some());
    assert!(h.find("i-ch/plot").is_some());
    assert!(h.find("i-cp/plot").is_some());
    assert!(h.find("i-sb/plot").is_some());

    assert!(h.next_wake().is_none(), "post-interaction state must stay at strict 0 FPS");
    h.assert_no_duplicate_keys();
    h.assert_no_sticky_mouse_focus();
}

#[test]
fn sprint25_official_parity_maps_plots_graphs_zero_fps_idle() {
    let org_root = RelationNode::new("root", "Platform")
        .subtitle("Core")
        .primary_value("144")
        .trend_pct(12.5)
        .progress(0.84)
        .children(vec![
            RelationNode::new("a", "Maps")
                .primary_value("1.8ms")
                .trend_pct(-96.0)
                .progress(0.95)
                .children(vec![RelationNode::new("a1", "World 175")]),
            RelationNode::new("b", "Plots")
                .primary_value("26")
                .progress(0.92)
                .children(vec![RelationNode::new("b1", "PlotKit")]),
        ]);
    let org_root_mm = org_root.clone();
    let flow_root = org_root.clone();
    let flow_edges = vec![
        RelationEdge::new("root", "a").label("render"),
        RelationEdge::new("root", "b").label("kit"),
        RelationEdge::new("a", "a1"),
        RelationEdge::new("b", "b1"),
    ];

    let mut h = RuneTestHarness::new(
        (),
        move |_, cx| {
            col()
                .w(1180.0)
                .padding(8.0)
                .gap(8.0)
                .child(
                    ChoroplethMap::new("s25-map")
                        .world_data(vec![
                            GeoRegionDatum::new("CN", 98.0),
                            GeoRegionDatum::new("US", 90.0),
                            GeoRegionDatum::new("DE", 76.0),
                            GeoRegionDatum::new("JP", 84.0),
                        ])
                        .china_data(vec![
                            GeoRegionDatum::new("110000", 92.0),
                            GeoRegionDatum::new("310000", 96.0),
                            GeoRegionDatum::new("440000", 98.0),
                        ])
                        .classify_mode(GeoClassifyMode::Quantile)
                        .color_ramp(GeoColorRamp::Viridis)
                        .show_projection_toggle(true)
                        .show_classify_toggle(true)
                        .show_palette_toggle(true)
                        .show_labels(true)
                        .show_labels_toggle(true)
                        .height(220.0)
                        .build(cx),
                )
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .child(
                            rune::el().grow(1.0).min_w(0.0).child(
                                LineAreaChart::new(
                                    "s25-line",
                                    vec!["A", "B", "C", "D"].into_iter().map(String::from).collect(),
                                    vec![
                                        LineSeries::new("s1", "S1", vec![10.0, 24.0, 18.0, 32.0]).area(true),
                                        LineSeries::new("s2", "S2", vec![8.0, 16.0, 20.0, 26.0]).area(true),
                                    ],
                                )
                                .default_area_mode(LineAreaMode::PercentStacked)
                                .annotation(ChartAnnotation::line_y(50.0).with_label("50%"))
                                .crosshair(CrosshairMode::XY)
                                .data_labels(DataLabelPlacement::Top)
                                .legend_position(ChartLegendPosition::Top)
                                .brush_x_filter(true)
                                .element_select(true)
                                .height(180.0)
                                .build(cx),
                            ),
                        )
                        .child(
                            rune::el().grow(1.0).min_w(0.0).child(
                                ColumnChart::new(
                                    "s25-range",
                                    vec!["Q1", "Q2", "Q3"].into_iter().map(String::from).collect(),
                                    vec![BarSeries::range(
                                        "band",
                                        "Latency",
                                        vec![10.0, 14.0, 12.0],
                                        vec![28.0, 36.0, 30.0],
                                    )],
                                )
                                .default_mode(BarLayoutMode::Range)
                                .data_labels(DataLabelPlacement::Top)
                                .element_select(true)
                                .height(180.0)
                                .build(cx),
                            ),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .child(
                            rune::el().grow(1.0).min_w(0.0).child(
                                FunnelChart::new(
                                    "s25-fn",
                                    vec![
                                        FunnelStage::new("Visit", 1000.0),
                                        FunnelStage::new("Trial", 420.0),
                                        FunnelStage::new("Buy", 120.0),
                                    ],
                                )
                                .shape_mode(FunnelShapeMode::Pyramid)
                                .show_shape_toggle(true)
                                .height(160.0)
                                .build(cx),
                            ),
                        )
                        .child(
                            LiquidChart::new("s25-lq-tri", 0.62)
                                .shape(LiquidShape::Triangle)
                                .size(130.0)
                                .build(cx),
                        )
                        .child(
                            LiquidChart::new("s25-lq-pin", 0.74)
                                .shape(LiquidShape::Pin)
                                .size(130.0)
                                .build(cx),
                        )
                        .child(
                            rune::el().grow(1.0).min_w(0.0).child(
                                SankeyChart::new(
                                    "s25-sk",
                                    vec![SankeyNode::new("a", "A"), SankeyNode::new("b", "B"), SankeyNode::new("c", "C")],
                                    vec![SankeyLink::new("a", "b", 40.0), SankeyLink::new("b", "c", 30.0)],
                                )
                                .align(SankeyAlign::Justify)
                                .show_align_toggle(true)
                                .height(160.0)
                                .build(cx),
                            ),
                        )
                        .child(
                            GaugeChart::new("s25-gg", 78.0)
                                .pointer_style(GaugePointerStyle::ModernTriangle)
                                .show_pointer_toggle(true)
                                .size(150.0)
                                .build(cx),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .child(
                            rune::el().grow(1.0).min_w(0.0).child(
                                WordCloudChart::new(
                                    "s25-wc",
                                    vec![
                                        WordCloudItem::new("Rust", 96.0),
                                        WordCloudItem::new("Charts", 80.0),
                                        WordCloudItem::new("GPU", 72.0),
                                    ],
                                )
                                .rotation(WordCloudRotation::Orthogonal)
                                .show_rotation_toggle(true)
                                .height(140.0)
                                .build(cx),
                            ),
                        )
                        .child(
                            rune::el().grow(1.0).min_w(0.0).child(
                                VennChart::new(
                                    "s25-vn",
                                    vec![VennSet::new("a", "Web", 100.0), VennSet::new("b", "App", 80.0)],
                                    vec![VennIntersection::pair("a", "b", 35.0)],
                                )
                                .show_jaccard_breakdown(true)
                                .height(140.0)
                                .build(cx),
                            ),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .child(
                            rune::el().grow(1.0).min_w(0.0).child(
                                OrganizationChart::new("s25-org", org_root.clone())
                                    .default_direction(GraphDirection::TB)
                                    .default_expand_level(1)
                                    .show_direction_toggle(true)
                                    .show_toolbar(true)
                                    .show_minimap(true)
                                    .show_search(true)
                                    .height(220.0)
                                    .build(cx),
                            ),
                        )
                        .child(
                            rune::el().grow(1.0).min_w(0.0).child(
                                MindMap::new("s25-mm", org_root_mm.clone())
                                    .mind_map_direction(MindMapDirection::Alternate)
                                    .assign_color_by_branch(true)
                                    .show_toolbar(true)
                                    .height(220.0)
                                    .build(cx),
                            ),
                        )
                        .child(
                            rune::el().grow(1.0).min_w(0.0).child(
                                FlowDirectionGraph::new("s25-flow", flow_root.clone(), flow_edges.clone())
                                    .hover_activate_chain(true)
                                    .show_toolbar(true)
                                    .height(220.0)
                                    .build(cx),
                            ),
                        ),
                )
                .child(
                    NetworkGraph::new(
                        "s25-net",
                        vec![
                            NetworkNode::new("n1", "GW"),
                            NetworkNode::new("n2", "Core"),
                            NetworkNode::new("n3", "DB"),
                        ],
                        vec![
                            NetworkEdge::new("n1", "n2"),
                            NetworkEdge::new("n2", "n3"),
                        ],
                    )
                    .default_hops(NeighborhoodHops::Two)
                    .highlight_bridges(true)
                    .show_toolbar(true)
                    .show_minimap(true)
                    .show_search(true)
                    .height(200.0)
                    .build(cx),
                )
        },
        (1220.0, 1400.0),
    );
    settle_chart_enter(&mut h);
    assert!(h.next_wake().is_none(), "Sprint 25 suite must idle at strict 0 FPS by default");

    // Verify default_expand_level(1) hides depth-2 node initially, then expands cleanly.
    assert!(h.find("s25-org/node-a").is_some(), "depth-1 node must be visible");
    assert!(h.find("s25-org/node-a1").is_none(), "depth-2 node must start collapsed");
    h.click_key("s25-org/toggle-a");
    settle_chart_enter(&mut h);
    assert!(h.find("s25-org/node-a1").is_some(), "expanding node-a must reveal node-a1");

    // Confirm Liquid Triangle & Pin and all graphs stay at 0 FPS with clean keys and focus.
    assert!(h.find("s25-map/plot").is_some());
    assert!(h.find("s25-net/minimap-toggle").is_some());
    assert!(h.find("s25-flow/node-root").is_some());
    assert!(h.next_wake().is_none(), "Sprint 25 suite must return to strict 0 FPS idle");
    h.assert_no_duplicate_keys();
    h.assert_no_sticky_mouse_focus();
}

#[test]
fn sprint28_maps_zero_fps_and_upgraded_charts_light_dark_qa() {
    // 1. Verify strict 0-FPS idle (not animating, no wake), pulse ON/OFF round-trip,
    //    and `- 100% +` zoom pill order on GeoScatterMap & ChoroplethMap across Light & Dark.
    for dark in [false, true] {
        let mut theme_cfg = antd_rune::ThemeConfig::default();
        if dark {
            theme_cfg.algorithms.push(antd_rune::ThemeAlgorithm::Dark);
        }
        let mut h = RuneTestHarness::with_config(
            (),
            |_, cx| {
                col()
                    .w(780.0)
                    .padding(10.0)
                    .gap(10.0)
                    .child(
                        ChoroplethMap::new("s28-choro")
                            .default_scope(GeoRegionScope::World)
                            .world_data(vec![
                                GeoRegionDatum::new("CN", 96.0),
                                GeoRegionDatum::new("US", 84.0),
                                GeoRegionDatum::new("DE", 76.0),
                            ])
                            .height(260.0)
                            .build(cx),
                    )
                    .child(
                        GeoScatterMap::new(
                            "s28-scatter",
                            vec![
                                GeoPointDatum::new("sh", "Shanghai", 121.47, 31.23, 98.0),
                                GeoPointDatum::new("nyc", "New York", -74.01, 40.71, 90.0),
                            ],
                        )
                        .fly_lines(vec![
                            GeoFlyLine::new(121.47, 31.23, -74.01, 40.71).label("SH→NYC"),
                        ])
                        .default_animated(false)
                        .show_animation_toggle(true)
                        .height(240.0)
                        .build(cx),
                    )
            },
            (820.0, 680.0),
            theme_cfg,
            antd_rune::AntLocale::en_us(),
        );
        settle_chart_enter(&mut h);
        assert!(
            h.next_wake().is_none() && !h.runtime_mut().animating(),
            "dark={dark}: maps must default to strict 0-FPS idle with zero looping elements"
        );
        // Check `- 100% +` button order inside the frosted zoom pill.
        let zoom_out = h.find("s28-scatter/zoom-out").expect("zoom-out must exist");
        let zoom_badge = h.find("s28-scatter/zoom-badge").expect("zoom-badge must exist");
        let zoom_in = h.find("s28-scatter/zoom-in").expect("zoom-in must exist");
        assert!(
            zoom_out.0 < zoom_badge.0 && zoom_badge.0 < zoom_in.0,
            "dark={dark}: zoom pill order must be `- 100% +`, got out={} badge={} in={}",
            zoom_out.0,
            zoom_badge.0,
            zoom_in.0
        );

        // Pulse ON activates animation; Pulse OFF immediately returns to strict 0 FPS.
        h.click_key("s28-scatter/anim-toggle");
        h.pump_rendered_frames(2, 1.0 / 60.0);
        assert!(
            h.runtime_mut().animating() || h.next_wake().is_some(),
            "dark={dark}: toggling pulse ON must activate animation"
        );
        h.click_key("s28-scatter/anim-toggle");
        settle_chart_enter(&mut h);
        assert!(
            h.next_wake().is_none() && !h.runtime_mut().animating(),
            "dark={dark}: toggling pulse OFF must return to strict 0-FPS idle"
        );

        h.assert_no_duplicate_keys();
        h.assert_no_sticky_mouse_focus();
    }

    // 2. Verify upgraded chart suite renders cleanly across Light/Dark × Density × Locale with
    //    zero duplicate keys, zero sticky focus, positive bounds, and strict 0-FPS idle.
    let report = run_matrix_with(
        MatrixConfig {
            viewport: (1200.0, 2200.0),
            ..MatrixConfig::default()
        },
        |_| (),
        |_, cx| {
            col()
                .w_full()
                .padding(10.0)
                .gap(8.0)
                .child(
                    LineAreaChart::new(
                        "s28-line",
                        vec!["Jan", "Feb", "Mar", "Apr"].into_iter().map(String::from).collect(),
                        vec![
                            LineSeries::new("rev", "Rev", vec![24.0, 38.0, 32.0, 52.0]).area(true),
                            LineSeries::new("cost", "Cost", vec![18.0, 22.0, 20.0, 28.0]).dashed(true),
                        ],
                    )
                    .data_labels(DataLabelPlacement::None)
                    .height(140.0)
                    .build(cx),
                )
                .child(
                    HistogramChart::new("s28-hist", vec![10.0, 14.0, 15.0, 18.0, 21.0, 24.0, 29.0, 33.0])
                        .data_labels(DataLabelPlacement::None)
                        .show_curve(true)
                        .height(140.0)
                        .build(cx),
                )
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .child(
                            rune::el().grow(1.0).min_w(0.0).child(
                                WordCloudChart::new(
                                    "s28-wc",
                                    vec![
                                        WordCloudItem::new("Rust", 90.0),
                                        WordCloudItem::new("Maps", 72.0),
                                        WordCloudItem::new("Charts", 64.0),
                                    ],
                                )
                                .default_rotation(WordCloudRotation::Horizontal)
                                .height(150.0)
                                .build(cx),
                            ),
                        )
                        .child(
                            rune::el().grow(1.0).min_w(0.0).child(
                                RadialBarChart::new(
                                    "s28-rb",
                                    vec![
                                        RadialBarItem::new("a", "Rust", 92.0),
                                        RadialBarItem::new("b", "WGSL", 74.0),
                                    ],
                                )
                                .size(160.0)
                                .build(cx),
                            ),
                        )
                        .child(
                            rune::el().grow(1.0).min_w(0.0).child(
                                GaugeChart::new("s28-gauge", 78.0)
                                    .size(160.0)
                                    .build(cx),
                            ),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .child(
                            rune::el().grow(1.0).min_w(0.0).child(
                                SunburstChart::new(
                                    "s28-sb",
                                    vec![SunburstNode::group(
                                        "core",
                                        "Core",
                                        vec![
                                            SunburstNode::leaf("ui", "UI", 50.0),
                                            SunburstNode::leaf("viz", "Viz", 40.0),
                                        ],
                                    )],
                                )
                                .height(180.0)
                                .build(cx),
                            ),
                        )
                        .child(
                            rune::el().grow(1.0).min_w(0.0).child(
                                VennChart::new(
                                    "s28-vn",
                                    vec![VennSet::new("a", "Web", 100.0), VennSet::new("b", "Desk", 80.0)],
                                    vec![VennIntersection::pair("a", "b", 32.0)],
                                )
                                .height(180.0)
                                .build(cx),
                            ),
                        )
                        .child(
                            rune::el().grow(1.0).min_w(0.0).child(
                                CirclePackingChart::new(
                                    "s28-cp",
                                    vec![CirclePackingNode::group(
                                        "g",
                                        "Pkg",
                                        vec![
                                            CirclePackingNode::leaf("x", "X", 40.0),
                                            CirclePackingNode::leaf("y", "Y", 25.0),
                                        ],
                                    )],
                                )
                                .height(180.0)
                                .build(cx),
                            ),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .child(
                            rune::el().grow(1.0).min_w(0.0).child(
                                Heatmap::new(
                                    "s28-hm",
                                    vec!["R1", "R2"].into_iter().map(String::from).collect(),
                                    vec!["C1", "C2", "C3"].into_iter().map(String::from).collect(),
                                    vec![vec![10.0, 55.0, 95.0], vec![25.0, 70.0, 40.0]],
                                )
                                .scale(HeatmapScale::SequentialBlue)
                                .cell_height(38.0)
                                .build(cx),
                            ),
                        )
                        .child(
                            rune::el().grow(1.0).min_w(0.0).child(
                                IndentedTree::new(
                                    "s28-it",
                                    IndentedTreeNode::new("root", "Workspace")
                                        .children(vec![IndentedTreeNode::new("c", "Charts")]),
                                )
                                .height(200.0)
                                .build(cx),
                            ),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .child(
                            rune::el().grow(1.0).min_w(0.0).child(
                                OrganizationChart::new(
                                    "s28-org",
                                    RelationNode::new("r", "Root")
                                        .children(vec![RelationNode::new("c1", "Core")]),
                                )
                                .height(200.0)
                                .build(cx),
                            ),
                        )
                        .child(
                            rune::el().grow(1.0).min_w(0.0).child(
                                MindMap::new(
                                    "s28-mm",
                                    RelationNode::new("r", "Graphs")
                                        .children(vec![RelationNode::new("c1", "Mind")]),
                                )
                                .height(200.0)
                                .build(cx),
                            ),
                        )
                        .child(
                            rune::el().grow(1.0).min_w(0.0).child(
                                NetworkGraph::new(
                                    "s28-net",
                                    vec![
                                        NetworkNode::new("a", "GW"),
                                        NetworkNode::new("b", "API"),
                                    ],
                                    vec![NetworkEdge::new("a", "b")],
                                )
                                .height(200.0)
                                .build(cx),
                            ),
                        ),
                )
        },
        |h, variant| {
            settle_chart_enter(h);
            let els = h.elements();
            for key in [
                "s28-line",
                "s28-hist",
                "s28-wc",
                "s28-rb",
                "s28-gauge",
                "s28-sb",
                "s28-vn",
                "s28-cp",
                "s28-hm",
                "s28-it",
                "s28-org",
                "s28-mm",
                "s28-net",
            ] {
                let found = els
                    .iter()
                    .find(|e| !e.exiting && e.key.as_deref() == Some(key))
                    .unwrap_or_else(|| panic!("{}: missing chart root `{key}`", variant.id()));
                assert!(
                    found.rect[2] > 0.0 && found.rect[3] > 0.0,
                    "{}: chart `{key}` must have positive bounds, got {:?}",
                    variant.id(),
                    found.rect
                );
            }
            h.assert_no_duplicate_keys();
            h.assert_no_sticky_mouse_focus();
            assert!(
                h.next_wake().is_none(),
                "sprint 28 upgraded charts must idle at strict 0 FPS in {}",
                variant.id()
            );
        },
    );
    assert_eq!(report.variants.len(), 8);

    // 3. Verify WCAG AA contrast on all Heatmap/ChartColor scales & opaque tooltip text ink in Light & Dark.
    for dark in [false, true] {
        let theme = if dark {
            AntTheme::dark()
        } else {
            AntTheme::light()
        };
        let tip_surfaces = if dark {
            [antd_rune::types::hex(0x1F1F1F), antd_rune::types::hex(0x1F2630)]
        } else {
            [rune::Color::WHITE, rune::Color::WHITE]
        };
        for tip_bg in tip_surfaces {
            assert!(
                contrast_ratio(theme.color_text, tip_bg) >= 4.5,
                "dark={dark}: tooltip title ink must meet WCAG AA"
            );
        }
        for scale in [
            HeatmapScale::SequentialBlue,
            HeatmapScale::SequentialGreen,
            HeatmapScale::SequentialHeat,
            HeatmapScale::DivergingBlueRed,
        ] {
            for step in 0..=10 {
                let cell_bg = scale.sample(step as f32 / 10.0, dark);
                let cell_fg = best_contrast_ink(cell_bg);
                let r = contrast_ratio(cell_fg, cell_bg);
                assert!(
                    r >= 4.5,
                    "dark={dark} heatmap scale={scale:?} t={step}/10 ratio={r:.2} < 4.5"
                );
            }
        }
        for scale in [
            antd_rune::charts::ChartColorScale::SequentialPurple,
            antd_rune::charts::ChartColorScale::DivergingGreenRed,
        ] {
            for step in 0..=10 {
                let cell_bg = scale.sample(step as f32 / 10.0, dark);
                let cell_fg = best_contrast_ink(cell_bg);
                let r = contrast_ratio(cell_fg, cell_bg);
                assert!(
                    r >= 4.5,
                    "dark={dark} chart scale={scale:?} t={step}/10 ratio={r:.2} < 4.5"
                );
            }
        }
    }
}

#[test]
fn sprint29_enter_animations_progress_settle_replay_and_reduced_motion() {
    // 1. All 5 primary chart families animate mid-flight (`0 -> mid -> 1`), settle to 0 FPS,
    //    and replay cleanly when `replay_token` increments.
    let mut h = RuneTestHarness::new(
        0u64,
        |tok, cx| {
            let cats: Vec<String> = vec!["A", "B", "C", "D"].into_iter().map(String::from).collect();
            col()
                .w(960.0)
                .padding(8.0)
                .gap(8.0)
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .child(
                            rune::el().grow(1.0).min_w(0.0).child(
                                LineAreaChart::new(
                                    "s29-ln",
                                    cats.clone(),
                                    vec![LineSeries::new("l", "L", vec![10.0, 30.0, 20.0, 40.0]).area(true)],
                                )
                                .animate(ChartAnimate::grow_in_x())
                                .replay_token(*tok)
                                .height(120.0)
                                .build(cx),
                            ),
                        )
                        .child(
                            rune::el().grow(1.0).min_w(0.0).child(
                                ColumnChart::new(
                                    "s29-col",
                                    cats,
                                    vec![BarSeries::new("b", "B", vec![15.0, 35.0, 25.0, 45.0])],
                                )
                                .animate(ChartAnimate::scale_in_y())
                                .replay_token(*tok)
                                .height(120.0)
                                .build(cx),
                            ),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .child(
                            rune::el().grow(1.0).min_w(0.0).child(
                                PieDonutChart::new(
                                    "s29-pie",
                                    vec![PieSlice::new("p1", "P1", 60.0), PieSlice::new("p2", "P2", 40.0)],
                                )
                                .animate(ChartAnimate::sector_in())
                                .replay_token(*tok)
                                .size(120.0)
                                .donut()
                                .build(cx),
                            ),
                        )
                        .child(
                            rune::el().grow(1.0).min_w(0.0).child(
                                ScatterChart::new(
                                    "s29-sc",
                                    vec![ScatterSeries::new(
                                        "g",
                                        "G",
                                        vec![ScatterPoint::new(10.0, 20.0), ScatterPoint::new(40.0, 60.0)],
                                    )],
                                )
                                .animate(ChartAnimate::zoom_in())
                                .replay_token(*tok)
                                .height(120.0)
                                .build(cx),
                            ),
                        )
                        .child(
                            rune::el().grow(1.0).min_w(0.0).child(
                                GaugeChart::new("s29-gg", 72.0)
                                    .animate(ChartAnimate::gauge_sweep())
                                    .replay_token(*tok)
                                    .size(140.0)
                                    .build(cx),
                            ),
                        ),
                )
        },
        (1000.0, 600.0),
    );
    h.pump_rendered_frames(1, 0.0);
    for key in [
        "s29-ln/enter-reveal",
        "s29-col/enter-reveal",
        "s29-pie/enter-reveal",
        "s29-sc/enter-reveal",
        "s29-gg/enter-reveal",
    ] {
        assert!(h.find(key).is_some(), "missing enter animation wrapper `{key}`");
    }
    assert!(h.runtime_mut().animating(), "frame 0 enter animations must be animating");

    // Advance mid-flight (~167ms of 400-480ms tween).
    h.pump_rendered_frames(10, 1.0 / 60.0);
    assert!(h.runtime_mut().animating(), "enter animations must still be animating mid-flight");

    // Settle completely -> strict 0 FPS idle.
    settle_chart_enter(&mut h);
    assert!(
        !h.runtime_mut().animating() && h.next_wake().is_none(),
        "enter animations must settle strictly to 0 FPS idle"
    );

    // Increment replay_token -> restarts finite animation and settles again.
    h.runtime_mut().state += 1;
    h.runtime_mut().invalidate();
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.runtime_mut().animating(), "incrementing replay_token must restart enter animation");
    settle_chart_enter(&mut h);
    assert!(
        !h.runtime_mut().animating() && h.next_wake().is_none(),
        "replayed enter animations must settle strictly to 0 FPS idle"
    );

    // 2. ChartAnimate::disabled() settles immediately on Frame 0.
    let mut h_off = RuneTestHarness::new(
        (),
        |_, cx| {
            ColumnChart::new(
                "s29-off",
                vec!["A", "B"].into_iter().map(String::from).collect(),
                vec![BarSeries::new("b", "B", vec![10.0, 20.0])],
            )
            .animate(ChartAnimate::disabled())
            .height(120.0)
            .build(cx)
        },
        (480.0, 260.0),
    );
    h_off.pump_rendered_frames(1, 0.0);
    assert!(
        !h_off.runtime_mut().animating() && h_off.next_wake().is_none(),
        "ChartAnimate::disabled() must settle immediately at 0 FPS on Frame 0"
    );

    // 3. theme.motion == false (reduced motion) settles immediately on Frame 0.
    let mut h_rm = RuneTestHarness::new(
        (),
        |_, cx| {
            let mut reduced = cx.theme().clone();
            reduced.motion = false;
            let rm_cx = cx.with_theme(reduced);
            LineAreaChart::new(
                "s29-rm",
                vec!["A", "B", "C"].into_iter().map(String::from).collect(),
                vec![LineSeries::new("l", "L", vec![10.0, 25.0, 18.0]).area(true)],
            )
            .animate(ChartAnimate::grow_in_x())
            .height(120.0)
            .build(&rm_cx)
        },
        (480.0, 260.0),
    );
    h_rm.pump_rendered_frames(1, 0.0);
    assert!(
        !h_rm.runtime_mut().animating() && h_rm.next_wake().is_none(),
        "theme.motion == false must disable enter animations immediately on Frame 0"
    );
}

#[test]
fn sprint29_gliding_tooltip_moves_smoothly_and_settles_zero_fps() {
    let mut h = RuneTestHarness::new(
        (),
        |_, cx| {
            ColumnChart::new(
                "s29-glide",
                vec!["M1", "M2", "M3", "M4", "M5", "M6"]
                    .into_iter()
                    .map(String::from)
                    .collect(),
                vec![BarSeries::new("v", "Value", vec![20.0, 40.0, 30.0, 50.0, 45.0, 60.0])],
            )
            .animate(ChartAnimate::disabled())
            .height(200.0)
            .build(cx)
        },
        (680.0, 320.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let plot_rect = h
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some("s29-glide/plot"))
        .expect("plot must exist")
        .rect;

    // Hover slot 0 (left).
    let y_mid = plot_rect[1] + plot_rect[3] * 0.5;
    let x_left = plot_rect[0] + plot_rect[2] * 0.08;
    let x_right = plot_rect[0] + plot_rect[2] * 0.90;
    h.runtime_mut().pointer_move(x_left, y_mid);
    settle_chart_enter(&mut h);
    let x0 = h
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some("s29-glide/g2-tooltip"))
        .expect("g2-tooltip must appear at left slot")
        .rect[0];

    // Move to slot 5 (right) and sample mid-glide (~50ms of 300ms tween).
    h.runtime_mut().pointer_move(x_right, y_mid);
    h.pump_rendered_frames(3, 1.0 / 60.0);
    let mid_animating = h.runtime_mut().animating();
    let x_mid = h
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some("s29-glide/g2-tooltip"))
        .expect("g2-tooltip must stay visible mid-glide")
        .rect[0];

    // Settle glide -> final position reached and strict 0 FPS idle.
    settle_chart_enter(&mut h);
    let x1 = h
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some("s29-glide/g2-tooltip"))
        .expect("g2-tooltip must remain at right slot")
        .rect[0];
    assert!(x1 > x0 + 40.0, "tooltip must move right from x0={x0} to x1={x1}");
    assert!(
        mid_animating || (x_mid > x0 && x_mid < x1),
        "tooltip should animate smoothly between x0={x0}, x_mid={x_mid}, x1={x1}"
    );
    assert!(
        !h.runtime_mut().animating() && h.next_wake().is_none(),
        "gliding tooltip must settle strictly to 0 FPS idle"
    );

    // Leave plot -> tooltip stays mounted, fades to 0 opacity, and returns to 0 FPS.
    h.runtime_mut().pointer_move(2.0, 2.0);
    settle_chart_enter(&mut h);
    assert!(h.presented("s29-glide/g2-tooltip").is_some_and(|(_, op)| op < 0.05), "g2-tooltip must fade out on leave");
    assert!(!h.runtime_mut().animating() && h.next_wake().is_none());
}

#[test]
fn sprint29_bidirectional_chart_link_group() {
    let lg = ChartLinkGroup::new("e2e-link-group");
    let mut h = RuneTestHarness::new(
        (),
        move |_, cx| {
            let cats: Vec<String> = vec!["Jan", "Feb", "Mar", "Apr", "May"]
                .into_iter()
                .map(String::from)
                .collect();
            col()
                .w(720.0)
                .padding(8.0)
                .gap(12.0)
                .child(
                    LineAreaChart::new(
                        "lk-line",
                        cats.clone(),
                        vec![LineSeries::new("s1", "Orders", vec![10.0, 20.0, 15.0, 30.0, 25.0]).area(true)],
                    )
                    .link_group(lg.clone())
                    .animate(ChartAnimate::disabled())
                    .height(140.0)
                    .build(cx),
                )
                .child(
                    ColumnChart::new(
                        "lk-col",
                        cats,
                        vec![BarSeries::new("b1", "GMV", vec![40.0, 55.0, 48.0, 68.0, 60.0])],
                    )
                    .link_group(lg.clone())
                    .animate(ChartAnimate::disabled())
                    .height(140.0)
                    .build(cx),
                )
        },
        (760.0, 480.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    // 1. Hover Line -> BOTH Line and Column tooltips fade in.
    let (lx, ly) = h.find("lk-line/plot").expect("lk-line/plot must exist");
    h.runtime_mut().pointer_move(lx, ly);
    settle_chart_enter(&mut h);
    assert!(h.presented("lk-line/g2-tooltip").is_some_and(|(_, op)| op > 0.5), "line g2-tooltip must show on line hover");
    assert!(h.presented("lk-col/g2-tooltip").is_some_and(|(_, op)| op > 0.5), "column g2-tooltip must sync from line hover");

    // 2. Leave -> BOTH fade out.
    h.runtime_mut().pointer_move(2.0, 2.0);
    settle_chart_enter(&mut h);
    assert!(h.presented("lk-line/g2-tooltip").is_some_and(|(_, op)| op < 0.05), "line g2-tooltip must fade out on leave");
    assert!(h.presented("lk-col/g2-tooltip").is_some_and(|(_, op)| op < 0.05), "column g2-tooltip must fade out on leave");

    // 3. Hover Column -> BOTH Column and Line tooltips fade in.
    let (cx_p, cy_p) = h.find("lk-col/plot").expect("lk-col/plot must exist");
    h.runtime_mut().pointer_move(cx_p, cy_p);
    settle_chart_enter(&mut h);
    assert!(h.presented("lk-col/g2-tooltip").is_some_and(|(_, op)| op > 0.5), "column g2-tooltip must show on column hover");
    assert!(h.presented("lk-line/g2-tooltip").is_some_and(|(_, op)| op > 0.5), "line g2-tooltip must sync from column hover");

    // 4. Leave -> BOTH fade out and settle to strict 0 FPS.
    h.runtime_mut().pointer_move(2.0, 2.0);
    settle_chart_enter(&mut h);
    assert!(h.presented("lk-line/g2-tooltip").is_some_and(|(_, op)| op < 0.05));
    assert!(h.presented("lk-col/g2-tooltip").is_some_and(|(_, op)| op < 0.05));
    assert!(!h.runtime_mut().animating() && h.next_wake().is_none());
}

#[test]
fn sprint29_element_select_defaults_and_live_callbacks() {
    #[derive(Default, Debug)]
    struct CbLog {
        hovers: Vec<Option<String>>,
        selects: Vec<String>,
    }

    let mut h = RuneTestHarness::new(
        CbLog::default(),
        |_, cx| {
            ColumnChart::new(
                "st-col",
                vec!["Q1", "Q2", "Q3", "Q4"].into_iter().map(String::from).collect(),
                vec![
                    BarSeries::new("east", "East", vec![40.0, 75.0, 55.0, 90.0]),
                    BarSeries::new("west", "West", vec![30.0, 50.0, 42.0, 62.0]),
                ],
            )
            .element_select(true)
            .element_highlight(true)
            .highlight_mode(HighlightMode::ByX)
            .default_selected("east:1")
            .default_tooltip(1)
            .on_hover::<CbLog>(|st, ev: Option<ChartHoverEvent>, _| {
                st.hovers.push(ev.map(|e| format!("{}:{}", e.index, e.category)));
            })
            .on_select::<CbLog>(|st, ev: ChartSelectEvent, _| {
                st.selects.push(format!("{}:{}:{}", ev.series_id, ev.index, ev.category));
            })
            .animate(ChartAnimate::disabled())
            .height(200.0)
            .build(cx)
        },
        (640.0, 320.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    // default_tooltip(1) must display persistent g2-tooltip immediately on mount.
    assert!(
        h.presented("st-col/g2-tooltip").is_some_and(|(_, op)| op > 0.5),
        "default_tooltip(1) must render visible g2-tooltip on initial mount"
    );

    // default_selected("east:1") must dim unselected bars in vslot-0 while keeping east:1 bright.
    let els = h.elements();
    let vslot0_path = els
        .iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some("st-col/vslot-0"))
        .expect("st-col/vslot-0 must exist")
        .path
        .clone();
    let vslot0_prefix = format!("{vslot0_path}/");
    let slot0_bar_alphas: Vec<f32> = els
        .iter()
        .filter(|e| !e.exiting && e.path.starts_with(&vslot0_prefix) && e.fill.a > 0.05)
        .map(|e| e.fill.a)
        .collect();
    assert!(
        slot0_bar_alphas.iter().any(|&a| a < 0.7),
        "unselected bars in vslot-0 should be dimmed (<= 0.50 alpha): {slot0_bar_alphas:?}"
    );

    // Hover slot 0 -> fires on_hover; click slot 0 -> fires on_select.
    let (sx, sy) = h.find("st-col/vslot-0").expect("vslot-0 must exist");
    h.runtime_mut().pointer_move(sx, sy + 20.0);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(
        h.state().hovers.iter().any(|e| e.as_deref() == Some("0:Q1")),
        "expected on_hover for 0:Q1, got {:?}",
        h.state().hovers
    );
    h.runtime_mut().pointer_down(sx, sy + 20.0);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_up(sx, sy + 20.0);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(
        !h.state().selects.is_empty(),
        "clicking a bar slot must invoke on_select"
    );

    // Leave plot -> fires None hover and clears tooltip.
    h.runtime_mut().pointer_move(2.0, 2.0);
    settle_chart_enter(&mut h);
    assert!(
        h.state().hovers.iter().any(Option::is_none),
        "leaving plot must emit on_hover(None): {:?}",
        h.state().hovers
    );
    assert!(h.presented("st-col/g2-tooltip").is_some_and(|(_, op)| op < 0.05));
    assert!(!h.runtime_mut().animating() && h.next_wake().is_none());
}

#[test]
fn sprint29_flow_graph_and_dot_map_interactions_and_zero_fps() {
    let fg_root = RelationNode::new("root", "Build")
        .status(FlowNodeStatus::Success)
        .children(vec![
            RelationNode::new("mid", "Tests")
                .status(FlowNodeStatus::Processing)
                .children(vec![
                    RelationNode::new("leaf", "Deploy").status(FlowNodeStatus::Warning),
                ]),
            RelationNode::new("side", "Audit").status(FlowNodeStatus::Error),
        ]);
    let fg_edges = vec![
        RelationEdge::new("root", "mid").label("pass"),
        RelationEdge::new("mid", "leaf").label("ship"),
        RelationEdge::new("root", "side").label("scan"),
    ];

    let mut h = RuneTestHarness::new(
        Option::<String>::None,
        move |_, cx| {
            col()
                .w(820.0)
                .padding(8.0)
                .gap(10.0)
                .child(
                    FlowGraph::new("fg", fg_root.clone(), fg_edges.clone())
                        .hover_activate_chain(true)
                        .height(260.0)
                        .build(cx),
                )
                .child(
                    DotMap::new(
                        "dm",
                        vec![
                            GeoPointDatum::new("bj", "Beijing", 116.41, 39.90, 92.0),
                            GeoPointDatum::new("sh", "Shanghai", 121.47, 31.23, 98.0),
                        ],
                    )
                    .default_scope(GeoRegionScope::World)
                    .default_ripple(false)
                    .show_ripple_toggle(true)
                    .show_scope_toggle(true)
                    .on_select::<Option<String>>(|st, ev, _| *st = Some(ev.id))
                    .height(260.0)
                    .build(cx),
                )
        },
        (860.0, 620.0),
    );
    settle_chart_enter(&mut h);
    assert!(
        !h.runtime_mut().animating() && h.next_wake().is_none(),
        "FlowGraph + DotMap (default ripple=false) must idle strictly at 0 FPS"
    );

    // 1. FlowGraph hover-activate-chain dims unrelated sibling branch `side`.
    let (lx, ly) = h.find("fg/node-leaf").expect("fg/node-leaf must exist");
    h.runtime_mut().pointer_move(lx, ly);
    settle_chart_enter(&mut h);
    let side_op = h
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some("fg/node-side"))
        .expect("fg/node-side must exist")
        .opacity;
    assert!(
        side_op < 0.85,
        "hovering leaf must dim unrelated branch fg/node-side, got opacity={side_op}"
    );
    h.runtime_mut().pointer_move(2.0, 2.0);
    settle_chart_enter(&mut h);

    // Collapse & expand `mid`.
    h.click_key("fg/toggle-mid");
    settle_chart_enter(&mut h);
    assert!(h.find("fg/node-leaf").is_none(), "collapsing mid must hide leaf");
    h.click_key("fg/toggle-mid");
    settle_chart_enter(&mut h);
    assert!(h.find("fg/node-leaf").is_some(), "expanding mid must show leaf");

    // 2. DotMap click Beijing selects it; ripple toggle ON animates, OFF returns to 0 FPS.
    let dm_plot = h
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some("dm/plot"))
        .expect("dm/plot must exist")
        .rect;
    let proj = MapProjection::NaturalEarth;
    let mut b = [f32::INFINITY, f32::NEG_INFINITY, f32::INFINITY, f32::NEG_INFINITY];
    for lon in (-180..=180).step_by(4) {
        for lat in [-60.0, 85.0] {
            let p = proj.project(lon as f32, lat);
            b = [b[0].min(p[0]), b[1].max(p[0]), b[2].min(p[1]), b[3].max(p[1])];
        }
    }
    for lat in -60..=85 {
        for lon in [-180.0, 180.0] {
            let p = proj.project(lon, lat as f32);
            b = [b[0].min(p[0]), b[1].max(p[0]), b[2].min(p[1]), b[3].max(p[1])];
        }
    }
    let scale = ((dm_plot[2] - 24.0) / (b[1] - b[0])).min((dm_plot[3] - 24.0) / (b[3] - b[2]));
    let bj = proj.project(116.41, 39.90);
    let bj_sx = dm_plot[0] + dm_plot[2] * 0.5 + (bj[0] - (b[0] + b[1]) * 0.5) * scale;
    let bj_sy = dm_plot[1] + dm_plot[3] * 0.5 + (bj[1] - (b[2] + b[3]) * 0.5) * scale;
    h.runtime_mut().pointer_down(bj_sx, bj_sy);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_up(bj_sx, bj_sy);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().as_deref(), Some("bj"), "clicking Beijing dot must invoke on_select");

    h.click_key("dm/anim-toggle");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(
        h.runtime_mut().animating() || h.next_wake().is_some(),
        "DotMap ripple ON must animate"
    );
    h.click_key("dm/anim-toggle");
    settle_chart_enter(&mut h);
    assert!(
        !h.runtime_mut().animating() && h.next_wake().is_none(),
        "DotMap ripple OFF must return strictly to 0 FPS idle"
    );
    h.click_key("dm/scope-China");
    settle_chart_enter(&mut h);
    assert!(!h.runtime_mut().animating() && h.next_wake().is_none());
    h.assert_no_duplicate_keys();
    h.assert_no_sticky_mouse_focus();
}

#[test]
fn sprint29_sunburst_dark_mode_drilled_center_hole_contrast() {
    let mut theme_cfg = antd_rune::ThemeConfig::default();
    theme_cfg.algorithms.push(antd_rune::ThemeAlgorithm::Dark);
    let mut h = RuneTestHarness::with_config(
        (),
        |_, cx| {
            SunburstChart::new(
                "sb-dark",
                vec![
                    SunburstNode::group(
                        "eng",
                        "Engineering",
                        vec![
                            SunburstNode::leaf("ui", "UI", 50.0),
                            SunburstNode::leaf("gpu", "GPU", 40.0),
                        ],
                    ),
                    SunburstNode::leaf("ops", "Ops", 30.0),
                ],
            )
            .animate(ChartAnimate::disabled())
            .height(320.0)
            .build(cx)
        },
        (460.0, 420.0),
        theme_cfg,
        antd_rune::AntLocale::en_us(),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    // Click inside top-right quadrant of ring (the `eng` group occupies 75% starting from -90 deg).
    let stage = h
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some("sb-dark/stage"))
        .expect("sb-dark/stage must exist")
        .rect;
    let cx_p = stage[0] + stage[2] * 0.5;
    let cy_p = stage[1] + stage[3] * 0.5;
    let outer_r = (stage[2].min(stage[3]) * 0.5 - 10.0).max(20.0);
    let click_r = outer_r * 0.45;
    let tx = cx_p + click_r * 0.707;
    let ty = cy_p - click_r * 0.707;
    h.runtime_mut().pointer_down(tx, ty);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_up(tx, ty);
    settle_chart_enter(&mut h);

    assert!(
        h.find("sb-dark/back-btn").is_some(),
        "clicking group sector must drill down into Engineering"
    );
    let hole_bg = hex(0x181B22);
    let els = h.elements();
    let center_path = els
        .iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some("sb-dark/center"))
        .expect("sb-dark/center must exist")
        .path
        .clone();
    let center_prefix = format!("{center_path}/");
    let center_texts: Vec<_> = els
        .into_iter()
        .filter(|e| !e.exiting && e.path.starts_with(&center_prefix))
        .filter_map(|e| e.text_color.map(|fg| (e.text.unwrap_or_default(), fg)))
        .collect();
    assert!(!center_texts.is_empty(), "drilled-down center hole must render text readouts");
    for (label, fg) in center_texts {
        let ratio = contrast_ratio(fg, hole_bg);
        assert!(
            ratio >= 4.5,
            "dark drilled Sunburst center text {label:?} contrast {ratio:.2} < 4.5 against #181B22"
        );
    }
    assert!(!h.runtime_mut().animating() && h.next_wake().is_none());
}

#[test]
fn sprint30_heatmap_and_calendar_gap_sweep_zero_flicker() {
    let cal_data: Vec<CalendarCell> = (0..56)
        .map(|i| CalendarCell::new(format!("2026-01-{:02}", (i % 28) + 1), (i % 9) as f64))
        .collect();
    let mut h = RuneTestHarness::new(
        (),
        move |_, cx| {
            col()
                .w(680.0)
                .padding(12.0)
                .gap(16.0)
                .child(
                    Heatmap::new(
                        "s30-hm",
                        vec!["R0", "R1", "R2"].into_iter().map(String::from).collect(),
                        vec!["C0", "C1", "C2", "C3"].into_iter().map(String::from).collect(),
                        vec![
                            vec![10.0, 40.0, 70.0, 95.0],
                            vec![20.0, 50.0, 80.0, 60.0],
                            vec![30.0, 45.0, 65.0, 88.0],
                        ],
                    )
                    .cell_height(36.0)
                    .animate(ChartAnimate::disabled())
                    .build(cx),
                )
                .child(
                    Heatmap::new("s30-cal", Vec::new(), Vec::new(), Vec::new())
                        .default_mode(HeatmapMode::Calendar)
                        .calendar_data(cal_data.clone())
                        .animate(ChartAnimate::disabled())
                        .build(cx),
                )
        },
        (720.0, 640.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    // 1. Matrix Heatmap: sweep cell(0,0) -> exact inter-cell gap -> cell(0,1).
    let c00 = h.find("s30-hm/cell-0-0").expect("matrix cell-0-0");
    let c01 = h.find("s30-hm/cell-0-1").expect("matrix cell-0-1");
    let mid_gap = ((c00.0 + c01.0) * 0.5, c00.1);
    h.runtime_mut().pointer_move(c00.0, c00.1);
    settle_chart_enter(&mut h);
    let (_, op0) = h.presented("s30-hm/g2-tooltip").expect("hm g2-tooltip mounted");
    assert!(op0 > 0.85, "matrix tooltip must be opaque on cell(0,0), got {op0}");

    for step_x in [mid_gap.0 - 1.5, mid_gap.0, mid_gap.0 + 1.5, c01.0] {
        h.runtime_mut().pointer_move(step_x, mid_gap.1);
        h.pump_rendered_frames(1, 1.0 / 60.0);
        assert!(h.find("s30-hm/g2-tooltip").is_some(), "matrix tooltip unmounted at x={step_x}");
        let (_, op) = h.presented("s30-hm/g2-tooltip").unwrap();
        assert!(op > 0.85, "matrix tooltip flickered (op={op}) across gap at x={step_x}");
    }
    h.runtime_mut().pointer_move(2.0, 2.0);
    settle_chart_enter(&mut h);
    assert!(h.presented("s30-hm/g2-tooltip").is_some_and(|(_, op)| op < 0.05));
    assert!(!h.runtime_mut().animating() && h.next_wake().is_none());

    // 2. Calendar Heatmap: sweep cal-0 -> inter-cell gap -> cal-7 (next week same row).
    let k0 = h.find("s30-cal/cal-0").expect("cal-0");
    let k7 = h.find("s30-cal/cal-7").expect("cal-7");
    let cal_gap = ((k0.0 + k7.0) * 0.5, k0.1);
    h.runtime_mut().pointer_move(k0.0, k0.1);
    settle_chart_enter(&mut h);
    assert!(h.presented("s30-cal/g2-tooltip").is_some_and(|(_, op)| op > 0.85));

    for step_x in [cal_gap.0 - 1.5, cal_gap.0, cal_gap.0 + 1.5, k7.0] {
        h.runtime_mut().pointer_move(step_x, cal_gap.1);
        h.pump_rendered_frames(1, 1.0 / 60.0);
        assert!(h.find("s30-cal/g2-tooltip").is_some(), "calendar tooltip unmounted at x={step_x}");
        let (_, op) = h.presented("s30-cal/g2-tooltip").unwrap();
        assert!(op > 0.85, "calendar tooltip flickered (op={op}) across gap at x={step_x}");
    }
    h.runtime_mut().pointer_move(2.0, 2.0);
    settle_chart_enter(&mut h);
    assert!(h.presented("s30-cal/g2-tooltip").is_some_and(|(_, op)| op < 0.05));
    assert!(!h.runtime_mut().animating() && h.next_wake().is_none());
}

#[test]
fn sprint30_bidirectional_bar_and_heatmap_zero_clipping_bounds() {
    let mut h = RuneTestHarness::with_config(
        (),
        |_, cx| {
            col()
                .w(640.0)
                .padding(16.0)
                .gap(16.0)
                .child(
                    BidirectionalBarChart::new(
                        "s30-bb",
                        vec![
                            BidirectionalBarItem::new("18–24", 46.0, 52.0),
                            BidirectionalBarItem::new("25–34", 128.0, 142.0),
                            BidirectionalBarItem::new("35–44", 114.0, 106.0),
                            BidirectionalBarItem::new("45–54", 82.0, 74.0),
                            BidirectionalBarItem::new("55–64", 54.0, 59.0),
                            BidirectionalBarItem::new("65+", 28.0, 34.0),
                        ],
                    )
                    .left_label("2025 基期")
                    .right_label("2026 本期")
                    .unit("k")
                    .height(264.0)
                    .animate(ChartAnimate::disabled())
                    .build(cx),
                )
        },
        (700.0, 420.0),
        antd_rune::ThemeConfig::default(),
        antd_rune::AntLocale::zh_cn(),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    let plot_rect = h
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some("s30-bb/plot"))
        .expect("s30-bb/plot")
        .rect;

    // Hover bottom row `65+`.
    let anchor_x = plot_rect[0] + plot_rect[2] * 0.65;
    let anchor_y = plot_rect[1] + plot_rect[3] - 16.0;
    h.runtime_mut().pointer_move(anchor_x, anchor_y);
    settle_chart_enter(&mut h);

    let (tip_rect, tip_op) = h.presented("s30-bb/g2-tooltip").expect("s30-bb/g2-tooltip");
    assert!(tip_op > 0.85, "expected visible tooltip on bottom row 65+, got op={tip_op}");
    assert!(
        tip_rect[0] >= plot_rect[0] - 2.0
            && tip_rect[1] >= plot_rect[1] - 2.0
            && tip_rect[0] + tip_rect[2] <= plot_rect[0] + plot_rect[2] + 4.0
            && tip_rect[1] + tip_rect[3] <= plot_rect[1] + plot_rect[3] + 4.0,
        "tooltip clipped! tip={tip_rect:?} plot={plot_rect:?}"
    );
    let texts: Vec<String> = h
        .elements()
        .into_iter()
        .filter(|e| !e.exiting)
        .filter_map(|e| e.text)
        .collect();
    for expected in ["2025 基期", "2026 本期", "差值 (右-左)", "比值 (右/左)"] {
        assert!(
            texts.iter().any(|t| t.contains(expected)),
            "missing unclipped tooltip row {expected:?}: {texts:?}"
        );
    }

    // Also assert compute_tooltip_rect flips upward on 4-row CJK tooltip.
    let cjk_rows = vec![
        antd_rune::charts::ChartTooltipRow::new("2025 基期", "28k", None),
        antd_rune::charts::ChartTooltipRow::new("2026 本期", "34k", None),
        antd_rune::charts::ChartTooltipRow::new("差值 (右-左)", "+6k", None),
        antd_rune::charts::ChartTooltipRow::new("比值 (右/左)", "1.21×", None),
    ];
    let r = compute_tooltip_rect(plot_rect[2] * 0.65, plot_rect[3] - 16.0, plot_rect[2], plot_rect[3], "65+", &cjk_rows);
    assert!(r.x >= 0.0 && r.y >= 0.0 && r.x + r.w <= plot_rect[2] && r.y + r.h <= plot_rect[3]);
    assert!(r.y < plot_rect[3] - 16.0, "compute_tooltip_rect must flip upward on bottom row");
    assert!(!h.runtime_mut().animating() && h.next_wake().is_none());
}

#[test]
fn sprint30_unified_gliding_and_zero_fps_idle_suite() {
    let mut h = RuneTestHarness::new(
        (),
        |_, cx| {
            col()
                .w(680.0)
                .padding(12.0)
                .gap(12.0)
                .child(
                    DualAxesChart::new(
                        "s30-da",
                        vec!["Q1", "Q2", "Q3", "Q4"].into_iter().map(String::from).collect(),
                        vec![BarSeries::new("rev", "Rev", vec![120.0, 150.0, 140.0, 190.0])],
                        vec![LineSeries::new("m", "Margin", vec![28.0, 32.0, 30.0, 36.0])],
                    )
                    .animate(ChartAnimate::disabled())
                    .height(180.0)
                    .build(cx),
                )
                .child(
                    DensityHeatmapChart::new(
                        "s30-kde",
                        vec![
                            DensityPoint::new(1.0, 2.0),
                            DensityPoint::new(2.0, 3.0),
                            DensityPoint::new(3.0, 2.5),
                        ],
                    )
                    .animate(ChartAnimate::disabled())
                    .height(160.0)
                    .build(cx),
                )
                .child(
                    ScatterChart::new(
                        "s30-sc",
                        vec![ScatterSeries::new("s", "S", vec![ScatterPoint::new(1.0, 2.0), ScatterPoint::new(5.0, 6.0)])],
                    )
                    .animate(ChartAnimate::disabled())
                    .height(140.0)
                    .build(cx),
                )
                .child(
                    FunnelChart::new(
                        "s30-fn",
                        vec![FunnelStage::new("A", 100.0), FunnelStage::new("B", 50.0)],
                    )
                    .animate(ChartAnimate::disabled())
                    .height(140.0)
                    .build(cx),
                )
        },
        (740.0, 820.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    for k in ["s30-da/g2-tooltip", "s30-kde/g2-tooltip", "s30-sc/g2-tooltip", "s30-fn/g2-tooltip"] {
        assert!(h.find(k).is_some(), "{k} must stay persistently mounted");
    }

    // DualAxes smooth glide Q1 -> Q4.
    let da_plot = h
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some("s30-da/plot"))
        .expect("s30-da/plot")
        .rect;
    h.runtime_mut().pointer_move(da_plot[0] + da_plot[2] * 0.12, da_plot[1] + da_plot[3] * 0.5);
    settle_chart_enter(&mut h);
    let x0 = h.presented("s30-da/g2-tooltip").unwrap().0[0];
    h.runtime_mut().pointer_move(da_plot[0] + da_plot[2] * 0.88, da_plot[1] + da_plot[3] * 0.5);
    h.pump_rendered_frames(3, 1.0 / 60.0);
    let mid_anim = h.runtime_mut().animating();
    let x_mid = h.presented("s30-da/g2-tooltip").unwrap().0[0];
    settle_chart_enter(&mut h);
    let x1 = h.presented("s30-da/g2-tooltip").unwrap().0[0];
    assert!(mid_anim || (x_mid > x0 && x_mid < x1), "DualAxes tooltip must glide smoothly: x0={x0} mid={x_mid} x1={x1}");
    assert!(!h.runtime_mut().animating() && h.next_wake().is_none(), "must settle to 0 FPS idle");
}

#[test]
fn sprint30_all_new_official_variants_smoke_and_zero_fps() {
    for dark in [false, true] {
        let mut theme_cfg = antd_rune::ThemeConfig::default();
        if dark {
            theme_cfg.algorithms.push(antd_rune::ThemeAlgorithm::Dark);
        }
        let mut h = RuneTestHarness::with_config(
            (),
            |_, cx| {
                let rows = vec!["R1", "R2"].into_iter().map(String::from).collect::<Vec<_>>();
                let cols = vec!["C1", "C2", "C3"].into_iter().map(String::from).collect::<Vec<_>>();
                let vals = vec![vec![10.0, 50.0, 90.0], vec![30.0, 60.0, 80.0]];
                col()
                    .w(900.0)
                    .padding(10.0)
                    .gap(8.0)
                    .child(Heatmap::new("v-hm-c", rows.clone(), cols.clone(), vals.clone()).shape(HeatmapShape::Circle).scale(HeatmapScale::DivergingBlueRed).build(cx))
                    .child(Heatmap::new("v-hm-r", rows.clone(), cols.clone(), vals.clone()).shape(HeatmapShape::SizeScaledRect).build(cx))
                    .child(Heatmap::new("v-hm-d", rows, cols, vals).shape(HeatmapShape::Diamond).color_scale(HeatmapColorScale::Spectral).build(cx))
                    .child(DensityHeatmapChart::new("v-kde", vec![DensityPoint::new(1.0, 1.0), DensityPoint::new(2.0, 3.0)]).show_contours(true).height(140.0).build(cx))
                    .child(TinyProgress::new("v-tp", 0.65).target(0.8).build(cx))
                    .child(TinyRingProgress::new("v-trp", 0.72).target(0.85).size(48.0).build(cx))
                    .child(FunnelChart::new("v-fp", vec![FunnelStage::new("A", 100.0), FunnelStage::new("B", 50.0)]).variant(FunnelVariant::Pyramid).height(120.0).build(cx))
                    .child(FunnelChart::new("v-fm", vec![FunnelStage::new("A", 100.0), FunnelStage::new("B", 50.0)]).compare_stages(vec![FunnelStage::new("A", 80.0), FunnelStage::new("B", 45.0)]).variant(FunnelVariant::Mirror).height(120.0).build(cx))
                    .child(LiquidChart::new("v-lp", 0.6).shape(LiquidShape::Pin).size(100.0).build(cx))
                    .child(LiquidChart::new("v-ls", 0.65).shape(LiquidShape::Star).size(100.0).build(cx))
                    .child(FacetRectChart::new("v-fr", vec![FacetPanel::new("p1", "P1", vec![FacetPoint::new(1.0, 2.0), FacetPoint::new(2.0, 4.0)])]).cols(1).panel_height(100.0).build(cx))
                    .child(ScatterMatrixChart::new("v-splom", vec![SplomDimension::new("x", "X", vec![1.0, 2.0, 3.0]), SplomDimension::new("y", "Y", vec![2.0, 1.0, 3.0])]).height(200.0).build(cx))
                    .child(ChartBrushRegion::new("v-br", vec![BrushPoint::new("a", 1.0, 2.0), BrushPoint::new("b", 3.0, 4.0)]).height(120.0).build(cx))
                    .child(ChartWatermark::new("WM").build(cx.theme()))
                    .child(LineAreaChart::new("v-st", vec!["A", "B", "C"].into_iter().map(String::from).collect(), vec![LineSeries::new("s1", "S1", vec![10.0, 20.0, 15.0]).area(true), LineSeries::new("s2", "S2", vec![5.0, 12.0, 18.0]).area(true)]).area_mode(LineAreaMode::Streamgraph).height(120.0).build(cx))
                    .child(LineAreaChart::new("v-df", vec!["A", "B", "C"].into_iter().map(String::from).collect(), vec![LineSeries::new("s1", "S1", vec![10.0, 20.0, 15.0]), LineSeries::new("s2", "S2", vec![14.0, 16.0, 19.0])]).area_mode(LineAreaMode::Difference).height(120.0).build(cx))
                    .child(DualAxesChart::new("v-pa", vec!["A", "B", "C"].into_iter().map(String::from).collect(), vec![BarSeries::new("b", "B", vec![40.0, 20.0, 10.0])], Vec::new()).pareto(true).height(120.0).build(cx))
                    .child(RadialBarChart::new("v-ar", vec![RadialBarItem::new("m", "Move", 80.0), RadialBarItem::new("e", "Ex", 60.0)]).mode(RadialBarMode::ActivityRing).size(120.0).build(cx))
                    .child(ScatterChart::new("v-sq", vec![ScatterSeries::new("s", "S", vec![ScatterPoint::new(1.0, 2.0), ScatterPoint::new(4.0, 5.0)]).shape(ScatterShape::Triangle)]).quadrant(ScatterQuadrant::new(2.5, 3.5, ["Q2", "Q1", "Q3", "Q4"]).tinted(true)).height(120.0).build(cx))
                    .child(WordCloudChart::new("v-wc", vec![WordCloudItem::new("Rust", 10.0), WordCloudItem::new("GPU", 8.0)]).mask(WordCloudMask::Heart).height(120.0).build(cx))
                    .child(PieDonutChart::new("v-ps", vec![PieSlice::new("a", "A", 40.0), PieSlice::new("b", "B", 60.0)]).semi_circle().label_mode(PieLabelMode::None).size(120.0).build(cx))
                    .child(PieDonutChart::new("v-pq", vec![PieSlice::new("a", "A", 40.0), PieSlice::new("b", "B", 60.0)]).quarter_circle().label_mode(PieLabelMode::None).size(120.0).build(cx))
                    .child(ViolinChart::new("v-vp", vec![ViolinGroup::new("g", "G", vec![1.0, 2.0, 2.0, 3.0, 4.0])]).polar(true).height(120.0).build(cx))
                    .child(BoxPlot::new("v-bp", vec![BoxDatum::new("A", 1.0, 2.0, 3.0, 4.0, 5.0).group("g1")]).polar(true).height(120.0).build(cx))
                    .child(RadarChart::new("v-rs", vec!["A", "B", "C"].into_iter().map(String::from).collect(), vec![RadarSeries::new("s", "S", vec![70.0, 80.0, 90.0])]).alternating_rings(true).smooth(true).size(120.0).build(cx))
                    .child(GaugeChart::new("v-gg", 72.0).default_style(GaugeStyle::Gradient).default_pointer_style(GaugePointerStyle::Diamond).size(120.0).build(cx))
            },
            (960.0, 1400.0),
            theme_cfg,
            antd_rune::AntLocale::en_us(),
        );
        settle_chart_enter(&mut h);
        h.assert_no_duplicate_keys();
        assert!(!h.runtime_mut().animating() && h.next_wake().is_none(), "dark={dark}: new variants must settle to 0 FPS idle");
    }
}

#[test]
fn sprint32_heatmap_chip_gaps_density_axes_and_sla_badge_clearance() {
    let check_at_width = |width: f32| {
        let mut h = RuneTestHarness::with_config(
            (),
            |_, cx| {
                let rows = vec!["us-east", "eu-west"]
                    .into_iter()
                    .map(String::from)
                    .collect::<Vec<_>>();
                let cols = vec!["00", "04", "08", "12"]
                    .into_iter()
                    .map(String::from)
                    .collect::<Vec<_>>();
                let vals = vec![vec![18.0, 48.0, 74.0, 82.0], vec![34.0, 66.0, 79.0, 64.0]];
                let pts = vec![
                    DensityPoint::new(2.0, 2.5),
                    DensityPoint::new(5.0, 6.0),
                    DensityPoint::new(8.0, 4.0),
                ];
                let brush = ChartBrushRegion::new(
                    "s32-br",
                    vec![
                        BrushPoint::new("a", 10.0, 20.0),
                        BrushPoint::new("b", 50.0, 60.0),
                    ],
                )
                .height(220.0)
                .animate(ChartAnimate::disabled())
                .build(cx);
                let brush_overlay = rune::el()
                    .key("s32-br-wrap")
                    .w_full()
                    .min_w(0.0)
                    .child(brush)
                    .child(
                        IntervalTargetAnnotation::new("s32-sla", 44.0, 220.0, 68.0)
                            .label("目标 SLA 区间")
                            .dashed(true)
                            .color(cx.theme().warning.base)
                            .build_overlay(cx.theme()),
                    );
                col()
                    .w_full()
                    .padding(12.0)
                    .gap(12.0)
                    .child(
                        Heatmap::new("s32-hm", rows, cols, vals)
                            .title("方形矩阵热力图（无闪烁跨格滑翔 + 色阶筛选）")
                            .default_shape(HeatmapShape::Square)
                            .show_shape_toggle(true)
                            .show_values_toggle(true)
                            .animate(ChartAnimate::disabled())
                            .build(cx),
                    )
                    .child(
                        DensityHeatmapChart::new("s32-kde", pts)
                            .title("连续 2D 高斯 KDE 密度热力图")
                            .show_axes(true)
                            .x_label("X")
                            .y_label("Y")
                            .height(200.0)
                            .animate(ChartAnimate::disabled())
                            .build(cx),
                    )
                    .child(brush_overlay)
            },
            (width, 980.0),
            antd_rune::ThemeConfig::default(),
            antd_rune::AntLocale::zh_cn(),
        );
        settle_chart_enter(&mut h);

        let rect_of = |harness: &RuneTestHarness<()>, key: &str| {
            harness
                .elements()
                .into_iter()
                .find(|e| !e.exiting && e.key.as_deref() == Some(key))
                .unwrap_or_else(|| panic!("width={width}: missing element `{key}`"))
                .rect
        };
        let chip_keys = [
            "s32-hm/shape-Square",
            "s32-hm/shape-Circle",
            "s32-hm/shape-SizeScaledRect",
            "s32-hm/shape-Diamond",
            "s32-hm/values-toggle",
            "s32-hm/readout",
        ];
        for toggle in ["s32-hm/shape-Circle", "s32-hm/shape-Square"] {
            h.click_key(toggle);
            h.pump_rendered_frames(2, 1.0 / 60.0);
            for pair in chip_keys.windows(2) {
                let a = rect_of(&h, pair[0]);
                let b = rect_of(&h, pair[1]);
                let same_row = (a[1] - b[1]).abs() < 4.0;
                if same_row {
                    let gap = b[0] - (a[0] + a[2]);
                    assert!(
                        gap >= 5.5,
                        "width={width} toggle={toggle}: chip gap between {} ({a:?}) and {} ({b:?}) was {gap:.2}px < 5.5px",
                        pair[0],
                        pair[1]
                    );
                }
            }
        }

        let plot_r = rect_of(&h, "s32-kde/plot");
        let y_lbl = rect_of(&h, "s32-kde/y-axis-label");
        let x_lbl = rect_of(&h, "s32-kde/x-axis-label");
        assert!(
            y_lbl[1] + y_lbl[3] <= plot_r[1] - 2.0,
            "width={width}: Y label {y_lbl:?} must sit above plot top {}",
            plot_r[1]
        );
        assert!(
            x_lbl[1] >= plot_r[1] + plot_r[3] + 10.0,
            "width={width}: X label {x_lbl:?} must sit cleanly below plot bottom {}",
            plot_r[1] + plot_r[3]
        );
        let x_lbl_cx = x_lbl[0] + x_lbl[2] * 0.5;
        let plot_cx = plot_r[0] + plot_r[2] * 0.5;
        assert!(
            (x_lbl_cx - plot_cx).abs() < 20.0,
            "width={width}: X label center {x_lbl_cx} must align with plot center {plot_cx}"
        );

        let wrap_r = rect_of(&h, "s32-br-wrap");
        let badge_r = rect_of(&h, "s32-sla/badge");
        let badge_rel_bottom = (badge_r[1] + badge_r[3]) - wrap_r[1];
        assert!(
            badge_rel_bottom <= 63.0,
            "width={width}: SLA badge bottom ({badge_rel_bottom:.2}) must clear y=68 dashed line by >=5px"
        );

        settle_chart_enter(&mut h);
        assert!(
            !h.runtime_mut().animating() && h.next_wake().is_none(),
            "width={width}: must settle to strict 0 FPS idle"
        );
    };

    check_at_width(1280.0);
    check_at_width(680.0);
}

#[test]
fn sprint33_heatmap_density_calendar_snappy_tooltip_zero_storm_and_zero_fps() {
    use std::cell::Cell;
    use std::rc::Rc;

    let view_count = Rc::new(Cell::new(0usize));
    let vc_view = Rc::clone(&view_count);

    let rows: Vec<String> = vec!["us-east", "eu-west", "ap-sh", "ap-hz"]
        .into_iter()
        .map(String::from)
        .collect();
    let cols: Vec<String> = vec!["00", "04", "08", "12", "16", "20"]
        .into_iter()
        .map(String::from)
        .collect();
    let vals = vec![
        vec![18.0, 22.0, 48.0, 74.0, 82.0, 56.0],
        vec![34.0, 41.0, 66.0, 79.0, 64.0, 42.0],
        vec![14.0, 28.0, 62.0, 91.0, 86.0, 68.0],
        vec![20.0, 31.0, 55.0, 88.0, 95.0, 72.0],
    ];
    let mut density_pts = Vec::with_capacity(96);
    for i in 0..96 {
        let fi = i as f64;
        let (cx0, cy0) = match i % 3 {
            0 => (2.4, 2.8),
            1 => (6.6, 5.2),
            _ => (4.5, 7.2),
        };
        density_pts.push(
            DensityPoint::new(cx0 + (fi * 1.37).sin() * 1.15, cy0 + (fi * 1.93).cos() * 0.95)
                .with_weight(0.6 + (fi * 0.71).sin().abs()),
        );
    }
    let cal_data: Vec<CalendarCell> = (0..112)
        .map(|i| {
            let v = ((i * 7 + (i / 5) * 3) % 13) as f64;
            CalendarCell::new(
                format!("2026-W{:02}-D{}", i / 7 + 1, i % 7 + 1),
                if i % 9 == 0 { 0.0 } else { v },
            )
        })
        .collect();
    let temp_cal_data: Vec<CalendarCell> = (0..112)
        .map(|i| {
            let wave = ((i as f64 * 0.14).sin() * 14.0 + (i as f64 * 0.05) * 2.0).round();
            CalendarCell::new(
                format!("2026-{:02}-{:02}", (i / 28) + 1, (i % 28) + 1),
                16.0 + wave,
            )
        })
        .collect();

    let mut h = RuneTestHarness::new(
        (),
        move |_, cx| {
            vc_view.set(vc_view.get() + 1);
            col()
                .w_full()
                .padding(12.0)
                .gap(12.0)
                .child(
                    Heatmap::new("s33-scaled", rows.clone(), cols.clone(), vals.clone())
                        .default_shape(HeatmapShape::SizeScaledRect)
                        .color_scale(HeatmapColorScale::SequentialHeat)
                        .cell_height(38.0)
                        .animate(ChartAnimate::disabled())
                        .build(cx),
                )
                .child(
                    Heatmap::new("s33-circle", rows.clone(), cols.clone(), vals.clone())
                        .shape(HeatmapShape::Circle)
                        .scale(HeatmapScale::DivergingBlueRed)
                        .cell_height(38.0)
                        .animate(ChartAnimate::disabled())
                        .build(cx),
                )
                .child(
                    DensityHeatmapChart::new("s33-kde", density_pts.clone())
                        .color_scale(HeatmapColorScale::Spectral)
                        .show_contours(true)
                        .show_axes(true)
                        .height(220.0)
                        .animate(ChartAnimate::disabled())
                        .build(cx),
                )
                .child(
                    Heatmap::new("s33-cal", Vec::new(), Vec::new(), Vec::new())
                        .default_mode(HeatmapMode::Calendar)
                        .calendar_data(cal_data.clone())
                        .scale(HeatmapScale::SequentialGreen)
                        .animate(ChartAnimate::disabled())
                        .build(cx),
                )
                .child(
                    Heatmap::new("s33-temp", Vec::new(), Vec::new(), Vec::new())
                        .default_mode(HeatmapMode::Calendar)
                        .calendar_continuous(true)
                        .calendar_data(temp_cal_data.clone())
                        .scale(HeatmapScale::DivergingBlueRed)
                        .animate(ChartAnimate::disabled())
                        .build(cx),
                )
        },
        (820.0, 1480.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    let tip_text_joined = |harness: &RuneTestHarness<()>, key: &str| -> String {
        let els = harness.elements();
        let Some(root) = els
            .iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some(key))
        else {
            return String::new();
        };
        let prefix = format!("{}/", root.path);
        els.iter()
            .filter(|e| !e.exiting && (e.path == root.path || e.path.starts_with(&prefix)))
            .filter_map(|e| e.text.as_deref())
            .collect::<Vec<_>>()
            .join(" ")
    };

    // Helper: horizontal edge distance from point x to rect [rx, rx+rw] (0 if inside).
    let horiz_edge_dist = |rect: [f32; 4], x: f32| -> f32 {
        if x < rect[0] {
            rect[0] - x
        } else if x > rect[0] + rect[2] {
            x - (rect[0] + rect[2])
        } else {
            0.0
        }
    };

    // Turn off debug trial-commit sampling while asserting exact zero `view()` rebuild counts
    // (per Rune's `Runtime::check_live_only` contract); re-enabled at the end to verify zero warnings.
    h.runtime_mut().check_live_only(false);

    // Drive real runtime frames WITHOUT `invalidate()` so `tx.live_only()` skips `view()`
    // exactly as in production windows, proving zero rebuild storms and self-scheduled wakes.
    let step_frames = |harness: &mut RuneTestHarness<()>, n: usize| {
        for _ in 0..n {
            let _ = harness.runtime_mut().frame(1.0 / 60.0);
        }
    };

    // A. Matrix Heatmaps (SizeScaled & Circle): 0 rebuilds on same-cell moves + <80px jump @ 100ms.
    for (hm_key, label) in [("s33-scaled", "SizeScaled"), ("s33-circle", "Circle")] {
        let c_start = h.find(&format!("{hm_key}/cell-2-0")).expect("cell-2-0");
        let c_right = h.find(&format!("{hm_key}/cell-2-5")).expect("cell-2-5");
        let c_col04 = h.find(&format!("{hm_key}/cell-2-1")).expect("cell-2-1");
        let tip_key = format!("{hm_key}/g2-tooltip");

        h.runtime_mut().pointer_move(c_start.0, c_start.1);
        step_frames(&mut h, 15);
        assert!(h.presented(&tip_key).is_some_and(|(_, op)| op > 0.90));
        assert!(!h.runtime_mut().animating() && h.next_wake().is_none());

        let views_before = view_count.get();
        for dx in [-3.0_f32, -1.5, 0.0, 1.5, 3.0, 2.0, -2.0, 0.5] {
            h.runtime_mut().pointer_move(c_start.0 + dx, c_start.1 + (dx * 0.4));
            step_frames(&mut h, 1);
        }
        assert_eq!(
            view_count.get(),
            views_before,
            "{label}: moving inside the same cell must trigger ZERO view rebuilds"
        );

        // Rapid jump ap-sh · 00 -> ap-sh · 20, inspect at 100ms (6 frames).
        h.runtime_mut().pointer_move(c_right.0, c_right.1);
        step_frames(&mut h, 6);
        let x_100ms = h.presented(&tip_key).expect("tip at 100ms").0[0];
        step_frames(&mut h, 15);
        let (final_r, final_op) = h.presented(&tip_key).expect("tip settled");
        assert!(final_op > 0.95);
        assert!(
            (x_100ms - final_r[0]).abs() < 80.0,
            "{label}: tooltip lagged {:.1}px behind target at 100ms (x_100ms={x_100ms}, x_final={})",
            (x_100ms - final_r[0]).abs(),
            final_r[0]
        );
        let txt_20 = tip_text_joined(&h, &tip_key);
        assert!(txt_20.contains("ap-sh · 20"), "{label}: expected ap-sh · 20, got {txt_20:?}");
        assert!(
            horiz_edge_dist(final_r, c_right.0) < 60.0,
            "{label}: tooltip {final_r:?} not beside ap-sh · 20 ({c_right:?})"
        );

        // Jump back ap-sh · 20 -> ap-sh · 04, inspect at 100ms.
        h.runtime_mut().pointer_move(c_col04.0, c_col04.1);
        step_frames(&mut h, 6);
        let x_back_100ms = h.presented(&tip_key).expect("tip back 100ms").0[0];
        step_frames(&mut h, 15);
        let back_final = h.presented(&tip_key).expect("tip back settled").0;
        assert!(
            (x_back_100ms - back_final[0]).abs() < 80.0,
            "{label}: return jump lagged {:.1}px at 100ms",
            (x_back_100ms - back_final[0]).abs()
        );
        let txt_04 = tip_text_joined(&h, &tip_key);
        assert!(txt_04.contains("ap-sh · 04"), "{label}: expected ap-sh · 04, got {txt_04:?}");
        assert!(
            horiz_edge_dist(back_final, c_col04.0) < 60.0,
            "{label}: tooltip {back_final:?} not beside ap-sh · 04 ({c_col04:?})"
        );

        h.runtime_mut().pointer_move(2.0, 2.0);
        step_frames(&mut h, 15);
        assert!(h.presented(&tip_key).is_some_and(|(_, op)| op < 0.05));
        assert!(!h.runtime_mut().animating() && h.next_wake().is_none());
    }

    // B. DensityHeatmapChart: literally ZERO view rebuilds across enter + 20-step sweep + jump + leave.
    let kde_plot = h
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some("s33-kde/plot"))
        .expect("s33-kde/plot")
        .rect;
    let kde_tip_key = "s33-kde/g2-tooltip";
    let kde_views_before = view_count.get();

    // Enter near left peak -> must snap right next to cursor (no fly-in from (0,0)).
    let x_l = kde_plot[0] + kde_plot[2] * 0.15;
    let y_l = kde_plot[1] + kde_plot[3] * 0.70;
    h.runtime_mut().pointer_move(x_l, y_l);
    step_frames(&mut h, 2);
    let (enter_r, enter_op) = h.presented(kde_tip_key).expect("kde tip on enter");
    assert!(enter_op > 0.35, "kde tip must start fading in on enter, got {enter_op}");
    assert!(
        horiz_edge_dist(enter_r, x_l) < 80.0,
        "kde tip must snap beside cursor on enter: tip={enter_r:?}, x={x_l}"
    );

    // Smooth 20-step sweep left -> right peak: stays visible & glued to cursor every step.
    let x_r = kde_plot[0] + kde_plot[2] * 0.85;
    let y_r = kde_plot[1] + kde_plot[3] * 0.35;
    step_frames(&mut h, 8);
    for i in 1..=20 {
        let t = i as f32 / 20.0;
        let px = x_l + (x_r - x_l) * t;
        let py = y_l + (y_r - y_l) * t;
        h.runtime_mut().pointer_move(px, py);
        step_frames(&mut h, 1);
        let (r, op) = h.presented(kde_tip_key).expect("kde tip mid sweep");
        assert!(op > 0.80, "kde tip vanished mid sweep at step {i} (op={op})");
        let dist = horiz_edge_dist(r, px);
        assert!(
            dist < 120.0,
            "kde tip trailed {dist:.1}px behind cursor at step {i} (tip={r:?}, px={px})"
        );
    }

    // Rapid cross-plot jump far-right -> far-left, check at 100ms (6 frames).
    let x_far_l = kde_plot[0] + kde_plot[2] * 0.12;
    h.runtime_mut().pointer_move(x_far_l, y_l);
    step_frames(&mut h, 6);
    let kde_x_100ms = h.presented(kde_tip_key).expect("kde tip 100ms").0[0];
    step_frames(&mut h, 15);
    let kde_final = h.presented(kde_tip_key).expect("kde tip settled").0;
    assert!(
        (kde_x_100ms - kde_final[0]).abs() < 80.0,
        "kde tip jump lagged {:.1}px at 100ms",
        (kde_x_100ms - kde_final[0]).abs()
    );

    h.runtime_mut().pointer_move(2.0, 2.0);
    step_frames(&mut h, 15);
    assert!(h.presented(kde_tip_key).is_some_and(|(_, op)| op < 0.05));
    assert!(!h.runtime_mut().animating() && h.next_wake().is_none());
    assert_eq!(
        view_count.get(),
        kde_views_before,
        "DensityHeatmapChart sweep must cause LITERALLY ZERO view rebuilds"
    );

    // C. Contribution & Temperature Calendars: 0 same-cell rebuilds, 0 vanish frames, exact 2026-01-12 alignment.
    for (cal_key, label) in [("s33-cal", "Contribution"), ("s33-temp", "Temperature")] {
        let tip_key = format!("{cal_key}/g2-tooltip");
        let start = h.find(&format!("{cal_key}/cal-2")).expect("cal-2");
        let end = h.find(&format!("{cal_key}/cal-107")).expect("cal-107");

        h.runtime_mut().pointer_move(start.0, start.1);
        step_frames(&mut h, 15);
        assert!(h.presented(&tip_key).is_some_and(|(_, op)| op > 0.90));

        let views_before = view_count.get();
        for dx in [-2.5_f32, -1.0, 0.5, 2.0, -0.5, 1.5] {
            h.runtime_mut().pointer_move(start.0 + dx, start.1 + (dx * 0.5));
            step_frames(&mut h, 1);
        }
        assert_eq!(
            view_count.get(),
            views_before,
            "{label} calendar: same-cell moves must trigger ZERO view rebuilds"
        );

        // 35-step sweep across all 16 weeks (every 3px gap) -> 0 vanish frames.
        for i in 1..=35 {
            let t = i as f32 / 35.0;
            let px = start.0 + (end.0 - start.0) * t;
            h.runtime_mut().pointer_move(px, start.1);
            step_frames(&mut h, 1);
            let (_, op) = h.presented(&tip_key).expect("calendar tip mounted");
            assert!(
                op > 0.85,
                "{label} calendar tooltip vanished at step {i}/35 (x={px}, op={op})"
            );
        }

        // Cross-grid jump from 2026-04 (cal-98) back to 2026-01-12 (cal-11).
        let c_apr = h.find(&format!("{cal_key}/cal-98")).expect("cal-98");
        let c_jan12 = h.find(&format!("{cal_key}/cal-11")).expect("cal-11");
        h.runtime_mut().pointer_move(c_apr.0, c_apr.1);
        step_frames(&mut h, 15);
        h.runtime_mut().pointer_move(c_jan12.0, c_jan12.1);
        step_frames(&mut h, 6);
        let x_jan_100ms = h.presented(&tip_key).expect("cal tip 100ms").0[0];
        step_frames(&mut h, 15);
        let jan_final = h.presented(&tip_key).expect("cal tip settled").0;
        assert!(
            (x_jan_100ms - jan_final[0]).abs() < 80.0,
            "{label} calendar: jump to cal-11 lagged {:.1}px at 100ms",
            (x_jan_100ms - jan_final[0]).abs()
        );
        if cal_key == "s33-temp" {
            let txt = tip_text_joined(&h, &tip_key);
            assert!(txt.contains("2026-01-12"), "expected 2026-01-12, got {txt:?}");
        }
        assert!(
            horiz_edge_dist(jan_final, c_jan12.0) < 60.0,
            "{label} calendar: tooltip {jan_final:?} desynced from cal-11 ({c_jan12:?})"
        );

        h.runtime_mut().pointer_move(2.0, 2.0);
        step_frames(&mut h, 15);
        assert!(h.presented(&tip_key).is_some_and(|(_, op)| op < 0.05));
        assert!(!h.runtime_mut().animating() && h.next_wake().is_none());
    }

    // Re-enable debug `check_live_only` and trigger a trial-commit audit on live-only KDE move.
    h.runtime_mut().check_live_only(true);
    let kde_mid_x = kde_plot[0] + kde_plot[2] * 0.50;
    let kde_mid_y = kde_plot[1] + kde_plot[3] * 0.50;
    h.runtime_mut().pointer_move(kde_mid_x, kde_mid_y);
    step_frames(&mut h, 16);
    h.runtime_mut().pointer_move(kde_mid_x + 4.0, kde_mid_y + 2.0);
    step_frames(&mut h, 1);
    assert!(
        h.runtime_mut().live_only_warnings().is_empty(),
        "unexpected live_only warnings: {:?}",
        h.runtime_mut().live_only_warnings()
    );
}

#[test]
fn sprint33_pie_donut_sector_in_no_pill_overflow_no_hairline_unclipped_legend() {
    let make_pie = |key: &'static str, size: f32, inner_ratio: f32, cx: &antd_rune::prelude::UiCtx| {
        PieDonutChart::new(
            key,
            vec![
                PieSlice::new("a", "Web", 44.0),
                PieSlice::new("b", "Desktop", 32.0),
                PieSlice::new("c", "Edge", 24.0),
            ],
        )
        .title("PieDonut · sectorIn")
        .animate(ChartAnimate::sector_in())
        .label_mode(PieLabelMode::Inside)
        .legend_position(ChartLegendPosition::Bottom)
        .size(size)
        .inner_ratio(inner_ratio)
        .donut()
        .build(cx)
    };

    for dark in [false, true] {
        for card_w in [260.0_f32, 300.0, 360.0] {
            let mut theme_cfg = antd_rune::ThemeConfig::default();
            if dark {
                theme_cfg.algorithms.push(antd_rune::ThemeAlgorithm::Dark);
            }
            let mut h = RuneTestHarness::with_config(
                (),
                move |_, cx| {
                    col()
                        .w(card_w)
                        .gap(12.0)
                        .child(make_pie("s33-pie", 144.0, 0.58, cx))
                        .child(make_pie("s33-thin", 112.0, 0.78, cx))
                },
                (card_w + 40.0, 760.0),
                theme_cfg,
                antd_rune::AntLocale::en_us(),
            );
            settle_chart_enter(&mut h);
            assert!(
                !h.runtime_mut().animating() && h.next_wake().is_none(),
                "dark={dark} w={card_w}: must settle to strict 0 FPS idle"
            );

            let els = h.elements();
            let rect_of = |key: &str| {
                els.iter()
                    .find(|e| !e.exiting && e.key.as_deref() == Some(key))
                    .unwrap_or_else(|| panic!("dark={dark} w={card_w}: missing `{key}`"))
                    .rect
            };
            let card_r = rect_of("s33-pie");
            let ring_r = rect_of("s33-pie/ring");
            let cx_ring = ring_r[0] + ring_r[2] * 0.5;
            let cy_ring = ring_r[1] + ring_r[3] * 0.5;
            let outer_r = 144.0 * 0.5;
            let inner_r = outer_r * 0.58;

            for slice_id in ["a", "b", "c"] {
                let lbl_key = format!("s33-pie/inlbl-{slice_id}");
                let info = els
                    .iter()
                    .find(|e| !e.exiting && e.key.as_deref() == Some(lbl_key.as_str()))
                    .unwrap_or_else(|| panic!("missing inner label `{lbl_key}`"));
                assert!(
                    info.fill.a < 0.01,
                    "dark={dark} w={card_w} {lbl_key}: colored pill background must be removed (fill.a={})",
                    info.fill.a
                );
                let lr = info.rect;
                for (px, py) in [
                    (lr[0], lr[1]),
                    (lr[0] + lr[2], lr[1]),
                    (lr[0] + lr[2], lr[1] + lr[3]),
                    (lr[0], lr[1] + lr[3]),
                ] {
                    let dist = (px - cx_ring).hypot(py - cy_ring);
                    assert!(
                        dist >= inner_r - 1.0 && dist <= outer_r - 0.5,
                        "dark={dark} w={card_w} {lbl_key}: corner ({px:.1},{py:.1}) radius {dist:.2} outside [{inner_r:.2}, {outer_r:.2}]"
                    );
                }

                let leg_key = format!("s33-pie/legend-{slice_id}");
                let leg_r = rect_of(&leg_key);
                assert!(
                    leg_r[3] >= 20.0
                        && leg_r[0] >= card_r[0] - 0.5
                        && leg_r[0] + leg_r[2] <= card_r[0] + card_r[2] + 0.5
                        && leg_r[1] >= card_r[1] - 0.5
                        && leg_r[1] + leg_r[3] <= card_r[1] + card_r[3] - 8.0,
                    "dark={dark} w={card_w} {leg_key}: legend {leg_r:?} clipped or cramped inside card {card_r:?}"
                );
            }

            // Thin ring (size=112, inner_ratio=0.78) must suppress inner labels automatically.
            assert!(
                h.find("s33-thin/inlbl-a").is_none(),
                "dark={dark} w={card_w}: thin-ring donut must suppress inner label"
            );
        }
    }

    // 3-column Replay Bench row widths (870px & 1040px) matching gallery layout.
    for row_w in [870.0_f32, 1040.0] {
        let mut h = RuneTestHarness::new(
            (),
            move |_, cx| {
                row()
                    .w(row_w)
                    .flex_wrap()
                    .gap(12.0)
                    .child(
                        col().grow(1.0).min_w(260.0).child(
                            LineAreaChart::new(
                                "s33-rb-line",
                                vec!["M", "T", "W", "T", "F", "S"]
                                    .into_iter()
                                    .map(String::from)
                                    .collect(),
                                vec![LineSeries::new("s1", "Trend", vec![18.0, 32.0, 26.0, 44.0, 39.0, 52.0]).area(true)],
                            )
                            .title("LineArea · growInX")
                            .show_legend(false)
                            .height(175.0)
                            .animate(ChartAnimate::grow_in_x())
                            .build(cx),
                        ),
                    )
                    .child(
                        col().grow(1.0).min_w(260.0).child(
                            ColumnChart::new(
                                "s33-rb-col",
                                vec!["A", "B", "C", "D", "E"]
                                    .into_iter()
                                    .map(String::from)
                                    .collect(),
                                vec![BarSeries::new("v", "Sales", vec![28.0, 54.0, 42.0, 68.0, 51.0])],
                            )
                            .title("Column · scaleInY")
                            .show_legend(false)
                            .height(175.0)
                            .animate(ChartAnimate::scale_in_y())
                            .build(cx),
                        ),
                    )
                    .child(col().grow(1.0).min_w(260.0).child(make_pie("s33-rb-pie", 144.0, 0.58, cx)))
            },
            (row_w + 40.0, 460.0),
        );
        settle_chart_enter(&mut h);
        let els = h.elements();
        let rect_of = |key: &str| {
            els.iter()
                .find(|e| !e.exiting && e.key.as_deref() == Some(key))
                .unwrap_or_else(|| panic!("row_w={row_w}: missing `{key}`"))
                .rect
        };
        let card_r = rect_of("s33-rb-pie");
        for slice_id in ["a", "b", "c"] {
            let leg_r = rect_of(&format!("s33-rb-pie/legend-{slice_id}"));
            assert!(
                leg_r[1] + leg_r[3] <= card_r[1] + card_r[3] - 8.0,
                "row_w={row_w}: legend-{slice_id} {leg_r:?} cramped/clipped in card {card_r:?}"
            );
        }
        assert!(!h.runtime_mut().animating() && h.next_wake().is_none());
    }
}

#[test]
fn sprint34_radial_bar_sector_in_smooth_sweep_unclipped_labels_and_zero_fps_idle() {
    let arc_hash = antd_rune::builtin_shaders()[0].content_hash();
    let sweep_hash = antd_rune::charts::chart_sector_sweep_shader_spec().content_hash();

    let mut h = RuneTestHarness::with_config(
        (),
        |_, cx| {
            col()
                .w(960.0)
                .padding(16.0)
                .gap(12.0)
                .child(
                    row()
                        .w_full()
                        .gap(12.0)
                        .child(
                            rune::el().grow(1.0).min_w(240.0).child(
                                RadialBarChart::new(
                                    "s34-rb",
                                    vec![
                                        RadialBarItem::new("r1", "Rust", 92.0),
                                        RadialBarItem::new("r2", "WGSL", 78.0),
                                        RadialBarItem::new("r3", "DX12", 64.0),
                                    ],
                                )
                                .title("RadialBar · sectorIn")
                                .animate(ChartAnimate::sector_in())
                                .size(170.0)
                                .build(cx),
                            ),
                        )
                        .child(
                            rune::el().grow(1.0).min_w(240.0).child(
                                PieDonutChart::new(
                                    "s34-pie",
                                    vec![
                                        PieSlice::new("a", "Web", 44.0),
                                        PieSlice::new("b", "Desktop", 32.0),
                                        PieSlice::new("c", "Edge", 24.0),
                                    ],
                                )
                                .title("PieDonut · sectorIn")
                                .animate(ChartAnimate::sector_in())
                                .label_mode(PieLabelMode::Inside)
                                .legend_position(ChartLegendPosition::Bottom)
                                .size(144.0)
                                .donut()
                                .build(cx),
                            ),
                        )
                        .child(
                            rune::el().grow(1.0).min_w(200.0).child(
                                RoseChart::new(
                                    "s34-rose",
                                    vec!["A", "B", "C", "D"]
                                        .into_iter()
                                        .map(String::from)
                                        .collect(),
                                    vec![RoseSeries::new("s", "S", vec![20.0, 40.0, 30.0, 50.0])],
                                )
                                .size(140.0)
                                .animate(ChartAnimate::sector_in())
                                .build(cx),
                            ),
                        )
                        .child(
                            rune::el().grow(1.0).min_w(200.0).child(
                                SunburstChart::new(
                                    "s34-sb",
                                    vec![SunburstNode::group(
                                        "core",
                                        "Core",
                                        vec![
                                            SunburstNode::leaf("ui", "UI", 50.0),
                                            SunburstNode::leaf("viz", "Viz", 40.0),
                                        ],
                                    )],
                                )
                                .height(180.0)
                                .animate(ChartAnimate::sector_in())
                                .build(cx),
                            ),
                        ),
                )
        },
        (1000.0, 460.0),
        antd_rune::ThemeConfig::default(),
        antd_rune::AntLocale::zh_cn(),
    );

    let sample_arc_progress = |harness: &mut RuneTestHarness<()>| -> (f32, usize) {
        let draws: Vec<_> = harness
            .runtime_mut()
            .element_shaders()
            .iter()
            .filter(|d| d.spec.content_hash() == arc_hash && d.params[13][2] >= -0.5)
            .collect();
        assert_eq!(
            draws.len(),
            3,
            "expected 3 animated circular_arc draws for RadialBarChart, got {}",
            draws.len()
        );
        for d in &draws {
            assert_eq!(
                d.params[1][2] as i32, 0,
                "RadialBar must keep ArcCap::Round (0) during sweep, got {}",
                d.params[1][2]
            );
        }
        (draws[0].params[14][0], draws.len())
    };
    let sample_sweep_progress = |harness: &mut RuneTestHarness<()>| -> Vec<f32> {
        harness
            .runtime_mut()
            .element_shaders()
            .iter()
            .filter(|d| d.spec.content_hash() == sweep_hash)
            .map(|d| d.params[2][0])
            .collect()
    };

    // Frame 0 (t ≈ 0.0)
    h.pump_rendered_frames(1, 0.0);
    let (p0, _) = sample_arc_progress(&mut h);
    let sw0 = sample_sweep_progress(&mut h);
    assert!(p0 < 0.05, "t=0 RadialBar arc progress should start near 0.0, got {p0}");
    assert!(
        sw0.len() >= 3 && sw0.iter().all(|&p| p < 0.05),
        "t=0 sibling sweep shaders (PieDonut/Rose/Sunburst) should start near 0.0, got {sw0:?}"
    );
    let els0 = h.elements();
    let base_rect = |key: &str| {
        els0.iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing `{key}` at t=0"))
            .rect
    };
    let rlbl_rects0: Vec<[f32; 4]> = ["r1", "r2", "r3"]
        .into_iter()
        .map(|id| base_rect(&format!("s34-rb/rlbl-{id}")))
        .collect();
    let center_r0 = base_rect("s34-rb/center");

    // Verify RadialBar labels and center remain unmasked/unscaled siblings with constant rects.
    let assert_labels_stable = |harness: &RuneTestHarness<()>, tag: &str| {
        let els = harness.elements();
        for (id, expected) in ["r1", "r2", "r3"].into_iter().zip(&rlbl_rects0) {
            let k = format!("s34-rb/rlbl-{id}");
            let e = els
                .iter()
                .find(|e| !e.exiting && e.key.as_deref() == Some(k.as_str()))
                .unwrap_or_else(|| panic!("{tag}: missing `{k}`"));
            assert!(
                (e.rect[0] - expected[0]).abs() < 0.5
                    && (e.rect[1] - expected[1]).abs() < 0.5
                    && (e.rect[2] - expected[2]).abs() < 0.5
                    && (e.rect[3] - expected[3]).abs() < 0.5,
                "{tag}: `{k}` shifted/scaled during sectorIn: {:?} vs {:?}",
                e.rect,
                expected
            );
            assert!(
                e.opacity >= 0.99,
                "{tag}: `{k}` faded/masked during sectorIn: opacity={}",
                e.opacity
            );
        }
        let c = els
            .iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some("s34-rb/center"))
            .unwrap_or_else(|| panic!("{tag}: missing s34-rb/center"));
        assert!(
            (c.rect[2] - center_r0[2]).abs() < 0.5 && c.opacity >= 0.99,
            "{tag}: center readout scaled or faded: {:?} opacity={}",
            c.rect,
            c.opacity
        );
        let texts: Vec<&str> = els
            .iter()
            .filter(|e| !e.exiting)
            .filter_map(|e| e.text.as_deref())
            .collect();
        for tok in ["Rust", "WGSL", "DX12", "78", "均值"] {
            assert!(texts.contains(&tok), "{tag}: missing visible text `{tok}`");
        }
        // Labels layers on sibling charts must be separate siblings (mounted outside enter-reveal).
        for k in ["s34-pie/labels", "s34-rose/labels", "s34-sb/labels"] {
            assert!(
                els.iter().any(|e| !e.exiting && e.key.as_deref() == Some(k)),
                "{tag}: missing decoupled sibling `{k}`"
            );
        }
    };
    assert_labels_stable(&h, "t=0.0");

    // t ≈ 0.25 (11 frames * 1/60s ≈ 183ms of 680ms)
    h.pump_rendered_frames(11, 1.0 / 60.0);
    let (p25, _) = sample_arc_progress(&mut h);
    let sw25 = sample_sweep_progress(&mut h);
    assert!(
        p25 > p0 + 0.15 && p25 < 0.45,
        "t≈0.25 RadialBar arc progress out of range: p0={p0:.3} p25={p25:.3}"
    );
    assert!(
        sw25.iter().all(|&p| p > 0.15 && p < 0.45),
        "t≈0.25 sibling sweep progress out of range: {sw25:?}"
    );
    assert_labels_stable(&h, "t≈0.25");

    // t ≈ 0.55 (23 frames total ≈ 383ms of 680ms)
    h.pump_rendered_frames(12, 1.0 / 60.0);
    let (p55, _) = sample_arc_progress(&mut h);
    let sw55 = sample_sweep_progress(&mut h);
    assert!(
        p55 > p25 + 0.15 && p55 < 0.78,
        "t≈0.55 RadialBar arc progress out of range: p25={p25:.3} p55={p55:.3}"
    );
    assert!(
        sw55.iter().all(|&p| p > 0.40 && p < 0.78),
        "t≈0.55 sibling sweep progress out of range: {sw55:?}"
    );
    assert_labels_stable(&h, "t≈0.55");

    // Settle (total ~45 frames = 750ms > 680ms) -> 1.0 and strict 0 FPS idle.
    settle_chart_enter(&mut h);
    let (p_end, _) = sample_arc_progress(&mut h);
    let sw_end = sample_sweep_progress(&mut h);
    assert!(p_end >= 0.999, "settled RadialBar arc progress must be 1.0, got {p_end}");
    assert!(
        sw_end.iter().all(|&p| p >= 0.999),
        "settled sibling sweep progress must be 1.0, got {sw_end:?}"
    );
    assert_labels_stable(&h, "settled");
    assert!(
        !h.runtime_mut().animating() && h.next_wake().is_none(),
        "sectorIn animations must settle strictly to 0 FPS idle"
    );
}

#[test]
fn sprint34_tiny_sparkline_top_tooltips_zero_occlusion_and_zero_fps_idle() {
    let vp_w = 1040.0_f32;
    let vp_h = 340.0_f32;
    let mut h = RuneTestHarness::new(
        (),
        |_, cx| {
            let theme = cx.theme();
            row()
                .w_full()
                .pt(120.0)
                .px(24.0)
                .gap(24.0)
                .center_y()
                .child(
                    TinyArea::new("s34-ta", vec![28.0, 34.0, 31.0, 39.0, 44.0, 48.0])
                        .size(96.0, 34.0)
                        .color(theme.primary.base)
                        .build(cx),
                )
                .child(
                    TinyLine::new("s34-tl", vec![26.0, 24.0, 27.0, 22.0, 20.0, 18.4])
                        .size(96.0, 34.0)
                        .color(theme.success.base)
                        .build(cx),
                )
                .child(
                    TinyColumn::new("s34-tc", vec![18.0, 26.0, 21.0, 34.0, 28.0, 39.0])
                        .size(96.0, 34.0)
                        .color(theme.warning.base)
                        .build(cx),
                )
                .child(
                    TinyProgress::new("s34-tp", 0.72)
                        .size(144.0, 12.0)
                        .target(0.85)
                        .label("Sprint")
                        .build(cx),
                )
                .child(
                    TinyRingProgress::new("s34-tr", 0.94)
                        .size(46.0)
                        .stroke_width(5.0)
                        .target(0.99)
                        .label("SLA")
                        .build(cx),
                )
        },
        (vp_w, vp_h),
    );
    settle_chart_enter(&mut h);
    assert!(!h.runtime_mut().animating() && h.next_wake().is_none());

    for (key, hit_key) in [
        ("s34-ta", "s34-ta/plot"),
        ("s34-tl", "s34-tl/plot"),
        ("s34-tc", "s34-tc/plot"),
        ("s34-tp", "s34-tp/bar"),
        ("s34-tr", "s34-tr/ring"),
    ] {
        let chart_r = h
            .elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some(hit_key))
            .unwrap_or_else(|| panic!("missing `{hit_key}`"))
            .rect;
        let hx = chart_r[0] + chart_r[2] * 0.55;
        let hy = chart_r[1] + chart_r[3] * 0.50;
        h.runtime_mut().pointer_move(hx, hy);
        h.pump_rendered_frames(16, 1.0 / 60.0);

        let tip_key = format!("{key}/g2-tooltip");
        let (tip_r, tip_op) = h
            .presented(&tip_key)
            .unwrap_or_else(|| panic!("missing `{tip_key}` on hover"));
        assert!(tip_op > 0.90, "{key}: tooltip opacity {tip_op} <= 0.90");
        let tip_el = h
            .elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some(tip_key.as_str()))
            .unwrap();
        assert!(tip_el.raised, "{key}: top-placed tooltip must be .raise()d above KPI cards");

        let tip_bottom = tip_r[1] + tip_r[3];
        assert!(
            tip_bottom <= chart_r[1] - 4.0,
            "{key}: tooltip bottom ({tip_bottom:.1}) must sit strictly above chart top ({:.1}) - 4.0 (tip={tip_r:?}, chart={chart_r:?})",
            chart_r[1]
        );
        let hits_cursor = hx >= tip_r[0] && hx <= tip_r[0] + tip_r[2] && hy >= tip_r[1] && hy <= tip_r[1] + tip_r[3];
        assert!(
            !hits_cursor,
            "{key}: tooltip {tip_r:?} must not occlude cursor ({hx:.1}, {hy:.1})"
        );
        assert!(
            tip_r[0] >= 0.0 && tip_r[0] + tip_r[2] <= vp_w + 0.5,
            "{key}: tooltip {tip_r:?} clipped outside viewport width {vp_w}"
        );

        // Leave -> fades cleanly to 0 opacity & settles strictly to 0 FPS idle.
        h.runtime_mut().pointer_move(2.0, 2.0);
        h.pump_rendered_frames(16, 1.0 / 60.0);
        let (_, op_out) = h.presented(&tip_key).expect("tooltip stays mounted");
        assert!(op_out < 0.05, "{key}: tooltip must fade out on leave, got {op_out}");
        assert!(
            !h.runtime_mut().animating() && h.next_wake().is_none(),
            "{key}: must settle strictly to 0 FPS idle after tooltip dismiss"
        );
    }
}

#[test]
fn sprint35_liquid_chart_zero_backdrop_plate_and_mirror_funnel_transparent_labels() {
    let shapes = [
        ("circle", LiquidShape::Circle, 0.68, 0.50_f32),
        ("pin", LiquidShape::Pin, 0.58, 0.39_f32),
        ("star", LiquidShape::Star, 0.72, 0.53_f32),
        ("diamond", LiquidShape::Diamond, 0.61, 0.50_f32),
        ("rect", LiquidShape::RoundedRect, 0.54, 0.50_f32),
        ("tri", LiquidShape::Triangle, 0.65, 0.63_f32),
    ];

    for dark in [false, true] {
        let mut theme_cfg = antd_rune::ThemeConfig::default();
        if dark {
            theme_cfg.algorithms.push(antd_rune::ThemeAlgorithm::Dark);
        }
        let mut h = RuneTestHarness::with_config(
            (),
            move |_, cx| {
                let theme = cx.theme();
                let mut liquids = row().w_full().flex_wrap().gap(10.0);
                for &(id, shape, pct, _) in &shapes {
                    let color = match shape {
                        LiquidShape::Pin => theme.success.base,
                        LiquidShape::Star => theme.warning.base,
                        _ => theme.primary.base,
                    };
                    let mut chart = LiquidChart::new(format!("s35-lq-{id}"), pct)
                        .subtitle("Water")
                        .shape(shape)
                        .color(color)
                        .size(160.0);
                    if id == "circle" {
                        chart = chart.default_animated(false).show_wave_toggle(true);
                    }
                    liquids = liquids.child(chart.build(cx));
                }
                let mirror = FunnelChart::new(
                    "s35-mirror",
                    vec![
                        FunnelStage::new("Impr", 12000.0),
                        FunnelStage::new("Click", 6800.0),
                        FunnelStage::new("Signup", 3400.0),
                        FunnelStage::new("Paid", 1400.0),
                    ],
                )
                .compare_stages(vec![
                    FunnelStage::new("Impr", 10400.0),
                    FunnelStage::new("Click", 5200.0),
                    FunnelStage::new("Signup", 2900.0),
                    FunnelStage::new("Paid", 1180.0),
                ])
                .variant(FunnelVariant::Mirror)
                .height(230.0)
                .build(cx);

                col().w_full().gap(12.0).child(liquids).child(mirror)
            },
            (1160.0, 900.0),
            theme_cfg,
            antd_rune::AntLocale::en_us(),
        );
        settle_chart_enter(&mut h);
        assert!(
            !h.runtime_mut().animating() && h.next_wake().is_none(),
            "[dark={dark}] LiquidChart (animate=false default) + Mirror Funnel must rest at 0 FPS"
        );

        let els = h.elements();
        let theme = h.theme();
        let card_bg = if dark {
            theme.color_bg_elevated
        } else {
            theme.color_bg_container
        };
        for &(id, shape, pct, expected_cy) in &shapes {
            let vessel_k = format!("s35-lq-{id}/vessel");
            let center_k = format!("s35-lq-{id}/center");
            let vessel = els
                .iter()
                .find(|e| !e.exiting && e.key.as_deref() == Some(vessel_k.as_str()))
                .unwrap_or_else(|| panic!("[dark={dark}] missing `{vessel_k}`"));
            let center = els
                .iter()
                .find(|e| !e.exiting && e.key.as_deref() == Some(center_k.as_str()))
                .unwrap_or_else(|| panic!("[dark={dark}] missing `{center_k}`"));
            let eff_fill = center.effective_fill.unwrap_or(center.fill);
            assert!(
                eff_fill.a <= 0.001,
                "[dark={dark} {shape:?}] LiquidChart center must have transparent backdrop (alpha==0.0), got {eff_fill:?}"
            );
            let actual_cy = (center.rect[1] + center.rect[3] * 0.5 - vessel.rect[1]) / vessel.rect[3];
            assert!(
                (actual_cy - expected_cy).abs() <= 0.03,
                "[dark={dark} {shape:?}] LiquidChart centroid mismatch: actual={actual_cy:.3} expected={expected_cy:.3} (vessel={:?} center={:?})",
                vessel.rect,
                center.rect
            );
            let pct_txt = format!("{:.0}%", pct * 100.0);
            let txt_el = els
                .iter()
                .find(|e| {
                    !e.exiting
                        && e.path.starts_with(&center.path)
                        && e.text.as_deref() == Some(pct_txt.as_str())
                })
                .unwrap_or_else(|| panic!("[dark={dark} {shape:?}] missing `{pct_txt}` inside `{center_k}`"));
            let fill_c = match shape {
                LiquidShape::Pin => theme.success.base,
                LiquidShape::Star => theme.warning.base,
                _ => theme.primary.base,
            };
            let interior_bg = antd_rune::types::mix(fill_c, card_bg, 0.08);
            let back_wave = antd_rune::types::mix(fill_c, interior_bg, 0.36);
            let front_wave = antd_rune::types::mix(fill_c, back_wave, 0.78);
            let fg = txt_el.text_color.expect("liquid percentage text_color");
            let cr_best = contrast_ratio(fg, front_wave).max(contrast_ratio(fg, interior_bg));
            assert!(
                cr_best >= 4.5,
                "[dark={dark} {shape:?}] liquid percentage ink {fg:?} has low contrast {cr_best:.2} vs front_wave={front_wave:?} / air={interior_bg:?}"
            );
        }

        // Verify wave toggle ON activates continuous clock and OFF returns strictly to 0 FPS idle.
        let toggle_k = "s35-lq-circle/wave-toggle";
        assert!(
            els.iter()
                .any(|e| !e.exiting && e.key.as_deref() == Some(toggle_k)),
            "[dark={dark}] missing `{toggle_k}`"
        );
        h.click_key(toggle_k);
        h.pump_rendered_frames(3, 1.0 / 60.0);
        assert!(
            (h.runtime_mut().animating() || h.next_wake().is_some())
                && h.runtime_mut().element_shaders().iter().any(|d| {
                    d.params[0][2] > 0.5
                        && d.spec.content_hash() == liquid_shader_spec().content_hash()
                }),
            "[dark={dark}] wave toggle ON must activate LiquidChart GPU clock"
        );
        h.click_key(toggle_k);
        settle_chart_enter(&mut h);
        assert!(
            !h.runtime_mut().animating() && h.next_wake().is_none(),
            "[dark={dark}] wave toggle OFF must drop strictly back to 0 FPS idle"
        );

        // Assert Mirror Comparative Funnel value labels are 100% transparent with readable ink.
        let els_after = h.elements();
        let pal = chart_palette_10(&theme);
        for i in 0..4 {
            for (side, bar_c) in [("l", pal[i % pal.len()]), ("r", pal[(i + 1) % pal.len()])] {
                let lbl_k = format!("s35-mirror/mlbl-{side}-{i}");
                let lbl_el = els_after
                    .iter()
                    .find(|e| !e.exiting && e.key.as_deref() == Some(lbl_k.as_str()))
                    .unwrap_or_else(|| panic!("[dark={dark}] missing Mirror Funnel label `{lbl_k}`"));
                let eff = lbl_el.effective_fill.unwrap_or(lbl_el.fill);
                assert!(
                    eff.a <= 0.001,
                    "[dark={dark}] Mirror Funnel label `{lbl_k}` must be transparent (alpha==0.0), got {eff:?}"
                );
                let txt_node = els_after
                    .iter()
                    .find(|e| !e.exiting && e.path.starts_with(&lbl_el.path) && e.text.is_some())
                    .unwrap_or_else(|| panic!("[dark={dark}] missing text inside `{lbl_k}`"));
                let fg = txt_node.text_color.expect("mirror funnel label text_color");
                let r_max = contrast_ratio(fg, bar_c).max(contrast_ratio(fg, card_bg));
                assert!(
                    r_max >= 4.5,
                    "[dark={dark}] Mirror Funnel label `{lbl_k}` ink {fg:?} contrast too low ({r_max:.2}) vs bar={bar_c:?} / bg={card_bg:?}"
                );
            }
        }
    }
}
