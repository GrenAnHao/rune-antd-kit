//! Dedicated **Data Charts** (`数据图表`) documentation group aligned with
//! Native GPU Plot, Graph, and Map visualization suite housing 12 interactive routes.

pub mod components_doc;
pub mod dashboard_doc;
pub mod graph_map_doc;
pub mod plots_part1_doc;
pub mod plots_part2_doc;
pub mod state;

use antd_rune::prelude::*;
use rune::El;

use crate::catalog::ComponentMeta;
use crate::state::GalleryState;

const WHEN_DASH: &[&str] = &[
    "构建数据可视化大屏、运营 BI 看板或遥测分析总览页时",
    "需要同时组合 KPI 迷你图、折线面积、柱状、环形、热力、双轴、K 线与地理分布时",
];
const WHEN_LINE: &[&str] = &[
    "展示时间序列趋势、堆叠/100% 归一化面积、区域标注与 ChartSlider 缩放时",
    "在 KPI 卡片或表格单元格中嵌入 TinyLine / TinyArea / TinyColumn / RingProgress 时",
];
const WHEN_BAR: &[&str] = &[
    "比较分类指标、分组/堆叠/100% 堆叠占比、背景轨道与升降序排行时",
];
const WHEN_PIE: &[&str] = &[
    "展示份额分布与总量构成，复用 4× RGSS circular_arc 与 1px 分隔线及外置蜘蛛折线标签",
];
const WHEN_HEAT: &[&str] = &[
    "直观展示二维矩阵密度或 Calendar 日历热力分布时",
];
const WHEN_DUAL: &[&str] = &[
    "同时展示柱状规模（左 Y 轴）与趋势比率（右 Y 轴），或财务增减瀑布与目标达成子弹图时",
];
const WHEN_RADAR: &[&str] = &[
    "进行多维能力评估、四象限气泡分布分析或五数概括箱线离群检测时",
];
const WHEN_ROSE: &[&str] = &[
    "展示极坐标玫瑰对比、阶段转化率漏斗、水波球百分比与同心玉珏图时",
];
const WHEN_TREE: &[&str] = &[
    "展示层级占比下钻矩形树图或跨节点流向守恒桑基图时",
];
const WHEN_STOCK: &[&str] = &[
    "展示金融 OHLC 蜡烛图 K 线、MA5/MA10 均线、成交量副图与区间缩放时",
];
const WHEN_GRAPH: &[&str] = &[
    "展示组织架构树、双向思维导图或流向分析 DAG 并支持折叠与详情侧卡时",
];
const WHEN_MAP: &[&str] = &[
    "在离线纯 Rust 矢量地图上展示世界/中国区域填色分级或航线飞线散点分布时",
];

