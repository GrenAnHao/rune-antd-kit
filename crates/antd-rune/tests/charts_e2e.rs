//! Headless `RuneTestHarness` E2E integration tests for the native GPU
//! **Native GPU Data Charts Suite** (`antd_rune::charts`: Plot + Graph + Map).

#![forbid(unsafe_code)]

use antd_rune::AntTheme;
use antd_rune::charts::{
    BarChart, BarLayoutMode, BarOrientation, BarSeries, BarSortOrder, BoxDatum, BoxPlot,
    BubbleChart, BulletChart, BulletItem, BulletRange, CalendarCell, CandlestickChart,
    ChartReferenceLine, ChartRegionAnnotation, ChartSlider, ChartSliderRange, ChoroplethMap,
    ColumnChart, DualAxesChart, FunnelChart, FunnelStage, GeoFlyLine, GeoPointDatum,
    GeoRegionDatum, GeoRegionScope, GeoScatterMap, Heatmap, HeatmapMode, HeatmapScale,
    LineAreaChart, LineAreaMode, LineSeries, LiquidChart, LiquidShape, OhlcBar, PieDonutChart,
    PieLabelMode, PieSlice, RadarChart, RadarSeries, RadialBarChart, RadialBarItem,
    RelationEdge, RelationGraph, RelationNode, RingProgress, RoseChart, RoseSeries, SankeyChart,
    SankeyLink, SankeyNode, ScatterPoint, ScatterQuadrant, ScatterSeries, Sparkline,
    SparklineKind, StockColorScheme, TinyArea, TinyColumn, TinyLine, TreemapChart, TreemapNode,
    WaterfallChart, WaterfallItem, chart_palette_10, chart_palette_20, best_contrast_ink,
    liquid_shader_spec,
};
use antd_rune::testing::{MatrixConfig, MatrixLocale, RuneTestHarness, run_matrix_with};
use antd_rune::types::contrast_ratio;
use rune::{Key, KeyEvent, ShaderStatus, col, row};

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
                        .china_data(vec![GeoRegionDatum::new("EC", 95.0)])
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
