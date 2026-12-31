//! Unit and headless interaction tests for [`VideoPlayer`].

use std::path::PathBuf;

use rune::{Key, KeyEvent, MediaSource, Mods, Pixels, Player, SurfaceFit};

use antd_primitives::testing::assertions::{
    assert_no_duplicate_keys, assert_no_sticky_mouse_focus,
};
use antd_primitives::testing::drivers::{click_key, press_key};
use antd_primitives::testing::{RuneTestHarness, run_matrix};
use antd_tokens::locale::AntLocale;
use antd_tokens::theme::ThemeConfig;

use super::state::{
    VideoPlayerStoreState, find_active_chapter, format_rate_label, merge_chapters,
    resolve_stage_height, state_store_key, subtitle_tracks_signature,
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

#[test]
fn local_override_clears_on_builder_source_change_and_external_tracks_survive() {
    struct App {
        source: Option<PathBuf>,
    }

    let mut h = RuneTestHarness::new(
        App { source: None },
        |s, ui| {
            let mut vp = VideoPlayer::new("vp-src")
                .height(220.0)
                .controls_layout(VideoControlsLayout::Docked)
                .show_file_open(true);
            if let Some(ref p) = s.source {
                vp = vp.file(p.clone());
            }
            vp.build(ui)
        },
        (760.0, 480.0),
    );
    assert!(h.find("vp-src/empty-state").is_some());

    // Pick a local file through DesktopHost -> local_override_source takes effect
    h.host().push_files(vec![PathBuf::from("/tmp/picked_local.mp4")]);
    click_key(h.runtime_mut(), "vp-src/empty-open-btn");
    h.step(0.016);
    assert!(h.find("vp-src/empty-state").is_none());
    assert!(h.find("vp-src/video").is_some());

    // Caller updates builder backing to a different file -> local override must clear
    h.update_state(|s, _| s.source = Some(PathBuf::from("/tmp/builder_clip.mp4")));
    h.step(0.016);
    let st_after_update = h
        .store()
        .get::<VideoPlayerStoreState>("", &state_store_key("vp-src"))
        .expect("store state present");
    assert!(
        st_after_update.local_override_source.is_none(),
        "builder backing change must clear stale local_override_source"
    );

    // Caller clears builder backing back to None -> player returns to empty state
    h.update_state(|s, _| s.source = None);
    h.step(0.016);
    assert!(
        h.find("vp-src/empty-state").is_some(),
        "clearing builder source must restore empty state"
    );

    // External Player with pre-attached WebVTT tracks must keep its tracks when builder passes none
    let ext = Player::new(MediaSource::File(PathBuf::from("/tmp/ext_sub_clip.mp4")));
    let tid = ext
        .add_text_track_webvtt(
            "WEBVTT\n\n00:00.000 --> 00:05.000\nPre-attached cue\n",
            "en",
            Some("English"),
        )
        .expect("webvtt track registered");
    ext.select_text_track(Some(tid));

    let ext_clone = ext.clone();
    let h_ext = RuneTestHarness::new(
        (),
        move |_, ui| {
            VideoPlayer::new("vp-ext")
                .player(ext_clone.clone())
                .height(220.0)
                .build(ui)
        },
        (760.0, 480.0),
    );
    assert!(h_ext.find("vp-ext/video").is_some());
    assert_eq!(
        ext.active_text_track(),
        Some(tid),
        "external Player text tracks must not be wiped when builder passes no subtitle_tracks"
    );
    assert_eq!(
        ext.active_text_cue().as_deref(),
        Some("Pre-attached cue"),
        "external Player active WebVTT cue must stay readable"
    );
}

#[test]
fn muted_volume_keys_stay_muted_and_disabled_or_compact_clears_popups() {
    struct App {
        disabled: bool,
        width: f32,
    }

    let mut h = RuneTestHarness::new(
        App {
            disabled: false,
            width: 760.0,
        },
        |s, ui| {
            VideoPlayer::new("vp-guard")
                .file("/tmp/guard_clip.mp4")
                .width(s.width)
                .height(240.0)
                .default_muted(true)
                .default_volume(1.0)
                .disabled(s.disabled)
                .chapters(vec![
                    VideoChapter::new(0.0, "Intro"),
                    VideoChapter::new(2.0, "Chapter 2"),
                ])
                .build(ui)
        },
        (800.0, 520.0),
    );

    let store = h.store();
    let ctrl = VideoPlayer::controller(store.clone(), "", "vp-guard");
    let player = ctrl.player().expect("player mounted");
    assert!(player.muted(), "default_muted must start muted");

    // Pressing ArrowDown while muted (volume=1.0) must keep player muted, NOT unmute at 95%
    let handled_down = h.update_state(|_, tx| {
        VideoPlayer::handle_key_event(
            &store,
            "",
            "vp-guard",
            &KeyEvent {
                key: Key::Down,
                mods: Mods::default(),
            },
            tx,
        )
    });
    if player.has_sound() != Some(false) {
        assert!(handled_down);
        assert!(
            player.muted(),
            "ArrowDown on a muted player must never unmute playback"
        );
        // Pressing ArrowUp from muted should raise gently to 5% volume
        let handled_up = h.update_state(|_, tx| {
            VideoPlayer::handle_key_event(
                &store,
                "",
                "vp-guard",
                &KeyEvent {
                    key: Key::Up,
                    mods: Mods::default(),
                },
                tx,
            )
        });
        assert!(handled_up);
        assert!(!player.muted());
        assert!(
            (player.volume() - 0.05).abs() < 0.01,
            "ArrowUp from muted should step to 0.05, got {}",
            player.volume()
        );
    }

    // Open Chapters popup, then shrink to compact width (<460px) -> popup must close and not return
    click_key(h.runtime_mut(), "vp-guard/chapters-btn");
    h.step(0.016);
    assert!(h.find("vp-guard/popup").is_some());

    h.update_state(|s, _| s.width = 360.0);
    h.step(0.016);
    assert!(h.find("vp-guard/chapters-btn").is_none());
    assert!(
        h.find("vp-guard/popup").is_none(),
        "popup anchored to compact-hidden chapters-btn must be suppressed and cleared"
    );

    h.update_state(|s, _| s.width = 760.0);
    h.step(0.016);
    assert!(
        h.find("vp-guard/popup").is_none(),
        "stale chapters popup must not resurrect after widening back out of compact mode"
    );

    // Open Fit popup, then set disabled=true -> popup must close and retry-btn must be disabled
    click_key(h.runtime_mut(), "vp-guard/fit-btn");
    h.step(0.016);
    assert!(h.find("vp-guard/popup").is_some());

    h.update_state(|s, _| s.disabled = true);
    h.step(0.016);
    assert!(
        h.find("vp-guard/popup").is_none(),
        "disabling player must suppress and clear open selector popups"
    );
    if h.find("vp-guard/retry-btn").is_some() {
        let before_fp = h
            .store()
            .get::<VideoPlayerStoreState>("", &state_store_key("vp-guard"))
            .unwrap()
            .fingerprint
            .clone();
        click_key(h.runtime_mut(), "vp-guard/retry-btn");
        h.step(0.016);
        let after_fp = h
            .store()
            .get::<VideoPlayerStoreState>("", &state_store_key("vp-guard"))
            .unwrap()
            .fingerprint
            .clone();
        assert_eq!(
            after_fp, before_fp,
            "clicking disabled retry-btn must not trigger reload"
        );
    }
}

fn live_rect<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> [f32; 4] {
    h.runtime()
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("expected live element `{key}`"))
        .rect
}

