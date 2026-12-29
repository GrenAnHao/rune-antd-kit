#![forbid(unsafe_code)]

//! Public `antd_rune` facade E2E verification for `Notification` Ant Design v6 1:1 parity
//! (Sprint 31 + Sprint 37 regressions):
//! - All 6 placements, custom offsets/width, 3D stacked deck & hover fan-out, progress/pause/idle
//! - Mixed-height stacked deck hides buried card content completely (zero sliced text bleed)
//! - All icon variants render inside complete unclipped square `24×24` icon boxes
//! - OS desktop overlay `WorkArea` height budgeting prevents bottom clipping across heights/DPIs
//! - In-app `render_desktop_preview` stage never clips 6 active preview cards.

use std::rc::Rc;
use std::sync::{Arc, Mutex};

use antd_rune::prelude::*;
use antd_rune::{
    DesktopNotificationItem, DesktopOverlayConfig, DesktopOverlayState, DesktopThemeSnapshot,
    DesktopWorkArea, NoticeKind, NotificationFill, NotificationPlacement, NotificationSpec,
    NotificationStackConfig, NotificationState, NotificationTransition, NotificationVariant,
    SHADOW_GUTTER, plan_desktop_overlay_layout,
};
use rune::{App, AppSpec, Cx, El, ElementInfo, Env, Runtime, col};

const VW: f32 = 1280.0;
const VH: f32 = 720.0;

#[derive(Default)]
struct State {
    ntf: NotificationState,
    store: WidgetStore,
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let theme = AntTheme::light().with_viewport_size(cx.window_size().0, cx.window_size().1);
    configure_cx(cx, &theme);
    let ui = UiCtx::new(
        theme,
        AntLocale::en_us(),
        s.store.clone(),
        Rc::new(HeadlessHost::new()),
    );
    s.ntf.render(&ui, |st: &mut State, id| st.ntf.dismiss(id));
    AntApp::new(col().w_full().h_full()).build(&ui)
}

fn make_rt(ntf: NotificationState) -> Runtime<State> {
    let app = App::new(AppSpec {
        poll: Some(|st: &mut State, now, tx| st.ntf.tick(now, tx)),
        ..AppSpec::new("notif-parity-e2e-facade", (VW, VH), State::default, view)
    })
    .init(move || State {
        ntf,
        store: WidgetStore::new(),
    });
    let mut rt = app.headless_runtime((VW, VH), Env::new(true, 1.0));
    rt.frame(0.0);
    rt
}

fn find_el<S: 'static>(rt: &Runtime<S>, key: &str) -> Option<ElementInfo> {
    rt.elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some(key))
}

fn rect_of<S: 'static>(rt: &Runtime<S>, key: &str) -> [f32; 4] {
    find_el(rt, key)
        .unwrap_or_else(|| panic!("expected live element `{key}`"))
        .rect
}

fn progress_bar_width(rt: &Runtime<State>, id: u64) -> f32 {
    let track = find_el(rt, &format!("antd-notif-prog-{id}"))
        .unwrap_or_else(|| panic!("expected progress track for {id}"));
    let bar = rt
        .elements()
        .into_iter()
        .find(|e| {
            !e.exiting
                && e.path.starts_with(&track.path)
                && e.path != track.path
                && e.rect[3] >= 2.0
        })
        .unwrap_or_else(|| panic!("expected progress bar child under {}", track.path));
    bar.rect[2]
}

fn settle<S: 'static>(rt: &mut Runtime<S>, max_frames: usize) {
    for _ in 0..max_frames {
        let busy = rt.frame(1.0 / 60.0);
        if !busy && !rt.animating() && rt.next_wake().is_none() {
            break;
        }
    }
}

