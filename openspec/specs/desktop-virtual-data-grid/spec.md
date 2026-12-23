# desktop-virtual-data-grid Specification

## Purpose

提供面向桌面大规模本地数据集的高性能虚拟滚动数据表格组件，支持吸顶表头、左右固定列、零漂移列宽拖拽、区间多选与剪贴板导出、单元格内联浮层交互及完整的多语言状态文案。

## Requirements

### Requirement: Virtualized row rendering with sticky header and pinned columns
虚拟数据表格 MUST 仅实例化当前视口及缓冲窗口内的可见数据行（并在开启水平列虚拟化时仅挂载中间可视列与占位间隙，同时对当前聚焦或正在内联编辑的列强制保活不卸载）以支撑十万行 × 五十列以上规模的流畅滚动，默认渲染溢出可见的双轴滚动条（垂直轨道避开吸顶头部区域，水平轨道对齐左右固定列之间的中间滚动区），支持保持滚动偏移的加载遮罩与独立配置的 `group_header_height` / `floating_filters_height`，并暴露编程式滚动定位接口（`ensure_row_visible` 与 `ensure_column_visible`），在静止后保持 0-FPS 待机。

#### Scenario: Scrolling 100,000 rows keeps constant mounted row budget
- **WHEN** 虚拟数据表格绑定 100,000 条记录并连续垂直快速滚动或拖拽垂直滚动条滑块跳转至中部任意偏移位置
- **THEN** 仅视口可见区及缓冲区行节点被构建，滑块拖拽过程中不触发整树视图重建且支持 `Escape` 回滚，静止后回落至 0-FPS 待机，表头始终固定在视口顶部

#### Scenario: Wide 60-column grid virtualizes offscreen center columns while pinning active editor
- **WHEN** 虚拟数据表格启用水平列虚拟化并绑定 60 列，用户在第 5 列激活内联编辑后向右水平滚动越过第 30 列
- **THEN** 左右固定列常驻吸附于两侧边缘，中间区域仅实例化当前水平视口缓冲列及被保活的第 5 列，编辑框焦点与未提交草稿不丢失

#### Scenario: Loading overlay preserves scroll offset without unmounting rows
- **WHEN** 用户将 10 万行网格滚动至第 5,000 行并开启表格加载状态
- **THEN** 主体视口上方叠加半透明加载指示遮罩且底层第 5,000 行附近的可见行与垂直滚动位置保持不变

#### Scenario: Programmatic scroll APIs reveal target row by ID and offscreen column
- **WHEN** 调用方分别调用 `ensure_row_visible(GridScrollTarget::RowId("row-420"), GridScrollAlign::Middle)` 与 `ensure_column_visible("col-28")`
- **THEN** 表格垂直滚动使 `"row-420"` 居中对齐于视口，并横向滚动使 `"col-28"` 进入中间可视区域

### Requirement: Zero-drift interactive column resizing and auto-fit
虚拟数据表格的可调宽列头边缘 SHALL 支持按下记录起始列宽、按绝对指针偏移实时调整列宽、`Escape` 取消回滚、双击分隔线按内容自动适配宽度，同时支持弹性比例列宽（`flex`）自动撑满视口剩余空间、一键将所有可见列撑满视口宽度，以及导出与恢复包含列宽、列顺序、显隐、固定位置与排序状态的 JSON 快照。

#### Scenario: Dragging column divider and pressing Escape restores original width
- **WHEN** 用户拖动某列右侧分隔线将该列从 `160px` 拉宽至 `280px` 并在松开鼠标前按下 `Escape`
- **THEN** 该列宽度立即无漂移地恢复至初始的 `160px`

#### Scenario: Flex columns fill remaining viewport width and column state round-trips via JSON
- **WHEN** 表格包含配置了弹性权重的列且视口宽度大于固定列总宽，随后用户隐藏一列、调整列宽并导出列状态 JSON 快照再重新应用该快照
- **THEN** 弹性列在最小与最大宽度约束内按权重消除右侧空白间隙，重新应用 JSON 快照后所有列宽、显隐、顺序、固定状态与排序顺序精确还原

### Requirement: Desktop range selection, clipboard export, and context-aware inline cells
虚拟数据表格 SHALL 以稳定 `row_id` 主键维护行级单选/`Mod` 点选/`Shift` 连选集合（避免增删、排序、过滤与翻页引发选区漂移），支持 `GridSelectAllScope::{All, Filtered, CurrentPage}` 全选作用域与 `GridGroupSelects::{SelfOnly, Descendants, FilteredDescendants}` 树/组级联勾选，在 `on_selection_change` 中输出 `GridSelectionSnapshot`（含 `selected_ids`、`selected_indices`、`active_cell`）；同时支持二维单元格矩形指针拖拽框选、选区右下角填充柄拖拽填充（按 `Escape` 撤销回滚）、`Mod+C`（含可选表头与组表头）、CSV/TSV 导出、`Mod+X` 剪切、`Delete`/`Backspace` 批量清空可编辑选区、剪贴板单元转换钩子（`process_cell_for_clipboard` / `process_cell_from_clipboard`），以及经过 `value_parser` 与校验的 `Mod+V` TSV 矩阵/单值铺满粘贴（失败时上报 `on_paste_errors`）。

