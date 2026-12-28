# Agent Note: Markdown 分段渲染管线、通用 BlockChrome 外框与开放式扩展架构

Status: implemented

## Problem

桌面与 AI 对话场景需要原生 GPU 渲染的富 Markdown 能力：覆盖 `Default`（`16px / 1.8 / 1.0 / 2.0`）与 `Chat`（`14px / 1.6 / 0.25 / 1.0`）两套排版密度、流式增量输出（避免未闭合围栏闪烁）、可折叠与可换行的代码和 diff 卡片、GFM 表格 TSV 复制、GFM 5 类及自定义 `[!TAG]` Alert、`<details>` 与 AI 自定义块标签（如 `<antThinking>`、`<antArtifact>`）、嵌套交互式任务勾选、LaTeX 数学公式、嵌入式 Mermaid 图表、脚注与 AI 引用卡片以及图片缩放灯箱。

若直接在视图层拼装渲染逻辑，会破坏 `antd-rune` 的多条核心不变量：引入 `thread_local!` 导致多实例状态串扰、依赖定时器复位复制态破坏 0-FPS 静态空闲、内外卡片边框叠加或半透明底色传入 diff 行混合引发暗亮色失真，以及默认 `()` 类型向下转型闭包在具名应用状态 `S` 下触发 panic。

## Decision

`Markdown` 与轻量预设 `SyntaxMarkdown` 归属 `crates/antd-desktop/src/markdown/`（作为 Tier-2 桌面组件经 `antd_rune::desktop` 导出），底层复用同源 `rune-kit-core`（workspace 启用 `markdown`、`syntax`、`mermaid`、`math` features），并在其外层叠加四层结构：

1. **围栏感知双阶段分段预处理器**（`crates/antd-desktop/src/markdown/segments.rs`）：第一阶段扫描围栏外内容，抽离脚注定义 `[^label]: ...` 与顶层 CommonMark 链接引用定义（`ref_defs_block`）；第二阶段将正文切分为 `DocSegment::{Markdown, Alert, Tag, Table}`，把 `ref_defs_block` 附回每个包含 `[` 的子段以保证跨段 `[text][ref]` 链接完整，并将行内代码跨度外的 `[^label]` 与 `[n]` 改写为内部锚点 `#__md_fn_{i}` / `#__md_cite_{n}`（配合 `link_pill` 渲染为圆角胶囊徽章）。同时 `extract_fence_infos` 将围栏 info string 中的 `title="..."` / `filename="..."` / `file="..."` 拆分为 `source_infos` 与 `diff_infos` 两组序号表，精确对齐 `rune-kit-core` 的 `next_source` 与 `next_diff` 计数。
2. **通用卡片外框 `BlockChrome`**（`crates/antd-desktop/src/markdown/block_chrome.rs`）：`code`、`diff`、禁用态 `mermaid`、自定义围栏及自定义块标签统一基于 `BlockChrome` 构建，支持 `BlockVariant::{Filled, Outlined, Borderless}` 与 `full_featured` 折叠头部或悬停浮层操作条两种形态。
3. **开放式子渲染器注册表 `MarkdownComponents`**（`crates/antd-desktop/src/markdown/extensions.rs`）：以 `Rc<RegistryInner>` 实现低成本克隆共享，提供 `fence_renderer`、`fence_placeholder`、`tag_renderer`、`alert_renderer`、`diagram_renderer`、`math_renderer`、`inline_math_renderer`、`code_actions_render`、`code_body_render` 钩子；`MarkdownTagCtx` 与 `MarkdownAlertCtx` 暴露 `render_inner` / `render_body` 支持嵌套 Markdown 递归渲染，递归深度上限为 `MAX_TAG_DEPTH = 8`。
4. **实例隔离状态与纯 Rust 宿主集成**（`crates/antd-desktop/src/markdown/{render,lightbox}.rs`）：表格复制态、代码块换行覆盖、`<details>` 展开态、任务勾选覆盖、灯箱缩放与平移状态以及容器测宽统一保存在 [WidgetStore](../../implemented/architecture/2026-12-15-scoped-widget-store-zero-thread-local.md) 的 `MarkdownUiState` 中；剪贴板复制统一通过 [DesktopHost](../../implemented/architecture/2026-12-15-pure-rust-desktop-host-and-native-host-feature.md)（`cx.host().request_write_clipboard(...)`）派发。

