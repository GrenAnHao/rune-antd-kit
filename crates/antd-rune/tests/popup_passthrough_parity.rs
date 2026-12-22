//! Headless regression tests verifying that non-modal floating popups (`Popover`, `Dropdown`,
//! `Select`, etc.) and `mask(false)` `Modal` / `Drawer` instances never isolate background UI:
//! - Hovering external controls (such as left sidebar `nav` items) retains `Cursor::Pointer` and
//!   hover state while a popup is open.
//! - Clicking a sidebar `nav` item dismisses the open popup AND activates the `nav` item in
//!   **1 single click** (no two-click scrim swallowing).
//! - Clicking inside the open popup keeps it open; clicking its toggle trigger closes it cleanly
//!   without double-toggling; settled popups stay at `0 FPS` idle.

#![forbid(unsafe_code)]

use std::rc::Rc;

use antd_rune::prelude::*;
use rune::{Cursor, Cx, El, Env, Key, KeyEvent, Mods, Runtime, col, row, text};

fn has_live_key<S: 'static>(rt: &Runtime<S>, key: &str) -> bool {
    rt.elements()
        .into_iter()
        .any(|e| !e.exiting && e.key.as_deref() == Some(key))
}

fn key_center<S: 'static>(rt: &Runtime<S>, key: &str) -> (f32, f32) {
    let r = rt
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing live element `{key}`"))
        .rect;
    (r[0] + r[2] * 0.5, r[1] + r[3] * 0.5)
}

fn click<S: 'static>(rt: &mut Runtime<S>, x: f32, y: f32) {
    rt.pointer_move(x, y);
    rt.frame(0.016);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.016);
}

#[derive(Default)]
struct PassthroughState {
    store: WidgetStore,
    nav_clicks: usize,
    pop_inner_clicks: usize,
    dd_picked: Option<String>,
    sel_val: Option<String>,
    modal_no_mask: bool,
    drawer_no_mask: bool,
}

fn passthrough_view(s: &PassthroughState, cx: &mut Cx<PassthroughState>) -> El {
    let mut theme = ConfigProvider::new().resolve();
    theme.motion = false;
    configure_cx(cx, &theme);
    let ui_cx = UiCtx::new(
        theme.clone(),
        AntLocale::en_us(),
        s.store.clone(),
        Rc::new(HeadlessHost::new()),
    );

    let sidebar = col()
        .w(180.0)
        .h_full()
        .padding(16.0)
        .gap(8.0)
        .child(
            row()
                .key("sidebar/nav-item")
                .role("button")
                .label("Navigation Item")
                .w_full()
                .h(36.0)
                .px(12.0)
                .center_y()
                .radius(theme.border_radius)
                .fill(theme.color_bg_container)
                .hover_fill(theme.primary.bg)
                .cursor(Cursor::Pointer)
                .on_press(|st: &mut PassthroughState| st.nav_clicks += 1)
                .child(text("Nav · Overview")),
        );

    let pop_content = col().gap(8.0).child(
        Button::new("Inside Popover")
            .key("pop/inside-btn")
            .size(ComponentSize::Small)
            .on_press(|st: &mut PassthroughState| st.pop_inner_clicks += 1)
            .build(&ui_cx),
    );
    let popover = Popover::new(
        "pop",
        Button::new("Open Popover").key("pop-btn").build(&ui_cx),
        pop_content,
    )
    .title("Popover Card")
    .build(&ui_cx);

    let dropdown = Dropdown::new(
        "dd",
        Button::new("Click Dropdown").key("dd-btn").build(&ui_cx),
        vec![
            DropdownItem::new("edit", "Edit Item"),
            DropdownItem::new("dup", "Duplicate"),
        ],
    )
    .trigger(DropdownTrigger::Click)
    .on_select(|st: &mut PassthroughState, k, _| st.dd_picked = Some(k.to_owned()))
    .build(&ui_cx);

    let select = Select::new(
        "sel",
        vec![
            SelectOption::new("alpha", "Alpha"),
            SelectOption::new("beta", "Beta"),
        ],
    )
    .value(s.sel_val.as_deref())
    .on_choose(|st: &mut PassthroughState, v, _| st.sel_val = Some(v.to_owned()))
    .build(&ui_cx);

    let _modal = Modal::new(
        "nm-modal",
        s.modal_no_mask,
        "Non-Modal Dialog",
        text("Background remains interactive when mask=false"),
    )
    .mask(false)
    .on_cancel(|st: &mut PassthroughState, _| st.modal_no_mask = false)
    .build(&ui_cx);

    let _drawer = Drawer::new(
        "nm-drawer",
        s.drawer_no_mask,
        "Non-Modal Drawer",
        text("Sidebar stays clickable when mask=false"),
    )
    .mask(false)
    .size(260.0)
    .on_close(|st: &mut PassthroughState, _| st.drawer_no_mask = false)
    .build(&ui_cx);

    let main_pane = col()
        .grow(1.0)
        .padding(24.0)
        .gap(20.0)
        .child(row().gap(20.0).child(popover).child(dropdown).child(select));

    AntApp::new(row().w_full().h_full().child(sidebar).child(main_pane)).build(&ui_cx)
}

