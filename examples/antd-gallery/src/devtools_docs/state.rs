//! Shared fixtures, IDE workspace layout tree, and state transitions for the
//! **Dev Workbench** showcase group (`dev-*`, 9 routes).

use std::rc::Rc;

use antd_rune::devtools::{
    DiagnosticItem, DiagnosticSeverity, FileTreeNode, GitFileStatus, KanbanCard, KanbanColumn,
    KanbanPriority, KeyValueRow, LogDataSource, detect_language_from_name,
    generate_demo_log_entry,
};
use antd_rune::desktop::{DockTabState, SplitAxis, WorkspaceNode};
use rune::TextEdit;
use serde_json::{Value, json};

pub const DEMO_LOG_COUNT: usize = 100_000;

/// Active view selected in the flagship `Dev Workbench` left Activity Bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ActivitySection {
    #[default]
    Explorer,
    Search,
    Git,
    Env,
    Kanban,
}

/// Content mode backing a file inside the flagship IDE editor group.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WorkspaceFileKind {
    CodeDiff,
    Json,
    Env,
    Kanban,
}

/// Simulated repository file mounted in `Dev Workbench`.
#[derive(Clone, Debug)]
pub struct WorkspaceFile {
    pub path: String,
    pub name: String,
    pub old_content: String,
    pub new_content: String,
    pub dirty: bool,
    pub git_status: Option<GitFileStatus>,
    pub language: &'static str,
    pub kind: WorkspaceFileKind,
}

#[derive(Clone, Debug)]
pub struct DevtoolsShowcaseState {
    pub activity: ActivitySection,
    pub workspace_layout: WorkspaceNode,
    pub file_tree: Vec<FileTreeNode>,
    pub files: Vec<WorkspaceFile>,
    pub diagnostics: Vec<DiagnosticItem>,
    pub global_search: TextEdit,
    pub selected_file: String,
    pub cursor_line: usize,
    pub cursor_col: usize,
    pub highlighted_diag_line: Option<usize>,
    pub editor_source_view: bool,
    pub kv_rows: Vec<KeyValueRow>,
    pub kanban_cols: Vec<KanbanColumn>,
    pub json_value: Value,
    pub kanban_default_selected_card: Option<String>,
}

impl Default for DevtoolsShowcaseState {
    fn default() -> Self {
        let initial_file = "crates/antd-desktop/src/devtools/diff_viewer/render.rs";
        let editor_tabs = vec![
            DockTabState::new(initial_file, "render.rs").closable(true),
            DockTabState::new("config/telemetry.json", "telemetry.json").closable(true),
            DockTabState::new(".env.production", ".env.production").closable(true),
            DockTabState::new("sprint11.kanban", "sprint11.kanban").closable(true),
        ];
        let bottom_tabs = vec![
            DockTabState::new("term", "Terminal").closable(false),
            DockTabState::new("logs", "Logs 100k").closable(false),
            DockTabState::new("problems", "Problems").closable(false),
            DockTabState::new("output", "Output").closable(false),
        ];
        let workspace_layout = WorkspaceNode::split(
            "wb-horiz",
            SplitAxis::Horizontal,
            vec![
                WorkspaceNode::dock(
                    "wb-sidebar",
                    vec![DockTabState::new("sidebar-view", "Explorer").closable(false)],
                ),
                WorkspaceNode::split(
                    "wb-vert",
                    SplitAxis::Vertical,
                    vec![
                        WorkspaceNode::dock("wb-editor", editor_tabs)
                            .with_active_tab(initial_file),
                        WorkspaceNode::dock("wb-bottom", bottom_tabs).with_active_tab("term"),
                    ],
                )
                .with_ratios(vec![0.57, 0.43])
                .with_min_sizes(vec![200.0, 145.0])
                .with_collapsible(vec![false, true]),
            ],
        )
        .with_ratios(vec![0.275, 0.725])
        .with_min_sizes(vec![220.0, 420.0])
        .with_collapsible(vec![true, false]);

        Self {
            activity: ActivitySection::Explorer,
            workspace_layout,
            file_tree: demo_file_tree(),
            files: demo_workspace_files(),
            diagnostics: demo_diagnostics(),
            global_search: TextEdit::default(),
            selected_file: initial_file.into(),
            cursor_line: 14,
            cursor_col: 12,
            highlighted_diag_line: None,
            editor_source_view: false,
            kv_rows: demo_kv_rows(),
            kanban_cols: demo_kanban_columns(false),
            json_value: demo_json_payload(),
            kanban_default_selected_card: None,
        }
    }
}