#### Scenario: Row selection persists by stable row_id across sort, filter, and mutations
- **WHEN** 用户选中主键为 `"u-2"` 与 `"u-5"` 的行后，对表格执行降序排序、输入临时隐藏 `"u-5"` 的筛选词并再清空筛选
- **THEN** `selected_ids` 始终准确保留 `["u-2", "u-5"]`，恢复显示后两行均保持选中且未发生索引错位

#### Scenario: Scoped select-all and paste validation hooks operate deterministically
- **WHEN** 分页表格配置 `GridSelectAllScope::CurrentPage` 并点击表头全选，随后将包含非法数值 `"bad"` 的 TSV 矩阵粘贴进数值列区域
- **THEN** 全选仅选中（或仅取消）当前页非禁用行而不影响其他页选中状态；粘贴流程经 `process_cell_from_clipboard` 与 `value_parser` 拦截 `"bad"` 并通过 `on_paste_errors` 上报错误明细，有效单元格按单事务提交

#### Scenario: Copying Shift-selected rows to host clipboard
- **WHEN** 用户通过 `Shift` 连选第 10 至第 12 行并按下 `Mod+C`
- **THEN** 这 3 行的可见列文本按制表符分隔格式写入渲染上下文绑定的宿主剪贴板

#### Scenario: Dragging 2D cell range, fill-pasting single value, and clearing with Delete
- **WHEN** 用户拖选 `(row 2, col 1)` 至 `(row 4, col 2)` 的 3×2 区域后粘贴剪贴板中的单个值 `"Priority"`，随后再次按下 `Delete` 键
- **THEN** 单值粘贴将 3×2 选区内所有非只读且非禁用单元格批量填充为 `"Priority"`，按下 `Delete` 后将这些可编辑单元格批量清空并触发对应变更回调

#### Scenario: Fill handle drag populates target cells and rolls back on Escape
- **WHEN** 用户按住当前选中单元格右下角的填充柄向下拖动覆盖后续 4 行，并在释放前按下 `Escape` 键
- **THEN** 拖动预览期间高亮填充目标区域，按下 `Escape` 后取消填充且不提交任何单元格修改回调

### Requirement: Localized grid chrome, sort tooltips, and selection summary
虚拟数据表格的空数据占位、筛选无匹配提示、加载文案、排序/筛选条件提示、列管理面板、内置右键菜单、分组折叠摘要、底部已选行/单元格计数以及数值选区的实时聚合统计（`Count`、`Sum`、`Avg`、`Min`、`Max`）MUST 全部从当前渲染上下文的语言包动态解析，且聚合数值统一使用等宽数字字体排版。

#### Scenario: Selection summary formats count according to active locale
- **WHEN** 用户在虚拟数据表格中选中 5 行且应用语言在 `en-US` 与 `zh-CN` 之间切换
- **THEN** 状态栏摘要分别按当前语言包模板渲染为英文复数统计与简体中文 `"已选择 5 项"`

#### Scenario: Selecting numeric cells displays real-time status bar aggregations
- **WHEN** 用户框选包含数值列的多个单元格（数值分别为 `10`、`20`、`30`）
- **THEN** 底部状态栏按当前语言实时展示计数 `3`、求和 `60`、均值 `20`、最小值 `10` 与最大值 `30`

### Requirement: Multi-level column groups, system columns, column tool panel, and built-in context menu
虚拟数据表格 SHALL 支持多级嵌套合并表头分组，内置可选前置行号列、全选/半选复选框选择列与拖拽调序手柄列（支持多选批量行拖拽 `row_drag_multi_row` 与受管内部重排 `row_drag_managed`），支持列级锁定（`lock_position`、`lock_pinned`、`suppress_movable`），提供可搜索的列管理工具面板，以及支持动态定制钩子（`get_context_menu_items` / `get_main_menu_items`）的级联右键上下文菜单与列菜单。

#### Scenario: Toggling column visibility and pinning from column tool panel
- **WHEN** 用户打开列管理面板取消勾选某中间列并将另一列切换为固定到右侧
- **THEN** 被隐藏列立即从表头与数据行卸载，被固定列移入右侧吸附分组并保持其余列顺序与滚动状态一致

