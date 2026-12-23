//! Tier-2 Native Desktop Widget Suite documentation dispatcher & integrated Workbench Overview.
//!
//! Kept strictly separate from `ALL_COMPONENTS` (the 71 Tier-1 Ant Design v6 components) and
//! governed under `[tier2-desktop.<suite>]` in `tools/parity/mapping.toml`.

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
pub mod mermaid_doc;
pub mod property_grid_doc;
pub mod ribbon_doc;
pub mod state;
pub mod time_bar_doc;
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

const WHEN_WINDOW: &[&str] = &["桌面主窗体无边框标题栏", "Custom frameless title bars & traffic lights"];
const WHEN_CM: &[&str] = &["画布、列表或编辑区右键上下文菜单", "Pointer-anchored desktop right-click menus"];
const WHEN_CMD: &[&str] = &["Mod+K 全局命令面板与作用域热键调度", "Global Mod+K launcher & scoped shortcut router"];
const WHEN_FILE: &[&str] = &["纯 Rust DesktopHost 本地文件/目录拾取与拖拽上传", "DesktopHost file/folder picking & typed drops"];
const WHEN_GRID: &[&str] = &["10 万行级高密度数据网格、固定列与 TSV 复制", "100k-row virtual grid with pinned columns & TSV copy"];
const WHEN_DOCK: &[&str] = &["IDE/工具型多面板分割拖拽、折叠与 JSON 快照", "Nested IDE split/dock layout with JSON snapshots"];
const WHEN_FLOATING_BLOCK: &[&str] = &["点赞/反馈浮层、斜向漂移动画与任意区域点击特效", "Click-triggered floating badges, custom easing & areas"];
const WHEN_CONFETTI_CANNON: &[&str] = &["礼炮撒花庆祝、持续烟花/飘雪演出与容器内裁剪粒子", "Celebration bursts, continuous emitters & scoped confetti containers"];
const WHEN_PROPERTY_GRID: &[&str] = &["桌面属性检查器、搜索过滤、分类折叠与拖拽列宽", "Two-column desktop inspector with typed & Slot editors"];
const WHEN_COMPARE_PREVIEW: &[&str] = &["不重排双层对比卷帘与无副作用悬停预览滑块", "Zero-reflow split comparison & hover preview scrubber"];
const WHEN_TIME_BAR: &[&str] = &["指针锚点滚轮缩放时间轴、热区色带与游标寻址", "Pointer-anchored zoom timeline, hotspots & scrubbing"];
const WHEN_MAGNIFIER_SS: &[&str] = &["跟随指针像素放大镜与 8 控制柄截图区域裁剪", "GPU pixel loupe & 8-handle modal region screenshot cropper"];
const WHEN_RIBBON: &[&str] = &["多页签功能区、QAT、折叠浮层与 KeyTips 导航", "Office/IDE Ribbon command bar with popup collapse & KeyTips"];
const WHEN_MERMAID: &[&str] = &["AIGC 对话流程图、时序图、架构关系图与流式增量渲染", "Native 17-type Mermaid diagrams, Lobe UI themes, streaming & lightbox"];

