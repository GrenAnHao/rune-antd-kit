# Design

## Context

动机见 `proposal.md` - Why，行为契约见 `specs/widget-primitives-customization/spec.md` 与 `specs/desktop-virtual-data-grid/spec.md`。当前工作区采用严格的 6-Crate 单向无环分层（`antd-tokens -> antd-primitives -> {antd-widgets, antd-desktop} -> antd-pro-kit -> antd-rune`），所有 `.rs` 源文件必须严格 `< 800` 行，禁止 `#![allow(unsafe_code)]` 与生产态 `thread_local!`，且稳态必须满足 0-FPS 待机与 Rune `CommitKind::Remount` 零冗余整树重建约束。

代码走查表明工作区已存在高度完备的可复用基础设施，**严禁在 `data_grid/` 内部重复造轮子**：
- `rune_headless::table`（已直接链接进 `antd-desktop`）：已内置二维坐标与矩形选区（`CellCoord`、`CellSelection`）、`O(1)` 单缓冲单元格编辑状态机（`GridEditState`、`GridEditPhase`、`GridMove`、`GridCommitKind`、`step_grid_edit`、`step_cell_coord`）、支持引号转义与 `1×1` 单值铺满选区的 TSV 解析规划器（`format_tsv_range`、`parse_tsv`、`plan_tsv_paste_in_range`），以及树形表格键盘导航协议（`TableRowNesting`、`decide_treegrid_key`）。
- `crates/antd-primitives`：已内置 `DndContext` / `SortableContext` / `DragOverlay`、`FieldChrome`、`PopupFrame`、`SelectionModel`、`DragSession`、`ConcentricRing` 与 `CircularArc`；而 `OverlayScrollBar` 目前仍位于 `antd-widgets`，需下沉至此层共享。
- `crates/antd-desktop`：已内置支持级联子菜单与勾选/单选项的 `ContextMenu`、带 `<Wave />` 光晕的 `DesktopActionButton`，以及 `property_grid/{editors,extra_editors}.rs` 中手写的高密度 `Text`、`Number`、`Enum/Select`、`Bool Switch` 内联编辑器（需提炼为桌面公共模块供 `PropertyGrid` 与 `VirtualDataGrid` 共用）。

## Goals / Non-Goals

**Goals:**
- **零重复造轮子**：下沉 `OverlayScrollBar` 至 `antd-primitives`；从 `PropertyGrid` 抽离 `crates/antd-desktop/src/inline_controls/` 公共高密度原子控件；`VirtualDataGrid` 直接建立在 `rune_headless::table`、`antd_primitives::dnd`、`ContextMenu`、`DesktopActionButton` 与 `inline_controls` 之上，同时淘汰 `data_grid/header_resize.rs` 中旧的手写菜单行逻辑。
- **极致规模与帧率**：在十万行（`100,000` rows）× 超宽列（`50+` cols）规模下保持 `O(visible_rows × visible_cols)` 挂载节点预算，滚轮滚动与滚动条滑块拖拽全程 `0` 次整树 `view()` 重建，稳态 `0-FPS` 待机。
- **AG Grid 完整功能对齐**：覆盖双轴滚动条、弹性 `flex` 列宽与一键撑满视口、列状态 JSON 快照（`GridColumnState`）、多级合并表头、复选框/行号/行拖拽系统列、多列排序、浮动筛选行、全局快搜、固定拓扑 `loading` 遮罩与筛选无匹配空态、二维框选 + 剪切/清空 + 填充柄 + 铺满粘贴 + 状态栏实时数值聚合、带校验器的内联编辑 + 值变更闪烁 + 截断 `Tooltip` + 内置可视化单元格、顶/底固定汇总行、行分组聚合/树形行/主从展开面板、列管理侧栏及级联右键菜单。

**Non-Goals:**
- **不内置远程服务端分页/SQL 查询协议绑定**：网格保持纯客户端内存切片与 `GridRows::Lazy` 虚拟数据源抽象；远程服务端查询通过受控 `on_sort`、`on_filter_change`、`loading(true)` 与 `GridRows::Lazy` 由业务层驱动。
- **不内置 Excel `.xlsx` 二进制打包编码器**：剪贴板与宿主导出采用零外部重依赖的标准 RFC CSV 与 `rune_headless` TSV。

## Decisions

### Decision 1: 两级共享底座提炼（`antd-primitives::overlay_scrollbar` + `antd-desktop::inline_controls`）