#[test]
fn hover_preview_never_shifts_control_bar_or_scrub_geometry_in_docked_or_overlay() {
    for layout in [VideoControlsLayout::Docked, VideoControlsLayout::Overlay] {
        let mut h = RuneTestHarness::new(
            (),
            move |_, ui| {
                VideoPlayer::new("vp-hover")
                    .file("/tmp/hover_clip.mp4")
                    .height(260.0)
                    .controls_layout(layout)
                    .chapters(vec![
                        VideoChapter::new(0.0, "Intro"),
                        VideoChapter::new(3.0, "Middle"),
                    ])
                    .build(ui)
            },
            (760.0, 520.0),
        );
        let bar_before = live_rect(&h, "vp-hover/control-bar");
        let scrub_before = live_rect(&h, "vp-hover/scrub");

        // Simulate active hover timestamp in WidgetStore and step multiple frames
        let store = h.store();
        h.update_state(|_, tx| {
            store.update_in_place_silent::<VideoPlayerStoreState>(
                "",
                &state_store_key("vp-hover"),
                VideoPlayerStoreState::default,
                |st| {
                    st.hover_time = Some(2.5);
                    st.hover_norm = 0.5;
                },
            );
            tx.instant();
        });
        for _ in 0..4 {
            h.step(0.016);
        }

        let bar_after = live_rect(&h, "vp-hover/control-bar");
        let scrub_after = live_rect(&h, "vp-hover/scrub");
        assert!(
            (bar_after[1] - bar_before[1]).abs() < 0.01
                && (bar_after[3] - bar_before[3]).abs() < 0.01,
            "control-bar geometry must not shift on hover in {layout:?}: before={bar_before:?} after={bar_after:?}"
        );
        assert!(
            (scrub_after[1] - scrub_before[1]).abs() < 0.01
                && (scrub_after[3] - scrub_before[3]).abs() < 0.01,
            "scrub geometry must not shift on hover in {layout:?}: before={scrub_before:?} after={scrub_after:?}"
        );
    }
}

