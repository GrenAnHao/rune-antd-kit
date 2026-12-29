#![forbid(unsafe_code)]

//! Sprint 31 headless E2E verification for real `Affix` scroll-pinning:
//! 1. Page-scroll `offset_top` pins rendered screen Y strictly at `vp_top + offset_top` while the
//!    document-flow placeholder continues scrolling normally (zero layout jump!).
//! 2. Page-scroll `offset_bottom` pins rendered screen bottom strictly at `vp_bottom - offset_bottom`
//!    and un-pins cleanly when scrolled back into flow.
//! 3. Dynamic `offset_top += 10` and `offset_bottom += 10` shift pinned screen Y by `+10` / `-10`
//!    on the same commit.
//! 4. `on_change` fires `true` once on crossing down and `false` once on crossing back up (zero
//!    duplicate spam) and stays at `0` view rebuilds while remaining in the same pin state.
//! 5. Custom `target` container (`160px` tall, `1000px` inner content, `.clip_rounded(0.0)`) pins
//!    `"Fixed at the top of container"` flush inside the container bounds while rows scroll past.
//! 6. Strict `0 FPS` idle when stationary (`!rt.animating() && next_wake.is_none()`).

use std::rc::Rc;

use antd_primitives::app_root::{AntApp, configure_cx};
use antd_primitives::context::UiCtx;
use antd_primitives::host::HeadlessHost;
use antd_primitives::store::WidgetStore;
use antd_tokens::locale::AntLocale;
use antd_tokens::theme::AntTheme;
use antd_widgets::general::Button;
use antd_widgets::other::Affix;
use rune::{App, AppSpec, Cx, El, ElementInfo, Env, Runtime, ScrollSpec, col, el, text};

struct PageState {
    offset_top: f32,
    offset_bottom: f32,
    transitions: Vec<bool>,
    store: WidgetStore,
}

impl Default for PageState {
    fn default() -> Self {
        Self {
            offset_top: 100.0,
            offset_bottom: 100.0,
            transitions: Vec::new(),
            store: WidgetStore::new(),
        }
    }
}

fn page_view(s: &PageState, cx: &mut Cx<PageState>) -> El {
    let theme = AntTheme::light().with_viewport_size(cx.window_size().0, cx.window_size().1);
    configure_cx(cx, &theme);
    let ui = UiCtx::new(
        theme,
        AntLocale::en_us(),
        s.store.clone(),
        Rc::new(HeadlessHost::new()),
    );

    let scroll_body = col()
        .key("e2e-page-scroll")
        .w_full()
        .h_full()
        .scroll(ScrollSpec { stick_bottom: false })
        .child(
            col()
                .w_full()
                .child(el().w_full().h(200.0))
                .child(
                    Affix::new(Button::new("Affix top").key("e2e-top-btn").primary().build(&ui))
                        .key("e2e-affix-top")
                        .offset_top(s.offset_top)
                        .on_change(|st: &mut PageState, pinned, _| st.transitions.push(pinned))
                        .build(&ui),
                )
                .child(el().w_full().h(500.0))
                .child(
                    Affix::new(
                        Button::new("Affix bottom")
                            .key("e2e-bot-btn")
                            .primary()
                            .build(&ui),
                    )
                    .key("e2e-affix-bot")
                    .offset_bottom(s.offset_bottom)
                    .build(&ui),
                )
                .child(el().w_full().h(900.0)),
        );
    let bound = Affix::bind_viewport(&ui, scroll_body);
    AntApp::new(bound).build(&ui)
}

fn find_el<S: 'static>(rt: &Runtime<S>, key: &str) -> ElementInfo {
    rt.elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("expected live element `{key}`"))
}

fn settle<S: 'static>(rt: &mut Runtime<S>) {
    for _ in 0..8 {
        rt.frame(1.0 / 60.0);
    }
}

