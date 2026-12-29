#![forbid(unsafe_code)]

//! Sprint 31 headless E2E verification for `Notification` Ant Design v5/v6 1:1 parity:
//! 1. All 6 placements (`top`, `bottom`, `topLeft`, `topRight`, `bottomLeft`, `bottomRight`) +
//!    custom `top`/`bottom` offsets and `width`.
//! 2. Default-enabled 3D card-deck stacking (`threshold = 3`): collapsed progressive scale/offset
//!    & hidden 4th+ cards, hover fan-out (`16px` gap, `scale = 1.0`, `opacity = 1.0`), and
//!    mouse-leave collapse back to the 3D deck.
//! 3. `show_progress` + `pause_on_hover: true` freezing both expiry AND live progress bar width
//!    while settling to `0 FPS` idle on hover and resuming smoothly on leave; `pause_on_hover: false`
//!    continuing countdown while hovered; custom linear-gradient `progress_bg`.
//! 4. In-place keyed update (`open_or_update` / `open_entry`) with zero duplicate count.
//! 5. `max_count` eviction, `destroy(key)`, and `destroy_all()`.
//! 6. Enter/exit animations settling strictly to `0 FPS` idle (`!rt.animating() && next_wake.is_none()`).

use std::rc::Rc;

use antd_primitives::app_root::{AntApp, configure_cx};
use antd_primitives::context::UiCtx;
use antd_primitives::host::HeadlessHost;
use antd_primitives::store::WidgetStore;
use antd_tokens::locale::AntLocale;
use antd_tokens::theme::AntTheme;
use antd_tokens::types::hex;
use antd_widgets::feedback::{
    NoticeKind, NotificationFill, NotificationPlacement, NotificationSpec, NotificationState,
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
        ..AppSpec::new("notif-parity-e2e", (VW, VH), State::default, view)
    })
    .init(move || State {
        ntf,
        store: WidgetStore::new(),
    });
    let mut rt = app.headless_runtime((VW, VH), Env::new(true, 1.0));
    rt.frame(0.0);
    rt
}

fn find_el(rt: &Runtime<State>, key: &str) -> Option<ElementInfo> {
    rt.elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some(key))
}

fn rect_of(rt: &Runtime<State>, key: &str) -> [f32; 4] {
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

fn settle(rt: &mut Runtime<State>, max_frames: usize) {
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
        assert!(
            (r[2] - 400.0).abs() < 1.0,
            "{pl:?} expected width 400, got {}",
            r[2]
        );
        match pl {
            NotificationPlacement::Top => {
                let cx = r[0] + r[2] * 0.5;
                assert!((cx - VW * 0.5).abs() < 1.5, "Top must center: {r:?}");
                assert!((r[1] - 40.0).abs() < 1.5, "Top must respect top=40: {r:?}");
            }
            NotificationPlacement::Bottom => {
                let cx = r[0] + r[2] * 0.5;
                assert!((cx - VW * 0.5).abs() < 1.5, "Bottom must center: {r:?}");
                assert!(
                    (r[1] + r[3] - (VH - 36.0)).abs() < 1.5,
                    "Bottom must respect bottom=36: {r:?}"
                );
            }
            NotificationPlacement::TopLeft => {
                assert!((r[0] - 24.0).abs() < 1.5 && (r[1] - 40.0).abs() < 1.5, "TopLeft: {r:?}");
            }
            NotificationPlacement::TopRight => {
                assert!(
                    (r[0] + r[2] - (VW - 24.0)).abs() < 1.5 && (r[1] - 40.0).abs() < 1.5,
                    "TopRight: {r:?}"
                );
            }
            NotificationPlacement::BottomLeft => {
                assert!(
                    (r[0] - 24.0).abs() < 1.5 && (r[1] + r[3] - (VH - 36.0)).abs() < 1.5,
                    "BottomLeft: {r:?}"
                );
            }
            NotificationPlacement::BottomRight => {
                assert!(
                    (r[0] + r[2] - (VW - 24.0)).abs() < 1.5
                        && (r[1] + r[3] - (VH - 36.0)).abs() < 1.5,
                    "BottomRight: {r:?}"
                );
            }
        }
    }
    assert!(!rt.animating() && rt.next_wake().is_none(), "persistent notices must idle at 0 FPS");
}

