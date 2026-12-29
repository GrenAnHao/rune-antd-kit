//! Documentation pages for the `@ant-design/graphs` suite:
//! - [`render_relation_graph`][] — [`OrganizationChart`] (4-way `TB/BT/LR/RL`), [`MindMap`]
//!   (`Alternate/LR/RL` + branch coloring), [`FlowDirectionGraph`] / [`FlowAnalysisGraph`]
//!   (multi-metric cards + upstream/downstream chain highlight)
//! - [`render_tree_graphs`][] — [`IndentedTree`], [`FishboneGraph`], [`DendrogramGraph`]
//! - [`render_network_graph`][] — [`NetworkGraph`] (1-hop/2-hop, node drag, Tarjan bridges)

use antd_rune::charts::dendrogram::{DendrogramGraph, DendrogramLayout, DendrogramNode};
use antd_rune::charts::fishbone::{FishboneGraph, FishboneNode};
use antd_rune::charts::indented_tree::{IndentedDirection, IndentedTree, IndentedTreeNode};
use antd_rune::charts::network_graph::{
    NeighborhoodHops, NetworkEdge, NetworkGraph, NetworkLayout, NetworkNode,
};
use antd_rune::charts::relation_graph::{
    FlowDirectionGraph, FlowGraph, FlowNodeStatus, GraphDirection, MindMap, MindMapDirection,
    OrganizationChart, RelationEdge, RelationGraph, RelationGraphMode, RelationNode,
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

    // 1. OrganizationChart — 4-way TB/BT/LR/RL + avatar badges + default_expand_level + +N badge
    let org_root = RelationNode::new("ceo", if is_zh { "架构中心" } else { "Core Platform" })
        .subtitle(if is_zh { "CTO 办公室" } else { "Office of CTO" })
        .avatar_text("CP")
        .badge("v1.0")
        .metric(if is_zh { "总人数" } else { "HC" }, "184")
        .metric("Idle", "0 FPS")
        .children(vec![
            RelationNode::new("ui", if is_zh { "UI 引擎组" } else { "UI Engine" })
                .subtitle("Tokens + Primitives")
                .badge("Tier-1")
                .metric("HC", "62")
                .children(vec![
                    RelationNode::new("tokens", "antd-tokens")
                        .subtitle("Light/Dark AA")
                        .metric("Profiles", "4"),
                    RelationNode::new("prim", "antd-primitives")
                        .subtitle("UiCtx & Store")
                        .metric("Shaders", "2")
                        .children(vec![
                            RelationNode::new("popup", "PopupFrame")
                                .subtitle("Zero-ghosting"),
                            RelationNode::new("chrome", "FieldChrome")
                                .subtitle("4 Variants"),
                        ]),
                ]),
            RelationNode::new("viz", if is_zh { "可视化组" } else { "Visualization" })
                .subtitle("Plots / Graphs / Maps")
                .badge("1:1 Parity")
                .metric("HC", "54")
                .children(vec![
                    RelationNode::new("plots", "Stat Plots")
                        .subtitle("21 Modules")
                        .metric("FPS", "0 idle"),
                    RelationNode::new("graphs", "Graphs")
                        .subtitle("7 Graph Types")
                        .metric("Minimap", "Live"),
                ]),
            RelationNode::new("host", if is_zh { "桌面宿主组" } else { "Desktop Host" })
                .subtitle("DX12 & Native")
                .metric("HC", "68")
                .children(vec![
                    RelationNode::new("win", "WindowKit").subtitle("Frameless"),
                    RelationNode::new("grid", "DataGrid").subtitle("Virtual"),
                ]),
        ]);

    let org_demo = OrganizationChart::new("doc-org-chart", org_root.clone())
        .title(if is_zh {
            "组织架构图（四向 TB/BT/LR/RL + 头像徽章 + +N 折叠计数 + 搜索/缩略图）"
        } else {
            "OrganizationChart (TB/BT/LR/RL + Avatar Cards + +N Collapse + Search/Minimap)"
        })
        .default_direction(GraphDirection::TB)
        .default_expand_level(2)
        .height(410.0)
        .build(cx);

    // 2. MindMap — Alternate / LR / RL + assign_color_by_branch + +N badge
    let mind_root = RelationNode::new("mm-root", if is_zh { "图形引擎架构" } else { "antd-rune Graphs" })
        .subtitle(if is_zh { "纯 Rust GPU" } else { "Pure-Rust GPU" })
        .children(vec![
            RelationNode::new("mm-chrome", if is_zh { "统一工具栏" } else { "Shared Chrome" }).children(vec![
                RelationNode::new("mm-tb", if is_zh { "矢量缩放按钮" } else { "SVG Vector Toolbar" }),
                RelationNode::new("mm-mm", if is_zh { "实时拖拽缩略图" } else { "Interactive Minimap" }),
                RelationNode::new("mm-sr", if is_zh { "搜索定位跳转" } else { "Inline Search Jump" }),
            ]),
            RelationNode::new("mm-tree", if is_zh { "树形分析" } else { "Hierarchies" }).children(vec![
                RelationNode::new("mm-it", "IndentedTree"),
                RelationNode::new("mm-dd", "Dendrogram"),
            ]),
            RelationNode::new("mm-rca", if is_zh { "因果与流向" } else { "Causal & Flow" }).children(vec![
                RelationNode::new("mm-fb", "Fishbone"),
                RelationNode::new("mm-fd", "FlowDirectionGraph"),
            ]),
            RelationNode::new("mm-net", if is_zh { "拓扑网络" } else { "Network Topology" }).children(vec![
                RelationNode::new("mm-hop", "1-hop / 2-hop"),
                RelationNode::new("mm-br", if is_zh { "Tarjan 桥边" } else { "Tarjan Bridges" }),
            ]),
        ]);

    let mind_demo = MindMap::new("doc-mind-map", mind_root)
        .title(if is_zh {
            "脑图（Alternate / LR / RL + 分支自动着色 + +N 折叠徽标）"
        } else {
            "MindMap (Alternate / LR / RL + Branch Auto-Coloring + +N Badges)"
        })
        .default_mind_map_direction(MindMapDirection::Alternate)
        .assign_color_by_branch(true)
        .height(400.0)
        .build(cx);

    // 3. FlowDirectionGraph — Multi-metric business cards + hover_activate_chain
    let flow_root = RelationNode::new("f-visit", if is_zh { "全站访问" } else { "Site Visits" })
        .primary_value("128.4k")
        .trend_pct(14.6)
        .progress(1.0)
        .children(vec![
            RelationNode::new("f-prod", if is_zh { "商品浏览" } else { "Product View" })
                .primary_value("74.2k")
                .trend_pct(9.2)
                .progress(0.58)
                .children(vec![
                    RelationNode::new("f-cart", if is_zh { "加入购物车" } else { "Add to Cart" })
                        .primary_value("28.6k")
                        .trend_pct(-2.1)
                        .progress(0.39)
                        .children(vec![
                            RelationNode::new("f-pay", if is_zh { "完成支付" } else { "Paid Orders" })
                                .primary_value("11.9k")
                                .trend_pct(18.4)
                                .progress(0.42),
                        ]),
                ]),
            RelationNode::new("f-doc", if is_zh { "文档检索" } else { "Docs Search" })
                .primary_value("32.8k")
                .trend_pct(22.1)
                .progress(0.26)
                .children(vec![
                    RelationNode::new("f-sdk", if is_zh { "下载 SDK" } else { "SDK Download" })
                        .primary_value("8.4k")
                        .trend_pct(6.8)
                        .progress(0.26),
                ]),
        ]);

    let flow_edges = vec![
        RelationEdge::new("f-visit", "f-prod").label("58%"),
        RelationEdge::new("f-visit", "f-doc").label("26%"),
        RelationEdge::new("f-prod", "f-cart").label("39%"),
        RelationEdge::new("f-cart", "f-pay").label("42%"),
        RelationEdge::new("f-doc", "f-sdk").label("26%"),
    ];

    let flow_demo = FlowDirectionGraph::new("doc-flow-dir", flow_root, flow_edges)
        .title(if is_zh {
            "流向分析图（多指标卡片 + 同比徽章 + 进度条 + 悬停全链路高亮）"
        } else {
            "FlowDirectionGraph (KPI Cards + YoY Badge + Progress Bar + Chain Highlight)"
        })
        .default_direction(GraphDirection::LR)
        .hover_activate_chain(true)
        .height(400.0)
        .build(cx);

    // 3b. FlowGraph — Semantic workflow status badges + LR/TB + collapse/expand + chain highlight
    let fg_root = RelationNode::new("fg-build", if is_zh { "代码构建" } else { "CI Build" })
        .subtitle("rustc 1.88 · cargo")
        .status(FlowNodeStatus::Success)
        .primary_value("1m 42s")
        .progress(1.0)
        .children(vec![
            RelationNode::new("fg-unit", if is_zh { "单元测试" } else { "Unit Tests" })
                .subtitle("charts_e2e")
                .status(FlowNodeStatus::Processing)
                .primary_value("84%")
                .progress(0.84)
                .children(vec![
                    RelationNode::new("fg-deploy", if is_zh { "灰度发布" } else { "Canary Deploy" })
                        .subtitle("ap-sh-1")
                        .status(FlowNodeStatus::Warning)
                        .primary_value("Wait")
                        .progress(0.35),
                ]),
            RelationNode::new("fg-audit", if is_zh { "安全审计" } else { "Security Gate" })
                .subtitle("forbid(unsafe)")
                .status(FlowNodeStatus::Error)
                .primary_value("1 Warn")
                .progress(0.60),
            RelationNode::new("fg-cache", if is_zh { "制品缓存" } else { "Artifact Cache" })
                .subtitle("SHA-256")
                .status(FlowNodeStatus::Default)
                .primary_value("Hit")
                .progress(1.0),
        ]);

    let fg_edges = vec![
        RelationEdge::new("fg-build", "fg-unit").label("pass"),
        RelationEdge::new("fg-build", "fg-audit").label("scan"),
        RelationEdge::new("fg-build", "fg-cache").label("store"),
        RelationEdge::new("fg-unit", "fg-deploy").label("gate"),
    ];

    let flow_graph_demo = FlowGraph::new("doc-flow-graph", fg_root, fg_edges)
        .title(if is_zh {
            "FlowGraph 流程图（语义状态徽章 + LR/TB + 折叠展开 + 悬停全链路）"
        } else {
            "FlowGraph (Status Badges + LR/TB + Collapse/Expand + Chain Highlight)"
        })
        .hover_activate_chain(true)
        .height(400.0)
        .build(cx);

    // 4. Unified RelationGraph switcher demo
    let switcher_demo = RelationGraph::new("doc-rel-graph", org_root)
        .title(if is_zh {
            "三模式切换关系图（Organization / MindMap / Flow）"
        } else {
            "RelationGraph (Unified Mode Switcher)"
        })
        .default_mode(RelationGraphMode::OrganizationChart)
        .show_mode_toggle(true)
        .height(360.0)
        .build(cx);

    let demos = vec![
        CodeBoxSpec::new(
            "chart-org-chart-demo",
            if is_zh { "OrganizationChart 组织架构图" } else { "OrganizationChart (4-Way)" },
            if is_zh {
                "支持 TB / BT / LR / RL 四向正交布局、头像/首字母徽章、default_expand_level 初始折叠及 +N 隐藏计数徽标，集成统一 SVG 工具栏、搜索定位跳转与实时可拖拽缩略图。"
            } else {
                "Four-way TB / BT / LR / RL orthogonal tree with avatar/initial badges, default_expand_level, +N collapse count badges, monochrome SVG toolbar, inline search jump, and live minimap."
            },
            "OrganizationChart::new(\"org\", root).default_direction(GraphDirection::TB).default_expand_level(2).build(cx)",
            org_demo,
        )
        .full_width(true),
        CodeBoxSpec::new(
            "chart-mind-map-demo",
            if is_zh { "MindMap 脑图" } else { "MindMap (Branch Auto-Coloring)" },
            if is_zh {
                "支持 Alternate 双向、LR 与 RL 展开方向，开启 assign_color_by_branch 后顶层分支配色自动沿贝塞尔曲线与子树传播。"
            } else {
                "Supports Alternate split, LR, and RL expansion with automatic top-level branch color propagation along cubic Bezier curves and subtrees."
            },
            "MindMap::new(\"mm\", root).default_mind_map_direction(MindMapDirection::Alternate).assign_color_by_branch(true).build(cx)",
            mind_demo,
        )
        .full_width(true),
        CodeBoxSpec::new(
            "chart-flow-dir-demo",
            if is_zh { "FlowDirectionGraph 流向分析图" } else { "FlowDirectionGraph (KPI & Chain)" },
            if is_zh {
                "业务多指标卡片内置主数值、同比/环比涨跌徽章与行内进度条；悬停任意节点自动高亮完整的上游+下游链路并淡化无关节点。"
            } else {
                "Multi-metric business cards featuring primary value, color-calibrated YoY/MoM badge, and inline progress bar. Hover any node to activate its full upstream + downstream chain."
            },
            "FlowDirectionGraph::new(\"fd\", root, edges).default_direction(GraphDirection::LR).hover_activate_chain(true).build(cx)",
            flow_demo,
        )
        .full_width(true),
        CodeBoxSpec::new(
            "chart-flow-graph-demo",
            if is_zh { "FlowGraph 语义状态流程图" } else { "FlowGraph (Semantic Status)" },
            if is_zh {
                "内置 Success / Processing / Warning / Error / Default 语义状态徽章，默认开启 hover_activate_chain、LR/TB 方向切换与 +N 折叠展开。"
            } else {
                "Built-in Success / Processing / Warning / Error / Default status badges with hover_activate_chain enabled by default, LR/TB toggle, and +N collapse/expand."
            },
            "FlowGraph::new(\"doc-flow-graph\", root.status(FlowNodeStatus::Success), edges).hover_activate_chain(true).build(cx)",
            flow_graph_demo,
        )
        .full_width(true),
        CodeBoxSpec::new(
            "chart-relation-demo",
            if is_zh { "RelationGraph 模式切换" } else { "RelationGraph Unified Switcher" },
            if is_zh {
                "单一组件支持在 OrganizationChart、MindMap 与 FlowAnalysisGraph 间无缝切换并共享搜索/缩略图/详情侧卡。"
            } else {
                "Switch seamlessly among OrganizationChart, MindMap, and FlowAnalysisGraph while sharing search, minimap, and detail side card."
            },
            "RelationGraph::new(\"rg\", root).show_mode_toggle(true).build(cx)",
            switcher_demo,
        )
        .full_width(true),
    ];

    let api = vec![
        ApiRow::new("GraphDirection", "TB / BT / LR / RL 4-way orientation", "enum", "TB"),
        ApiRow::new("MindMapDirection", "Alternate / LR / RL branch expansion", "enum", "Alternate"),
        ApiRow::new("default_expand_level", "Initial auto-collapse depth threshold", "usize", "None"),
        ApiRow::new("assign_color_by_branch", "Propagate top-level branch colors to subtrees", "bool", "true"),
        ApiRow::new("hover_activate_chain", "Highlight full upstream + downstream chain on hover", "bool", "true"),
        ApiRow::new("FlowDirectionGraph", "Preset for layered KPI cards + LR/TB + chain highlight", "struct", "—"),
        ApiRow::new("FlowGraph", "Workflow DAG preset with FlowNodeStatus badges + LR/TB", "struct", "—"),
        ApiRow::new("FlowNodeStatus", "Default / Success / Processing / Warning / Error badge", "enum", "Default"),
        ApiRow::new("RelationNode::{primary_value,trend_pct,progress}", "KPI readout, YoY badge, inline bar", "fn", "None"),
    ];
    let tokens = vec![TokenRow::new("RelationGraphPart", "Root / Header / Canvas / DetailCard", "enum", "PartModifiers")];
    render_doc_page(meta, s, cx, false, demos, api, tokens)
}

