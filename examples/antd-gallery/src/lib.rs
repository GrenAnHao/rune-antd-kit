//! 1:1 Official Ant Design v6.7.3 Documentation & 71-Component Overview Site (`antd-gallery`).

#![forbid(unsafe_code)]

pub mod catalog;
pub mod code_box;
pub mod desktop_docs;
pub mod dev_knobs;
pub mod docs;
pub mod fps;
pub mod miniatures;
pub mod miniatures_desktop;
pub mod miniatures_display;
pub mod navbar;
pub mod official_covers;
pub mod overview_page;
pub mod signal_docs;
pub mod spec_pages;
pub mod state;

use std::rc::Rc;

use antd_rune::prelude::*;
use antd_rune::primitives::overlay_scrollbar::{
    OverlayScrollBarInsets, OverlayScrollBarStyle, ScrollBarConfig, ScrollBarVisibility,
    build_scrollbar_track, get_or_init_handles,
};
use rune::{AppSpec, Cx, El, ScrollSpec, col};

use catalog::{ALL_COMPONENTS, CATEGORY_GROUPS, SPEC_PAGES};
use desktop_docs::DESKTOP_SUITES;
use signal_docs::SIGNAL_SUITES;
use state::{GalleryShellLocale, GalleryState, TopNavMode, SCENES, base_state, init_state};

pub const APP_BRAND: &str = "Ant Design Rune";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const APP_VERSION_TAG: &str = concat!("v", env!("CARGO_PKG_VERSION"));
pub const GAL_TITLEBAR_H: f32 = 36.0;

/// Collects `(slug, id, title)` for every `CodeBoxSpec` demo across all 71 component pages.
pub fn collect_all_demos() -> Vec<(String, String, String)> {
    let s = base_state();
    let theme = s.theme().with_viewport_size(1280.0, 820.0);
    let cx = UiCtx::new(
        theme,
        s.locale.clone(),
        s.store.clone(),
        Rc::clone(&s.host),
    );
    code_box::begin_demo_capture();
    for comp in &ALL_COMPONENTS {
        let doc_cx = cx.with_scope(&format!("doc/{}", comp.slug));
        let _ = docs::render_component_doc(comp.slug, &s, &doc_cx);
    }
    for suite in &DESKTOP_SUITES {
        let desk_cx = cx.with_scope(&format!("doc/{}", suite.slug));
        let _ = docs::render_component_doc(suite.slug, &s, &desk_cx);
    }
    for suite in &SIGNAL_SUITES {
        let sig_cx = cx.with_scope(&format!("doc/{}", suite.slug));
        let _ = docs::render_component_doc(suite.slug, &s, &sig_cx);
    }
    code_box::take_demo_capture()
}

