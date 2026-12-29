//! Dedicated 1:1 Official Ant Design v6 documentation for `Notification` (12 official demos in
//! 2-column layout + 3 full-width Desktop extension demos).

use antd_rune::prelude::*;
use rune::{El, Shadow, col, row, text};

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
    ntf_stack_seq: usize,
    ntf_max_count: usize,
    ntf_top: f32,
    ntf_bottom: f32,
    ntf_rtl: bool,
    ntf_global_seq: usize,
}

impl Default for NotificationDocState {
    fn default() -> Self {
        Self {
            ntf_update_step: 0,
            ntf_stack_enabled: true,
            ntf_stack_threshold: 3,
            ntf_stack_seq: 0,
            ntf_max_count: 0,
            ntf_top: 24.0,
            ntf_bottom: 24.0,
            ntf_rtl: false,
            ntf_global_seq: 0,
        }
    }
}

fn read_demo(cx: &UiCtx) -> NotificationDocState {
    read_doc(cx, "state")
}

fn mutate_demo(st: &mut GalleryState, f: impl FnOnce(&mut NotificationDocState)) {
    mutate_doc::<NotificationDocState>(st, SLOT_SLUG, "state", f);
}

fn labeled_segmented(cx: &UiCtx, seg: Segmented, a11y_label: &'static str) -> El {
    seg.parts(PartModifiers::new().map_root(move |e, _| e.label(a11y_label)))
        .build(cx)
}

fn semantic_green_parts(dark: bool) -> PartModifiers<NotificationPart> {
    let (bg, border, shadow, title_c, desc_c) = if dark {
        (
            hex(0x162312),
            hex(0x3C8618),
            hex(0x274916),
            hex(0x95DE64),
            hex(0xB7EB8F),
        )
    } else {
        (
            hex(0xF6FFED),
            hex(0x95DE64),
            hex(0xD9F7BE),
            hex(0x237804),
            hex(0x3F6600),
        )
    };
    PartModifiers::new()
        .map_part(NotificationPart::Card, move |e, _| {
            e.fill(bg)
                .border(2.0, border)
                .radius(16.0)
                .box_shadow(Shadow { x: 4.0, y: 4.0, blur: 0.0, color: shadow, ..Shadow::default() })
        })
        .map_part(NotificationPart::Icon, move |e, _| e.color(title_c))
        .map_part(NotificationPart::Title, move |e, _| e.color(title_c))
        .map_part(NotificationPart::Description, move |e, _| e.color(desc_c))
}

fn semantic_red_parts(dark: bool) -> PartModifiers<NotificationPart> {
    let (bg, border, shadow, title_c, desc_c) = if dark {
        (
            hex(0x2A1215),
            hex(0xA61D24),
            hex(0x58181C),
            hex(0xFF7875),
            hex(0xFFA39E),
        )
    } else {
        (
            hex(0xFFF2F0),
            hex(0xFFCCC7),
            hex(0xFFCCC7),
            hex(0xCF1322),
            hex(0x5C0011),
        )
    };
    PartModifiers::new()
        .map_part(NotificationPart::Card, move |e, _| {
            e.fill(bg)
                .border(2.0, border)
                .radius(16.0)
                .box_shadow(Shadow { x: 4.0, y: 4.0, blur: 0.0, color: shadow, ..Shadow::default() })
        })
        .map_part(NotificationPart::Icon, move |e, _| e.color(title_c))
        .map_part(NotificationPart::Title, move |e, _| e.color(title_c))
        .map_part(NotificationPart::Description, move |e, _| e.color(desc_c))
}