#[test]
fn non_modal_popups_preserve_sidebar_hover_cursor_and_single_click_passthrough() {
    let mut rt = Runtime::new(
        PassthroughState::default(),
        passthrough_view,
        (960.0, 560.0),
        Env::new(true, 1.0),
    );
    rt.frame(0.016);

    // 1. Popover: open -> inside click stays open -> sidebar hover gets Cursor::Pointer ->
    //    1 click on sidebar nav both closes Popover AND triggers nav action!
    let (px, py) = key_center(&rt, "pop/hit");
    click(&mut rt, px, py);
    assert!(has_live_key(&rt, "pop/card"), "Popover must open");
    assert!(!rt.frame(0.016), "settled Popover must stay 0-FPS idle");

    let (ix, iy) = key_center(&rt, "pop/inside-btn");
    click(&mut rt, ix, iy);
    assert!(has_live_key(&rt, "pop/card"), "inside click must keep Popover open");
    assert_eq!(rt.state.pop_inner_clicks, 1);

    let (nx, ny) = key_center(&rt, "sidebar/nav-item");
    rt.pointer_move(nx, ny);
    rt.frame(0.016);
    assert_eq!(
        rt.cursor(),
        Cursor::Pointer,
        "hovering sidebar nav while Popover is open must preserve Pointer cursor"
    );

    click(&mut rt, nx, ny);
    assert!(!has_live_key(&rt, "pop/card"), "Popover must dismiss on outside nav click");
    assert_eq!(
        rt.state.nav_clicks, 1,
        "sidebar nav must fire in 1 single click while Popover was open"
    );

    // Clicking Popover trigger while open toggles it closed cleanly without double-reopening.
    click(&mut rt, px, py);
    assert!(has_live_key(&rt, "pop/card"));
    click(&mut rt, px, py);
    assert!(!has_live_key(&rt, "pop/card"), "trigger click must toggle Popover closed");

    // 2. Click-mode Dropdown: open -> hover & 1-click sidebar nav dismisses AND activates nav.
    let (dx, dy) = key_center(&rt, "dd/trigger");
    click(&mut rt, dx, dy);
    assert!(has_live_key(&rt, "dd/menu"), "Dropdown must open");
    rt.pointer_move(nx, ny);
    rt.frame(0.016);
    assert_eq!(rt.cursor(), Cursor::Pointer);
    click(&mut rt, nx, ny);
    assert!(!has_live_key(&rt, "dd/menu"), "Dropdown must dismiss on outside nav click");
    assert_eq!(rt.state.nav_clicks, 2, "sidebar nav must fire in 1 click while Dropdown was open");

    // 3. Select: open -> hover & 1-click sidebar nav dismisses AND activates nav.
    let (sx, sy) = key_center(&rt, "sel/trigger");
    click(&mut rt, sx, sy);
    assert!(has_live_key(&rt, "sel/popup"), "Select must open");
    rt.pointer_move(nx, ny);
    rt.frame(0.016);
    assert_eq!(rt.cursor(), Cursor::Pointer);
    click(&mut rt, nx, ny);
    assert!(!has_live_key(&rt, "sel/popup"), "Select must dismiss on outside nav click");
    assert_eq!(rt.state.nav_clicks, 3, "sidebar nav must fire in 1 click while Select was open");
}

