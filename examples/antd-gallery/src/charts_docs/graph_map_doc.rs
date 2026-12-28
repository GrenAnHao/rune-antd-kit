//! Documentation pages for `RelationGraph` (`OrganizationChart`, `MindMap`, `FlowAnalysisGraph`)
//! and offline vector maps (`ChoroplethMap`, `GeoScatterMap`).

use antd_rune::charts::{
    ChoroplethMap, GeoFlyLine, GeoPointDatum, GeoRegionDatum, GeoRegionScope, GeoScatterMap,
    RelationEdge, RelationGraph, RelationGraphMode, RelationNode,
};
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use rune::El;

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::state::GalleryState;

#[inline(never)]
pub fn render_relation_graph(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());

    let root_node = RelationNode::new("ceo", if is_zh { "架构中心" } else { "Core Platform" })
        .subtitle("Ant Design Rune")
        .badge("v1.0.0")
        .metric(if is_zh { "总路由" } else { "Routes" }, "137")
        .metric("Idle", "0 FPS")
        .children(vec![
            RelationNode::new("ui", if is_zh { "UI 引擎组" } else { "UI Engine" })
                .subtitle("Tokens + Primitives")
                .badge("71 Tier-1")
                .metric("Crates", "2")
                .children(vec![
                    RelationNode::new("tokens", "antd-tokens")
                        .subtitle("Light/Dark AA")
                        .metric("Profiles", "4"),
                    RelationNode::new("prim", "antd-primitives")
                        .subtitle("UiCtx & Store")
                        .metric("Shaders", "2"),
                ]),
            RelationNode::new("viz", if is_zh { "可视化组" } else { "Visualization" })
                .subtitle("Plots / Graphs / Maps")
                .badge("12 Routes")
                .metric("Modes", "3")
                .children(vec![
                    RelationNode::new("plots", "Plots")
                        .subtitle("16 Chart Types")
                        .metric("FPS", "0 idle"),
                    RelationNode::new("maps", "Geo Maps")
                        .subtitle("World & China")
                        .metric("Net", "Offline"),
                ]),
        ]);

    let flow_edges = vec![
        RelationEdge::new("ceo", "ui").label("Core"),
        RelationEdge::new("ceo", "viz").label("Charts"),
        RelationEdge::new("ui", "tokens").label("Seed"),
        RelationEdge::new("ui", "prim").label("WGSL"),
        RelationEdge::new("viz", "plots").label("Plots"),
        RelationEdge::new("viz", "maps").label("Poly"),
    ];

    let graph = RelationGraph::new("doc-rel-graph", root_node)
        .title(if is_zh { "关系图谱（切换三种模式 / 折叠子树 / 详情侧卡）" } else { "RelationGraph (3 Modes / Collapse / Detail Card)" })
        .edges(flow_edges)
        .default_mode(RelationGraphMode::OrganizationChart)
        .show_mode_toggle(true)
        .height(350.0)
        .build(cx);

    let demos = vec![
        CodeBoxSpec::new(
            "chart-relation-demo",
            if is_zh { "OrganizationChart / MindMap / FlowAnalysisGraph" } else { "RelationGraph Three Modes" },
            if is_zh {
                "点击节点弹出不透明详情侧卡，点击 +/- 展开或折叠子树，拖拽画布平移（Escape 回滚），支持缩放与重置。"
            } else {
                "Click nodes to open the opaque detail side card, +/- to collapse subtrees, drag canvas to pan (Escape rollback), and zoom/reset."
            },
            "RelationGraph::new(\"rg\", root).show_mode_toggle(true).build(cx)",
            graph,
        )
        .full_width(true),
    ];
    let api = vec![
        ApiRow::new("RelationGraphMode", "OrganizationChart / MindMap / FlowAnalysisGraph", "enum", "OrganizationChart"),
        ApiRow::new("OrganizationChart / MindMap / FlowAnalysisGraph", "Convenience preset builders", "struct", "—"),
        ApiRow::new("Detail Card", "Opaque side card opened on node click", "part", "dismissible"),
    ];
    let tokens = vec![TokenRow::new("RelationGraphPart", "Root / Header / Canvas / DetailCard", "enum", "PartModifiers")];
    render_doc_page(meta, s, cx, false, demos, api, tokens)
}

