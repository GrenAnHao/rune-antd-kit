//! Tier-2 Native Desktop Widget Suite documentation dispatcher & integrated Workbench Overview.
//!
//! Kept strictly separate from `ALL_COMPONENTS` (the 71 Tier-1 Ant Design v6 components) and
//! governed under `[tier2-desktop.<suite>]` in `tools/parity/mapping.toml`.

pub mod blockly_doc;
pub mod command_palette_doc;
pub mod compare_preview_sliders_doc;
pub mod confetti_cannon_doc;
pub mod context_menu_doc;
pub mod data_grid_doc;
pub mod data_grid_finance;
pub mod data_grid_hr;
pub mod data_grid_inventory;
pub mod dock_workspace_doc;
pub mod file_picker_doc;
pub mod floating_block_doc;
pub mod magnifier_screenshot_doc;
pub mod markdown_doc;
pub mod mermaid_doc;
pub mod property_grid_doc;
pub mod ribbon_doc;
pub mod state;
pub mod time_bar_doc;
pub mod video_player_doc;
pub mod window_chrome_doc;

use antd_rune::desktop::{
    CaptionStyle, CommandPalette, ContextMenu, ContextMenuArea, ContextMenuItem, GridColumn,
    GridPin, GridRows, SplitWorkspace, StandardEditAction, TitleBar, VirtualDataGrid,
    WindowFrame,
};
use antd_rune::icons::{self, AntIcon};
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use rune::{Cursor, El, TextStyle, col, el, row, text};

use crate::catalog::ComponentMeta;
use crate::state::GalleryState;
use state::GridServiceRow;

const WHEN_WINDOW: &[&str] = &["桌面主窗体无边框标题栏与系统窗口控制按钮（Windows / macOS）"];
const WHEN_CM: &[&str] = &["画布、列表或编辑区的指针锚定右键上下文菜单"];
const WHEN_CMD: &[&str] = &["Mod+K 全局命令面板与作用域热键冲突检测调度"];
const WHEN_FILE: &[&str] = &["纯 Rust DesktopHost 本地文件/目录拾取与拖拽上传校验"];
const WHEN_GRID: &[&str] = &["10 万行级高密度数据网格、左右固定列与 TSV 剪贴板复制"];
const WHEN_DOCK: &[&str] = &["IDE/工具型多面板分割拖拽、边缘吸附折叠与 JSON 布局快照"];
const WHEN_FLOATING_BLOCK: &[&str] = &["点赞/反馈漂浮徽章、自定义缓动动画与任意区域点击特效"];
const WHEN_CONFETTI_CANNON: &[&str] = &["礼炮撒花庆祝、持续烟花/飘雪演出与容器内裁剪粒子效果"];
const WHEN_PROPERTY_GRID: &[&str] = &["桌面属性检查器、实时搜索过滤、分类折叠与拖拽列宽"];
const WHEN_COMPARE_PREVIEW: &[&str] = &["不重排双层对比卷帘与无副作用悬停实时预览滑块"];
const WHEN_TIME_BAR: &[&str] = &[
    "指针锚点滚轮缩放时间轴、共享刻度多行轨道（APM/安防监控/音视频多轨）与贯穿游标寻址",
];
const WHEN_MAGNIFIER_SS: &[&str] = &["跟随指针像素放大镜与 8 控制柄模态截图区域裁剪"];
const WHEN_RIBBON: &[&str] = &["多页签功能区命令栏、QAT 快速工具栏、折叠浮层与 KeyTips 导航"];
const WHEN_MERMAID: &[&str] = &["AIGC 对话流程图、时序图、架构关系图与流式增量渲染"];
const WHEN_MARKDOWN: &[&str] = &["AIGC 富文本对话、代码高亮、GFM 表格告警、LaTeX 公式与引用卡片"];
const WHEN_BLOCKLY: &[&str] = &[
    "可视化积木块编程、IoT/GPIO 规则编排、教学逻辑积木编辑器与多语言实时代码生成（Python/JS/Rust/Lua）",
];
const WHEN_VIDEO_PLAYER: &[&str] = &[
    "原生 GPU 零拷贝视频播放、审片逐帧步进（-1f/+1f）、章节进度条、WebVTT/ASS 双语字幕轨与异步胶片缩略图轨",
];

