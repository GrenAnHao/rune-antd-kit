//! Canvas container & multi-window routing interactive demos for `Notification`.

use antd_rune::icons::{self, AntIcon};
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
#[cfg(not(target_arch = "wasm32"))]
use rune::SharedWindowSpec;
use rune::{Cx, El, col, el, row, text};

use super::notification_desktop_demos::{
    LEFT_CANVAS_TOKEN, RIGHT_CANVAS_TOKEN, WIN2_CANVAS_TOKEN, WIN2_KEY, make_veto_ask,
};
use crate::state::GalleryState;

pub(super) fn build_canvas_window_demo(
    s: &GalleryState,
    cx: &UiCtx,
    is_zh: bool,
    two_cols: bool,
) -> El {
    let theme = cx.theme();
    let show_dt = s.desktop.notice_show_datetime;
    let veto = s.desktop.notice_ask_veto_cancel;

    let canvas_panel = |token: &'static str, title: &'static str, pl: NotificationPlacement, is_right: bool| {
        let header = row()
            .w_full()
            .flex_wrap()
            .gap(8.0)
            .center_y()
            .justify_between()
            .child(
                text(title)
                    .font(theme.font_strong())
                    .color(theme.color_text),
            )
            .child(
                row()
                    .flex_wrap()
                    .gap(6.0)
                    .child(
                        Button::new(if is_right { "Warning" } else { "Success" })
                            .key(format!("dgr-cvs-pop-{token}"))
                            .size(ComponentSize::Small)
                            .primary()
                            .on_press_tx(move |st: &mut GalleryState, tx| {
                                let spec = if is_right {
                                    NotificationSpec::warning(
                                        "Canvas B Alert",
                                        "仅投递给 Right Canvas 的告警消息。",
                                    )
                                } else {
                                    NotificationSpec::success(
                                        "Canvas A Task",
                                        "仅投递给 Left Canvas 的异步任务完成通知。",
                                    )
                                }
                                .placement(pl)
                                .show_date_time(show_dt);
                                st.feedback.notification.open_in_canvas(token, spec, tx);
                            })
                            .build(cx),
                    )
                    .child(
                        Button::new(if is_right { "Fatal" } else { "Ask" })
                            .key(format!("dgr-cvs-sp-{token}"))
                            .size(ComponentSize::Small)
                            .danger(is_right)
                            .on_press_tx(move |st: &mut GalleryState, tx| {
                                let spec = if is_right {
                                    NotificationSpec::fatal(
                                        "Canvas Fatal",
                                        "容器内常驻 Fatal 卡片，不溢出到外层。",
                                    )
                                } else {
                                    make_veto_ask("Canvas Ask", "容器内交互 Ask 确认框。", veto)
                                        .on_confirm(|st: &mut GalleryState, tx| {
                                            st.desktop.push_notice_log("Canvas A Ask -> Confirmed");
                                            st.feedback.message.push_timed(
                                                NoticeKind::Success,
                                                "Canvas A Confirmed",
                                                tx,
                                            );
                                        })
                                }
                                .placement(pl)
                                .show_date_time(show_dt);
                                st.feedback.notification.open_in_canvas(token, spec, tx);
                            })
                            .build(cx),
                    )
                    .child(
                        Button::new("Clear")
                            .key(format!("dgr-cvs-clr-{token}"))
                            .size(ComponentSize::Small)
                            .on_press(move |st: &mut GalleryState| {
                                st.feedback.notification.clear_canvas(token);
                            })
                            .build(cx),
                    ),
            );

        let meta_strip = col()
            .w_full()
            .gap(2.0)
            .child(
                text(format!("Token = \"{token}\" · Placement = {pl:?}"))
                    .font(theme.font_sm())
                    .color(theme.color_text_secondary),
            )
            .child(
                text(if is_zh {
                    "容器内通知严格按 Token 隔离并裁剪在圆角边界内。"
                } else {
                    "Scoped notifications stay isolated and clipped inside container bounds."
                })
                .font(theme.font_sm())
                .color(theme.color_text_tertiary)
                .wrap(),
            );

        let body = el()
            .w_full()
            .h(430.0)
            .fill(theme.color_fill_alter)
            .border(1.0, theme.color_border)
            .radius(theme.border_radius_lg);

        let wrapped = s
            .feedback
            .notification
            .wrap_canvas(token, body, |st: &mut GalleryState, id| {
                st.feedback.notification.dismiss(id);
            })
            .placement(pl)
            .max_card_width(310.0)
            .radius(theme.border_radius_lg)
            .show_clear_bar(true)
            .right_click_clear(true)
            .on_clear(|st: &mut GalleryState, tok| st.feedback.notification.clear_canvas(tok))
            .build(cx);

        col()
            .grow(1.0)
            .flex_basis(0.0)
            .min_w(0.0)
            .gap(8.0)
            .child(header)
            .child(meta_strip)
            .child(wrapped)
    };

    let c_left = canvas_panel(
        LEFT_CANVAS_TOKEN,
        "Canvas Left (TopRight)",
        NotificationPlacement::TopRight,
        false,
    );
    let c_right = canvas_panel(
        RIGHT_CANVAS_TOKEN,
        "Canvas Right (BottomLeft)",
        NotificationPlacement::BottomLeft,
        true,
    );

    let canvases = if two_cols {
        row().w_full().min_w(0.0).gap(14.0).child(c_left).child(c_right)
    } else {
        col().w_full().min_w(0.0).gap(14.0).child(c_left).child(c_right)
    };

    let window_controls = col()
        .w_full()
        .padding(14.0)
        .gap(10.0)
        .radius(theme.border_radius_lg)
        .fill(theme.color_bg_container)
        .border(1.0, theme.color_border_secondary)
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(8.0)
                .center_y()
                .child(AntIcon::new(&icons::BELL).size(18.0).color(theme.primary.base).build(cx))
                .child(
                    text(if is_zh {
                        "指定独立 Window 弹出 (SharedWindowSpec / Notification Window 2)"
                    } else {
                        "Designated Window Routing (SharedWindowSpec / Notification Window 2)"
                    })
                    .font(theme.font_strong())
                    .color(theme.color_text),
                ),
        )
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(8.0)
                .child(
                    Button::new(if s.desktop.notice_secondary_open {
                        if is_zh { "聚焦独立通知窗口" } else { "Focus Secondary Window" }
                    } else if is_zh {
                        "打开独立通知窗口 (New Window)"
                    } else {
                        "Open Secondary Window"
                    })
                    .key("dgr-open-win2-btn")
                    .primary()
                    .on_press_tx(|st: &mut GalleryState, tx| {
                        #[cfg(target_arch = "wasm32")]
                        {
                            let is_zh = is_zh_cn_tag(st.locale.lang_tag());
                            st.desktop.notice_secondary_open = false;
                            let (title, desc) = if is_zh {
                                (
                                    "Web 端暂不支持独立 OS 窗口",
                                    "浏览器沙箱不允许打开独立的原生子通知窗口；请使用主窗口或左侧/右侧 Canvas 容器体验隔离路由。",
                                )
                            } else {
                                (
                                    "Secondary OS Windows Unavailable on Web",
                                    "Browsers cannot spawn independent native child notification windows; use the main window or Canvas containers for scoped routing.",
                                )
                            };
                            st.feedback.notification.open_in_window(
                                "main",
                                NotificationSpec::info(title, desc).show_date_time(true),
                                tx,
                            );
                        }
                        #[cfg(not(target_arch = "wasm32"))]
                        if st.desktop.notice_secondary_open {
                            tx.focus_window(WIN2_KEY);
                        } else {
                            st.desktop.notice_secondary_open = true;
                            let spec = SharedWindowSpec::new(
                                WIN2_KEY,
                                "Ant Design Rune — Notification Window 2",
                                (680.0, 520.0),
                                notification_secondary_window_view,
                            )
                            .on_close(|s, _| {
                                s.desktop.notice_secondary_open = false;
                            });
                            tx.open_shared_window(spec);
                        }
                    })
                    .build(cx),
                )
                .child(
                    Button::new(if is_zh { "向 Window 2 弹出通知" } else { "Push to Window 2" })
                        .key("dgr-push-win2-btn")
                        .on_press_tx(move |st: &mut GalleryState, tx| {
                            st.feedback.notification.open_in_window(
                                WIN2_KEY,
                                NotificationSpec::success(
                                    "Routed to Window 2",
                                    "此通知通过 NotificationTarget::WindowKey(\"ntf-demo-window\") 仅在独立次级窗口显示。",
                                )
                                .show_date_time(show_dt),
                                tx,
                            );
                        })
                        .build(cx),
                )
                .child(
                    Button::new(if is_zh { "向主窗口弹出通知" } else { "Push to Main Window" })
                        .key("dgr-push-main-btn")
                        .on_press_tx(move |st: &mut GalleryState, tx| {
                            st.feedback.notification.open_in_window(
                                "main",
                                NotificationSpec::info(
                                    "Routed to Main Window",
                                    "通过 WindowKey(\"main\") 精准投递给主窗口。",
                                )
                                .show_date_time(show_dt),
                                tx,
                            );
                        })
                        .build(cx),
                )
                .child(
                    Button::new(if is_zh { "清空 Window 2" } else { "Clear Window 2" })
                        .key("dgr-clr-win2-btn")
                        .on_press(|st: &mut GalleryState| {
                            st.feedback.notification.clear_window(Some(WIN2_KEY));
                        })
                        .build(cx),
                ),
        );

    col()
        .w_full()
        .min_w(0.0)
        .gap(14.0)
        .child(canvases)
        .child(window_controls)
}

