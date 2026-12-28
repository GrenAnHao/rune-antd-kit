use std::cell::Cell;
use std::rc::Rc;

use rune::{ChromeInsets, Cursor, ResizeEdge, TiledEdges, TitlebarAction, WindowActions, WindowManagerState, el, row, text};

use super::*;
use antd_primitives::host::{DesktopHost, NoopHost};
use antd_primitives::store::WidgetStore;
use antd_primitives::testing::RuneTestHarness;
use antd_tokens::locale::AntLocale;

#[derive(Clone, Default)]
struct ChromeState {
    tab: usize,
    focused: bool,
}

fn rect_of(els: &[rune::ElementInfo], key: &str) -> [f32; 4] {
    els.iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("expected element `{key}`"))
        .rect
}

fn center_of(els: &[rune::ElementInfo], key: &str) -> (f32, f32) {
    let r = rect_of(els, key);
    (r[0] + r[2] * 0.5, r[1] + r[3] * 0.5)
}

#[test]
fn titlebar_drag_spacer_isolates_interactive_slots_and_dispatches_host_actions() {
    let mut h = RuneTestHarness::new(
        ChromeState { tab: 0, focused: true },
        |state, ui| {
            let tabs = row()
                .gap(4.0)
                .child(
                    el().key("tab-0")
                        .size(64.0, 24.0)
                        .focusable(true)
                        .keyboard_focus_only()
                        .on_press(|s: &mut ChromeState| s.tab = 0)
                        .child(text("Files")),
                )
                .child(
                    el().key("tab-1")
                        .size(64.0, 24.0)
                        .focusable(true)
                        .keyboard_focus_only()
                        .on_press(|s: &mut ChromeState| s.tab = 1)
                        .child(text("Search")),
                );
            let tb = TitleBar::new("tb")
                .title("Workbench")
                .caption_style(CaptionStyle::Windows)
                .focused(state.focused)
                .center(Slot::el(tabs));
            WindowFrame::new("win")
                .title_bar(tb)
                .body(el().key("body").w_full().h_full())
                .build(ui)
        },
        (720.0, 360.0),
    );

    h.assert_no_duplicate_keys();
    h.click_key("tab-1");
    assert_eq!(h.state().tab, 1);
    assert!(h.host().window_actions().is_empty());
    h.assert_no_sticky_mouse_focus();

    h.drag_key("tb/drag-spacer", (36.0, 0.0), 3);
    assert_eq!(h.host().window_actions(), vec![WindowAction::StartDrag]);
    assert_eq!(h.state().tab, 1);

    h.host().clear_window_actions();
    h.click_key("tb/minimize");
    h.click_key("tb/maximize");
    h.click_key("tb/close");
    assert_eq!(
        h.host().window_actions(),
        vec![
            WindowAction::Minimize,
            WindowAction::ToggleMaximize,
            WindowAction::Close
        ]
    );
    h.assert_no_sticky_mouse_focus();
}

#[test]
fn maximized_state_and_macos_caption_styles_and_focus_tinting() {
    let mut h = RuneTestHarness::new(
        ChromeState { tab: 0, focused: true },
        |state, ui| {
            TitleBar::new("mac-tb")
                .title("Studio")
                .caption_style(CaptionStyle::MacOs)
                .focused(state.focused)
                .build(ui)
        },
        (600.0, 120.0),
    );

    let els = h.elements();
    assert!(rect_of(&els, "mac-tb/close")[0] < rect_of(&els, "mac-tb/minimize")[0]);
    assert!(rect_of(&els, "mac-tb/minimize")[0] < rect_of(&els, "mac-tb/maximize")[0]);
    assert!(els.iter().any(|e| e.key.as_deref() == Some("mac-tb/icon-maximize")));

    h.click_key("mac-tb/maximize");
    assert_eq!(h.host().window_actions(), vec![WindowAction::ToggleMaximize]);
    assert!(h.elements().iter().any(|e| !e.exiting && e.key.as_deref() == Some("mac-tb/icon-restore")));

    let active_bg = h.elements().into_iter().find(|e| e.key.as_deref() == Some("mac-tb")).unwrap().fill;
    let active_ink = h
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("mac-tb/title"))
        .and_then(|e| e.text_color)
        .unwrap();
    h.state_mut().focused = false;
    h.pump_rendered_frames(1, 1.0 / 60.0);
    let inactive_bg = h.elements().into_iter().find(|e| e.key.as_deref() == Some("mac-tb")).unwrap().fill;
    let inactive_ink = h
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("mac-tb/title"))
        .and_then(|e| e.text_color)
        .unwrap();
    assert_ne!(active_bg, inactive_bg);
    assert_ne!(active_ink, inactive_ink);
    assert!(h.next_wake().is_none(), "TitleBar must remain 0-FPS idle");
}