#[test]
fn e2e_all_six_placements_custom_offsets_and_width() {
    let mut ntf = NotificationState::default();
    ntf.set_width(400.0);
    ntf.set_top(40.0);
    ntf.set_bottom(36.0);
    let mut rt = make_rt(ntf);

    let mut ids = [0u64; 6];
    rt.update(|s, tx| {
        for (i, pl) in NotificationPlacement::ALL.into_iter().enumerate() {
            ids[i] = s.ntf.open_entry(
                NotificationSpec::new(NoticeKind::Info, format!("P-{i}"), "Placement check")
                    .placement(pl)
                    .duration(0.0),
                tx,
            );
        }
    });
    settle(&mut rt, 60);

    for (i, pl) in NotificationPlacement::ALL.into_iter().enumerate() {
        let r = rect_of(&rt, &format!("antd-notif-{}", ids[i]));
        assert!((r[2] - 400.0).abs() < 1.0, "{pl:?} expected width 400, got {}", r[2]);
        match pl {
            NotificationPlacement::Top => {
                assert!((r[0] + r[2] * 0.5 - VW * 0.5).abs() < 1.5);
                assert!((r[1] - 40.0).abs() < 1.5);
            }
            NotificationPlacement::Bottom => {
                assert!((r[0] + r[2] * 0.5 - VW * 0.5).abs() < 1.5);
                assert!((r[1] + r[3] - (VH - 36.0)).abs() < 1.5);
            }
            NotificationPlacement::TopLeft => {
                assert!((r[0] - 24.0).abs() < 1.5 && (r[1] - 40.0).abs() < 1.5);
            }
            NotificationPlacement::TopRight => {
                assert!((r[0] + r[2] - (VW - 24.0)).abs() < 1.5 && (r[1] - 40.0).abs() < 1.5);
            }
            NotificationPlacement::BottomLeft => {
                assert!((r[0] - 24.0).abs() < 1.5 && (r[1] + r[3] - (VH - 36.0)).abs() < 1.5);
            }
            NotificationPlacement::BottomRight => {
                assert!(
                    (r[0] + r[2] - (VW - 24.0)).abs() < 1.5
                        && (r[1] + r[3] - (VH - 36.0)).abs() < 1.5
                );
            }
        }
    }
    assert!(!rt.animating() && rt.next_wake().is_none());
}

#[test]
fn e2e_default_3d_card_deck_stack_hover_fan_out_and_collapse() {
    let ntf = NotificationState::default();
    assert!(ntf.stack.enabled);
    assert_eq!(ntf.stack.threshold, 3);
    assert_eq!(ntf.max_count, 0);

    let mut rt = make_rt(ntf);
    let mut ids = Vec::new();
    rt.update(|s, tx| {
        for i in 1..=5 {
            ids.push(s.ntf.open_entry(
                NotificationSpec::new(
                    NoticeKind::Info,
                    format!("Card {i}"),
                    "Multi-line body text for stack deck geometry verification.",
                )
                .placement(NotificationPlacement::TopRight)
                .duration(0.0),
                tx,
            ));
        }
    });
    settle(&mut rt, 80);

    let s0 = find_el(&rt, &format!("antd-notif-slot-{}", ids[4])).unwrap();
    let s1 = find_el(&rt, &format!("antd-notif-slot-{}", ids[3])).unwrap();
    let s2 = find_el(&rt, &format!("antd-notif-slot-{}", ids[2])).unwrap();
    let s3 = find_el(&rt, &format!("antd-notif-slot-{}", ids[1])).unwrap();
    let s4 = find_el(&rt, &format!("antd-notif-slot-{}", ids[0])).unwrap();

    assert!((s1.rect[2] / s0.rect[2] - 0.94).abs() < 0.02);
    assert!((s2.rect[2] / s0.rect[2] - 0.88).abs() < 0.02);
    assert!(((s1.rect[1] + s1.rect[3]) - (s0.rect[1] + s0.rect[3]) - 8.0).abs() < 1.5);
    assert!(((s2.rect[1] + s2.rect[3]) - (s0.rect[1] + s0.rect[3]) - 16.0).abs() < 1.5);
    assert!(s3.opacity < 0.05 && s4.opacity < 0.05);

    rt.pointer_move(s0.rect[0] + s0.rect[2] * 0.5, s0.rect[1] + s0.rect[3] * 0.5);
    settle(&mut rt, 80);
    let mut prev_bottom: Option<f32> = None;
    for &id in ids.iter().rev() {
        let sl = find_el(&rt, &format!("antd-notif-slot-{id}")).unwrap();
        assert!((sl.opacity - 1.0).abs() < 0.02);
        assert!((sl.rect[2] - 384.0).abs() < 1.5);
        if let Some(pb) = prev_bottom {
            assert!((sl.rect[1] - pb - 16.0).abs() < 2.0);
        }
        prev_bottom = Some(sl.rect[1] + sl.rect[3]);
    }
    assert!(!rt.animating() && rt.next_wake().is_none());
}

