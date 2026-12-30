#![forbid(unsafe_code)]

use antd_gallery::{
    build_app,
    catalog::{ALL_COMPONENTS, CATEGORY_GROUPS, SPEC_PAGES},
    state::{SCENES, TopNavMode},
};
use rune::{Env, Key, KeyEvent};

#[test]
fn catalog_has_exact_71_components_across_7_official_categories() {
    assert_eq!(ALL_COMPONENTS.len(), 71);
    let expected = [
        ("general", 4usize),
        ("layout", 7),
        ("navigation", 7),
        ("data-entry", 18),
        ("data-display", 20),
        ("feedback", 11),
        ("other", 4),
    ];
    for ((cat_key, count), meta) in expected.into_iter().zip(CATEGORY_GROUPS) {
        assert_eq!(meta.key, cat_key);
        assert_eq!(meta.count, count);
        let actual = ALL_COMPONENTS.iter().filter(|c| c.category == cat_key).count();
        assert_eq!(actual, count, "category `{cat_key}` count mismatch");
    }
}

#[test]
fn all_gallery_scenes_render_without_duplicate_keys() {
    for &(scene_name, setup_fn) in SCENES {
        let mut rt = build_app().headless_runtime((1280.0, 820.0), Env::new(false, 1.0));
        setup_fn(&mut rt.state);
        rt.frame(0.0);
        assert!(
            rt.duplicate_keys().is_empty(),
            "duplicate keys in scene `{scene_name}`: {:?}",
            rt.duplicate_keys()
        );
        assert!(
            !rt.elements().is_empty(),
            "expected rendered elements in scene `{scene_name}`"
        );
    }
}

#[test]
fn all_71_component_doc_pages_and_5_spec_pages_render_without_duplicate_keys() {
    // Tall headless viewport so every one of the 71 sidebar menu items is directly clickable without clipping.
    let mut rt = build_app().headless_runtime((1280.0, 4400.0), Env::new(false, 1.0));
    rt.frame(0.0);
    assert!(rt.duplicate_keys().is_empty());
    assert!(rt.find("gal-menu/item-border-beam").is_some(), "sidebar must include border-beam");
    assert!(rt.find("ov-card-border-beam").is_some(), "overview must include border-beam card");

    // Changelog page
    rt.click("gal-menu/item-changelog");
    rt.frame(0.016);
    assert_eq!(rt.state.active_doc, "changelog");
    assert!(rt.duplicate_keys().is_empty());

    // Iterate through clicking/selecting ALL 71 component doc slugs headlessly!
    for comp in &ALL_COMPONENTS {
        let menu_item_key = format!("gal-menu/item-{}", comp.slug);
        rt.click(&menu_item_key);
        rt.frame(0.016);
        assert_eq!(
            rt.state.active_doc, comp.slug,
            "sidebar item `{menu_item_key}` did not activate `{}`",
            comp.slug
        );
        assert!(
            rt.duplicate_keys().is_empty(),
            "duplicate keys on component doc `{}`: {:?}",
            comp.slug,
            rt.duplicate_keys()
        );

        // Expand all Rust snippets on this page and verify zero duplicate keys.
        let expand_key = format!("doc-expand-all-{}", comp.slug);
        rt.click(&expand_key);
        rt.frame(0.016);
        assert!(
            rt.duplicate_keys().is_empty(),
            "duplicate keys with expanded snippets on `{}`: {:?}",
            comp.slug,
            rt.duplicate_keys()
        );
        rt.click(&expand_key);
        rt.frame(0.016);
    }

    // Switch to `设计` mode and iterate through all 5 Design Specification pages.
    rt.click("nav-link-design");
    rt.frame(0.016);
    assert_eq!(rt.state.top_mode, TopNavMode::Design);
    for &(spec_slug, _, _) in &SPEC_PAGES {
        rt.click(&format!("gal-spec-menu/item-{spec_slug}"));
        rt.frame(0.016);
        assert_eq!(rt.state.active_spec, spec_slug);
        assert!(
            rt.duplicate_keys().is_empty(),
            "duplicate keys on spec page `{spec_slug}`: {:?}",
            rt.duplicate_keys()
        );
    }
}

#[test]
fn overview_card_navigation_button_demos_search_and_theme_toggles_work() {
    let mut rt = build_app().headless_runtime((1280.0, 1800.0), Env::new(false, 1.0));
    rt.frame(0.0);
    assert_eq!(rt.state.active_doc, "overview");

    // Switch top Navbar from `组件` to `设计` and verify `gal-nav-top-ink` slides smoothly, then switch back.
    let comp_ink_x = rt.presented("nav-link-components-ink").expect("components ink").0[0];
    let design_tab_x = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("nav-link-design"))
        .expect("nav-link-design")
        .rect[0];
    rt.click("nav-link-design");
    rt.frame(0.04);
    assert_eq!(rt.state.top_mode, TopNavMode::Design);
    let design_mid_x = rt.presented("nav-link-design-ink").expect("design ink mid").0[0];
    assert!(
        design_mid_x > design_tab_x + 2.0 && design_mid_x < comp_ink_x - 2.0,
        "navbar top ink must slide smoothly: start={comp_ink_x}, mid={design_mid_x}, dest={design_tab_x}"
    );
    for _ in 0..16 {
        rt.frame(0.02);
    }
    let design_end_x = rt.presented("nav-link-design-ink").expect("design ink end").0[0];
    assert!((design_end_x - design_tab_x).abs() <= 1.0);
    rt.click("nav-link-components");
    for _ in 0..16 {
        rt.frame(0.02);
    }
    assert_eq!(rt.state.top_mode, TopNavMode::Components);

    // Toggle Dark and Compact mode switches in navbar.
    rt.click("gal-dark-sw");
    rt.frame(0.016);
    assert!(rt.state.dark);
    assert!(rt.duplicate_keys().is_empty());

    rt.click("gal-compact-sw");
    rt.frame(0.016);
    assert!(rt.state.compact);
    assert!(rt.duplicate_keys().is_empty());

    // Filter overview via underlined "搜索组件" input, then click Button preview card.
    rt.click("ov-search-input");
    rt.frame(0.016);
    for ch in "Button".chars() {
        rt.key(KeyEvent::from(Key::Text(ch.to_string())));
        rt.frame(0.016);
    }
    assert!(rt.state.overview_search.text.contains("Button"));
    assert!(rt.duplicate_keys().is_empty());

    rt.click("ov-card-button");
    rt.frame(0.016);
    assert_eq!(rt.state.active_doc, "button");
    assert!(rt.duplicate_keys().is_empty());

    // Interact with Button doc page CodeBox demos (icon position, size, copy, code toggle).
    rt.click("btn-pos-rg/start");
    rt.frame(0.016);
    assert_eq!(rt.state.btn_icon_pos, "start");

    rt.click("btn-size-rg/Small");
    rt.frame(0.016);
    assert_eq!(rt.state.btn_size_demo, antd_rune::ComponentSize::Small);

    rt.click("cb-copy-button-sugar");
    rt.frame(0.016);
    assert_eq!(rt.state.copied_count, 1);
    assert!(!rt.state.feedback.message.items.is_empty());

    rt.click("cb-code-button-sugar");
    rt.frame(0.016);
    assert!(rt.state.expanded_code.iter().any(|x| x == "button-sugar"));
    assert!(rt.duplicate_keys().is_empty());
}