#[test]
fn macos_traffic_lights_capsule_hover_stays_zero_rebuild_and_idle() {
    let mut h = RuneTestHarness::new(
        ChromeState { tab: 0, focused: false },
        |state, ui| {
            TitleBar::new("mac-hov")
                .title("Unfocused")
                .caption_style(CaptionStyle::MacOs)
                .focused(state.focused)
                .build(ui)
        },
        (520.0, 100.0),
    );
    h.assert_no_duplicate_keys();
    let rebuilds_before = h.runtime().stats.rebuilds;
    let close_rect = rect_of(&h.elements(), "mac-hov/close");
    h.move_to(close_rect[0] + close_rect[2] * 0.5, close_rect[1] + close_rect[3] * 0.5);
    h.pump_frames(2, 0.016);
    assert_eq!(
        h.runtime().stats.rebuilds,
        rebuilds_before,
        "hovering macOS traffic-light capsule must use GPU hover_group with 0 view rebuilds"
    );
    h.pump_secs(0.3, 0.016);
    assert!(h.next_wake().is_none(), "after the hover tooltip's show delay, traffic-light hover must be idle");
}

#[test]
fn locale_switching_updates_caption_tooltips_and_a11y_labels() {
    let mut h = RuneTestHarness::new(
        true,
        |maximized, ui| TitleBar::new("i18n-tb").caption_style(CaptionStyle::Windows).maximized(*maximized).build(ui),
        (520.0, 120.0),
    );

    let check = |els: &[rune::ElementInfo], min: &str, max: &str, close: &str| {
        let find = |k: &str| els.iter().find(|e| e.key.as_deref() == Some(k)).unwrap();
        assert_eq!(find("i18n-tb/minimize").help.as_deref(), Some(min));
        assert_eq!(find("i18n-tb/minimize").label.as_deref(), Some(min));
        assert_eq!(find("i18n-tb/maximize").help.as_deref(), Some(max));
        assert_eq!(find("i18n-tb/maximize").label.as_deref(), Some(max));
        assert_eq!(find("i18n-tb/close").help.as_deref(), Some(close));
        assert_eq!(find("i18n-tb/close").label.as_deref(), Some(close));
    };

    check(&h.elements(), "Minimize", "Restore", "Close");
    *h.state_mut() = false;
    h.pump_rendered_frames(1, 1.0 / 60.0);
    check(&h.elements(), "Minimize", "Maximize", "Close");

    h.set_locale(AntLocale::zh_cn());
    check(&h.elements(), "最小化", "最大化", "关闭");
    *h.state_mut() = true;
    h.pump_rendered_frames(1, 1.0 / 60.0);
    check(&h.elements(), "最小化", "还原", "关闭");
}

#[test]
fn window_frame_tracks_window_focus_events_and_custom_action_callback() {
    let seen = Rc::new(Cell::new(0usize));
    let seen_ref = Rc::clone(&seen);
    let mut h = RuneTestHarness::with_cx(
        (),
        move |_, cx, ui| {
            let s = Rc::clone(&seen_ref);
            let tb = TitleBar::new("wf-tb")
                .caption_style(CaptionStyle::Windows)
                .on_action_any(move |act, _| {
                    if act == WindowAction::Close {
                        s.set(s.get() + 1);
                    }
                });
            WindowFrame::new("wf")
                .title_bar(tb)
                .focused(cx.window_focused())
                .body(el().key("wf-body").w_full().h_full())
                .build(ui)
        },
        (480.0, 240.0),
    );

    h.runtime_mut().window_focus(true);
    h.step(0.0);
    let active_border = h.elements().into_iter().find(|e| e.key.as_deref() == Some("wf")).unwrap().border_color;
    h.runtime_mut().window_focus(false);
    h.step(0.0);
    let inactive_border = h.elements().into_iter().find(|e| e.key.as_deref() == Some("wf")).unwrap().border_color;
    assert_ne!(active_border, inactive_border);

    let state = (WidgetStore::new(), Rc::new(NoopHost) as Rc<dyn DesktopHost>);
    let mut rt = rune::Runtime::new(
        state,
        |(store, host), _| {
            let ui = UiCtx::new(AntTheme::light(), AntLocale::en_us(), store.clone(), Rc::clone(host));
            let built = WindowFrame::new("root-wf").title("Standalone").build(&ui);
            let _ = ui.finish_frame();
            built
        },
        (400.0, 200.0),
        rune::Env::default(),
    );
    rt.window_focus(true);
    rt.frame(0.0);
    let root_active = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("root-wf")).unwrap().border_color;
    rt.window_focus(false);
    rt.frame(0.0);
    rt.frame(0.0);
    let root_inactive = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("root-wf")).unwrap().border_color;
    assert_ne!(root_active, root_inactive);

    h.click_key("wf-tb/close");
    assert_eq!(seen.get(), 1);
    assert_eq!(h.host().window_actions(), vec![WindowAction::Close]);
}

