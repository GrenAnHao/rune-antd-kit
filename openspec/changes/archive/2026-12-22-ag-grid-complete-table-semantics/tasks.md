# Tasks

> 范围：AG Grid 完整纯表格语义（P0 + P1 + P2）+ 开发阶段直接重构（零兼容垫片）+ 稳定 `row_id` 行选区 + 方案 A 零依赖纯 Rust PDF 内嵌 CJK 字体 + `AGENTS.md` 语义子目录重组。
>
> 约束：`#![forbid(unsafe_code)]`、`unused_must_use = "deny"`、零新增外部依赖、零生产态 `thread_local!`、零 `.ttf`/`.ttc` 进仓、PowerShell 5.1 命令用 `;` 与 `$LASTEXITCODE`。

## 1. 语义子目录重组（零行为变更基线）

- [x] 1.1 按 `design.md` Decision 1 的映射表，将 `crates/antd-desktop/src/data_grid/` 现有 54 个平铺 `.rs` 文件及 `find/bar.rs` 重组至 `model/`、`query/`、`interact/`、`formula/`、`export/`、`view/` 六大语义子目录与顶层薄入口，保留顶层 `mod.rs` 的 `pub use` 对外导出面
- [x] 1.2 更新子目录内模块路径与 `super::` / `crate::data_grid::` 引用，运行 `cargo check -p antd-desktop --all-targets` 与 `cargo test -p antd-desktop data_grid` 验证零警告、零行为变更且基线全绿

## 2. 类型化值管线、`defaultColDef` 与稳定 `row_id` 主键选区

- [x] 2.1 新增 `model/value.rs`，实现 `GridCellValue`、`GridCellDataType`（含 `infer_data_type`）、`GridFilterType`、`GridNullsOrder`、`GridBlankFilterPolicy`、`parse_iso_date`、`default_parse_value`、`GridDefaultColDef` 以及 `value_getter / value_formatter / value_parser / value_setter / key_creator / equals / editable_fn / col_span / row_span` 类型契约
- [x] 2.2 直接重构 `model/column.rs` 与 `builder.rs` / `mod.rs`（无旧兼容垫片）：接入 `GridDefaultColDef` 解算顺序、类型推断、值管线回调、列锁字段（`lock_position`、`lock_pinned`、`suppress_movable`）与 `sorting_order / nulls_order / sort_case_sensitive / post_sort_rows`
- [x] 2.3 新增 `interact/selection.rs`，将 `GridStoreState` 行选区全面迁至稳定 `row_id`（`BTreeSet<String>` + `anchor_id`），实现 `GridSelectAllScope::{All, Filtered, CurrentPage}`、`GridGroupSelects::{SelfOnly, Descendants, FilteredDescendants}` 三态计算与 `GridSelectionSnapshot`；同步更新 `header`、`cell_render`、`system_cells`、`editing`、`keyboard`、`clipboard`、`ranges`、`range_selection`、`notes`、`tool_panel_menu` 全部引用

## 3. 增量事务、`ViewportRowModel`、完整排序与筛选体系

- [x] 3.1 新增 `model/transaction.rs` 并扩展 `model/rows.rs`：实现 `GridTransaction`、`GridMutableRows`（`apply` 同步 + `apply_async` / `flush_async` 合批队列 + `reorder_by_indices`）与推送式 `GridViewportFeed`（`ViewportRowModel` + `on_range_change`）
- [x] 3.2 升级 `model/row_model.rs` 与 `view/header.rs`：`on_sort` 输出完整 `&[GridSortState]`；接线 `sorting_order`、`nulls_order`、`sort_case_sensitive` 与 `post_sort_rows`；接线外部筛选 `is_external_filter_present` / `does_external_filter_pass`
- [x] 3.3 完善 `query/{filter_expr,filter_panel,floating_filter,search_cache}.rs`：补全 `Date` 筛选、`!= / NotContains / EndsWith / IsBlank / IsNotBlank`、`GridBlankFilterPolicy`、动态 Set Filter（自动提取唯一值 + 迷你搜索 + 级联候选缩减 + 全选匹配）、快筛多词 AND/排除隐藏列/`get_quick_filter_text`
- [x] 3.4 新增 `query/filter_builder.rs`，实现与文本表达式双向同步的可视化 `AND / OR / NOT` 嵌套高级筛选构建器 UI 及列名/操作符/值补全提示