#[inline(never)]
pub fn render_geo_map(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());

    let choro = ChoroplethMap::new("doc-geo-choro")
        .title(if is_zh { "区域填色分级图（World / China 离线矢量）" } else { "ChoroplethMap (World / China Offline Vector)" })
        .default_scope(GeoRegionScope::World)
        .world_data(vec![
            GeoRegionDatum::new("CN", 96.0),
            GeoRegionDatum::new("US", 88.0),
            GeoRegionDatum::new("EU", 76.0),
            GeoRegionDatum::new("GB", 64.0),
            GeoRegionDatum::new("JP", 68.0),
            GeoRegionDatum::new("IN", 54.0),
            GeoRegionDatum::new("AU", 42.0),
            GeoRegionDatum::new("BR", 36.0),
            GeoRegionDatum::new("CA", 48.0),
            GeoRegionDatum::new("RU", 44.0),
            GeoRegionDatum::new("AFS", 22.0),
            GeoRegionDatum::new("ME", 39.0),
            GeoRegionDatum::new("SEA", 61.0),
        ])
        .china_data(vec![
            GeoRegionDatum::new("EC", 98.0),
            GeoRegionDatum::new("NC", 84.0),
            GeoRegionDatum::new("SC", 80.0),
            GeoRegionDatum::new("CC", 58.0),
            GeoRegionDatum::new("SW", 49.0),
            GeoRegionDatum::new("NE", 38.0),
            GeoRegionDatum::new("NW", 30.0),
            GeoRegionDatum::new("TW", 66.0),
        ])
        .height(290.0)
        .build(cx);

    let scatter = GeoScatterMap::new(
        "doc-geo-scatter",
        vec![
            GeoPointDatum::new("sh", if is_zh { "上海" } else { "Shanghai" }, 121.5, 31.2, 96.0),
            GeoPointDatum::new("bj", if is_zh { "北京" } else { "Beijing" }, 116.4, 39.9, 82.0),
            GeoPointDatum::new("sz", if is_zh { "深圳" } else { "Shenzhen" }, 114.1, 22.5, 78.0),
            GeoPointDatum::new("cd", if is_zh { "成都" } else { "Chengdu" }, 104.1, 30.7, 60.0),
            GeoPointDatum::new("tyo", if is_zh { "东京" } else { "Tokyo" }, 139.7, 35.7, 74.0),
            GeoPointDatum::new("lon", if is_zh { "伦敦" } else { "London" }, -0.1, 51.5, 68.0),
            GeoPointDatum::new("sfo", if is_zh { "旧金山" } else { "San Francisco" }, -122.4, 37.8, 86.0),
            GeoPointDatum::new("sgp", if is_zh { "新加坡" } else { "Singapore" }, 103.8, 1.3, 64.0),
        ],
    )
    .title(if is_zh { "节点气泡与飞线弧线图（GeoScatterMap）" } else { "GeoScatterMap & Fly-Lines" })
    .default_scope(GeoRegionScope::World)
    .fly_lines(vec![
        GeoFlyLine::new(121.5, 31.2, -122.4, 37.8).label("SH→SFO"),
        GeoFlyLine::new(121.5, 31.2, -0.1, 51.5).label("SH→LON"),
        GeoFlyLine::new(121.5, 31.2, 139.7, 35.7).label("SH→TYO"),
        GeoFlyLine::new(116.4, 39.9, 103.8, 1.3).label("BJ→SGP"),
        GeoFlyLine::new(114.1, 22.5, 104.1, 30.7).label("SZ→CD"),
    ])
    .height(280.0)
    .build(cx);

    let demos = vec![
        CodeBoxSpec::new("chart-geo-choro-demo", if is_zh { "ChoroplethMap 区域填色图" } else { "ChoroplethMap" }, if is_zh { "纯 Rust 常量多边形坐标，零外部请求与 GeoJSON 文件，悬停命中多边形显示 Tooltip。" } else { "Pure-Rust constant vector polygons with zero network requests and ray-cast hover tooltips." }, "ChoroplethMap::new(\"m\").world_data(w).china_data(c).build(cx)", choro),
        CodeBoxSpec::new("chart-geo-scatter-demo", if is_zh { "GeoScatterMap 散点飞线图" } else { "GeoScatterMap & Fly-Lines" }, if is_zh { "支持切换世界/中国视野、缩放控件与气泡悬停详情。" } else { "Switch World/China scopes, zoom in/out/reset, and hover bubbles for details." }, "GeoScatterMap::new(\"gm\", pts).fly_lines(lines).build(cx)", scatter),
    ];
    let api = vec![
        ApiRow::new("GeoRegionScope", "World / China offline vector sets", "enum", "World"),
        ApiRow::new("GeoFlyLine", "Curved Bezier arc between (lon, lat) pairs", "struct", "—"),
    ];
    let tokens = vec![TokenRow::new("ChartColorScale", "Sequential / Diverging choropleth ramps", "enum", "SeqBlue")];
    render_doc_page(meta, s, cx, false, demos, api, tokens)
}
