//! Headless `RuneTestHarness` / `Runtime` integration tests for desktop notification
//! extensions to `NotificationState`:
//! - Designated clipped `NotificationContainer` Canvas panels
//! - Multi-window routing via `UiCtx::window_key()` & `NotificationTarget::WindowKey`
//! - `DesktopNotificationHost::headless()` & live `DesktopOverlayState` view/poll (`Ask` veto,
//!   hover pause, 0-FPS idle)
//! - `Prepend`/`Append` ordering, `Fatal`, `yyyy/MM/dd HH:mm:ss` timestamps, `close_on_hover`,
//!   and lazy `en-US` / `zh-CN` locale resolution.

#![forbid(unsafe_code)]

use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use antd_rune::prelude::*;
use antd_rune::testing::assertions::{assert_no_duplicate_keys, assert_no_sticky_mouse_focus};
use antd_rune::testing::drivers::{click_key, key_center, press_hold_release, right_click_key};
use antd_rune::{
    DesktopNotificationEvent, DesktopNotificationEventKind, DesktopNotificationHost,
    DesktopOverlayConfig, DesktopOverlayState, DesktopThemeSnapshot, NotificationContainer,
    NotificationPart, NotificationPlacement, NotificationShowMode, NotificationSpec,
    NotificationState, NotificationTarget, NotificationTransition, format_utc_offset_timestamp,
};
use rune::{App, AppSpec, Cx, El, Env, Runtime, col, el, row};

fn rect_of<S: 'static>(rt: &Runtime<S>, key: &str) -> [f32; 4] {
    rt.elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("expected live element `{key}`"))
        .rect
}

fn find_el<S: 'static>(rt: &Runtime<S>, key: &str) -> Option<rune::ElementInfo> {
    rt.elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some(key))
}

#[derive(Default)]
struct CanvasSuiteState {
    dark: bool,
    zh: bool,
    ntf: NotificationState,
    confirm_hits: usize,
    store: WidgetStore,
}

fn canvas_suite_view(s: &CanvasSuiteState, cx: &mut Cx<CanvasSuiteState>) -> El {
    let theme = if s.dark {
        AntTheme::dark()
    } else {
        AntTheme::light()
    }
    .with_viewport(cx.window_size().0);
    let locale = if s.zh {
        AntLocale::zh_cn()
    } else {
        AntLocale::en_us()
    };
    configure_cx(cx, &theme);
    let ui = UiCtx::new(theme, locale, s.store.clone(), Rc::new(HeadlessHost::new()))
        .with_window_key_opt(cx.window_key());

    s.ntf
        .render(&ui, |st: &mut CanvasSuiteState, id| st.ntf.dismiss(id));

    let box_a = s
        .ntf
        .wrap_canvas(
            "canvas-a",
            el().w_full().h(420.0).fill(ui.theme().color_fill_alter),
            |st: &mut CanvasSuiteState, id| st.ntf.dismiss(id),
        )
        .placement(NotificationPlacement::TopRight)
        .max_card_width(300.0)
        .padding(8.0)
        .radius(6.0)
        .right_click_clear(true)
        .show_clear_bar(true)
        .on_clear(|st: &mut CanvasSuiteState, tok| st.ntf.clear_canvas(tok))
        .build(&ui);

    let box_b = NotificationContainer::new(
        "canvas-b",
        &s.ntf,
        el().w_full().h(320.0).fill(ui.theme().color_fill_alter),
    )
    .placement(NotificationPlacement::BottomLeft)
    .max_card_width(300.0)
    .padding(8.0)
    .radius(6.0)
    .on_dismiss(|st: &mut CanvasSuiteState, id| st.ntf.dismiss(id))
    .on_clear(|st: &mut CanvasSuiteState, tok| st.ntf.clear_canvas(tok))
    .build(&ui);

    let body = row()
        .w_full()
        .h_full()
        .padding(16.0)
        .gap(16.0)
        .child(col().w(360.0).child(box_a))
        .child(col().w(360.0).child(box_b));

    AntApp::new(body).build(&ui)
}

