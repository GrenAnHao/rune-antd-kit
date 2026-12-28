//! Flagship 5-zone native IDE **Dev Workbench** (`dev-workbench`) built on
//! [`SplitWorkspace::controlled`] with Activity Bar, resizable Sidebar, multi-tab Editor Group
//! with colored vector file icons & Breadcrumb navigation, collapsible Bottom Panel (`Terminal` /
//! `Logs 100k` / `Problems` / `Output`), and clickable Status Bar — strict `0-FPS` idle.

use antd_rune::icons::{self, AntIcon};
use antd_rune::desktop::{DockTab, SplitWorkspace, WorkspaceNode};
use antd_rune::devtools::{
    DiagnosticSeverity, DiagnosticsPanel, DiffViewMode, DiffViewer, FILE_ICON_KANBAN, FileTree,
    JsonTree, KanbanBoard, KeyValueEditor, LogViewer, TerminalPanel, file_type_icon,
    highlight_code_line,
};
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use antd_rune::types::{contrast_ratio, hex, mix};
use antd_rune::alpha_over;
use rune::{
    Color, Cursor, El, InputPressHandler, KeyHandler, ScrollSpec, TextStyle, TxHandler, col, el,
    row, text, text_input,
};

use super::state::{
    ActivitySection, WorkspaceFile, WorkspaceFileKind, demo_log_source_100k,
};
use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page_with_toc};
use crate::state::GalleryState;

