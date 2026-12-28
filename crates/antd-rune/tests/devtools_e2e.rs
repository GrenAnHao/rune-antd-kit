//! Headless `RuneTestHarness` E2E integration tests for the **Developer & Productivity
//! Workbench Suite** (`antd_rune::devtools`: `DiffViewer`, `LogViewer` 100k, `JsonTree`,
//! `KeyValueEditor`, `KanbanBoard`, `FileTree`, `TerminalPanel`, `DiagnosticsPanel`).

#![forbid(unsafe_code)]

use std::cell::RefCell;
use std::rc::Rc;

use antd_rune::devtools::{
    DiagnosticItem, DiagnosticSeverity, DiagnosticsPanel, DiffHunkAction, DiffViewer, FileTree,
    FileTreeNode, GitFileStatus, JsonTree, KanbanBoard, KanbanCard, KanbanColumn, KanbanPriority,
    KeyValueEditor, KeyValueRow, LogDataSource, LogViewer, TerminalPanel, generate_demo_log_entry,
};
use antd_rune::testing::{MatrixConfig, MatrixLocale, RuneTestHarness, run_matrix_with};
use rune::{Key, col};
use serde_json::{Value, json};

#[test]
fn devtools_8way_matrix_zero_dup_keys_and_zero_fps_idle() {
    let report = run_matrix_with(
        MatrixConfig {
            viewport: (1080.0, 1280.0),
            ..MatrixConfig::default()
        },
        |_| (),
        |_, cx| {
            col()
                .w_full()
                .padding(12.0)
                .gap(10.0)
                .child(
                    DiffViewer::new("e2e-df", "fn a() {}\n", "fn a() { let x = 1; }\n")
                        .title("diff.rs")
                        .language("rust")
                        .context_lines(1)
                        .build(cx),
                )
                .child(
                    LogViewer::new(
                        "e2e-lv",
                        LogDataSource::Indexed {
                            len: 100_000,
                            version: 1,
                            get: Rc::new(generate_demo_log_entry),
                        },
                    )
                    .height(160.0)
                    .build(cx),
                )
                .child(JsonTree::new("e2e-jt", json!({"svc": "rune", "ok": true, "n": 42})).build(cx))
                .child(KeyValueEditor::new("e2e-kv", vec![KeyValueRow::new("1", "PORT", "8080")]).build(cx))
                .child(
                    KanbanBoard::new(
                        "e2e-kb",
                        vec![
                            KanbanColumn::new(
                                "c1",
                                "Todo",
                                vec![KanbanCard::new("k1", "Task 1").priority(KanbanPriority::High)],
                            ),
                            KanbanColumn::new("c2", "Done", vec![]).wip_limit(2),
                        ],
                    )
                    .build(cx),
                )
                .child(
                    FileTree::new(
                        "e2e-ft",
                        vec![FileTreeNode::dir(
                            "src",
                            "src",
                            vec![FileTreeNode::file("src/main.rs", "main.rs").git(GitFileStatus::Modified)],
                        )],
                    )
                    .build(cx),
                )
                .child(TerminalPanel::new("e2e-term").height(140.0).build(cx))
                .child(
                    DiagnosticsPanel::new(
                        "e2e-diag",
                        vec![DiagnosticItem::new(
                            "d1",
                            "src/main.rs",
                            12,
                            4,
                            DiagnosticSeverity::Error,
                            "E0308",
                            "mismatched types",
                        )],
                    )
                    .build(cx),
                )
        },
        |h, variant| {
            let zh = variant.locale == MatrixLocale::ZhCn;
            assert_eq!(antd_rune::locale::is_zh_cn_tag(h.locale().lang_tag()), zh);
            h.assert_no_duplicate_keys();
            h.assert_no_sticky_mouse_focus();
            assert!(
                h.next_wake().is_none(),
                "devtools widgets must idle at strict 0 FPS in {}",
                variant.id()
            );
        },
    );
    assert_eq!(report.variants.len(), 8);
}