#### Scenario: Header checkbox reflects partial selection and row drag handle reorders flat rows
- **WHEN** 表格启用前置复选框列与行拖拽手柄列，当前仅部分可用行被选中，用户先观察并点击表头复选框，再拖动第 1 行手柄至第 3 行位置
- **THEN** 点击前表头复选框呈现半选（Indeterminate）态，点击后选中全部非禁用可见行；行拖拽在释放后按新顺序触发行重排回调并支持拖拽中按 `Escape` 取消

#### Scenario: Right-clicking a cell opens cascading context menu and exports CSV
- **WHEN** 用户在网格任意数据单元格上点击鼠标右键并在弹出的上下文菜单中选择“带表头复制”或“导出 CSV”
- **THEN** 网格将当前选区（或右键所在行）连同可见列标题序列化为标准 TSV/CSV 文本并写入宿主剪贴板或触发导出回调

#### Scenario: Column lock flags prevent dragging and unpinning via UI
- **WHEN** 某列配置 `lock_position(GridPin::Left)`、`lock_pinned(true)` 与 `suppress_movable(true)`
- **THEN** 用户无法将该列拖动至其他位置，且在列菜单与列管理面板中不可取消或变更其左侧固定状态

#### Scenario: Multi-row managed drag moves selected block together
- **WHEN** 启用 `draggable_rows(true)`、`row_drag_managed(true)` 与 `row_drag_multi_row(true)` 的扁平可写表格选中第 1 与第 3 行后拖动第 1 行手柄至第 5 行之后
- **THEN** 两行作为整体移动到目标位置并直接更新 `GridMutableRows` 顺序，按下 `Escape` 可在松手前完整取消

#### Scenario: Custom menu callbacks extend built-in context and header menus
- **WHEN** 调用方提供 `get_context_menu_items` 与 `get_main_menu_items` 回调并分别右键单元格与打开列菜单
- **THEN** 菜单展示内置项与针对当前行/列动态生成的自定义菜单项并可正常触发回调

### Requirement: Multi-column composite sorting, floating filter row, and global quick filter
虚拟数据表格 SHALL 支持 `Shift` 多列组合排序并在 `on_sort` 中输出完整优先级排序栈 `&[GridSortState]`，支持每列 `sorting_order` 循环集合、`nulls_order`（`First` / `Last`）、`sort_case_sensitive` 与 `post_sort_rows` 钩子；筛选体系 MUST 覆盖完整 `Text` / `Number` / `Date` 操作符（含 `!=`、`NotContains`、`EndsWith`、`IsBlank`、`IsNotBlank`）、`GridBlankFilterPolicy`、动态 Set Filter（自动提取唯一值、迷你搜索、其他列筛选联动缩减候选与全选当前搜索结果）、外部筛选（`is_external_filter_present` / `does_external_filter_pass`）、支持多词 AND/排除隐藏列/`get_quick_filter_text` 的全局快筛，以及与文本表达式双向同步的可视化 `AND / OR / NOT` 高级筛选构建器 UI。

#### Scenario: Shift-clicking multiple headers applies prioritized composite sort
- **WHEN** 用户先点击“区域”列升序排序，再按住 `Shift` 点击“延迟”列降序排序
- **THEN** “区域”与“延迟”表头分别显示排序序号 `1` 与 `2` 及对应方向箭头，数据先按区域升序排列、相同区域内再按延迟降序排列

#### Scenario: Typing in floating filter row narrows dataset and zero-match state resets filters
- **WHEN** 用户在“延迟”列的浮动筛选框输入 `> 120` 并输入不存在的全局快搜词 `"__none__"`，随后点击空状态下的“清空筛选”动作
- **THEN** 无匹配时展示本地化的“无匹配数据”提示与清空按钮，点击清空后所有列筛选与快搜条件被清除并立即恢复完整数据集

#### Scenario: Multi-sort callback emits full stack and nulls stay pinned independent of direction
- **WHEN** 数值列配置 `GridNullsOrder::Last`，用户先升序排“区域”再 `Shift` 降序排含空值的“延迟”列
- **THEN** `on_sort` 接收到完整长度为 2 的 `GridSortState` 切片，无论“延迟”为升序或降序，空值始终排在组内末尾

#### Scenario: Dynamic Set Filter cascades values and Visual Advanced Filter Builder edits nested logic
- **WHEN** 用户先按“区域 = East”过滤再打开“服务”列的 Set Filter，随后打开高级筛选构建器添加 `(Latency > 100 OR Errors != 0) AND NOT Status IS BLANK`
- **THEN** “服务”Set Filter 自动提取仅在 `East` 下出现的唯一值并支持迷你搜索勾选；可视化构建器生成的表达式与文本输入框实时同步并精确过滤投影结果

#### Scenario: External filter participates seamlessly in projection and grand totals
- **WHEN** `is_external_filter_present` 返回 `true` 且 `does_external_filter_pass` 仅放行高优先级行
- **THEN** 投影结果、分页总页数、Set Filter 级联值与 `Grand Total` 同步按外部筛选后的集合计算

