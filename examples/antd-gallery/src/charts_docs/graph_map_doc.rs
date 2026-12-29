//! Documentation page for offline vector maps (`ChoroplethMap`, `GeoScatterMap`).

use antd_rune::charts::{
    ChoroplethMap, DotMap, GeoFlyLine, GeoPointDatum, GeoRegionDatum, GeoRegionScope, GeoScatterMap,
};
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use rune::El;

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::state::GalleryState;

#[inline(never)]
pub fn render_geo_map(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    use antd_rune::charts::geo_map::{GeoClassifyMode, GeoColorRamp};

    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());

    let choro = ChoroplethMap::new("doc-geo-choro")
        .title(if is_zh {
            "区域填色分级图（Natural Earth 世界 / Albers 中国 34 省 + 南海诸岛附图）"
        } else {
            "ChoroplethMap (Natural Earth World / Albers China 34 Provinces + SCS Inset)"
        })
        .default_scope(GeoRegionScope::World)
        .show_projection_toggle(true)
        .show_classify_toggle(true)
        .show_palette_toggle(true)
        .show_labels_toggle(true)
        .unit(if is_zh { " 节点" } else { " nodes" })
        .world_data(vec![
            GeoRegionDatum::new("CN", 98.0),
            GeoRegionDatum::new("US", 94.0),
            GeoRegionDatum::new("DE", 82.0),
            GeoRegionDatum::new("GB", 79.0),
            GeoRegionDatum::new("FR", 74.0),
            GeoRegionDatum::new("JP", 86.0),
            GeoRegionDatum::new("KR", 77.0),
            GeoRegionDatum::new("IN", 68.0),
            GeoRegionDatum::new("AU", 62.0),
            GeoRegionDatum::new("CA", 70.0),
            GeoRegionDatum::new("BR", 55.0),
            GeoRegionDatum::new("RU", 58.0),
            GeoRegionDatum::new("IT", 64.0),
            GeoRegionDatum::new("ES", 59.0),
            GeoRegionDatum::new("NL", 71.0),
            GeoRegionDatum::new("SE", 63.0),
            GeoRegionDatum::new("CH", 69.0),
            GeoRegionDatum::new("PL", 49.0),
            GeoRegionDatum::new("NO", 54.0),
            GeoRegionDatum::new("MX", 46.0),
            GeoRegionDatum::new("AR", 34.0),
            GeoRegionDatum::new("CL", 32.0),
            GeoRegionDatum::new("ZA", 39.0),
            GeoRegionDatum::new("EG", 28.0),
            GeoRegionDatum::new("NG", 21.0),
            GeoRegionDatum::new("SA", 52.0),
            GeoRegionDatum::new("AE", 66.0),
            GeoRegionDatum::new("TR", 44.0),
            GeoRegionDatum::new("ID", 51.0),
            GeoRegionDatum::new("TH", 47.0),
            GeoRegionDatum::new("VN", 43.0),
            GeoRegionDatum::new("NZ", 36.0),
        ])
        .china_data(vec![
            GeoRegionDatum::new("110000", 92.0),
            GeoRegionDatum::new("120000", 62.0),
            GeoRegionDatum::new("130000", 54.0),
            GeoRegionDatum::new("140000", 38.0),
            GeoRegionDatum::new("150000", 31.0),
            GeoRegionDatum::new("210000", 48.0),
            GeoRegionDatum::new("220000", 33.0),
            GeoRegionDatum::new("230000", 35.0),
            GeoRegionDatum::new("310000", 96.0),
            GeoRegionDatum::new("320000", 88.0),
            GeoRegionDatum::new("330000", 86.0),
            GeoRegionDatum::new("340000", 58.0),
            GeoRegionDatum::new("350000", 69.0),
            GeoRegionDatum::new("360000", 46.0),
            GeoRegionDatum::new("370000", 78.0),
            GeoRegionDatum::new("410000", 56.0),
            GeoRegionDatum::new("420000", 67.0),
            GeoRegionDatum::new("430000", 60.0),
            GeoRegionDatum::new("440000", 98.0),
            GeoRegionDatum::new("450000", 41.0),
            GeoRegionDatum::new("460000", 44.0),
            GeoRegionDatum::new("500000", 64.0),
            GeoRegionDatum::new("510000", 74.0),
            GeoRegionDatum::new("520000", 36.0),
            GeoRegionDatum::new("530000", 42.0),
            GeoRegionDatum::new("540000", 14.0),
            GeoRegionDatum::new("610000", 57.0),
            GeoRegionDatum::new("620000", 26.0),
            GeoRegionDatum::new("630000", 18.0),
            GeoRegionDatum::new("640000", 22.0),
            GeoRegionDatum::new("650000", 29.0),
            GeoRegionDatum::new("710000", 72.0),
            GeoRegionDatum::new("810000", 84.0),
            GeoRegionDatum::new("820000", 52.0),
        ])
        .height(420.0)
        .build(cx);

    let dot_points = vec![
        GeoPointDatum::new("bj", if is_zh { "北京" } else { "Beijing" }, 116.41, 39.90, 92.0),
        GeoPointDatum::new("sh", if is_zh { "上海" } else { "Shanghai" }, 121.47, 31.23, 98.0),
        GeoPointDatum::new("sz", if is_zh { "深圳" } else { "Shenzhen" }, 114.06, 22.54, 86.0),
        GeoPointDatum::new("cd", if is_zh { "成都" } else { "Chengdu" }, 104.07, 30.67, 64.0),
        GeoPointDatum::new("tpe", if is_zh { "台北" } else { "Taipei" }, 121.56, 25.03, 72.0),
        GeoPointDatum::new("hk", if is_zh { "香港" } else { "Hong Kong" }, 114.17, 22.32, 82.0),
        GeoPointDatum::new("tyo", if is_zh { "东京" } else { "Tokyo" }, 139.69, 35.69, 88.0),
        GeoPointDatum::new("sgp", if is_zh { "新加坡" } else { "Singapore" }, 103.82, 1.35, 76.0),
        GeoPointDatum::new("lon", if is_zh { "伦敦" } else { "London" }, -0.13, 51.51, 80.0),
        GeoPointDatum::new("fra", if is_zh { "法兰克福" } else { "Frankfurt" }, 8.68, 50.11, 74.0),
        GeoPointDatum::new("nyc", if is_zh { "纽约" } else { "New York" }, -74.01, 40.71, 90.0),
        GeoPointDatum::new("sfo", if is_zh { "旧金山" } else { "San Francisco" }, -122.42, 37.77, 87.0),
        GeoPointDatum::new("syd", if is_zh { "悉尼" } else { "Sydney" }, 151.21, -33.87, 62.0),
        GeoPointDatum::new("sao", if is_zh { "圣保罗" } else { "São Paulo" }, -46.63, -23.55, 58.0),
        GeoPointDatum::new("dxb", if is_zh { "迪拜" } else { "Dubai" }, 55.27, 25.20, 68.0),
    ];

    let scatter = GeoScatterMap::new("doc-geo-scatter", dot_points.clone())
    .title(if is_zh {
        "全球骨干节点与航线飞线图（GeoScatterMap）"
    } else {
        "GeoScatterMap & Global Hub Fly-Lines"
    })
    .default_scope(GeoRegionScope::World)
    .show_projection_toggle(true)
    .show_labels_toggle(true)
    .default_animated(false)
    .show_animation_toggle(true)
    .unit(" Gbps")
    .fly_lines(vec![
        GeoFlyLine::new(121.47, 31.23, -122.42, 37.77).label("SH → SFO").value(148.0),
        GeoFlyLine::new(121.47, 31.23, -0.13, 51.51).label("SH → LON").value(126.0),
        GeoFlyLine::new(121.47, 31.23, 8.68, 50.11).label("SH → FRA").value(112.0),
        GeoFlyLine::new(121.47, 31.23, 139.69, 35.69).label("SH → TYO").value(164.0),
        GeoFlyLine::new(116.41, 39.90, -74.01, 40.71).label("BJ → NYC").value(132.0),
        GeoFlyLine::new(116.41, 39.90, 55.27, 25.20).label("BJ → DXB").value(84.0),
        GeoFlyLine::new(114.06, 22.54, 103.82, 1.35).label("SZ → SGP").value(142.0),
        GeoFlyLine::new(114.06, 22.54, 151.21, -33.87).label("SZ → SYD").value(91.0),
        GeoFlyLine::new(-74.01, 40.71, -46.63, -23.55).label("NYC → SAO").value(76.0),
        GeoFlyLine::new(116.41, 39.90, 121.47, 31.23).label("BJ → SH").value(240.0),
        GeoFlyLine::new(116.41, 39.90, 104.07, 30.67).label("BJ → CD").value(118.0),
        GeoFlyLine::new(121.47, 31.23, 114.06, 22.54).label("SH → SZ").value(210.0),
        GeoFlyLine::new(114.06, 22.54, 114.17, 22.32).label("SZ → HK").value(195.0),
        GeoFlyLine::new(121.47, 31.23, 121.56, 25.03).label("SH → TPE").value(138.0),
    ])
    .height(410.0)
    .build(cx);

    let dot_map = DotMap::new("doc-dot-map", dot_points)
        .title(if is_zh {
            "DotMap 点地图（默认静止 0 FPS · 按需开启涟漪）"
        } else {
            "DotMap (Default 0 FPS Idle · On-Demand Ripple)"
        })
        .default_scope(GeoRegionScope::World)
        .show_scope_toggle(true)
        .show_projection_toggle(true)
        .show_palette_toggle(true)
        .show_labels_toggle(true)
        .default_ripple(false)
        .show_ripple_toggle(true)
        .size_range(5.0, 15.0)
        .unit(" Gbps")
        .height(390.0)
        .build(cx);

    let demos = vec![
        CodeBoxSpec::new(
            "chart-geo-choro-demo",
            if is_zh { "ChoroplethMap 离线矢量填色图" } else { "ChoroplethMap" },
            if is_zh {
                "三层解耦离线矢量架构：不透明描边底图缓存 + LiveShape 悬停/选中高亮 + 16×8 空间网格与解耦 Tooltip。支持投影切换（NE / Mercator / Equirectangular / Albers）、分级模式（线性 / 分位 / 阈值）、配色方案（蓝 / 翠紫 / 暖橙 / 青绿）、无重叠标签、滚轮缩放（0.8×–8.0×）与拖拽平移（Escape 回滚）。"
            } else {
                "3-layer decoupled offline vector architecture: cached opaque-stroke basemap + LiveShape hover/selection overlay + 16×8 spatial grid and decoupled Tooltip. Supports projection switching (NE / Mercator / Equirectangular / Albers), classification modes (Linear / Quantile / Threshold), calibrated color ramps (AntBlue / Viridis / Warm / Teal), collision-free labels, wheel zoom (0.8×–8.0×), and drag pan (Escape rollback)."
            },
            "ChoroplethMap::new(\"m\").classify_mode(GeoClassifyMode::Quantile).color_ramp(GeoColorRamp::Viridis).show_projection_toggle(true).show_labels_toggle(true).build(cx)",
            choro,
        )
        .full_width(true),
        CodeBoxSpec::new(
            "chart-geo-scatter-demo",
            if is_zh { "GeoScatterMap 全球节点与飞线图" } else { "GeoScatterMap & Fly-Lines" },
            if is_zh {
                "复用三层解耦底图与独立 LiveShape 飞线/气泡层（不透明描边命中零三角化快路径），支持投影切换、无重叠城市标签、城市/航线悬停详情及可选独立脉冲层（默认静止 0 FPS）。"
            } else {
                "Reuses the decoupled basemap with a separate opaque-stroke LiveShape fly-line/bubble layer, projection switcher, collision-free city labels, point/route hover tooltips, and isolated optional pulse rings (default static 0 FPS)."
            },
            "GeoScatterMap::new(\"gm\", pts).fly_lines(lines).show_projection_toggle(true).show_labels_toggle(true).default_animated(false).show_animation_toggle(true).build(cx)",
            scatter,
        )
        .full_width(true),
        CodeBoxSpec::new(
            "chart-dot-map-demo",
            if is_zh { "DotMap 点地图" } else { "DotMap" },
            if is_zh {
                "按值域线性映射圆点半径与色带，支持世界/中国范围切换、点击选中高亮环及按需涟漪动画开关（默认 ripple = false 保持 0 FPS 静止）。"
            } else {
                "Maps point values to dot radius and calibrated color ramps with World/China scope toggle, click selection ring, and on-demand ripple animation toggle (ripple = false by default for strict 0 FPS idle)."
            },
            "DotMap::new(\"doc-dot-map\", pts).show_scope_toggle(true).show_ripple_toggle(true).default_ripple(false).build(cx)",
            dot_map,
        )
        .full_width(true),
    ];
    let api = vec![
        ApiRow::new("GeoRegionScope", "World (175 countries) / China (34 provinces + SCS inset)", "enum", "World"),
        ApiRow::new("MapProjection", "NaturalEarth / AlbersChina / Equirectangular / Mercator", "enum", "auto"),
        ApiRow::new("GeoClassifyMode", "Linear / Quantile / Threshold(Vec<f64>)", "enum", "Linear"),
        ApiRow::new("GeoColorRamp", "AntBlue / Viridis / Warm / Teal (Light/Dark calibrated)", "enum", "AntBlue"),
        ApiRow::new("show_labels / show_labels_toggle", "Greedy screen-space AABB collision-free region labels", "bool", "false"),
        ApiRow::new("GeoMapData::from_geojson", "Offline GeoJSON FeatureCollection parser (Polygon & MultiPolygon)", "fn", "Result"),
        ApiRow::new("on_select", "Callback receiving GeoRegionSelectEvent / GeoPointSelectEvent", "fn", "None"),
        ApiRow::new("DotMap", "Scaled point map with show_ripple_toggle (default 0 FPS) & scope toggle", "struct", "—"),
        ApiRow::new("GeoFlyLine", "Curved Bezier arc between (lon, lat) pairs with optional label/value", "struct", "—"),
    ];
    let _ = (GeoClassifyMode::Linear, GeoColorRamp::AntBlue);
    let tokens = vec![
        TokenRow::new("ChartColorScale", "5-stop Sequential / Diverging choropleth ramps", "enum", "SequentialBlue"),
        TokenRow::new("GeoMapPart", "Root / Header / Plot / Tooltip / Legend", "enum", "PartModifiers"),
    ];
    render_doc_page(meta, s, cx, false, demos, api, tokens)
}
