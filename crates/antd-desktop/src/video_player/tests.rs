//! Unit and headless interaction tests for [`VideoPlayer`].

use std::path::PathBuf;

use rune::{Key, KeyEvent, Mods, Pixels, SurfaceFit};

use antd_primitives::testing::assertions::{
    assert_no_duplicate_keys, assert_no_sticky_mouse_focus,
};
use antd_primitives::testing::drivers::{click_key, press_key};
use antd_primitives::testing::{RuneTestHarness, run_matrix};
use antd_tokens::locale::AntLocale;
use antd_tokens::theme::ThemeConfig;

use super::state::{
    find_active_chapter, format_rate_label, merge_chapters, resolve_stage_height,
    subtitle_tracks_signature,
};
use super::{
    VideoChapter, VideoControlsLayout, VideoPlayer, VideoSubtitleTrack, format_video_time,
};

#[test]
fn time_and_rate_formatting_handles_edge_cases() {
    assert_eq!(format_video_time(0.0), "00:00");
    assert_eq!(format_video_time(-5.0), "00:00");
    assert_eq!(format_video_time(f64::NAN), "00:00");
    assert_eq!(format_video_time(5.9), "00:05");
    assert_eq!(format_video_time(65.2), "01:05");
    assert_eq!(format_video_time(3661.0), "1:01:01");

    assert_eq!(format_rate_label(1.0), "1x");
    assert_eq!(format_rate_label(2.0), "2x");
    assert_eq!(format_rate_label(0.5), "0.5x");
    assert_eq!(format_rate_label(1.25), "1.25x");
    assert_eq!(format_rate_label(1.5), "1.5x");
}

#[test]
fn chapters_sort_and_resolve_active_window() {
    let chapters = merge_chapters(
        &[],
        &[
            VideoChapter::new(12.0, "Demo").end_secs(30.0),
            VideoChapter::new(0.0, "Intro").end_secs(12.0),
            VideoChapter::new(30.0, "Outro"),
        ],
    );
    assert_eq!(chapters.len(), 3);
    assert_eq!(chapters[0].title, "Intro");
    assert_eq!(
        find_active_chapter(&chapters, 0.0).map(|c| c.title.as_str()),
        Some("Intro")
    );
    assert_eq!(
        find_active_chapter(&chapters, 15.0).map(|c| c.title.as_str()),
        Some("Demo")
    );
    assert_eq!(
        find_active_chapter(&chapters, 45.0).map(|c| c.title.as_str()),
        Some("Outro")
    );
}

#[test]
fn stage_height_and_subtitle_signature_behave_deterministically() {
    assert!((resolve_stage_height(Some(320.0), None, None, 640.0, false) - 320.0).abs() < 1e-3);
    let expanded = resolve_stage_height(Some(320.0), None, None, 640.0, true);
    assert!(expanded > 320.0);

    let ratio_h = resolve_stage_height(None, Some(16.0 / 9.0), None, 640.0, false);
    assert!((ratio_h - 360.0).abs() < 1.0);

    let t1 = vec![VideoSubtitleTrack::webvtt(
        "en",
        "en",
        "English",
        "WEBVTT\n\n00:00.000 --> 00:01.000\nHi\n",
    )];
    let t2 = vec![VideoSubtitleTrack::webvtt(
        "zh",
        "zh-CN",
        "中文",
        "WEBVTT\n\n00:00.000 --> 00:01.000\n你好\n",
    )];
    assert_ne!(subtitle_tracks_signature(&t1), subtitle_tracks_signature(&t2));
}

#[test]
fn empty_player_renders_localized_empty_state_and_opens_file_via_headless_host() {
    struct App {
        opened: Vec<PathBuf>,
    }

    let mut h = RuneTestHarness::with_config(
        App { opened: Vec::new() },
        |_s, ui| {
            let poster = Pixels::from_rgba(2, 2, [30u8, 60, 120, 255].repeat(4));
            VideoPlayer::new("vp-empty")
                .title("Studio Demo")
                .poster(poster)
                .height(280.0)
                .controls_layout(VideoControlsLayout::Docked)
                .show_file_open(true)
                .on_source_open::<App>(|st, path, _| st.opened.push(path))
                .build(ui)
        },
        (760.0, 520.0),
        ThemeConfig::default(),
        AntLocale::zh_cn(),
    );
    h.host().push_files(vec![PathBuf::from("/tmp/sample_clip.mp4")]);

    assert_no_duplicate_keys(h.runtime());
    assert!(h.find("vp-empty/empty-state").is_some());
    assert!(h.find("vp-empty/empty-open-btn").is_some());

    // Click Open video button -> HeadlessHost feeds `/tmp/sample_clip.mp4`
    click_key(h.runtime_mut(), "vp-empty/empty-open-btn");
    h.step(0.016);
    assert_no_sticky_mouse_focus(h.runtime());
    assert_eq!(h.state().opened.len(), 1);
    assert_eq!(
        h.state().opened[0].file_name().and_then(|n| n.to_str()),
        Some("sample_clip.mp4")
    );
    assert!(h.find("vp-empty/empty-state").is_none());
    assert!(h.find("vp-empty/video").is_some());
}

