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
    tracks_selected: RefCell<Vec<String>>,
    track_hits: RefCell<Vec<TimeTrackHit>>,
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

#[test]
fn time_bar_multi_track_sidebar_and_lanes_align_to_exact_subpixel_and_span_cursor() {
    let start = 10 * 3_600_000;
    let span = 4 * 3_600_000; // 10:00..14:00 (center = 12:00:00)
    let mut h = RuneTestHarness::with_config(
        TbState::default(),
        move |_, cx| {
            col().pl(48.0).items_start().child(
                TimeBar::new("tb-mt")
                    .width(860.0)
                    .track_header_width(180.0)
                    .track_column_title("服务泳道")
                    .default_window_ms(start, span)
                    .default_selected_ms(12 * 3_600_000)
                    .tracks([
                        TimeTrack::new("gw", "API Gateway")
                            .subtitle("Gateway Edge")
                            .accent(Color::srgb(0x1677FF))
                            .badge("99.9%")
                            .height(42.0)
                            .hotspot(
                                TimeHotspot::new("gw-503", 11 * 3_600_000, 12 * 3_600_000, Color::srgb(0xFF4D4F))
                                    .label("503 Burst"),
                            ),
                        TimeTrack::new("fx", "FX Layer")
                            .accent(Color::srgb(0x722ED1))
                            .height(28.0)
                            .hotspot(
                                TimeHotspot::new("fx-1", 10 * 3_600_000 + 900_000, 11 * 3_600_000, Color::srgb(0x722ED1))
                                    .label("LUT"),
                            ),
                        TimeTrack::new("db", "Primary DB")
                            .subtitle("Master")
                            .accent(Color::srgb(0xFA8C16))
                            .height(36.0)
                            .hotspot(
                                TimeHotspot::new("db-lock", 11 * 3_600_000, 11 * 3_600_000 + 1_800_000, Color::srgb(0xFA8C16))
                                    .label("Lock Wait"),
                            ),
                        TimeTrack::new("mute", "Offline Lane")
                            .height(30.0)
                            .disabled(true),
                    ])
                    .on_window_change::<TbState>(|s, win, _| s.windows.borrow_mut().push(win))
                    .build(cx),
            )
        },
        (1000.0, 320.0),
        ThemeConfig::default(),
        AntLocale::zh_cn(),
    );
    // Verify Frame-1 proportional playhead alignment BEFORE Frame-2 `on_layout_any` measurement.
    h.pump_frames(1, 0.016);
    {
        let els_f1 = h.elements();
        let tr_f1 = els_f1.iter().find(|e| e.key.as_deref() == Some("tb-mt/track")).unwrap().rect;
        let cl_f1 = els_f1.iter().find(|e| e.key.as_deref() == Some("tb-mt/cursor-line")).unwrap().rect;
        let exp_cx = tr_f1[0] + tr_f1[2] * 0.5;
        let got_cx = cl_f1[0] + cl_f1[2] * 0.5;
        assert!(
            (got_cx - exp_cx).abs() < 1.0,
            "Frame-1 playhead center ({got_cx}) must align to 50% of track ({exp_cx}) without layout lag"
        );
    }
    h.pump_frames(1, 0.016);
    h.assert_no_duplicate_keys();

    let els = h.elements();
    let find_r = |k: &str| -> [f32; 4] {
        els.iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some(k))
            .unwrap_or_else(|| panic!("missing element `{k}`"))
            .rect
    };

    let sidebar_r = find_r("tb-mt/sidebar");
    let track_r = find_r("tb-mt/track");
    let corner_r = find_r("tb-mt/sidebar-corner");
    let ruler_r = find_r("tb-mt/ruler");
    assert!(
        ((sidebar_r[0] + sidebar_r[2]) - track_r[0]).abs() < 0.5,
        "sidebar right edge ({}) must meet timeline track left ({}) cleanly",
        sidebar_r[0] + sidebar_r[2],
        track_r[0]
    );
    assert!((corner_r[1] - ruler_r[1]).abs() < 0.05 && (corner_r[3] - ruler_r[3]).abs() < 0.05);

    for (idx, id, exp_h) in [(0, "gw", 42.0), (1, "fx", 28.0), (2, "db", 36.0), (3, "mute", 30.0)] {
        let hdr_r = find_r(&format!("tb-mt/track-hdr-{idx}-{id}"));
        let lane_r = find_r(&format!("tb-mt/lane-{idx}-{id}"));
        assert!(
            (hdr_r[1] - lane_r[1]).abs() < 0.05 && (hdr_r[3] - lane_r[3]).abs() < 0.05,
            "row {idx} header {hdr_r:?} and lane {lane_r:?} must share identical Y/height"
        );
        assert!((lane_r[3] - exp_h).abs() < 0.05, "row {idx} height expected {exp_h}, got {}", lane_r[3]);
    }

    // Playhead cursor line spans all 4 rows + 22px ruler.
    let cursor_line_r = find_r("tb-mt/cursor-line");
    assert!(
        (cursor_line_r[3] - track_r[3]).abs() < 0.5,
        "cursor-line height ({}) must span full multi-track height ({})",
        cursor_line_r[3],
        track_r[3]
    );

    // Wheel zoom anchored at 50% of right timeline (`12:00:00`) must stay exact even with 180px left sidebar.
    let wx = track_r[0] + track_r[2] * 0.5;
    let wy = track_r[1] + track_r[3] * 0.5;
    for _ in 0..2 {
        h.runtime_mut().wheel_event(WheelEvent::new(0.0, 120.0).at(wx, wy));
        h.pump_frames(1, 0.016);
    }
    let &(new_start, new_span) = h.state().windows.borrow().last().unwrap();
    assert!(new_span < span);
    let anchor_after = new_start + new_span / 2;
    assert!(
        (anchor_after - (12 * 3_600_000)).abs() <= 1_000,
        "12:00:00 anchor must remain centered inside timeline column with left sidebar, got {anchor_after}"
    );
    let _ = h.pump_until_idle(0.016, 60);
    assert!(!h.animating());
    assert!(h.next_wake().is_none());
}