## 管线拓扑与关键不变量

- **单边框与不透明底色预合成**（`style.rs`、`block_chrome.rs`）：`build_markdown_style` 必须将内层 `code_block_border` 设为 `Color::TRANSPARENT`、`code_block_radius` 设为 `0.0`，由外层 `BlockChrome` 独占卡片边框、圆角与 `clip_rounded`；若内层同时绘框或切圆角，会出现双层边框。`resolve_block_surfaces` 必须通过 `alpha_over` 将 `color_fill_quaternary` 预合成为不透明 `opaque_code_fill`；若直接传入半透明填充色，`rune-kit-core` 的 `diff()` 执行 `Color { a: 1.0, ..s.code_block_fill }` 会将底色压成纯黑（亮色模式）或纯白（暗色模式）。
- **省略 `code_frame_key` 以保持外框响应性**（`render.rs`）：调用 `rune-kit-core::Markdown::code_frame` 与 `diff_frame` 时故意省略 `code_frame_key`，让 `BlockChrome` 直接响应 `WidgetStore`（复制、折叠、换行）及调用方自定义闭包；内层语法高亮 `code_card` 仍由 `rune-kit-core` 缓存。
- **零定时器复制反馈与 0-FPS 空闲**：`BlockChrome` 与表格浮动复制按钮在复制后切换为勾选态，仅在指针离开卡片（`on_hover_change_any` 收到 `!entered`，进入时调用 `tx.live_only()`）时复位 `copied_hash` / `copied_table`，不使用延时定时器。
- **流式未闭合 Mermaid 抑闪**：当 `fctx.streaming && fctx.open` 且 `complete_streaming_prefix(src)`（见 [Mermaid 流式渲染器](../../implemented/architecture/2026-12-23-plot-canvas-signal-engine-and-mermaid-renderer.md)）为空或尚未形成可绘前缀时，渲染器返回无过渡占位节点，防止空 Mermaid 头部条闪烁。
- **后台 LaTeX 客户端生命周期**：`SharedMathClient` 包装 `!Clone` 的 `rune_kit_core::math::Client`，存放在 `WidgetStore` 的受保护作用域 `__markdown_math`（`store.preserve_scope`），零 `thread_local!`。宿主通过 `Markdown::attach_waker` 绑定窗口唤醒器，并在事件循环中调用 `Markdown::tick` 轮询完成状态。
- **嵌套任务列表与泛型状态回调**：`interactive_tasks<S>` 将 `(seg_tag, byte_offset) -> bool` 写入 `WidgetStore`，并通过 `InputTransform` 重写 `[ ]`/`[x]`，使 `<details>`、Alert 与自定义标签内部的复选框均可交互。`on_link<S>`、`on_task<S>`、`interactive_tasks<S>` 均以应用状态 `S` 参数化，绝不挂载默认 `()` 桩闭包，避免具名状态应用触发 Rune `downcast::<()>()` panic。
- **离线媒体缓存与灯箱约束**（`lightbox.rs`）：`MarkdownMediaCache` 按自定义 `image_resolver`、`data:image/*`（base64 与百分号编码）、本地文件路径的顺序解析图片，对 `http://`、`https://`、`blob:`、`//` 直接返回 `None`（不发起隐式网络请求），缓存条目上限为 `MAX_CACHE_ENTRIES = 128`。灯箱模态通过 [UiCtx](../../implemented/architecture/2026-12-15-uictx-overlay-collector-and-memo-replay.md)（`cx.push_modal`）发射，遵循 [无边框窗口顶距透传](../../implemented/architecture/2026-12-16-frameless-window-chrome-and-top-inset.md)（`cx.titlebar_top_inset()`），支持滚轮缩放、1:1 拖拽平移、`Escape` 取消拖拽回滚，以及关闭后通过 `focus_return` 还原触发点焦点。

## Alternatives considered

