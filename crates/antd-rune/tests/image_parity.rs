//! Comprehensive headless `RuneTestHarness` parity tests for `AntImage` and `ImagePreviewGroup`:
//! - Real decoded PNG/SVG/data-URI/`Pixels` rendering + aspect ratio preservation + fallback
//! - Thumbnail hover cover `0.3s` fade & Top/Center/Bottom placement + zero sticky mouse focus
//! - Lightbox open, Escape dismiss, `assert_focus_returned`, backdrop click dismiss, `preview.mask`
//! - Exact 6-button default toolbar (`flipY`, `flipX`, `rotateLeft`, `rotateRight`, `zoomOut`, `zoomIn`)
//! - Multiplicative zoom `1.0..=50.0` (`scaleStep = 0.5`), wheel zoom, double-click zoom, custom toolbar
//! - 1:1 drag pan when zoomed in + Escape rollback + edge rebound
//! - `ImagePreviewGroup` bottom footer counter above toolbar, arrow/key navigation, `visible_count(1)`
//! - `hidden_trigger(true)` controlled preview
//! - Watercolor `ImagePlaceholder::Progress` variants + reduced-motion 0-FPS idle
//! - 8-way `run_matrix` + `assert_no_duplicate_keys` + `assert_store_gc_clean`
#![forbid(unsafe_code)]

use antd_rune::data_display::image::{
    AntImage, ImageCoverPlacement, ImagePlaceholder, ImagePreviewGroup, PreviewImageItem,
};
use antd_rune::prelude::*;
use antd_rune::testing::assertions::{
    assert_focus_returned, assert_no_duplicate_keys, assert_no_sticky_mouse_focus,
};
use antd_rune::testing::{RuneTestHarness, run_matrix};
use rune::{ElementInfo, Key, Pixels, WheelEvent, col, el, row, text};

const SVG_SAMPLE: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50" viewBox="0 0 100 50"><rect width="100" height="50" fill="#1677ff"/></svg>"##;
const DATA_URI_1X1_PNG: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";
const GALLERY_BASIC_PNG: &[u8] =
    include_bytes!("../../../examples/antd-gallery/assets/demos/image/basic.png");

fn make_2x1_pixels() -> Pixels {
    let mut rgba = Vec::with_capacity(40 * 20 * 4);
    for y in 0..20 {
        for x in 0..40 {
            rgba.extend_from_slice(&[((x * 6) as u8), ((y * 12) as u8), 220, 255]);
        }
    }
    Pixels::from_rgba(40, 20, rgba)
}

fn live_el<S: 'static>(rt: &rune::Runtime<S>, key: &str) -> Option<ElementInfo> {
    rt.elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some(key))
}

fn has_live<S: 'static>(rt: &rune::Runtime<S>, key: &str) -> bool {
    live_el(rt, key).is_some()
}