#[test]
fn e2e_default_3d_card_deck_stack_hover_fan_out_and_collapse() {
    let ntf = NotificationState::default();
    assert!(ntf.stack.enabled, "3D stack must be enabled by default");
    assert_eq!(ntf.stack.threshold, 3, "default stack threshold must be 3");
    assert_eq!(ntf.max_count, 0, "default max_count must be unlimited (0)");

    let mut rt = make_rt(ntf);
    let mut ids = Vec::new();
    rt.update(|s, tx| {
        for i in 1..=5 {
            let id = s.ntf.open_entry(
                NotificationSpec::new(
                    NoticeKind::Info,
                    format!("Card {i}"),
                    "Multi-line body text for stack deck geometry verification.",
                )
                .placement(NotificationPlacement::TopRight)
                .duration(0.0),
                tx,
            );
            ids.push(id);
        }
    });
    settle(&mut rt, 80);
    assert_eq!(rt.state.ntf.items.len(), 5);

    // Collapsed deck order: ids[4]=depth 0 (front), ids[3]=depth 1, ids[2]=depth 2, ids[1]/ids[0]=hidden.
    let s0 = find_el(&rt, &format!("antd-notif-slot-{}", ids[4])).unwrap();
    let s1 = find_el(&rt, &format!("antd-notif-slot-{}", ids[3])).unwrap();
    let s2 = find_el(&rt, &format!("antd-notif-slot-{}", ids[2])).unwrap();
    let s3 = find_el(&rt, &format!("antd-notif-slot-{}", ids[1])).unwrap();
    let s4 = find_el(&rt, &format!("antd-notif-slot-{}", ids[0])).unwrap();

    assert!((s0.opacity - 1.0).abs() < 0.01);
    assert!((s1.opacity - 1.0).abs() < 0.01);
    assert!((s2.opacity - 1.0).abs() < 0.01);
    assert!(s3.opacity < 0.05 && s4.opacity < 0.05, "4th+ cards must hide in collapsed deck");

    // Progressive width scale (1.0 / 0.94 / 0.88) and 8px downward bottom-edge peek steps
    // (`origin(0.5, 1.0)` anchors scale at the bottom edge so cards peek crisply underneath).
    let b0 = s0.rect[1] + s0.rect[3];
    let b1 = s1.rect[1] + s1.rect[3];
    let b2 = s2.rect[1] + s2.rect[3];
    assert!((s1.rect[2] / s0.rect[2] - 0.94).abs() < 0.02, "depth 1 scale: {:?}", (s0.rect, s1.rect));
    assert!((s2.rect[2] / s0.rect[2] - 0.88).abs() < 0.02, "depth 2 scale: {:?}", (s0.rect, s2.rect));
    assert!((b1 - b0 - 8.0).abs() < 1.5, "depth 1 bottom peek offset: b0={b0} b1={b1} rects={:?}", (s0.rect, s1.rect));
    assert!((b2 - b0 - 16.0).abs() < 1.5, "depth 2 bottom peek offset: b0={b0} b2={b2} rects={:?}", (s0.rect, s2.rect));

    // Hover the stack -> smooth fan-out showing all 5 cards at full width/opacity with 16px gaps.
    let hx = s0.rect[0] + s0.rect[2] * 0.5;
    let hy = s0.rect[1] + s0.rect[3] * 0.5;
    rt.pointer_move(hx, hy);
    settle(&mut rt, 80);

    let mut prev_bottom: Option<f32> = None;
    for &id in ids.iter().rev() {
        let sl = find_el(&rt, &format!("antd-notif-slot-{id}")).unwrap();
        assert!((sl.opacity - 1.0).abs() < 0.02, "expanded card {id} must be fully visible");
        assert!(
            (sl.rect[2] - 384.0).abs() < 1.5,
            "expanded card {id} must scale back to 1.0 (384px), got {}",
            sl.rect[2]
        );
        if let Some(pb) = prev_bottom {
            assert!(
                (sl.rect[1] - pb - 16.0).abs() < 2.0,
                "expanded card {id} gap expected 16px, got {}",
                sl.rect[1] - pb
            );
        }
        prev_bottom = Some(sl.rect[1] + sl.rect[3]);
    }
    assert!(!rt.animating() && rt.next_wake().is_none(), "expanded stack must settle to 0 FPS");

    // Leave pointer -> smoothly collapses back into 3D deck.
    rt.pointer_move(20.0, 20.0);
    settle(&mut rt, 80);
    let c1 = find_el(&rt, &format!("antd-notif-slot-{}", ids[3])).unwrap();
    let c3 = find_el(&rt, &format!("antd-notif-slot-{}", ids[1])).unwrap();
    assert!((c1.rect[2] / 384.0 - 0.94).abs() < 0.02, "re-collapsed depth 1 scale");
    assert!(c3.opacity < 0.05, "re-collapsed 4th card must hide again");
    assert!(!rt.animating() && rt.next_wake().is_none(), "re-collapsed stack must settle to 0 FPS");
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

    // Hover the pause_on_hover card -> progress width & expiry freeze; settle to 0 FPS if alone.
    let pr = rect_of(&rt, &format!("antd-notif-{pause_id}"));
    rt.pointer_move(pr[0] + pr[2] * 0.5, pr[1] + pr[3] * 0.5);
    rt.frame(0.05);
    let frozen_w = progress_bar_width(&rt, pause_id);
    assert!(frozen_w > 100.0 && frozen_w < 368.0, "expected partial bar width, got {frozen_w}");

    // Advance while hovered: pause_id stays frozen; nopause_id shrinks & expires!
    let nr = rect_of(&rt, &format!("antd-notif-{nopause_id}"));
    let _ = nr;
    for _ in 0..45 {
        rt.frame(1.0 / 60.0);
    }
    let still_frozen_w = progress_bar_width(&rt, pause_id);
    assert!(
        (still_frozen_w - frozen_w).abs() < 1.0,
        "paused progress bar must not shrink: {frozen_w} vs {still_frozen_w}"
    );
    let np_mid_w = progress_bar_width(&rt, nopause_id);
    assert!(np_mid_w < frozen_w - 80.0, "unpaused card must keep shrinking: {np_mid_w} vs {frozen_w}");

    // Hover directly over no-pause card and advance past expiry (plus exit transition): it closes anyway!
    let npr = rect_of(&rt, &format!("antd-notif-{nopause_id}"));
    rt.pointer_move(npr[0] + npr[2] * 0.5, npr[1] + npr[3] * 0.5);
    for _ in 0..80 {
        rt.frame(1.0 / 60.0);
    }
    assert!(
        rt.state.ntf.items.iter().all(|n| n.id != nopause_id),
        "pause_on_hover=false item must be removed from queue while hovered: items={:?}",
        rt.state.ntf.items
    );
    let slot_left = find_el(&rt, &format!("antd-notif-slot-{nopause_id}"));
    let card_left = find_el(&rt, &format!("antd-notif-{nopause_id}"));
    let all_left: Vec<_> = rt
        .elements()
        .into_iter()
        .filter(|e| e.key.as_deref() == Some(&format!("antd-notif-{nopause_id}")) || e.key.as_deref() == Some(&format!("antd-notif-slot-{nopause_id}")))
        .map(|e| (e.key, e.exiting, e.opacity, e.rect))
        .collect();
    assert!(
        slot_left.is_none() && card_left.is_none(),
        "pause_on_hover=false element must disappear after exit while hovered: slot={slot_left:?} card={card_left:?} all={all_left:?} anim={}",
        rt.animating()
    );

    // Now re-hover pause_id and verify strict 0 FPS idle when only paused card remains!
    rt.pointer_move(pr[0] + pr[2] * 0.5, pr[1] + pr[3] * 0.5);
    settle(&mut rt, 60);
    assert!(rt.state.ntf.items.iter().any(|n| n.id == pause_id));
    assert!(
        !rt.animating() && rt.next_wake().is_none(),
        "only paused notice alive -> must settle to 0 FPS idle"
    );

    // Leave hover -> resumes from paused fraction and expires cleanly, settling to 0 FPS!
    rt.pointer_move(800.0, 400.0);
    for _ in 0..150 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.state.ntf.items.is_empty(), "resumed notice must expire cleanly");
    assert!(!rt.animating() && rt.next_wake().is_none(), "after exit settles -> strict 0 FPS idle");
}