#[test]
fn normalize_local_path_strips_windows_verbatim_disk_prefix_only() {
    use super::local_media::{is_unc_or_device_path, normalize_local_path};
    use std::path::Path;

    assert_eq!(
        normalize_local_path(Path::new(r"\\?\C:\Users\demo\clip.mp4")),
        PathBuf::from(r"C:\Users\demo\clip.mp4")
    );
    assert_eq!(
        normalize_local_path(Path::new(r"\\?\D:/Videos/test.mp4")),
        PathBuf::from(r"D:/Videos/test.mp4")
    );
    assert_eq!(
        normalize_local_path(Path::new(r"\\?\UNC\server\share\clip.mp4")),
        PathBuf::from(r"\\?\UNC\server\share\clip.mp4")
    );
    assert_eq!(
        normalize_local_path(Path::new(r"\\server\share\clip.mp4")),
        PathBuf::from(r"\\server\share\clip.mp4")
    );
    assert_eq!(
        normalize_local_path(Path::new("/tmp/clip.mp4")),
        PathBuf::from("/tmp/clip.mp4")
    );

    assert!(is_unc_or_device_path(Path::new(r"\\server\share\clip.mp4")));
    assert!(is_unc_or_device_path(Path::new(
        r"\\?\UNC\server\share\clip.mp4"
    )));
    assert!(is_unc_or_device_path(Path::new(r"\\.\PhysicalDrive0")));
    assert!(is_unc_or_device_path(Path::new(r"\??\C:\clip.mp4")));
    assert!(!is_unc_or_device_path(Path::new(r"C:\Users\demo\clip.mp4")));
    assert!(!is_unc_or_device_path(Path::new("/tmp/clip.mp4")));
}

