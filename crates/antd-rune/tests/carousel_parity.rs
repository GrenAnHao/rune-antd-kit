//! Headless `RuneTestHarness` parity tests for `Carousel`:
//! horizontal/vertical `500ms ease` glide, infinite wrap (2-slide and N-slide),
//! `draggable` 1:1 tracking with edge friction & Escape rollback, `autoplay`/`dotDuration`
//! tween survival + hover pause/resume, `15px` dot hit boxes, and keyboard navigation.
#![forbid(unsafe_code)]

use antd_rune::data_display::carousel::{Carousel, DotPosition};
use antd_rune::prelude::*;
use antd_rune::testing::assertions::{assert_no_duplicate_keys, assert_no_sticky_mouse_focus};
use antd_rune::testing::{RuneTestHarness, run_matrix};
use rune::{Color, El, ElementInfo, Key, col, el, text};

fn find_live<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> ElementInfo {
    h.elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing live element `{key}`"))
}

fn find_prefix<S: 'static>(h: &RuneTestHarness<S>, prefix: &str) -> ElementInfo {
    h.elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref().is_some_and(|k| k.starts_with(prefix)))
        .unwrap_or_else(|| panic!("missing live element with prefix `{prefix}`"))
}

fn make_slides(n: usize) -> Vec<El> {
    (0..n)
        .map(|i| {
            el().fill(hex(0x364D79))
                .center()
                .child(text(format!("{}", i + 1)).color(Color::WHITE))
        })
        .collect()
}

fn assert_never_entered_viewport(samples: &[f32], rx: f32, vp_w: f32, label: &str) {
    for &x in samples {
        assert!(
            x <= rx - vp_w + 1.0 || x >= rx + vp_w - 1.0,
            "{label} crossed visible viewport [{rx}..{}]: x={x}",
            rx + vp_w
        );
    }
}