#[test]
fn diff_viewer_stage_revert_wrap_and_ignore_ws() {
    let actions: Rc<RefCell<Vec<(usize, DiffHunkAction)>>> = Rc::new(RefCell::new(Vec::new()));
    let actions_c = Rc::clone(&actions);
    let mut h = RuneTestHarness::new(
        actions_c,
        |_, cx| {
            col().w(820.0).padding(8.0).child(
                DiffViewer::new(
                    "df",
                    "fn demo() {\n    let x = 1;\n    let y = 2;\n}\n",
                    "fn demo() {\n    let x  =  1;\n    let y = 3;\n}\n",
                )
                .language("rust")
                .context_lines(1)
                .on_hunk_action::<Rc<RefCell<Vec<(usize, DiffHunkAction)>>>>(|log, hid, act, _| {
                    log.borrow_mut().push((hid, act));
                })
                .build(cx),
            )
        },
        (860.0, 560.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    // Toggle Word Wrap and Ignore WS
    h.click_key("df/wrap-btn");
    h.click_key("df/ignore-ws-btn");
    h.pump_rendered_frames(2, 1.0 / 60.0);

    // Stage and Revert hunk 0
    h.click_key("df/stage-hunk-0");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(h.find("df/staged-count").is_some(), "staging hunk must show staged count badge");
    h.click_key("df/revert-hunk-0");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert_eq!(
        actions.borrow().as_slice(),
        &[(0, DiffHunkAction::Stage), (0, DiffHunkAction::Revert)]
    );

    // Switch Split -> Unified
    h.click_key("df/mode-Unified");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    h.assert_no_duplicate_keys();
    assert!(h.next_wake().is_none());
}

#[test]
fn log_viewer_100k_regex_case_drawer_burst_and_clear() {
    let mut h = RuneTestHarness::new(
        (),
        |_, cx| {
            col().w(860.0).padding(8.0).child(
                LogViewer::new(
                    "lv",
                    LogDataSource::Indexed {
                        len: 100_000,
                        version: 1,
                        get: Rc::new(generate_demo_log_entry),
                    },
                )
                .height(340.0)
                .build(cx),
            )
        },
        (900.0, 560.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    let mounted_rows = h
        .elements()
        .iter()
        .filter(|e| !e.exiting && e.key.as_deref().is_some_and(|k| k.starts_with("lv/r-")))
        .count();
    assert!(
        mounted_rows > 0 && mounted_rows < 60,
        "100k LogViewer must virtualize strictly O(visible), got {mounted_rows} mounted rows"
    );

    // Click row 0 -> expandable JSON payload / stacktrace detail drawer opens
    h.click_key("lv/r-0");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.find("lv/detail-0").is_some(), "clicking log row must open detail drawer");

    // Copy Filtered writes via DesktopHost clipboard
    h.click_key("lv/copy-filtered-btn");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(h.host().clipboard_text().is_some(), "Copy Filtered must write to host clipboard");

    // Invalid regex displays inline error pill without panicking
    h.click_key("lv/regex-btn");
    h.click_key("lv/search");
    h.type_text("[unclosed");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.find("lv/regex-error").is_some(), "invalid regex must surface error badge");
    h.click_key("lv/search-clear");
    h.click_key("lv/regex-btn");
    h.click_key("lv/case-btn");
    h.pump_rendered_frames(1, 1.0 / 60.0);

    // Filter down to ERROR only
    h.click_key("lv/lvl-INFO");
    h.click_key("lv/lvl-DEBUG");
    h.click_key("lv/lvl-TRACE");
    h.click_key("lv/lvl-WARN");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let texts: Vec<String> = h
        .elements()
        .into_iter()
        .filter(|e| !e.exiting)
        .filter_map(|e| e.text)
        .collect();
    assert!(
        texts.iter().any(|t| t.contains("3,449 / 100,000")),
        "expected comma-formatted ERROR count '3,449 / 100,000' in {texts:?}"
    );

    // Burst Start -> wakes scheduled; Pause -> immediately returns to 0 FPS idle
    h.click_key("lv/burst-btn");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(h.next_wake().is_some(), "live burst mode must schedule a wake");
    h.click_key("lv/burst-btn");
    h.pump_until_idle(1.0 / 60.0, 20);
    assert!(h.next_wake().is_none(), "paused LogViewer must return strictly to 0 FPS idle");

    // Clear empties active rows
    h.click_key("lv/clear-btn");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let cleared_rows = h
        .elements()
        .iter()
        .filter(|e| !e.exiting && e.key.as_deref().is_some_and(|k| k.starts_with("lv/r-")))
        .count();
    assert_eq!(cleared_rows, 0, "Clear must empty displayed log rows");
}

#[test]
fn json_tree_inline_edit_depth_search_and_raw_toggle() {
    let edited: Rc<RefCell<Option<Value>>> = Rc::new(RefCell::new(None));
    let mut h = RuneTestHarness::new(
        Rc::clone(&edited),
        |_, cx| {
            col().w(820.0).padding(8.0).child(
                JsonTree::from_json_str("jt", r#"{"app":{"name":"rune","ver":1},"gpu":{"fps":0}}"#)
                    .unwrap()
                    .default_expand_depth(1)
                    .on_change::<Rc<RefCell<Option<Value>>>>(|slot, next, _| {
                        *slot.borrow_mut() = Some(next);
                    })
                    .build(cx),
            )
        },
        (860.0, 560.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    // Depth D2 / All / Copy Path
    h.click_key("jt/expand-all");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.click_key("jt/node-$.app.name");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.click_key("jt/copy-path");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert_eq!(h.host().clipboard_text().as_deref(), Some("$.app.name"));

    // Inline edit Escape rollback
    h.click_key("jt/val-$.app.ver");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.type_text("99");
    h.press_key(Key::Escape);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(edited.borrow().is_none(), "Escape must roll back inline JSON edit");

    // Inline edit Enter commit
    h.click_key("jt/val-$.app.ver");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.press_key(Key::Backspace);
    h.type_text("7");
    h.press_key(Key::Enter);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(
        edited.borrow().as_ref().and_then(|v| v["app"]["ver"].as_i64()),
        Some(7),
        "Enter must commit edited JSON primitive"
    );

    // Search + Raw JSON toggle
    h.click_key("jt/search");
    h.type_text("fps");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(h.find("jt/next-match").is_some());
    h.click_key("jt/next-match");
    h.click_key("jt/view-raw");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    h.assert_no_duplicate_keys();
    assert!(h.next_wake().is_none());
}

#[test]
fn kv_editor_bulk_sync_reorder_presets_and_curl_export() {
    let mut h = RuneTestHarness::new(
        (),
        |_, cx| {
            col().w(820.0).padding(8.0).child(
                KeyValueEditor::new(
                    "kv",
                    vec![
                        KeyValueRow::new("r1", "DUP", "1"),
                        KeyValueRow::new("r2", "DUP", "2"),
                        KeyValueRow::new("r3", "SECRET", "top-secret").secret(true),
                    ],
                )
                .build(cx),
            )
        },
        (860.0, 680.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    assert!(h.find("kv/dup-warning").is_some());
    assert!(h.find("kv/vm-r3").is_some(), "secret should start masked");
    h.click_key("kv/sec-r3");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(h.find("kv/v-r3").is_some(), "secret should unmask into editable input");

    // Reorder row r2 up
    h.click_key("kv/up-r2");
    h.pump_rendered_frames(1, 1.0 / 60.0);

    // Preset loading: Rust Prod clears duplicate warning
    h.click_key("kv/preset-rust-prod");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(h.find("kv/dup-warning").is_none(), "Rust Prod preset has unique keys");

    // Table -> Bulk .env -> add line -> Table sync
    h.click_key("kv/mode-bulk");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.click_key("kv/bulk-input");
    h.press_key(Key::End);
    h.press_key(Key::Enter);
    h.type_text("SYNC_FLAG=enabled");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.click_key("kv/mode-table");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let any_sync = h.elements().into_iter().any(|e| {
        !e.exiting && e.text.as_deref().is_some_and(|t| t.contains("SYNC_FLAG"))
    });
    assert!(any_sync, "Bulk .env edit must sync back into Table mode");

    // Export preview cURL + copy
    h.click_key("kv/preview-toggle");
    h.click_key("kv/fmt-curl");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(h.find("kv/preview").is_some());
    h.click_key("kv/copy-export");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(
        h.host().clipboard_text().as_deref().is_some_and(|s| s.contains("curl -X POST")),
        "Copy export must copy formatted cURL command"
    );
    h.assert_no_duplicate_keys();
    assert!(h.next_wake().is_none());
}

#[test]
fn kanban_pointer_dnd_escape_rollback_drawer_filter_and_add_column() {
    let mut h = RuneTestHarness::new(
        (),
        |_, cx| {
            col().w(840.0).padding(8.0).child(
                KanbanBoard::new(
                    "kb",
                    vec![
                        KanbanColumn::new(
                            "todo",
                            "Todo",
                            vec![KanbanCard::new("c1", "Ship S11").priority(KanbanPriority::High).assignee("AL")],
                        ),
                        KanbanColumn::new(
                            "doing",
                            "Doing",
                            vec![
                                KanbanCard::new("c2", "Test").priority(KanbanPriority::Urgent).assignee("CX"),
                                KanbanCard::new("c3", "Snap").priority(KanbanPriority::Low).assignee("BY"),
                            ],
                        )
                        .wip_limit(2),
                    ],
                )
                .build(cx),
            )
        },
        (960.0, 620.0),
    );
    h.pump_rendered_frames(3, 1.0 / 60.0);

    // Drag c1 right toward Doing and cancel with Escape -> stays in Todo (2 cards in Doing)
    h.drag_and_cancel_with_escape("kb/card-c1", (320.0, 0.0), 6);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let has_3_2 = h.elements().into_iter().any(|e| !e.exiting && e.text.as_deref() == Some("3/2"));
    assert!(!has_3_2, "Escape-cancelled Kanban drag must leave card in Todo");

    // Real pointer drag c1 from Todo into Doing -> displays drop-placeholder mid-drag, lands in Doing (3/2)
    let (sx, sy) = h.find("kb/card-c1").expect("card c1 rect");
    h.runtime_mut().pointer_down(sx, sy);
    h.runtime_mut().pointer_move(sx + 320.0, sy);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(
        h.find("kb/drop-placeholder-doing").is_some(),
        "dragging over Doing must render glowing drop placeholder"
    );
    h.runtime_mut().pointer_up(sx + 320.0, sy);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let landed = h.elements().into_iter().any(|e| !e.exiting && e.text.as_deref() == Some("3/2"));
    assert!(landed, "pointer drop into Doing (wip=2) must show 3/2");

    // Click card -> opens inline drawer; edit title and Save; then Close
    h.click_key("kb/open-card-c1");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.find("kb/card-drawer").is_some());
    h.click_key("kb/drawer-title");
    h.type_text("!");
    h.click_key("kb/drawer-save");
    h.click_key("kb/drawer-close");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(h.find("kb/card-drawer").is_none());

    // Priority filter & Add Column & Collapse Column
    h.click_key("kb/filter-prio-urgent");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(h.find("kb/card-c2").is_some());
    assert!(h.find("kb/card-c3").is_none());
    h.click_key("kb/filter-prio-all");

    h.click_key("kb/add-col-open");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.type_text("Review");
    h.click_key("kb/add-col-ok");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(
        h.elements().into_iter().any(|e| !e.exiting && e.text.as_deref() == Some("Review")),
        "Add Column must append Review lane"
    );
    h.click_key("kb/collapse-col-todo");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    h.assert_no_duplicate_keys();
    assert!(h.next_wake().is_none());
}

#[test]
fn file_tree_crud_keyboard_nav_and_vector_icons() {
    let mut h = RuneTestHarness::new(
        (),
        |_, cx| {
            col().w(340.0).padding(8.0).child(
                FileTree::new(
                    "ft",
                    vec![FileTreeNode::dir(
                        "src",
                        "src",
                        vec![FileTreeNode::file("src/a.rs", "a.rs").git(GitFileStatus::Added)],
                    )],
                )
                .title("Workspace")
                .build(cx),
            )
        },
        (420.0, 420.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    // Ensure plain letter badges (RS/TM/MD) are gone
    let bad_badge = h.elements().into_iter().any(|e| {
        !e.exiting && matches!(e.text.as_deref(), Some("RS" | "TM" | "MD"))
    });
    assert!(!bad_badge, "FileTree must use vector icons instead of plain RS/TM/MD text boxes");

    // Select a.rs, create new file, rename via F2, delete
    h.click_key("ft/item-src/a.rs");
    h.click_key("ft/new-file");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.type_text("util.rs");
    h.press_key(Key::Enter);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.find("ft/item-src/util.rs").is_some(), "New File must create src/util.rs");

    h.click_key("ft/rename-btn");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.press_key(Key::Enter);
    h.pump_rendered_frames(1, 1.0 / 60.0);

    h.click_key("ft/delete-btn");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.find("ft/item-src/util.rs").is_none(), "Delete must remove selected file");

    // Keyboard nav on folder: clicking expanded `src` collapses & focuses it, Right expands, Left collapses
    h.click_key("ft/item-src");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(h.find("ft/item-src/a.rs").is_none(), "clicking expanded folder must collapse it");
    h.press_key(Key::Right);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(h.find("ft/item-src/a.rs").is_some(), "Right must expand folder");
    h.press_key(Key::Left);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(h.find("ft/item-src/a.rs").is_none(), "Left must collapse folder");
    h.press_key(Key::Right);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(h.find("ft/item-src/a.rs").is_some(), "Right must re-expand folder");
    h.press_key(Key::Down);
    h.press_key(Key::Function(2));
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(h.find("ft/inline-input").is_some(), "F2 must open inline rename input");
    h.press_key(Key::Escape);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(h.next_wake().is_none());
}

#[test]
fn terminal_commands_history_and_zero_fps_idle() {
    let mut h = RuneTestHarness::new(
        (),
        |_, cx| col().w(720.0).padding(8.0).child(TerminalPanel::new("tm").height(240.0).build(cx)),
        (780.0, 400.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.next_wake().is_none(), "TerminalPanel must idle at 0 FPS (no blink timer)");

    h.click_key("tm/input");
    h.type_text("metrics");
    h.press_key(Key::Enter);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(
        h.elements().into_iter().any(|e| !e.exiting && e.text.as_deref().is_some_and(|t| t.contains("LogLevelIndex"))),
        "metrics command must print telemetry output"
    );

    // History recall with Up -> execute again
    h.press_key(Key::Up);
    h.press_key(Key::Enter);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(h.next_wake().is_none());

    h.click_key("tm/clear");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(h.find("tm/line-0").is_none(), "Clear must remove scrollback lines");
}

#[test]
fn diagnostics_panel_filter_collapse_and_jump_callback() {
    let jumped: Rc<RefCell<Option<(String, usize)>>> = Rc::new(RefCell::new(None));
    let mut h = RuneTestHarness::new(
        Rc::clone(&jumped),
        |_, cx| {
            col().w(720.0).padding(8.0).child(
                DiagnosticsPanel::new(
                    "dg",
                    vec![
                        DiagnosticItem::new("d1", "src/lib.rs", 10, 2, DiagnosticSeverity::Error, "E0308", "type error"),
                        DiagnosticItem::new("d2", "src/main.rs", 4, 1, DiagnosticSeverity::Warning, "dead_code", "unused fn"),
                    ],
                )
                .on_select::<Rc<RefCell<Option<(String, usize)>>>>(|slot, item, _| {
                    *slot.borrow_mut() = Some((item.file, item.line));
                })
                .build(cx),
            )
        },
        (780.0, 400.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    h.click_key("dg/sev-error");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(h.find("dg/item-d1").is_some());
    assert!(h.find("dg/item-d2").is_none());

    h.click_key("dg/item-d1");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert_eq!(jumped.borrow().clone(), Some(("src/lib.rs".into(), 10)));

    h.click_key("dg/group-src/lib.rs");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(h.find("dg/item-d1").is_none(), "clicking file header must collapse group");
    assert!(h.next_wake().is_none());
}