- **方案**：
  1. **`antd-primitives::overlay_scrollbar`**：`antd-primitives/Cargo.toml` 引入工作区已有的 `rune-headless`，迁入 `overlay_scrollbar.rs` 并新增 `OverlayScrollBarInsets { top, bottom, left, right }`；`antd-widgets` 直接重导出保持 `Table` / `Listy` API 不变；`VirtualDataGrid` 默认启用 `ScrollBarVisibility::Always`（溢出时常驻），垂直轨 `top` 避让吸顶表头栈、水平轨 `left/right` 对齐左右固定列边界，全程 `Live` + `tx.scroll_bar_to` + `tx.live_only()` 零重建并支持 `Escape` 回滚。
  2. **`antd-desktop::inline_controls`**：将 `PropertyGrid` 中与业务解耦的紧凑型桌面表单子控件提炼至 `crates/antd-desktop/src/inline_controls/`（拆分 `< 800` 行）：
     - `InlineTextInput` / `InlineSearchInput`（复用 `FieldChrome`，支持前缀搜索图标、一键清空、占位符与单行键盘钩子）；
     - `InlineNumberInput`（`theme.font_tabular`、`Up/Down` 步进、精度格式化与 `min/max` 裁剪）；
     - `InlineSelect`（`PopupFrame` + `scrim_handler` + 选项勾选与键盘上下选择）；
     - `InlineSwitch` 与三态 `InlineCheckbox`（`Unchecked` / `Checked` / `Indeterminate` 半选横杠，键盘无粘滞焦点）。
     `PropertyGrid` 与 `VirtualDataGrid`（内联编辑器、浮动筛选框、列面板搜索与显隐复选框、前置复选框选择列）统一调用该模块，彻底消除包内两套表单轮子。

### Decision 2: 基于现有轮子组装的 `data_grid/` 模块矩阵（严控单文件 `< 800` 行）

- **方案**：将 `crates/antd-desktop/src/locale/data_grid.rs` 独立拆分，并将 `crates/antd-desktop/src/data_grid/` 组织为职责正交的子模块（每个文件控制在 300–650 行）：
  1. `mod.rs`：`VirtualDataGrid<T>` 构建器、`DataGridPart`（`PartModifiers<DataGridPart>`）、`GridColumnState`（`serde` JSON 导出/恢复列宽、顺序、显隐、Pin 与多列排序）、`GridShared` 与外框/加载遮罩/侧栏拼装。
  2. `column.rs`：`GridColumn<T>`（含 `flex` 权重、条件样式 `cell_style`、溢出 `show_overflow_tooltip`、编辑配置与校验器 `validator`）、`GridColumnGroup` 多级合并表头树解算、前置系统列生成（行拖拽手柄列、全选/半选复选框列、行号列）、`size_columns_to_fit` 弹性宽度分配，以及带激活列保活滞回带的水平列虚拟化窗口规划（`ColumnWindow`）。
  3. `row_model.rs`：`GridRows<T>`、多列优先级排序（`Vec<GridSortState>`）、条件筛选器（`GridFilterCondition`：文本/数值/集合）+ `quick_filter`、行分组（`group_by` + `GridAggFunc`）与树形层级（复用 `rune_headless::TableRowNesting`）扁平化投影 `Vec<DisplayRowNode>`、默认展开深度与一键全展开/全收起，以及版本哈希缓存。
  4. `header.rs`：多级合并表头渲染、`Shift+Click` 多列排序序号角标（`1/2/3`）、表头三态 `InlineCheckbox` 全选/半选、以及基于 `inline_controls` 构建的常驻浮动筛选行（Floating Filter Row）。
  5. `header_resize.rs` & `column_dnd.rs`：`DragSession` 1:1 列宽调整（手动拖拽某 `flex` 列后自动将其锁定为像素宽，`Escape` 回滚）、双击自适应列宽；基于 `antd_primitives::dnd::SortableContext` 的列拖拽排序与扁平行拖拽排序（`draggable_rows`）。
  6. `virtual_body.rs`：主滚动视口、`El::virtual_rows_erased` + 按需 `El::virtual_row_heights_erased`（承载 Master/Detail 展开详情面板）、同视口 `.sticky_top` / `.sticky_bottom` 固定顶/底汇总行、固定拓扑 `loading` 半透明遮罩（不卸载底层行、不丢滚动位置）、区分“原始空表”与“筛选无匹配（含 `DesktopActionButton` 清空筛选按钮）”的空态视图。
  7. `range_selection.rs`：直接封装 `rune_headless::{CellCoord, CellSelection}` 实现二维指针拖选、右下角 `6×6` 填充柄（Fill Handle，`DragSession` + `Escape` 回滚）、基于 `rune_headless::{format_tsv_range, plan_tsv_paste_in_range}` 的 `Mod+C` / 带表头复制 / `Mod+X` 剪切 / `Delete` 清空 / `Mod+V` 矩阵与 `1×1` 铺满粘贴，外加薄层 RFC CSV 格式化器。
  8. `editing.rs`：直接驱动 `rune_headless::GridEditState` 状态机并挂载 `inline_controls` 渲染器，接管双击 / `F2` / `Enter` / 字符直输激活、列级 `validator` 实时校验（非法时红框 + 错误气泡拦截提交）、`Enter` / `Shift+Enter` / `Tab` / `Shift+Tab` 四向自动寻址（跳过只读列与分组头/禁用行）与 `Escape` 回滚，并在单元格值变更时记录时间戳触发 `cell_flash_on_change` 短时高亮淡出（动画结束后回落 0-FPS）。
  9. `visual_cells.rs`：复用 `antd_primitives::CircularArc` 与纯矢量无时钟（`clock = false`）节点实现 `DataBar`、`HeatColor`、`Progress` 与 `Sparkline` 迷你趋势图。
  10. `tool_panel_menu.rs` & `status_bar.rs`：列管理侧栏复用 `InlineSearchInput` + `InlineCheckbox` + `SortableContext` + `DesktopActionButton`；表头列菜单与单元格右键菜单**100% 复用 `crate::context_menu::{ContextMenu, ContextMenuItem, StandardEditAction}`**（含“固定列”与“导出”级联子菜单）；底部状态栏按选区版本缓存并以 `theme.font_tabular` 展示 `Count / Sum / Avg / Min / Max`。