#[test]
fn mask_false_modal_and_drawer_do_not_isolate_background_sidebar() {
    let mut rt = Runtime::new(
        PassthroughState {
            modal_no_mask: true,
            ..Default::default()
        },
        passthrough_view,
        (960.0, 560.0),
        Env::new(true, 1.0),
    );
    rt.frame(0.016);
    assert!(has_live_key(&rt, "nm-modal"));

    let (nx, ny) = key_center(&rt, "sidebar/nav-item");
    rt.pointer_move(nx, ny);
    rt.frame(0.016);
    assert_eq!(rt.cursor(), Cursor::Pointer, "Modal(mask=false) must not swallow sidebar hover");
    click(&mut rt, nx, ny);
    assert_eq!(rt.state.nav_clicks, 1, "Modal(mask=false) must allow background sidebar click");
    assert!(rt.state.modal_no_mask, "Modal(mask=false) stays open while interacting outside");

    rt.update(|st, _| {
        st.modal_no_mask = false;
        st.drawer_no_mask = true;
    });
    rt.frame(0.016);
    assert!(has_live_key(&rt, "nm-drawer"));

    rt.pointer_move(nx, ny);
    rt.frame(0.016);
    assert_eq!(rt.cursor(), Cursor::Pointer, "Drawer(mask=false) must not swallow sidebar hover");
    click(&mut rt, nx, ny);
    assert_eq!(rt.state.nav_clicks, 2, "Drawer(mask=false) must allow background sidebar click");
    assert!(rt.state.drawer_no_mask, "Drawer(mask=false) stays open while interacting outside");
}

#[derive(Default)]
struct FocusTriggerState {
    store: WidgetStore,
    outside_clicks: usize,
    pop_inner_clicks: usize,
}

fn focus_trigger_view(s: &FocusTriggerState, cx: &mut Cx<FocusTriggerState>) -> El {
    let mut theme = ConfigProvider::new().resolve();
    theme.motion = false;
    configure_cx(cx, &theme);
    let ui_cx = UiCtx::new(
        theme.clone(),
        AntLocale::en_us(),
        s.store.clone(),
        Rc::new(HeadlessHost::new()),
    );

    let outside_btn = Button::new("Outside")
        .key("outside-btn")
        .on_press(|st: &mut FocusTriggerState| st.outside_clicks += 1)
        .build(&ui_cx);

    let pop_foc = Popover::new(
        "pop-foc",
        Button::new("Focus me").key("pop-foc-btn").build(&ui_cx),
        col().gap(8.0).child(
            Button::new("Inside Focus Popover")
                .key("pop-foc/inside-btn")
                .size(ComponentSize::Small)
                .on_press(|st: &mut FocusTriggerState| st.pop_inner_clicks += 1)
                .build(&ui_cx),
        ),
    )
    .title("Focus Trigger")
    .trigger_mode(PopoverTrigger::Focus)
    .build(&ui_cx);

    let pop_wrap_foc = Popover::new(
        "pop-wrap-foc",
        row()
            .key("pop-wrap-inner")
            .child(Button::new("Wrapped Focus").key("pop-wrap-foc-btn").build(&ui_cx)),
        text("Wrapped focus content"),
    )
    .title("Wrapped Focus Trigger")
    .trigger_mode(PopoverTrigger::Focus)
    .build(&ui_cx);

    let pop_cf = Popover::new(
        "pop-cf",
        Button::new("Click + Focus").key("pop-cf-btn").build(&ui_cx),
        text("Click and focus content"),
    )
    .title("Click + Focus Trigger")
    .trigger_modes([PopoverTrigger::Click, PopoverTrigger::Focus])
    .build(&ui_cx);

    let tip_foc = Tooltip::new(
        "tip-foc",
        "Focus tooltip title",
        Button::new("Focus Tooltip").key("tip-foc-btn").build(&ui_cx),
    )
    .trigger_mode(TooltipTrigger::Focus)
    .build(&ui_cx);

    AntApp::new(
        row()
            .padding(24.0)
            .gap(16.0)
            .child(outside_btn)
            .child(pop_foc)
            .child(pop_wrap_foc)
            .child(pop_cf)
            .child(tip_foc),
    )
    .build(&ui_cx)
}

fn send_key<S: 'static>(rt: &mut Runtime<S>, key: Key) {
    rt.key(KeyEvent {
        key,
        mods: Mods::default(),
    });
    rt.frame(0.016);
}