### Requirement: Validated inline cell editing, change flash, and built-in visual cells
虚拟数据表格 SHALL 支持按 `(row, col)` 粒度的 `editable_fn` 动态可编辑控制、可选 `single_click_edit` 单击即编辑、`stop_editing_when_cells_lose_focus` 失焦策略（`Commit` / `Cancel` / `Ignore`），在单格编辑、整行编辑、填充与粘贴路径统一串联 `value_parser`、`validator` 与 `value_setter`；批量编辑 SHALL 支持单格撤销脏修改与提交前批量校验汇总；内置无时钟可视化单元格 MUST 涵盖 `DataBar`、`HeatColor`、`Progress`、`Sparkline`、`SparklineLine` 与支持基准线及极值点标记的 `SparklineArea`。

#### Scenario: Invalid inline draft blocks commit until fixed or cancelled with Escape
- **WHEN** 用户在配置了“必须大于 0”校验规则的数值单元格输入 `-5` 并按下 `Enter`，随后修改为 `42` 再按 `Tab`
- **THEN** 输入 `-5` 时单元格呈现错误边框与校验提示且阻止提交跳转，修改为 `42` 按 `Tab` 后成功提交并跳转至右侧下一个可编辑单元格

#### Scenario: Cell value change triggers highlight flash and settles to zero-FPS idle
- **WHEN** 启用了变更闪烁的表格某单元格通过编辑、粘贴或外部数据更新发生数值变化
- **THEN** 目标单元格呈现短时高亮背景过渡并在动画结束后自动回落至 0-FPS 静止待机

#### Scenario: Rendering DataBar and Sparkline visual cells with overflow tooltip
- **WHEN** 列定义分别配置了数据条、迷你折线模式以及文本截断悬停提示
- **THEN** 可视化列在固定行高内绘制抗锯齿比例数据条或趋势折线与等宽数字，超长截断文本列在指针悬停时展示完整文本提示

#### Scenario: Single-click edit respects editable_fn and lose-focus cancel policy
- **WHEN** 表格启用 `single_click_edit(true)` 与 `stop_editing_when_cells_lose_focus(GridLoseFocusPolicy::Cancel)` 且某列第 2 行 `editable_fn` 返回 `false`
- **THEN** 单击第 2 行不会激活编辑器；单击可编辑行直接进入编辑，修改草稿后点击外部会放弃修改并恢复原值

#### Scenario: Batch edit reverts a single dirty cell and blocks invalid batch commit
- **WHEN** 批量编辑模式下暂存 3 处修改，其中 1 处未通过校验，用户先单独撤销 1 处合法脏格再触发批量提交校验
- **THEN** 被撤销格立即恢复原值，校验汇总返回剩余非法格详情且在修正前阻止提交

### Requirement: Pinned top and bottom summary rows
虚拟数据表格 SHALL 在静态只读汇总行（`pinned_top_rows` / `pinned_bottom_rows`）之外，支持交互式数据行冻结（`enable_row_pinning` 与 `is_row_pinned` 返回 `Top` / `Bottom`），冻结数据行不随主体纵向滚动、横向与左/中/右固定列实时同步，并支持行内编辑与通过右键菜单执行 `Pin Top` / `Pin Bottom` / `Unpin`。

#### Scenario: Pinned bottom total row stays fixed vertically and syncs horizontally
- **WHEN** 表格配置了底部“合计”固定行且用户垂直滚动 10 万行主体数据并向右水平滚动中间列
- **THEN** 底部“合计”行始终紧贴主体视口底部不被滚出，同时其中间列随水平滚动精确平移、左右固定列保持边缘锁定

#### Scenario: User pins and edits a data row in the top pinned band
- **WHEN** 启用 `enable_row_pinning(true)` 后用户右键将第 20 行钉住至顶部并向下滚动至第 500 行，随后双击修改该冻结行某可编辑格
- **THEN** 该行始终留在主体顶部并与横向滚动对齐，修改后通过同一 `row_id` 与编辑回调正确写回

### Requirement: Row grouping with aggregations, hierarchical tree rows, and master-detail expansion
虚拟数据表格 SHALL 支持 `FullWidth`、`SingleColumn`、`MultipleColumns` 与 `AlignedColumns` 四种分组展示模式（`SingleColumn` / `MultipleColumns` 自动隐藏被分组源列）及 `group_hide_open_parents`，支持 `group_row_sticky` 滚动吸顶祖先分组头，支持自定义聚合函数 `agg_funcs` 与可选聚合值编辑回摊（按比例/均分/差值分配回叶子行）；树形数据 MUST 支持 `ParentId`、`DataPath`、`NestedChildren` 三种输入形态、保留祖先路径的树形筛选（`IncludeAncestors`）、父子联动勾选与树节点拖拽重挂父节点（`on_tree_move`）；主从明细 MUST 支持 `is_row_master` 按行控制可展开性与 `detail_height_fn` 动态明细行高。

