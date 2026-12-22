use std::cell::RefCell;

use rune::{Color, Key, WheelEvent, col};

use antd_primitives::testing::RuneTestHarness;
use antd_tokens::locale::AntLocale;
use antd_tokens::theme::ThemeConfig;

use super::*;

#[derive(Default)]
struct TbState {
    selected: RefCell<Vec<i64>>,
    windows: RefCell<Vec<(i64, i64)>>,
    hotspots_hit: RefCell<Vec<String>>,
}

#[test]
fn time_bar_wheel_zoom_preserves_anchor_with_left_offset_and_settles_to_zero_fps_idle() {
    let start = 12 * 3_600_000; // 12:00:00
    let span = 4 * 3_600_000; // 4h -> 12:00..16:00 (center = 14:00:00)
    let mut h = RuneTestHarness::with_config(
        TbState::default(),
        move |_, cx| {
            // Simulate a 320px left sidebar offset (`rect[0] = 320.0`) to ensure local `WheelEvent.x`
            // is never double-shifted by window-space `rect[0]`.
            col().pl(320.0).items_start().child(
                TimeBar::new("tb")
                    .width(600.0)
                    .default_window_ms(start, span)
                    .default_selected_ms(14 * 3_600_000)
                    .on_window_change::<TbState>(|s, win, _| s.windows.borrow_mut().push(win))
                    .build(cx),
            )
        },
        (1000.0, 200.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h.pump_frames(2, 0.016);
    h.assert_no_duplicate_keys();

    let track_el = h.elements().into_iter().find(|e| e.key.as_deref() == Some("tb/track")).unwrap();
    assert!((track_el.rect[0] - 320.0).abs() < 1.0, "expected 320px sidebar offset");
    let wx = track_el.rect[0] + track_el.rect[2] * 0.5;
    let wy = track_el.rect[1] + track_el.rect[3] * 0.5;
    for _ in 0..3 {
        // Positive Rune `ev.dy` = wheel up = zoom in (narrow span).
        h.runtime_mut().wheel_event(WheelEvent::new(0.0, 120.0).at(wx, wy));
        h.pump_frames(1, 0.016);
    }

    let &(new_start, new_span) = h.state().windows.borrow().last().unwrap();
    assert!(new_span < span, "3 upward wheel zooms (+dy) should narrow span: {new_span} vs {span}");
    let anchor_after = new_start + new_span / 2;
    assert!(
        (anchor_after - (14 * 3_600_000)).abs() <= 1_000,
        "14:00:00 must stay anchored at 50% pointer position even with 320px left offset, got {anchor_after}"
    );
    let _ = h.pump_until_idle(0.016, 60);
    assert!(!h.animating());
    assert!(h.next_wake().is_none());
}

#[test]
fn time_bar_playhead_ring_line_and_tick_labels_align_at_extremes_and_full_line_drags() {
    let win_start = 6 * 3_600_000; // 06:00
    let win_span = 16 * 3_600_000; // 16h -> 06:00..22:00
    let sel_95 = 21 * 3_600_000 + 12 * 60_000; // 21:12:00 (95% along 16h window)
    let mut h = RuneTestHarness::with_config(
        TbState::default(),
        move |_, cx| {
            col().items_start().child(
                TimeBar::new("tb-align")
                    .width(800.0)
                    .default_window_ms(win_start, win_span)
                    .default_selected_ms(sel_95)
                    .on_time_change::<TbState>(|s, t, _| s.selected.borrow_mut().push(t))
                    .build(cx),
            )
        },
        (880.0, 200.0),
        ThemeConfig::default(),
        AntLocale::zh_cn(),
    );
    h.pump_frames(2, 0.016);
    h.assert_no_duplicate_keys();

    let els = h.elements();
    let line_r = els.iter().find(|e| e.key.as_deref() == Some("tb-align/cursor-line")).unwrap().rect;
    let ring_r = els.iter().find(|e| e.key.as_deref() == Some("tb-align/cursor-ring")).unwrap().rect;
    let thumb_r = els.iter().find(|e| e.key.as_deref() == Some("tb-align/cursor-thumb")).unwrap().rect;
    let line_cx = line_r[0] + line_r[2] * 0.5;
    let ring_cx = ring_r[0] + ring_r[2] * 0.5;
    assert!(
        (line_cx - ring_cx).abs() < 0.5,
        "cursor ring center ({ring_cx}) and vertical line center ({line_cx}) must never detach into a 'q' shape"
    );

    // Major tick label at 18:00 (75%) must start to the RIGHT of its major tick anchor, never left of it.
    let t_18h = 18 * 3_600_000;
    let tick_anchor_r = els
        .iter()
        .find(|e| e.key.as_deref() == Some(&format!("tb-align/tick-anchor-{t_18h}")))
        .unwrap()
        .rect;
    let tick_lbl_r = els
        .iter()
        .find(|e| e.key.as_deref() == Some(&format!("tb-align/tick-lbl-{t_18h}")))
        .unwrap()
        .rect;
    assert!(
        (tick_lbl_r[0] - (tick_anchor_r[0] + 4.0)).abs() < 1.0,
        "18:00 label left ({}) must sit +4px right of 18:00 tick ({})",
        tick_lbl_r[0],
        tick_anchor_r[0]
    );

    // Dragging the lower half of the vertical playhead line (not just the top 12px ring) scrubs 1:1.
    let grab_x = thumb_r[0] + thumb_r[2] * 0.5;
    let grab_lower_y = thumb_r[1] + thumb_r[3] * 0.75;
    h.runtime_mut().pointer_down(grab_x, grab_lower_y);
    h.pump_frames(1, 0.016);
    h.runtime_mut().pointer_move(grab_x - 200.0, grab_lower_y);
    h.pump_frames(1, 0.016);
    h.runtime_mut().pointer_up(grab_x - 200.0, grab_lower_y);
    h.pump_frames(2, 0.016);
    let &scrubbed = h.state().selected.borrow().last().expect("expected lower-line playhead scrub");
    // -200px out of 800px = -25% of 16h (-4h) -> 17:12:00
    assert!(
        (scrubbed - (sel_95 - 4 * 3_600_000)).abs() <= 60_000,
        "expected ~17:12:00 after -200px lower-line drag, got {scrubbed}"
    );
}

#[test]
fn time_bar_hotspot_click_selects_timestamp_and_fires_callback() {
    let win_start = 10 * 3_600_000;
    let win_span = 4 * 3_600_000; // 10:00..14:00
    let mut h = RuneTestHarness::with_config(
        TbState::default(),
        move |_, cx| {
            col().items_start().child(
                TimeBar::new("tb-hs")
                    .width(400.0)
                    .default_window_ms(win_start, win_span)
                    .default_selected_ms(12 * 3_600_000)
                    .hotspots([TimeHotspot::new(
                        "alert-1",
                        10 * 3_600_000,
                        11 * 3_600_000,
                        Color::srgb(0xFF4D4F),
                    )
                    .label("Spike")])
                    .on_time_change::<TbState>(|s, t, _| s.selected.borrow_mut().push(t))
                    .on_hotspot_click::<TbState>(|s, hs, _| s.hotspots_hit.borrow_mut().push(hs.id))
                    .build(cx),
            )
        },
        (520.0, 200.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h.pump_frames(2, 0.016);

    let track = h.elements().into_iter().find(|e| e.key.as_deref() == Some("tb-hs/track")).unwrap();
    h.click_at(track.rect[0] + 50.0, track.rect[1] + track.rect[3] * 0.5);
    h.pump_frames(2, 0.016);

    let &picked = h.state().selected.borrow().last().expect("expected time selection");
    let expected = 10 * 3_600_000 + 1_800_000; // 10:30:00
    assert!((picked - expected).abs() <= 60_000, "expected ~10:30:00, got {picked}");
    assert_eq!(h.state().hotspots_hit.borrow().as_slice(), ["alert-1"]);

    let _ = h.pump_until_idle(0.016, 60);
    assert!(!h.animating());
    assert!(h.next_wake().is_none());
}

#[test]
fn time_bar_pan_escape_rollback_and_locale_copy() {
    let mut h = RuneTestHarness::with_config(
        TbState::default(),
        |_, cx| {
            col().items_start().child(
                TimeBar::new("tb-pan")
                    .width(400.0)
                    .default_window_ms(8 * 3_600_000, 4 * 3_600_000)
                    .on_window_change::<TbState>(|s, win, _| s.windows.borrow_mut().push(win))
                    .build(cx),
            )
        },
        (520.0, 200.0),
        ThemeConfig::default(),
        AntLocale::zh_cn(),
    );
    h.pump_frames(2, 0.016);

    let texts: Vec<String> = h.elements().into_iter().filter_map(|e| e.text).collect();
    assert!(texts.iter().any(|t| t.contains("当前时间")));

    h.drag_and_cancel_with_escape("tb-pan/track", (100.0, 0.0), 4);
    let _ = h.pump_until_idle(0.016, 60);
    assert_eq!(h.state().windows.borrow().last().copied(), Some((8 * 3_600_000, 4 * 3_600_000)));
    h.assert_no_sticky_mouse_focus();
    assert!(!h.animating());
    assert!(h.next_wake().is_none());
    let _ = Key::Enter;
}
