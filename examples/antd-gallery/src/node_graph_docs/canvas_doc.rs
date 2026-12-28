//! Flagship interactive **NodeGraph / FlowCanvas** workbench (`node-graph-canvas`) featuring
//! 8 creative flagship presets, gallery action bar, focus canvas mode (`>= 740px`), bilingual
//! API/Token tables, and extensibility guide for `NodeRenderer` & `FlowController`.

use antd_rune::icons;
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::node_graph::{
    BackgroundVariant, EdgeType, FlowCanvas, FlowController, MarkerType, NodeGraphPreset,
    PanelPosition, stage_minimap_node_color,
};
use antd_rune::prelude::*;
use rune::{Color, Cursor, El, TextStyle, col, el, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page_with_toc};
use crate::state::GalleryState;

struct PresetCardMeta {
    preset: NodeGraphPreset,
    accent: u32,
    zh_title: &'static str,
    en_title: &'static str,
    zh_tag: &'static str,
    en_tag: &'static str,
}

const PRESET_CARDS: [PresetCardMeta; 8] = [
    PresetCardMeta {
        preset: NodeGraphPreset::AiAgentWorkflow,
        accent: 0x1677FF,
        zh_title: "AI Agent 编排",
        en_title: "AI Agent",
        zh_tag: "Quick-Add · 脉冲",
        en_tag: "Quick-Add · Trace",
    },
    PresetCardMeta {
        preset: NodeGraphPreset::AiVideoPipeline,
        accent: 0xEB2F96,
        zh_title: "AI 视频生成流",
        en_title: "AI Video Pipeline",
        zh_tag: "分镜 · 步进 · 胶片",
        en_tag: "Storyboard · Stepper",
    },
    PresetCardMeta {
        preset: NodeGraphPreset::Procedural3DModeling,
        accent: 0xFA8C16,
        zh_title: "3D 建模 / PBR",
        en_title: "3D PBR Shader",
        zh_tag: "线框 · CSG · 色板",
        en_tag: "PBR · Wireframe",
    },
    PresetCardMeta {
        preset: NodeGraphPreset::InfiniteWhiteboard,
        accent: 0x52C41A,
        zh_title: "无限白板画布",
        en_title: "Infinite Whiteboard",
        zh_tag: "悬浮边 · 便签清单",
        en_tag: "Floating · Checklist",
    },
    PresetCardMeta {
        preset: NodeGraphPreset::GameLogicBlueprint,
        accent: 0x722ED1,
        zh_title: "游戏逻辑蓝图",
        en_title: "Game Blueprint",
        zh_tag: "Exec · 折叠宏分组",
        en_tag: "Blueprint · Macro",
    },
    PresetCardMeta {
        preset: NodeGraphPreset::LargeBlueprint120,
        accent: 0x13C2C2,
        zh_title: "120+ 拓扑蓝图",
        en_title: "120+ Scale Graph",
        zh_tag: "虚拟化 · 搜索跳转",
        en_tag: "120+ · Virtualized",
    },
    PresetCardMeta {
        preset: NodeGraphPreset::ScadaProcessFlow,
        accent: 0x2F54EB,
        zh_title: "SCADA 工艺流",
        en_title: "SCADA Process",
        zh_tag: "PID 棒图 · 阀门微调",
        en_tag: "PID · Valve Bar",
    },
    PresetCardMeta {
        preset: NodeGraphPreset::SubFlowPipeline,
        accent: 0x9254DE,
        zh_title: "嵌套 SubFlow",
        en_title: "Nested SubFlow",
        zh_tag: "多层折叠 · Parent 边界",
        en_tag: "Nested · Extent",
    },
];

fn active_preset_meta(p: NodeGraphPreset) -> &'static PresetCardMeta {
    PRESET_CARDS
        .iter()
        .find(|m| m.preset == p)
        .unwrap_or(&PRESET_CARDS[0])
}

