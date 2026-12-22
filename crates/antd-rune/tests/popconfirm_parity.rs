#![forbid(unsafe_code)]

//! Comprehensive headless `Runtime` / `RuneTestHarness` parity tests for `Popconfirm` covering
//! all 9 Ant Design v6.7.3 demos, logical state transitions, controlled/uncontrolled lifecycles,
//! `okButtonProps`/`cancelButtonProps`, `styles`/`styles_fn`, `onPopupClick`, `defaultOpen`,
//! local clipped scroll `shift`, and 8-way matrix.

use std::cell::RefCell;
use std::rc::Rc;

use antd_rune::overlay::OverlayCollector;
use antd_rune::prelude::*;
use antd_rune::testing::assertions::{
    assert_focus_returned, assert_no_duplicate_keys, assert_no_sticky_mouse_focus,
};
use antd_rune::testing::drivers::{click_at, click_key, press_hold_release, press_key};
use antd_rune::testing::{RuneTestHarness, run_matrix};
use rune::{Anim, AnimExt, Color, Curve, Easing, Key, ScrollSpec, Transition, col, el, row};

fn has_key<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> bool {
    h.elements()
        .into_iter()
        .any(|e| !e.exiting && e.key.as_deref() == Some(key))
}

fn find_el<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> rune::ElementInfo {
    h.elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing element `{key}`"))
}

fn bottom(r: [f32; 4]) -> f32 {
    r[1] + r[3]
}

#[test]
fn popconfirm_basic_confirm_cancel_escape_and_outside_dismiss() {
    #[derive(Default)]
    struct S {
        open: bool,
        confirms: usize,
        cancels: usize,
        open_events: Vec<bool>,
    }

    let mut h = RuneTestHarness::new(
        S::default(),
        |st, cx| {
            col().padding(80.0).child(
                Popconfirm::new(
                    "pc-b",
                    st.open,
                    "Delete the task",
                    Button::new("Delete").key("pc-b-trig").danger(true).build(cx),
                )
                .description("Are you sure to delete this task?")
                .ok_text("Yes")
                .cancel_text("No")
                .on_open_change(|s: &mut S, next, _| {
                    s.open = next;
                    s.open_events.push(next);
                })
                .on_confirm(|s: &mut S, _| {
                    s.open = false;
                    s.confirms += 1;
                })
                .on_cancel(|s: &mut S, _| {
                    s.open = false;
                    s.cancels += 1;
                })
                .build(cx),
            )
        },
        (640.0, 420.0),
    );
    h.pump_until_idle(1.0 / 60.0, 30);

    // 1. Open -> Yes confirms + closes + calls on_open_change(false)
    click_key(h.runtime_mut(), "pc-b-trig");
    h.pump_until_idle(1.0 / 60.0, 40);
    assert!(h.state().open && has_key(&h, "pc-b/card"));
    assert_no_sticky_mouse_focus(h.runtime());

    click_key(h.runtime_mut(), "pc-b/yes");
    h.pump_until_idle(1.0 / 60.0, 40);
    assert!(!h.state().open && !has_key(&h, "pc-b/card"));
    assert_eq!(h.state().confirms, 1);
    assert_eq!(h.state().cancels, 0);
    assert_eq!(h.state().open_events, vec![true, false]);

    // 2. Open -> No cancels + closes
    click_key(h.runtime_mut(), "pc-b-trig");
    h.pump_until_idle(1.0 / 60.0, 40);
    click_key(h.runtime_mut(), "pc-b/no");
    h.pump_until_idle(1.0 / 60.0, 40);
    assert!(!h.state().open && !has_key(&h, "pc-b/card"));
    assert_eq!(h.state().cancels, 1);

    // 3. Open -> Escape closes WITHOUT invoking on_cancel
    click_key(h.runtime_mut(), "pc-b-trig");
    h.pump_until_idle(1.0 / 60.0, 40);
    press_key(h.runtime_mut(), Key::Escape);
    h.pump_until_idle(1.0 / 60.0, 40);
    assert!(!h.state().open && !has_key(&h, "pc-b/card"));
    assert_eq!(h.state().cancels, 1, "Escape must NOT invoke on_cancel");

    // 4. Open -> outside click closes WITHOUT invoking on_cancel
    click_key(h.runtime_mut(), "pc-b-trig");
    h.pump_until_idle(1.0 / 60.0, 40);
    click_at(h.runtime_mut(), 12.0, 12.0);
    h.pump_until_idle(1.0 / 60.0, 40);
    assert!(!h.state().open && !has_key(&h, "pc-b/card"));
    assert_eq!(h.state().cancels, 1, "outside click must NOT invoke on_cancel");
    assert_no_sticky_mouse_focus(h.runtime());

    // 5. Keyboard Tab -> Enter -> Escape returns focus to trigger and idles at 0 FPS
    press_key(h.runtime_mut(), Key::Tab);
    h.pump_frames(2, 1.0 / 60.0);
    press_key(h.runtime_mut(), Key::Enter);
    h.pump_until_idle(1.0 / 60.0, 40);
    assert!(has_key(&h, "pc-b/card"));
    press_key(h.runtime_mut(), Key::Escape);
    h.pump_until_idle(1.0 / 60.0, 40);
    assert_focus_returned(h.runtime(), "pc-b-trig");
    assert!(!h.animating());
}

