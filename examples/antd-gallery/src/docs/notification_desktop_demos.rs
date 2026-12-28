//! Interactive Desktop extensions for `Notification`:
//! Extended modes (`Fatal`, `Ask`, `ShowDateTime`, `ShowMode`, `Transition`), real OS Desktop
//! Overlay (`DesktopNotificationHost`), clipped `NotificationContainer` Canvases, and
//! multi-window routing via `SharedWindowSpec`.

use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use rune::{El, col, row, text};

use crate::code_box::CodeBoxSpec;
use crate::state::GalleryState;

pub(super) const LEFT_CANVAS_TOKEN: &str = "ntf-canvas-left";
pub(super) const RIGHT_CANVAS_TOKEN: &str = "ntf-canvas-right";
pub(super) const WIN2_KEY: &str = "ntf-demo-window";
pub(super) const WIN2_CANVAS_TOKEN: &str = "ntf-win2-canvas";

fn apply_demo_opts(
    mut spec: NotificationSpec,
    ds: &crate::desktop_docs::state::DesktopShowcaseState,
) -> NotificationSpec {
    spec = spec
        .transition(ds.notice_transition)
        .show_date_time(ds.notice_show_datetime)
        .close_on_hover(ds.notice_close_on_hover);
    spec
}

pub(super) fn make_veto_ask(title: &str, desc: &str, veto_cancel: bool) -> NotificationSpec {
    NotificationSpec::ask(title, desc).on_before_close(move |confirmed| !veto_cancel || confirmed)
}

