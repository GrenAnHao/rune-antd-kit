# Proposal

## Why

当前 `VirtualDataGrid` 已通过 54 个平铺源码文件实现了面向十万行数据集的基础虚拟滚动、多列排序、浮动筛选、二维框选、填充柄、行分组聚合、树形行、主从展开、公式列、批注、查找、静态透视工具、图表与导出等能力。但对照平台无关的 **AG Grid 完整表格/数据网格语义** 逐项审计后，仍存在以下结构性与语义缺口：

- **选区主键不稳**：行选择内部依赖易变的 `orig_idx: usize`，在行增删、排序、过滤及跨页操作时容易发生选区漂移，也缺少 `selectAll` 作用域与树/组级联勾选语义。
- **值读写管线耦合**：展示、排序、过滤、聚合与复制共用字符串化的 `cell_text`（外加可选 `numeric_value`），缺少统一的 `GridCellValue` / `GridCellDataType` 自动推断、`value_getter / value_formatter / value_parser / value_setter / key_creator / equals` 分层以及全局 `GridDefaultColDef`。
- **数据装载与更新模型不全**：缺少原子增量事务（`apply_transaction` / 异步合批队列）以及推送式 `ViewportRowModel` 数据源。
- **布局几何与冻结能力缺失**：数据行仅支持统一固定行高（缺少 `get_row_height`、`wrap_text + auto_height`、动态 `detail_height_fn` 与 `is_row_master`）；缺少表体动态 `col_span` / `row_span`、通用 `is_full_width_row`、交互式数据行冻结（`enable_row_pinning` / `is_row_pinned`）、滚动吸顶分组头（`group_row_sticky`）、列锁（`lock_position` / `lock_pinned` / `suppress_movable`）与公开滚动定位 API（`ensure_row_visible` / `ensure_column_visible`）。
- **分析与电子表格纵深不足**：透视仅为离线 `build_pivot` 函数（缺少表内实时 `Pivot Mode` 与多级 `pivot_columns`）；公式仅支持同行计算列（缺少单元格级跨行/区域引用 DAG 引擎、环检测、补全与引用高亮）；筛选缺少 `Date` 筛选、`!= / NotContains / EndsWith / IsBlank / IsNotBlank`、动态 Set Filter（自动提取唯一值 + 搜索 + 级联缩减）、外部筛选、快筛多词 AND/排除隐藏列/`get_quick_filter_text` 及可视化高级查询构建器 UI；查找缺少整词、线性时间安全正则、分组/固定行范围与服务端查找钩子。
- **导出、状态快照与扩展点不完整**：`pdf.rs` 会将非 ASCII/CJK 字符替换为 `?`；Excel 导出缺少多 Sheet、公式 `<f>`、批注与主从结构；`GridColumnState` 仅保存列布局与排序（缺少覆盖全表分析与交互态的 `GridState`）；右键/列菜单、状态栏与侧边工具栏缺少可扩展插槽与回调；编辑缺少细粒度 `(row, col)` `editable_fn`、`single_click_edit`、失焦策略开关、批量单格撤销与预校验、剪贴板转换钩子及行重排/批注撤销记录。
- **模块组织偏平**：`crates/antd-desktop/src/data_grid/` 当前平铺 54 个 `.rs` 文件，不符合 `AGENTS.md` 对大型复杂组件按语义子目录分组的约定。

由于当前处于开发阶段且用户已明确要求**全部范围（P0 + P1 + P2）**、**直接重构不留兼容垫片**、**行选区迁至稳定 `row_id` 主键**、**PDF 采用方案 A（零依赖纯 Rust 子集化）**以及**按 `AGENTS.md` 重组语义子目录**，本变更一次性规划完整的架构与行为契约。

## What Changes

