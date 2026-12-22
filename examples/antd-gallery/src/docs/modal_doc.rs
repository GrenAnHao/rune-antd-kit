//! Dedicated 1:1 Official Ant Design v6 documentation for `Modal`.

use antd_rune::prelude::*;
use rune::{El, col, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::docs::{mutate_doc, read_doc};
use crate::state::GalleryState;

const SLOT_SLUG: &str = "modal";

#[derive(Clone)]
struct ModalDocState {
    mod_async_open: bool,
    mod_async_loading: bool,
    mod_load_open: bool,
    mod_load_busy: bool,
    mod_top20_open: bool,
    mod_centered_open: bool,
    mod_footer_open: bool,
    mod_width_open: bool,
    mod_method_kind: Option<ModalConfirmKind>,
    mod_mask_mode: Option<u8>,
    mod_ftr_open: bool,
    mod_drag_open: bool,
    mod_locale_open: bool,
    mod_btn_props_open: bool,
    mod_queue: ModalConfirmQueue,
}

impl Default for ModalDocState {
    fn default() -> Self {
        Self {
            mod_async_open: false,
            mod_async_loading: false,
            mod_load_open: false,
            mod_load_busy: true,
            mod_top20_open: false,
            mod_centered_open: false,
            mod_footer_open: false,
            mod_width_open: false,
            mod_method_kind: None,
            mod_mask_mode: None,
            mod_ftr_open: false,
            mod_drag_open: false,
            mod_locale_open: false,
            mod_btn_props_open: false,
            mod_queue: ModalConfirmQueue::default(),
        }
    }
}

fn read_demo(cx: &UiCtx) -> ModalDocState {
    read_doc(cx, "state")
}

fn mutate_demo(st: &mut GalleryState, f: impl FnOnce(&mut ModalDocState)) {
    mutate_doc::<ModalDocState>(st, SLOT_SLUG, "state", f);
}

pub fn render(
    meta: &ComponentMeta,
    s: &GalleryState,
    cx: &UiCtx,
) -> El {
    let theme = cx.theme();
    let d = read_demo(cx);
    let (async_open, async_loading, load_open, load_busy, top20_open, centered_open, footer_open, width_open, method_kind) = (
        d.mod_async_open,
        d.mod_async_loading,
        d.mod_load_open,
        d.mod_load_busy,
        d.mod_top20_open,
        d.mod_centered_open,
        d.mod_footer_open,
        d.mod_width_open,
        d.mod_method_kind,
    );
    let sel = theme.primary.base.alpha(0.22);

    let d1 = row()
        .flex_wrap()
        .gap(10.0)
        .child(Button::new("Open Modal").key("mod-doc-open").primary().on_press(|st: &mut GalleryState| st.modal_open = true).build(cx))
        .child(Button::new("Danger Confirm Modal").key("mod-doc-danger").danger(true).on_press(|st: &mut GalleryState| st.confirm_modal_open = true).build(cx));

    let d2 = row()
        .flex_wrap()
        .gap(8.0)
        .child(Button::new("Confirm").key("mod-meth-confirm").on_press(|st: &mut GalleryState| mutate_demo(st, |d| d.mod_method_kind = Some(ModalConfirmKind::Confirm))).build(cx))
        .child(Button::new("Info").key("mod-meth-info").on_press(|st: &mut GalleryState| mutate_demo(st, |d| d.mod_method_kind = Some(ModalConfirmKind::Info))).build(cx))
        .child(Button::new("Success").key("mod-meth-success").on_press(|st: &mut GalleryState| mutate_demo(st, |d| d.mod_method_kind = Some(ModalConfirmKind::Success))).build(cx))
        .child(Button::new("Warning").key("mod-meth-warning").on_press(|st: &mut GalleryState| mutate_demo(st, |d| d.mod_method_kind = Some(ModalConfirmKind::Warning))).build(cx))
        .child(Button::new("Error").key("mod-meth-error").danger(true).on_press(|st: &mut GalleryState| mutate_demo(st, |d| d.mod_method_kind = Some(ModalConfirmKind::Error))).build(cx));

    let d3 = row()
        .flex_wrap()
        .gap(10.0)
        .child(Button::new("Async confirmLoading").key("mod-async-btn").primary().on_press(|st: &mut GalleryState| mutate_demo(st, |d| { d.mod_async_open = true; d.mod_async_loading = false; })).build(cx))
        .child(Button::new("Loading Skeleton Modal").key("mod-skel-btn").on_press(|st: &mut GalleryState| mutate_demo(st, |d| { d.mod_load_open = true; d.mod_load_busy = true; })).build(cx));

    let d4 = row()
        .flex_wrap()
        .gap(10.0)
        .child(Button::new("20px to Top").key("mod-top20-btn").on_press(|st: &mut GalleryState| mutate_demo(st, |d| d.mod_top20_open = true)).build(cx))
        .child(Button::new("Vertically Centered").key("mod-center-btn").primary().on_press(|st: &mut GalleryState| mutate_demo(st, |d| d.mod_centered_open = true)).build(cx))
        .child(Button::new("Custom Footer").key("mod-footer-btn").on_press(|st: &mut GalleryState| mutate_demo(st, |d| d.mod_footer_open = true)).build(cx))
        .child(Button::new("Width 860px").key("mod-width-btn").on_press(|st: &mut GalleryState| mutate_demo(st, |d| d.mod_width_open = true)).build(cx));

    Modal::new(
        "mod-doc-basic",
        s.modal_open,
        "Basic Modal",
        col()
            .gap(8.0)
            .child(text("Some contents...").font(theme.font_base()).color(theme.color_text).selectable(true).selection_color(sel))
            .child(text("采用 20px 24px 标准内边距、默认距顶部 100px 与缩放淡入过渡，支持焦点陷阱、Escape 取消、点击遮罩关闭及 focus_return 归还焦点。").font(theme.font_base()).color(theme.color_text_secondary).selectable(true).selection_color(sel).wrap()),
    )
    .focus_return("mod-doc-open")
    .on_cancel(|st: &mut GalleryState, _| st.modal_open = false)
    .on_ok(|st: &mut GalleryState, tx| { st.modal_open = false; st.feedback.message.push_timed(NoticeKind::Success, "Modal 确认成功", tx); })
    .build(cx);

    Modal::confirm(
        "mod-doc-del",
        s.confirm_modal_open,
        "Are you sure delete this cluster?",
        text("删除后关联实例快照将无法恢复，请谨慎确认。").font(theme.font_base()).color(theme.color_text_secondary).selectable(true).selection_color(sel).wrap(),
    )
    .ok_text("Yes, Delete")
    .ok_danger(true)
    .mask_closable(true)
    .focus_return("mod-doc-danger")
    .on_cancel(|st: &mut GalleryState, _| st.confirm_modal_open = false)
    .on_ok(|st: &mut GalleryState, tx| { st.confirm_modal_open = false; st.feedback.message.push_timed(NoticeKind::Warning, "已执行删除确认", tx); })
    .build(cx);

    if let Some(kind) = method_kind {
        let (title, body) = match kind {
            ModalConfirmKind::Confirm => ("Do you want to delete these items?", "When clicked the OK button, this dialog will confirm the deletion."),
            ModalConfirmKind::Info => ("This is a notification message", "Some messages... some messages..."),
            ModalConfirmKind::Success => ("Success", "All cluster nodes upgraded cleanly to Ant Design v6.7.3."),
            ModalConfirmKind::Warning => ("This is a warning message", "GPU buffer pool utilization reached 82%."),
            ModalConfirmKind::Error => ("This is an error message", "Unable to reach upstream telemetry gateway."),
        };
        Modal::method(kind, "mod-doc-method", true, title, text(body).font(theme.font_base()).color(theme.color_text_secondary).wrap())
            .ok_danger(kind == ModalConfirmKind::Error)
            .on_cancel(|st: &mut GalleryState, _| mutate_demo(st, |d| d.mod_method_kind = None))
            .on_ok(move |st: &mut GalleryState, tx| {
                mutate_demo(st, |d| d.mod_method_kind = None);
                st.feedback.message.push_timed(NoticeKind::Success, format!("Modal::{kind:?} 已确认"), tx);
            })
            .build(cx);
    }

    Modal::new(
        "mod-doc-async",
        async_open,
        "Async Confirm Modal",
        col()
            .gap(10.0)
            .child(text(if async_loading { "正在提交异步任务 (confirmLoading = true)..." } else { "点击下方 OK 按钮进入 confirmLoading 加载状态。" }).font(theme.font_base()).color(theme.color_text).wrap())
            .children(async_loading.then(|| {
                Button::new("Simulate Complete & Close")
                    .key("mod-async-finish")
                    .size(ComponentSize::Small)
                    .on_press_tx(|st: &mut GalleryState, tx| {
                        mutate_demo(st, |d| { d.mod_async_loading = false; d.mod_async_open = false; });
                        st.feedback.message.push_timed(NoticeKind::Success, "异步提交完成", tx);
                    })
                    .build(cx)
            })),
    )
    .confirm_loading(async_loading)
    .focus_return("mod-async-btn")
    .on_cancel(|st: &mut GalleryState, _| mutate_demo(st, |d| { d.mod_async_open = false; d.mod_async_loading = false; }))
    .on_ok(|st: &mut GalleryState, _| mutate_demo(st, |d| d.mod_async_loading = true))
    .build(cx);

    Modal::new("mod-doc-skel", load_open, "Loading Modal", text("异步内容已加载完成：Some contents...").font(theme.font_base()).color(theme.color_text).wrap())
        .loading(load_busy)
        .footer(
            row()
                .w_full()
                .pt(12.0)
                .gap(8.0)
                .justify_end()
                .child(Button::new(if load_busy { "Finish Loading" } else { "Reload" }).key("mod-skel-toggle").primary().on_press(|st: &mut GalleryState| mutate_demo(st, |d| d.mod_load_busy = !d.mod_load_busy)).build(cx))
                .child(Button::new("Close").key("mod-skel-close").on_press(|st: &mut GalleryState| mutate_demo(st, |d| d.mod_load_open = false)).build(cx)),
        )
        .focus_return("mod-skel-btn")
        .on_cancel(|st: &mut GalleryState, _| mutate_demo(st, |d| d.mod_load_open = false))
        .build(cx);

    Modal::new("mod-doc-top20", top20_open, "20px to Top", text("通过 .top(20.0) 将对话框定位在距视口顶部 20px 处。").font(theme.font_base()).color(theme.color_text).wrap())
        .top(20.0)
        .focus_return("mod-top20-btn")
        .on_cancel(|st: &mut GalleryState, _| mutate_demo(st, |d| d.mod_top20_open = false))
        .on_ok(|st: &mut GalleryState, _| mutate_demo(st, |d| d.mod_top20_open = false))
        .build(cx);

    Modal::new("mod-doc-centered", centered_open, "Vertically Centered Modal", text("通过 .centered(true) 垂直居中展示对话框。").font(theme.font_base()).color(theme.color_text).wrap())
        .centered(true)
        .focus_return("mod-center-btn")
        .on_cancel(|st: &mut GalleryState, _| mutate_demo(st, |d| d.mod_centered_open = false))
        .on_ok(|st: &mut GalleryState, _| mutate_demo(st, |d| d.mod_centered_open = false))
        .build(cx);

    Modal::new("mod-doc-footer", footer_open, "Custom Footer Modal", text("自定义页脚可完全替换默认按钮组合，或使用 .no_footer() 隐藏页脚。").font(theme.font_base()).color(theme.color_text).wrap())
        .centered(true)
        .footer(
            row()
                .w_full()
                .pt(12.0)
                .gap(8.0)
                .justify_end()
                .child(Button::new("Return").key("mod-ftr-ret").on_press(|st: &mut GalleryState| mutate_demo(st, |d| d.mod_footer_open = false)).build(cx))
                .child(Button::new("Submit").key("mod-ftr-sub").primary().on_press_tx(|st: &mut GalleryState, tx| { mutate_demo(st, |d| d.mod_footer_open = false); st.feedback.message.push_timed(NoticeKind::Success, "Custom footer submitted", tx); }).build(cx))
                .child(Button::new("Docs Link").key("mod-ftr-lnk").link_btn().on_press_tx(|st: &mut GalleryState, tx| st.feedback.message.push_timed(NoticeKind::Info, "https://ant.design/components/modal", tx)).build(cx)),
        )
        .focus_return("mod-footer-btn")
        .on_cancel(|st: &mut GalleryState, _| mutate_demo(st, |d| d.mod_footer_open = false))
        .build(cx);

    Modal::new("mod-doc-width", width_open, "Modal 860px Width", text("通过 .width(860.0) 自定义宽对话框，窄屏下自动约束在 viewport_width - 32px 以内。").font(theme.font_base()).color(theme.color_text).wrap())
        .width(860.0)
        .centered(true)
        .focus_return("mod-width-btn")
        .on_cancel(|st: &mut GalleryState, _| mutate_demo(st, |d| d.mod_width_open = false))
        .on_ok(|st: &mut GalleryState, _| mutate_demo(st, |d| d.mod_width_open = false))
        .build(cx);

    let mut mod_demos = vec![
        CodeBoxSpec::new("modal-basic", "基本对话框与危险确认", "标准 520px 模态对话框与 416px Modal::confirm 危险删除确认框。", "Modal::new(\"basic\", s.open, \"Basic Modal\", body)\n    .focus_return(\"mod-doc-open\")\n    .on_cancel(...).on_ok(...)\n    .build(&theme, &mut layer);", d1),
        CodeBoxSpec::new("modal-methods", "确认对话框与语义静态方法", "416px 紧凑布局，内置 22px 语义状态图标（Confirm / Info / Success / Warning / Error）。", "Modal::method(ModalConfirmKind::Success, \"m\", open, \"Success\", body).build(&theme, &mut layer);", d2),
        CodeBoxSpec::new("modal-async", "异步关闭与 Skeleton 加载态", "confirm_loading 触发确认按钮旋转态；v5.18 loading(true) 自动在内容区展示骨架屏。", "Modal::new(\"m\", open, \"Title\", body).confirm_loading(loading).build(&theme, &mut layer);", d3),
        CodeBoxSpec::new("modal-pos-width", "自定义位置、页脚与宽度", "支持 top(20.0) 距顶偏移、centered(true) 垂直居中、custom footer 与 width(860.0) 宽幅窗口。", "Modal::new(\"m\", open, \"Centered\", body).centered(true).width(860.0).build(&theme, &mut layer);", d4),
    ];
    mod_demos.extend(modal_extra_boxes(cx));

    render_doc_page(
        meta, s, cx, true,
        mod_demos,
        vec![
            ApiRow::new("width / centered / top", "像素宽度 / 垂直居中 / 距顶部偏移", "f32 / bool / f32", "520.0 / false / 100.0"),
            ApiRow::new("Modal::confirm / method", "416px 紧凑确认与语义弹窗预设", "ModalConfirmKind", "-"),
            ApiRow::new("ok_danger / confirm_loading", "确认按钮危险红态 / 异步提交加载态", "bool", "false"),
            ApiRow::new("loading / footer / no_footer", "骨架屏占位 / 自定义页脚 / 隐藏页脚", "bool / Option<El>", "false / default"),
            ApiRow::new("mask / mask_closable / keyboard", "显示遮罩 / 点击遮罩关闭 / Escape 关闭", "bool", "true / true / true"),
            ApiRow::new("focus_return", "关闭后自动归还焦点的触发器 key", "impl Into<String>", "None"),
        ],
        vec![
            TokenRow::new("contentPadding", "模态弹窗容器内边距", "(f32, f32)", "20px 24px"),
            TokenRow::new("contentBg", "弹窗表面抬升色", "Color", "colorBgElevated"),
            TokenRow::new("titleFontSize", "弹窗标题字号", "f32", "fontSizeHeading5 (16.0)"),
            TokenRow::new("colorBgMask", "背景遮罩色", "Color", "rgba(0,0,0,0.45)"),
        ],
    )
}

// ─────────────────────────────────────────────────────────────────────────────
// 5. Notification
// ─────────────────────────────────────────────────────────────────────────────

fn modal_extra_boxes(cx: &UiCtx) -> Vec<CodeBoxSpec> {
    let theme = cx.theme();
    let st = read_demo(cx);

    for (idx, item) in st.mod_queue.items.iter().enumerate() {
        let item_id = item.id;
        let q_mask = if idx == 0 {
            ModalMaskStyle::Dimmed
        } else {
            ModalMaskStyle::None
        };
        let body = col()
            .gap(8.0)
            .child(
                text(item.content.search_text().unwrap_or_default().to_owned())
                    .font(theme.font_base())
                    .color(theme.color_text_secondary)
                    .wrap(),
            )
            .child(
                Button::new("Click to destroy all")
                    .key(format!("mod-q-da-{item_id}"))
                    .size(ComponentSize::Small)
                    .danger(true)
                    .on_press(|g: &mut GalleryState| {
                        mutate_demo(g, |d| d.mod_queue.destroy_all());
                    })
                    .build(cx),
            );
        Modal::method(
            item.kind,
            format!("mod-doc-q-{item_id}"),
            true,
            item.title.clone(),
            body,
        )
        .mask_style(q_mask)
        .on_ok(move |g: &mut GalleryState, _| {
            mutate_demo(g, |d| d.mod_queue.destroy(item_id));
        })
        .on_cancel(move |g: &mut GalleryState, _| {
            mutate_demo(g, |d| d.mod_queue.destroy(item_id));
        })
        .build(cx);
    }

    let d_mask = row()
        .flex_wrap()
        .gap(8.0)
        .child(Button::new("Blur Mask").key("mod-m-blur").on_press(|g: &mut GalleryState| mutate_demo(g, |d| d.mod_mask_mode = Some(1))).build(cx))
        .child(Button::new("Dimmed Mask").key("mod-m-dim").on_press(|g: &mut GalleryState| mutate_demo(g, |d| d.mod_mask_mode = Some(0))).build(cx))
        .child(Button::new("No Mask").key("mod-m-none").on_press(|g: &mut GalleryState| mutate_demo(g, |d| d.mod_mask_mode = Some(2))).build(cx));

    if let Some(m_mode) = st.mod_mask_mode {
        let style = match m_mode {
            1 => ModalMaskStyle::Blur(8.0),
            2 => ModalMaskStyle::None,
            _ => ModalMaskStyle::Dimmed,
        };
        Modal::new("mod-mask-dlg", true, "Mask Variant", text("Frosted Blur / Dimmed / Transparent mask showcase.").font(theme.font_base()).color(theme.color_text))
            .mask_style(style)
            .on_ok(|g: &mut GalleryState, _| mutate_demo(g, |d| d.mod_mask_mode = None))
            .on_cancel(|g: &mut GalleryState, _| mutate_demo(g, |d| d.mod_mask_mode = None))
            .build(cx);
    }

    let d_extras = row()
        .flex_wrap()
        .gap(8.0)
        .child(Button::new("footerRender").key("mod-ftr-r-btn").on_press(|g: &mut GalleryState| mutate_demo(g, |d| d.mod_ftr_open = true)).build(cx))
        .child(Button::new("Draggable (modalRender)").key("mod-drag-btn").primary().on_press(|g: &mut GalleryState| mutate_demo(g, |d| d.mod_drag_open = true)).build(cx))
        .child(Button::new("Button Props (Disabled)").key("mod-bp-btn").on_press(|g: &mut GalleryState| mutate_demo(g, |d| d.mod_btn_props_open = true)).build(cx))
        .child(Button::new("Custom Locale").key("mod-loc-btn").on_press(|g: &mut GalleryState| mutate_demo(g, |d| d.mod_locale_open = true)).build(cx));

    let d_queue = row()
        .flex_wrap()
        .gap(8.0)
        .child(
            Button::new("Push Manual Update Modal")
                .key("mod-q-manual")
                .on_press(|g: &mut GalleryState| {
                    mutate_demo(g, |d| {
                        let id = d.mod_queue.success("This is a notification message", "Manual modal #1 opened in queue.");
                        d.mod_queue.update(id, |inst| {
                            inst.content = Slot::from("Updated via ModalConfirmQueue::update() in-place.");
                        });
                    });
                })
                .build(cx),
        )
        .child(
            Button::new("Stack 3 Confirms (confirm-router)")
                .key("mod-q-stack")
                .primary()
                .on_press(|g: &mut GalleryState| {
                    mutate_demo(g, |d| {
                        for i in 1..=3 {
                            d.mod_queue.confirm(format!("Confirm #{i}"), format!("Queued confirm step {i} of 3."));
                        }
                    });
                })
                .build(cx),
        );

    Modal::new("mod-ftr-r-dlg", st.mod_ftr_open, "Custom footerRender", text("Custom button inserted alongside built-in CancelBtn & OkBtn.").font(theme.font_base()).color(theme.color_text))
        .footer_render(|cancel_btn, ok_btn, cx| {
            row()
                .w_full()
                .pt(12.0)
                .gap(8.0)
                .justify_end()
                .child(Button::new("Custom Button").key("mod-ftr-ext").on_press_tx(|g: &mut GalleryState, tx| g.feedback.message.push_timed(NoticeKind::Info, "Custom footer action", tx)).build(cx))
                .child(cancel_btn)
                .child(ok_btn)
        })
        .on_ok(|g: &mut GalleryState, _| mutate_demo(g, |d| d.mod_ftr_open = false))
        .on_cancel(|g: &mut GalleryState, _| mutate_demo(g, |d| d.mod_ftr_open = false))
        .build(cx);

    Modal::new("mod-drag-dlg", st.mod_drag_open, "Draggable Modal", text("Drag the title bar inside viewport bounds. Press Escape during drag to roll back.").font(theme.font_base()).color(theme.color_text).wrap())
        .draggable(true)
        .modal_render(|dlg, _| dlg)
        .on_ok(|g: &mut GalleryState, _| mutate_demo(g, |d| d.mod_drag_open = false))
        .on_cancel(|g: &mut GalleryState, _| mutate_demo(g, |d| d.mod_drag_open = false))
        .build(cx);

    Modal::new("mod-bp-dlg", st.mod_btn_props_open, "Disabled Action Buttons", text("Demonstrates ok_disabled(true) and cancel_disabled(false).").font(theme.font_base()).color(theme.color_text))
        .ok_disabled(true)
        .on_cancel(|g: &mut GalleryState, _| mutate_demo(g, |d| d.mod_btn_props_open = false))
        .build(cx);

    Modal::new("mod-loc-dlg", st.mod_locale_open, "Locale Labels", text("Bla bla ...").font(theme.font_base()).color(theme.color_text))
        .ok_text("确认")
        .cancel_text("取消")
        .on_ok(|g: &mut GalleryState, _| mutate_demo(g, |d| d.mod_locale_open = false))
        .on_cancel(|g: &mut GalleryState, _| mutate_demo(g, |d| d.mod_locale_open = false))
        .build(cx);

    vec![
        CodeBoxSpec::new("modal-mask", "遮罩风格 (Dimmed / Blur / None)", "支持毛玻璃 backdrop_blur 遮罩、半透明暗化与无遮罩三种模式。", "Modal::new(\"m\", open, \"Title\", body).mask_style(ModalMaskStyle::Blur(8.0)).build(cx)", d_mask),
        CodeBoxSpec::new("modal-render", "可拖拽头部、footerRender、按钮属性与多语言", "标题栏 1:1 视口内拖拽（Escape 回退）、footer_render(cancel, ok) 扩充按钮及按钮禁用/文案覆盖。", "Modal::new(\"m\", open, \"Draggable\", body).draggable(true).footer_render(|c, o, cx| ...).build(cx)", d_extras),
        CodeBoxSpec::new("modal-queue", "命令式确认堆栈、原地更新与全部销毁", "ModalConfirmQueue 支持多确认窗堆叠、update 原地更新与 destroy_all 一键清空。", "queue.confirm(\"Confirm\", \"Body\"); queue.destroy_all();", d_queue),
    ]
}
