//! Documentation pages for `TreemapChart`, `SankeyChart`, and `StockChart` / `CandlestickChart`.

use antd_rune::charts::sankey::SankeyAlign;
use antd_rune::charts::{
    CandlestickChart, OhlcBar, SankeyChart, SankeyEdgeColor, SankeyLink, SankeyNode,
    SankeyNodeSort, StockColorScheme, TreemapChart, TreemapNode,
};
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use rune::El;

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::state::GalleryState;

#[inline(never)]
pub fn render_treemap_sankey(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());

    let treemap = TreemapChart::new(
        "doc-treemap",
        vec![
            TreemapNode::group(
                "widgets",
                if is_zh { "核心组件" } else { "Core Widgets" },
                vec![
                    TreemapNode::leaf("entry", if is_zh { "数据录入" } else { "Data Entry" }, 180.0),
                    TreemapNode::leaf("display", if is_zh { "数据展示" } else { "Data Display" }, 210.0),
                    TreemapNode::leaf("fb", if is_zh { "反馈" } else { "Feedback" }, 110.0),
                ],
            ),
            TreemapNode::group(
                "desktop",
                if is_zh { "桌面套件" } else { "Desktop" },
                vec![
                    TreemapNode::leaf("grid", "VirtualDataGrid", 160.0),
                    TreemapNode::leaf("dock", "SplitWorkspace", 90.0),
                    TreemapNode::leaf("md", "Markdown / Mermaid", 110.0),
                ],
            ),
            TreemapNode::group(
                "charts",
                if is_zh { "数据图表" } else { "Charts" },
                vec![
                    TreemapNode::leaf("plots", "Plots", 140.0),
                    TreemapNode::leaf("graphs", "Graphs", 64.0),
                    TreemapNode::leaf("maps", "Geo Maps", 58.0),
                ],
            ),
            TreemapNode::leaf("ai", if is_zh { "AI 工作台" } else { "AI Suite" }, 120.0),
        ],
    )
    .title(if is_zh { "Squarified 矩形树图（点击分组下钻 + 面包屑返回）" } else { "Squarified Treemap (Click to Drilldown)" })
    .unit(" KB")
    .height(280.0)
    .build(cx);

    let sankey = SankeyChart::new(
        "doc-sankey",
        vec![
            SankeyNode::new("search", if is_zh { "自然搜索" } else { "Organic" }),
            SankeyNode::new("direct", if is_zh { "直接访问" } else { "Direct" }),
            SankeyNode::new("home", if is_zh { "组件总览" } else { "Overview" }),
            SankeyNode::new("docs", if is_zh { "文档页" } else { "Docs" }),
            SankeyNode::new("dash", if is_zh { "大屏示例" } else { "Dashboard" }),
            SankeyNode::new("adopt", if is_zh { "集成采用" } else { "Adopted" }),
            SankeyNode::new("exit", if is_zh { "流失" } else { "Bounce" }),
        ],
        vec![
            SankeyLink::new("search", "home", 48.0),
            SankeyLink::new("search", "docs", 28.0),
            SankeyLink::new("direct", "home", 34.0),
            SankeyLink::new("direct", "dash", 22.0),
            SankeyLink::new("home", "docs", 54.0),
            SankeyLink::new("home", "dash", 28.0),
            SankeyLink::new("docs", "adopt", 62.0),
            SankeyLink::new("docs", "exit", 20.0),
            SankeyLink::new("dash", "adopt", 42.0),
            SankeyLink::new("dash", "exit", 8.0),
        ],
    )
    .title(if is_zh { "桑基流向图（对齐切换 / 渐变流带 / 点击锁定 / 净额）" } else { "Sankey Flow Diagram (Align / Gradient Ribbons / Lock)" })
    .default_align(SankeyAlign::Justify)
    .node_sort(SankeyNodeSort::Descending)
    .edge_color(SankeyEdgeColor::Gradient)
    .show_align_toggle(true)
    .unit("k")
    .height(290.0)
    .build(cx);

    let demos = vec![
        CodeBoxSpec::new("chart-treemap-demo", if is_zh { "TreemapChart 下钻矩形树图" } else { "TreemapChart Drilldown" }, if is_zh { "纯 Rust Squarified 算法，点击父级区块下钻、点击叶子选中，通过面包屑或 Esc 返回。" } else { "Pure-Rust Squarified layout; click group tiles to drill down, leaves to select, breadcrumbs or Esc to return." }, "TreemapChart::new(\"tm\", nodes).unit(\" KB\").build(cx)", treemap),
        CodeBoxSpec::new("chart-sankey-demo", if is_zh { "SankeyChart 桑基图" } else { "SankeyChart" }, if is_zh { "支持 Left/Justify/Right 对齐切换、点击节点或流带锁定（Esc 解锁），Tooltip 汇总流入/流出/净额。" } else { "Left/Justify/Right alignment toggle, click-to-lock node/link (Esc unlock), and In/Out/Net tooltip breakdown." }, "SankeyChart::new(\"sk\", nodes, links).show_align_toggle(true).build(cx)", sankey),
    ];
    let api = vec![
        ApiRow::new("TreemapNode", "Recursive leaf/group hierarchy node", "struct", "—"),
        ApiRow::new("SankeyAlign", "Left / Justify / Right column alignment", "enum", "Left"),
        ApiRow::new("SankeyLink", "{ source, target, value }", "struct", "—"),
    ];
    let tokens = vec![TokenRow::new("best_contrast_ink", "Auto WCAG AA tile text ink", "fn", ">= 4.5:1")];
    render_doc_page(meta, s, cx, false, demos, api, tokens)
}

