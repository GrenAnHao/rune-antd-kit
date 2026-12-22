# desktop-virtual-data-grid Specification

## Purpose

提供面向桌面大规模本地数据集的高性能虚拟滚动数据表格组件，支持吸顶表头、左右固定列、零漂移列宽拖拽、区间多选与剪贴板导出、单元格内联浮层交互及完整的多语言状态文案。

## Requirements

### Requirement: Virtualized row rendering with sticky header and pinned columns
虚拟数据表格 MUST 仅实例化当前视口及缓冲窗口内的可见数据行（并在开启水平列虚拟化时仅挂载中间可视列与占位间隙，同时对当前聚焦或正在内联编辑的列强制保活不卸载）以支撑十万行 × 五十列以上规模的流畅滚动，默认渲染溢出可见的双轴滚动条（垂直轨道避开吸顶头部区域，水平轨道对齐左右固定列之间的中间滚动区），支持保持滚动偏移的加载遮罩，并在静止后保持 0-FPS 待机。

#### Scenario: Scrolling 100,000 rows keeps constant mounted row budget
- **WHEN** 虚拟数据表格绑定 100,000 条记录并连续垂直快速滚动或拖拽垂直滚动条滑块跳转至中部任意偏移位置
- **THEN** 仅视口可见区及缓冲区行节点被构建，滑块拖拽过程中不触发整树视图重建且支持 `Escape` 回滚，静止后回落至 0-FPS 待机，表头始终固定在视口顶部

#### Scenario: Wide 60-column grid virtualizes offscreen center columns while pinning active editor
- **WHEN** 虚拟数据表格启用水平列虚拟化并绑定 60 列，用户在第 5 列激活内联编辑后向右水平滚动越过第 30 列
- **THEN** 左右固定列常驻吸附于两侧边缘，中间区域仅实例化当前水平视口缓冲列及被保活的第 5 列，编辑框焦点与未提交草稿不丢失

#### Scenario: Loading overlay preserves scroll offset without unmounting rows
- **WHEN** 用户将 10 万行网格滚动至第 5,000 行并开启表格加载状态
- **THEN** 主体视口上方叠加半透明加载指示遮罩且底层第 5,000 行附近的可见行与垂直滚动位置保持不变

### Requirement: Zero-drift interactive column resizing and auto-fit
虚拟数据表格的可调宽列头边缘 SHALL 支持按下记录起始列宽、按绝对指针偏移实时调整列宽、`Escape` 取消回滚、双击分隔线按内容自动适配宽度，同时支持弹性比例列宽（`flex`）自动撑满视口剩余空间、一键将所有可见列撑满视口宽度，以及导出与恢复包含列宽、列顺序、显隐、固定位置与排序状态的 JSON 快照。

#### Scenario: Dragging column divider and pressing Escape restores original width
- **WHEN** 用户拖动某列右侧分隔线将该列从 `160px` 拉宽至 `280px` 并在松开鼠标前按下 `Escape`
- **THEN** 该列宽度立即无漂移地恢复至初始的 `160px`

#### Scenario: Flex columns fill remaining viewport width and column state round-trips via JSON
- **WHEN** 表格包含配置了弹性权重的列且视口宽度大于固定列总宽，随后用户隐藏一列、调整列宽并导出列状态 JSON 快照再重新应用该快照
- **THEN** 弹性列在最小与最大宽度约束内按权重消除右侧空白间隙，重新应用 JSON 快照后所有列宽、显隐、顺序、固定状态与排序顺序精确还原

### Requirement: Desktop range selection, clipboard export, and context-aware inline cells
虚拟数据表格 SHALL 支持行级单选/`Mod` 点选/`Shift` 连选与二维单元格矩形指针拖拽框选，支持选区右下角填充柄（Fill Handle）拖拽批量复制填充（按 `Escape` 撤销回滚），支持 `Mod+C`（含可选表头）、CSV/TSV 导出、`Mod+X` 剪切、`Delete`/`Backspace` 批量清空可编辑选区，以及 `Mod+V` 将剪贴板 TSV 矩阵（或单格跨选区铺满）粘贴回填，并向自定义单元格插槽传递完整渲染上下文。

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
虚拟数据表格 SHALL 支持多级嵌套合并表头分组，内置可选前置行号列、全选/半选复选框选择列与扁平行拖拽调序手柄列，提供可搜索的列管理工具面板（显隐切换、左右固定切换、拖拽调序、撑满视口与重置）以及支持级联子菜单的内置单元格/表头右键上下文菜单（剪切、复制、带表头复制、粘贴、清空、导出 CSV、固定列、全部展开/收起、自适应与重置列）。

