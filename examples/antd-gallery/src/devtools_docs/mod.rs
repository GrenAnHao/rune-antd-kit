//! Dedicated **Dev Workbench** (`开发者工作台`) documentation group housing the flagship
//! 5-zone `SplitWorkspace` IDE plus focused pages for all 8 devtools primitives.

pub mod components_doc;
pub mod console_docs;
pub mod state;
pub mod workbench_doc;

use antd_rune::prelude::*;
use rune::El;

use crate::catalog::ComponentMeta;
use crate::state::GalleryState;

const WHEN_WB: &[&str] = &[
    "构建原生桌面 IDE、DevOps 控制台与日志/诊断工作台，需要可拖拽分栏、多标签编辑器与底部控制台联动且静止 0 FPS 时",
];
const WHEN_DIFF: &[&str] = &[
    "代码评审与配置变更确认（语法高亮、斜线空行填充、Hunk 暂存/还原、Word Wrap 与 Ignore WS）时",
];
const WHEN_LOG: &[&str] = &[
    "排查十万行日志，需要 O(可见行) 虚拟滚动、正则/大小写高亮、JSON 详情抽屉与实时突发流模拟时",
];
const WHEN_JSON: &[&str] = &[
    "检查与内联编辑嵌套 JSON 配置，需要缩进参考线、深度快选（D1/D2/D3/All）、搜索跳转与 Raw 切换时",
];
const WHEN_KV: &[&str] = &[
    "管理 .env / HTTP 请求头，需要表格 ↔ 批量 .env 双向实时同步、排序、校验、预设与 cURL 导出时",
];
const WHEN_KANBAN: &[&str] = &[
    "管理迭代任务流，需要指针跨列拖拽放置槽、详情编辑抽屉、筛选条、列折叠与新增列时",
];
const WHEN_TREE: &[&str] = &[
    "浏览源码目录结构，需要矢量文件图标、缩进参考线、键盘导航、Git 计数徽标与内联增删重命名时",
];
const WHEN_TERM: &[&str] = &[
    "内置交互式 ANSI 终端控制台，需要命令历史召回与严格 0 FPS 静止待机光标时",
];
const WHEN_DIAG: &[&str] = &[
    "汇总编译/静态检查问题，需要按文件分组折叠、严重级别过滤与点击直达对应源码行号时",
];

