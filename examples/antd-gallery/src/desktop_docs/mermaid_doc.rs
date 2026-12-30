//! Interactive Desktop Showcase for native `Mermaid` (`desktop-mermaid`).

use antd_rune::desktop::{
    Mermaid, MermaidHover, MermaidTheme, MermaidVariant, SyntaxMermaid, mermaid_themes,
};
use antd_rune::icons::{self, AntIcon};
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use rune::{Cursor, El, col, el, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::state::GalleryState;

pub const MERMAID_STREAM_FLOW: &str = r#"flowchart TD
  A[User message] --> B{Has tool call?}
  B -->|Yes| C[Run tool]
  C --> D[(Vector DB)]
  D --> E[Compose answer]
  B -->|No| E
  subgraph Agent
    C
    D
  end
"#;

const SAMPLE_FLOWCHART: &str = r#"flowchart LR
  U[User] --> A[Agent Router]
  A -->|Tool| T[Search Engine]
  A -->|Direct| L[LLM Stream]
  T --> L
  L --> R([Final Response])
"#;

const SAMPLE_FLOWCHART_CJK: &str = r#"flowchart LR
  subgraph S1["步骤 1：请求预处理"]
    A["接收用户输入<br>清洗与分词"]
    B["语义向量检索<br>Top-K 召回"]
  end
  subgraph S2["步骤 2：模型推理"]
    C["Prompt 拼装<br>注入上下文引用"]
    D["流式生成回复<br>实时渲染图表"]
  end
  A -->|"查询意图"| B
  B --> C
  C --> D
"#;

const SAMPLE_SEQUENCE: &str = r#"sequenceDiagram
  autonumber
  Alice->>John: Hello John, how are you?
  loop HealthCheck
    John->>John: Verify GPU pipeline
  end
  Note right of John: Native pure-Rust layout!
  John-->>Alice: Great!
  Alice-)John: See you later!
"#;

const SAMPLE_CLASS: &str = r#"classDiagram
  Animal <|-- Duck
  Animal <|-- Fish
  Animal : +int age
  Animal : +isMammal()
  class Duck {
    +String beakColor
    +swim()
    +quack()
  }
  class Fish {
    -int sizeInFeet
    -canEat()
  }
"#;

const SAMPLE_STATE: &str = r#"stateDiagram-v2
  [*] --> Idle
  Idle --> Streaming : start
  Streaming --> Settled : done
  Streaming --> Fallback : error
  Settled --> [*]
  Fallback --> Idle : retry
"#;