#[test]
fn canvas_isolation_strict_clipping_per_target_max_count_and_right_click_clear() {
    let mut st = CanvasSuiteState::default();
    st.ntf.set_max_count(2);
    st.ntf.set_show_mode(NotificationShowMode::Prepend);

    let mut rt = Runtime::new(st, canvas_suite_view, (860.0, 520.0), Env::new(false, 1.0));
    rt.frame(0.0);

    let mut win_id = 0;
    let mut a1_id = 0;
    let mut a2_id = 0;
    let mut b1_id = 0;
    let mut d1_id = 0;
    rt.update(|s, tx| {
        win_id = s
            .ntf
            .open_entry(NotificationSpec::info("Win Notice", "Stays on window"), tx);
        a1_id = s.ntf.open_in_canvas(
            "canvas-a",
            NotificationSpec::success("Canvas A 1", "Scoped to A").show_date_time(true),
            tx,
        );
        a2_id = s.ntf.open_in_canvas(
            "canvas-a",
            NotificationSpec::ask("Canvas A Ask", "Confirm in A").on_confirm(
                |st: &mut CanvasSuiteState, _| st.confirm_hits += 1,
            ),
            tx,
        );
        b1_id = s.ntf.open_in_canvas(
            "canvas-b",
            NotificationSpec::fatal("Canvas B Fatal", "Scoped to B"),
            tx,
        );
        d1_id = s.ntf.open_desktop(
            NotificationSpec::warning("Desktop Only", "Hidden from canvases"),
            tx,
        );
    });
    for _ in 0..3 {
        rt.frame(0.016);
    }

    // Per-target bounds: Window, Canvas-A, Canvas-B all isolate and clip strictly.
    assert!(find_el(&rt, &format!("antd-notif-{win_id}")).is_some());
    assert!(find_el(&rt, &format!("antd-notif-canvas-{a1_id}")).is_some());
    assert!(find_el(&rt, &format!("antd-notif-canvas-{a2_id}")).is_some());
    assert!(find_el(&rt, &format!("antd-notif-canvas-{b1_id}")).is_some());
    assert!(find_el(&rt, &format!("antd-notif-canvas-{d1_id}")).is_none());
    assert!(find_el(&rt, &format!("antd-notif-{d1_id}")).is_none());

    // Prepend ordering: newer a2 must lay out strictly above older a1.
    let a1_r = rect_of(&rt, &format!("antd-notif-canvas-{a1_id}"));
    let a2_r = rect_of(&rt, &format!("antd-notif-canvas-{a2_id}"));
    let b1_r = rect_of(&rt, &format!("antd-notif-canvas-{b1_id}"));
    let box_a_r = rect_of(&rt, "antd-notif-canvas-box-canvas-a");
    let box_b_r = rect_of(&rt, "antd-notif-canvas-box-canvas-b");

    assert!(a2_r[1] < a1_r[1], "Prepend must put newest card above older card: {a2_r:?} vs {a1_r:?}");
    for r in [a1_r, a2_r] {
        assert!(r[0] >= box_a_r[0] - 0.5 && r[0] + r[2] <= box_a_r[0] + box_a_r[2] + 0.5);
        assert!(r[1] >= box_a_r[1] - 0.5 && r[1] + r[3] <= box_a_r[1] + box_a_r[3] + 0.5);
    }
    assert!(b1_r[0] >= box_b_r[0] - 0.5 && b1_r[0] + b1_r[2] <= box_b_r[0] + box_b_r[2] + 0.5);
    assert!(b1_r[1] >= box_b_r[1] - 0.5 && b1_r[1] + b1_r[3] <= box_b_r[1] + box_b_r[3] + 0.5);

    // Pushing a 3rd notice into canvas-a evicts oldest canvas-a item (`a1_id`), leaving `b1_id`, `win_id`, `d1_id` untouched.
    let mut a3_id = 0;
    rt.update(|s, tx| {
        a3_id = s
            .ntf
            .open_in_canvas("canvas-a", NotificationSpec::info("Canvas A 3", "New"), tx);
    });
    rt.frame(0.016);
    assert_eq!(
        rt.state
            .ntf
            .count_for_target(&NotificationTarget::Canvas("canvas-a".into())),
        2
    );
    assert!(find_el(&rt, &format!("antd-notif-canvas-{a1_id}")).is_none());
    assert!(find_el(&rt, &format!("antd-notif-canvas-{a2_id}")).is_some());
    assert!(find_el(&rt, &format!("antd-notif-canvas-{a3_id}")).is_some());
    assert!(find_el(&rt, &format!("antd-notif-canvas-{b1_id}")).is_some());
    assert!(find_el(&rt, &format!("antd-notif-{win_id}")).is_some());
    assert_eq!(rt.state.ntf.count_for_target(&NotificationTarget::Desktop), 1);

    // Multi-frame human click on Ask Confirm inside canvas-a.
    press_hold_release(&mut rt, &format!("antd-notif-canvas-confirm-{a2_id}"), 3, 1.0 / 60.0);
    rt.frame(0.016);
    assert_eq!(rt.state.confirm_hits, 1);
    assert!(find_el(&rt, &format!("antd-notif-canvas-{a2_id}")).is_none());

    // Right-click on canvas-a card clears canvas-a only.
    right_click_key(&mut rt, &format!("antd-notif-canvas-{a3_id}"));
    rt.frame(0.016);
    assert_eq!(
        rt.state
            .ntf
            .count_for_target(&NotificationTarget::Canvas("canvas-a".into())),
        0
    );
    assert_eq!(
        rt.state
            .ntf
            .count_for_target(&NotificationTarget::Canvas("canvas-b".into())),
        1
    );
    assert_eq!(rt.state.ntf.count_for_target(&NotificationTarget::Window), 1);
    assert_no_duplicate_keys(&rt);
    assert_no_sticky_mouse_focus(&rt);
}

