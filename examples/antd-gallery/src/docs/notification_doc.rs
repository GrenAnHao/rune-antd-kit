//! Dedicated 1:1 Official Ant Design v6 documentation for `Notification`.

use antd_rune::prelude::*;
use rune::{El, col, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::docs::{mutate_doc, read_doc};
use crate::state::GalleryState;

const SLOT_SLUG: &str = "notification";

#[derive(Clone)]
struct NotificationDocState {
    ntf_update_step: usize,
    ntf_stack_enabled: bool,
    ntf_stack_threshold: usize,
}

impl Default for NotificationDocState {
    fn default() -> Self {
        Self {
            ntf_update_step: 0,
            ntf_stack_enabled: false,
            ntf_stack_threshold: 3,
        }
    }
}

fn read_demo(cx: &UiCtx) -> NotificationDocState {
    read_doc(cx, "state")
}

fn mutate_demo(st: &mut GalleryState, f: impl FnOnce(&mut NotificationDocState)) {
    mutate_doc::<NotificationDocState>(st, SLOT_SLUG, "state", f);
}

pub fn render(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let d1 = row()
        .flex_wrap()
        .gap(10.0)
        .child(Button::new("Success").key("ntf-ok").primary().on_press_tx(|st: &mut GalleryState, tx| st.feedback.notification.open_timed(NoticeKind::Success, "发布成功", "集群灰度节点已全部切换至 Ant Design Rune 正式流量。", tx)).build(cx))
        .child(Button::new("Info").key("ntf-info").on_press_tx(|st: &mut GalleryState, tx| st.feedback.notification.open_timed(NoticeKind::Info, "系统提示", "Design Token 色彩空间已同步为线性 sRGB。", tx)).build(cx))
        .child(Button::new("Warning").key("ntf-warn").on_press_tx(|st: &mut GalleryState, tx| st.feedback.notification.open_timed(NoticeKind::Warning, "配额预警", "GPU 渲染缓冲池已使用 82%。", tx)).build(cx))
        .child(Button::new("Error").key("ntf-err").danger(true).on_press_tx(|st: &mut GalleryState, tx| st.feedback.notification.open_timed(NoticeKind::Error, "连接超时", "上游遥测网关响应超过 500ms 阈值。", tx)).build(cx));

    let place_btn = |key: &'static str, lbl: &'static str, pl: NotificationPlacement| {
        Button::new(lbl)
            .key(key)
            .size(ComponentSize::Small)
            .on_press_tx(move |st: &mut GalleryState, tx| {
                st.feedback.notification.open_placed(NoticeKind::Info, pl, format!("Notification {lbl}"), "Notification positioned at the selected edge.", 4.5, tx);
            })
            .build(cx)
    };
    let d2 = col()
        .gap(10.0)
        .child(row().flex_wrap().gap(8.0).child(place_btn("ntf-pl-tl", "topLeft", NotificationPlacement::TopLeft)).child(place_btn("ntf-pl-t", "top", NotificationPlacement::Top)).child(place_btn("ntf-pl-tr", "topRight", NotificationPlacement::TopRight)))
        .child(row().flex_wrap().gap(8.0).child(place_btn("ntf-pl-bl", "bottomLeft", NotificationPlacement::BottomLeft)).child(place_btn("ntf-pl-b", "bottom", NotificationPlacement::Bottom)).child(place_btn("ntf-pl-br", "bottomRight", NotificationPlacement::BottomRight)));

    let d3 = row()
        .flex_wrap()
        .gap(10.0)
        .child(
            Button::new("Show Progress Bar")
                .key("ntf-prog-btn")
                .primary()
                .on_press_tx(|st: &mut GalleryState, tx| {
                    st.feedback.notification.open_with_progress(NoticeKind::Success, NotificationPlacement::TopRight, "Auto-Close Progress", "底部进度条实时展示剩余 4.5s 自动关闭倒计时。", 4.5, tx);
                })
                .build(cx),
        )
        .child(
            Button::new("Never Auto Close (0s)")
                .key("ntf-persist-btn")
                .on_press_tx(|st: &mut GalleryState, tx| {
                    st.feedback.notification.open_placed(NoticeKind::Warning, NotificationPlacement::TopRight, "Persistent Notification", "duration = 0.0 不会自动关闭，请点击右上角关闭按钮。", 0.0, tx);
                })
                .build(cx),
        )
        .child(
            Button::new("Update Keyed Notice")
                .key("ntf-update-btn")
                .on_press_tx(|st: &mut GalleryState, tx| {
                    let mut step = 0;
                    mutate_demo(st, |d| { d.ntf_update_step = (d.ntf_update_step + 1) % 2; step = d.ntf_update_step; });
                    if step == 1 {
                        st.feedback.notification.open_or_update("sync-task", NoticeKind::Loading, NotificationPlacement::TopRight, "Synchronizing...", "正在同步远端配置快照，再次点击原地更新为完成态。", 0.0, tx);
                    } else {
                        st.feedback.notification.open_or_update("sync-task", NoticeKind::Success, NotificationPlacement::TopRight, "Sync Completed", "同一 key 的通知卡片已原地切换为成功状态！", 4.5, tx);
                    }
                })
                .build(cx),
        )
        .child(Button::new("Destroy All").key("ntf-clear-btn").danger(true).on_press(|st: &mut GalleryState| st.feedback.notification.destroy_all()).build(cx));

    let mut ntf_demos = vec![
        CodeBoxSpec::new("ntf-basic", "带有图标的通知提醒框", "宽度 384px、内边距 20px 24px、24px 状态图标，支持文字拖选与 4.5s 自动关闭。", "st.feedback.notification.open_timed(NoticeKind::Success, \"发布成功\", \"集群灰度节点已全部就绪。\", tx);", d1),
        CodeBoxSpec::new("ntf-placement", "六方位弹出位置 (Placement)", "支持 top / topLeft / topRight / bottom / bottomLeft / bottomRight 六个独立停靠方位与对应方向滑入过渡。", "st.feedback.notification.open_placed(NoticeKind::Info, NotificationPlacement::BottomLeft, \"Title\", \"Desc\", 4.5, tx);", d2),
        CodeBoxSpec::new("ntf-progress", "进度条、常驻通知与原地更新", "支持 showProgress 自动关闭倒计时条、duration = 0 常驻通知、open_or_update 按 key 原地更新。", "st.feedback.notification.open_with_progress(NoticeKind::Success, NotificationPlacement::TopRight, \"Title\", \"Desc\", 4.5, tx);", d3).ribbon("5.18.0"),
    ];
    ntf_demos.extend(notification_extra_boxes(cx));
    ntf_demos.extend(crate::docs::notification_desktop_demos::notification_desktop_boxes(s, cx));

    render_doc_page(
        meta, s, cx, true,
        ntf_demos,
        vec![
            ApiRow::new("open_timed / open_placed", "弹出定时通知（可指定 6 方位与延时）", "(NoticeKind, NotificationPlacement, title, desc, f64, &mut Tx)", "TopRight / 4.5s"),
            ApiRow::new("open_with_progress", "弹出带底部倒计时进度条的通知卡片", "(NoticeKind, NotificationPlacement, title, desc, f64, &mut Tx)", "-"),
            ApiRow::new("open_or_update", "按唯一 key 插入或原地更新通知卡片", "(key, NoticeKind, placement, title, desc, f64, &mut Tx)", "-"),
            ApiRow::new("dismiss / destroy_all", "关闭单条或清空全部通知", "(&mut self, u64) / (&mut self)", "-"),
            ApiRow::new("NotificationTarget", "投递目标路由（Window / WindowKey / Canvas / Desktop）", "NotificationTarget", "Window"),
            ApiRow::new("NotificationContainer", "指定 Token 的局部裁剪画布通知容器（Growl.Token）", "(token, &NotificationState, child)", "-"),
            ApiRow::new("DesktopNotificationHost", "OS 级透明置顶桌面浮窗宿主（GrowlWindow）", "from_app_handle / headless", "None"),
            ApiRow::new("NotificationSpec::{fatal, ask, growl}", "扩展预设、时间戳、栈序与关闭拦截钩子", "(title, desc)", "-"),
        ],
        vec![
            TokenRow::new("width", "通知卡片标准宽度", "f32", "384.0"),
            TokenRow::new("notificationPadding", "通知卡片内边距", "(f32, f32)", "20px 24px"),
            TokenRow::new("notificationIconSize", "通知状态图标尺寸", "f32", "24.0"),
            TokenRow::new("zIndexPopup", "通知浮层层级", "i32", "1050"),
        ],
    )
}

fn notification_extra_boxes(cx: &UiCtx) -> Vec<CodeBoxSpec> {
    let theme = cx.theme();
    let st = read_demo(cx);

    let d_btn_icon = row()
        .flex_wrap()
        .gap(8.0)
        .child(
            Button::new("With Action Button")
                .key("ntf-with-btn")
                .primary()
                .on_press_tx(|g: &mut GalleryState, tx| {
                    let actions = Slot::render(|bcx| {
                        row()
                            .gap(8.0)
                            .child(Button::new("Destroy All").key("ntf-act-da").size(ComponentSize::Small).link_btn().on_press(|s: &mut GalleryState| s.feedback.notification.destroy_all()).build(bcx))
                            .child(Button::new("Confirm").key("ntf-act-ok").size(ComponentSize::Small).primary().on_press(|s: &mut GalleryState| s.feedback.notification.dismiss_by_key("ntf-with-btn-key")).build(bcx))
                    });
                    g.feedback.notification.open_entry(
                        NotificationSpec::new(NoticeKind::Info, "Notification Title", "Custom footer buttons and pause-on-hover countdown.")
                            .key("ntf-with-btn-key")
                            .duration(6.0)
                            .show_progress(true)
                            .pause_on_hover(true)
                            .actions(actions),
                        tx,
                    );
                })
                .build(cx),
        )
        .child(
            Button::new("Custom Icon")
                .key("ntf-cicon-btn")
                .on_press_tx(|g: &mut GalleryState, tx| {
                    g.feedback.notification.open_entry(
                        NotificationSpec::new(NoticeKind::Info, "Custom Smile Icon", "Custom IconSource rendered with theme primary hue.")
                            .icon(IconSource::from(&antd_rune::icons::SMILE)),
                        tx,
                    );
                })
                .build(cx),
        )
        .child(
            Button::new("Pause vs No-Pause Progress")
                .key("ntf-pause-btn")
                .on_press_tx(|g: &mut GalleryState, tx| {
                    g.feedback.notification.open_entry(
                        NotificationSpec::new(NoticeKind::Success, "Pause on Hover = true", "Hovering this card pauses countdown progress.")
                            .duration(5.0)
                            .show_progress(true)
                            .pause_on_hover(true),
                        tx,
                    );
                })
                .build(cx),
        );

    let d_stack = col()
        .gap(10.0)
        .child(
            row()
                .gap(10.0)
                .center_y()
                .child(
                    Switch::new("ntf-stk-sw", st.ntf_stack_enabled)
                        .label("Stack enabled")
                        .on_change(|g: &mut GalleryState| {
                            let mut cfg = (false, 3);
                            mutate_demo(g, |d| {
                                d.ntf_stack_enabled = !d.ntf_stack_enabled;
                                cfg = (d.ntf_stack_enabled, d.ntf_stack_threshold);
                            });
                            g.feedback.notification.set_stack(cfg.0, cfg.1);
                        })
                        .build(cx),
                )
                .child(text(format!("Threshold: {}", st.ntf_stack_threshold)).font(theme.font_sm()).color(theme.color_text_secondary)),
        )
        .child(
            row().child(
                Button::new("Open the notification box")
                    .key("ntf-stk-open")
                    .primary()
                    .on_press_tx(|g: &mut GalleryState, tx| {
                        let mut thresh = 3;
                        mutate_demo(g, |d| {
                            thresh = d.ntf_stack_threshold.max(3);
                        });
                        g.feedback.notification.set_stack(true, thresh);
                        g.feedback.notification.open_placed(
                            NoticeKind::Info,
                            NotificationPlacement::TopRight,
                            "Notification Title",
                            "Hover notification stack to expand cards.",
                            0.0,
                            tx,
                        );
                    })
                    .build(cx),
            ),
        );

    vec![
        CodeBoxSpec::new("ntf-with-btn", "自定义按钮、图标与悬停暂停进度", "支持 actions Slot、自定义 IconSource 以及悬停自动冻结倒计时（离开后精准续时）。", "NotificationSpec::new(...).show_progress(true).pause_on_hover(true).actions(btn_slot)", d_btn_icon),
        CodeBoxSpec::new("ntf-stack", "堆叠折叠模式 (stack)", "超出阈值自动压缩堆叠并提示折叠计数，悬停平滑展开全部通知卡片。", "st.feedback.notification.set_stack(true, 3);", d_stack),
    ]
}