#[test]
fn time_bar_multi_track_clicks_hover_keyboard_nav_and_disabled_row_guard() {
    let win_start = 10 * 3_600_000;
    let win_span = 4 * 3_600_000; // 10:00..14:00
    let mut h = RuneTestHarness::with_config(
        TbState::default(),
        move |_, cx| {
            col().items_start().child(
                TimeBar::new("tb-nav")
                    .width(760.0)
                    .track_header_width(160.0)
                    .row_height(34.0)
                    .default_window_ms(win_start, win_span)
                    .default_selected_ms(12 * 3_600_000)
                    .tracks([
                        TimeTrack::new("api-gw", "API Gateway").hotspot(
                            TimeHotspot::new("gw-ok", 10 * 3_600_000, 11 * 3_600_000, Color::srgb(0x52C41A))
                                .label("Canary"),
                        ),
                        TimeTrack::new("order-svc", "Order Service").hotspot(
                            TimeHotspot::new("order-err", 11 * 3_600_000, 12 * 3_600_000, Color::srgb(0xFF4D4F))
                                .label("Pool Exhausted"),
                        ),
                        TimeTrack::new("muted-audit", "Muted Audit")
                            .disabled(true)
                            .hotspot(
                                TimeHotspot::new("audit-1", 10 * 3_600_000, 14 * 3_600_000, Color::srgb(0x1677FF)),
                            ),
                    ])
                    .on_time_change::<TbState>(|s, t, _| s.selected.borrow_mut().push(t))
                    .on_hotspot_click::<TbState>(|s, hs, _| s.hotspots_hit.borrow_mut().push(hs.id))
                    .on_track_select::<TbState>(|s, id, _| s.tracks_selected.borrow_mut().push(id))
                    .on_track_click::<TbState>(|s, hit, _| s.track_hits.borrow_mut().push(hit))
                    .build(cx),
            )
        },
        (820.0, 260.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h.pump_frames(2, 0.016);

    let find_r = |h: &RuneTestHarness<TbState>, k: &str| -> [f32; 4] {
        h.elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some(k))
            .unwrap()
            .rect
    };

    // 1. Hover over Row 1 (`order-svc`) -> mounts spanning hover-line and `[Order Service]` hover label.
    let lane1_r = find_r(&h, "tb-nav/lane-1-order-svc");
    h.runtime_mut()
        .pointer_move(lane1_r[0] + lane1_r[2] * 0.375, lane1_r[1] + lane1_r[3] * 0.5);
    h.pump_frames(1, 0.016);
    let hover_lbl = h
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("tb-nav/hover-track-label"))
        .and_then(|e| e.text);
    assert_eq!(hover_lbl.as_deref(), Some("[Order Service]"));

    // 2. Click inside Row 1 hotspot (`11:00..12:00`, 37.5% of `10:00..14:00` = `11:30:00`).
    h.click_at(lane1_r[0] + lane1_r[2] * 0.375, lane1_r[1] + lane1_r[3] * 0.5);
    h.pump_frames(2, 0.016);
    assert_eq!(h.state().tracks_selected.borrow().last().map(String::as_str), Some("order-svc"));
    assert_eq!(h.state().hotspots_hit.borrow().as_slice(), ["order-err"]);
    let hit1 = h.state().track_hits.borrow().last().cloned().unwrap();
    assert_eq!(hit1.track_id, "order-svc");
    assert_eq!(hit1.track_index, 1);
    assert_eq!(hit1.hotspot.as_ref().map(|x| x.id.as_str()), Some("order-err"));
    assert!((hit1.timestamp_ms - (11 * 3_600_000 + 1_800_000)).abs() <= 60_000);

    // 3. Click empty region on Row 0 (`api-gw` at 75% = `13:00:00`, outside `10:00..11:00` hotspot).
    let lane0_r = find_r(&h, "tb-nav/lane-0-api-gw");
    h.click_at(lane0_r[0] + lane0_r[2] * 0.75, lane0_r[1] + lane0_r[3] * 0.5);
    h.pump_frames(2, 0.016);
    let hit0 = h.state().track_hits.borrow().last().cloned().unwrap();
    assert_eq!(hit0.track_id, "api-gw");
    assert_eq!(hit0.track_index, 0);
    assert!(hit0.hotspot.is_none());

    // 4. Clicking disabled Row 2 (`muted-audit`) ignores hotspot & track selection.
    let hits_before = h.state().track_hits.borrow().len();
    let lane2_r = find_r(&h, "tb-nav/lane-2-muted-audit");
    h.click_at(lane2_r[0] + lane2_r[2] * 0.5, lane2_r[1] + lane2_r[3] * 0.5);
    h.pump_frames(2, 0.016);
    assert_eq!(h.state().track_hits.borrow().len(), hits_before);
    assert_eq!(h.state().tracks_selected.borrow().last().map(String::as_str), Some("api-gw"));

    // 5. Clicking left sidebar header `tb-nav/track-hdr-1-order-svc` selects `order-svc` with zero sticky focus.
    let hdr1_r = find_r(&h, "tb-nav/track-hdr-1-order-svc");
    h.click_at(hdr1_r[0] + hdr1_r[2] * 0.5, hdr1_r[1] + hdr1_r[3] * 0.5);
    h.pump_frames(2, 0.016);
    assert_eq!(h.state().tracks_selected.borrow().last().map(String::as_str), Some("order-svc"));
    h.assert_no_sticky_mouse_focus();

    // 6. Keyboard Up/Down on focused timeline track steps enabled rows and skips disabled `muted-audit`.
    for _ in 0..5 {
        if h.runtime().presented_focus_key() == Some("tb-nav/track") {
            break;
        }
        h.press_key(Key::Tab);
        h.pump_frames(1, 0.016);
    }
    assert_eq!(h.runtime().presented_focus_key(), Some("tb-nav/track"));
    // Down from `order-svc` (last enabled) stays at `order-svc` (skips disabled `muted-audit`).
    h.press_key(Key::Down);
    h.pump_frames(1, 0.016);
    assert_eq!(h.state().tracks_selected.borrow().last().map(String::as_str), Some("order-svc"));
    // Up from `order-svc` steps back to `api-gw`.
    h.press_key(Key::Up);
    h.pump_frames(1, 0.016);
    assert_eq!(h.state().tracks_selected.borrow().last().map(String::as_str), Some("api-gw"));

    // Leave pointer outside -> hover unmounts and settles to 0-FPS idle.
    h.runtime_mut().pointer_move(810.0, 255.0);
    let _ = h.pump_until_idle(0.016, 60);
    assert!(
        !h.elements()
            .into_iter()
            .any(|e| !e.exiting && e.key.as_deref() == Some("tb-nav/hover-line"))
    );
    assert!(!h.animating());
    assert!(h.next_wake().is_none());
}

