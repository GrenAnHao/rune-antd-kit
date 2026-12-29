//! Native GPU Data Charts Suite (`antd_desktop::charts`) aligned with
//! Native GPU Plot, Graph, and Map visualization suite.
//!
//! Zero-`thread_local!`, strict `0-FPS` idle by default (`LiquidChart` animates only when opted
//! in and immediately returns to `0 FPS` when turned off), built exclusively on `antd-tokens`,
//! `antd-primitives` (reusing `circular_arc::build_circular_arc_ctx` with automatic
//! `ShaderStatus::Pending | Failed` CPU fallback), `UiCtx`, and `WidgetStore`.
//!
//! ## Core Chart Theme & Primitives
//! - [`theme`] — 10/20-color Light/Dark categorical palettes, [`ChartColorScale`], [`ChartTheme`]
//! - [`common`] — opaque multi-series tooltips, interactive legend toggle/focus, vector helpers
//! - [`slider`] — [`ChartSlider`] X-axis Brush / DataZoom with zero-drift drag & Escape rollback
//!
//! ## Upgraded Basic Charts (5)
//! - [`LineAreaChart`], [`BarChart`] / [`ColumnChart`], [`PieDonutChart`], [`Sparkline`]
//!   ([`TinyLine`], [`TinyArea`], [`TinyColumn`], [`RingProgress`]), [`Heatmap`] (Matrix + Calendar)
//!
//! ## `@ant-design/plots` Statistical Charts (21 modules)
//! - [`DualAxesChart`], [`RadarChart`], [`ScatterChart`] / [`BubbleChart`], [`RoseChart`],
//!   [`FunnelChart`], [`LiquidChart`], [`BulletChart`], [`WaterfallChart`], [`TreemapChart`],
//!   [`SankeyChart`], [`StockChart`] / [`CandlestickChart`], [`BoxPlot`], [`RadialBarChart`],
//!   [`ViolinChart`], [`HistogramChart`], [`BidirectionalBarChart`], [`MixChart`],
//!   [`TinyProgress`], [`TinyRing`], [`GaugeChart`], [`VennChart`], [`WordCloudChart`],
//!   [`CirclePackingChart`], [`SunburstChart`], [`ChordChart`]
//!
//! ## `@ant-design/graphs` & `@ant-design/maps` (6 suites)
//! - [`RelationGraph`] ([`OrganizationChart`] / [`OrganizationGraph`], [`MindMap`],
//!   [`FlowAnalysisGraph`]), [`IndentedTree`], [`FishboneGraph`] ([`Fishbone`]),
//!   [`DendrogramGraph`] ([`Dendrogram`]), [`NetworkGraph`]
//! - [`ChoroplethMap`] & [`GeoScatterMap`] (offline pure-Rust World & China vector polygons)

pub mod bar;
pub mod bidirectional_bar;
pub mod box_radial;
pub mod bullet_waterfall;
pub mod chord;
pub mod circle_packing;
pub mod common;
pub mod dendrogram;
pub mod dual_axes;
pub mod facet_brush;
pub mod fishbone;
pub mod funnel;
pub mod gauge;
pub mod geo_data;
pub mod geo_map;
pub mod geo_projection;
pub mod graph_chrome;
pub mod heatmap;
pub mod histogram;
pub mod indented_tree;
pub mod line_area;
pub mod liquid;
pub mod mix_tiny;
pub mod network_graph;
pub mod pie_donut;
pub mod plot_kit;
pub mod radar;
pub mod relation_graph;
pub mod rose;
pub mod sankey;
pub mod scatter;
pub mod slider;
pub mod sparkline;
pub mod stock;
pub mod sunburst;
pub mod theme;
pub mod treemap;
pub mod venn;
pub mod violin;
pub mod word_cloud;