fn token_gradient_fill(kind: NoticeKind, dark: bool) -> NotificationFill {
    let (from, to) = match (kind, dark) {
        (NoticeKind::Success, false) => (hex(0xD9F7BE), hex(0xF6FFED)),
        (NoticeKind::Success, true) => (hex(0x1D3712), hex(0x162312)),
        (NoticeKind::Info, false) => (hex(0xBAE0FF), hex(0xE6F4FF)),
        (NoticeKind::Info, true) => (hex(0x112A45), hex(0x111A2C)),
        (NoticeKind::Warning, false) => (hex(0xFFFFB8), hex(0xFEFFE6)),
        (NoticeKind::Warning, true) => (hex(0x443B11), hex(0x2B2111)),
        (NoticeKind::Error, false) => (hex(0xFFCCC7), hex(0xFFF1F0)),
        (NoticeKind::Error, true) => (hex(0x431418), hex(0x2A1215)),
        (NoticeKind::Loading, false) => (hex(0xBAE0FF), hex(0xE6F4FF)),
        (NoticeKind::Loading, true) => (hex(0x112A45), hex(0x111A2C)),
    };
    NotificationFill::linear_gradient(30.0, [(0.0, from), (1.0, to)])
}

pub fn render(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let st = read_demo(cx);
    let is_dark = theme.dark;

    // 1. notif-hooks — Hooks 调用（推荐）
    let hook_btn = |key: &'static str, lbl: &'static str, pl: NotificationPlacement| {
        Button::new(lbl)
            .key(key)
            .primary()
            .on_press_tx(move |g: &mut GalleryState, tx| {
                g.feedback.notification.open_entry(
                    NotificationSpec::new(
                        NoticeKind::Info,
                        format!("Notification {lbl}"),
                        "Hello, Ant Design Rune!",
                    )
                    .placement(pl),
                    tx,
                );
            })
            .build(cx)
    };
    let d_hooks = col()
        .w_full()
        .gap(8.0)
        .child(
            row()
                .flex_wrap()
                .gap(8.0)
                .child(hook_btn("ntf-hk-tl", "topLeft", NotificationPlacement::TopLeft))
                .child(hook_btn("ntf-hk-tr", "topRight", NotificationPlacement::TopRight)),
        )
        .child(Divider::new().margin(8.0).build(cx))
        .child(
            row()
                .flex_wrap()
                .gap(8.0)
                .child(hook_btn("ntf-hk-bl", "bottomLeft", NotificationPlacement::BottomLeft))
                .child(hook_btn("ntf-hk-br", "bottomRight", NotificationPlacement::BottomRight)),
        );

    // 2. notif-duration — 自动关闭的延时
    let d_duration = row()
        .flex_wrap()
        .gap(8.0)
        .child(
            Button::new("Open the notification box (0s)")
                .key("ntf-dur-0")
                .primary()
                .on_press_tx(|g: &mut GalleryState, tx| {
                    g.feedback.notification.open_placed(
                        NoticeKind::Info,
                        NotificationPlacement::TopRight,
                        "Notification Title",
                        "I will never close automatically. This is a purposely very very long description that has many many characters and words.",
                        0.0,
                        tx,
                    );
                })
                .build(cx),
        )
        .child(
            Button::new("Default 4.5s")
                .key("ntf-dur-def")
                .on_press_tx(|g: &mut GalleryState, tx| {
                    g.feedback.notification.open_timed(
                        NoticeKind::Info,
                        "Default 4.5s Duration",
                        "This notification closes automatically after 4.5 seconds.",
                        tx,
                    );
                })
                .build(cx),
        );

    // 3. notif-icon — 带有图标的通知提醒框
    let d_icon = row()
        .flex_wrap()
        .gap(8.0)
        .child(
            Button::new("Success")
                .key("ntf-ok")
                .on_press_tx(|g: &mut GalleryState, tx| {
                    g.feedback.notification.success(
                        "Notification Title",
                        "This is the content of the notification. This is the content of the notification.",
                        tx,
                    );
                })
                .build(cx),
        )
        .child(
            Button::new("Info")
                .key("ntf-info")
                .on_press_tx(|g: &mut GalleryState, tx| {
                    g.feedback.notification.info(
                        "Notification Title",
                        "This is the content of the notification. This is the content of the notification.",
                        tx,
                    );
                })
                .build(cx),
        )
        .child(
            Button::new("Warning")
                .key("ntf-warn")
                .on_press_tx(|g: &mut GalleryState, tx| {
                    g.feedback.notification.warning(
                        "Notification Title",
                        "This is the content of the notification. This is the content of the notification.",
                        tx,
                    );
                })
                .build(cx),
        )
        .child(
            Button::new("Error")
                .key("ntf-err")
                .danger(true)
                .on_press_tx(|g: &mut GalleryState, tx| {
                    g.feedback.notification.error(
                        "Notification Title",
                        "This is the content of the notification. This is the content of the notification.",
                        tx,
                    );
                })
                .build(cx),
        );

    // 4. notif-btn — 自定义按钮
    let d_btn = row().flex_wrap().gap(8.0).child(
        Button::new("Open the notification box")
            .key("ntf-with-btn")
            .primary()
            .on_press_tx(|g: &mut GalleryState, tx| {
                let actions = Slot::render(|bcx| {
                    row()
                        .gap(8.0)
                        .child(
                            Button::new("Destroy All")
                                .key("ntf-act-da")
                                .size(ComponentSize::Small)
                                .link_btn()
                                .on_press(|s: &mut GalleryState| {
                                    s.feedback.notification.destroy_all();
                                })
                                .build(bcx),
                        )
                        .child(
                            Button::new("Confirm")
                                .key("ntf-act-ok")
                                .size(ComponentSize::Small)
                                .primary()
                                .on_press(|s: &mut GalleryState| {
                                    s.feedback.notification.destroy("ntf-with-btn");
                                })
                                .build(bcx),
                        )
                });
                g.feedback.notification.open_entry(
                    NotificationSpec::new(
                        NoticeKind::Info,
                        "Notification Title",
                        "A function will be called after the notification is closed (automatically after duration or manually).",
                    )
                    .key("ntf-with-btn")
                    .duration(6.0)
                    .actions(actions)
                    .on_close(|s: &mut GalleryState, tx| {
                        s.feedback
                            .message
                            .push_timed(NoticeKind::Info, "Notification closed", tx);
                    }),
                    tx,
                );
            })
            .build(cx),
    );

    // 5. notif-custom-icon — 自定义图标
    let d_custom_icon = row().flex_wrap().gap(8.0).child(
        Button::new("Open the notification box")
            .key("ntf-cicon-btn")
            .primary()
            .on_press_tx(|g: &mut GalleryState, tx| {
                let icon_color = hex(0x108EE9);
                g.feedback.notification.open_entry(
                    NotificationSpec::new(
                        NoticeKind::Info,
                        "Notification Title",
                        "This is the content of the notification. Custom Smile icon tinted #108EE9.",
                    )
                    .icon(IconSource::custom(move |icx, size, _| {
                        AntIcon::new(&antd_rune::icons::SMILE)
                            .size(size)
                            .color(icon_color)
                            .build(icx)
                    })),
                    tx,
                );
            })
            .build(cx),
    );

    // 6. notif-placement — 位置（6 方位）
    let place_btn = |key: &'static str, lbl: &'static str, pl: NotificationPlacement| {
        Button::new(lbl)
            .key(key)
            .primary()
            .on_press_tx(move |g: &mut GalleryState, tx| {
                g.feedback.notification.open_placed(
                    NoticeKind::Info,
                    pl,
                    format!("Notification {lbl}"),
                    "This is the content of the notification. This is the content of the notification.",
                    4.5,
                    tx,
                );
            })
            .build(cx)
    };
    let d_placement = col()
        .w_full()
        .gap(8.0)
        .child(
            row()
                .flex_wrap()
                .gap(8.0)
                .child(place_btn("ntf-pl-t", "top", NotificationPlacement::Top))
                .child(place_btn("ntf-pl-b", "bottom", NotificationPlacement::Bottom)),
        )
        .child(Divider::new().margin(8.0).build(cx))
        .child(
            row()
                .flex_wrap()
                .gap(8.0)
                .child(place_btn("ntf-pl-tl", "topLeft", NotificationPlacement::TopLeft))
                .child(place_btn("ntf-pl-tr", "topRight", NotificationPlacement::TopRight)),
        )
        .child(Divider::new().margin(8.0).build(cx))
        .child(
            row()
                .flex_wrap()
                .gap(8.0)
                .child(place_btn("ntf-pl-bl", "bottomLeft", NotificationPlacement::BottomLeft))
                .child(place_btn("ntf-pl-br", "bottomRight", NotificationPlacement::BottomRight)),
        );

    // 7. notif-update — 更新消息内容
    let d_update = row().flex_wrap().gap(8.0).child(
        Button::new("Open the notification box")
            .key("ntf-update-btn")
            .primary()
            .on_press_tx(|g: &mut GalleryState, tx| {
                let mut step = 0;
                mutate_demo(g, |d| {
                    d.ntf_update_step = (d.ntf_update_step + 1) % 2;
                    step = d.ntf_update_step;
                });
                if step == 1 {
                    g.feedback.notification.open_entry(
                        NotificationSpec::new(
                            NoticeKind::Info,
                            "Notification Title",
                            "description.",
                        )
                        .key("updatable")
                        .placement(NotificationPlacement::TopRight)
                        .duration(0.0)
                        .show_icon(false),
                        tx,
                    );
                } else {
                    g.feedback.notification.open_entry(
                        NotificationSpec::new(
                            NoticeKind::Success,
                            "New Title",
                            "New description.",
                        )
                        .key("updatable")
                        .placement(NotificationPlacement::TopRight)
                        .duration(4.5)
                        .show_icon(true),
                        tx,
                    );
                }
            })
            .build(cx),
    );

    // 8. notif-stack — 堆叠
    let d_stack = col()
        .w_full()
        .gap(8.0)
        .child(
            row()
                .flex_wrap()
                .gap(16.0)
                .center_y()
                .child(
                    row()
                        .gap(8.0)
                        .center_y()
                        .child(
                            text("Enabled:")
                                .font(theme.font_sm())
                                .color(theme.color_text_secondary),
                        )
                        .child(
                            Switch::new("ntf-stk-sw", st.ntf_stack_enabled)
                                .label("Stack enabled")
                                .on_change(|g: &mut GalleryState| {
                                    let mut cfg = (true, 3);
                                    mutate_demo(g, |d| {
                                        d.ntf_stack_enabled = !d.ntf_stack_enabled;
                                        cfg = (d.ntf_stack_enabled, d.ntf_stack_threshold);
                                    });
                                    g.feedback.notification.set_stack(cfg.0, cfg.1);
                                })
                                .build(cx),
                        ),
                )
                .child(
                    row()
                        .gap(8.0)
                        .center_y()
                        .child(
                            text("Threshold:")
                                .font(theme.font_sm())
                                .color(theme.color_text_secondary),
                        )
                        .child(
                            InputNumber::new("ntf-stk-thresh", st.ntf_stack_threshold as f64)
                                .label("Stack threshold")
                                .width(84.0)
                                .min(1.0)
                                .max(10.0)
                                .step(1.0)
                                .precision(0)
                                .disabled(!st.ntf_stack_enabled)
                                .on_change(|g: &mut GalleryState, val, _| {
                                    let thresh = (val.round() as usize).clamp(1, 10);
                                    let mut enabled = true;
                                    mutate_demo(g, |d| {
                                        d.ntf_stack_threshold = thresh;
                                        enabled = d.ntf_stack_enabled;
                                    });
                                    g.feedback.notification.set_stack(enabled, thresh);
                                })
                                .build(cx),
                        ),
                ),
        )
        .child(Divider::new().margin(8.0).build(cx))
        .child(
            row().flex_wrap().gap(8.0).child(
                Button::new("Open the notification box")
                    .key("ntf-stk-open")
                    .primary()
                    .on_press_tx(|g: &mut GalleryState, tx| {
                        let mut cfg = (true, 3, 1);
                        mutate_demo(g, |d| {
                            d.ntf_stack_seq = d.ntf_stack_seq.wrapping_add(1);
                            let lines = (d.ntf_stack_seq % 5) + 1;
                            cfg = (d.ntf_stack_enabled, d.ntf_stack_threshold, lines);
                        });
                        g.feedback.notification.set_stack(cfg.0, cfg.1);
                        let desc = vec!["This is the content of the notification."; cfg.2].join("\n");
                        g.feedback.notification.open_entry(
                            NotificationSpec::new(
                                NoticeKind::Info,
                                "Notification Title",
                                desc,
                            )
                            .placement(NotificationPlacement::TopRight)
                            .duration(0.0),
                            tx,
                        );
                    })
                    .build(cx),
            ),
        );

    // 9. notif-progress — 显示进度条
    let d_progress = row()
        .flex_wrap()
        .gap(8.0)
        .child(
            Button::new("Pause on hover")
                .key("ntf-prog-pause")
                .primary()
                .on_press_tx(|g: &mut GalleryState, tx| {
                    g.feedback.notification.open_entry(
                        NotificationSpec::new(
                            NoticeKind::Info,
                            "Notification Title",
                            "This is the content of the notification. Hovering pauses the countdown progress bar.",
                        )
                        .show_progress(true)
                        .pause_on_hover(true),
                        tx,
                    );
                })
                .build(cx),
        )
        .child(
            Button::new("Don't pause on hover")
                .key("ntf-prog-nopause")
                .on_press_tx(|g: &mut GalleryState, tx| {
                    g.feedback.notification.open_entry(
                        NotificationSpec::new(
                            NoticeKind::Info,
                            "Notification Title",
                            "This is the content of the notification. Progress continues even while hovered.",
                        )
                        .show_progress(true)
                        .pause_on_hover(false),
                        tx,
                    );
                })
                .build(cx),
        );

    // 10. notif-progress-color — 自定义进度条颜色
    let d_progress_color = row().flex_wrap().gap(8.0).child(
        Button::new("Show custom progress color")
            .key("ntf-prog-color-btn")
            .primary()
            .on_press_tx(|g: &mut GalleryState, tx| {
                g.feedback.notification.open_entry(
                    NotificationSpec::new(
                        NoticeKind::Info,
                        "Customize progress bar color",
                        "You can use component tokens or per-notice progress_bg to customize the progress bar gradient.",
                    )
                    .show_progress(true)
                    .duration(20.0)
                    .progress_bg(NotificationFill::linear_gradient(
                        135.0,
                        [(0.0, hex(0x6253E1)), (1.0, hex(0x04BEFE))],
                    )),
                    tx,
                );
            })
            .build(cx),
    );

    // 11. notif-global — 全局配置与数量上限
    let max_val = match st.ntf_max_count {
        2 => "2",
        3 => "3",
        5 => "5",
        _ => "0",
    };
    let top_val = if (st.ntf_top - 64.0).abs() < 1.0 {
        "64"
    } else if (st.ntf_top - 96.0).abs() < 1.0 {
        "96"
    } else {
        "24"
    };
    let bottom_val = if (st.ntf_bottom - 64.0).abs() < 1.0 {
        "64"
    } else if (st.ntf_bottom - 96.0).abs() < 1.0 {
        "96"
    } else {
        "24"
    };
    let d_global = col()
        .w_full()
        .gap(10.0)
        .child(
            row()
                .flex_wrap()
                .gap(8.0)
                .center_y()
                .child(text("maxCount:").font(theme.font_sm()).color(theme.color_text_secondary))
                .child(labeled_segmented(
                    cx,
                    Segmented::new(
                        "ntf-glb-max",
                        vec![
                            SegmentedOption::new("0", "Unlimited"),
                            SegmentedOption::new("2", "2"),
                            SegmentedOption::new("3", "3"),
                            SegmentedOption::new("5", "5"),
                        ],
                        max_val,
                    )
                    .size(ComponentSize::Small)
                    .on_change(|g: &mut GalleryState, val, _| {
                        let cap: usize = val.parse().unwrap_or(0);
                        mutate_demo(g, |d| d.ntf_max_count = cap);
                        if cap == 0 {
                            g.feedback.notification.clear_max_count();
                        } else {
                            g.feedback.notification.set_max_count(cap);
                        }
                    }),
                    "Notification maxCount",
                )),
        )
        .child(
            row()
                .flex_wrap()
                .gap(12.0)
                .center_y()
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(text("top:").font(theme.font_sm()).color(theme.color_text_secondary))
                        .child(labeled_segmented(
                            cx,
                            Segmented::new(
                                "ntf-glb-top",
                                vec![
                                    SegmentedOption::new("24", "24"),
                                    SegmentedOption::new("64", "64"),
                                    SegmentedOption::new("96", "96"),
                                ],
                                top_val,
                            )
                            .size(ComponentSize::Small)
                            .on_change(|g: &mut GalleryState, val, _| {
                                let v: f32 = val.parse().unwrap_or(24.0);
                                mutate_demo(g, |d| d.ntf_top = v);
                                g.feedback.notification.set_top(v);
                            }),
                            "Notification top offset",
                        )),
                )
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(text("bottom:").font(theme.font_sm()).color(theme.color_text_secondary))
                        .child(labeled_segmented(
                            cx,
                            Segmented::new(
                                "ntf-glb-bottom",
                                vec![
                                    SegmentedOption::new("24", "24"),
                                    SegmentedOption::new("64", "64"),
                                    SegmentedOption::new("96", "96"),
                                ],
                                bottom_val,
                            )
                            .size(ComponentSize::Small)
                            .on_change(|g: &mut GalleryState, val, _| {
                                let v: f32 = val.parse().unwrap_or(24.0);
                                mutate_demo(g, |d| d.ntf_bottom = v);
                                g.feedback.notification.set_bottom(v);
                            }),
                            "Notification bottom offset",
                        )),
                )
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(text("RTL:").font(theme.font_sm()).color(theme.color_text_secondary))
                        .child(
                            Switch::new("ntf-glb-rtl", st.ntf_rtl)
                                .label("Notification RTL mode")
                                .on_change(|g: &mut GalleryState| {
                                    let mut rtl = false;
                                    mutate_demo(g, |d| {
                                        d.ntf_rtl = !d.ntf_rtl;
                                        rtl = d.ntf_rtl;
                                    });
                                    g.feedback.notification.set_rtl(rtl);
                                })
                                .build(cx),
                        ),
                ),
        )
        .child(
            row()
                .flex_wrap()
                .gap(8.0)
                .child(
                    Button::new("Open Notification")
                        .key("ntf-glb-open")
                        .primary()
                        .on_press_tx(|g: &mut GalleryState, tx| {
                            let mut seq = 1;
                            mutate_demo(g, |d| {
                                d.ntf_global_seq += 1;
                                seq = d.ntf_global_seq;
                            });
                            g.feedback.notification.open_entry(
                                NotificationSpec::new(
                                    NoticeKind::Info,
                                    format!("Global Notice #{seq}"),
                                    "Configured with maxCount, top/bottom viewport offsets, and optional RTL layout.",
                                )
                                .duration(0.0),
                                tx,
                            );
                        })
                        .build(cx),
                )
                .child(
                    Button::new("Destroy All")
                        .key("ntf-glb-destroy")
                        .danger(true)
                        .on_press(|g: &mut GalleryState| {
                            g.feedback.notification.destroy_all();
                        })
                        .build(cx),
                ),
        );

    // 12. notif-style — 自定义语义样式与宽度
    let tok_btn = |key: &'static str, lbl: &'static str, kind: NoticeKind| {
        Button::new(lbl)
            .key(key)
            .danger(kind == NoticeKind::Error)
            .on_press_tx(move |g: &mut GalleryState, tx| {
                let fill = token_gradient_fill(kind, is_dark);
                g.feedback.notification.open_entry(
                    NotificationSpec::new(
                        kind,
                        format!("{lbl} Notification"),
                        "This notification uses custom component tokens for enhanced gradient background colors.",
                    )
                    .bg_fill(fill)
                    .duration(0.0),
                    tx,
                );
            })
            .build(cx)
    };
    let d_style = col()
        .w_full()
        .gap(8.0)
        .child(
            row()
                .flex_wrap()
                .gap(8.0)
                .child(
                    Button::new("Default Notification")
                        .key("ntf-style-default")
                        .primary()
                        .on_press_tx(move |g: &mut GalleryState, tx| {
                            g.feedback.notification.open_entry(
                                NotificationSpec::new(
                                    NoticeKind::Info,
                                    "Notification Title",
                                    "This is a notification description with custom 440px width and semantic styling.",
                                )
                                .width(440.0)
                                .duration(0.0)
                                .parts(semantic_green_parts(is_dark)),
                                tx,
                            );
                        })
                        .build(cx),
                )
                .child(
                    Button::new("Error Notification")
                        .key("ntf-style-error")
                        .on_press_tx(move |g: &mut GalleryState, tx| {
                            g.feedback.notification.open_entry(
                                NotificationSpec::new(
                                    NoticeKind::Error,
                                    "Notification Title",
                                    "This is an error notification description with semantic styling.",
                                )
                                .duration(0.0)
                                .parts(semantic_red_parts(is_dark)),
                                tx,
                            );
                        })
                        .build(cx),
                ),
        )
        .child(Divider::new().margin(8.0).build(cx))
        .child(
            row()
                .flex_wrap()
                .gap(8.0)
                .child(tok_btn("ntf-tok-ok", "Success", NoticeKind::Success))
                .child(tok_btn("ntf-tok-info", "Info", NoticeKind::Info))
                .child(tok_btn("ntf-tok-warn", "Warning", NoticeKind::Warning))
                .child(tok_btn("ntf-tok-err", "Error", NoticeKind::Error)),
        );

    let mut ntf_demos = vec![
        CodeBoxSpec::new(
            "notif-hooks",
            "Hooks 调用（推荐）",
            "通过应用上下文挂载并弹出通知，支持读取当前主题与语言环境。",
            "st.feedback.notification.open_entry(\n    NotificationSpec::new(NoticeKind::Info, \"Notification topLeft\", \"Hello, Ant Design Rune!\")\n        .placement(NotificationPlacement::TopLeft),\n    tx,\n);",
            d_hooks,
        ),
        CodeBoxSpec::new(
            "notif-duration",
            "自动关闭的延时",
            "自定义通知框自动关闭的延时，默认 4.5s；取消自动关闭可将 duration 设为 0.0。",
            "st.feedback.notification.open_placed(NoticeKind::Info, NotificationPlacement::TopRight, \"Notification Title\", \"...\", 0.0, tx);",
            d_duration,
        ),
        CodeBoxSpec::new(
            "notif-icon",
            "带有图标的通知提醒框",
            "通知提醒框左侧有图标（Success / Info / Warning / Error），提供快捷调用方法。",
            "st.feedback.notification.success(\"Notification Title\", \"...\", tx);",
            d_icon,
        ),
        CodeBoxSpec::new(
            "notif-btn",
            "自定义按钮",
            "自定义关闭按钮文字或底部操作栏（Destroy All / Confirm），并在关闭时触发回调。",
            "NotificationSpec::new(...).key(\"ntf-with-btn\").actions(btn_slot).on_close(|st, tx| { ... })",
            d_btn,
        ),
        CodeBoxSpec::new(
            "notif-custom-icon",
            "自定义图标",
            "图标可以被自定义为任意 IconSource（单色或双色官方图标）。",
            "NotificationSpec::new(...).icon(IconSource::custom(|cx| AntIcon::new(&icons::SMILE).size(24.0).color(hex(0x108EE9)).build(cx)))",
            d_custom_icon,
        ),
        CodeBoxSpec::new(
            "notif-placement",
            "位置",
            "支持 top / bottom（居中）与 topLeft / topRight / bottomLeft / bottomRight 六个方位。",
            "st.feedback.notification.open_placed(NoticeKind::Info, NotificationPlacement::BottomLeft, \"Notification bottomLeft\", \"...\", 4.5, tx);",
            d_placement,
        ),
        CodeBoxSpec::new(
            "notif-update",
            "更新消息内容",
            "可以通过唯一的 key 来原地更新内容与状态，不产生重复卡片。",
            "st.feedback.notification.open_or_update(\"updatable\", NoticeKind::Success, NotificationPlacement::TopRight, \"New Title\", \"New description.\", 4.5, tx);",
            d_update,
        ),
        CodeBoxSpec::new(
            "notif-stack",
            "堆叠",
            "默认开启堆叠（threshold = 3）。超出阈值后自动以 3D 卡片叠层收起，悬停平滑展开并暂停倒计时。",
            "st.feedback.notification.set_stack(true, 3);",
            d_stack,
        ),
        CodeBoxSpec::new(
            "notif-progress",
            "显示进度条",
            "开启 show_progress 展示底部 2.5px 倒计时进度条，支持 pause_on_hover 控制悬停是否暂停。",
            "NotificationSpec::new(...).show_progress(true).pause_on_hover(true)",
            d_progress,
        ),
        CodeBoxSpec::new(
            "notif-progress-color",
            "自定义进度条颜色",
            "通过 NotificationTokens.progress_bg、全局 progress_bg 或单条 .progress_bg(...) 自定义线性渐变进度条。",
            "NotificationSpec::new(...).show_progress(true).duration(20.0).progress_bg(NotificationFill::linear_gradient(135.0, [(0.0, hex(0x6253E1)), (1.0, hex(0x04BEFE))]))",
            d_progress_color,
        ),
        CodeBoxSpec::new(
            "notif-global",
            "全局配置与数量上限",
            "全局配置 maxCount（默认 0 不限制）、top / bottom 视口偏移及 RTL 镜像布局。",
            "st.feedback.notification.set_max_count(3);\nst.feedback.notification.set_top(64.0);\nst.feedback.notification.set_rtl(true);",
            d_global,
        ),
        CodeBoxSpec::new(
            "notif-style",
            "自定义语义样式与宽度",
            "通过 PartModifiers<NotificationPart>、width(f32) 与 NotificationFill 渐变背景定制单条及全局组件样式。",
            "NotificationSpec::new(...).width(440.0).parts(semantic_parts)\nNotificationSpec::new(NoticeKind::Success, ...).bg_fill(NotificationFill::linear_gradient(30.0, ...))",
            d_style,
        ),
    ];
    ntf_demos.extend(crate::docs::notification_desktop_demos::notification_desktop_boxes(s, cx));

    render_doc_page(
        meta,
        s,
        cx,
        true,
        ntf_demos,
        vec![
            ApiRow::new("success / info / warning / error", "弹出 4.5s 定时状态通知（使用 default_placement）", "(title, description, &mut Tx) -> u64", "TopRight / 4.5s"),
            ApiRow::new("open_entry / open_or_update", "按 NotificationSpec 弹出或按 key 原地更新", "(NotificationSpec, &mut Tx) -> u64", "-"),
            ApiRow::new("destroy / destroy_all", "按 key 关闭单条或清空全部通知", "(&mut self, &str) / (&mut self)", "-"),
            ApiRow::new("set_max_count / clear_max_count", "限制并发上限或恢复不限制（0）", "(usize) / ()", "0 (unlimited)"),
            ApiRow::new("set_width / set_top / set_bottom / set_rtl", "全局宽度、上下视口偏移与 RTL 布局", "(f32) / (bool)", "384 / 24 / 24 / false"),
            ApiRow::new("set_stack", "配置 3D 叠层堆叠开关与阈值", "(enabled: bool, threshold: usize)", "true, 3"),
            ApiRow::new("NotificationSpec::{width, bg_fill, progress_bg, close_icon, on_click, on_close, on_close_notify, parts}", "单条通知语义定制与生命周期回调", "builder", "-"),
            ApiRow::new("NotificationTarget / NotificationContainer / DesktopNotificationHost", "主窗口、多窗口、画布容器与 OS 桌面浮窗", "Target / Container / Host", "Window"),
        ],
        vec![
            TokenRow::new("width", "通知卡片标准宽度", "f32", "384.0"),
            TokenRow::new("progress_bg", "倒计时进度条填充/渐变", "Option<NotificationFill>", "90deg primary"),
            TokenRow::new("color_success_bg / color_info_bg / color_warning_bg / color_error_bg", "按类型背景填充/渐变", "Option<NotificationFill>", "None"),
            TokenRow::new("notificationPadding", "通知卡片内边距", "(f32, f32)", "20px 24px"),
            TokenRow::new("notificationIconSize", "通知状态图标尺寸", "f32", "24.0"),
            TokenRow::new("zIndexPopup", "通知浮层层级", "i32", "1050"),
        ],
    )
}