#[test]
fn sniff_container_magic_detects_major_video_containers() {
    use super::local_media::{extension_matches_container, sniff_container_magic};

    let mp4 = sniff_container_magic(b"\x00\x00\x00\x18ftypmp42\x00\x00\x00\x00").unwrap();
    assert_eq!((mp4.ext, mp4.playable), ("mp4", true));
    assert!(extension_matches_container(Some("mp4"), mp4));
    assert!(!extension_matches_container(Some("mkv"), mp4));

    let mov = sniff_container_magic(b"\x00\x00\x00\x14ftypqt  \x00\x00\x02\x00").unwrap();
    assert_eq!((mov.ext, mov.playable), ("mov", true));

    let mut webm_hdr = vec![0x1A, 0x45, 0xDF, 0xA3, 0x9F, 0x42, 0x82, 0x84];
    webm_hdr.extend_from_slice(b"webm");
    let webm = sniff_container_magic(&webm_hdr).unwrap();
    assert_eq!((webm.ext, webm.playable), ("webm", true));

    let mut mkv_hdr = vec![0x1A, 0x45, 0xDF, 0xA3, 0x9F, 0x42, 0x82, 0x88];
    mkv_hdr.extend_from_slice(b"matroska");
    let mkv = sniff_container_magic(&mkv_hdr).unwrap();
    assert_eq!((mkv.ext, mkv.playable), ("mkv", true));

    let avi = sniff_container_magic(b"RIFF\x10\x00\x00\x00AVI ").unwrap();
    assert_eq!((avi.ext, avi.playable), ("avi", true));

    let wmv = sniff_container_magic(&[
        0x30, 0x26, 0xB2, 0x75, 0x8E, 0x66, 0xCF, 0x11, 0xA6, 0xD9, 0x00, 0xAA, 0x00, 0x62, 0xCE,
        0x6C,
    ])
    .unwrap();
    assert_eq!((wmv.ext, wmv.playable), ("wmv", true));

    let ogg = sniff_container_magic(b"OggS\x00\x02").unwrap();
    assert_eq!((ogg.ext, ogg.playable), ("ogv", true));

    let mpg = sniff_container_magic(&[0x00, 0x00, 0x01, 0xBA, 0x44]).unwrap();
    assert_eq!((mpg.ext, mpg.playable), ("mpg", true));

    let mut ts = vec![0u8; 400];
    ts[0] = 0x47;
    ts[188] = 0x47;
    ts[376] = 0x47;
    let ts_det = sniff_container_magic(&ts).unwrap();
    assert_eq!((ts_det.ext, ts_det.playable), ("ts", true));

    let mut m2ts = vec![0u8; 400];
    m2ts[4] = 0x47;
    m2ts[196] = 0x47;
    m2ts[388] = 0x47;
    let m2ts_det = sniff_container_magic(&m2ts).unwrap();
    assert_eq!((m2ts_det.ext, m2ts_det.playable), ("m2ts", true));

    let flv = sniff_container_magic(b"FLV\x01\x05\x00\x00\x00\x09").unwrap();
    assert_eq!((flv.ext, flv.playable), ("flv", false));

    // ISO BMFF still-image / image-sequence brands must NOT be misclassified as MP4 video
    for brand in [
        b"heic", b"heix", b"heim", b"heis", b"hevc", b"hevx", b"mif1", b"msf1", b"avif", b"avis",
    ] {
        let mut hdr = Vec::from(&b"\x00\x00\x00\x18ftyp"[..]);
        hdr.extend_from_slice(brand);
        hdr.extend_from_slice(b"\x00\x00\x00\x00");
        assert!(
            sniff_container_magic(&hdr).is_none(),
            "image brand {:?} must not sniff as video",
            std::str::from_utf8(brand)
        );
    }

    assert!(sniff_container_magic(b"not a video container at all").is_none());
}