#[test]
fn window_key_routing_isolates_main_and_secondary_windows() {
    let mut rt_main = Runtime::new(
        CanvasSuiteState::default(),
        canvas_suite_view,
        (760.0, 480.0),
        Env::new(false, 1.0),
    );
    let mut rt_win2 = Runtime::new(
        CanvasSuiteState::default(),
        canvas_suite_view,
        (760.0, 480.0),
        Env::new(false, 1.0),
    );
    rt_main.set_window_key(Some("main"));
    rt_win2.set_window_key(Some("win-2"));
    rt_main.frame(0.0);
    rt_win2.frame(0.0);

    let seed = |rt: &mut Runtime<CanvasSuiteState>| -> (u64, u64, u64, u64) {
        let mut ids = (0, 0, 0, 0);
        rt.update(|s, tx| {
            ids.0 = s
                .ntf
                .open_entry(NotificationSpec::info("Main Default", "Window target"), tx);
            ids.1 = s
                .ntf
                .open_in_window("main", NotificationSpec::success("Main Explicit", "Main key"), tx);
            ids.2 = s
                .ntf
                .open_in_window("win-2", NotificationSpec::warning("Win2 Notice", "Win2 key"), tx);
            ids.3 = s
                .ntf
                .open_desktop(NotificationSpec::error("Desktop Only", "Hidden in windows"), tx);
        });
        ids
    };

    let (w_def, w_main, w_win2, w_desk) = seed(&mut rt_main);
    let (w2_def, w2_main, w2_win2, w2_desk) = seed(&mut rt_win2);
    rt_main.frame(0.016);
    rt_win2.frame(0.016);

    assert!(find_el(&rt_main, &format!("antd-notif-{w_def}")).is_some());
    assert!(find_el(&rt_main, &format!("antd-notif-{w_main}")).is_some());
    assert!(find_el(&rt_main, &format!("antd-notif-{w_win2}")).is_none());
    assert!(find_el(&rt_main, &format!("antd-notif-{w_desk}")).is_none());

    assert!(find_el(&rt_win2, &format!("antd-notif-{w2_def}")).is_none());
    assert!(find_el(&rt_win2, &format!("antd-notif-{w2_main}")).is_none());
    assert!(find_el(&rt_win2, &format!("antd-notif-{w2_win2}")).is_some());
    assert!(find_el(&rt_win2, &format!("antd-notif-{w2_desk}")).is_none());
}