fn workbench_action_btn(
    key: &'static str,
    label: &'static str,
    active: bool,
    primary_solid: bool,
    accent: Color,
    theme: &AntTheme,
    on_press: impl Fn(&mut GalleryState, &mut rune::Tx) + 'static,
) -> El {
    let fill = if primary_solid {
        theme.primary.base
    } else if active {
        theme.primary.bg
    } else {
        theme.color_fill_quaternary
    };
    let fg = if primary_solid {
        Color::WHITE
    } else if active {
        theme.primary.text
    } else {
        theme.color_text
    };
    el().key(key)
        .role("button")
        .label(label)
        .h(28.0)
        .px(10.0)
        .radius(theme.border_radius_sm)
        .fill(fill)
        .border(
            1.0,
            if primary_solid {
                theme.primary.base
            } else if active {
                accent.alpha(0.65)
            } else {
                theme.color_border
            },
        )
        .cursor(Cursor::Pointer)
        .focusable(true)
        .keyboard_focus_only()
        .press_on_return()
        .shrink_by(0.0)
        .center()
        .on_press(on_press)
        .child(
            text(label)
                .font(TextStyle::new(11.5, if primary_solid { 600.0 } else { 500.0 }).lh(14.0))
                .color(fg),
        )
}

fn build_action_controls(
    s: &GalleryState,
    ctrl: FlowController,
    is_zh: bool,
    theme: &AntTheme,
    focus_mode: bool,
) -> El {
    let ng = &s.node_graph;
    let trace_running = ctrl.is_trace_running();
    let is_floating = ctrl
        .edge_type_opt()
        .map_or(ng.floating_edges, |et| et == EdgeType::Floating);
    let ctrl_trace = ctrl.clone();
    let ctrl_search = ctrl.clone();
    let ctrl_float = ctrl;
    row()
        .gap(6.0)
        .center_y()
        .shrink_by(0.0)
        .child(workbench_action_btn(
            "ng-act-trace",
            if is_zh {
                if trace_running { "停止脉冲" } else { "运行脉冲" }
            } else if trace_running {
                "Stop Trace"
            } else {
                "Run Trace"
            },
            trace_running,
            false,
            theme.primary.base,
            theme,
            move |_, tx| {
                ctrl_trace.toggle_trace(tx);
            },
        ))
        .child(workbench_action_btn(
            "ng-act-search",
            if is_zh { "搜索 (Ctrl+F)" } else { "Search (Ctrl+F)" },
            false,
            false,
            theme.primary.base,
            theme,
            move |_, tx| {
                ctrl_search.open_search_and_focus(tx);
            },
        ))
        .child(workbench_action_btn(
            "ng-act-inspector",
            if is_zh {
                if ng.show_inspector { "收起检查器" } else { "展开检查器" }
            } else if ng.show_inspector {
                "Hide Inspector"
            } else {
                "Show Inspector"
            },
            ng.show_inspector,
            false,
            theme.primary.base,
            theme,
            |st, _| {
                st.node_graph.show_inspector = !st.node_graph.show_inspector;
            },
        ))
        .child(workbench_action_btn(
            "ng-act-floating",
            if is_zh { "悬浮边" } else { "Floating Edge" },
            is_floating,
            false,
            theme.primary.base,
            theme,
            move |st, _| {
                let next_floating = !is_floating;
                st.node_graph.floating_edges = next_floating;
                ctrl_float.set_edge_type(if next_floating {
                    EdgeType::Floating
                } else {
                    EdgeType::Bezier
                });
            },
        ))
        .child(workbench_action_btn(
            "ng-act-focus",
            if is_zh {
                if focus_mode { "退出专注 (Esc)" } else { "全屏专注画布" }
            } else if focus_mode {
                "Exit Focus (Esc)"
            } else {
                "Focus Canvas"
            },
            focus_mode,
            focus_mode,
            theme.primary.base,
            theme,
            |st, _| {
                st.node_graph.focus_mode = !st.node_graph.focus_mode;
            },
        ))
}