#[test]
fn e2e_in_place_key_update_max_count_destroy_and_idle() {
    let mut ntf = NotificationState::default();
    ntf.set_max_count(3);
    let mut rt = make_rt(ntf);

    let mut first_id = 0u64;
    let mut second_id = 0u64;
    rt.update(|s, tx| {
        first_id = s.ntf.open_entry(
            NotificationSpec::new(NoticeKind::Loading, "Initial Title", "Initial body")
                .key("sync-key")
                .duration(0.0),
            tx,
        );
        second_id = s.ntf.open_entry(
            NotificationSpec::new(NoticeKind::Success, "Updated Title", "Updated body")
                .key("sync-key")
                .duration(1.0),
            tx,
        );
    });
    assert_eq!(first_id, second_id, "keyed update must reuse existing entry id");
    assert_eq!(rt.state.ntf.items.len(), 1, "keyed update must not duplicate card");
    assert_eq!(rt.state.ntf.items[0].title, "Updated Title");
    assert_eq!(rt.state.ntf.items[0].description, "Updated body");
    assert_eq!(rt.state.ntf.items[0].kind, NoticeKind::Success);

    // Test max_count = 3 eviction.
    rt.update(|s, tx| {
        for i in 1..=4 {
            s.ntf.open_entry(
                NotificationSpec::new(NoticeKind::Info, format!("M{i}"), "Body")
                    .key(format!("m-{i}"))
                    .duration(0.0),
                tx,
            );
        }
    });
    assert_eq!(rt.state.ntf.items.len(), 3);
    assert!(rt.state.ntf.items.iter().all(|n| n.key.as_deref() != Some("sync-key")));
    assert!(rt.state.ntf.items.iter().all(|n| n.key.as_deref() != Some("m-1")));

    // Test destroy(key) and destroy_all().
    rt.update(|s, _| s.ntf.dismiss_by_key("m-2"));
    assert_eq!(rt.state.ntf.items.len(), 2);
    rt.update(|s, _| s.ntf.destroy_all());
    settle(&mut rt, 90);
    if let Some(w) = rt.next_wake() {
        // One-shot wake previously scheduled for the replaced `sync-key` (duration=1.0) fires once and clears.
        rt.frame(w.as_secs_f64() + 0.02);
        settle(&mut rt, 10);
    }
    assert!(rt.state.ntf.items.is_empty());
    assert!(
        !rt.animating() && rt.next_wake().is_none(),
        "empty notification queue must settle to 0 FPS: animating={} next_wake={:?}",
        rt.animating(),
        rt.next_wake()
    );
}