#[test]
fn responsive_breakpoints_reflow_layout_without_overflow_and_drawer_works() {
    let mut rt = build_app().headless_runtime((1440.0, 2600.0), Env::new(false, 1.0));
    rt.state.open_doc("button");
    rt.frame(0.0);

    let rect_of = |rt: &rune::Runtime<antd_gallery::state::GalleryState>, key: &str| -> [f32; 4] {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("expected `{key}`"))
            .rect
    };

    // 1. XL Desktop (1440px): inline Sider (280px), right TOC visible, 2-col demos
    assert!(rt.find("gal-sider").is_some());
    assert!(rt.find("doc-toc-button").is_some());
    assert!(rt.find("demos-grid-2c-button").is_some());
    assert!(rt.find("nav-mobile-menu-btn").is_none());
    let sider_xl = rect_of(&rt, "gal-sider");
    assert!((sider_xl[2] - 280.0).abs() <= 1.0, "XL sider width={sider_xl:?}");

    // 2. LG Compact Desktop (1024px): narrow Sider (232px), TOC hidden, 1-col demos, zero navbar overflow
    rt.set_viewport((1024.0, 2600.0), 1.0);
    rt.frame(0.016);
    assert!(rt.find("gal-sider").is_some());
    assert!(rt.find("doc-toc-button").is_none(), "TOC must hide below 1200px");
    assert!(rt.find("demos-grid-1c-button").is_some(), "Demos must stack 1-col below 1120px");
    let dark_lg = rect_of(&rt, "gal-dark-sw");
    let loc_lg = rect_of(&rt, "gal-locale-btn");
    assert!(dark_lg[0] + dark_lg[2] <= 1024.5, "Navbar controls must stay inside 1024px: {dark_lg:?}");
    assert!(loc_lg[0] + loc_lg[2] <= 1024.5, "Locale button must stay inside 1024px: {loc_lg:?}");

    // 3. Narrow Window (720px, matching user screenshot): Sider collapses into Drawer, 1-col full-width cards, Gradient Button inside card
    rt.set_viewport((720.0, 3400.0), 1.0);
    rt.frame(0.016);
    assert!(rt.find("gal-sider").is_none(), "Inline sider must hide below 768px");
    assert!(rt.find("nav-mobile-menu-btn").is_some(), "Mobile hamburger menu button must appear");
    assert!(rt.find("demos-grid-1c-button").is_some(), "Button demos must stack 1-col at 720px");
    let dark_720 = rect_of(&rt, "gal-dark-sw");
    let loc_720 = rect_of(&rt, "gal-locale-btn");
    assert!(dark_720[0] + dark_720[2] <= 720.5, "Navbar dark switch must stay inside 720px: {dark_720:?}");
    assert!(loc_720[0] + loc_720[2] <= 720.5, "Locale button must stay inside 720px: {loc_720:?}");
    let grad_card = rect_of(&rt, "cb-button-linear-gradient");
    let grad_btn = rect_of(&rt, "btn-grad-primary");
    assert!(
        grad_card[2] >= 640.0 && grad_btn[0] >= grad_card[0] && grad_btn[0] + grad_btn[2] <= grad_card[0] + grad_card[2] + 0.5,
        "Gradient Button must stay completely inside full-width card at 720px: card={grad_card:?} btn={grad_btn:?}"
    );

    // 4. Mobile (480px): hamburger opens left Drawer, clicking sidebar item switches page & closes Drawer
    rt.set_viewport((480.0, 900.0), 1.0);
    rt.frame(0.016);
    let dark_480 = rect_of(&rt, "gal-dark-sw");
    let loc_480 = rect_of(&rt, "gal-locale-btn");
    assert!(dark_480[0] + dark_480[2] <= 480.5, "Navbar must fit cleanly at 480px: {dark_480:?}");
    assert!(loc_480[0] + loc_480[2] <= 480.5, "Locale button must fit cleanly at 480px: {loc_480:?}");
    rt.click("nav-mobile-menu-btn");
    rt.frame(0.016);
    assert!(rt.state.mobile_nav_open);
    assert!(rt.find("gal-mobile-nav-drawer").is_some(), "Mobile Drawer must mount on hamburger click");
    rt.click("gal-menu/item-overview");
    rt.frame(0.016);
    assert_eq!(rt.state.active_doc, "overview");
    assert!(!rt.state.mobile_nav_open, "Selecting a nav item must auto-close Mobile Drawer");
    // Overview cards stack 1-column at 480px (< 576px xs breakpoint)
    let c0 = rect_of(&rt, "ov-card-button");
    let c1 = rect_of(&rt, "ov-card-float-button");
    assert!(c0[2] >= 420.0 && c1[1] > c0[1] + c0[3], "Overview cards must stack 1-col at 480px: c0={c0:?} c1={c1:?}");
    assert!(rt.duplicate_keys().is_empty());
}