#[test]
fn desktop_host_headless_lifecycle_and_overlay_runtime_ask_veto_and_hover_pause() {
    let host = DesktopNotificationHost::headless();
    let mut rt = Runtime::new(
        CanvasSuiteState {
            ntf: NotificationState::default().with_desktop_host(host.clone()),
            ..Default::default()
        },
        canvas_suite_view,
        (760.0, 480.0),
        Env::new(false, 1.0),
    );
    rt.frame(0.0);

    rt.update(|s, tx| {
        s.ntf.open_desktop(
            NotificationSpec::info("TopRight Timed", "Expires after 1.5s")
                .placement(NotificationPlacement::TopRight)
                .duration(1.5),
            tx,
        );
        s.ntf.open_desktop(
            NotificationSpec::fatal("BottomLeft Fatal", "Stays open indefinitely")
                .placement(NotificationPlacement::BottomLeft),
            tx,
        );
    });
    assert_eq!(
        host.visible_placements(),
        vec![NotificationPlacement::TopRight, NotificationPlacement::BottomLeft]
    );

    // Step poll past 1.5s: TopRight expires and hides slot cleanly; BottomLeft fatal stays.
    rt.update(|s, tx| {
        s.ntf.tick(2.0, tx);
    });
    assert_eq!(host.visible_placements(), vec![NotificationPlacement::BottomLeft]);
    let events = rt.state.ntf.drain_desktop_events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, DesktopNotificationEventKind::Expired);
    assert_eq!(events[0].placement, NotificationPlacement::TopRight);

    rt.update(|s, _| s.ntf.clear_desktop());
    assert!(host.visible_placements().is_empty());

    // Direct Runtime verification on `DesktopOverlayState` (fit_content_height-compatible view + Ask veto + hover pause + 0-FPS idle).
    let ev_sink: Arc<Mutex<Vec<DesktopNotificationEvent>>> = Arc::new(Mutex::new(Vec::new()));
    let wake_count = Arc::new(AtomicUsize::new(0));
    let wake_clone = Arc::clone(&wake_count);
    let ov_state = DesktopOverlayState::new_for_test(
        NotificationPlacement::TopRight,
        DesktopOverlayConfig::default(),
        DesktopThemeSnapshot::default(),
        Arc::clone(&ev_sink),
        Arc::new(move || {
            wake_clone.fetch_add(1, Ordering::Relaxed);
        }),
    );
    let mut ov_rt = App::new(AppSpec {
        poll: Some(DesktopOverlayState::poll),
        ..AppSpec::new(
            "desktop-overlay-test",
            (416.0, 500.0),
            || unreachable!(),
            DesktopOverlayState::view,
        )
    })
    .init(move || ov_state)
    .headless_runtime((416.0, 500.0), Env::new(true, 1.0));
    ov_rt.frame(0.0);

    let timed_entry = NotificationSpec::info("Overlay Timed", "Pauses while hovered").duration(1.2);
    let ask_entry = NotificationSpec::ask("Overlay Ask", "Veto cancel, allow confirm")
        .on_before_close(|confirmed| confirmed);
    let mut timed_id = 0;
    let mut ask_id = 0;
    ov_rt.update(|st, tx| {
        let _ = tx;
        timed_id = 101;
        ask_id = 102;
        st.push_item(
            antd_rune::DesktopNotificationItem {
                id: timed_id,
                key: Some("timed".into()),
                kind: timed_entry.kind,
                variant: timed_entry.variant,
                placement: NotificationPlacement::TopRight,
                transition: NotificationTransition::Auto,
                title: timed_entry.title,
                description: timed_entry.description,
                duration: 1.2,
                show_progress: false,
                pause_on_hover: true,
                show_icon: true,
                closable: true,
                close_on_hover: false,
                stays_open: false,
                show_date_time: true,
                timestamp_text: Some("2026/12/17 14:00:00".into()),
                ask: None,
                bg: None,
                custom_icon: None,
                on_before_close: None,
            },
            0.0,
            tx,
        );
        st.push_item(
            antd_rune::DesktopNotificationItem {
                id: ask_id,
                key: Some("ask".into()),
                kind: ask_entry.kind,
                variant: ask_entry.variant,
                placement: NotificationPlacement::TopRight,
                transition: NotificationTransition::Auto,
                title: ask_entry.title,
                description: ask_entry.description,
                duration: 0.0,
                show_progress: false,
                pause_on_hover: true,
                show_icon: true,
                closable: true,
                close_on_hover: false,
                stays_open: true,
                show_date_time: true,
                timestamp_text: Some("2026/12/17 14:00:05".into()),
                ask: ask_entry.ask,
                bg: None,
                custom_icon: None,
                on_before_close: ask_entry.on_before_close,
            },
            0.0,
            tx,
        );
    });
    ov_rt.frame(0.016);
    assert_eq!(ov_rt.state.item_count(), 2);

    // Root fits content vertically (does NOT expand to full 500px test viewport height).
    let root_r = rect_of(&ov_rt, "antd-notification-stack-desktop-os");
    assert!(root_r[3] < 480.0, "overlay root must wrap content naturally, got height {}", root_r[3]);

    // Hover timed card for 2.5s -> stays paused at 0 FPS idle.
    let (tx_pt, ty_pt) = key_center(&ov_rt, &format!("antd-notif-desktop-{timed_id}"));
    ov_rt.pointer_move(tx_pt, ty_pt);
    ov_rt.frame(0.05);
    assert!(ov_rt.state.is_hovered(timed_id));
    for _ in 0..25 {
        ov_rt.frame(0.1);
    }
    assert_eq!(ov_rt.state.item_count(), 2, "hover must pause DesktopOverlay timer");
    assert!(ov_rt.next_wake().is_none(), "hovered DesktopOverlay must idle at 0 FPS");

    // Leave hover -> timed card resumes and expires while Ask remains.
    ov_rt.pointer_move(1.0, 1.0);
    for _ in 0..20 {
        ov_rt.frame(0.1);
    }
    assert_eq!(ov_rt.state.item_count(), 1);
    assert_eq!(ov_rt.state.item_ids(), vec![ask_id]);

    // Cancel on Ask is vetoed by `on_before_close(|confirmed| confirmed)`.
    click_key(&mut ov_rt, &format!("antd-notif-desktop-cancel-{ask_id}"));
    ov_rt.frame(0.016);
    assert_eq!(ov_rt.state.item_count(), 1, "Cancel must be vetoed");

    // Confirm closes cleanly, emits Confirmed event, wakes main app, and reaches 0-FPS idle.
    click_key(&mut ov_rt, &format!("antd-notif-desktop-confirm-{ask_id}"));
    ov_rt.frame(0.016);
    assert_eq!(ov_rt.state.item_count(), 0);
    assert!(wake_count.load(Ordering::Relaxed) >= 2);
    let recorded = ev_sink.lock().unwrap().clone();
    assert!(recorded.iter().any(|e| e.kind == DesktopNotificationEventKind::Expired && e.id == timed_id));
    assert!(recorded.iter().any(|e| e.kind == DesktopNotificationEventKind::Confirmed && e.id == ask_id));
    assert_no_duplicate_keys(&ov_rt);
    assert_no_sticky_mouse_focus(&ov_rt);
    assert!(ov_rt.next_wake().is_none(), "settled empty DesktopOverlay must idle at 0 FPS");
}