#### Scenario: Toggling column visibility and pinning from column tool panel
- **WHEN** 用户打开列管理面板取消勾选某中间列并将另一列切换为固定到右侧
- **THEN** 被隐藏列立即从表头与数据行卸载，被固定列移入右侧吸附分组并保持其余列顺序与滚动状态一致

#### Scenario: Header checkbox reflects partial selection and row drag handle reorders flat rows
- **WHEN** 表格启用前置复选框列与行拖拽手柄列，当前仅部分可用行被选中，用户先观察并点击表头复选框，再拖动第 1 行手柄至第 3 行位置
- **THEN** 点击前表头复选框呈现半选（Indeterminate）态，点击后选中全部非禁用可见行；行拖拽在释放后按新顺序触发行重排回调并支持拖拽中按 `Escape` 取消

#### Scenario: Right-clicking a cell opens cascading context menu and exports CSV
- **WHEN** 用户在网格任意数据单元格上点击鼠标右键并在弹出的上下文菜单中选择“带表头复制”或“导出 CSV”
- **THEN** 网格将当前选区（或右键所在行）连同可见列标题序列化为标准 TSV/CSV 文本并写入宿主剪贴板或触发导出回调

### Requirement: Multi-column composite sorting, floating filter row, and global quick filter
虚拟数据表格 SHALL 支持按住 `Shift` 点击多列依次叠加组合排序并显示排序优先级序号角标，支持在表头下方开启常驻浮动筛选输入行以执行文本（包含/前缀/等于）、数值（等于/大于/小于/区间）及枚举集合过滤，支持全局快搜跨列即时过滤，并在过滤结果为空时展示专属“无匹配结果”状态与一键清空筛选入口。

#### Scenario: Shift-clicking multiple headers applies prioritized composite sort
- **WHEN** 用户先点击“区域”列升序排序，再按住 `Shift` 点击“延迟”列降序排序
- **THEN** “区域”与“延迟”表头分别显示排序序号 `1` 与 `2` 及对应方向箭头，数据先按区域升序排列、相同区域内再按延迟降序排列

#### Scenario: Typing in floating filter row narrows dataset and zero-match state resets filters
- **WHEN** 用户在“延迟”列的浮动筛选框输入 `> 120` 并输入不存在的全局快搜词 `"__none__"`，随后点击空状态下的“清空筛选”动作
- **THEN** 无匹配时展示本地化的“无匹配数据”提示与清空按钮，点击清空后所有列筛选与快搜条件被清除并立即恢复完整数据集

### Requirement: Validated inline cell editing, change flash, and built-in visual cells
虚拟数据表格 SHALL 支持通过双击、`F2`、`Enter` 或直接键入字符唤醒可编辑单元格的内联编辑器（内置文本、数值、下拉单选、布尔开关及自定义编辑器），支持编辑值合法性校验拦截、`Enter`/`Shift+Enter` 上下提交跳转、`Tab`/`Shift+Tab` 左右跨格跳转与 `Escape` 取消回滚，支持值变更后的高亮闪烁提示、动态行/格条件样式、长文本截断悬停提示，以及数据条、热力底色、进度条与迷你折线内置可视化单元格。

#### Scenario: Invalid inline draft blocks commit until fixed or cancelled with Escape
- **WHEN** 用户在配置了“必须大于 0”校验规则的数值单元格输入 `-5` 并按下 `Enter`，随后修改为 `42` 再按 `Tab`
- **THEN** 输入 `-5` 时单元格呈现错误边框与校验提示且阻止提交跳转，修改为 `42` 按 `Tab` 后成功提交并跳转至右侧下一个可编辑单元格

#### Scenario: Cell value change triggers highlight flash and settles to zero-FPS idle
- **WHEN** 启用了变更闪烁的表格某单元格通过编辑、粘贴或外部数据更新发生数值变化
- **THEN** 目标单元格呈现短时高亮背景过渡并在动画结束后自动回落至 0-FPS 静止待机

#### Scenario: Rendering DataBar and Sparkline visual cells with overflow tooltip
- **WHEN** 列定义分别配置了数据条、迷你折线模式以及文本截断悬停提示
- **THEN** 可视化列在固定行高内绘制抗锯齿比例数据条或趋势折线与等宽数字，超长截断文本列在指针悬停时展示完整文本提示

### Requirement: Pinned top and bottom summary rows
虚拟数据表格 SHALL 支持配置不随主体垂直滚动的顶部固定行（`pinned_top_rows`）与底部固定汇总行（`pinned_bottom_rows`），且固定行的左固定列、中间水平滚动列与右固定列 MUST 与主体列宽及水平滚动偏移实时对齐。

#### Scenario: Pinned bottom total row stays fixed vertically and syncs horizontally
- **WHEN** 表格配置了底部“合计”固定行且用户垂直滚动 10 万行主体数据并向右水平滚动中间列
- **THEN** 底部“合计”行始终紧贴主体视口底部不被滚出，同时其中间列随水平滚动精确平移、左右固定列保持边缘锁定

