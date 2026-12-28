//! Headless parity tests for all 13 General + Layout + Other components:
//! `float-button`, `icon`, `typography`, `divider`, `flex`, `grid`, `layout`,
//! `masonry`, `space`, `affix`, `app`, `border-beam`, and `config-provider`.
#![forbid(unsafe_code)]

use antd_rune::general::{
    ActionPlacement, EditTrigger, FloatButton, FloatButtonGroup, FloatButtonPlacement,
    FloatButtonShape, Link, Paragraph, Text, TextType, Title, TypographyEditable,
};
use antd_rune::icons::{self, recolor_two_tone};
use antd_rune::layout::{
    Breakpoint, Col, ColFlex, Content, Divider, DividerOrientation, DividerVariant, Flex,
    FlexAlign, FlexJustify, Footer, Header, Layout, Masonry, Row, Sider, Space,
    SpaceAddon, SpaceCompact, active_breakpoints,
};
use antd_rune::locale::AntLocale;
use antd_rune::other::{Affix, BorderBeam, BorderBeamItem};
use antd_rune::prelude::*;
use antd_rune::testing::assertions::{assert_no_duplicate_keys, assert_no_sticky_mouse_focus};
use antd_rune::testing::drivers::{click_key, drag_and_cancel_with_escape, press_hold_release};
use antd_rune::testing::{RuneTestHarness, run_matrix};
use rune::{Color, ElementInfo, Key, KeyEvent, Mods, Runtime, col, el, row, text};

fn find_el<S: 'static>(rt: &Runtime<S>, key: &str) -> ElementInfo {
    rt.elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing live element `{key}`"))
}

fn has_key<S: 'static>(rt: &Runtime<S>, key: &str) -> bool {
    rt.elements()
        .into_iter()
        .any(|e| !e.exiting && e.key.as_deref() == Some(key))
}

fn send_key<S: 'static>(rt: &mut Runtime<S>, key: Key) {
    let ev = KeyEvent {
        key,
        mods: Mods::default(),
    };
    rt.key(ev.clone());
    let _ = rt.key_up(ev);
    let _ = rt.frame(1.0 / 60.0);
}

#[test]
fn float_button_circle_borderless_badge_zero_overflow_group_toggle_and_drag_rollback() {
    let view = |_: &(), cx: &UiCtx| {
        row()
            .w(680.0)
            .h(260.0)
            .padding(24.0)
            .gap(28.0)
            .items_end()
            .child(
                FloatButton::new()
                    .key("fb-circle")
                    .badge(12)
                    .tooltip("Help docs")
                    .build(cx),
            )
            .child(
                FloatButton::new()
                    .key("fb-drag")
                    .primary()
                    .draggable(true)
                    .icon(&icons::CUSTOMER_SERVICE)
                    .build(cx),
            )
            .child(
                FloatButtonGroup::new("fb-grp")
                    .placement(FloatButtonPlacement::Top)
                    .trigger_icon(&icons::CUSTOMER_SERVICE)
                    .item(FloatButton::new().key("fb-grp-i1").build(cx))
                    .item(
                        FloatButton::new()
                            .key("fb-grp-i2")
                            .icon(&icons::COMMENT)
                            .build(cx),
                    )
                    .build(cx),
            )
            .child(
                FloatButton::back_top()
                    .key("fb-bt")
                    .shape(FloatButtonShape::Circle)
                    .progress(0.65)
                    .build(cx),
            )
    };

    let mut h = RuneTestHarness::new((), view, (720.0, 300.0));
    h.pump_until_idle(1.0 / 60.0, 60);
    assert_no_duplicate_keys(h.runtime());
    assert!(
        h.overflow_warnings().is_empty(),
        "unexpected overflow warnings: {:?}",
        h.overflow_warnings()
    );

    // Circle FloatButton must not use Rune `.border(...)` (anti-aliased borderless fill + shadow).
    let circle_el = find_el(h.runtime(), "fb-circle");
    assert!(
        circle_el.border_color.is_none() || circle_el.border_color == Some(Color::TRANSPARENT),
        "circle FloatButton must stay borderless, got {:?}",
        circle_el.border_color
    );

    // Uncontrolled FloatButtonGroup click toggle opens & closes with zero sticky mouse focus.
    assert!(!has_key(h.runtime(), "fb-grp-i1"));
    press_hold_release(h.runtime_mut(), "fb-grp/trigger", 3, 1.0 / 60.0);
    h.pump_until_idle(1.0 / 60.0, 60);
    assert!(has_key(h.runtime(), "fb-grp-i1"));
    assert_no_sticky_mouse_focus(h.runtime());
    assert!(!h.animating());

    click_key(h.runtime_mut(), "fb-grp/trigger");
    h.pump_until_idle(1.0 / 60.0, 60);
    assert!(!has_key(h.runtime(), "fb-grp-i1"));
    assert!(!h.animating());

    // Draggable FloatButton rolls back 1:1 on Escape without drift.
    let start_rect = find_el(h.runtime(), "fb-drag").rect;
    drag_and_cancel_with_escape(h.runtime_mut(), "fb-drag", (60.0, -30.0), 4);
    h.pump_until_idle(1.0 / 60.0, 30);
    let end_rect = find_el(h.runtime(), "fb-drag").rect;
    assert!((end_rect[0] - start_rect[0]).abs() < 0.5);
    assert!((end_rect[1] - start_rect[1]).abs() < 0.5);
    assert!(!h.animating());
}