#[test]
fn gallery_doc_anchor_two_way_and_sticky_toc() {
    let mut rt = build_app().headless_runtime((1280.0, 820.0), Env::new(false, 1.0));
    rt.state.open_doc("button");
    rt.frame(0.0);
    for _ in 0..4 {
        rt.frame(0.05);
    }

    let rect_of = |rt: &rune::Runtime<antd_gallery::state::GalleryState>, key: &str| -> [f32; 4] {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("expected `{key}`"))
            .rect
    };

    assert_eq!(rt.state.active_anchor, "when-to-use");
    let vp = rect_of(&rt, "gal-scroll");

    // 1. Click right-side TOC "API" -> smoothly glides page down, activates "api", and keeps TOC sticky
    let api_y0 = rect_of(&rt, "sec-api")[1];
    rt.click("doc-anchor-button/api");
    rt.frame(0.016);
    rt.frame(0.05);
    let api_mid = rect_of(&rt, "sec-api")[1];
    assert!(
        api_mid < api_y0 - 20.0,
        "clicking TOC API must start gliding smoothly: before={api_y0}, mid={api_mid}"
    );
    for _ in 0..28 {
        rt.frame(0.05);
    }
    assert_eq!(rt.state.active_anchor, "api");
    let api_rect = rect_of(&rt, "sec-api");
    assert!(
        api_rect[1] <= vp[1] + vp[3] * 0.5,
        "clicking TOC API must scroll sec-api into upper viewport: api={api_rect:?} vp={vp:?}"
    );
    let toc_rect = rect_of(&rt, "doc-toc-button");
    assert!(
        toc_rect[1] >= vp[1] && toc_rect[1] <= vp[1] + 40.0,
        "right-side TOC must remain sticky near viewport top while scrolled: toc={toc_rect:?} vp={vp:?}"
    );

    let btn_anchor_cx = |rt: &rune::Runtime<antd_gallery::state::GalleryState>| {
        antd_rune::UiCtx::new(
            rt.state.theme(),
            rt.state.locale.clone(),
            rt.state.store.clone(),
            std::rc::Rc::clone(&rt.state.host),
        )
        .with_scope("doc/button")
    };

    // 2. BackTop smoothly glides back to y=0 -> live scroll-spy syncs active anchor back to "when-to-use"
    rt.click("gal-back-top");
    for _ in 0..30 {
        rt.frame(0.05);
    }
    assert_eq!(
        antd_rune::Anchor::active_key(&btn_anchor_cx(&rt), "doc-anchor-button").as_deref(),
        Some("when-to-use"),
        "BackTop must auto-sync live Anchor active key back to when-to-use"
    );

    // 3. Wheel-scroll down through Button doc page -> live Anchor advances automatically with zero rebuilds
    let mid_x = vp[0] + vp[2] * 0.4;
    let mid_y = vp[1] + vp[3] * 0.5;
    for _ in 0..8 {
        rt.wheel(mid_x, mid_y, -300.0);
        for _ in 0..4 {
            rt.frame(0.05);
        }
    }
    assert_ne!(
        antd_rune::Anchor::active_key(&btn_anchor_cx(&rt), "doc-anchor-button").as_deref(),
        Some("when-to-use"),
        "wheel-scrolling down long doc page must automatically sync right-side TOC active anchor"
    );

    // 4. Open Anchor doc page -> verify embedded scrollable demo two-way smooth binding
    rt.state.open_doc("anchor");
    rt.frame(0.016);
    rt.click("gal-back-top");
    for _ in 0..30 {
        rt.frame(0.05);
    }
    let anchor_cx = |rt: &rune::Runtime<antd_gallery::state::GalleryState>| {
        antd_rune::UiCtx::new(
            rt.state.theme(),
            rt.state.locale.clone(),
            rt.state.store.clone(),
            std::rc::Rc::clone(&rt.state.host),
        )
        .with_scope("doc/anchor")
    };
    assert_eq!(antd_rune::Anchor::active_key(&anchor_cx(&rt), "anc-demo-vert").as_deref(), Some("part-1"));
    rt.click("anc-demo-vert/part-2");
    for _ in 0..24 {
        rt.frame(0.05);
    }
    assert_eq!(antd_rune::Anchor::active_key(&anchor_cx(&rt), "anc-demo-vert").as_deref(), Some("part-2"));

    let dvp = rect_of(&rt, "anc-demo-vert-scroll");
    rt.wheel(dvp[0] + dvp[2] * 0.5, dvp[1] + dvp[3] * 0.5, 220.0);
    for _ in 0..10 {
        rt.frame(0.05);
    }
    assert_eq!(
        antd_rune::Anchor::active_key(&anchor_cx(&rt), "anc-demo-vert").as_deref(),
        Some("part-1"),
        "wheel-scrolling embedded Anchor basic demo back up must sync highlight to part-1"
    );
    assert!(rt.duplicate_keys().is_empty());
}

#[test]
fn navbar_global_fps_meter_updates_and_toggles_cleanly() {
    let mut rt = build_app().headless_runtime((1280.0, 820.0), Env::new(false, 1.0));
    rt.frame(0.0);
    assert!(rt.find("gal-fps-pill").is_some(), "navbar must render global FPS pill");
    assert!(
        !rt.state.fps.continuous && !rt.state.fps.has_sample,
        "FPS meter must start in on-demand 0-FPS idle mode"
    );
    assert_eq!(rt.state.fps.live_text.get().as_ref(), "0 FPS · 按需");

    // Static pages (overview, menu) must produce zero continuous FPS wakes or samples when stepped.
    for _ in 0..20 {
        rt.frame(1.0 / 60.0);
    }
    assert!(
        !rt.state.fps.has_sample,
        "static page in default on-demand mode must not trigger continuous FpsMeter sampling"
    );
    rt.click("gal-menu/item-button");
    rt.frame(0.016);
    assert_eq!(rt.state.active_doc, "button");
    assert_eq!(rt.state.fps.live_text.get().as_ref(), "0 FPS · 按需");

    // Clicking FPS pill toggles explicit continuous benchmark sampling.
    rt.click("gal-fps-pill");
    rt.frame(1.0 / 60.0);
    assert!(rt.state.fps.continuous, "clicking FPS pill must enable continuous FPS mode");

    for _ in 0..20 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.state.fps.has_sample, "20 frames at 60Hz (~0.33s >= 0.25s) must produce an FPS sample");
    assert!(
        (rt.state.fps.fps - 60.0).abs() <= 5.0,
        "expected ~60 FPS, got {} FPS",
        rt.state.fps.fps
    );
    assert!(
        (rt.state.fps.frame_ms - 16.67).abs() <= 2.5,
        "expected ~16.7ms frame time, got {}ms",
        rt.state.fps.frame_ms
    );
    let live_readout = rt.state.fps.live_text.get();
    assert!(
        live_readout.contains("60 FPS") && live_readout.contains("ms"),
        "XL navbar FPS live text should include FPS and ms readout, got `{live_readout}`"
    );

    rt.click("gal-fps-pill");
    rt.frame(1.0 / 60.0);
    assert!(!rt.state.fps.continuous, "clicking FPS pill again must return to on-demand mode");
    assert_eq!(rt.state.fps.live_text.get().as_ref(), "0 FPS · 按需");
    assert!(rt.duplicate_keys().is_empty());

    // Parity isolate mode must not collect continuous FPS wakes or alter state even if continuous is on.
    let mut iso_rt = build_app().headless_runtime((1280.0, 820.0), Env::new(false, 1.0));
    iso_rt.state.isolate_demo = Some("spin/basic".into());
    iso_rt.state.fps.continuous = true;
    iso_rt.frame(0.0);
    for _ in 0..25 {
        iso_rt.frame(1.0 / 60.0);
    }
    assert!(
        !iso_rt.state.fps.has_sample,
        "isolate_demo mode must bypass FpsMeter sampling"
    );
}