/// The 17 extension component documentation routes (Tier-2 showcase, never part of Tier-1 71).
pub const DESKTOP_SUITES: [ComponentMeta; 17] = [
    ComponentMeta {
        slug: "desktop-window-chrome",
        en: "TitleBar & WindowFrame",
        zh: "桌面标题栏与窗体",
        category: "desktop",
        version_tag: None,
        summary: "无边框 TitleBar 与 WindowFrame 窗体外壳，支持拖拽占位区、Windows/macOS 标题按钮风格、失焦淡化与 DesktopHost 窗口动作。",
        when_to_use: WHEN_WINDOW,
        keywords: "desktop window frame titlebar chrome caption macos drag maximize",
    },
    ComponentMeta {
        slug: "desktop-context-menu",
        en: "ContextMenu",
        zh: "指针上下文菜单",
        category: "desktop",
        version_tag: None,
        summary: "跟随指针弹出的 ContextMenu 与 ContextMenuArea，内置标准编辑项、勾选/单选组、级联子菜单与边缘自动翻转。",
        when_to_use: WHEN_CM,
        keywords: "desktop context menu right click submenu hover bridge edit",
    },
    ComponentMeta {
        slug: "desktop-command-palette",
        en: "CommandPalette & Shortcuts",
        zh: "命令面板与快捷键",
        category: "desktop",
        version_tag: None,
        summary: "全局 Mod+K 命令面板，支持子序列模糊匹配、LRU 最近使用排序以及分层 ShortcutRegistry 热键冲突检测。",
        when_to_use: WHEN_CMD,
        keywords: "desktop command palette shortcut mod+k fuzzy lru hotkey conflict",
    },
    ComponentMeta {
        slug: "desktop-file-picker",
        en: "FilePicker & DropZone",
        zh: "文件挑选与拖拽区",
        category: "desktop",
        version_tag: None,
        summary: "基于纯 Rust DesktopHost 的 FilePicker、DirectoryPicker、PathInput 与带扩展名/数量校验的 FileDropZone。",
        when_to_use: WHEN_FILE,
        keywords: "desktop file picker directory path input dropzone drag drop host",
    },
    ComponentMeta {
        slug: "desktop-data-grid",
        en: "VirtualDataGrid",
        zh: "十万行虚拟数据网格",
        category: "desktop",
        version_tag: None,
        summary: "O(视口) 渲染的十万行虚拟数据网格，支持左右固定列、吸顶表头、Escape 回滚列宽调整、嵌套单元格与 TSV 复制。",
        when_to_use: WHEN_GRID,
        keywords: "desktop virtual data grid 100k pinned resize sort filter tsv copy",
    },
    ComponentMeta {
        slug: "desktop-dock-workspace",
        en: "SplitWorkspace & DockPanel",
        zh: "分栏与停靠工作区",
        category: "desktop",
        version_tag: None,
        summary: "可嵌套的 SplitWorkspace 与标签化 DockPanel，支持零漂移分割条拖拽、吸附折叠、最大化/还原与 JSON 布局快照。",
        when_to_use: WHEN_DOCK,
        keywords: "desktop split workspace dock panel sash tabs maximize collapse json",
    },
    ComponentMeta {
        slug: "desktop-floating-block",
        en: "FloatingBlock",
        zh: "悬浮反馈块",
        category: "desktop",
        version_tag: None,
        summary: "面向点赞/反馈场景的 FloatingBlock 与 FloatingBlockArea，支持指针起点生成、偏移漂移、缓动曲线与零重建浮层。",
        when_to_use: WHEN_FLOATING_BLOCK,
        keywords: "desktop floating block like toast float animation easing",
    },
    ComponentMeta {
        slug: "desktop-confetti-cannon",
        en: "ConfettiCannon",
        zh: "礼炮粒子",
        category: "desktop",
        version_tag: None,
        summary: "支持 2D 抛体阻力、3D 翻转飘落、多种几何纸屑与容器内裁剪发射的 ConfettiCannon，演出结束后自动回到 0 FPS 待机。",
        when_to_use: WHEN_CONFETTI_CANNON,
        keywords: "desktop confetti cannon container fireworks snow stars particles",
    },
    ComponentMeta {
        slug: "desktop-property-grid",
        en: "PropertyGrid",
        zh: "属性检查器",
        category: "desktop",
        version_tag: None,
        summary: "双栏桌面 PropertyGrid 属性检查器，内置实时搜索过滤、分类折叠、Escape 回滚列宽拖拽、类型化/Slot 编辑器与底部描述栏。",
        when_to_use: WHEN_PROPERTY_GRID,
        keywords: "desktop property grid inspector search splitter ide dense slot",
    },
    ComponentMeta {
        slug: "desktop-compare-preview-sliders",
        en: "Compare & Preview Sliders",
        zh: "对比卷帘与预览滑块",
        category: "desktop",
        version_tag: None,
        summary: "零重排水平/垂直 CompareSlider 对比卷帘与悬停隔离的 PreviewSlider 实时预览滑块。",
        when_to_use: WHEN_COMPARE_PREVIEW,
        keywords: "desktop compare slider before after preview slider hover popup",
    },
    ComponentMeta {
        slug: "desktop-time-bar",
        en: "TimeBar",
        zh: "时间轴刻度条",
        category: "desktop",
        version_tag: None,
        summary: "支持缩放与平移的 TimeBar 时间轴刻度条，提供单轨/多轨泳道、左侧固定轨道栏、贯穿游标参考线、热区色带、等宽数字与 0 FPS 待机。",
        when_to_use: WHEN_TIME_BAR,
        keywords: "desktop time bar ruler timeline multi track lane nvr apm zoom pan hotspot tabular",
    },
    ComponentMeta {
        slug: "desktop-magnifier-screenshot",
        en: "Magnifier & Screenshot",
        zh: "放大镜与区域截图",
        category: "desktop",
        version_tag: None,
        summary: "跟随指针的 GPU 像素放大镜（含坐标/HEX 读数 HUD）与 8 控制柄模态区域截图裁剪工具。",
        when_to_use: WHEN_MAGNIFIER_SS,
        keywords: "desktop magnifier loupe screenshot overlay crop handles hud clipboard",
    },
    ComponentMeta {
        slug: "desktop-ribbon",
        en: "Ribbon Command Bar",
        zh: "功能区命令栏",
        category: "desktop",
        version_tag: None,
        summary: "多页签 Ribbon 功能区命令栏，内置 QAT 工具栏、大/紧凑/分裂/Slot 按钮、零过冲指示条、双击折叠浮层与 Alt/F10 KeyTips。",
        when_to_use: WHEN_RIBBON,
        keywords: "desktop ribbon command bar qat collapse keytips popup tabs",
    },
    ComponentMeta {
        slug: "desktop-mermaid",
        en: "Mermaid Diagrams",
        zh: "原生图表",
        category: "desktop",
        version_tag: None,
        summary: "原生纯 Rust Mermaid 图表组件，支持 17 类图表、16 套主题、可折叠工具栏、源码切换、流式增量围栏、SVG 导出与灯箱缩放平移。",
        when_to_use: WHEN_MERMAID,
        keywords: "desktop mermaid flowchart sequence diagram streaming svg lightbox",
    },
    ComponentMeta {
        slug: "desktop-markdown",
        en: "Markdown Renderer",
        zh: "富文本渲染",
        category: "desktop",
        version_tag: None,
        summary: "基于 rune-kit-core 的原生纯 Rust Markdown 渲染器，支持流式输出、语法高亮、Diff、Mermaid、GFM 告警表格任务列表、沙盒 LaTeX 与灯箱预览。",
        when_to_use: WHEN_MARKDOWN,
        keywords: "desktop markdown streaming syntax latex mermaid gfm alerts citations lightbox",
    },
    ComponentMeta {
        slug: "blockly-workspace",
        en: "BlocklyWorkspace",
        zh: "可视化积木编程",
        category: "desktop",
        version_tag: Some("New"),
        summary: "对齐 RaspberryPiFoundation/blockly 的纯 Rust 原生 GPU 可视化积木编程编辑器：支持 9 大分类 45 种积木、影子积木自动替换/恢复、Mutator 变形器、Zelos/Geras/Thrasos 三种渲染风格、Blockly v10+ JSON 往返、4 语言实时代码生成（Python/JS/Rust/Lua）与带虚拟 GPIO/PWM/Sensor 的安全单步解释器。",
        when_to_use: WHEN_BLOCKLY,
        keywords: "blockly visual blocks programming zelos geras thrasos shadow mutator codegen python javascript rust lua iot gpio interpreter",
    },
    ComponentMeta {
        slug: "desktop-video-player",
        en: "VideoPlayer",
        zh: "原生视频播放器",
        category: "desktop",
        version_tag: Some("New"),
        summary: "基于 Rune 原生 GPU 硬件解码（DX12/Metal/Vulkan）的桌面视频播放组件，支持悬浮/停靠控制栏、零漂移进度条、章节标记、WebVTT/ASS 字幕、多倍速、逐帧步进、胶片缩略图与快捷键。",
        when_to_use: WHEN_VIDEO_PLAYER,
        keywords: "desktop video player media mp4 h264 gpu scrub subtitle webvtt ass chapters filmstrip pip fullscreen",
    },
];

