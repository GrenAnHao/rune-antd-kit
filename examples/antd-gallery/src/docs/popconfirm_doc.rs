//! Dedicated doc page for Ant Design `Popconfirm` covering all 9 official v6.7.3 demos:
//! `basic`, `locale`, `placement`, `shift`, `dynamic-trigger`, `icon`, `async`, `promise`,
//! and `style-class`.

use std::cell::RefCell;
use std::rc::Rc;

use antd_rune::icons;
use antd_rune::prelude::*;
use rune::{Anim, AnimExt, Color, Curve, Easing, El, ScrollSpec, Transition, col, el, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::docs::{mutate_doc, read_doc};
use crate::state::GalleryState;

#[derive(Clone)]
struct PopconfirmDocState {
    active_place: Option<Placement>,
    cond_open: bool,
    cond_direct: bool,
    async_open: bool,
    async_loading: bool,
    async_seq: u64,
    shift_centered: bool,
}

impl Default for PopconfirmDocState {
    fn default() -> Self {
        Self {
            active_place: None,
            cond_open: false,
            cond_direct: true,
            async_open: false,
            async_loading: false,
            async_seq: 0,
            shift_centered: false,
        }
    }
}

pub fn render(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let st: PopconfirmDocState = read_doc(cx, "state");

    // 1. Basic (`demo/basic.tsx`)
    let d_basic = Popconfirm::new(
        "popc-doc-main",
        s.popconfirm_open,
        "Delete the task",
        Button::new("Delete")
            .key("popc-doc-trig")
            .danger(true)
            .build(cx),
    )
    .description("Are you sure to delete this task?")
    .ok_text("Yes")
    .cancel_text("No")
    .on_open_change(|g: &mut GalleryState, open, _| g.popconfirm_open = open)
    .on_confirm(|g: &mut GalleryState, tx| {
        g.popconfirm_open = false;
        g.feedback.message.push_timed(NoticeKind::Success, "Click on Yes", tx);
    })
    .on_cancel(|g: &mut GalleryState, tx| {
        g.popconfirm_open = false;
        g.feedback.message.push_timed(NoticeKind::Error, "Click on No", tx);
    })
    .build(cx);

    // 2. Locale (`demo/locale.tsx`)
    let d_locale = Popconfirm::uncontrolled(
        "popc-loc-demo",
        "Delete the task",
        Button::new("Delete")
            .key("popc-loc-btn")
            .danger(true)
            .build(cx),
    )
    .description("Are you sure to delete this task?")
    .ok_text("Yes")
    .cancel_text("No")
    .build(cx);

    // 3. Placement (`demo/placement.tsx`)
    let make_pl = |code: &'static str, pl: Placement| {
        Popconfirm::new(
            format!("popc-pl-{code}"),
            st.active_place == Some(pl),
            "Are you sure to delete this task?",
            Button::new(code)
                .key(format!("popc-pl-btn-{code}"))
                .build(cx)
                .w(80.0),
        )
        .description("Delete the task")
        .placement(pl)
        .ok_text("Yes")
        .cancel_text("No")
        .on_open_change(move |g: &mut GalleryState, next, _| {
            mutate_doc::<PopconfirmDocState>(g, "popconfirm", "state", |d| {
                if next {
                    d.active_place = Some(pl);
                } else if d.active_place == Some(pl) {
                    d.active_place = None;
                }
            });
        })
        .build(cx)
    };
    let d_placement = col()
        .gap(8.0)
        .items_center()
        .child(
            row()
                .flex_wrap()
                .gap(8.0)
                .justify_center()
                .child(make_pl("TL", Placement::TopLeft))
                .child(make_pl("Top", Placement::Top))
                .child(make_pl("TR", Placement::TopRight)),
        )
        .child(
            row()
                .w_full()
                .max_w(432.0)
                .justify_between()
                .child(
                    col()
                        .gap(8.0)
                        .child(make_pl("LT", Placement::LeftTop))
                        .child(make_pl("Left", Placement::Left))
                        .child(make_pl("LB", Placement::LeftBottom)),
                )
                .child(
                    col()
                        .gap(8.0)
                        .items_end()
                        .child(make_pl("RT", Placement::RightTop))
                        .child(make_pl("Right", Placement::Right))
                        .child(make_pl("RB", Placement::RightBottom)),
                ),
        )
        .child(
            row()
                .flex_wrap()
                .gap(8.0)
                .justify_center()
                .child(make_pl("BL", Placement::BottomLeft))
                .child(make_pl("Bottom", Placement::Bottom))
                .child(make_pl("BR", Placement::BottomRight)),
        );

    // 4. Auto Shift (`demo/shift.tsx`, iframe="300" isolated local overlay container)
    let frame_h = if s.isolate_demo.as_deref() == Some("popc-shift") {
        552.0
    } else {
        300.0
    };
    let canvas_w = 1800.0_f32;
    let canvas_h = frame_h * 3.0;
    let local_overlays = Rc::new(RefCell::new(OverlayCollector::new()));
    let local_cx = UiCtx::from_parts(
        Rc::clone(cx.theme_rc()),
        Rc::clone(cx.locale_rc()),
        local_overlays,
        cx.store().clone(),
        Rc::clone(cx.host()),
        cx.scope(),
    );
    let shift_pop = Popconfirm::new(
        "popc-shift-demo",
        true,
        "Thanks for using antd. Have a nice day !",
        Button::new("Scroll The Window")
            .key("popc-shift-btn")
            .primary()
            .build(&local_cx),
    )
    .placement(Placement::Top)
    .boundary_key("popc-shift-frame")
    .build(&local_cx);
    let local_ov = local_cx.drain_overlays().into_elements();
    let st_center = cx.store().clone();
    let sc_center = cx.scope().to_owned();
    let already_centered = st.shift_centered;
    let scroll_el = el()
        .key("popc-shift-scroll")
        .w_full()
        .h_full()
        .scroll(ScrollSpec { stick_bottom: false })
        .scroll_xy()
        .on_layout_any(move |rect, tx| {
            if !already_centered && rect[2] > 1.0 && rect[3] > 1.0 {
                let target_x = ((canvas_w - rect[2]) * 0.5).max(0.0);
                let target_y = ((canvas_h - rect[3]) * 0.5).max(0.0);
                st_center.update(&sc_center, "state", PopconfirmDocState::default, |d| {
                    d.shift_centered = true;
                });
                tx.scroll_to_instant_f64("popc-shift-scroll", target_x as f64, target_y as f64);
            } else {
                tx.live_only();
            }
        })
        .child(col().w(canvas_w).h(canvas_h).center().child(shift_pop));
    let d_shift = el()
        .key("popc-shift-frame")
        .w_full()
        .h(frame_h)
        .radius(theme.border_radius_lg)
        .border(1.0, theme.color_border_secondary)
        .fill(theme.color_bg_container)
        .clip_soft(0.0)
        .child(scroll_el)
        .children(local_ov);

    // 5. Conditional trigger (`demo/dynamic-trigger.tsx`)
    let d_cond = col()
        .gap(16.0)
        .child(
            Popconfirm::new(
                "popc-doc-cond",
                st.cond_open,
                "Delete the task",
                Button::new("Delete a task")
                    .key("popc-cond-trig")
                    .danger(true)
                    .build(cx),
            )
            .description("Are you sure to delete this task?")
            .ok_text("Yes")
            .cancel_text("No")
            .on_open_change(|g: &mut GalleryState, new_open, tx| {
                let direct = g
                    .store
                    .get::<PopconfirmDocState>("doc/popconfirm", "state")
                    .is_none_or(|d| d.cond_direct);
                if !new_open {
                    mutate_doc::<PopconfirmDocState>(g, "popconfirm", "state", |d| {
                        d.cond_open = false;
                    });
                } else if direct {
                    mutate_doc::<PopconfirmDocState>(g, "popconfirm", "state", |d| {
                        d.cond_open = false;
                    });
                    g.feedback
                        .message
                        .push_timed(NoticeKind::Success, "Next step.", tx);
                } else {
                    mutate_doc::<PopconfirmDocState>(g, "popconfirm", "state", |d| {
                        d.cond_open = true;
                    });
                }
            })
            .on_confirm(|g: &mut GalleryState, tx| {
                mutate_doc::<PopconfirmDocState>(g, "popconfirm", "state", |d| d.cond_open = false);
                g.feedback
                    .message
                    .push_timed(NoticeKind::Success, "Next step.", tx);
            })
            .on_cancel(|g: &mut GalleryState, tx| {
                mutate_doc::<PopconfirmDocState>(g, "popconfirm", "state", |d| d.cond_open = false);
                g.feedback
                    .message
                    .push_timed(NoticeKind::Error, "Click on cancel.", tx);
            })
            .build(cx),
        )
        .child(
            row()
                .flex_wrap()
                .gap(6.0)
                .center_y()
                .child(
                    text("Whether directly execute：")
                        .font(theme.font_base())
                        .color(theme.color_text),
                )
                .child(
                    Switch::new("popc-sw-dir", st.cond_direct)
                        .label("Whether directly execute")
                        .on_change(|g: &mut GalleryState| {
                            mutate_doc::<PopconfirmDocState>(g, "popconfirm", "state", |d| {
                                d.cond_direct = !d.cond_direct;
                            });
                        })
                        .build(cx),
                ),
        );

    // 6. Customize icon (`demo/icon.tsx`)
    let d_icon = Popconfirm::uncontrolled(
        "popc-doc-icon",
        "Delete the task",
        Button::new("Delete")
            .key("popc-icon-trig")
            .danger(true)
            .build(cx),
    )
    .description("Are you sure to delete this task?")
    .icon(
        AntIcon::new(&icons::QUESTION_CIRCLE)
            .size(14.0)
            .color(hex(0xFF0000))
            .build(cx),
    )
    .build(cx);

    // 7. Asynchronously close (`demo/async.tsx`)
    let async_token = st.async_seq.max(1);
    let mut async_timer = el()
        .key("popc-async-timer")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert()
        .a11y_hidden()
        .transition(Transition::none())
        .animated_changes()
        .opacity(if st.async_loading { 1.0 } else { 0.0 });
    if st.async_loading {
        async_timer = async_timer
            .opacity_motion(Curve::tween(2.0, Easing::LINEAR).completion(async_token))
            .on_anim_complete_handler(move |s_acc, tok, finished, tx| {
                if tok == async_token && finished {
                    let g = s_acc.downcast::<GalleryState>();
                    mutate_doc::<PopconfirmDocState>(g, "popconfirm", "state", |d| {
                        if d.async_loading && d.async_seq.max(1) == async_token {
                            d.async_open = false;
                            d.async_loading = false;
                        }
                    });
                    tx.animated();
                }
            });
    } else {
        async_timer = async_timer.opacity_motion(Anim::INSTANT);
    }
    let d_async = row()
        .w_fit()
        .h_fit()
        .child(async_timer)
        .child(
            Popconfirm::new(
                "popc-doc-async",
                st.async_open,
                "Title",
                Button::new("Open Popconfirm with async logic")
                    .key("popc-async-trig")
                    .primary()
                    .on_press(|g: &mut GalleryState| {
                        mutate_doc::<PopconfirmDocState>(g, "popconfirm", "state", |d| {
                            d.async_open = true;
                        });
                    })
                    .build(cx),
            )
            .description("Open Popconfirm with async logic")
            .ok_button_props(PopconfirmButtonProps::new().loading(st.async_loading))
            .on_confirm(|g: &mut GalleryState, tx| {
                mutate_doc::<PopconfirmDocState>(g, "popconfirm", "state", |d| {
                    d.async_loading = true;
                    d.async_seq = d.async_seq.wrapping_add(1);
                });
                tx.animated();
            })
            .on_cancel(|g: &mut GalleryState, tx| {
                mutate_doc::<PopconfirmDocState>(g, "popconfirm", "state", |d| {
                    d.async_open = false;
                    d.async_loading = false;
                    d.async_seq = d.async_seq.wrapping_add(1);
                });
                tx.animated();
            })
            .build(cx),
        );

    // 8. Asynchronously close on Promise (`demo/promise.tsx`)
    let d_promise = Popconfirm::uncontrolled(
        "popc-promise-demo",
        "Title",
        Button::new("Open Popconfirm with Promise")
            .key("popc-promise-btn")
            .primary()
            .build(cx),
    )
    .description("Open Popconfirm with Promise")
    .async_confirm(3.0)
    .on_open_change(|_: &mut GalleryState, _, _| {})
    .build(cx);

    // 9. Custom semantic dom styling (`demo/style-class.tsx` v6.0.0)
    let d_style_class = row()
        .flex_wrap()
        .gap(16.0)
        .child(
            Popconfirm::uncontrolled(
                "popc-sc-obj",
                "Object text",
                Button::new("Object Style").key("popc-sc-obj-btn").build(cx),
            )
            .description("Object description")
            .arrow(false)
            .styles(
                PopconfirmStyles::new()
                    .container_padding(10.0)
                    .container_bg(hex(0xEEEEEE))
                    .container_shadow_alpha(0.20)
                    .title_color(hex(0x262626))
                    .content_color(hex(0x262626)),
            )
            .build(cx),
        )
        .child(
            Popconfirm::uncontrolled(
                "popc-sc-fn",
                "Function text",
                Button::new("Function Style")
                    .key("popc-sc-fn-btn")
                    .primary()
                    .build(cx),
            )
            .description("Function description")
            .arrow(false)
            .styles_fn(|info| {
                if !info.arrow {
                    PopconfirmStyles::new()
                        .container_bg(rgba(53, 71, 125, 0.8))
                        .container_padding(12.0)
                        .container_radius(4.0)
                        .title_color(Color::WHITE)
                        .content_color(Color::WHITE)
                } else {
                    PopconfirmStyles::new()
                }
            })
            .ok_button_props(
                PopconfirmButtonProps::new()
                    .bg(rgba(53, 71, 125, 0.6))
                    .color(Color::WHITE),
            )
            .cancel_button_props(
                PopconfirmButtonProps::new()
                    .border_color(rgba(53, 71, 125, 0.6))
                    .bg(Color::WHITE)
                    .color(rgba(53, 71, 125, 0.8)),
            )
            .build(cx),
        );

    let demos = vec![
        CodeBoxSpec::new(
            "popc-basic",
            "基本",
            "最简单的用法，点击确认/取消按钮触发对应回调；Escape 或点击外部仅通过 on_open_change(false) 关闭且不触发 on_cancel。",
            "Popconfirm::new(\"popc\", s.open, \"Delete the task\", trigger)\n    .description(\"Are you sure to delete this task?\")\n    .ok_text(\"Yes\").cancel_text(\"No\")\n    .on_open_change(|st, open, _| st.open = open)\n    .on_confirm(...).on_cancel(...)\n    .build(cx)",
            d_basic,
        ),
        CodeBoxSpec::new(
            "popc-locale",
            "国际化",
            "使用 ok_text 和 cancel_text 自定义按钮文字（留空字符串或省略时自动回退至 AntLocale 默认文案）。",
            "Popconfirm::uncontrolled(\"popc-loc\", \"Delete the task\", trigger)\n    .description(\"Are you sure to delete this task?\")\n    .ok_text(\"Yes\").cancel_text(\"No\")\n    .build(cx)",
            d_locale,
        ),
        CodeBoxSpec::new(
            "popc-placements",
            "位置",
            "位置有十二个方向。通过 80px 标准按钮矩阵与 .anchored_fit 展示各方位对齐与边界自适应。",
            "Popconfirm::new(\"pl\", open, \"Are you sure to delete this task?\", btn)\n    .description(\"Delete the task\")\n    .placement(Placement::TopLeft)\n    .ok_text(\"Yes\").cancel_text(\"No\")\n    .build(cx)",
            d_placement,
        ),
        CodeBoxSpec::new(
            "popc-shift",
            "贴边偏移",
            "当 Popconfirm 贴边时，自动偏移并且调整箭头位置。当超出过多时，则一同滚出容器。",
            "Popconfirm::new(\"shift\", true, \"Thanks for using antd. Have a nice day !\", btn)\n    .placement(Placement::Top)\n    .boundary_key(\"popc-shift-frame\")\n    .build(&local_cx)",
            d_shift,
        ),
        CodeBoxSpec::new(
            "popc-cond",
            "条件触发",
            "可以判断是否需要弹出。默认开启直接执行（点击按钮直接完成），关闭开关后点击将弹出二次确认框。",
            "Popconfirm::new(\"cond\", st.open, \"Delete the task\", btn)\n    .on_open_change(|st, next, tx| if next && direct { ... } else { st.open = next })\n    .build(cx)",
            d_cond,
        ),
        CodeBoxSpec::new(
            "popc-icon",
            "自定义 Icon 图标",
            "使用 icon 自定义弹出气泡图标。",
            "Popconfirm::uncontrolled(\"icon\", \"Delete the task\", btn)\n    .description(\"Are you sure to delete this task?\")\n    .icon(AntIcon::new(&icons::QUESTION_CIRCLE).size(14.0).color(hex(0xFF0000)).build(cx))\n    .build(cx)",
            d_icon,
        ),
        CodeBoxSpec::new(
            "popc-async",
            "异步关闭",
            "点击确定后异步关闭气泡确认框，ok_button_props loading 期间 Cancel 按钮仍保持可用。",
            "Popconfirm::new(\"async\", st.open, \"Title\", btn)\n    .ok_button_props(PopconfirmButtonProps::new().loading(st.loading))\n    .on_confirm(...).on_cancel(...)\n    .build(cx)",
            d_async,
        ),
        CodeBoxSpec::new(
            "popc-promise",
            "基于 Promise 的异步关闭",
            "非受控模式下通过 async_confirm(3.0) 在确认后自动进入 Loading 并于 3 秒后关闭且触发 on_open_change(false)。",
            "Popconfirm::uncontrolled(\"promise\", \"Title\", btn)\n    .description(\"Open Popconfirm with Promise\")\n    .async_confirm(3.0)\n    .on_open_change(|_, _, _| {})\n    .build(cx)",
            d_promise,
        ),
        CodeBoxSpec::new(
            "popc-style-class",
            "自定义语义结构的样式和类",
            "通过 styles 与 styles_fn 传入对象/函数定制 Popconfirm 的 container / title / content / icon 样式，并配合 ok_button_props / cancel_button_props 定制按钮。",
            "Popconfirm::uncontrolled(\"sc\", \"Function text\", btn)\n    .arrow(false)\n    .styles_fn(|info| ...)\n    .ok_button_props(...).cancel_button_props(...)\n    .build(cx)",
            d_style_class,
        )
        .ribbon("6.0.0"),
    ];

    render_doc_page(
        meta,
        s,
        cx,
        true,
        demos,
        vec![
            ApiRow::new("open / default_open", "受控显隐状态 / 非受控初始是否打开", "Option<bool> / bool", "None / false"),
            ApiRow::new("placement / boundary_key", "12 个气泡锚定方位 / 贴边防裁切边界键", "Placement / Option<String>", "Top / None"),
            ApiRow::new("title / description", "确认框标题 / 确认内容的详细描述", "impl Into<Slot> / Option<Slot>", "- / None"),
            ApiRow::new("icon / show_icon", "自定义弹出气泡 Icon / 是否显示图标", "El / IconSource / bool", "ExclamationCircleFilled / true"),
            ApiRow::new("ok_text / cancel_text", "确认与取消按钮文案（空串回退 Locale）", "Option<String>", "Locale (确定 / 取消)"),
            ApiRow::new("ok_type / ok_danger / show_cancel", "确认按钮类型 / 危险态 / 是否显示取消按钮", "ButtonType / bool / bool", "Primary / false / true"),
            ApiRow::new("ok_button_props / cancel_button_props", "确认与取消按钮属性（loading/disabled/颜色/on_click）", "Option<PopconfirmButtonProps>", "None"),
            ApiRow::new("on_open_change / on_popup_click", "显隐变化回调 / 弹出气泡卡片点击事件", "Fn(&mut S, bool, &mut Tx) / Fn(&mut S, &mut Tx)", "None"),
            ApiRow::new("on_confirm / on_cancel / async_confirm", "点击确认回调 / 点击取消回调 / 非受控异步延时", "TxHandler / Option<f32>", "None"),
            ApiRow::new("styles / styles_fn / parts", "v6 语义结构样式对象、动态回调与 PartModifiers", "PopconfirmStyles / Fn / PartModifiers<PopconfirmPart>", "None"),
        ],
        vec![
            TokenRow::new("colorWarning", "默认警告感叹号图标色", "Color", "#FAAD14"),
            TokenRow::new("borderRadiusLG", "气泡卡片圆角", "f32", "8.0"),
            TokenRow::new("zIndexPopup", "气泡浮层层级", "i32", "1060"),
        ],
    )
}