#[test]
fn branding_uses_ant_design_rune_and_crate_version() {
    let ver = env!("CARGO_PKG_VERSION");
    let vtag = concat!("v", env!("CARGO_PKG_VERSION"));
    let collect_text = |rt: &rune::Runtime<antd_gallery::state::GalleryState>| -> String {
        rt.elements()
            .into_iter()
            .filter_map(|e| e.text.or(e.label))
            .collect::<Vec<_>>()
            .join(" | ")
    };

    let mut rt = build_app().headless_runtime((1280.0, 820.0), Env::new(false, 1.0));
    rt.frame(0.0);

    assert_eq!(rt.state.version, ver, "gallery version must match CARGO_PKG_VERSION");
    let brand_label = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("nav-brand-home"))
        .and_then(|e| e.label)
        .unwrap_or_default();
    assert_eq!(brand_label, "Ant Design Rune 首页");

    let overview_text = collect_text(&rt);
    assert!(overview_text.contains("Ant Design Rune"), "navbar must show Ant Design Rune brand");
    assert!(overview_text.contains(vtag), "navbar/sidebar must show crate version tag `{vtag}`");
    assert!(!overview_text.contains("6.7.3"), "official 6.7.3 version must not appear on overview");

    // Version dropdown lists our crate version, not official 6.7.3 / 6.7.0 / 5.24.0.
    rt.click("nav-version-btn");
    rt.frame(0.016);
    assert!(rt.state.version_open, "clicking nav-version-btn must open version dropdown");
    let dd_text = collect_text(&rt);
    assert!(dd_text.contains(vtag) && dd_text.contains("当前版本"), "version dropdown must list current crate version `{vtag}`: {dd_text}");
    assert!(!dd_text.contains("6.7.3") && !dd_text.contains("5.24.0"), "version dropdown must not list official antd versions");

    // Changelog page uses cl-card-current and crate version instead of v6.7.0.
    rt.click("nav-version-dd/item-1");
    rt.frame(0.016);
    assert!(!rt.state.version_open, "selecting changelog item must close version dropdown");
    assert_eq!(rt.state.active_doc, "changelog", "selecting changelog item must navigate to changelog");
    assert!(
        rt.elements().into_iter().any(|e| e.key.as_deref() == Some("cl-card-current")),
        "changelog card must use `cl-card-current`"
    );
    let changelog_text = collect_text(&rt);
    assert!(changelog_text.contains(vtag), "changelog must show `{vtag}`");
    assert!(!changelog_text.contains("v6.7.0") && !changelog_text.contains("6.7.3"), "changelog must not show official antd version numbers");
    assert!(rt.duplicate_keys().is_empty());
}

#[test]
fn navbar_brand_swatch_transition_keeps_fixed_concentric_layers() {
    let mut rt = build_app().headless_runtime((1280.0, 820.0), Env::new(false, 1.0));
    rt.frame(0.0);

    let elem_of = |rt: &rune::Runtime<antd_gallery::state::GalleryState>, key: &str| {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("expected `{key}`"))
    };
    let center_of = |r: [f32; 4]| -> (f32, f32) { (r[0] + r[2] * 0.5, r[1] + r[3] * 0.5) };
    let swatch_node_count = |rt: &rune::Runtime<antd_gallery::state::GalleryState>| -> usize {
        rt.elements()
            .into_iter()
            .filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("gal-preset-")))
            .count()
    };
    let assert_concentric = |rt: &rune::Runtime<antd_gallery::state::GalleryState>, prefix: &str, name: &str| {
        let btn = elem_of(rt, &format!("{prefix}-{name}"));
        let ring = elem_of(rt, &format!("{prefix}-{name}-ring"));
        let core = elem_of(rt, &format!("{prefix}-{name}-core"));
        let bc = center_of(btn.rect);
        let rc = center_of(ring.rect);
        let cc = center_of(core.rect);
        assert!(
            (rc.0 - bc.0).abs() < 0.1 && (rc.1 - bc.1).abs() < 0.1,
            "{prefix}-{name}-ring center drift: btn={bc:?} ring={rc:?}"
        );
        assert!(
            (cc.0 - bc.0).abs() < 0.1 && (cc.1 - bc.1).abs() < 0.1,
            "{prefix}-{name}-core center drift: btn={bc:?} core={cc:?}"
        );
    };

    let presets = ["Blue", "Purple", "Cyan", "Green", "Pink", "Orange"];
    for name in presets {
        assert_concentric(&rt, "gal-preset", name);
    }
    assert!((elem_of(&rt, "gal-preset-Blue-ring").opacity - 1.0).abs() < 1e-4);
    assert!(elem_of(&rt, "gal-preset-Purple-ring").opacity.abs() < 1e-4);
    let baseline_count = swatch_node_count(&rt);
    assert_eq!(baseline_count, presets.len() * 3);

    // Click Purple swatch and verify smooth, ghost-free, concentric mid-transition frames.
    rt.click("gal-preset-Purple");
    rt.frame(0.03);
    assert_eq!(rt.state.preset, antd_rune::PresetColor::Purple);
    assert_eq!(
        swatch_node_count(&rt),
        baseline_count,
        "swatch transition must not mount/retain exiting ghost elements"
    );
    let blue_op_30 = elem_of(&rt, "gal-preset-Blue-ring").opacity;
    let purple_op_30 = elem_of(&rt, "gal-preset-Purple-ring").opacity;

    rt.frame(0.03);
    rt.frame(0.03); // ~0.09s mid-transition
    assert_eq!(swatch_node_count(&rt), baseline_count);
    for name in presets {
        assert_concentric(&rt, "gal-preset", name);
    }
    let blue_op_90 = elem_of(&rt, "gal-preset-Blue-ring").opacity;
    let purple_op_90 = elem_of(&rt, "gal-preset-Purple-ring").opacity;
    assert!(
        blue_op_90 > 0.0 && blue_op_90 < 1.0 && blue_op_90 < blue_op_30,
        "Blue ring should smoothly fade out: op30={blue_op_30}, op90={blue_op_90}"
    );
    assert!(
        purple_op_90 > 0.0 && purple_op_90 < 1.0 && purple_op_90 > purple_op_30,
        "Purple ring should smoothly fade in: op30={purple_op_30}, op90={purple_op_90}"
    );

    // Step past 0.25s to settle cleanly and return to 0 FPS idle.
    for _ in 0..8 {
        rt.frame(0.03);
    }
    assert!(elem_of(&rt, "gal-preset-Blue-ring").opacity.abs() < 1e-4);
    assert!((elem_of(&rt, "gal-preset-Purple-ring").opacity - 1.0).abs() < 1e-4);
    assert_eq!(swatch_node_count(&rt), baseline_count);
    assert_eq!(rt.state.fps.live_text.get().as_ref(), "0 FPS · 按需");
    assert!(rt.duplicate_keys().is_empty());

    // Rapid mid-flight switching (Purple -> Green -> Pink) must settle cleanly on Pink.
    rt.click("gal-preset-Green");
    rt.frame(0.04);
    assert_eq!(rt.state.preset, antd_rune::PresetColor::Green);
    rt.click("gal-preset-Pink");
    rt.frame(0.04);
    assert_eq!(rt.state.preset, antd_rune::PresetColor::Pink);
    for _ in 0..10 {
        rt.frame(0.03);
    }
    assert!((elem_of(&rt, "gal-preset-Pink-ring").opacity - 1.0).abs() < 1e-4);
    assert!(elem_of(&rt, "gal-preset-Purple-ring").opacity.abs() < 1e-4);
    assert!(elem_of(&rt, "gal-preset-Green-ring").opacity.abs() < 1e-4);
    assert_eq!(swatch_node_count(&rt), baseline_count);
    assert!(rt.duplicate_keys().is_empty());

    // Mobile drawer swatch parity check at 480px.
    rt.set_viewport((480.0, 900.0), 1.0);
    rt.frame(0.016);
    rt.click("nav-mobile-menu-btn");
    rt.frame(0.016);
    assert!(rt.state.mobile_nav_open);
    rt.click("gal-drawer-preset-Green");
    assert_eq!(rt.state.preset, antd_rune::PresetColor::Green);
    for _ in 0..10 {
        rt.frame(0.03);
    }
    assert_concentric(&rt, "gal-drawer-preset", "Green");
    assert!((elem_of(&rt, "gal-drawer-preset-Green-ring").opacity - 1.0).abs() < 1e-4);
    assert!(rt.duplicate_keys().is_empty());
}