pub use bar::{
    BarChart, BarChartPart, BarLayoutMode, BarModeChangeFn, BarOrientation, BarSeries,
    BarSeriesToggleFn, BarSortOrder, ColumnChart,
};
pub use bidirectional_bar::{
    BidirectionalBarChart, BidirectionalBarItem, BidirectionalBarPart, BidirectionalOrientation,
};
pub use box_radial::{
    BoxDatum, BoxPlot, BoxPlotPart, BoxPlotSelectEvent, BoxPlotSelectFn, RadialBarChart,
    RadialBarItem, RadialBarMode, RadialBarPart, RadialBarSelectEvent, RadialBarSelectFn,
    RadialCenterMode,
};
pub use bullet_waterfall::{
    BulletChart, BulletItem, BulletOrientation, BulletPart, BulletRange, BulletSelectEvent,
    BulletSelectFn, WaterfallChart, WaterfallItem, WaterfallItemKind, WaterfallPart,
    WaterfallSelectEvent, WaterfallSelectFn,
};
pub use chord::{ChordChart, ChordLink, ChordNode, ChordPart, ChordSelectEvent, ChordSelectFn};
pub use circle_packing::{
    CirclePackingChart, CirclePackingNode, CirclePackingPart, CirclePackingSelectEvent,
    CirclePackingSelectFn, PackedCircle, compute_circle_packing,
};
pub use common::ChartTooltipRow;
pub use dendrogram::{
    Dendrogram, DendrogramGraph, DendrogramLayout, DendrogramNode, DendrogramPart,
};
pub use dual_axes::{DualAxesBarMode, DualAxesChart, DualAxesMode, DualAxesPart};
pub use facet_brush::{
    BrushChangeFn, BrushPoint, BrushRect, BrushRegionPart, ChartBrushRegion, ChartWatermark,
    FacetPanel, FacetPart, FacetPoint, FacetRectChart, IntervalTargetAnnotation,
    LineBadgeAnnotation, ScatterMatrixChart, ScatterMatrixPart, SplomDimension,
    compute_splom_density,
};
pub use fishbone::{Fishbone, FishboneGraph, FishboneNode, FishbonePart};
pub use funnel::{
    FunnelChart, FunnelOrientation, FunnelPart, FunnelSelectEvent, FunnelSelectFn,
    FunnelShapeMode, FunnelStage, compute_funnel_trapezoids,
};
pub use gauge::{GaugeChart, GaugePart, GaugePointerStyle, GaugeRange, GaugeStyle};
pub use geo_data::{GeoFeature, GeoMapData, GeoRegionScope};
pub use geo_map::{
    ChoroplethMap, DotMap, GeoClassifyMode, GeoColorRamp, GeoFlyLine, GeoMapPart, GeoPointDatum,
    GeoPointSelectEvent, GeoPointSelectFn, GeoRegionDatum, GeoRegionSelectEvent,
    GeoRegionSelectFn, GeoScatterMap,
};
pub use geo_projection::MapProjection;
pub use graph_chrome::{
    ActiveGraphChain, DetailCardSpec, GRAPH_MAX_PAN, GRAPH_MAX_ZOOM, GRAPH_MIN_ZOOM,
    GRAPH_TRANSITION_MS, GraphCameraTransition, GraphMinimapSpec, GraphToolbarCallbacks,
    GraphToolbarSpec, GraphViewportState, MINIMAP_DEFAULT_H, MINIMAP_DEFAULT_W, MinimapEdgeSeg,
    MinimapNodeBox, apply_graph_node_motion, build_detail_card, build_graph_minimap,
    build_graph_toolbar, center_on_node, clamp_pan, collect_match_ids,
    compute_graph_active_chain, compute_graph_active_neighbors, compute_tree_active_chain,
    compute_visible_world_rect, count_descendants, fit_view_transform, graph_chain_opacity,
    graph_icon_button, graph_layout_anim, matches_query, minimap_transform, sanitize_zoom,
    sync_graph_camera_transition, zoom_around_center,
};
pub use heatmap::{
    CalendarCell, DensityHeatmapChart, DensityHeatmapPart, DensityPoint, Heatmap, HeatmapCellFn,
    HeatmapMode, HeatmapPart, HeatmapScale,
};
pub use histogram::{
    HistogramBin, HistogramBinning, HistogramChart, HistogramMode, HistogramPart,
    compute_histogram_bins,
};
pub use indented_tree::{
    IndentedDirection, IndentedTree, IndentedTreeNode, IndentedTreePart,
};
pub use line_area::{
    ChartReferenceLine, ChartRegionAnnotation, LineAreaChart, LineAreaChartPart, LineAreaMode,
    LineCurveChangeFn, LineCurveMode, LineSeries, LineSeriesToggleFn,
};
pub use liquid::{
    LiquidChart, LiquidPart, LiquidShape, liquid_outline_points,
    shader_spec as liquid_shader_spec,
};
pub use mix_tiny::{
    MixChart, MixLayout, MixPart, MixView, TinyProgress, TinyProgressPart,
};
pub use network_graph::{
    NeighborhoodHops, NetworkEdge, NetworkGraph, NetworkGraphPart, NetworkLayout, NetworkNode,
    apply_node_drag_offset,
};
pub use pie_donut::{PieDonutChart, PieDonutChartPart, PieLabelMode, PieSlice, PieSliceToggleFn};
pub use plot_kit::{
    AnimateType, AnnotationBadge, AnnotationLayout, BrushXState, ChartAnimate, ChartAnnotation,
    ChartEasing, ChartElementVisualState, ChartEnterAnim, ChartHoverEvent, ChartHoverFn,
    ChartInteraction, ChartLegendPosition, ChartLinkFocus, ChartLinkGroup, ChartSelectEvent,
    ChartSelectFn, ChartStateStyle, CrosshairMode, CrosshairSpec, DataLabelPlacement,
    DensityHeatmapConfig, ElementStateToken, FunnelVariant, HeatmapColorScale, HeatmapShape,
    HighlightMode, LabelCandidate, LegendFilterState, PlacedLabel, PlotClickFn, ScatterShape,
    TooltipPlacement, TooltipRect, attach_brush_x, build_brush_x_overlay, build_gliding_tooltip_card,
    build_persistent_live_tooltip_card, chart_enter_progress, chart_hover_cb,
    chart_sector_sweep_shader_spec, chart_select_cb, compute_tooltip_rect,
    compute_tooltip_rect_with_placement, estimate_label_size, estimate_tooltip_content_height,
    estimate_tooltip_size, nearest_band_index, nearest_calendar_cell, nearest_grid_cell,
    paint_annotations, paint_axis_crosshair, place_non_overlapping_labels, read_brush_x,
    render_annotation_badges, render_gliding_tooltip, render_gliding_tooltip_placed,
    render_gliding_tooltip_with_placement, render_persistent_tooltip, render_placed_labels,
    resolve_element_state, resolve_state_token, sync_chart_live_f32, sync_chart_live_vec2,
    toggle_selection_key, wrap_chart_with_legend, write_brush_x,
};
pub use radar::{RadarChart, RadarGridShape, RadarPart, RadarSeries};
pub use relation_graph::{
    FlowAnalysisGraph, FlowDirectionGraph, FlowGraph, FlowNodeStatus, GraphDirection, MindMap,
    MindMapDirection, MindMapStyle, OrganizationChart, RelationEdge, RelationGraph,
    RelationGraphMode, RelationGraphPart, RelationNode, compute_active_chain,
};
pub use rose::{RoseChart, RoseLayoutMode, RosePart, RoseSelectEvent, RoseSelectFn, RoseSeries};
pub use sankey::{
    SankeyAlign, SankeyChart, SankeyEdgeColor, SankeyLink, SankeyNode, SankeyNodeSort, SankeyPart,
    SankeySelectEvent, SankeySelectFn, compute_sankey_layers,
};
pub use scatter::{
    BubbleChart, ScatterChart, ScatterPart, ScatterPoint, ScatterQuadrant, ScatterSeries,
    compute_linear_regression,
};
pub use slider::{ChartSlider, ChartSliderChangeFn, ChartSliderPart, ChartSliderRange};
pub use sparkline::{
    RingProgress, RingProgressPart, Sparkline, SparklineKind, SparklinePart, TinyArea, TinyColumn,
    TinyLine, TinyRingProgress,
};
pub use stock::{
    CandlestickChart, OhlcBar, StockChart, StockColorScheme, StockPart, StockSelectEvent,
    StockSelectFn,
};
pub use sunburst::{
    SunburstChart, SunburstNode, SunburstPart, SunburstSelectEvent, SunburstSelectFn,
};
pub use theme::{
    ChartColorScale, ChartTheme, chart_palette_10, chart_palette_20, best_contrast_ink,
    chart_palette, compute_nice_bounds, ensure_chart_aa_contrast, format_chart_number,
};
pub use treemap::{
    TreemapChart, TreemapNode, TreemapPart, TreemapSelectEvent, TreemapSelectFn,
};
pub use venn::{
    VennChart, VennIntersection, VennPart, VennSelectEvent, VennSelectFn, VennSet,
    compute_jaccard,
};
pub use violin::{ViolinChart, ViolinDisplayMode, ViolinGroup, ViolinPart, ViolinStats};
pub use word_cloud::{
    WordCloudChart, WordCloudItem, WordCloudMask, WordCloudPart, WordCloudPlacement,
    WordCloudRotation, WordCloudSelectEvent, WordCloudSelectFn, compute_word_cloud_layout,
    compute_word_cloud_layout_with_mask, compute_word_cloud_layout_with_rotation,
    estimate_word_box, point_in_word_cloud_mask,
};