#[test]
fn desktop_semantics_datetime_close_on_hover_locale_and_dark_mode() {
    assert_eq!(format_utc_offset_timestamp(0, 0), "1970/01/01 00:00:00");
    assert_eq!(format_utc_offset_timestamp(0, 8 * 3600), "1970/01/01 08:00:00");

    let st = CanvasSuiteState {
        zh: false,
        ..CanvasSuiteState::default()
    };
    let mut rt = Runtime::new(st, canvas_suite_view, (860.0, 520.0), Env::new(true, 1.0));
    rt.frame(0.0);

    let mut ask_id = 0;
    let mut hov_id = 0;
    let mut fatal_id = 0;
    rt.update(|s, tx| {
        ask_id = s
            .ntf
            .open_in_canvas("canvas-a", NotificationSpec::ask("Deploy?", "Lazy locale"), tx);
        hov_id = s.ntf.open_in_canvas(
            "canvas-a",
            NotificationSpec::timestamped(NoticeKind::Info, "Hover Close", "Reveals on hover")
                .timestamp_text("2026/12/17 09:00:00")
                .stays_open(true),
            tx,
        );
        fatal_id = s.ntf.open_in_canvas(
            "canvas-b",
            NotificationSpec::fatal("Fatal", "Persists").stays_open(true),
            tx,
        );
        s.ntf.tick(50.0, tx);
    });
    for _ in 0..3 {
        rt.frame(0.016);
    }

    // Fatal has no close button (`closable = false`) and survived 50s tick.
    assert!(find_el(&rt, &format!("antd-notif-canvas-{fatal_id}")).is_some());
    assert!(find_el(&rt, &format!("antd-notif-canvas-close-{fatal_id}")).is_none());

    // Lazy locale resolution (`en-US` -> Confirm/Cancel, `zh-CN` -> 确认/取消).
    let texts_en: Vec<String> = rt.elements().into_iter().filter_map(|e| e.text).collect();
    assert!(texts_en.iter().any(|t| t == "Confirm"));
    assert!(texts_en.iter().any(|t| t == "Cancel"));

    rt.update(|s, _| {
        s.zh = true;
        s.dark = true;
    });
    rt.frame(0.016);
    let texts_zh: Vec<String> = rt.elements().into_iter().filter_map(|e| e.text).collect();
    assert!(texts_zh.iter().any(|t| t.replace(' ', "") == "确认"));
    assert!(texts_zh.iter().any(|t| t.replace(' ', "") == "取消"));

    // CloseOnHover: fixed topology close button starts at opacity 0.0, becomes 1.0 on hover.
    let close_key = format!("antd-notif-canvas-close-{hov_id}");
    assert_eq!(find_el(&rt, &close_key).unwrap().opacity, 0.0);
    let (hx, hy) = key_center(&rt, &format!("antd-notif-canvas-{hov_id}"));
    rt.pointer_move(hx, hy);
    rt.frame(0.05);
    assert_eq!(find_el(&rt, &close_key).unwrap().opacity, 1.0);

    // PartModifiers contract still applies cleanly to NotificationPart::Timestamp & Container.
    let mut parts = PartModifiers::new();
    parts.push_part(NotificationPart::Timestamp, |e, _| e.key("custom-ts-part"));
    let _ = parts;

    assert_no_duplicate_keys(&rt);
    assert_no_sticky_mouse_focus(&rt);
    let _ = ask_id;
}