#[test]
fn icon_static_two_tone_custom_and_zero_fps_idle() {
    let view = |_: &(), cx: &UiCtx| {
        let recolored = recolor_two_tone(
            "test-heart-recolor",
            &icons::HEART_TWO_TONE,
            "#EB2F96",
            "#FFF0F6",
        );
        let custom_svg = IconSource::svg(
            "test-custom-svg",
            r##"<svg viewBox="0 0 100 100"><circle cx="50" cy="50" r="40" fill="currentColor"/></svg>"##,
        );
        row()
            .padding(16.0)
            .gap(12.0)
            .child(
                el().key("ic-home")
                    .child(AntIcon::new(&icons::HOME).size(18.0).build(cx)),
            )
            .child(
                el().key("ic-rot")
                    .child(AntIcon::new(&icons::SMILE).size(18.0).rotate(180.0).build(cx)),
            )
            .child(
                el().key("ic-tt")
                    .child(AntIcon::two_tone(recolored).size(18.0).build(cx)),
            )
            .child(
                el().key("ic-svg")
                    .child(AntIcon::new(custom_svg).size(18.0).build(cx)),
            )
    };

    let mut h = RuneTestHarness::new((), view, (400.0, 120.0));
    h.pump_until_idle(1.0 / 60.0, 30);
    assert_no_duplicate_keys(h.runtime());
    assert!(has_key(h.runtime(), "ic-home"));
    assert!(has_key(h.runtime(), "ic-tt"));
    assert!(has_key(h.runtime(), "ic-svg"));
    assert!(!h.animating(), "static icons must rest at 0 FPS idle");
}

#[test]
fn loading_icon_auto_spins_across_ant_icon_tag_steps_and_color_icon_rotates() {
    #[derive(Clone, Copy)]
    enum Case {
        AntIconLoading,
        AntIconLoading3Q,
        TagLoading,
        TagLoadingOff,
        StepsLoading,
        TwoToneSpin,
    }

    let view = |case: &Case, cx: &UiCtx| match case {
        Case::AntIconLoading => row()
            .padding(16.0)
            .child(AntIcon::new(&icons::LOADING).size(18.0).build(cx).key("ic-ld")),
        Case::AntIconLoading3Q => row()
            .padding(16.0)
            .child(
                AntIcon::new(&icons::LOADING_3_QUARTERS)
                    .size(18.0)
                    .build(cx)
                    .key("ic-3q"),
            ),
        Case::TagLoading => row()
            .padding(16.0)
            .child(Tag::new("Loading").icon(&icons::LOADING).build(cx)),
        Case::TagLoadingOff => row().padding(16.0).child(
            Tag::new("Static")
                .icon(&icons::LOADING)
                .icon_spin(false)
                .build(cx),
        ),
        Case::StepsLoading => Steps::new(
            "steps-ld",
            0,
            vec![StepItem::new("Pay").icon(&icons::LOADING).status(StepStatus::Process)],
        )
        .build(cx),
        Case::TwoToneSpin => row().padding(16.0).child(
            AntIcon::two_tone(&icons::SMILE_TWO_TONE)
                .size(20.0)
                .spin(true)
                .build(cx)
                .key("ic-tt-spin"),
        ),
    };

    let mut h_ld = RuneTestHarness::new(Case::AntIconLoading, view, (240.0, 80.0));
    h_ld.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(h_ld.animating(), "icons::LOADING must auto-spin in AntIcon");

    let mut h_3q = RuneTestHarness::new(Case::AntIconLoading3Q, view, (240.0, 80.0));
    h_3q.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(!h_3q.animating(), "icons::LOADING_3_QUARTERS must not auto-spin");

    let mut h_tag = RuneTestHarness::new(Case::TagLoading, view, (240.0, 80.0));
    h_tag.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(h_tag.animating(), "Tag with icons::LOADING must auto-spin");

    let mut h_tag_off = RuneTestHarness::new(Case::TagLoadingOff, view, (240.0, 80.0));
    h_tag_off.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(!h_tag_off.animating(), "Tag icon_spin(false) must override auto-spin");

    let mut h_steps = RuneTestHarness::new(Case::StepsLoading, view, (320.0, 80.0));
    h_steps.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(h_steps.animating(), "StepItem with icons::LOADING must auto-spin");

    let mut h_tt = RuneTestHarness::new(Case::TwoToneSpin, view, (240.0, 80.0));
    h_tt.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(h_tt.animating(), "AntIcon::two_tone with spin(true) must animate");
}