#[test]
fn carousel_horizontal_glide_curve_infinite_wrap_and_zero_sticky_focus() {
    struct St {
        idx: usize,
        box_w: f32,
    }
    let view = |s: &St, cx: &UiCtx| {
        el().child(
            el().w(s.box_w).child(
                Carousel::new("car-h", s.idx, make_slides(4))
                    .height(160.0)
                    .arrows(true)
                    .infinite(true)
                    .on_change(|st: &mut St, i, _| st.idx = i)
                    .build(cx),
            ),
        )
    };
    let mut h = RuneTestHarness::new(St { idx: 0, box_w: 400.0 }, view, (640.0, 260.0));
    h.pump_rendered_frames(2, 1.0 / 60.0);
    h.pump_until_idle(1.0 / 60.0, 60);
    assert!(!h.runtime().animating());
    assert_no_duplicate_keys(h.runtime());

    let rx = find_live(&h, "car-h").rect[0];
    assert!((find_live(&h, "car-h/slide-0").rect[0] - rx).abs() < 0.5);
    assert!((find_live(&h, "car-h/slide-1").rect[0] - (rx + 400.0)).abs() < 0.5);
    assert!((find_live(&h, "car-h/slide-3").rect[0] - (rx - 400.0)).abs() < 0.5);

    // Forward step 0 -> 1: slide-0 glides [rx -> rx-400], slide-1 glides [rx+400 -> rx],
    // while offscreen wing slide-3 snaps without crossing viewport.
    h.click_key("car-h/next");
    assert_eq!(h.state().idx, 1);
    assert_no_sticky_mouse_focus(h.runtime());
    let (mut xs0, mut xs1, mut xs3) = (Vec::new(), Vec::new(), Vec::new());
    for _ in 0..38 {
        let _ = h.step(1.0 / 60.0);
        xs0.push(find_live(&h, "car-h/slide-0").rect[0]);
        xs1.push(find_live(&h, "car-h/slide-1").rect[0]);
        xs3.push(find_live(&h, "car-h/slide-3").rect[0]);
    }
    assert!(xs1.windows(2).all(|w| w[1] <= w[0] + 0.25) && xs0.windows(2).all(|w| w[1] <= w[0] + 0.25));
    assert!(xs1[4] > rx + 5.0 && xs1[4] < rx + 395.0, "expected smooth mid-flight x, got {}", xs1[4]);
    assert_never_entered_viewport(&xs3, rx, 400.0, "slide-3 wing refill");
    assert!(!h.runtime().animating(), "500ms ease curve should finish inside ~0.63s");
    assert!((find_live(&h, "car-h/slide-1").rect[0] - rx).abs() < 0.5);

    // Step to last slide (3), then wrap forward 3 -> 0 cleanly.
    h.click_key("car-h/next");
    h.pump_until_idle(1.0 / 60.0, 45);
    h.click_key("car-h/next");
    h.pump_until_idle(1.0 / 60.0, 45);
    assert_eq!(h.state().idx, 3);
    assert!((find_live(&h, "car-h/slide-0").rect[0] - (rx + 400.0)).abs() < 0.5);

    h.click_key("car-h/next");
    assert_eq!(h.state().idx, 0);
    let (mut wrap_s0, mut wrap_s2) = (Vec::new(), Vec::new());
    for _ in 0..38 {
        let _ = h.step(1.0 / 60.0);
        wrap_s0.push(find_live(&h, "car-h/slide-0").rect[0]);
        wrap_s2.push(find_live(&h, "car-h/slide-2").rect[0]);
    }
    assert!(wrap_s0[0] > rx && wrap_s0.windows(2).all(|w| w[1] <= w[0] + 0.25));
    assert_never_entered_viewport(&wrap_s2, rx, 400.0, "slide-2 backward wing");
    assert!((find_live(&h, "car-h/slide-0").rect[0] - rx).abs() < 0.5);
    assert!(!h.runtime().animating());

    // Backward wrap 0 -> 3 via prev arrow.
    h.click_key("car-h/prev");
    assert_eq!(h.state().idx, 3);
    let (mut prev_s3, mut prev_s1) = (Vec::new(), Vec::new());
    for _ in 0..38 {
        let _ = h.step(1.0 / 60.0);
        prev_s3.push(find_live(&h, "car-h/slide-3").rect[0]);
        prev_s1.push(find_live(&h, "car-h/slide-1").rect[0]);
    }
    assert!(prev_s3[0] < rx && prev_s3.windows(2).all(|w| w[1] >= w[0] - 0.25));
    assert_never_entered_viewport(&prev_s1, rx, 400.0, "slide-1 forward wing");
    assert!((find_live(&h, "car-h/slide-3").rect[0] - rx).abs() < 0.5);

    // Responsive width resize snaps slots immediately without gliding.
    h.state_mut().box_w = 520.0;
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!((find_live(&h, "car-h/slide-0").rect[0] - (rx + 520.0)).abs() < 1.0);
    assert!(!h.runtime().animating());
}