#### Scenario: Grouping rows by column computes group aggregations and supports expand-all / collapse-all
- **WHEN** 表格启用按“区域”列分组并为“QPS”列配置求和聚合，用户触发“全部收起”后再点击单个分组头或按方向键右键展开
- **THEN** “全部收起”后仅保留各区域分组头行及组内行数与“QPS”求和摘要，点击或按右键后该区域子行恢复展开且滚动条总高度同步更新

#### Scenario: Expanding tree row and master-detail panel adjusts virtual row height
- **WHEN** 用户点击树形父级行展开子节点，或点击主从数据行的展开图标打开高度为 `160px` 的自定义详情子面板
- **THEN** 树形子行按层级缩进插入展示，主从展开面板以精确的动态行高嵌入当前行下方且保持虚拟滚动定位零跳变

#### Scenario: Sticky group header tracks scroll and custom aggregation computes group metric
- **WHEN** 启用 `group_row_sticky(true)` 与自定义中位数 `agg_funcs` 的多级分组表滚动至某展开分组中部
- **THEN** 当前所属祖先分组头行吸附于主体视口顶部并显示对应自定义聚合值，滚动离开该分组后平滑切换为下一分组头

#### Scenario: Tree data supports DataPath input, ancestor-preserving filter, and drag reparenting
- **WHEN** 树表使用 `DataPath` 构建层级并启用 `IncludeAncestors` 过滤及 `draggable_rows(true)`，用户输入仅匹配深层叶子的筛选词，随后清空筛选并将叶节点拖到另一父节点下
- **THEN** 过滤期间自动保留匹配的祖先路径节点；拖拽释放后通过 `on_tree_move` 上报新父节点并刷新缩进层级

### Requirement: Semantic part modifiers for data grid customization
虚拟数据表格 SHALL 提供类型安全的语义部位修饰契约（覆盖根容器、表头、浮动筛选栏、固定汇总行、数据行、单元格、底部状态栏与侧边列面板），允许调用方无侵入覆写特定部位样式。

#### Scenario: Customizing header and status bar via part modifiers
- **WHEN** 调用方通过部位修饰器为表头与底部状态栏覆写自定义背景色与内边距
- **THEN** 表头与状态栏应用自定义外观，而列宽拖拽、双轴滚动与选区交互保持完全正常

### Requirement: Undo/redo cell editing, default column sorting, and extended keyboard navigation
虚拟数据表格的撤销/重做栈 SHALL 在单格编辑、整行编辑、粘贴、剪切、清空、填充柄与批提交之外，支持记录受管行重排（`RowReorder`）与单元格批注变更（`NoteChange`）为可撤销事务，统一通过 `Ctrl+Z` / `Ctrl+Y` / `Ctrl+Shift+Z` 原子回放且不触发递归入栈。

#### Scenario: Compound paste and batch commit undo as a single transaction
- **WHEN** 用户在开启撤销/重做的表格中执行 2×2 区域粘贴并随后提交一次包含多格修改的批处理编辑，再连续按下两次 `Ctrl+Z`
- **THEN** 第一次撤销一次性恢复批处理提交的全部单元格，第二次撤销一次性恢复 2×2 粘贴前的全部单元格，且后续新编辑会清空重做栈

#### Scenario: Default sorter orders numeric columns numerically without custom closure
- **WHEN** 数值列仅配置 `numeric(true).sortable(true)` 且未提供自定义 `sorter`，用户点击该列表头升序排序
- **THEN** `"3"`、`"20"`、`"40"`、`"100"` 按真实数值顺序排列而非字典序

#### Scenario: Managed row reorder and note edit undo cleanly in sequence
- **WHEN** 开启撤销/重做的网格先后执行一次受管行拖拽重排与一次单元格批注修改，随后连续按下两次 `Ctrl+Z`
- **THEN** 第一次撤销恢复原批注状态，第二次撤销恢复原行顺序

### Requirement: Client pagination with page-size selector and row-number offsets
虚拟数据表格 SHALL 支持客户端分页切片（`pagination`、`pagination_page_size`、`pagination_page_size_selector`、`pagination_page` 与 `suppress_pagination_panel`），提供包含首/上/下/末页按钮与页大小切换器的分页栏 UI 及编程式导航 API；排序或筛选导致总行数减少时 MUST 自动钳制当前页至有效范围，且前置行号列 MUST 累加当前页偏移。

#### Scenario: Filtering clamps active page and page 2 offsets row numbers
- **WHEN** 55 行表格按每页 10 行切分，用户切换至末页（第 6 页）后确认第 2 页行号从 `11` 起始，再输入筛选词将匹配数降至 15 行
- **THEN** 总页数更新为 2 且当前页自动钳制到第 2 页，无越界空白页或失效索引