#[test]
fn popconfirm_locale_and_empty_text_fallback() {
    let mut h = RuneTestHarness::new(
        (),
        |_, cx| {
            row()
                .padding(80.0)
                .gap(20.0)
                .child(
                    Popconfirm::uncontrolled(
                        "pc-def",
                        "Default locale",
                        Button::new("Default").key("pc-def-btn").build(cx),
                    )
                    .build(cx),
                )
                .child(
                    Popconfirm::uncontrolled(
                        "pc-empty",
                        "Empty fallback",
                        Button::new("Empty").key("pc-empty-btn").build(cx),
                    )
                    .ok_text("")
                    .cancel_text("")
                    .build(cx),
                )
                .child(
                    Popconfirm::uncontrolled(
                        "pc-cust",
                        "Custom",
                        Button::new("Custom").key("pc-cust-btn").build(cx),
                    )
                    .ok_text("Yes")
                    .cancel_text("No")
                    .build(cx),
                )
        },
        (720.0, 360.0),
    );
    h.pump_until_idle(1.0 / 60.0, 20);

    // en-US defaults and empty string fallback
    click_key(h.runtime_mut(), "pc-empty-btn");
    h.pump_until_idle(1.0 / 60.0, 40);
    assert_eq!(find_el(&h, "pc-empty/yes").label.as_deref(), Some("OK"));
    assert_eq!(find_el(&h, "pc-empty/no").label.as_deref(), Some("Cancel"));

    // Switch to zh-CN -> empty string falls back to 确定 / 取消
    h.set_locale(AntLocale::zh_cn());
    h.pump_until_idle(1.0 / 60.0, 20);
    assert_eq!(find_el(&h, "pc-empty/yes").label.as_deref(), Some("确定"));
    assert_eq!(find_el(&h, "pc-empty/no").label.as_deref(), Some("取消"));

    // Custom ok_text / cancel_text overrides locale
    click_key(h.runtime_mut(), "pc-cust-btn");
    h.pump_until_idle(1.0 / 60.0, 40);
    assert_eq!(find_el(&h, "pc-cust/yes").label.as_deref(), Some("Yes"));
    assert_eq!(find_el(&h, "pc-cust/no").label.as_deref(), Some("No"));
}