/// The 12 **Data Charts** documentation routes (Tier-2 native desktop extension suite).
pub const CHART_SUITES: [ComponentMeta; 12] = [
    ComponentMeta {
        slug: "chart-dashboard",
        en: "Charts Dashboard",
        zh: "数据大屏总览",
        category: "charts",
        version_tag: Some("New"),
        summary: "全面对标 ant-design-charts 的旗舰级原生 GPU 可视化大屏：联动 Sparkline / RingProgress、LineArea、Bar、PieDonut、Heatmap 与地图指标。",
        when_to_use: WHEN_DASH,
        keywords: "charts dashboard bi analytics kpi plot graph map",
    },
    ComponentMeta {
        slug: "chart-line-area",
        en: "LineArea & Sparkline",
        zh: "折线面积与迷你图",
        category: "charts",
        version_tag: None,
        summary: "支持平滑/折线/阶梯、堆叠/100% 归一化面积、多参考线与区域标注、ChartSlider 缩放，以及 TinyLine/TinyArea/TinyColumn/RingProgress。",
        when_to_use: WHEN_LINE,
        keywords: "line area stacked normalized slider sparkline tiny ring progress",
    },
    ComponentMeta {
        slug: "chart-bar",
        en: "Bar & Column",
        zh: "柱状与条形图",
        category: "charts",
        version_tag: None,
        summary: "分组/堆叠/100% 百分比堆叠柱状图（ColumnChart 别名）、背景轨道条、升/降序排序开关与图例悬停聚焦。",
        when_to_use: WHEN_BAR,
        keywords: "bar column chart grouped stacked percent sort track",
    },
    ComponentMeta {
        slug: "chart-pie-donut",
        en: "Pie & Donut",
        zh: "饼图与环形图",
        category: "charts",
        version_tag: None,
        summary: "1px 背景色分隔线、外置防重叠蜘蛛折线百分比标签（Spider Labels）、点击/悬停扇区外移高亮与暗黑冷启动首帧 CPU 回退。",
        when_to_use: WHEN_PIE,
        keywords: "pie donut spider label leader line circular_arc",
    },
    ComponentMeta {
        slug: "chart-heatmap",
        en: "Heatmap & Calendar",
        zh: "矩阵与日历热力图",
        category: "charts",
        version_tag: None,
        summary: "支持 Matrix 矩阵模式与 Calendar 贡献日历模式切换，内置 Sequential / Diverging 色阶与 AA 反色文字。",
        when_to_use: WHEN_HEAT,
        keywords: "heatmap calendar matrix sequential diverging",
    },
    ComponentMeta {
        slug: "chart-dual-bullet-waterfall",
        en: "DualAxes, Waterfall & Bullet",
        zh: "双轴·瀑布·子弹图",
        category: "charts",
        version_tag: Some("New"),
        summary: "双 Y 轴柱线组合图、期初/增减/合计自动累加瀑布图（带连接虚线）以及定性区间目标子弹图。",
        when_to_use: WHEN_DUAL,
        keywords: "dual axes combo waterfall bullet target range",
    },
    ComponentMeta {
        slug: "chart-radar-scatter-box",
        en: "Radar, Scatter & Box",
        zh: "雷达·散点·箱线图",
        category: "charts",
        version_tag: Some("New"),
        summary: "多边形/圆形网格雷达图、四象限三维气泡散点图（BubbleChart 别名）与五数概括箱线图（含异常值）。",
        when_to_use: WHEN_RADAR,
        keywords: "radar spider scatter bubble quadrant box plot quartile outlier",
    },
    ComponentMeta {
        slug: "chart-rose-funnel-liquid",
        en: "Rose, Funnel, Liquid & Radial",
        zh: "玫瑰·漏斗·水波·玉珏",
        category: "charts",
        version_tag: Some("New"),
        summary: "南丁格尔玫瑰图、相邻转化率箭头漏斗图、默认静止 0 FPS 的双波浪水波球与 4× RGSS 同心玉珏图。",
        when_to_use: WHEN_ROSE,
        keywords: "rose funnel conversion liquid wave radial bar jade",
    },
    ComponentMeta {
        slug: "chart-treemap-sankey",
        en: "Treemap & Sankey",
        zh: "矩形树图与桑基图",
        category: "charts",
        version_tag: Some("New"),
        summary: "纯 Rust Squarified 布局可下钻矩形树图（面包屑返回）与三次贝塞尔流带路径高亮桑基图。",
        when_to_use: WHEN_TREE,
        keywords: "treemap squarified drilldown breadcrumb sankey flow ribbon",
    },
    ComponentMeta {
        slug: "chart-stock",
        en: "Stock / Candlestick",
        zh: "金融 K 线图",
        category: "charts",
        version_tag: Some("New"),
        summary: "OHLC 蜡烛图（红涨绿跌/绿涨红跌切换）、MA5/MA10 均线开关、底部成交量副图与联动 ChartSlider 区间缩放。",
        when_to_use: WHEN_STOCK,
        keywords: "stock candlestick kline ohlc ma5 ma10 volume slider",
    },
    ComponentMeta {
        slug: "chart-relation-graph",
        en: "RelationGraph",
        zh: "关系图谱",
        category: "charts",
        version_tag: Some("New"),
        summary: "对标 @ant-design/graphs：一键切换组织架构树、双向思维导图与流向分析 DAG，支持折叠、平移缩放与详情侧卡。",
        when_to_use: WHEN_GRAPH,
        keywords: "relation graph organization chart mind map flow analysis dag",
    },
    ComponentMeta {
        slug: "chart-geo-map",
        en: "Choropleth & GeoScatter",
        zh: "离线矢量地图",
        category: "charts",
        version_tag: Some("New"),
        summary: "对标 @ant-design/maps：内置纯 Rust 世界与中国多边形，支持区域填色分级、散点气泡与飞线弧线，零网络请求且静止 0 FPS。",
        when_to_use: WHEN_MAP,
        keywords: "map geo choropleth scatter flyline world china offline",
    },
];

pub fn is_charts_slug(slug: &str) -> bool {
    find_charts_meta(slug).is_some()
}

pub fn find_charts_meta(slug: &str) -> Option<&'static ComponentMeta> {
    CHART_SUITES.iter().find(|m| m.slug == slug)
}

#[inline(never)]
pub fn render_charts_doc(slug: &str, s: &GalleryState, cx: &UiCtx) -> El {
    let meta = find_charts_meta(slug).unwrap_or(&CHART_SUITES[0]);
    match meta.slug {
        "chart-dashboard" => dashboard_doc::render(meta, s, cx),
        "chart-line-area" => components_doc::render_line_area(meta, s, cx),
        "chart-bar" => components_doc::render_bar(meta, s, cx),
        "chart-pie-donut" => components_doc::render_pie_donut(meta, s, cx),
        "chart-heatmap" => components_doc::render_heatmap(meta, s, cx),
        "chart-dual-bullet-waterfall" => plots_part1_doc::render_dual_bullet_waterfall(meta, s, cx),
        "chart-radar-scatter-box" => plots_part1_doc::render_radar_scatter_box(meta, s, cx),
        "chart-rose-funnel-liquid" => plots_part1_doc::render_rose_funnel_liquid(meta, s, cx),
        "chart-treemap-sankey" => plots_part2_doc::render_treemap_sankey(meta, s, cx),
        "chart-stock" => plots_part2_doc::render_stock(meta, s, cx),
        "chart-relation-graph" => graph_map_doc::render_relation_graph(meta, s, cx),
        _ => graph_map_doc::render_geo_map(meta, s, cx),
    }
}