pub fn is_desktop_slug(slug: &str) -> bool {
    slug == "desktop" || find_desktop_meta(slug).is_some()
}

pub fn find_desktop_meta(slug: &str) -> Option<&'static ComponentMeta> {
    DESKTOP_SUITES.iter().find(|m| m.slug == slug)
}

pub fn render_desktop_doc(slug: &str, s: &GalleryState, cx: &UiCtx) -> El {
    if slug == "desktop" {
        return render_desktop_overview(s, cx);
    }
    let meta = find_desktop_meta(slug).unwrap_or(&DESKTOP_SUITES[0]);
    match meta.slug {
        "desktop-window-chrome" => window_chrome_doc::doc_window_chrome(meta, s, cx),
        "desktop-context-menu" => context_menu_doc::doc_context_menu(meta, s, cx),
        "desktop-command-palette" => command_palette_doc::doc_command_palette(meta, s, cx),
        "desktop-file-picker" => file_picker_doc::doc_file_picker(meta, s, cx),
        "desktop-data-grid" => data_grid_doc::doc_data_grid(meta, s, cx),
        "desktop-floating-block" => floating_block_doc::doc_floating_block(meta, s, cx),
        "desktop-confetti-cannon" => confetti_cannon_doc::doc_confetti_cannon(meta, s, cx),
        "desktop-property-grid" => property_grid_doc::doc_property_grid(meta, s, cx),
        "desktop-compare-preview-sliders" => {
            compare_preview_sliders_doc::doc_compare_preview_sliders(meta, s, cx)
        }
        "desktop-time-bar" => time_bar_doc::doc_time_bar(meta, s, cx),
        "desktop-magnifier-screenshot" => {
            magnifier_screenshot_doc::doc_magnifier_screenshot(meta, s, cx)
        }
        "desktop-ribbon" => ribbon_doc::doc_ribbon(meta, s, cx),
        "desktop-mermaid" => mermaid_doc::doc_mermaid(meta, s, cx),
        "desktop-markdown" => markdown_doc::doc_markdown(meta, s, cx),
        "blockly-workspace" => blockly_doc::doc_blockly(meta, s, cx),
        "desktop-video-player" => video_player_doc::doc_video_player(meta, s, cx),
        _ => dock_workspace_doc::doc_dock_workspace(meta, s, cx),
    }
}