/// The 9 **Dev Workbench** documentation routes (Tier-2 native desktop extension suite).
pub const DEVTOOLS_SUITES: [ComponentMeta; 9] = [
    ComponentMeta {
        slug: "dev-workbench",
        en: "Dev Workbench",
        zh: "开发者综合工作台",
        category: "devtools",
        version_tag: Some("New"),
        summary: "旗舰级 5 区原生 IDE 工作台：Activity Bar、可拖拽 Sidebar/Editor/Bottom Panel（SplitWorkspace）、多标签与 Breadcrumb 导航及底部 Status Bar，点击文件/诊断直达标签页，静止严格 0 FPS。",
        when_to_use: WHEN_WB,
        keywords: "dev workbench ide split workspace activity bar status bar terminal problems diff log",
    },
    ComponentMeta {
        slug: "dev-diff-viewer",
        en: "DiffViewer",
        zh: "代码差异对比",
        category: "devtools",
        version_tag: None,
        summary: "支持语法高亮、Split 斜线填充空行、行内字符级增删高亮、+N -M 统计、Hunk 暂存/还原与 Word Wrap / Ignore WS 开关。",
        when_to_use: WHEN_DIFF,
        keywords: "diff viewer split unified syntax highlight hatch stage revert wrap",
    },
    ComponentMeta {
        slug: "dev-log-viewer",
        en: "LogViewer",
        zh: "十万行虚拟日志",
        category: "devtools",
        version_tag: None,
        summary: "O(可见行) 100k 虚拟滚动，等宽表格式列、正则/大小写高亮、点击行展开 JSON/Stacktrace 详情抽屉、实时突发模拟（默认暂停 0 FPS）、Clear 与 Copy Filtered。",
        when_to_use: WHEN_LOG,
        keywords: "log viewer 100k regex case highlight drawer burst virtual scroll ansi",
    },
    ComponentMeta {
        slug: "dev-json-tree",
        en: "JsonTree",
        zh: "对象树检查器",
        category: "devtools",
        version_tag: None,
        summary: "垂直缩进参考线、原语值点击内联编辑（Enter 提交 / Escape 回滚）、D1/D2/D3/All 深度快选、搜索高亮与 Prev/Next 跳转、Tree ↔ Raw JSON 切换。",
        when_to_use: WHEN_JSON,
        keywords: "json tree object inspector inline edit raw json depth search",
    },
    ComponentMeta {
        slug: "dev-kv-editor",
        en: "KeyValueEditor",
        zh: "环境变量编辑器",
        category: "devtools",
        version_tag: None,
        summary: "Table ↔ Bulk .env 双向实时同步、行上下排序、校验徽标、Rust Prod/LLM API/SCADA Edge 预设与 .env/JSON/cURL/Headers 一键复制导出。",
        when_to_use: WHEN_KV,
        keywords: "key value editor env bulk sync presets curl export reorder",
    },
    ComponentMeta {
        slug: "dev-kanban",
        en: "KanbanBoard",
        zh: "任务看板流",
        category: "devtools",
        version_tag: None,
        summary: "指针跨列拖拽卡片配发光放置槽（含 Escape 回滚与左右移按钮兜底）、卡片详情/编辑抽屉、顶部筛选条、列折叠与 + 新增列。",
        when_to_use: WHEN_KANBAN,
        keywords: "kanban board drag drop placeholder drawer filter collapse column",
    },
    ComponentMeta {
        slug: "dev-file-tree",
        en: "FileTree",
        zh: "文件树管理器",
        category: "devtools",
        version_tag: None,
        summary: "精致矢量文件类型图标、树形缩进参考线、键盘导航（方向键/Enter/F2）、Git 变更计数徽标及内联新建/重命名/删除操作。",
        when_to_use: WHEN_TREE,
        keywords: "file tree vector icons indent guides crud rename keyboard git",
    },
    ComponentMeta {
        slug: "dev-terminal",
        en: "TerminalPanel",
        zh: "终端控制台",
        category: "devtools",
        version_tag: Some("New"),
        summary: "交互式 ANSI SGR 彩色终端控制台（别名 CommandConsole），内置 help/status/cargo check/ls/cat/env/metrics/clear、Up/Down 历史召回与严格 0 FPS 静止光标。",
        when_to_use: WHEN_TERM,
        keywords: "terminal console ansi command history 0fps ide",
    },
    ComponentMeta {
        slug: "dev-diagnostics",
        en: "DiagnosticsPanel",
        zh: "问题诊断面板",
        category: "devtools",
        version_tag: Some("New"),
        summary: "按文件分组折叠的问题诊断列表（别名 ProblemsList），支持 Error/Warning/Info 分级过滤、搜索、规则码与点击跳转到文件/行号。",
        when_to_use: WHEN_DIAG,
        keywords: "diagnostics problems list errors warnings info jump file line",
    },
];

pub fn is_devtools_slug(slug: &str) -> bool {
    find_devtools_meta(slug).is_some()
}

pub fn find_devtools_meta(slug: &str) -> Option<&'static ComponentMeta> {
    DEVTOOLS_SUITES.iter().find(|m| m.slug == slug)
}

pub fn render_devtools_doc(slug: &str, s: &GalleryState, cx: &UiCtx) -> El {
    let meta = find_devtools_meta(slug).unwrap_or(&DEVTOOLS_SUITES[0]);
    match meta.slug {
        "dev-workbench" => workbench_doc::render(meta, s, cx),
        "dev-diff-viewer" => components_doc::render_diff_viewer(meta, s, cx),
        "dev-log-viewer" => components_doc::render_log_viewer(meta, s, cx),
        "dev-json-tree" => components_doc::render_json_tree(meta, s, cx),
        "dev-kv-editor" => components_doc::render_kv_editor(meta, s, cx),
        "dev-kanban" => components_doc::render_kanban(meta, s, cx),
        "dev-file-tree" => components_doc::render_file_tree(meta, s, cx),
        "dev-terminal" => console_docs::render_terminal(meta, s, cx),
        _ => console_docs::render_diagnostics(meta, s, cx),
    }
}