fn build_workbench_canvas(
    s: &GalleryState,
    cx: &UiCtx,
    canvas_height: f32,
    focus_mode: bool,
) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let theme = cx.theme();
    let ng = &s.node_graph;
    let active_meta = active_preset_meta(ng.active_preset);
    let badge_bg = if theme.dark {
        hex(0x162232)
    } else {
        hex(0xE6F4FF)
    };
    let badge_fg = if theme.dark {
        hex(0x91CAFF)
    } else {
        hex(0x0958D9)
    };
    let corner_panel = el()
        .px(8.0)
        .h(22.0)
        .radius(11.0)
        .fill(badge_bg)
        .border(1.0, theme.primary.border)
        .center()
        .child(
            text(if is_zh {
                active_meta.zh_tag
            } else {
                active_meta.en_tag
            })
            .font(TextStyle::new(10.0, 600.0).lh(12.0))
            .color(badge_fg),
        );

    let mm_color = stage_minimap_node_color();
    let mut builder = FlowCanvas::new("doc-node-graph")
        .preset(ng.active_preset)
        .edge_type(if ng.floating_edges {
            EdgeType::Floating
        } else {
            EdgeType::Bezier
        })
        .marker_type(MarkerType::ArrowClosed)
        .background(BackgroundVariant::Dots)
        .animated_edges(false)
        .show_presets(focus_mode)
        .show_inspector(ng.show_inspector)
        .show_minimap(true)
        .minimap_zoomable(true)
        .minimap_node_color(move |n, sel| mm_color(n, sel))
        .show_controls(true)
        .show_trace_runner(true)
        .only_render_visible_elements(ng.active_preset == NodeGraphPreset::LargeBlueprint120)
        .quick_add_on_wire_drop(true)
        .auto_pan_on_node_drag(true)
        .auto_pan_on_connect(true)
        .height(canvas_height)
        .panel(PanelPosition::TopRight, corner_panel)
        .on_preset_change::<GalleryState>(|st, p, _| {
            st.node_graph.active_preset = p;
            st.node_graph.floating_edges = p == NodeGraphPreset::InfiniteWhiteboard;
        })
        .on_edge_type_change::<GalleryState>(|st, et, _| {
            st.node_graph.floating_edges = et == EdgeType::Floating;
        });
    if focus_mode {
        builder = builder.on_escape::<GalleryState>(|st, _| {
            st.node_graph.focus_mode = false;
        });
    }
    builder.build(cx)
}

/// Renders the immersive full-viewport focus workspace (hiding gallery sidebar, doc header,
/// intro bullets, preset deck, API/Token tables, and extensibility snippets).
pub fn render_focus_workspace(s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let theme = cx.theme();
    let ng = &s.node_graph;
    let ctrl = FlowController::for_ctx(cx, "doc-node-graph");
    let active_meta = active_preset_meta(ng.active_preset);

    let focus_bar = row()
        .key("ng-focus-bar")
        .w_full()
        .min_w(0.0)
        .h(36.0)
        .px(10.0)
        .radius(theme.border_radius)
        .fill(theme.color_bg_container)
        .border(1.0, theme.color_border_secondary)
        .justify_between()
        .center_y()
        .gap(8.0)
        .shrink_by(0.0)
        .child(
            row()
                .gap(8.0)
                .center_y()
                .min_w(0.0)
                .child(
                    el().h(20.0)
                        .px(8.0)
                        .radius(10.0)
                        .fill(theme.primary.bg)
                        .border(1.0, theme.primary.border)
                        .center()
                        .shrink_by(0.0)
                        .child(
                            text(if is_zh { "专注画布" } else { "Focus Mode" })
                                .font(TextStyle::new(10.5, 600.0).lh(12.0))
                                .color(theme.primary.text),
                        ),
                )
                .child(
                    el().size(8.0, 8.0)
                        .radius(4.0)
                        .fill(hex(active_meta.accent))
                        .shrink_by(0.0),
                )
                .child(
                    text(if is_zh {
                        active_meta.zh_title
                    } else {
                        active_meta.en_title
                    })
                    .font(TextStyle::new(12.5, 600.0).lh(16.0))
                    .color(theme.color_text)
                    .truncate(),
                )
                .child(
                    text(if is_zh {
                        active_meta.zh_tag
                    } else {
                        active_meta.en_tag
                    })
                    .font(TextStyle::new(11.0, 400.0).lh(14.0))
                    .color(theme.color_text_tertiary)
                    .truncate(),
                ),
        )
        .child(build_action_controls(s, ctrl, is_zh, theme, true));

    let ng_toolbar_h = if theme.viewport_width - 16.0 >= 1160.0 {
        72.0
    } else {
        103.0
    };
    let focus_canvas_h =
        (theme.viewport_height - crate::GAL_TITLEBAR_H - 16.0 - 36.0 - 6.0 - ng_toolbar_h).max(360.0);

    col()
        .key("ng-focus-workspace")
        .w_full()
        .h_full()
        .min_w(0.0)
        .min_h(0.0)
        .fill(theme.color_bg_layout)
        .padding(8.0)
        .gap(6.0)
        .child(focus_bar)
        .child(build_workbench_canvas(s, cx, focus_canvas_h, true))
}

