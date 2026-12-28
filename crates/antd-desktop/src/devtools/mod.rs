//! Developer & Productivity Workbench Component Suite (`antd_desktop::devtools`).
//!
//! Pure-Rust, zero-`thread_local!`, strict `0-FPS` idle widgets built exclusively on
//! `antd-tokens`, `antd-primitives`, and `crate::inline_controls`:
//!
//! 1. [`DiffViewer`] — Split/Unified diff with syntax highlighting, hatched spacers & hunk staging
//! 2. [`LogViewer`] — `O(visible)` 100k-row virtual log viewer with regex, JSON drawer & burst toggle
//! 3. [`JsonTree`] / [`ObjectInspector`] — collapsible JSON inspector with inline edit & Raw view
//! 4. [`KeyValueEditor`] — `.env`/header editor with Table/Bulk sync, presets & cURL/JSON export
//! 5. [`KanbanBoard`] — pointer DnD task board with drop placeholder, drawer editor & filters
//! 6. [`FileTree`] — IDE explorer with vector file icons, indent guides & inline CRUD
//! 7. [`TerminalPanel`] / [`CommandConsole`] — ANSI console with history & static 0-FPS cursor
//! 8. [`DiagnosticsPanel`] / [`ProblemsList`] — file-grouped diagnostics with click-to-jump

pub mod diagnostics;
pub mod diff_viewer;
pub mod file_icons;
pub mod file_tree;
pub mod json_tree;
pub mod kanban;
pub mod kv_editor;
pub mod log_viewer;
pub mod syntax;
pub mod terminal;

use antd_tokens::alpha_over;
use antd_tokens::theme::AntTheme;
use antd_tokens::types::{contrast_ratio, hex, mix};
use rune::Color;

pub use diagnostics::{
    DiagnosticItem, DiagnosticSeverity, DiagnosticsPanel, DiagnosticsPart, ProblemsList,
};
pub use diff_viewer::{
    DiffHunk, DiffHunkAction, DiffHunkActionFn, DiffLine, DiffLineKind, DiffViewMode, DiffViewer,
    DiffViewerPart, compute_diff_hunks, compute_diff_hunks_with_options,
    compute_inline_diff_multi_spans, compute_inline_diff_spans,
};
pub use file_icons::{
    FILE_ICON_CSS, FILE_ICON_ENV, FILE_ICON_JS, FILE_ICON_JSON, FILE_ICON_KANBAN, FILE_ICON_RUST,
    FILE_ICON_TOML, FILE_ICON_TS, FILE_ICON_WGSL, FILE_ICON_YAML, detect_language_from_name,
    file_type_icon, folder_icon,
};
pub use file_tree::{FileTree, FileTreeNode, FileTreePart, GitFileStatus};
pub use json_tree::{JsonTree, JsonTreePart, ObjectInspector};
pub use kanban::{KanbanBoard, KanbanBoardPart, KanbanCard, KanbanColumn, KanbanPriority};
pub use kv_editor::{
    KeyValueEditor, KeyValueEditorPart, KeyValueExportFormat, KeyValueRow, parse_dotenv_to_rows,
    preset_llm_api, preset_rust_prod, preset_scada_edge, serialize_rows_to_dotenv,
};
pub use log_viewer::{
    AnsiSpan, LogDataSource, LogEntry, LogLevel, LogViewer, LogViewerPart, find_match_ranges,
    generate_demo_log_entry, parse_ansi_sgr,
};
pub use syntax::highlight_code_line;
pub use terminal::{
    CommandConsole, TerminalLine, TerminalPanel, TerminalPart, eval_builtin_command,
};

pub(crate) fn dev_surface(theme: &AntTheme) -> Color {
    let base = if theme.dark {
        theme.color_bg_elevated
    } else {
        theme.color_bg_container
    };
    if base.a >= 0.999 {
        base
    } else {
        Color {
            a: 1.0,
            ..alpha_over(
                base,
                if theme.dark {
                    hex(0x141414)
                } else {
                    Color::WHITE
                },
            )
        }
    }
}