#[test]
fn popconfirm_12_placements_and_switch_between_triggers() {
    #[derive(Default)]
    struct S {
        active: Option<Placement>,
    }

    let mut h = RuneTestHarness::new(
        S::default(),
        |st, cx| {
            let mk = |code: &'static str, pl: Placement| {
                Popconfirm::new(
                    format!("pl-{code}"),
                    st.active == Some(pl),
                    "Are you sure to delete this task?",
                    Button::new(code).key(format!("pl-btn-{code}")).build(cx).w(80.0),
                )
                .description("Delete the task")
                .placement(pl)
                .ok_text("Yes")
                .cancel_text("No")
                .on_open_change(move |s: &mut S, next, _| {
                    if next {
                        s.active = Some(pl);
                    } else if s.active == Some(pl) {
                        s.active = None;
                    }
                })
                .build(cx)
            };
            col()
                .padding(140.0)
                .gap(8.0)
                .items_center()
                .child(row().gap(8.0).child(mk("TL", Placement::TopLeft)).child(mk("Top", Placement::Top)).child(mk("TR", Placement::TopRight)))
                .child(
                    row()
                        .w(432.0)
                        .justify_between()
                        .child(col().gap(8.0).child(mk("LT", Placement::LeftTop)).child(mk("Left", Placement::Left)).child(mk("LB", Placement::LeftBottom)))
                        .child(col().gap(8.0).child(mk("RT", Placement::RightTop)).child(mk("Right", Placement::Right)).child(mk("RB", Placement::RightBottom))),
                )
                .child(row().gap(8.0).child(mk("BL", Placement::BottomLeft)).child(mk("Bottom", Placement::Bottom)).child(mk("BR", Placement::BottomRight)))
        },
        (1200.0, 720.0),
    );
    h.pump_until_idle(1.0 / 60.0, 30);

    click_key(h.runtime_mut(), "pl-btn-TL");
    h.pump_until_idle(1.0 / 60.0, 40);
    assert_eq!(h.state().active, Some(Placement::TopLeft));
    assert!(has_key(&h, "pl-TL/card"));
    let tl_trig = find_el(&h, "pl-TL/trigger").rect;
    let tl_card = find_el(&h, "pl-TL/card").rect;
    assert!(bottom(tl_card) <= tl_trig[1] + 2.0, "TopLeft must sit above trigger");

    // Switching directly from TL to TR closes TL and opens TR cleanly in 1 click.
    click_key(h.runtime_mut(), "pl-btn-TR");
    h.pump_until_idle(1.0 / 60.0, 40);
    assert_eq!(h.state().active, Some(Placement::TopRight));
    assert!(!has_key(&h, "pl-TL/card"));
    assert!(has_key(&h, "pl-TR/card"));

    // Bottom placement sits below trigger; Right sits to right of trigger.
    click_key(h.runtime_mut(), "pl-btn-Bottom");
    h.pump_until_idle(1.0 / 60.0, 40);
    let b_trig = find_el(&h, "pl-Bottom/trigger").rect;
    let b_card = find_el(&h, "pl-Bottom/card").rect;
    assert!(b_card[1] >= bottom(b_trig) - 2.0);

    click_key(h.runtime_mut(), "pl-btn-Right");
    h.pump_until_idle(1.0 / 60.0, 40);
    let r_trig = find_el(&h, "pl-Right/trigger").rect;
    let r_card = find_el(&h, "pl-Right/card").rect;
    assert!(r_card[0] >= r_trig[0] + r_trig[2] - 2.0);
}

#[test]
fn popconfirm_shift_local_overlay_scroll_and_boundary_clamp() {
    #[derive(Default)]
    struct S {
        centered: bool,
    }

    let mut h = RuneTestHarness::new(
        S::default(),
        |st, cx| {
            let local_overlays = Rc::new(RefCell::new(OverlayCollector::new()));
            let local_cx = UiCtx::from_parts(
                Rc::clone(cx.theme_rc()),
                Rc::clone(cx.locale_rc()),
                local_overlays,
                cx.store().clone(),
                Rc::clone(cx.host()),
                cx.scope(),
            );
            let pop = Popconfirm::new(
                "sh-pc",
                true,
                "Thanks for using antd. Have a nice day !",
                Button::new("Scroll The Window").key("sh-btn").primary().build(&local_cx),
            )
            .placement(Placement::Top)
            .boundary_key("sh-frame")
            .map_part(PopconfirmPart::Title, |e, _| e.key("sh-title"))
            .build(&local_cx);
            let local_ov = local_cx.drain_overlays().into_elements();
            let scroll = el()
                .key("sh-scroll")
                .w_full()
                .h_full()
                .scroll(ScrollSpec { stick_bottom: false })
                .scroll_xy()
                .child(col().w(1200.0).h(720.0).center().child(pop));
            let _ = st.centered;
            el().key("sh-frame")
                .w(420.0)
                .h(260.0)
                .clip_soft(0.0)
                .child(scroll)
                .children(local_ov)
        },
        (560.0, 380.0),
    );
    h.update_state(|st, tx| {
        st.centered = true;
        tx.scroll_to_instant_f64("sh-scroll", 390.0, 230.0);
    });
    h.pump_until_idle(1.0 / 60.0, 40);

    let frame_r = find_el(&h, "sh-frame").rect;
    let card_r = find_el(&h, "sh-pc/card").rect;
    let title_r = find_el(&h, "sh-title").rect;
    assert!(title_r[3] <= 26.0, "shift title must stay single-line, got h={}", title_r[3]);
    assert!(card_r[0] >= frame_r[0] - 0.5 && card_r[0] + card_r[2] <= frame_r[0] + frame_r[2] + 0.5);

    // Controlled open=true without on_open_change stays open on Escape and outside click.
    press_key(h.runtime_mut(), Key::Escape);
    h.pump_until_idle(1.0 / 60.0, 20);
    assert!(has_key(&h, "sh-pc/card"));
    click_at(h.runtime_mut(), 4.0, 4.0);
    h.pump_until_idle(1.0 / 60.0, 20);
    assert!(has_key(&h, "sh-pc/card"));

    // Scroll close to top edge -> card flips/clamps within sh-frame bounds.
    h.update_state(|_, tx| {
        tx.scroll_to_instant_f64("sh-scroll", 390.0, 340.0);
    });
    h.pump_until_idle(1.0 / 60.0, 40);
    let card_after = find_el(&h, "sh-pc/card").rect;
    assert!(
        card_after[1] >= frame_r[1] - 0.5 && bottom(card_after) <= bottom(frame_r) + 0.5,
        "clamped Popconfirm must stay inside sh-frame: card={card_after:?}, frame={frame_r:?}"
    );
}