#[inline(never)]
pub fn render_tree_graphs(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());

    let indented_root = IndentedTreeNode::new(
        "ws",
        if is_zh { "antd-rune 工作空间" } else { "antd-rune Workspace" },
    )
    .subtitle(if is_zh { "6 Crate 单向依赖" } else { "6-Crate Acyclic DAG" })
    .badge("v1.0.0")
    .metric(if is_zh { "安全策略" } else { "Safety" }, "forbid(unsafe)")
    .metric(if is_zh { "静默帧率" } else { "Idle" }, "0 FPS")
    .children(vec![
        IndentedTreeNode::new("tokens", "antd-tokens")
            .subtitle(if is_zh { "主题与国际化" } else { "Theme & i18n" })
            .badge("Seed")
            .metric(if is_zh { "密度档位" } else { "Densities" }, "4")
            .children(vec![
                IndentedTreeNode::new("tok-density", if is_zh { "密度令牌" } else { "DensityProfile" })
                    .subtitle("32 / 28 / 26 / 24 px"),
                IndentedTreeNode::new("tok-i18n", if is_zh { "懒加载语言包" } else { "AntLocale" })
                    .subtitle("en-US / zh-CN"),
            ]),
        IndentedTreeNode::new("primitives", "antd-primitives")
            .subtitle(if is_zh { "上下文与原语" } else { "UiCtx & Primitives" })
            .badge("Core")
            .metric("Store", "Zero TLS")
            .children(vec![
                IndentedTreeNode::new("prim-ctx", "UiCtx & WidgetStore").subtitle(if is_zh {
                    "实例隔离状态"
                } else {
                    "Epoch GC (4 frames)"
                }),
                IndentedTreeNode::new("prim-popup", "PopupFrame / MenuRow").subtitle(if is_zh {
                    "零残留浮层"
                } else {
                    "Zero-ghosting"
                }),
            ]),
        IndentedTreeNode::new("desktop", "antd-desktop")
            .subtitle(if is_zh { "桌面增强与图表" } else { "Desktop & Charts" })
            .badge("Charts v2")
            .metric(if is_zh { "图谱组件" } else { "Graphs" }, "7")
            .children(vec![
                IndentedTreeNode::new("desk-tree", if is_zh { "树形与因果图" } else { "Trees & RCA" })
                    .subtitle("Indented / Fishbone / Dendro"),
                IndentedTreeNode::new("desk-net", if is_zh { "网络拓扑图" } else { "NetworkGraph" })
                    .subtitle("Force / Circular / Radial"),
            ]),
    ]);

    let indented_demo = IndentedTree::new("doc-indented-tree", indented_root)
        .title(if is_zh {
            "缩进树图（LR/RL/H + 祖先链高亮 + 搜索/缩略图 + +N 徽标）"
        } else {
            "IndentedTree (LR/RL/H + Ancestor Highlight + Search/Minimap + +N Badges)"
        })
        .default_direction(IndentedDirection::LR)
        .show_direction_toggle(true)
        .height(400.0)
        .build(cx);

    let fishbone_root = FishboneNode::new(
        "incident",
        if is_zh { "结账 P99 超时" } else { "Checkout P99 Spike" },
    )
    .detail("SLA > 800ms · P1")
    .children(vec![
        FishboneNode::new("db", if is_zh { "数据库层" } else { "Database" }).children(vec![
            FishboneNode::new("db-idx", if is_zh { "订单表缺索引" } else { "Missing index" })
                .detail(if is_zh { "全表扫描 180 万行" } else { "Full scan on 1.8M rows" })
                .weight(38.0),
            FishboneNode::new("db-lock", if is_zh { "热行锁竞争" } else { "Hot row lock" })
                .detail(if is_zh { "库存扣减串行化" } else { "Serialized inventory update" })
                .weight(26.0),
            FishboneNode::new("db-pool", if is_zh { "连接池打满" } else { "Pool exhaustion" })
                .weight(19.0),
        ]),
        FishboneNode::new("app", if is_zh { "服务代码" } else { "Application" }).children(vec![
            FishboneNode::new("app-n1", if is_zh { "N+1 查询放大" } else { "N+1 query storm" })
                .weight(31.0),
            FishboneNode::new("app-retry", if is_zh { "同步重试风暴" } else { "Sync retry storm" })
                .detail(if is_zh { "无退避抖动限制" } else { "Missing jittered backoff" })
                .weight(22.0),
        ]),
        FishboneNode::new("net", if is_zh { "网络与网关" } else { "Network" }).children(vec![
            FishboneNode::new("net-az", if is_zh { "跨可用区调用" } else { "Cross-AZ hops" })
                .weight(16.0),
            FishboneNode::new("net-tls", if is_zh { "TLS 会话未复用" } else { "No TLS resume" })
                .weight(11.0),
        ]),
        FishboneNode::new("cache", if is_zh { "缓存层" } else { "Caching" }).children(vec![
            FishboneNode::new("cache-miss", if is_zh { "大促热键击穿" } else { "Hot-key stampede" })
                .weight(28.0),
            FishboneNode::new("cache-ttl", if is_zh { "TTL 集中过期" } else { "Synced TTL expiry" })
                .weight(14.0),
        ]),
    ]);

    let fishbone_demo = FishboneGraph::new("doc-fishbone", fishbone_root)
        .title(if is_zh {
            "鱼骨因果图（全部展开/折叠 + 因果路径高亮 + 搜索/缩略图）"
        } else {
            "FishboneGraph (Expand/Collapse All + Causal Path Highlight + Search/Minimap)"
        })
        .height(420.0)
        .build(cx);

    let dendro_root = DendrogramNode::new("all", if is_zh { "全部模块" } else { "All Modules" })
        .distance(10.0)
        .children(vec![
            DendrogramNode::new("c-ui", if is_zh { "基础 UI 簇" } else { "UI Core Cluster" })
                .distance(6.8)
                .children(vec![
                    DendrogramNode::new("c-ctrl", if is_zh { "输入控件" } else { "Form Controls" })
                        .distance(3.6)
                        .children(vec![
                            DendrogramNode::new("m-input", "Input"),
                            DendrogramNode::new("m-select", "Select"),
                            DendrogramNode::new("m-picker", "DatePicker"),
                        ]),
                    DendrogramNode::new("c-ov", if is_zh { "浮层反馈" } else { "Overlays" })
                        .distance(4.1)
                        .children(vec![
                            DendrogramNode::new("m-modal", "Modal"),
                            DendrogramNode::new("m-drawer", "Drawer"),
                            DendrogramNode::new("m-pop", "Popover"),
                        ]),
                ]),
            DendrogramNode::new("c-viz", if is_zh { "可视化簇" } else { "Viz Cluster" })
                .distance(5.9)
                .children(vec![
                    DendrogramNode::new("c-plot", if is_zh { "统计图表" } else { "Stat Plots" })
                        .distance(3.2)
                        .children(vec![
                            DendrogramNode::new("m-line", "LineArea"),
                            DendrogramNode::new("m-bar", "BarChart"),
                            DendrogramNode::new("m-pie", "PieDonut"),
                        ]),
                    DendrogramNode::new("c-graph", if is_zh { "图谱与地图" } else { "Graphs & Maps" })
                        .distance(2.8)
                        .children(vec![
                            DendrogramNode::new("m-tree", "IndentedTree"),
                            DendrogramNode::new("m-net", "NetworkGraph"),
                            DendrogramNode::new("m-geo", "GeoMap"),
                        ]),
                ]),
        ]);

    let dendro_demo = DendrogramGraph::new("doc-dendrogram", dendro_root)
        .title(if is_zh {
            "聚类树状图（距离刻度尺 / 辐射同心环 + 祖先/后代双链高亮）"
        } else {
            "DendrogramGraph (Distance Ruler / Radial Rings + Ancestor & Descendant Highlight)"
        })
        .default_layout(DendrogramLayout::Horizontal)
        .show_layout_toggle(true)
        .show_distances(true)
        .show_scale_ruler(true)
        .height(430.0)
        .build(cx);

    let demos = vec![
        CodeBoxSpec::new(
            "chart-indented-tree-demo",
            if is_zh { "IndentedTree 缩进树图" } else { "IndentedTree" },
            if is_zh {
                "集成统一 SVG 工具栏、搜索定位、缩略图导航、全部展开/折叠、悬停祖先链高亮与 +N 折叠计数徽标。"
            } else {
                "Integrated SVG toolbar, search jump, live minimap, expand/collapse all, ancestor chain highlight, and +N collapse badges."
            },
            "IndentedTree::new(\"it\", root).default_direction(IndentedDirection::LR).build(cx)",
            indented_demo,
        )
        .full_width(true),
        CodeBoxSpec::new(
            "chart-fishbone-demo",
            if is_zh { "FishboneGraph 鱼骨因果图" } else { "FishboneGraph (Ishikawa)" },
            if is_zh {
                "悬停或点击任意子因/叶因，精确高亮从该节点经父类肋骨直达鱼头主脊的完整因果路径；支持一键全部折叠/展开与缩略图导航。"
            } else {
                "Hover or click any sub-cause or leaf to highlight its exact causal chain through the parent rib and spine to the Fish Head. Includes expand/collapse all, search, and live minimap."
            },
            "FishboneGraph::new(\"fb\", root).rib_angle_deg(60.0).show_weights(true).build(cx)",
            fishbone_demo,
        )
        .full_width(true),
        CodeBoxSpec::new(
            "chart-dendrogram-demo",
            if is_zh { "DendrogramGraph 聚类树状图" } else { "DendrogramGraph" },
            if is_zh {
                "水平/垂直模式配备线性校准距离刻度尺，辐射模式通过 canvas_with 1:1 绘制同心距离真圆环；悬停簇节点高亮祖先与全部后代。"
            } else {
                "Linear calibrated distance scale ruler for Horizontal/Vertical and true 1:1 concentric distance rings for Radial via canvas_with. Hover highlights full ancestor + descendant lineage."
            },
            "DendrogramGraph::new(\"dg\", root).show_scale_ruler(true).build(cx)",
            dendro_demo,
        )
        .full_width(true),
    ];

    let api = vec![
        ApiRow::new("IndentedDirection", "LR / RL / H split", "enum", "LR"),
        ApiRow::new("FishboneGraph::rib_angle_deg", "Major rib angle (35–75)", "f32", "60.0"),
        ApiRow::new("DendrogramLayout", "Horizontal / Vertical / Radial", "enum", "Horizontal"),
        ApiRow::new("DendrogramGraph::show_scale_ruler", "Linear axis or concentric radial rings", "bool", "true"),
        ApiRow::new("show_toolbar / show_minimap / show_search", "Shared graph_chrome controls", "bool", "true"),
    ];
    let tokens = vec![
        TokenRow::new("IndentedTreePart", "Root / Header / Canvas / DetailCard", "enum", "PartModifiers"),
        TokenRow::new("FishbonePart", "Root / Header / Canvas / Tooltip / FishHead", "enum", "PartModifiers"),
        TokenRow::new("DendrogramPart", "Root / Header / Canvas / Tooltip", "enum", "PartModifiers"),
    ];
    render_doc_page(meta, s, cx, false, demos, api, tokens)
}