#[test]
fn focus_trigger_popover_and_tooltip_open_on_click_and_tab_and_close_on_blur() {
    let mut rt = Runtime::new(
        FocusTriggerState::default(),
        focus_trigger_view,
        (960.0, 480.0),
        Env::new(true, 1.0),
    );
    rt.frame(0.016);

    let (ox, oy) = key_center(&rt, "outside-btn");
    let (fx, fy) = key_center(&rt, "pop-foc-btn");

    // 1. Direct Button trigger (`PopoverTrigger::Focus`): click opens without sticky focus ring.
    click(&mut rt, fx, fy);
    assert!(has_live_key(&rt, "pop-foc/card"), "clicking Focus me must open Popover");
    let foc_el = rt
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some("pop-foc-btn"))
        .expect("pop-foc-btn live");
    assert!(foc_el.focused, "pop-foc-btn should hold focus while Focus popover is open");
    assert!(
        !foc_el.focus_visible,
        "mouse click on Focus me must not show a sticky keyboard focus ring"
    );

    // Clicking inside Focus Popover preserves trigger focus and fires inner action.
    let (ix, iy) = key_center(&rt, "pop-foc/inside-btn");
    click(&mut rt, ix, iy);
    assert!(
        has_live_key(&rt, "pop-foc/card"),
        "clicking inside Focus Popover must keep it open"
    );
    assert_eq!(rt.state.pop_inner_clicks, 1);

    // Clicking outside blurs trigger, closes Popover, and activates outside button in 1 click.
    click(&mut rt, ox, oy);
    assert!(
        !has_live_key(&rt, "pop-foc/card"),
        "clicking outside must blur and close Focus Popover"
    );
    assert_eq!(rt.state.outside_clicks, 1);

    // Tab navigation focuses pop-foc-btn cleanly (no duplicate stop on pop-foc/trigger).
    let mut reached = false;
    for _ in 0..8 {
        send_key(&mut rt, Key::Tab);
        assert_ne!(
            rt.presented_focus_key(),
            Some("pop-foc/trigger"),
            "trigger wrapper must not create a duplicate Tab stop"
        );
        if rt.presented_focus_key() == Some("pop-foc-btn") {
            reached = true;
            break;
        }
    }
    assert!(reached, "Tab must reach pop-foc-btn");
    assert!(has_live_key(&rt, "pop-foc/card"), "Tab focus must open Popover");
    let tab_foc_el = rt
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some("pop-foc-btn"))
        .expect("pop-foc-btn live");
    assert!(tab_foc_el.focus_visible, "Tab focus must show focus_visible ring");

    // Tabbing away closes Focus Popover.
    send_key(&mut rt, Key::Tab);
    assert_ne!(rt.presented_focus_key(), Some("pop-foc-btn"));
    assert!(!has_live_key(&rt, "pop-foc/card"), "Tabbing away must close Focus Popover");

    // Click to reopen, then Escape dismisses cleanly.
    click(&mut rt, fx, fy);
    assert!(has_live_key(&rt, "pop-foc/card"));
    send_key(&mut rt, Key::Escape);
    assert!(!has_live_key(&rt, "pop-foc/card"), "Escape must dismiss Focus Popover");

    click(&mut rt, ox, oy);
    assert!(!has_live_key(&rt, "pop-foc/card"));

    // 2. Wrapped Button trigger (`PopoverTrigger::Focus`).
    let (wx, wy) = key_center(&rt, "pop-wrap-foc-btn");
    click(&mut rt, wx, wy);
    assert!(
        has_live_key(&rt, "pop-wrap-foc/card"),
        "wrapped Focus Button trigger must open Popover on click"
    );
    click(&mut rt, ox, oy);
    assert!(
        !has_live_key(&rt, "pop-wrap-foc/card"),
        "outside click must dismiss wrapped Focus Popover"
    );

    // 3. Combined `[PopoverTrigger::Click, PopoverTrigger::Focus]` toggles without double-flipping.
    let (cx_hit, cy_hit) = key_center(&rt, "pop-cf/hit");
    click(&mut rt, cx_hit, cy_hit);
    assert!(
        has_live_key(&rt, "pop-cf/card"),
        "Click + Focus Popover must open cleanly on first click"
    );
    click(&mut rt, cx_hit, cy_hit);
    assert!(
        !has_live_key(&rt, "pop-cf/card"),
        "Click + Focus Popover must close cleanly on second click"
    );

    // 4. `Tooltip::trigger_mode(TooltipTrigger::Focus)` with `Button`.
    let (tx, ty) = key_center(&rt, "tip-foc-btn");
    click(&mut rt, tx, ty);
    assert!(
        has_live_key(&rt, "tip-foc/tip"),
        "Focus Tooltip must open when clicking Focus Button trigger"
    );
    click(&mut rt, ox, oy);
    assert!(
        !has_live_key(&rt, "tip-foc/tip"),
        "Focus Tooltip must close when clicking outside"
    );
}