/// Ant Design Charts `Tiny.Ring` alias for [`RingProgress`].
pub type TinyRing = RingProgress;

/// Ant Design Graphs `OrganizationGraph` alias for [`OrganizationChart`].
pub type OrganizationGraph = OrganizationChart;

#[cfg(test)]
mod tests {
    use antd_tokens::theme::AntTheme;
    use antd_tokens::types::contrast_ratio;

    use super::*;
    use super::theme::{chart_surface, chart_tooltip_surface};

    #[test]
    fn nice_bounds_and_contrast_helpers() {
        let (lo, hi, step) = compute_nice_bounds(3.0, 94.0, true, 4);
        assert!(lo <= 0.0 && hi >= 94.0 && step > 0.0);

        for t in [AntTheme::light(), AntTheme::dark()] {
            let bg = chart_surface(&t);
            for c in chart_palette(&t) {
                let safe = ensure_chart_aa_contrast(c, bg, t.dark);
                assert!(contrast_ratio(safe, bg) >= 4.5);
            }
            for c in chart_palette_10(&t) {
                let safe = ensure_chart_aa_contrast(c, bg, t.dark);
                assert!(contrast_ratio(safe, bg) >= 4.5);
            }
            assert_eq!(chart_palette_20(&t).len(), 20);
            let tip = chart_tooltip_surface(&t);
            assert!(tip.a >= 0.999);
            assert!(contrast_ratio(best_contrast_ink(tip), tip) >= 4.5);
        }
    }