#[test]
fn typography_colors_inline_edit_copy_expand_and_shimmer_reduced_motion() {
    #[derive(Clone)]
    struct St {
        val: String,
    }
    let view = |st: &St, cx: &UiCtx| {
        col()
            .w(600.0)
            .padding(16.0)
            .gap(10.0)
            .child(Title::new("Heading 2", 2).key("tp-h2").build(cx))
            .child(
                Text::new("Success")
                    .key("tp-succ")
                    .text_type(TextType::Success)
                    .underline(true)
                    .build(cx),
            )
            .child(
                Text::new("Warning")
                    .key("tp-warn")
                    .text_type(TextType::Warning)
                    .build(cx),
            )
            .child(
                Text::new("Danger")
                    .key("tp-err")
                    .text_type(TextType::Danger)
                    .build(cx),
            )
            .child(
                Paragraph::new(st.val.clone())
                    .key("tp-edit")
                    .editable_cfg(
                        TypographyEditable::new()
                            .trigger_type(EditTrigger::Both)
                            .on_change(|s: &mut St, next, _| s.val = next),
                    )
                    .build(cx),
            )
            .child(
                Paragraph::new("Copy start text")
                    .key("tp-cp-start")
                    .copy_placement(ActionPlacement::Start)
                    .copy_text("copied payload")
                    .build(cx),
            )
            .child(
                Paragraph::new("Long sentence repeated. ".repeat(12))
                    .key("tp-ell")
                    .ellipsis_lines(1)
                    .expandable(true)
                    .build(cx),
            )
            .child(Text::new("Thinking...").key("tp-shim").shimmer(true).build(cx))
            .child(Link::new("Docs Link").key("tp-lnk").underline(true).build(cx))
    };

    let mut h = RuneTestHarness::new(
        St {
            val: "Initial".into(),
        },
        view,
        (680.0, 480.0),
    );
    h.set_motion(false);
    h.pump_until_idle(1.0 / 60.0, 30);
    assert_no_duplicate_keys(h.runtime());
    assert!(
        h.overflow_warnings().is_empty(),
        "unexpected typography overflow: {:?}",
        h.overflow_warnings()
    );
    assert!(!h.animating(), "shimmer with motion=false must rest at 0 FPS");

    // Semantic text colors match Ant Design colorSuccess/Warning/Error base ramp.
    let theme = h.theme();
    assert_eq!(find_el(h.runtime(), "tp-succ").text_color, Some(theme.success.base));
    assert_eq!(find_el(h.runtime(), "tp-warn").text_color, Some(theme.warning.base));
    assert_eq!(find_el(h.runtime(), "tp-err").text_color, Some(theme.error.base));

    // Inline copy writes to HeadlessHost clipboard.
    click_key(h.runtime_mut(), "tp-cp-start-copy");
    h.pump_until_idle(1.0 / 60.0, 20);
    assert_eq!(h.host().clipboard_text().as_deref(), Some("copied payload"));

    // Inline edit: start -> type -> Enter commits; second edit -> type -> Escape restores.
    click_key(h.runtime_mut(), "tp-edit-edit-btn");
    let _ = h.step(1.0 / 60.0);
    assert!(has_key(h.runtime(), "tp-edit-edit-input"));
    send_key(h.runtime_mut(), Key::Text("!".into()));
    send_key(h.runtime_mut(), Key::Enter);
    h.pump_until_idle(1.0 / 60.0, 20);
    assert_eq!(h.state().val, "Initial!");
    assert!(!has_key(h.runtime(), "tp-edit-edit-input"));

    click_key(h.runtime_mut(), "tp-edit-edit-btn");
    let _ = h.step(1.0 / 60.0);
    send_key(h.runtime_mut(), Key::Text("X".into()));
    send_key(h.runtime_mut(), Key::Escape);
    h.pump_until_idle(1.0 / 60.0, 20);
    assert_eq!(h.state().val, "Initial!");

    // Uncontrolled Paragraph expand button toggles label.
    let before_lbl = find_el(h.runtime(), "tp-ell-expand").label.clone();
    click_key(h.runtime_mut(), "tp-ell-expand");
    h.pump_until_idle(1.0 / 60.0, 20);
    let after_lbl = find_el(h.runtime(), "tp-ell-expand").label.clone();
    assert_ne!(before_lbl, after_lbl);
}

