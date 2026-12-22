#![forbid(unsafe_code)]
//! Dedicated headless parity tests for `BorderBeam` hover activation, reduced motion,
//! solid/multi-stop gradient normalization, and multi-beam composition.

use antd_rune::other::{BorderBeam, BorderBeamItem, BorderBeamPart};
use antd_rune::prelude::*;
use antd_rune::testing::{RuneTestHarness, assertions, drivers};
use rune::{Color, col, el, text};

#[derive(Clone)]
struct BeamTestState {
    hover_only: bool,
    motion: bool,
}

impl Default for BeamTestState {
    fn default() -> Self {
        Self {
            hover_only: true,
            motion: true,
        }
    }
}

#[test]
fn border_beam_hover_only_activates_and_returns_to_zero_fps_idle() {
    let mut h = RuneTestHarness::new(
        BeamTestState::default(),
        |s: &BeamTestState, cx: &UiCtx| {
            ConfigProvider::from_ctx(cx)
                .motion(s.motion)
                .render_ctx(cx, |scx| {
                    let card = el()
                        .w(280.0)
                        .h(120.0)
                        .radius(10.0)
                        .fill(Color::WHITE)
                        .child(text("Hover Beam"));
                    let beam = if s.hover_only {
                        BorderBeam::new(card).key("bb-hover-target").hover_only(true)
                    } else {
                        BorderBeam::new(card).key("bb-hover-target").hover_only(false)
                    };
                    AntApp::new(col().padding(24.0).child(beam.build(scx))).build(scx)
                })
        },
        (480.0, 300.0),
    );
    h.settle_all();
    assert!(
        !h.runtime().animating() && h.runtime().next_wake().is_none(),
        "Unhovered hover_only BorderBeam must rest at 0-FPS idle"
    );

    // Moving pointer onto hover_only BorderBeam activates animation.
    let (bx, by) = drivers::key_center(h.runtime(), "bb-hover-target");
    h.runtime_mut().pointer_move(bx, by);
    h.step(1.0 / 60.0);
    assert!(
        h.runtime().animating() || h.runtime().next_wake().is_some(),
        "Hovered hover_only BorderBeam must activate animation"
    );

    // Moving pointer outside returns cleanly to 0-FPS idle.
    h.runtime_mut().pointer_move(2.0, 2.0);
    h.step(1.0 / 60.0);
    h.settle_all();
    assert!(
        !h.runtime().animating() && h.runtime().next_wake().is_none(),
        "Unhovering hover_only BorderBeam must return to 0-FPS idle"
    );

    // Disabling motion freezes even non-hover BorderBeam at 0-FPS idle.
    h.update_state(|st, _| {
        st.hover_only = false;
        st.motion = false;
    });
    h.step(1.0 / 60.0);
    h.settle_all();
    assert!(
        !h.runtime().animating() && h.runtime().next_wake().is_none(),
        "BorderBeam with motion=false must rest at 0-FPS idle"
    );
    assertions::assert_no_duplicate_keys(h.runtime());
}

#[test]
fn border_beam_solid_color_and_multi_beam_gradients_build_cleanly() {
    let mut h = RuneTestHarness::new(
        (),
        |_, cx: &UiCtx| {
            col()
                .padding(16.0)
                .gap(12.0)
                .child(
                    BorderBeam::new(el().w(240.0).h(80.0).child(text("Solid")))
                        .key("bb-solid")
                        .color(hex(0x1677FF))
                        .build(cx),
                )
                .child(
                    BorderBeam::new(el().w(240.0).h(80.0).child(text("Colors")))
                        .key("bb-two-tone")
                        .colors(hex(0x7C3AED), hex(0x06B6D4))
                        .build(cx),
                )
                .child(
                    BorderBeam::new(el().w(240.0).h(80.0).child(text("Multi Gradient")))
                        .key("bb-multi-grad")
                        .count(3)
                        .color_stops([
                            (0.0, hex(0x1677FF)),
                            (52.0, hex(0x36CFC9)),
                            (100.0, hex(0x95DE64)),
                        ])
                        .line_width(2.0)
                        .build(cx),
                )
                .child(
                    BorderBeam::new(el().w(240.0).h(80.0).child(text("Items")))
                        .key("bb-items")
                        .items(vec![
                            BorderBeamItem::new(hex(0x1677FF)).size(48.0),
                            BorderBeamItem::new(hex(0x52C41A)).size(72.0),
                        ])
                        .radii([20.0, 20.0, 0.0, 0.0])
                        .map_part(BorderBeamPart::Root, |e, _| e)
                        .build(cx),
                )
        },
        (400.0, 460.0),
    );
    h.step(1.0 / 60.0);
    assertions::assert_no_duplicate_keys(h.runtime());
    assertions::assert_no_sticky_mouse_focus(h.runtime());
    for key in ["bb-solid", "bb-two-tone", "bb-multi-grad", "bb-items"] {
        assert!(h.find(key).is_some(), "expected `{key}` to be mounted");
    }
}
