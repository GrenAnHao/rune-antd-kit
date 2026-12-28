//! Focused interactive docs for `DiffViewer`, `LogViewer`, `JsonTree`, `KeyValueEditor`,
//! `KanbanBoard`, and `FileTree`.

use antd_rune::devtools::{
    DiffViewMode, DiffViewer, FileTree, KanbanBoard, KeyValueEditor, LogViewer, ObjectInspector,
};
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use rune::El;

use super::state::{
    demo_diff_pair, demo_file_tree, demo_json_payload, demo_kanban_columns, demo_kv_rows,
    demo_log_source_100k,
};
use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::state::GalleryState;

pub fn render_diff_viewer(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let (old, new) = demo_diff_pair();
    let split = DiffViewer::new("doc-diff-split", old, new)
        .title("realtime_trend.rs")
        .language("rust")
        .default_mode(DiffViewMode::Split)
        .context_lines(1)
        .max_height(340.0)
        .build(cx);
    let unified = DiffViewer::new("doc-diff-uni", old, new)
        .title("realtime_trend.rs (Unified)")
        .language("rust")
        .default_mode(DiffViewMode::Unified)
        .context_lines(1)
        .max_height(260.0)
        .build(cx);
    let demos = vec![
        CodeBoxSpec::new(
            "dev-diff-split",
            if is_zh { "并排视图（语法色 / 斜线空行 / Hunk 暂存与还原）" } else { "Split Diff View (Syntax + Hatched Spacers)" },
            if is_zh { "支持 Rust/TS/JSON/YAML/TOML WCAG AA 语法着色、斜线填充空行、行内差异高亮、+N -M 统计、Stage/Revert Hunk、Word Wrap 与 Ignore WS。" } else { "WCAG AA syntax highlighting, hatched filler spacer rows, inline token diff, +N -M diffstat, interactive Stage/Revert Hunk, Word Wrap, and Ignore WS." },
            "DiffViewer::new(\"diff\", old, new).language(\"rust\").build(cx)",
            split,
        ),
        CodeBoxSpec::new(
            "dev-diff-unified",
            if is_zh { "统一视图" } else { "Unified Diff View" },
            if is_zh { "紧凑单列适合窄屏或评审抽屉。" } else { "Compact single-column view for narrow panels." },
            "DiffViewer::new(\"diff\", old, new).default_mode(DiffViewMode::Unified).build(cx)",
            unified,
        ),
    ];
    render_doc_page(
        meta,
        s,
        cx,
        false,
        demos,
        vec![
            ApiRow::new("language", "Syntax highlight language tag", "Option<String>", "auto"),
            ApiRow::new("word_wrap / ignore_whitespace", "Initial toggle flags", "bool", "true / false"),
            ApiRow::new("on_hunk_action", "Stage / Unstage / Revert / Restore callback", "Fn", "None"),
        ],
        vec![TokenRow::new("add_bg / rem_bg", "Opaque diff line tints", "Color", "theme")],
    )
}

pub fn render_log_viewer(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let lv = LogViewer::new("doc-log-100k", demo_log_source_100k())
        .title(if is_zh { "100,000 行虚拟日志流" } else { "100,000-Row Virtual Log Stream" })
        .height(360.0)
        .build(cx);
    let demos = vec![CodeBoxSpec::new(
        "dev-log-demo",
        if is_zh { "十万行虚拟滚动 + 正则高亮 + 详情抽屉" } else { "100k Virtual Scroll + Regex + Detail Drawer" },
        if is_zh { "点击任意日志行展开美化后的 JSON payload 与 Stacktrace；支持 .* 正则 / Aa 大小写敏感、黄色命中高亮、Start/Pause 突发模拟（默认暂停 0 FPS）、Clear 与 Copy Filtered。" } else { "Click any log row to expand formatted JSON payload & stacktrace. Supports regex (.*), case sensitivity (Aa), yellow highlights, opt-in burst stream (paused = 0 FPS), Clear, and Copy Filtered." },
        "LogViewer::new(\"logs\", LogDataSource::Indexed { len: 100_000, .. }).build(cx)",
        lv,
    )];
    render_doc_page(
        meta,
        s,
        cx,
        false,
        demos,
        vec![
            ApiRow::new("LogDataSource", "Owned / Indexed lazy source", "enum", "—"),
            ApiRow::new("allow_burst", "Enable opt-in Start/Pause burst simulator", "bool", "true"),
            ApiRow::new("LogViewer::tick", "Advance active burst simulators (0 FPS paused)", "fn", "—"),
        ],
        vec![TokenRow::new("LOG_ROW_H", "Fixed virtual row height", "f32", "23.0")],
    )
}

pub fn render_json_tree(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let tree = ObjectInspector::new("doc-json-main", demo_json_payload())
        .title("telemetry_snapshot.json")
        .default_expand_depth(2)
        .max_height(360.0)
        .build(cx);
    let demos = vec![CodeBoxSpec::new(
        "dev-json-demo",
        if is_zh { "缩进参考线、内联编辑与 Raw JSON 切换" } else { "Indent Guides, Inline Edit & Raw JSON" },
        if is_zh { "点击任意原语值内联编辑（Enter 提交 / Escape 回滚），支持 D1/D2/D3/All 深度快选、搜索高亮 + Prev/Next 跳转与 Tree ↔ Raw JSON 视图切换。" } else { "Click any primitive value to edit inline (Enter commits, Escape reverts). Includes D1/D2/D3/All depth presets, search highlight with Prev/Next jump, and Tree ↔ Raw JSON view switch." },
        "ObjectInspector::new(\"json\", payload).default_expand_depth(2).build(cx)",
        tree,
    )];
    render_doc_page(
        meta,
        s,
        cx,
        false,
        demos,
        vec![
            ApiRow::new("from_json_str", "Parse raw JSON string into tree", "fn", "—"),
            ApiRow::new("allow_edit", "Enable click-to-edit primitives", "bool", "true"),
            ApiRow::new("on_change", "Callback receiving edited Value tree", "Fn", "None"),
        ],
        vec![TokenRow::new("code_bg", "Code surface background", "Color", "theme")],
    )
}

