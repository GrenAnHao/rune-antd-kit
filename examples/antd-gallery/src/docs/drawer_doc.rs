//! Dedicated 1:1 Official Ant Design v6 documentation for `Drawer`.

use antd_rune::prelude::*;
use rune::{El, TextEdit, col, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::docs::{mutate_doc, read_doc};
use crate::state::GalleryState;

const SLOT_SLUG: &str = "drawer";

#[derive(Clone)]
struct DrawerDocState {
    drw_size_open: bool,
    drw_size_key: String,
    drw_load_open: bool,
    drw_load_busy: bool,
    drw_mask_mode: Option<&'static str>,
    drw_end_close_open: bool,
    drw_basic_open: bool,
    drw_resize_open: bool,
    drw_resize_px: f32,
    drw_resize_place: DrawerPlacement,
    drw_cur_open: bool,
    drw_form_open: bool,
    drw_parent_open: bool,
    drw_child_open: bool,
    form_name: TextEdit,
    form_url: TextEdit,
}

impl Default for DrawerDocState {
    fn default() -> Self {
        Self {
            drw_size_open: false,
            drw_size_key: "default".into(),
            drw_load_open: false,
            drw_load_busy: true,
            drw_mask_mode: None,
            drw_end_close_open: false,
            drw_basic_open: false,
            drw_resize_open: false,
            drw_resize_px: 256.0,
            drw_resize_place: DrawerPlacement::default(),
            drw_cur_open: false,
            drw_form_open: false,
            drw_parent_open: false,
            drw_child_open: false,
            form_name: TextEdit::default(),
            form_url: TextEdit::default(),
        }
    }
}

fn read_demo(cx: &UiCtx) -> DrawerDocState {
    read_doc(cx, "state")
}

fn mutate_demo(st: &mut GalleryState, f: impl FnOnce(&mut DrawerDocState)) {
    mutate_doc::<DrawerDocState>(st, SLOT_SLUG, "state", f);
}

pub fn render(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let is_zh = antd_rune::locale::is_zh_cn_tag(cx.locale().lang_tag());
    let d = read_demo(cx);
    let (size_open, size_key, load_open, load_busy, mask_mode, end_close_open) = (
        d.drw_size_open,
        d.drw_size_key,
        d.drw_load_open,
        d.drw_load_busy,
        d.drw_mask_mode,
        d.drw_end_close_open,
    );
    let sel = theme.primary.base.alpha(0.22);

    let place_key = match s.drawer_placement {
        DrawerPlacement::Right => "Right",
        DrawerPlacement::Left => "Left",
        DrawerPlacement::Top => "Top",
        DrawerPlacement::Bottom => "Bottom",
    };
    let d1 = row()
        .flex_wrap()
        .gap(12.0)
        .center_y()
        .child(
            RadioGroup::new(
                "drw-place-rg",
                vec![
                    ChoiceOption::new("Right", "right"),
                    ChoiceOption::new("Left", "left"),
                    ChoiceOption::new("Top", "top"),
                    ChoiceOption::new("Bottom", "bottom"),
                ],
                place_key,
            )
            .option_type(RadioOptionType::Button)
            .on_change(|st: &mut GalleryState, v, _| {
                st.drawer_placement = match v {
                    "Left" => DrawerPlacement::Left,
                    "Top" => DrawerPlacement::Top,
                    "Bottom" => DrawerPlacement::Bottom,
                    _ => DrawerPlacement::Right,
                };
            })
            .build(cx),
        )
        .child(
            Button::new(if is_zh { "打开抽屉" } else { "Open Drawer" })
                .key("drw-doc-open")
                .primary()
                .on_press(|st: &mut GalleryState| st.drawer_open = true)
                .build(cx),
        );

    let d2 = col()
        .gap(12.0)
        .child(
            RadioGroup::new(
                "drw-size-rg",
                vec![
                    ChoiceOption::new("default", if is_zh { "默认" } else { "Default" }),
                    ChoiceOption::new("large", if is_zh { "大号" } else { "Large" }),
                    ChoiceOption::new("500", "500px"),
                    ChoiceOption::new("256", "256px"),
                ],
                size_key.clone(),
            )
            .option_type(RadioOptionType::Button)
            .size(ComponentSize::Small)
            .on_change(|st: &mut GalleryState, v, _| mutate_demo(st, |d| d.drw_size_key = v.to_owned()))
            .build(cx),
        )
        .child(
            row()
                .flex_wrap()
                .gap(10.0)
                .center_y()
                .child(
                    Button::new(if is_zh { "打开预设尺寸抽屉" } else { "Open Preset Size Drawer" })
                        .key("drw-size-open-btn")
                        .primary()
                        .on_press(|st: &mut GalleryState| mutate_demo(st, |d| d.drw_size_open = true))
                        .build(cx),
                )
                .child(
                    text(match size_key.as_str() {
                        "large" => if is_zh { "预设：Large (736px)" } else { "Preset: Large (736px)" },
                        "500" => if is_zh { "自定义：500px" } else { "Custom: 500px" },
                        "256" => if is_zh { "自定义：256px" } else { "Custom: 256px" },
                        _ => if is_zh { "预设：Default (378px)" } else { "Preset: Default (378px)" },
                    })
                    .font(theme.font_sm())
                    .color(theme.color_text_secondary),
                ),
        );

    let d3 = row()
        .flex_wrap()
        .gap(10.0)
        .child(Button::new(if is_zh { "默认遮罩" } else { "Dimmed Mask" }).key("drw-mask-dim").on_press(|st: &mut GalleryState| mutate_demo(st, |d| d.drw_mask_mode = Some("dim"))).build(cx))
        .child(Button::new(if is_zh { "无遮罩" } else { "No Mask" }).key("drw-mask-none").on_press(|st: &mut GalleryState| mutate_demo(st, |d| d.drw_mask_mode = Some("none"))).build(cx))
        .child(Button::new("maskClosable = false").key("drw-mask-locked").on_press(|st: &mut GalleryState| mutate_demo(st, |d| d.drw_mask_mode = Some("locked"))).build(cx))
        .child(Button::new(if is_zh { "关闭按钮置右" } else { "Close Button at End" }).key("drw-close-end-btn").on_press(|st: &mut GalleryState| mutate_demo(st, |d| d.drw_end_close_open = true)).build(cx));

    let d4 = row()
        .gap(10.0)
        .child(
            Button::new(if is_zh { "打开加载态抽屉" } else { "Open Loading Drawer" })
                .key("drw-load-open-btn")
                .primary()
                .on_press(|st: &mut GalleryState| mutate_demo(st, |d| { d.drw_load_open = true; d.drw_load_busy = true; }))
                .build(cx),
        );

    Drawer::new(
        "drw-doc-panel",
        s.drawer_open,
        if is_zh { "基础抽屉" } else { "Basic Drawer" },
        col()
            .gap(12.0)
            .child(
                text(if is_zh {
                    "示例内容……支持 Right / Left / Top / Bottom 四方向原生滑入过渡动画。"
                } else {
                    "Some contents... Supports native Right / Left / Top / Bottom slide transitions."
                })
                .font(theme.font_base())
                .color(theme.color_text)
                .selectable(true)
                .selection_color(sel)
                .wrap(),
            )
            .child(
                text(if is_zh {
                    "头部为 16px 24px（左侧关闭按钮 + 标题 + 右侧 extra），底部操作栏为 10px 16px，支持 Escape 与遮罩关闭。"
                } else {
                    "Header padding 16px 24px (close + title + extra), footer padding 10px 16px, with Escape and mask dismissal."
                })
                .font(theme.font_base())
                .color(theme.color_text_secondary)
                .selectable(true)
                .selection_color(sel)
                .wrap(),
            ),
    )
    .placement(s.drawer_placement)
    .focus_return("drw-doc-open")
    .extra(
        row()
            .gap(8.0)
            .child(
                Button::new(if is_zh { "取消" } else { "Cancel" })
                    .key("drw-doc-cancel")
                    .size(ComponentSize::Small)
                    .on_press(|st: &mut GalleryState| st.drawer_open = false)
                    .build(cx),
            )
            .child(
                Button::new(if is_zh { "确定" } else { "OK" })
                    .key("drw-doc-ok")
                    .primary()
                    .size(ComponentSize::Small)
                    .on_press_tx(move |st: &mut GalleryState, tx| {
                        st.drawer_open = false;
                        st.feedback.message.push_timed(
                            NoticeKind::Success,
                            if is_zh { "抽屉变更已提交" } else { "Drawer changes submitted" },
                            tx,
                        );
                    })
                    .build(cx),
            ),
    )
    .footer(row().w_full().justify_end().gap(8.0).child(text(if is_zh { "底部操作区 · 10px 16px" } else { "Footer · 10px 16px" }).font(theme.font_sm()).color(theme.color_text_tertiary)))
    .on_close(|st: &mut GalleryState, _| st.drawer_open = false)
    .build(cx);

    let preset_px = match size_key.as_str() {
        "large" => DrawerSize::Large.px(),
        "500" => 500.0,
        "256" => 256.0,
        _ => DrawerSize::Default.px(),
    };
    Drawer::new(
        "drw-size-panel",
        size_open,
        if is_zh { format!("抽屉尺寸 ({preset_px:.0}px)") } else { format!("Drawer Size ({preset_px:.0}px)") },
        text(if is_zh {
            "预设宽度支持 Default (378px)、Large (736px) 或自定义像素尺寸，窄视口下自动收缩防止溢出。"
        } else {
            "Preset widths support Default (378px), Large (736px), or custom pixel sizes, shrinking automatically on narrow viewports."
        })
        .font(theme.font_base())
        .color(theme.color_text)
        .wrap(),
    )
    .size(preset_px)
    .focus_return("drw-size-open-btn")
    .extra(
        Button::new(if is_zh { "关闭" } else { "Close" })
            .key("drw-size-close-extra")
            .size(ComponentSize::Small)
            .on_press(|st: &mut GalleryState| mutate_demo(st, |d| d.drw_size_open = false))
            .build(cx),
    )
    .on_close(|st: &mut GalleryState, _| mutate_demo(st, |d| d.drw_size_open = false))
    .build(cx);

    if let Some(mode) = mask_mode {
        let (title, show_mask, mask_cl) = match mode {
            "none" => (
                if is_zh { "无遮罩抽屉" } else { "No Mask Drawer" },
                false,
                false,
            ),
            "locked" => (
                if is_zh {
                    "maskClosable = false（点击遮罩不关闭）"
                } else {
                    "maskClosable = false"
                },
                true,
                false,
            ),
            _ => (
                if is_zh { "默认遮罩抽屉" } else { "Dimmed Mask Drawer" },
                true,
                true,
            ),
        };
        Drawer::new(
            "drw-mask-panel",
            true,
            title,
            text(if !show_mask {
                if is_zh {
                    "当前未渲染背景遮罩层，按 Escape 或点击关闭按钮退出。"
                } else {
                    "No mask backdrop rendered; press Escape or click close to dismiss."
                }
            } else if !mask_cl {
                if is_zh {
                    "mask_closable(false)：点击遮罩区域不会关闭抽屉，请点击关闭按钮或按 Escape。"
                } else {
                    "mask_closable(false): clicking the mask does not close the drawer. Use close button or Escape."
                }
            } else if is_zh {
                "默认半透明遮罩，支持点击遮罩或按 Escape 关闭。"
            } else {
                "Default dimmed mask; click the mask or press Escape to close."
            })
            .font(theme.font_base())
            .color(theme.color_text)
            .wrap(),
        )
        .mask(show_mask)
        .mask_closable(mask_cl)
        .on_close(|st: &mut GalleryState, _| mutate_demo(st, |d| d.drw_mask_mode = None))
        .build(cx);
    }

    Drawer::new(
        "drw-end-close-panel",
        end_close_open,
        if is_zh { "关闭按钮置右 (End)" } else { "Drawer Closable Placement (End)" },
        text(if is_zh {
            "关闭按钮位于标题栏最右侧（DrawerClosePlacement::End）。"
        } else {
            "Look at the top-right corner — the close button is placed at DrawerClosePlacement::End."
        })
        .font(theme.font_base())
        .color(theme.color_text)
        .wrap(),
    )
    .close_placement(DrawerClosePlacement::End)
    .focus_return("drw-close-end-btn")
    .on_close(|st: &mut GalleryState, _| mutate_demo(st, |d| d.drw_end_close_open = false))
    .build(cx);

    Drawer::new(
        "drw-load-panel",
        load_open,
        if is_zh { "加载中抽屉" } else { "Loading Drawer" },
        col()
            .gap(12.0)
            .child(
                Button::new(if is_zh { "重新加载骨架屏" } else { "Reload Skeleton" })
                    .key("drw-load-reload")
                    .primary()
                    .size(ComponentSize::Small)
                    .on_press(|st: &mut GalleryState| mutate_demo(st, |d| d.drw_load_busy = true))
                    .build(cx),
            )
            .child(
                text(if is_zh {
                    "数据已加载完成。"
                } else {
                    "Data loaded: Some contents..."
                })
                .font(theme.font_base())
                .color(theme.color_text)
                .wrap(),
            ),
    )
    .loading(load_busy)
    .extra(
        Button::new(if is_zh {
            if load_busy { "完成加载" } else { "显示骨架屏" }
        } else if load_busy {
            "Finish Loading"
        } else {
            "Show Skeleton"
        })
        .key("drw-load-toggle")
        .size(ComponentSize::Small)
        .on_press(|st: &mut GalleryState| mutate_demo(st, |d| d.drw_load_busy = !d.drw_load_busy))
        .build(cx),
    )
    .focus_return("drw-load-open-btn")
    .on_close(|st: &mut GalleryState, _| mutate_demo(st, |d| d.drw_load_open = false))
    .build(cx);

    let mut drw_demos = vec![
        CodeBoxSpec::new("drw-placement", "基础抽屉、自定义方位与 Extra/Footer", "选择四方向停靠方位并打开抽屉，支持头部 extra 操作区、底部 footer 分割线、Escape 与焦点归还。", "Drawer::new(\"drw\", s.open, \"Basic Drawer\", body)\n    .placement(DrawerPlacement::Right)\n    .extra(actions).footer(footer)\n    .on_close(|st, _| st.open = false)\n    .build(&theme, &mut layer);", d1),
        CodeBoxSpec::new("drw-size", "预设宽度 (Default / Large)", "提供 DrawerSize::Default (378px)、DrawerSize::Large (736px) 及任意自定义宽度。", "Drawer::new(\"drw\", open, \"Large Drawer\", body)\n    .preset_size(DrawerSize::Large)\n    .build(&theme, &mut layer);", d2),
        CodeBoxSpec::new("drw-mask", "遮罩控制与关闭按钮位置", "支持 mask(false) 无遮罩、mask_closable(false) 禁止点击蒙层关闭，以及 v5.28 关闭按钮置于右侧 End。", "Drawer::new(\"drw\", open, \"Title\", body)\n    .mask(true).mask_closable(false)\n    .close_placement(DrawerClosePlacement::End)\n    .build(&theme, &mut layer);", d3),
        CodeBoxSpec::new("drw-loading", "加载中状态 (Skeleton)", "Ant Design v5.18+ 内置 Skeleton 骨架屏占位，点击右上角按钮可实时切换加载完成内容。", "Drawer::new(\"drw\", open, \"Loading Drawer\", body)\n    .loading(s.loading)\n    .build(&theme, &mut layer);", d4).ribbon("5.18.0"),
    ];
    drw_demos.extend(drawer_extra_boxes(cx));

    render_doc_page(
        meta, s, cx, true,
        drw_demos,
        vec![
            ApiRow::new("placement", "抽屉滑出方向与对应滑动过渡", "DrawerPlacement (Right | Left | Top | Bottom)", "Right"),
            ApiRow::new("size / preset_size", "抽屉像素尺寸或 Default(378) / Large(736)", "f32 / DrawerSize", "378.0"),
            ApiRow::new("extra / footer", "抽屉右上角操作区 / 底部固定区", "Option<El>", "None"),
            ApiRow::new("closable / close_placement", "是否显示关闭按钮 / 左侧 Start 或右侧 End", "bool / DrawerClosePlacement", "true / Start"),
            ApiRow::new("mask / mask_closable", "是否展示半透明遮罩 / 点击遮罩是否关闭", "bool / bool", "true / true"),
            ApiRow::new("loading / keyboard", "显示内置 Skeleton 骨架屏 / 支持 Escape 关闭", "bool / bool", "false / true"),
            ApiRow::new("focus_return", "关闭后归还焦点的触发器 key", "Option<String>", "None"),
        ],
        vec![
            TokenRow::new("footerPaddingBlock", "抽屉底部区垂直内边距", "f32", "10.0"),
            TokenRow::new("footerPaddingInline", "抽屉底部区水平内边距", "f32", "16.0"),
            TokenRow::new("colorSplit", "头尾 1px 分割线颜色", "Color", "colorSplit"),
            TokenRow::new("zIndexPopup", "抽屉浮层层级", "i32", "1000"),
        ],
    )
}

// ─────────────────────────────────────────────────────────────────────────────
// 3. Message
// ─────────────────────────────────────────────────────────────────────────────

fn drawer_extra_boxes(cx: &UiCtx) -> Vec<CodeBoxSpec> {
    let theme = cx.theme();
    let is_zh = antd_rune::locale::is_zh_cn_tag(cx.locale().lang_tag());
    let st = read_demo(cx);

    let d_basic = row().child(
        Button::new(if is_zh { "打开" } else { "Open" })
            .key("drw-basic-btn")
            .primary()
            .on_press(|g: &mut GalleryState| mutate_demo(g, |d| d.drw_basic_open = true))
            .build(cx),
    );

    let d_extra_box = row()
        .w_full()
        .min_w(0.0)
        .flex_wrap()
        .gap(8.0)
        .center_y()
        .child(
            Button::new(if is_zh { "打开带操作区抽屉" } else { "Open Drawer with Extra Actions" })
                .key("drw-extra-btn")
                .on_press(|g: &mut GalleryState| g.drawer_open = true)
                .build(cx),
        )
        .child(
            text("展示头部右上角 Cancel / OK 操作按钮。")
                .shrink()
                .min_w(0.0)
                .wrap()
                .font(theme.font_sm())
                .color(theme.color_text_secondary),
        );

    Drawer::new(
        "drw-basic-panel",
        st.drw_basic_open,
        if is_zh { "基础抽屉" } else { "Basic Drawer" },
        col()
            .gap(12.0)
            .child(text(if is_zh { "示例内容……" } else { "Some contents..." }).font(theme.font_base()).color(theme.color_text))
            .child(text(if is_zh { "示例内容……" } else { "Some contents..." }).font(theme.font_base()).color(theme.color_text))
            .child(text(if is_zh { "示例内容……" } else { "Some contents..." }).font(theme.font_base()).color(theme.color_text)),
    )
    .on_close(|g: &mut GalleryState, _| mutate_demo(g, |d| d.drw_basic_open = false))
    .build(cx);

    let pl_key = match st.drw_resize_place {
        DrawerPlacement::Top => "top",
        DrawerPlacement::Left => "left",
        DrawerPlacement::Bottom => "bottom",
        DrawerPlacement::Right => "right",
    };
    let d_resize = col()
        .gap(12.0)
        .child(
            row()
                .flex_wrap()
                .gap(12.0)
                .center_y()
                .child(
                    RadioGroup::new(
                        "drw-rs-rg",
                        vec![
                            ChoiceOption::new("top", "top"),
                            ChoiceOption::new("right", "right"),
                            ChoiceOption::new("bottom", "bottom"),
                            ChoiceOption::new("left", "left"),
                        ],
                        pl_key,
                    )
                    .on_change(|g: &mut GalleryState, v, _| {
                        mutate_demo(g, |d| {
                            d.drw_resize_px = 256.0;
                            d.drw_resize_place = match v {
                                "top" => DrawerPlacement::Top,
                                "left" => DrawerPlacement::Left,
                                "bottom" => DrawerPlacement::Bottom,
                                _ => DrawerPlacement::Right,
                            };
                        });
                    })
                    .build(cx),
                )
                .child(
                    Button::new(if is_zh { "打开抽屉" } else { "Open Drawer" })
                        .key("drw-rs-open")
                        .primary()
                        .on_press(|g: &mut GalleryState| mutate_demo(g, |d| d.drw_resize_open = true))
                        .build(cx),
                ),
        )
        .child(
            text(if is_zh {
                format!("当前尺寸：{:.0}px", st.drw_resize_px)
            } else {
                format!("Current size: {:.0}px", st.drw_resize_px)
            })
            .font(theme.font_base())
            .color(theme.color_text),
        );

    Drawer::new(
        "drw-rs-panel",
        st.drw_resize_open,
        if is_zh { "可拖拽尺寸抽屉" } else { "Resizable Drawer" },
        col()
            .gap(12.0)
            .child(
                text(if is_zh {
                    "拖动抽屉边缘以调整尺寸。"
                } else {
                    "Drag the edge to resize the drawer"
                })
                .font(theme.font_base())
                .color(theme.color_text)
                .wrap(),
            )
            .child(
                text(if is_zh {
                    format!("当前尺寸：{:.0}px", st.drw_resize_px)
                } else {
                    format!("Current size: {:.0}px", st.drw_resize_px)
                })
                .font(theme.font_base())
                .color(theme.color_text),
            ),
    )
    .placement(st.drw_resize_place)
    .size(st.drw_resize_px)
    .resizable_range(200.0, 640.0)
    .on_resize(|g: &mut GalleryState, sz, _| {
        mutate_demo(g, |d| d.drw_resize_px = sz);
    })
    .on_close(|g: &mut GalleryState, _| mutate_demo(g, |d| d.drw_resize_open = false))
    .build(cx);

    let d_current = col()
        .key("drw-cur-host")
        .w_full()
        .h(200.0)
        .padding(24.0)
        .gap(12.0)
        .radius(theme.border_radius_lg)
        .fill(theme.color_fill_alter)
        .border(1.0, theme.color_border_secondary)
        .clip_soft(0.0)
        .child(
            text(if is_zh {
                "在当前容器内渲染（render_in_current = true）"
            } else {
                "Render in this container (render_in_current = true)"
            })
            .font(theme.font_base())
            .color(theme.color_text)
            .wrap(),
        )
        .child(
            row().child(
                Button::new(if is_zh { "打开局部抽屉" } else { "Open Local Drawer" })
                    .key("drw-cur-open")
                    .primary()
                    .on_press(|g: &mut GalleryState| mutate_demo(g, |d| d.drw_cur_open = true))
                    .build(cx),
            ),
        )
        .child(
            Drawer::new(
                "drw-cur-panel",
                st.drw_cur_open,
                if is_zh { "局部抽屉" } else { "Local Drawer" },
                text(if is_zh {
                    "限定渲染在 drw-cur-host 容器内部，不遮挡外层页面。"
                } else {
                    "Scoped inside drw-cur-host without blocking the outer page."
                })
                .font(theme.font_base())
                .color(theme.color_text)
                .wrap(),
            )
            .size(220.0)
            .container_key("drw-cur-host")
            .on_close(|g: &mut GalleryState, _| mutate_demo(g, |d| d.drw_cur_open = false))
            .build(cx),
        );

    let d_form = row().child(
        Button::new(if is_zh { "+ 新建账号（抽屉表单）" } else { "+ New account (Form in Drawer)" })
            .key("drw-form-btn")
            .primary()
            .on_press(|g: &mut GalleryState| mutate_demo(g, |d| d.drw_form_open = true))
            .build(cx),
    );

    Drawer::new(
        "drw-form-panel",
        st.drw_form_open,
        if is_zh { "新建账号" } else { "Create a new account" },
        col()
            .gap(12.0)
            .child(text(if is_zh { "姓名" } else { "Name" }).font(theme.font_sm()).color(theme.color_text_secondary))
            .child(
                Input::new("drw-f-name", &st.form_name)
                    .placeholder(if is_zh { "请输入用户名" } else { "Please enter user name" })
                    .build(cx),
            )
            .child(text(if is_zh { "网址" } else { "Url" }).font(theme.font_sm()).color(theme.color_text_secondary))
            .child(
                Input::new("drw-f-url", &st.form_url)
                    .placeholder("https://example.com")
                    .build(cx),
            ),
    )
    .size(560.0)
    .extra(
        row()
            .gap(8.0)
            .child(
                Button::new(if is_zh { "取消" } else { "Cancel" })
                    .key("drw-form-cancel")
                    .on_press(|g: &mut GalleryState| mutate_demo(g, |d| d.drw_form_open = false))
                    .build(cx),
            )
            .child(
                Button::new(if is_zh { "提交" } else { "Submit" })
                    .key("drw-form-ok")
                    .primary()
                    .on_press_tx(move |g: &mut GalleryState, tx| {
                        mutate_demo(g, |d| d.drw_form_open = false);
                        g.feedback.message.push_timed(
                            NoticeKind::Success,
                            if is_zh { "表单已提交" } else { "Form submitted" },
                            tx,
                        );
                    })
                    .build(cx),
            ),
    )
    .on_close(|g: &mut GalleryState, _| mutate_demo(g, |d| d.drw_form_open = false))
    .build(cx);

    let d_multi = row().child(
        Button::new(if is_zh { "打开多层抽屉" } else { "Open drawer" })
            .key("drw-ml-open")
            .primary()
            .on_press(|g: &mut GalleryState| mutate_demo(g, |d| d.drw_parent_open = true))
            .build(cx),
    );

    Drawer::new(
        "drw-ml-parent",
        st.drw_parent_open,
        if is_zh { "多层抽屉" } else { "Multi-level drawer" },
        row().child(
            Button::new(if is_zh { "打开二级抽屉" } else { "Two-level drawer" })
                .key("drw-ml-child-btn")
                .primary()
                .on_press(|g: &mut GalleryState| mutate_demo(g, |d| d.drw_child_open = true))
                .build(cx),
        ),
    )
    .size(520.0)
    .closable(false)
    .pushed(st.drw_child_open)
    .on_close(|g: &mut GalleryState, _| mutate_demo(g, |d| { d.drw_parent_open = false; d.drw_child_open = false; }))
    .build(cx);

    Drawer::new(
        "drw-ml-child",
        st.drw_child_open,
        if is_zh { "二级抽屉" } else { "Two-level Drawer" },
        text(if is_zh { "这是二级抽屉的内容。" } else { "This is two-level drawer" })
            .font(theme.font_base())
            .color(theme.color_text),
    )
    .size(320.0)
    .closable(false)
    .parent_key("drw-ml-parent")
    .on_close(|g: &mut GalleryState, _| mutate_demo(g, |d| d.drw_child_open = false))
    .build(cx);

    vec![
        CodeBoxSpec::new("drw-basic", "基础抽屉", "基础右侧滑出抽屉。", "Drawer::new(\"drw\", open, \"Basic Drawer\", body).build(cx)", d_basic),
        CodeBoxSpec::new("drw-extra", "右上角附加操作按钮 (extra)", "通过 extra(El) 在抽屉标题栏右侧置入取消/提交操作区。", "Drawer::new(\"drw\", open, \"Title\", body).extra(actions).build(cx)", d_extra_box),
        CodeBoxSpec::new("drw-resizable", "边缘拖拽调整尺寸", "1:1 DragSession 边沿拖拽调宽/调高，拖动过程无滞后且 Escape 自动回退。", "Drawer::new(\"drw\", open, \"Title\", body).resizable_range(200.0, 640.0).on_resize(...).build(cx)", d_resize),
        CodeBoxSpec::new("drw-render-in-current", "渲染在当前容器内", "render_in_current + container_key 将抽屉挂载与模态作用域限制在局部容器。", "Drawer::new(\"drw\", open, \"Local\", body).container_key(\"host\").build(cx)", d_current),
        CodeBoxSpec::new("drw-form", "抽屉表单", "在抽屉内组织表单控件与右上角提交按钮。", "Drawer::new(\"drw\", open, \"Create account\", form).size(560.0).extra(actions).build(cx)", d_form),
        CodeBoxSpec::new("drw-multi-level", "多层抽屉推进", "打开二级抽屉时父抽屉自动平滑后退 180px。", "Drawer::new(\"child\", c_open, \"Two-level\", body).parent_key(\"parent\").build(cx)", d_multi),
    ]
}