impl DevtoolsShowcaseState {
    pub fn file_by_path(&self, path: &str) -> Option<&WorkspaceFile> {
        self.files.iter().find(|f| f.path == path)
    }

    pub fn open_file(&mut self, path: &str, line: Option<usize>) {
        let Some(file) = self.files.iter().find(|f| f.path == path) else {
            return;
        };
        let fname = file.name.clone();
        self.selected_file = path.to_owned();
        if let Some(ln) = line {
            self.cursor_line = ln.max(1);
            self.cursor_col = 1;
            self.highlighted_diag_line = Some(ln.max(1));
            if file.kind == WorkspaceFileKind::CodeDiff {
                self.editor_source_view = true;
            }
        } else {
            self.highlighted_diag_line = None;
        }

        if let Some(WorkspaceNode::Dock {
            tabs, active_tab, ..
        }) = self.workspace_layout.find_mut("wb-editor")
        {
            if !tabs.iter().any(|t| t.id == path) {
                tabs.push(DockTabState::new(path, fname).closable(true));
            }
            *active_tab = path.to_owned();
        }
    }

    pub fn select_activity(&mut self, act: ActivitySection) {
        self.activity = act;
        if let Some(WorkspaceNode::Split { collapsed, .. }) =
            self.workspace_layout.find_mut("wb-horiz")
            && let Some(first) = collapsed.first_mut()
        {
            *first = false;
        }
    }

    pub fn activate_bottom_tab(&mut self, tab_id: &str) {
        if let Some(WorkspaceNode::Split { collapsed, .. }) =
            self.workspace_layout.find_mut("wb-vert")
            && let Some(second) = collapsed.get_mut(1)
        {
            *second = false;
        }
        if let Some(WorkspaceNode::Dock {
            tabs, active_tab, ..
        }) = self.workspace_layout.find_mut("wb-bottom")
            && tabs.iter().any(|t| t.id == tab_id)
        {
            *active_tab = tab_id.to_owned();
        }
    }

    pub fn sync_workspace_layout(&mut self, mut next: WorkspaceNode) {
        if let Some(WorkspaceNode::Dock { active_tab, .. }) = next.find("wb-editor")
            && !active_tab.is_empty()
            && self.files.iter().any(|f| f.path == *active_tab)
        {
            self.selected_file = active_tab.clone();
        }
        // Keep bottom panel tabs anchored so they cannot accidentally vanish
        if let Some(WorkspaceNode::Dock { tabs, .. }) = next.find_mut("wb-bottom") {
            for t in tabs {
                t.closable = false;
            }
        }
        self.workspace_layout = next;
    }
}

pub fn demo_log_source_100k() -> LogDataSource {
    LogDataSource::Indexed {
        len: DEMO_LOG_COUNT,
        version: 1,
        get: Rc::new(generate_demo_log_entry),
    }
}

pub fn demo_diff_pair() -> (&'static str, &'static str) {
    let old = "\
use std::time::Duration;

pub struct TrendConfig {
    pub title: String,
    pub sample_rate_hz: f64,
    pub frozen: bool,
    pub window_samples: usize,
    pub show_grid: bool,
    pub line_width: f32,
}

impl Default for TrendConfig {
    fn default() -> Self {
        Self {
            title: \"Process Trend\".into(),
            sample_rate_hz: 10.0,
            frozen: true,
            window_samples: 240,
            show_grid: true,
            line_width: 1.5,
        }
    }
}

pub fn frame_interval(hz: f64) -> Duration {
    Duration::from_secs_f64((1.0 / hz).max(0.016))
}
";
    let new = "\
use std::time::Duration;

pub struct TrendConfig {
    pub title: String,
    pub sample_rate_hz: f64,
    pub frozen: bool,
    pub window_samples: usize,
    pub show_grid: bool,
    pub line_width: f32,
    pub syntax_theme: &'static str,
    pub ignore_whitespace: bool,
}

impl Default for TrendConfig {
    fn default() -> Self {
        Self {
            title: \"Process Trend\".into(),
            sample_rate_hz: 20.0,
            frozen: true,
            window_samples: 320,
            show_grid: true,
            line_width: 1.85,
            syntax_theme: \"dark-dimmed\",
            ignore_whitespace: false,
        }
    }
}

pub fn frame_interval(hz: f64) -> Duration {
    Duration::from_secs_f64((1.0 / hz.max(1.0)).max(0.008))
}
";
    (old, new)
}