#[test]
fn rune_native_titlebar_drag_double_click_and_slot_isolation() {
    let mut h = RuneTestHarness::with_cx(
        ChromeState { tab: 0, focused: true },
        |_, cx, ui| {
            let win_ui = ui.with_rune_window(cx);
            let center_btn = el()
                .key("center-action")
                .size(72.0, 26.0)
                .focusable(true)
                .keyboard_focus_only()
                .on_press(|s: &mut ChromeState| s.tab += 1)
                .child(text("Run"));
            let tb = TitleBar::new("tb")
                .title("Native Workspace")
                .center(Slot::el(center_btn));
            WindowFrame::new("wf")
                .title_bar(tb)
                .body(el().key("body").w_full().h_full())
                .build(&win_ui)
        },
        (720.0, 360.0),
    );

    let mut insets = ChromeInsets::default();
    insets.trailing = 138.0;
    insets.height = 44.0;
    h.runtime_mut().set_chrome_insets(insets);
    h.runtime_mut().window_focus(true);
    h.step(0.0);

    let els = h.elements();
    assert!(!els.iter().any(|e| !e.exiting && e.key.as_deref() == Some("tb/minimize")));
    assert!(!els.iter().any(|e| !e.exiting && e.key.as_deref() == Some("tb/maximize")));
    assert!(!els.iter().any(|e| !e.exiting && e.key.as_deref() == Some("tb/close")));
    assert!((rect_of(&els, "tb/chrome-trailing-inset")[2] - 138.0).abs() < 0.5);
    assert!((rect_of(&els, "tb")[3] - 44.0).abs() < 0.5);
    let wf_el = els.iter().find(|e| !e.exiting && e.key.as_deref() == Some("wf")).unwrap();
    assert_eq!(wf_el.border_color, None);

    // Drag on bare drag-spacer -> Rune emits TitlebarAction::Drag (immediate or deferred).
    let (sx, sy) = center_of(&els, "tb/drag-spacer");
    h.runtime_mut().pointer_down(sx, sy);
    let act = h.runtime_mut().take_titlebar_action().or_else(|| {
        h.runtime_mut().pointer_move(sx + 12.0, sy);
        h.runtime_mut().take_titlebar_action()
    });
    assert_eq!(act, Some(TitlebarAction::Drag));
    h.runtime_mut().pointer_up(sx + 12.0, sy);

    // Double-click on bare drag-spacer -> Rune emits TitlebarAction::DoubleClick.
    h.step(0.6);
    h.runtime_mut().pointer_down(sx, sy);
    let _ = h.runtime_mut().take_titlebar_action();
    h.runtime_mut().pointer_up(sx, sy);
    h.step(0.05);
    h.runtime_mut().pointer_down(sx, sy);
    assert_eq!(
        h.runtime_mut().take_titlebar_action(),
        Some(TitlebarAction::DoubleClick)
    );
    h.runtime_mut().pointer_up(sx, sy);

    // Static title text also participates in native window drag.
    let (tx, ty) = center_of(&els, "tb/title");
    h.step(0.6);
    h.runtime_mut().pointer_down(tx, ty);
    let title_act = h.runtime_mut().take_titlebar_action().or_else(|| {
        h.runtime_mut().pointer_move(tx + 12.0, ty);
        h.runtime_mut().take_titlebar_action()
    });
    assert_eq!(title_act, Some(TitlebarAction::Drag));
    h.runtime_mut().pointer_up(tx + 12.0, ty);

    // Interactive child button handles press without triggering window drag or sticky focus.
    h.step(0.6);
    let (bx, by) = center_of(&els, "center-action");
    h.runtime_mut().pointer_move(bx, by);
    h.step(0.0);
    h.runtime_mut().pointer_down(bx, by);
    let btn_drag = h.runtime_mut().take_titlebar_action();
    h.runtime_mut().pointer_up(bx, by);
    h.step(0.0);
    assert_eq!(h.state().tab, 1);
    assert_eq!(btn_drag, None);
    assert_eq!(h.runtime_mut().take_titlebar_action(), None);
    h.assert_no_sticky_mouse_focus();
}