fn suite_icon(slug: &str) -> &'static rune::Icon {
    match slug {
        "desktop-window-chrome" => &icons::DESKTOP,
        "desktop-context-menu" => &icons::MENU,
        "desktop-command-palette" => &icons::KEY,
        "desktop-file-picker" => &icons::FOLDER_OPEN,
        "desktop-data-grid" => &icons::TABLE_ICON,
        "desktop-floating-block" => &icons::LIKE,
        "desktop-confetti-cannon" => &icons::FIRE,
        "desktop-property-grid" => &icons::FILTER,
        "desktop-compare-preview-sliders" => &icons::COMPRESS,
        "desktop-time-bar" => &icons::CLOCK_CIRCLE,
        "desktop-magnifier-screenshot" => &icons::SCISSOR,
        "desktop-ribbon" => &icons::EDIT,
        "desktop-mermaid" => &icons::BRANCHES,
        "desktop-markdown" => &icons::FILE_TEXT,
        "blockly-workspace" => &icons::APPSTORE,
        "desktop-video-player" => &icons::VIDEO_CAMERA,
        _ => &icons::APPSTORE,
    }
}

/// Renders the Desktop Suite overview featuring a live integrated workbench and 15 navigation cards.
pub fn render_desktop_overview(s: &GalleryState, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let scr = theme.screens();
    let compact = scr.is_mobile();
    let ds = &s.desktop;

    // Global workbench CommandPalette (`Mod+K` + trigger button)
    let wb_palette = CommandPalette::new("wb-cmd-palette")
        .commands(command_palette_doc::build_palette_commands(is_zh))
        .open(ds.wb_palette_open)
        .focus_return_to("wb-cmd-open-btn")
        .on_open_change::<GalleryState>(|st, open, _| {
            st.desktop.wb_palette_open = open;
        })
        .build(cx);

    let wb_sel = ds.wb_grid_selected.clone();
    let wb_sort = ds.wb_grid_sort.clone();
    let wb_row_h = 28.0_f32;
    let wb_hdr_h = theme.control_height.max(30.0);
    let wb_ftr_h = if !compact { (theme.control_height_sm + 8.0).max(28.0) } else { 0.0 };
    let wb_visible_rows = if compact { 4.0 } else { 5.0 };
    let grid_h = wb_hdr_h + wb_visible_rows * wb_row_h + wb_ftr_h + 2.0;

    let render_wb_grid = move |scx: &UiCtx| {
        let mini_rows =
            GridRows::lazy(10_000, GridServiceRow::synth).with_key_fn(GridServiceRow::write_id);
        let mini_cols = if compact {
            vec![
                GridColumn::text("id", "ID", |r: &GridServiceRow| r.id.clone()).width(96.0),
                GridColumn::text("service", if is_zh { "服务" } else { "Service" }, |r: &GridServiceRow| {
                    r.service.to_owned()
                })
                .width(124.0),
                GridColumn::text("status", if is_zh { "状态" } else { "Status" }, |r: &GridServiceRow| {
                    r.status.to_owned()
                })
                .width(86.0),
            ]
        } else {
            vec![
                GridColumn::text("id", "ID", |r: &GridServiceRow| r.id.clone())
                    .width(108.0)
                    .fixed(GridPin::Left),
                GridColumn::text("service", if is_zh { "服务" } else { "Service" }, |r: &GridServiceRow| {
                    r.service.to_owned()
                })
                .width(142.0),
                GridColumn::text("latency", "ms", |r: &GridServiceRow| format!("{} ms", r.latency_ms))
                    .width(80.0)
                    .numeric(true),
                GridColumn::text("status", if is_zh { "状态" } else { "Status" }, |r: &GridServiceRow| {
                    r.status.to_owned()
                })
                .width(100.0)
                .fixed(GridPin::Right),
            ]
        };
        let mini_grid = VirtualDataGrid::new("wb-mini-grid", mini_cols, mini_rows, |r| r.id.clone())
            .selection_mode(SelectionMode::Multiple)
            .selected_row_ids(wb_sel.iter().map(|i| {
                let mut id = String::with_capacity(10);
                GridServiceRow::write_id(*i, &mut id);
                id
            }))
            .sort_state(wb_sort.clone())
            .height(grid_h)
            .show_footer(!compact)
            .on_selection_change::<GalleryState>(|st, sel, _| {
                st.desktop.wb_grid_selected = sel.selected_indices.clone();
            })
            .on_sort::<GalleryState>(|st, sort, _| {
                st.desktop.wb_grid_sort = sort.first().cloned();
            })
            .build(scx);

        ContextMenuArea::new("wb-grid-cm-area", mini_grid)
            .menu(
                ContextMenu::new("wb-grid-cm")
                    .item(ContextMenuItem::edit(StandardEditAction::Copy))
                    .item(ContextMenuItem::new(
                        "inspect",
                        if is_zh { "查看数据网格" } else { "Inspect Grid" },
                    ))
                    .on_select::<GalleryState>(|st, id, _| {
                        if id == "inspect" {
                            st.open_desktop("desktop-data-grid");
                        }
                    }),
            )
            .build(scx)
    };

    let wb_body = if compact {
        col().w_full().h(grid_h + 4.0).clip_x().clip_y().child(render_wb_grid(cx))
    } else {
        let wb_ws = SplitWorkspace::controlled("wb-mini-ws", ds.wb_layout.clone())
            .tab_content(
                "files",
                Slot::render(|scx| {
                    let th = scx.theme();
                    col().padding(10.0).gap(4.0)
                        .child(text("Desktop Explorer").font(th.font_strong()).color(th.color_text))
                        .child(text(format!("{} Extension Suites\n100% Pure Rust\nZero unsafe", DESKTOP_SUITES.len())).font(th.font_sm()).color(th.color_text_secondary))
                }),
            )
            .tab_content("main-rs", Slot::render(render_wb_grid))
            .tab_content(
                "terminal",
                Slot::render(|scx| {
                    let th = scx.theme();
                    col().padding(10.0).child(
                        text("Idle: 0 FPS | Mod+K Ready | TSV Copy Ready")
                            .font(th.font_sm())
                            .color(th.color_text_secondary)
                            .wrap(),
                    )
                }),
            )
            .on_change::<GalleryState>(|st, next, _| {
                st.desktop.wb_layout = next;
            })
            .build(cx);
        el().w_full().h(376.0).clip_x().clip_y().child(wb_ws)
    };

    let mock_cx = cx.without_window_chrome();
    let workbench = el()
        .key("wb-desktop-shell")
        .w_full()
        .h(if compact { grid_h + 46.0 } else { 418.0 })
        .child(
            WindowFrame::new("wb-desktop-frame")
                .title_bar(
                    TitleBar::new("wb-desktop-tb")
                        .title(if compact {
                            if is_zh { "桌面工作台" } else { "Desktop" }
                        } else if is_zh {
                            "Ant Design Rune · 原生桌面套件工作台"
                        } else {
                            "Ant Design Rune · Native Desktop Workbench"
                        })
                        .icon(&icons::DESKTOP)
                        .caption_style(CaptionStyle::Auto)
                        .trailing(Slot::render(move |scx| {
                            Button::new(if compact {
                                if is_zh { "命令" } else { "Mod+K" }
                            } else if is_zh {
                                "命令面板 (Mod+K)"
                            } else {
                                "Command (Mod+K)"
                            })
                            .key("wb-cmd-open-btn")
                            .size(ComponentSize::Small)
                            .button_type(ButtonType::Primary)
                            .icon(&icons::SEARCH)
                            .on_press(|st: &mut GalleryState| {
                                st.desktop.wb_palette_open = true;
                            })
                            .build(scx)
                        })),
                )
                .body(wb_body)
                .build(&mock_cx),
        );

    // 15 Suite Quick Navigation Cards (responsive 1 / 2 / 3 cols)
    let cols_n = if scr.lg { 3 } else if scr.sm { 2 } else { 1 };
    let mut rows_el = col().w_full().min_w(0.0).gap(16.0);
    for chunk in DESKTOP_SUITES.chunks(cols_n) {
        let mut r_el = row().w_full().min_w(0.0).gap(16.0);
        for meta in chunk {
            let target_slug = meta.slug;
            let card = col()
                .key(format!("desktop-card-{}", meta.slug))
                .role("button")
                .label(format!("{} {}", meta.en, meta.zh))
                .grow(1.0)
                .flex_basis(0.0)
                .min_w(0.0)
                .padding(18.0)
                .gap(8.0)
                .radius(theme.border_radius_lg)
                .fill(theme.color_bg_container)
                .border(1.0, theme.color_border_secondary)
                .hover_fill(theme.color_fill_alter)
                .cursor(Cursor::Pointer)
                .focusable(true)
                .keyboard_focus_only()
                .on_press(move |st: &mut GalleryState| {
                    st.open_desktop(target_slug);
                })
                .child(
                    col()
                        .w_full()
                        .min_w(0.0)
                        .gap(6.0)
                        .child(
                            row()
                                .w_full()
                                .min_w(0.0)
                                .gap(8.0)
                                .center_y()
                                .child(
                                    AntIcon::new(suite_icon(meta.slug))
                                        .size(18.0)
                                        .color(theme.primary.text)
                                        .build(cx)
                                        .shrink_by(0.0),
                                )
                                .child(
                                    text(meta.en)
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .font(theme.font_strong())
                                        .color(theme.color_text)
                                        .wrap(),
                                ),
                        )
                        .child(
                            row()
                                .w_full()
                                .child(Tag::new(meta.zh).color(TagColor::Processing).build(cx)),
                        ),
                )
                .child(
                    text(meta.summary)
                        .font(theme.font_sm())
                        .color(theme.color_text_secondary)
                        .wrap(),
                );
            r_el = r_el.child(card);
        }
        for _ in chunk.len()..cols_n {
            r_el = r_el.child(el().grow(1.0).flex_basis(0.0).min_w(0.0));
        }
        rows_el = rows_el.child(r_el);
    }

    col()
        .key("desktop-overview-page")
        .w_full()
        .min_w(0.0)
        .gap(20.0)
        .pb(40.0)
        .child(wb_palette)
        .child(
            col()
                .w_full()
                .min_w(0.0)
                .gap(8.0)
                .child(
                    row()
                        .w_full()
                        .flex_wrap()
                        .gap(10.0)
                        .center_y()
                        .child(
                            text(if is_zh { "扩展组件套件 Extension Suite" } else { "Extension Component Suite" })
                                .font(TextStyle::new(if compact { 22.0 } else { 28.0 }, 600.0).lh(36.0))
                                .color(theme.color_text),
                        )
                        .child(Tag::new("Extension").color(TagColor::Processing).build(cx)),
                )
                .child(
                    text(if is_zh {
                        format!(
                            "独立于 Ant Design 标准 {} 组件（Tier-1）的扩展组件套件：涵盖窗体标题栏、右键菜单、命令面板、文件拾取、十万行数据网格、分栏工作区、悬浮反馈块、礼炮粒子、属性检查器、对比与预览滑块、时间轴条、放大镜与截图、功能区命令栏、Mermaid 图表、Markdown 富文本、Blockly 积木编程与原生 GPU 视频播放器。",
                            crate::catalog::ALL_COMPONENTS.len()
                        )
                    } else {
                        "Tier-2 extension component suite (WindowFrame, ContextMenu, CommandPalette, FilePicker, 100k VirtualDataGrid, SplitWorkspace, FloatingBlock, ConfettiCannon, PropertyGrid, Compare/PreviewSliders, TimeBar, Magnifier/ScreenshotOverlay, Ribbon, Mermaid, Markdown, BlocklyWorkspace, and VideoPlayer).".to_owned()
                    })
                    .font(theme.font_base())
                    .color(theme.color_text_secondary)
                    .wrap(),
                ),
        )
        .child(workbench)
        .child(rows_el)
}