#[test]
fn e2e_progress_pause_on_hover_no_pause_gradient_and_idle_settle() {
    let mut rt = make_rt(NotificationState::default());
    let mut pause_id = 0u64;
    let mut nopause_id = 0u64;
    rt.update(|s, tx| {
        pause_id = s.ntf.open_entry(
            NotificationSpec::new(NoticeKind::Success, "Pause Card", "Freezes while hovered")
                .placement(NotificationPlacement::TopLeft)
                .duration(2.0)
                .show_progress(true)
                .pause_on_hover(true)
                .progress_bg(NotificationFill::linear_gradient(
                    135.0,
                    [(0.0, hex(0x6253E1)), (1.0, hex(0x04BEFE))],
                )),
            tx,
        );
        nopause_id = s.ntf.open_entry(
            NotificationSpec::new(NoticeKind::Info, "No-Pause Card", "Keeps ticking")
                .placement(NotificationPlacement::BottomLeft)
                .duration(2.0)
                .show_progress(true)
                .pause_on_hover(false),
            tx,
        );
    });
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
    }

    let pr = rect_of(&rt, &format!("antd-notif-{pause_id}"));
    rt.pointer_move(pr[0] + pr[2] * 0.5, pr[1] + pr[3] * 0.5);
    rt.frame(0.05);
    let frozen_w = progress_bar_width(&rt, pause_id);
    for _ in 0..45 {
        rt.frame(1.0 / 60.0);
    }
    assert!((progress_bar_width(&rt, pause_id) - frozen_w).abs() < 1.0);
    assert!(progress_bar_width(&rt, nopause_id) < frozen_w - 80.0);

    let npr = rect_of(&rt, &format!("antd-notif-{nopause_id}"));
    rt.pointer_move(npr[0] + npr[2] * 0.5, npr[1] + npr[3] * 0.5);
    for _ in 0..80 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.state.ntf.items.iter().all(|n| n.id != nopause_id));

    rt.pointer_move(pr[0] + pr[2] * 0.5, pr[1] + pr[3] * 0.5);
    settle(&mut rt, 60);
    assert!(!rt.animating() && rt.next_wake().is_none());

    rt.pointer_move(800.0, 400.0);
    for _ in 0..150 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.state.ntf.items.is_empty());
    assert!(!rt.animating() && rt.next_wake().is_none());
}