#[test]
fn divider_flex_grid_and_masonry_geometry_and_responsiveness() {
    let view = |_: &(), cx: &UiCtx| {
        col()
            .w_full()
            .padding(16.0)
            .gap(12.0)
            .child(
                Divider::new()
                    .key("dv-text")
                    .orientation(DividerOrientation::Left)
                    .orientation_margin(0.0)
                    .variant(DividerVariant::Dashed)
                    .text("Section")
                    .build(cx),
            )
            .child(Divider::vertical().key("dv-vert").build(cx))
            .child(
                Flex::new()
                    .key("flx-sb")
                    .full_width(true)
                    .justify(FlexJustify::SpaceBetween)
                    .align(FlexAlign::Center)
                    .child(el().key("flx-a").size(60.0, 24.0))
                    .child(el().key("flx-b").size(60.0, 24.0))
                    .build(cx),
            )
            .child(
                Row::new()
                    .key("grd-row")
                    .cols(vec![
                        Col::new(24, el().key("grd-c1").h(24.0)).xs(24).md(12),
                        Col::new(24, el().key("grd-c2").h(24.0)).xs(24).md(12),
                    ])
                    .build(cx),
            )
            .child(
                Row::new()
                    .key("grd-flex")
                    .justify(FlexJustify::SpaceBetween)
                    .cols(vec![
                        Col::new(0, el().key("gf-100").h(24.0)).flex(ColFlex::Px(100.0)),
                        Col::new(0, el().key("gf-auto").h(24.0)).flex(ColFlex::Auto),
                    ])
                    .build(cx),
            )
            .child(
                Masonry::new(4)
                    .key("ms-resp")
                    .responsive_columns(1, 2, 2, 3, 4)
                    .gutter(12.0)
                    .item_with_height(el().key("ms-1").w_full().h(120.0), 120.0)
                    .item_with_height(el().key("ms-2").w_full().h(40.0), 40.0)
                    .item_with_height(el().key("ms-3").w_full().h(50.0), 50.0)
                    .build(cx),
            )
    };

    let mut h = RuneTestHarness::new((), view, (1024.0, 600.0));
    h.pump_until_idle(1.0 / 60.0, 30);
    assert_no_duplicate_keys(h.runtime());

    // Divider role = separator.
    assert_eq!(find_el(h.runtime(), "dv-text").role, "separator");
    assert_eq!(find_el(h.runtime(), "dv-vert").role, "separator");

    // Flex SpaceBetween spreads children across width.
    let fa = find_el(h.runtime(), "flx-a").rect;
    let fb = find_el(h.runtime(), "flx-b").rect;
    assert!(fb[0] > fa[0] + 600.0);

    // Grid at 1024px (Lg >= Md): two 12-span columns sit side-by-side; ColFlex::Px(100) is 100px wide.
    let gc1 = find_el(h.runtime(), "grd-c1").rect;
    let gc2 = find_el(h.runtime(), "grd-c2").rect;
    assert!((gc1[1] - gc2[1]).abs() < 1.0);
    assert!((gc1[2] - gc2[2]).abs() < 2.0);
    assert!((find_el(h.runtime(), "gf-100").rect[2] - 100.0).abs() < 1.0);

    // Masonry at 1024px (Lg -> 3 cols): ms-resp-col-2 exists.
    assert!(has_key(h.runtime(), "ms-resp-col-2"));
    let bps_lg = active_breakpoints(&h.theme());
    assert!(bps_lg.iter().any(|&(k, on)| k == "lg" && on));

    // Resize down to 480px (Xs): grid stacks vertically (y2 > y1) and Masonry collapses to 1 column.
    h.set_viewport(480.0, 600.0);
    h.pump_until_idle(1.0 / 60.0, 30);
    let gc1_xs = find_el(h.runtime(), "grd-c1").rect;
    let gc2_xs = find_el(h.runtime(), "grd-c2").rect;
    assert!(gc2_xs[1] > gc1_xs[1] + 20.0);
    assert!(has_key(h.runtime(), "ms-resp-col-0"));
    assert!(!has_key(h.runtime(), "ms-resp-col-1"));
}