### Requirement: Full-row editing and typed Date, Number, and LargeText popup editors
虚拟数据表格 SHALL 支持按单元格或整行粒度（`GridEditType::FullRow`）进行内联编辑（整行编辑支持行内 `Tab` 跨列、点击同行切列、校验失败拦截并聚焦错误列、`Enter` 单事务原子提交、`Escape` 全部回滚以及点击外部自动提交并选中目标格），并内置带 `min`/`max`/`step`/`precision` 与 `Up`/`Down` 步进的 `Number` 编辑器、严格验证闰年与范围的 `Date`（`YYYY-MM-DD`）编辑器，以及自动聚焦、支持字符上限与 `Ctrl+Enter`/遮罩自动提交的 `LargeText` 多行弹窗编辑器。

#### Scenario: Full-row edit blocks invalid commit and undoes all fields together
- **WHEN** 用户在整行编辑模式下同时修改标题与超出上限的数量后按下 `Enter`，随后修正数量再按 `Enter` 提交并按一次 `Ctrl+Z`
- **THEN** 数量非法时整行拒绝提交且不产生部分写入，修正提交后所有变更写入单一撤销记录，一次 `Ctrl+Z` 同时还原全部字段

#### Scenario: Strict Date validator rejects non-digit and non-leap calendar dates
- **WHEN** 用户向 `Date` 列输入 `"abcd-ef-gh"` 或非闰年 `"2023-02-29"`
- **THEN** 校验器返回错误并阻止提交，而闰年 `"2024-02-29"` 校验通过

### Requirement: Dynamic row-group panel, aligned group rows, subtotals, and grand totals
虚拟数据表格 SHALL 支持顶部动态行分组筹码面板（`GridRowGroupPanelShow`）、表头菜单与 Columns 工具面板分组切换及聚合函数轮换（`Sum`/`Avg`/`Count`/`Min`/`Max`/`First`/`Last`），支持 `GridGroupDisplayType::AlignedColumns` 对齐列聚合行，支持组内小计行（`GridTotalRowPosition`）以及随筛选和编辑实时更新的自动总计行（`GridGrandTotalPosition::{Top, Bottom, PinnedTop, PinnedBottom}`）。

#### Scenario: Aligned group rows and live grand total update with filter changes
- **WHEN** 表格启用常驻行分组面板、`AlignedColumns` 模式、底部组小计与 `PinnedBottom` 自动总计，用户随后输入筛选条件
- **THEN** 分组行保持展开/折叠切换键且聚合值与列对齐，总计行立即重算为筛选后集合的聚合结果

### Requirement: Two-dimensional smart fill handle and collapsible column groups
虚拟数据表格 SHALL 支持水平/垂直双向填充柄（`GridFillHandleDirection::{Vertical, Horizontal, Both}`），默认保持向后兼容的循环重复填充，并支持通过 `fill_handle_smart_series(true)` 启用最小二乘线性序列外推（保留单位前缀/后缀，`Alt` 键回退至重复，`Escape` 取消，提交记为单一撤销记录）；同时支持多级列分组的默认折叠与展开切换（`open_by_default` 与 `GridColumnGroupShow::{Always, Open, Closed}`）。

#### Scenario: Opt-in smart series extrapolates vertically and horizontally with single undo
- **WHEN** 开启 `fill_handle_smart_series(true)` 后选中 `["10", "20"]` 向右或向下拖拽填充柄，再按 `Ctrl+Z`
- **THEN** 目标格填充 `["30", "40"]`（保留 `"ms"` 等单位前后缀），按 `Ctrl+Z` 一次还原全部填充格；未开启时默认循环重复 `["10", "20"]`

#### Scenario: Collapsible column group toggles Open and Closed columns
- **WHEN** 列分组配置 `open_by_default(false)` 且包含 `Always`、`Closed` 与 `Open` 列，用户点击分组头切换按钮
- **THEN** 初始仅显示 `Always` 与 `Closed` 列，点击展开后切换为显示 `Always` 与 `Open` 列

### Requirement: Integrated range charting, vertical Side Bar strip, and SparklineLine
虚拟数据表格的集成图表板 SHALL 在 `Bar`、`StackedBar`、`Line`、`Pie` 之外支持 `Area` 与 `Scatter` 图表类型并支持随数据实时刷新；右侧竖向 `Side Bar` 标签条 SHALL 支持 `Columns`、`Filters`、`Pivot` 与调用方自定义面板插槽（`GridSideBarPanel::Custom`）；底部状态栏 SHALL 支持可插拔面板列表（`TotalRowCount`、`FilteredRowCount`、`SelectedRowCount`、`SelectionAggregations` 与自定义面板）。