#[test]
fn e2e_mixed_height_stack_hides_buried_content_and_fans_out_on_hover() {
    for placement in [NotificationPlacement::TopRight, NotificationPlacement::BottomRight] {
        let mut ntf = NotificationState::default();
        ntf.stack = NotificationStackConfig {
            enabled: true,
            threshold: 3,
        };
        let mut rt = make_rt(ntf);
        let mut ids = Vec::new();
        rt.update(|s, tx| {
            for i in 1..=3 {
                ids.push(s.ntf.open_entry(
                    NotificationSpec::new(
                        NoticeKind::Info,
                        format!("Tall Card {i}"),
                        "I will never close automatically. This is a purposely very very long description that has many many characters and words.",
                    )
                    .placement(placement)
                    .duration(0.0),
                    tx,
                ));
            }
            ids.push(s.ntf.open_entry(
                NotificationSpec::new(NoticeKind::Info, "Notification Title", "description.")
                    .placement(placement)
                    .duration(0.0)
                    .show_icon(false),
                tx,
            ));
        });
        settle(&mut rt, 80);

        let (hidden_id, b2_id, b1_id, front_id) = (ids[0], ids[1], ids[2], ids[3]);
        let front_card = find_el(&rt, &format!("antd-notif-{front_id}")).unwrap();
        assert!((find_el(&rt, &format!("antd-notif-content-{front_id}")).unwrap().opacity - 1.0).abs() < 0.01);

        for bid in [b1_id, b2_id] {
            let card = find_el(&rt, &format!("antd-notif-{bid}")).unwrap();
            let content = find_el(&rt, &format!("antd-notif-content-{bid}")).unwrap();
            let close = find_el(&rt, &format!("antd-notif-close-{bid}")).unwrap();
            assert!(content.opacity < 0.01, "{placement:?} buried content must have opacity 0");
            assert!(close.opacity < 0.01, "{placement:?} buried close must have opacity 0");
            assert!((card.opacity - 1.0).abs() < 0.01 && (card.fill.a - 1.0).abs() < 0.01);
            assert!(card.rect[3] <= front_card.rect[3] + 1.0);
        }

        let s0 = find_el(&rt, &format!("antd-notif-slot-{front_id}")).unwrap();
        let s1 = find_el(&rt, &format!("antd-notif-slot-{b1_id}")).unwrap();
        let s2 = find_el(&rt, &format!("antd-notif-slot-{b2_id}")).unwrap();
        let s3 = find_el(&rt, &format!("antd-notif-slot-{hidden_id}")).unwrap();
        if placement == NotificationPlacement::TopRight {
            assert!(((s1.rect[1] + s1.rect[3]) - (s0.rect[1] + s0.rect[3]) - 8.0).abs() < 1.5);
            assert!(((s2.rect[1] + s2.rect[3]) - (s0.rect[1] + s0.rect[3]) - 16.0).abs() < 1.5);
        } else {
            assert!((s0.rect[1] - s1.rect[1] - 8.0).abs() < 1.5);
            assert!((s0.rect[1] - s2.rect[1] - 16.0).abs() < 1.5);
        }
        assert!(s3.opacity < 0.05);

        rt.pointer_move(s0.rect[0] + s0.rect[2] * 0.5, s0.rect[1] + s0.rect[3] * 0.5);
        settle(&mut rt, 80);
        let exp_front_h = find_el(&rt, &format!("antd-notif-{front_id}")).unwrap().rect[3];
        for &id in &ids {
            assert!(find_el(&rt, &format!("antd-notif-content-{id}")).unwrap().opacity > 0.99);
            assert!(find_el(&rt, &format!("antd-notif-close-{id}")).unwrap().opacity > 0.99);
        }
        assert!(find_el(&rt, &format!("antd-notif-{b1_id}")).unwrap().rect[3] > exp_front_h + 15.0);
        assert!(!rt.animating() && rt.next_wake().is_none());

        rt.pointer_move(20.0, 20.0);
        settle(&mut rt, 80);
        assert!(find_el(&rt, &format!("antd-notif-content-{b1_id}")).unwrap().opacity < 0.01);
        assert!(find_el(&rt, &format!("antd-notif-{b1_id}")).unwrap().rect[3] <= front_card.rect[3] + 1.0);
        assert!(!rt.animating() && rt.next_wake().is_none());
    }
}