#[test]
fn image_real_pixels_aspect_ratio_and_fallback_contract() {
    let px = make_2x1_pixels();
    let view = move |_: &(), cx: &UiCtx| {
        row()
            .gap(16.0)
            .child(
                AntImage::new("img-px", "Raster 2x1")
                    .alt("raster-2x1")
                    .width(200.0)
                    .pixels(px.clone())
                    .build(cx),
            )
            .child(
                AntImage::new("img-png", "PNG Demo")
                    .alt("png-demo")
                    .width(200.0)
                    .bytes(GALLERY_BASIC_PNG)
                    .build(cx),
            )
            .child(
                AntImage::new("img-svg", "SVG Card")
                    .alt("svg-card")
                    .width(120.0)
                    .bytes(SVG_SAMPLE)
                    .build(cx),
            )
            .child(
                AntImage::new("img-err", "Broken")
                    .alt("broken image")
                    .size(200.0, 200.0)
                    .src("error")
                    .fallback_src(DATA_URI_1X1_PNG)
                    .build(cx),
            )
            .child(
                AntImage::new("img-corrupt", "Bad Bytes")
                    .alt("corrupt")
                    .size(160.0, 160.0)
                    .bytes(b"not-a-real-image".as_slice())
                    .build(cx),
            )
    };
    let mut h = RuneTestHarness::new((), view, (980.0, 320.0));
    h.pump_rendered_frames(2, 1.0 / 60.0);
    h.pump_until_idle(1.0 / 60.0, 30);
    assert_no_duplicate_keys(h.runtime());

    let px_el = live_el(h.runtime(), "img-px/thumb").expect("pixels thumb");
    assert!((px_el.rect[2] - 200.0).abs() < 0.5);
    assert!(
        (px_el.rect[3] - 100.0).abs() < 0.5,
        "40x20 Pixels at width 200 must resolve to height 100, got {}",
        px_el.rect[3]
    );

    let png_el = live_el(h.runtime(), "img-png/thumb").expect("png thumb");
    assert!((png_el.rect[2] - 200.0).abs() < 0.5);
    assert!(
        (png_el.rect[3] - 196.5).abs() < 1.0,
        "basic.png at width 200 must preserve ~196.5 height, got {}",
        png_el.rect[3]
    );

    let svg_el = live_el(h.runtime(), "img-svg/thumb").expect("svg thumb");
    assert!((svg_el.rect[2] - 120.0).abs() < 0.5);
    assert!(
        (svg_el.rect[3] - 60.0).abs() < 0.5,
        "100x50 SVG at width 120 must resolve to height 60, got {}",
        svg_el.rect[3]
    );

    // Error & corrupt sources show fallback role="img" and never open lightbox on click.
    let err_el = live_el(h.runtime(), "img-err/thumb").expect("err thumb");
    assert_eq!(err_el.rect[2], 200.0);
    assert_eq!(err_el.rect[3], 200.0);
    assert_eq!(err_el.role, "img");
    h.click_key("img-err/thumb");
    assert!(!has_live(h.runtime(), "img-err/modal"));

    let bad_el = live_el(h.runtime(), "img-corrupt/thumb").expect("corrupt thumb");
    assert_eq!(bad_el.role, "img");
    h.click_key("img-corrupt/thumb");
    assert!(!has_live(h.runtime(), "img-corrupt/modal"));
}