#[test]
fn carousel_vertical_axis_arrows_2slide_wrap_and_keyboard_roving() {
    struct St {
        v_idx: usize,
        two_idx: usize,
    }
    let view = |s: &St, cx: &UiCtx| {
        el().child(
            col()
                .w(360.0)
                .gap(16.0)
                .child(
                    Carousel::new("car-v", s.v_idx, make_slides(4))
                        .height(120.0)
                        .dot_position(DotPosition::Left)
                        .arrows(true)
                        .infinite(true)
                        .on_change(|st: &mut St, i, _| st.v_idx = i)
                        .build(cx),
                )
                .child(
                    Carousel::new("car-2", s.two_idx, make_slides(2))
                        .height(100.0)
                        .arrows(true)
                        .infinite(true)
                        .on_change(|st: &mut St, i, _| st.two_idx = i)
                        .build(cx),
                ),
        )
    };
    let mut h = RuneTestHarness::new(St { v_idx: 0, two_idx: 0 }, view, (440.0, 320.0));
    h.pump_rendered_frames(2, 1.0 / 60.0);
    h.pump_until_idle(1.0 / 60.0, 45);
    assert_no_duplicate_keys(h.runtime());

    // Dot hit-boxes meet 15px cross-axis accessibility target while button pills match 3px thickness.
    assert!(find_live(&h, "car-v/dot-hit-0").rect[2] >= 14.5);
    assert!(find_live(&h, "car-2/dot-hit-0").rect[3] >= 14.5);
    assert!(find_live(&h, "car-v/dot-0").rect[2] <= 3.5);
    assert!(find_live(&h, "car-2/dot-0").rect[3] <= 3.5);

    let hit_r = find_live(&h, "car-2/dot-hit-1").rect;
    h.runtime_mut().pointer_move(hit_r[0] + hit_r[2] * 0.5, hit_r[1] + 1.0);
    let _ = h.step(1.0 / 60.0);
    h.runtime_mut().pointer_down(hit_r[0] + hit_r[2] * 0.5, hit_r[1] + 1.0);
    let _ = h.step(1.0 / 60.0);
    h.runtime_mut().pointer_up(hit_r[0] + hit_r[2] * 0.5, hit_r[1] + 1.0);
    h.pump_until_idle(1.0 / 60.0, 45);
    assert_eq!(h.state().two_idx, 1);
    h.click_key("car-2/dot-0");
    h.pump_until_idle(1.0 / 60.0, 45);
    assert_eq!(h.state().two_idx, 0);

    // Vertical carousel glides strictly along Y with zero X drift.
    let v_stage = find_live(&h, "car-v/stage").rect;
    h.click_key("car-v/next");
    assert_eq!(h.state().v_idx, 1);
    let mut ys1 = Vec::new();
    for _ in 0..38 {
        let _ = h.step(1.0 / 60.0);
        let r1 = find_live(&h, "car-v/slide-1").rect;
        assert!((r1[0] - v_stage[0]).abs() < 0.5, "vertical slide must not move in X");
        ys1.push(r1[1]);
    }
    assert!(ys1[0] > v_stage[1] && ys1.windows(2).all(|w| w[1] <= w[0] + 0.25));
    assert!((find_live(&h, "car-v/slide-1").rect[1] - v_stage[1]).abs() < 0.5);
    assert!(!h.runtime().animating());

    // Vertical keyboard navigation (Down / Up / End / Home) moves index and focus.
    h.update_state(|_, tx| tx.focus("car-v/dot-1", true));
    let _ = h.step(0.016);
    h.press_key(Key::Down);
    h.pump_until_idle(1.0 / 60.0, 45);
    assert_eq!(h.state().v_idx, 2);
    assert!(find_live(&h, "car-v/dot-2").focused);
    h.press_key(Key::End);
    h.pump_until_idle(1.0 / 60.0, 45);
    assert_eq!(h.state().v_idx, 3);
    h.press_key(Key::Home);
    h.pump_until_idle(1.0 / 60.0, 45);
    assert_eq!(h.state().v_idx, 0);

    // 2-slide infinite wrap: 0 -> 1 -> 0 forward wraps smoothly from right to 0 with no dup keys.
    let c2_x = find_live(&h, "car-2").rect[0];
    h.click_key("car-2/next");
    h.pump_until_idle(1.0 / 60.0, 45);
    assert_eq!(h.state().two_idx, 1);

    h.click_key("car-2/next");
    assert_eq!(h.state().two_idx, 0);
    assert_no_duplicate_keys(h.runtime());
    let mut wrap2_xs = Vec::new();
    for _ in 0..38 {
        let _ = h.step(1.0 / 60.0);
        wrap2_xs.push(find_prefix(&h, "car-2/slide-0").rect[0]);
    }
    assert!(wrap2_xs[0] > c2_x + 5.0 && wrap2_xs.windows(2).all(|w| w[1] <= w[0] + 0.25));
    assert!((find_prefix(&h, "car-2/slide-0").rect[0] - c2_x).abs() < 0.5);
    assert!(!h.runtime().animating());
}