/// Returns the 3 Tier-2 Desktop extension demos appended directly to the `Notification` doc page.
pub fn notification_desktop_boxes(s: &GalleryState, cx: &UiCtx) -> Vec<CodeBoxSpec> {
    let theme = cx.theme();
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let ds = &s.desktop;
    let scr = theme.screens();

    let d_window = build_window_modes_demo(s, cx, is_zh);
    let d_desktop = build_desktop_overlay_demo(s, cx, is_zh);
    let d_canvas_win =
        super::notification_canvas_window_demo::build_canvas_window_demo(s, cx, is_zh, scr.md);

    let active_win = s
        .feedback
        .notification
        .count_for_target(&NotificationTarget::Window);
    let active_desk = s
        .feedback
        .notification
        .count_for_target(&NotificationTarget::Desktop);
    let active_left = s
        .feedback
        .notification
        .count_for_target(&NotificationTarget::Canvas(LEFT_CANVAS_TOKEN.to_owned()));
    let active_right = s
        .feedback
        .notification
        .count_for_target(&NotificationTarget::Canvas(RIGHT_CANVAS_TOKEN.to_owned()));
    let active_win2 = s
        .feedback
        .notification
        .count_for_target(&NotificationTarget::WindowKey(WIN2_KEY.to_owned()));

    let status_strip = row()
        .w_full()
        .flex_wrap()
        .gap(8.0)
        .center_y()
        .child(Tag::new(format!("Window: {active_win}")).color(TagColor::Processing).build(cx))
        .child(Tag::new(format!("Desktop: {active_desk}")).color(TagColor::Success).build(cx))
        .child(
            Tag::new(format!("Canvas L/R: {active_left}/{active_right}"))
                .color(TagColor::Warning)
                .build(cx),
        )
        .child(
            Tag::new(format!(
                "Window 2 ({}): {active_win2}",
                if ds.notice_secondary_open { "Open" } else { "Closed" }
            ))
            .color(if ds.notice_secondary_open {
                TagColor::Processing
            } else {
                TagColor::Default
            })
            .build(cx),
        );

    vec![
        CodeBoxSpec::new(
            "ntf-desktop-modes",
            if is_zh {
                "增强模式与交互（Fatal / Ask / 时间戳 / 栈序）"
            } else {
                "Enhanced Modes & Interactions (Fatal / Ask / DateTime / Ordering)"
            },
            if is_zh {
                "完整支持 Info / Success / Warning / Error / Ask / Fatal 六态、Prepend/Append 栈序、9 种滑入过渡、yyyy/MM/dd HH:mm:ss 本地时间戳、悬停显隐关闭按钮及 ActionBeforeClose 关闭否决。"
            } else {
                "Supports Info/Success/Warning/Error/Ask/Fatal variants, Prepend/Append ordering, 9 transitions, local yyyy/MM/dd HH:mm:ss timestamps, hover close button, and ActionBeforeClose close veto."
            },
            "st.feedback.notification.set_show_mode(NotificationShowMode::Prepend);\nst.feedback.notification.open_entry(\n    NotificationSpec::ask(\"Confirm Action\", \"Proceed?\")\n        .on_before_close(|confirmed| confirmed)\n        .on_confirm(|st, tx| { ... }),\n    tx,\n);",
            col().w_full().min_w(0.0).gap(12.0).child(status_strip).child(d_window),
        )
        .full_width(true)
        .ribbon("Desktop"),
        CodeBoxSpec::new(
            "ntf-desktop-overlay",
            if is_zh {
                "桌面级浮动通知 (Desktop OS Overlay)"
            } else {
                "Desktop OS Floating Overlay"
            },
            if is_zh {
                "基于 Rune 透明置顶无焦点原生 OverlaySpec，自动锚定系统 WorkArea（避让任务栏）、非卡片区域穿透鼠标、无通知时自动隐藏并释放 GPU 表面。"
            } else {
                "Backed by native transparent, topmost, non-activating Rune OverlaySpec anchored to OS work_area with click-through regions and automatic GPU surface release when empty."
            },
            "st.feedback.notification.open_desktop(\n    NotificationSpec::success(\"Desktop Alert\", \"Anchored to OS work_area!\")\n        .placement(NotificationPlacement::TopRight),\n    tx,\n);",
            d_desktop,
        )
        .full_width(true)
        .ribbon("Desktop"),
        CodeBoxSpec::new(
            "ntf-canvas-window",
            if is_zh {
                "指定 Canvas 容器与独立 Window 弹出"
            } else {
                "Designated Canvas & Multi-Window Routing"
            },
            if is_zh {
                "NotificationContainer 按 Token 将通知严格裁剪在局部面板内（支持独立位置、ClearAll 栏与右键清空）；UiCtx::window_key() 将通知按 WindowKey 精准投递到独立打开的 SharedWindowSpec 次级窗口。"
            } else {
                "NotificationContainer scopes and clips cards strictly inside arbitrary panels by Token; UiCtx::window_key() routes notifications to dedicated OS windows opened via SharedWindowSpec."
            },
            "NotificationContainer::new(\"canvas-left\", &st.feedback.notification, panel)\n    .placement(NotificationPlacement::TopRight)\n    .show_clear_bar(true)\n    .on_dismiss(|st, id| st.feedback.notification.dismiss(id))\n    .build(cx);",
            d_canvas_win,
        )
        .full_width(true)
        .ribbon("Desktop"),
    ]
}