#[test]
fn popconfirm_dynamic_trigger_conditional_states() {
    struct S {
        direct: bool,
        open: bool,
        next_steps: usize,
        cancels: usize,
    }

    let mut h = RuneTestHarness::new(
        S { direct: true, open: false, next_steps: 0, cancels: 0 },
        |st, cx| {
            col()
                .padding(80.0)
                .gap(16.0)
                .child(
                    Popconfirm::new(
                        "dt-pc",
                        st.open,
                        "Delete the task",
                        Button::new("Delete a task").key("dt-trig").danger(true).build(cx),
                    )
                    .description("Are you sure to delete this task?")
                    .on_open_change(|s: &mut S, next, _| {
                        if !next {
                            s.open = false;
                        } else if s.direct {
                            s.next_steps += 1;
                        } else {
                            s.open = true;
                        }
                    })
                    .on_confirm(|s: &mut S, _| {
                        s.open = false;
                        s.next_steps += 1;
                    })
                    .on_cancel(|s: &mut S, _| {
                        s.open = false;
                        s.cancels += 1;
                    })
                    .build(cx),
                )
                .child(
                    Switch::new("dt-sw", st.direct)
                        .label("Whether directly execute")
                        .on_change(|s: &mut S| s.direct = !s.direct)
                        .build(cx),
                )
        },
        (560.0, 360.0),
    );
    h.pump_until_idle(1.0 / 60.0, 30);

    // Default direct=true executes directly without opening popup.
    click_key(h.runtime_mut(), "dt-trig");
    h.pump_until_idle(1.0 / 60.0, 30);
    assert_eq!(h.state().next_steps, 1);
    assert!(!h.state().open && !has_key(&h, "dt-pc/card"));

    // Toggle switch off -> clicking opens Popconfirm.
    click_key(h.runtime_mut(), "dt-sw");
    h.pump_until_idle(1.0 / 60.0, 30);
    assert!(!h.state().direct);

    click_key(h.runtime_mut(), "dt-trig");
    h.pump_until_idle(1.0 / 60.0, 30);
    assert!(h.state().open && has_key(&h, "dt-pc/card"));

    click_key(h.runtime_mut(), "dt-pc/no");
    h.pump_until_idle(1.0 / 60.0, 30);
    assert_eq!(h.state().cancels, 1);
    assert!(!h.state().open);

    click_key(h.runtime_mut(), "dt-trig");
    h.pump_until_idle(1.0 / 60.0, 30);
    press_key(h.runtime_mut(), Key::Escape);
    h.pump_until_idle(1.0 / 60.0, 30);
    assert!(!h.state().open && h.state().cancels == 1);

    click_key(h.runtime_mut(), "dt-trig");
    h.pump_until_idle(1.0 / 60.0, 30);
    click_key(h.runtime_mut(), "dt-pc/yes");
    h.pump_until_idle(1.0 / 60.0, 30);
    assert_eq!(h.state().next_steps, 2);
}