#[test]
fn e2e_page_affix_top_bottom_dynamic_offsets_on_change_and_idle() {
    let app = App::new(AppSpec::new(
        "affix-page-e2e",
        (800.0, 500.0),
        PageState::default,
        page_view,
    ));
    let mut rt = app.headless_runtime((800.0, 500.0), Env::new(true, 1.0));
    rt.frame(0.0);
    settle(&mut rt);

    // At scroll=0: top affix rests at y=200 (unpinned); bottom affix (natural y=732..764) pins at 500-100-32=368.
    let top_rest = find_el(&rt, "e2e-affix-top").rect;
    let ph_rest = find_el(&rt, "e2e-affix-top/placeholder").rect;
    assert!((top_rest[1] - 200.0).abs() < 1.0, "top rest: {top_rest:?}");
    assert!((ph_rest[1] - 200.0).abs() < 1.0, "placeholder rest: {ph_rest:?}");
    let bot_pin = find_el(&rt, "e2e-affix-bot").rect;
    assert!(
        (bot_pin[1] + bot_pin[3] - 400.0).abs() < 1.5,
        "bottom affix must pin at vp_bottom - 100 = 400, got {bot_pin:?}"
    );
    assert!(rt.state.transitions.is_empty(), "initial unpinned state must not spam on_change");
    assert!(!rt.animating() && rt.next_wake().is_none(), "initial state must idle at 0 FPS");

    // Scroll down to y=180: top affix crosses 200 - 100 = 100 and pins at y=100; on_change fires [true] once.
    rt.update(|_, tx| {
        tx.instant();
        tx.scroll_to_y("e2e-page-scroll", 180.0);
    });
    settle(&mut rt);
    let top_pinned = find_el(&rt, "e2e-affix-top").rect;
    let ph_moved = find_el(&rt, "e2e-affix-top/placeholder").rect;
    assert!((top_pinned[1] - 100.0).abs() < 1.5, "top pinned at 100: {top_pinned:?}");
    assert!((ph_moved[1] - 20.0).abs() < 1.5, "placeholder must stay in flow at 20: {ph_moved:?}");
    assert_eq!(rt.state.transitions, vec![true]);

    // Continue scrolling deeper via wheel while remaining pinned: 0 extra on_change calls and 0 view rebuilds!
    let rebuilds_before = rt.stats.rebuilds;
    for _ in 0..3 {
        rt.wheel(400.0, 250.0, -45.0);
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        let r = find_el(&rt, "e2e-affix-top").rect;
        assert!((r[1] - 100.0).abs() < 1.5, "wheel scroll must stay pinned at 100: {r:?}");
    }
    assert_eq!(rt.state.transitions, vec![true], "must not spam on_change while staying pinned");
    assert_eq!(
        rt.stats.rebuilds, rebuilds_before,
        "scrolling inside same pin state must trigger 0 view rebuilds"
    );

    // Dynamic offset_top += 10 & offset_bottom += 10 shift pinned screen Y immediately!
    let bot_before = find_el(&rt, "e2e-affix-bot").rect;
    rt.update(|st, _| {
        st.offset_top += 10.0;
        st.offset_bottom += 10.0;
    });
    settle(&mut rt);
    let top_after = find_el(&rt, "e2e-affix-top").rect;
    let bot_after = find_el(&rt, "e2e-affix-bot").rect;
    assert!(
        (top_after[1] - 110.0).abs() < 1.5,
        "offset_top +10 must shift pinned Y to 110: {top_after:?}"
    );
    assert!(
        (bot_after[1] - (bot_before[1] - 10.0)).abs() < 1.5,
        "offset_bottom +10 must shift pinned Y up 10px: {bot_before:?} -> {bot_after:?}"
    );

    // Scroll further down past bottom affix natural position -> bottom affix un-pins into flow!
    rt.update(|_, tx| {
        tx.instant();
        tx.scroll_to_y("e2e-page-scroll", 500.0);
    });
    settle(&mut rt);
    let bot_unpinned = find_el(&rt, "e2e-affix-bot").rect;
    let bot_ph = find_el(&rt, "e2e-affix-bot/placeholder").rect;
    assert!(
        (bot_unpinned[1] - bot_ph[1]).abs() < 1.5,
        "bottom affix must un-pin back to placeholder: {bot_unpinned:?} vs {bot_ph:?}"
    );

    // Scroll back up to y=0 -> top affix un-pins and on_change fires [true, false].
    rt.update(|_, tx| {
        tx.instant();
        tx.scroll_to_y("e2e-page-scroll", 0.0);
    });
    settle(&mut rt);
    assert_eq!(rt.state.transitions, vec![true, false]);
    let top_back = find_el(&rt, "e2e-affix-top").rect;
    assert!((top_back[1] - 200.0).abs() < 1.5, "top affix returned to flow: {top_back:?}");
    assert!(!rt.animating() && rt.next_wake().is_none(), "settled page must idle at 0 FPS");
}

