//! Interactive Desktop Showcase for `Ribbon` (`desktop-ribbon`).

use antd_rune::desktop::{
    Ribbon, RibbonCommand, RibbonGroup, RibbonMenuItem, RibbonTab,
};
use antd_rune::icons;
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use rune::{El, col, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::state::GalleryState;

pub fn doc_ribbon(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let ds = &s.desktop;

    let main_ribbon = Ribbon::new(
        "drb-main",
        [
            RibbonTab::new(
                "home",
                if is_zh { "开始" } else { "Home" },
                [
                    RibbonGroup::new(
                        "clipboard",
                        if is_zh { "剪贴板" } else { "Clipboard" },
                        [
                            RibbonCommand::split(
                                "paste",
                                if is_zh { "粘贴" } else { "Paste" },
                                [
                                    RibbonMenuItem::new("paste-plain", if is_zh { "纯文本粘贴" } else { "Paste Plain" })
                                        .icon(&icons::FILE_TEXT)
                                        .shortcut("Ctrl+Shift+V"),
                                    RibbonMenuItem::new("paste-format", if is_zh { "保留格式" } else { "Keep Source Formatting" })
                                        .icon(&icons::COPY),
                                ],
                            )
                            .icon(&icons::COPY)
                            .keytip("V"),
                            RibbonCommand::compact("cut", if is_zh { "剪切" } else { "Cut" })
                                .icon(&icons::SCISSOR)
                                .keytip("X"),
                            RibbonCommand::compact("copy", if is_zh { "复制" } else { "Copy" })
                                .icon(&icons::COPY)
                                .keytip("C"),
                            RibbonCommand::compact("edit", if is_zh { "编辑" } else { "Edit" })
                                .icon(&icons::EDIT),
                        ],
                    ),
                    RibbonGroup::new(
                        "layout",
                        if is_zh { "排版与对齐" } else { "Layout" },
                        [
                            RibbonCommand::large("toggle-bold", if is_zh { "强调样式" } else { "Bold" })
                                .icon(&icons::EDIT)
                                .selected(ds.rb_bold)
                                .keytip("B"),
                            RibbonCommand::large("toggle-snap", if is_zh { "网格吸附" } else { "Grid Snap" })
                                .icon(&icons::TABLE_ICON)
                                .selected(ds.rb_grid_snap)
                                .keytip("G"),
                            RibbonCommand::slot(
                                "density-tag",
                                Slot::render(|scx| {
                                    Tag::new("IdeDense 24px").color(TagColor::Processing).build(scx)
                                }),
                            ),
                        ],
                    ),
                ],
            )
            .keytip("H"),
            RibbonTab::new(
                "insert",
                if is_zh { "插入" } else { "Insert" },
                [RibbonGroup::new(
                    "media",
                    if is_zh { "资源与媒体" } else { "Assets & Media" },
                    [
                        RibbonCommand::large("import-file", if is_zh { "打开文件" } else { "Open Asset" })
                            .icon(&icons::FOLDER_OPEN)
                            .keytip("O"),
                        RibbonCommand::large("capture-region", if is_zh { "区域截图" } else { "Screenshot" })
                            .icon(&icons::SCISSOR)
                            .keytip("S"),
                        RibbonCommand::compact("upload-pkg", if is_zh { "导出包" } else { "Export" })
                            .icon(&icons::UPLOAD),
                    ],
                )],
            )
            .keytip("N"),
            RibbonTab::new(
                "view",
                if is_zh { "视图" } else { "View" },
                [RibbonGroup::new(
                    "canvas",
                    if is_zh { "画布视口" } else { "Canvas View" },
                    [
                        RibbonCommand::large("zoom-in", if is_zh { "放大画布" } else { "Zoom In" })
                            .icon(&icons::EXPAND)
                            .keytip("Z"),
                        RibbonCommand::large("zoom-fit", if is_zh { "适应窗口" } else { "Fit View" })
                            .icon(&icons::COMPRESS),
                    ],
                )],
            )
            .keytip("W"),
        ],
    )
    .quick_access([
        RibbonCommand::compact("qat-save", "Save").icon(&icons::UPLOAD),
        RibbonCommand::compact("qat-search", "Search").icon(&icons::SEARCH),
        RibbonCommand::compact("qat-filter", "Filter").icon(&icons::FILTER),
    ])
    .active_tab(ds.rb_active_tab.clone())
    .collapsed(ds.rb_collapsed)
    .on_tab_change::<GalleryState>(|st, tab, _| st.desktop.rb_active_tab = tab)
    .on_collapse_change::<GalleryState>(|st, c, _| st.desktop.rb_collapsed = c)
    .on_command::<GalleryState>(|st, cmd, _| {
        match cmd.as_str() {
            "toggle-bold" => st.desktop.rb_bold = !st.desktop.rb_bold,
            "toggle-snap" => st.desktop.rb_grid_snap = !st.desktop.rb_grid_snap,
            _ => {}
        }
        st.desktop.rb_last_command = cmd;
    })
    .build(cx);

    let d_command_bar = col()
        .w_full()
        .min_w(0.0)
        .gap(10.0)
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(8.0)
                .items_center()
                .child(Tag::new(format!("Tab: {}", ds.rb_active_tab)).color(TagColor::Processing).build(cx))
                .child(Tag::new(if ds.rb_collapsed { "Collapsed (Popup Mode)" } else { "Expanded (Pinned)" }).color(TagColor::Default).build(cx))
                .child(
                    text(format!("{}: {}", if is_zh { "最近触发命令" } else { "Last Command" }, ds.rb_last_command))
                        .font(theme.font_tabular(theme.font_size_sm))
                        .color(theme.color_text_secondary),
                ),
        )
        .child(main_ribbon);

    // 2. Collapsible popup Ribbon pre-collapsed for compact workspaces (`drb-collapse-keytips`)
    let mini_ribbon = Ribbon::new(
        "drb-compact-bar",
        [
            RibbonTab::new(
                "file",
                if is_zh { "文件" } else { "File" },
                [RibbonGroup::new(
                    "io",
                    if is_zh { "项目" } else { "Project" },
                    [RibbonCommand::large("new-proj", if is_zh { "新建工程" } else { "New" }).icon(&icons::FILE_TEXT).keytip("N")],
                )],
            )
            .keytip("F"),
            RibbonTab::new(
                "tools",
                if is_zh { "工具" } else { "Tools" },
                [RibbonGroup::new(
                    "diag",
                    if is_zh { "诊断" } else { "Diagnostics" },
                    [RibbonCommand::large("inspect", if is_zh { "检查器" } else { "Inspector" }).icon(&icons::SEARCH)],
                )],
            )
            .keytip("T"),
        ],
    )
    .default_collapsed(true)
    .leading_slot(Slot::render(|scx| {
        Tag::new("TitleBar Slot").color(TagColor::Success).build(scx)
    }))
    .on_command::<GalleryState>(|st, cmd, _| st.desktop.rb_last_command = format!("Compact:{cmd}"))
    .build(cx);

    let d_collapse = col()
        .w_full()
        .min_w(0.0)
        .gap(8.0)
        .child(
            text(if is_zh {
                "此功能区默认折叠为单行页签栏：单击页签通过根浮层临时弹出分组面板，按 Escape 或双击页签切回固定展开；按 F10 / Alt 展示 KeyTips 角标。"
            } else {
                "Starts collapsed as a single tab strip: clicking any tab opens its groups in PopupFrame overlay, Escape dismisses cleanly, and F10/Alt reveals keyboard KeyTip badges."
            })
            .font(theme.font_sm())
            .color(theme.color_text_secondary)
            .wrap(),
        )
        .child(mini_ribbon);

    let demos = vec![
        CodeBoxSpec::new(
            "drb-command-bar",
            if is_zh { "多页签功能区、QAT 与大小按钮混排" } else { "Multi-Tab Ribbon, QAT & Command Layouts" },
            if is_zh {
                "包含顶栏快捷访问工具栏（QAT）、零过冲滑行页签指示条、大按钮、3 行紧凑小按钮栈、分割下拉菜单及自定义控件插槽。"
            } else {
                "Combines Quick Access Toolbar, zero-overshoot sliding tab indicator, Large/Compact/Split buttons, and inline custom Slots."
            },
            r#"Ribbon::new("ribbon", tabs)
    .quick_access(qat_commands)
    .active_tab(tab_key)
    .collapsed(collapsed)
    .on_command::<AppState>(|s, cmd, _| s.exec(cmd))
    .build(cx)"#,
            d_command_bar,
        ),
        CodeBoxSpec::new(
            "drb-collapse-keytips",
            if is_zh { "折叠浮层模态、TitleBar 融合与 KeyTips" } else { "Collapsed Popup Mode, TitleBar Slot & KeyTips" },
            if is_zh {
                "双击激活页签或点击右侧折叠按钮收缩为主文档单行高度；按 F10 或 Alt 激活角标导航。"
            } else {
                "Double-click tabs or toggle right caret to collapse into PopupFrame overlay mode; press F10 or Alt for keyboard KeyTips."
            },
            r#"Ribbon::new("ribbon", tabs)
    .default_collapsed(true)
    .leading_slot(Slot::render(|cx| logo(cx)))
    .build(cx)"#,
            d_collapse,
        ),
    ];

    let api_rows = vec![
        ApiRow::new("tabs", if is_zh { "功能区页签与分组定义" } else { "Ribbon tabs & groups" }, "Vec<RibbonTab>", "[]"),
        ApiRow::new("quick_access", if is_zh { "顶栏快捷访问工具栏" } else { "Quick Access Toolbar commands" }, "Vec<RibbonCommand>", "[]"),
        ApiRow::new("collapsed", if is_zh { "常驻展开 / 折叠浮层受控态" } else { "Expanded vs popup-collapsed state" }, "Option<bool>", "None"),
        ApiRow::new("on_command::<S>", if is_zh { "命令点击或 KeyTip 触发回调" } else { "Command trigger callback" }, "Fn(&mut S, String, &mut Tx)", "-"),
    ];
    let token_rows = vec![
        TokenRow::new("primary.base", if is_zh { "激活页签与滑行指示条颜色" } else { "Active tab & ink bar color" }, "Color", "colorPrimary"),
        TokenRow::new("color_bg_layout", if is_zh { "QAT 与标题融合条背景" } else { "QAT strip surface" }, "Color", "colorBgLayout"),
    ];

    render_doc_page(meta, s, cx, false, demos, api_rows, token_rows)
}
