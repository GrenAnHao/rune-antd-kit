//! Desktop Suite Showcase E2E verification for `antd-gallery`.

#![forbid(unsafe_code)]

use std::path::PathBuf;

use antd_gallery::{
    build_app,
    catalog::ALL_COMPONENTS,
    desktop_docs::DESKTOP_SUITES,
    signal_docs::SIGNAL_SUITES,
    state::{GalleryState, TopNavMode},
};
use antd_rune::testing::{
    assertions::{assert_no_duplicate_keys, assert_no_sticky_mouse_focus},
    drivers::{click_key, key_center, right_click_key},
};
use rune::{Env, Key, KeyEvent, Mods};

/// Isolates process-global `rune::text::set_language` mutations and fresh-thread
/// `choose_script_fallbacks -> bump_global_font_epoch()` calls during zero-rebuild/pure-scroll tests.
static GLOBAL_TEXT_LANG_LOCK: std::sync::RwLock<()> = std::sync::RwLock::new(());

struct LangWriteGuard(#[allow(dead_code)] std::sync::RwLockWriteGuard<'static, ()>);

impl Drop for LangWriteGuard {
    fn drop(&mut self) {
        rune::text::set_language(Some("zh-CN"));
        antd_rune::desktop::sync_rune_caption_labels(&antd_rune::locale::AntLocale::zh_cn());
    }
}

fn lock_global_lang_write() -> LangWriteGuard {
    LangWriteGuard(GLOBAL_TEXT_LANG_LOCK.write().unwrap_or_else(|e| e.into_inner()))
}

fn lock_global_lang_read() -> std::sync::RwLockReadGuard<'static, ()> {
    GLOBAL_TEXT_LANG_LOCK.read().unwrap_or_else(|e| e.into_inner())
}

fn rect_of(rt: &rune::Runtime<GalleryState>, key: &str) -> [f32; 4] {
    rt.elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("expected live element `{key}`"))
        .rect
}

#[test]
fn tier1_catalog_stays_at_71_and_desktop_demos_collect_cleanly() {
    assert_eq!(ALL_COMPONENTS.len(), 71, "Tier-1 catalog count must remain strictly 71");
    assert_eq!(DESKTOP_SUITES.len(), 17, "Expected 17 extension component documentation routes");
    assert_eq!(SIGNAL_SUITES.len(), 8, "Expected 8 signal & DSP documentation routes");
    assert!(
        DESKTOP_SUITES.iter().all(|s| s.slug != "desktop-notification"),
        "desktop-notification must remain merged into notification rather than a duplicate route"
    );

    let all_demos = antd_gallery::collect_all_demos();
    for suite in DESKTOP_SUITES {
        let count = all_demos.iter().filter(|(slug, _, _)| slug == suite.slug).count();
        assert!(count >= 2, "expected >=2 demos collected for extension suite `{}`", suite.slug);
    }
    for suite in SIGNAL_SUITES {
        let count = all_demos.iter().filter(|(slug, _, _)| slug == suite.slug).count();
        let min_expected = if suite.slug == "signal-dsp-lab" { 1 } else { 2 };
        assert!(count >= min_expected, "expected >={min_expected} demos collected for signal suite `{}`", suite.slug);
    }
    for ntf_desk_id in ["ntf-desktop-modes", "ntf-desktop-overlay", "ntf-canvas-window"] {
        assert!(
            all_demos.iter().any(|(slug, id, _)| slug == "notification" && id == ntf_desk_id),
            "expected merged notification demo `{ntf_desk_id}` under slug `notification`"
        );
    }
}

#[test]
fn desktop_navigation_all_8_suites_locale_switch_and_responsive_bounds() {
    let _lang_guard = lock_global_lang_write();
    // Tall headless viewport so every item in the unified `gal-menu` (71 + Desktop Native category) is clickable.
    let mut rt = build_app().headless_runtime((1280.0, 5600.0), Env::new(false, 1.0));
    rt.frame(0.0);
    assert_eq!(rt.state.top_mode, TopNavMode::Components);
    assert!(rt.find("nav-link-desktop").is_none(), "top navbar must stay unified as `设计 | 组件`");
    assert!(rt.find("ov-cat-desktop").is_some(), "component overview must include the Extensions category");
    assert!(rt.find("ov-cat-signal").is_some(), "component overview must include the Signal & Plot category");
    assert!(
        rt.elements().into_iter().any(|e| !e.exiting && e.text.as_deref() == Some("扩展组件")),
        "sidebar and overview must display renamed group title `扩展组件`"
    );
    assert!(
        rt.elements().into_iter().any(|e| !e.exiting && e.text.as_deref() == Some("信号与绘图")),
        "sidebar and overview must display split group title `信号与绘图`"
    );
    for suite in DESKTOP_SUITES {
        assert!(
            rt.find(&format!("ov-card-{}", suite.slug)).is_some(),
            "overview must render preview card for `{}`",
            suite.slug
        );
    }
    for suite in SIGNAL_SUITES {
        assert!(
            rt.find(&format!("ov-card-{}", suite.slug)).is_some(),
            "overview must render preview card for `{}`",
            suite.slug
        );
    }

    // Click the unified sidebar's Desktop Workbench item (`gal-menu/item-desktop`).
    click_key(&mut rt, "gal-menu/item-desktop");
    for _ in 0..4 {
        rt.frame(0.016);
    }
    let dark_1280 = rect_of(&rt, "gal-dark-sw");
    assert!(dark_1280[0] + dark_1280[2] <= 1280.5, "gal-dark-sw overflow at 1280px: {dark_1280:?}");
    assert_eq!(rt.state.top_mode, TopNavMode::Components);
    assert_eq!(rt.state.active_doc, "desktop");
    assert!(rt.find("desktop-overview-page").is_some());
    assert!(rt.find("wb-desktop-frame").is_some());
    assert_no_duplicate_keys(&rt);
    assert_no_sticky_mouse_focus(&rt);

    // Visit every Desktop suite via unified `gal-menu` and verify zh-CN <-> en-US switching + clean render.
    for suite in DESKTOP_SUITES {
        click_key(&mut rt, &format!("gal-menu/item-{}", suite.slug));
        for _ in 0..3 {
            rt.frame(0.016);
        }
        assert_eq!(rt.state.top_mode, TopNavMode::Components);
        assert_eq!(rt.state.active_doc, suite.slug);
        assert!(rt.find(&format!("doc-page-{}", suite.slug)).is_some());
        assert_no_duplicate_keys(&rt);
        assert_no_sticky_mouse_focus(&rt);
    }

    // Visit every Signal & Plot suite via unified `gal-menu` and verify clean 0-FPS render.
    for suite in SIGNAL_SUITES {
        click_key(&mut rt, &format!("gal-menu/item-{}", suite.slug));
        for _ in 0..3 {
            rt.frame(0.016);
        }
        assert_eq!(rt.state.top_mode, TopNavMode::Components);
        assert_eq!(rt.state.active_doc, suite.slug);
        assert!(rt.find(&format!("doc-page-{}", suite.slug)).is_some());
        assert_no_duplicate_keys(&rt);
        assert_no_sticky_mouse_focus(&rt);
        assert!(rt.next_wake().is_none(), "signal suite `{}` must idle at 0 FPS by default", suite.slug);
    }

    // Explicitly verify locale toggle on ConfettiCannon page -> en-US updates copy cleanly.
    click_key(&mut rt, "gal-menu/item-desktop-confetti-cannon");
    for _ in 0..3 {
        rt.frame(0.016);
    }
    click_key(&mut rt, "gal-locale-btn");
    rt.frame(0.016);
    assert_eq!(rt.state.locale.lang_tag(), "en-US");
    assert!(
        rt.elements()
            .into_iter()
            .any(|e| !e.exiting && e.text.as_deref() == Some("Custom Canvas")),
        "expected English button copy on confetti cannon after switching to en-US"
    );

    // Responsive check at 480px: top navbar buttons stay inside 480.5px and Desktop items stay inside mobile drawer menu.
    rt.set_viewport((480.0, 900.0), 1.0);
    rt.frame(0.016);
    let dark_480 = rect_of(&rt, "gal-dark-sw");
    let loc_480 = rect_of(&rt, "gal-locale-btn");
    assert!(dark_480[0] + dark_480[2] <= 480.5, "gal-dark-sw overflow at 480px: {dark_480:?}");
    assert!(loc_480[0] + loc_480[2] <= 480.5, "gal-locale-btn overflow at 480px: {loc_480:?}");
    assert!(rt.find("nav-mobile-menu-btn").is_some());
    click_key(&mut rt, "nav-mobile-menu-btn");
    rt.frame(0.016);
    assert!(rt.find("gal-drawer-mode-seg/components").is_some());
    assert!(rt.find("gal-drawer-mode-seg/desktop").is_none());
    assert!(rt.find("gal-menu/item-desktop-window-chrome").is_some());
    assert_no_duplicate_keys(&rt);
}

#[test]
fn desktop_interactive_controls_work_inside_gallery() {
    let _lang_guard = lock_global_lang_read();
    let mut rt = build_app().headless_runtime((1280.0, 1280.0), Env::new(false, 1.0));
    rt.state.open_desktop("desktop-command-palette");
    rt.frame(0.0);

    // Open CommandPalette via trigger button, then close with Escape.
    click_key(&mut rt, "dcp-open-btn");
    for _ in 0..3 {
        rt.frame(0.016);
    }
    assert!(rt.state.desktop.palette_open);
    assert!(rt.find("dcp-palette-overlay-dialog").is_some());
    rt.key(KeyEvent::from(Key::Escape));
    for _ in 0..3 {
        rt.frame(0.016);
    }
    assert!(!rt.state.desktop.palette_open);

    // Open CommandPalette via Mod+K chord.
    let mod_flags = antd_rune::desktop::KeyChord::mod_key('k')
        .mods_for(antd_rune::desktop::PlatformTarget::current());
    rt.key(KeyEvent {
        key: Key::Command('k'),
        mods: mod_flags,
    });
    for _ in 0..3 {
        rt.frame(0.016);
    }
    assert!(rt.state.desktop.palette_open);
    rt.key(KeyEvent { key: Key::Escape, mods: Mods::NONE });
    rt.frame(0.016);

    // FileDropZone typed drop wiring (`GalleryState`) must handle valid + invalid drops without downcast panic.
    rt.state.open_desktop("desktop-file-picker");
    rt.invalidate();
    rt.frame(0.016);
    let dz_center = Some(key_center(&rt, "dfp-drop-zone"));
    rt.drop_files(vec![PathBuf::from("icons.svg"), PathBuf::from("tokens.json")], dz_center);
    rt.frame(0.016);
    assert_eq!(rt.state.desktop.dropped_files.len(), 2);
    assert!(rt.state.desktop.drop_error.is_none());

    rt.drop_files(vec![PathBuf::from("bad.exe")], dz_center);
    rt.frame(0.016);
    assert!(rt.state.desktop.drop_error.is_some());

    // VirtualDataGrid 100k mounts bounded O(viewport) rows & ContextMenu opens cleanly.
    rt.state.open_desktop("desktop-data-grid");
    rt.invalidate();
    rt.frame(0.016);
    let main_row_prefix = antd_rune::desktop::grid_row_key_prefix("ddg-main-grid");
    let row_count = rt
        .elements()
        .into_iter()
        .filter(|e| !e.exiting && e.key.as_deref().is_some_and(|k| k.starts_with(&main_row_prefix)))
        .count();
    assert!(row_count > 0 && row_count < 80, "100k grid must mount O(viewport) rows, got {row_count}");

    rt.state.open_desktop("desktop-context-menu");
    rt.invalidate();
    rt.frame(0.016);
    right_click_key(&mut rt, "dcm-surface-inner");
    rt.frame(0.016);
    assert!(rt.find("dcm-primary-menu/menu").is_some());
    rt.key(KeyEvent::from(Key::Escape));
    rt.frame(0.016);
    assert!(rt.find("dcm-primary-menu/menu").is_none());
    assert_no_duplicate_keys(&rt);
}