fn build_window_modes_demo(s: &GalleryState, cx: &UiCtx, is_zh: bool) -> El {
    let theme = cx.theme();
    let ds = &s.desktop;

    let trans_val = match ds.notice_transition {
        NotificationTransition::Right2LeftWithFade => "r2l",
        NotificationTransition::Left2RightWithFade => "l2r",
        NotificationTransition::Bottom2TopWithFade => "b2t",
        NotificationTransition::Fade => "fade",
        _ => "auto",
    };

    let controls = row()
        .w_full()
        .flex_wrap()
        .gap(10.0)
        .center_y()
        .child(
            Segmented::new(
                "dgr-showmode-seg",
                vec![
                    SegmentedOption::new("prepend", "Prepend"),
                    SegmentedOption::new("append", "Append"),
                ],
                if ds.notice_show_mode == NotificationShowMode::Prepend {
                    "prepend"
                } else {
                    "append"
                },
            )
            .on_change(|st: &mut GalleryState, val, _| {
                let m = if val == "prepend" {
                    NotificationShowMode::Prepend
                } else {
                    NotificationShowMode::Append
                };
                st.desktop.notice_show_mode = m;
                st.feedback.notification.set_show_mode(m);
            })
            .build(cx),
        )
        .child(
            Segmented::new(
                "dgr-trans-seg",
                vec![
                    SegmentedOption::new("auto", "Auto"),
                    SegmentedOption::new("r2l", "R->L"),
                    SegmentedOption::new("l2r", "L->R"),
                    SegmentedOption::new("b2t", "B->T"),
                    SegmentedOption::new("fade", "Fade"),
                ],
                trans_val,
            )
            .on_change(|st: &mut GalleryState, val, _| {
                let tr = match val {
                    "r2l" => NotificationTransition::Right2LeftWithFade,
                    "l2r" => NotificationTransition::Left2RightWithFade,
                    "b2t" => NotificationTransition::Bottom2TopWithFade,
                    "fade" => NotificationTransition::Fade,
                    _ => NotificationTransition::Auto,
                };
                st.desktop.notice_transition = tr;
                st.feedback.notification.set_default_transition(tr);
            })
            .build(cx),
        )
        .child(
            row()
                .w_full()
                .min_w(0.0)
                .flex_wrap()
                .gap(12.0)
                .center_y()
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(
                            Switch::new("dgr-sw-datetime", ds.notice_show_datetime)
                                .label(if is_zh { "显示时间" } else { "DateTime" })
                                .on_change(|st: &mut GalleryState| {
                                    st.desktop.notice_show_datetime = !st.desktop.notice_show_datetime;
                                })
                                .build(cx),
                        )
                        .child(
                            text(if is_zh { "显示时间" } else { "DateTime" })
                                .font(theme.font_sm())
                                .color(theme.color_text_secondary),
                        ),
                )
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(
                            Switch::new("dgr-sw-hovclose", ds.notice_close_on_hover)
                                .label(if is_zh { "悬停显示关闭" } else { "CloseOnHover" })
                                .on_change(|st: &mut GalleryState| {
                                    st.desktop.notice_close_on_hover =
                                        !st.desktop.notice_close_on_hover;
                                })
                                .build(cx),
                        )
                        .child(
                            text(if is_zh { "悬停关闭" } else { "CloseOnHover" })
                                .font(theme.font_sm())
                                .color(theme.color_text_secondary),
                        ),
                )
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(
                            Switch::new("dgr-sw-stack", ds.notice_stack_enabled)
                                .label(if is_zh { "折叠栈" } else { "Stack" })
                                .on_change(|st: &mut GalleryState| {
                                    st.desktop.notice_stack_enabled =
                                        !st.desktop.notice_stack_enabled;
                                    st.feedback
                                        .notification
                                        .set_stack(st.desktop.notice_stack_enabled, 2);
                                })
                                .build(cx),
                        )
                        .child(
                            text(if is_zh { "折叠栈" } else { "Stack" })
                                .font(theme.font_sm())
                                .color(theme.color_text_secondary),
                        ),
                )
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(
                            Switch::new("dgr-sw-veto", ds.notice_ask_veto_cancel)
                                .label(if is_zh { "禁止取消Ask" } else { "Veto Cancel" })
                                .on_change(|st: &mut GalleryState| {
                                    st.desktop.notice_ask_veto_cancel =
                                        !st.desktop.notice_ask_veto_cancel;
                                })
                                .build(cx),
                        )
                        .child(
                            text(if is_zh { "禁止取消Ask" } else { "Veto Cancel" })
                                .font(theme.font_sm())
                                .color(theme.color_text_secondary),
                        ),
                ),
        );

    let ds_snap = ds.clone();
    let d_snap2 = ds.clone();
    let d_snap3 = ds.clone();
    let d_snap4 = ds.clone();
    let d_snap5 = ds.clone();
    let d_snap6 = ds.clone();
    let triggers = row()
        .w_full()
        .flex_wrap()
        .gap(8.0)
        .child(
            Button::new("Info")
                .key("dgr-win-info")
                .on_press_tx(move |st: &mut GalleryState, tx| {
                    st.feedback.notification.open_entry(
                        apply_demo_opts(
                            NotificationSpec::info(
                                "Notification Info",
                                "主窗口标准信息提示，带本地 yyyy/MM/dd HH:mm:ss 时间戳。",
                            ),
                            &ds_snap,
                        ),
                        tx,
                    );
                })
                .build(cx),
        )
        .child(
            Button::new("Success")
                .key("dgr-win-success")
                .primary()
                .on_press_tx(move |st: &mut GalleryState, tx| {
                    st.feedback.notification.open_entry(
                        apply_demo_opts(
                            NotificationSpec::success(
                                "Notification Success",
                                "配置校验完成并已应用至所有渲染管线。",
                            ),
                            &d_snap2,
                        ),
                        tx,
                    );
                })
                .build(cx),
        )
        .child(
            Button::new("Warning")
                .key("dgr-win-warn")
                .on_press_tx(move |st: &mut GalleryState, tx| {
                    st.feedback.notification.open_entry(
                        apply_demo_opts(
                            NotificationSpec::warning(
                                "Notification Warning",
                                "工作区缓存命中率低于阈值，建议清理冗余资源。",
                            ),
                            &d_snap3,
                        ),
                        tx,
                    );
                })
                .build(cx),
        )
        .child(
            Button::new("Error")
                .key("dgr-win-err")
                .danger(true)
                .on_press_tx(move |st: &mut GalleryState, tx| {
                    st.feedback.notification.open_entry(
                        apply_demo_opts(
                            NotificationSpec::error(
                                "Notification Error",
                                "无法连接远端遥测服务，已切换为本地离线缓冲。",
                            ),
                            &d_snap4,
                        ),
                        tx,
                    );
                })
                .build(cx),
        )
        .child(
            Button::new("Ask")
                .key("dgr-win-ask")
                .on_press_tx(move |st: &mut GalleryState, tx| {
                    let veto = d_snap5.notice_ask_veto_cancel;
                    let spec = apply_demo_opts(
                        make_veto_ask(
                            if is_zh { "确认覆盖当前工作区？" } else { "Confirm Action?" },
                            if veto {
                                "Veto Cancel 已开启：点击 Cancel / × 将被 ActionBeforeClose 否决，点击 Confirm 方可关闭。"
                            } else {
                                "点击 Confirm 或 Cancel 将分别触发对应回调与日志记录。"
                            },
                            veto,
                        )
                        .on_confirm(|st: &mut GalleryState, tx| {
                            st.desktop.push_notice_log("Window Ask -> Confirmed");
                            st.feedback
                                .message
                                .push_timed(NoticeKind::Success, "Window Ask Confirmed", tx);
                        })
                        .on_cancel(|st: &mut GalleryState, tx| {
                            st.desktop.push_notice_log("Window Ask -> Cancelled");
                            st.feedback
                                .message
                                .push_timed(NoticeKind::Info, "Window Ask Cancelled", tx);
                        }),
                        &d_snap5,
                    );
                    st.feedback.notification.open_entry(spec, tx);
                })
                .build(cx),
        )
        .child(
            Button::new("Fatal")
                .key("dgr-win-fatal")
                .danger(true)
                .on_press_tx(move |st: &mut GalleryState, tx| {
                    st.feedback.notification.open_entry(
                        apply_demo_opts(
                            NotificationSpec::fatal(
                                "Notification Fatal",
                                "严重异常常驻告警（stays_open = true, closable = false），仅可通过 Clear 清理。",
                            ),
                            &d_snap6,
                        ),
                        tx,
                    );
                })
                .build(cx),
        )
        .child(
            Button::new(if is_zh { "清空窗口通知" } else { "Clear Window" })
                .key("dgr-win-clear")
                .on_press(|st: &mut GalleryState| st.feedback.notification.clear_window(None))
                .build(cx),
        );

    col()
        .w_full()
        .min_w(0.0)
        .gap(12.0)
        .child(controls)
        .child(triggers)
        .child(
            text(if is_zh {
                "注：在当前窗口打开多个通知后将鼠标悬停在卡片上可暂停倒计时；打开“禁止取消Ask”可体验 ActionBeforeClose 拦截关闭。"
            } else {
                "Tip: Hover cards to pause timers; toggle 'Veto Cancel' to test ActionBeforeClose vetoing Cancel/Close."
            })
            .font(theme.font_sm())
            .color(theme.color_text_tertiary)
            .wrap(),
        )
}