fn render_extensibility_card(
    key: &'static str,
    title: &'static str,
    desc: &'static str,
    code: &'static str,
    is_zh: bool,
    cx: &UiCtx,
) -> El {
    let theme = cx.theme();
    let sel_tint = theme.primary.base.alpha(0.22);
    let mono = TextStyle::new(12.0, 400.0).lh(18.5).mono();
    col()
        .key(key)
        .w_full()
        .min_w(0.0)
        .radius(theme.border_radius_lg)
        .fill(theme.color_bg_container)
        .border(1.0, theme.color_border_secondary)
        .clip_rounded(theme.border_radius_lg)
        .child(
            row()
                .w_full()
                .px(18.0)
                .py(12.0)
                .justify_between()
                .center_y()
                .gap(12.0)
                .border_sides([0.0, 0.0, 1.0, 0.0], theme.color_border_secondary)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(3.0)
                        .child(
                            text(title)
                                .w_full()
                                .min_w(0.0)
                                .shrink_by(1.0)
                                .font(theme.font_strong())
                                .color(theme.color_text)
                                .selectable(true)
                                .selection_color(sel_tint)
                                .wrap(),
                        )
                        .child(
                            text(desc)
                                .w_full()
                                .min_w(0.0)
                                .shrink_by(1.0)
                                .font(theme.font_sm())
                                .color(theme.color_text_secondary)
                                .selectable(true)
                                .selection_color(sel_tint)
                                .wrap_anywhere(),
                        ),
                )
                .child(
                    el().key(format!("{key}-copy"))
                        .role("button")
                        .label(if is_zh { "复制代码示例" } else { "Copy snippet" })
                        .w(28.0)
                        .h(28.0)
                        .radius(theme.border_radius_sm)
                        .center()
                        .hover_fill(theme.color_fill_tertiary)
                        .cursor(Cursor::Pointer)
                        .focusable(true)
                        .keyboard_focus_only()
                        .press_on_return()
                        .shrink_by(0.0)
                        .on_press(move |st: &mut GalleryState, tx: &mut rune::Tx| {
                            tx.copy(code.to_owned());
                            st.copied_count += 1;
                            st.feedback.message.success(if is_zh {
                                "代码已复制到剪贴板"
                            } else {
                                "Copied to clipboard"
                            });
                        })
                        .child(
                            AntIcon::new(&icons::COPY)
                                .size(14.0)
                                .color(theme.color_text_secondary)
                                .build(cx),
                        ),
                ),
        )
        .child(
            el().w_full()
                .min_w(0.0)
                .clip_x()
                .px(18.0)
                .py(14.0)
                .fill(theme.color_fill_quaternary)
                .selection_group(true)
                .child(
                    text(code)
                        .w_full()
                        .min_w(0.0)
                        .shrink_by(1.0)
                        .font(mono)
                        .color(theme.color_text)
                        .selectable(true)
                        .selection_color(sel_tint)
                        .wrap_anywhere(),
                ),
        )
}