#[test]
fn gallery_open_page_and_locale_methods_route_cleanly() {
    let _lang_guard = lock_global_lang_write();
    let mut rt = build_app().headless_runtime((1280.0, 820.0), Env::new(false, 1.0));
    rt.state.set_locale_tag("en-US");
    rt.state.open_page("desktop-dock-workspace");
    rt.frame(0.0);
    assert_eq!(rt.state.top_mode, TopNavMode::Components);
    assert_eq!(rt.state.active_doc, "desktop-dock-workspace");
    assert_eq!(rt.state.locale.lang_tag(), "en-US");

    // Isolate mode works directly for desktop suites (`parity` Tier-2 runner path).
    rt.state.isolate_demo = Some("ddw-split-dock".into());
    rt.invalidate();
    rt.frame(0.016);
    assert!(rt.find("parity-root").is_some());
    assert!(rt.find("ddw-ws-shell").is_some());
    assert_no_duplicate_keys(&rt);
}

#[test]
fn floating_block_and_confetti_cannon_work_inside_gallery() {
    let _lang_guard = lock_global_lang_read();
    let mut rt = build_app().headless_runtime((1280.0, 960.0), Env::new(false, 1.0));
    rt.state.open_desktop("desktop-floating-block");
    rt.frame(0.0);

    // Click FloatingBlock preset button & wrapper area -> both increment/spawn and settle cleanly.
    click_key(&mut rt, "dfb-btn-diag");
    assert_eq!(rt.state.desktop.fb_like_count, 1);
    assert!(
        rt.elements()
            .into_iter()
            .any(|e| !e.exiting && e.key.as_deref().is_some_and(|k| k.starts_with("dfb-fb-diag/float-"))),
        "clicking dfb-btn-diag must spawn floating block overlay"
    );
    click_key(&mut rt, "dfb-area-card-trigger");
    assert!(
        rt.elements()
            .into_iter()
            .any(|e| !e.exiting && e.key.as_deref().is_some_and(|k| k.starts_with("dfb-area-card/float-"))),
        "clicking dfb-area-card-trigger must spawn area floating block overlay"
    );
    assert_no_duplicate_keys(&rt);
    assert_no_sticky_mouse_focus(&rt);

    // Advance past 1.5s so both floaters unmount cleanly back to 0 FPS idle.
    for _ in 0..105 {
        rt.frame(1.0 / 60.0);
    }
    assert!(
        !rt.elements()
            .into_iter()
            .any(|e| !e.exiting && e.key.as_deref().is_some_and(|k| k.contains("/float-"))),
        "expired floating blocks must unmount"
    );
    assert!(rt.next_wake().is_none(), "floating block page must return to 0 FPS idle");

    // Navigate to ConfettiCannon page and exercise scoped + global + continuous emitter + clear.
    rt.state.open_desktop("desktop-confetti-cannon");
    rt.invalidate();
    rt.frame(0.0);

    let scroll_into_view = |rt: &mut rune::Runtime<GalleryState>, key: &str| {
        let vp = rect_of(rt, "gal-scroll");
        for _ in 0..12 {
            let r = rect_of(rt, key);
            if r[1] >= vp[1] + 20.0 && r[1] + r[3] <= vp[1] + vp[3] - 20.0 {
                return;
            }
            let delta = if r[1] + r[3] > vp[1] + vp[3] - 20.0 { -240.0 } else { 240.0 };
            rt.wheel(vp[0] + vp[2] * 0.4, vp[1] + vp[3] * 0.5, delta);
            for _ in 0..4 {
                rt.frame(0.016);
            }
        }
    };

    scroll_into_view(&mut rt, "dcc-btn-custom");
    click_key(&mut rt, "dcc-btn-custom");
    assert!(rt.find("dcc-custom-container/canvas").is_some());
    assert!(rt.find("antd-confetti-global/canvas").is_none());

    scroll_into_view(&mut rt, "dcc-btn-fireworks");
    click_key(&mut rt, "dcc-btn-fireworks");
    rt.frame(0.05);
    assert!(rt.find("antd-confetti-global/canvas").is_some());
    assert_no_duplicate_keys(&rt);
    assert_no_sticky_mouse_focus(&rt);

    // Clicking Stop & Clear immediately drops active particles and returns to 0 FPS idle once button Wave finishes.
    scroll_into_view(&mut rt, "dcc-btn-clear");
    click_key(&mut rt, "dcc-btn-clear");
    assert!(!antd_rune::desktop::ConfettiCannon::has_active_effects(&rt.state.store));
    assert!(rt.find("antd-confetti-global/canvas").is_none());
    assert!(rt.find("dcc-custom-container/canvas").is_none());
    for _ in 0..45 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.next_wake().is_none(), "cleared confetti must return to 0 FPS idle");
}

#[test]
fn data_grid_page_scroll_avoids_per_frame_rebuilds_and_settles_to_zero_fps_idle() {
    let _lang_guard = lock_global_lang_write();
    const ALL_DEMO_SCOPES: [&str; 9] = [
        "doc/desktop-data-grid/demo/ddg-virtual-100k",
        "doc/desktop-data-grid/demo/ddg-finance-live",
        "doc/desktop-data-grid/demo/ddg-hr-org",
        "doc/desktop-data-grid/demo/ddg-inventory",
        "doc/desktop-data-grid/demo/ddg-range-edit",
        "doc/desktop-data-grid/demo/ddg-group-summary",
        "doc/desktop-data-grid/demo/ddg-pagination",
        "doc/desktop-data-grid/demo/ddg-tree-detail",
        "doc/desktop-data-grid/demo/ddg-interactive-cells",
    ];

    for scale in [1.0_f32, 1.5_f32] {
        let mut rt = build_app().headless_runtime((1440.0, 900.0), Env::new(false, scale));
        rt.check_live_only(false);
        rt.state.open_desktop("desktop-data-grid");
        for _ in 0..5 {
            rt.frame(1.0 / 60.0);
        }
        assert!(rt.find("ddg-count-seg/thumb").is_some(), "Segmented thumb must mount after initial layout");
        assert!(rt.next_wake().is_none(), "desktop-data-grid must rest at 0 FPS idle before scroll (scale={scale})");
        assert!(
            rt.has_non_identity_spatial_nodes(),
            "desktop-data-grid must keep non-identity SpatialNodes active before scroll (scale={scale})"
        );

        let vp = rect_of(&rt, "gal-scroll");
        // Place wheel pointer near the left padding of `gal-scroll` so wheel events scroll the outer doc page
        // rather than being captured by the inner `ddg-main-grid-viewport`.
        let (wx, wy) = (vp[0] + 12.0, vp[1] + 40.0);
        let revs_before: Vec<u64> = ALL_DEMO_SCOPES
            .iter()
            .map(|sc| rt.state.store.scope_revision(sc))
            .collect();

        // 1. Small multi-frame outer page scroll staying within the top section must cause ZERO view rebuilds.
        let rebuilds_before_small = rt.stats.rebuilds;
        for _ in 0..6 {
            rt.wheel(wx, wy, -18.0);
            rt.frame(1.0 / 60.0);
        }
        assert_eq!(
            rt.stats.rebuilds,
            rebuilds_before_small,
            "outer page scroll within a section must cause 0 view rebuilds (scale={scale})"
        );
        assert!(
            rt.has_non_identity_spatial_nodes(),
            "outer page scroll within a section must keep SpatialNodes active (scale={scale})"
        );

        // 2. Full top-to-bottom outer page scroll across all sections causes ZERO view rebuilds,
        //    never busts any memoized grid scope revision, keeps SpatialNodes alive, and advances
        //    live Anchor scroll-spy past `when-to-use`.
        let rebuilds_before_full = rt.stats.rebuilds;
        for _ in 0..24 {
            rt.wheel(wx, wy, -60.0);
            rt.frame(1.0 / 60.0);
        }
        let full_scroll_rebuilds = rt.stats.rebuilds - rebuilds_before_full;
        assert_eq!(
            full_scroll_rebuilds, 0,
            "24 outer scroll frames must cause 0 view rebuilds with live Anchor scroll-spy, got {full_scroll_rebuilds} (scale={scale})"
        );
        let anchor_cx = antd_rune::UiCtx::new(
            rt.state.theme(),
            rt.state.locale.clone(),
            rt.state.store.clone(),
            std::rc::Rc::clone(&rt.state.host),
        )
        .with_scope("doc/desktop-data-grid");
        let active_after =
            antd_rune::navigation::Anchor::active_key(&anchor_cx, "doc-anchor-desktop-data-grid");
        assert!(
            active_after
                .as_deref()
                .is_some_and(|k| k != "when-to-use" && !k.is_empty()),
            "live Anchor scroll-spy must advance past when-to-use after scrolling down, got {active_after:?} (scale={scale})"
        );
        for (sc, prev_rev) in ALL_DEMO_SCOPES.iter().zip(revs_before.iter()) {
            assert_eq!(
                rt.state.store.scope_revision(sc),
                *prev_rev,
                "outer page scroll must not bust memoized scope_revision for `{sc}` (scale={scale})"
            );
        }
        assert!(
            rt.has_non_identity_spatial_nodes(),
            "outer page scroll across Anchor sections must keep SpatialNodes active (scale={scale})"
        );
        for _ in 0..30 {
            rt.frame(1.0 / 60.0);
        }
        assert_no_duplicate_keys(&rt);
        assert_no_sticky_mouse_focus(&rt);
        assert!(rt.next_wake().is_none(), "desktop-data-grid must return to 0 FPS idle after scrolling (scale={scale})");
    }
}