## 4. 动态行高、表体合并、交互行冻结、吸顶分组头、列锁与滚动定位 API

- [x] 4.1 新增 `model/row_heights.rs`：实现惰性前缀和 `RowHeightLayout`（统一固定行高零分配）、`estimate_wrapped_row_height`（`wrap_text + auto_height`）、`get_row_height`、`is_row_master`、`detail_height_fn`、`sticky_group_rows_at` 以及公开 API `ensure_row_visible` 与 `ensure_column_visible`
- [x] 4.2 在 `view/{virtual_body,cell_render,header}.rs` 实现表体分区内 `col_span`、显式/同值自动 `row_span`（视口边界安全裁剪）、通用 `is_full_width_row` / `full_width_render`、`group_row_sticky` 吸顶祖先分组头覆盖层、独立 `group_header_height` 与 `floating_filters_height`
- [x] 4.3 实现交互式数据行冻结（`enable_row_pinning`、`is_row_pinned`、冻结行内编辑与右键菜单 `Pin Top / Pin Bottom / Unpin`），并在 `interact/column_dnd.rs`、`view/tool_panel_menu.rs`、`view/column_actions.rs` 强制执行 `lock_position / lock_pinned / suppress_movable`

## 5. 高级分组、实时表内 `Pivot Mode`、三态树表与多行/树拖拽

- [x] 5.1 升级 `model/row_group.rs` 与 `view/row_group_panel.rs`：支持 `SingleColumn / MultipleColumns` 展示模式与自动隐藏被分组源列、`group_hide_open_parents`、`remove_pivot_header_row_when_single_value`、自定义聚合函数注册表 `agg_funcs` 与可选聚合值编辑回摊策略
- [x] 5.2 升级 `model/pivot.rs` 并接入 `GridStoreState` / `view/tool_panel_menu.rs`：支持表内实时 `pivot_mode`、多级 `pivot_columns` 动态生成嵌套列组与总计行，以及侧栏 `Pivot Mode` 开关和 `Row Groups / Column Labels (Pivot) / Values` 拖拽管理区；同步升级独立 `build_pivot` 支持多级 `pivot_fields`
- [x] 5.3 升级 `model/tree_model.rs`：支持 `ParentId`、`DataPath`、`NestedChildren` 三种树形输入、保留祖先路径的树形筛选（`IncludeAncestors` / `IncludeSubtree` / `PromoteOrphans`）、树节点联动勾选（`GridGroupSelects`）与树拖拽重挂（`on_tree_move`）
- [x] 5.4 扩展平铺行拖拽支持 `row_drag_managed`（直接更新 `GridMutableRows`）与 `row_drag_multi_row`（多选行整体拖拽）

## 6. 编辑策略、剪贴板/撤销增强、单元格公式 DAG 与增强查找

- [x] 6.1 升级 `interact/{editing,row_edit,batch,clipboard,range_selection,undo_redo}.rs`：接入 `(row, col)` `editable_fn`、`single_click_edit`、`stop_editing_when_cells_lose_focus`（`Commit / Cancel / Ignore`）；全路径统一经过 `value_parser -> validator -> value_setter`；补齐批量编辑单格撤销与预校验汇总；补齐 `process_cell_for_clipboard / process_cell_from_clipboard` 与 `on_paste_errors`；将 `RowReorder` 与 `NoteChange` 纳入撤销/重做栈
- [x] 6.2 实现 `formula/dag.rs` 与 `formula/autocomplete.rs`：支持单元格级自由公式覆盖（`=...`）、跨行与区域引用（`A1`、`$B$2`、`A1:B10`）、DAG 拓扑增量重算与环检测（`#CIRC!`、`#DIV/0!`、`#REF!`、`#NAME?`、`#VALUE!`、`#NUM!`）、公式输入自动补全浮层与被引用区域高亮
- [x] 6.3 新增 `query/regex_lite.rs`（Thompson NFA 线性时间无回溯安全正则）并升级 `query/find.rs`：补齐 `whole_word`、`regex`、`include_group_rows`、`include_pinned_rows` 与可选服务端查找钩子