#[test]
fn carousel_draggable_edge_friction_commit_cancel_and_reduced_motion() {
    struct St {
        drag_idx: usize,
        edge_idx: usize,
    }
    let view = |s: &St, cx: &UiCtx| {
        el().child(
            col()
                .w(400.0)
                .gap(12.0)
                .child(
                    Carousel::new("car-drag", s.drag_idx, make_slides(4))
                        .height(140.0)
                        .draggable(true)
                        .arrows(false)
                        .infinite(true)
                        .on_change(|st: &mut St, i, _| st.drag_idx = i)
                        .build(cx),
                )
                .child(
                    Carousel::new("car-edge", s.edge_idx, make_slides(3))
                        .height(120.0)
                        .draggable(true)
                        .arrows(false)
                        .infinite(false)
                        .on_change(|st: &mut St, i, _| st.edge_idx = i)
                        .build(cx),
                ),
        )
    };
    let mut h = RuneTestHarness::new(St { drag_idx: 0, edge_idx: 0 }, view, (480.0, 320.0));
    h.pump_rendered_frames(2, 1.0 / 60.0);
    h.pump_until_idle(1.0 / 60.0, 45);

    // Non-infinite edge friction: dragging right +100px past slide 0 moves ~35px and snaps back.
    let edge_rect = find_live(&h, "car-edge").rect;
    let ex0 = edge_rect[0] + edge_rect[2] * 0.5;
    let ey0 = edge_rect[1] + 40.0;
    h.runtime_mut().pointer_move(ex0, ey0);
    h.runtime_mut().pointer_down(ex0, ey0);
    h.runtime_mut().pointer_move(ex0 + 100.0, ey0);
    let _ = h.step(0.016);
    let dragged_x = find_live(&h, "car-edge/slide-0").rect[0] - edge_rect[0];
    assert!((dragged_x - 35.0).abs() < 2.0, "expected 0.35 edge friction ~35px, got {dragged_x}");
    h.runtime_mut().pointer_up(ex0 + 100.0, ey0);
    h.pump_until_idle(1.0 / 60.0, 45);
    assert_eq!(h.state().edge_idx, 0);

    // Short drag < span/5 stays on slide 0; Escape-cancelled drag rolls back immediately.
    h.drag_key("car-drag", (-40.0, 0.0), 4);
    h.pump_until_idle(1.0 / 60.0, 45);
    assert_eq!(h.state().drag_idx, 0);

    h.drag_and_cancel_with_escape("car-drag", (-140.0, 0.0), 6);
    h.pump_until_idle(1.0 / 60.0, 45);
    assert_eq!(h.state().drag_idx, 0);

    // Full swipe >= span/5 commits next slide cleanly.
    h.drag_key("car-drag", (-140.0, 0.0), 6);
    h.pump_until_idle(1.0 / 60.0, 45);
    assert_eq!(h.state().drag_idx, 1);

    // Reduced-motion mode settles transitions in 1 frame with 0-FPS idle.
    let mut rm = RuneTestHarness::new(
        (),
        |_, cx| {
            el().child(
                el().w(360.0).child(
                    Carousel::new("car-rm", 0, make_slides(4))
                        .height(120.0)
                        .arrows(false)
                        .build(cx),
                ),
            )
        },
        (420.0, 200.0),
    );
    let mut reduced = rm.theme();
    reduced.motion = false;
    rm.set_theme(reduced);
    rm.pump_rendered_frames(2, 1.0 / 60.0);
    rm.click_key("car-rm/dot-3");
    assert!(!rm.runtime().animating(), "reduced motion Carousel must settle instantaneously");
    assert!((find_live(&rm, "car-rm/slide-3").rect[0] - find_live(&rm, "car-rm").rect[0]).abs() < 0.5);
}