#[test]
fn data_grid_finance_live_feed_updates_smoothly_and_returns_to_zero_fps_idle() {
    let _lang_guard = lock_global_lang_read();
    let mut rt = build_app().headless_runtime((1280.0, 820.0), Env::new(true, 1.0));
    rt.state.open_desktop("desktop-data-grid");
    rt.state.isolate_demo = Some("ddg-finance-live".into());
    for _ in 0..5 {
        rt.frame(1.0 / 60.0);
    }

    assert_eq!(rt.state.desktop.finance.rows.len(), 134, "expected 134 portfolio instruments");
    let mut unique_ids = std::collections::HashSet::new();
    for row in rt.state.desktop.finance.rows.iter() {
        assert!(unique_ids.insert(row.id.as_str()), "duplicate ticker id `{}`", row.id);
    }
    assert!(!rt.state.desktop.finance.running, "finance feed must start paused");
    assert!(rt.next_wake().is_none(), "finance grid must rest at 0 FPS idle before starting");
    assert_no_duplicate_keys(&rt);

    // Single deterministic tick burst mutates rows, shifts sparklines, and settles back to 0 FPS idle.
    let before_timelines: Vec<[f32; 24]> = rt
        .state
        .desktop
        .finance
        .rows
        .iter()
        .map(|r| r.timeline)
        .collect();
    click_key(&mut rt, "ddg-fin-tick-btn");
    for _ in 0..3 {
        rt.frame(1.0 / 60.0);
    }
    assert_eq!(rt.state.desktop.finance.tick_count, 1);
    assert!(rt.state.desktop.finance.total_updates > 0);
    assert!(rt.state.desktop.finance.version > 0);
    let shifted_rows = rt
        .state
        .desktop
        .finance
        .rows
        .iter()
        .zip(before_timelines.iter())
        .filter(|(r, prev)| r.flash_nonce > 0 && &r.timeline != *prev)
        .count();
    assert!(shifted_rows > 0, "step tick must update flash_nonce and timeline sparklines");
    for _ in 0..75 {
        rt.frame(1.0 / 60.0);
    }
    assert!(
        rt.next_wake().is_none(),
        "flash pill Sequence must finish and return cleanly to 0 FPS idle"
    );

    // Start live feed -> schedules cooperative wakes and advances multiple ticks over ~0.55s.
    let ticks_before_live = rt.state.desktop.finance.tick_count;
    let updates_before_live = rt.state.desktop.finance.total_updates;
    click_key(&mut rt, "ddg-fin-toggle-btn");
    rt.frame(1.0 / 60.0);
    assert!(rt.state.desktop.finance.running);
    assert!(rt.next_wake().is_some(), "running live feed must schedule poll wakeup");
    for _ in 0..34 {
        rt.frame(1.0 / 60.0);
    }
    assert!(
        rt.state.desktop.finance.tick_count >= ticks_before_live + 3,
        "expected >=3 ticks during ~0.55s at 150ms, got {}",
        rt.state.desktop.finance.tick_count - ticks_before_live
    );
    assert!(rt.state.desktop.finance.total_updates > updates_before_live);

    // Switch to 60ms interval -> faster tick cadence.
    let ticks_before_fast = rt.state.desktop.finance.tick_count;
    click_key(&mut rt, "ddg-fin-rate-seg/60");
    for _ in 0..24 {
        rt.frame(1.0 / 60.0);
    }
    assert_eq!(rt.state.desktop.finance.interval_ms, 60);
    assert!(
        rt.state.desktop.finance.tick_count >= ticks_before_fast + 4,
        "expected faster tick cadence at 60ms, got {}",
        rt.state.desktop.finance.tick_count - ticks_before_fast
    );

    // Pause -> settles cleanly to 0 FPS idle after active flash fades finish.
    click_key(&mut rt, "ddg-fin-toggle-btn");
    assert!(!rt.state.desktop.finance.running);
    for _ in 0..75 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.next_wake().is_none(), "paused finance feed must return to 0 FPS idle");

    // Auto-pause when navigating away from desktop-data-grid.
    click_key(&mut rt, "ddg-fin-toggle-btn");
    rt.frame(1.0 / 60.0);
    assert!(rt.state.desktop.finance.running);
    rt.state.isolate_demo = None;
    rt.state.open_doc("button");
    for _ in 0..10 {
        rt.frame(1.0 / 60.0);
    }
    assert!(!rt.state.desktop.finance.running, "leaving desktop-data-grid must pause live feed");
    assert!(rt.next_wake().is_none(), "leaving finance page must stop live wakeups");
    assert_no_duplicate_keys(&rt);
    assert_no_sticky_mouse_focus(&rt);
}

#[test]
fn data_grid_finance_quantity_edit_and_instrument_grouping() {
    let _lang_guard = lock_global_lang_write();
    let mut rt = build_app().headless_runtime((1280.0, 820.0), Env::new(true, 1.0));
    rt.state.open_desktop("desktop-data-grid");
    rt.state.isolate_demo = Some("ddg-finance-live".into());
    for _ in 0..5 {
        rt.frame(1.0 / 60.0);
    }

    let tb10y_before = rt.state.desktop.finance.rows[0].clone();
    assert_eq!(tb10y_before.id, "TB10Y");
    assert!((tb10y_before.quantity - 1000.0).abs() < 1e-6);

    // Click TB10Y Quantity cell, type 2000 directly to open inline Number editor, and press Enter.
    click_key(&mut rt, "ddg-finance-grid-c-TB10Y-quantity");
    rt.frame(1.0 / 60.0);
    for ch in ["2", "0", "0", "0"] {
        rt.key(KeyEvent { key: Key::Text(ch.into()), mods: Mods::NONE });
        rt.frame(1.0 / 60.0);
    }
    rt.key(KeyEvent { key: Key::Enter, mods: Mods::NONE });
    for _ in 0..4 {
        rt.frame(1.0 / 60.0);
    }

    let tb10y_after = &rt.state.desktop.finance.rows[0];
    assert!(
        (tb10y_after.quantity - 2000.0).abs() < 1e-6,
        "expected TB10Y quantity to update to 2000, got {}",
        tb10y_after.quantity
    );
    assert!(
        (tb10y_after.total_value - tb10y_before.total_value * 2.0).abs() < 0.05,
        "expected total_value to double after quantity edit"
    );
    assert!(
        (tb10y_after.pnl - tb10y_before.pnl * 2.0).abs() < 0.05,
        "expected pnl to double after quantity edit"
    );
    assert!(rt.state.desktop.finance.version > 0);

    // Dynamically group by Instrument via the top row-group panel chip, then fire a live tick.
    click_key(&mut rt, "ddg-finance-grid-rg-add-instrument");
    for _ in 0..4 {
        rt.frame(1.0 / 60.0);
    }
    assert!(
        rt.find("ddg-finance-grid-rg-chip-instrument").is_some(),
        "Instrument chip should appear in row-group panel after clicking + Instrument"
    );
    let grp_rect = rect_of(&rt, &antd_rune::desktop::grid_row_element_key("ddg-finance-grid", "grp:Bond"));
    let header_rect = rect_of(&rt, "ddg-finance-grid-header-stack");
    let vp_rect = rect_of(&rt, "ddg-finance-grid-viewport");
    assert!(
        grp_rect[1] >= header_rect[1] + header_rect[3] - 1.0
            && grp_rect[1] < vp_rect[1] + vp_rect[3],
        "expected Bond group header row visible below sticky header: grp={grp_rect:?}, header={header_rect:?}, vp={vp_rect:?}"
    );
    let version_before = rt.state.desktop.finance.version;
    click_key(&mut rt, "ddg-fin-tick-btn");
    for _ in 0..4 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.state.desktop.finance.version > version_before);
    assert_no_duplicate_keys(&rt);
    assert_no_sticky_mouse_focus(&rt);

    // Switch locale cleanly between en-US and zh-CN.
    rt.state.set_locale_tag("en-US");
    for _ in 0..3 {
        rt.frame(1.0 / 60.0);
    }
    assert_no_duplicate_keys(&rt);
    rt.state.set_locale_tag("zh-CN");
    for _ in 0..3 {
        rt.frame(1.0 / 60.0);
    }
    assert_no_duplicate_keys(&rt);
}

