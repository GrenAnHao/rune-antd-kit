//! Comprehensive Web & Desktop IME parity tests covering:
//! - Uncontrolled `Input`, `TextArea`, `SearchInput`, `PasswordInput`, `AutoComplete`, `Mentions`
//!   backed by `TextEditPool` (`WebImeTarget::Field`, real `EditLens`).
//! - `ChatComposer`, `CommandPalette`, `PathInput`, `PropertyGrid` text editor & search.
//! - Custom-drawn `PopupSearchBox` (`Select`, `TreeSelect`, `Cascader`, `Transfer` search) via
//!   `.ime_cursor()` + `AntApp::handle_ime` (`WebImeTarget::AppCursor`).

use std::rc::Rc;

use antd_rune::prelude::*;
use rune::{App, AppSpec, Cx, El, Env, Ime, Key, KeyEvent, Runtime, TextEdit, col};

#[derive(Default)]
struct FieldState {
    store: WidgetStore,
    text_edits: TextEditPool,
    seed: TextEdit,
    changes: usize,
    dis_changes: usize,
    sent_messages: Vec<String>,
    sel_val: Option<String>,
    sel_open: bool,
    transfer: TransferState,
    palette_open: bool,
    path_val: String,
    ac_open: bool,
    show_popup: bool,
}

fn click_key<S: 'static>(rt: &mut Runtime<S>, key: &str) {
    let (x, y) = rt
        .find(key)
        .unwrap_or_else(|| panic!("expected element `{key}` to be mounted"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.016);
}