#[test]
fn popconfirm_controlled_async_and_uncontrolled_promise_lifecycles() {
    #[derive(Default)]
    struct S {
        async_open: bool,
        async_loading: bool,
        async_seq: u64,
        async_ok_clicks: usize,
        async_cancels: usize,
        prom_ok_clicks: usize,
        prom_cancels: usize,
        prom_open_events: Vec<bool>,
    }

    let mut h = RuneTestHarness::new(
        S::default(),
        |st, cx| {
            let tok = st.async_seq.max(1);
            let mut timer = el()
                .key("ctrl-async-timer")
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .inert()
                .a11y_hidden()
                .transition(Transition::none())
                .animated_changes()
                .opacity(if st.async_loading { 1.0 } else { 0.0 });
            if st.async_loading {
                timer = timer
                    .opacity_motion(Curve::tween(0.30, Easing::LINEAR).completion(tok))
                    .on_anim_complete_handler(move |s_acc, done_tok, finished, tx| {
                        if done_tok == tok && finished {
                            let s = s_acc.downcast::<S>();
                            if s.async_loading && s.async_seq.max(1) == tok {
                                s.async_open = false;
                                s.async_loading = false;
                                tx.animated();
                            }
                        }
                    });
            } else {
                timer = timer.opacity_motion(Anim::INSTANT);
            }

            let ctrl_async = Popconfirm::new(
                "pc-async",
                st.async_open,
                "Title",
                Button::new("Async")
                    .key("pc-async-btn")
                    .primary()
                    .on_press(|s: &mut S| s.async_open = true)
                    .build(cx),
            )
            .description("Async controlled")
            .ok_button_props(PopconfirmButtonProps::new().loading(st.async_loading))
            .on_confirm(|s: &mut S, tx| {
                s.async_ok_clicks += 1;
                s.async_loading = true;
                s.async_seq = s.async_seq.wrapping_add(1);
                tx.animated();
            })
            .on_cancel(|s: &mut S, _| {
                s.async_cancels += 1;
                s.async_open = false;
                s.async_loading = false;
                s.async_seq = s.async_seq.wrapping_add(1);
            })
            .build(cx);

            let prom = Popconfirm::uncontrolled(
                "pc-prom",
                "Promise",
                Button::new("Promise").key("pc-prom-btn").primary().build(cx),
            )
            .description("Promise uncontrolled")
            .async_confirm(0.30)
            .on_open_change(|s: &mut S, next, _| s.prom_open_events.push(next))
            .on_confirm(|s: &mut S, _| s.prom_ok_clicks += 1)
            .on_cancel(|s: &mut S, _| s.prom_cancels += 1)
            .build(cx);

            row().padding(90.0).gap(40.0).child(timer).child(ctrl_async).child(prom)
        },
        (760.0, 420.0),
    );
    h.pump_until_idle(1.0 / 60.0, 30);

    // 1. Controlled async: stays open on re-click / Escape / outside; Cancel works mid-loading.
    click_key(h.runtime_mut(), "pc-async-btn");
    h.pump_until_idle(1.0 / 60.0, 30);
    assert!(h.state().async_open);
    click_key(h.runtime_mut(), "pc-async-btn");
    press_key(h.runtime_mut(), Key::Escape);
    click_at(h.runtime_mut(), 4.0, 4.0);
    h.pump_until_idle(1.0 / 60.0, 20);
    assert!(h.state().async_open);

    click_key(h.runtime_mut(), "pc-async/yes");
    h.pump_secs(0.10, 1.0 / 60.0);
    assert!(h.state().async_loading && h.state().async_ok_clicks == 1);
    click_key(h.runtime_mut(), "pc-async/yes");
    assert_eq!(h.state().async_ok_clicks, 1, "repeat OK click ignored while loading");

    // Cancel during loading closes immediately and invalidates timer.
    click_key(h.runtime_mut(), "pc-async/no");
    h.pump_until_idle(1.0 / 60.0, 30);
    assert!(!h.state().async_open && !h.state().async_loading && h.state().async_cancels == 1);

    // Reopen -> OK -> completes after 0.30s -> auto-closes & settles to 0-FPS idle.
    click_key(h.runtime_mut(), "pc-async-btn");
    h.pump_until_idle(1.0 / 60.0, 30);
    click_key(h.runtime_mut(), "pc-async/yes");
    h.pump_secs(0.45, 1.0 / 60.0);
    h.pump_until_idle(1.0 / 60.0, 30);
    assert!(
        !h.state().async_open && !h.state().async_loading && !h.animating(),
        "expected async popconfirm settled: open={}, loading={}, seq={}, ok_clicks={}, animating={}",
        h.state().async_open,
        h.state().async_loading,
        h.state().async_seq,
        h.state().async_ok_clicks,
        h.animating(),
    );

    // 2. Uncontrolled promise: settles -> calls on_open_change(false); Cancel/Escape invalidates stale timer.
    click_key(h.runtime_mut(), "pc-prom-btn");
    h.pump_until_idle(1.0 / 60.0, 30);
    click_key(h.runtime_mut(), "pc-prom/yes");
    h.pump_secs(0.12, 1.0 / 60.0);
    assert!(has_key(&h, "pc-prom/card"));
    click_key(h.runtime_mut(), "pc-prom/yes");
    assert_eq!(h.state().prom_ok_clicks, 1);
    h.pump_secs(0.35, 1.0 / 60.0);
    h.pump_until_idle(1.0 / 60.0, 30);
    assert!(!has_key(&h, "pc-prom/card"));
    assert_eq!(h.state().prom_open_events.last(), Some(&false));

    // Cancel mid-promise resets pending state so reopening starts fresh & clickable.
    click_key(h.runtime_mut(), "pc-prom-btn");
    h.pump_until_idle(1.0 / 60.0, 30);
    click_key(h.runtime_mut(), "pc-prom/yes");
    h.pump_secs(0.10, 1.0 / 60.0);
    click_key(h.runtime_mut(), "pc-prom/no");
    h.pump_secs(0.35, 1.0 / 60.0);
    h.pump_until_idle(1.0 / 60.0, 30);
    assert_eq!(h.state().prom_cancels, 1);

    click_key(h.runtime_mut(), "pc-prom-btn");
    h.pump_until_idle(1.0 / 60.0, 30);
    assert!(has_key(&h, "pc-prom/card"));
    click_key(h.runtime_mut(), "pc-prom/yes");
    h.pump_secs(0.45, 1.0 / 60.0);
    h.pump_until_idle(1.0 / 60.0, 30);
    assert_eq!(h.state().prom_ok_clicks, 3);
    assert!(!has_key(&h, "pc-prom/card"));

    // Escape mid-promise cancels timer cleanly.
    click_key(h.runtime_mut(), "pc-prom-btn");
    h.pump_until_idle(1.0 / 60.0, 30);
    click_key(h.runtime_mut(), "pc-prom/yes");
    h.pump_secs(0.10, 1.0 / 60.0);
    press_key(h.runtime_mut(), Key::Escape);
    h.pump_secs(0.35, 1.0 / 60.0);
    h.pump_until_idle(1.0 / 60.0, 30);
    assert!(!has_key(&h, "pc-prom/card"));
    assert_eq!(h.state().prom_cancels, 1, "Escape mid-promise must not invoke on_cancel");
    assert!(!h.animating());
}