1. **语义化子目录重构（`AGENTS.md`）**
   - 将 `crates/antd-desktop/src/data_grid/` 的 54 个平铺源码文件及新增模块重组为 `model/`、`query/`、`interact/`、`formula/`、`export/`、`view/` 六大语义子目录与顶层薄装配入口（`mod.rs`、`builder.rs`、`types.rs`、`state.rs`、`state_snapshot.rs`、`layout_sync.rs`、`macros.rs`、`tests/`），通过顶层 `pub use` 维持清晰的包级导出面。
2. **值管线解耦、数据类型系统与全局默认列配置（直接重构，无兼容垫片）**
   - 引入 `GridCellValue`、`GridCellDataType`（含 `Auto` 采样自动推断）、`value_getter`、`value_formatter`、`value_parser`、`value_setter`、`key_creator`、`equals` 与 `GridDefaultColDef`。
   - 排序升级为完整多列回调 `on_sort(&[GridSortState])`，补齐 `sorting_order`、`nulls_order`（`First` / `Last`）、`sort_case_sensitive`、`post_sort_rows` 与列锁（`lock_position` / `lock_pinned` / `suppress_movable`）。
3. **稳定 `row_id` 主键选区、增量事务与 `ViewportRowModel`**
   - 行选区内部全面迁至稳定 `row_id` 主键集合（`BTreeSet<String>` + `anchor_id`），回调统一输出 `GridSelectionSnapshot`（含 `selected_ids`、`selected_indices`、`active_cell`）。
   - 新增 `GridSelectAllScope::{All, Filtered, CurrentPage}` 与 `GridGroupSelects::{SelfOnly, Descendants, FilteredDescendants}` 三态级联勾选。
   - 新增 `GridTransaction`、`GridMutableRows`（`apply` 同步事务 + `apply_async` / `flush_async` 合批队列）与推送式 `GridViewportFeed`（`ViewportRowModel`）。
4. **动态行高、行列合并、通栏行、交互行冻结、吸顶分组头与编程式滚动**
   - 新增前缀和行高布局引擎 `RowHeightLayout`（统一固定行高时零分配），支持 `get_row_height`、`wrap_text + auto_height`、动态 `detail_height_fn` 与 `is_row_master`。
   - 支持表体动态 `col_span`（分区内不跨固定边界）与 `row_span`（显式或连续同值自动合并）、通用 `is_full_width_row`、`enable_row_pinning` / `is_row_pinned` 数据行冻结（含编辑与菜单钉住/取消）、`group_row_sticky` 滚动吸顶分组头、独立 `group_header_height` 与 `floating_filters_height`。
   - 暴露公开编程式滚动定位 API：`ensure_row_visible(target, align)` 与 `ensure_column_visible(col_id)`。
5. **完整筛选与查找、实时表内透视、高级分组/树表与拖拽**
   - 补全 `Date` 筛选与完整 `Text` / `Number` 操作符（`!=`、`NotContains`、`EndsWith`、`IsBlank`、`IsNotBlank`）、`GridBlankFilterPolicy`、动态 Set Filter（自动提取唯一值、迷你搜索、级联缩减与全选匹配项）、外部筛选（`is_external_filter_present` / `does_external_filter_pass`）、快筛多词 AND/排除隐藏列/`get_quick_filter_text` 与可视化 `AND / OR / NOT` 高级筛选构建器 UI。
   - 查找补齐整词匹配、零依赖线性时间无回溯安全正则（`query/regex_lite.rs`）、分组/汇总/固定行范围开关及服务端查找回调钩子。
   - 分组补齐 `SingleColumn` / `MultipleColumns` 展示形态与自动隐藏被分组源列、`group_hide_open_parents`、`remove_pivot_header_row_when_single_value`、自定义聚合函数 `agg_funcs` 及聚合值编辑回摊；升级为表内实时 `Pivot Mode` 与多级 `pivot_columns` 配合侧栏拖拽区。
   - 树表支持 `ParentId`、`DataPath`、`NestedChildren` 三种输入形态、祖先路径保留过滤、树节点拖拽重挂父节点；平铺表支持多行批量拖拽（`row_drag_multi_row`）与受管内部重排（`row_drag_managed`）。