#[test]
fn input_field_ime_pool_lifecycle_utf8_and_guards() {
    fn view(s: &FieldState, cx: &mut Cx<FieldState>) -> El {
        let mut theme = AntTheme::light();
        theme.motion = false;
        configure_cx(cx, &theme);
        let ui = UiCtx::new(
            theme,
            AntLocale::zh_cn(),
            s.store.clone(),
            Rc::new(HeadlessHost::new()),
        )
        .with_text_edit_pool(&s.text_edits, |st: &mut FieldState| &mut st.text_edits);

        let body = col()
            .w(420.0)
            .padding(16.0)
            .gap(12.0)
            .child(
                Input::new("inp-a", &s.seed)
                    .placeholder("Input A")
                    .max_length(6)
                    .on_change(|st: &mut FieldState, _| st.changes += 1)
                    .build(&ui),
            )
            .child(
                Input::new("inp-b", &s.seed)
                    .placeholder("Input B")
                    .build(&ui),
            )
            .child(
                Input::new("inp-dis", &s.seed)
                    .placeholder("Disabled")
                    .disabled(true)
                    .on_change(|st: &mut FieldState, _| st.dis_changes += 1)
                    .build(&ui),
            )
            .child(
                Input::new("inp-ro", &s.seed)
                    .placeholder("ReadOnly")
                    .read_only(true)
                    .build(&ui),
            )
            .child(
                PasswordInput::new("inp-pwd", &s.seed, false)
                    .placeholder("Password")
                    .build(&ui),
            );
        AntApp::new(body).build(&ui)
    }

    let app = App::new(AppSpec::new("ime-field-test", (500.0, 420.0), FieldState::default, view))
        .on_ime(|st, ime, tx| AntApp::handle_ime(&st.store, ime, tx));
    let mut rt = app.headless_runtime((500.0, 420.0), Env::new(true, 1.0));
    rt.frame(0.0);

    // 1. Focus editable uncontrolled Input A -> IME area is active near the field, NOT (0, 0).
    click_key(&mut rt, "inp-a");
    let area = rt.ime_area().expect("editable Input must expose ime_area");
    assert!(area[0] > 10.0 && area[1] > 10.0, "caret rect must not sit at origin: {area:?}");

    // 2. Live Preedit does not corrupt committed text in WidgetStore.
    rt.ime(Ime::Preedit("nihao".into(), Some((5, 5)), Vec::new()));
    rt.frame(0.016);
    assert_eq!(read_uncontrolled_input(&rt.state.store, "", "inp-a"), "");

    // 3. Commit UTF-8 Chinese text, verify on_change fired & pool/store synced.
    rt.ime(Ime::Commit("你好世界".into()));
    rt.frame(0.016);
    assert_eq!(read_uncontrolled_input(&rt.state.store, "", "inp-a"), "你好世界");
    assert!(rt.state.changes >= 1, "IME commit must fire on_change");

    // 4. Backspace deletes one full UTF-8 Chinese char without panic.
    rt.key(KeyEvent::from(Key::Backspace));
    rt.frame(0.016);
    assert_eq!(read_uncontrolled_input(&rt.state.store, "", "inp-a"), "你好世");

    // 5. max_length(6) respects UTF-8 char count (no mid-codepoint panic).
    rt.ime(Ime::Commit("Hi你好123".into()));
    rt.frame(0.016);
    let after_cap = read_uncontrolled_input(&rt.state.store, "", "inp-a");
    assert!(after_cap.chars().count() <= 6, "max_length must cap by char count: {after_cap:?}");
    assert!(after_cap.starts_with("你好世Hi"), "expected mixed prefix kept: {after_cap:?}");

    // 6. Programmatic write_uncontrolled_input overrides pooled text cleanly.
    write_uncontrolled_input(&rt.state.store, "", "inp-a", "重置");
    rt.invalidate();
    rt.frame(0.016);
    assert_eq!(read_uncontrolled_input(&rt.state.store, "", "inp-a"), "重置");

    // 7. Switching to Input B clears any in-flight preedit without leaking into B.
    rt.ime(Ime::Preedit("ceshi".into(), Some((5, 5)), Vec::new()));
    rt.frame(0.016);
    click_key(&mut rt, "inp-b");
    rt.ime(Ime::Commit("第二".into()));
    rt.frame(0.016);
    assert_eq!(read_uncontrolled_input(&rt.state.store, "", "inp-a"), "重置");
    assert_eq!(read_uncontrolled_input(&rt.state.store, "", "inp-b"), "第二");

    // 8. Escape cancels preedit cleanly.
    rt.ime(Ime::Preedit("quxiao".into(), Some((6, 6)), Vec::new()));
    rt.frame(0.016);
    rt.key(KeyEvent::from(Key::Escape));
    rt.frame(0.016);
    assert_eq!(read_uncontrolled_input(&rt.state.store, "", "inp-b"), "第二");

    // 9. Disabled & read-only Inputs must NOT accept IME commits.
    click_key(&mut rt, "inp-dis");
    rt.ime(Ime::Commit("不应写入".into()));
    rt.frame(0.016);
    assert_eq!(read_uncontrolled_input(&rt.state.store, "", "inp-dis"), "");
    assert_eq!(rt.state.dis_changes, 0);

    click_key(&mut rt, "inp-ro");
    rt.ime(Ime::Commit("只读".into()));
    rt.frame(0.016);
    assert_eq!(read_uncontrolled_input(&rt.state.store, "", "inp-ro"), "");

    // 10. PasswordInput keeps ASCII password entry working while keeping IME disabled.
    click_key(&mut rt, "inp-pwd");
    assert!(rt.ime_area().is_none(), "PasswordInput must keep IME area off");
    rt.key(KeyEvent::from(Key::Text("abc123".into())));
    rt.frame(0.016);
    assert_eq!(read_uncontrolled_input(&rt.state.store, "", "inp-pwd"), "abc123");
}