    #[test]
    fn format_chart_number_normalizes_zero() {
        assert_eq!(format_chart_number(-0.0001, 1), "0.0");
        assert_eq!(format_chart_number(f64::NAN, 1), "—");
        assert_eq!(format_chart_number(12_500.0, 0), "12.5k");
        assert_eq!(format_chart_number(2_500_000.0, 0), "2.5M");
    }

    #[test]
    fn slider_range_clamps_and_slices_safely() {
        let r = ChartSliderRange::clamped(0.8, 0.2, 0.1);
        assert!((r.start - 0.2).abs() < 1e-4 && (r.end - 0.8).abs() < 1e-4);
        let (lo, hi) = r.slice_indices(20);
        assert!(lo < hi && hi - lo >= 2 && hi <= 20);
    }

    #[test]
    fn geo_point_in_polygon_hits_china_and_world() {
        let world = geo_projection::ProjectedMapCache::builtin(
            GeoRegionScope::World,
            MapProjection::NaturalEarth,
        );
        let bj = MapProjection::NaturalEarth.project(116.41, 39.90);
        assert_eq!(
            world.hit_test_canonical(bj).map(|i| world.features[i].code.as_str()),
            Some("CN")
        );

        let china = geo_projection::ProjectedMapCache::builtin(
            GeoRegionScope::China,
            MapProjection::AlbersChina,
        );
        let sh = MapProjection::AlbersChina.project(121.47, 31.23);
        assert_eq!(
            china.hit_test_canonical(sh).map(|i| china.features[i].code.as_str()),
            Some("310000")
        );
    }
}
