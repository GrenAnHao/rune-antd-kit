# Spec Delta

## ADDED Requirements

### Requirement: Unified `GridHandle`, runtime inspection objects, and structured schema
虚拟数据表格 MUST 提供轻量可克隆的 `GridHandle`（基于 `WidgetStore`、`scope` 与 `key`，严禁 `thread_local!` 或全局可变静态表）以及只读运行时检查对象 `GridRowNode`、`GridColumnInfo`、`GridColumnGroupInfo`、`GridDetailGridInfo` 与 `GridSchema`（支持 `to_json()`），且 `build()` 对 100k 行保持 `O(1)` 延迟访问成本，不得预先物化全量节点数组。

#### Scenario: Inspecting rows, columns, and schema via `GridHandle`
- **WHEN** 网格完成构建后调用方通过 `GridHandle::new(cx, key)` 查询 `displayed_row_count`、`displayed_row_at`、`row_node`、`rendered_nodes`、`columns`、`displayed_left/center/right_columns`、`column_groups` 与 `schema().to_json()`
- **THEN** 返回与当前排序、过滤、列显隐、固定和滚动状态一致的运行时视图，且不破坏 100k 行 `O(1)` 构建开销

#### Scenario: Automatic master-detail registration
- **WHEN** 主行展开后在其 `detail_render` 闭包内构建子 `VirtualDataGrid`
- **THEN** 父网格 `GridHandle::detail_grid_info(master_row_id)` 与 `for_each_detail_grid_info` 自动返回对应子网格句柄

### Requirement: Read-only edit interception and granular event surface
虚拟数据表格 SHALL 支持 `read_only_edit(true)` 与 `on_cell_edit_request`，拦截内联编辑、整行编辑、粘贴、填充及清空操作，在不修改底层可变行且不触发 `on_cell_change` 的前提下发出带 `GridEditSource` 的 `GridCellEditRequest`；同时提供全量可选细粒度生命周期与交互事件回调，并在未设置 `on_body_scroll` 时保持零提交 GPU 纯滚动路径。

#### Scenario: Read-only edit intercepts every mutation source without mutating backing rows
- **WHEN** 启用 `read_only_edit(true)` 并先后通过内联编辑、整行编辑、粘贴、填充与清空修改单元格
- **THEN** 所有操作均触发 `on_cell_edit_request` 且携带准确 `old_value`、`new_value` 与 `GridEditSource`，底层 `GridMutableRows` 数据保持不变且 `on_cell_change` 不被调用

#### Scenario: Scroll callback stays zero-cost when unset
- **WHEN** `on_body_scroll` 为 `None` 且发生垂直滚动
- **THEN** 滚动回调保持 `tx.live_only()` 路径且不克隆或写回 `GridStoreState`

### Requirement: Column composition, reference data, dynamic editors, and keyboard interception
虚拟数据表格 SHALL 支持 `column_types`、`data_type_definitions`（含 `extends` 继承链）、`ref_data`（展示映射、编辑反向解析与筛选项/编辑项推导）、`default_col_group_def`、`lock_visible`、`header_value_getter`、`cell_editor_selector`、`auto_size_strategy`、`auto_group_column_def`、`include_hidden_columns_in_quick_filter`、`get_find_text`、`cell_flash_duration_ms`/`cell_fade_duration_ms`、`note_trigger`/`note_show_delay_ms`/`note_hide_delay_ms`，以及 `suppress_keyboard_event`、`navigate_to_next_cell` 与 `tab_to_next_cell` 钩子；行号列在开启行选择时支持点击（含 `Shift`/`Mod`）选中对应行。

#### Scenario: Custom data types, column types, and `ref_data` resolve consistently
- **WHEN** 某列通过 `data_type_name` 引用带 `extends` 的自定义类型，通过 `col_type` 叠加列模板，并配置 `ref_data` 映射键值
- **THEN** 展示文本自动映射为标签，编辑输入标签时反向解析回键，未显式提供筛选项/编辑项时自动从 `ref_data` 推导

#### Scenario: `lock_visible` blocks hiding across UI and handle API
- **WHEN** 某列设置 `lock_visible(true)`
- **THEN** 列菜单与列面板禁用隐藏操作，且 `GridHandle::set_column_visible(col_id, false, tx)` 返回 `false` 并保持列可见

#### Scenario: Keyboard hooks suppress or redirect navigation deterministically
- **WHEN** 调用方配置 `suppress_keyboard_event`、`navigate_to_next_cell` 或 `tab_to_next_cell` 返回 `Suppress` 或 `Redirect(r, c)`
- **THEN** 被抑制按键不触发默认行为，被重定向导航精确跳转至目标单元格

### Requirement: Server-side pivot/retry/route refresh, async auto-flush, tree detail parity, drop zones, combo chart, and Excel filters
虚拟数据表格 MUST 满足以下边缘能力闭环：
1. 树模式展开明细行前遵循 `is_row_master` 与 `detail_height_fn`。
2. SSRM 请求携带 `pivot_mode`/`pivot_cols`/`value_cols`，响应支持 `failed`、`pinned_bottom_totals` 与 `pivot_result_columns`，并暴露 `refresh_server_side(route, purge)`、`retry_server_side_loads` 与 `apply_server_side_transaction`。
3. `GridMutableRows` 支持 `async_wait_ms` 与 `flush_async_if_due`，待冲刷队列为空时保持 0-FPS 待机。
4. 支持基于 `WidgetStore` 的跨网格 `GridRowDropZone` 注册与拖放分发。
5. 图表支持 `GridChartKind::Combo`（柱+折线叠加）与 `on_chart_event`。
6. `GridExcelExportOptions` 支持 `auto_filter`、`as_table` 与 `column_widths` 并生成合法 OOXML 结构。

## MODIFIED Requirements

### Requirement: Virtualized row rendering with sticky header and pinned columns
虚拟数据表格 MUST 在保留既有三栏零吸顶虚拟化、水平列保活、双轴滚动条与 0-FPS 待机的基础上，通过 `GridScrollSyncHandles` 上的轻量 `Cell` 字段实时记录 `vertical_pixel_range()` 与 `rendered_nodes()` 索引窗口，不得因记录视口状态而触发额外 `GridStoreState` 克隆或提交。