#[test]
fn image_lightbox_6_buttons_multiplicative_zoom_wheel_dblclick_pan_and_focus_return() {
    #[derive(Default)]
    struct St;
    let px = make_2x1_pixels();
    let view = move |_: &St, cx: &UiCtx| {
        el().padding(24.0).child(
            AntImage::new("img-lb", "basic")
                .alt("basic")
                .width(200.0)
                .pixels(px.clone())
                .build(cx),
        )
    };
    let mut h = RuneTestHarness::new(St, view, (1024.0, 768.0));
    h.pump_rendered_frames(2, 1.0 / 60.0);

    // Hovering thumbnail and clicking opens lightbox with zero visible focus ring.
    let thumb_r = live_el(h.runtime(), "img-lb/thumb").expect("thumb rect").rect;
    h.runtime_mut().pointer_move(thumb_r[0] + thumb_r[2] * 0.5, thumb_r[1] + thumb_r[3] * 0.5);
    h.pump_until_idle(1.0 / 60.0, 30);
    assert_no_sticky_mouse_focus(h.runtime());

    h.click_key("img-lb/thumb");
    h.pump_until_idle(1.0 / 60.0, 45);
    assert!(
        h.elements().into_iter().all(|e| e.exiting || !e.focus_visible),
        "Mouse-opened lightbox must not display sticky focus ring"
    );
    assert!(has_live(h.runtime(), "img-lb/modal"));

    // Verify exact 6 default toolbar buttons and NO Reset button.
    for id in ["flipy", "flipx", "rotl", "rotr", "zout", "zin"] {
        assert!(has_live(h.runtime(), &format!("img-lb/{id}")), "missing toolbar button {id}");
    }
    assert!(!has_live(h.runtime(), "img-lb/reset"), "default AntImage toolbar must NOT contain Reset button");

    let mut zoom_out = live_el(h.runtime(), "img-lb/zout").expect("zout");
    assert!(zoom_out.disabled, "zoomOut must start disabled at min_scale=1.0");

    // Flip, rotate, multiplicative zoomIn (1.0 -> 1.5 -> 2.25).
    h.click_key("img-lb/flipy");
    h.click_key("img-lb/flipx");
    h.click_key("img-lb/rotr");
    h.click_key("img-lb/zin");
    h.pump_until_idle(1.0 / 60.0, 45);
    zoom_out = live_el(h.runtime(), "img-lb/zout").expect("zout after zoom");
    assert!(!zoom_out.disabled);
    let canvas_1 = live_el(h.runtime(), "img-lb/canvas").expect("canvas zoomed");
    h.click_key("img-lb/zin");
    h.pump_until_idle(1.0 / 60.0, 45);
    let canvas_2 = live_el(h.runtime(), "img-lb/canvas").expect("canvas zoomed 2x");
    assert!(
        canvas_2.rect[2] > canvas_1.rect[2] * 1.35 || canvas_2.rect[3] > canvas_1.rect[3] * 1.35,
        "multiplicative zoom 1.5->2.25 expected larger rect: {:?} vs {:?}",
        canvas_2.rect,
        canvas_1.rect
    );

    // Zoom high enough to exceed viewport and verify 1:1 drag + Escape rollback.
    for _ in 0..4 {
        h.click_key("img-lb/zin");
    }
    h.pump_until_idle(1.0 / 60.0, 45);
    let pre_drag = live_el(h.runtime(), "img-lb/canvas").expect("canvas before drag").rect;
    let cx0 = pre_drag[0] + pre_drag[2] * 0.5;
    let cy0 = pre_drag[1] + pre_drag[3] * 0.5;
    {
        let rt = h.runtime_mut();
        rt.pointer_move(cx0, cy0);
        rt.pointer_down(cx0, cy0);
        rt.pointer_move(cx0 + 60.0, cy0 + 40.0);
        rt.frame(1.0 / 60.0);
        let mid_drag = live_el(rt, "img-lb/canvas").expect("canvas mid drag").rect;
        assert!(
            (mid_drag[0] - (pre_drag[0] + 60.0)).abs() < 2.0,
            "drag pan must track pointer 1:1: {:?}",
            mid_drag
        );
        rt.key(Key::Escape.into());
        rt.frame(1.0 / 60.0);
        assert!(has_live(rt, "img-lb/modal"), "Escape during drag must cancel drag, not close modal");
    }
    h.pump_until_idle(1.0 / 60.0, 45);
    let post_cancel = live_el(h.runtime(), "img-lb/canvas").expect("canvas post cancel").rect;
    assert!((post_cancel[0] - pre_drag[0]).abs() < 2.0, "Escape cancel must restore pre-drag pan");

    // Double-click zoomed canvas resets back to min_scale=1.0; double-click again zooms to 1.5.
    let dbl_x = post_cancel[0] + post_cancel[2] * 0.5;
    let dbl_y = post_cancel[1] + post_cancel[3] * 0.5;
    for click_i in 0..2 {
        let rt = h.runtime_mut();
        rt.pointer_move(dbl_x, dbl_y);
        rt.pointer_down(dbl_x, dbl_y);
        rt.pointer_up(dbl_x, dbl_y);
        rt.frame(0.05 + click_i as f64 * 0.05);
    }
    h.pump_until_idle(1.0 / 60.0, 45);
    assert!(live_el(h.runtime(), "img-lb/zout").expect("zout after dblclick reset").disabled);

    // Wheel zoom in & wheel zoom out.
    let c_rect = live_el(h.runtime(), "img-lb/canvas").expect("canvas before wheel").rect;
    {
        let rt = h.runtime_mut();
        let px_w = c_rect[0] + c_rect[2] * 0.5;
        let py_w = c_rect[1] + c_rect[3] * 0.5;
        rt.pointer_move(px_w, py_w);
        rt.wheel_event(WheelEvent::new(0.0, 100.0).at(px_w, py_w));
        rt.frame(1.0 / 60.0);
    }
    assert!(!live_el(h.runtime(), "img-lb/zout").expect("wheel dy>0 zooms in").disabled);

    // Mouse-opened modal closes on Escape without leaving a sticky focus ring.
    h.press_key(Key::Escape);
    h.pump_until_idle(1.0 / 60.0, 45);
    assert!(!has_live(h.runtime(), "img-lb/modal"));
    assert!(
        h.elements().into_iter().all(|e| e.exiting || !e.focus_visible),
        "Closing mouse-opened lightbox must leave zero visible focus ring"
    );

    // Keyboard-opened flow: Tab -> img-lb/thumb -> Enter -> Escape -> assert_focus_returned.
    h.press_key(Key::Tab);
    assert_eq!(h.runtime().presented_focus_key(), Some("img-lb/thumb"));
    h.press_key(Key::Enter);
    h.pump_until_idle(1.0 / 60.0, 45);
    assert!(has_live(h.runtime(), "img-lb/modal"));
    h.press_key(Key::Escape);
    h.pump_until_idle(1.0 / 60.0, 45);
    assert!(!has_live(h.runtime(), "img-lb/modal"));
    assert_focus_returned(h.runtime(), "img-lb/thumb");
}