#[test]
fn textarea_autocomplete_mentions_and_desktop_editors_ime() {
    fn view(s: &FieldState, cx: &mut Cx<FieldState>) -> El {
        let mut theme = AntTheme::light();
        theme.motion = false;
        configure_cx(cx, &theme);
        let ui = UiCtx::new(
            theme,
            AntLocale::zh_cn(),
            s.store.clone(),
            Rc::new(HeadlessHost::new()),
        )
        .with_text_edit_pool(&s.text_edits, |st: &mut FieldState| &mut st.text_edits);

        let body = col()
            .w(500.0)
            .padding(16.0)
            .gap(10.0)
            .child(TextArea::new("ta-ime", &s.seed).rows(3).build(&ui))
            .child(
                AutoComplete::new(
                    "ac-ime",
                    &s.seed,
                    vec!["北京".into(), "上海".into()],
                )
                .open(s.ac_open)
                .on_open_change(|st: &mut FieldState, o, _| st.ac_open = o)
                .build(&ui),
            )
            .child(
                Mentions::new(
                    "mt-ime",
                    &s.seed,
                    vec!["张三".into(), "李四".into()],
                )
                .build(&ui),
            )
            .child(
                antd_rune::desktop::ChatComposer::new("chat-ime")
                    .on_send::<FieldState>(|st, msg, _| st.sent_messages.push(msg.to_owned()))
                    .build(&ui),
            )
            .child(
                antd_rune::desktop::PathInput::new("path-ime")
                    .value(s.path_val.clone())
                    .on_change::<FieldState>(|st, next, _| st.path_val = next.to_owned())
                    .build(&ui),
            )
            .child(
                antd_rune::desktop::CommandPalette::new("pal-ime")
                    .commands(vec![
                        antd_rune::desktop::CommandSpec::new("ov", "组件总览"),
                        antd_rune::desktop::CommandSpec::new("inp", "输入框"),
                    ])
                    .open(s.palette_open)
                    .on_open_change::<FieldState>(|st, o, _| st.palette_open = o)
                    .build(&ui),
            );
        AntApp::new(body).build(&ui)
    }

    let app = App::new(AppSpec::new("ime-widgets-test", (600.0, 760.0), FieldState::default, view))
        .on_ime(|st, ime, tx| AntApp::handle_ime(&st.store, ime, tx));
    let mut rt = app.headless_runtime((600.0, 760.0), Env::new(true, 1.0));
    rt.frame(0.0);

    // TextArea multi-line IME
    click_key(&mut rt, "ta-ime");
    assert!(rt.ime_area().is_some());
    rt.ime(Ime::Commit("多行中文".into()));
    rt.frame(0.016);
    rt.key(KeyEvent::from(Key::Enter));
    rt.ime(Ime::Commit("第二行".into()));
    rt.frame(0.016);
    assert_eq!(
        read_uncontrolled_input(&rt.state.store, "", "ta-ime"),
        "多行中文\n第二行"
    );

    // AutoComplete IME
    click_key(&mut rt, "ac-ime");
    assert!(rt.ime_area().is_some());
    rt.ime(Ime::Commit("北京".into()));
    rt.frame(0.016);
    assert_eq!(read_uncontrolled_input(&rt.state.store, "", "ac-ime"), "北京");
    rt.key(KeyEvent::from(Key::Escape));
    rt.frame(0.016);

    // Mentions IME
    click_key(&mut rt, "mt-ime");
    assert_eq!(rt.presented_focus_key(), Some("mt-ime"));
    assert!(rt.ime_area().is_some());
    rt.key(KeyEvent::from(Key::Text("@".into())));
    rt.ime(Ime::Commit("张".into()));
    rt.frame(0.016);
    assert_eq!(read_uncontrolled_input(&rt.state.store, "", "mt-ime"), "@张");

    // ChatComposer IME + Enter send
    click_key(&mut rt, "chat-ime/input");
    assert!(rt.ime_area().is_some());
    rt.ime(Ime::Commit("你好AI".into()));
    rt.frame(0.016);
    rt.key(KeyEvent::from(Key::Enter));
    rt.frame(0.016);
    assert_eq!(rt.state.sent_messages, vec!["你好AI".to_owned()]);

    // PathInput IME
    click_key(&mut rt, "path-ime-input");
    assert!(rt.ime_area().is_some());
    rt.ime(Ime::Commit("文档目录".into()));
    rt.frame(0.016);
    assert!(rt.state.path_val.contains("文档目录"), "got {:?}", rt.state.path_val);

    // CommandPalette IME
    rt.state.palette_open = true;
    rt.invalidate();
    rt.frame(0.016);
    click_key(&mut rt, "pal-ime-input");
    assert!(rt.ime_area().is_some());
    rt.ime(Ime::Commit("总览".into()));
    rt.frame(0.016);
    assert_eq!(
        read_uncontrolled_input(&rt.state.store, "", "pal-ime-input"),
        "总览"
    );
}