### Requirement: Row grouping with aggregations, hierarchical tree rows, and master-detail expansion
虚拟数据表格 SHALL 支持按单列或多列对数据行进行可折叠分组并自动计算组内 `Sum`、`Avg`、`Count`、`Min`、`Max` 聚合值，支持父子树形层级数据（Tree Data）的缩进折叠展开、`Left`/`Right` 方向键树形导航、默认展开深度与一键全部展开/全部收起，并支持可变行高的主从详情行（Master/Detail）内联展开自定义子面板。

#### Scenario: Grouping rows by column computes group aggregations and supports expand-all / collapse-all
- **WHEN** 表格启用按“区域”列分组并为“QPS”列配置求和聚合，用户触发“全部收起”后再点击单个分组头或按方向键右键展开
- **THEN** “全部收起”后仅保留各区域分组头行及组内行数与“QPS”求和摘要，点击或按右键后该区域子行恢复展开且滚动条总高度同步更新

#### Scenario: Expanding tree row and master-detail panel adjusts virtual row height
- **WHEN** 用户点击树形父级行展开子节点，或点击主从数据行的展开图标打开高度为 `160px` 的自定义详情子面板
- **THEN** 树形子行按层级缩进插入展示，主从展开面板以精确的动态行高嵌入当前行下方且保持虚拟滚动定位零跳变

### Requirement: Semantic part modifiers for data grid customization
虚拟数据表格 SHALL 提供类型安全的语义部位修饰契约（覆盖根容器、表头、浮动筛选栏、固定汇总行、数据行、单元格、底部状态栏与侧边列面板），允许调用方无侵入覆写特定部位样式。

#### Scenario: Customizing header and status bar via part modifiers
- **WHEN** 调用方通过部位修饰器为表头与底部状态栏覆写自定义背景色与内边距
- **THEN** 表头与状态栏应用自定义外观，而列宽拖拽、双轴滚动与选区交互保持完全正常

### Requirement: Undo/redo cell editing, default column sorting, and extended keyboard navigation
虚拟数据表格 SHALL 支持可配置的单元格编辑撤销/重做栈（覆盖单格编辑、整行编辑、粘贴、剪切、清空、填充柄及批处理提交，支持深度上限淘汰、`Ctrl+Z` / `Ctrl+Y` / `Ctrl+Shift+Z` 快捷键、工具栏与上下文菜单入口及编程式 API），支持在列仅开启 `sortable(true)` 而未指定自定义比较器时自动按数值或文本顺序排序，并支持 `PageUp`、`PageDown`、`Ctrl+Arrow`、`Ctrl+Home`/`Ctrl+End`（含 `Shift` 扩展选区）及 `Tab`/`Shift+Tab` 网格内跨行换行导航。

#### Scenario: Compound paste and batch commit undo as a single transaction
- **WHEN** 用户在开启撤销/重做的表格中执行 2×2 区域粘贴并随后提交一次包含多格修改的批处理编辑，再连续按下两次 `Ctrl+Z`
- **THEN** 第一次撤销一次性恢复批处理提交的全部单元格，第二次撤销一次性恢复 2×2 粘贴前的全部单元格，且后续新编辑会清空重做栈

#### Scenario: Default sorter orders numeric columns numerically without custom closure
- **WHEN** 数值列仅配置 `numeric(true).sortable(true)` 且未提供自定义 `sorter`，用户点击该列表头升序排序
- **THEN** `"3"`、`"20"`、`"40"`、`"100"` 按真实数值顺序排列而非字典序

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
虚拟数据表格 SHALL 支持 `enable_charts(true)` 在右键上下文菜单提供 `"Chart Range"` 子菜单（支持 `Bar`、`StackedBar`、`Line`、`Pie`），支持工具栏 `Chart` 按钮与编程式 `create_range_chart`/`close_grid_chart` 打开实时随数据更新且静止 0-FPS 待机的内嵌图表板；支持右侧竖向 `Side Bar` 标签条（`show_side_bar(true)`）快捷切换 `Columns`/`Filters` 工具面板；内置 `Sparkline` 显示最新采样数值并新增 `SparklineLine` 折线趋势渲染。

#### Scenario: Opening range chart panel and toggling Side Bar tabs
- **WHEN** 用户在启用图表与侧边栏条的网格中点击工具栏图表按钮并依次切换 `StackedBar`/`Line`/`Pie`，随后点击侧边栏 `Columns`/`Filters` 图标
- **THEN** 内嵌图表板按所选类型无裁切实时渲染并在关闭后卸载，侧边栏准确打开、切换与收起对应工具面板且保持 0-FPS 静止待机
