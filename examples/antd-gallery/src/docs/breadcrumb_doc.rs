//! Dedicated 1:1 Official Ant Design v6 documentation for `Breadcrumb`.

use antd_rune::icons;
use antd_rune::prelude::*;
use rune::El;

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::docs::{mutate_doc, read_doc};
use crate::state::GalleryState;

#[derive(Clone)]
struct BreadcrumbExtraState {
    bc_param_id: String,
}

impl Default for BreadcrumbExtraState {
    fn default() -> Self {
        Self { bc_param_id: "1".into() }
    }
}

pub fn render(
    meta: &ComponentMeta,
    s: &GalleryState,
    cx: &UiCtx,
) -> El {
    // 1. Basic (demo/basic.tsx)
    let d_basic = Breadcrumb::new()
        .key("bc-doc-basic")
        .item(BreadcrumbItem::new("Home"))
        .item(BreadcrumbItem::new("Application Center").on_press(|st: &mut GalleryState| st.feedback.message.info("导航至 Application Center")))
        .item(BreadcrumbItem::new("Application List").on_press(|st: &mut GalleryState| st.feedback.message.info("导航至 Application List")))
        .item(BreadcrumbItem::new("An Application"))
        .build(cx);

    // 2. With Icon (demo/withIcon.tsx)
    let d_icon = Breadcrumb::new()
        .key("bc-doc-icon")
        .item(BreadcrumbItem::new("").icon(&icons::HOME).on_press(|st: &mut GalleryState| st.feedback.message.info("返回首页")))
        .item(BreadcrumbItem::new("Application List").icon(&icons::USER).on_press(|st: &mut GalleryState| st.feedback.message.info("打开 Application List")))
        .item(BreadcrumbItem::new("Dashboard").icon(&icons::LINE_CHART).on_press(|st: &mut GalleryState| st.feedback.message.info("打开 Dashboard")))
        .item(BreadcrumbItem::new("Application"))
        .build(cx);

    // 3. Custom global separator (demo/separator.tsx)
    let d_sep = Breadcrumb::new()
        .key("bc-doc-sep")
        .separator(">")
        .item(BreadcrumbItem::new("Home"))
        .item(BreadcrumbItem::new("Application Center").on_press(|st: &mut GalleryState| st.feedback.message.info("Application Center")))
        .item(BreadcrumbItem::new("Application List").on_press(|st: &mut GalleryState| st.feedback.message.info("Application List")))
        .item(BreadcrumbItem::new("An Application"))
        .build(cx);

    // 4. With Dropdown overlay menu (demo/overlay.tsx)
    let d_overlay = Breadcrumb::new()
        .key("bc-doc-overlay")
        .item(BreadcrumbItem::new("Ant Design"))
        .item(BreadcrumbItem::new("Component").on_press(|st: &mut GalleryState| st.open_doc("overview")))
        .item(
            BreadcrumbItem::new("General")
                .key("bc-doc-overlay-dd")
                .menu(vec![
                    DropdownItem::new("general", "General"),
                    DropdownItem::new("layout", "Layout"),
                    DropdownItem::new("navigation", "Navigation"),
                ])
                .on_menu_select(|st: &mut GalleryState, k, _| {
                    st.feedback.message.info(format!("面包屑下拉选择: {k}"));
                }),
        )
        .item(BreadcrumbItem::new("Button"))
        .build(cx);

    // 5. Independent per-item separator (demo/separator-component.tsx)
    let d_sep_ind = Breadcrumb::new()
        .key("bc-doc-sep-ind")
        .item(BreadcrumbItem::new("Location").separator(":"))
        .item(BreadcrumbItem::new("Application Center").separator("/").on_press(|st: &mut GalleryState| st.feedback.message.info("Application Center")))
        .item(BreadcrumbItem::new("Application List").separator("/").on_press(|st: &mut GalleryState| st.feedback.message.info("Application List")))
        .item(BreadcrumbItem::new("An Application"))
        .build(cx);

    // 6. Routing parameters (demo/withParams.tsx)
    let bc_extra: BreadcrumbExtraState = read_doc(cx, "extra");
    let pid = bc_extra.bc_param_id;
    let d_params = Breadcrumb::new()
        .key("bc-doc-params")
        .param("id", pid)
        .item(BreadcrumbItem::new("Users"))
        .item(
            BreadcrumbItem::new(":id")
                .href("/users/:id")
                .on_press(|st: &mut GalleryState| {
                    mutate_doc::<BreadcrumbExtraState>(st, "breadcrumb", "extra", |e| {
                        e.bc_param_id = match e.bc_param_id.as_str() {
                            "1" => "42".into(),
                            "42" => "me".into(),
                            _ => "1".into(),
                        };
                    });
                }),
        )
        .build(cx);

    // 7. Nested route definitions & dropdown menu (`demo/debug-routes.tsx`)
    let d_routes = Breadcrumb::new()
        .key("bc-doc-routes")
        .params([("org", "antd-rune"), ("repo", "core")])
        .item(BreadcrumbItem::new("").icon(&icons::HOME).on_press(|st: &mut GalleryState| st.feedback.message.info("Root")))
        .item(
            BreadcrumbItem::new(":org")
                .href("/:org")
                .menu(vec![
                    DropdownItem::new("antd-rune", "antd-rune"),
                    DropdownItem::new("rune-ui", "rune-ui"),
                ])
                .on_menu_select(|st: &mut GalleryState, k, _| st.feedback.message.info(format!("切换组织: {k}"))),
        )
        .item(BreadcrumbItem::new(":repo").href("/:org/:repo").separator("›"))
        .item(BreadcrumbItem::new("Debug Route"))
        .build(cx);

    render_doc_page(
        meta,
        s,
        cx,
        true,
        vec![
            CodeBoxSpec::new("bc-basic", "基本用法与悬停胶囊态", "可点击的上级节点悬停时呈现圆角背景胶囊并加深文字至一级色，末级自动标识当前页。", "Breadcrumb::new().item(BreadcrumbItem::new(\"Home\").on_press(...)).item(BreadcrumbItem::new(\"An Application\")).build(cx)", d_basic),
            CodeBoxSpec::new("bc-icon", "带有图标的", "图标放在文字前面，图标与文字基线精确居中对齐。", "Breadcrumb::new().item(BreadcrumbItem::new(\"\").icon(&icons::HOME)).build(cx)", d_icon),
            CodeBoxSpec::new("bc-sep", "自定义分隔符", "使用 .separator(\">\") 统一替换默认 `/` 分隔符（支持 Slot）。", "Breadcrumb::new().separator(\">\").item(...).build(cx)", d_sep),
            CodeBoxSpec::new("bc-overlay", "带下拉菜单的面包屑", "路径节点支持 .menu(items) 挂载下拉菜单，点击 Component 弹出同级目录选择浮层。", "Breadcrumb::new().item(BreadcrumbItem::new(\"Component\").menu(items)).build(cx)", d_overlay),
            CodeBoxSpec::new("bc-sep-ind", "独立的分隔符", "每个 BreadcrumbItem 可通过 .separator(\":\") 自定义各自后随分隔符。", "Breadcrumb::new().item(BreadcrumbItem::new(\"Location\").separator(\":\")).build(cx)", d_sep_ind),
            CodeBoxSpec::new("bc-with-params", "带路由参数的面包屑 (withParams)", "对照官方 withParams.tsx：通过 .param(\"id\", ...) / .params(...) 自动替换标题与 href 中的 `:param` 占位符。", "Breadcrumb::new().param(\"id\", \"1\").item(BreadcrumbItem::new(\":id\").href(\"/users/:id\")).build(cx)", d_params),
            CodeBoxSpec::new("bc-debug-routes", "路由菜单与复合定制 (debug-routes)", "组合参数替换、下拉菜单切换、前置图标、自定义分隔符与 PartModifiers<BreadcrumbPart>。", "Breadcrumb::new().params([(\"org\", \"antd-rune\")]).item(BreadcrumbItem::new(\":org\").menu(items)).build(cx)", d_routes),
        ],
        vec![
            ApiRow::new("separator / BreadcrumbItem::separator", "全局与单个节点的分隔符（支持 Slot）", "impl Into<Slot>", "\"/\""),
            ApiRow::new("params / param", "路由模板 `:key` 参数替换映射表", "HashMap<String, String>", "{}"),
            ApiRow::new("parts", "语义化结构样式覆盖", "PartModifiers<BreadcrumbPart>", "Default"),
            ApiRow::new("BreadcrumbItem::title / icon / href", "路径节点标题 Slot、前置图标与路由元信息", "Slot / IconSource / Option<String>", "-"),
            ApiRow::new("BreadcrumbItem::menu / on_menu_select", "附带下拉菜单项与选中回调", "Vec<DropdownItem>", "[]"),
            ApiRow::new("BreadcrumbItem::on_press", "可点击上级路径点击回调", "Fn(&mut S)", "-"),
        ],
        vec![
            TokenRow::new("color_text_tertiary", "上级路径与分隔符颜色 (itemColor)", "Color", "rgba(0,0,0,0.45)"),
            TokenRow::new("color_text", "末级与悬停链接文字颜色 (lastItemColor)", "Color", "rgba(0,0,0,0.88)"),
            TokenRow::new("color_bg_text_hover", "链接项悬停胶囊背景色", "Color", "rgba(0,0,0,0.06)"),
        ],
    )
}