#[test]
fn e2e_custom_target_container_scroll_pinning_and_clip_bounds() {
    #[derive(Default)]
    struct TgtState {
        store: WidgetStore,
    }
    fn view(s: &TgtState, cx: &mut Cx<TgtState>) -> El {
        let theme = AntTheme::light().with_viewport_size(cx.window_size().0, cx.window_size().1);
        configure_cx(cx, &theme);
        let ui = UiCtx::new(
            theme,
            AntLocale::en_us(),
            s.store.clone(),
            Rc::new(HeadlessHost::new()),
        );
        let track = col()
            .w_full()
            .h(1000.0)
            .child(el().w_full().h(30.0))
            .child(
                Affix::new(
                    Button::new("Fixed at the top of container")
                        .key("e2e-tgt-btn")
                        .primary()
                        .build(&ui),
                )
                .key("e2e-tgt-affix")
                .target("e2e-box")
                .offset_top(0.0)
                .build(&ui),
            )
            .children((1..=9).map(|i| {
                el().key(format!("ruler-{i}"))
                    .w_full()
                    .h(100.0)
                    .child(text(format!("Line {}px", i * 100)))
            }));
        let scroller = Affix::bind_target(
            &ui,
            "e2e-box",
            col()
                .key("e2e-tgt-scroll")
                .w(420.0)
                .h(160.0)
                .clip_rounded(0.0)
                .scroll(ScrollSpec { stick_bottom: false })
                .child(track),
        );
        AntApp::new(col().padding(40.0).child(scroller)).build(&ui)
    }

    let app = App::new(AppSpec::new(
        "affix-target-e2e",
        (600.0, 320.0),
        TgtState::default,
        view,
    ));
    let mut rt = app.headless_runtime((600.0, 320.0), Env::new(true, 1.0));
    rt.frame(0.0);
    settle(&mut rt);

    let box_r = find_el(&rt, "e2e-tgt-scroll").rect;
    let initial = find_el(&rt, "e2e-tgt-affix").rect;
    assert!((box_r[1] - 40.0).abs() < 1.0 && (box_r[3] - 160.0).abs() < 1.0, "box: {box_r:?}");
    assert!((initial[1] - 70.0).abs() < 1.0, "initial rests at 40+30=70: {initial:?}");

    // Scroll inside custom target container past 30px -> pins strictly at box_r[1] = 40.0!
    rt.update(|_, tx| {
        tx.instant();
        tx.scroll_to_y("e2e-tgt-scroll", 300.0);
    });
    settle(&mut rt);
    let pinned = find_el(&rt, "e2e-tgt-affix").rect;
    let ruler_4 = find_el(&rt, "ruler-4").rect;
    assert!(
        (pinned[1] - box_r[1]).abs() < 1.5,
        "target affix must pin strictly at container top {}: {pinned:?}",
        box_r[1]
    );
    assert!(
        pinned[1] + pinned[3] <= box_r[1] + box_r[3] + 0.5,
        "target affix must remain inside container clip bounds: {pinned:?} in {box_r:?}"
    );
    assert!(
        ruler_4[1] < box_r[1] + 100.0,
        "ruler rows must scroll beneath pinned button: {ruler_4:?}"
    );
    assert!(!rt.animating() && rt.next_wake().is_none(), "settled target affix must idle at 0 FPS");
}

#[test]
fn e2e_page_affix_raises_above_pinned_target_affix_and_later_cards() {
    #[derive(Default)]
    struct DualState {
        store: WidgetStore,
    }
    fn view(s: &DualState, cx: &mut Cx<DualState>) -> El {
        let theme = AntTheme::light().with_viewport_size(cx.window_size().0, cx.window_size().1);
        configure_cx(cx, &theme);
        let ui = UiCtx::new(
            theme,
            AntLocale::en_us(),
            s.store.clone(),
            Rc::new(HeadlessHost::new()),
        );
        let inner_track = col()
            .w_full()
            .h(900.0)
            .child(el().w_full().h(30.0))
            .child(
                Affix::new(
                    Button::new("Fixed at the top of container")
                        .key("s32-tgt-btn")
                        .primary()
                        .build(&ui),
                )
                .key("s32-tgt-affix")
                .target("s32-box")
                .offset_top(0.0)
                .build(&ui),
            )
            .child(el().w_full().h(600.0));
        let target_scroller = Affix::bind_target(
            &ui,
            "s32-box",
            col()
                .key("s32-tgt-scroll")
                .w(420.0)
                .h(160.0)
                .clip_rounded(0.0)
                .scroll(ScrollSpec { stick_bottom: false })
                .child(inner_track),
        );
        let page_body = col()
            .key("s32-page-scroll")
            .w_full()
            .h_full()
            .scroll(ScrollSpec { stick_bottom: false })
            .child(
                col()
                    .w_full()
                    .child(el().w_full().h(160.0))
                    .child(
                        Affix::new(
                            Button::new("Affix top")
                                .key("s32-page-btn")
                                .primary()
                                .build(&ui),
                        )
                        .key("s32-page-affix")
                        .offset_top(100.0)
                        .build(&ui),
                    )
                    .child(el().w_full().h(260.0))
                    .child(target_scroller)
                    .child(el().w_full().h(900.0)),
            );
        let bound = Affix::bind_viewport(&ui, page_body);
        AntApp::new(bound).build(&ui)
    }

    let app = App::new(AppSpec::new(
        "affix-z-order-e2e",
        (800.0, 500.0),
        DualState::default,
        view,
    ));
    let mut rt = app.headless_runtime((800.0, 500.0), Env::new(true, 1.0));
    rt.frame(0.0);
    settle(&mut rt);

    // Scroll both page and target container so both affixes are pinned simultaneously.
    rt.update(|_, tx| {
        tx.instant();
        tx.scroll_to_y("s32-page-scroll", 350.0);
        tx.scroll_to_y("s32-tgt-scroll", 120.0);
    });
    settle(&mut rt);

    let page_aff = find_el(&rt, "s32-page-affix");
    let tgt_aff = find_el(&rt, "s32-tgt-affix");
    assert!(
        (page_aff.rect[1] - 100.0).abs() < 1.5,
        "page affix must pin at offset_top=100: {:?}",
        page_aff.rect
    );
    assert!(
        page_aff.raised,
        "page-level pinned Affix must be globally raised above later sibling cards"
    );
    assert!(
        !tgt_aff.raised,
        "target-bound pinned Affix must NOT call .raise() above page-level affixes"
    );
    assert!(
        !rt.animating() && rt.next_wake().is_none(),
        "both pinned affixes must settle to strict 0 FPS idle"
    );
}