/// The 14 extension component documentation routes (Tier-2 showcase, never part of Tier-1 71).
pub const DESKTOP_SUITES: [ComponentMeta; 14] = [
    ComponentMeta {
        slug: "desktop-window-chrome",
        en: "TitleBar & WindowFrame",
        zh: "桌面标题栏与窗体",
        category: "desktop",
        version_tag: None,
        summary: "Frameless TitleBar & WindowFrame with sibling drag spacer, Windows/macOS caption styles, focus dimming, and DesktopHost actions.",
        when_to_use: WHEN_WINDOW,
        keywords: "desktop window frame titlebar chrome caption macos drag maximize",
    },
    ComponentMeta {
        slug: "desktop-context-menu",
        en: "ContextMenu",
        zh: "指针上下文菜单",
        category: "desktop",
        version_tag: None,
        summary: "Pointer-anchored ContextMenu & ContextMenuArea with standard edit items, check/radio groups, cascading submenus, and edge flip.",
        when_to_use: WHEN_CM,
        keywords: "desktop context menu right click submenu hover bridge edit",
    },
    ComponentMeta {
        slug: "desktop-command-palette",
        en: "CommandPalette & Shortcuts",
        zh: "命令面板与快捷键",
        category: "desktop",
        version_tag: None,
        summary: "Global Mod+K CommandPalette with subsequence fuzzy matching, LRU recents, and hierarchical ShortcutRegistry conflict detection.",
        when_to_use: WHEN_CMD,
        keywords: "desktop command palette shortcut mod+k fuzzy lru hotkey conflict",
    },
    ComponentMeta {
        slug: "desktop-file-picker",
        en: "FilePicker & DropZone",
        zh: "文件挑选与拖拽区",
        category: "desktop",
        version_tag: None,
        summary: "Pure-Rust DesktopHost FilePicker, DirectoryPicker, PathInput, and typed FileDropZone with extension/max-count validation.",
        when_to_use: WHEN_FILE,
        keywords: "desktop file picker directory path input dropzone drag drop host",
    },
    ComponentMeta {
        slug: "desktop-data-grid",
        en: "VirtualDataGrid",
        zh: "十万行虚拟数据网格",
        category: "desktop",
        version_tag: None,
        summary: "O(viewport) 100k-row VirtualDataGrid with left/right pinned columns, sticky header, Escape-rollback resizing, nested cells, and TSV copy.",
        when_to_use: WHEN_GRID,
        keywords: "desktop virtual data grid 100k pinned resize sort filter tsv copy",
    },
    ComponentMeta {
        slug: "desktop-dock-workspace",
        en: "SplitWorkspace & DockPanel",
        zh: "分栏与停靠工作区",
        category: "desktop",
        version_tag: None,
        summary: "Nested SplitWorkspace & tabbed DockPanel with zero-drift sash drags, snap collapse, maximize/restore, and JSON layout snapshots.",
        when_to_use: WHEN_DOCK,
        keywords: "desktop split workspace dock panel sash tabs maximize collapse json",
    },
    ComponentMeta {
        slug: "desktop-floating-block",
        en: "FloatingBlock",
        zh: "悬浮反馈块",
        category: "desktop",
        version_tag: None,
        summary: "HandyControls-parity FloatingBlock, FloatingBlockArea & FloatingBlockExt with pointer-origin spawns, offsets, PowerInOut easing, and inert zero-build overlays.",
        when_to_use: WHEN_FLOATING_BLOCK,
        keywords: "desktop floating block handycontrols like toast float animation easing",
    },
    ComponentMeta {
        slug: "desktop-confetti-cannon",
        en: "ConfettiCannon",
        zh: "礼炮粒子",
        category: "desktop",
        version_tag: None,
        summary: "HandyControls-parity ConfettiCannon & clipped ConfettiCannonContainer with 2D ballistic drag, 3D flutter, Square/Circle/Star meshes, fireworks/snow/school-pride shows, and 0-FPS idle settle.",
        when_to_use: WHEN_CONFETTI_CANNON,
        keywords: "desktop confetti cannon container fireworks snow stars particles handycontrols",
    },
    ComponentMeta {
        slug: "desktop-property-grid",
        en: "PropertyGrid",
        zh: "属性检查器",
        category: "desktop",
        version_tag: None,
        summary: "Two-column PropertyGrid inspector with live search filter, collapsible categories, Escape-rollback column resize, typed/Slot editors, and bottom description bar.",
        when_to_use: WHEN_PROPERTY_GRID,
        keywords: "desktop property grid inspector search splitter ide dense slot",
    },
    ComponentMeta {
        slug: "desktop-compare-preview-sliders",
        en: "Compare & Preview Sliders",
        zh: "对比卷帘与预览滑块",
        category: "desktop",
        version_tag: None,
        summary: "Zero-reflow horizontal/vertical CompareSlider curtain and hover-isolated PreviewSlider with anchored live preview popup.",
        when_to_use: WHEN_COMPARE_PREVIEW,
        keywords: "desktop compare slider before after preview slider hover popup",
    },
    ComponentMeta {
        slug: "desktop-time-bar",
        en: "TimeBar",
        zh: "时间轴刻度条",
        category: "desktop",
        version_tag: None,
        summary: "Zoomable and pannable TimeBar timeline ruler with pointer-anchored wheel zoom, clipped semantic hotspots, tabular numerals, and 0-FPS idle.",
        when_to_use: WHEN_TIME_BAR,
        keywords: "desktop time bar ruler timeline zoom pan hotspot tabular",
    },
    ComponentMeta {
        slug: "desktop-magnifier-screenshot",
        en: "Magnifier & Screenshot",
        zh: "放大镜与区域截图",
        category: "desktop",
        version_tag: None,
        summary: "Pointer-following GPU Magnifier loupe with coordinate/HEX HUD and 8-handle modal ScreenshotOverlay region cropper with DesktopHost copy.",
        when_to_use: WHEN_MAGNIFIER_SS,
        keywords: "desktop magnifier loupe screenshot overlay crop handles hud clipboard",
    },
    ComponentMeta {
        slug: "desktop-ribbon",
        en: "Ribbon Command Bar",
        zh: "功能区命令栏",
        category: "desktop",
        version_tag: None,
        summary: "Multi-tab Ribbon command bar with QAT, large/compact/split/Slot commands, zero-overshoot ink bar, double-click popup collapse, and Alt/F10 KeyTips.",
        when_to_use: WHEN_RIBBON,
        keywords: "desktop ribbon command bar qat collapse keytips popup tabs",
    },
    ComponentMeta {
        slug: "desktop-mermaid",
        en: "Mermaid Diagrams",
        zh: "原生图表",
        category: "desktop",
        version_tag: None,
        summary: "Lobe UI-parity native Rust Mermaid component (17 diagram types, 16 themes, full-featured collapsible chrome, source toggle, streaming fences, SVG export & zoom/pan lightbox).",
        when_to_use: WHEN_MERMAID,
        keywords: "desktop mermaid flowchart sequence diagram lobe ui streaming svg lightbox",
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
        _ => &icons::APPSTORE,
    }
}