fn build_desktop_overlay_demo(s: &GalleryState, cx: &UiCtx, is_zh: bool) -> El {
    let theme = cx.theme();
    let ds = &s.desktop;
    let active_pl = ds.notice_desktop_placement;

    let pl_btn = |key: &'static str, lbl: &'static str, pl: NotificationPlacement| {
        Button::new(lbl)
            .key(key)
            .size(ComponentSize::Small)
            .button_type(if active_pl == pl {
                ButtonType::Primary
            } else {
                ButtonType::Default
            })
            .on_press(move |st: &mut GalleryState| {
                st.desktop.notice_desktop_placement = pl;
            })
            .build(cx)
    };

    let pl_row = row()
        .w_full()
        .flex_wrap()
        .gap(8.0)
        .center_y()
        .child(
            text(if is_zh { "桌面锚点方位:" } else { "Desktop Anchor:" })
                .font(theme.font_sm())
                .color(theme.color_text_secondary),
        )
        .child(pl_btn("dgr-desk-tl", "topLeft", NotificationPlacement::TopLeft))
        .child(pl_btn("dgr-desk-t", "top", NotificationPlacement::Top))
        .child(pl_btn("dgr-desk-tr", "topRight", NotificationPlacement::TopRight))
        .child(pl_btn("dgr-desk-bl", "bottomLeft", NotificationPlacement::BottomLeft))
        .child(pl_btn("dgr-desk-b", "bottom", NotificationPlacement::Bottom))
        .child(pl_btn("dgr-desk-br", "bottomRight", NotificationPlacement::BottomRight));

    let veto = ds.notice_ask_veto_cancel;
    let show_dt = ds.notice_show_datetime;
    let hov_close = ds.notice_close_on_hover;
    let desk_btn = |key: &'static str, lbl: &'static str, kind: NoticeKind, primary: bool, danger: bool| {
        let mut b = Button::new(lbl).key(key).danger(danger);
        if primary {
            b = b.primary();
        }
        b.on_press_tx(move |st: &mut GalleryState, tx| {
            let spec = NotificationSpec::new(
                kind,
                format!("Desktop {lbl}"),
                "独立于主窗口的 OS 透明置顶悬浮卡片，鼠标悬停可暂停倒计时，空白区域鼠标穿透。",
            )
            .placement(st.desktop.notice_desktop_placement)
            .show_date_time(show_dt)
            .close_on_hover(hov_close);
            let id = st.feedback.notification.open_desktop(spec, tx);
            st.desktop.push_notice_log(format!("Opened Desktop {lbl} (id={id})"));
        })
        .build(cx)
    };

    let desk_triggers = row()
        .w_full()
        .flex_wrap()
        .gap(8.0)
        .child(desk_btn("dgr-desk-info", "Desktop Info", NoticeKind::Info, false, false))
        .child(desk_btn("dgr-desk-ok", "Desktop Success", NoticeKind::Success, true, false))
        .child(desk_btn("dgr-desk-warn", "Desktop Warning", NoticeKind::Warning, false, false))
        .child(desk_btn("dgr-desk-err", "Desktop Error", NoticeKind::Error, false, true))
        .child(
            Button::new("Desktop Ask")
                .key("dgr-desk-ask")
                .on_press_tx(move |st: &mut GalleryState, tx| {
                    let pl = st.desktop.notice_desktop_placement;
                    let spec = NotificationSpec::ask(
                        if is_zh { "OS 桌面确认询问" } else { "OS Desktop Ask" },
                        if is_zh {
                            "该提示直接在系统桌面角落弹出；点击 Confirm/Cancel 将通过 poll 回传结果并弹出后续通知。"
                        } else {
                            "Pops directly on the OS desktop edge; Confirm/Cancel flows back cleanly via poll."
                        },
                    )
                    .placement(pl)
                    .desktop()
                    .show_date_time(show_dt)
                    .on_before_close(move |confirmed| !veto || confirmed);
                    let id = st.feedback.notification.open_desktop(spec, tx);
                    st.desktop.push_notice_log(format!("Opened Desktop Ask (id={id})"));
                })
                .build(cx),
        )
        .child(
            Button::new("Desktop Fatal")
                .key("dgr-desk-fatal")
                .danger(true)
                .on_press_tx(move |st: &mut GalleryState, tx| {
                    let pl = st.desktop.notice_desktop_placement;
                    let id = st.feedback.notification.open_desktop(
                        NotificationSpec::fatal(
                            "Desktop Fatal",
                            "桌面级常驻致命错误提示，右键或点击 Clear Desktop 清除。",
                        )
                        .placement(pl)
                        .show_date_time(show_dt),
                        tx,
                    );
                    st.desktop.push_notice_log(format!("Opened Desktop Fatal (id={id})"));
                })
                .build(cx),
        )
        .child(
            Button::new(if is_zh { "清空桌面通知" } else { "Clear Desktop" })
                .key("dgr-desk-clear")
                .on_press(|st: &mut GalleryState| {
                    st.feedback.notification.clear_desktop();
                    st.desktop.push_notice_log("Cleared all Desktop overlays");
                })
                .build(cx),
        );

    let preview = s.feedback.notification.render_desktop_preview(
        cx,
        380.0,
        |st: &mut GalleryState, id| st.feedback.notification.dismiss(id),
        Some(|st: &mut GalleryState| st.feedback.notification.clear_desktop()),
    );

    let mut log_col = col()
        .w_full()
        .padding(10.0)
        .gap(4.0)
        .radius(theme.border_radius)
        .fill(theme.color_fill_alter)
        .border(1.0, theme.color_border_secondary)
        .child(
            text(if is_zh {
                "Desktop Overlay 事件日志:"
            } else {
                "Desktop Overlay Event Log:"
            })
            .font(theme.font_strong())
            .color(theme.color_text_secondary),
        );
    if ds.notice_event_log.is_empty() {
        log_col = log_col.child(
            text(if is_zh {
                "暂无事件（点击上方 Desktop 按钮或卡片上的 Confirm/Cancel/Close 按钮）"
            } else {
                "No events yet"
            })
            .font(theme.font_sm())
            .color(theme.color_text_tertiary),
        );
    } else {
        for line in &ds.notice_event_log {
            log_col = log_col.child(
                text(line.clone())
                    .font(theme.font_tabular(theme.font_size_sm))
                    .color(theme.color_text_secondary),
            );
        }
    }

    col()
        .w_full()
        .min_w(0.0)
        .gap(12.0)
        .child(pl_row)
        .child(desk_triggers)
        .child(preview)
        .child(log_col)
}

