//! Dedicated 1:1 Official Ant Design v6 documentation for `Message`.

use antd_rune::prelude::*;
use rune::{El, col, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::docs::{mutate_doc, read_doc};
use crate::state::GalleryState;

const SLOT_SLUG: &str = "message";

#[derive(Clone)]
struct MessageDocState {
    msg_update_step: usize,
    msg_stack_enabled: bool,
    msg_stack_threshold: usize,
    msg_seq: usize,
}

impl Default for MessageDocState {
    fn default() -> Self {
        Self {
            msg_update_step: 0,
            msg_stack_enabled: false,
            msg_stack_threshold: 3,
            msg_seq: 0,
        }
    }
}

fn read_demo(cx: &UiCtx) -> MessageDocState {
    read_doc(cx, "state")
}

fn mutate_demo(st: &mut GalleryState, f: impl FnOnce(&mut MessageDocState)) {
    mutate_doc::<MessageDocState>(st, SLOT_SLUG, "state", f);
}

pub fn render(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let d1 = row()
        .flex_wrap()
        .gap(10.0)
        .child(Button::new("Success").key("msg-btn-ok").primary().on_press_tx(|st: &mut GalleryState, tx| st.feedback.message.push_timed(NoticeKind::Success, "This is a success message", tx)).build(cx))
        .child(Button::new("Info").key("msg-btn-info").on_press_tx(|st: &mut GalleryState, tx| st.feedback.message.push_timed(NoticeKind::Info, "This is an info prompt", tx)).build(cx))
        .child(Button::new("Warning").key("msg-btn-warn").on_press_tx(|st: &mut GalleryState, tx| st.feedback.message.push_timed(NoticeKind::Warning, "This is a warning message", tx)).build(cx))
        .child(Button::new("Error").key("msg-btn-err").danger(true).on_press_tx(|st: &mut GalleryState, tx| st.feedback.message.push_timed(NoticeKind::Error, "This is an error message", tx)).build(cx))
        .child(Button::new("Loading 加载中").key("msg-btn-load").on_press_tx(|st: &mut GalleryState, tx| st.feedback.message.push_timed_with_duration(NoticeKind::Loading, "Action in progress..", 2.5, tx)).build(cx));

    let d2 = row()
        .flex_wrap()
        .gap(10.0)
        .child(
            Button::new("10s Duration")
                .key("msg-btn-10s")
                .on_press_tx(|st: &mut GalleryState, tx| {
                    st.feedback.message.push_timed_with_duration(NoticeKind::Success, "This message will disappear in 10 seconds (点击可立即关闭)", 10.0, tx);
                })
                .build(cx),
        )
        .child(
            Button::new("Persistent (duration = 0)")
                .key("msg-btn-persist")
                .on_press_tx(|st: &mut GalleryState, tx| {
                    st.feedback.message.push_timed_with_duration(NoticeKind::Info, "duration = 0 不自动关闭，点击此胶囊或销毁按钮关闭", 0.0, tx);
                })
                .build(cx),
        )
        .child(
            Button::new("Update Keyed Message")
                .key("msg-btn-update")
                .primary()
                .on_press_tx(|st: &mut GalleryState, tx| {
                    let mut step = 0;
                    mutate_demo(st, |d| { d.msg_update_step = (d.msg_update_step + 1) % 2; step = d.msg_update_step; });
                    if step == 1 {
                        st.feedback.message.push_or_update("updatable", NoticeKind::Loading, "Loading...", 0.0, tx);
                    } else {
                        st.feedback.message.push_or_update("updatable", NoticeKind::Success, "Loaded! 同 key 原地更新成功", 3.0, tx);
                    }
                })
                .build(cx),
        )
        .child(Button::new("Destroy All").key("msg-btn-clear").danger(true).on_press(|st: &mut GalleryState| st.feedback.message.destroy_all()).build(cx));

    let mut msg_demos = vec![
        CodeBoxSpec::new("msg-types", "四种反馈类型与 Loading 加载态", "点击按钮从顶部滑入 9px 12px 悬浮胶囊（16px 实心图标或 GPU 旋转 Loading 图标），3.0s 自动过期或点击立即关闭。", "st.feedback.message.push_timed(NoticeKind::Success, \"This is a success message\", tx);\nst.feedback.message.push_timed_with_duration(NoticeKind::Loading, \"Action in progress..\", 2.5, tx);", d1),
        CodeBoxSpec::new("msg-duration", "自定义延时、原地更新与全部销毁", "支持自定义 duration（0s 永不自动关闭）、push_or_update 按 key 原地更新消息状态与内容，以及 destroy_all 清空队列。", "st.feedback.message.push_or_update(\"updatable\", NoticeKind::Loading, \"Loading...\", 0.0, tx);\nst.feedback.message.push_or_update(\"updatable\", NoticeKind::Success, \"Loaded!\", 3.0, tx);", d2),
    ];
    msg_demos.extend(message_extra_boxes(cx));

    render_doc_page(
        meta, s, cx, true,
        msg_demos,
        vec![
            ApiRow::new("MessageState::push_timed", "压入定时全局提示（默认 3.0s 自动过期）", "(&mut self, NoticeKind, impl Into<String>, &mut Tx)", "3.0s"),
            ApiRow::new("push_timed_with_duration", "自定义自动关闭秒数（0.0 表示不自动关闭）", "(NoticeKind, content, f64, &mut Tx)", "-"),
            ApiRow::new("push_or_update", "按唯一 key 插入或原地更新现有提示", "(key, NoticeKind, content, f64, &mut Tx)", "-"),
            ApiRow::new("NoticeKind", "提示类型（含 GPU 旋转 Loading）", "Success | Info | Warning | Error | Loading", "-"),
            ApiRow::new("set_max_count / destroy_all", "限制最大并发数 / 销毁全部提示", "usize / (&mut self)", "5"),
        ],
        vec![
            TokenRow::new("contentBg", "全局提示胶囊背景色", "Color", "colorBgElevated"),
            TokenRow::new("contentPadding", "提示胶囊内边距", "(f32, f32)", "9px 12px"),
            TokenRow::new("DEFAULT_DURATION_SECS", "默认自动关闭时长", "f64", "3.0"),
            TokenRow::new("zIndexPopup", "全局提示浮层层级", "i32", "1010"),
        ],
    )
}

fn message_extra_boxes(cx: &UiCtx) -> Vec<CodeBoxSpec> {
    let theme = cx.theme();
    let st = read_demo(cx);

    let d_stack = col()
        .gap(10.0)
        .child(
            row()
                .flex_wrap()
                .gap(12.0)
                .center_y()
                .child(
                    Switch::new("msg-stk-sw", st.msg_stack_enabled)
                        .label("Stack enabled")
                        .on_change(|g: &mut GalleryState| {
                            let mut cfg = (false, 3);
                            mutate_demo(g, |d| {
                                d.msg_stack_enabled = !d.msg_stack_enabled;
                                cfg = (d.msg_stack_enabled, d.msg_stack_threshold);
                            });
                            g.feedback.message.set_stack(cfg.0, cfg.1);
                        })
                        .build(cx),
                )
                .child(text(format!("Stack threshold: {}", st.msg_stack_threshold)).font(theme.font_sm()).color(theme.color_text_secondary)),
        )
        .child(
            row()
                .flex_wrap()
                .gap(8.0)
                .child(
                    Button::new("Push Stacked Message")
                        .key("msg-stk-push")
                        .primary()
                        .on_press_tx(|g: &mut GalleryState, tx| {
                            let mut n = 0;
                            let mut thresh = 3;
                            mutate_demo(g, |d| {
                                d.msg_seq += 1;
                                n = d.msg_seq;
                                thresh = d.msg_stack_threshold.max(3);
                            });
                            g.feedback.message.set_stack(true, thresh);
                            g.feedback.message.open_custom(
                                None,
                                NoticeKind::Info,
                                format!("Message #{n}: Hover stack to expand collapsed messages."),
                                0.0,
                                None,
                                MessageStyle::default(),
                                None,
                                tx,
                            );
                        })
                        .build(cx),
                )
                .child(
                    Button::new("Clear Stack")
                        .key("msg-stk-clr")
                        .on_press(|g: &mut GalleryState| g.feedback.message.destroy_all())
                        .build(cx),
                ),
        );

    let d_then = row()
        .flex_wrap()
        .gap(8.0)
        .child(
            Button::new("Thenable Sequence (Step)")
                .key("msg-then-btn")
                .primary()
                .on_press_tx(|g: &mut GalleryState, tx| {
                    g.feedback.message.push_or_update("thenable-seq", NoticeKind::Loading, "Action in progress..", 0.0, tx);
                    g.feedback.message.push_timed_with_duration(NoticeKind::Success, "Loading finished", 2.0, tx);
                })
                .build(cx),
        )
        .child(
            Button::new("Custom Icon & Style")
                .key("msg-style-btn")
                .on_press_tx(|g: &mut GalleryState, tx| {
                    g.feedback.message.open_custom(
                        Some("msg-custom-sty".into()),
                        NoticeKind::Success,
                        "Custom themed notification pill",
                        3.5,
                        Some(IconSource::from(&antd_rune::icons::SMILE)),
                        MessageStyle {
                            bg: Some(hex(0xF0F5FF)),
                            text_color: Some(hex(0x1D39C4)),
                            border: Some((1.0, hex(0xADC6FF))),
                            top_offset: None,
                        },
                        None,
                        tx,
                    );
                })
                .build(cx),
        );

    vec![
        CodeBoxSpec::new("msg-stack", "消息折叠堆叠 (stack)", "超出阈值自动折叠并展示 +N 计数，悬停平滑展开。", "st.feedback.message.set_stack(true, 3);", d_stack),
        CodeBoxSpec::new("msg-thenable", "链式进度与自定义样式", "支持同 key 原地切换、IconSource 自定义图标与 MessageStyle 背景/文字/边框覆盖。", "st.feedback.message.open_custom(..., custom_icon, style, None, tx);", d_then),
    ]
}