#### Scenario: Opening range chart panel and toggling Side Bar tabs
- **WHEN** 用户在启用图表与侧边栏条的网格中点击工具栏图表按钮并依次切换 `StackedBar`/`Line`/`Pie`，随后点击侧边栏 `Columns`/`Filters` 图标
- **THEN** 内嵌图表板按所选类型无裁切实时渲染并在关闭后卸载，侧边栏准确打开、切换与收起对应工具面板且保持 0-FPS 静止待机

#### Scenario: Switching to Scatter chart, opening Pivot panel, and rendering custom Status Bar item
- **WHEN** 网格配置自定义状态栏项、自定义侧栏面板及 `enable_charts(true)`，用户打开图表切换为 `Scatter` 并点击侧栏 `Pivot` 标签
- **THEN** 散点图按当前数据范围实时渲染无裁切，侧栏切换至实时透视配置区，状态栏准确呈现总行数、筛选后行数与自定义面板内容

### Requirement: Typed value pipeline, data type inference, and shared defaultColDef
虚拟数据表格 MUST 提供分离原始值与呈现格式的 `GridCellValue` 与 `GridCellDataType`（`Auto` 自动推断），支持 `value_getter`、`value_formatter`、`value_parser`、`value_setter`、`key_creator`、`equals` 以及全局共享 `GridDefaultColDef`（单列显式属性优先级高于全局默认）。

#### Scenario: Formatted number sorts and aggregates by raw numeric value
- **WHEN** 金额列配置 `value_getter` 返回 `GridCellValue::Number(1200.5)` 且 `value_formatter` 输出 `"$1,200.50"`
- **THEN** 单元格显示 `"$1,200.50"`，而排序、数值筛选、求和聚合与公式求值均严格使用原始值 `1200.5`

#### Scenario: GridDefaultColDef supplies defaults overridden by per-column settings
- **WHEN** `default_col_def` 统一开启 `sortable(true)` 与 `resizable(true)`，仅“备注”列显式设置 `sortable(false)`
- **THEN** 其余列自动可排序且可调宽，“备注”列不可排序但仍可调宽

### Requirement: Incremental row transactions and push-based ViewportRowModel
虚拟数据表格 SHALL 提供基于稳定 `row_id` 的 `GridTransaction`（`add` / `add_index` / `update` / `remove_ids`）与 `GridMutableRows`（同步 `apply` 与异步合批 `apply_async` / `flush_async`），保持选中、展开态、批注与滚动位置稳定；并 SHALL 提供推送式 `GridViewportFeed`（`ViewportRowModel`），按可见行窗口回调 `on_range_change(first, last)` 并按需推送/驱逐行切片。

#### Scenario: Async transactions coalesce add, update, and remove without losing selection
- **WHEN** 表格绑定 `GridMutableRows` 且用户已选中 `"r-2"`，业务连续入队更新 `"r-2"`、删除 `"r-1"` 与插入 `"r-99"` 的异步事务并调用 `flush_async`
- **THEN** 全部变更按一次版本推进原子生效，`"r-2"` 仍保持选中并触发变更闪烁，投影与聚合缓存同步刷新

#### Scenario: Viewport feed delivers sparse slices on scroll
- **WHEN** 表格绑定总行数 50,000 的 `GridViewportFeed` 并向下滚动至第 10,000 行附近
- **THEN** `on_range_change` 上报新的可视行区间，调用 `push_rows` 注入对应区间数据后视口即时呈现且未加载行显示占位

### Requirement: Dynamic row heights, text-wrap auto-height, body cell spanning, and generic full-width rows
虚拟数据表格 SHALL 通过惰性 `RowHeightLayout` 前缀和引擎（统一固定行高时不分配）支持 `get_row_height`、`wrap_text + auto_height` 自适应行高、表体动态 `col_span`（不跨越固定列分区）、表体 `row_span`（显式回调或连续同值自动合并），以及基于 `is_full_width_row` / `full_width_render` 的通用通栏行。

#### Scenario: Wrapped auto-height cell expands row height and body colSpan/rowSpan align accurately
- **WHEN** 列开启 `wrap_text(true).auto_height(true)` 且另一列开启连续同值 `row_span`，另有记录匹配 `is_full_width_row`
- **THEN** 长文本行自动撑高且虚拟滚动总高准确，同值相邻行合并跨行绘制无重影，通栏行独立横跨整表宽度

### Requirement: Live in-grid Pivot Mode with multi-level pivot columns
虚拟数据表格 MUST 支持表内实时 `pivot_mode` 切换与多级 `pivot_columns` 配置，在侧栏提供 `Row Groups`、`Column Labels (Pivot)` 与 `Values` 拖拽/管理区，无需外部重建网格即可动态生成嵌套透视列组、交叉聚合值与总计行（同时保留并升级独立 `build_pivot` 辅助函数以支持多级 `pivot_fields`）。