6. **单元格公式 DAG、编辑策略与剪贴板/撤销增强**
   - 扩展 `formula/` 支持单元格级自由公式覆盖、跨行与区域引用（如 `A1:B10`）、DAG 拓扑重算与环检测（`#CIRC!`、`#DIV/0!`、`#REF!`、`#NAME?`、`#VALUE!`、`#NUM!`）、公式输入自动补全与引用区域高亮。
   - 编辑补齐细粒度 `(row, col)` `editable_fn`、`single_click_edit`、`stop_editing_when_cells_lose_focus` 策略、批量编辑单格撤销与预校验汇总、剪贴板输入/输出转换钩子与粘贴校验报告，并将行重排与批注变更纳入撤销/重做栈。
7. **方案 A 纯 Rust PDF 内嵌 CJK 字体、导出增强、全表 `GridState` 与可扩展 Chrome**
   - 零新外部依赖、`#![forbid(unsafe_code)]` 实现纯 Rust SFNT/TTC 解析与字形闭包子集化，输出 PDF 1.4 `Type0 / CIDFontType2 (Identity-H)` + `/W` 精确字宽 + `/ToUnicode` CMap；支持调用方传入 `.ttf`/`.ttc` 字节（`GridPdfFont::Bytes`）或仅在包含非 ASCII 字符时按需探测系统静态 CJK 字体（`GridPdfFont::SystemFallback`），纯 ASCII 保持 Type1 Helvetica 快速路径。
   - Excel 导出补齐多 Sheet、公式 `<f>`、批注（`xl/comments1.xml`）、主从明细展开与列样式；提供覆盖全表状态的统一 `GridState` JSON 快照；支持 `get_context_menu_items`、`get_main_menu_items`、可插拔 `StatusBar` 与自定义 `SideBar` 面板、`SparklineArea`（含基准线/极值点）以及 `Area` / `Scatter` 集成图表。

## Capabilities

### New Capabilities

（无新增独立 capability；所有能力归属现有 `desktop-virtual-data-grid` 规范演进。）

### Modified Capabilities

- `desktop-virtual-data-grid`: 将 `VirtualDataGrid` 全面升级为覆盖 AG Grid 完整纯表格语义（P0 + P1 + P2）的桌面虚拟数据网格，并落实 `AGENTS.md` 语义子目录重构与方案 A 纯 Rust PDF CJK 字体子集化。

## Impact

- **`crates/antd-desktop`**：
  - `src/data_grid/` 按 6 个语义子目录全面重组并直接重构类型与构建器 API（无旧兼容垫片）；
  - `src/locale/data_grid.rs` 增补新功能词条（`en-US` / `zh-CN`）；
  - `src/prelude.rs` 同步更新公共导出；
  - `examples/data_grid_perf.rs` 同步迁移至新签名。
- **`crates/antd-rune`**：`src/prelude.rs` 与 `tests/desktop_suite_e2e.rs` 同步更新导出与端到端用例。
- **`crates/antd-pro-kit`**：`tests/pro_kit_integration.rs` 同步迁移调用。
- **`examples/antd-gallery` & `examples/antd-pro`**：`desktop_docs/{data_grid_doc,data_grid_finance}.rs`、`tests/desktop_showcase_tests.rs`、`src/live_grid.rs` 与 `tests/pro_tests.rs` 同步迁移并补充新语义演示。
- **依赖与约束**：零新增 Cargo 依赖（不向仓库提交任何 `.ttf`/`.ttc` 字体文件），严守 `#![forbid(unsafe_code)]`、`unused_must_use = "deny"`、6-Crate 单向 DAG、零生产态 `thread_local!`、稳态 0-FPS 待机与十万行性能预算。
