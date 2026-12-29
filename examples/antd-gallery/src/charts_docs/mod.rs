//! Dedicated **Data Charts** (`数据图表`) documentation group aligned with
//! Native GPU Plot, Graph, and Map visualization suite housing 20 interactive routes.

pub mod components_doc;
pub mod dashboard_doc;
pub mod graph_map_doc;
pub mod graphs_ext_doc;
pub mod hier_flow_doc;
pub mod interactions_doc;
pub mod plots_part1_doc;
pub mod plots_part2_doc;
pub mod polar_text_doc;
pub mod stat_plots_doc;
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
const WHEN_VIOLIN_HIST: &[&str] = &[
    "比较分组样本的核密度分布形态、双峰特征与内嵌 IQR 五数概括时",
    "对原始连续样本执行 Sturges / Freedman-Diaconis 自动分箱并叠加密度曲线时",
];
const WHEN_BIDIR_MIX: &[&str] = &[
    "使用背靠背对称条形图对比左右两类人群、阶段或指标差值时",
    "在一个多视图容器中组合多个图表、切换布局或聚焦放大单个视图时",
];
const WHEN_GAUGE_VENN: &[&str] = &[
    "用 240° 圆弧仪表盘（标准/刻度表模式）直观呈现 SLA 或 KPI 达成水位时",
    "用 2 集 / 3 集韦恩图展示集合规模、交集重叠与 Jaccard 相似占比时",
];
const WHEN_WORD_PACK: &[&str] = &[
    "使用确定性阿基米德螺旋防碰撞算法展示中英文热词权重分布时",
    "在多层圆堆积图中以等比圆面积对比层级结构并逐级下钻时",
];
const WHEN_SUN_CHORD: &[&str] = &[
    "用多层同心扇环旭日图展示层级占比并支持点击扇环下钻与路径高亮时",
    "用圆形和弦图展示跨区域/跨服务之间的对称或有向流量矩阵时",
];
const WHEN_TREE_GRAPHS: &[&str] = &[
    "用缩进树图展示目录/依赖层级并支持 LR/RL/H 方向切换与折叠统计时",
    "用鱼骨因果图复盘根因，或用生态/聚类树图对齐终端叶子节点并切换径向布局时",
];
const WHEN_NETWORK: &[&str] = &[
    "展示含环路、多社区分组、平行边与有向权重的复杂关系网络拓扑时",
    "支持力导向/环形/径向布局切换、一跳邻域高亮、非桥节点折叠与详情侧卡时",
];
const WHEN_INTERACTIONS: &[&str] = &[
    "展示跨图表双向提示框联动（ChartLinkGroup）、默认选中/默认提示与实时事件日志时",
    "集中回放入场动画（growInX / scaleInY / sectorIn / zoomIn / gaugeSweep）与丰富图形标注复合视图时",
];