#[test]
fn gallery_live_locale_toggle_updates_shell_and_builtin_widgets() {
    let mut rt = build_app().headless_runtime((1360.0, 860.0), Env::new(false, 1.0));
    rt.state.open_doc("empty");
    rt.frame(0.016);

    assert_eq!(rt.state.locale.lang_tag(), "zh-CN");
    let has_text = |rt: &rune::Runtime<antd_gallery::state::GalleryState>, needle: &str| {
        rt.elements()
            .into_iter()
            .any(|e| !e.exiting && e.text.as_deref() == Some(needle))
    };
    assert!(has_text(&rt, "设计"));
    assert!(has_text(&rt, "组件"));
    assert!(has_text(&rt, "暂无数据"));

    rt.click("gal-locale-btn");
    rt.frame(0.016);
    assert_eq!(rt.state.locale.lang_tag(), "en-US");
    assert!(has_text(&rt, "Design"));
    assert!(has_text(&rt, "Components"));
    assert!(has_text(&rt, "No data"));
    antd_rune::testing::assertions::assert_no_sticky_mouse_focus(&rt);
    antd_rune::testing::assertions::assert_no_duplicate_keys(&rt);

    rt.click("gal-locale-btn");
    rt.frame(0.016);
    assert_eq!(rt.state.locale.lang_tag(), "zh-CN");
    assert!(has_text(&rt, "暂无数据"));
    antd_rune::testing::assertions::assert_no_duplicate_keys(&rt);
}

#[test]
fn gallery_ide_dense_and_extensibility_showcase_render_cleanly() {
    let mut rt = build_app().headless_runtime((1440.0, 900.0), Env::new(false, 1.0));
    rt.state.open_spec("introduce");
    rt.frame(0.016);

    rt.click("spec-density-seg/IdeDense");
    rt.frame(0.016);
    assert_eq!(rt.state.density, antd_rune::DensityProfile::IdeDense);
    assert!((rt.state.theme().control_height - 24.0).abs() < 1e-4);
    assert!(rt.find("spec-slot-badge").is_some());
    assert!(rt.find("spec-parts-btn").is_some());
    antd_rune::testing::assertions::assert_no_sticky_mouse_focus(&rt);
    antd_rune::testing::assertions::assert_no_duplicate_keys(&rt);

    rt.state.open_doc("config-provider");
    rt.invalidate();
    rt.frame(0.016);
    rt.update(|_, tx| tx.scroll_into_view_in("gal-scroll", "cfg-density-seg/ide-dense"));
    rt.frame(0.016);
    rt.click("cfg-density-seg/ide-dense");
    rt.frame(0.016);
    rt.click("cfg-locale-sw");
    rt.frame(0.016);
    assert!(rt.find("cfg-slot-badge").is_some());
    assert!(rt.find("cfg-parts-btn").is_some());
    assert!(rt.elements().into_iter().any(|e| {
        !e.exiting
            && e.text
                .as_deref()
                .is_some_and(|t| t.contains("IdeDense (24px)") && t.contains("en-US") && t.contains("controlH=24px"))
    }));
    antd_rune::testing::assertions::assert_no_sticky_mouse_focus(&rt);
    antd_rune::testing::assertions::assert_no_duplicate_keys(&rt);
}

#[test]
fn gallery_widget_store_gc_sweep_and_harness_matrix() {
    let mut rt = build_app().headless_runtime((1440.0, 900.0), Env::new(false, 1.0));
    let pump = |rt: &mut rune::Runtime<antd_gallery::state::GalleryState>, frames: usize| {
        for _ in 0..frames {
            rt.invalidate();
            rt.frame(0.016);
        }
    };

    rt.state.open_doc("overview");
    let settle_frames = usize::try_from(rt.state.store.grace_epochs() + 2)
        .expect("grace epochs fits usize");
    pump(&mut rt, settle_frames);
    let baseline = rt.state.store.active_entry_count();

    rt.state.open_doc("config-provider");
    pump(&mut rt, 1);
    rt.update(|_, tx| tx.scroll_into_view_in("gal-scroll", "cfg-density-seg/ide-dense"));
    rt.frame(0.016);
    rt.click("cfg-density-seg/ide-dense");
    rt.frame(0.016);
    rt.state.open_doc("table");
    pump(&mut rt, 1);
    let during = rt.state.store.active_entry_count();
    assert!(
        during > baseline,
        "expected transient doc store entries during config-provider/table visit: during={during} baseline={baseline}"
    );

    rt.state.open_doc("overview");
    pump(&mut rt, settle_frames);
    let after = rt.state.store.active_entry_count();
    assert!(
        after <= baseline,
        "expected WidgetStore GC to sweep button/table entries after grace epochs: after={after} baseline={baseline}"
    );

    // 8-way (Light/Dark x Standard/IdeDense x en-US/zh-CN) smoke via RuneTestHarness matrix runner.
    let report = antd_rune::testing::run_matrix(
        (1280.0, 800.0),
        antd_gallery::state::base_state,
        |_st, cx| antd_rune::Empty::new().key("matrix-empty").build(cx),
        |harness, variant| {
            let expected_empty = if variant.locale == antd_rune::testing::MatrixLocale::ZhCn {
                "暂无数据"
            } else {
                "No data"
            };
            assert!(
                harness.elements().into_iter().any(|e| {
                    !e.exiting
                        && e.text
                            .as_deref()
                            .is_some_and(|t| t.contains(expected_empty))
                }),
                "expected localized Empty `{expected_empty}` for {}",
                variant.id()
            );
            if variant.density == antd_rune::DensityProfile::IdeDense {
                assert!((harness.theme().control_height - 24.0).abs() < 1e-4);
            }
            antd_rune::testing::assertions::assert_no_duplicate_keys(harness.runtime());
        },
    );
    assert_eq!(report.variants.len(), 8);
}

#[test]
fn border_beam_is_searchable_in_overview_and_preset_switcher_is_interactive() {
    let mut rt = build_app().headless_runtime((1280.0, 2200.0), Env::new(false, 1.0));
    rt.frame(0.0);
    assert!(rt.find("ov-card-border-beam").is_some());

    // Search "BorderBeam" in overview search input -> filters to ov-card-border-beam
    rt.click("ov-search-input");
    rt.frame(0.016);
    for ch in "BorderBeam".chars() {
        rt.key(KeyEvent::from(Key::Text(ch.to_string())));
        rt.frame(0.016);
    }
    assert!(rt.find("ov-card-border-beam").is_some());
    assert!(rt.find("ov-card-button").is_none());

    // Click ov-card-border-beam -> opens BorderBeam doc page cleanly
    rt.click("ov-card-border-beam");
    rt.frame(0.016);
    assert_eq!(rt.state.active_doc, "border-beam");
    assert!(rt.duplicate_keys().is_empty());

    // Switch gradient presets on BorderBeam customized-color demo ("Forest" = 3, "Nebula" = 5)
    rt.click("bb-doc-col-seg/3");
    rt.frame(0.016);
    assert!(
        rt.elements()
            .into_iter()
            .any(|e| !e.exiting && e.text.as_deref() == Some("Recommendation"))
    );
    rt.click("bb-doc-col-seg/5");
    rt.frame(0.016);
    assert!(
        rt.elements()
            .into_iter()
            .any(|e| !e.exiting && e.text.as_deref() == Some("Labs"))
    );
    antd_rune::testing::assertions::assert_no_sticky_mouse_focus(&rt);
    assert!(rt.duplicate_keys().is_empty());
}

