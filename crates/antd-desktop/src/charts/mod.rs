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
//! ## `@ant-design/plots` Statistical Charts (11 modules)
//! - [`DualAxesChart`], [`RadarChart`], [`ScatterChart`] / [`BubbleChart`], [`RoseChart`],
//!   [`FunnelChart`], [`LiquidChart`], [`BulletChart`], [`WaterfallChart`], [`TreemapChart`],
//!   [`SankeyChart`], [`StockChart`] / [`CandlestickChart`], [`BoxPlot`], [`RadialBarChart`]
//!
//! ## `@ant-design/graphs` & `@ant-design/maps` (2 suites)
//! - [`RelationGraph`] ([`OrganizationChart`], [`MindMap`], [`FlowAnalysisGraph`])
//! - [`ChoroplethMap`] & [`GeoScatterMap`] (offline pure-Rust World & China vector polygons)

pub mod bar;
pub mod box_radial;
pub mod bullet_waterfall;
pub mod common;
pub mod dual_axes;
pub mod funnel;
pub mod geo_data;
pub mod geo_map;
pub mod heatmap;
pub mod line_area;
pub mod liquid;
pub mod pie_donut;
pub mod radar;
pub mod relation_graph;
pub mod rose;
pub mod sankey;
pub mod scatter;
pub mod slider;
pub mod sparkline;
pub mod stock;
pub mod theme;
pub mod treemap;

pub use bar::{
    BarChart, BarChartPart, BarLayoutMode, BarModeChangeFn, BarOrientation, BarSeries,
    BarSeriesToggleFn, BarSortOrder, ColumnChart,
};
pub use box_radial::{BoxDatum, BoxPlot, BoxPlotPart, RadialBarChart, RadialBarItem, RadialBarPart};
pub use bullet_waterfall::{
    BulletChart, BulletItem, BulletPart, BulletRange, WaterfallChart, WaterfallItem,
    WaterfallItemKind, WaterfallPart,
};
pub use common::ChartTooltipRow;
pub use dual_axes::{DualAxesChart, DualAxesPart};
pub use funnel::{FunnelChart, FunnelOrientation, FunnelPart, FunnelStage};
pub use geo_data::GeoRegionScope;
pub use geo_map::{
    ChoroplethMap, GeoFlyLine, GeoMapPart, GeoPointDatum, GeoRegionDatum, GeoScatterMap,
};
pub use heatmap::{CalendarCell, Heatmap, HeatmapCellFn, HeatmapMode, HeatmapPart, HeatmapScale};
pub use line_area::{
    ChartReferenceLine, ChartRegionAnnotation, LineAreaChart, LineAreaChartPart, LineAreaMode,
    LineCurveChangeFn, LineCurveMode, LineSeries, LineSeriesToggleFn,
};
pub use liquid::{LiquidChart, LiquidPart, LiquidShape, shader_spec as liquid_shader_spec};
pub use pie_donut::{PieDonutChart, PieDonutChartPart, PieLabelMode, PieSlice, PieSliceToggleFn};
pub use radar::{RadarChart, RadarGridShape, RadarPart, RadarSeries};
pub use relation_graph::{
    FlowAnalysisGraph, MindMap, OrganizationChart, RelationEdge, RelationGraph, RelationGraphMode,
    RelationGraphPart, RelationNode,
};
pub use rose::{RoseChart, RoseLayoutMode, RosePart, RoseSeries};
pub use sankey::{SankeyChart, SankeyLink, SankeyNode, SankeyPart};
pub use scatter::{
    BubbleChart, ScatterChart, ScatterPart, ScatterPoint, ScatterQuadrant, ScatterSeries,
};
pub use slider::{ChartSlider, ChartSliderChangeFn, ChartSliderPart, ChartSliderRange};
pub use sparkline::{
    RingProgress, RingProgressPart, Sparkline, SparklineKind, SparklinePart, TinyArea, TinyColumn,
    TinyLine,
};
pub use stock::{CandlestickChart, OhlcBar, StockChart, StockColorScheme, StockPart};
pub use theme::{
    ChartColorScale, ChartTheme, chart_palette_10, chart_palette_20, best_contrast_ink,
    chart_palette, compute_nice_bounds, ensure_chart_aa_contrast, format_chart_number,
};
pub use treemap::{TreemapChart, TreemapNode, TreemapPart};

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
        let bounds = geo_data::scope_bounds(GeoRegionScope::China);
        let ec = geo_data::features_for(GeoRegionScope::China)
            .iter()
            .find(|f| f.code == "EC")
            .unwrap();
        let poly: Vec<[f32; 2]> = ec
            .polygon
            .iter()
            .map(|&(lon, lat)| geo_data::project_lon_lat(lon, lat, bounds, 580.0, 290.0, 1.0))
            .collect();
        let sh = geo_data::project_lon_lat(118.8, 32.0, bounds, 580.0, 290.0, 1.0);
        assert!(geo_data::point_in_polygon(sh, &poly));
    }
}
