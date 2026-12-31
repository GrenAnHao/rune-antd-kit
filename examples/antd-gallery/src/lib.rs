//! 1:1 Official Ant Design v6.7.3 Documentation & 71-Component Overview Site (`antd-gallery`).

#![forbid(unsafe_code)]

pub mod ai_docs;
pub mod catalog;
pub mod charts_docs;
pub mod code_box;
pub mod desktop_docs;
pub mod dev_knobs;
pub mod devtools_docs;
pub mod docs;
pub mod fps;
pub mod industrial_docs;
pub mod miniatures;
pub mod miniatures_ai;
pub mod miniatures_desktop;
pub mod miniatures_display;
pub mod miniatures_industrial;
pub mod miniatures_sprint7;
pub mod navbar;
pub mod node_graph_docs;
pub mod official_covers;
pub mod overview_page;
pub mod signal_docs;
pub mod spec_pages;
pub mod state;
#[cfg(target_arch = "wasm32")]
pub mod web_host;

use std::rc::Rc;

use antd_rune::prelude::*;
use rune::{AppSpec, Cx, El, ScrollSpec, col};

use ai_docs::AI_SUITES;
use catalog::{ALL_COMPONENTS, CATEGORY_GROUPS, SPEC_PAGES};
use charts_docs::CHART_SUITES;
use desktop_docs::DESKTOP_SUITES;
use devtools_docs::DEVTOOLS_SUITES;
use industrial_docs::INDUSTRIAL_SUITES;
use node_graph_docs::NODE_GRAPH_SUITES;
use signal_docs::SIGNAL_SUITES;
use state::{GalleryShellLocale, GalleryState, TopNavMode, SCENES, base_state, init_state};

pub const APP_BRAND: &str = "Ant Design Rune";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const APP_VERSION_TAG: &str = concat!("v", env!("CARGO_PKG_VERSION"));
pub const GAL_TITLEBAR_H: f32 = 56.0;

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
    for suite in &AI_SUITES {
        let ai_cx = cx.with_scope(&format!("doc/{}", suite.slug));
        let _ = docs::render_component_doc(suite.slug, &s, &ai_cx);
    }
    for suite in &INDUSTRIAL_SUITES {
        let ind_cx = cx.with_scope(&format!("doc/{}", suite.slug));
        let _ = docs::render_component_doc(suite.slug, &s, &ind_cx);
    }
    for suite in &CHART_SUITES {
        let c_cx = cx.with_scope(&format!("doc/{}", suite.slug));
        let _ = docs::render_component_doc(suite.slug, &s, &c_cx);
    }
    for suite in &DEVTOOLS_SUITES {
        let d_cx = cx.with_scope(&format!("doc/{}", suite.slug));
        let _ = docs::render_component_doc(suite.slug, &s, &d_cx);
    }
    for suite in &NODE_GRAPH_SUITES {
        let ng_cx = cx.with_scope(&format!("doc/{}", suite.slug));
        let _ = docs::render_component_doc(suite.slug, &s, &ng_cx);
    }
    code_box::take_demo_capture()
}

fn demo_slug_hint(target_id: &str) -> Option<&'static str> {
    const PREFIX_HINTS: &[(&str, &str)] = &[
        ("ddg-", "desktop-data-grid"),
        ("ddw-", "desktop-dock-workspace"),
        ("dcm-", "desktop-context-menu"),
        ("dfp-", "desktop-file-picker"),
        ("dcc-", "desktop-confetti-cannon"),
        ("dcp-", "desktop-command-palette"),
        ("dpg-", "desktop-property-grid"),
        ("dtb-", "desktop-time-bar"),
        ("dmd-", "desktop-markdown"),
        ("dmm-", "desktop-mermaid"),
        ("drb-", "desktop-ribbon"),
        ("dw-", "desktop-window-chrome"),
        ("dfb-", "desktop-floating-block"),
        ("dcps-", "desktop-compare-preview-sliders"),
        ("dms-", "desktop-magnifier-screenshot"),
        ("dblk-", "desktop-blockly"),
        ("blk-", "desktop-blockly"),
        ("dvp-", "desktop-video-player"),
        ("ntf-", "notification"),
    ];
    PREFIX_HINTS
        .iter()
        .find_map(|(prefix, slug)| target_id.starts_with(prefix).then_some(*slug))
}