/// Live secondary OS window view (`SharedWindowSpec`) displaying only notifications
/// targeted at `WindowKey("ntf-demo-window")` and its own Canvas.
pub fn notification_secondary_window_view(s: &GalleryState, cx: &mut Cx<GalleryState>) -> El {
    let theme = s.theme().with_viewport(cx.window_size().0.max(320.0));
    configure_cx(cx, &theme);
    let ui_ctx = UiCtx::new(
        theme,
        s.locale.clone(),
        s.store.clone(),
        std::rc::Rc::clone(&s.host),
    )
    .with_window_key_opt(cx.window_key());
    let ui = &ui_ctx;
    let theme = ui.theme();
    let is_zh = is_zh_cn_tag(ui.locale().lang_tag());

    s.feedback.notification.render(ui, |st: &mut GalleryState, id| {
        st.feedback.notification.dismiss(id);
    });

    let win2_canvas_inner = col()
        .w_full()
        .h(210.0)
        .padding(16.0)
        .gap(8.0)
        .radius(theme.border_radius_lg)
        .fill(theme.color_fill_alter)
        .border(1.0, theme.color_border)
        .child(
            text("Window 2 Inner Canvas (Token = \"ntf-win2-canvas\")")
                .font(theme.font_strong())
                .color(theme.color_text),
        )
        .child(
            text(if is_zh {
                "次级窗口也拥有完全独立的 NotificationContainer 与 WindowKey 通知通道。"
            } else {
                "Secondary window has its own isolated Canvas and WindowKey notification streams."
            })
            .font(theme.font_sm())
            .color(theme.color_text_secondary)
            .wrap(),
        );

    let win2_canvas = s
        .feedback
        .notification
        .wrap_canvas(WIN2_CANVAS_TOKEN, win2_canvas_inner, |st: &mut GalleryState, id| {
            st.feedback.notification.dismiss(id);
        })
        .placement(NotificationPlacement::BottomRight)
        .max_card_width(300.0)
        .radius(theme.border_radius_lg)
        .build(ui);

    let body = col()
        .key("dgr-win2-root")
        .w_full()
        .h_full()
        .padding(20.0)
        .gap(14.0)
        .fill(theme.color_bg_container)
        .child(
            text(if is_zh {
                "独立通知目标窗口 (window_key = \"ntf-demo-window\")"
            } else {
                "Dedicated Target Window (window_key = \"ntf-demo-window\")"
            })
            .font(theme.heading(4))
            .color(theme.color_text),
        )
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(8.0)
                .child(
                    Button::new("Win2 Info")
                        .key("dgr-w2-info")
                        .primary()
                        .on_press_tx(|st: &mut GalleryState, tx| {
                            st.feedback.notification.open_in_window(
                                WIN2_KEY,
                                NotificationSpec::info(
                                    "Window 2 Notice",
                                    "仅在独立次级窗口中弹出的 Notification 卡片。",
                                )
                                .show_date_time(true),
                                tx,
                            );
                        })
                        .build(ui),
                )
                .child(
                    Button::new("Win2 Ask")
                        .key("dgr-w2-ask")
                        .on_press_tx(|st: &mut GalleryState, tx| {
                            st.feedback.notification.open_in_window(
                                WIN2_KEY,
                                NotificationSpec::ask("Window 2 Ask", "点击 Confirm 将反向推送到主窗口！")
                                    .on_confirm(|st: &mut GalleryState, tx| {
                                        st.feedback.notification.open_in_window(
                                            "main",
                                            NotificationSpec::success(
                                                "From Window 2",
                                                "次级窗口 Ask 确认已投递至主窗口！",
                                            )
                                            .show_date_time(true),
                                            tx,
                                        );
                                    }),
                                tx,
                            );
                        })
                        .build(ui),
                )
                .child(
                    Button::new("Push to Win2 Canvas")
                        .key("dgr-w2-cvs")
                        .on_press_tx(|st: &mut GalleryState, tx| {
                            st.feedback.notification.open_in_canvas(
                                WIN2_CANVAS_TOKEN,
                                NotificationSpec::warning(
                                    "Win2 Canvas",
                                    "仅出现在次级窗口内部 Canvas 中。",
                                )
                                .show_date_time(true),
                                tx,
                            );
                        })
                        .build(ui),
                )
                .child(
                    Button::new("Pop Desktop Overlay")
                        .key("dgr-w2-desk")
                        .on_press_tx(|st: &mut GalleryState, tx| {
                            st.feedback.notification.open_desktop(
                                NotificationSpec::success(
                                    "From Window 2",
                                    "从独立次级窗口唤起的 OS 桌面悬浮提示！",
                                )
                                .placement(st.desktop.notice_desktop_placement)
                                .show_date_time(true),
                                tx,
                            );
                        })
                        .build(ui),
                ),
        )
        .child(win2_canvas);

    AntApp::new(body).build(ui)
}
