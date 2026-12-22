//! Desktop Suite Showcase E2E verification for `antd-gallery`.

#![forbid(unsafe_code)]

use std::path::PathBuf;

use antd_gallery::{
    build_app,
    catalog::ALL_COMPONENTS,
    desktop_docs::DESKTOP_SUITES,
    state::{GalleryState, TopNavMode},
};
use antd_rune::testing::{
    assertions::{assert_no_duplicate_keys, assert_no_sticky_mouse_focus},
    drivers::{click_key, key_center, right_click_key},
};
use rune::{Env, Key, KeyEvent, Mods};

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
    assert_eq!(DESKTOP_SUITES.len(), 13, "Expected 13 desktop suite documentation routes");
    assert!(
        DESKTOP_SUITES.iter().all(|s| s.slug != "desktop-growl"),
        "desktop-growl must remain merged into notification rather than a duplicate route"
    );

    let all_demos = antd_gallery::collect_all_demos();
    for suite in DESKTOP_SUITES {
        let count = all_demos.iter().filter(|(slug, _, _)| slug == suite.slug).count();
        assert!(count >= 2, "expected >=2 demos collected for desktop suite `{}`", suite.slug);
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
    // Tall headless viewport so every item in the unified `gal-menu` (71 + Desktop Native category) is clickable.
    let mut rt = build_app().headless_runtime((1280.0, 5000.0), Env::new(false, 1.0));
    rt.frame(0.0);
    assert_eq!(rt.state.top_mode, TopNavMode::Components);
    assert!(rt.find("nav-link-desktop").is_none(), "top navbar must stay unified as `设计 | 组件`");
    assert!(rt.find("ov-cat-desktop").is_some(), "component overview must include the 8th Desktop Native category");
    for suite in DESKTOP_SUITES {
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
    let mut rt = build_app().headless_runtime((1280.0, 960.0), Env::new(false, 1.0));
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
    let row_count = rt
        .elements()
        .into_iter()
        .filter(|e| !e.exiting && e.key.as_deref().is_some_and(|k| k.starts_with("ddg-main-grid-row-")))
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
    let mut rt = build_app().headless_runtime((1280.0, 900.0), Env::new(false, 1.0));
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
    let mut rt = build_app().headless_runtime((1280.0, 820.0), Env::new(false, 1.0));
    rt.state.open_desktop("desktop-data-grid");
    for _ in 0..5 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.find("ddg-count-seg/thumb").is_some(), "Segmented thumb must mount after initial layout");
    assert!(rt.next_wake().is_none(), "desktop-data-grid must rest at 0 FPS idle before scroll");

    let vp = rect_of(&rt, "gal-scroll");
    // Place wheel pointer near the left padding of `gal-scroll` so wheel events scroll the outer doc page
    // rather than being captured by the inner `ddg-main-grid-viewport`.
    let (wx, wy) = (vp[0] + 12.0, vp[1] + 40.0);

    // 1. Small multi-frame outer page scroll staying within the top section must cause ZERO view rebuilds
    //    (verifying `Segmented` track/items report `tx.live_only()` on window-space scroll shifts).
    let rebuilds_before_small = rt.stats.rebuilds;
    for _ in 0..6 {
        rt.wheel(wx, wy, -18.0);
        rt.frame(1.0 / 60.0);
    }
    assert_eq!(
        rt.stats.rebuilds,
        rebuilds_before_small,
        "outer page scroll within a section must cause 0 view rebuilds"
    );

    // 2. Full top-to-bottom outer page scroll across all sections only rebuilds on Anchor section crossings
    //    (never per scroll frame) and returns cleanly to 0 FPS idle.
    let rebuilds_before_full = rt.stats.rebuilds;
    for _ in 0..24 {
        rt.wheel(wx, wy, -60.0);
        rt.frame(1.0 / 60.0);
    }
    let full_scroll_rebuilds = rt.stats.rebuilds - rebuilds_before_full;
    assert!(
        full_scroll_rebuilds <= 8,
        "24 outer scroll frames must only rebuild on Anchor section transitions (<= 8), got {full_scroll_rebuilds}"
    );
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
    }
    assert_no_duplicate_keys(&rt);
    assert_no_sticky_mouse_focus(&rt);
    assert!(rt.next_wake().is_none(), "desktop-data-grid must return to 0 FPS idle after scrolling");
}

