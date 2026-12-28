//! Focused documentation pages for [`TerminalPanel`] (`dev-terminal`) and
//! [`DiagnosticsPanel`] (`dev-diagnostics`).

use antd_rune::devtools::{DiagnosticsPanel, TerminalPanel};
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use rune::El;

use super::state::demo_diagnostics;
use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::state::GalleryState;

pub fn render_terminal(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let term = TerminalPanel::new("doc-term-main")
        .title(if is_zh {
            "交互式 ANSI 终端控制台"
        } else {
            "Interactive ANSI Command Console"
        })
        .height(300.0)
        .build(cx);

    let demos = vec![CodeBoxSpec::new(
        "dev-term-demo",
        if is_zh {
            "ANSI 彩色输出 + 历史召回 + 静止 0 FPS 光标"
        } else {
            "ANSI SGR Output, History Recall & 0-FPS Idle Cursor"
        },
        if is_zh {
            "支持内置演示命令（help / status / cargo check / ls / cat Cargo.toml / env / metrics / clear），Up/Down 键召回历史命令且保留未发送草稿，静止光标绝不挂载空转闪烁定时器。"
        } else {
            "Runs built-in commands (help, status, cargo check, ls, cat Cargo.toml, env, metrics, clear) with Up/Down history recall and a static zero-timer cursor idling at strict 0 FPS."
        },
        "TerminalPanel::new(\"term\").height(280.0).build(cx)",
        term,
    )];

    render_doc_page(
        meta,
        s,
        cx,
        false,
        demos,
        vec![
            ApiRow::new("initial_lines", "Pre-seeded ANSI scrollback lines", "Vec<TerminalLine>", "banner"),
            ApiRow::new("prompt", "Command prompt prefix", "String", "\"antd-rune ❯\""),
            ApiRow::new("on_command", "Callback fired after Enter submit", "Fn(&mut S, String, &mut Tx)", "None"),
            ApiRow::new("borderless / flex_height", "DockPanel flush embedding flags", "bool", "false"),
        ],
        vec![TokenRow::new("term_bg", "High-contrast console background", "Color", "#0D1117 / #FAFBFC")],
    )
}

pub fn render_diagnostics(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let diag = DiagnosticsPanel::new("doc-diag-main", demo_diagnostics())
        .title(if is_zh { "工作区问题诊断" } else { "Workspace Problems" })
        .max_height(320.0)
        .on_select::<GalleryState>(|st, item, _| {
            st.devtools.open_file(&item.file, Some(item.line));
        })
        .build(cx);

    let demos = vec![CodeBoxSpec::new(
        "dev-diag-demo",
        if is_zh {
            "分级过滤、文件折叠分组与跳转回调"
        } else {
            "Severity Filtering, File Grouping & Jump Callback"
        },
        if is_zh {
            "Error / Warning / Info 计数与过滤 Pill、关键字即时搜索、按文件折叠并配矢量图标，点击任意诊断行回调跳转至对应文件与行号。"
        } else {
            "Counted Error/Warning/Info filter pills, instant search, collapsible file groups with vector icons, and click-to-jump callbacks carrying file path and line number."
        },
        "DiagnosticsPanel::new(\"diag\", items).on_select(|st, item, _| { .. }).build(cx)",
        diag,
    )];

    render_doc_page(
        meta,
        s,
        cx,
        false,
        demos,
        vec![
            ApiRow::new("DiagnosticSeverity", "Error / Warning / Info", "enum", "—"),
            ApiRow::new("DiagnosticItem", "id, file, line, col, severity, code, message", "struct", "—"),
            ApiRow::new("on_select", "Jump handler for clicked diagnostic", "Fn(&mut S, DiagnosticItem, &mut Tx)", "None"),
        ],
        vec![TokenRow::new("severity.color", "WCAG AA adjusted diagnostic tint", "Color", "theme")],
    )
}