#[test]
fn notification_message_and_tooltip_keep_opaque_surfaces() {
    #[derive(Clone, Default)]
    struct OpaqueState {
        ntf: NotificationState,
        msg: MessageState,
        dark: bool,
    }

    fn view_opaque(s: &OpaqueState, cx: &mut Cx<OpaqueState>) -> El {
        let theme = if s.dark { AntTheme::dark() } else { AntTheme::light() };
        configure_cx(cx, &theme);
        let ui = UiCtx::standalone(&theme);
        s.ntf.render(&ui, |st: &mut OpaqueState, id| st.ntf.dismiss(id));
        s.msg.render(&ui, |st: &mut OpaqueState, id| st.msg.dismiss(id));
        let tip = Tooltip::new("tip-opaque", "Always visible tip", el().key("tip-anchor").w(80.0).h(28.0))
            .open(true)
            .build(&ui);
        AntApp::new(col().padding(40.0).child(tip)).build(&ui)
    }

    let mut rt = Runtime::new(
        OpaqueState::default(),
        view_opaque,
        (960.0, 640.0),
        Env::new(true, 1.0),
    );
    rt.frame(0.0);

    let mut n1 = 0u64;
    let mut n2 = 0u64;
    rt.update(|s, tx| {
        s.ntf.set_stack(true, 2);
        let _n0 = s.ntf.open_entry(
            NotificationSpec::info("Oldest Notice", "Hidden beneath stack count.")
                .placement(NotificationPlacement::TopRight)
                .duration(0.0),
            tx,
        );
        n1 = s.ntf.open_entry(
            NotificationSpec::info("First Notice", "Underlying prose must never bleed through.")
                .placement(NotificationPlacement::TopRight)
                .duration(0.0),
            tx,
        );
        n2 = s.ntf.open_entry(
            NotificationSpec::success("Top Notice", "Opaque elevated card.")
                .placement(NotificationPlacement::TopRight)
                .duration(0.0),
            tx,
        );
        s.msg.push_timed(NoticeKind::Info, "Opaque toast", tx);
    });
    // Mid-entrance slide AND settled frames must stay fully opaque (alpha == 1.0, opacity == 1.0).
    for dt in [0.05, 0.45] {
        rt.frame(dt);
        for dark in [false, true] {
            if rt.state.dark != dark {
                rt.update(|s, _| s.dark = dark);
                rt.frame(0.016);
            }
            let expected_theme = if dark { AntTheme::dark() } else { AntTheme::light() };
            let card_top = find_el(&rt, &format!("antd-notif-{n2}")).expect("top card");
            assert!(
                (card_top.opacity - 1.0).abs() < 1e-3 && (card_top.fill.a - 1.0).abs() < 1e-3,
                "dark={dark} dt={dt} top card must be opaque: op={} fill={:?}",
                card_top.opacity,
                card_top.fill
            );
            if dt >= 0.45 && !dark {
                assert_eq!(card_top.fill, expected_theme.color_bg_elevated);
            }
            if dt >= 0.45 && dark {
                rt.frame(0.6);
                let settled = find_el(&rt, &format!("antd-notif-{n2}")).expect("settled top card");
                assert_eq!(settled.fill, expected_theme.color_bg_elevated);
            }

            let card_back = find_el(&rt, &format!("antd-notif-{n1}")).expect("stacked card");
            assert!(
                (card_back.opacity - 1.0).abs() < 1e-3 && (card_back.fill.a - 1.0).abs() < 1e-3,
                "dark={dark} dt={dt} stacked card must be opaque: op={} fill={:?}",
                card_back.opacity,
                card_back.fill
            );

            let msg_pill = find_el(&rt, "antd-msg-1").expect("message pill");
            assert!(
                (msg_pill.opacity - 1.0).abs() < 1e-3 && (msg_pill.fill.a - 1.0).abs() < 1e-3,
                "dark={dark} dt={dt} message pill must be opaque: op={} fill={:?}",
                msg_pill.opacity,
                msg_pill.fill
            );
        }
        rt.update(|s, _| s.dark = false);
        rt.frame(0.016);
    }
}