#[test]
fn e2e_mixed_height_stack_hides_buried_content_and_fans_out_on_hover() {
    use antd_widgets::feedback::NotificationStackConfig;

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
            // Front card is intentionally shorter (1-line description, no icon).
            ids.push(s.ntf.open_entry(
                NotificationSpec::new(NoticeKind::Info, "Notification Title", "description.")
                    .placement(placement)
                    .duration(0.0)
                    .show_icon(false),
                tx,
            ));
        });
        settle(&mut rt, 80);

        let front_id = ids[3];
        let b1_id = ids[2];
        let b2_id = ids[1];
        let hidden_id = ids[0];

        let front_card = find_el(&rt, &format!("antd-notif-{front_id}")).unwrap();
        let front_content = find_el(&rt, &format!("antd-notif-content-{front_id}")).unwrap();
        assert!((front_content.opacity - 1.0).abs() < 0.01);

        // Buried cards (depth 1, 2): inner content & close button completely hidden, card shell opaque & height-clamped.
        for (depth, bid) in [(1usize, b1_id), (2usize, b2_id)] {
            let card = find_el(&rt, &format!("antd-notif-{bid}")).unwrap();
            let content = find_el(&rt, &format!("antd-notif-content-{bid}")).unwrap();
            let close = find_el(&rt, &format!("antd-notif-close-{bid}")).unwrap();
            assert!(
                content.opacity < 0.01,
                "{placement:?} depth {depth} buried content must be hidden (opacity 0), got {}",
                content.opacity
            );
            assert!(
                close.opacity < 0.01,
                "{placement:?} depth {depth} buried close button must be hidden, got {}",
                close.opacity
            );
            assert!(
                (card.opacity - 1.0).abs() < 0.01 && (card.fill.a - 1.0).abs() < 0.01,
                "{placement:?} depth {depth} card shell must remain opaque"
            );
            assert!(
                card.rect[3] <= front_card.rect[3] + 1.0,
                "{placement:?} depth {depth} card height ({}) must clamp to front height ({})",
                card.rect[3],
                front_card.rect[3]
            );
        }

        // Exact 8px / 16px shelf peek offsets.
        let s0 = find_el(&rt, &format!("antd-notif-slot-{front_id}")).unwrap();
        let s1 = find_el(&rt, &format!("antd-notif-slot-{b1_id}")).unwrap();
        let s2 = find_el(&rt, &format!("antd-notif-slot-{b2_id}")).unwrap();
        let s3 = find_el(&rt, &format!("antd-notif-slot-{hidden_id}")).unwrap();
        if placement == NotificationPlacement::TopRight {
            let b0 = s0.rect[1] + s0.rect[3];
            let b1 = s1.rect[1] + s1.rect[3];
            let b2 = s2.rect[1] + s2.rect[3];
            assert!((b1 - b0 - 8.0).abs() < 1.5, "TopRight peek 1: b0={b0} b1={b1}");
            assert!((b2 - b0 - 16.0).abs() < 1.5, "TopRight peek 2: b0={b0} b2={b2}");
        } else {
            let t0 = s0.rect[1];
            let t1 = s1.rect[1];
            let t2 = s2.rect[1];
            assert!((t0 - t1 - 8.0).abs() < 1.5, "BottomRight peek 1: t0={t0} t1={t1}");
            assert!((t0 - t2 - 16.0).abs() < 1.5, "BottomRight peek 2: t0={t0} t2={t2}");
        }
        assert!(s3.opacity < 0.05, "{placement:?} depth 3 slot must be hidden");

        // Hover front card -> fan out restores full natural height & opacity == 1.0 on all cards.
        rt.pointer_move(
            s0.rect[0] + s0.rect[2] * 0.5,
            s0.rect[1] + s0.rect[3] * 0.5,
        );
        settle(&mut rt, 80);

        let exp_front_h = find_el(&rt, &format!("antd-notif-{front_id}")).unwrap().rect[3];
        for &id in &ids {
            let content = find_el(&rt, &format!("antd-notif-content-{id}")).unwrap();
            let close = find_el(&rt, &format!("antd-notif-close-{id}")).unwrap();
            assert!(
                content.opacity > 0.99 && close.opacity > 0.99,
                "{placement:?} expanded card {id} content/close must fade back to 1.0"
            );
        }
        let exp_b1_h = find_el(&rt, &format!("antd-notif-{b1_id}")).unwrap().rect[3];
        assert!(
            exp_b1_h > exp_front_h + 15.0,
            "{placement:?} expanded tall card must regain full height: tall={exp_b1_h} front={exp_front_h}"
        );
        assert!(!rt.animating() && rt.next_wake().is_none(), "expanded mixed deck must settle to 0 FPS");

        // Move away -> re-collapses and hides buried content again.
        rt.pointer_move(20.0, 20.0);
        settle(&mut rt, 80);
        let re_b1_content = find_el(&rt, &format!("antd-notif-content-{b1_id}")).unwrap();
        let re_b1_card = find_el(&rt, &format!("antd-notif-{b1_id}")).unwrap();
        assert!(re_b1_content.opacity < 0.01);
        assert!(re_b1_card.rect[3] <= front_card.rect[3] + 1.0);
        assert!(!rt.animating() && rt.next_wake().is_none(), "re-collapsed mixed deck must settle to 0 FPS");
    }
}