fn ensure_wb_aa(fg: Color, bg: Color, dark: bool) -> Color {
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

fn surface_bg(theme: &AntTheme) -> Color {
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

fn render_sidebar_body(s: &GalleryState, cx: &UiCtx, is_zh: bool) -> El {
    let theme = cx.theme();
    let bg = surface_bg(theme);
    let rec = Color {
        a: 1.0,
        ..alpha_over(theme.color_fill_tertiary, bg)
    };
    let wb = &s.devtools;

    match wb.activity {
        ActivitySection::Explorer => el()
            .key("wb-sb-explorer")
            .w_full()
            .h_full()
            .min_h(0.0)
            .child(
                FileTree::new("wb-tree", wb.file_tree.clone())
                    .title(if is_zh { "资源管理器" } else { "Explorer" })
                    .selected_id(wb.selected_file.clone())
                    .default_expanded([
                        "crates",
                        "crates/antd-desktop/src",
                        "crates/antd-desktop/src/devtools",
                        "crates/antd-desktop/src/node_graph",
                    ])
                    .borderless(true)
                    .flex_height(true)
                    .on_select::<GalleryState>(|st, path, _| {
                        st.devtools.open_file(&path, None);
                    })
                    .build(cx),
            ),
        ActivitySection::Search => {
            let q = wb.global_search.text.trim().to_ascii_lowercase();
            let mut hits: Vec<(String, String, Option<usize>, String)> = Vec::new();
            for f in &wb.files {
                let name_hit = q.is_empty() || f.path.to_ascii_lowercase().contains(&q);
                if name_hit && f.new_content.is_empty() {
                    hits.push((
                        f.path.clone(),
                        f.name.clone(),
                        None,
                        if is_zh { "文件匹配" } else { "File match" }.into(),
                    ));
                    continue;
                }
                for (li, line) in f.new_content.lines().enumerate() {
                    if !q.is_empty() && line.to_ascii_lowercase().contains(&q) {
                        hits.push((
                            f.path.clone(),
                            f.name.clone(),
                            Some(li + 1),
                            line.trim().to_owned(),
                        ));
                        if hits.len() >= 24 {
                            break;
                        }
                    }
                }
                if q.is_empty() && !f.new_content.is_empty() {
                    let preview = f.new_content.lines().next().unwrap_or("").trim().to_owned();
                    hits.push((f.path.clone(), f.name.clone(), Some(1), preview));
                }
            }

            let input_el = el()
                .w_full()
                .h(26.0)
                .px(8.0)
                .radius(theme.border_radius_sm)
                .fill(rec)
                .border(1.0, theme.color_border_secondary)
                .center_y()
                .child(
                    text_input(&wb.global_search, theme.font_sm())
                        .key("wb-global-search")
                        .label(if is_zh { "全局搜索" } else { "Global Search" })
                        .single_line()
                        .w_full()
                        .color(ensure_wb_aa(theme.color_text, rec, theme.dark))
                        .caret(theme.color_text, theme.primary.base.alpha(0.24))
                        .placeholder(
                            if is_zh {
                                "搜索文件或代码..."
                            } else {
                                "Search files or code..."
                            },
                            theme.color_text_placeholder,
                        )
                        .focusable(true)
                        .on_input_press_handler(InputPressHandler::any(|_, tx| {
                            tx.focus("wb-global-search", false);
                            true
                        }))
                        .on_input_key_handler(KeyHandler::from_erased(|sa, ev, tx| {
                            let st = sa.downcast::<GalleryState>();
                            let prev = st.devtools.global_search.text.clone();
                            let out = st.devtools.global_search.key(ev, None);
                            let changed = st.devtools.global_search.text != prev
                                || out.copy.is_some()
                                || matches!(ev.key, rune::Key::Left | rune::Key::Right);
                            if changed {
                                tx.instant();
                            }
                            changed
                        })),
                );

            let mut list = col().w_full().min_w(0.0).gap(3.0);
            for (idx, (path, name, ln, snippet)) in hits.into_iter().enumerate() {
                let (vicon, vtint) = file_type_icon(&name, theme.dark);
                let p_click = path.clone();
                list = list.child(
                    col()
                        .key(format!("wb-search-hit-{idx}"))
                        .role("button")
                        .label(format!("{name}: {snippet}"))
                        .w_full()
                        .px(8.0)
                        .py(5.0)
                        .gap(2.0)
                        .radius(theme.border_radius_xs)
                        .fill(bg)
                        .cursor(Cursor::Pointer)
                        .focusable(true)
                        .keyboard_focus_only()
                        .press_on_return()
                        .on_press(TxHandler::from_erased(move |sa, _| {
                            sa.downcast::<GalleryState>().devtools.open_file(&p_click, ln);
                        }))
                        .child(
                            row()
                                .gap(5.0)
                                .center_y()
                                .child(AntIcon::new(vicon).size(12.5).color(vtint).build(cx))
                                .child(
                                    text(name)
                                        .font(TextStyle::new(11.0, 600.0).lh(14.0))
                                        .color(ensure_wb_aa(theme.color_text, bg, theme.dark))
                                        .truncate()
                                        .grow(1.0)
                                        .min_w(0.0),
                                )
                                .child(
                                    text(ln.map(|n| format!("L{n}")).unwrap_or_default())
                                        .font(theme.font_tabular(9.5).lh(12.0))
                                        .color(ensure_wb_aa(theme.color_text_tertiary, bg, theme.dark)),
                                ),
                        )
                        .child(
                            text(snippet)
                                .font(TextStyle::new(10.0, 400.0).mono().lh(13.0))
                                .color(ensure_wb_aa(theme.color_text_secondary, bg, theme.dark))
                                .truncate(),
                        ),
                );
            }

            col()
                .key("wb-sb-search")
                .w_full()
                .h_full()
                .min_h(0.0)
                .fill(bg)
                .padding(8.0)
                .gap(8.0)
                .child(
                    text(if is_zh { "全局搜索" } else { "Global Search" })
                        .font(TextStyle::new(11.5, 600.0).lh(15.0))
                        .color(ensure_wb_aa(theme.color_text, bg, theme.dark)),
                )
                .child(input_el)
                .child(
                    col()
                        .w_full()
                        .grow(1.0)
                        .min_h(0.0)
                        .scroll(ScrollSpec { stick_bottom: false })
                        .child(list),
                )
        }
        ActivitySection::Git => {
            let changed: Vec<&WorkspaceFile> =
                wb.files.iter().filter(|f| f.git_status.is_some()).collect();
            let mut list = col().w_full().min_w(0.0).gap(3.0);
            for f in &changed {
                let gs = f.git_status.unwrap();
                let (vicon, vtint) = file_type_icon(&f.name, theme.dark);
                let active = wb.selected_file == f.path;
                let row_bg = if active {
                    alpha_over(theme.primary.base.alpha(if theme.dark { 0.2 } else { 0.12 }), bg)
                } else {
                    bg
                };
                let p_click = f.path.clone();
                list = list.child(
                    row()
                        .key(format!("wb-git-{}", f.path))
                        .role("button")
                        .label(format!("{} {}", f.name, gs.badge()))
                        .w_full()
                        .h(26.0)
                        .px(8.0)
                        .gap(6.0)
                        .center_y()
                        .radius(theme.border_radius_xs)
                        .fill(row_bg)
                        .cursor(Cursor::Pointer)
                        .focusable(true)
                        .keyboard_focus_only()
                        .press_on_return()
                        .on_press(TxHandler::from_erased(move |sa, _| {
                            sa.downcast::<GalleryState>().devtools.open_file(&p_click, None);
                        }))
                        .child(AntIcon::new(vicon).size(13.0).color(vtint).build(cx))
                        .child(
                            text(f.name.clone())
                                .font(TextStyle::new(11.5, 400.0).lh(15.0))
                                .color(ensure_wb_aa(theme.color_text, row_bg, theme.dark))
                                .truncate()
                                .grow(1.0)
                                .min_w(0.0),
                        )
                        .child(
                            text(gs.badge())
                                .font(TextStyle::new(10.0, 700.0).mono().lh(12.0))
                                .color(ensure_wb_aa(gs.color(theme.dark), row_bg, theme.dark)),
                        ),
                );
            }
            col()
                .key("wb-sb-git")
                .w_full()
                .h_full()
                .min_h(0.0)
                .fill(bg)
                .padding(8.0)
                .gap(8.0)
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .center_y()
                        .child(
                            text(if is_zh { "源代码管理" } else { "Source Control" })
                                .font(TextStyle::new(11.5, 600.0).lh(15.0))
                                .color(ensure_wb_aa(theme.color_text, bg, theme.dark)),
                        )
                        .child(
                            text(format!("{}", changed.len()))
                                .font(theme.font_tabular(10.5).lh(14.0))
                                .color(ensure_wb_aa(theme.color_text_secondary, bg, theme.dark)),
                        ),
                )
                .child(
                    col()
                        .w_full()
                        .grow(1.0)
                        .min_h(0.0)
                        .scroll(ScrollSpec { stick_bottom: false })
                        .child(list),
                )
        }
        ActivitySection::Env => col()
            .key("wb-sb-env")
            .w_full()
            .h_full()
            .fill(bg)
            .padding(10.0)
            .gap(8.0)
            .child(
                text(if is_zh { "API / 环境变量" } else { "Env & API Profiles" })
                    .font(TextStyle::new(11.5, 600.0).lh(15.0))
                    .color(ensure_wb_aa(theme.color_text, bg, theme.dark)),
            )
            .child(
                text(if is_zh {
                    "共 5 项环境变量（含 1 项 Secret 掩码与重复 Key 告警）。点击打开主编辑区标签。"
                } else {
                    "5 configured variables (1 masked secret, 1 duplicate warning). Click below to edit."
                })
                .font(theme.font_sm())
                .color(ensure_wb_aa(theme.color_text_secondary, bg, theme.dark))
                .wrap(),
            )
            .child(
                el().key("wb-open-env")
                    .role("button")
                    .label(".env.production")
                    .w_full()
                    .h(28.0)
                    .px(10.0)
                    .radius(theme.border_radius_sm)
                    .fill(rec)
                    .border(1.0, theme.color_border_secondary)
                    .cursor(Cursor::Pointer)
                    .focusable(true)
                    .keyboard_focus_only()
                    .press_on_return()
                    .center_y()
                    .on_press(TxHandler::from_erased(|sa, _| {
                        sa.downcast::<GalleryState>()
                            .devtools
                            .open_file(".env.production", None);
                    }))
                    .child(
                        text(".env.production")
                            .font(TextStyle::new(11.5, 500.0).mono().lh(15.0))
                            .color(ensure_wb_aa(theme.color_text, rec, theme.dark)),
                    ),
            ),
        ActivitySection::Kanban => col()
            .key("wb-sb-kanban")
            .w_full()
            .h_full()
            .fill(bg)
            .padding(10.0)
            .gap(8.0)
            .child(
                text(if is_zh { "Sprint 任务看板" } else { "Sprint Kanban" })
                    .font(TextStyle::new(11.5, 600.0).lh(15.0))
                    .color(ensure_wb_aa(theme.color_text, bg, theme.dark)),
            )
            .child(
                text(if is_zh {
                    "3 个状态列 · 6 张任务卡片（进行中超 WIP 上限 3/2）。点击在主区打开看板。"
                } else {
                    "3 columns · 6 tasks (In Progress over WIP 3/2). Click to open board tab."
                })
                .font(theme.font_sm())
                .color(ensure_wb_aa(theme.color_text_secondary, bg, theme.dark))
                .wrap(),
            )
            .child(
                el().key("wb-open-kanban")
                    .role("button")
                    .label("sprint11.kanban")
                    .w_full()
                    .h(28.0)
                    .px(10.0)
                    .radius(theme.border_radius_sm)
                    .fill(rec)
                    .border(1.0, theme.color_border_secondary)
                    .cursor(Cursor::Pointer)
                    .focusable(true)
                    .keyboard_focus_only()
                    .press_on_return()
                    .center_y()
                    .on_press(TxHandler::from_erased(|sa, _| {
                        sa.downcast::<GalleryState>()
                            .devtools
                            .open_file("sprint11.kanban", None);
                    }))
                    .child(
                        text("sprint11.kanban")
                            .font(TextStyle::new(11.5, 500.0).mono().lh(15.0))
                            .color(ensure_wb_aa(theme.color_text, rec, theme.dark)),
                    ),
            ),
    }
}

fn render_editor_breadcrumb(
    file: &WorkspaceFile,
    source_view: bool,
    cx: &UiCtx,
    is_zh: bool,
) -> El {
    let theme = cx.theme();
    let bg = surface_bg(theme);
    let rec = Color {
        a: 1.0,
        ..alpha_over(theme.color_fill_tertiary, bg)
    };
    let (vicon, vtint) = file_type_icon(&file.name, theme.dark);
    let parts: Vec<&str> = file.path.split('/').collect();
    let mut crumbs = row().gap(4.0).center_y().min_w(0.0).grow(1.0).clip_x();
    crumbs = crumbs.child(AntIcon::new(vicon).size(12.5).color(vtint).build(cx));
    for (i, seg) in parts.iter().enumerate() {
        if i > 0 {
            crumbs = crumbs.child(
                text("›")
                    .font(TextStyle::new(11.0, 400.0).lh(14.0))
                    .color(ensure_wb_aa(theme.color_text_tertiary, bg, theme.dark)),
            );
        }
        let is_last = i + 1 == parts.len();
        crumbs = crumbs.child(
            text((*seg).to_owned())
                .font(TextStyle::new(10.5, if is_last { 600.0 } else { 400.0 }).mono().lh(14.0))
                .color(ensure_wb_aa(
                    if is_last {
                        theme.color_text
                    } else {
                        theme.color_text_secondary
                    },
                    bg,
                    theme.dark,
                )),
        );
    }

    let mut right = row().gap(4.0).center_y();
    if file.kind == WorkspaceFileKind::CodeDiff {
        for (is_src, lbl) in [
            (false, "Diff"),
            (true, if is_zh { "源码" } else { "Source" }),
        ] {
            let active = source_view == is_src;
            let fill = if active { theme.primary.bg } else { rec };
            let fg = if active {
                ensure_wb_aa(theme.primary.text, fill, theme.dark)
            } else {
                ensure_wb_aa(theme.color_text_secondary, fill, theme.dark)
            };
            right = right.child(
                el().key(format!("wb-mode-{}", if is_src { "src" } else { "diff" }))
                    .role("button")
                    .label(lbl)
                    .checked(active)
                    .px(7.0)
                    .h(18.0)
                    .radius(theme.border_radius_xs)
                    .fill(fill)
                    .border(
                        1.0,
                        if active {
                            theme.primary.border
                        } else {
                            theme.color_border_secondary
                        },
                    )
                    .cursor(Cursor::Pointer)
                    .focusable(true)
                    .keyboard_focus_only()
                    .press_on_return()
                    .center()
                    .on_press(TxHandler::from_erased(move |sa, _| {
                        sa.downcast::<GalleryState>().devtools.editor_source_view = is_src;
                    }))
                    .child(
                        text(lbl)
                            .font(TextStyle::new(10.0, 500.0).lh(12.0))
                            .color(fg),
                    ),
            );
        }
    }

    row()
        .key("wb-breadcrumb")
        .w_full()
        .h(24.0)
        .px(10.0)
        .gap(8.0)
        .center_y()
        .justify_between()
        .fill(bg)
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.color_split)
        .child(crumbs)
        .child(right)
}