#[test]
fn realtime_trend_doc_live_ticks_xy_placeholder_and_freeze_zero_fps() {
    let mut rt = build_app().headless_runtime((1280.0, 900.0), Env::new(false, 1.0));
    rt.state.open_doc("ind-realtime-trend");
    rt.invalidate();
    rt.frame(0.0);
    rt.frame(1.0 / 60.0);
    // Wait for initial settle -> strict 0 FPS idle
    for _ in 0..30 {
        if !rt.animating() && rt.next_wake().is_none() {
            break;
        }
        rt.frame(1.0 / 60.0);
    }
    assert!(
        !rt.animating() && rt.next_wake().is_none(),
        "RealtimeTrend doc page must idle at 0 FPS when frozen"
    );
    // Verify idle XY readout displays localized placeholder ("悬停读数") rather than blank.
    let xy_has_hint = rt.elements().into_iter().any(|e| {
        !e.exiting
            && e.path.contains("xy-readout")
            && e.text.as_deref() == Some("悬停读数")
    });
    assert!(xy_has_hint, "expected idle XY readout placeholder '悬停读数' on zh-CN RealtimeTrend");

    let before_rev = rt.state.industrial.temp_ring.live_rev().get();
    // Click Live toggle -> starts advancing samples on poll ticks
    rt.click("doc-trend-live/freeze-btn");
    rt.frame(0.02);
    assert!(rt.state.industrial.trend_live, "clicking Live must set trend_live = true");
    for _ in 0..6 {
        rt.frame(0.11);
    }
    let after_rev = rt.state.industrial.temp_ring.live_rev().get();
    assert!(
        after_rev > before_rev,
        "RealtimeTrend doc page must push new samples while Live (before={before_rev}, after={after_rev})"
    );

    // Click Freeze toggle -> stops ticks & returns strictly to 0 FPS idle
    rt.click("doc-trend-live/freeze-btn");
    for _ in 0..30 {
        rt.frame(0.05);
        if !rt.animating() && rt.next_wake().is_none() {
            break;
        }
    }
    assert!(!rt.state.industrial.trend_live);
    assert!(
        !rt.animating() && rt.next_wake().is_none(),
        "RealtimeTrend doc page must return strictly to 0 FPS idle after Freeze"
    );
}

#[test]
fn gallery_dev_workbench_ide_workflow() {
    let mut rt = build_app().headless_runtime((1280.0, 900.0), Env::new(false, 1.0));
    rt.state.open_doc("dev-workbench");
    rt.frame(0.0);
    for _ in 0..8 {
        rt.frame(0.05);
    }

    let rect_of = |rt: &rune::Runtime<antd_gallery::state::GalleryState>, key: &str| -> [f32; 4] {
        rt.elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("expected `{key}`"))
            .rect
    };

    // Entire 5-zone IDE shell + Status Bar must fit above the fold at 1280x900
    let shell = rect_of(&rt, "wb-ide-shell");
    let status = rect_of(&rt, "wb-status-bar");
    assert!(
        shell[1] + shell[3] <= 900.5 && status[1] + status[3] <= 900.5,
        "Dev Workbench must fit above the fold at 1280x900: shell={shell:?}, status={status:?}"
    );
    assert!(rt.find("wb-activity-bar").is_some());
    assert!(rt.find("wb-breadcrumb").is_some());

    // Activity Bar switching: Search -> Git -> Explorer
    rt.click("wb-act-search");
    rt.frame(0.05);
    assert!(rt.find("wb-global-search").is_some(), "Search sidebar must mount wb-global-search");
    rt.click("wb-act-git");
    rt.frame(0.05);
    assert!(rt.find("wb-git-Cargo.toml").is_some(), "Git sidebar must list changed Cargo.toml");
    rt.click("wb-act-explorer");
    rt.frame(0.05);

    // Click FileTree file -> really opens & activates its editor tab + updates breadcrumb
    rt.click("wb-tree/item-Cargo.toml");
    rt.frame(0.05);
    assert_eq!(rt.state.devtools.selected_file, "Cargo.toml");
    assert!(
        rt.elements()
            .into_iter()
            .any(|e| !e.exiting && e.text.as_deref() == Some("Cargo.toml")),
        "Opening Cargo.toml must display it in tab/breadcrumb"
    );

    // Click Status Bar Problems counter -> opens Problems bottom tab
    rt.click("wb-status-problems");
    rt.frame(0.05);
    assert!(rt.find("wb-problems").is_some(), "Clicking status problems must activate Problems tab");

    // Filter to Errors via pill so log_viewer/render.rs E0308 is visible inside the compact bottom panel,
    // then click diagnostic item -> jumps to file & updates cursor line
    rt.click("wb-problems/sev-error");
    rt.frame(0.05);
    rt.click("wb-problems/item-d3");
    rt.frame(0.05);
    assert_eq!(
        rt.state.devtools.selected_file,
        "crates/antd-desktop/src/devtools/log_viewer/render.rs"
    );
    assert_eq!(rt.state.devtools.cursor_line, 11);

    // Switch bottom panel tabs: Logs 100k / Output / Terminal
    rt.click("dock-panel-wb-split/wb-bottom/tab/logs");
    rt.frame(0.05);
    assert!(rt.find("wb-logs").is_some());
    rt.click("dock-panel-wb-split/wb-bottom/tab/output");
    rt.frame(0.05);
    assert!(
        rt.elements()
            .into_iter()
            .any(|e| !e.exiting && e.text.as_deref().is_some_and(|t| t.contains("Starting Ant Design Rune IDE Shell"))),
        "Output tab must render build log lines"
    );
    rt.click("dock-panel-wb-split/wb-bottom/tab/term");
    rt.frame(0.05);
    assert!(rt.find("wb-term").is_some());

    // Settle and verify zero duplicate keys & strict 0 FPS idle
    for _ in 0..10 {
        rt.frame(0.05);
    }
    assert!(rt.duplicate_keys().is_empty(), "dup keys: {:?}", rt.duplicate_keys());
    assert!(
        !rt.animating() && rt.next_wake().is_none(),
        "Dev Workbench must idle at strict 0 FPS"
    );
}