#[test]
fn rune_native_drag_only_fullscreen_focus_and_controls_false() {
    #[derive(Clone, Default)]
    struct ModeState {
        drag_only: bool,
    }

    let mut h = RuneTestHarness::with_cx(
        ModeState { drag_only: true },
        |s, cx, ui| {
            let win_ui = ui.with_rune_window(cx);
            let mut tb = TitleBar::new("tb").title("Adaptive Bar");
            if s.drag_only {
                tb = tb.double_click_maximize(false);
            }
            WindowFrame::new("wf")
                .title_bar(tb)
                .body(el().key("body").w_full().h_full())
                .build(&win_ui)
        },
        (720.0, 320.0),
    );

    let mut insets = ChromeInsets::default();
    insets.trailing = 138.0;
    insets.height = 44.0;
    h.runtime_mut().set_chrome_insets(insets);
    h.runtime_mut().window_focus(true);
    h.step(0.0);

    let (sx, sy) = center_of(&h.elements(), "tb/drag-spacer");
    h.runtime_mut().pointer_down(sx, sy);
    let first = h.runtime_mut().take_titlebar_action();
    h.runtime_mut().pointer_up(sx, sy);
    h.step(0.05);
    h.runtime_mut().pointer_down(sx, sy);
    let second = h.runtime_mut().take_titlebar_action();
    h.runtime_mut().pointer_up(sx, sy);
    assert_ne!(first, Some(TitlebarAction::DoubleClick));
    assert_ne!(second, Some(TitlebarAction::DoubleClick));
    assert!(
        first == Some(TitlebarAction::Drag) || second == Some(TitlebarAction::Drag) || {
            h.runtime_mut().pointer_down(sx, sy);
            h.runtime_mut().pointer_move(sx + 12.0, sy);
            let drag = h.runtime_mut().take_titlebar_action();
            h.runtime_mut().pointer_up(sx + 12.0, sy);
            drag == Some(TitlebarAction::Drag)
        }
    );

    // Focus tracking inside AntApp without explicit .focused(...).
    let active_bg = h.elements().into_iter().find(|e| !e.exiting && e.key.as_deref() == Some("tb")).unwrap().fill;
    h.runtime_mut().window_focus(false);
    h.step(0.0);
    let inactive_bg = h.elements().into_iter().find(|e| !e.exiting && e.key.as_deref() == Some("tb")).unwrap().fill;
    assert_ne!(active_bg, inactive_bg);
    h.runtime_mut().window_focus(true);
    h.step(0.0);

    // Full-screen with zeroed insets stays in CaptionStyle::Native and honours top inset.
    h.runtime_mut().set_full_screen(true);
    let mut fs_insets = ChromeInsets::default();
    fs_insets.height = 44.0;
    h.runtime_mut().set_chrome_insets(fs_insets);
    h.runtime_mut().set_full_screen_top_inset(28.0);
    h.step(0.0);
    let fs_els = h.elements();
    assert!(!fs_els.iter().any(|e| !e.exiting && e.key.as_deref() == Some("tb/close")));
    assert!((rect_of(&fs_els, "tb")[1] - 28.0).abs() < 0.5);

    // `Titlebar::controls(false)`: non-fullscreen, height > 0, zero leading/trailing -> self-drawn buttons
    // syncing directly to Rune's confirmed maximized state.
    h.runtime_mut().set_full_screen(false);
    h.runtime_mut().set_full_screen_top_inset(0.0);
    h.runtime_mut().set_chrome_insets(fs_insets);
    h.runtime_mut().set_maximized(true);
    h.step(0.0);
    let cfalse_els = h.elements();
    let max_btn = cfalse_els.iter().find(|e| !e.exiting && e.key.as_deref() == Some("tb/maximize"));
    let close_btn = cfalse_els.iter().find(|e| !e.exiting && e.key.as_deref() == Some("tb/close"));
    assert!(close_btn.is_some());
    assert!(cfalse_els.iter().any(|e| !e.exiting && e.key.as_deref() == Some("tb/icon-restore")));
    assert_eq!(max_btn.and_then(|e| e.help.as_deref()), Some("Restore"));
}