#[test]
fn data_grid_finance_live_feed_updates_smoothly_and_returns_to_zero_fps_idle() {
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
    let mut rt = build_app().headless_runtime((1280.0, 820.0), Env::new(true, 1.0));
    rt.state.open_desktop("desktop-data-grid");
    rt.state.isolate_demo = Some("ddg-finance-live".into());
    for _ in 0..5 {
        rt.frame(1.0 / 60.0);
    }

    let us10y_before = rt.state.desktop.finance.rows[0].clone();
    assert_eq!(us10y_before.id, "US10Y");
    assert!((us10y_before.quantity - 1000.0).abs() < 1e-6);

    // Click US10Y Quantity cell, type 2000 directly to open inline Number editor, and press Enter.
    click_key(&mut rt, "ddg-finance-grid-c-US10Y-quantity");
    rt.frame(1.0 / 60.0);
    for ch in ["2", "0", "0", "0"] {
        rt.key(KeyEvent { key: Key::Text(ch.into()), mods: Mods::NONE });
        rt.frame(1.0 / 60.0);
    }
    rt.key(KeyEvent { key: Key::Enter, mods: Mods::NONE });
    for _ in 0..4 {
        rt.frame(1.0 / 60.0);
    }

    let us10y_after = &rt.state.desktop.finance.rows[0];
    assert!(
        (us10y_after.quantity - 2000.0).abs() < 1e-6,
        "expected US10Y quantity to update to 2000, got {}",
        us10y_after.quantity
    );
    assert!(
        (us10y_after.total_value - us10y_before.total_value * 2.0).abs() < 0.05,
        "expected total_value to double after quantity edit"
    );
    assert!(
        (us10y_after.pnl - us10y_before.pnl * 2.0).abs() < 0.05,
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
    let grp_rect = rect_of(&rt, "ddg-finance-grid-row-grp:Bond");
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
    let mut rt = build_app().headless_runtime((1920.0, 1600.0), Env::new(false, 1.0));
    rt.state.open_desktop("desktop-data-grid");
    for _ in 0..5 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.find("ddg-main-grid-frame").is_some());
    assert!(rt.find("ddg-finance-grid-frame").is_some());
    assert!(rt.find("ddg-group-grid-frame").is_some());
    assert!(rt.next_wake().is_none(), "full desktop-data-grid must rest at 0 FPS idle");
    let main_rev_before = rt
        .state
        .store
        .scope_revision("doc/desktop-data-grid/demo/ddg-virtual-100k");
    let group_rev_before = rt
        .state
        .store
        .scope_revision("doc/desktop-data-grid/demo/ddg-group-summary");

    // Start 60ms / 35-row live ticks and advance across 12+ ticks (well past DEFAULT_GRACE_EPOCHS = 4).
    click_key(&mut rt, "ddg-fin-rate-seg/60");
    click_key(&mut rt, "ddg-fin-batch-seg/35");
    click_key(&mut rt, "ddg-fin-toggle-btn");
    for _ in 0..60 {
        rt.frame(1.0 / 60.0);
    }
    assert!(
        rt.state.desktop.finance.tick_count >= 12,
        "expected >=12 live ticks in 1.0s at 60ms, got {}",
        rt.state.desktop.finance.tick_count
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
            .scope_revision("doc/desktop-data-grid/demo/ddg-group-summary"),
        group_rev_before,
        "memoized ddg-group-summary must not self-invalidate during finance ticks"
    );

    // Pause and let flash animations settle back to 0 FPS idle.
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
    for _ in 0..40 {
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