## 7. 方案 A 纯 Rust PDF CJK 子集器、增强 Excel 导出与全表 `GridState`

- [x] 7.1 新增 `export/pdf_font.rs` 并升级 `export/pdf.rs`：实现零外部依赖 `#![forbid(unsafe_code)]` 的 SFNT/TTC 解析（含 `glyf` 存在性校验跳过纯 CFF、`cmap` f4/f12、复合字形传递闭包、紧凑 GID 重排与校验和重建），输出 PDF 1.4 `Type0 / CIDFontType2 (Identity-H)` + `/W` + `/ToUnicode` CMap；接入 `GridPdfFont::{SystemFallback, Bytes, AsciiOnly}` 与纯 ASCII Type1 Helvetica 快速路径
- [x] 7.2 升级 `export/excel.rs`：支持多 Sheet（`GridExcelSheet`）、公式 `<f>`、批注（`xl/comments1.xml`）、主从明细行展开与列样式配置
- [x] 7.3 新增 `state_snapshot.rs`：实现统一 `GridState` JSON 快照（`snapshot_grid_state` / `apply_grid_state`），覆盖列布局/排序、全部筛选层、行分组、实时透视、展开/折叠键、`selected_row_ids`、分页与活动图表

## 8. 可扩展菜单/状态栏/侧栏、图表/迷你图与双语词条

- [x] 8.1 在 `view/{tool_panel_menu,column_actions,status_bar,range_chart,charts,visual_cells}.rs` 实现 `get_context_menu_items` / `get_main_menu_items`、可插拔 `StatusBar`（`TotalRowCount`、`FilteredRowCount`、`SelectedRowCount`、`SelectionAggregations`、`Custom`）、自定义 `SideBar` 面板插槽、`Area / Scatter` 集成图表及带基准线/极值点的 `SparklineArea`
- [x] 8.2 在 `crates/antd-desktop/src/locale/data_grid.rs` 补全全部新增功能（实时透视、查询构建器、行冻结、公式错误与补全、整词/正则查找、自定义状态栏等）的 `en-US` 与 `zh-CN` 词条

## 9. 全仓调用方迁移、测试、性能基准与 DX12 视觉验收

- [x] 9.1 同步迁移 `crates/antd-desktop/src/prelude.rs`、`crates/antd-rune/src/prelude.rs`、`crates/antd-desktop/examples/data_grid_perf.rs`、`crates/antd-pro-kit/tests/pro_kit_integration.rs`、`crates/antd-rune/tests/desktop_suite_e2e.rs`、`examples/antd-gallery/src/desktop_docs/{data_grid_doc,data_grid_finance}.rs`、`examples/antd-gallery/tests/desktop_showcase_tests.rs`、`examples/antd-pro/src/live_grid.rs`、`examples/antd-pro/tests/pro_tests.rs` 与 `data_grid/tests/*.rs`
- [x] 9.2 补全单元测试、交互测试与 8 维矩阵测试（`Light/Dark × Standard/IdeDense × en-US/zh-CN`），重点覆盖 `row_id` 主键跨变异选区、值管线解耦、事务与 Viewport、`RowHeightLayout` 与合并/吸顶分组头、实时 Pivot、公式 DAG 与 `#CIRC!`、安全正则防回溯、合成 TTF 与真实系统 CJK 字体的 PDF 子集化（校验 `/Type0`、`/CIDFontType2`、`/ToUnicode` 与校验和）、多 Sheet Excel、全表 `GridState` 往返与稳态 0-FPS 待机
- [x] 9.3 运行全仓验证门禁：`cargo check --workspace --all-targets`（零警告）、`cargo test --workspace`、`python tools/perf/data_grid_bench.py`（核对 100k 行快路径无退化）、`cargo build -p antd-gallery --profile test-quick --features dev-knobs` 与 `uv run --project tools/parity pytest tools/parity/tests -q`，捕获并逐张审阅更新后的 DX12 `--snap` PNG 快照后同步主规范并执行 `/opsx-archive`
