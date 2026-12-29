//! Documentation pages for `GaugeChart`, `VennChart`, `WordCloudChart`, and `CirclePackingChart`.

use antd_rune::charts::gauge::GaugePointerStyle;
use antd_rune::charts::word_cloud::WordCloudRotation;
use antd_rune::charts::{
    CirclePackingChart, CirclePackingNode, GaugeChart, GaugeRange, GaugeStyle, VennChart,
    VennIntersection, VennSet, WordCloudChart, WordCloudItem, WordCloudMask,
};
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use rune::{El, col, el, row};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::state::GalleryState;

#[inline(never)]
pub fn render_gauge_venn(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());

    let gauges = col()
        .w_full()
        .min_w(0.0)
        .gap(8.0)
        .child(
            row().w_full().min_w(0.0).justify_end().child(
                Button::new(if is_zh { "重播动画" } else { "Replay" })
                    .key("doc-gauge-replay")
                    .size(ComponentSize::Small)
                    .on_press(|st: &mut GalleryState| {
                        st.charts.gauge_replay = st.charts.gauge_replay.wrapping_add(1);
                    })
                    .build(cx),
            ),
        )
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(12.0)
                .child(
                    el().grow(1.0).min_w(240.0).child(
                        GaugeChart::new("doc-gauge-std", 78.4)
                            .title(if is_zh { "SLA 可用率" } else { "SLA Availability" })
                            .subtitle(if is_zh { "近 30 天均值" } else { "30-day Avg" })
                            .min(0.0)
                            .max(100.0)
                            .unit("%")
                            .ranges(vec![
                                GaugeRange::new(if is_zh { "告警" } else { "Alert" }, 60.0),
                                GaugeRange::new(if is_zh { "正常" } else { "Healthy" }, 85.0),
                                GaugeRange::new(if is_zh { "卓越" } else { "Optimal" }, 100.0),
                            ])
                            .show_style_toggle(true)
                            .show_pointer_toggle(true)
                            .replay_token(s.charts.gauge_replay)
                            .size(228.0)
                            .build(cx),
                    ),
                )
                .child(
                    el().grow(1.0).min_w(240.0).child(
                        GaugeChart::new("doc-gauge-meter", 64.0)
                            .title(if is_zh { "GPU 负载刻度表" } else { "GPU Load Meter" })
                            .subtitle(if is_zh { "DX12 渲染管线" } else { "DX12 Pipeline" })
                            .default_style(GaugeStyle::Meter)
                            .default_pointer_style(GaugePointerStyle::ModernTriangle)
                            .unit("%")
                            .decimals(0)
                            .replay_token(s.charts.gauge_replay)
                            .size(228.0)
                            .build(cx),
                    ),
                ),
        );

    let venn_two = VennChart::new(
        "doc-venn-2",
        vec![
            VennSet::new("web", if is_zh { "Web 端" } else { "Web App" }, 1280.0),
            VennSet::new("desktop", if is_zh { "桌面端" } else { "Desktop" }, 960.0),
        ],
        vec![VennIntersection::pair("web", "desktop", 420.0)],
    )
    .title(if is_zh { "双集合韦恩图：活跃用户重叠" } else { "2-Set Venn: Active User Overlap" })
    .height(256.0)
    .build(cx);

    let venn_three = VennChart::new(
        "doc-venn-3",
        vec![
            VennSet::new("search", if is_zh { "自然搜索" } else { "Organic" }, 860.0),
            VennSet::new("direct", if is_zh { "直接访问" } else { "Direct" }, 720.0),
            VennSet::new("ref", if is_zh { "社区引荐" } else { "Referral" }, 540.0),
        ],
        vec![
            VennIntersection::pair("search", "direct", 240.0),
            VennIntersection::pair("search", "ref", 180.0),
            VennIntersection::pair("direct", "ref", 150.0),
            VennIntersection::triple("search", "direct", "ref", 95.0),
        ],
    )
    .title(if is_zh { "三集合韦恩图：获客渠道交叉" } else { "3-Set Venn: Channel Overlap" })
    .height(280.0)
    .build(cx);

    let gauge_grad = GaugeChart::new("doc-gauge-gradient", 86.2)
        .title(if is_zh { "渐变圆弧 + 菱形指针仪表盘" } else { "Gradient Arc & Diamond Pointer Gauge" })
        .subtitle(if is_zh { "目标达成" } else { "Goal Pace" })
        .default_style(GaugeStyle::Gradient)
        .default_pointer_style(GaugePointerStyle::Diamond)
        .unit("%")
        .decimals(1)
        .replay_token(s.charts.gauge_replay)
        .size(228.0)
        .build(cx);

    let demos = vec![
        CodeBoxSpec::new(
            "chart-gauge-demo",
            if is_zh { "GaugeChart 仪表盘" } else { "GaugeChart" },
            if is_zh {
                "1:1 真圆 240° 扫描弧，支持分段色带、主次刻度、锥形抗锯齿指针、同心圆盘枢轴以及标准/刻度模式切换。"
            } else {
                "True circular 240° arc with range bands, radial ticks, tapered needle, concentric pivot hub, and Standard/Meter toggle."
            },
            "GaugeChart::new(\"sla\", 78.4).unit(\"%\").show_style_toggle(true).build(cx)",
            gauges,
        )
        .full_width(true),
        CodeBoxSpec::new(
            "chart-gauge-gradient",
            if is_zh { "渐变圆弧与菱形指针仪表盘" } else { "Gradient Arc & Diamond Pointer" },
            if is_zh { "GaugeStyle::Gradient 平滑渐变弧搭配 GaugePointerStyle::Diamond 菱形指针。" } else { "Smooth multi-stop gradient arc paired with tapered diamond pointer." },
            "GaugeChart::new(\"g\", 86.2).default_style(GaugeStyle::Gradient).default_pointer_style(GaugePointerStyle::Diamond).build(cx)",
            gauge_grad,
        ),
        CodeBoxSpec::new(
            "chart-venn-2-demo",
            if is_zh { "VennChart 双集合重叠" } else { "VennChart (2 Sets)" },
            if is_zh {
                "按面积比例解析计算圆心距，悬停或点击任意区域高亮交集透镜并显示 Jaccard 系数。"
            } else {
                "Analytically spaced area-informed circles; hover or click regions to highlight lenses and inspect Jaccard %."
            },
            "VennChart::new(\"v2\", sets, vec![VennIntersection::pair(\"web\", \"desktop\", 420.0)]).build(cx)",
            venn_two,
        ),
        CodeBoxSpec::new(
            "chart-venn-3-demo",
            if is_zh { "VennChart 三集合交叉" } else { "VennChart (3 Sets)" },
            if is_zh {
                "支持三集合三角形平衡布局、图例过滤与 Esc 清除选中态。"
            } else {
                "Balanced 3-circle triangle layout with interactive legend filtering and Esc selection clear."
            },
            "VennChart::new(\"v3\", sets, inters).build(cx)",
            venn_three,
        ),
    ];
    let api = vec![
        ApiRow::new(
            "GaugeStyle",
            if is_zh { "Standard（连续色带） / Meter（分段刻度块）" } else { "Standard (continuous bands) / Meter (segmented ticks)" },
            "enum",
            "Standard",
        ),
        ApiRow::new(
            "GaugePointerStyle",
            if is_zh { "ClassicNeedle / ModernTriangle / MinimalDot 指针样式" } else { "ClassicNeedle / ModernTriangle / MinimalDot pointer indicator" },
            "enum",
            "ClassicNeedle",
        ),
        ApiRow::new(
            "GaugeRange",
            if is_zh { "自定义区段上限与颜色" } else { "Custom band upper bound and color" },
            "struct",
            "—",
        ),
        ApiRow::new(
            "VennSet",
            if is_zh { "集合 id、名称与规模" } else { "Set id, label, and size" },
            "struct",
            "—",
        ),
        ApiRow::new(
            "VennIntersection",
            if is_zh { "两两或三方交集规模（pair / triple）" } else { "Pairwise or triple overlap size (pair / triple)" },
            "struct",
            "—",
        ),
    ];
    let tokens = vec![
        TokenRow::new(
            "chart_surface",
            if is_zh { "不透明卡片底色" } else { "Opaque card background surface" },
            "Color",
            "theme",
        ),
        TokenRow::new(
            "font_tabular",
            if is_zh { "仪表盘中心等宽数字字体" } else { "Tabular numerals for KPI readout" },
            "TextStyle",
            "tnum",
        ),
    ];
    render_doc_page(meta, s, cx, false, demos, api, tokens)
}