#[test]
fn data_grid_full_page_finance_ticks_preserve_memoized_sibling_grids_and_stay_fast() {
    let _lang_guard = lock_global_lang_read();
    let mut rt = build_app().headless_runtime((1920.0, 1600.0), Env::new(false, 1.0));
    rt.state.open_desktop("desktop-data-grid");
    for _ in 0..5 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.find("ddg-main-grid-frame").is_some());
    assert!(rt.find("ddg-finance-grid-frame").is_some());
    assert!(rt.find("ddg-hr-org-grid-frame").is_some());
    assert!(rt.find("ddg-inv-grid-frame").is_some());
    assert!(rt.find("ddg-group-grid-frame").is_some());
    assert!(rt.next_wake().is_none(), "full desktop-data-grid must rest at 0 FPS idle");
    let main_rev_before = rt
        .state
        .store
        .scope_revision("doc/desktop-data-grid/demo/ddg-virtual-100k");
    let hr_rev_before = rt
        .state
        .store
        .scope_revision("doc/desktop-data-grid/demo/ddg-hr-org");
    let inv_rev_before = rt
        .state
        .store
        .scope_revision("doc/desktop-data-grid/demo/ddg-inventory");
    let group_rev_before = rt
        .state
        .store
        .scope_revision("doc/desktop-data-grid/demo/ddg-group-summary");

    // Start 60ms / 35-row live ticks with continuous FPS meter enabled and advance across 12+ ticks.
    click_key(&mut rt, "gal-fps-pill");
    click_key(&mut rt, "ddg-fin-rate-seg/60");
    click_key(&mut rt, "ddg-fin-batch-seg/35");
    click_key(&mut rt, "ddg-fin-toggle-btn");
    for _ in 0..4 {
        rt.frame(1.0 / 60.0);
    }
    let rebuilds_after_start = rt.stats.rebuilds;
    for _ in 0..60 {
        rt.frame(1.0 / 60.0);
    }
    assert!(
        rt.state.desktop.finance.tick_count >= 12,
        "expected >=12 live ticks in 1.0s at 60ms, got {}",
        rt.state.desktop.finance.tick_count
    );
    assert_eq!(
        rt.stats.rebuilds - rebuilds_after_start,
        0,
        "max-stress 60ms/35-row finance ticks + continuous FPS meter must cause 0 root view() rebuilds"
    );
    assert_eq!(
        rt.state
            .store
            .scope_revision("doc/desktop-data-grid/demo/ddg-virtual-100k"),
        main_rev_before,
        "memoized ddg-virtual-100k must not self-invalidate during finance ticks"
    );
    assert_eq!(
        rt.state
            .store
            .scope_revision("doc/desktop-data-grid/demo/ddg-hr-org"),
        hr_rev_before,
        "memoized ddg-hr-org must not self-invalidate during finance ticks"
    );
    assert_eq!(
        rt.state
            .store
            .scope_revision("doc/desktop-data-grid/demo/ddg-inventory"),
        inv_rev_before,
        "memoized ddg-inventory must not self-invalidate during finance ticks"
    );
    assert_eq!(
        rt.state
            .store
            .scope_revision("doc/desktop-data-grid/demo/ddg-group-summary"),
        group_rev_before,
        "memoized ddg-group-summary must not self-invalidate during finance ticks"
    );

    // Disable continuous FPS meter, pause, and let flash animations settle back to 0 FPS idle.
    click_key(&mut rt, "gal-fps-pill");
    click_key(&mut rt, "ddg-fin-toggle-btn");
    for _ in 0..75 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.next_wake().is_none(), "full page must return to 0 FPS idle after pausing");

    // Sibling memoized grids must retain their WidgetStore state (not GC'd during memo hits).
    assert!(
        rt.state
            .store
            .contains::<antd_rune::desktop::data_grid::GridStoreState>(
                "doc/desktop-data-grid/demo/ddg-virtual-100k",
                "ddg-main-grid"
            ),
        "memoized ddg-main-grid store entry must stay alive across finance ticks"
    );
    assert!(
        rt.state
            .store
            .contains::<antd_rune::desktop::data_grid::GridStoreState>(
                "doc/desktop-data-grid/demo/ddg-group-summary",
                "ddg-group-grid"
            ),
        "memoized ddg-group-grid store entry must stay alive across finance ticks"
    );

    // Scroll `gal-scroll` so the memoized `ddg-group-grid` row-group panel enters the viewport,
    // then click `+ Tier` to verify interactive sibling controls remain live and bump revision.
    let gal_rect = rect_of(&rt, "gal-scroll");
    let wx = gal_rect[0] + 12.0;
    let wy = gal_rect[1] + 40.0;
    for _ in 0..80 {
        let btn_rect = rect_of(&rt, "ddg-group-grid-rg-add-tier");
        if btn_rect[1] >= gal_rect[1] + 20.0
            && btn_rect[1] + btn_rect[3] <= gal_rect[1] + gal_rect[3] - 20.0
        {
            break;
        }
        rt.wheel(wx, wy, -120.0);
        rt.frame(1.0 / 60.0);
    }
    let btn_rect = rect_of(&rt, "ddg-group-grid-rg-add-tier");
    assert!(
        btn_rect[1] >= gal_rect[1] && btn_rect[1] + btn_rect[3] <= gal_rect[1] + gal_rect[3],
        "expected ddg-group-grid-rg-add-tier scrolled into viewport: btn={btn_rect:?}, gal={gal_rect:?}"
    );
    click_key(&mut rt, "ddg-group-grid-rg-add-tier");
    for _ in 0..4 {
        rt.frame(1.0 / 60.0);
    }
    assert!(
        rt.find("ddg-group-grid-rg-chip-tier").is_some(),
        "clicking + Tier inside memoized ddg-group-grid must add chip immediately"
    );
    assert_ne!(
        rt.state
            .store
            .scope_revision("doc/desktop-data-grid/demo/ddg-group-summary"),
        group_rev_before,
        "interactive mutation inside ddg-group-grid must bump its scope revision"
    );
    assert_no_duplicate_keys(&rt);
    assert_no_sticky_mouse_focus(&rt);
}


#[test]
fn desktop_data_grid_outer_scroll_hits_spatial_pure_scroll_at_1x_and_1_5x() {
    let _lang_guard = lock_global_lang_write();
    for scale in [1.0_f32, 1.5_f32] {
        let mut rt = build_app().headless_runtime((1440.0, 900.0), Env::new(false, scale));
        rt.check_live_only(false);
        rt.state.open_desktop("desktop-data-grid");
        for _ in 0..5 {
            rt.frame(1.0 / 60.0);
        }
        rt.pointer_move(292.0, 240.0);
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);

        let commits0 = rt.core().commit.commits;
        let mut hits = 0usize;
        for _ in 0..24 {
            let bg0 = rt.core().tree.build_gen;
            rt.wheel(292.0, 240.0, -30.0);
            rt.frame(1.0 / 60.0);
            if rt.core().tree.build_gen == bg0 {
                hits += 1;
            }
        }
        assert_eq!(
            rt.core().commit.commits,
            commits0,
            "outer scroll at scale={scale} must produce 0 commits"
        );
        assert!(
            !rt.core().paint.spatial.live_rects.is_empty(),
            "gal-scroll/v-scrollbar-thumb must promote to SpatialKind::LiveRect at scale={scale}"
        );
        assert!(
            hits >= 10,
            "expected >=10/24 spatial pure-scroll hits at scale={scale}, got {hits}"
        );
    }
}

#[test]
fn desktop_data_grid_finance_max_stress_zero_rebuilds_quiet_skips_and_idle() {
    let _lang_guard = lock_global_lang_write();
    // Part A: isolated demo with visible rows and active flash pills hits quiet-loop skips.
    {
        let mut rt = build_app().headless_runtime((1440.0, 900.0), Env::new(false, 1.5));
        rt.check_live_only(false);
        rt.state.isolate_demo = Some("ddg-finance-live".into());
        rt.state.open_desktop("desktop-data-grid");
        for _ in 0..5 {
            rt.frame(1.0 / 60.0);
        }
        click_key(&mut rt, "ddg-fin-rate-seg/60");
        click_key(&mut rt, "ddg-fin-batch-seg/35");
        click_key(&mut rt, "ddg-fin-toggle-btn");
        for _ in 0..55 {
            rt.frame(1.0 / 60.0);
        }
        let rebuilds0 = rt.stats.rebuilds;
        let commits0 = rt.core().commit.commits;
        let mut quiet_skips = 0usize;
        for _ in 0..12 {
            let bg0 = rt.core().tree.build_gen;
            rt.frame(1.0 / 60.0);
            if rt.core().tree.build_gen == bg0 {
                quiet_skips += 1;
            }
        }
        assert_eq!(rt.stats.rebuilds, rebuilds0, "isolated live ticks must cause 0 view rebuilds");
        assert_eq!(rt.core().commit.commits, commits0, "isolated live ticks must cause 0 commits");
        assert!(
            quiet_skips >= 4,
            "expected >=4/12 quiet-loop skips with active flash pills, got {quiet_skips}"
        );
        click_key(&mut rt, "ddg-fin-toggle-btn");
        for _ in 0..90 {
            rt.frame(1.0 / 60.0);
        }
        assert!(rt.next_wake().is_none(), "paused isolated finance demo must return to 0-FPS idle");
    }

    // Part B: full page + navbar FPS meter ON + zero toggle layout shift + 0-FPS idle on pause.
    {
        let mut rt = build_app().headless_runtime((1440.0, 900.0), Env::new(false, 1.5));
        rt.check_live_only(false);
        rt.state.open_desktop("desktop-data-grid");
        for _ in 0..5 {
            rt.frame(1.0 / 60.0);
        }
        let gal = rect_of(&rt, "gal-scroll");
        for _ in 0..30 {
            let b = rect_of(&rt, "ddg-fin-toggle-btn");
            if b[1] >= gal[1] + 20.0 && b[1] + b[3] <= gal[1] + gal[3] - 20.0 {
                break;
            }
            rt.wheel(gal[0] + 12.0, gal[1] + 40.0, -120.0);
            rt.frame(1.0 / 60.0);
        }
        click_key(&mut rt, "gal-fps-pill");
        click_key(&mut rt, "ddg-fin-rate-seg/60");
        click_key(&mut rt, "ddg-fin-batch-seg/35");
        let btn_w_before = rect_of(&rt, "ddg-fin-toggle-btn")[2];
        let tag_w_before = rect_of(&rt, "ddg-fin-status-tag")[2];
        click_key(&mut rt, "ddg-fin-toggle-btn");
        for _ in 0..5 {
            rt.frame(1.0 / 60.0);
        }
        let btn_w_after = rect_of(&rt, "ddg-fin-toggle-btn")[2];
        let tag_w_after = rect_of(&rt, "ddg-fin-status-tag")[2];
        assert!(
            (btn_w_after - btn_w_before).abs() < 0.5,
            "toggle button width shifted: {btn_w_before} -> {btn_w_after}"
        );
        assert!(
            (tag_w_after - tag_w_before).abs() < 0.5,
            "status tag width shifted: {tag_w_before} -> {tag_w_after}"
        );
        let rebuilds0 = rt.stats.rebuilds;
        for _ in 0..60 {
            rt.frame(1.0 / 60.0);
        }
        assert_eq!(
            rt.stats.rebuilds, rebuilds0,
            "full-page max-stress ticks with FPS meter ON must cause 0 view rebuilds"
        );
        click_key(&mut rt, "ddg-fin-toggle-btn");
        click_key(&mut rt, "gal-fps-pill");
        for _ in 0..90 {
            rt.frame(1.0 / 60.0);
        }
        assert!(rt.next_wake().is_none(), "paused full page with FPS meter off must return to 0-FPS idle");
    }
}