/// Renders the Desktop Suite overview featuring a live integrated workbench and 8 navigation cards.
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
    let grid_h = if compact { 168.0 } else { 196.0 };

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
        col().w_full().h(172.0).clip_x().clip_y().child(render_wb_grid(cx))
    } else {
        let wb_ws = SplitWorkspace::controlled("wb-mini-ws", ds.wb_layout.clone())
            .tab_content(
                "files",
                Slot::render(|scx| {
                    let th = scx.theme();
                    col().padding(10.0).gap(4.0)
                        .child(text("Desktop Explorer").font(th.font_strong()).color(th.color_text))
                        .child(text("13 Extension Suites\n100% Pure Rust\nZero unsafe").font(th.font_sm()).color(th.color_text_secondary))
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
        el().w_full().h(348.0).clip_x().clip_y().child(wb_ws)
    };

    let workbench = el()
        .key("wb-desktop-shell")
        .w_full()
        .h(if compact { 214.0 } else { 390.0 })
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
                .build(cx),
        );

    // 6 Suite Quick Navigation Cards (responsive 1 / 2 / 3 cols)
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
                    row()
                        .w_full()
                        .justify_between()
                        .center_y()
                        .gap(8.0)
                        .child(
                            row()
                                .gap(8.0)
                                .center_y()
                                .grow(1.0)
                                .min_w(0.0)
                                .child(AntIcon::new(suite_icon(meta.slug)).size(18.0).color(theme.primary.base).build(cx))
                                .child(text(meta.en).font(theme.font_strong()).color(theme.color_text).truncate()),
                        )
                        .child(Tag::new(meta.zh).color(TagColor::Processing).build(cx)),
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
                        "独立于 Ant Design 标准 71 组件（Tier-1）的扩展组件套件：涵盖窗体标题栏、右键菜单、命令面板、文件拾取、十万行数据网格、分栏工作区、悬浮反馈块、礼炮粒子、属性检查器、对比与预览滑块、时间轴条、放大镜与截图、功能区命令栏及 Mermaid 图表。"
                    } else {
                        "Tier-2 extension component suite (WindowFrame, ContextMenu, CommandPalette, FilePicker, 100k VirtualDataGrid, SplitWorkspace, FloatingBlock, ConfettiCannon, PropertyGrid, Compare/PreviewSliders, TimeBar, Magnifier/ScreenshotOverlay, Ribbon, and Mermaid)."
                    })
                    .font(theme.font_base())
                    .color(theme.color_text_secondary)
                    .wrap(),
                ),
        )
        .child(workbench)
        .child(rows_el)
}