pub fn demo_workspace_files() -> Vec<WorkspaceFile> {
    let (diff_old, diff_new) = demo_diff_pair();
    let log_old = "\
pub struct LogViewerConfig {
    pub row_height: f32,
    pub max_rows: usize,
    pub ansi_colors: bool,
}

pub fn filter_matches(line: &str, query: &str) -> bool {
    line.to_ascii_lowercase().contains(&query.to_ascii_lowercase())
}
";
    let log_new = "\
pub struct LogViewerConfig {
    pub row_height: f32,
    pub max_rows: usize,
    pub ansi_colors: bool,
    pub regex_mode: bool,
    pub case_sensitive: bool,
}

pub fn filter_matches(line: &str, query: &str, case_sensitive: bool) -> bool {
    if case_sensitive {
        line.contains(query)
    } else {
        line.to_ascii_lowercase().contains(&query.to_ascii_lowercase())
    }
}
";
    let canvas_src = "\
pub struct Viewport {
    pub pan_x: f32,
    pub pan_y: f32,
    pub zoom: f32,
}

impl Viewport {
    pub fn fit_bounds(width: f32, height: f32) -> Self {
        Self { pan_x: width * 0.5, pan_y: height * 0.5, zoom: 1.0 }
    }
}
";
    let cargo_old = "\
[package]
name = \"antd-desktop\"
version = \"1.0.0\"
edition = \"2024\"
";
    let cargo_new = "\
[package]
name = \"antd-desktop\"
version = \"1.0.0\"
edition = \"2024\"
description = \"Native desktop IDE & productivity widgets for antd-rune\"
";
    let wgsl_src = "\
@fragment
fn fs_arc(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let dist = length(uv - vec2<f32>(0.5, 0.5));
    let alpha = smoothstep(0.48, 0.46, dist);
    return vec4<f32>(0.09, 0.47, 1.0, alpha);
}
";
    let mk = |path: &str,
              name: &str,
              old_c: &str,
              new_c: &str,
              dirty: bool,
              git: Option<GitFileStatus>,
              kind: WorkspaceFileKind| WorkspaceFile {
        path: path.into(),
        name: name.into(),
        old_content: old_c.into(),
        new_content: new_c.into(),
        dirty,
        git_status: git,
        language: detect_language_from_name(name),
        kind,
    };

    vec![
        mk(
            "crates/antd-desktop/src/devtools/diff_viewer/render.rs",
            "render.rs",
            diff_old,
            diff_new,
            true,
            Some(GitFileStatus::Modified),
            WorkspaceFileKind::CodeDiff,
        ),
        mk(
            "crates/antd-desktop/src/devtools/log_viewer/render.rs",
            "log_render.rs",
            log_old,
            log_new,
            false,
            Some(GitFileStatus::Modified),
            WorkspaceFileKind::CodeDiff,
        ),
        mk(
            "crates/antd-desktop/src/node_graph/canvas.rs",
            "canvas.rs",
            canvas_src,
            canvas_src,
            false,
            Some(GitFileStatus::Added),
            WorkspaceFileKind::CodeDiff,
        ),
        mk(
            "Cargo.toml",
            "Cargo.toml",
            cargo_old,
            cargo_new,
            false,
            Some(GitFileStatus::Modified),
            WorkspaceFileKind::CodeDiff,
        ),
        mk(
            "config/telemetry.json",
            "telemetry.json",
            "",
            "",
            false,
            Some(GitFileStatus::Untracked),
            WorkspaceFileKind::Json,
        ),
        mk(
            ".env.production",
            ".env.production",
            "",
            "",
            true,
            Some(GitFileStatus::Modified),
            WorkspaceFileKind::Env,
        ),
        mk(
            "sprint11.kanban",
            "sprint11.kanban",
            "",
            "",
            false,
            Some(GitFileStatus::Added),
            WorkspaceFileKind::Kanban,
        ),
        mk(
            "shaders/arc.wgsl",
            "arc.wgsl",
            wgsl_src,
            wgsl_src,
            false,
            None,
            WorkspaceFileKind::CodeDiff,
        ),
    ]
}