#[test]
fn borderless_window_frame_mounts_rune_resize_edges_and_respects_tiling_and_maximize() {
    let mut h = RuneTestHarness::with_cx(
        (),
        |_, cx, ui| {
            let win_ui = ui.with_rune_window(cx);
            WindowFrame::new("wf")
                .title_bar(TitleBar::new("tb").title("Borderless"))
                .body(el().key("body").w_full().h_full())
                .build(&win_ui)
        },
        (600.0, 360.0),
    );
    h.runtime_mut().set_chrome_insets(ChromeInsets::default());
    h.runtime_mut().window_focus(true);
    h.step(0.0);

    let all_edges = [
        ("wf/resize-north", ResizeEdge::North, Cursor::ResizeNs),
        ("wf/resize-south", ResizeEdge::South, Cursor::ResizeNs),
        ("wf/resize-west", ResizeEdge::West, Cursor::ResizeEw),
        ("wf/resize-east", ResizeEdge::East, Cursor::ResizeEw),
        ("wf/resize-northwest", ResizeEdge::NorthWest, Cursor::ResizeNwse),
        ("wf/resize-northeast", ResizeEdge::NorthEast, Cursor::ResizeNesw),
        ("wf/resize-southwest", ResizeEdge::SouthWest, Cursor::ResizeNesw),
        ("wf/resize-southeast", ResizeEdge::SouthEast, Cursor::ResizeNwse),
    ];
    let els = h.elements();
    for (k, _, _) in all_edges {
        assert!(els.iter().any(|e| !e.exiting && e.key.as_deref() == Some(k)), "missing {k}");
    }

    for (k, expected_edge, expected_cursor) in [
        ("wf/resize-east", ResizeEdge::East, Cursor::ResizeEw),
        ("wf/resize-southeast", ResizeEdge::SouthEast, Cursor::ResizeNwse),
        ("wf/resize-north", ResizeEdge::North, Cursor::ResizeNs),
    ] {
        let (x, y) = center_of(&els, k);
        h.move_to(x, y);
        assert_eq!(h.runtime().cursor(), expected_cursor, "cursor for {k}");
        h.runtime_mut().pointer_down(x, y);
        assert_eq!(h.runtime_mut().take_resize_action(), Some(expected_edge), "edge for {k}");
        assert_eq!(h.runtime_mut().take_titlebar_action(), None);
        h.runtime_mut().pointer_up(x, y);
    }

    // Close button area below the 4pt top resize band still fires WindowAction::Close.
    let close_rect = rect_of(&els, "tb/close");
    let cx_pt = close_rect[0] + close_rect[2] * 0.5;
    let cy_pt = (close_rect[1] + 6.0).max(close_rect[1] + close_rect[3] * 0.55);
    h.runtime_mut().pointer_move(cx_pt, cy_pt);
    h.step(0.0);
    h.runtime_mut().pointer_down(cx_pt, cy_pt);
    let close_resize = h.runtime_mut().take_resize_action();
    h.runtime_mut().pointer_up(cx_pt, cy_pt);
    h.step(0.0);
    assert_eq!(close_resize, None);
    assert_eq!(h.runtime_mut().take_resize_action(), None);
    assert_eq!(h.host().window_actions(), vec![WindowAction::Close]);

    // Maximized state removes all resize strips and outer border.
    h.runtime_mut().set_maximized(true);
    h.step(0.0);
    let max_els = h.elements();
    for (k, _, _) in all_edges {
        assert!(!max_els.iter().any(|e| !e.exiting && e.key.as_deref() == Some(k)), "unexpected {k} while maximized");
    }
    assert_eq!(
        max_els.iter().find(|e| !e.exiting && e.key.as_deref() == Some("wf")).unwrap().border_color,
        None
    );

    // Tiled top+left omits north/west/northwest strips, and maximize=Some(false) omits button & dbl-click.
    h.runtime_mut().set_maximized(false);
    h.runtime_mut().set_window_manager_state(
        WindowManagerState::default()
            .with_tiled_edges(Some(TiledEdges::new(true, false, false, true)))
            .with_actions(WindowActions::default().with_maximize(Some(false))),
    );
    h.step(0.0);
    let tiled_els = h.elements();
    for omitted in ["wf/resize-north", "wf/resize-west", "wf/resize-northwest", "tb/maximize"] {
        assert!(!tiled_els.iter().any(|e| !e.exiting && e.key.as_deref() == Some(omitted)), "unexpected {omitted}");
    }
    assert!(tiled_els.iter().any(|e| !e.exiting && e.key.as_deref() == Some("wf/resize-east")));
    assert!(tiled_els.iter().any(|e| !e.exiting && e.key.as_deref() == Some("wf/resize-southeast")));

    let (sx, sy) = center_of(&tiled_els, "tb/drag-spacer");
    h.step(0.6);
    h.runtime_mut().pointer_down(sx, sy);
    let a1 = h.runtime_mut().take_titlebar_action();
    h.runtime_mut().pointer_up(sx, sy);
    h.step(0.05);
    h.runtime_mut().pointer_down(sx, sy);
    let a2 = h.runtime_mut().take_titlebar_action();
    h.runtime_mut().pointer_up(sx, sy);
    assert_ne!(a1, Some(TitlebarAction::DoubleClick));
    assert_ne!(a2, Some(TitlebarAction::DoubleClick));
}