#[test]
fn data_grid_hr_org_tree_filter_edit_contact_and_idle() {
    let _lang_guard = lock_global_lang_read();
    let mut rt = build_app().headless_runtime((1440.0, 960.0), Env::new(false, 1.0));
    rt.state.isolate_demo = Some("ddg-hr-org".into());
    rt.state.open_desktop("desktop-data-grid");
    for _ in 0..6 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.find("ddg-hr-org-grid-frame").is_some());
    assert!(rt.next_wake().is_none(), "HR org demo must rest at 0 FPS idle");
    assert!(rt.find(&antd_rune::desktop::grid_row_element_key("ddg-hr-org-grid", "EMP-001")).is_some(), "CEO row must be visible");
    assert!(rt.find(&antd_rune::desktop::grid_row_element_key("ddg-hr-org-grid", "EMP-006")).is_some(), "Level-2 manager EMP-006 must be visible");
    assert!(rt.find(&antd_rune::desktop::grid_row_element_key("ddg-hr-org-grid", "EMP-014")).is_none(), "Level-3 IC EMP-014 must start collapsed");

    // Expand Level-2 manager EMP-006 and verify Level-3 IC appears, then collapse back.
    click_key(&mut rt, "ddg-hr-org-grid-tree-tog-EMP-006");
    for _ in 0..4 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.find(&antd_rune::desktop::grid_row_element_key("ddg-hr-org-grid", "EMP-014")).is_some(), "EMP-014 must appear after expanding EMP-006");
    click_key(&mut rt, "ddg-hr-org-grid-tree-tog-EMP-006");
    for _ in 0..4 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.find(&antd_rune::desktop::grid_row_element_key("ddg-hr-org-grid", "EMP-014")).is_none(), "EMP-014 must collapse after toggling EMP-006 again");

    // Department filter preserves reporting ancestor chain (CEO EMP-001) and filters out Legal VP EMP-005.
    click_key(&mut rt, "ddg-hr-dept-seg/Engineering");
    for _ in 0..5 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.find(&antd_rune::desktop::grid_row_element_key("ddg-hr-org-grid", "EMP-001")).is_some(), "CEO ancestor must stay visible with IncludeAncestors");
    assert!(rt.find(&antd_rune::desktop::grid_row_element_key("ddg-hr-org-grid", "EMP-002")).is_some(), "Engineering VP must remain visible");
    assert!(rt.find(&antd_rune::desktop::grid_row_element_key("ddg-hr-org-grid", "EMP-005")).is_none(), "Legal VP must be filtered out under Engineering");
    click_key(&mut rt, "ddg-hr-dept-seg/all");
    for _ in 0..4 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.find(&antd_rune::desktop::grid_row_element_key("ddg-hr-org-grid", "EMP-005")).is_some(), "Legal VP must return when filter resets to All");

    // Contact action updates last_contact feedback cleanly.
    click_key(&mut rt, "ddg-hr-mail-EMP-001");
    for _ in 0..220 {
        rt.frame(1.0 / 60.0);
    }
    assert!(
        rt.state.desktop.hr.last_contact.contains("Eleanor Vance"),
        "mail action must record Eleanor Vance contact, got {:?}",
        rt.state.desktop.hr.last_contact
    );

    // Inline state edit + reset button restore defaults cleanly.
    assert!(rt.state.desktop.hr.apply_cell_edit(0, "salary", "32000"));
    assert!((rt.state.desktop.hr.rows[0].monthly_salary - 32_000.0).abs() < 1e-3);
    click_key(&mut rt, "ddg-hr-reset-btn");
    for _ in 0..4 {
        rt.frame(1.0 / 60.0);
    }
    assert!((rt.state.desktop.hr.rows[0].monthly_salary - 28_500.0).abs() < 1e-3);
    assert!(rt.state.desktop.hr.last_contact.is_empty());

    // Locale and theme switches must stay key-clean and return to 0 FPS idle.
    rt.state.locale = antd_rune::locale::AntLocale::en_us();
    rt.state.dark = true;
    for _ in 0..4 {
        rt.frame(1.0 / 60.0);
    }
    assert_no_duplicate_keys(&rt);
    assert_no_sticky_mouse_focus(&rt);
    rt.state.locale = antd_rune::locale::AntLocale::zh_cn();
    rt.state.dark = false;
    for _ in 0..4 {
        rt.frame(1.0 / 60.0);
    }
    assert_no_duplicate_keys(&rt);
    assert_no_sticky_mouse_focus(&rt);
    assert!(rt.next_wake().is_none(), "HR org demo must return to 0 FPS idle");
}

#[test]
fn data_grid_inventory_tabs_actions_master_detail_and_idle() {
    let _lang_guard = lock_global_lang_read();
    let mut rt = build_app().headless_runtime((1440.0, 960.0), Env::new(false, 1.0));
    rt.state.isolate_demo = Some("ddg-inventory".into());
    rt.state.open_desktop("desktop-data-grid");
    for _ in 0..6 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.find("ddg-inv-grid-frame").is_some());
    assert!(rt.next_wake().is_none(), "Inventory demo must rest at 0 FPS idle");
    assert_eq!(rt.state.desktop.inventory.rows.len(), 16);

    let first_sku = rt.state.desktop.inventory.rows[0].sku.clone();
    let first_variants = rt.state.desktop.inventory.rows[0].variants.len();
    let first_stock0 = rt.state.desktop.inventory.rows[0].stock;
    let oos_sku = rt
        .state
        .desktop
        .inventory
        .rows
        .iter()
        .find(|r| r.status == antd_gallery::desktop_docs::data_grid_inventory::InventoryStatus::OutOfStock)
        .expect("inventory demo must seed OutOfStock rows")
        .sku
        .clone();
    let last_sku = rt.state.desktop.inventory.rows.last().unwrap().sku.clone();

    // Status tab filtering isolates Out of Stock products.
    click_key(&mut rt, "ddg-inv-status-seg/out_of_stock");
    for _ in 0..5 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.find(&antd_rune::desktop::grid_row_element_key("ddg-inv-grid", &oos_sku)).is_some());
    assert!(rt.find(&antd_rune::desktop::grid_row_element_key("ddg-inv-grid", &first_sku)).is_none());
    click_key(&mut rt, "ddg-inv-status-seg/all");
    for _ in 0..4 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.find(&antd_rune::desktop::grid_row_element_key("ddg-inv-grid", &first_sku)).is_some());

    // Expand Master-Detail on first product row and verify nested variant VirtualDataGrid mounts.
    click_key(&mut rt, &format!("ddg-inv-grid-det-tog-{first_sku}"));
    for _ in 0..5 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.find(&format!("ddg-inv-det-panel-{first_sku}")).is_some());
    assert!(rt.find(&format!("ddg-inv-det-grid-{first_sku}-frame")).is_some());
    let ver_before = rt.state.desktop.inventory.version;
    click_key(&mut rt, &format!("ddg-inv-det-boost-{first_sku}"));
    for _ in 0..5 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.state.desktop.inventory.version > ver_before);
    assert_eq!(
        rt.state.desktop.inventory.rows[0].stock,
        first_stock0 + (first_variants as u32) * 10
    );

    // One-click Restock flips Out of Stock product to In Stock and clears incoming.
    click_key(&mut rt, &format!("ddg-inv-restock-{oos_sku}"));
    for _ in 0..5 {
        rt.frame(1.0 / 60.0);
    }
    let oos_after = rt.state.desktop.inventory.rows.iter().find(|r| r.sku == oos_sku).unwrap();
    assert_eq!(oos_after.status, antd_gallery::desktop_docs::data_grid_inventory::InventoryStatus::InStock);
    assert_eq!(oos_after.incoming, 0);
    assert!(oos_after.stock > 0);

    // Pause / Resume toggle on first product.
    click_key(&mut rt, &format!("ddg-inv-toggle-{first_sku}"));
    for _ in 0..4 {
        rt.frame(1.0 / 60.0);
    }
    assert_eq!(
        rt.state.desktop.inventory.rows[0].status,
        antd_gallery::desktop_docs::data_grid_inventory::InventoryStatus::Paused
    );
    click_key(&mut rt, &format!("ddg-inv-toggle-{first_sku}"));
    for _ in 0..4 {
        rt.frame(1.0 / 60.0);
    }
    assert_eq!(
        rt.state.desktop.inventory.rows[0].status,
        antd_gallery::desktop_docs::data_grid_inventory::InventoryStatus::InStock
    );

    // Delete removes row (scroll down if needed via state or direct click if visible), then Reset restores 16 rows.
    assert!(rt.state.desktop.inventory.delete_by_sku(&last_sku, true).is_some());
    assert_eq!(rt.state.desktop.inventory.rows.len(), 15);
    for _ in 0..220 {
        rt.frame(1.0 / 60.0);
    }
    click_key(&mut rt, "ddg-inv-reset-btn");
    for _ in 0..5 {
        rt.frame(1.0 / 60.0);
    }
    assert_eq!(rt.state.desktop.inventory.rows.len(), 16);

    // Locale and theme switches must stay key-clean and return to 0 FPS idle.
    rt.state.locale = antd_rune::locale::AntLocale::en_us();
    rt.state.dark = true;
    for _ in 0..4 {
        rt.frame(1.0 / 60.0);
    }
    assert_no_duplicate_keys(&rt);
    assert_no_sticky_mouse_focus(&rt);
    rt.state.locale = antd_rune::locale::AntLocale::zh_cn();
    rt.state.dark = false;
    for _ in 0..4 {
        rt.frame(1.0 / 60.0);
    }
    assert_no_duplicate_keys(&rt);
    assert_no_sticky_mouse_focus(&rt);
    assert!(rt.next_wake().is_none(), "Inventory demo must return to 0 FPS idle");
}