#[test]
fn e2e_all_notification_icon_variants_render_complete_unclipped_square() {
    let mut ntf = NotificationState::default();
    ntf.set_stack(false, 3);
    let mut rt = make_rt(ntf);
    let mut icon_ids = Vec::new();
    let mut plain_id = 0u64;
    rt.update(|s, tx| {
        for kind in [NoticeKind::Info, NoticeKind::Success, NoticeKind::Warning, NoticeKind::Error] {
            icon_ids.push((
                format!("{kind:?}"),
                s.ntf.open_entry(
                    NotificationSpec::new(kind, format!("{kind:?}"), "Icon check")
                        .placement(NotificationPlacement::TopLeft)
                        .duration(0.0),
                    tx,
                ),
            ));
        }
        icon_ids.push((
            "Smile".into(),
            s.ntf.open_entry(
                NotificationSpec::new(NoticeKind::Info, "Custom Smile", "Custom icon check")
                    .placement(NotificationPlacement::TopRight)
                    .duration(0.0)
                    .icon(IconSource::custom(|icx, sz, _| {
                        AntIcon::new(&antd_rune::icons::SMILE)
                            .size(sz)
                            .color(hex(0x108EE9))
                            .build(icx)
                    })),
                tx,
            ),
        ));
        icon_ids.push((
            "Star".into(),
            s.ntf.open_entry(
                NotificationSpec::new(NoticeKind::Warning, "Custom Star", "Custom star check")
                    .placement(NotificationPlacement::TopRight)
                    .duration(0.0)
                    .icon(IconSource::Static(&antd_rune::icons::STAR)),
                tx,
            ),
        ));
        icon_ids.push((
            "Ask".into(),
            s.ntf.open_entry(
                NotificationSpec::ask("Ask Variant", "Confirm or cancel")
                    .placement(NotificationPlacement::BottomLeft)
                    .duration(0.0),
                tx,
            ),
        ));
        icon_ids.push((
            "Fatal".into(),
            s.ntf.open_entry(
                NotificationSpec::fatal("Fatal Variant", "Persistent error")
                    .placement(NotificationPlacement::BottomRight)
                    .duration(0.0),
                tx,
            ),
        ));
        plain_id = s.ntf.open_entry(
            NotificationSpec::new(NoticeKind::Info, "No Icon", "Plain update step 1")
                .placement(NotificationPlacement::Top)
                .duration(0.0)
                .show_icon(false),
            tx,
        );
    });
    settle(&mut rt, 40);

    for (label, id) in icon_ids {
        let card = rect_of(&rt, &format!("antd-notif-{id}"));
        let icon = rect_of(&rt, &format!("antd-notif-icon-{id}"));
        assert!(icon[2] >= 20.0 && icon[3] >= 20.0 && (icon[2] - icon[3]).abs() < 0.5, "{label}: {icon:?}");
        assert!(
            icon[0] >= card[0] && icon[1] >= card[1]
                && icon[0] + icon[2] <= card[0] + card[2]
                && icon[1] + icon[3] <= card[1] + card[3],
            "{label}: {icon:?} vs {card:?}"
        );
    }
    assert!(find_el(&rt, &format!("antd-notif-icon-{plain_id}")).is_none());
}