#[test]
fn popconfirm_styles_styles_fn_button_props_popup_click_no_icon_and_long_wrap() {
    #[derive(Default)]
    struct S {
        popup_clicks: usize,
        ok_extra_clicks: usize,
        cancel_extra_clicks: usize,
        confirms: usize,
        cancels: usize,
    }

    let mut h = RuneTestHarness::new(
        S::default(),
        |_, cx| {
            row()
                .padding(80.0)
                .gap(24.0)
                .child(
                    Popconfirm::uncontrolled(
                        "pc-def-open",
                        "Default Open",
                        Button::new("DefOpen").key("pc-def-open-btn").build(cx),
                    )
                    .default_open(true)
                    .no_icon()
                    .arrow(false)
                    .styles(
                        PopconfirmStyles::new()
                            .container_padding(10.0)
                            .container_bg(hex(0xEEEEEE))
                            .title_color(hex(0x262626)),
                    )
                    .styles_fn(|info| {
                        if !info.arrow {
                            PopconfirmStyles::new().container_radius(4.0)
                        } else {
                            PopconfirmStyles::new()
                        }
                    })
                    .ok_button_props(
                        PopconfirmButtonProps::new()
                            .bg(rgba(53, 71, 125, 0.6))
                            .color(Color::WHITE)
                            .on_click(|s: &mut S, _| s.ok_extra_clicks += 1),
                    )
                    .cancel_button_props(
                        PopconfirmButtonProps::new()
                            .border_color(rgba(53, 71, 125, 0.6))
                            .bg(Color::WHITE)
                            .color(rgba(53, 71, 125, 0.8))
                            .on_click(|s: &mut S, _| s.cancel_extra_clicks += 1),
                    )
                    .on_confirm(|s: &mut S, _| s.confirms += 1)
                    .on_cancel(|s: &mut S, _| s.cancels += 1)
                    .on_popup_click(|s: &mut S, _| s.popup_clicks += 1)
                    .map_part(PopconfirmPart::Title, |e, _| e.key("pc-st-title"))
                    .build(cx),
                )
                .child(
                    Popconfirm::uncontrolled(
                        "pc-long",
                        "Long wrapped title that spans more than a single narrow line",
                        Button::new("Long").key("pc-long-btn").build(cx),
                    )
                    .description("This is an intentionally long confirmation description intended to wrap across multiple lines so we verify footer buttons never overflow card bottom padding.")
                    .ok_button_props(PopconfirmButtonProps::new().disabled(true))
                    .build(cx),
                )
        },
        (820.0, 480.0),
    );
    h.pump_until_idle(1.0 / 60.0, 40);

    // 1. default_open(true) is open initially, no_icon omits icon, arrow(false) omits arrow.
    assert!(has_key(&h, "pc-def-open/card"));
    assert!(!has_key(&h, "pc-def-open/arrow"));
    let st_card = find_el(&h, "pc-def-open/card");
    assert!((st_card.radius - 4.0).abs() < 0.1);

    // 2. Clicking title fires on_popup_click without closing popup.
    click_key(h.runtime_mut(), "pc-st-title");
    h.pump_until_idle(1.0 / 60.0, 20);
    assert_eq!(h.state().popup_clicks, 1);
    assert!(has_key(&h, "pc-def-open/card"));

    // 3. Cancel button invokes both on_cancel and cancelButtonProps.onClick.
    press_hold_release(h.runtime_mut(), "pc-def-open/no", 2, 1.0 / 60.0);
    h.pump_until_idle(1.0 / 60.0, 30);
    assert_eq!(h.state().cancels, 1);
    assert_eq!(h.state().cancel_extra_clicks, 1);
    assert!(!has_key(&h, "pc-def-open/card"));

    // 4. Reopen and click OK -> invokes both on_confirm and okButtonProps.onClick.
    click_key(h.runtime_mut(), "pc-def-open-btn");
    h.pump_until_idle(1.0 / 60.0, 30);
    click_key(h.runtime_mut(), "pc-def-open/yes");
    h.pump_until_idle(1.0 / 60.0, 30);
    assert_eq!(h.state().confirms, 1);
    assert_eq!(h.state().ok_extra_clicks, 1);

    // 5. Long multi-line description keeps footer strictly inside card padding; disabled OK blocks click.
    click_key(h.runtime_mut(), "pc-long-btn");
    h.pump_until_idle(1.0 / 60.0, 40);
    let long_card = find_el(&h, "pc-long/card").rect;
    let long_no = find_el(&h, "pc-long/no").rect;
    let long_yes = find_el(&h, "pc-long/yes").rect;
    assert!(
        bottom(long_no) <= bottom(long_card) - 11.0 && bottom(long_yes) <= bottom(long_card) - 11.0,
        "footer overflowed card bottom padding! card={long_card:?}, no={long_no:?}, yes={long_yes:?}"
    );
    click_key(h.runtime_mut(), "pc-long/yes");
    h.pump_until_idle(1.0 / 60.0, 20);
    assert!(has_key(&h, "pc-long/card"), "disabled OK button must not confirm or close");

    // 6. 8-way matrix check (Light/Dark x Standard/IdeDense x en-US/zh-CN)
    let report = run_matrix(
        (720.0, 420.0),
        || (),
        |_, cx| {
            col().padding(80.0).child(
                Popconfirm::new(
                    "mx-pc",
                    true,
                    "Matrix Popconfirm",
                    Button::new("Trigger").key("mx-pc-btn").build(cx),
                )
                .description("Matrix description")
                .build(cx),
            )
        },
        |mh, _| {
            mh.pump_until_idle(1.0 / 60.0, 20);
            assert_no_duplicate_keys(mh.runtime());
            assert!(mh.overflow_warnings().is_empty());
        },
    );
    assert_eq!(report.variants.len(), 8);
}