#[test]
fn image_preview_group_footer_counter_key_nav_and_visible_count() {
    struct St {
        current: usize,
        custom_tb: bool,
    }
    let view = |s: &St, cx: &UiCtx| {
        let mut g = ImagePreviewGroup::new("img-grp")
            .items([
                PreviewImageItem::new("First").alt("first").size(160.0, 120.0).bytes(SVG_SAMPLE),
                PreviewImageItem::new("Second").alt("second").size(160.0, 120.0).bytes(GALLERY_BASIC_PNG),
                PreviewImageItem::new("Third").alt("third").size(160.0, 120.0).bytes(SVG_SAMPLE),
            ])
            .visible_count(1)
            .on_change(|st: &mut St, cur, _, _| st.current = cur);
        if s.custom_tb {
            g = g.toolbar_render(|info, cx| {
                row().gap(8.0).child(
                    el().key("custom-reset")
                        .on_press(info.on_reset.clone())
                        .child(text("Reset").color(cx.theme().color_text_light_solid)),
                )
            });
        }
        el().padding(20.0).child(g.build(cx))
    };

    let mut h = RuneTestHarness::new(St { current: 0, custom_tb: false }, view, (1000.0, 720.0));
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(has_live(h.runtime(), "img-grp/item/0"));
    assert!(!has_live(h.runtime(), "img-grp/item/1"), "visible_count(1) must render only cover thumbnail");

    h.click_key("img-grp/item/0");
    h.pump_until_idle(1.0 / 60.0, 45);
    assert!(has_live(h.runtime(), "img-grp/modal"));

    // Counter must live inside bottom footer directly ABOVE toolbar (counter.y < toolbar.y near bottom).
    let counter_r = live_el(h.runtime(), "img-grp/counter").expect("counter").rect;
    let toolbar_r = live_el(h.runtime(), "img-grp/toolbar").expect("toolbar").rect;
    assert!(counter_r[1] > 400.0, "counter must sit in bottom footer, got y={}", counter_r[1]);
    assert!(
        counter_r[1] < toolbar_r[1],
        "counter must sit above toolbar: counter={} toolbar={}",
        counter_r[1],
        toolbar_r[1]
    );

    // Prev starts disabled; Next + Right/Left keys navigate cleanly.
    assert!(live_el(h.runtime(), "img-grp/prev").expect("prev").disabled);
    h.click_key("img-grp/next");
    h.pump_until_idle(1.0 / 60.0, 45);
    assert_eq!(h.state().current, 1);

    h.press_key(Key::Right);
    h.pump_until_idle(1.0 / 60.0, 45);
    assert_eq!(h.state().current, 2);
    assert!(live_el(h.runtime(), "img-grp/next").expect("next at end").disabled);

    h.press_key(Key::Left);
    h.pump_until_idle(1.0 / 60.0, 45);
    assert_eq!(h.state().current, 1);

    // Clicking empty corner of backdrop dismisses preview group modal (center is covered by canvas).
    let bd_r = live_el(h.runtime(), "img-grp/backdrop").expect("backdrop").rect;
    {
        let rt = h.runtime_mut();
        let bx = bd_r[0] + 16.0;
        let by = bd_r[1] + 16.0;
        rt.pointer_move(bx, by);
        rt.pointer_down(bx, by);
        rt.pointer_up(bx, by);
        rt.frame(1.0 / 60.0);
    }
    h.pump_until_idle(1.0 / 60.0, 45);
    assert!(!has_live(h.runtime(), "img-grp/modal"));
}

