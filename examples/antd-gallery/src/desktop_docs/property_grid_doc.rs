//! Interactive Desktop Showcase for `PropertyGrid` (`desktop-property-grid`).

use antd_rune::desktop::{
    PropertyAlign, PropertyEnumOption, PropertyGrid, PropertyItem, PropertyValue,
};
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use rune::{Color, El, col, el, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::state::GalleryState;

fn build_inspector_items(
    pg_values: &std::collections::HashMap<String, PropertyValue>,
    is_zh: bool,
) -> Vec<PropertyItem> {
    let val = |k: &str| pg_values.get(k).cloned();
    vec![
        PropertyItem::text(
            "app.title",
            if is_zh { "工作区名称" } else { "Workspace Title" },
            val("app.title").and_then(|v| v.as_text().map(str::to_owned)).unwrap_or_default(),
        )
        .category(if is_zh { "外观与布局" } else { "Appearance" })
        .description(if is_zh {
            "窗体标题栏与欢迎页顶部展示的应用名称。"
        } else {
            "Primary application title rendered in the custom window chrome."
        }),
        PropertyItem::bool(
            "app.snap_grid",
            if is_zh { "像素网格对齐" } else { "Snap to Grid" },
            val("app.snap_grid").and_then(|v| v.as_bool()).unwrap_or(true),
        )
        .category(if is_zh { "外观与布局" } else { "Appearance" })
        .description(if is_zh {
            "拖拽分割线、锚点与画布控件时启用 1px 吸附对齐。"
        } else {
            "Snaps draggable panels and handles to deterministic pixel boundaries."
        }),
        PropertyItem::enum_select(
            "app.density",
            if is_zh { "界面密度" } else { "Density Profile" },
            val("app.density").and_then(|v| v.as_text().map(str::to_owned)).unwrap_or_else(|| "ide_dense".into()),
            vec![
                PropertyEnumOption::new("standard", if is_zh { "标准 (32px)" } else { "Standard (32px)" }),
                PropertyEnumOption::new("compact", if is_zh { "紧凑 (28px)" } else { "Compact (28px)" }),
                PropertyEnumOption::new("ide_dense", "IdeDense (24px)"),
            ],
        )
        .category(if is_zh { "外观与布局" } else { "Appearance" })
        .description(if is_zh {
            "切换高密度桌面工作台与标准控件尺寸预设。"
        } else {
            "Selects Ant Design Rune desktop density scaling profile."
        }),
        PropertyItem::number(
            "app.gap",
            if is_zh { "面板间距 (px)" } else { "Panel Gap (px)" },
            val("app.gap").and_then(|v| v.as_number()).unwrap_or(12.0),
        )
        .number_range(0.0, 48.0, 2.0)
        .category(if is_zh { "外观与布局" } else { "Appearance" })
        .description(if is_zh {
            "控制分割视图卡片与分组之间的默认逻辑像素间距。"
        } else {
            "Spacing in logical points between inspector groups and containers."
        }),
        PropertyItem::color(
            "theme.accent",
            if is_zh { "品牌主色" } else { "Accent Color" },
            val("theme.accent").and_then(|v| v.as_color()).unwrap_or(Color::srgb(0x1677FF)),
        )
        .category(if is_zh { "视觉与对齐" } else { "Theme & Alignment" })
        .description(if is_zh {
            "打开十六进制色板弹窗挑选品牌种子色，即时派生高亮/悬浮/边框色阶。"
        } else {
            "Opens the palette popover to pick seed primary color tokens."
        }),
        PropertyItem::align(
            "layout.align",
            if is_zh { "主轴对齐" } else { "Content Align" },
            val("layout.align").and_then(|v| v.as_align()).unwrap_or(PropertyAlign::Center),
        )
        .category(if is_zh { "视觉与对齐" } else { "Theme & Alignment" })
        .description(if is_zh {
            "四向分段对齐切换器（Start / Center / End / Stretch）。"
        } else {
            "Segmented 4-way alignment picker (Start / Center / End / Stretch)."
        }),
        PropertyItem::path(
            "export.target",
            if is_zh { "导出路径" } else { "Export Path" },
            val("export.target")
                .and_then(|v| v.as_path().cloned())
                .unwrap_or_else(|| std::path::PathBuf::from("build/release/bundle.exe")),
        )
        .category(if is_zh { "构建与调度" } else { "Build & Schedule" })
        .description(if is_zh {
            "通过纯 Rust DesktopHost 拾取本地文件或文件夹目标路径。"
        } else {
            "Invokes DesktopHost file dialog or edits target artifact path directly."
        }),
        PropertyItem::date_time(
            "schedule.window",
            if is_zh { "发布时间窗" } else { "Deploy Window" },
            val("schedule.window").and_then(|v| v.as_text().map(str::to_owned)).unwrap_or_default(),
        )
        .category(if is_zh { "构建与调度" } else { "Build & Schedule" })
        .description(if is_zh {
            "支持格式校验与快速等宽时间输入编辑器。"
        } else {
            "Tabular date-time editor for scheduled maintenance windows."
        }),
        PropertyItem::read_only_text(
            "runtime.backend",
            if is_zh { "GPU 渲染后端" } else { "GPU Backend" },
            "DirectX 12 · 0-FPS Idle",
        )
        .category(if is_zh { "构建与调度" } else { "Build & Schedule" }),
    ]
}

pub fn doc_property_grid(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let ds = &s.desktop;

    let grid = PropertyGrid::new("dpg-main-grid", build_inspector_items(&ds.pg_values, is_zh))
        .label_width(ds.pg_label_width)
        .active_key(ds.pg_active_key.clone())
        .on_change::<GalleryState>(|st, key, val, _| {
            st.desktop.pg_values.insert(key.to_owned(), val.clone());
        })
        .on_active_change::<GalleryState>(|st, key, _| {
            if let Some(k) = key {
                st.desktop.pg_active_key = k.to_owned();
            }
        })
        .on_label_width_change::<GalleryState>(|st, w, _| {
            st.desktop.pg_label_width = w;
        })
        .build(cx);

    let d_inspector = col()
        .w_full()
        .min_w(0.0)
        .gap(10.0)
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(8.0)
                .items_center()
                .child(Tag::new(format!("{}: {}", if is_zh { "选中项" } else { "Active" }, ds.pg_active_key)).color(TagColor::Processing).build(cx))
                .child(
                    text(format!("{} {:.0}px", if is_zh { "标题列宽" } else { "Label width" }, ds.pg_label_width))
                        .font(theme.font_tabular(theme.font_size_sm))
                        .color(theme.color_text_secondary),
                ),
        )
        .child(grid);

    // 2. IdeDense (24px) & Custom Slot Editor Demo (`dpg-density-custom`)
    let dense_theme = AntTheme::from_config(&ThemeConfig {
        algorithms: if theme.dark { vec![ThemeAlgorithm::Dark] } else { Vec::new() },
        density: Some(DensityProfile::IdeDense),
        ..ThemeConfig::default()
    })
    .with_viewport(theme.viewport_width);
    let dense_cx = cx.with_theme(dense_theme).with_scope("dpg-dense");
    let custom_items = vec![
        PropertyItem::text(
            "dense.shader",
            if is_zh { "着色器预设" } else { "Shader Preset" },
            "pbr-metallic-v6",
        )
        .category("IdeDense (24px)")
        .custom_editor(Slot::render(move |scx| {
            let th = scx.theme();
            row()
                .gap(6.0)
                .items_center()
                .child(Tag::new("WGSL 4x RGSS").color(TagColor::Success).build(scx))
                .child(
                    text(if is_zh { "零锯齿" } else { "Crisp AA" })
                        .font(th.font_sm())
                        .color(th.color_text_secondary),
                )
        }))
        .description(if is_zh {
            "通过 .custom_editor(Slot) 在属性行内嵌任意 Ant Design 组件与 Tag。"
        } else {
            "Embeds arbitrary Rune / Ant Design widgets inline via .custom_editor(Slot)."
        }),
        PropertyItem::number("dense.fps", if is_zh { "空闲唤醒" } else { "Idle FPS" }, 0.0)
            .number_range(0.0, 240.0, 1.0)
            .category("IdeDense (24px)")
            .read_only(true)
            .description(if is_zh {
                "静态静止帧保持 0-FPS 零重绘休眠，仅在指针或状态事件唤醒时渲染。"
            } else {
                "Maintains 0-FPS idle sleep on static frames, waking only on input or state transitions."
            }),
    ];
    let d_dense = col()
        .w_full()
        .min_w(0.0)
        .gap(8.0)
        .child(
            el().key("dpg-dense-card").child(
                PropertyGrid::new("dpg-dense-grid", custom_items)
                    .max_height(Some(260.0))
                    .build(&dense_cx),
            ),
        );

    let demos = vec![
        CodeBoxSpec::new(
            "dpg-inspector",
            if is_zh { "全类型桌面属性检查器" } else { "Typed Desktop Property Inspector" },
            if is_zh {
                "支持分类折叠、实时搜索过滤、1:1 列宽拖拽（Escape 回滚）、内置布尔/数值/枚举/色彩/对齐/路径/日期时间编辑器及底部属性说明栏。"
            } else {
                "Includes collapsible categories, live search filtering, 1:1 label-column resize with Escape rollback, built-in typed editors, and bottom description bar."
            },
            r#"PropertyGrid::new("inspector", items)
    .label_width(label_w)
    .on_change::<AppState>(|s, key, val, _| s.update(key, val))
    .on_label_width_change::<AppState>(|s, w, _| s.label_w = w)
    .build(cx)"#,
            d_inspector,
        ),
        CodeBoxSpec::new(
            "dpg-density-custom",
            if is_zh { "IdeDense (24px) 紧凑检查器与自定义槽位" } else { "IdeDense (24px) & Custom Slot Editor" },
            if is_zh {
                "搭配 IdeDense 密度档位自动收紧行高，并支持为任意属性注入 custom_editor(Slot) 行内定制控件。"
            } else {
                "Pairs automatically with IdeDense (24px) density scaling and custom inline Slot editors."
            },
            r#"let dense_cx = cx.with_theme(theme.with_density(DensityProfile::IdeDense));
PropertyGrid::new("dense", vec![
    PropertyItem::text("shader", "Shader", "wgsl")
        .custom_editor(Slot::render(|scx| Tag::new("WGSL").build(scx))),
]).build(&dense_cx)"#,
            d_dense,
        ),
    ];

    let api_rows = vec![
        ApiRow::new("items", if is_zh { "声明式属性条目列表" } else { "Property item schema list" }, "Vec<PropertyItem>", "-"),
        ApiRow::new("label_width", if is_zh { "受控属性名列宽" } else { "Controlled label column width" }, "f32", "140.0"),
        ApiRow::new("show_search", if is_zh { "是否显示顶部搜索栏" } else { "Show search filter bar" }, "bool", "true"),
        ApiRow::new("show_description", if is_zh { "是否显示底部说明栏" } else { "Show description footer" }, "bool", "true"),
        ApiRow::new("on_change::<S>", if is_zh { "属性值变更回调" } else { "Property value change callback" }, "Fn(&mut S, &str, &PropertyValue, &mut Tx)", "-"),
    ];
    let token_rows = vec![
        TokenRow::new("control_height", if is_zh { "随 DensityProfile (32/28/24px) 自适应" } else { "Scales row height via DensityProfile" }, "f32", "32/24"),
        TokenRow::new("color_bg_container", if is_zh { "属性行编辑区背景" } else { "Editor surface background" }, "Color", "colorBgContainer"),
    ];

    render_doc_page(meta, s, cx, false, demos, api_rows, token_rows)
}