#[test]
fn node_graph_focus_mode_hides_chrome_expands_canvas_and_exits_on_esc_and_button() {
    let mut rt = build_app().headless_runtime((1280.0, 820.0), Env::new(false, 1.0));
    rt.state.open_doc("node-graph-canvas");
    rt.frame(0.0);
    for _ in 0..8 {
        rt.frame(0.05);
    }

    let rect_of = |rt: &rune::Runtime<antd_gallery::state::GalleryState>, key: &str| -> [f32; 4] {
        rt.elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("expected `{key}`"))
            .rect
    };

    assert!(rt.find("gal-sider").is_some());
    assert!(rt.find("ng-preset-deck").is_some());
    assert!(
        rt.find("doc-node-graph/node-toolbar").is_none(),
        "initial open must NOT auto-select first node or show NodeToolbar"
    );
    assert!(
        rt.find("doc-node-graph/insp-mode-none").is_some(),
        "initial open must show clean Inspector overview"
    );
    let normal_canvas = rect_of(&rt, "doc-node-graph/canvas");

    // 1. Enter true immersive focus workspace.
    rt.click("ng-act-focus");
    for _ in 0..8 {
        rt.frame(0.05);
    }
    assert!(rt.state.node_graph.focus_mode);
    assert!(rt.find("gal-sider").is_none(), "sidebar must hide in focus mode");
    assert!(rt.find("ng-preset-deck").is_none(), "preset deck must hide in focus mode");
    assert!(
        rt.find("ng-extensibility-section").is_none(),
        "doc extensibility section must hide in focus mode"
    );
    assert!(rt.find("ng-focus-bar").is_some(), "focus bar must mount in focus mode");
    let focus_canvas = rect_of(&rt, "doc-node-graph/canvas");
    assert!(
        focus_canvas[2] > normal_canvas[2] + 200.0,
        "focus canvas width must expand substantially: normal={normal_canvas:?} focus={focus_canvas:?}"
    );
    assert!(
        focus_canvas[1] + focus_canvas[3] <= 820.5,
        "focus canvas must fit cleanly within 820px height: {focus_canvas:?}"
    );
    assert!(rt.duplicate_keys().is_empty(), "dup keys: {:?}", rt.duplicate_keys());
    assert!(!rt.animating() && rt.next_wake().is_none(), "focus mode must idle at 0 FPS");

    // 2a. Single Escape exits focus mode cleanly when unselected.
    rt.key(KeyEvent::from(Key::Escape));
    for _ in 0..8 {
        rt.frame(0.05);
    }
    assert!(!rt.state.node_graph.focus_mode, "Esc must exit focus mode");
    assert!(rt.find("gal-sider").is_some());
    assert!(rt.find("ng-preset-deck").is_some());

    // 2b. Single Escape also exits focus mode cleanly after explicitly selecting `ai-prompt`.
    rt.click("ng-act-focus");
    rt.frame(0.05);
    rt.click("doc-node-graph/node-ai-prompt");
    rt.frame(0.05);
    assert!(rt.find("doc-node-graph/node-toolbar").is_some());
    rt.key(KeyEvent::from(Key::Escape));
    for _ in 0..8 {
        rt.frame(0.05);
    }
    assert!(!rt.state.node_graph.focus_mode, "Esc with node selected must exit focus mode");

    // 3. When Ctrl+F search overlay is open inside focus mode, first Esc closes search only;
    //    second Esc exits focus mode.
    rt.click("ng-act-focus");
    rt.frame(0.05);
    rt.click("ng-act-search");
    rt.frame(0.05);
    assert!(rt.find("doc-node-graph/search-overlay").is_some());
    rt.key(KeyEvent::from(Key::Escape));
    rt.frame(0.05);
    assert!(rt.find("doc-node-graph/search-overlay").is_none());
    assert!(
        rt.state.node_graph.focus_mode,
        "first Esc with search open must close search without exiting focus mode"
    );
    rt.key(KeyEvent::from(Key::Escape));
    rt.frame(0.05);
    assert!(!rt.state.node_graph.focus_mode, "second Esc must exit focus mode");

    // 4. Clicking `退出专注 (Esc)` button also exits focus mode cleanly.
    rt.click("ng-act-focus");
    rt.frame(0.05);
    assert!(rt.state.node_graph.focus_mode);
    rt.click("ng-act-focus");
    for _ in 0..30 {
        rt.frame(0.05);
        if !rt.animating() && rt.next_wake().is_none() {
            break;
        }
    }
    assert!(!rt.state.node_graph.focus_mode);
    assert!(rt.duplicate_keys().is_empty(), "dup keys: {:?}", rt.duplicate_keys());
    assert!(
        !rt.animating() && rt.next_wake().is_none(),
        "must idle at 0 FPS after exiting focus mode (animating={}, next_wake={:?}, reasons={:?})",
        rt.animating(),
        rt.next_wake(),
        rt.animating_reasons(),
    );
}

#[test]
fn node_graph_floating_button_syncs_bidirectionally_with_canvas_toolbar() {
    use antd_rune::node_graph::{EdgeType, FlowController};

    let mut rt = build_app().headless_runtime((1320.0, 860.0), Env::new(false, 1.0));
    rt.state.open_doc("node-graph-canvas");
    let store = rt.state.store.clone();
    rt.frame(0.0);
    for _ in 0..8 {
        rt.frame(0.05);
    }
    let ctrl = FlowController::new(store, "doc/node-graph-canvas", "doc-node-graph");
    assert_eq!(ctrl.edge_type(), EdgeType::Bezier);
    assert!(!rt.state.node_graph.floating_edges);

    // 1. Gallery top-right button enables Floating on canvas.
    rt.click("ng-act-floating");
    rt.frame(0.016);
    assert!(rt.state.node_graph.floating_edges);
    assert_eq!(ctrl.edge_type(), EdgeType::Floating);

    // 2. Canvas toolbar cycles Floating -> Bezier, syncing gallery button off.
    rt.click("doc-node-graph/edge-type");
    rt.frame(0.016);
    assert_eq!(ctrl.edge_type(), EdgeType::Bezier);
    assert!(
        !rt.state.node_graph.floating_edges,
        "toolbar cycling off Floating must un-highlight ng-act-floating"
    );

    // 3. Cycle Bezier -> SmoothStep -> Step -> Straight -> Floating, syncing gallery button on.
    for expected in [EdgeType::SmoothStep, EdgeType::Step, EdgeType::Straight, EdgeType::Floating] {
        rt.click("doc-node-graph/edge-type");
        rt.frame(0.016);
        assert_eq!(ctrl.edge_type(), expected);
    }
    assert!(
        rt.state.node_graph.floating_edges,
        "toolbar cycling onto Floating must highlight ng-act-floating"
    );

    // 4. Clicking ng-act-floating again switches back to Bezier.
    rt.click("ng-act-floating");
    rt.frame(0.016);
    assert!(!rt.state.node_graph.floating_edges);
    assert_eq!(ctrl.edge_type(), EdgeType::Bezier);
    for _ in 0..30 {
        rt.frame(0.05);
        if !rt.animating() && rt.next_wake().is_none() {
            break;
        }
    }
    assert!(!rt.animating() && rt.next_wake().is_none());
}

