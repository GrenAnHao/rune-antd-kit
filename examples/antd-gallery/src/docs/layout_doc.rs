//! Dedicated 1:1 Official Ant Design v6.7.3 `Layout 布局` documentation page.

use antd_rune::icons;
use antd_rune::layout::{
    Breakpoint, Col, Content, Footer, Header, Layout, Row, ScrollArea, Sider, SiderTheme,
};
use antd_rune::prelude::*;
use rune::{Align, El, col, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::docs::{mutate_doc, read_doc};
use crate::state::GalleryState;

const COPYRIGHT_TEXT: &str = "Ant Design ©2026 Created by Ant Design";

#[derive(Clone, Default)]
struct LayoutDocState {
    sider_collapsed: bool,
    custom_collapsed: bool,
    overlay_collapsed: bool,
}

pub fn render(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    doc_layout(meta, s, cx)
}

fn breadcrumb_home_list_app(cx: &UiCtx) -> El {
    col().my(16.0).child(
        Breadcrumb::new()
            .item(BreadcrumbItem::new("Home"))
            .item(BreadcrumbItem::new("List"))
            .item(BreadcrumbItem::new("App"))
            .build(cx),
    )
}

fn top_nav_items(count: usize) -> Vec<MenuItem> {
    (1..=count)
        .map(|i| MenuItem::new(format!("{i}"), format!("nav {i}")))
        .collect()
}

fn subnav_items() -> Vec<MenuItem> {
    let groups = [
        ("1", "subnav 1", &icons::USER),
        ("2", "subnav 2", &icons::LAPTOP),
        ("3", "subnav 3", &icons::NOTIFICATION),
    ];
    groups
        .into_iter()
        .enumerate()
        .map(|(idx, (k, label, icon))| {
            let children = (0..4)
                .map(|j| {
                    let opt = idx * 4 + j + 1;
                    MenuItem::new(format!("{opt}"), format!("option{opt}"))
                })
                .collect();
            MenuItem::submenu(format!("sub{k}"), label, children).icon(icon)
        })
        .collect()
}

pub fn doc_layout(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let st: LayoutDocState = read_doc(cx, "state");
    let header_h = theme.components.layout_header_height;
    let footer_copy = || {
        text(COPYRIGHT_TEXT)
            .font(theme.font_base())
            .color(theme.color_text)
    };
    let card_body = |label: &str, min_h: f32, pad: f32| {
        col()
            .w_full()
            .min_h(min_h)
            .padding(pad)
            .radius(theme.border_radius_lg)
            .fill(theme.color_bg_container)
            .child(text(label.to_owned()).font(theme.font_base()).color(theme.color_text))
    };

    // 1. 基本结构 (demo/basic.tsx)
    let hdr_blue = hex(0x4096FF);
    let content_blue = hex(0x0958D9);
    let sider_blue = hex(0x1677FF);
    let white = hex(0xFFFFFF);
    let basic_hdr = || {
        Header::new()
            .height(64.0)
            .px(48.0)
            .bg(hdr_blue)
            .fg(white)
            .centered(true)
            .child(text("Header").font(theme.font_base()).color(white))
            .build(cx)
    };
    let basic_content = || {
        Content::new()
            .min_h(120.0)
            .bg(content_blue)
            .centered(true)
            .child(text("Content").font(theme.font_base()).color(white))
            .build(cx)
    };
    let basic_sider = |k: &str| {
        Sider::new(k)
            .width_frac(0.25)
            .bg(sider_blue)
            .centered(true)
            .child(text("Sider").font(theme.font_base()).color(white))
            .build(cx)
    };
    let basic_footer = || {
        Footer::new()
            .bg(hdr_blue)
            .fg(white)
            .centered(true)
            .child(text("Footer").font(theme.font_base()).color(white))
            .build(cx)
    };

    let d_basic = Row::new()
        .key("lay-doc-basic")
        .gutter(16.0, 16.0)
        .cols(vec![
            Col::new(
                12,
                Layout::new()
                    .grow(false)
                    .radius(8.0)
                    .clipped(true)
                    .child(basic_hdr())
                    .child(basic_content())
                    .child(basic_footer())
                    .build(cx),
            )
            .xs(24)
            .sm(12),
            Col::new(
                12,
                Layout::new()
                    .grow(false)
                    .radius(8.0)
                    .clipped(true)
                    .child(basic_hdr())
                    .child(
                        Layout::new()
                            .has_sider(true)
                            .child(basic_sider("lay-basic-sider-l"))
                            .child(basic_content())
                            .build(cx),
                    )
                    .child(basic_footer())
                    .build(cx),
            )
            .xs(24)
            .sm(12),
            Col::new(
                12,
                Layout::new()
                    .grow(false)
                    .radius(8.0)
                    .clipped(true)
                    .child(basic_hdr())
                    .child(
                        Layout::new()
                            .has_sider(true)
                            .child(basic_content())
                            .child(basic_sider("lay-basic-sider-r"))
                            .build(cx),
                    )
                    .child(basic_footer())
                    .build(cx),
            )
            .xs(24)
            .sm(12),
            Col::new(
                12,
                Layout::new()
                    .grow(false)
                    .has_sider(true)
                    .radius(8.0)
                    .clipped(true)
                    .child(basic_sider("lay-basic-sider-full"))
                    .child(
                        Layout::new()
                            .child(basic_hdr())
                            .child(basic_content())
                            .child(basic_footer())
                            .build(cx),
                    )
                    .build(cx),
            )
            .xs(24)
            .sm(12),
        ])
        .build(cx);

    // 2. 上中下布局 (demo/top.tsx)
    let d_top = Layout::new()
        .key("lay-doc-top")
        .grow(false)
        .child(
            Header::new()
                .child(
                    Menu::new("lay-top-menu", top_nav_items(15))
                        .mode(MenuMode::Horizontal)
                        .menu_theme(MenuTheme::Dark)
                        .bar_height(header_h)
                        .selected("2")
                        .build(cx)
                        .grow(1.0)
                        .min_w(0.0),
                )
                .build(cx),
        )
        .child(
            Content::new()
                .px(48.0)
                .child(breadcrumb_home_list_app(cx))
                .child(card_body("Content", 280.0, 24.0))
                .build(cx),
        )
        .child(Footer::new().centered(true).child(footer_copy()).build(cx))
        .build(cx);

    // 3. 顶部-侧边布局 (demo/top-side.tsx)
    let d_top_side = Layout::new()
        .key("lay-doc-top-side")
        .grow(false)
        .child(
            Header::new()
                .child(
                    Menu::new("lay-ts-top-menu", top_nav_items(3))
                        .mode(MenuMode::Horizontal)
                        .menu_theme(MenuTheme::Dark)
                        .bar_height(header_h)
                        .selected("2")
                        .build(cx)
                        .grow(1.0)
                        .min_w(0.0),
                )
                .build(cx),
        )
        .child(
            col()
                .w_full()
                .min_w(0.0)
                .px(48.0)
                .child(breadcrumb_home_list_app(cx))
                .child(
                    Layout::new()
                        .has_sider(true)
                        .py(24.0)
                        .bg(theme.color_bg_container)
                        .radius(theme.border_radius_lg)
                        .child(
                            Sider::new("lay-ts-sider")
                                .width(200.0)
                                .sider_theme(SiderTheme::Light)
                                .bg(theme.color_bg_container)
                                .child(
                                    Menu::new("lay-ts-menu", subnav_items())
                                        .mode(MenuMode::Inline)
                                        .menu_theme(MenuTheme::Light)
                                        .default_open_keys(&["sub1".into()])
                                        .selected("1")
                                        .build(cx),
                                )
                                .build(cx),
                        )
                        .child(
                            Content::new()
                                .px(24.0)
                                .min_h(280.0)
                                .child(text("Content").font(theme.font_base()).color(theme.color_text))
                                .build(cx),
                        )
                        .build(cx),
                ),
        )
        .child(Footer::new().centered(true).child(footer_copy()).build(cx))
        .build(cx);

    // 4. 顶部-侧边布局-通栏 (demo/top-side-2.tsx)
    let d_top_side_2 = Layout::new()
        .key("lay-doc-top-side-2")
        .grow(false)
        .child(
            Header::new()
                .child(
                    Menu::new("lay-ts2-top-menu", top_nav_items(3))
                        .mode(MenuMode::Horizontal)
                        .menu_theme(MenuTheme::Dark)
                        .bar_height(header_h)
                        .selected("2")
                        .build(cx)
                        .grow(1.0)
                        .min_w(0.0),
                )
                .build(cx),
        )
        .child(
            Layout::new()
                .has_sider(true)
                .child(
                    Sider::new("lay-ts2-sider")
                        .width(200.0)
                        .sider_theme(SiderTheme::Light)
                        .bg(theme.color_bg_container)
                        .child(
                            Menu::new("lay-ts2-menu", subnav_items())
                                .mode(MenuMode::Inline)
                                .menu_theme(MenuTheme::Light)
                                .bordered(false)
                                .default_open_keys(&["sub1".into()])
                                .selected("1")
                                .build(cx),
                        )
                        .build(cx),
                )
                .child(
                    Layout::new()
                        .padding_sides([0.0, 24.0, 24.0, 24.0])
                        .child(breadcrumb_home_list_app(cx))
                        .child(
                            Content::new()
                                .padding(24.0)
                                .min_h(280.0)
                                .bg(theme.color_bg_container)
                                .radius(theme.border_radius_lg)
                                .child(text("Content").font(theme.font_base()).color(theme.color_text))
                                .build(cx),
                        )
                        .build(cx),
                )
                .build(cx),
        )
        .build(cx);

    // 5. 侧边布局 (demo/side.tsx)
    let side_items = vec![
        MenuItem::new("1", "Option 1").icon(&icons::PIE_CHART),
        MenuItem::new("2", "Option 2").icon(&icons::DESKTOP),
        MenuItem::submenu(
            "sub1",
            "User",
            vec![
                MenuItem::new("3", "Tom"),
                MenuItem::new("4", "Bill"),
                MenuItem::new("5", "Alex"),
            ],
        )
        .icon(&icons::USER),
        MenuItem::submenu(
            "sub2",
            "Team",
            vec![
                MenuItem::new("6", "Team 1"),
                MenuItem::new("8", "Team 2"),
            ],
        )
        .icon(&icons::TEAM),
        MenuItem::new("9", "Files").icon(&icons::FILE),
    ];
    let d_side = Layout::new()
        .key("lay-doc-side")
        .grow(false)
        .has_sider(true)
        .min_h(560.0)
        .child(
            Sider::new("lay-sider-main")
                .width(200.0)
                .collapsed_width(80.0)
                .collapsible(true)
                .collapsed(st.sider_collapsed)
                .on_collapse(|gs: &mut GalleryState| {
                    mutate_doc::<LayoutDocState>(gs, "layout", "state", |l| {
                        l.sider_collapsed = !l.sider_collapsed;
                    });
                })
                .child(
                    Menu::new("lay-side-menu", side_items)
                        .mode(MenuMode::Inline)
                        .menu_theme(MenuTheme::Dark)
                        .inline_collapsed(st.sider_collapsed)
                        .selected("1")
                        .build(cx),
                )
                .build(cx),
        )
        .child(
            Layout::new()
                .child(Header::new().px(0.0).bg(theme.color_bg_container).build(cx))
                .child(
                    Content::new()
                        .mx(16.0)
                        .child(
                            col().my(16.0).child(
                                Breadcrumb::new()
                                    .item(BreadcrumbItem::new("User"))
                                    .item(BreadcrumbItem::new("Bill"))
                                    .build(cx),
                            ),
                        )
                        .child(card_body("Bill is a cat.", 360.0, 24.0))
                        .build(cx),
                )
                .child(Footer::new().centered(true).child(footer_copy()).build(cx))
                .build(cx),
        )
        .build(cx);

    // 6. 自定义触发器 (demo/custom-trigger.tsx)
    let ct_items = vec![
        MenuItem::new("1", "nav 1").icon(&icons::USER),
        MenuItem::new("2", "nav 2").icon(&icons::VIDEO_CAMERA),
        MenuItem::new("3", "nav 3").icon(&icons::UPLOAD),
    ];
    let custom_collapsed = st.custom_collapsed;
    let d_custom_trigger = Layout::new()
        .key("lay-doc-ct")
        .grow(false)
        .has_sider(true)
        .child(
            Sider::new("lay-ct-sider")
                .width(200.0)
                .collapsed_width(80.0)
                .collapsible(true)
                .hide_trigger(true)
                .collapsed(custom_collapsed)
                .child(
                    Menu::new("lay-ct-menu", ct_items)
                        .mode(MenuMode::Inline)
                        .menu_theme(MenuTheme::Dark)
                        .inline_collapsed(custom_collapsed)
                        .selected("1")
                        .build(cx),
                )
                .build(cx),
        )
        .child(
            Layout::new()
                .child(
                    Header::new()
                        .px(0.0)
                        .bg(theme.color_bg_container)
                        .child(
                            Button::icon_only(if custom_collapsed {
                                &icons::MENU_UNFOLD
                            } else {
                                &icons::MENU_FOLD
                            })
                            .key("lay-ct-btn")
                            .size(ComponentSize::Large)
                            .text_btn()
                            .on_press(|gs: &mut GalleryState| {
                                mutate_doc::<LayoutDocState>(gs, "layout", "state", |l| {
                                    l.custom_collapsed = !l.custom_collapsed;
                                });
                            })
                            .map_root(move |e, _| {
                                e.w(64.0).h(64.0).label(if custom_collapsed {
                                    "menu-unfold"
                                } else {
                                    "menu-fold"
                                })
                            })
                            .build(cx),
                        )
                        .build(cx),
                )
                .child(
                    Content::new()
                        .margin([24.0, 16.0, 24.0, 16.0])
                        .padding(24.0)
                        .min_h(280.0)
                        .bg(theme.color_bg_container)
                        .radius(theme.border_radius_lg)
                        .child(text("Content").font(theme.font_base()).color(theme.color_text))
                        .build(cx),
                )
                .build(cx),
        )
        .build(cx);

    // 7. 折叠覆盖布局 (demo/collapsible-overlay.tsx)
    let ov_items = vec![
        MenuItem::new("1", "nav 1").icon(&icons::PIE_CHART),
        MenuItem::new("2", "nav 2").icon(&icons::DESKTOP),
        MenuItem::new("3", "nav 3").icon(&icons::TEAM),
        MenuItem::new("4", "nav 4").icon(&icons::FILE),
    ];
    let ov_trigger_icon = AntIcon::new(if st.overlay_collapsed {
        &icons::MENU_UNFOLD
    } else {
        &icons::MENU_FOLD
    })
    .size(theme.font_size_xl)
    .color(white)
    .build(cx);
    let d_overlay = Layout::new()
        .key("lay-doc-overlay")
        .grow(false)
        .has_sider(true)
        .min_h(360.0)
        .clipped(true)
        .child(
            Sider::new("lay-ov-sider")
                .width(200.0)
                .collapsed_width(0.0)
                .collapsible(true)
                .overlay(true)
                .collapsed(st.overlay_collapsed)
                .custom_trigger(ov_trigger_icon)
                .on_collapse(|gs: &mut GalleryState| {
                    mutate_doc::<LayoutDocState>(gs, "layout", "state", |l| {
                        l.overlay_collapsed = !l.overlay_collapsed;
                    });
                })
                .child(
                    Menu::new("lay-ov-menu", ov_items)
                        .mode(MenuMode::Inline)
                        .menu_theme(MenuTheme::Dark)
                        .selected("1")
                        .build(cx),
                )
                .build(cx),
        )
        .child(
            Layout::new()
                .child(Header::new().px(0.0).bg(theme.color_bg_container).build(cx))
                .child(
                    Content::new()
                        .margin([24.0, 16.0, 0.0, 16.0])
                        .child(card_body(
                            "Content keeps its full width when the sider overlays it.",
                            240.0,
                            24.0,
                        ))
                        .build(cx),
                )
                .child(Footer::new().centered(true).child(footer_copy()).build(cx))
                .build(cx),
        )
        .build(cx);

    // 8. 响应式布局 (demo/responsive.tsx)
    let resp_items = vec![
        MenuItem::new("1", "nav 1").icon(&icons::USER),
        MenuItem::new("2", "nav 2").icon(&icons::VIDEO_CAMERA),
        MenuItem::new("3", "nav 3").icon(&icons::UPLOAD),
        MenuItem::new("4", "nav 4").icon(&icons::USER),
    ];
    let d_responsive = Layout::new()
        .key("lay-doc-resp")
        .grow(false)
        .has_sider(true)
        .child(
            Sider::new("lay-resp-sider")
                .width(200.0)
                .collapsed_width(0.0)
                .breakpoint(Breakpoint::Lg)
                .child(
                    Menu::new("lay-resp-menu", resp_items)
                        .mode(MenuMode::Inline)
                        .menu_theme(MenuTheme::Dark)
                        .selected("4")
                        .build(cx),
                )
                .build(cx),
        )
        .child(
            Layout::new()
                .child(Header::new().px(0.0).bg(theme.color_bg_container).build(cx))
                .child(
                    Content::new()
                        .margin([24.0, 16.0, 0.0, 16.0])
                        .child(card_body("content", 360.0, 24.0))
                        .build(cx),
                )
                .child(Footer::new().centered(true).child(footer_copy()).build(cx))
                .build(cx),
        )
        .build(cx);

    // 9. 固定头部 (demo/fixed.tsx)
    let d_fixed = Layout::new()
        .key("lay-doc-fixed")
        .grow(false)
        .child(
            Header::new()
                .sticky(true)
                .child(
                    Menu::new("lay-fixed-menu", top_nav_items(3))
                        .mode(MenuMode::Horizontal)
                        .menu_theme(MenuTheme::Dark)
                        .bar_height(header_h)
                        .selected("2")
                        .build(cx)
                        .grow(1.0)
                        .min_w(0.0),
                )
                .build(cx),
        )
        .child(
            Content::new()
                .px(48.0)
                .child(breadcrumb_home_list_app(cx))
                .child(card_body("Content", 380.0, 24.0))
                .build(cx),
        )
        .child(Footer::new().centered(true).child(footer_copy()).build(cx))
        .build(cx);

    // 10. 固定侧边栏 (demo/fixed-sider.tsx)
    let fs_icons = [
        &icons::USER,
        &icons::VIDEO_CAMERA,
        &icons::UPLOAD,
        &icons::BAR_CHART,
        &icons::CLOUD,
        &icons::APPSTORE,
        &icons::TEAM,
        &icons::SHOP,
    ];
    let fs_items: Vec<MenuItem> = fs_icons
        .into_iter()
        .enumerate()
        .map(|(i, icon)| MenuItem::new(format!("{}", i + 1), format!("nav {}", i + 1)).icon(icon))
        .collect();
    let long_body: String = (0..100)
        .map(|i| if i % 20 == 0 && i > 0 { "more" } else { "..." })
        .collect::<Vec<_>>()
        .join("\n");
    let d_fixed_sider = Layout::new()
        .key("lay-doc-fixed-sider")
        .grow(false)
        .has_sider(true)
        .child(
            Sider::new("lay-fs-sider")
                .width(200.0)
                .h(360.0)
                .self_start(true)
                .sticky(true)
                .child(
                    ScrollArea::new("lay-fs-sider-scroll")
                        .w_full()
                        .h(360.0)
                        .scrollbar(ScrollBarVisibility::Optional)
                        .child(
                            Menu::new("lay-fs-menu", fs_items)
                                .mode(MenuMode::Inline)
                                .menu_theme(MenuTheme::Dark)
                                .selected("4")
                                .build(cx),
                        )
                        .build(cx),
                )
                .build(cx),
        )
        .child(
            Layout::new()
                .child(Header::new().px(0.0).bg(theme.color_bg_container).build(cx))
                .child(
                    Content::new()
                        .margin([24.0, 16.0, 0.0, 16.0])
                        .child(
                            col()
                                .w_full()
                                .padding(24.0)
                                .items_center()
                                .radius(theme.border_radius_lg)
                                .fill(theme.color_bg_container)
                                .child(
                                    text("long content")
                                        .font(theme.font_base())
                                        .color(theme.color_text)
                                        .mb(14.0),
                                )
                                .child(
                                    text(long_body)
                                        .font(theme.font_base())
                                        .color(theme.color_text)
                                        .align(Align::Center),
                                ),
                        )
                        .build(cx),
                )
                .child(Footer::new().centered(true).child(footer_copy()).build(cx))
                .build(cx),
        )
        .build(cx);

    let demos = vec![
        CodeBoxSpec::new(
            "layout-basic",
            "基本结构",
            "典型的页面布局。",
            "Layout::new().child(Header::new().build(cx)).child(Content::new().build(cx)).child(Footer::new().build(cx)).build(cx)",
            d_basic,
        ),
        CodeBoxSpec::new(
            "layout-top",
            "上中下布局",
            "最基本的『上-中-下』布局。",
            "Layout::new().child(Header::new().child(menu).build(cx)).child(Content::new().px(48.0).child(card).build(cx)).child(Footer::new().centered(true).build(cx)).build(cx)",
            d_top,
        )
        .compact(true)
        .grey_stage(true),
        CodeBoxSpec::new(
            "layout-top-side",
            "顶部-侧边布局",
            "拥有顶部导航及侧边栏的页面，多用于展示类网站。",
            "Layout::new().child(header).child(Layout::new().has_sider(true).child(sider).child(content).build(cx)).child(footer).build(cx)",
            d_top_side,
        )
        .compact(true)
        .grey_stage(true),
        CodeBoxSpec::new(
            "layout-top-side-2",
            "顶部-侧边布局-通栏",
            "同样拥有顶部导航及侧边栏，区别是两边未留边距，多用于应用型的网站。",
            "Layout::new().child(header).child(Layout::new().has_sider(true).child(sider).child(inner_layout).build(cx)).build(cx)",
            d_top_side_2,
        )
        .compact(true)
        .grey_stage(true),
        CodeBoxSpec::new(
            "layout-side",
            "侧边布局",
            "侧边两列式布局。页面横向空间有限时，侧边导航可收起。",
            "Sider::new(\"k\").collapsible(true).collapsed(c).on_collapse(...).build(cx)",
            d_side,
        )
        .iframe(360.0),
        CodeBoxSpec::new(
            "layout-custom-trigger",
            "自定义触发器",
            "要使用自定义触发器，可以设置 hide_trigger(true) 来隐藏默认设定。",
            "Sider::new(\"k\").collapsible(true).hide_trigger(true).collapsed(c).build(cx)",
            d_custom_trigger,
        )
        .compact(true)
        .grey_stage(true),
        CodeBoxSpec::new(
            "layout-collapsible-overlay",
            "折叠覆盖布局",
            "使用 overlay(true) 与 collapsed_width(0.0)，展开时不挤压右侧主内容区。",
            "Sider::new(\"k\").overlay(true).collapsed_width(0.0).collapsible(true).build(cx)",
            d_overlay,
        )
        .compact(true)
        .grey_stage(true),
        CodeBoxSpec::new(
            "layout-responsive",
            "响应式布局",
            "Layout.Sider 支持响应式布局，通过 breakpoint 在指定断点自动收起与展开。",
            "Sider::new(\"k\").width(200.0).collapsed_width(0.0).breakpoint(Breakpoint::Lg).build(cx)",
            d_responsive,
        )
        .compact(true)
        .grey_stage(true),
        CodeBoxSpec::new(
            "layout-fixed",
            "固定头部",
            "一般用于固定顶部导航，方便页面切换。",
            "Header::new().sticky(true).build(cx)",
            d_fixed,
        )
        .iframe(360.0),
        CodeBoxSpec::new(
            "layout-fixed-sider",
            "固定侧边栏",
            "当内容较长时，使用固定侧边栏可以提供更好的体验。",
            "Sider::new(\"k\").h(360.0).self_start(true).sticky(true).build(cx)",
            d_fixed_sider,
        )
        .iframe(360.0),
    ];

    let apis = vec![
        ApiRow::new("Layout::has_sider / sider", "子元素是否包含 Sider（决定水平或垂直流）", "bool", "false"),
        ApiRow::new("Layout::padding / min_h / radius / clipped", "容器内边距、最小高度、圆角与溢出裁剪", "f32 / bool", "-"),
        ApiRow::new("Header::height / bg / fg / px / centered / sticky", "顶部导航高度、配色、内边距、居中与吸顶", "f32 / Color / bool", "64 / #001529 / 50"),
        ApiRow::new("Sider::width / width_frac / collapsed_width", "侧边栏展开宽度、百分比宽度与收起宽度", "f32", "200.0 / - / 80.0"),
        ApiRow::new("Sider::collapsible / collapsed / default_collapsed", "是否可收起及受控/默认折叠状态", "bool", "false"),
        ApiRow::new("Sider::hide_trigger / custom_trigger", "隐藏默认触发器或自定义触发元素", "bool / El", "false / -"),
        ApiRow::new("Sider::overlay / reverse_arrow", "悬浮覆盖模式与翻转箭头/右侧停靠", "bool", "false"),
        ApiRow::new("Sider::breakpoint / on_breakpoint", "响应式自动折叠/展开断点及回调", "Option<Breakpoint>", "None"),
        ApiRow::new("Sider::sider_theme / bordered / sticky", "深浅色主题、可选分割线与吸顶", "SiderTheme / bool", "Dark / false"),
        ApiRow::new("Sider::on_collapse / on_collapse_with", "折叠状态变更回调（含 SiderCollapseType）", "Fn", "-"),
        ApiRow::new("Content::padding / margin / min_h / scrollable", "主内容区间距、最小高度与内置滚动容器", "f32 / bool", "0.0 / false"),
        ApiRow::new("Footer::bg / fg / px / py / centered", "页脚背景、文字色、内边距与水平居中", "Color / f32 / bool", "footerBg / 50 / 24"),
        ApiRow::new("LayoutPart", "Root / Header / Sider / SiderBody / Content / Footer / Trigger", "PartModifiers<LayoutPart>", "Default"),
    ];

    let tokens = vec![
        TokenRow::new("layout_body_bg", "主体部分背景色", "Color", "colorBgLayout"),
        TokenRow::new("layout_header_bg", "顶部背景色", "Color", "#001529"),
        TokenRow::new("layout_header_height", "顶部高度", "f32", "64.0"),
        TokenRow::new("layout_header_padding_inline", "顶部水平内边距", "f32", "50.0"),
        TokenRow::new("layout_header_color", "顶部文字颜色", "Color", "colorText"),
        TokenRow::new("layout_footer_bg", "页脚背景色", "Color", "colorBgLayout"),
        TokenRow::new("layout_footer_padding_block", "页脚垂直内边距", "f32", "24.0"),
        TokenRow::new("layout_footer_padding_inline", "页脚水平内边距", "f32", "50.0"),
        TokenRow::new("layout_sider_bg", "深色侧边栏背景色", "Color", "#001529"),
        TokenRow::new("layout_trigger_height", "侧边栏开关高度", "f32", "48.0"),
        TokenRow::new("layout_trigger_bg", "侧边栏开关背景色", "Color", "#002140"),
        TokenRow::new("layout_trigger_color", "侧边栏开关颜色", "Color", "#FFFFFF"),
        TokenRow::new("layout_zero_trigger_width", "collapse 为 0 时开关宽度", "f32", "40.0"),
        TokenRow::new("layout_zero_trigger_height", "collapse 为 0 时开关高度", "f32", "40.0"),
        TokenRow::new("layout_light_sider_bg", "亮色主题侧边栏背景色", "Color", "colorBgContainer"),
        TokenRow::new("layout_light_trigger_bg", "亮色主题侧边栏开关背景色", "Color", "colorBgContainer"),
        TokenRow::new("layout_light_trigger_color", "亮色主题侧边栏开关颜色", "Color", "colorText"),
    ];

    render_doc_page(meta, s, cx, false, demos, apis, tokens)
}