fn render_editor_file_body(
    file: &WorkspaceFile,
    s: &GalleryState,
    cx: &UiCtx,
    is_zh: bool,
) -> El {
    let theme = cx.theme();
    let code_bg = if theme.dark { hex(0x141920) } else { hex(0xFAFBFC) };
    let wb = &s.devtools;

    let main_view = match file.kind {
        WorkspaceFileKind::Json => JsonTree::new("wb-json", wb.json_value.clone())
            .title(&file.name)
            .borderless(true)
            .flex_height(true)
            .on_change::<GalleryState>(|st, next, _| st.devtools.json_value = next)
            .build(cx),
        WorkspaceFileKind::Env => KeyValueEditor::new("wb-kv", wb.kv_rows.clone())
            .title(&file.name)
            .borderless(true)
            .flex_height(true)
            .show_presets(true)
            .on_change::<GalleryState>(|st, next, _| st.devtools.kv_rows = next)
            .build(cx),
        WorkspaceFileKind::Kanban => KanbanBoard::new("wb-kanban", wb.kanban_cols.clone())
            .borderless(true)
            .flex_height(true)
            .on_change::<GalleryState>(|st, next, _| st.devtools.kanban_cols = next)
            .build(cx),
        WorkspaceFileKind::CodeDiff => {
            if wb.editor_source_view {
                let hi_line = wb.highlighted_diag_line;
                let hi_bg = alpha_over(
                    theme.warning.base.alpha(if theme.dark { 0.22 } else { 0.16 }),
                    code_bg,
                );
                let mut lines_col = col().w_full().min_w(0.0).py(6.0);
                for (i, line) in file.new_content.lines().enumerate() {
                    let ln = i + 1;
                    let rbg = if hi_line == Some(ln) { hi_bg } else { code_bg };
                    let spans = highlight_code_line(file.language, line, rbg, theme.dark);
                    lines_col = lines_col.child(
                        row()
                            .w_full()
                            .min_w(0.0)
                            .px(10.0)
                            .gap(12.0)
                            .fill(rbg)
                            .child(
                                text(format!("{ln:>3}"))
                                    .font(theme.font_tabular(11.0).lh(18.0))
                                    .w(28.0)
                                    .color(ensure_wb_aa(theme.color_text_tertiary, rbg, theme.dark)),
                            )
                            .child(
                                text(line.to_owned())
                                    .font(TextStyle::new(11.5, 400.0).mono().lh(18.0))
                                    .color(ensure_wb_aa(theme.color_text, rbg, theme.dark))
                                    .spans(spans)
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .wrap(),
                            ),
                    );
                }
                col()
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .fill(code_bg)
                    .scroll(ScrollSpec { stick_bottom: false })
                    .child(lines_col)
            } else {
                DiffViewer::new(
                    format!("wb-diff-{}", file.name),
                    &file.old_content,
                    &file.new_content,
                )
                .title(&file.name)
                .language(file.language)
                .default_mode(DiffViewMode::Split)
                .context_lines(2)
                .borderless(true)
                .flex_height(true)
                .build(cx)
            }
        }
    };

    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .min_w(0.0)
        .child(render_editor_breadcrumb(file, wb.editor_source_view, cx, is_zh))
        .child(el().grow(1.0).min_h(0.0).w_full().child(main_view))
}