#[test]
fn popup_search_box_app_cursor_ime_filters_and_cleans_up() {
    fn view(s: &FieldState, cx: &mut Cx<FieldState>) -> El {
        let mut theme = AntTheme::light();
        theme.motion = false;
        configure_cx(cx, &theme);
        let ui = UiCtx::new(
            theme,
            AntLocale::zh_cn(),
            s.store.clone(),
            Rc::new(HeadlessHost::new()),
        )
        .with_text_edit_pool(&s.text_edits, |st: &mut FieldState| &mut st.text_edits);

        let mut body = col().w(620.0).padding(16.0).gap(12.0);
        if s.show_popup {
            body = body
                .child(
                    Select::new(
                        "sel-ime",
                        vec![
                            SelectOption::new("bj", "北京"),
                            SelectOption::new("sh", "上海"),
                        ],
                    )
                    .searchable(true)
                    .open(s.sel_open)
                    .value(s.sel_val.as_deref())
                    .on_toggle(|st: &mut FieldState| st.sel_open = !st.sel_open)
                    .on_close(|st: &mut FieldState, _| st.sel_open = false)
                    .on_choose(|st: &mut FieldState, v, _| st.sel_val = Some(v.to_owned()))
                    .build(&ui),
                )
                .child(
                    Transfer::new(
                        "tr-ime",
                        vec![
                            TransferItem::new("1", "苹果"),
                            TransferItem::new("2", "香蕉"),
                        ],
                    )
                    .show_search(true)
                    .build(&s.transfer, &ui),
                );
        }
        AntApp::new(body).build(&ui)
    }

    let app = App::new(AppSpec::new(
        "ime-popup-search-test",
        (680.0, 520.0),
        || FieldState {
            sel_open: true,
            show_popup: true,
            ..FieldState::default()
        },
        view,
    ))
    .on_ime(|st, ime, tx| AntApp::handle_ime(&st.store, ime, tx));
    let mut rt = app.headless_runtime((680.0, 520.0), Env::new(true, 1.0));
    rt.frame(0.0);

    // 1. Focus Select built-in PopupSearchBox -> AppCursor `.ime_cursor()` activates!
    click_key(&mut rt, "sel-ime/search");
    let area = rt.ime_area().expect("PopupSearchBox must draw ime_cursor when focused");
    assert!(area[0] > 0.0 && area[1] > 0.0, "caret must not be stuck at origin: {area:?}");

    // 2. Preedit echoes inline cleanly.
    rt.ime(Ime::Preedit("beij".into(), Some((4, 4)), Vec::new()));
    rt.frame(0.016);
    assert!(
        rt.elements().iter().any(|e| !e.exiting && e.text.as_deref() == Some("beij")),
        "expected live preedit text rendered in PopupSearchBox"
    );

    // 3. Commit Chinese filters Select options immediately.
    rt.ime(Ime::Commit("北京".into()));
    rt.frame(0.016);
    assert!(
        rt.elements().iter().any(|e| !e.exiting && e.text.as_deref() == Some("北京")),
        "expected committed Chinese query visible"
    );

    // 4. UTF-8 Backspace deletes "京" cleanly.
    rt.key(KeyEvent::from(Key::Backspace));
    rt.frame(0.016);
    assert!(
        rt.elements().iter().any(|e| !e.exiting && e.text.as_deref() == Some("北")),
        "expected Backspace to remove full UTF-8 codepoint"
    );

    // 5. Switch to Transfer search box: clears preedit without leaking.
    rt.ime(Ime::Preedit("ping".into(), Some((4, 4)), Vec::new()));
    rt.frame(0.016);
    click_key(&mut rt, "tr-ime/left-search");
    rt.ime(Ime::Commit("苹果".into()));
    rt.frame(0.016);
    assert!(
        rt.elements().iter().any(|e| !e.exiting && e.text.as_deref() == Some("苹果")),
        "expected Transfer search to receive Chinese commit"
    );

    // 6. Unmounting clears AppImeState and stale `.ime_cursor()` disappears.
    rt.state.show_popup = false;
    rt.invalidate();
    rt.frame(0.016);
    rt.frame(0.016);
    assert!(rt.ime_area().is_none(), "unmounted PopupSearchBox must clear ime_area");
}