#[test]
fn e2e_desktop_overlay_work_area_layout_never_clips_across_heights_dpis_and_placements() {
    let cfg = DesktopOverlayConfig::default();
    let heights = [112.0, 128.0, 118.0, 146.0, 112.0, 134.0, 122.0, 140.0, 116.0, 132.0];
    let margin = cfg.margin.max(SHADOW_GUTTER);
    let inset = cfg.inset.max(SHADOW_GUTTER);

    for logical_h in [720.0_f32, 1040.0, 1400.0] {
        for scale in [1.0_f32, 1.25, 1.5, 2.0] {
            let wa = DesktopWorkArea::from_physical(
                (0, 0),
                ((1920.0 * scale).round() as u32, (logical_h * scale).round() as u32),
                scale,
            );
            for placement in NotificationPlacement::ALL {
                for count in [6usize, 10] {
                    for stack_enabled in [true, false] {
                        let stack = NotificationStackConfig {
                            enabled: stack_enabled,
                            threshold: 3,
                        };
                        for expanded in [false, true] {
                            let plan = plan_desktop_overlay_layout(
                                wa,
                                &cfg,
                                placement,
                                stack,
                                expanded,
                                &heights[..count],
                            );
                            assert!(!plan.visible_cards.is_empty());
                            assert!(plan.overlay_rect[1] >= wa.origin_y - 0.5);
                            assert!(plan.overlay_rect[1] + plan.overlay_rect[3] <= wa.origin_y + wa.height + 0.5);
                            assert!(plan.overlay_rect[0] + SHADOW_GUTTER >= wa.origin_x + inset - 0.5);
                            assert!(plan.overlay_rect[0] + plan.overlay_rect[2] - SHADOW_GUTTER <= wa.origin_x + wa.width - inset + 0.5);
                            for c in &plan.visible_cards {
                                assert!(c.top >= wa.origin_y + margin - 0.5);
                                assert!(c.bottom <= wa.origin_y + wa.height - margin + 0.5);
                            }
                        }
                    }
                }
            }
        }
    }

    let wa = DesktopWorkArea::from_physical((0, 0), (1920, 900), 1.25);
    for stack_enabled in [false, true] {
        let mut st = DesktopOverlayState::new_for_test(
            NotificationPlacement::TopRight,
            cfg.clone(),
            DesktopThemeSnapshot::default(),
            Arc::new(Mutex::new(Vec::new())),
            Arc::new(|| {}),
        );
        st.set_work_area_for_test(wa);
        st.set_stack_for_test(NotificationStackConfig {
            enabled: stack_enabled,
            threshold: 3,
        });
        let mut ov_rt = Runtime::new(
            st,
            DesktopOverlayState::view,
            (cfg.card_width + SHADOW_GUTTER * 2.0, wa.height),
            Env::new(true, 1.25),
        );
        ov_rt.update(|s, tx| {
            for i in 1..=6u64 {
                s.push_item(
                    DesktopNotificationItem {
                        id: i,
                        key: None,
                        kind: NoticeKind::Success,
                        variant: NotificationVariant::Standard,
                        placement: NotificationPlacement::TopRight,
                        transition: NotificationTransition::Auto,
                        title: format!("Desktop Success {i}"),
                        description: "OS floating notification card height budget check.".into(),
                        duration: 0.0,
                        show_progress: false,
                        pause_on_hover: true,
                        show_icon: true,
                        closable: true,
                        close_on_hover: false,
                        stays_open: true,
                        show_date_time: true,
                        timestamp_text: Some("2026/12/29 21:00:00".into()),
                        ask: None,
                        bg: None,
                        custom_icon: None,
                        on_before_close: None,
                    },
                    0.0,
                    tx,
                );
            }
        });
        for _ in 0..40 {
            ov_rt.frame(1.0 / 60.0);
        }
        let stack_el = find_el(&ov_rt, "antd-notification-stack-desktop-os").expect("desktop stack");
        let max_overlay_h = wa.height - 2.0 * (cfg.margin - SHADOW_GUTTER);
        assert!(
            stack_el.rect[3] + SHADOW_GUTTER * 2.0 <= max_overlay_h + 1.0,
            "stack_enabled={stack_enabled} stack_h={} + gutter exceeds budget {max_overlay_h}",
            stack_el.rect[3]
        );
        for el in ov_rt.elements() {
            if !el.exiting
                && el.opacity > 0.5
                && el.key.as_deref().is_some_and(|k| {
                    k.starts_with("antd-notif-desktop-")
                        && k.chars().last().is_some_and(|c| c.is_ascii_digit())
                })
            {
                assert!(
                    el.rect[1] + el.rect[3] <= stack_el.rect[1] + stack_el.rect[3] + 0.5,
                    "visible desktop card {:?} clipped past stack {:?}",
                    (el.key, el.rect),
                    stack_el.rect
                );
            }
        }
        assert!(ov_rt.next_wake().is_none());
    }
}