fn render_output_pane(cx: &UiCtx) -> El {
    let theme = cx.theme();
    let code_bg = if theme.dark { hex(0x0D1117) } else { hex(0xFAFBFC) };
    let ok = ensure_wb_aa(hex(if theme.dark { 0x56D364 } else { 0x1A7F37 }), code_bg, theme.dark);
    let dim = ensure_wb_aa(theme.color_text_secondary, code_bg, theme.dark);
    let lines = [
        ("[14:02:11] workspace", "Starting Ant Design Rune IDE Shell...", dim),
        ("[14:02:11] gpu", "Initialized DX12 backend · 2 prewarmed WGSL shaders", ok),
        ("[14:02:11] cache", "Indexed 100,000 log lines (1 byte/row LogLevelIndex)", ok),
        ("[14:02:12] perf", "Static frame complete · Idle target: 0 FPS", ok),
    ];
    let mut c = col().w_full().h_full().min_h(0.0).fill(code_bg).padding(10.0).gap(4.0);
    for (tag, msg, col_c) in lines {
        c = c.child(
            row()
                .gap(8.0)
                .child(text(tag).font(TextStyle::new(11.0, 600.0).mono().lh(16.0)).color(dim))
                .child(text(msg).font(TextStyle::new(11.0, 400.0).mono().lh(16.0)).color(col_c)),
        );
    }
    c
}