#[test]
fn gallery_frameless_titlebar_native_drag_mock_isolation_and_isolate_mode() {
    let _lang_guard = lock_global_lang_read();
    let mut rt = build_app().headless_runtime((1280.0, 820.0), Env::new(false, 1.0));
    let mut insets = rune::ChromeInsets::default();
    insets.trailing = 138.0;
    insets.height = antd_gallery::GAL_TITLEBAR_H;
    rt.set_chrome_insets(insets);
    rt.window_focus(true);
    rt.frame(0.0);

    let els = rt.elements();
    fn find<'a>(els: &'a [rune::ElementInfo], k: &str) -> &'a rune::ElementInfo {
        els.iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some(k))
            .unwrap_or_else(|| panic!("expected live element `{k}`"))
    }
    let tb = find(&els, "gal-titlebar");
    assert!(tb.rect[1].abs() < 0.5, "gal-titlebar must sit at y=0: {:?}", tb.rect);
    assert!((tb.rect[3] - antd_gallery::GAL_TITLEBAR_H).abs() < 0.5);
    assert!(
        rt.find("gal-theme-bar").is_none(),
        "gallery must render a single unified titlebar without a second gal-theme-bar row"
    );
    let brand_r = find(&els, "nav-brand-home").rect;
    assert!(
        brand_r[1] >= -0.5 && brand_r[1] + brand_r[3] <= antd_gallery::GAL_TITLEBAR_H + 0.5,
        "nav-brand-home must live inside gal-titlebar: {brand_r:?}"
    );
    assert!((find(&els, "gal-titlebar/chrome-trailing-inset").rect[2] - 138.0).abs() < 0.5);
    let dark_r = find(&els, "gal-dark-sw").rect;
    assert!(
        dark_r[0] + dark_r[2] <= 1280.0 - 138.0 + 0.5,
        "gal-dark-sw must clear Windows caption controls at 1280px: {dark_r:?}"
    );
    assert!(rt.find("gal-titlebar/close").is_none());
    assert_eq!(find(&els, "gal-window").border_color, None);

    let spacer_r = find(&els, "gal-titlebar/drag-spacer").rect;
    let (sx, sy) = (spacer_r[0] + spacer_r[2] * 0.5, spacer_r[1] + spacer_r[3] * 0.5);
    rt.pointer_down(sx, sy);
    let drag_act = rt.take_titlebar_action().or_else(|| {
        rt.pointer_move(sx + 12.0, sy);
        rt.take_titlebar_action()
    });
    assert_eq!(drag_act, Some(rune::TitlebarAction::Drag));
    rt.pointer_up(sx + 12.0, sy);

    rt.frame(0.6);
    rt.pointer_down(sx, sy);
    let _ = rt.take_titlebar_action();
    rt.pointer_up(sx, sy);
    rt.frame(0.05);
    rt.pointer_down(sx, sy);
    assert_eq!(rt.take_titlebar_action(), Some(rune::TitlebarAction::DoubleClick));
    rt.pointer_up(sx, sy);

    let active_bg = find(&rt.elements(), "gal-titlebar").fill;
    rt.window_focus(false);
    rt.frame(0.0);
    let inactive_bg = find(&rt.elements(), "gal-titlebar").fill;
    assert_ne!(active_bg, inactive_bg);
    rt.window_focus(true);

    // Ensure right controls stay strictly clear of the 138px caption inset at 1024px and 480px.
    for w in [1024.0, 480.0] {
        rt.set_viewport((w, 820.0), 1.0);
        rt.set_chrome_insets(insets);
        rt.frame(0.016);
        let els_w = rt.elements();
        let dr = find(&els_w, "gal-dark-sw").rect;
        assert!(
            dr[0] + dr[2] <= w - 138.0 + 0.5,
            "gal-dark-sw must clear 138px caption inset at {w}px: {dr:?}"
        );
    }
    rt.set_viewport((1280.0, 820.0), 1.0);
    rt.set_chrome_insets(insets);

    // Embedded mock TitleBar inside docs must stay in HostAction mode (no OS drag action).
    rt.state.open_desktop("desktop-window-chrome");
    rt.invalidate();
    rt.frame(0.0);
    assert!(rt.find("dw-main-bar/close").is_some());
    let (mx, my) = key_center(&rt, "dw-main-bar/drag-spacer");
    rt.pointer_down(mx, my);
    rt.pointer_move(mx + 24.0, my);
    assert_eq!(rt.take_titlebar_action(), None);
    rt.pointer_up(mx + 24.0, my);

    // Isolate mode omits the gallery frameless shell completely.
    rt.state.isolate_demo = Some("dw-titlebar".into());
    rt.invalidate();
    rt.frame(0.0);
    assert!(rt.find("gal-titlebar").is_none());
    assert!(rt.find("gal-window").is_none());
}

#[test]
fn gallery_overlays_respect_frameless_titlebar_top_inset() {
    let _lang_guard = lock_global_lang_read();
    let tb_h = antd_gallery::GAL_TITLEBAR_H;
    let mut rt = build_app().headless_runtime((1280.0, 820.0), Env::new(false, 1.0));
    let mut insets = rune::ChromeInsets::default();
    insets.trailing = 138.0;
    insets.height = tb_h;
    rt.set_chrome_insets(insets);
    rt.window_focus(true);
    rt.frame(0.0);

    // 1. 480px mobile navigation drawer & mask clear the frameless titlebar.
    rt.set_viewport((480.0, 820.0), 1.0);
    rt.set_chrome_insets(insets);
    rt.state.mobile_nav_open = true;
    rt.invalidate();
    for _ in 0..4 {
        rt.frame(0.016);
    }
    let m_mask = rect_of(&rt, "gal-mobile-nav-drawer/mask");
    let m_panel = rect_of(&rt, "gal-mobile-nav-drawer");
    assert!(
        m_mask[1] >= tb_h - 0.5,
        "mobile nav drawer mask must start below titlebar ({tb_h}): {m_mask:?}"
    );
    assert!(
        m_panel[1] >= tb_h - 0.5,
        "mobile nav drawer panel must start below titlebar ({tb_h}): {m_panel:?}"
    );
    rt.state.mobile_nav_open = false;

    // 2. Desktop viewport: in-doc Modal, Drawer, CommandPalette, and Mermaid lightbox.
    rt.set_viewport((1280.0, 820.0), 1.0);
    rt.set_chrome_insets(insets);

    rt.state.open_doc("modal");
    rt.state.modal_open = true;
    rt.invalidate();
    for _ in 0..4 {
        rt.frame(0.016);
    }
    let mod_mask = rect_of(&rt, "mod-doc-basic/mask");
    let mod_dlg = rect_of(&rt, "mod-doc-basic");
    assert!(
        mod_mask[1] >= tb_h - 0.5,
        "in-doc Modal mask must clear titlebar ({tb_h}): {mod_mask:?}"
    );
    assert!(
        mod_dlg[1] >= tb_h - 0.5,
        "in-doc Modal dialog must clear titlebar ({tb_h}): {mod_dlg:?}"
    );
    rt.state.modal_open = false;

    rt.state.open_doc("drawer");
    rt.state.drawer_open = true;
    rt.invalidate();
    for _ in 0..4 {
        rt.frame(0.016);
    }
    let drw_mask = rect_of(&rt, "drw-doc-panel/mask");
    let drw_panel = rect_of(&rt, "drw-doc-panel");
    assert!(
        drw_mask[1] >= tb_h - 0.5,
        "in-doc Drawer mask must clear titlebar ({tb_h}): {drw_mask:?}"
    );
    assert!(
        drw_panel[1] >= tb_h - 0.5,
        "in-doc Drawer panel must clear titlebar ({tb_h}): {drw_panel:?}"
    );
    rt.state.drawer_open = false;

    rt.state.open_desktop("desktop-command-palette");
    rt.state.desktop.palette_open = true;
    rt.invalidate();
    for _ in 0..4 {
        rt.frame(0.016);
    }
    let cp_mask = rect_of(&rt, "dcp-palette-overlay-backdrop");
    assert!(
        cp_mask[1] >= tb_h - 0.5,
        "in-doc CommandPalette backdrop must clear titlebar ({tb_h}): {cp_mask:?}"
    );
    rt.state.desktop.palette_open = false;

    rt.state.open_desktop("desktop-mermaid");
    rt.invalidate();
    for _ in 0..4 {
        rt.frame(0.016);
    }
    click_key(&mut rt, "dmm-pg-mermaid/diagram-trigger");
    for _ in 0..4 {
        rt.frame(0.016);
    }
    let lb_mask = rect_of(&rt, "dmm-pg-mermaid/lightbox");
    let lb_close = rect_of(&rt, "dmm-pg-mermaid/lightbox-close");
    assert!(
        lb_mask[1] >= tb_h - 0.5,
        "Mermaid lightbox must clear titlebar ({tb_h}): {lb_mask:?}"
    );
    assert!(
        lb_close[1] >= tb_h + 10.0,
        "Mermaid lightbox close button must clear titlebar controls ({tb_h}): {lb_close:?}"
    );
}

#[test]
fn desktop_time_bar_multi_row_demos_interact_and_settle_to_zero_fps_idle() {
    let _lang_guard = lock_global_lang_read();
    let mut rt = build_app().headless_runtime((1280.0, 1400.0), Env::new(false, 1.0));
    rt.state.open_desktop("desktop-time-bar");
    for _ in 0..3 {
        rt.frame(0.016);
    }
    assert_no_duplicate_keys(&rt);
    assert_no_sticky_mouse_focus(&rt);
    assert!(rt.next_wake().is_none(), "desktop-time-bar page must rest at 0 FPS idle");

    // Verify all 3 multi-row demos mount cleanly.
    assert!(rt.find("dtb-multi-apm-bar/sidebar").is_some());
    assert!(rt.find("dtb-multi-nvr-bar/sidebar").is_some());
    assert!(rt.find("dtb-multi-media-bar/sidebar").is_some());

    // Click APM Root Cause preset -> zooms to 1h window at 11:22 and highlights `db-primary`.
    click_key(&mut rt, "dtb-apm-focus-btn");
    for _ in 0..3 {
        rt.frame(0.016);
    }
    assert_eq!(rt.state.desktop.tb_apm_track, "db-primary");
    assert_eq!(rt.state.desktop.tb_apm_window.1, 3_600_000);

    // Click API Gateway lane on `dtb-multi-apm-bar` -> updates selected lane and event readout.
    let gw_lane = rect_of(&rt, "dtb-multi-apm-bar/lane-0-api-gw");
    let (cx_x, cx_y) = (gw_lane[0] + gw_lane[2] * 0.45, gw_lane[1] + gw_lane[3] * 0.5);
    rt.pointer_down(cx_x, cx_y);
    rt.frame(0.016);
    rt.pointer_up(cx_x, cx_y);
    for _ in 0..3 {
        rt.frame(0.016);
    }
    assert_eq!(rt.state.desktop.tb_apm_track, "api-gw");
    assert_eq!(rt.state.desktop.tb_apm_last_event, "api-gw / gw-503-burst");

    // Toggle APM left track sidebar off and back on -> fixed topology without duplicate keys.
    click_key(&mut rt, "dtb-apm-sidebar-sw");
    for _ in 0..3 {
        rt.frame(0.016);
    }
    assert!(!rt.state.desktop.tb_apm_show_sidebar);
    assert!(rt.find("dtb-multi-apm-bar/sidebar").is_none());
    assert_no_duplicate_keys(&rt);
    click_key(&mut rt, "dtb-apm-sidebar-sw");
    for _ in 0..3 {
        rt.frame(0.016);
    }
    assert!(rt.find("dtb-multi-apm-bar/sidebar").is_some());

    // Verify isolated rendering for all 3 new Tier-2 multi-row demos + 480px responsive bounds.
    for demo_id in ["dtb-multi-apm", "dtb-multi-nvr", "dtb-multi-media"] {
        rt.state.isolate_demo = Some(demo_id.into());
        rt.set_viewport((1280.0, 820.0), 1.0);
        rt.invalidate();
        for _ in 0..3 {
            rt.frame(0.016);
        }
        assert!(rt.find("parity-root").is_some());
        assert_no_duplicate_keys(&rt);

        rt.set_viewport((480.0, 820.0), 1.0);
        for _ in 0..3 {
            rt.frame(0.016);
        }
        assert_no_duplicate_keys(&rt);
    }

    for _ in 0..45 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.next_wake().is_none(), "isolated multi-row demos must return to 0 FPS idle");
}

