//! Flagship **Data Charts Dashboard** (`chart-dashboard`) uniting plot primitives,
//! KPI `Tiny*` / `RingProgress` indicators, `ChartSlider`, Spider-label `PieDonutChart`,
//! `BarChart` sorting/100%, `Heatmap` Calendar/Matrix, and offline `ChoroplethMap`.

use antd_rune::charts::plot_kit::ChartLegendPosition;
use antd_rune::charts::{
    BarChart, BarSeries, ChartReferenceLine, ChartRegionAnnotation, ChoroplethMap, GeoRegionDatum,
    GeoRegionScope, Heatmap, HeatmapScale, LineAreaChart, LineSeries, PieDonutChart, PieSlice,
    RingProgress, TinyArea, TinyColumn, TinyLine,
};
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use rune::{El, col, el, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page_with_toc};
use crate::state::GalleryState;

#[inline(never)]
pub fn render(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let theme = cx.theme();
    let wide = theme.screens().width >= 1180.0;

    let kpi_card = |title: &str, value: &str, delta: &str, visual: El, col_c: rune::Color| {
        let card_bg = if theme.dark {
            theme.color_bg_elevated
        } else {
            theme.color_bg_container
        };
        el().grow(1.0).min_w(196.0).child(
            col()
                .w_full()
                .padding(14.0)
                .gap(8.0)
                .radius(theme.border_radius_lg)
                .fill(card_bg)
                .border(1.0, theme.color_border_secondary)
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .center_y()
                        .child(text(title.to_owned()).font(theme.font_sm()).color(theme.color_text_secondary))
                        .child(
                            text(delta.to_owned())
                                .font(theme.font_tabular(11.0).lh(14.0))
                                .color(antd_rune::charts::ensure_chart_aa_contrast(col_c, card_bg, theme.dark)),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .center_y()
                        .gap(10.0)
                        .child(text(value.to_owned()).font(theme.font_tabular(20.0).lh(26.0)).color(theme.color_text))
                        .child(visual),
                ),
        )
    };

    let kpis = row()
        .w_full()
        .min_w(0.0)
        .flex_wrap()
        .gap(12.0)
        .child(kpi_card(
            if is_zh { "网关请求 QPS" } else { "Gateway QPS" },
            "48.2k",
            "+14.2%",
            TinyArea::new("dash-sp-qps", vec![28.0, 34.0, 31.0, 39.0, 44.0, 42.0, 49.0, 46.0, 52.0, 48.0])
                .size(96.0, 34.0)
                .color(theme.primary.base)
                .show_extrema(true)
                .build(cx),
            theme.primary.base,
        ))
        .child(kpi_card(
            if is_zh { "P99 响应延迟" } else { "P99 Latency" },
            "18.4ms",
            "-8.6%",
            TinyLine::new("dash-sp-p99", vec![26.0, 24.0, 27.0, 22.0, 20.0, 21.0, 19.0, 18.0, 17.5, 18.4])
                .size(96.0, 34.0)
                .color(theme.success.base)
                .show_extrema(true)
                .build(cx),
            theme.success.base,
        ))
        .child(kpi_card(
            if is_zh { "每分钟任务" } else { "Jobs / min" },
            "1,284",
            "+6.1%",
            TinyColumn::new("dash-sp-jobs", vec![18.0, 26.0, 21.0, 34.0, 28.0, 39.0, 31.0, 42.0, 36.0])
                .size(96.0, 34.0)
                .color(theme.warning.base)
                .show_extrema(true)
                .build(cx),
            theme.warning.base,
        ))
        .child(kpi_card(
            if is_zh { "SLA 达成率" } else { "SLA Target" },
            "99.4%",
            "0 FPS",
            RingProgress::new("dash-ring-sla", 0.94)
                .size(46.0)
                .stroke_width(5.0)
                .color(rune::Color::srgb(0x13C2C2))
                .build(cx),
            rune::Color::srgb(0x13C2C2),
        ));

    let line = LineAreaChart::new(
        "dash-line",
        vec!["00", "02", "04", "06", "08", "10", "12", "14", "16", "18", "20", "22"]
            .into_iter()
            .map(String::from)
            .collect(),
        vec![
            LineSeries::new("req", if is_zh { "吞吐量" } else { "Throughput" }, vec![120.0, 108.0, 96.0, 140.0, 185.0, 224.0, 260.0, 245.0, 238.0, 268.0, 290.0, 214.0])
                .area(true),
            LineSeries::new("cache", if is_zh { "缓存命中" } else { "Cache Hits" }, vec![92.0, 84.0, 78.0, 114.0, 152.0, 190.0, 218.0, 206.0, 204.0, 228.0, 250.0, 186.0])
                .dashed(true),
        ],
    )
    .title(if is_zh { "全天流量与缓存趋势（带 Slider 缩放）" } else { "Traffic & Cache Trend (Zoomable)" })
    .unit("k/m")
    .decimals(0)
    .curve(s.charts.curve_mode)
    .show_curve_toggle(true)
    .show_area_mode_toggle(true)
    .show_slider(true)
    .reference_line(ChartReferenceLine::new(240.0).label(if is_zh { "SLA 阈值" } else { "SLA" }))
    .region_annotation(ChartRegionAnnotation::new(180.0, 240.0).label(if is_zh { "高峰区间" } else { "Peak" }).color(theme.primary.base))
    .height(198.0)
    .on_curve_change::<GalleryState>(|st, m, _| st.charts.curve_mode = m)
    .build(cx);

    let donut = PieDonutChart::new(
        "dash-donut",
        vec![
            PieSlice::new("gpu", "GPU", 420.0),
            PieSlice::new("api", "API", 280.0),
            PieSlice::new("rag", "RAG", 190.0),
            PieSlice::new("io", "IO", 110.0),
        ],
    )
    .title(if is_zh { "算力分布（1px 分隔 + 蜘蛛标签）" } else { "Compute Share (Spider Labels)" })
    .center_label(if is_zh { "总节点" } else { "Nodes" })
    .size(152.0)
    .show_legend(true)
    .legend_position(ChartLegendPosition::Bottom)
    .donut()
    .build(cx);

    let bar = BarChart::new(
        "dash-bar",
        vec!["Mon", "Tue", "Wed", "Thu", "Fri", "Sat"]
            .into_iter()
            .map(String::from)
            .collect(),
        vec![
            BarSeries::new("web", "Web", vec![42.0, 56.0, 61.0, 58.0, 74.0, 48.0]),
            BarSeries::new("desk", "Desktop", vec![34.0, 44.0, 48.0, 52.0, 66.0, 40.0]),
            BarSeries::new("edge", "Edge", vec![18.0, 22.0, 29.0, 24.0, 31.0, 20.0]),
        ],
    )
    .title(if is_zh { "多端活跃（含 100% 堆叠 & 排序）" } else { "Active Clients (Sort & 100%)" })
    .mode(s.charts.bar_mode)
    .show_mode_toggle(true)
    .show_sort_toggle(true)
    .show_background_track(true)
    .height(212.0)
    .on_mode_change::<GalleryState>(|st, m, _| st.charts.bar_mode = m)
    .build(cx);

    let heat = Heatmap::new(
        "dash-heat",
        vec!["00h", "06h", "12h", "18h"].into_iter().map(String::from).collect(),
        vec!["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"].into_iter().map(String::from).collect(),
        vec![
            vec![12.0, 15.0, 18.0, 21.0, 19.0, 28.0, 22.0],
            vec![34.0, 42.0, 39.0, 48.0, 52.0, 31.0, 25.0],
            vec![78.0, 84.0, 91.0, 88.0, 95.0, 62.0, 54.0],
            vec![56.0, 68.0, 74.0, 70.0, 82.0, 76.0, 64.0],
        ],
    )
    .title(if is_zh { "周活跃热力（矩阵 / 日历切换）" } else { "Weekly Activity (Matrix / Calendar)" })
    .show_mode_toggle(true)
    .show_values_toggle(true)
    .scale(HeatmapScale::SequentialBlue)
    .cell_height(44.0)
    .build(cx);

    let map = ChoroplethMap::new("dash-map")
        .title(if is_zh { "全球节点分布（离线矢量）" } else { "Global Node Density (Offline Vector)" })
        .default_scope(GeoRegionScope::World)
        .height(300.0)
        .world_data(vec![
            GeoRegionDatum::new("CN", 96.0),
            GeoRegionDatum::new("US", 84.0),
            GeoRegionDatum::new("DE", 76.0),
            GeoRegionDatum::new("GB", 72.0),
            GeoRegionDatum::new("FR", 68.0),
            GeoRegionDatum::new("JP", 64.0),
            GeoRegionDatum::new("AU", 34.0),
            GeoRegionDatum::new("BR", 29.0),
            GeoRegionDatum::new("IN", 52.0),
            GeoRegionDatum::new("CA", 41.0),
            GeoRegionDatum::new("RU", 38.0),
        ])
        .china_data(vec![
            GeoRegionDatum::new("310000", 98.0),
            GeoRegionDatum::new("110000", 86.0),
            GeoRegionDatum::new("440000", 92.0),
            GeoRegionDatum::new("320000", 80.0),
            GeoRegionDatum::new("330000", 78.0),
            GeoRegionDatum::new("510000", 54.0),
            GeoRegionDatum::new("420000", 58.0),
            GeoRegionDatum::new("210000", 36.0),
            GeoRegionDatum::new("650000", 28.0),
        ])
        .build(cx);

    let mid_row = if wide {
        row()
            .w_full()
            .min_w(0.0)
            .gap(12.0)
            .items_stretch()
            .child(el().grow(1.15).min_w(0.0).child(line))
            .child(el().grow(0.95).min_w(420.0).child(donut))
    } else {
        col().w_full().min_w(0.0).gap(12.0).child(line).child(donut)
    };

    let bot_row = if wide {
        row()
            .w_full()
            .min_w(0.0)
            .gap(12.0)
            .items_stretch()
            .child(el().grow(1.0).min_w(0.0).child(bar))
            .child(el().grow(1.0).min_w(0.0).child(heat))
    } else {
        col().w_full().min_w(0.0).gap(12.0).child(bar).child(heat)
    };

    let board = col()
        .w_full()
        .min_w(0.0)
        .gap(12.0)
        .child(kpis)
        .child(mid_row)
        .child(bot_row)
        .child(map);

    let demos = vec![
        CodeBoxSpec::new(
            "chart-dash-flagship",
            if is_zh { "原生 GPU 数据分析大屏" } else { "Native GPU Analytics Dashboard" },
            if is_zh {
                "统一 10/20 色分类色板、十字准星不透明 Tooltip、图例悬停聚焦、ChartSlider 缩放与离线矢量地图，全静态默认 0 FPS。"
            } else {
                "Unified 10/20-color palette, crosshair opaque tooltips, legend hover focus, ChartSlider zoom, and offline vector maps at strict 0-FPS idle."
            },
            "LineAreaChart::new(\"dash-line\", labels, series).show_slider(true).build(cx)",
            board,
        )
        .full_width(true)
        .compact(true),
    ];

    let api = vec![
        ApiRow::new("chart_palette_10 / 20", "Light/Dark calibrated categorical palettes", "[Color; 10/20]", "theme"),
        ApiRow::new("ChartSlider", "Zero-drift X-axis brush/zoom slider", "widget", "range, preview"),
        ApiRow::new("12 Routes", "Full Plot + Graph + Map suite coverage", "tier2-desktop", "0-FPS idle"),
    ];
    let tokens = vec![
        TokenRow::new("ChartTheme", "Surface, grid, crosshair, AA ink bundle", "struct", "from_theme"),
        TokenRow::new("liquid_shader_spec", "4× RGSS wave shader (static by default)", "ShaderSpec", "builtin"),
    ];
    let page = render_doc_page_with_toc(meta, s, cx, false, demos, api, tokens, false);
    if s.isolate_demo.is_none() {
        let safe_pr = if theme.screens().xl {
            56.0
        } else if theme.screens().md {
            48.0
        } else {
            0.0
        };
        page.pr(safe_pr)
    } else {
        page
    }
}