pub fn view(s: &GalleryState, cx: &mut Cx<GalleryState>) -> El {
    let win_sz = cx.window_size();
    let page_w = (win_sz.0 - s.knobs.side_room()).max(320.0);
    let page_h = (win_sz.1 - if s.isolate_demo.is_some() { 0.0 } else { GAL_TITLEBAR_H }).max(240.0);
    let theme = s.theme().with_viewport_size(page_w, page_h);
    let scr = theme.screens();
    let is_mobile = scr.is_mobile();
    configure_cx(cx, &theme);
    let ui_ctx = UiCtx::new(
        theme,
        s.locale.clone(),
        s.store.clone(),
        Rc::clone(&s.host),
    )
    .with_window_key_opt(cx.window_key());
    let ui = &ui_ctx;
    let theme = ui.theme();
    let shell_loc = ui.locale_ext::<GalleryShellLocale>();

    s.feedback.render(
        ui,
        |st: &mut GalleryState, id| st.feedback.message.dismiss(id),
        |st: &mut GalleryState, id| st.feedback.notification.dismiss(id),
        |st: &mut GalleryState, _| st.feedback.close_modal(),
    );
    antd_rune::desktop::ConfettiCannon::mount_global(ui);

    if s.isolate_demo.is_some() {
        cx.set_titlebar(rune::Titlebar::new(GAL_TITLEBAR_H).controls(false));
        let iso_slug = s.active_doc.as_str();
        let doc_cx = ui.with_scope(&format!("doc/{iso_slug}"));
        let stage = docs::render_component_doc(iso_slug, s, &doc_cx);
        let root = AntApp::new(stage).build(ui);
        #[cfg(feature = "dev-knobs")]
        let root = if s.knobs.side_room() > 0.0 {
            dev_knobs::wrap_side(root, &s.knobs, theme.dark, |st: &mut GalleryState| {
                &mut st.knobs.inner
            })
        } else {
            root
        };
        return root;
    }

    // 1. Top 64px Official Ant Design Navbar (memoized against active_anchor & live data ticks)
    let nav_memo_key = (
        (
            s.top_mode,
            s.active_doc == "overview",
            s.version_open,
            &s.version,
            (&s.search.text, s.search.anchor, s.search.focus, s.search.focused),
            s.search_popup_open,
            s.preset,
            s.compact,
        ),
        (
            s.density,
            s.dark,
            s.fps.continuous,
            ui.locale().lang_tag().to_owned(),
            (scr.width / 16.0) as i32,
            scr.xl,
            scr.lg,
            scr.md,
            is_mobile,
        ),
    );
    let top_navbar = ui.memo("gal-theme-bar", nav_memo_key, |mcx| navbar::render_navbar(s, mcx));

    let menu_indent: f32 = if scr.xl { 32.0 } else { 20.0 };
    // 2. Left Responsive Sidebar (`>= 768px` inline Sider; `< 768px` off-canvas Mobile Drawer per `.dumi/theme/slots/Sidebar`)
    let active_key = match s.top_mode {
        TopNavMode::Design => s.active_spec.as_str(),
        TopNavMode::Components => s.active_doc.as_str(),
    };
    let memo_key = (
        s.top_mode,
        active_key,
        ui.locale().lang_tag().to_owned(),
        menu_indent.to_bits(),
        theme.dark,
        theme.density,
        theme.motion,
        theme.primary.base.r.to_bits(),
        theme.primary.base.g.to_bits(),
        theme.primary.base.b.to_bits(),
        theme.border_radius.to_bits(),
        theme.font_size.to_bits(),
    );
    let sider_menu = ui.memo("gal-sider-menu", memo_key, |sub_cx| {
        let loc = sub_cx.locale_ext::<GalleryShellLocale>();
        let inner = match s.top_mode {
            TopNavMode::Design => {
                let items: Vec<MenuItem> = SPEC_PAGES
                    .iter()
                    .map(|&(slug, zh, _)| MenuItem::new(slug, zh))
                    .collect();
                Menu::new("gal-spec-menu", items)
                    .menu_theme(MenuTheme::Light)
                    .inline_indent(menu_indent)
                    .selected(s.active_spec.clone())
                    .on_select(|st: &mut GalleryState, k, tx| {
                        st.open_spec(k);
                        tx.scroll_to_y("gal-scroll", 0.0);
                    })
                    .build(sub_cx)
            }
            TopNavMode::Components => {
                let mut items = vec![
                    MenuItem::new("overview", loc.overview_title),
                    MenuItem::new("changelog", loc.changelog_title).tag(APP_VERSION_TAG),
                ];

                for cat in CATEGORY_GROUPS {
                    let children: Vec<MenuItem> = ALL_COMPONENTS
                        .iter()
                        .filter(|c| c.category == cat.key)
                        .map(|comp| {
                            let mut item = MenuItem::new(comp.slug, comp.en).sub_label(comp.zh);
                            if let Some(ver) = comp.version_tag {
                                item = item.tag(ver);
                            }
                            item
                        })
                        .collect();
                    items.push(MenuItem::group(cat.key, cat.zh, children));
                }

                let mut desktop_children = vec![
                    MenuItem::new("desktop", loc.desktop_overview_title).tag("Ext"),
                ];
                desktop_children.extend(
                    DESKTOP_SUITES
                        .iter()
                        .map(|m| MenuItem::new(m.slug, m.en).sub_label(m.zh)),
                );
                items.push(MenuItem::group(
                    "desktop",
                    loc.desktop_category_title,
                    desktop_children,
                ));

                let signal_children: Vec<MenuItem> = SIGNAL_SUITES
                    .iter()
                    .map(|m| {
                        let mut item = MenuItem::new(m.slug, m.en).sub_label(m.zh);
                        if let Some(ver) = m.version_tag {
                            item = item.tag(ver);
                        }
                        item
                    })
                    .collect();
                items.push(MenuItem::group(
                    "signal",
                    loc.signal_category_title,
                    signal_children,
                ));

                Menu::new("gal-menu", items)
                    .menu_theme(MenuTheme::Light)
                    .inline_indent(menu_indent)
                    .group_divider(true)
                    .selected(s.active_doc.clone())
                    .on_select(|st: &mut GalleryState, k, tx| {
                        st.open_doc(k);
                        tx.scroll_to_y("gal-scroll", 0.0);
                    })
                    .build(sub_cx)
            }
        };
        col().w_full().child(inner)
    });

    let sider_w = if scr.xl { 280.0 } else if scr.lg { 232.0 } else { 208.0 };
    let mut inline_sider = None;
    if is_mobile {
        if s.mobile_nav_open {
            let drawer_w = (scr.width * 0.82).clamp(260.0, 320.0);
            Drawer::new(
                "gal-mobile-nav-drawer",
                true,
                shell_loc.mobile_nav_title,
                col()
                    .w_full()
                    .gap(4.0)
                    .child(navbar::render_drawer_controls(s, ui))
                    .child(col().w_full().pt(6.0).pb(24.0).child(sider_menu)),
            )
            .placement(DrawerPlacement::Left)
            .size(drawer_w)
            .body_padding(0.0)
            .focus_return("nav-mobile-menu-btn")
            .on_close(|st: &mut GalleryState, _| st.mobile_nav_open = false)
            .build(ui);
        }
    } else {
        let sider_scroll = col()
            .key("gal-sider-scroll")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .pt(20.0)
            .pb(48.0)
            .scroll(ScrollSpec { stick_bottom: false })
            .child(sider_menu);
        inline_sider = Some(
            Sider::new("gal-sider")
                .width(sider_w)
                .sider_theme(SiderTheme::Light)
                .child(sider_scroll)
                .build(ui),
        );
    }

    // 3. Main Documentation Content Area
    let page_body = match s.top_mode {
        TopNavMode::Design => spec_pages::render_spec_page(s, ui),
        TopNavMode::Components => match s.active_doc.as_str() {
            "overview" => overview_page::render_overview(s, ui),
            "changelog" => overview_page::render_changelog(ui),
            slug => {
                let doc_cx = ui.with_scope(&format!("doc/{slug}"));
                docs::render_component_doc(slug, s, &doc_cx)
            }
        },
    };

    let (body_pl, body_pr, body_pt, body_pb) = if scr.xl {
        (48.0, 20.0, 28.0, 40.0)
    } else if scr.md {
        (24.0, 24.0, 22.0, 36.0)
    } else {
        (16.0, 16.0, 16.0, 32.0)
    };
    let anchor_slug = match s.top_mode {
        TopNavMode::Components
            if s.active_doc != "overview"
                && s.active_doc != "changelog"
                && s.active_doc != "desktop" =>
        {
            Some(s.active_doc.as_str())
        }
        _ => None,
    };
    let gal_sb = get_or_init_handles(ui.store(), ui.scope(), "gal-scroll/sb");
    let gal_sb_style = OverlayScrollBarStyle::listy(theme);
    let gal_sb_vis = ScrollBarVisibility::Always;
    gal_sb.configure(ScrollBarConfig {
        visibility: gal_sb_vis,
        allow_v: true,
        allow_h: false,
        split_axes: false,
        gutter_h: false,
        insets: OverlayScrollBarInsets::default(),
        style: gal_sb_style,
    });
    let gal_sb_sync = gal_sb.clone();
    let mut scroll_body = col()
        .key("gal-scroll")
        .w_full()
        .min_w(0.0)
        .grow(1.0)
        .min_h(0.0)
        .fill(theme.color_bg_container)
        .pl(body_pl)
        .pr(body_pr)
        .pt(body_pt)
        .pb(body_pb)
        .scroll(ScrollSpec { stick_bottom: false })
        .chain_scroll_offset(move |pos| {
            gal_sb_sync.sync(pos);
        })
        .child(page_body);
    if let Some(slug) = anchor_slug {
        let doc_cx = ui.with_scope(&format!("doc/{slug}"));
        scroll_body = Anchor::bind_viewport(&doc_cx, format!("doc-anchor-{slug}"), scroll_body);
    }

    let gal_sb_hover = gal_sb.clone();
    let gal_scroll_area = col()
        .key("gal-scroll-area")
        .w_full()
        .min_w(0.0)
        .grow(1.0)
        .min_h(0.0)
        .on_hover_change_any(move |hovered: bool, tx: &mut rune::Tx| {
            tx.live_only();
            gal_sb_hover.set_area_hovered(hovered);
        })
        .child(scroll_body)
        .child(build_scrollbar_track(
            gal_sb,
            1,
            "gal-scroll",
            "gal-scroll".to_owned(),
            gal_sb_vis,
            gal_sb_style,
        ));

    let show_back_top = s.top_mode == TopNavMode::Components && s.active_doc != "overview";
    let mut content_wrap = Content::new().padding(0.0).child(gal_scroll_area).build(ui);
    if show_back_top {
        let bt_off = if is_mobile { 16.0 } else { 24.0 };
        content_wrap = content_wrap.child(
            FloatButton::back_top()
                .key("gal-back-top")
                .pinned(bt_off, bt_off)
                .on_press_tx(|_: &mut GalleryState, tx| {
                    tx.scroll_to_glide("gal-scroll", 0.0, 0.0, Anchor::smooth_glide());
                })
                .build(ui),
        );
    }

    let body_layout = if let Some(sider) = inline_sider {
        Layout::new()
            .has_sider(true)
            .transparent()
            .child(sider)
            .child(content_wrap)
            .build(ui)
    } else {
        content_wrap
    };

    let shell = Layout::new()
        .key("gal-shell")
        .transparent()
        .child(top_navbar)
        .child(body_layout)
        .build(ui);

    let win_ui = ui_ctx.with_rune_window_titlebar_height(cx, GAL_TITLEBAR_H);
    let is_zh = antd_rune::locale::is_zh_cn_tag(win_ui.locale().lang_tag());
    let title_ink = if win_ui.window_chrome().is_none_or(|w| w.focused) {
        theme.color_text
    } else {
        theme.color_text_tertiary
    };
    let title_label = if is_mobile {
        format!("{APP_BRAND} {APP_VERSION_TAG}")
    } else if is_zh {
        format!("{APP_BRAND} {APP_VERSION_TAG} — 设计规范与组件总览")
    } else {
        format!("{APP_BRAND} {APP_VERSION_TAG} — Design & Components")
    };
    let title_brand = rune::row()
        .gap(8.0)
        .center_y()
        .child(
            rune::el()
                .w(16.0)
                .h(16.0)
                .center()
                .child(rune::icon(&antd_rune::icons::ANT_LOGO, 16.0)),
        )
        .child(
            rune::text(title_label)
                .font(rune::TextStyle::new(12.5, 500.0).lh(18.0))
                .color(title_ink)
                .truncate(),
        );
    let gal_titlebar = TitleBar::new("gal-titlebar")
        .title(title_brand)
        .height(GAL_TITLEBAR_H);
    let frame = WindowFrame::new("gal-window")
        .title_bar(gal_titlebar)
        .body(shell)
        .build(&win_ui);

    let root = AntApp::new(frame).transparent().build(&win_ui);
    #[cfg(feature = "dev-knobs")]
    let root = dev_knobs::wrap_side(root, &s.knobs, theme.dark, |st: &mut GalleryState| {
        &mut st.knobs.inner
    });
    root
}