/// Finds the component/suite slug owning `target_id` without eagerly rendering the entire gallery.
///
/// Priority prefix hints hit common demo IDs on the first probe; otherwise slugs are probed lazily
/// one by one and scanning stops immediately on the first match.
pub fn find_demo_slug(target_id: &str) -> Option<String> {
    let mut all_slugs: Vec<&'static str> = Vec::with_capacity(160);
    all_slugs.extend(ALL_COMPONENTS.iter().map(|c| c.slug));
    all_slugs.extend(DESKTOP_SUITES.iter().map(|s| s.slug));
    all_slugs.extend(SIGNAL_SUITES.iter().map(|s| s.slug));
    all_slugs.extend(AI_SUITES.iter().map(|s| s.slug));
    all_slugs.extend(INDUSTRIAL_SUITES.iter().map(|s| s.slug));
    all_slugs.extend(CHART_SUITES.iter().map(|s| s.slug));
    all_slugs.extend(DEVTOOLS_SUITES.iter().map(|s| s.slug));
    all_slugs.extend(NODE_GRAPH_SUITES.iter().map(|s| s.slug));

    let mut ordered: Vec<&'static str> = Vec::with_capacity(all_slugs.len());
    if let Some(hint) = demo_slug_hint(target_id)
        && all_slugs.contains(&hint)
    {
        ordered.push(hint);
    }
    if let Some((head, _)) = target_id.split_once('-') {
        for &slug in &all_slugs {
            if (slug == head || slug.starts_with(head)) && !ordered.contains(&slug) {
                ordered.push(slug);
            }
        }
    }
    for &slug in &all_slugs {
        if !ordered.contains(&slug) {
            ordered.push(slug);
        }
    }

    let mut s = base_state();
    s.isolate_demo = Some(target_id.to_owned());
    let theme = s.theme().with_viewport_size(1280.0, 820.0);
    let cx = UiCtx::new(
        theme,
        s.locale.clone(),
        s.store.clone(),
        Rc::clone(&s.host),
    );
    for slug in ordered {
        let doc_cx = cx.with_scope(&format!("doc/{slug}"));
        code_box::begin_demo_probe(target_id);
        let _ = docs::render_component_doc(slug, &s, &doc_cx);
        if code_box::take_demo_probe_found() {
            return Some(slug.to_owned());
        }
    }
    None
}