/// The 20 **Data Charts** documentation routes (Tier-2 native desktop extension suite).
pub const CHART_SUITES: [ComponentMeta; 20] = [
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
    ComponentMeta {
        slug: "chart-violin-histogram",
        en: "Violin & Histogram",
        zh: "小提琴与直方图",
        category: "charts",
        version_tag: Some("New"),
        summary: "对标 @ant-design/plots：高斯 KDE 小提琴分布图（含内嵌箱线与 Silverman 带宽）与多策略自动分箱直方图（频数/密度 + 拟合曲线）。",
        when_to_use: WHEN_VIOLIN_HIST,
        keywords: "violin kde histogram sturges freedman diaconis density distribution",
    },
    ComponentMeta {
        slug: "chart-bidirectional-mix",
        en: "Bidirectional, Mix & Tiny",
        zh: "对称条形·组合·迷你进度",
        category: "charts",
        version_tag: Some("New"),
        summary: "对标 @ant-design/plots：背靠背对称条形图、支持布局切换与单图聚焦的 MixChart 多视图容器，以及 TinyProgress / TinyRing 五件套。",
        when_to_use: WHEN_BIDIR_MIX,
        keywords: "bidirectional bar symmetric mix multi view tiny progress ring",
    },
    ComponentMeta {
        slug: "chart-gauge-venn",
        en: "Gauge & Venn",
        zh: "仪表盘与韦恩图",
        category: "charts",
        version_tag: Some("New"),
        summary: "对标 @ant-design/plots：1:1 圆弧 240° 指针仪表盘（Standard/Meter 模式）与解析布局 2/3 集韦恩图（交集高亮与 Jaccard 指标）。",
        when_to_use: WHEN_GAUGE_VENN,
        keywords: "gauge meter dial kpi venn set intersection jaccard",
    },
    ComponentMeta {
        slug: "chart-wordcloud-packing",
        en: "WordCloud & CirclePacking",
        zh: "词云与圆堆积图",
        category: "charts",
        version_tag: Some("New"),
        summary: "对标 @ant-design/plots：中英文宽度感知阿基米德螺旋防碰撞词云与可下钻递归前链圆堆积图（1:1 真圆，静止 0 FPS）。",
        when_to_use: WHEN_WORD_PACK,
        keywords: "word cloud spiral collision circle packing drilldown hierarchy",
    },
    ComponentMeta {
        slug: "chart-sunburst-chord",
        en: "Sunburst & Chord",
        zh: "旭日图与和弦图",
        category: "charts",
        version_tag: Some("New"),
        summary: "对标 @ant-design/plots：多层同心扇环旭日图（点击下钻/面包屑/祖先路径高亮）与支持有向/对称模式的圆形和弦流向图。",
        when_to_use: WHEN_SUN_CHORD,
        keywords: "sunburst chord ribbon flow hierarchy drilldown",
    },
    ComponentMeta {
        slug: "chart-tree-graphs",
        en: "Indented, Fishbone & Dendrogram",
        zh: "缩进树·鱼骨·聚类树",
        category: "charts",
        version_tag: Some("New"),
        summary: "对标 @ant-design/graphs：缩进树图（LR/RL/H + 折叠计数）、石川鱼骨因果图与叶节点严格对齐的聚类树图（水平/垂直/径向）。",
        when_to_use: WHEN_TREE_GRAPHS,
        keywords: "indented tree fishbone ishikawa dendrogram cluster radial graph",
    },
    ComponentMeta {
        slug: "chart-network-graph",
        en: "NetworkGraph",
        zh: "关系网络图",
        category: "charts",
        version_tag: Some("New"),
        summary: "对标 @ant-design/graphs：确定性力导向/环形/径向关系网络图，支持平行曲边、一跳邻域高亮、非桥节点折叠、平移缩放与详情侧卡。",
        when_to_use: WHEN_NETWORK,
        keywords: "network graph force directed circular radial bridge topology",
    },
    ComponentMeta {
        slug: "chart-interactions",
        en: "Interactions & Animations",
        zh: "图表动画与高级交互",
        category: "charts",
        version_tag: Some("New"),
        summary: "全面演示 Ant Design Charts 交互与动效体系：跨图表双向联动（ChartLinkGroup）、elementSelect 默认选中与事件日志、六类入场动画回放台、平滑滑翔 Tooltip 以及标注复合视图。",
        when_to_use: WHEN_INTERACTIONS,
        keywords: "interaction animation link group tooltip replay annotation mix state select hover",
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
        "chart-relation-graph" => graphs_ext_doc::render_relation_graph(meta, s, cx),
        "chart-geo-map" => graph_map_doc::render_geo_map(meta, s, cx),
        "chart-violin-histogram" => stat_plots_doc::render_violin_histogram(meta, s, cx),
        "chart-bidirectional-mix" => stat_plots_doc::render_bidirectional_mix(meta, s, cx),
        "chart-gauge-venn" => polar_text_doc::render_gauge_venn(meta, s, cx),
        "chart-wordcloud-packing" => polar_text_doc::render_wordcloud_packing(meta, s, cx),
        "chart-sunburst-chord" => hier_flow_doc::render_sunburst_chord(meta, s, cx),
        "chart-tree-graphs" => graphs_ext_doc::render_tree_graphs(meta, s, cx),
        "chart-interactions" => interactions_doc::render(meta, s, cx),
        _ => graphs_ext_doc::render_network_graph(meta, s, cx),
    }
}