#[test]
fn layout_sider_collapse_responsive_zero_width_no_overflow_and_space_compact() {
    let view = |_: &(), cx: &UiCtx| {
        let r = cx.theme().border_radius;
        col()
            .w_full()
            .padding(16.0)
            .gap(16.0)
            .child(
                el().w_full().h(180.0).child(
                    Layout::new()
                        .key("lay-main")
                        .has_sider(true)
                        .child(
                            Sider::new("lay-sider")
                                .width(180.0)
                                .collapsed_width(64.0)
                                .collapsible(true)
                                .child(text("Nav item").color(Color::WHITE))
                                .build(cx),
                        )
                        .child(
                            Layout::new()
                                .child(Header::new().height(44.0).build(cx))
                                .child(Content::new().child(text("Main body")).build(cx))
                                .child(Footer::new().child(text("Footer")).build(cx))
                                .build(cx),
                        )
                        .build(cx),
                ),
            )
            .child(
                el().w_full().h(140.0).child(
                    Layout::new()
                        .key("lay-resp")
                        .has_sider(true)
                        .child(
                            Sider::new("lay-zero")
                                .width(200.0)
                                .collapsed_width(0.0)
                                .collapsible(true)
                                .breakpoint(Breakpoint::Lg)
                                .child(text("Unwrapped responsive label").color(Color::WHITE))
                                .build(cx),
                        )
                        .child(Content::new().child(text("Content")).build(cx))
                        .build(cx),
                ),
            )
            .child(
                Space::new()
                    .key("sp-sep")
                    .separator_text("/")
                    .child(text("A"))
                    .child(text("B"))
                    .build(cx),
            )
            .child(
                SpaceCompact::new()
                    .key("sp-cmp")
                    .child(
                        SpaceAddon::new("https://")
                            .key("sp-addon")
                            .corners(SpaceCompact::horizontal_corners(0, 2, r))
                            .border_sides(SpaceCompact::horizontal_border_sides(0, 2))
                            .build(cx),
                    )
                    .child(
                        Button::new("Go")
                            .key("sp-go")
                            .primary()
                            .corners(SpaceCompact::horizontal_corners(1, 2, r))
                            .border_sides(SpaceCompact::horizontal_border_sides(1, 2))
                            .build(cx),
                    )
                    .build(cx),
            )
    };

    // 720px (< Lg 992px): lay-zero auto-collapses to 0px with zero overflow warning and raised tab.
    let mut h = RuneTestHarness::new((), view, (720.0, 520.0));
    h.pump_until_idle(1.0 / 60.0, 60);
    assert_no_duplicate_keys(h.runtime());
    assert!(
        h.overflow_warnings().is_empty(),
        "zero-width collapsed Sider must not overflow: {:?}",
        h.overflow_warnings()
    );
    assert!(find_el(h.runtime(), "lay-zero").rect[2] <= 0.5);
    assert!(find_el(h.runtime(), "lay-zero/zero-trigger").raised);

    // Clicking lay-sider bottom trigger smoothly collapses 180 -> 64 without sticky focus.
    assert!((find_el(h.runtime(), "lay-sider").rect[2] - 180.0).abs() < 1.0);
    click_key(h.runtime_mut(), "lay-sider/trigger");
    h.pump_until_idle(1.0 / 60.0, 90);
    assert_no_sticky_mouse_focus(h.runtime());
    assert!((find_el(h.runtime(), "lay-sider").rect[2] - 64.0).abs() < 1.0);
    assert!(!h.animating());

    // SpaceCompact corner & border helpers produce exact flush seams.
    assert_eq!(SpaceCompact::horizontal_corners(0, 3, 6.0), [6.0, 0.0, 0.0, 6.0]);
    assert_eq!(SpaceCompact::horizontal_corners(1, 3, 6.0), [0.0, 0.0, 0.0, 0.0]);
    assert_eq!(SpaceCompact::horizontal_corners(2, 3, 6.0), [0.0, 6.0, 6.0, 0.0]);
    assert_eq!(SpaceCompact::vertical_corners(0, 3, 6.0), [6.0, 6.0, 0.0, 0.0]);
    assert_eq!(SpaceCompact::vertical_border_sides(1, 3), [0.0, 1.0, 1.0, 1.0]);
}