pub fn render(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let theme = cx.theme();
    let ng = &s.node_graph;
    let ctrl = FlowController::for_ctx(cx, "doc-node-graph");
    let active_meta = active_preset_meta(ng.active_preset);

    // Deterministic 2-row x 4-column flagship preset deck (zero wrapping, zero height jump).
    let build_preset_card = |m: &'static PresetCardMeta| {
        let is_active = ng.active_preset == m.preset;
        let accent = hex(m.accent);
        let fill = if is_active {
            alpha_over(
                accent.alpha(if theme.dark { 0.20 } else { 0.10 }),
                theme.color_bg_container,
            )
        } else {
            theme.color_bg_container
        };
        let title_str = if is_zh { m.zh_title } else { m.en_title };
        let tag_str = if is_zh { m.zh_tag } else { m.en_tag };
        let p = m.preset;
        col()
            .key(format!("ng-deck-{p:?}"))
            .role("button")
            .label(format!("{title_str} ({tag_str})"))
            .grow(1.0)
            .min_w(0.0)
            .h(54.0)
            .px(10.0)
            .py(7.0)
            .gap(4.0)
            .justify_center()
            .radius(theme.border_radius)
            .fill(fill)
            .border(
                if is_active { 1.5 } else { 1.0 },
                if is_active {
                    accent
                } else {
                    theme.color_border_secondary
                },
            )
            .cursor(Cursor::Pointer)
            .focusable(true)
            .keyboard_focus_only()
            .press_on_return()
            .on_press(move |st: &mut GalleryState| {
                st.node_graph.active_preset = p;
                st.node_graph.floating_edges = p == NodeGraphPreset::InfiniteWhiteboard;
            })
            .child(
                row()
                    .w_full()
                    .min_w(0.0)
                    .gap(6.0)
                    .center_y()
                    .child(
                        el().size(8.0, 8.0)
                            .radius(4.0)
                            .fill(accent)
                            .shrink_by(0.0),
                    )
                    .child(
                        text(title_str)
                            .font(TextStyle::new(12.5, if is_active { 600.0 } else { 500.0 }).lh(16.0))
                            .color(theme.color_text)
                            .grow(1.0)
                            .min_w(0.0)
                            .truncate(),
                    ),
            )
            .child(
                text(tag_str)
                    .font(TextStyle::new(10.5, 400.0).lh(13.0))
                    .color(theme.color_text_secondary)
                    .truncate(),
            )
    };

    let preset_deck = col()
        .key("ng-preset-deck")
        .w_full()
        .gap(8.0)
        .px(12.0)
        .pt(12.0)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(build_preset_card(&PRESET_CARDS[0]))
                .child(build_preset_card(&PRESET_CARDS[1]))
                .child(build_preset_card(&PRESET_CARDS[2]))
                .child(build_preset_card(&PRESET_CARDS[3])),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(build_preset_card(&PRESET_CARDS[4]))
                .child(build_preset_card(&PRESET_CARDS[5]))
                .child(build_preset_card(&PRESET_CARDS[6]))
                .child(build_preset_card(&PRESET_CARDS[7])),
        );

    let action_bar = row()
        .key("ng-workbench-actions")
        .w_full()
        .min_w(0.0)
        .px(12.0)
        .pb(4.0)
        .justify_between()
        .center_y()
        .gap(8.0)
        .child(
            row()
                .gap(6.0)
                .center_y()
                .min_w(0.0)
                .child(
                    el().size(8.0, 8.0)
                        .radius(4.0)
                        .fill(hex(active_meta.accent))
                        .shrink_by(0.0),
                )
                .child(
                    text(if is_zh {
                        active_meta.zh_title
                    } else {
                        active_meta.en_title
                    })
                    .font(TextStyle::new(12.5, 600.0).lh(16.0))
                    .color(theme.color_text)
                    .truncate(),
                )
                .child(
                    text(if is_zh {
                        active_meta.zh_tag
                    } else {
                        active_meta.en_tag
                    })
                    .font(TextStyle::new(11.0, 400.0).lh(14.0))
                    .color(theme.color_text_tertiary)
                    .truncate(),
                ),
        )
        .child(build_action_controls(s, ctrl, is_zh, theme, ng.focus_mode));

    let canvas = build_workbench_canvas(s, cx, 620.0, false);

    let workbench = col()
        .w_full()
        .min_w(0.0)
        .gap(8.0)
        .child(preset_deck)
        .child(action_bar)
        .child(canvas);

    let demos = vec![
        CodeBoxSpec::new(
            "ng-flagship-canvas",
            if is_zh {
                "8 大旗舰创意节点编排工作台（纯矢量 Shape + 全交互）"
            } else {
                "8 Flagship Creative FlowCanvas Workbench (Pure Vector Shape)"
            },
            if is_zh {
                "完整覆盖 8 大旗舰场景：AI Agent（Quick-Add + Trace）、AI 视频生成（风格芯片/三分法分镜/步进器/运镜轨迹/波形/胶片齿孔）、3D 程序化建模（等轴测线框/噪点置换/CSG 布尔/BSDF 实时着色球与色板）、无限白板（悬浮边/自适应便签/可勾选清单）、游戏逻辑蓝图（Exec 流/可折叠宏分组/双向反馈边）、120+ 大型拓扑蓝图（自动视口裁剪与统计芯片 + Ctrl+F 跳转）、SCADA（PID 棒图/阀门微调/联锁灯条）与多层嵌套 SubFlow（NodeExtent::Parent）。"
            } else {
                "Showcases all 8 flagship presets: AI Agent (Quick-Add + Trace), AI Video Pipeline (style chips, rule-of-thirds storyboard, interactive steppers, camera paths, audio waveform, filmstrip), 3D PBR Shader (isometric wireframes, value noise, CSG Venn, live shaded BSDF sphere & swatches), Infinite Whiteboard (Floating edges, sticky notes, checkable list), Game Logic Blueprint (Exec wires, collapsible macro group, parallel feedback), 120+ Topology Blueprint (virtualized culling + stats chip + Ctrl+F jump), SCADA (PID bargraph, valve adjuster, interlock strip), and Nested SubFlow (NodeExtent::Parent)."
            },
            r#"FlowCanvas::new("flow")
    .preset(NodeGraphPreset::AiVideoPipeline)
    .edge_type(EdgeType::Bezier)
    .minimap_zoomable(true)
    .minimap_node_color(move |n, sel| mm_color(n, sel))
    .quick_add_on_wire_drop(true)
    .only_render_visible_elements(false)
    .show_trace_runner(true)
    .height(620.0)
    .build(cx)"#,
            workbench,
        )
        .full_width(true)
        .compact(true),
    ];

    let api = vec![
        ApiRow::new(
            "NodeGraphPreset",
            "AiAgentWorkflow / AiVideoPipeline / Procedural3DModeling / InfiniteWhiteboard / GameLogicBlueprint / LargeBlueprint120 / ScadaProcessFlow / SubFlowPipeline",
            "enum (8)",
            "AiAgentWorkflow",
        ),
        ApiRow::new("default_custom_node_renderers", "Returns all 19 built-in creative custom node renderers", "fn() -> HashMap<String, NodeRendererFn>", "mounted"),
        ApiRow::new("with_node_renderer", "Register or override a custom node body renderer (`nodeTypes`)", "(impl Into<String>, NodeRendererFn)", "built-ins"),
        ApiRow::new("edge_type", "Bezier / SmoothStep / Step / Straight / Floating", "EdgeType", "Bezier"),
        ApiRow::new("only_render_visible_elements", "Viewport culling for nodes, handles, capsules & edge strokes (auto-on for 120+ preset)", "bool", "false"),
        ApiRow::new("minimap_zoomable / minimap_node_color", "Wheel-zoomable MiniMap with custom per-node color callback", "bool / Fn(&GraphNode, bool) -> Color", "true / None"),
        ApiRow::new("quick_add_on_wire_drop", "Show compatible Quick-Add menu when dropping a wire on empty canvas", "bool", "true"),
        ApiRow::new("show_trace_runner", "Show topological DAG execution pulse button (`IDLE -> RUN -> OK`)", "bool", "true"),
        ApiRow::new("FlowController", "Programmatic viewport/search/trace/selection handle backed by WidgetStore", "struct", "—"),
        ApiRow::new("NodeGraph::tick", "Advance animated dashes & active trace waves (returns false at 0 FPS idle)", "fn(&WidgetStore, f64, &mut Tx) -> bool", "—"),
    ];
    let tokens = vec![
        TokenRow::new("PortDataType", "8 typed port colors (Text/Vector/Json/Signal/Analog/Digital/Control/Alarm)", "enum", "theme"),
        TokenRow::new("NodeExtent", "Free / Parent / Bounds([x, y, w, h]) drag containment constraints", "enum", "Free"),
        TokenRow::new("NodeKind::Group", "Collapsible nested SubFlow container with drop reparenting", "enum", "Standard"),
        TokenRow::new("GraphViewport", "Zoom 0.25x..2.5x with scale_px/scale_font/scale_lh proportional node scaling", "struct", "default"),
    ];

    let page = render_doc_page_with_toc(meta, s, cx, false, demos, api, tokens, false);

    let custom_node_code = r#"let my_node: NodeRendererFn = Rc::new(|rctx: &NodeRenderContext<'_>| {
    let gain = rctx.param("gain").unwrap_or("1.0");
    let btn = rctx.nopan( // isolate nodrag + nowheel from canvas!
        el().key(format!("{}/inc-{}", rctx.graph_key, rctx.node.id))
            .role("button").label("Increase gain")
            .h(rctx.scale_px(22.0)).px(rctx.scale_px(8.0))
            .on_press(rctx.update_param_handler("gain", "2.0"))
            .child(text(format!("gain={gain}")).font(
                TextStyle::new(rctx.scale_font(9.5), 600.0).lh(rctx.scale_lh(12.0)),
            )),
    );
    row().w_full().h_full().px(rctx.scale_px(8.0)).center_y().child(btn)
});
FlowCanvas::new("flow").with_node_renderer("my_gain", my_node).build(cx);"#;

    let controller_code = r#"let ctrl = FlowController::for_ctx(cx, "flow");