- **全自研 CommonMark/GFM 解析与排版引擎（不引入 `rune-kit-core`）** — 最强论据是完全掌握 AST、行内选区、语法高亮与流式状态机，免去预处理器分段和对齐 `next_source`/`next_diff` 计数。否决原因：重复实现 CommonMark/GFM 规范、语法高亮、diff 行着色、流式 reveal 与后台 LaTeX 光栅化投入高且易产生排版回归；同源 `rune-kit-core` 已原生适配 Rune 渲染树，在其上构建分段预处理与外框适配的工程代价更低。
- **分叉上游 `rune-kit-core` 直接内置 Alerts、XML 块标签与表格复制** — 最强论据是单次 AST 解析即可处理全部块级语法，省去 `segments.rs` 的围栏扫描、链接引用提升与跨段键名拼装。否决原因：workspace 通过固定 git rev 依赖上游 `rune-kit-core`；把 Ant 主题 Alert、AI `<antThinking>`/`<antArtifact>` 标签、`DesktopLocale` 文案与 `WidgetStore` 状态硬耦合进通用内核会产生持续 fork 维护负担，且破坏与 `UiCtx` / `PartModifiers` 的组合方式。
- **沿用 `rune-kit-core` 原生代码块外框，各类块各自绘制卡片样式（不抽 `BlockChrome`）** — 最强论据是外框封装层更薄，可直接传递 `code_frame_key` 获得外框级缓存。否决原因：原生边框叠加外层容器会产生双边框，半透明填充色传入 `diff()` 会造成暗/亮色失真，且 `code`、`diff`、禁用态 `mermaid`、自定义围栏与自定义标签在头部布局、折叠交互及复制反馈上会分裂为多套实现。

## Consequences

- **收益**：在 `antd-desktop` 提供纯 Rust、零 WebView/JS 依赖的富 Markdown 与流式渲染器；所有块级卡片共享统一的 `BlockChrome` 外观与无障碍交互；严格保持零 `thread_local!`、0-FPS 静态空闲与 `WidgetStore` 实例隔离；业务侧可通过 `MarkdownComponents` 与 `PartModifiers<MarkdownPart>` 扩展渲染逻辑而无需修改库代码。
- **代价与已知上限**：
  - `segments.rs` 依赖与 `rune-kit-core` 一致的 `next_source` / `next_diff` 围栏序号分类；升级 `rune-kit-core` 若调整上游计数器归类规则，必须同步核对 `extract_fence_infos`。
  - 省略 `code_frame_key` 使每次渲染均重建轻量 `BlockChrome` 外框（内层高亮文本卡仍走缓存）；若出现包含数百个代码块的超大文档构建瓶颈，应向 `code_frame_key` 注入 `BlockChromeUiState` 摘要哈希。
  - 行级预扫描仅面向常规顶层块语法，嵌套标签深度超过 `MAX_TAG_DEPTH = 8` 时降级为可选纯文本；若后续需要任意深度嵌套或复杂跨块 Markdown 语法，需重访迁移至统一 AST 预处理层。
  - `__markdown_math` 通过 `preserve_scope` 常驻 `WidgetStore` 以复用后台 LaTeX 线程，卸载全部 Markdown 实例后 `WidgetStore` 仍保留 `1` 条受保护记录（测试断言 `assert_store_gc_clean(1)`）。

## Verification

- 单元测试：`cargo test --profile test-quick -p antd-desktop markdown --lib`（覆盖 `MarkdownTypography` 变体参数、`data:image/*` base64 与百分号解码、`pretty_language_name` / `format_block_title` 与分段边界）。
- 端到端无头测试：`cargo test --profile test-quick -p antd-rune --test markdown_e2e --features testing`（`crates/antd-rune/tests/markdown_e2e.rs`，7 个集成测试，覆盖 8-way Light/Dark × Standard/IdeDense × en-US/zh-CN 矩阵与 0-FPS 空闲、`BlockChrome` 复制/指针离开复位/换行/折叠与零粘滞焦点、5 类 Alert + `<details>` 嵌套任务列表勾选 + 表格 TSV 复制、`MarkdownComponents` 自定义标签/Alert/fence 回退/流式未闭合标签、流式与 `theme.motion = false` 收敛、引用/脚注/链接与 `SyntaxMarkdown`、以及内联 SVG 灯箱缩放/平移 `Escape` 回滚/焦点还原与 `assert_store_gc_clean(1)`）。
- 当前验证缺口：上述两项均依赖编译 `antd-desktop`，在 `[profile.test]`（`rustc` 内存达 13.8 GB）、`--profile test-quick`（>180s 且内存达 9.8 GB）与 `--profile dev`（>90s 未完成编译）下均因编译资源开销中止，尚未取得实跑通过结果；需在资源充足或定位 `antd-desktop` 编译热点后补跑归档。