#[test]
fn e2e_all_notification_icon_variants_render_complete_unclipped_square() {
    use antd_primitives::icons::AntIcon;
    use antd_primitives::primitives::IconSource;

    let mut ntf = NotificationState::default();
    ntf.set_stack(false, 3);
    let mut rt = make_rt(ntf);

    let mut icon_ids = Vec::new();
    let mut plain_id = 0u64;
    rt.update(|s, tx| {
        for (i, kind) in [
            NoticeKind::Info,
            NoticeKind::Success,
            NoticeKind::Warning,
            NoticeKind::Error,
        ]
        .into_iter()
        .enumerate()
        {
            icon_ids.push((
                format!("{kind:?}"),
                s.ntf.open_entry(
                    NotificationSpec::new(kind, format!("K-{i}"), "Icon bounds check")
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
                        AntIcon::new(&antd_widgets::icons::SMILE)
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
                    .icon(IconSource::Static(&antd_widgets::icons::STAR)),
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
        assert!(
            icon[2] >= 20.0 && icon[3] >= 20.0 && (icon[2] - icon[3]).abs() < 0.5,
            "{label} icon must be complete unclipped square >= 20px, got {icon:?}"
        );
        assert!(
            icon[0] >= card[0] && icon[1] >= card[1]
                && icon[0] + icon[2] <= card[0] + card[2]
                && icon[1] + icon[3] <= card[1] + card[3],
            "{label} icon {icon:?} must stay strictly inside card {card:?}"
        );
    }
    assert!(
        find_el(&rt, &format!("antd-notif-icon-{plain_id}")).is_none(),
        "show_icon(false) notification must not render an icon box"
    );
}

#[test]
fn e2e_desktop_overlay_work_area_layout_never_clips_across_heights_dpis_and_placements() {
    use std::sync::{Arc, Mutex};
    use antd_widgets::feedback::{
        DesktopNotificationItem, DesktopOverlayConfig, DesktopOverlayState, DesktopThemeSnapshot,
        DesktopWorkArea, NotificationStackConfig, SHADOW_GUTTER, plan_desktop_overlay_layout,
    };

    let cfg = DesktopOverlayConfig::default();
    let heights = [112.0, 128.0, 118.0, 146.0, 112.0, 134.0, 122.0, 140.0, 116.0, 132.0];
    let margin = cfg.margin.max(SHADOW_GUTTER);
    let inset = cfg.inset.max(SHADOW_GUTTER);

    for logical_h in [720.0_f32, 1040.0, 1400.0] {
        for scale in [1.0_f32, 1.25, 1.5, 2.0] {
            let phys_w = (1920.0 * scale).round() as u32;
            let phys_h = (logical_h * scale).round() as u32;
            let wa = DesktopWorkArea::from_physical((0, 0), (phys_w, phys_h), scale);
            for placement in NotificationPlacement::ALL {
                for count in [6usize, 10] {
                    let slice = &heights[..count];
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
                                slice,
                            );
                            assert!(!plan.visible_cards.is_empty());
                            assert!(
                                plan.overlay_rect[1] >= wa.origin_y - 0.5,
                                "overlay top clipped: h={logical_h} s={scale} {placement:?} plan={plan:?}"
                            );
                            assert!(
                                plan.overlay_rect[1] + plan.overlay_rect[3] <= wa.origin_y + wa.height + 0.5,
                                "overlay bottom clipped: h={logical_h} s={scale} {placement:?} plan={plan:?}"
                            );
                            assert!(
                                plan.overlay_rect[0] + SHADOW_GUTTER >= wa.origin_x + inset - 0.5
                                    && plan.overlay_rect[0] + plan.overlay_rect[2] - SHADOW_GUTTER
                                        <= wa.origin_x + wa.width - inset + 0.5,
                                "overlay X out of bounds: h={logical_h} s={scale} {placement:?} plan={plan:?}"
                            );
                            for c in &plan.visible_cards {
                                assert!(
                                    c.top >= wa.origin_y + margin - 0.5,
                                    "card top clipped: h={logical_h} s={scale} {placement:?} c={c:?}"
                                );
                                assert!(
                                    c.bottom <= wa.origin_y + wa.height - margin + 0.5,
                                    "card bottom clipped: h={logical_h} s={scale} {placement:?} c={c:?} wa={wa:?}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    // Live headless Runtime<DesktopOverlayState> check with 6 cards on 720px logical @ 1.25 DPI.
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
                        variant: antd_widgets::feedback::NotificationVariant::Standard,
                        placement: NotificationPlacement::TopRight,
                        transition: antd_widgets::feedback::NotificationTransition::Auto,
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
        let stack_el = ov_rt
            .elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some("antd-notification-stack-desktop-os"))
            .expect("desktop stack");
        let max_overlay_h = wa.height - 2.0 * (cfg.margin - SHADOW_GUTTER);
        assert!(
            stack_el.rect[3] + SHADOW_GUTTER * 2.0 <= max_overlay_h + 1.0,
            "stack_enabled={stack_enabled} stack height {} + gutter exceeds budget {max_overlay_h}",
            stack_el.rect[3]
        );
        for el in ov_rt.elements() {
            if !el.exiting
                && el
                    .key
                    .as_deref()
                    .is_some_and(|k| k.starts_with("antd-notif-desktop-") && k.chars().last().is_some_and(|c| c.is_ascii_digit()))
                && el.opacity > 0.5
            {
                assert!(
                    el.rect[1] + el.rect[3] <= stack_el.rect[1] + stack_el.rect[3] + 0.5,
                    "visible desktop card {:?} clipped past stack {:?}",
                    el.key,
                    (el.rect, stack_el.rect)
                );
            }
        }
        assert!(ov_rt.next_wake().is_none(), "persistent desktop overlay must idle at 0 FPS");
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
            let stage = rt
                .elements()
                .into_iter()
                .find(|e| !e.exiting && e.key.as_deref() == Some("antd-desktop-preview-stage"))
                .expect("preview stage");
            for el in rt.elements() {
                if !el.exiting
                    && el.opacity > 0.5
                    && el
                        .key
                        .as_deref()
                        .is_some_and(|k| k.starts_with("antd-notif-preview-") && k.chars().last().is_some_and(|c| c.is_ascii_digit()))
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
            let card = rt
                .elements()
                .into_iter()
                .find(|e| !e.exiting && e.key.as_deref() == Some(&format!("antd-notif-preview-{front_id}")))
                .unwrap();
            rt.pointer_move(
                card.rect[0] + card.rect[2] * 0.5,
                card.rect[1] + card.rect[3] * 0.5,
            );
            for _ in 0..45 {
                rt.frame(1.0 / 60.0);
            }
            check_inside(&rt, "hovered-expanded");
        }
        assert!(
            !rt.animating() && rt.next_wake().is_none(),
            "desktop preview stack={stack_enabled} must settle to 0 FPS"
        );
    }
}