#[test]
fn notification_desktop_titles_have_no_duplication_and_preview_never_clips() {
    let _lang_guard = lock_global_lang_read();
    let mut rt = build_app().headless_runtime((1280.0, 2600.0), Env::new(false, 1.0));
    rt.state.open_doc("notification");
    rt.frame(0.0);

    // Isolate the desktop overlay demo directly so all trigger buttons and the preview box are in view.
    rt.state.isolate_demo = Some("ntf-desktop-overlay".into());
    rt.invalidate();
    for _ in 0..4 {
        rt.frame(0.016);
    }

    for key in ["dgr-desk-info", "dgr-desk-ok", "dgr-desk-warn", "dgr-desk-err", "dgr-desk-fatal"] {
        click_key(&mut rt, key);
        rt.frame(0.016);
    }
    for item in &rt.state.feedback.notification.items {
        assert!(
            !item.title.contains("Desktop Desktop"),
            "duplicated Desktop prefix found in title: {:?}",
            item.title
        );
    }
    for expected in [
        "Desktop Info",
        "Desktop Success",
        "Desktop Warning",
        "Desktop Error",
        "Desktop Fatal",
    ] {
        assert!(
            rt.state
                .feedback
                .notification
                .items
                .iter()
                .any(|n| n.title == expected),
            "missing expected desktop title `{expected}`"
        );
    }

    // Clear and trigger 6 Desktop Success cards with stack enabled & disabled; preview box must never clip.
    for stack_on in [true, false] {
        click_key(&mut rt, "dgr-desk-clear");
        rt.frame(0.016);
        rt.update(|s, _| {
            s.feedback.notification.set_stack(stack_on, 3);
        });
        rt.frame(0.016);
        for _ in 0..6 {
            click_key(&mut rt, "dgr-desk-ok");
            rt.frame(0.016);
        }
        for _ in 0..45 {
            rt.frame(1.0 / 60.0);
        }
        let stage = rect_of(&rt, "antd-desktop-preview-stage");
        let mut checked = 0usize;
        for el in rt.elements() {
            if !el.exiting
                && el.opacity > 0.5
                && el.key.as_deref().is_some_and(|k| {
                    k.starts_with("antd-notif-preview-")
                        && k.chars().last().is_some_and(|c| c.is_ascii_digit())
                })
            {
                assert!(
                    el.rect[1] >= stage[1] + 8.0 - 0.5
                        && el.rect[1] + el.rect[3] <= stage[1] + stage[3] - 8.0 + 0.5,
                    "stack_on={stack_on} preview card {:?} clipped by stage {stage:?}",
                    (el.key, el.rect)
                );
                checked += 1;
            }
        }
        assert!(checked >= 3, "expected at least 3 visible preview cards, got {checked}");
    }
    assert_no_duplicate_keys(&rt);
}

#[test]
fn find_demo_slug_and_isolated_data_grid_short_circuit() {
    let _lang_guard = lock_global_lang_read();
    assert_eq!(antd_gallery::find_demo_slug("ddg-virtual-100k").as_deref(), Some("desktop-data-grid"));
    assert_eq!(antd_gallery::find_demo_slug("ddg-hr-org").as_deref(), Some("desktop-data-grid"));
    assert_eq!(antd_gallery::find_demo_slug("dmm-playground").as_deref(), Some("desktop-mermaid"));
    assert_eq!(antd_gallery::find_demo_slug("dw-titlebar").as_deref(), Some("desktop-window-chrome"));
    assert_eq!(antd_gallery::find_demo_slug("dcps-compare").as_deref(), Some("desktop-compare-preview-sliders"));
    assert_eq!(antd_gallery::find_demo_slug("ntf-desktop-modes").as_deref(), Some("notification"));
    assert_eq!(antd_gallery::find_demo_slug("no-such-demo-id"), None);

    // Full `--list-demos` capture must still collect all 9 desktop-data-grid demos.
    let all_demos = antd_gallery::collect_all_demos();
    let dg_count = all_demos.iter().filter(|(slug, _, _)| slug == "desktop-data-grid").count();
    assert_eq!(dg_count, 9, "expected all 9 desktop-data-grid demos under capture mode");

    // Rendering `desktop-data-grid` isolated to `ddg-virtual-100k` must only touch its own scope.
    let mut rt = build_app().headless_runtime((1440.0, 900.0), Env::new(false, 1.0));
    rt.state.isolate_demo = Some("ddg-virtual-100k".into());
    rt.state.open_desktop("desktop-data-grid");
    for _ in 0..3 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.find("ddg-main-grid-frame").is_some(), "isolated 100k grid must mount");
    for other_grid in [
        "ddg-finance-grid-frame",
        "ddg-hr-org-grid-frame",
        "ddg-inv-grid-frame",
        "ddg-edit-grid-frame",
        "ddg-group-grid-frame",
        "ddg-page-grid-frame",
        "ddg-tree-grid-frame",
    ] {
        assert!(rt.find(other_grid).is_none(), "isolated demo must not mount `{other_grid}`");
    }
    assert_eq!(
        rt.state.store.scope_revision("doc/desktop-data-grid/demo/ddg-finance-live"),
        0,
        "isolated ddg-virtual-100k must not touch sibling demo scope"
    );
    assert_no_duplicate_keys(&rt);
}

#[test]
fn desktop_video_player_demos_interact_and_settle_to_zero_fps_idle() {
    let _lang_guard = lock_global_lang_read();
    assert_eq!(
        antd_gallery::find_demo_slug("dvp-studio").as_deref(),
        Some("desktop-video-player")
    );

    let mut rt = build_app().headless_runtime((1280.0, 2200.0), Env::new(false, 1.0));
    rt.state.open_desktop("desktop-video-player");
    for _ in 0..4 {
        rt.frame(0.016);
    }
    assert_no_duplicate_keys(&rt);
    assert_no_sticky_mouse_focus(&rt);
    assert!(rt.find("dvp-studio-player").is_some());
    assert!(rt.find("dvp-studio-player/control-bar").is_some());
    assert!(rt.find("dvp-docked-player").is_some());
    assert!(rt.find("dvp-compact-player").is_some());
    assert!(rt.find("dvp-empty-player/empty-state").is_some());

    // Verify Overlay HUD chrome (timecode & top-bar) swallows presses without toggling playback
    {
        let ctrl_before = antd_rune::desktop::VideoPlayer::controller(
            rt.state.store.clone(),
            "doc/desktop-video-player",
            "dvp-studio-player",
        );
        let was_playing = ctrl_before.snapshot().is_some_and(|s| s.playing);
        assert!(!was_playing, "studio player should start paused");
        let prev_event = rt.state.desktop.vp_last_event.clone();

        click_key(&mut rt, "dvp-studio-player/timecode");
        rt.frame(0.016);
        assert!(
            !ctrl_before.snapshot().is_some_and(|s| s.playing),
            "clicking Overlay timecode must not fall through to stage-hit and start playback"
        );
        assert_eq!(
            rt.state.desktop.vp_last_event, prev_event,
            "clicking Overlay timecode must not fire on_play_toggle"
        );

        // Hover scrub bar in Overlay mode and confirm control-bar & scrub have zero layout shift
        let bar_before = rect_of(&rt, "dvp-studio-player/control-bar");
        let scrub_before = rect_of(&rt, "dvp-studio-player/scrub");
        let sx = scrub_before[0] + scrub_before[2] * 0.5;
        let sy = scrub_before[1] + scrub_before[3] * 0.5;
        for _ in 0..4 {
            rt.pointer_move(sx, sy);
            rt.frame(0.016);
            let bar_now = rect_of(&rt, "dvp-studio-player/control-bar");
            let scrub_now = rect_of(&rt, "dvp-studio-player/scrub");
            assert!(
                (bar_now[1] - bar_before[1]).abs() < 0.01
                    && (bar_now[3] - bar_before[3]).abs() < 0.01,
                "Overlay control-bar must not grow/shift on scrub hover: before={bar_before:?} now={bar_now:?}"
            );
            assert!(
                (scrub_now[1] - scrub_before[1]).abs() < 0.01,
                "Overlay scrub bar must not shift on hover: before={scrub_before:?} now={scrub_now:?}"
            );
        }
        let opt_rect = |rt: &rune::Runtime<GalleryState>, k: &str| {
            rt.elements()
                .into_iter()
                .find(|e| !e.exiting && e.key.as_deref() == Some(k))
                .map(|e| e.rect)
        };
        if let (Some(p), Some(s)) = (
            opt_rect(&rt, "dvp-studio-player/preview-card"),
            opt_rect(&rt, "dvp-studio-player/subtitle-pill"),
        ) {
            let overlap_y = (p[1] + p[3]).min(s[1] + s[3]) - p[1].max(s[1]);
            assert!(
                overlap_y <= 0.5,
                "Overlay preview-card {p:?} must not overlap subtitle-pill {s:?}"
            );
        }
        rt.pointer_move(8.0, 8.0);
        rt.frame(0.016);
    }

    // Hover Docked scrub bar & filmstrip tile across multiple frames: assert zero Δy & zero oscillation
    {
        let opt_rect = |rt: &rune::Runtime<GalleryState>, k: &str| {
            rt.elements()
                .into_iter()
                .find(|e| !e.exiting && e.key.as_deref() == Some(k))
                .map(|e| e.rect)
        };
        let bar_before = rect_of(&rt, "dvp-docked-player/control-bar");
        let scrub_before = rect_of(&rt, "dvp-docked-player/scrub");
        let film_before = opt_rect(&rt, "dvp-docked-player/filmstrip");
        let sx = scrub_before[0] + scrub_before[2] * 0.45;
        let sy = scrub_before[1] + scrub_before[3] * 0.5;
        for _ in 0..6 {
            rt.pointer_move(sx, sy);
            rt.frame(0.016);
            let bar_now = rect_of(&rt, "dvp-docked-player/control-bar");
            let scrub_now = rect_of(&rt, "dvp-docked-player/scrub");
            assert!(
                (bar_now[1] - bar_before[1]).abs() < 0.01
                    && (bar_now[3] - bar_before[3]).abs() < 0.01,
                "Docked control-bar must not shift on scrub hover: before={bar_before:?} now={bar_now:?}"
            );
            assert!(
                (scrub_now[1] - scrub_before[1]).abs() < 0.01,
                "Docked scrub must not shift on hover: before={scrub_before:?} now={scrub_now:?}"
            );
            if let Some(fb) = film_before {
                let fn_now = rect_of(&rt, "dvp-docked-player/filmstrip");
                assert!(
                    (fn_now[1] - fb[1]).abs() < 0.01,
                    "Docked filmstrip must not shift on scrub hover: before={fb:?} now={fn_now:?}"
                );
            }
        }
        if let Some(tr) = opt_rect(&rt, "dvp-docked-player/filmstrip-tile-2") {
            let tx = tr[0] + tr[2] * 0.5;
            let ty = tr[1] + tr[3] * 0.5;
            for _ in 0..6 {
                rt.pointer_move(tx, ty);
                rt.frame(0.016);
                let tr_now = rect_of(&rt, "dvp-docked-player/filmstrip-tile-2");
                assert!(
                    (tr_now[1] - tr[1]).abs() < 0.01,
                    "Docked filmstrip-tile-2 must not shift or oscillate on hover: before={tr:?} now={tr_now:?}"
                );
            }
        }
        rt.pointer_move(8.0, 8.0);
        rt.frame(0.016);
    }

    // Open speed menu on studio player, select 1.5x (index 5), verify popup closes & callback fires
    click_key(&mut rt, "dvp-studio-player/speed-btn");
    rt.frame(0.016);
    assert!(rt.find("dvp-studio-player/popup").is_some());
    click_key(&mut rt, "dvp-studio-player/speed-opt-5");
    for _ in 0..2 {
        rt.frame(0.016);
    }
    assert!(rt.find("dvp-studio-player/popup").is_none());
    assert!((rt.state.desktop.vp_active_rate - 1.5).abs() < 0.01);
    assert_no_sticky_mouse_focus(&rt);

    // Switch layout from Overlay -> Docked via Segmented control
    click_key(&mut rt, "dvp-layout-seg/docked");
    for _ in 0..3 {
        rt.frame(0.016);
    }
    assert_eq!(
        rt.state.desktop.vp_layout,
        antd_rune::desktop::VideoControlsLayout::Docked
    );
    assert_no_duplicate_keys(&rt);

    // Verify all 4 isolated demos render cleanly at desktop (1280) and mobile (480) widths
    for demo_id in ["dvp-studio", "dvp-docked-editor", "dvp-compact-fit", "dvp-empty-file"] {
        rt.state.isolate_demo = Some(demo_id.into());
        for vp in [(1280.0, 820.0), (480.0, 820.0)] {
            rt.set_viewport(vp, 1.0);
            rt.invalidate();
            for _ in 0..3 {
                rt.frame(0.016);
            }
            assert!(rt.find("parity-root").is_some(), "isolated `{demo_id}` missing parity-root");
            assert_no_duplicate_keys(&rt);
        }
    }

    // Return to full page, pause/settle and verify 0-FPS idle
    rt.state.isolate_demo = None;
    rt.set_viewport((1280.0, 900.0), 1.0);
    rt.invalidate();
    for _ in 0..10 {
        rt.frame(0.016);
    }
    assert!(
        rt.next_wake().is_none(),
        "desktop-video-player page must rest at 0 FPS idle when paused"
    );
}