#[test]
fn layout_sider_zero_separation_lockstep_and_responsive_crossing() {
    let view_inflow = |_: &(), cx: &UiCtx| {
        el().w(640.0).h(220.0).child(
            Layout::new()
                .key("inflow-lay")
                .has_sider(true)
                .child(
                    Sider::new("inflow-sider")
                        .width(200.0)
                        .collapsed_width(80.0)
                        .collapsible(true)
                        .child(text("Nav item").color(Color::WHITE))
                        .build(cx),
                )
                .child(
                    Layout::new()
                        .key("inflow-right")
                        .child(Header::new().height(48.0).build(cx))
                        .child(Content::new().child(text("Main")).build(cx))
                        .build(cx),
                )
                .build(cx),
        )
    };

    let mut h_in = RuneTestHarness::new((), view_inflow, (640.0, 220.0));
    h_in.pump_until_idle(1.0 / 60.0, 60);
    assert!((find_el(h_in.runtime(), "inflow-sider").rect[2] - 200.0).abs() < 0.5);

    // Collapse 200 -> 80 and assert zero gap/overlap + centered trigger icon every frame.
    click_key(h_in.runtime_mut(), "inflow-sider/trigger");
    let mut saw_mid = false;
    for frame in 0..40 {
        let _ = h_in.step(1.0 / 60.0);
        let sr = find_el(h_in.runtime(), "inflow-sider").rect;
        let rr = find_el(h_in.runtime(), "inflow-right").rect;
        let ir = find_el(h_in.runtime(), "inflow-sider/trigger-icon").rect;
        assert!(
            ((sr[0] + sr[2]) - rr[0]).abs() < 0.25,
            "collapse frame {frame}: gap/overlap between sider ({sr:?}) and right pane ({rr:?})"
        );
        let s_cx = sr[0] + sr[2] * 0.5;
        let i_cx = ir[0] + ir[2] * 0.5;
        assert!(
            (s_cx - i_cx).abs() < 1.5,
            "collapse frame {frame}: trigger icon drifted (s_cx={s_cx}, i_cx={i_cx})"
        );
        if sr[2] > 90.0 && sr[2] < 190.0 {
            saw_mid = true;
        }
    }
    assert!(saw_mid, "expected smooth mid-flight collapse width between 80 and 200");
    h_in.pump_until_idle(1.0 / 60.0, 60);
    assert!((find_el(h_in.runtime(), "inflow-sider").rect[2] - 80.0).abs() < 0.5);
    assert_no_sticky_mouse_focus(h_in.runtime());
    assert!(!h_in.animating());

    // Expand 80 -> 200 and verify lockstep right edge.
    click_key(h_in.runtime_mut(), "inflow-sider/trigger");
    for frame in 0..40 {
        let _ = h_in.step(1.0 / 60.0);
        let sr = find_el(h_in.runtime(), "inflow-sider").rect;
        let rr = find_el(h_in.runtime(), "inflow-right").rect;
        assert!(
            ((sr[0] + sr[2]) - rr[0]).abs() < 0.25,
            "expand frame {frame}: gap/overlap between sider ({sr:?}) and right pane ({rr:?})"
        );
    }
    h_in.pump_until_idle(1.0 / 60.0, 60);
    assert!((find_el(h_in.runtime(), "inflow-sider").rect[2] - 200.0).abs() < 0.5);
    assert!(!h_in.animating());

    // Zero-width & overlay mode: trigger must stay locked to sider right edge on every frame,
    // Content width must stay constant under overlay, and sider height must match layout height.
    let view_overlay = |_: &(), cx: &UiCtx| {
        el().w(640.0).h(260.0).child(
            Layout::new()
                .key("ov-lay")
                .has_sider(true)
                .clipped(true)
                .child(
                    Sider::new("ov-sider")
                        .width(200.0)
                        .collapsed_width(0.0)
                        .collapsible(true)
                        .overlay(true)
                        .child(text("Overlay navigation label").color(Color::WHITE))
                        .build(cx),
                )
                .child(
                    Layout::new()
                        .key("ov-right")
                        .child(Header::new().height(64.0).build(cx))
                        .child(Content::new().key("ov-content").child(text("Full width body")).build(cx))
                        .build(cx),
                )
                .build(cx),
        )
    };
    let mut h_ov = RuneTestHarness::new((), view_overlay, (640.0, 260.0));
    h_ov.pump_until_idle(1.0 / 60.0, 60);
    let content_w0 = find_el(h_ov.runtime(), "ov-content").rect[2];
    let lay_h0 = find_el(h_ov.runtime(), "ov-lay").rect[3];
    let zt0 = find_el(h_ov.runtime(), "ov-sider/zero-trigger").rect;
    assert!((zt0[1] - 64.0).abs() < 0.5, "zero-trigger top should match headerHeight (64), got {}", zt0[1]);
    assert!((find_el(h_ov.runtime(), "ov-sider").rect[3] - lay_h0).abs() < 0.5);

    click_key(h_ov.runtime_mut(), "ov-sider/zero-trigger");
    let mut ov_mid = false;
    for frame in 0..40 {
        let _ = h_ov.step(1.0 / 60.0);
        let sr = find_el(h_ov.runtime(), "ov-sider").rect;
        let zr = find_el(h_ov.runtime(), "ov-sider/zero-trigger").rect;
        let cw = find_el(h_ov.runtime(), "ov-content").rect[2];
        assert!(
            ((sr[0] + sr[2]) - zr[0]).abs() < 0.25,
            "overlay frame {frame}: detached zero-trigger ({zr:?}) from sider ({sr:?})"
        );
        assert!((cw - content_w0).abs() < 0.5, "overlay must not shift Content width");
        assert!((sr[3] - lay_h0).abs() < 0.5, "overlay sider height must equal layout height");
        if sr[2] > 20.0 && sr[2] < 180.0 {
            ov_mid = true;
        }
    }
    assert!(ov_mid, "expected smooth mid-flight overlay collapse");
    h_ov.pump_until_idle(1.0 / 60.0, 60);
    assert!(find_el(h_ov.runtime(), "ov-sider").rect[2] <= 0.5);
    assert!(h_ov.overflow_warnings().is_empty(), "overlay collapsed overflow: {:?}", h_ov.overflow_warnings());
    assert!(!h_ov.animating());

    // Live responsive breakpoint crossing: 1200 -> 720 -> 1200 (collapsible=false).
    let view_resp = |_: &(), cx: &UiCtx| {
        el().w_full().h(240.0).child(
            Layout::new()
                .key("bp-lay")
                .has_sider(true)
                .child(
                    Sider::new("bp-sider")
                        .width(200.0)
                        .collapsed_width(0.0)
                        .breakpoint(Breakpoint::Lg)
                        .child(text("Responsive item").color(Color::WHITE))
                        .build(cx),
                )
                .child(Content::new().child(text("Main")).build(cx))
                .build(cx),
        )
    };
    let mut h_bp = RuneTestHarness::new((), view_resp, (1200.0, 240.0));
    h_bp.pump_until_idle(1.0 / 60.0, 60);
    assert!((find_el(h_bp.runtime(), "bp-sider").rect[2] - 200.0).abs() < 0.5);
    assert!(!has_key(h_bp.runtime(), "bp-sider/zero-trigger"), "above Lg with collapsible=false must hide zero-trigger");

    h_bp.set_viewport(720.0, 240.0);
    h_bp.pump_until_idle(1.0 / 60.0, 60);
    assert!(find_el(h_bp.runtime(), "bp-sider").rect[2] <= 0.5);
    assert!(has_key(h_bp.runtime(), "bp-sider/zero-trigger"), "below Lg must mount zero-trigger");
    assert!((find_el(h_bp.runtime(), "bp-sider/zero-trigger").rect[1] - 64.0).abs() < 0.5);

    h_bp.set_viewport(1200.0, 240.0);
    h_bp.pump_until_idle(1.0 / 60.0, 60);
    assert!((find_el(h_bp.runtime(), "bp-sider").rect[2] - 200.0).abs() < 0.5);
    assert!(!has_key(h_bp.runtime(), "bp-sider/zero-trigger"), "crossing back above Lg must expand and hide zero-trigger");
}

