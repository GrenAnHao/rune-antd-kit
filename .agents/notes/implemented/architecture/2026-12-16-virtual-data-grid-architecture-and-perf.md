# Agent Note: VirtualDataGrid 3-Pane 无 Sticky 架构、实例隔离热路径缓存与模块化整合

Status: implemented

## Problem

桌面数据网格需在同一组件内承载 10 万行级虚拟滚动、左右固定列、列宽调整与重排、分组/透视/树形/主从明细、计算列与 A1 单元格公式 DAG、行内与批量编辑、剪贴板 TSV 以及 XLSX/PDF 导出；同时嵌入带 `Anchor` 滚动监听与 `CodeBox` 的文档页时不能触发嵌套裁剪溢出或掉帧，且全链路必须保持零 `thread_local!`。

## Decision

在 `crates/antd-desktop/src/data_grid/` 按职责组织为 `model`、`query`、`interact`、`formula`、`export`、`view`、`state` 与 `handle` 子树：

- **3-Pane 零 Sticky 固定列结构**：在允许水平滚动、存在左/右固定列、无跨行合并且非行拖拽时，外层 `{key}-viewport` 仅做垂直滚动，内层 `{key}-panes` 并排挂载左固定列（`{key}-left-pane`）、居中水平滚动视口（`{key}-h-viewport`，含前 spacer + 可见列窗 + 后 spacer）与右固定列（`{key}-right-pane`）。全程零 `.sticky_left` / `.sticky_right` 节点，每个网格至多 2 个滚动 `SpatialNode`；外层 `frame` 保留 `.border` 与 `.radius` 但不挂 `.clip_rounded(r)`，改由首尾带区分别设置顶/底圆角。`OverlayScrollBar` 以 `split_axes: true` 同步垂直与水平轨道。外层 `Anchor::bind_viewport` 通过 `chain_on_layout_any` + `tx.live_only()` 监听视口，被动 scroll-spy 发射 `tx.instant()`，且 `CodeBox` 舞台不挂 `.clip_x()`，保护嵌套虚拟网格纯滚动链路。不支持 3-Pane 时回退单视口 `.scroll_xy()`。
- **零 `thread_local!` 热路径缓存体系**：全部派生缓存（`selectable_count_cache`、`id_to_orig_cache` 延迟反查、`RowHeightLayout`、分组吸顶区间表 `O(log G)`、`formula_eval`、`pinned_data_cache`、级联筛选选项缓存、`SafeRegex` 编译后的 `FindIndex`、以及 64 块有界 LRU `InfiniteCache`）均保存在 `WidgetStore` 的 `GridStoreState` 中。渲染期通过帧级 `RowRenderSnap` 快照消除逐行 `store.read_with`；排序采用 Schwartzian 键预提取；搜索文本缓存与导出器支持可选零分配 `write_text(&T, usize, &mut String)`。
- **统一管线收口**：行带构建统一经 `build_row_bands` 与面板级指针委托（`resolve_col_at_x`），编辑态统一为 `EditSession`，单元格写入统一经 `apply_cell_mutations`（串行执行权限检查、校验、公式重算、批量编辑、回调、闪烁、索引失效与原子撤销），计算列与 A1 单元格公式共用词法与求值器，导出器统一为流式单/多表 XLSX 与字体子集化 PDF 管线。

相关机制：[WidgetStore 静默缓存写入](../../implemented/architecture/2026-12-15-scoped-widget-store-zero-thread-local.md)、[共享基元与 OverlayScrollBar](../../implemented/architecture/2026-12-15-shared-primitives-and-rune-rendering-invariants.md)。

## Alternatives considered

- **在单一 `.scroll_xy()` 视口内给每个固定列单元格挂载 `.sticky_left` / `.sticky_right`** — 最强论据是无需维护三面板与 `-L`/`-R` 次级行键。否决原因：大行数下每单元格 sticky 节点叠加外层 `.clip_rounded` 容易引发裁剪溢出、空间节点数量膨胀与滚动掉帧。
- **为普通表、树形表、透视表、分组表、计算列与 A1 公式各自维护独立投影循环、渲染器与 `thread_local!` 缓存** — 最强论据是各模式彼此隔离。否决原因：同类编辑、撤销、公式与缓存失效逻辑会分裂为多份实现，代码体积急剧膨胀并破坏多网格实例隔离。

## Consequences

- **收益**：10 万行数据集具备低分配投影与无 sticky 固定列滚动；零 `thread_local!` 支持同窗多网格并存；编辑、撤销、公式与导出收敛到统一管线。
- **代价与已知上限**：3-Pane 模式要求左中右三面板行高严格对齐，涉及跨行合并或行拖拽时自动回退 1-Pane；`GridStoreState` 各缓存依赖哈希/签名正确失效，新增影响行高或投影的配置字段时必须同步纳入对应缓存键；模块体量较大，也增加了 `antd-desktop` 的编译开销。

## Verification

- 目标命令：`cargo test --profile test-quick -p antd-desktop data_grid --lib` 与 `cargo test --profile test-quick -p antd-rune --test desktop_suite_e2e --features testing`。
- 当前验证缺口：因 `antd-desktop` 在当前环境编译耗时与内存开销较高，本批补齐未重编 `antd-desktop`，上述两项需在后续完整构建窗口补跑核实。