#[inline(never)]
pub fn render_stock(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let raw: &[(f64, f64, f64, f64, f64)] = &[
        (100.0, 105.0, 98.5, 103.5, 1240.0),
        (103.5, 107.0, 101.0, 106.2, 1480.0),
        (106.2, 108.0, 102.5, 103.0, 1320.0),
        (103.0, 105.5, 99.8, 101.4, 1180.0),
        (101.4, 106.8, 100.5, 105.9, 1560.0),
        (105.9, 111.0, 104.2, 110.2, 2040.0),
        (110.2, 113.5, 108.0, 112.4, 2190.0),
        (112.4, 114.0, 107.5, 109.1, 1850.0),
        (109.1, 112.0, 106.0, 107.8, 1620.0),
        (107.8, 113.0, 106.5, 112.6, 1790.0),
        (112.6, 117.2, 111.5, 116.4, 2340.0),
        (116.4, 119.0, 113.0, 114.2, 1980.0),
        (114.2, 116.8, 111.0, 115.6, 1740.0),
        (115.6, 121.0, 114.5, 120.2, 2480.0),
        (120.2, 123.5, 117.0, 118.4, 2210.0),
        (118.4, 122.0, 116.2, 121.6, 2050.0),
        (121.6, 126.0, 120.0, 124.8, 2610.0),
        (124.8, 127.4, 121.2, 122.5, 2140.0),
        (122.5, 125.0, 119.5, 124.2, 1920.0),
        (124.2, 129.0, 123.0, 128.1, 2790.0),
    ];
    let bars: Vec<OhlcBar> = raw
        .iter()
        .enumerate()
        .map(|(i, &(o, h, l, c, v))| OhlcBar::new(format!("11-{:02}", i + 1), o, h, l, c, v))
        .collect();

    let stock = CandlestickChart::new("doc-stock", bars)
        .title(if is_zh { "RUNE / USD 日 K 线（OHLC + MA5/MA10/MA20 + 成交量）" } else { "RUNE / USD Daily Candlestick (MA5/10/20)" })
        .default_scheme(StockColorScheme::RedUpGreenDown)
        .show_ma(true)
        .show_ma5(true)
        .show_ma10(true)
        .show_ma20(true)
        .show_volume(true)
        .show_slider(true)
        .height(240.0)
        .build(cx);

    let demos = vec![
        CodeBoxSpec::new(
            "chart-stock-demo",
            "StockChart / CandlestickChart",
            if is_zh {
                "支持红涨绿跌 / 绿涨红跌切换、MA5/MA10/MA20 均线与实时图例条、同步成交量十字准星、点击选柱及 ChartSlider 缩放（Esc 复位）。"
            } else {
                "CN Red↑ / Intl Green↑ toggle, MA5/MA10/MA20 overlays & legend strip, synced volume crosshair, bar selection, and ChartSlider zoom (Esc reset)."
            },
            "CandlestickChart::new(\"stk\", bars).show_ma(true).show_volume(true).show_slider(true).build(cx)",
            stock,
        )
        .full_width(true),
    ];
    let api = vec![
        ApiRow::new("StockColorScheme", "RedUpGreenDown / GreenUpRedDown", "enum", "RedUpGreenDown"),
        ApiRow::new("OhlcBar", "{ date, open, high, low, close, volume }", "struct", "—"),
        ApiRow::new("show_slider", "Linked ChartSlider zooming price & volume", "bool", "true"),
    ];
    let tokens = vec![TokenRow::new("CandlestickChart", "Alias for StockChart", "type", "StockChart")];
    render_doc_page(meta, s, cx, false, demos, api, tokens)
}