pub fn view(s: &GalleryState, cx: &mut Cx<GalleryState>) -> El {
    let win_sz = cx.window_size();
    let page_w = (win_sz.0 - s.knobs.side_room()).max(320.0);
    let page_h = win_sz.1.max(240.0);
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
    .with_text_edit_pool(&s.text_edits, |st: &mut GalleryState| &mut st.text_edits)
    .with_window_key_opt(cx.window_key())
    .with_rune_renderer(cx)
    .with_rune_shader_statuses(cx, builtin_shaders_slice());
    #[cfg(not(target_arch = "wasm32"))]
    let ui_ctx = if s.isolate_demo.is_none() {
        ui_ctx.with_rune_window_titlebar_height(cx, GAL_TITLEBAR_H)
    } else {
        ui_ctx
    };
    let ui_ctx = if s.isolate_demo.is_none() {
        ui_ctx.with_popup_boundary("gal-scroll-area")
    } else {
        ui_ctx
    };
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

    // 1. Unified 56px Frameless Navbar + TitleBar (memoized against active_anchor & live data ticks)
    let wc_memo_key = ui.window_chrome().map(|w| {
        (
            w.focused,
            w.maximized,
            w.full_screen,
            w.insets.leading.to_bits(),
            w.insets.trailing.to_bits(),
            w.insets.height.to_bits(),
        )
    });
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
            wc_memo_key,
        ),
    );
    let top_navbar = ui.memo("gal-titlebar", nav_memo_key, |mcx| navbar::render_navbar(s, mcx));

    let focus_node_graph = s.isolate_demo.is_none()
        && s.top_mode == TopNavMode::Components
        && s.active_doc == "node-graph-canvas"
        && s.node_graph.focus_mode;
    let focus_blockly = s.isolate_demo.is_none()
        && s.top_mode == TopNavMode::Components
        && s.active_doc == "blockly-workspace"
        && s.desktop.blockly_focus_mode;

    let body_layout = if focus_node_graph {
        let doc_cx = ui.with_scope("doc/node-graph-canvas");
        Content::new()
            .padding(0.0)
            .min_h(0.0)
            .child(node_graph_docs::canvas_doc::render_focus_workspace(s, &doc_cx))
            .build(ui)
    } else if focus_blockly {
        let doc_cx = ui.with_scope("doc/blockly-workspace");
        Content::new()
            .padding(0.0)
            .min_h(0.0)
            .child(desktop_docs::blockly_doc::render_focus_workspace(s, &doc_cx))
            .build(ui)
    } else {
        let menu_indent: f32 = if scr.xl { 32.0 } else { 20.0 };
    let is_zh = antd_rune::locale::is_zh_cn_tag(ui.locale().lang_tag());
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
                    .map(|&(slug, zh, _)| {
                        let label = if is_zh {
                            zh
                        } else {
                            match slug {
                                "introduce" => "Introduction",
                                "values" => "Design Values",
                                "colors" => "Colors",
                                "typography" => "Typography",
                                "layout" => "Layout & Grid",
                                _ => zh,
                            }
                        };
                        MenuItem::new(slug, label)
                    })
                    .collect();
                Menu::new("gal-spec-menu", items)
                    .menu_theme(MenuTheme::Light)
                    .inline_indent(menu_indent)
                    .selected(s.active_spec.clone())
                    .on_select(|st: &mut GalleryState, k, tx| {
                        st.open_spec(k);
                        st.pending_sider_scroll = None;
                        tx.scroll_to_y("gal-scroll", 0.0);
                        tx.scroll_into_view_in("gal-sider-scroll", format!("gal-spec-menu/item-{k}"));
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
                            let mut item = MenuItem::new(comp.slug, comp.en);
                            if is_zh {
                                item = item.sub_label(comp.zh);
                            }
                            if let Some(ver) = comp.version_tag {
                                item = item.tag(ver);
                            }
                            item
                        })
                        .collect();
                    items.push(MenuItem::group(
                        cat.key,
                        if is_zh { cat.zh } else { cat.en },
                        children,
                    ));
                }

                let mut desktop_children = vec![
                    MenuItem::new("desktop", loc.desktop_overview_title).tag("Ext"),
                ];
                desktop_children.extend(DESKTOP_SUITES.iter().map(|m| {
                    let mut item = MenuItem::new(m.slug, m.en);
                    if is_zh {
                        item = item.sub_label(m.zh);
                    }
                    item
                }));
                items.push(MenuItem::group(
                    "desktop",
                    loc.desktop_category_title,
                    desktop_children,
                ));

                let signal_children: Vec<MenuItem> = SIGNAL_SUITES
                    .iter()
                    .map(|m| {
                        let mut item = MenuItem::new(m.slug, m.en);
                        if is_zh {
                            item = item.sub_label(m.zh);
                        }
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

                let ai_children: Vec<MenuItem> = AI_SUITES
                    .iter()
                    .map(|m| {
                        let mut item = MenuItem::new(m.slug, m.en);
                        if is_zh {
                            item = item.sub_label(m.zh);
                        }
                        if let Some(ver) = m.version_tag {
                            item = item.tag(ver);
                        }
                        item
                    })
                    .collect();
                items.push(MenuItem::group("ai", loc.ai_category_title, ai_children));

                let ind_children: Vec<MenuItem> = INDUSTRIAL_SUITES
                    .iter()
                    .map(|m| {
                        let mut item = MenuItem::new(m.slug, m.en);
                        if is_zh {
                            item = item.sub_label(m.zh);
                        }
                        if let Some(ver) = m.version_tag {
                            item = item.tag(ver);
                        }
                        item
                    })
                    .collect();
                items.push(MenuItem::group(
                    "industrial",
                    loc.industrial_category_title,
                    ind_children,
                ));

                let charts_children: Vec<MenuItem> = CHART_SUITES
                    .iter()
                    .map(|m| {
                        let mut item = MenuItem::new(m.slug, m.en);
                        if is_zh {
                            item = item.sub_label(m.zh);
                        }
                        if let Some(ver) = m.version_tag {
                            item = item.tag(ver);
                        }
                        item
                    })
                    .collect();
                items.push(MenuItem::group(
                    "charts",
                    loc.charts_category_title,
                    charts_children,
                ));

                let dev_children: Vec<MenuItem> = DEVTOOLS_SUITES
                    .iter()
                    .map(|m| {
                        let mut item = MenuItem::new(m.slug, m.en);
                        if is_zh {
                            item = item.sub_label(m.zh);
                        }
                        if let Some(ver) = m.version_tag {
                            item = item.tag(ver);
                        }
                        item
                    })
                    .collect();
                items.push(MenuItem::group(
                    "devtools",
                    loc.devtools_category_title,
                    dev_children,
                ));

                let ng_children: Vec<MenuItem> = NODE_GRAPH_SUITES
                    .iter()
                    .map(|m| {
                        let mut item = MenuItem::new(m.slug, m.en);
                        if is_zh {
                            item = item.sub_label(m.zh);
                        }
                        if let Some(ver) = m.version_tag {
                            item = item.tag(ver);
                        }
                        item
                    })
                    .collect();
                items.push(MenuItem::group(
                    "node-graph",
                    loc.node_graph_category_title,
                    ng_children,
                ));

                Menu::new("gal-menu", items)
                    .menu_theme(MenuTheme::Light)
                    .inline_indent(menu_indent)
                    .group_divider(true)
                    .bordered(false)
                    .selected(s.active_doc.clone())
                    .on_select(|st: &mut GalleryState, k, tx| {
                        st.open_doc(k);
                        st.pending_sider_scroll = None;
                        tx.scroll_to_y("gal-scroll", 0.0);
                        tx.scroll_into_view_in("gal-sider-scroll", format!("gal-menu/item-{k}"));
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
                .bordered(true)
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
        (40.0, 16.0, 28.0, 72.0)
    } else if scr.md {
        (24.0, 24.0, 22.0, 64.0)
    } else {
        (16.0, 16.0, 16.0, 56.0)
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
    let gal_sb = get_or_init_overlay_scrollbar_handles(ui.store(), ui.scope(), "gal-scroll/sb");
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
    scroll_body = Affix::bind_viewport(ui, scroll_body);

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
        .child(build_overlay_scrollbar_track(
            gal_sb,
            1,
            "gal-scroll",
            "gal-scroll".to_owned(),
            gal_sb_vis,
            gal_sb_style,
        ));

    let show_back_top = s.top_mode == TopNavMode::Components && s.active_doc != "overview";
    let mut content_wrap = Content::new().padding(0.0).min_h(0.0).child(gal_scroll_area).build(ui);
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

        if let Some(sider) = inline_sider {
            Layout::new()
                .has_sider(true)
                .transparent()
                .child(sider)
                .child(content_wrap)
                .build(ui)
        } else {
            content_wrap
        }
    };

    let shell = Layout::new()
        .key("gal-shell")
        .transparent()
        .child(top_navbar)
        .child(body_layout)
        .build(ui);

    let frame = WindowFrame::new("gal-window")
        .show_title_bar(false)
        .body(shell)
        .build(ui);

    let root = AntApp::new(frame).transparent().build(ui);
    #[cfg(feature = "dev-knobs")]
    let root = dev_knobs::wrap_side(root, &s.knobs, theme.dark, |st: &mut GalleryState| {
        &mut st.knobs.inner
    });
    root
}

fn builtin_shaders_slice() -> &'static [rune::ShaderSpec] {
    static SPECS: std::sync::OnceLock<Vec<rune::ShaderSpec>> = std::sync::OnceLock::new();
    SPECS.get_or_init(antd_rune::builtin_shaders)
}

pub fn build_app() -> rune::App<GalleryState> {
    rune::text::set_language(Some("zh-CN"));
    antd_rune::desktop::sync_rune_caption_labels(&AntLocale::zh_cn());
    #[cfg(not(target_arch = "wasm32"))]
    let mut is_isolate_cli = false;
    #[cfg(not(target_arch = "wasm32"))]
    {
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
    }
    let app = rune::App::new(AppSpec {
        scenes: SCENES,
        families: default_font_families(),
        poll: Some(|st, now, tx| {
            if let Some(target_key) = st.pending_sider_scroll.take() {
                tx.scroll_into_view_in("gal-sider-scroll", target_key);
            }
            let car_changed = {
                let base_cx = UiCtx::new(
                    st.theme(),
                    st.locale.clone(),
                    st.store.clone(),
                    Rc::clone(&st.host),
                );
                let doc_cx = base_cx.with_scope("doc/carousel");
                if st.isolate_demo.is_none()
                    && st.top_mode == TopNavMode::Components
                    && st.active_doc == "carousel"
                {
                    let a1 = Carousel::tick(&doc_cx, "car-doc-auto", 4, 3000.0, now, tx).is_some();
                    let a2 =
                        Carousel::tick(&doc_cx, "car-doc-duration", 4, 5000.0, now, tx).is_some();
                    a1 | a2
                } else {
                    Carousel::cancel_autoplay_wake(&doc_cx, "car-doc-auto", tx);
                    Carousel::cancel_autoplay_wake(&doc_cx, "car-doc-duration", tx);
                    false
                }
            };
            let fb_changed = st.feedback.tick(now, tx);
            let desk_events = st.feedback.notification.drain_desktop_events();
            let desk_ev_changed = !desk_events.is_empty();
            for ev in desk_events {
                let is_zh = antd_rune::locale::is_zh_cn_tag(st.locale.lang_tag());
                st.desktop.push_notice_log(format!(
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
            let on_markdown_view = st.top_mode == TopNavMode::Components
                && st.active_doc == "desktop-markdown"
                && st.isolate_demo.as_deref().is_none_or(|id| id == "dmd-streaming");
            let markdown_changed = st.desktop.tick_markdown_stream(on_markdown_view, now, tx);
            let on_ai_wb = st.top_mode == TopNavMode::Components
                && st.active_doc == "ai-workbench";
            let ai_changed = st.ai.tick_poll(on_ai_wb, now, tx);
            let ind_doc = if st.top_mode == TopNavMode::Components {
                st.active_doc.as_str()
            } else {
                ""
            };
            let ind_changed = st.industrial.tick_poll(ind_doc, now, tx);
            let mmd_queue_changed =
                antd_rune::desktop::tick_mermaid_web_queue(&st.store, now, tx);
            let math_changed = antd_rune::desktop::Markdown::tick(&st.store, tx);
            let _ = st.text_edits.gc_stale(&st.store);
            #[cfg(target_arch = "wasm32")]
            let web_host_changed = {
                let h = std::rc::Rc::clone(&st.host_handle);
                h.drain_pending(st, tx)
            };
            #[cfg(not(target_arch = "wasm32"))]
            let web_host_changed = false;
            fb_changed
                | desk_ev_changed
                | finance_changed
                | signal_changed
                | mermaid_changed
                | markdown_changed
                | ai_changed
                | ind_changed
                | mmd_queue_changed
                | math_changed
                | web_host_changed
                | fps_changed
                | car_changed
                | antd_rune::desktop::FloatingBlock::tick(&st.store, now, tx)
                | antd_rune::desktop::ConfettiCannon::tick(&st.store, now, tx)
                | antd_rune::desktop::NodeGraph::tick(&st.store, now, tx)
                | antd_rune::devtools::LogViewer::tick(&st.store, now, tx)
                | antd_rune::industrial::PIDFaceplate::tick(&st.store, now, tx)
                | antd_rune::desktop::VideoPlayer::tick_poll(&st.store, tx)
        }),
        on_key: Some(|st, ev, tx| {
            if st.knobs.on_key(ev, tx) {
                return true;
            }
            let plain = !ev.mods.ctrl && !ev.mods.cmd && !ev.mods.alt && !ev.mods.shift;
            if plain
                && ev.key == rune::Key::Escape
                && st.isolate_demo.is_none()
                && st.top_mode == TopNavMode::Components
                && st.active_doc == "node-graph-canvas"
                && st.node_graph.focus_mode
            {
                let ctrl = antd_rune::node_graph::FlowController::new(
                    st.store.clone(),
                    "doc/node-graph-canvas",
                    "doc-node-graph",
                );
                if !ctrl.has_active_transient_overlay() {
                    st.node_graph.focus_mode = false;
                    return true;
                }
            }
            if plain
                && ev.key == rune::Key::Escape
                && st.isolate_demo.is_none()
                && st.top_mode == TopNavMode::Components
                && st.active_doc == "blockly-workspace"
                && st.desktop.blockly_focus_mode
            {
                let ctrl = antd_rune::blockly::BlocklyController::new(
                    st.store.clone(),
                    "doc/blockly-workspace",
                    "blk",
                );
                if !ctrl.has_transient_overlay() {
                    st.desktop.blockly_focus_mode = false;
                    return true;
                }
            }
            if plain && st.isolate_demo.is_none() {
                let over_sider = st.last_window_pointer.is_some_and(|(x, _)| x < 280.0);
                if !over_sider {
                    match ev.key {
                        rune::Key::PageDown => {
                            tx.scroll_page("gal-scroll", 1);
                            return true;
                        }
                        rune::Key::PageUp => {
                            tx.scroll_page("gal-scroll", -1);
                            return true;
                        }
                        _ => {}
                    }
                }
            }
            false
        }),
        setup: Some(|st, waker| {
            antd_rune::desktop::Markdown::attach_waker(&st.store, waker.clone());
            antd_rune::desktop::VideoPlayer::attach_waker(&st.store, waker.clone());
            st.host_handle.set_waker(waker);
        }),
        ..AppSpec::new(
            concat!("Ant Design Rune v", env!("CARGO_PKG_VERSION"), " — 设计规范与组件总览"),
            (1280.0, 820.0),
            init_state,
            view,
        )
    });
    #[cfg(not(target_arch = "wasm32"))]
    let app_handle = app.handle();
    let app = app
        .on_window_event(handle_gallery_window_event)
        .on_ime(|st, ime, tx| antd_rune::handle_ime(&st.store, ime, tx))
        .init(move || {
            let mut s = init_state();
            if s.isolate_demo.is_none() {
                s.feedback.notification.set_top(GAL_TITLEBAR_H + 16.0);
            }
            #[cfg(not(target_arch = "wasm32"))]
            s.feedback
                .notification
                .attach_desktop_host(DesktopNotificationHost::from_app_handle(app_handle));
            #[cfg(target_arch = "wasm32")]
            s.feedback
                .notification
                .attach_desktop_host(DesktopNotificationHost::headless());
            s
        })
        .prewarm_shaders(antd_rune::builtin_shaders())
        .ambient_fps(165.0)
        .font_smoothing(default_font_smoothing())
        .script_fallback(*b"Hani", "Microsoft YaHei, PingFang SC, Noto Sans CJK SC");
    #[cfg(not(target_arch = "wasm32"))]
    let app = if is_isolate_cli {
        app
    } else {
        app.titlebar(rune::Titlebar::new(GAL_TITLEBAR_H))
    };
    app
}

fn handle_gallery_window_event(
    st: &mut GalleryState,
    ev: &rune::WindowEvent,
    _tx: &mut rune::Tx,
) -> bool {
    match ev {
        rune::WindowEvent::Focused(false) => {
            antd_rune::desktop::NodeGraph::clear_transient_input(&st.store);
            false
        }
        rune::WindowEvent::PointerMoved { x, y, .. } => {
            st.last_window_pointer = Some((*x, *y));
            false
        }
        rune::WindowEvent::PointerButton {
            position: Some((x, y)),
            ..
        } => {
            st.last_window_pointer = Some((*x, *y));
            false
        }
        _ => false,
    }
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    if let Err(error) = build_app().try_run() {
        log_web_error(&format!("{error}"));
    }
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = console, js_name = error)]
    fn log_web_error(message: &str);
}