#[test]
fn e2e_desktop_preview_box_never_clips_six_active_cards() {
    #[derive(Default)]
    struct PreviewState {
        ntf: NotificationState,
        store: WidgetStore,
    }
    fn preview_view(s: &PreviewState, cx: &mut Cx<PreviewState>) -> El {
        let theme = AntTheme::light().with_viewport(cx.window_size().0);
        configure_cx(cx, &theme);
        let ui = UiCtx::new(
            theme,
            AntLocale::zh_cn(),
            s.store.clone(),
            Rc::new(HeadlessHost::new()),
        );
        let preview = s.ntf.render_desktop_preview(
            &ui,
            380.0,
            |st: &mut PreviewState, id| st.ntf.dismiss(id),
            Some(|st: &mut PreviewState| st.ntf.clear_desktop()),
        );
        AntApp::new(col().w_full().padding(16.0).child(preview)).build(&ui)
    }

    for stack_enabled in [true, false] {
        let mut ntf = NotificationState::default();
        ntf.set_stack(stack_enabled, 3);
        let mut rt = Runtime::new(
            PreviewState {
                ntf,
                store: WidgetStore::new(),
            },
            preview_view,
            (960.0, 1400.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        rt.update(|s, tx| {
            for i in 1..=6 {
                s.ntf.open_desktop(
                    NotificationSpec::success(
                        format!("Desktop Success {i}"),
                        "独立于主窗口的 OS 透明置顶悬浮卡片预览。",
                    )
                    .placement(NotificationPlacement::TopRight)
                    .duration(0.0)
                    .show_date_time(true)
                    .timestamp_text("2026/12/29 21:00:00"),
                    tx,
                );
            }
        });
        for _ in 0..45 {
            rt.frame(1.0 / 60.0);
        }

        let check_inside = |rt: &Runtime<PreviewState>, phase: &str| {
            let stage = find_el(rt, "antd-desktop-preview-stage").expect("preview stage");
            for el in rt.elements() {
                if !el.exiting
                    && el.opacity > 0.5
                    && el.key.as_deref().is_some_and(|k| {
                        k.starts_with("antd-notif-preview-")
                            && k.chars().last().is_some_and(|c| c.is_ascii_digit())
                    })
                {
                    assert!(
                        el.rect[1] >= stage.rect[1] + 8.0 - 0.5
                            && el.rect[1] + el.rect[3] <= stage.rect[1] + stage.rect[3] - 8.0 + 0.5,
                        "stack={stack_enabled} phase={phase} preview card {:?} clipped by stage {:?}",
                        (el.key, el.rect),
                        stage.rect
                    );
                }
            }
        };

        check_inside(&rt, "initial");
        if stack_enabled {
            let front_id = rt.state.ntf.items.iter().map(|i| i.id).max().unwrap();
            let card = find_el(&rt, &format!("antd-notif-preview-{front_id}")).unwrap();
            rt.pointer_move(
                card.rect[0] + card.rect[2] * 0.5,
                card.rect[1] + card.rect[3] * 0.5,
            );
            for _ in 0..45 {
                rt.frame(1.0 / 60.0);
            }
            check_inside(&rt, "hovered-expanded");
        }
        assert!(!rt.animating() && rt.next_wake().is_none());
    }
}

#[test]
fn e2e_narrow_canvas_clamps_card_and_close_button_inside_bounds() {
    struct CanvasState {
        ntf: NotificationState,
        store: WidgetStore,
    }

    fn canvas_view(s: &CanvasState, cx: &mut Cx<CanvasState>) -> El {
        let theme = AntTheme::light().with_viewport_size(cx.window_size().0, cx.window_size().1);
        configure_cx(cx, &theme);
        let ui = UiCtx::new(
            theme,
            AntLocale::en_us(),
            s.store.clone(),
            Rc::new(HeadlessHost::new()),
        );
        let panel = col().w(280.0).h(320.0).child(
            s.ntf
                .wrap_canvas(
                    "narrow-right",
                    rune::el().w_full().h(320.0),
                    |st: &mut CanvasState, id| st.ntf.dismiss(id),
                )
                .placement(NotificationPlacement::BottomLeft)
                .max_card_width(360.0)
                .padding(12.0)
                .build(&ui),
        );
        AntApp::new(col().w_full().h_full().padding(16.0).child(panel)).build(&ui)
    }

    let mut rt = Runtime::new(
        CanvasState {
            ntf: NotificationState::default(),
            store: WidgetStore::new(),
        },
        canvas_view,
        (600.0, 420.0),
        Env::new(true, 1.0),
    );
    rt.frame(0.0);
    let mut id = 0;
    rt.update(|s, tx| {
        id = s.ntf.open_in_canvas(
            "narrow-right",
            NotificationSpec::warning("Narrow Alert", "Card and close button must fit cleanly.")
                .placement(NotificationPlacement::BottomLeft)
                .duration(0.0),
            tx,
        );
    });
    settle(&mut rt, 45);

    let box_rect = rect_of(&rt, "antd-notif-canvas-box-narrow-right");
    let card_rect = rect_of(&rt, &format!("antd-notif-canvas-{id}"));
    let close_rect = rect_of(&rt, &format!("antd-notif-canvas-close-{id}"));
    let box_right = box_rect[0] + box_rect[2];
    assert!(
        card_rect[0] + card_rect[2] <= box_right - 11.0,
        "card {card_rect:?} overflows narrow canvas {box_rect:?}"
    );
    assert!(
        close_rect[0] + close_rect[2] <= box_right - 12.0,
        "close button {close_rect:?} clipped by narrow canvas {box_rect:?}"
    );
}