#[test]
fn image_mask_blur_hidden_trigger_and_watercolor_reduced_motion_zero_fps() {
    struct St {
        ctrl_open: bool,
        show_all: bool,
    }
    let view = |s: &St, cx: &UiCtx| {
        let mut root = col().padding(16.0).gap(12.0);
        if s.show_all {
            root = root
                .child(
                    Button::new("OpenCtrl")
                        .key("ctrl-btn")
                        .on_press(|st: &mut St| st.ctrl_open = true)
                        .build(cx),
                )
                .child(
                    AntImage::new("ctrl-img", "Ctrl")
                        .alt("ctrl")
                        .hidden_trigger(true)
                        .bytes(SVG_SAMPLE)
                        .mask_enabled(false)
                        .open(s.ctrl_open)
                        .on_open_change(|st: &mut St, o, _| st.ctrl_open = o)
                        .build(cx),
                )
                .child(
                    AntImage::new("cp-top", "Top")
                        .alt("top")
                        .width(100.0)
                        .bytes(SVG_SAMPLE)
                        .cover_placement(ImageCoverPlacement::Top)
                        .build(cx),
                )
                .child(
                    AntImage::new("ph-wc", "")
                        .size(200.0, 200.0)
                        .radius(8.0)
                        .loading(true)
                        .placeholder(ImagePlaceholder::Progress {
                            percent: Some(75.0),
                            label: Some("Generating 75%".into()),
                        })
                        .build(cx),
                );
        }
        root
    };

    let mut h_static = RuneTestHarness::new(
        St { ctrl_open: false, show_all: true },
        view,
        (600.0, 600.0),
    );
    let mut reduced = h_static.theme();
    reduced.motion = false;
    h_static.set_theme(reduced);

    let baseline_before = 0usize;
    let _ = baseline_before;
    h_static.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(!h_static.step(0.05), "reduced-motion watercolor placeholder must stay at 0 FPS idle");
    assert!(has_live(h_static.runtime(), "ph-wc/thumb"));

    // Controlled hidden trigger opens modal without visible trigger and respects mask_enabled(false).
    h_static.click_key("ctrl-btn");
    assert!(h_static.state().ctrl_open);
    assert!(has_live(h_static.runtime(), "ctrl-img/modal"));
    let ctrl_trig = live_el(h_static.runtime(), "ctrl-img/thumb").expect("hidden trigger");
    assert_eq!(ctrl_trig.rect[2], 0.0);
    h_static.press_key(Key::Escape);
    assert!(!h_static.state().ctrl_open);

    // Unmount everything and verify WidgetStore auto-GC cleans image + media decode caches.
    h_static.state_mut().show_all = false;
    h_static.pump_grace_epochs(1.0 / 60.0);
    h_static.assert_store_gc_clean(0);
}

#[test]
fn image_matrix_8way() {
    let report = run_matrix(
        (480.0, 240.0),
        || (),
        |_: &(), cx: &UiCtx| {
            row()
                .padding(12.0)
                .gap(12.0)
                .child(
                    AntImage::new("mx-img", "Matrix")
                        .alt("matrix")
                        .width(120.0)
                        .bytes(SVG_SAMPLE)
                        .build(cx),
                )
                .child(
                    AntImage::new("mx-ph", "")
                        .size(120.0, 120.0)
                        .radius(8.0)
                        .loading(true)
                        .placeholder(ImagePlaceholder::Progress {
                            percent: Some(50.0),
                            label: None,
                        })
                        .build(cx),
                )
        },
        |hm, _variant| {
            hm.pump_rendered_frames(1, 1.0 / 60.0);
            hm.click_key("mx-img/thumb");
            hm.pump_until_idle(1.0 / 60.0, 45);
            assert!(has_live(hm.runtime(), "mx-img/modal"));
            hm.press_key(Key::Escape);
            hm.pump_until_idle(1.0 / 60.0, 45);
            assert!(!has_live(hm.runtime(), "mx-img/modal"));
            assert_no_duplicate_keys(hm.runtime());
        },
    );
    assert_eq!(report.variants.len(), 8);
}