const SAMPLE_ER: &str = r#"erDiagram
  CUSTOMER ||--o{ ORDER : places
  ORDER ||--|{ LINE-ITEM : contains
  CUSTOMER }|..|{ DELIVERY-ADDRESS : uses
"#;

const SAMPLE_GANTT: &str = r#"gantt
  title Release Roadmap
  dateFormat YYYY-MM-DD
  section Core
    Parser & Layout :a1, 2026-01-01, 14d
    SVG Export      :after a1, 10d
  section UI
    Theme Presets   :2026-01-08, 12d
    Lightbox Modal  :8d
"#;

const SAMPLE_PIE: &str = r#"pie title Pets adopted by volunteers
  "Dogs" : 386
  "Cats" : 85
  "Rats" : 15
"#;

const SAMPLE_MINDMAP: &str = r#"mindmap
  root((Ant Design Rune))
    Mermaid
      17 Diagrams
      16 Themes
      Streaming
    Actions
      Copy
      Export SVG
      Lightbox
"#;

const SAMPLE_TIMELINE: &str = r#"timeline
  title antd-rune Milestones
  2025 : Token Pipeline : Core Primitives
  2026 Q1 : 71 Tier-1 Widgets
  2026 Q4 : Native Mermaid Suite
"#;

const SAMPLE_JOURNEY: &str = r#"journey
  title Build a diagram
  section Author
    Write syntax: 5: Developer
    Pick theme: 4: Developer
  section Share
    Preview & zoom: 5: Reviewer
    Export SVG: 5: Designer
"#;

const SAMPLE_GIT: &str = r#"gitGraph
  commit id: "init"
  branch feat/mermaid
  commit id: "themes"
  commit id: "lightbox"
  checkout main
  merge feat/mermaid tag: "v0.1"
"#;

const SAMPLE_QUADRANT: &str = r#"quadrantChart
  title Feature Priority Matrix
  x-axis Low Effort --> High Effort
  y-axis Low Impact --> High Impact
  quadrant-1 Strategic
  quadrant-2 Quick Wins
  quadrant-3 Defer
  quadrant-4 Fill-ins
  Streaming: [0.35, 0.85]
  Lightbox: [0.40, 0.72]
  SVG Export: [0.22, 0.65]
  Theme Picker: [0.18, 0.58]
"#;

const SAMPLE_XY: &str = r#"xychart-beta
  title "Monthly Throughput"
  x-axis [Jan, Feb, Mar, Apr, May]
  y-axis "Tasks" 0 --> 100
  bar [32, 48, 64, 78, 92]
  line [28, 44, 58, 72, 88]
"#;

const SAMPLE_SANKEY: &str = r#"sankey-beta
  Tokens,Primitives,40
  Primitives,Widgets,24
  Primitives,Desktop,16
  Desktop,Mermaid,8
"#;

const SAMPLE_BLOCK: &str = r#"block-beta
  columns 3
  UI["Mermaid UI"] Engine["rune-mermaid"] Output["GPU / SVG"]
  UI --> Engine
  Engine --> Output
"#;

const SAMPLE_REQUIREMENT: &str = r#"requirementDiagram
  requirement native_render {
    id: REQ-1
    text: Pure Rust GPU rendering
    risk: low
    verifymethod: test
  }
  element mermaid_widget {
    type: component
  }
  mermaid_widget - satisfies -> native_render
"#;

const SAMPLE_C4: &str = r#"C4Context
  Person(user, "User", "Views diagrams")
  System(app, "antd-rune", "Native GPU desktop UI")
  Rel(user, app, "Interacts")
"#;

const DIAGRAM_OPTIONS: [(&str, &str, &str); 18] = [
    ("flowchart", "Flowchart", SAMPLE_FLOWCHART),
    ("flowchart-cjk", "Flowchart CJK/<br>", SAMPLE_FLOWCHART_CJK),
    ("sequence", "Sequence", SAMPLE_SEQUENCE),
    ("class", "Class", SAMPLE_CLASS),
    ("state", "State", SAMPLE_STATE),
    ("er", "ER", SAMPLE_ER),
    ("gantt", "Gantt", SAMPLE_GANTT),
    ("pie", "Pie", SAMPLE_PIE),
    ("mindmap", "Mindmap", SAMPLE_MINDMAP),
    ("timeline", "Timeline", SAMPLE_TIMELINE),
    ("journey", "Journey", SAMPLE_JOURNEY),
    ("git", "GitGraph", SAMPLE_GIT),
    ("quadrant", "Quadrant", SAMPLE_QUADRANT),
    ("xy", "XY Chart", SAMPLE_XY),
    ("sankey", "Sankey", SAMPLE_SANKEY),
    ("block", "Block", SAMPLE_BLOCK),
    ("requirement", "Requirement", SAMPLE_REQUIREMENT),
    ("c4", "C4Context", SAMPLE_C4),
];

fn sample_for_key(key: &str) -> &'static str {
    DIAGRAM_OPTIONS
        .iter()
        .find(|(k, _, _)| *k == key)
        .map(|(_, _, src)| *src)
        .unwrap_or(SAMPLE_FLOWCHART)
}

pub fn doc_mermaid(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let ds = &s.desktop;

    // ── Demo 1: Interactive Playground (17 types + CJK x 16 built-in themes x 3 variants) ──
    let diagram_select = Select::new(
        "dmm-diagram-sel",
        DIAGRAM_OPTIONS
            .iter()
            .map(|(k, lbl, _)| SelectOption::new(*k, *lbl))
            .collect(),
    )
    .value(Some(ds.mermaid_diagram.as_str()))
    .width(172.0)
    .on_choose::<GalleryState>(|st, v, _| {
        st.desktop.mermaid_diagram = v.to_owned();
    })
    .build(cx);

    let theme_select = Select::new(
        "dmm-theme-sel",
        mermaid_themes()
            .iter()
            .map(|m| SelectOption::new(m.id, m.display_name))
            .collect(),
    )
    .value(Some(ds.mermaid_theme.id()))
    .width(176.0)
    .on_choose::<GalleryState>(|st, id, _| {
        if let Some(t) = MermaidTheme::from_id(id) {
            st.desktop.mermaid_theme = t;
        }
    })
    .build(cx);

    let variant_seg = Segmented::new(
        "dmm-variant-seg",
        vec![
            SegmentedOption::new("filled", "Filled"),
            SegmentedOption::new("outlined", "Outlined"),
            SegmentedOption::new("borderless", "Borderless"),
        ],
        match ds.mermaid_variant {
            MermaidVariant::Filled => "filled",
            MermaidVariant::Outlined => "outlined",
            MermaidVariant::Borderless => "borderless",
        },
    )
    .on_change::<GalleryState>(|st, v, _| {
        st.desktop.mermaid_variant = match v {
            "outlined" => MermaidVariant::Outlined,
            "borderless" => MermaidVariant::Borderless,
            _ => MermaidVariant::Filled,
        };
    })
    .build(cx);

    let hover_seg = Segmented::new(
        "dmm-hover-seg",
        vec![
            SegmentedOption::new("off", "Off"),
            SegmentedOption::new("edges", "Edges"),
            SegmentedOption::new("neighbours", "Neighbours"),
        ],
        match ds.mermaid_hover {
            MermaidHover::Off => "off",
            MermaidHover::Edges => "edges",
            MermaidHover::Neighbours => "neighbours",
        },
    )
    .on_change::<GalleryState>(|st, v, _| {
        st.desktop.mermaid_hover = match v {
            "off" => MermaidHover::Off,
            "neighbours" => MermaidHover::Neighbours,
            _ => MermaidHover::Edges,
        };
    })
    .build(cx);

    let shadow_sw = row()
        .gap(6.0)
        .center_y()
        .child(
            text(if is_zh { "阴影" } else { "Shadow" })
                .font(theme.font_sm())
                .color(theme.color_text_secondary),
        )
        .child(
            Switch::new("dmm-shadow-sw", ds.mermaid_shadow)
                .label(if is_zh { "阴影" } else { "Shadow" })
                .size(ComponentSize::Small)
                .on_change(|st: &mut GalleryState| {
                    st.desktop.mermaid_shadow = !st.desktop.mermaid_shadow;
                })
                .build(cx),
        );

    let playground_src = sample_for_key(&ds.mermaid_diagram);
    let playground_mermaid = Mermaid::new("dmm-pg-mermaid", playground_src)
        .theme(ds.mermaid_theme)
        .variant(ds.mermaid_variant)
        .shadow(ds.mermaid_shadow)
        .hover(ds.mermaid_hover)
        .exportable(true)
        .on_copy::<GalleryState>(|st, content, _| {
            st.desktop.mermaid_last_action = format!("Copied {} chars", content.len());
        })
        .on_export_svg::<GalleryState>(|st, svg, _| {
            st.desktop.mermaid_svg_bytes = svg.len();
            st.desktop.mermaid_last_action = format!("Exported SVG ({} B)", svg.len());
        })
        .build(cx);

    let d_playground = col()
        .w_full()
        .min_w(0.0)
        .gap(12.0)
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(10.0)
                .center_y()
                .child(diagram_select)
                .child(theme_select)
                .child(variant_seg)
                .child(hover_seg)
                .child(shadow_sw),
        )
        .child(playground_mermaid)
        .child(
            text(if is_zh {
                "提示：悬停图表节点可高亮关联连线，悬停右上角显示复制/导出/预览操作，点击图表可打开缩放平移灯箱。"
            } else {
                "Hover nodes to highlight edges, hover top-right for Copy/Export/Preview actions, or click the diagram to open the zoom/pan lightbox."
            })
            .font(theme.font_sm())
            .color(theme.color_text_secondary)
            .wrap(),
        );

    // ── Demo 2: FullFeatured collapsible header + Source toggle + custom actions_render ──
    let full_featured = Mermaid::new("dmm-ff-mermaid", SAMPLE_SEQUENCE)
        .full_featured(true)
        .file_name("agent-request.mmd")
        .variant(MermaidVariant::Outlined)
        .show_code_toggle(true)
        .exportable(true)
        .expanded(ds.mermaid_expanded)
        .on_expand_change::<GalleryState>(|st, exp, _| {
            st.desktop.mermaid_expanded = exp;
            st.desktop.mermaid_last_action = if exp {
                "Expanded".into()
            } else {
                "Collapsed".into()
            };
        })
        .on_copy::<GalleryState>(|st, src, _| {
            st.desktop.mermaid_last_action = format!("Copied {} chars", src.len());
        })
        .on_export_svg::<GalleryState>(|st, svg, _| {
            st.desktop.mermaid_svg_bytes = svg.len();
            st.desktop.mermaid_last_action = format!("Exported SVG ({} B)", svg.len());
        })
        .actions_render(|act, scx| {
            let th = scx.theme();
            let custom_btn = el()
                .key("dmm-ff-custom-action")
                .role("button")
                .label("Inspect SVG bytes")
                .size(26.0, 26.0)
                .radius(th.border_radius_sm)
                .center()
                .hover_group_pointer()
                .hover_fill(th.color_fill_secondary)
                .cursor(Cursor::Pointer)
                .focusable(true)
                .keyboard_focus_only()
                .press_on_return()
                .on_press({
                    let cached_bytes = act.svg.as_ref().map(String::len);
                    move |st: &mut GalleryState| {
                        let bytes = cached_bytes.unwrap_or_else(|| {
                            antd_rune::desktop::render_mermaid_svg(
                                SAMPLE_SEQUENCE,
                                MermaidTheme::Default,
                                &st.theme(),
                            )
                            .map_or(0, |svg| svg.len())
                        });
                        st.desktop.mermaid_svg_bytes = bytes;
                        st.desktop.mermaid_last_action = format!("Custom action: SVG {bytes} B");
                    }
                })
                .child(
                    AntIcon::new(&icons::INFO_CIRCLE)
                        .size(14.0)
                        .color(th.color_text_secondary)
                        .group_color(th.primary.text)
                        .build(scx),
                );
            row()
                .gap(4.0)
                .center_y()
                .child(act.original_node.clone())
                .child(custom_btn)
        })
        .build(cx);

    let d_full = col()
        .w_full()
        .min_w(0.0)
        .gap(10.0)
        .child(full_featured)
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(8.0)
                .center_y()
                .child(
                    Tag::new(ds.mermaid_last_action.clone())
                        .key("dmm-ff-status")
                        .color(TagColor::Processing)
                        .build(cx),
                )
                .child(
                    Tag::new(format!("SVG: {} B", ds.mermaid_svg_bytes))
                        .key("dmm-ff-svg-bytes")
                        .build(cx),
                ),
        );

    // ── Demo 3: Streaming fence preservation ──
    let stream_len = ds.mermaid_stream_len.min(MERMAID_STREAM_FLOW.len());
    let stream_slice = &MERMAID_STREAM_FLOW[..stream_len];
    let stream_incomplete = stream_len < MERMAID_STREAM_FLOW.len();
    let streaming_now = ds.mermaid_stream_active && stream_incomplete;
    let paused_mid_stream = !ds.mermaid_stream_active && stream_incomplete;

    let d_stream = col()
        .w_full()
        .min_w(0.0)
        .gap(12.0)
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(8.0)
                .center_y()
                .child(
                    Button::new(if is_zh { "重新流式播放" } else { "Restart streaming" })
                        .key("dmm-stream-start")
                        .primary()
                        .size(ComponentSize::Small)
                        .on_press(|st: &mut GalleryState| st.desktop.start_mermaid_stream())
                        .build(cx),
                )
                .child(
                    Button::new(if paused_mid_stream {
                        if is_zh { "继续" } else { "Resume" }
                    } else if is_zh {
                        "暂停"
                    } else {
                        "Pause"
                    })
                    .key("dmm-stream-pause")
                    .size(ComponentSize::Small)
                    .disabled(!stream_incomplete)
                    .on_press(move |st: &mut GalleryState| {
                        if paused_mid_stream {
                            st.desktop.resume_mermaid_stream();
                        } else {
                            st.desktop.pause_mermaid_stream();
                        }
                    })
                    .build(cx),
                )
                .child(
                    Button::new(if is_zh { "立即完成" } else { "Complete" })
                        .key("dmm-stream-finish")
                        .size(ComponentSize::Small)
                        .on_press(|st: &mut GalleryState| st.desktop.finish_mermaid_stream())
                        .build(cx),
                )
                .child(
                    Tag::new(if streaming_now {
                        format!("Streaming {stream_len} / {}", MERMAID_STREAM_FLOW.len())
                    } else if paused_mid_stream {
                        format!(
                            "Paused {stream_len} / {} · 0 FPS",
                            MERMAID_STREAM_FLOW.len()
                        )
                    } else {
                        "Idle · 0 FPS".into()
                    })
                    .key("dmm-stream-badge")
                    .color(if streaming_now {
                        TagColor::Processing
                    } else if paused_mid_stream {
                        TagColor::Warning
                    } else {
                        TagColor::Success
                    })
                    .build(cx),
                ),
        )
        .child(
            SyntaxMermaid::new("dmm-stream-diagram", stream_slice)
                .variant(MermaidVariant::Outlined)
                .animated(stream_incomplete)
                .build(cx),
        );

    // ── Demo 4: Multi-diagram responsive grid + graceful MermaidFallback ──
    let grid_cards = Row::new()
        .gutter(16.0, 16.0)
        .cols([
            Col::new(
                12,
                Mermaid::new("dmm-card-pie", SAMPLE_PIE)
                    .variant(MermaidVariant::Outlined)
                    .theme(MermaidTheme::ClassicLight)
                    .previewable(true)
                    .build(cx),
            )
            .xs(24)
            .lg(12),
            Col::new(
                12,
                Mermaid::new("dmm-card-state", SAMPLE_STATE)
                    .variant(MermaidVariant::Filled)
                    .theme(MermaidTheme::TokyoNight)
                    .previewable(true)
                    .build(cx),
            )
            .xs(24)
            .lg(12),
        ])
        .build(cx);

    let gallery_extra_row = Row::new()
        .gutter(16.0, 16.0)
        .cols([
            Col::new(
                12,
                Mermaid::new("dmm-card-git", SAMPLE_GIT)
                    .variant(MermaidVariant::Outlined)
                    .theme(MermaidTheme::ClassicLight)
                    .previewable(true)
                    .build(cx),
            )
            .xs(24)
            .lg(12),
            Col::new(
                12,
                Mermaid::new("dmm-card-c4", SAMPLE_C4)
                    .variant(MermaidVariant::Outlined)
                    .theme(MermaidTheme::TokyoNight)
                    .previewable(true)
                    .build(cx),
            )
            .xs(24)
            .lg(12),
        ])
        .build(cx);

    let d_gallery = col()
        .w_full()
        .min_w(0.0)
        .gap(16.0)
        .child(grid_cards)
        .child(gallery_extra_row);

    let demos = vec![
        CodeBoxSpec::new(
            "dmm-playground",
            if is_zh {
                "17 类原生图表与 16 套内置主题"
            } else {
                "17 Diagram Types & 16 Built-in Themes"
            },
            if is_zh {
                "纯 Rust rune-mermaid 引擎渲染，覆盖全部 16 套内置主题、3 种容器变体、悬停关联高亮、导出 SVG 及灯箱缩放平移预览。"
            } else {
                "Pure-Rust rune-mermaid engine with all 16 built-in themes, 3 variants, hover highlighting, SVG export, and zoom/pan lightbox."
            },
            r#"Mermaid::new("diagram", source)
    .theme(MermaidTheme::TokyoNight)
    .variant(MermaidVariant::Filled)
    .hover(MermaidHover::Edges)
    .exportable(true)
    .build(cx)"#,
            d_playground,
        ),
        CodeBoxSpec::new(
            "dmm-full-featured",
            if is_zh {
                "FullFeatured 折叠头栏、源码切换与自定义操作"
            } else {
                "FullFeatured Chrome, Source Toggle & actionsRender"
            },
            if is_zh {
                "内置 FullFeatured 头部栏：可折叠面板、查看源码切换、SVG 导出及 actions_render 扩展按钮。"
            } else {
                "FullFeatured header with expand/collapse, source/diagram toggle, SVG export, and custom actions_render slot."
            },
            r#"Mermaid::new("seq", source)
    .full_featured(true)
    .file_name("agent-request.mmd")
    .show_code_toggle(true)
    .exportable(true)
    .actions_render(|act, cx| custom_row(act, cx))
    .build(cx)"#,
            d_full,
        ),
        CodeBoxSpec::new(
            "dmm-streaming",
            if is_zh {
                "流式增量渲染（官方 FenceId 保帧 + render_streamed 落位）"
            } else {
                "Streaming Incremental Render"
            },
            if is_zh {
                "对齐官方 rune-mermaid / rune-kit 流式管线：仅向 try_render_streaming_fence 与 may_draw 传入完整换行行（未出现完整表头时静默占位不闪错），减弱动效下仍保帧并瞬时落位，结束时调用 forget_fence + render_streamed 平滑收尾至 0-FPS 空闲。"
            } else {
                "Follows the official rune-mermaid / rune-kit streaming pipeline: feeds complete newline-terminated lines to try_render_streaming_fence and may_draw, keeps FenceId hold + steady layout under reduced motion with instant changes, and settles via forget_fence + render_streamed to 0-FPS idle."
            },
            r#"SyntaxMermaid::new("stream", partial_src)
    .variant(MermaidVariant::Outlined)
    .animated(streaming)
    .build(cx)"#,
            d_stream,
        ),
        CodeBoxSpec::new(
            "dmm-gallery-fallback",
            if is_zh {
                "多主题并排网格（Pie / State / GitGraph / C4）"
            } else {
                "Multi-Theme Grid (Pie / State / GitGraph / C4)"
            },
            if is_zh {
                "独立预设主题卡片可与亮/暗外壳共存，展示饼图、状态机、Git 分支图与 C4 上下文架构图的矢量渲染效果（不支持或无效语法仍可通过 Mermaid API 自动回退为告警源码视图）。"
            } else {
                "Preset palettes render independently from shell polarity across pie, state, gitGraph, and C4Context diagrams."
            },
            r#"Mermaid::new("c4", "C4Context\n  Person(u, \"User\")\n  System(app, \"antd-rune\")\n  Rel(u, app, \"Uses\")")
    .variant(MermaidVariant::Outlined)
    .theme(MermaidTheme::TokyoNight)
    .build(cx)"#,
            d_gallery,
        ),
    ];

    let api_rows = vec![
        ApiRow::new("theme", if is_zh { "主题预设（Default + 15 预设）" } else { "Diagram theme preset" }, "MermaidTheme", "Default"),
        ApiRow::new("variant", if is_zh { "容器变体" } else { "Container style variant" }, "MermaidVariant", "Filled"),
        ApiRow::new("animated", if is_zh { "流式增量渲染与保帧模式" } else { "Incremental streaming fence mode" }, "bool", "false"),
        ApiRow::new("full_featured", if is_zh { "带折叠头栏与文件名模式" } else { "Collapsible header chrome" }, "bool", "false"),
        ApiRow::new("copyable / exportable / previewable", if is_zh { "复制 / 导出 SVG / 灯箱预览开关" } else { "Copy / SVG export / lightbox flags" }, "bool", "true / false / true"),
        ApiRow::new("show_code_toggle", if is_zh { "FullFeatured 下源码/图表切换按钮" } else { "Source vs diagram toggle button" }, "bool", "false"),
        ApiRow::new("hover", if is_zh { "节点与连线悬停高亮级别" } else { "Hover highlight mode" }, "MermaidHover", "Edges"),
        ApiRow::new("actions_render / body_render", if is_zh { "自定义操作区 / 图表体包装" } else { "Custom action & body slots" }, "Rc<dyn Fn(...) -> El>", "None"),
        ApiRow::new("to_svg / to_svg_bare", if is_zh { "导出自包含矢量 SVG 字符串" } else { "Serialize self-contained SVG" }, "Result<String, MermaidError>", "-"),
    ];

    let token_rows = vec![
        TokenRow::new("color_bg_container / color_fill_quaternary", if is_zh { "Default 动态底色与节点填充" } else { "Dynamic Default surface fills" }, "Color", "colorBgContainer"),
        TokenRow::new("color_border / primary.base", if is_zh { "边框与悬停高亮强调色" } else { "Border and hover accent color" }, "Color", "colorBorder / colorPrimary"),
        TokenRow::new("warning.bg / warning.border", if is_zh { "Note 注释卡片底色与边框" } else { "Diagram note surface and border" }, "Color", "colorWarningBg"),
        TokenRow::new("motion", if is_zh { "减弱动效时禁用流式弹簧过渡" } else { "Disables streaming springs when false" }, "bool", "true"),
    ];

    render_doc_page(meta, s, cx, false, demos, api_rows, token_rows)
}