pub fn build_app() -> rune::App<GalleryState> {
    rune::text::set_language(Some("zh-CN"));
    antd_rune::desktop::sync_rune_caption_labels(&AntLocale::zh_cn());
    let mut is_isolate_cli = false;
    let mut cli_args = std::env::args().skip(1);
    while let Some(arg) = cli_args.next() {
        if arg == "--demo" || arg.starts_with("--demo=") || arg == "--scene=isolate" {
            is_isolate_cli = true;
            break;
        }
        if arg == "--scene" && cli_args.next().as_deref() == Some("isolate") {
            is_isolate_cli = true;
            break;
        }
    }
    let app = rune::App::new(AppSpec {
        scenes: SCENES,
        families: default_font_families(),
        poll: Some(|st, now, tx| {
            let car_changed = if st.isolate_demo.is_none()
                && st.top_mode == TopNavMode::Components
                && st.active_doc == "carousel"
            {
                let base_cx = UiCtx::new(
                    st.theme(),
                    st.locale.clone(),
                    st.store.clone(),
                    Rc::clone(&st.host),
                );
                let doc_cx = base_cx.with_scope("doc/carousel");
                let a1 = Carousel::tick(&doc_cx, "car-doc-auto", 4, 3000.0, now, tx).is_some();
                let a2 = Carousel::tick(&doc_cx, "car-doc-duration", 4, 5000.0, now, tx).is_some();
                a1 | a2
            } else {
                false
            };
            let fb_changed = st.feedback.tick(now, tx);
            let desk_events = st.feedback.notification.drain_desktop_events();
            let desk_ev_changed = !desk_events.is_empty();
            for ev in desk_events {
                let is_zh = antd_rune::locale::is_zh_cn_tag(st.locale.lang_tag());
                st.desktop.push_growl_log(format!(
                    "{:?} · id={} · {:?}",
                    ev.kind, ev.id, ev.placement
                ));
                if matches!(
                    ev.kind,
                    DesktopNotificationEventKind::Confirmed
                        | DesktopNotificationEventKind::Cancelled
                ) {
                    let (title, body) = match (ev.kind, is_zh) {
                        (DesktopNotificationEventKind::Confirmed, true) => (
                            "Desktop Ask 已确认",
                            "来自 OS 桌面浮动卡片的 Confirm 回调已在主应用闭环处理。",
                        ),
                        (DesktopNotificationEventKind::Confirmed, false) => (
                            "Desktop Ask Confirmed",
                            "Confirmation decision received cleanly from OS Desktop Overlay.",
                        ),
                        (_, true) => (
                            "Desktop Ask 已取消",
                            "用户点击了 Cancel，Desktop 浮动通知队列保持一致。",
                        ),
                        (_, false) => (
                            "Desktop Ask Cancelled",
                            "Cancel decision received cleanly from OS Desktop Overlay.",
                        ),
                    };
                    st.feedback.notification.open_desktop(
                        NotificationSpec::info(title, body)
                            .placement(ev.placement)
                            .duration(3.0),
                        tx,
                    );
                }
            }
            let on_finance_view = st.top_mode == TopNavMode::Components
                && st.active_doc == "desktop-data-grid"
                && st.isolate_demo.as_deref().is_none_or(|id| id == "ddg-finance-live");
            let finance_projected = on_finance_view
                && antd_rune::desktop::data_grid_has_active_projection(
                    &st.store,
                    "doc/desktop-data-grid/demo/ddg-finance-live",
                    "ddg-finance-grid",
                );
            let is_zh = antd_rune::locale::is_zh_cn_tag(st.locale.lang_tag());
            let finance_changed = st
                .desktop
                .finance
                .tick_poll(on_finance_view, st.dark, is_zh, finance_projected, now, tx);
            let (dark, compact, density, preset, border_radius, size) =
                (st.dark, st.compact, st.density, st.preset, st.border_radius, st.size);
            let knobs = &st.knobs;
            let fps_changed = st.fps.tick(
                now,
                st.isolate_demo.is_some(),
                || {
                    let eff_density = if compact && !density.is_compact() {
                        DensityProfile::Compact
                    } else {
                        density
                    };
                    let cp = ConfigProvider::new()
                        .primary(preset.seed())
                        .dark(dark)
                        .density(eff_density)
                        .border_radius(border_radius)
                        .component_size(size);
                    knobs.apply_theme(cp).resolve()
                },
                tx,
            );
            let signal_changed = if st.top_mode == TopNavMode::Components {
                st.signal.tick_poll(
                    st.active_doc.as_str(),
                    st.isolate_demo.as_deref(),
                    now,
                    tx,
                )
            } else {
                st.signal.tick_poll("", None, now, tx)
            };
            let on_mermaid_view = st.top_mode == TopNavMode::Components
                && st.active_doc == "desktop-mermaid"
                && st.isolate_demo.as_deref().is_none_or(|id| id == "dmm-streaming");
            let mermaid_changed = st.desktop.tick_mermaid_stream(on_mermaid_view, now, tx);
            fb_changed
                | desk_ev_changed
                | finance_changed
                | signal_changed
                | mermaid_changed
                | fps_changed
                | car_changed
                | antd_rune::desktop::FloatingBlock::tick(&st.store, now, tx)
                | antd_rune::desktop::ConfettiCannon::tick(&st.store, now, tx)
        }),
        on_key: Some(|st, ev, tx| st.knobs.on_key(ev, tx)),
        setup: Some(|st, waker| st.host_handle.set_waker(waker)),
        ..AppSpec::new(
            concat!("Ant Design Rune v", env!("CARGO_PKG_VERSION"), " — 设计规范与组件总览"),
            (1280.0, 820.0),
            init_state,
            view,
        )
    });
    let app_handle = app.handle();
    let app = app
        .init(move || {
            let mut s = init_state();
            s.feedback
                .notification
                .attach_desktop_host(DesktopNotificationHost::from_app_handle(app_handle));
            s
        })
        .ambient_fps(165.0)
        .font_smoothing(default_font_smoothing())
        .script_fallback(*b"Hani", "Microsoft YaHei, PingFang SC, Noto Sans CJK SC");
    if is_isolate_cli {
        app
    } else {
        app.titlebar(rune::Titlebar::new(GAL_TITLEBAR_H))
    }
}