#[test]
fn popup_menus_fit_toggle_fullscreen_escape_and_idle_work_cleanly() {
    struct App {
        fit_changes: Vec<SurfaceFit>,
        fs_changes: Vec<bool>,
        rate_changes: Vec<f32>,
    }

    let mut h = RuneTestHarness::new(
        App {
            fit_changes: Vec::new(),
            fs_changes: Vec::new(),
            rate_changes: Vec::new(),
        },
        |_s, ui| {
            VideoPlayer::new("vp-ui")
                .title("Popup Test")
                .subtitle("Overlay HUD")
                .height(260.0)
                .controls_layout(VideoControlsLayout::Overlay)
                .on_fit_change::<App>(|st, fit, _| st.fit_changes.push(fit))
                .on_fullscreen_change::<App>(|st, fs, _| st.fs_changes.push(fs))
                .on_rate_change::<App>(|st, r, _| st.rate_changes.push(r))
                .build(ui)
        },
        (760.0, 520.0),
    );
    assert_no_duplicate_keys(h.runtime());

    // Open Fit popup and select Cover (`Fill`)
    click_key(h.runtime_mut(), "vp-ui/fit-btn");
    h.step(0.016);
    assert!(h.find("vp-ui/popup").is_some());
    assert!(h.find("vp-ui/fit-opt-fill").is_some());
    click_key(h.runtime_mut(), "vp-ui/fit-opt-fill");
    h.step(0.016);
    assert_no_sticky_mouse_focus(h.runtime());
    assert!(h.find("vp-ui/popup").is_none());
    assert_eq!(h.state().fit_changes, vec![SurfaceFit::Fill]);

    // Toggle fullscreen on via button
    click_key(h.runtime_mut(), "vp-ui/fullscreen-btn");
    h.step(0.016);
    assert_eq!(h.state().fs_changes, vec![true]);

    // Re-open fit popup and dismiss with Escape
    click_key(h.runtime_mut(), "vp-ui/fit-btn");
    h.step(0.016);
    assert!(h.find("vp-ui/popup").is_some());
    press_key(h.runtime_mut(), Key::Escape);
    h.step(0.016);
    assert!(h.find("vp-ui/popup").is_none());
    assert_no_duplicate_keys(h.runtime());

    // Controller API round-trip
    let ctrl = VideoPlayer::controller(h.store(), "", "vp-ui");
    let snap = ctrl.snapshot().expect("snapshot available");
    assert_eq!(snap.fit, SurfaceFit::Fill);
    assert!(snap.fullscreen);

    let store = h.store();
    let handled = h.update_state(|_, tx| {
        VideoPlayer::handle_key_event(
            &store,
            "",
            "vp-ui",
            &KeyEvent {
                key: Key::Escape,
                mods: Mods::default(),
            },
            tx,
        )
    });
    assert!(handled, "Escape should exit fullscreen");
    h.step(0.016);
    assert!(!ctrl.snapshot().unwrap().fullscreen);

    // Settle and verify 0-FPS idle when paused/empty
    h.pump_until_idle(0.016, 40);
    assert!(!h.animating(), "idle video player must settle to 0 FPS");
    assert!(h.next_wake().is_none(), "idle video player must not schedule wakes");
}

#[test]
fn video_player_eight_way_matrix_variants_succeed() {
    let report = run_matrix(
        (720.0, 480.0),
        || (),
        |_, ui| {
            let poster = Pixels::from_rgba(4, 2, [20u8, 45, 95, 255].repeat(8));
            VideoPlayer::new("vp-matrix")
                .title("Matrix Clip")
                .poster(poster)
                .height(220.0)
                .controls_layout(VideoControlsLayout::Docked)
                .chapters(vec![
                    VideoChapter::new(0.0, "Intro"),
                    VideoChapter::new(2.0, "Middle"),
                ])
                .subtitle_tracks(vec![VideoSubtitleTrack::webvtt(
                    "en",
                    "en",
                    "English",
                    "WEBVTT\n\n00:00.000 --> 00:03.000\nHello Rune!\n",
                )])
                .build(ui)
        },
        |harness, _variant| {
            assert!(harness.find("vp-matrix").is_some());
            assert!(harness.find("vp-matrix/control-bar").is_some());
        },
    );
    assert_eq!(report.variants.len(), 8);
}