#[inline(never)]
pub fn render_network_graph(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());

    let g_edge = if is_zh { "网关接入" } else { "Edge / Gateway" };
    let g_core = if is_zh { "核心服务" } else { "Core Services" };
    let g_data = if is_zh { "数据存储" } else { "Data Plane" };
    let g_obs = if is_zh { "可观测平台" } else { "Observability" };

    let nodes = vec![
        NetworkNode::new("cdn", "Edge CDN").group(g_edge).weight(4.0).metric("RPS", "42k"),
        NetworkNode::new("gw", "API Gateway").group(g_edge).weight(7.0).metric("P99", "18 ms").metric("TLS", "1.3"),
        NetworkNode::new("auth", "Auth Service").group(g_edge).weight(5.0).metric("SLA", "99.99%"),
        NetworkNode::new("order", "Order Engine").group(g_core).weight(8.0).metric("QPS", "9.4k").metric("Pods", "24"),
        NetworkNode::new("pay", "Payment Hub").group(g_core).weight(6.5).metric("P99", "46 ms"),
        NetworkNode::new("inv", "Inventory").group(g_core).weight(5.5).metric("Locks", "Low"),
        NetworkNode::new("cart", "Cart API").group(g_core).weight(4.5).metric("Hit%", "91%"),
        NetworkNode::new("bill", "Billing Bridge").group(g_core).weight(3.5).metric("Mode", "Batch"),
        NetworkNode::new("pg", "Postgres Primary").group(g_data).weight(8.5).metric("CPU", "62%"),
        NetworkNode::new("redis", "Redis Cluster").group(g_data).weight(7.0).metric("Mem", "48 GB"),
        NetworkNode::new("kafka", "Kafka Bus").group(g_data).weight(7.5).metric("Lag", "120"),
        NetworkNode::new("s3", "Cold Archive").group(g_data).weight(3.0).metric("Size", "14 TB"),
        NetworkNode::new("prom", "Prometheus").group(g_obs).weight(5.0).metric("Targets", "380"),
        NetworkNode::new("trace", "Jaeger Tracing").group(g_obs).weight(4.5).metric("Sample", "10%"),
        NetworkNode::new("alert", "Alertmanager").group(g_obs).weight(3.0).metric("Open", "2"),
    ];

    let edges = vec![
        NetworkEdge::new("cdn", "gw").label("HTTPS").weight(5.0),
        NetworkEdge::new("gw", "auth").label("gRPC").weight(3.5),
        NetworkEdge::new("gw", "cart").label("REST").weight(3.0),
        NetworkEdge::new("gw", "order").label("gRPC").weight(4.5),
        NetworkEdge::new("cart", "order").label("checkout").weight(3.2),
        NetworkEdge::new("order", "pay").label("charge").weight(4.5),
        NetworkEdge::new("pay", "order").label("webhook").weight(2.0),
        NetworkEdge::new("order", "inv").label("reserve").weight(4.0),
        NetworkEdge::new("inv", "cart").label("stock sync").weight(2.0),
        NetworkEdge::new("auth", "redis").label("session").weight(3.5),
        NetworkEdge::new("cart", "redis").label("cache").weight(3.2),
        NetworkEdge::new("order", "pg").label("TX write").weight(5.0),
        NetworkEdge::new("pay", "pg").label("ledger").weight(4.2),
        NetworkEdge::new("inv", "pg").label("rows").weight(3.0),
        NetworkEdge::new("order", "kafka").label("events").weight(4.0),
        NetworkEdge::new("kafka", "pay").label("reconcile").weight(2.2),
        NetworkEdge::new("redis", "redis").label("rehash").weight(1.2),
        NetworkEdge::new("pay", "bill").label("settlement").weight(2.4),
        NetworkEdge::new("bill", "s3").label("archive").weight(1.8),
        NetworkEdge::new("gw", "trace").label("OTLP").weight(2.0),
        NetworkEdge::new("order", "trace").label("OTLP").weight(2.2),
        NetworkEdge::new("pg", "prom").label("metrics").weight(2.4).directed(false),
        NetworkEdge::new("kafka", "prom").label("metrics").weight(2.0).directed(false),
        NetworkEdge::new("prom", "alert").label("rules").weight(2.0),
        NetworkEdge::new("trace", "prom").label("exemplars").weight(1.4),
    ];

    let graph_demo = NetworkGraph::new("doc-network-graph", nodes, edges)
        .title(if is_zh {
            "微服务拓扑网络图（1-hop/2-hop + 拖拽节点 + Tarjan 桥边虚线高亮）"
        } else {
            "NetworkGraph (1-Hop/2-Hop + Drag Nodes + Tarjan Bridge Highlight)"
        })
        .default_layout(NetworkLayout::ForceDirected)
        .default_hops(NeighborhoodHops::One)
        .highlight_bridges(true)
        .show_layout_toggle(true)
        .show_legend(true)
        .height(480.0)
        .build(cx);

    let demos = vec![
        CodeBoxSpec::new(
            "chart-network-demo",
            if is_zh { "多社区网络拓扑（节点拖拽 / 1-2 hop / Tarjan 桥边）" } else { "Interactive Network Topology" },
            if is_zh {
                "支持直接拖拽任意节点并实时重连所有边（Escape 回滚位置），切换 1-hop / 2-hop 邻域高亮，Tarjan 关键桥边以醒目虚线与图例徽标标出；集成统一搜索与可拖拽缩略图。"
            } else {
                "Drag any node to re-route connected straight, curved, and self-loop edges live (Escape rollback), switch 1-hop / 2-hop neighborhood highlight, and inspect dashed Tarjan bridge edges with legend badges, inline search, and live minimap."
            },
            "NetworkGraph::new(\"ng\", nodes, edges).default_hops(NeighborhoodHops::One).highlight_bridges(true).build(cx)",
            graph_demo,
        )
        .full_width(true),
    ];

    let api = vec![
        ApiRow::new("NetworkLayout", "ForceDirected / Circular / Radial", "enum", "ForceDirected"),
        ApiRow::new("NeighborhoodHops", "One / Two hop highlight depth", "enum", "One"),
        ApiRow::new("NetworkGraph::highlight_bridges", "Dashed accent highlight on Tarjan bridge edges", "bool", "true"),
        ApiRow::new("Node Dragging", "Live per-node drag offsets stored in WidgetStore (Escape rollback)", "interaction", "enabled"),
        ApiRow::new("NetworkEdge::directed", "Directed arrowhead toggle (parallel edges auto-curve)", "bool", "true"),
    ];
    let tokens = vec![TokenRow::new("NetworkGraphPart", "Root / Header / Canvas / Legend / DetailCard / Tooltip", "enum", "PartModifiers")];
    render_doc_page(meta, s, cx, false, demos, api, tokens)
}
