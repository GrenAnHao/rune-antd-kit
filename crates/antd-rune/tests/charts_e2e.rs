//! Headless `RuneTestHarness` E2E integration tests for the native GPU
//! **Native GPU Data Charts Suite** (`antd_rune::charts`: Plot + Graph + Map).

#![forbid(unsafe_code)]

use std::sync::Arc;

use antd_rune::AntTheme;
use antd_rune::charts::{
    BarChart, BarLayoutMode, BarOrientation, BarSeries, BarSortOrder, BidirectionalBarChart,
    BidirectionalBarItem, BoxDatum, BoxPlot, BubbleChart, BulletChart, BulletItem, BulletRange,
    CalendarCell, CandlestickChart, ChartAnnotation, ChartLegendPosition, ChartReferenceLine,
    ChartRegionAnnotation, ChartSlider, ChartSliderRange, ChordChart, ChordLink, ChordNode,
    ChoroplethMap, CirclePackingChart, CirclePackingNode, ColumnChart, CrosshairMode,
    DataLabelPlacement, Dendrogram, DendrogramGraph, DendrogramLayout, DendrogramNode,
    DualAxesChart, Fishbone, FishboneGraph, FishboneNode, FlowDirectionGraph, FunnelChart,
    FunnelShapeMode, FunnelStage, GaugeChart, GaugePointerStyle, GaugeRange, GaugeStyle,
    GeoClassifyMode, GeoColorRamp, GeoFlyLine, GeoMapData, GeoPointDatum, GeoRegionDatum,
    GeoRegionScope, GeoScatterMap, GraphDirection, Heatmap, HeatmapMode, HeatmapScale,
    HistogramBinning, HistogramChart, HistogramMode, IndentedDirection, IndentedTree,
    IndentedTreeNode, LineAreaChart, LineAreaMode, LineSeries, LiquidChart, LiquidShape,
    MapProjection, MindMap, MindMapDirection, MixChart, MixLayout, MixView, NeighborhoodHops,
    NetworkEdge, NetworkGraph, NetworkLayout, NetworkNode, OhlcBar, OrganizationChart,
    OrganizationGraph, PieDonutChart, PieLabelMode, PieSlice, RadarChart, RadarSeries,
    RadialBarChart, RadialBarItem, RelationEdge, RelationGraph, RelationNode, RingProgress,
    RoseChart, RoseSeries, SankeyAlign, SankeyChart, SankeyLink, SankeyNode, ScatterPoint,
    ScatterQuadrant, ScatterSeries, Sparkline, SparklineKind, StockColorScheme, SunburstChart,
    SunburstNode, TinyArea, TinyColumn, TinyLine, TinyProgress, TinyRing, TreemapChart,
    TreemapNode, VennChart, VennIntersection, VennSet, ViolinChart, ViolinGroup, WaterfallChart,
    WaterfallItem, WordCloudChart, WordCloudItem, WordCloudRotation, best_contrast_ink,
    chart_palette_10, chart_palette_20, liquid_shader_spec,
};
use antd_rune::testing::{MatrixConfig, MatrixLocale, RuneTestHarness, run_matrix_with};
use antd_rune::types::contrast_ratio;
use rune::{Key, KeyEvent, ShaderStatus, WheelEvent, col, row};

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

    // Hover plot -> tooltip appears; leave -> clears
    let (px, py) = h.find("ln/plot").unwrap();
    h.runtime_mut().pointer_move(px, py);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.find("ln/tooltip").is_some(), "expected hover tooltip on LineAreaChart");
    h.runtime_mut().pointer_move(2.0, 2.0);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.find("ln/tooltip").is_none(), "tooltip must clear on pointer leave");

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
    h.pump_rendered_frames(2, 1.0 / 60.0);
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
                    .build(&s_cx),
                )
                .child(
                    LiquidChart::new("lq-fb", 0.65)
                        .default_shape(LiquidShape::Circle)
                        .show_wave_toggle(true)
                        .show_shape_toggle(true)
                        .size(140.0)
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
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(h.find("sk/tooltip").is_some(), "expected Sankey tooltip on node hover");
    h.runtime_mut().pointer_move(2.0, 2.0);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(h.find("sk/tooltip").is_none());
    // Stock toggles
    h.click_key("stk/ma-toggle");
    h.click_key("stk/scheme-toggle");
    // RelationGraph mode switch, detail side card, collapse/expand, zoom
    h.click_key("rg/node-r");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(h.find("rg/detail-card").is_some(), "expected RelationGraph detail side card");
    h.click_key("rg/toggle-r");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(h.find("rg/node-c1").is_none(), "collapsing root must hide Child1");
    h.click_key("rg/toggle-r");
    h.click_key("rg/mode-MindMap");
    h.click_key("rg/mode-FlowAnalysisGraph");
    h.click_key("rg/zoom-in");
    h.click_key("rg/detail-close");
    // Maps World -> China switch + zoom
    h.click_key("gm/scope-China");
    h.click_key("gm/zoom-in");
    h.click_key("gs/scope-China");
    h.pump_rendered_frames(2, 1.0 / 60.0);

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
    h.pump_rendered_frames(2, 1.0 / 60.0);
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

    // Hover CN -> tooltip appears; click -> on_select fires with "CN".
    h.runtime_mut().pointer_move(bj_sx, bj_sy);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.find("gm/tooltip").is_some(), "expected hover tooltip on CN");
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
    h.pump_rendered_frames(2, 1.0 / 60.0);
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
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.next_wake().is_none(), "empty/NaN sprint 24 charts must idle at strict 0 FPS");

    h.click_key("e-h/mode-1");
    h.click_key("e-h/curve-toggle");
    h.click_key("e-b/orient-1");
    h.click_key("e-g/style-Meter");
    h.pump_rendered_frames(2, 1.0 / 60.0);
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
    h.pump_rendered_frames(2, 1.0 / 60.0);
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
    h.pump_rendered_frames(2, 1.0 / 60.0);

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
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.next_wake().is_none(), "Sprint 25 suite must idle at strict 0 FPS by default");

    // Verify default_expand_level(1) hides depth-2 node initially, then expands cleanly.
    assert!(h.find("s25-org/node-a").is_some(), "depth-1 node must be visible");
    assert!(h.find("s25-org/node-a1").is_none(), "depth-2 node must start collapsed");
    h.click_key("s25-org/toggle-a");
    h.pump_rendered_frames(2, 1.0 / 60.0);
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
        h.pump_rendered_frames(2, 1.0 / 60.0);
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
        h.pump_rendered_frames(2, 1.0 / 60.0);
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