#[test]
fn prepare_local_media_source_wraps_mismatched_extension_in_seekable_stream() {
    use super::local_media::{open_local_file_as_stream, prepare_local_media_source};

    let tmp_dir = std::env::temp_dir().join(format!(
        "antd-vp-sniff-test-{}",
        std::process::id()
    ));
    let _ = std::fs::create_dir_all(&tmp_dir);
    let sample_mp4 = b"\x00\x00\x00\x18ftypmp42\x00\x00\x00\x00mp42isom\x00\x00\x00\x08free";

    let matching = tmp_dir.join("matching.mp4");
    let mismatched = tmp_dir.join("actually_mp4.mkv");
    let no_ext = tmp_dir.join("extensionless_clip");
    std::fs::write(&matching, sample_mp4).unwrap();
    std::fs::write(&mismatched, sample_mp4).unwrap();
    std::fs::write(&no_ext, sample_mp4).unwrap();

    assert!(matches!(
        prepare_local_media_source(&matching),
        MediaSource::File(ref p) if p == &matching
    ));

    match prepare_local_media_source(&mismatched) {
        MediaSource::Stream(stream) => {
            assert_eq!(stream.ext(), "mp4");
            assert_eq!(stream.mime(), "video/mp4");
            assert_eq!(stream.len(), sample_mp4.len() as u64);
            let mut buf = [0u8; 4];
            let n = stream.read_at(4, &mut buf).unwrap();
            assert_eq!(n, 4);
            assert_eq!(&buf, b"ftyp");
        }
        other => panic!("expected MediaSource::Stream for mismatched extension, got {other:?}"),
    }

    assert!(matches!(
        prepare_local_media_source(&no_ext),
        MediaSource::Stream(ref s) if s.ext() == "mp4"
    ));

    assert!(matches!(
        open_local_file_as_stream(&matching),
        Some(MediaSource::Stream(ref s)) if s.ext() == "mp4" && s.len() == sample_mp4.len() as u64
    ));

    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn diagnose_local_file_failure_explains_empty_unfinalized_mp4_flv_and_garbage() {
    use super::local_media::diagnose_local_file_failure;
    use crate::locale::VideoPlayerLocale;

    let tmp_dir = std::env::temp_dir().join(format!(
        "antd-vp-diag-test-{}",
        std::process::id()
    ));
    let _ = std::fs::create_dir_all(&tmp_dir);
    let zh = VideoPlayerLocale::zh_cn();
    let en = VideoPlayerLocale::en_us();

    let empty = tmp_dir.join("empty.mp4");
    std::fs::write(&empty, b"").unwrap();
    assert_eq!(
        diagnose_local_file_failure(&empty, "Media Foundation can't read this format", &zh),
        Some(zh.error_empty_file.clone())
    );
    assert_eq!(
        diagnose_local_file_failure(&empty, "Media Foundation can't read this format", &en),
        Some(en.error_empty_file.clone())
    );

    // Unfinalized MP4 (ftyp + free + mdat(size=0), missing moov — e.g. interrupted recording)
    let unfinalized = tmp_dir.join(".snow-recording-direct-test.mp4");
    let mut unfin_bytes = Vec::new();
    unfin_bytes.extend_from_slice(b"\x00\x00\x00\x18ftypisom\x00\x00\x02\x00isommp41");
    unfin_bytes.extend_from_slice(b"\x00\x00\x00\x08free");
    unfin_bytes.extend_from_slice(b"\x00\x00\x00\x00mdat");
    unfin_bytes.extend_from_slice(&[0xAA; 64]);
    std::fs::write(&unfinalized, &unfin_bytes).unwrap();
    assert_eq!(
        diagnose_local_file_failure(&unfinalized, "Media Foundation can't read this format", &zh),
        Some(zh.error_mp4_missing_moov.clone())
    );

    // Empty fragmented MP4 (ftyp + moov with no mdat/moof)
    let empty_fmp4 = tmp_dir.join("empty_fmp4.mp4");
    let mut fmp4_bytes = Vec::new();
    fmp4_bytes.extend_from_slice(b"\x00\x00\x00\x18ftypisom\x00\x00\x02\x00isommp41");
    fmp4_bytes.extend_from_slice(b"\x00\x00\x00\x08moov");
    std::fs::write(&empty_fmp4, &fmp4_bytes).unwrap();
    assert_eq!(
        diagnose_local_file_failure(&empty_fmp4, "Media Foundation can't read this format", &en),
        Some(en.error_mp4_no_media_data.clone())
    );

    // FLV disguised as .mp4
    let flv = tmp_dir.join("stream.mp4");
    std::fs::write(&flv, b"FLV\x01\x05\x00\x00\x00\x09\x00\x00\x00\x00").unwrap();
    assert_eq!(
        diagnose_local_file_failure(&flv, "Media Foundation can't read this format", &zh),
        Some(zh.format_unsupported_container("FLV"))
    );

    // AVIF / HEIC images must diagnose as unrecognized format, never as MP4 missing moov
    let avif = tmp_dir.join("photo.avif");
    std::fs::write(&avif, b"\x00\x00\x00\x18ftypavif\x00\x00\x00\x00mif1avif").unwrap();
    assert_eq!(
        diagnose_local_file_failure(&avif, "Media Foundation can't read this format", &en),
        Some(en.error_unrecognized_format.clone())
    );

    // Garbage bytes
    let junk = tmp_dir.join("junk.mp4");
    std::fs::write(&junk, b"definitely not a media file").unwrap();
    assert_eq!(
        diagnose_local_file_failure(&junk, "Media Foundation can't read this format", &en),
        Some(en.error_unrecognized_format.clone())
    );

    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn file_picker_resolves_host_blob_url_and_fires_on_source_open() {
    #[derive(Default)]
    struct State {
        opened: Vec<PathBuf>,
    }

    let mut h = RuneTestHarness::new(
        State::default(),
        |_, ui| {
            VideoPlayer::new("vp-web-pick")
                .height(220.0)
                .show_file_open(true)
                .on_source_open::<State>(|s, p, _| s.opened.push(p))
                .build(ui)
        },
        (720.0, 460.0),
    );
    h.host().push_files(["picked_clip.mp4"]);
    h.host()
        .set_file_url("picked_clip.mp4", "blob:https://example.test/video-123");

    click_key(h.runtime_mut(), "vp-web-pick/empty-open-btn");
    h.step(0.016);

    assert_eq!(h.state().opened, vec![PathBuf::from("picked_clip.mp4")]);
    let st = h
        .store()
        .get::<VideoPlayerStoreState>("", &state_store_key("vp-web-pick"))
        .expect("store state");
    assert_eq!(
        st.local_override_source,
        Some(MediaSource::Url(
            "blob:https://example.test/video-123".into()
        ))
    );
    assert_eq!(st.local_override_title.as_deref(), Some("picked_clip.mp4"));
}

#[test]
fn web_cpu_boot_guard_and_error_classifiers_cover_edge_cases() {
    use super::local_media::{
        is_sharing_violation_error, is_web_headless_probe_error, is_web_software_cpu_video,
        should_defer_web_video_mount,
    };
    use rune::{RenderTier, RendererKind};

    assert!(should_defer_web_video_mount(true, RendererKind::Cpu, None));
    assert!(!should_defer_web_video_mount(true, RendererKind::Gpu, None));
    assert!(!should_defer_web_video_mount(
        true,
        RendererKind::Gpu,
        Some(RenderTier::HardwareGpu)
    ));
    assert!(!should_defer_web_video_mount(
        true,
        RendererKind::Cpu,
        Some(RenderTier::SoftwareCpu)
    ));
    assert!(!should_defer_web_video_mount(false, RendererKind::Cpu, None));

    assert!(is_web_software_cpu_video(
        true,
        RendererKind::Cpu,
        Some(RenderTier::SoftwareCpu)
    ));
    assert!(!is_web_software_cpu_video(true, RendererKind::Cpu, None));
    assert!(!is_web_software_cpu_video(
        true,
        RendererKind::Gpu,
        Some(RenderTier::HardwareGpu)
    ));
    assert!(!is_web_software_cpu_video(
        false,
        RendererKind::Cpu,
        Some(RenderTier::SoftwareCpu)
    ));

    use super::local_media::{resolve_hover_preview_placement, resolve_selector_popup_placement};
    use antd_tokens::types::Placement;
    assert_eq!(
        resolve_selector_popup_placement(true, false),
        (Placement::BottomRight, 8.0)
    );
    assert_eq!(
        resolve_selector_popup_placement(true, true),
        (Placement::BottomRight, 8.0)
    );
    assert_eq!(
        resolve_selector_popup_placement(false, false),
        (Placement::TopRight, 28.0)
    );
    assert_eq!(
        resolve_selector_popup_placement(false, true),
        (Placement::TopRight, 8.0)
    );
    assert_eq!(
        resolve_hover_preview_placement(true),
        (Placement::Bottom, 8.0)
    );
    assert_eq!(
        resolve_hover_preview_placement(false),
        (Placement::Top, 10.0)
    );

    assert!(is_web_headless_probe_error(
        "headless media probing isn't supported on web"
    ));
    assert!(!is_web_headless_probe_error("network error"));

    assert!(is_sharing_violation_error(
        "Media Foundation couldn't open the clip: sharing violation (0x80070020)"
    ));
    assert!(!is_sharing_violation_error(
        "Media Foundation can't read this format"
    ));
}

#[test]
fn error_card_stays_bounded_and_allows_opening_another_file() {
    #[derive(Default)]
    struct State {
        opened: Vec<PathBuf>,
    }

    let tmp_dir = std::env::temp_dir().join(format!(
        "antd-vp-err-ui-test-{}",
        std::process::id()
    ));
    let _ = std::fs::create_dir_all(&tmp_dir);
    let bad_file = tmp_dir.join(".snow-recording-direct-broken.mp4");
    let mut unfin = Vec::new();
    unfin.extend_from_slice(b"\x00\x00\x00\x18ftypisom\x00\x00\x02\x00isommp41");
    unfin.extend_from_slice(b"\x00\x00\x00\x00mdat");
    unfin.extend_from_slice(&[0u8; 32]);
    std::fs::write(&bad_file, &unfin).unwrap();

    let bad_clone = bad_file.clone();
    let mut h = RuneTestHarness::new(
        State::default(),
        move |_, ui| {
            VideoPlayer::new("vp-err")
                .file(bad_clone.clone())
                .height(260.0)
                .show_file_open(true)
                .on_source_open::<State>(|s, p, _| s.opened.push(p))
                .build(ui)
        },
        (760.0, 500.0),
    );
    h.host().push_files(["replacement.mp4"]);
    h.host()
        .set_file_url("replacement.mp4", "blob:https://example.test/replaced");

    // Step frames so headless virtual-clock pull fails on the unfinalized MP4
    for _ in 0..3 {
        h.step(0.016);
    }

    let rect = live_rect(&h, "vp-err/error-card");
    assert!(
        rect[2] <= 362.0,
        "error card width must remain bounded <= 362px, got {}",
        rect[2]
    );
    assert!(
        h.find("vp-err/error-open-btn").is_some(),
        "error card should expose quick open-file action when show_file_open is true"
    );
    click_key(h.runtime_mut(), "vp-err/error-open-btn");
    h.step(0.016);
    assert_eq!(h.state().opened, vec![PathBuf::from("replacement.mp4")]);

    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn local_file_stream_clamps_reads_when_underlying_file_grows() {
    use super::local_media::open_local_file_as_stream;
    use std::io::Write;

    let tmp_dir = std::env::temp_dir().join(format!(
        "antd-vp-clamp-test-{}",
        std::process::id()
    ));
    let _ = std::fs::create_dir_all(&tmp_dir);
    let clip = tmp_dir.join("growing.mp4");
    let initial = b"\x00\x00\x00\x18ftypmp42\x00\x00\x00\x00mp42isom";
    std::fs::write(&clip, initial).unwrap();

    let MediaSource::Stream(stream) = open_local_file_as_stream(&clip).expect("stream") else {
        panic!("expected MediaSource::Stream");
    };
    let initial_len = initial.len() as u64;
    assert_eq!(stream.len(), initial_len);

    // Append more bytes to the file on disk while stream stays open
    let mut f = std::fs::OpenOptions::new().append(true).open(&clip).unwrap();
    f.write_all(b"EXTRA_TAIL_BYTES_BEYOND_INITIAL_LEN").unwrap();
    f.flush().unwrap();

    // Reading across the original EOF must clamp cleanly to initial_len
    let mut buf = [0u8; 64];
    let offset = initial_len - 4;
    let n = stream.read_at(offset, &mut buf).unwrap();
    assert_eq!(n, 4, "read_at must clamp to ByteStream::len()");
    assert_eq!(&buf[..4], b"isom");
    assert_eq!(stream.read_at(initial_len, &mut buf).unwrap(), 0);

    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn reopening_same_path_and_retrying_updated_misnamed_file_recreates_fresh_player() {
    let tmp_dir = std::env::temp_dir().join(format!(
        "antd-vp-reopen-retry-test-{}",
        std::process::id()
    ));
    let _ = std::fs::create_dir_all(&tmp_dir);
    let clip = tmp_dir.join("updated_clip.mkv");
    // Start with unfinalized MP4 bytes disguised as .mkv
    let mut v1 = Vec::new();
    v1.extend_from_slice(b"\x00\x00\x00\x18ftypisom\x00\x00\x02\x00isommp41");
    v1.extend_from_slice(b"\x00\x00\x00\x00mdat");
    v1.extend_from_slice(&[0x11; 16]);
    std::fs::write(&clip, &v1).unwrap();

    let mut h = RuneTestHarness::new(
        (),
        |_, ui| {
            VideoPlayer::new("vp-reopen")
                .height(240.0)
                .show_file_open(true)
                .build(ui)
        },
        (760.0, 480.0),
    );

    // 1) Pick `updated_clip.mkv` via empty-open-btn
    h.host().push_files([clip.clone()]);
    click_key(h.runtime_mut(), "vp-reopen/empty-open-btn");
    for _ in 0..3 {
        h.step(0.016);
    }

    let st1 = h
        .store()
        .get::<VideoPlayerStoreState>("", &state_store_key("vp-reopen"))
        .expect("store state after first pick");
    assert_eq!(
        st1.local_override_source,
        Some(MediaSource::File(clip.clone())),
        "picker must store raw MediaSource::File so Retry re-sniffs/re-opens from disk"
    );
    let surface_id_1 = st1.player.as_ref().expect("player 1").surface().id();

    // 2) Update the file on disk and re-select the EXACT SAME path via open-file-btn
    let mut v2 = v1.clone();
    v2.extend_from_slice(&[0x22; 64]);
    std::fs::write(&clip, &v2).unwrap();

    h.host().push_files([clip.clone()]);
    click_key(h.runtime_mut(), "vp-reopen/open-file-btn");
    for _ in 0..3 {
        h.step(0.016);
    }

    let st2 = h
        .store()
        .get::<VideoPlayerStoreState>("", &state_store_key("vp-reopen"))
        .expect("store state after re-picking same path");
    let surface_id_2 = st2.player.as_ref().expect("player 2").surface().id();
    assert_ne!(
        surface_id_1, surface_id_2,
        "re-picking the same path must reset fingerprint and recreate a fresh Player"
    );

    // 3) Calling VideoPlayerController::load_source with the same path must also recreate Player
    let ctrl = super::VideoPlayerController::new(h.store(), "", "vp-reopen");
    let clip_for_ctrl = clip.clone();
    let ctrl_c = ctrl.clone();
    h.update_state(move |_, _| {
        ctrl_c.load_source(
            MediaSource::File(clip_for_ctrl.clone()),
            Some("updated_clip.mkv".into()),
        );
    });
    for _ in 0..3 {
        h.step(0.016);
    }
    let st3 = h
        .store()
        .get::<VideoPlayerStoreState>("", &state_store_key("vp-reopen"))
        .expect("store state after load_source same path");
    let surface_id_3 = st3.player.as_ref().expect("player 3").surface().id();
    assert_ne!(
        surface_id_2, surface_id_3,
        "load_source with the same path must reset fingerprint and recreate a fresh Player"
    );

    // 4) Retry button / ctrl.retry() must recreate Player from fresh disk state
    h.update_state(move |_, _| {
        ctrl.retry();
    });
    for _ in 0..3 {
        h.step(0.016);
    }
    let st4 = h
        .store()
        .get::<VideoPlayerStoreState>("", &state_store_key("vp-reopen"))
        .expect("store state after retry");
    let surface_id_4 = st4.player.as_ref().expect("player 4").surface().id();
    assert_ne!(
        surface_id_3, surface_id_4,
        "retry must recreate Player using fresh prepare_local_media_source"
    );

    let _ = std::fs::remove_dir_all(&tmp_dir);
}