#[test]
fn textarea_blank_area_and_padding_clicks_activate_ime() {
    fn el_rect<S: 'static>(rt: &Runtime<S>, key: &str) -> [f32; 4] {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("expected element `{key}`"))
            .rect
    }

    fn click_at<S: 'static>(rt: &mut Runtime<S>, x: f32, y: f32) {
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.016);
    }

    fn view(s: &FieldState, cx: &mut Cx<FieldState>) -> El {
        let mut theme = AntTheme::light();
        theme.motion = false;
        configure_cx(cx, &theme);
        let ui = UiCtx::new(
            theme,
            AntLocale::zh_cn(),
            s.store.clone(),
            Rc::new(HeadlessHost::new()),
        )
        .with_text_edit_pool(&s.text_edits, |st: &mut FieldState| &mut st.text_edits);

        let body = col()
            .w(520.0)
            .padding(16.0)
            .gap(12.0)
            .child(
                TextArea::new("ta-rows", &s.seed)
                    .rows(4)
                    .allow_clear(true)
                    .build(&ui),
            )
            .child(
                TextArea::new("ta-max", &s.seed)
                    .rows(4)
                    .placeholder("maxLength is 6")
                    .max_length(6)
                    .show_count(true)
                    .build(&ui),
            )
            .child(
                TextArea::new("ta-auto", &s.seed)
                    .placeholder("Autosize")
                    .auto_size(3, 6)
                    .build(&ui),
            )
            .child(
                TextArea::new("ta-dis", &s.seed)
                    .rows(4)
                    .disabled(true)
                    .build(&ui),
            )
            .child(
                Input::new("inp-pad", &s.seed)
                    .placeholder("Padding click")
                    .build(&ui),
            )
            .child(
                Mentions::new("mt-auto", &s.seed, vec!["张三".into()])
                    .auto_size(3, 6)
                    .build(&ui),
            )
            .child(
                AutoComplete::new("ac-ta", &s.seed, vec!["上海".into()])
                    .textarea(92.0)
                    .build(&ui),
            )
            .child(
                antd_rune::desktop::ChatComposer::new("cc-blank")
                    .min_lines(3)
                    .build(&ui),
            )
            .child(
                antd_rune::desktop::ChatComposer::new("cc-dis")
                    .min_lines(3)
                    .disabled(true)
                    .build(&ui),
            );
        AntApp::new(body).build(&ui)
    }

    let app = App::new(AppSpec::new(
        "textarea-blank-click-test",
        (600.0, 1080.0),
        FieldState::default,
        view,
    ))
    .on_ime(|st, ime, tx| AntApp::handle_ime(&st.store, ime, tx));
    let mut rt = app.headless_runtime((600.0, 1080.0), Env::new(true, 1.0));
    rt.frame(0.0);

    // 1. Fixed rows(4) TextArea: click lower blank region & left padding.
    let r_rows = el_rect(&rt, "ta-rows/box");
    assert!(r_rows[3] >= 80.0, "expected multi-line box height, got {r_rows:?}");
    click_at(&mut rt, r_rows[0] + r_rows[2] * 0.5, r_rows[1] + r_rows[3] - 12.0);
    assert_eq!(rt.presented_focus_key(), Some("ta-rows"));
    assert!(rt.ime_area().is_some(), "lower blank click must activate IME");
    rt.ime(Ime::Commit("中文空白区测试".into()));
    rt.frame(0.016);
    assert_eq!(
        read_uncontrolled_input(&rt.state.store, "", "ta-rows"),
        "中文空白区测试"
    );

    // 2. maxLength(6) + showCount TextArea: click lower blank region & verify UTF-8 6-char clamp.
    let r_max = el_rect(&rt, "ta-max/box");
    click_at(&mut rt, r_max[0] + 6.0, r_max[1] + r_max[3] - 10.0);
    assert_eq!(rt.presented_focus_key(), Some("ta-max"));
    assert!(rt.ime_area().is_some(), "maxLength lower blank click must activate IME");
    rt.ime(Ime::Commit("中文空白区测试".into()));
    rt.frame(0.016);
    assert_eq!(
        read_uncontrolled_input(&rt.state.store, "", "ta-max"),
        "中文空白区测"
    );

    // 3. Autosize(3, 6) TextArea: click lower blank region.
    let r_auto = el_rect(&rt, "ta-auto/box");
    assert!(r_auto[3] >= 60.0, "expected autosize(3,6) height, got {r_auto:?}");
    click_at(&mut rt, r_auto[0] + r_auto[2] * 0.4, r_auto[1] + r_auto[3] - 8.0);
    assert_eq!(rt.presented_focus_key(), Some("ta-auto"));
    assert!(rt.ime_area().is_some(), "autosize lower blank click must activate IME");
    rt.ime(Ime::Commit("自适应".into()));
    rt.frame(0.016);
    assert_eq!(
        read_uncontrolled_input(&rt.state.store, "", "ta-auto"),
        "自适应"
    );

    // 4. Single-line Input left padding click focuses field directly.
    let r_inp = el_rect(&rt, "inp-pad/box");
    click_at(&mut rt, r_inp[0] + 4.0, r_inp[1] + r_inp[3] * 0.5);
    assert_eq!(rt.presented_focus_key(), Some("inp-pad"));
    assert!(rt.ime_area().is_some());

    // 5. Mentions auto_size(3, 6) lower blank click focuses field directly.
    let r_mt = el_rect(&rt, "mt-auto/box");
    click_at(&mut rt, r_mt[0] + r_mt[2] * 0.4, r_mt[1] + r_mt[3] - 8.0);
    assert_eq!(rt.presented_focus_key(), Some("mt-auto"));
    assert!(rt.ime_area().is_some());

    // 6. AutoComplete textarea lower blank click focuses field directly.
    let r_ac = el_rect(&rt, "ac-ta/box");
    click_at(&mut rt, r_ac[0] + r_ac[2] * 0.4, r_ac[1] + r_ac[3] - 10.0);
    assert_eq!(rt.presented_focus_key(), Some("ac-ta"));
    assert!(rt.ime_area().is_some());
    // Dismiss AutoComplete popup before clicking ChatComposer directly below it.
    rt.key(KeyEvent::from(Key::Escape));
    rt.frame(0.016);

    // 7. ChatComposer lower blank input & card padding click focus inner input.
    let r_cc = el_rect(&rt, "cc-blank/card");
    click_at(&mut rt, r_cc[0] + 5.0, r_cc[1] + 5.0);
    assert_eq!(rt.presented_focus_key(), Some("cc-blank/input"));
    assert!(rt.ime_area().is_some());
    let r_cc_in = el_rect(&rt, "cc-blank/input");
    click_at(&mut rt, r_cc_in[0] + 80.0, r_cc_in[1] + r_cc_in[3] - 6.0);
    assert_eq!(rt.presented_focus_key(), Some("cc-blank/input"));
    assert!(rt.ime_area().is_some());
    rt.ime(Ime::Commit("聊天空白区".into()));
    rt.frame(0.016);
    assert_eq!(
        read_uncontrolled_input(&rt.state.store, "", "cc-blank/input"),
        "聊天空白区"
    );

    // 8. Disabled TextArea & ChatComposer stay uneditable when clicked in lower blank area.
    let r_dis = el_rect(&rt, "ta-dis/box");
    click_at(&mut rt, r_dis[0] + r_dis[2] * 0.5, r_dis[1] + r_dis[3] - 10.0);
    assert!(rt.ime_area().is_none(), "disabled TextArea must not activate IME");
    rt.ime(Ime::Commit("禁止写入".into()));
    rt.frame(0.016);
    assert_eq!(read_uncontrolled_input(&rt.state.store, "", "ta-dis"), "");

    let r_cc_dis = el_rect(&rt, "cc-dis/card");
    click_at(&mut rt, r_cc_dis[0] + 5.0, r_cc_dis[1] + 5.0);
    assert!(rt.ime_area().is_none(), "disabled ChatComposer must not activate IME");
}