pub fn render_kv_editor(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let kv = KeyValueEditor::new("doc-kv-main", demo_kv_rows())
        .title(if is_zh { "环境变量（Table ↔ Bulk .env 双向同步）" } else { "Environment Variables (Table ↔ Bulk .env)" })
        .build(cx);
    let demos = vec![CodeBoxSpec::new(
        "dev-kv-demo",
        if is_zh { "双向同步 / 排序 / 预设 / cURL 导出" } else { "Bulk Sync, Reorder, Presets & cURL Export" },
        if is_zh { "支持 Table 与 Bulk .env 双向实时同步、行上下排序、重复/非法键名校验徽标、Rust Prod / LLM API / SCADA Edge 预设与 .env / JSON / cURL / Headers 一键复制导出。" } else { "Real-time bidirectional Table ↔ Bulk .env editing, row up/down reorder, validation badge, Rust Prod / LLM API / SCADA Edge presets, and .env / JSON / cURL / Headers export." },
        "KeyValueEditor::new(\"kv\", default_rows).show_presets(true).build(cx)",
        kv,
    )];
    render_doc_page(
        meta,
        s,
        cx,
        false,
        demos,
        vec![
            ApiRow::new("KeyValueExportFormat", "DotEnv / Json / Curl / Headers", "enum", "DotEnv"),
            ApiRow::new("show_presets", "Show Rust Prod / LLM API / SCADA buttons", "bool", "true"),
            ApiRow::new("serialize_rows_to_dotenv", "Round-trip .env serializer", "fn", "—"),
        ],
        vec![TokenRow::new("warning.border", "Duplicate key highlight", "Color", "theme")],
    )
}

pub fn render_kanban(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let mut kb = KanbanBoard::new("doc-kanban-main", demo_kanban_columns(is_zh));
    if let Some(cid) = &s.devtools.kanban_default_selected_card {
        kb = kb.default_selected_card(cid.clone());
    }
    let board = kb.build(cx);
    let demos = vec![CodeBoxSpec::new(
        "dev-kanban-demo",
        if is_zh { "跨列拖拽、详情编辑抽屉与筛选条" } else { "Pointer Drag-Drop, Card Drawer & Filters" },
        if is_zh { "拖拽卡片跨列显示发光放置槽（Escape 取消回滚，保留左右移按钮兜底）；点击卡片打开内联详情/编辑抽屉，顶部支持搜索/优先级/负责人筛选、列折叠与 + 新增列。" } else { "Drag cards across columns with glowing drop placeholders (Escape cancels; left/right buttons kept for keyboard parity). Click a card to edit in the side drawer, filter by query/priority/assignee, collapse lanes, or add columns." },
        "KanbanBoard::new(\"kb\", columns).default_selected_card(\"t3\").build(cx)",
        board,
    )];
    render_doc_page(
        meta,
        s,
        cx,
        false,
        demos,
        vec![
            ApiRow::new("wip_limit", "Column soft WIP ceiling", "Option<usize>", "None"),
            ApiRow::new("default_selected_card", "Open card drawer on initial mount", "Option<String>", "None"),
            ApiRow::new("collapsed", "Initial collapsed lane state", "bool", "false"),
        ],
        vec![TokenRow::new("warning.base", "Over-WIP column tint", "Color", "theme")],
    )
}

pub fn render_file_tree(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let ft = FileTree::new("doc-ft-main", demo_file_tree())
        .title(if is_zh { "antd-rune 源码目录" } else { "antd-rune Workspace" })
        .default_expanded([
            "crates",
            "crates/antd-desktop/src",
            "crates/antd-desktop/src/devtools",
            "crates/antd-desktop/src/node_graph",
        ])
        .max_height(340.0)
        .build(cx);
    let demos = vec![CodeBoxSpec::new(
        "dev-ft-demo",
        if is_zh { "矢量文件图标、缩进线与内联增删重命名" } else { "Vector Icons, Indent Guides & Inline CRUD" },
        if is_zh { "区分 Rust / TS / JSON / TOML / YAML / MD / WGSL / Env 矢量图标，支持树形缩进参考线、方向键/Enter/F2 导航、Git 变更计数徽标及内联新建/重命名/删除。" } else { "Distinct vector icons for Rust, TS, JSON, TOML, YAML, MD, WGSL & Env files, indent guides, Up/Down/Left/Right/Enter/F2 keyboard nav, recursive Git change badges, and inline CRUD." },
        "FileTree::new(\"ft\", nodes).allow_crud(true).build(cx)",
        ft,
    )];
    render_doc_page(
        meta,
        s,
        cx,
        false,
        demos,
        vec![
            ApiRow::new("allow_crud", "Show New File / Folder / Rename / Delete", "bool", "true"),
            ApiRow::new("on_nodes_change", "Callback fired after inline CRUD", "Fn", "None"),
            ApiRow::new("GitFileStatus", "Modified / Added / Untracked / Deleted", "enum", "—"),
        ],
        vec![TokenRow::new("primary.bg", "Selected file row background", "Color", "theme")],
    )
}