#[test]
fn embedded_mock_titlebar_never_triggers_os_titlebar_drag() {
    let mut h1 = RuneTestHarness::new(
        (),
        |_, ui| {
            WindowFrame::new("wf")
                .title_bar(TitleBar::new("tb").title("Mock"))
                .body(el().key("body").w_full().h_full())
                .build(ui)
        },
        (520.0, 200.0),
    );
    h1.drag_key("tb/drag-spacer", (30.0, 0.0), 3);
    assert_eq!(h1.host().window_actions(), vec![WindowAction::StartDrag]);
    assert_eq!(h1.runtime_mut().take_titlebar_action(), None);

    let mut h2 = RuneTestHarness::with_cx(
        (),
        |_, cx, ui| {
            let embedded_ui = ui.with_rune_window(cx).without_window_chrome();
            WindowFrame::new("wf")
                .title_bar(TitleBar::new("tb").title("Embedded Mock"))
                .body(el().key("body").w_full().h_full())
                .build(&embedded_ui)
        },
        (520.0, 200.0),
    );
    h2.drag_key("tb/drag-spacer", (30.0, 0.0), 3);
    assert_eq!(h2.host().window_actions(), vec![WindowAction::StartDrag]);
    assert_eq!(h2.runtime_mut().take_titlebar_action(), None);
}

#[test]
fn sync_rune_caption_labels_updates_rune_labels() {
    sync_rune_caption_labels(&AntLocale::zh_cn());
    assert_eq!(rune::labels::label(rune::Label::Minimize), "最小化");
    assert_eq!(rune::labels::label(rune::Label::Maximize), "最大化");
    assert_eq!(rune::labels::label(rune::Label::Restore), "还原");
    assert_eq!(rune::labels::label(rune::Label::Close), "关闭");

    // Restore global English defaults so other tests observe standard labels.
    sync_rune_caption_labels(&AntLocale::en_us());
    assert_eq!(rune::labels::label(rune::Label::Minimize), "Minimize");
    assert_eq!(rune::labels::label(rune::Label::Maximize), "Maximize");
    assert_eq!(rune::labels::label(rune::Label::Restore), "Restore");
    assert_eq!(rune::labels::label(rune::Label::Close), "Close");
}

#[test]
fn window_frame_without_title_bar_keeps_body_and_borderless_resize_edges() {
    let mut h = RuneTestHarness::with_cx(
        (),
        |_, cx, ui| {
            let mut wc = antd_primitives::WindowChromeState::from_cx(cx);
            wc.decoration_mode = rune::DecorationMode::Client;
            wc.insets = rune::ChromeInsets::default();
            wc.insets.top = 10.0;
            wc.maximized = false;
            wc.full_screen = false;
            let native_ui = ui.with_window_chrome(wc);
            WindowFrame::new("split-win")
                .show_title_bar(false)
                .body(el().key("split-body").w_full().h_full())
                .build(&native_ui)
        },
        (600.0, 400.0),
    );
    h.step(0.0);

    assert!(h.runtime_mut().find("split-win/title-bar").is_none());
    let els = h.runtime_mut().elements();
    let body = els
        .iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some("split-body"))
        .expect("split-body");
    assert!((body.rect[1] - 10.0).abs() < 0.5, "insets.top must pad body: {:?}", body.rect);
    for edge in [
        "resize-north",
        "resize-south",
        "resize-west",
        "resize-east",
        "resize-northwest",
        "resize-northeast",
        "resize-southwest",
        "resize-southeast",
    ] {
        assert!(
            h.runtime_mut().find(&format!("split-win/{edge}")).is_some(),
            "expected borderless resize strip {edge}"
        );
    }
}
