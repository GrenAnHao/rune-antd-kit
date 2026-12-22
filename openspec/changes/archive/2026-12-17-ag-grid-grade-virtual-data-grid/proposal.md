# Proposal

## Why

当前 `VirtualDataGrid` 仅实现了第一阶段的基础固定行高虚拟列表、单列排序、简单枚举勾选筛选与基础行/单格选择，不仅缺少桌面数据网格必备的双轴可视化滚动条（导致十万行数据集无法通过滑块拖拽快速寻址，也无法直观感知横向溢出），更缺少对标 **AG Grid** 的企业级电子表格交互与分析能力（二维框选/剪切/清空/填充柄/铺满粘贴、状态栏实时聚合、带校验的内联编辑、多列组合排序与浮动筛选行、弹性 `flex` 列宽与列状态 JSON 持久化、多级合并表头、顶/底固定汇总行、行分组聚合/树形行/主从展开行/行拖拽、超宽表水平列虚拟化、列管理面板、值变更闪烁与右键全功能菜单）。同时，工作区内已具备 `rune_headless::table`、`antd-primitives`（`DndContext`/`FieldChrome`/`PopupFrame`/`DragSession`/`CircularArc`）、`antd-widgets` 的 `OverlayScrollBar` 以及 `antd-desktop` 的 `ContextMenu`、`DesktopActionButton` 与 `PropertyGrid` 内联编辑器，亟需统一提炼共享原语与桌面内联控件层，在零重复造轮子、严守 6-Crate 单向 DAG 与单文件 `< 800` 行红线的前提下，将 `VirtualDataGrid` 升级为 AG Grid 级桌面旗舰数据网格。

## What Changes

- **下沉公共双轴滚动条原语与提炼桌面共享内联控件（零重复造轮子）**：
  - 将 `Live` 驱动的双轴滚动条提升至 `crates/antd-primitives/src/primitives/overlay_scrollbar.rs` 并扩展四向避让内边距（`OverlayScrollBarInsets`），供 `Table`、`Listy`、`VirtualDataGrid`、`PropertyGrid` 与 `antd-gallery` 统一复用；
  - 从 `PropertyGrid` 提炼桌面高密度共享内联控件模块 `crates/antd-desktop/src/inline_controls/`（`InlineTextInput` / `InlineSearchInput`、`InlineNumberInput`、`InlineSelect`、`InlineSwitch`、三态 `InlineCheckbox`），由 `PropertyGrid` 与 `VirtualDataGrid` 共用；
  - 全面直接复用 `rune_headless::table`（`CellCoord`、`CellSelection`、`GridEditState`、`plan_tsv_paste_in_range`、`TableRowNesting` / `decide_treegrid_key`）、`antd_primitives::dnd`（`DndContext` / `SortableContext`）以及 `antd_desktop` 既有的 `ContextMenu`（含级联子菜单与勾选/单选项）与 `DesktopActionButton`，废除手写重复菜单行与手写 TSV 解析。