#[inline(never)]
pub fn render_wordcloud_packing(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());

    let wc_items = vec![
        WordCloudItem::new("Ant Design Rune", 98.0).category(if is_zh { "框架" } else { "Core" }),
        WordCloudItem::new("WGSL 着色器", 88.0).category(if is_zh { "渲染" } else { "GPU" }),
        WordCloudItem::new("Rust 2024", 82.0).category(if is_zh { "语言" } else { "Lang" }),
        WordCloudItem::new("零开销抽象", 76.0).category(if is_zh { "性能" } else { "Perf" }),
        WordCloudItem::new("DataGrid", 72.0).category(if is_zh { "组件" } else { "Widget" }),
        WordCloudItem::new("0-FPS 静止", 68.0).category(if is_zh { "性能" } else { "Perf" }),
        WordCloudItem::new("DX12 管线", 64.0).category(if is_zh { "渲染" } else { "GPU" }),
        WordCloudItem::new("无障碍 A11y", 60.0).category(if is_zh { "质量" } else { "Quality" }),
        WordCloudItem::new("CirclePacking", 56.0).category(if is_zh { "图表" } else { "Chart" }),
        WordCloudItem::new("双语 i18n", 52.0).category(if is_zh { "体验" } else { "UX" }),
        WordCloudItem::new("GaugeChart", 49.0).category(if is_zh { "图表" } else { "Chart" }),
        WordCloudItem::new("高分屏 DPI", 46.0).category(if is_zh { "渲染" } else { "GPU" }),
        WordCloudItem::new("VennChart", 43.0).category(if is_zh { "图表" } else { "Chart" }),
        WordCloudItem::new("暗黑模式", 40.0).category(if is_zh { "主题" } else { "Theme" }),
        WordCloudItem::new("WordCloud", 37.0).category(if is_zh { "图表" } else { "Chart" }),
        WordCloudItem::new("WidgetStore", 34.0).category(if is_zh { "架构" } else { "Core" }),
        WordCloudItem::new("键盘焦点", 31.0).category(if is_zh { "质量" } else { "Quality" }),
        WordCloudItem::new("零漂移拖拽", 28.0).category(if is_zh { "交互" } else { "UX" }),
        WordCloudItem::new("WCAG AA", 25.0).category(if is_zh { "质量" } else { "Quality" }),
        WordCloudItem::new("矢量地图", 22.0).category(if is_zh { "图表" } else { "Chart" }),
    ];

    let word_cloud = WordCloudChart::new("doc-wordcloud", wc_items.clone())
        .title(if is_zh { "中英混排阿基米德螺线词云（默认水平 / 可切正交 0°/90°）" } else { "Mixed CJK/Latin WordCloud (Horizontal Default / Orthogonal Toggle)" })
        .min_font_size(11.0)
        .max_font_size(30.0)
        .default_rotation(WordCloudRotation::Horizontal)
        .show_rotation_toggle(true)
        .height(296.0)
        .build(cx);

    let wc_mask = WordCloudChart::new("doc-wordcloud-mask", wc_items)
        .title(if is_zh { "轮廓蒙版词云（Circle / Diamond / Heart / Cloud）" } else { "Silhouette Mask WordCloud" })
        .min_font_size(10.0)
        .max_font_size(26.0)
        .default_mask(WordCloudMask::Heart)
        .show_mask_toggle(true)
        .height(296.0)
        .build(cx);

    let packing = CirclePackingChart::new(
        "doc-circle-packing",
        vec![
            CirclePackingNode::group(
                "core",
                if is_zh { "核心层" } else { "Core Layer" },
                vec![
                    CirclePackingNode::leaf("tokens", "antd-tokens", 68.0),
                    CirclePackingNode::leaf("prim", "antd-primitives", 124.0),
                    CirclePackingNode::leaf("widgets", "antd-widgets", 260.0),
                ],
            ),
            CirclePackingNode::group(
                "desktop",
                if is_zh { "桌面套件" } else { "Desktop Suite" },
                vec![
                    CirclePackingNode::group(
                        "charts",
                        if is_zh { "数据图表" } else { "Charts" },
                        vec![
                            CirclePackingNode::leaf("gauge", "Gauge", 42.0),
                            CirclePackingNode::leaf("venn", "Venn", 36.0),
                            CirclePackingNode::leaf("wc", "WordCloud", 48.0),
                            CirclePackingNode::leaf("cp", "Packing", 52.0),
                        ],
                    ),
                    CirclePackingNode::leaf("grid", "VirtualDataGrid", 168.0),
                    CirclePackingNode::leaf("dock", "SplitWorkspace", 92.0),
                ],
            ),
            CirclePackingNode::group(
                "pro",
                if is_zh { "专业模板" } else { "Pro Kit" },
                vec![
                    CirclePackingNode::leaf("table", "ProTable", 112.0),
                    CirclePackingNode::leaf("form", "ProForm", 88.0),
                    CirclePackingNode::leaf("layout", "ProLayout", 74.0),
                ],
            ),
        ],
    )
    .title(if is_zh { "层级圆填充图（点击分组下钻 + 面包屑 / Esc 返回）" } else { "Hierarchical CirclePacking (Click to Drilldown)" })
    .unit(" KB")
    .height(336.0)
    .build(cx);

    let demos = vec![
        CodeBoxSpec::new(
            "chart-wordcloud-demo",
            if is_zh { "WordCloudChart 词云图" } else { "WordCloudChart" },
            if is_zh {
                "确定性阿基米德螺线布局与 AABB 碰撞检测，精确区分 CJK（~1.0em）与拉丁字符宽度，零重叠零越界。"
            } else {
                "Deterministic Archimedean spiral with AABB collision rejection using accurate CJK (~1.0em) vs Latin (~0.58em) width estimates."
            },
            "WordCloudChart::new(\"wc\", items).min_font_size(11.0).max_font_size(30.0).build(cx)",
            word_cloud,
        )
        .full_width(true),
        CodeBoxSpec::new(
            "chart-wordcloud-mask",
            if is_zh { "轮廓蒙版词云（心形 / 云朵 / 圆形 / 菱形）" } else { "Silhouette Mask WordCloud" },
            if is_zh { "纯 Rust SDF 点在轮廓内判断，支持切换 Heart / Cloud / Circle / Diamond 蒙版。" } else { "Pure-Rust SDF silhouette rejection supporting Heart, Cloud, Circle, and Diamond masks." },
            "WordCloudChart::new(\"wcm\", items).default_mask(WordCloudMask::Heart).show_mask_toggle(true).build(cx)",
            wc_mask,
        )
        .full_width(true),
        CodeBoxSpec::new(
            "chart-circle-packing-demo",
            if is_zh { "CirclePackingChart 圆填充图" } else { "CirclePackingChart" },
            if is_zh {
                "纯 Rust 递归前链圆填充算法，真圆 1:1 渲染保证同级互不重叠、子节点严格内含于父圆；支持下钻、面包屑与 Esc 返回。"
            } else {
                "Pure-Rust recursive front-chain circle packing rendered 1:1 as true circles with click drilldown, breadcrumbs, and Esc return."
            },
            "CirclePackingChart::new(\"cp\", nodes).unit(\" KB\").build(cx)",
            packing,
        )
        .full_width(true),
    ];
    let api = vec![
        ApiRow::new(
            "WordCloudItem",
            if is_zh { "词条文本、权重、可选颜色与分类" } else { "Word text, weight, optional color & category" },
            "struct",
            "—",
        ),
        ApiRow::new(
            "WordCloudRotation",
            if is_zh { "Horizontal（0°）/ Orthogonal（0°/90° 正交堆叠）" } else { "Horizontal (0°) / Orthogonal (0°/90° collision-free)" },
            "enum",
            "Horizontal",
        ),
        ApiRow::new(
            "compute_word_cloud_layout",
            if is_zh { "确定性无重叠螺线布局函数" } else { "Deterministic non-overlapping spiral layout fn" },
            "fn",
            "—",
        ),
        ApiRow::new(
            "CirclePackingNode",
            if is_zh { "递归叶子/分组层级节点" } else { "Recursive leaf/group hierarchy node" },
            "struct",
            "—",
        ),
        ApiRow::new(
            "compute_circle_packing",
            if is_zh { "递归圆填充坐标计算函数" } else { "Recursive circle-packing layout fn" },
            "fn",
            "—",
        ),
    ];
    let tokens = vec![
        TokenRow::new(
            "ensure_chart_aa_contrast",
            if is_zh { "自动校准词条与标签 WCAG AA 对比度" } else { "Auto-calibrated WCAG AA text contrast" },
            "fn",
            ">= 4.5:1",
        ),
        TokenRow::new(
            "chart_palette_10",
            if is_zh { "浅/深主题 10 色分类色板" } else { "Light/Dark calibrated 10-color palette" },
            "[Color; 10]",
            "theme",
        ),
    ];
    render_doc_page(meta, s, cx, false, demos, api, tokens)
}