#[test]
fn affix_border_beam_app_and_config_provider_matrix() {
    #[derive(Clone, Default)]
    struct St {
        scroll_y: f32,
    }
    let view = |st: &St, cx: &UiCtx| {
        col()
            .w(520.0)
            .padding(16.0)
            .gap(12.0)
            .child(
                Affix::new(text("Sticky Header"))
                    .key("af-top")
                    .offset_top(100.0)
                    .scroll_offset(st.scroll_y)
                    .build(cx),
            )
            .child(
                BorderBeam::new(
                    el().w(240.0)
                        .h(64.0)
                        .padding(12.0)
                        .fill(cx.theme().color_bg_container)
                        .child(text("Hover Beam")),
                )
                .key("bb-hov")
                .hover_only(true)
                .radii([16.0, 16.0, 0.0, 0.0])
                .items(vec![BorderBeamItem::new(cx.theme().primary.base).size(64.0)])
                .build(cx),
            )
            .child(
                ConfigProvider::from_ctx(cx)
                    .primary(hex(0x00B96B))
                    .density(DensityProfile::IdeDense)
                    .locale(AntLocale::zh_cn())
                    .render_ctx(cx, |scx| {
                        row()
                            .gap(8.0)
                            .child(Button::new("Scoped").key("cfg-btn").primary().build(scx))
                            .child(text(scx.locale().modal.ok_text.clone()).key("cfg-loc-txt"))
                    }),
            )
    };

    let mut h = RuneTestHarness::new(St { scroll_y: 40.0 }, view, (600.0, 360.0));
    h.pump_until_idle(1.0 / 60.0, 30);
    assert_no_duplicate_keys(h.runtime());

    // Hover-only BorderBeam rests at 0 FPS idle when not hovered.
    assert!(!h.animating(), "hover_only BorderBeam must rest at 0 FPS idle");
    assert_eq!(find_el(h.runtime(), "af-top").fill, Color::TRANSPARENT);

    // Scrolling past offset_top activates elevated Affix surface.
    h.state_mut().scroll_y = 140.0;
    let _ = h.step(1.0 / 60.0);
    h.pump_until_idle(1.0 / 60.0, 30);
    assert_eq!(
        find_el(h.runtime(), "af-top").fill,
        h.theme().color_bg_elevated
    );

    // ConfigProvider overrides primary seed, IdeDense height (24px), and zh-CN locale.
    assert_eq!(find_el(h.runtime(), "cfg-btn").fill, hex(0x00B96B));
    assert!((find_el(h.runtime(), "cfg-btn").rect[3] - 24.0).abs() < 1.0);
    assert_eq!(
        find_el(h.runtime(), "cfg-loc-txt").text.as_deref(),
        Some(AntLocale::zh_cn().modal.ok_text.as_str())
    );

    // 8-way Light/Dark x Standard/IdeDense x en-US/zh-CN matrix passes cleanly.
    let report = run_matrix(
        (640.0, 400.0),
        || (),
        |_: &(), cx: &UiCtx| {
            col()
                .padding(12.0)
                .gap(8.0)
                .child(Title::new("Matrix", 4).key("mx-t").build(cx))
                .child(Divider::new().key("mx-d").build(cx))
                .child(FloatButton::new().key("mx-fb").build(cx))
                .child(Affix::new(text("OK")).key("mx-af").affixed(true).build(cx))
        },
        |harness, _v| {
            harness.pump_until_idle(1.0 / 60.0, 20);
            assert_no_duplicate_keys(harness.runtime());
            assert!(harness.overflow_warnings().is_empty());
        },
    );
    assert_eq!(report.variants.len(), 8);
}