#[test]
fn carousel_autoplay_tick_tween_persistence_hover_pause_and_8way_matrix() {
    #[derive(Clone, Default)]
    struct AutoSt {
        unrelated_bumps: u32,
    }
    let view = |s: &AutoSt, cx: &UiCtx| {
        let _ = s.unrelated_bumps;
        el().child(
            col()
                .w(400.0)
                .gap(12.0)
                .child(
                    Carousel::new("car-auto", 0, make_slides(4))
                        .height(120.0)
                        .autoplay(true)
                        .dot_duration(true)
                        .autoplay_speed(1000.0)
                        .pause_on_hover(true)
                        .build(cx),
                )
                .child(
                    Carousel::new("car-auto-fin", 0, make_slides(2))
                        .height(100.0)
                        .infinite(false)
                        .autoplay(true)
                        .autoplay_badge(false)
                        .autoplay_speed(1000.0)
                        .build(cx),
                ),
        )
    };
    let mut h = RuneTestHarness::new(AutoSt::default(), view, (460.0, 280.0));
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let ui_cx = UiCtx::new(h.theme(), h.locale(), h.store(), h.host());

    // Tick on missing key must leave store untouched and schedule nothing.
    let miss_before = h.store().active_entry_count();
    let miss = h.update_state(|_, tx| Carousel::tick(&ui_cx, "missing-car", 3, 1000.0, 0.5, tx));
    assert_eq!(miss, None);
    assert_eq!(h.store().active_entry_count(), miss_before);

    // Unrelated view rebuilds keep active progress key `dot-prog-0-1` alive without reset.
    let _ = h.update_state(|_, tx| Carousel::tick(&ui_cx, "car-auto", 4, 1000.0, 0.0, tx));
    h.state_mut().unrelated_bumps += 1;
    h.pump_rendered_frames(2, 0.1);
    assert!(h.elements().iter().any(|e| !e.exiting && e.key.as_deref() == Some("car-auto/dot-prog-0-1")));

    // Hover at t=0.45s pauses dotDuration cleanly at 0-FPS idle and records elapsed time.
    let cr = find_live(&h, "car-auto").rect;
    h.runtime_mut().pointer_move(cr[0] + cr[2] * 0.5, cr[1] + cr[3] * 0.5);
    let _ = h.step(0.016);
    let paused_res = h.update_state(|_, tx| Carousel::tick(&ui_cx, "car-auto", 4, 1000.0, 0.45, tx));
    assert_eq!(paused_res, None);
    h.pump_until_idle(1.0 / 60.0, 40);
    assert!(!h.runtime().animating(), "hovered Carousel must rest at 0-FPS idle");
    assert!(h.runtime().next_wake().is_none());

    // Unhover and resume: remaining ~0.55s advances cleanly to slide 1 with animated glide!
    h.runtime_mut().pointer_move(cr[0] + cr[2] + 20.0, cr[1] + 5.0);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert_eq!(
        h.update_state(|_, tx| Carousel::tick(&ui_cx, "car-auto", 4, 1000.0, 2.0, tx)),
        None
    );
    let adv = h.update_state(|_, tx| Carousel::tick(&ui_cx, "car-auto", 4, 1000.0, 2.6, tx));
    assert_eq!(adv, Some(1));
    assert!(h.runtime().animating(), "autoplay tick must call tx.animated() so slides glide smoothly");
    h.pump_until_idle(1.0 / 60.0, 45);
    assert!((find_live(&h, "car-auto/slide-1").rect[0] - cr[0]).abs() < 0.5);

    // Manual click resets countdown generation (`run_gen` advances to 3) cleanly.
    h.click_key("car-auto/dot-2");
    assert!(h.elements().iter().any(|e| !e.exiting && e.key.as_deref() == Some("car-auto/dot-prog-2-3")));

    // Non-infinite autoplay advances 0 -> 1 then stops cleanly at last slide with no further advance.
    let _ = h.update_state(|_, tx| Carousel::tick(&ui_cx, "car-auto-fin", 2, 1000.0, 0.0, tx));
    assert_eq!(h.update_state(|_, tx| Carousel::tick(&ui_cx, "car-auto-fin", 2, 1000.0, 1.1, tx)), Some(1));
    assert_eq!(h.update_state(|_, tx| Carousel::tick(&ui_cx, "car-auto-fin", 2, 1000.0, 5.0, tx)), None);

    // 8-way Light/Dark x Standard/IdeDense x en-US/zh-CN matrix passes cleanly with 0 overflows.
    run_matrix(
        (520.0, 240.0),
        || (),
        |_, ui| {
            el().child(
                el().w(440.0).child(
                    Carousel::new("car-mx", 0, make_slides(3))
                        .height(140.0)
                        .arrows(true)
                        .build(ui),
                ),
            )
        },
        |hm, _variant| {
            hm.pump_rendered_frames(1, 1.0 / 60.0);
            hm.click_key("car-mx/next");
            hm.pump_until_idle(1.0 / 60.0, 45);
            assert!(!hm.animating());
            assert_no_duplicate_keys(hm.runtime());
        },
    );
}
