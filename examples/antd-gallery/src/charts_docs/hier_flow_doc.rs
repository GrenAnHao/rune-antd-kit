//! Documentation page for hierarchical & flow charts: [`SunburstChart`] and [`ChordChart`]
//! (directed & symmetric variants).

use antd_rune::charts::{ChordChart, ChordLink, ChordNode, SunburstChart, SunburstNode};
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use rune::{El, col, row};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::state::GalleryState;

#[inline(never)]
pub fn render_sunburst_chord(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());

    let sunburst = col()
        .w_full()
        .min_w(0.0)
        .gap(8.0)
        .child(
            row().w_full().min_w(0.0).justify_end().child(
                Button::new(if is_zh { "重播动画" } else { "Replay" })
                    .key("doc-sunburst-replay")
                    .size(ComponentSize::Small)
                    .on_press(|st: &mut GalleryState| {
                        st.charts.sunburst_replay = st.charts.sunburst_replay.wrapping_add(1);
                    })
                    .build(cx),
            ),
        )
        .child(
            SunburstChart::new(
                "doc-sunburst",
                vec![
                    SunburstNode::group(
                        "eng",
                        if is_zh { "平台研发" } else { "Engineering" },
                        vec![
                            SunburstNode::group(
                                "core",
                                if is_zh { "基础架构" } else { "Core" },
                                vec![
                                    SunburstNode::leaf("runtime", if is_zh { "运行时" } else { "Runtime" }, 12.4),
                                    SunburstNode::leaf("gpu", if is_zh { "GPU 渲染" } else { "GPU Render" }, 10.8),
                                    SunburstNode::leaf("layout", if is_zh { "布局引擎" } else { "Layout" }, 7.2),
                                ],
                            ),
                            SunburstNode::group(
                                "ui",
                                if is_zh { "组件套件" } else { "UI Suite" },
                                vec![
                                    SunburstNode::leaf("tier1", if is_zh { "Tier-1 组件" } else { "Tier-1" }, 14.5),
                                    SunburstNode::leaf("charts", if is_zh { "数据图表" } else { "Charts" }, 9.6),
                                ],
                            ),
                        ],
                    ),
                    SunburstNode::group(
                        "cloud",
                        if is_zh { "云基础设施" } else { "Cloud Infra" },
                        vec![
                            SunburstNode::group(
                                "compute",
                                if is_zh { "算力集群" } else { "Compute" },
                                vec![
                                    SunburstNode::leaf("k8s", "Kubernetes", 15.2),
                                    SunburstNode::leaf("batch", if is_zh { "离线调度" } else { "Batch Jobs" }, 6.8),
                                ],
                            ),
                            SunburstNode::group(
                                "storage",
                                if is_zh { "存储网络" } else { "Storage & Net" },
                                vec![
                                    SunburstNode::leaf("obj", if is_zh { "对象存储" } else { "Object Store" }, 8.4),
                                    SunburstNode::leaf("cdn", "Edge CDN", 5.9),
                                ],
                            ),
                        ],
                    ),
                    SunburstNode::group(
                        "ai",
                        if is_zh { "AI 与数据" } else { "AI & Data" },
                        vec![
                            SunburstNode::leaf("train", if is_zh { "模型训练" } else { "Training" }, 16.0),
                            SunburstNode::leaf("infer", if is_zh { "推理服务" } else { "Inference" }, 11.5),
                            SunburstNode::leaf("dw", if is_zh { "数据仓库" } else { "Warehouse" }, 7.5),
                        ],
                    ),
                    SunburstNode::group(
                        "sec",
                        if is_zh { "安全合规" } else { "Security" },
                        vec![
                            SunburstNode::leaf("iam", if is_zh { "身份鉴权" } else { "IAM" }, 4.6),
                            SunburstNode::leaf("audit", if is_zh { "审计观测" } else { "Observability" }, 5.4),
                        ],
                    ),
                ],
            )
            .title(if is_zh {
                "年度研发与云支出旭日图（点击父环下钻 / 中心环返回 / Esc 回退）"
            } else {
                "Annual R&D & Cloud Spend Sunburst (Click to Drilldown / Center or Esc to Go Up)"
            })
            .unit(if is_zh { "M 元" } else { "M USD" })
            .decimals(1)
            .replay_token(s.charts.sunburst_replay)
            .height(368.0)
            .build(cx),
        );

    let region_nodes = vec![
        ChordNode::new("east", if is_zh { "华东主区" } else { "East" }),
        ChordNode::new("north", if is_zh { "华北核心" } else { "North" }),
        ChordNode::new("south", if is_zh { "华南接入" } else { "South" }),
        ChordNode::new("global", if is_zh { "海外节点" } else { "Global" }),
        ChordNode::new("ai", if is_zh { "AI 集群" } else { "AI Cluster" }),
        ChordNode::new("cdn", if is_zh { "CDN 边缘" } else { "Edge CDN" }),
    ];
    let directed_links = vec![
        ChordLink::new("east", "north", 68.0),
        ChordLink::new("north", "east", 44.0),
        ChordLink::new("east", "south", 52.0),
        ChordLink::new("south", "east", 26.0),
        ChordLink::new("east", "ai", 74.0),
        ChordLink::new("ai", "east", 38.0),
        ChordLink::new("north", "ai", 48.0),
        ChordLink::new("global", "east", 34.0),
        ChordLink::new("east", "global", 41.0),
        ChordLink::new("south", "cdn", 58.0),
        ChordLink::new("global", "cdn", 32.0),
        ChordLink::new("cdn", "cdn", 24.0),
    ];

    let chord_directed = ChordChart::new("doc-chord-directed", region_nodes, directed_links)
        .title(if is_zh {
            "跨区域服务有向流量和弦图（含边缘自环 / 点击节点锁定 / Esc 解锁）"
        } else {
            "Cross-Region Directed Service Traffic Chord (Self-Loop / Click to Lock / Esc)"
        })
        .unit(" Gbps")
        .directed(true)
        .height(380.0)
        .build(cx);

    let team_nodes = vec![
        ChordNode::new("fe", if is_zh { "前端" } else { "Frontend" }),
        ChordNode::new("gw", if is_zh { "网关" } else { "Gateway" }),
        ChordNode::new("ord", if is_zh { "订单" } else { "Orders" }),
        ChordNode::new("pay", if is_zh { "支付" } else { "Billing" }),
        ChordNode::new("srch", if is_zh { "搜索" } else { "Search" }),
        ChordNode::new("data", if is_zh { "数据平台" } else { "Data" }),
    ];
    let symmetric_links = vec![
        ChordLink::new("fe", "gw", 56.0),
        ChordLink::new("gw", "ord", 42.0),
        ChordLink::new("gw", "srch", 38.0),
        ChordLink::new("ord", "pay", 49.0),
        ChordLink::new("ord", "data", 31.0),
        ChordLink::new("pay", "data", 28.0),
        ChordLink::new("srch", "data", 45.0),
        ChordLink::new("fe", "srch", 22.0),
    ];

    let chord_sym = ChordChart::new("doc-chord-sym", team_nodes, symmetric_links)
        .title(if is_zh {
            "微服务对称调用矩阵和弦图（directed = false）"
        } else {
            "Symmetric Service Dependency Chord (directed = false)"
        })
        .unit("k rps")
        .directed(false)
        .pad_angle(0.05)
        .height(360.0)
        .build(cx);

    let demos = vec![
        CodeBoxSpec::new(
            "chart-sunburst-demo",
            if is_zh { "SunburstChart 多层旭日图" } else { "SunburstChart Drilldown" },
            if is_zh {
                "1:1 原生 canvas_with 正圆环绘制，同分支按层级调制明暗，悬停高亮完整祖先-后代路径，点击父环下钻并通过中心环、面包屑或 Esc 返回。"
            } else {
                "True 1:1 circular canvas_with rings with branch-inherited depth shading, full ancestor-to-descendant hover highlighting, and click/breadcrumb/Esc drilldown."
            },
            "SunburstChart::new(\"sb\", nodes).unit(\"M USD\").decimals(1).build(cx)",
            sunburst,
        )
        .full_width(true),
        CodeBoxSpec::new(
            "chart-chord-directed-demo",
            if is_zh { "ChordChart 有向和弦图" } else { "ChordChart (Directed)" },
            if is_zh {
                "目标端微内缩直观区分流入/流出方向，支持自环、悬停节点或流带高亮（无关流带降至 12% 透明度）、点击节点或流带锁定（Tooltip 汇总流入/流出/净额）与 Esc 解锁。"
            } else {
                "Subtle target-end inset distinguishes inflows from outflows, supporting self-loops, hover dimming to ~12% alpha, click-to-lock nodes or ribbons (Out/In/Net breakdown), and Esc clear."
            },
            "ChordChart::new(\"ch\", nodes, links).directed(true).unit(\" Gbps\").build(cx)",
            chord_directed,
        )
        .full_width(true),
        CodeBoxSpec::new(
            "chart-chord-sym-demo",
            if is_zh { "ChordChart 对称和弦图" } else { "ChordChart (Symmetric)" },
            if is_zh {
                "设置 directed(false) 后自动聚合无向双向链路为单一对称流带，适合展示协作矩阵与服务耦合度。"
            } else {
                "With directed(false), bidirectional pairs aggregate into single symmetric ribbons ideal for collaboration or dependency matrices."
            },
            "ChordChart::new(\"ch\", nodes, links).directed(false).pad_angle(0.05).build(cx)",
            chord_sym,
        )
        .full_width(true),
    ];

    let api = vec![
        ApiRow::new(
            "SunburstNode",
            if is_zh { "递归层级节点（leaf / group / color / total_value）" } else { "Recursive hierarchy node (leaf / group / color / total_value)" },
            "struct",
            "—",
        ),
        ApiRow::new(
            "SunburstChart::inner_ratio",
            if is_zh { "中心返回圆孔半径比例（0.14..=0.45）" } else { "Center return disc radius ratio (0.14..=0.45)" },
            "f32",
            "0.24",
        ),
        ApiRow::new(
            "SunburstChart::max_depth",
            if is_zh { "相对当前下钻层的最大可见环深" } else { "Optional visible ring depth cap relative to drill root" },
            "usize",
            "None",
        ),
        ApiRow::new(
            "ChordNode / ChordLink",
            if is_zh { "外环节点与加权流向边（自动忽略未知 ID / 非正 / NaN）" } else { "Arc nodes and weighted links (safely ignores unknown IDs / non-positive / NaN)" },
            "struct",
            "—",
        ),
        ApiRow::new(
            "SunburstChart::on_select",
            if is_zh { "点击扇区回调（叶子选中 / 分组下钻）" } else { "Click callback on sectors (select leaf / drill group)" },
            "SunburstSelectFn",
            "None",
        ),
        ApiRow::new(
            "ChordChart::on_select",
            if is_zh { "点击节点或流带回调（配合点击锁定与 Esc 解锁）" } else { "Click callback on nodes or ribbons (with lock & Esc clear)" },
            "ChordSelectFn",
            "None",
        ),
        ApiRow::new(
            "ChordChart::directed",
            if is_zh { "有向流（true）或聚合对称流（false）" } else { "Directed flows (true) vs aggregated symmetric chords (false)" },
            "bool",
            "true",
        ),
        ApiRow::new(
            "ChordChart::pad_angle",
            if is_zh { "节点外环弧段间隔弧度（0.0..=0.20）" } else { "Angular gap between outer node arcs in radians (0.0..=0.20)" },
            "f32",
            "0.045",
        ),
    ];

    let tokens = vec![
        TokenRow::new(
            "chart_palette_10",
            if is_zh { "Light/Dark 双主题校准的 10 色分类色板" } else { "Light/Dark calibrated 10-color categorical palette" },
            "fn",
            "[Color; 10]",
        ),
        TokenRow::new(
            "best_contrast_ink",
            if is_zh { "扇区内部标签自动反色对比度" } else { "Auto WCAG AA sector label ink" },
            "fn",
            ">= 4.5:1",
        ),
        TokenRow::new(
            "SunburstPart / ChordPart",
            if is_zh { "语义化子部件样式覆盖（Root / Header / Plot / Tooltip）" } else { "Semantic sub-part modifiers (Root / Header / Plot / Tooltip)" },
            "enum",
            "PartModifiers",
        ),
    ];

    render_doc_page(meta, s, cx, false, demos, api, tokens)
}