pub fn demo_diagnostics() -> Vec<DiagnosticItem> {
    vec![
        DiagnosticItem::new(
            "d1",
            "crates/antd-desktop/src/devtools/diff_viewer/render.rs",
            14,
            9,
            DiagnosticSeverity::Warning,
            "clippy::float_cmp",
            "Avoid exact floating-point equality when checking line ratio thresholds",
        ),
        DiagnosticItem::new(
            "d2",
            "crates/antd-desktop/src/devtools/diff_viewer/render.rs",
            22,
            17,
            DiagnosticSeverity::Info,
            "antd::perf",
            "Hatched filler spacer uses static Shape view_box cache (0 FPS idle)",
        ),
        DiagnosticItem::new(
            "d3",
            "crates/antd-desktop/src/devtools/log_viewer/render.rs",
            11,
            5,
            DiagnosticSeverity::Error,
            "E0308",
            "Sample diagnostic: mismatched filter return signature during refactor",
        ),
        DiagnosticItem::new(
            "d4",
            "crates/antd-desktop/src/node_graph/canvas.rs",
            8,
            12,
            DiagnosticSeverity::Warning,
            "dead_code",
            "Sample diagnostic: helper `fit_bounds` is ready for toolbar action",
        ),
        DiagnosticItem::new(
            "d5",
            "Cargo.toml",
            5,
            1,
            DiagnosticSeverity::Info,
            "workspace::meta",
            "Crate metadata synced with Ant Design Rune v1.0.0 workspace manifest",
        ),
    ]
}

pub fn demo_json_payload() -> Value {
    json!({
        "service": "antd-rune-gateway",
        "version": env!("CARGO_PKG_VERSION"),
        "healthy": true,
        "latency_ms": {
            "p50": 4.2,
            "p95": 11.8,
            "p99": 18.4
        },
        "features": ["charts", "devtools", "node-graph", "industrial"],
        "gpu": {
            "backend": "DX12",
            "idle_fps": 0,
            "prewarmed_shaders": 2,
            "fallback": null
        },
        "nodes": [
            { "id": "hz-01", "load": 0.42, "active": true },
            { "id": "sh-02", "load": 0.67, "active": true },
            { "id": "us-w1", "load": 0.19, "active": false }
        ]
    })
}

pub fn demo_kv_rows() -> Vec<KeyValueRow> {
    vec![
        KeyValueRow::new("r1", "APP_ENV", "production"),
        KeyValueRow::new("r2", "LOG_LEVEL", "info"),
        KeyValueRow::new("r3", "API_TOKEN", "sk-demo-9f8a7b6c5d4e").secret(true),
        KeyValueRow::new("r4", "LOG_LEVEL", "debug"),
        KeyValueRow::new("r5", "METRICS_ADDR", "127.0.0.1:9090").enabled(false),
    ]
}