#[test]
fn video_player_local_file_sniffing_verbatim_and_unfinalized_diagnostics() {
    use antd_rune::desktop::VideoPlayer;
    use antd_rune::testing::RuneTestHarness;
    use std::path::PathBuf;

    let demo_mp4 = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("assets")
        .join("demo_video.mp4");
    assert!(demo_mp4.is_file(), "expected demo_video.mp4 asset");

    let tmp_dir = std::env::temp_dir().join(format!(
        "antd-gallery-vp-local-e2e-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    std::fs::create_dir_all(&tmp_dir).unwrap();

    let misnamed_mkv = tmp_dir.join("misnamed_mp4.mkv");
    let extensionless = tmp_dir.join("clip_without_ext");
    std::fs::copy(&demo_mp4, &misnamed_mkv).unwrap();
    std::fs::copy(&demo_mp4, &extensionless).unwrap();

    let unfinalized = tmp_dir.join(".snow-recording-direct-unfinalized.mp4");
    let mut unfin_bytes = Vec::new();
    unfin_bytes.extend_from_slice(b"\x00\x00\x00\x18ftypisom\x00\x00\x02\x00isommp41");
    unfin_bytes.extend_from_slice(b"\x00\x00\x00\x08free");
    unfin_bytes.extend_from_slice(b"\x00\x00\x00\x00mdat");
    unfin_bytes.extend_from_slice(&[0x55; 128]);
    std::fs::write(&unfinalized, &unfin_bytes).unwrap();

    // Verify unfinalized MP4 (missing moov) renders bounded error card with localized diagnostic
    // and quick file-open recovery button on all platforms.
    {
        let path_for_view = unfinalized.clone();
        let mut h = RuneTestHarness::with_config(
            (),
            move |_, ui| {
                VideoPlayer::new("vp-unfin")
                    .file(path_for_view.clone())
                    .height(260.0)
                    .show_file_open(true)
                    .build(ui)
            },
            (760.0, 500.0),
            antd_rune::ThemeConfig::default(),
            antd_rune::AntLocale::zh_cn(),
        );
        for _ in 0..4 {
            h.step(0.016);
        }
        let card = h
            .runtime()
            .elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some("vp-unfin/error-card"))
            .expect("unfinalized MP4 must render error-card");
        assert!(
            card.rect[2] <= 362.0,
            "error-card width must remain <= 362px, got {}",
            card.rect[2]
        );
        assert!(h.find("vp-unfin/retry-btn").is_some());
        assert!(h.find("vp-unfin/error-open-btn").is_some());
    }

    // On Windows, exercise real Media Foundation decoding through Rune's Player pipeline:
    // raw MediaSource::File fails on misnamed .mkv, while VideoPlayer sniffs & decodes 480x270!
    #[cfg(target_os = "windows")]
    {
        use rune::PlayerState;
        let abs_mp4 = std::path::absolute(&demo_mp4).unwrap();
        let verbatim_mp4 = PathBuf::from(format!(r"\\?\{}", abs_mp4.display()));

        // Baseline proof: raw MediaSource::File on misnamed .mkv fails Media Foundation
        {
            let raw_player = rune::Player::new(rune::MediaSource::File(misnamed_mkv.clone()));
            let p_clone = raw_player.clone();
            let mut h = RuneTestHarness::new(
                (),
                move |_, ui| {
                    VideoPlayer::new("vp-raw-fail")
                        .player(p_clone.clone())
                        .height(240.0)
                        .build(ui)
                },
                (720.0, 440.0),
            );
            for _ in 0..4 {
                h.step(0.016);
            }
            assert!(
                matches!(raw_player.state(), PlayerState::Failed(_)),
                "expected raw MediaSource::File on misnamed .mkv to fail Media Foundation, got {:?}",
                raw_player.state()
            );
        }

        // Fixed VideoPlayer: misnamed .mkv, extensionless clip, and \\?\ verbatim disk path all decode!
        for (label, path) in [
            ("misnamed-mkv", misnamed_mkv.clone()),
            ("extensionless", extensionless.clone()),
            ("verbatim-prefix", verbatim_mp4),
        ] {
            let key = format!("vp-win-{label}");
            let key_view = key.clone();
            let mut h = RuneTestHarness::new(
                (),
                move |_, ui| {
                    VideoPlayer::new(key_view.clone())
                        .file(path.clone())
                        .height(240.0)
                        .build(ui)
                },
                (720.0, 440.0),
            );
            for _ in 0..4 {
                h.step(0.016);
            }
            let handle = antd_rune::desktop::VideoPlayerController::new(h.store(), "", &key);
            let p = handle
                .player()
                .unwrap_or_else(|| panic!("{label}: expected active Player"));
            assert!(
                !matches!(p.state(), PlayerState::Failed(_)),
                "{label}: expected Media Foundation decode success, got {:?}",
                p.state()
            );
            assert_eq!(
                p.natural_size(),
                Some((480, 270)),
                "{label}: expected 480x270 decoded dimensions"
            );
            assert!(
                p.duration().unwrap_or(0.0) > 5.0,
                "{label}: expected ~6s duration, got {:?}",
                p.duration()
            );
            assert!(
                h.find(&format!("{key}/error-card")).is_none(),
                "{label}: must not render error-card"
            );
        }

        // Verify Retry and same-path re-open recover after replacing a broken misnamed .mkv on disk
        {
            let mutable_mkv = tmp_dir.join("recoverable_clip.mkv");
            std::fs::write(&mutable_mkv, &unfin_bytes).unwrap();
            let mut h = RuneTestHarness::new(
                (),
                |_, ui| {
                    VideoPlayer::new("vp-win-recover")
                        .height(240.0)
                        .show_file_open(true)
                        .build(ui)
                },
                (760.0, 480.0),
            );
            // Pick broken .mkv -> fails
            h.host().push_files([mutable_mkv.clone()]);
            click_key(h.runtime_mut(), "vp-win-recover/empty-open-btn");
            for _ in 0..4 {
                h.step(0.016);
            }
            assert!(
                h.find("vp-win-recover/error-card").is_some(),
                "initial broken .mkv must render error-card"
            );

            // Replace on disk with valid demo_video.mp4 and click Retry -> must decode 480x270
            std::fs::copy(&demo_mp4, &mutable_mkv).unwrap();
            click_key(h.runtime_mut(), "vp-win-recover/retry-btn");
            for _ in 0..4 {
                h.step(0.016);
            }
            let ctrl = antd_rune::desktop::VideoPlayerController::new(
                h.store(),
                "",
                "vp-win-recover",
            );
            let p_retry = ctrl.player().expect("player after retry");
            assert!(
                !matches!(p_retry.state(), PlayerState::Failed(_)),
                "retry on updated misnamed .mkv must decode cleanly, got {:?}",
                p_retry.state()
            );
            assert_eq!(p_retry.natural_size(), Some((480, 270)));
            assert!(h.find("vp-win-recover/error-card").is_none());

            // Break again, pick same path -> fails; fix on disk, re-pick same path via error-open-btn -> recovers!
            std::fs::write(&mutable_mkv, &unfin_bytes).unwrap();
            h.host().push_files([mutable_mkv.clone()]);
            click_key(h.runtime_mut(), "vp-win-recover/open-file-btn");
            for _ in 0..4 {
                h.step(0.016);
            }
            assert!(h.find("vp-win-recover/error-card").is_some());

            std::fs::copy(&demo_mp4, &mutable_mkv).unwrap();
            h.host().push_files([mutable_mkv.clone()]);
            click_key(h.runtime_mut(), "vp-win-recover/error-open-btn");
            for _ in 0..4 {
                h.step(0.016);
            }
            let p_reopen = ctrl.player().expect("player after same-path reopen");
            assert!(
                !matches!(p_reopen.state(), PlayerState::Failed(_)),
                "re-picking same path after fix must decode cleanly, got {:?}",
                p_reopen.state()
            );
            assert_eq!(p_reopen.natural_size(), Some((480, 270)));
            assert!(h.find("vp-win-recover/error-card").is_none());
        }
    }

    let _ = std::fs::remove_dir_all(&tmp_dir);
}