pub(crate) fn dev_recessed(theme: &AntTheme) -> Color {
    let base = dev_surface(theme);
    Color {
        a: 1.0,
        ..alpha_over(theme.color_fill_tertiary, base)
    }
}

pub(crate) fn dev_code_bg(theme: &AntTheme) -> Color {
    if theme.dark {
        hex(0x141920)
    } else {
        hex(0xFAFBFC)
    }
}

pub(crate) fn ansi_color(code: u8, dark: bool) -> Color {
    match (code, dark) {
        (30, true) => hex(0x8B949E),
        (30, false) => hex(0x24292F),
        (31, true) => hex(0xFF7B72),
        (31, false) => hex(0xCF222E),
        (32, true) => hex(0x56D364),
        (32, false) => hex(0x1A7F37),
        (33, true) => hex(0xE3B341),
        (33, false) => hex(0x9A6700),
        (34, true) => hex(0x79C0FF),
        (34, false) => hex(0x0969DA),
        (35, true) => hex(0xD2A8FF),
        (35, false) => hex(0x8250DF),
        (36, true) => hex(0x56D4DD),
        (36, false) => hex(0x0E7490),
        (37, true) => hex(0xE6EDF3),
        (37, false) => hex(0x1F2328),
        (90, true) => hex(0x9EA7B3),
        (90, false) => hex(0x57606A),
        (91, true) => hex(0xFFA198),
        (91, false) => hex(0xA40E26),
        (92, true) => hex(0x7EE787),
        (92, false) => hex(0x116329),
        (93, true) => hex(0xF2CC60),
        (93, false) => hex(0x7D4E00),
        (94, true) => hex(0xA5D6FF),
        (94, false) => hex(0x0550AE),
        (95, true) => hex(0xE2C5FF),
        (95, false) => hex(0x6639BA),
        (96, true) => hex(0x76E3EA),
        (96, false) => hex(0x1B7C83),
        (_, true) => hex(0xF0F6FC),
        (_, false) => hex(0x1F2328),
    }
}

pub(crate) fn ensure_dev_aa(fg: Color, bg: Color, dark: bool) -> Color {
    if contrast_ratio(fg, bg) >= 4.5 {
        return fg;
    }
    let target = if dark { Color::WHITE } else { hex(0x141414) };
    for step in 1..=16 {
        let cand = mix(target, fg, step as f32 * 0.06);
        if contrast_ratio(cand, bg) >= 4.6 {
            return cand;
        }
    }
    target
}

pub(crate) fn text_edit_step(draft: &mut rune::TextEdit, ev: &rune::KeyEvent) -> bool {
    let prev = draft.text.clone();
    let out = draft.key(ev, None);
    draft.text != prev
        || out.copy.is_some()
        || matches!(
            ev.key,
            rune::Key::Left | rune::Key::Right | rune::Key::Home | rune::Key::End
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diff_and_ansi_helpers_work() {
        let old = "a\nb\nc\nd\ne\nf\ng\nh\n";
        let new = "a\nb\nc\nD!\ne\nf\ng\nh\n";
        let hunks = compute_diff_hunks(old, new, 1);
        assert_eq!(hunks.len(), 1);
        assert!(hunks[0].lines.iter().any(|l| l.kind == DiffLineKind::Removed));
        assert!(hunks[0].lines.iter().any(|l| l.kind == DiffLineKind::Added));

        let spans = parse_ansi_sgr("\x1b[32mOK\x1b[0m \x1b[1;31mFAIL\x1b[0m");
        assert!(spans.len() >= 3);
        assert_eq!(spans[0].text, "OK");
        assert!(spans[0].fg.is_some());
        assert_eq!(spans[2].text, "FAIL");
        assert!(spans[2].bold);
    }

    #[test]
    fn demo_log_generator_is_deterministic_at_100k() {
        let e0 = generate_demo_log_entry(0);
        let e99 = generate_demo_log_entry(99_999);
        assert_eq!(e0.id, 0);
        assert_eq!(e99.id, 99_999);
        assert!(!e99.message.is_empty());
    }
}