- **双轴 AG Grid 级滚动条、弹性 `flex` 列宽、水平列虚拟化（激活列保活）与列状态 JSON 快照**：为 `VirtualDataGrid` 默认启用溢出常驻双轴滚动条（垂直条避开吸顶头部，水平条对齐左右固定列之间的中间区）；支持 `GridColumn::flex(f32)` 按比例分配剩余视口宽度与“撑满视口宽度（Size Columns to Fit）”；新增带滞回带与聚焦/编辑列钉住保活的 50+ 列水平列虚拟化（`virtual_columns`）；支持列宽/顺序/显隐/固定位置/多列排序的 `GridColumnState` `serde` JSON 快照导出与恢复，以及 `PartModifiers<DataGridPart>` 部位修饰契约。
- **多级合并表头、前置系统列（复选框/行号/行拖拽）、列管理面板与内置右键菜单**：支持多级嵌套合并表头（`GridColumnGroup`）；内置可选行号列、前置全选/半选（Indeterminate）复选框列及扁平行拖拽排序手柄列（`draggable_rows`，复用 `SortableContext`）；新增可搜索的列管理工具面板（显隐、Pin 切换、拖拽调序、撑满视口/自适应/重置）及基于 `ContextMenu` 的内置右键菜单（剪切、复制、带表头复制、粘贴、清空、导出 CSV/TSV、固定列级联子菜单、全部展开/全部收起、列宽自适应/重置）。
- **多列组合排序、浮动筛选行（Floating Filter）、全局快搜与加载/筛选空态区分**：支持 `Shift + 点击` 多列组合排序（带 `1 / 2 / 3` 优先级角标）；新增表头下方常驻浮动筛选输入行（文本包含/前缀/等于、数值 `=`/`>`/`<`/区间、枚举集合勾选）与 `quick_filter` 全局跨列快搜；区分“原始无数据”、“筛选无匹配结果（含一键清空筛选按钮）”与保持滚动偏移的固定拓扑 `loading` 加载遮罩。
- **Excel 级二维拖拽框选、填充柄、剪切/清空/铺满粘贴与状态栏实时数值聚合**：基于 `CellSelection` 支持二维矩形指针拖拽框选、右下角填充柄（Fill Handle，`DragSession` + `Escape` 回滚）、`Mod+C` / `Mod+X` 剪切 / `Delete` 与 `Backspace` 批量清空可编辑选区、以及基于 `plan_tsv_paste_in_range` 的 `Mod+V` TSV 矩阵粘贴与 `1×1` 单值跨选区自动铺满粘贴；底部状态栏实时使用 `font_tabular` 展示选区 `Count / Sum / Avg / Min / Max`。
- **带合法性校验的内联单元格编辑、值变更闪烁与内置条件可视化渲染器**：基于 `GridEditState` 与 `inline_controls` 支持双击、`F2`、`Enter` 或字符直输进入内联编辑（`Text`、`Number`、`Select`、`Switch` 及自定义 `Slot`），支持列级 `validator` 非法输入红框拦截与错误提示、`Enter` / `Shift+Enter` / `Tab` / `Shift+Tab` 四向提交跨格跳转与 `Escape` 撤销回滚；支持改值/实时流刷新后的单元格高亮闪烁（`cell_flash_on_change`，静止后回落 0-FPS）、行/格条件样式回调（`row_style` / `cell_style`）、长文本截断溢出 `Tooltip` 以及内置无时钟可视化单元格（`DataBar`、`HeatColor`、`Progress`、`Sparkline`）。
- **顶/底部固定汇总行、行分组聚合（Row Grouping）、树形层级行（Tree Data）与主从展开行（Master/Detail）**：支持同视口零水平延迟的顶部/底部固定汇总行（`pinned_top_rows` / `pinned_bottom_rows`）；支持单/多列行分组折叠与组内 `Count / Sum / Avg / Min / Max` 聚合、父子树形层级数据（Tree Data，`Left`/`Right` 键盘导航与默认展开深度 / 一键全展开全收起），以及基于 `El::virtual_row_heights_erased` 的可变行高 Master/Detail 行内子详情面板。

## Capabilities

### New Capabilities

### Modified Capabilities
- `widget-primitives-customization`: 将基于 `Live` 信号驱动、支持四向吸顶/固定区避让内边距、`ScrollBarVisibility` 策略、轨道点击定位与 `Escape` 拖拽回滚的零重排双轴滚动条（`OverlayScrollBar`）纳入 `antd-primitives` 公开交互原语。
- `desktop-virtual-data-grid`: 将 `VirtualDataGrid` 全面升级为覆盖双轴滚动条、弹性列宽与水平列虚拟化、列状态 JSON 快照、多级表头与复选框/行号/行拖拽系统列、列管理面板与内置级联右键菜单、多列排序/浮动筛选/全局快搜/加载与筛选空态、Excel 二维框选/剪切/清空/填充柄/铺满粘贴/状态栏聚合、带校验内联编辑与值变更闪烁/条件可视化单元格、顶/底固定汇总行以及行分组聚合/树形行/主从展开行的 AG Grid 级桌面数据网格。

## Impact

- **基础原语包 (`crates/antd-primitives`) & 标准组件包 (`crates/antd-widgets`)**：
  - `antd-primitives` 将 `rune-headless` 纳入常规依赖并公开 `primitives::overlay_scrollbar`；`antd-widgets` 的 `Table` 与 `Listy` 直接重导出并复用该原语。
- **桌面组件包 (`crates/antd-desktop` & `crates/antd-rune`)**：
  - 新增共享模块 `crates/antd-desktop/src/inline_controls/`（重构 `PropertyGrid` 共同复用，消除内部编辑器重复）；
  - 将 `DataGridLocale` 独立拆分至 `crates/antd-desktop/src/locale/data_grid.rs`；
  - 将 `crates/antd-desktop/src/data_grid/` 拆分为职责正交的子模块（直接复用 `rune_headless::table`、`ContextMenu`、`DesktopActionButton` 与 `antd_primitives::dnd`，全部 `.rs` 文件严格 `< 800` 行，零 `thread_local!`，零 `unsafe`）。
- **演示应用 (`examples/antd-gallery` & `examples/antd-pro`)**：
  - 升级 `desktop-data-grid` 演示页、`antd-gallery` 主视口滚动条与 `antd-pro` 实时遥测网格，补齐 `RuneTestHarness` 8 维矩阵、100k 行帧预算断言与 DX12 `--snap` / `--strip` 视觉回归验证。