#[test]
fn largest_uncovered_span_picks_widest_visible_gap() {
    use super::math::largest_uncovered_span;
    // No occluders -> full visible span.
    assert_eq!(largest_uncovered_span((0, 100), []), Some((0, 100)));
    // Left-covered (FX keyframe over LUT layer) -> label moves right of the occluder.
    assert_eq!(largest_uncovered_span((55, 115), [(42, 78)]), Some((78, 115)));
    // Middle occluder -> picks wider side.
    assert_eq!(largest_uncovered_span((0, 100), [(20, 40)]), Some((40, 100)));
    // Overlapping occluders merge; wider trailing gap wins.
    assert_eq!(largest_uncovered_span((0, 100), [(5, 50), (30, 90)]), Some((90, 100)));
    // Equal-width gaps keep the earliest one (stable, left-biased placement).
    assert_eq!(largest_uncovered_span((0, 100), [(10, 50), (30, 90)]), Some((0, 10)));
    // Fully covered -> no label.
    assert_eq!(largest_uncovered_span((10, 20), [(0, 30)]), None);
    // Empty visible range.
    assert_eq!(largest_uncovered_span((20, 20), []), None);
}

#[test]
fn time_bar_overlapping_hotspot_labels_relocate_to_uncovered_gaps_without_overdraw() {
    // Mirrors the NLE FX lane: a full-length LUT layer with a keyframe band on top, zoomed so both
    // bands are clipped at the window's left edge (previously both labels overdrew at x = 0).
    let mut h = RuneTestHarness::with_config(
        TbState::default(),
        |_, cx| {
            col().items_start().child(
                TimeBar::new("tb-ov")
                    .width(760.0)
                    .track_header_width(160.0)
                    .span_limits(10_000, 300_000)
                    .default_window_ms(55_000, 60_000)
                    .default_selected_ms(68_000)
                    .tracks([TimeTrack::new("fx", "FX").height(28.0).hotspots([
                        TimeHotspot::new("fx-lut", 0, 180_000, Color::srgb(0x9254DE))
                            .label("ACES Rec.709 Film Grade"),
                        TimeHotspot::new("fx-zoom-kf", 42_000, 78_000, Color::srgb(0xEB2F96))
                            .label("Zoom-In Keyframe"),
                    ])])
                    .build(cx),
            )
        },
        (820.0, 200.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h.pump_frames(2, 0.016);
    h.assert_no_duplicate_keys();

    let els = h.elements();
    let r = |k: &str| -> [f32; 4] {
        els.iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some(k))
            .unwrap_or_else(|| panic!("missing element `{k}`"))
            .rect
    };
    let track = r("tb-ov/track");
    let base_lbl = r("tb-ov/track-0-hotspot-0-label");
    let kf_lbl = r("tb-ov/track-0-hotspot-1-label");
    let x_78s = track[0] + track[2] * ((78_000.0 - 55_000.0) / 60_000.0);

    assert!(
        (kf_lbl[0] - track[0]).abs() < 1.5,
        "top keyframe label must start at the window's left edge ({}), got {}",
        track[0],
        kf_lbl[0]
    );
    assert!(
        (base_lbl[0] - x_78s).abs() < 1.5,
        "occluded LUT label must relocate to the uncovered gap starting at 78s ({x_78s}), got {}",
        base_lbl[0]
    );
    assert!(
        kf_lbl[0] + kf_lbl[2] <= base_lbl[0] + 0.5,
        "labels must never overlap: keyframe {kf_lbl:?} vs LUT {base_lbl:?}"
    );
    let _ = h.pump_until_idle(0.016, 60);
    assert!(h.next_wake().is_none());
}

#[test]
fn time_bar_multi_track_8_way_matrix_and_480px_responsive_reflow() {
    let report = antd_primitives::testing::run_matrix(
        (960.0, 320.0),
        || (),
        |_, cx| {
            col().w_full().padding(16.0).child(
                TimeBar::new("tb-mtx")
                    .tracks([
                        TimeTrack::new("t1", "Gateway")
                            .subtitle("Edge")
                            .accent(Color::srgb(0x1677FF))
                            .badge("OK")
                            .hotspot(
                                TimeHotspot::new("h1", 11 * 3_600_000, 12 * 3_600_000, Color::srgb(0x1677FF))
                                    .label("Traffic"),
                            ),
                        TimeTrack::new("t2", "Storage")
                            .accent(Color::srgb(0xFF4D4F))
                            .hotspot(
                                TimeHotspot::new("h2", 12 * 3_600_000, 13 * 3_600_000, Color::srgb(0xFF4D4F))
                                    .label("I/O"),
                            ),
                    ])
                    .build(cx),
            )
        },
        |h, _| {
            h.pump_frames(2, 0.016);
            assert!(!h.animating());
            assert!(h.next_wake().is_none());
        },
    );
    assert_eq!(report.variants.len(), 8);

    // Narrow 480px mobile viewport clamps track sidebar cleanly without horizontal overflow.
    let mut h_mob = RuneTestHarness::with_config(
        (),
        |_, cx| {
            col().w_full().px(12.0).child(
                TimeBar::new("tb-mob")
                    .track_header_width(188.0)
                    .tracks([
                        TimeTrack::new("c1", "CH-01 大堂主摄").badge("REC"),
                        TimeTrack::new("c2", "CH-02 机房门禁").badge("ALARM"),
                    ])
                    .build(cx),
            )
        },
        (480.0, 260.0),
        ThemeConfig::default(),
        AntLocale::zh_cn(),
    );
    h_mob.pump_frames(2, 0.016);
    h_mob.assert_no_duplicate_keys();
    assert!(h_mob.overflow_warnings().is_empty(), "expected 0 overflow warnings at 480px");
    let root_r = h_mob
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("tb-mob"))
        .unwrap()
        .rect;
    assert!(root_r[0] + root_r[2] <= 480.5, "multi-track TimeBar overflowed 480px: {root_r:?}");
}