/// Seeds the `notification-desktop-open` visual snapshot scene directly on the `Notification` doc page.
pub fn seed_notification_desktop_open_scene(s: &mut GalleryState) {
    s.open_doc("notification");
    s.feedback.notification.open_static(
        NotificationSpec::success(
            "Desktop Success",
            "WorkArea transparent topmost overlay preview card.",
        )
        .desktop()
        .placement(NotificationPlacement::TopRight)
        .timestamp_text("2026/12/17 14:30:00"),
    );
    s.feedback.notification.open_static(
        NotificationSpec::ask(
            "Deploy Snapshot?",
            "Confirm or cancel directly on the Desktop overlay.",
        )
        .desktop()
        .placement(NotificationPlacement::TopRight)
        .timestamp_text("2026/12/17 14:30:05"),
    );
    s.feedback.notification.open_static(
        NotificationSpec::success("Canvas A Task", "Scoped cleanly inside ntf-canvas-left.")
            .in_canvas(LEFT_CANVAS_TOKEN)
            .placement(NotificationPlacement::TopRight)
            .timestamp_text("2026/12/17 14:30:10"),
    );
    s.feedback.notification.open_static(
        NotificationSpec::ask("Canvas Ask", "Confirm action inside Left Canvas.")
            .in_canvas(LEFT_CANVAS_TOKEN)
            .placement(NotificationPlacement::TopRight)
            .timestamp_text("2026/12/17 14:30:12"),
    );
    s.feedback.notification.open_static(
        NotificationSpec::warning(
            "Canvas B Alert",
            "Pinned bottom-left inside ntf-canvas-right.",
        )
        .in_canvas(RIGHT_CANVAS_TOKEN)
        .placement(NotificationPlacement::BottomLeft)
        .timestamp_text("2026/12/17 14:30:15"),
    );
    s.feedback.notification.open_static(
        NotificationSpec::fatal(
            "Canvas Fatal",
            "Persistent critical banner inside Right Canvas.",
        )
        .in_canvas(RIGHT_CANVAS_TOKEN)
        .placement(NotificationPlacement::BottomLeft)
        .timestamp_text("2026/12/17 14:30:18"),
    );
}