pub fn render(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let theme = cx.theme();
    let screens = theme.screens();
    let bg = surface_bg(theme);
    let act_bg = if theme.dark { hex(0x161B22) } else { hex(0xF3F4F6) };
    let status_bg = if theme.dark { hex(0x0D1117) } else { hex(0xEFF3F8) };
    let wb = &s.devtools;

    let err_cnt = wb
        .diagnostics
        .iter()
        .filter(|d| d.severity == DiagnosticSeverity::Error)
        .count();
    let warn_cnt = wb
        .diagnostics
        .iter()
        .filter(|d| d.severity == DiagnosticSeverity::Warning)
        .count();
    let git_cnt = wb.files.iter().filter(|f| f.git_status.is_some()).count();

    // 1. Left 44px Activity Bar
    let act_items = [
        (ActivitySection::Explorer, "explorer", &icons::FOLDER, if is_zh { "资源管理器" } else { "Explorer" }, None),
        (ActivitySection::Search, "search", &icons::SEARCH, if is_zh { "全局搜索" } else { "Search" }, None),
        (ActivitySection::Git, "git", &icons::BRANCHES, if is_zh { "源代码管理" } else { "Source Control" }, Some(git_cnt)),
        (ActivitySection::Env, "env", &icons::API, if is_zh { "API / 环境变量" } else { "Environment" }, None),
        (ActivitySection::Kanban, "kanban", FILE_ICON_KANBAN, if is_zh { "任务看板" } else { "Kanban" }, None),
    ];
    let mut activity_bar = col()
        .key("wb-activity-bar")
        .w(44.0)
        .h_full()
        .shrink_by(0.0)
        .py(6.0)
        .gap(4.0)
        .items_center()
        .fill(act_bg)
        .border_sides([0.0, 1.0, 0.0, 0.0], theme.color_split);

    for (sec, slug, icon, lbl, badge) in act_items {
        let active = wb.activity == sec;
        let ic_col = if active {
            ensure_wb_aa(theme.primary.base, act_bg, theme.dark)
        } else {
            ensure_wb_aa(theme.color_text_secondary, act_bg, theme.dark)
        };
        let mut btn = el()
            .key(format!("wb-act-{slug}"))
            .role("button")
            .label(lbl)
            .help(lbl)
            .checked(active)
            .w(40.0)
            .h(38.0)
            .radius(theme.border_radius_xs)
            .center()
            .cursor(Cursor::Pointer)
            .focusable(true)
            .keyboard_focus_only()
            .press_on_return()
            .on_press(TxHandler::from_erased(move |sa, _| {
                sa.downcast::<GalleryState>().devtools.select_activity(sec);
            }))
            .child(AntIcon::new(icon).size(18.0).color(ic_col).build(cx));
        if active {
            btn = btn.child(
                el().pin(Some(0.0), Some(7.0), None, Some(7.0))
                    .w(2.5)
                    .fill(theme.primary.base)
                    .radius(1.5),
            );
        }
        if let Some(n) = badge
            && n > 0
        {
            let b_bg = hex(0x0958D9);
            btn = btn.child(
                el().pin(None, Some(4.0), Some(4.0), None)
                    .px(3.5)
                    .h(14.0)
                    .radius(7.0)
                    .fill(b_bg)
                    .center()
                    .child(
                        text(n.to_string())
                            .font(theme.font_tabular(9.0).lh(10.0))
                            .color(ensure_wb_aa(Color::WHITE, b_bg, true)),
                    ),
            );
        }
        activity_bar = activity_bar.child(btn);
    }

    // 2. Center SplitWorkspace (Sidebar + Multi-Tab Editor + Collapsible Bottom Panel)
    let mut ws = SplitWorkspace::controlled("wb-split", wb.workspace_layout.clone())
        .fallback_span(960.0)
        .on_change::<GalleryState>(|st, next, _| {
            st.devtools.sync_workspace_layout(next);
        })
        .register_tab(
            DockTab::new(
                "sidebar-view",
                if is_zh { "工作区" } else { "Workspace" },
                render_sidebar_body(s, cx, is_zh),
            )
            .closable(false),
        );

    // Register currently open editor file tabs with colored vector icons & dirty dots in Slot
    let open_ids: Vec<String> = match wb.workspace_layout.find("wb-editor") {
        Some(WorkspaceNode::Dock { tabs, .. }) => tabs.iter().map(|t| t.id.clone()).collect(),
        _ => Vec::new(),
    };
    for tid in open_ids {
        if let Some(file) = wb.file_by_path(&tid) {
            let (vicon, vtint) = file_type_icon(&file.name, theme.dark);
            let mut title_slot = row()
                .gap(5.0)
                .center_y()
                .child(AntIcon::new(vicon).size(12.5).color(vtint).build(cx))
                .child(
                    text(file.name.clone())
                        .font(TextStyle::new(11.5, 500.0).lh(14.0))
                        .color(ensure_wb_aa(theme.color_text, bg, theme.dark)),
                );
            if file.dirty {
                title_slot = title_slot.child(
                    el().size(6.0, 6.0)
                        .radius(3.0)
                        .fill(theme.warning.base),
                );
            }
            ws = ws.register_tab(
                DockTab::new(file.path.clone(), title_slot, render_editor_file_body(file, s, cx, is_zh))
                    .closable(true),
            );
        }
    }

    // Bottom panel fixed tabs: Terminal / Logs 100k / Problems / Output
    ws = ws
        .register_tab(
            DockTab::new(
                "term",
                if is_zh { "终端" } else { "Terminal" },
                TerminalPanel::new("wb-term")
                    .borderless(true)
                    .flex_height(true)
                    .build(cx),
            )
            .closable(false),
        )
        .register_tab(
            DockTab::new(
                "logs",
                if is_zh { "日志 100k" } else { "Logs 100k" },
                LogViewer::new("wb-logs", demo_log_source_100k())
                    .borderless(true)
                    .flex_height(true)
                    .build(cx),
            )
            .closable(false),
        )
        .register_tab(
            DockTab::new(
                "problems",
                if is_zh {
                    format!("问题 ({})", wb.diagnostics.len())
                } else {
                    format!("Problems ({})", wb.diagnostics.len())
                },
                DiagnosticsPanel::new("wb-problems", wb.diagnostics.clone())
                    .borderless(true)
                    .flex_height(true)
                    .on_select::<GalleryState>(|st, item, _| {
                        st.devtools.open_file(&item.file, Some(item.line));
                    })
                    .build(cx),
            )
            .closable(false),
        )
        .register_tab(
            DockTab::new(
                "output",
                if is_zh { "输出" } else { "Output" },
                render_output_pane(cx),
            )
            .closable(false),
        );

    let ws_el = el()
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .child(ws.build(cx));

    // 3. Bottom 24px IDE Status Bar
    let sb_fg = ensure_wb_aa(theme.color_text_secondary, status_bg, theme.dark);
    let sb_ok = ensure_wb_aa(theme.success.base, status_bg, theme.dark);
    let status_bar = row()
        .key("wb-status-bar")
        .w_full()
        .h(24.0)
        .shrink_by(0.0)
        .px(10.0)
        .gap(12.0)
        .justify_between()
        .center_y()
        .fill(status_bg)
        .border_sides([1.0, 0.0, 0.0, 0.0], theme.color_split)
        .child(
            row()
                .gap(12.0)
                .center_y()
                .child(
                    row()
                        .key("wb-status-branch")
                        .gap(4.0)
                        .center_y()
                        .child(AntIcon::new(&icons::BRANCHES).size(11.5).color(sb_fg).build(cx))
                        .child(text("main").font(TextStyle::new(10.5, 600.0).mono().lh(13.0)).color(sb_fg)),
                )
                .child(
                    row()
                        .key("wb-status-problems")
                        .role("button")
                        .label(if is_zh { "打开问题面板" } else { "Open Problems panel" })
                        .gap(5.0)
                        .px(5.0)
                        .h(18.0)
                        .radius(theme.border_radius_xs)
                        .center_y()
                        .cursor(Cursor::Pointer)
                        .focusable(true)
                        .keyboard_focus_only()
                        .press_on_return()
                        .on_press(TxHandler::from_erased(|sa, _| {
                            sa.downcast::<GalleryState>()
                                .devtools
                                .activate_bottom_tab("problems");
                        }))
                        .child(
                            AntIcon::new(&icons::CLOSE_CIRCLE)
                                .size(11.0)
                                .color(ensure_wb_aa(DiagnosticSeverity::Error.color(theme.dark), status_bg, theme.dark))
                                .build(cx),
                        )
                        .child(text(err_cnt.to_string()).font(theme.font_tabular(10.5).lh(13.0)).color(sb_fg))
                        .child(
                            AntIcon::new(&icons::WARNING)
                                .size(11.0)
                                .color(ensure_wb_aa(DiagnosticSeverity::Warning.color(theme.dark), status_bg, theme.dark))
                                .build(cx),
                        )
                        .child(text(warn_cnt.to_string()).font(theme.font_tabular(10.5).lh(13.0)).color(sb_fg)),
                ),
        )
        .child(
            row()
                .gap(12.0)
                .center_y()
                .child(
                    text(format!("Ln {}, Col {}", wb.cursor_line, wb.cursor_col))
                        .font(theme.font_tabular(10.5).lh(13.0))
                        .color(sb_fg),
                )
                .child(text("UTF-8").font(TextStyle::new(10.5, 400.0).mono().lh(13.0)).color(sb_fg))
                .child(text("LF").font(TextStyle::new(10.5, 400.0).mono().lh(13.0)).color(sb_fg))
                .child(text("0 FPS").font(theme.font_tabular(10.5).lh(13.0)).color(sb_ok)),
        );

    let ide_h = if s.isolate_demo.is_some() {
        (theme.viewport_height - 96.0).clamp(540.0, 740.0)
    } else {
        (theme.viewport_height - 372.0).clamp(480.0, 560.0)
    };
    let right_gutter = if s.isolate_demo.is_none() {
        if screens.xl {
            56.0
        } else if screens.md {
            48.0
        } else {
            0.0
        }
    } else {
        0.0
    };

    let ide_shell = el()
        .w_full()
        .pr(right_gutter)
        .child(
            col()
                .key("wb-ide-shell")
                .w_full()
                .h(ide_h)
                .radius(theme.border_radius_lg)
                .fill(bg)
                .border(1.0, theme.color_border_secondary)
                .clip_rounded(theme.border_radius_lg)
                .child(
                    row()
                        .w_full()
                        .grow(1.0)
                        .min_h(0.0)
                        .child(activity_bar)
                        .child(ws_el),
                )
                .child(status_bar),
        );

    let demos = vec![
        CodeBoxSpec::new(
            "dev-wb-flagship",
            if is_zh {
                "5 区原生 IDE 综合工作台"
            } else {
                "5-Zone Native IDE Workbench"
            },
            if is_zh {
                "左侧 Activity Bar 切换 Explorer / Search / Git / Env / Kanban；SplitWorkspace 支持自由拖拽分栏与折叠底部面板（Terminal / Logs 100k / Problems / Output）；点击文件或诊断行直达对应编辑标签与行号。静止严格 0 FPS。"
            } else {
                "Switch Explorer/Search/Git/Env/Kanban in the Activity Bar, resize panes with SplitWorkspace, open real file tabs from FileTree or Problems, and use Terminal/Logs 100k/Problems/Output below at strict 0-FPS idle."
            },
            "SplitWorkspace::controlled(\"wb-split\", layout).register_tab(...).build(cx)",
            ide_shell,
        )
        .full_width(true)
        .compact(true),
    ];

    let api = vec![
        ApiRow::new("SplitWorkspace", "Resizable nested Sidebar/Editor/Bottom panes", "controlled", "wb-horiz / wb-vert"),
        ApiRow::new("DiffViewer", "Syntax highlight + hatched spacers + hunk Stage/Revert", "Split", "language, word_wrap"),
        ApiRow::new("LogViewer", "100k virtual scroll + regex + JSON drawer + burst", "Paused", "allow_burst"),
        ApiRow::new("TerminalPanel", "ANSI SGR console + history + 0-FPS static cursor", "idle", "initial_lines, on_command"),
        ApiRow::new("DiagnosticsPanel", "File-grouped Error/Warning/Info + jump callback", "—", "items, on_select"),
    ];
    let tokens = vec![
        TokenRow::new("ide_h", "Above-the-fold responsive IDE height", "f32", "480–560px"),
    ];
    render_doc_page_with_toc(meta, s, cx, false, demos, api, tokens, false)
}