### Decision 3: 水平列虚拟化的滞回带与聚焦/编辑列钉住保活（参考 Rune `ColumnWindow`）

- **方案**：
  - 水平滚动偏移存入不参与常规 `view` 读取的 `Cell<f32>`，仅当 `scroll_x` 越出当前列窗口的左右滞回带（各 `200px` 或 `0.5 * viewport_w`）时才更新 `anchor_x` 并触发 `tx.instant()` 切换列窗口，确保纯垂直滚动（`CommitKind::Remount`）与细微水平滚动 **0 次 `view()` 重建**。
  - 若某个非固定中间列当前处于 **正在拖拽调整列宽**、**持有键盘焦点** 或 **`GridEditState::editing_cell()` 正在内联编辑**，列窗口规划器强制将该列钉在已挂载集合内（两侧用精确像素占位块补偿未挂载区间），彻底杜绝水平滚动导致内联输入框卸载失焦。

### Decision 4: 同视口 `sticky_top` / `sticky_bottom` 固定汇总行与 `DisplayRowNode` 统一扁平投影

- **方案**：
  - 将 `[多级表头 + 浮动筛选行 + PinnedTopRows]` 置于同一 `scroll_xy` 视口顶部的 `.sticky_top(...)` 栈，将 `PinnedBottomRows` 置于同一视口底部的 `.sticky_bottom(0.0)` 栈，天然共享水平滚动偏移与左右 `sticky_left/right` 固定列，消除跨容器水平同步滞后 1 帧的视觉撕裂。
  - 扁平投影 `Vec<DisplayRowNode>` 统一表达普通数据行、分组聚合头行、树形缩进行（配合 `rune_headless::decide_treegrid_key` 处理 `Left`/`Right` 键）与 Master/Detail 展开详情面板行；仅在存在异高行（如展开了 Detail 面板）时按需启用 `.virtual_row_heights_erased(...)`。

## Risks / Trade-offs

- **[Risk] 从 `PropertyGrid` 抽离 `inline_controls/` 时可能影响 `PropertyGrid` 既有交互或焦点回归** → **Mitigation**: 第一批次抽离 `inline_controls/` 后立即运行既有 `cargo test -p antd-desktop property_grid` 全量回归（含只读数字框、枚举弹层、8 维主题×密度×语言矩阵），确保 100% 行为零退化后再接入 `VirtualDataGrid`。
- **[Risk] `cell_flash_on_change` 高亮闪烁若用全局轮询会导致稳态无法回到 0-FPS 待机** → **Mitigation**: 严禁在 `poll` 中轮询闪烁；直接利用 Rune 原生颜色属性过渡（写入高亮背景后通过一次性定时唤醒或 `Live<Color>` 过渡回常规行底色），过渡完毕后无后续唤醒，严格保持稳态 0-FPS。
- **[Risk] 单元格二维拖选与内联编辑器 / 嵌套子控件指针事件冲突** → **Mitigation**: 活动编辑格内部将指针与键盘选区完全让渡给 `inline_controls` 输入框；填充柄采用独立高优先级 `6×6` 命中热点与专属 `DragSession`。
