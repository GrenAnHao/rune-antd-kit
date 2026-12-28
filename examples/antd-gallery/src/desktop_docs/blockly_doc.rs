//! Gallery documentation page for `BlocklyWorkspace` (`blockly-workspace`).

use antd_rune::desktop::{BlocklyPreset, BlocklyRendererStyle, BlocklyWorkspace};
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use antd_rune::types::{contrast_ratio, hex};
use rune::{Anim, Color, Cursor, El, Spring, TextStyle, col, el, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::state::GalleryState;

fn ensure_aa(fg: Color, bg: Color) -> Color {
    if contrast_ratio(fg, bg) >= 4.5 {
        return fg;
    }
    let dark = hex(0x141414);
    let light = hex(0xFFFFFF);
    if contrast_ratio(dark, bg) >= contrast_ratio(light, bg) {
        dark
    } else {
        light
    }
}

fn chip_button(
    key: String,
    label: impl Into<String>,
    sub: Option<&str>,
    active: bool,
    theme: &AntTheme,
    on_press: impl Fn(&mut GalleryState, &mut rune::Tx) + 'static,
) -> El {
    let dark = theme.dark;
    let lbl = label.into();
    let (bg, border_c, fg, sub_fg) = if active {
        let b = if dark { hex(0x172B4D) } else { hex(0xE6F4FF) };
        (
            b,
            if dark { hex(0x3B82F6) } else { hex(0x1677FF) },
            ensure_aa(if dark { hex(0x91CAFF) } else { hex(0x0958D9) }, b),
            ensure_aa(if dark { hex(0xCBD5E1) } else { hex(0x1E3A8A) }, b),
        )
    } else {
        let b = if dark { hex(0x1F242D) } else { hex(0xFFFFFF) };
        (
            b,
            if dark { hex(0x334155) } else { hex(0xD9D9D9) },
            ensure_aa(if dark { hex(0xE2E8F0) } else { hex(0x1F2937) }, b),
            ensure_aa(if dark { hex(0x94A3B8) } else { hex(0x475569) }, b),
        )
    };
    let mut card = col()
        .key(key)
        .role("tab")
        .label(lbl.clone())
        .a11y_selected(active)
        .px(12.0)
        .py(6.0)
        .gap(2.0)
        .radius(theme.border_radius_sm)
        .fill(bg)
        .border(if active { 1.5 } else { 1.0 }, border_c)
        .hover_fill(if dark { hex(0x283244) } else { hex(0xF1F5F9) })
        .cursor(Cursor::Pointer)
        .focusable(true)
        .keyboard_focus_only()
        .press_on_return()
        .shrink_by(0.0)
        .motion(Spring::NONE)
        .hover_motion(Anim::INSTANT, Anim::INSTANT)
        .on_press(on_press)
        .child(
            text(lbl)
                .font(TextStyle::new(12.0, if active { 600.0 } else { 500.0 }).lh(15.0))
                .color(fg),
        );
    if let Some(s) = sub {
        card = card.child(
            text(s.to_owned())
                .font(TextStyle::new(10.5, 400.0).lh(13.0))
                .color(sub_fg),
        );
    }
    card
}

pub fn doc_blockly(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let ds = &s.desktop;

    // Demo 1: Full IDE Workbench with 5 Preset Tabs
    let mut preset_tabs = row()
        .key("blk-preset-tabs")
        .w_full()
        .min_w(0.0)
        .flex_wrap()
        .gap(8.0);
    for p in BlocklyPreset::ALL {
        let active = ds.blockly_preset == p;
        preset_tabs = preset_tabs.child(chip_button(
            format!("blk-preset-{}", p.id()),
            p.title(is_zh),
            Some(p.subtitle(is_zh)),
            active,
            theme,
            move |st, _| {
                st.desktop.blockly_preset = p;
            },
        ));
    }

    let ide_workspace = BlocklyWorkspace::new("blk")
        .preset(ds.blockly_preset)
        .renderer_style(ds.blockly_renderer)
        .code_target(ds.blockly_code_target)
        .focus_mode(ds.blockly_focus_mode)
        .height(600.0)
        .on_preset_change::<GalleryState>(|st, p, _| {
            st.desktop.blockly_preset = p;
        })
        .on_renderer_change::<GalleryState>(|st, r, _| {
            st.desktop.blockly_renderer = r;
        })
        .on_focus_toggle::<GalleryState>(|st, _| {
            st.desktop.blockly_focus_mode = !st.desktop.blockly_focus_mode;
        })
        .on_escape::<GalleryState>(|st, _| {
            st.desktop.blockly_focus_mode = false;
        })
        .build(cx);

    let demo1_body = col()
        .w_full()
        .min_w(0.0)
        .gap(10.0)
        .child(preset_tabs)
        .child(ide_workspace);

    // Demo 2: Renderer Styles Comparison (`Geras` / `Thrasos` / `Zelos`)
    let mut style_tabs = row()
        .key("blk-style-quick-tabs")
        .w_full()
        .min_w(0.0)
        .flex_wrap()
        .gap(8.0);
    for style in BlocklyRendererStyle::ALL {
        let active = ds.blockly_demo2_renderer == style;
        let desc = match (style, is_zh) {
            (BlocklyRendererStyle::Zelos, true) => "圆润胶囊 · Scratch 3",
            (BlocklyRendererStyle::Zelos, false) => "Rounded · Scratch 3",
            (BlocklyRendererStyle::Geras, true) => "经典斜角凹槽 · 立体高光",
            (BlocklyRendererStyle::Geras, false) => "Classic bevel & puzzle lug",
            (BlocklyRendererStyle::Thrasos, true) => "现代锐利几何 · 扁平描边",
            (BlocklyRendererStyle::Thrasos, false) => "Modern crisp flat geometry",
        };
        let key_slug = match style {
            BlocklyRendererStyle::Zelos => "zelos",
            BlocklyRendererStyle::Geras => "geras",
            BlocklyRendererStyle::Thrasos => "thrasos",
        };
        style_tabs = style_tabs.child(chip_button(
            format!("blk-style-quick-{key_slug}"),
            style.name(),
            Some(desc),
            active,
            theme,
            move |st, _| {
                st.desktop.blockly_demo2_renderer = style;
            },
        ));
    }

    let style_workspace = BlocklyWorkspace::new("blk-style")
        .preset(BlocklyPreset::InteractivePlayground)
        .renderer_style(ds.blockly_demo2_renderer)
        .show_inspector(false)
        .height(420.0)
        .on_renderer_change::<GalleryState>(|st, r, _| {
            st.desktop.blockly_demo2_renderer = r;
        })
        .build(cx);

    let demo2_body = col()
        .w_full()
        .min_w(0.0)
        .gap(10.0)
        .child(style_tabs)
        .child(style_workspace);

    let demos = vec![
        CodeBoxSpec::new(
            "blk-ide-workbench",
            if is_zh {
                "Blockly IDE 工作台（9 分类 · 影子积木 · 4 语言代码 · 虚拟硬件）"
            } else {
                "Blockly IDE Workbench (9 Categories · Shadows · 4-Lang Codegen · IoT Runtime)"
            },
            if is_zh {
                "完整的纯 Rust 原生 GPU 可视化积木编程编辑器：左侧 9 大分类工具箱展开可点击或拖拽的积木抽屉；画布支持 1:1 缩放平移、磁性吸附预览、影子积木自动替换/恢复、右键上下文菜单与回收站还原；右侧三栏检查器提供 Python/JavaScript/Rust/Lua 实时代码生成、带 GPIO/PWM/Sensor 的安全单步解释器以及 Blockly v10+ JSON 往返。"
            } else {
                "Full pure-Rust native GPU block editor: left 9-category toolbox opens a flyout drawer with vector previews and click/drag insertion; canvas supports 1:1 pan/zoom, magnetic snap ghosting, automatic shadow replace/restore, right-click context menus, and trashcan recovery; collapsible right 3-tab inspector exposes Python/JS/Rust/Lua codegen, a deterministic step interpreter with virtual GPIO/PWM/sensors, and Blockly v10+ JSON round-trip."
            },
            r#"BlocklyWorkspace::new("blk")
    .preset(BlocklyPreset::SmartTempController)
    .renderer_style(BlocklyRendererStyle::Zelos)
    .code_target(CodeTarget::Python)
    .height(600.0)
    .build(cx)"#,
            demo1_body,
        )
        .full_width(true)
        .compact(true),
        CodeBoxSpec::new(
            "blk-renderer-styles",
            if is_zh {
                "三种官方渲染风格对比（Zelos / Geras / Thrasos）"
            } else {
                "Three Official Renderer Styles (Zelos / Geras / Thrasos)"
            },
            if is_zh {
                "在自由演练场（嵌套表达式、Mutator、影子积木与独立待吸附积木）上实时切换 Zelos（圆润 Scratch 3）、Geras（经典立体斜角）与 Thrasos（现代几何扁平）三种 Blockly 渲染风格。"
            } else {
                "Switch live between Zelos (rounded Scratch 3), Geras (classic beveled puzzle lug), and Thrasos (crisp flat modern geometry) on the InteractivePlayground preset."
            },
            r#"BlocklyWorkspace::new("blk-style")
    .preset(BlocklyPreset::InteractivePlayground)
    .renderer_style(BlocklyRendererStyle::Geras)
    .show_inspector(false)
    .height(420.0)
    .build(cx)"#,
            demo2_body,
        )
        .full_width(true)
        .compact(true),
    ];

    let api_rows = vec![
        ApiRow::new(
            "preset",
            if is_zh { "初始化工作区预设模板（5 套双语示例）" } else { "Initial workspace preset (5 bilingual templates)" },
            "BlocklyPreset",
            "SmartTempController",
        ),
        ApiRow::new(
            "renderer_style",
            if is_zh { "切换积木渲染器几何风格" } else { "Block silhouette renderer style" },
            "BlocklyRendererStyle",
            "Zelos",
        ),
        ApiRow::new(
            "code_target",
            if is_zh { "默认代码生成目标语言" } else { "Default codegen language target" },
            "CodeTarget",
            "Python",
        ),
        ApiRow::new(
            "show_toolbox / show_inspector / show_controls / show_trashcan",
            if is_zh { "控制工具箱、检查器、顶栏控制条与回收站显隐" } else { "Toggle toolbox, inspector, controls bar, and trashcan" },
            "bool",
            "true",
        ),
        ApiRow::new(
            "focus_mode / height",
            if is_zh { "专注全屏模式与容器高度（min 260px）" } else { "Focus fullscreen mode and explicit height" },
            "bool / f32",
            "false / 600.0",
        ),
        ApiRow::new(
            "on_change / on_preset_change / on_renderer_change",
            if is_zh { "AST 变更、预设切换与渲染风格变更回调" } else { "AST, preset, and renderer change callbacks" },
            "Fn(&mut S, ..., &mut Tx)",
            "None",
        ),
        ApiRow::new(
            "on_focus_toggle / on_escape",
            if is_zh { "专注模式切换与未拦截 Escape 回调" } else { "Focus toggle and unhandled Escape callbacks" },
            "Fn(&mut S, &mut Tx)",
            "None",
        ),
        ApiRow::new(
            "BlocklyController",
            if is_zh { "基于 WidgetStore 的编程式控制器（覆盖层检测/关闭、AST 快照）" } else { "WidgetStore-backed controller (overlay dismissal, AST snapshot)" },
            "struct",
            "—",
        ),
    ];

    let token_rows = vec![
        TokenRow::new(
            "BlockCategory::hex_rgb",
            if is_zh { "9 大积木分类标准色板（Events/Logic/Loops/Math/Text/Lists/Vars/Funcs/IoT）" } else { "9 classic Blockly category palette colors" },
            "u32",
            "0xFFAB19..",
        ),
        TokenRow::new(
            "block_label_ink",
            if is_zh { "自动计算 WCAG AA（>= 4.5:1）积木前景文字色" } else { "Automatic WCAG AA (>= 4.5:1) label foreground ink" },
            "fn(Color) -> Color",
            "auto",
        ),
        TokenRow::new(
            "border_radius_lg / sm",
            if is_zh { "编辑器外框与按钮/卡片圆角令牌" } else { "Workspace shell and control corner radii" },
            "f32",
            "8.0 / 6.0",
        ),
        TokenRow::new(
            "font_tabular",
            if is_zh { "缩放比例、步数计数、PWM 百分比与变量监视等宽数字字体" } else { "Tabular monospace numerals for zoom, steps, PWM, and watches" },
            "TextStyle",
            "tnum 1",
        ),
        TokenRow::new(
            "dark",
            if is_zh { "亮/暗色模式同步网格、浮层不透明背景与胶囊输入对比度" } else { "Light/dark adaptive grid, opaque popups, and capsule contrast" },
            "bool",
            "false",
        ),
    ];

    render_doc_page(meta, s, cx, false, demos, api_rows, token_rows)
}

/// Renders the full-viewport focus workspace for `BlocklyWorkspace` (`blockly_focus_mode == true`).
pub fn render_focus_workspace(s: &GalleryState, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let ds = &s.desktop;
    let bar_bg = theme.color_bg_container;
    let badge_bg = if theme.dark { hex(0x172B4D) } else { hex(0xE6F4FF) };
    let badge_fg = ensure_aa(if theme.dark { hex(0x91CAFF) } else { hex(0x0958D9) }, badge_bg);

    let focus_bar = row()
        .key("blk-focus-bar")
        .w_full()
        .min_w(0.0)
        .h(38.0)
        .px(10.0)
        .radius(theme.border_radius)
        .fill(bar_bg)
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
                    el().h(22.0)
                        .px(8.0)
                        .radius(11.0)
                        .fill(badge_bg)
                        .center()
                        .shrink_by(0.0)
                        .child(
                            text(if is_zh { "专注模式" } else { "Focus Mode" })
                                .font(TextStyle::new(10.5, 600.0).lh(12.0))
                                .color(badge_fg),
                        ),
                )
                .child(
                    text(ds.blockly_preset.title(is_zh))
                        .font(TextStyle::new(12.5, 600.0).lh(16.0))
                        .color(ensure_aa(theme.color_text, bar_bg))
                        .truncate(),
                )
                .child(
                    text(ds.blockly_preset.subtitle(is_zh))
                        .font(TextStyle::new(11.0, 400.0).lh(14.0))
                        .color(ensure_aa(theme.color_text_secondary, bar_bg))
                        .truncate(),
                ),
        )
        .child(
            el().key("blk-focus-exit")
                .role("button")
                .label(if is_zh { "退出专注模式" } else { "Exit Focus Mode" })
                .h(26.0)
                .px(10.0)
                .radius(theme.border_radius_sm)
                .fill(if theme.dark { hex(0x212834) } else { hex(0xFFFFFF) })
                .border(1.0, theme.color_border)
                .hover_fill(if theme.dark { hex(0x2D3748) } else { hex(0xF1F5F9) })
                .cursor(Cursor::Pointer)
                .focusable(true)
                .keyboard_focus_only()
                .press_on_return()
                .center()
                .shrink_by(0.0)
                .on_press(|st: &mut GalleryState| {
                    st.desktop.blockly_focus_mode = false;
                })
                .child(
                    text(if is_zh { "退出专注 (Esc)" } else { "Exit Focus (Esc)" })
                        .font(TextStyle::new(11.5, 500.0).lh(14.0))
                        .color(ensure_aa(
                            theme.color_text,
                            if theme.dark { hex(0x212834) } else { hex(0xFFFFFF) },
                        )),
                ),
        );

    let ws_h = (theme.viewport_height - crate::GAL_TITLEBAR_H - 16.0 - 44.0).max(320.0);

    col()
        .key("blk-focus-workspace")
        .w_full()
        .h_full()
        .min_w(0.0)
        .min_h(0.0)
        .fill(theme.color_bg_layout)
        .padding(8.0)
        .gap(6.0)
        .child(focus_bar)
        .child(
            BlocklyWorkspace::new("blk")
                .preset(ds.blockly_preset)
                .renderer_style(ds.blockly_renderer)
                .code_target(ds.blockly_code_target)
                .focus_mode(true)
                .height(ws_h)
                .on_preset_change::<GalleryState>(|st, p, _| {
                    st.desktop.blockly_preset = p;
                })
                .on_renderer_change::<GalleryState>(|st, r, _| {
                    st.desktop.blockly_renderer = r;
                })
                .on_focus_toggle::<GalleryState>(|st, _| {
                    st.desktop.blockly_focus_mode = false;
                })
                .on_escape::<GalleryState>(|st, _| {
                    st.desktop.blockly_focus_mode = false;
                })
                .build(cx),
        )
}