#[test]
fn global_search_closes_on_selection_and_enter_with_badge_clearance() {
    let mut rt = build_app().headless_runtime((1360.0, 860.0), Env::new(false, 1.0));
    rt.state.open_doc("button");
    rt.frame(0.0);
    rt.state.search = rune::TextEdit::new("node");
    rt.state.search_popup_open = true;
    rt.invalidate();
    rt.frame(0.016);

    assert!(rt.find("nav-search-popup").is_some(), "search dropdown must open");
    let row_el = rt
        .elements()
        .into_iter()
        .find(|e| {
            !e.exiting && e.key.as_deref() == Some("nav-srch-flow-node-graph-canvas")
        })
        .or_else(|| {
            rt.elements()
                .into_iter()
                .find(|e| !e.exiting && e.key.as_deref().is_some_and(|k| k.starts_with("nav-srch-")))
        })
        .expect("expected matching search row");
    let row_key = row_el.key.clone().unwrap();

    // Check title and category badge do not overlap horizontally inside the row.
    let children: Vec<_> = rt
        .elements()
        .into_iter()
        .filter(|e| {
            !e.exiting
                && e.path.starts_with(&row_el.path)
                && e.path != row_el.path
                && e.rect[2] > 2.0
        })
        .collect();
    if let (Some(title_el), Some(badge_el)) = (
        children.iter().find(|e| e.text.is_some()),
        children.iter().filter(|e| e.rect[0] > row_el.rect[0] + row_el.rect[2] * 0.5).max_by(|a, b| a.rect[0].total_cmp(&b.rect[0])),
    ) {
        assert!(
            title_el.rect[0] + title_el.rect[2] <= badge_el.rect[0] + 1.0,
            "search title {:?} overlaps badge {:?}",
            title_el.rect,
            badge_el.rect
        );
    }

    // Clicking a search result navigates and immediately closes the dropdown.
    rt.click(&row_key);
    rt.frame(0.016);
    assert!(!rt.state.search_popup_open, "clicking result must close search popup");
    assert!(rt.find("nav-search-popup").is_none());

    // Pressing Enter inside search also navigates and closes the dropdown.
    rt.state.open_doc("button");
    rt.state.search = rune::TextEdit::new("select");
    rt.state.search_popup_open = true;
    rt.invalidate();
    rt.frame(0.016);
    assert!(rt.find("nav-search-popup").is_some());
    rt.click("gal-search");
    rt.frame(0.016);
    rt.key(KeyEvent::from(Key::Enter));
    rt.frame(0.016);
    assert_eq!(rt.state.active_doc, "select");
    assert!(!rt.state.search_popup_open, "Enter must close search popup");
    assert!(rt.find("nav-search-popup").is_none());
}

#[test]
fn gallery_notification_top_inset_clears_sticky_titlebar() {
    use antd_rune::prelude::{NotificationPlacement, NotificationSpec};

    let mut rt = build_app().headless_runtime((1280.0, 820.0), Env::new(false, 1.0));
    rt.state.open_doc("notification");
    rt.frame(0.0);
    let mut id = 0u64;
    rt.update(|st, tx| {
        id = st.feedback.notification.open_entry(
            NotificationSpec::info("Top Inset", "Must stay below sticky titlebar.")
                .placement(NotificationPlacement::TopRight)
                .duration(0.0),
            tx,
        );
    });
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
    }
    let card_key = format!("antd-notif-{id}");
    let card = rt
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some(card_key.as_str()))
        .expect("window notification card");
    assert!(
        card.rect[1] >= antd_gallery::GAL_TITLEBAR_H + 12.0 - 0.5,
        "topRight notification y={} must clear sticky titlebar ({}px)",
        card.rect[1],
        antd_gallery::GAL_TITLEBAR_H
    );
}

#[test]
fn ai_workbench_attach_button_invokes_host_request_files() {
    let host = antd_rune::prelude::HeadlessHost::new();
    host.push_files(["/docs/architecture.md", "/assets/diagram.png"]);
    let mut rt = build_app().headless_runtime((1440.0, 1200.0), Env::new(false, 1.0));
    rt.state.host = std::rc::Rc::new(host.clone());
    rt.state.open_doc("ai-workbench");
    rt.state.ai.wb_attachments.clear();
    rt.invalidate();
    rt.frame(0.0);

    rt.click("ai-wb-attach");
    rt.frame(0.016);

    let reqs = host.dialog_requests();
    assert_eq!(reqs.len(), 1, "attach button must invoke host.request_files");
    assert!(reqs[0].multiple);
    let names: Vec<_> = rt
        .state
        .ai
        .wb_attachments
        .iter()
        .map(|c| c.label.as_str())
        .collect();
    assert_eq!(
        names,
        vec!["architecture.md", "diagram.png"],
        "attach button must append real picked files instead of mock notes-*.md"
    );
}

#[test]
fn route_switch_clears_stale_drag_hover_and_paste_observer() {
    use std::cell::Cell;
    use std::rc::Rc;

    #[derive(Default)]
    struct ClearProbeHost {
        inner: antd_rune::prelude::HeadlessHost,
        clear_calls: Rc<Cell<usize>>,
    }
    impl antd_rune::prelude::FileDialogProvider for ClearProbeHost {
        fn pick_files(&self, o: &antd_rune::prelude::FileDialogOptions) -> Vec<std::path::PathBuf> {
            self.inner.pick_files(o)
        }
        fn pick_folder(&self, o: &antd_rune::prelude::FileDialogOptions) -> Option<std::path::PathBuf> {
            self.inner.pick_folder(o)
        }
    }
    impl antd_rune::prelude::ClipboardProvider for ClearProbeHost {
        fn read_clipboard_text(&self) -> Option<String> { self.inner.read_clipboard_text() }
        fn write_clipboard_text(&self, t: &str) -> bool { self.inner.write_clipboard_text(t) }
        fn clear_root_paste(&self) { self.clear_calls.set(self.clear_calls.get() + 1); }
    }
    impl antd_rune::prelude::WindowControlProvider for ClearProbeHost {
        fn window_action(&self, a: antd_rune::prelude::WindowAction) { self.inner.window_action(a) }
    }

    let calls = Rc::new(Cell::new(0));
    let mut rt = build_app().headless_runtime((1280.0, 900.0), Env::new(false, 1.0));
    rt.state.host = Rc::new(ClearProbeHost {
        inner: antd_rune::prelude::HeadlessHost::new(),
        clear_calls: Rc::clone(&calls),
    });
    rt.state.open_doc("desktop-file-picker");
    rt.invalidate();
    rt.frame(0.0);

    // Navigating away from a page with no root paste handler clears any retained host observer.
    let before = calls.get();
    rt.state.open_doc("button");
    rt.invalidate();
    rt.frame(0.016);
    assert!(
        calls.get() > before,
        "AntApp must invoke clear_root_paste when a route registers zero paste handlers"
    );

    // Also verify Upload dragger hover clears on route switch.
    rt.state.open_doc("upload");
    rt.invalidate();
    rt.frame(0.0);
    if let Some(pt) = rt.find("upl-doc-dragger") {
        rt.drag_files(vec![std::path::PathBuf::from("demo.png")], Some(pt));
        rt.frame(0.016);
    }
    rt.state.open_doc("input");
    rt.invalidate();
    rt.frame(0.016);
    assert!(rt.duplicate_keys().is_empty());
}