pub fn demo_kanban_columns(is_zh: bool) -> Vec<KanbanColumn> {
    vec![
        KanbanColumn::new(
            "todo",
            if is_zh { "待办" } else { "To Do" },
            vec![
                KanbanCard::new(
                    "t1",
                    if is_zh {
                        "补齐 PieDonut 回退测试"
                    } else {
                        "Verify PieDonut fallback"
                    },
                )
                .description(if is_zh {
                    "核验零值空态与蜘蛛标签防碰撞在 Light/Dark 下的表现。"
                } else {
                    "Verify zero-value empty ring and spider-label collision handling across Light/Dark."
                })
                .priority(KanbanPriority::High)
                .assignee("AL")
                .tag("Charts"),
                KanbanCard::new(
                    "t2",
                    if is_zh {
                        "梳理快捷键表文档"
                    } else {
                        "Audit shortcut docs"
                    },
                )
                .description(if is_zh {
                    "同步 Terminal Up/Down 与 FileTree F2 重命名提示。"
                } else {
                    "Document Terminal Up/Down history recall and FileTree F2 inline rename."
                })
                .priority(KanbanPriority::Low)
                .assignee("BY")
                .tag("Docs"),
            ],
        ),
        KanbanColumn::new(
            "doing",
            if is_zh { "进行中" } else { "In Progress" },
            vec![
                KanbanCard::new(
                    "t3",
                    if is_zh {
                        "优化 100k 日志过滤缓存"
                    } else {
                        "Tune 100k log filter cache"
                    },
                )
                .description(if is_zh {
                    "基于 1-byte/行 LogLevelIndex 加速级别位掩码与 SafeRegex 过滤，确保默认暂停严格 0 FPS。"
                } else {
                    "Accelerate bitmask + SafeRegex queries via 1-byte/row LogLevelIndex while idling at strict 0 FPS."
                })
                .priority(KanbanPriority::Urgent)
                .assignee("CX")
                .tag("Perf"),
                KanbanCard::new(
                    "t4",
                    if is_zh {
                        "联调节点画布贝塞尔连线"
                    } else {
                        "Polish Bezier flow edges"
                    },
                )
                .priority(KanbanPriority::Medium)
                .assignee("DW")
                .tag("Graph"),
                KanbanCard::new(
                    "t5",
                    if is_zh {
                        "检查暗黑模式 AA 对比度"
                    } else {
                        "Dark-mode AA audit"
                    },
                )
                .priority(KanbanPriority::High)
                .assignee("EL")
                .tag("A11y"),
            ],
        )
        .wip_limit(2),
        KanbanColumn::new(
            "done",
            if is_zh { "已完成" } else { "Done" },
            vec![
                KanbanCard::new(
                    "t6",
                    if is_zh {
                        "修复急停按钮中文文案"
                    } else {
                        "Fix EStop zh-CN label"
                    },
                )
                .priority(KanbanPriority::Medium)
                .assignee("AL")
                .tag("SCADA"),
            ],
        ),
    ]
}

pub fn demo_file_tree() -> Vec<FileTreeNode> {
    vec![
        FileTreeNode::dir(
            "crates",
            "crates",
            vec![FileTreeNode::dir(
                "crates/antd-desktop/src",
                "antd-desktop/src",
                vec![
                    FileTreeNode::dir(
                        "crates/antd-desktop/src/devtools",
                        "devtools",
                        vec![
                            FileTreeNode::file(
                                "crates/antd-desktop/src/devtools/diff_viewer/render.rs",
                                "diff_viewer/render.rs",
                            )
                            .git(GitFileStatus::Modified),
                            FileTreeNode::file(
                                "crates/antd-desktop/src/devtools/log_viewer/render.rs",
                                "log_viewer/render.rs",
                            )
                            .git(GitFileStatus::Modified),
                        ],
                    ),
                    FileTreeNode::dir(
                        "crates/antd-desktop/src/node_graph",
                        "node_graph",
                        vec![
                            FileTreeNode::file(
                                "crates/antd-desktop/src/node_graph/canvas.rs",
                                "canvas.rs",
                            )
                            .git(GitFileStatus::Added),
                        ],
                    ),
                ],
            )],
        ),
        FileTreeNode::file("Cargo.toml", "Cargo.toml").git(GitFileStatus::Modified),
        FileTreeNode::file("config/telemetry.json", "telemetry.json").git(GitFileStatus::Untracked),
        FileTreeNode::file(".env.production", ".env.production").git(GitFileStatus::Modified),
        FileTreeNode::file("sprint11.kanban", "sprint11.kanban").git(GitFileStatus::Added),
        FileTreeNode::file("shaders/arc.wgsl", "arc.wgsl"),
    ]
}