#### Scenario: Toggling Pivot Mode live generates nested pivot column headers
- **WHEN** 用户在侧栏打开 `Pivot Mode` 开关，将 `"region"` 与 `"quarter"` 设为透视列维度、`"revenue"` 设为求和度量
- **THEN** 表格即时重算并呈现两级嵌套透视列头与对应汇总数据，关闭 `Pivot Mode` 后恢复原明细视图

### Requirement: Cell-level formula DAG engine with cross-row range references and inline autocomplete
虚拟数据表格的 `formula/` 子系统 SHALL 在同行计算列之外支持单元格级自由公式覆盖（`=...`）、跨行单元格与矩形区域引用（如 `A1`、`$B$2`、`A1:B10`）、有向无环图（DAG）拓扑重算、环引用检测与标准错误值（`#CIRC!`、`#DIV/0!`、`#REF!`、`#NAME?`、`#VALUE!`、`#NUM!`），并在输入公式时提供列名/函数自动补全与引用区域高亮。

#### Scenario: Range formula recalculates on upstream edit and reports cycle errors explicitly
- **WHEN** 用户在某格输入 `=SUM(B1:B3)` 后修改 `B2` 的数值，并在另一互引单元格制造循环引用
- **THEN** `B2` 变更触发拓扑重算更新汇总格结果，互引单元格显示 `#CIRC!` 而不会栈溢出或死循环

### Requirement: Enhanced full-grid Find with whole-word, safe linear-time regex, and scoped targets
虚拟数据表格的 `Find` 功能 SHALL 在大小写敏感与多命中计数之上，支持 `whole_word` 整词匹配、零依赖线性时间无回溯安全正则（`regex`）、`include_group_rows` / `include_pinned_rows` 查找范围开关以及可选服务端查找回调钩子。

#### Scenario: Whole-word and regex Find match accurately without catastrophic backtracking
- **WHEN** 分别开启 `whole_word` 搜索 `"err"`（排除 `"error"`）与开启 `regex` 搜索 `"(a+)+$"` / `"srv-\\d{2}"`
- **THEN** 整词模式仅命中独立词 `"err"`，正则模式准确高亮目标且对易回溯模式在线性时间内返回无卡死

### Requirement: Pure-Rust embedded CJK PDF font subsetter and enhanced Excel/PDF export
PDF 导出 MUST 在零新增外部依赖与 `#![forbid(unsafe_code)]` 约束下，通过纯 Rust SFNT/TTC 解析与字形闭包子集化输出 `Type0 / CIDFontType2 (Identity-H)` 与完整 `/ToUnicode` CMap（支持调用方传入 `GridPdfFont::Bytes` 或非 ASCII 时按需发现系统静态 CJK 字体 `GridPdfFont::SystemFallback`），pure ASCII 保持 Type1 Helvetica 快速路径；Excel `.xlsx` 导出 SHALL 支持多工作表（`GridExcelSheet`）、公式 `<f>`、批注（`xl/comments1.xml`）、主从明细展开与列样式配置。

#### Scenario: Exporting CJK grid to PDF embeds subsetted CIDFontType2 with ToUnicode CMap
- **WHEN** 导出包含中英文混合内容的表格为 PDF（使用 `SystemFallback` 或传入 TTF/TTC 字节）
- **THEN** 输出合法的 PDF 1.4 字节流，包含 `/Subtype /Type0`、`/Subtype /CIDFontType2`、`/Encoding /Identity-H`、`/FontFile2` 与 `/ToUnicode` CMap，中文字符不再被替换为 `?` 且可复制检索

#### Scenario: Multi-sheet Excel export includes formulas and cell notes
- **WHEN** 调用增强 Excel 导出配置多个工作表、公式列与批注数据
- **THEN** 生成的 `.xlsx` 包包含对应多份 worksheet XML、`<f>` 公式节点与 `xl/comments1.xml` 批注定义

### Requirement: Unified full-grid GridState JSON persistence and semantic subdirectory architecture
虚拟数据表格 SHALL 提供统一的 `GridState` `serde` JSON 快照导出与恢复（涵盖列宽/序/显隐/固定/弹性、排序、全部筛选层、行分组、实时透视配置、展开/折叠键、`selected_row_ids`、分页页码/页大小与活动图表），且 `crates/antd-desktop/src/data_grid/` MUST 按 `AGENTS.md` 约定组织为 `model/`、`query/`、`interact/`、`formula/`、`export/`、`view/` 语义子目录与顶层薄装配入口。

#### Scenario: Full GridState snapshot round-trips analysis and selection state
- **WHEN** 用户配置列排序/隐藏、多级分组、筛选条件、选定 `selected_row_ids` 与第 2 页页码后调用 `snapshot_grid_state` 导出 JSON 并恢复到新挂载实例
- **THEN** 新实例精确还原上述全部布局、分析、筛选、展开、分页与稳定主键选区状态