ctrl.fit_view();
ctrl.set_center(640.0, 320.0, Some(1.0));
ctrl.open_search_and_focus(tx);   // open Ctrl+F node jumper
ctrl.toggle_trace(tx);            // run/stop DAG wave pulse (0 FPS when done)
let (vis, total) = ctrl.visible_counts();"#;

    let ext_section = col()
        .key("ng-extensibility-section")
        .w_full()
        .min_w(0.0)
        .pb(36.0)
        .gap(14.0)
        .child(
            text(if is_zh {
                "自定义节点 (NodeRenderer) 与编程式控制器 (FlowController)"
            } else {
                "Custom Nodes (NodeRenderer) & Programmatic Controller (FlowController)"
            })
            .w_full()
            .min_w(0.0)
            .shrink_by(1.0)
            .font(TextStyle::new(22.0, 500.0).lh(30.0))
            .color(theme.color_text)
            .selectable(true)
            .wrap(),
        )
        .child(render_extensibility_card(
            "ng-ext-node",
            if is_zh {
                "注册自定义节点渲染器（nodeTypes）"
            } else {
                "Registering Custom Node Renderers (nodeTypes)"
            },
            if is_zh {
                "使用 rctx.scale_px / scale_font / scale_lh 实现 0.25×~2.5× 全倍率等比缩放；用 rctx.nopan(...) 包裹内嵌按钮/滑块/色板防止误拖节点或误滚画布；通过 rctx.update_param_handler 双向同步右侧检查器与 Undo 历史。"
            } else {
                "Use rctx.scale_px / scale_font / scale_lh for razor-sharp proportional scaling across 0.25x..2.5x zoom, wrap interactive controls in rctx.nopan(...) to isolate drags & wheels, and sync edits back to Inspector & Undo via rctx.update_param_handler."
            },
            custom_node_code,
            is_zh,
            cx,
        ))
        .child(render_extensibility_card(
            "ng-ext-ctrl",
            if is_zh {
                "通过 FlowController 编程式控制画布（WidgetStore 驱动）"
            } else {
                "Controlling the Canvas Programmatically via FlowController"
            },
            if is_zh {
                "零全局状态与零 thread_local!，所有视口跳转、搜索聚焦、DAG 脉冲启停与可见节点统计均通过实例隔离的 WidgetStore 执行。"
            } else {
                "Zero globals and zero thread_local!: viewport navigation, search focus, DAG trace toggling, and virtualization metrics execute through the instance-isolated WidgetStore."
            },
            controller_code,
            is_zh,
            cx,
        ));

    let wrapped = col()
        .w_full()
        .min_w(0.0)
        .gap(12.0)
        .child(page)
        .child(ext_section);

    if s.isolate_demo.is_none() {
        let safe_pr = if theme.screens().xl {
            56.0
        } else if theme.screens().md {
            48.0
        } else {
            0.0
        };
        wrapped.pr(safe_pr)
    } else {
        wrapped
    }
}
