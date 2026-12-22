# Tasks

## 1. 公共滚动条下沉、`inline_controls` 共享提炼、`DataGridLocale` 拆分与列虚拟化骨架

- [x] 1.1 将 `overlay_scrollbar.rs` 下沉至 `crates/antd-primitives/src/primitives/overlay_scrollbar.rs`（`antd-primitives/Cargo.toml` 引入 `rune-headless`），新增 `OverlayScrollBarInsets { top, bottom, left, right }` 支持表头与左右固定区避让并在 `antd-widgets` 重导出；从 `PropertyGrid` 提炼共享桌面高密度原子控件模块 `crates/antd-desktop/src/inline_controls/`（`InlineTextInput`/`InlineSearchInput`、`InlineNumberInput`、`InlineSelect`、`InlineSwitch`、三态 `InlineCheckbox`）并重构 `PropertyGrid` 复用该模块；通过 `cargo test -p antd-primitives`、`cargo test -p antd-rune --test listy_parity` 与 `cargo test -p antd-desktop property_grid` 验证零退化
- [x] 1.2 将 `DataGridLocale` 拆分至 `crates/antd-desktop/src/locale/data_grid.rs`（补齐筛选条件、聚合指标、列面板、级联右键菜单、空态/无匹配/加载与编辑校验的 `en-US` / `zh-CN` 词条），并将 `crates/antd-desktop/src/data_grid/` 解耦重构为模块化骨架（单文件均 `< 800` 行），落地 `PartModifiers<DataGridPart>`、`GridColumn::flex(f32)` 弹性列宽 + `size_columns_to_fit`、`GridColumnState` JSON 快照导入导出、默认溢出常驻双轴 `OverlayScrollBar`、固定拓扑 `loading` 遮罩以及带激活/编辑列钉住保活滞回带的 50+ 列水平列虚拟化（`virtual_columns`）；通过 `cargo test -p antd-desktop locale` 与 `cargo test -p antd-desktop data_grid` 验证 100k 行滑块零重建瞬跳、`flex` 列撑满、JSON 快照往返与 60 列水平虚拟化

## 2. 多级合并表头、前置系统列（复选框/行号/行拖拽）、多列排序与浮动筛选/快搜

- [x] 2.1 在 `data_grid/{column,header,column_dnd}.rs` 实现多级嵌套合并表头（`GridColumnGroup`）、可选前置行号列、复用三态 `InlineCheckbox` 的前置复选框选择列（表头全选、半选 Indeterminate、禁用行跳过与 `Shift` 区间勾选），以及复用 `antd_primitives::dnd::SortableContext` 的扁平行拖拽调序手柄列（`draggable_rows`，支持 `Escape` 取消）；通过 `RuneTestHarness` 验证多级表头跨列宽度、复选框全选/半选流转与行拖拽排序（`cargo test -p antd-desktop data_grid`）
- [x] 2.2 在 `data_grid/{row_model,header,virtual_body}.rs` 实现 `Shift + 点击` 多列组合排序（`Vec<GridSortState>` 与表头 `1/2/3` 优先级徽标）、基于 `inline_controls` 的表头下方常驻浮动筛选输入行（文本包含/前缀/等于、数值 `=`/`>`/`<`/区间、枚举集合过滤）、`quick_filter` 跨列即时快搜，以及无匹配结果时的专属空态与 `DesktopActionButton` 一键清空筛选按钮；通过 `cargo test -p antd-desktop data_grid` 验证多列优先级排序、100k 行条件/快搜过滤缓存命中与一键清空恢复

## 3. Excel 二维框选、填充柄、剪切/清空/铺满粘贴与状态栏实时数值聚合

- [x] 3.1 在 `data_grid/range_selection.rs` 直接复用 `rune_headless::{CellCoord, CellSelection, format_tsv_range, plan_tsv_paste_in_range}` 实现二维单元格矩形指针拖拽框选、右下角 `6×6` 填充柄（Fill Handle，`DragSession` 目标预览与 `Escape` 回滚）、`Mod+C` / 带表头复制 / RFC CSV 导出、`Mod+X` 剪切、`Delete`/`Backspace` 批量清空可编辑选区，以及 `Mod+V` TSV 矩阵粘贴与 `1×1` 单值跨选区自动铺满粘贴；通过 `RuneTestHarness` + `HeadlessHost` 验证二维拖选、`Escape` 填充回滚、单值铺满粘贴、`Delete` 清空与 CSV/TSV 复制（`cargo test -p antd-desktop data_grid`）
- [x] 3.2 在 `data_grid/status_bar.rs` 实现按选区版本缓存的数值聚合计算引擎（支持显式 `numeric_extractor` 与数值文本解析），在底部状态栏以 `theme.font_tabular` 与本地化标签实时展示选区 `Count`、`Sum`、`Avg`、`Min`、`Max`；通过 `cargo test -p antd-desktop data_grid` 验证中英文切换下的框选数值聚合精度与滚动帧零重算

## 4. 带合法性校验的内联单元格编辑、值变更闪烁与内置条件可视化单元格

- [x] 4.1 在 `data_grid/editing.rs` 直接驱动 `rune_headless::GridEditState` 并挂载 `inline_controls`（`Text`、`Number`、`Select`、`Switch` 及自定义 `Slot`），支持双击 / `F2` / `Enter` / 字符直输替换唤醒、列级 `validator` 非法输入红框拦截与错误提示、`Enter` / `Shift+Enter` / `Tab` / `Shift+Tab` 四向自动跨格流转（自动 `scroll_into_view` 且在水平列虚拟化下保活编辑列）与 `Escape` 撤销回滚，并落地改值后的 `cell_flash_on_change` 高亮过渡（静止后回落 0-FPS）、动态行/格条件样式（`row_style` / `cell_style`）及长文本截断溢出 `.help(...)` 提示；通过 `RuneTestHarness` 验证非法校验拦截、四向跨格跳转、`Escape` 原值恢复与闪烁后 0-FPS 待机（`cargo test -p antd-desktop data_grid`）
- [x] 4.2 在 `data_grid/visual_cells.rs` 复用 `antd_primitives::CircularArc` 与纯矢量无时钟（`clock = false`）节点实现 `DataBar` 比例色条、`HeatColor` 热力规则着色、`Progress` 进度条与 `Sparkline` 迷你趋势折线；通过 `cargo test -p antd-desktop data_grid` 验证可视化单元格挂载与静态 0-FPS 待机合规

## 5. 顶/底部固定汇总行、行分组聚合、树形行、主从展开面板与列面板/级联右键菜单

- [x] 5.1 在 `data_grid/{row_model,virtual_body}.rs` 实现同视口 `.sticky_top` / `.sticky_bottom` 固定顶/底汇总行（`pinned_top_rows` / `pinned_bottom_rows`，与左中右固定列零延迟水平同步），以及统一 `DisplayRowNode` 扁平投影支撑的单/多列行分组折叠与组内 `Count/Sum/Avg/Min/Max` 聚合、复用 `rune_headless::{TableRowNesting, decide_treegrid_key}` 的父子树形层级行（支持 `Left`/`Right` 方向键导航、默认展开深度与一键全部展开/全部收起）、和基于 `El::virtual_row_heights_erased` 的可变行高 Master/Detail 行内子详情展开面板；通过 `cargo test -p antd-desktop data_grid` 验证汇总行双轴同步、分组全展开/全收起、`Left`/`Right` 树导航与异高详情面板滚动零跳变
- [x] 5.2 在 `data_grid/tool_panel_menu.rs` 复用 `InlineSearchInput` + `InlineCheckbox` + `SortableContext` + `DesktopActionButton` 实现右侧可折叠列管理工具面板（列搜索、显隐、Pin 切换、拖拽调序、撑满视口/重置），并 **100% 复用 `crate::context_menu::{ContextMenu, ContextMenuItem, StandardEditAction}`** 统一替换旧手写列头菜单及实现单元格右键级联上下文菜单（剪切、复制、带表头复制、粘贴、清空、导出 CSV/TSV 级联子菜单、固定列级联子菜单、全部展开/收起、撑满视口/自适应/重置列）；通过 `RuneTestHarness` 验证列面板联动、右键级联菜单视口翻转与 `Escape` 焦点归还（`cargo test -p antd-desktop data_grid`）

## 6. Gallery / Pro 旗舰演示升级、全矩阵性能门禁与 DX12 视觉验收

- [x] 6.1 升级 `examples/antd-gallery/src/desktop_docs/data_grid_doc.rs`（展示 100k 行 + 超宽列双轴滚动条、多级表头、弹性列宽与 JSON 列状态快照、多列排序 + 浮动筛选 + 快搜、Excel 二维框选聚合 + 带校验内联编辑 + 填充柄 + 值变更闪烁、行分组聚合/树形/Master-Detail/底部合计行、列管理侧栏、级联右键导出与条件可视化单元格，同时为 `antd-gallery` 主视口按需接入共享 `OverlayScrollBar`）及 `examples/antd-pro/src/live_grid.rs`，同步导出新增公共类型至 `antd_desktop::prelude` 与 `antd_rune::prelude`
- [x] 6.2 运行 `RuneTestHarness` 8 维（Light/Dark × Standard/IdeDense × en-US/zh-CN）矩阵测试、100k 行滚动帧预算回归（`RUNE_COMMIT_BUDGET_MS` 零每帧整树重扫与 0-FPS 待机断言）、`uv run --project tools/parity parity manifest` + `parity check` + `pytest tools/parity/tests -q`，使用 `--profile test-quick --features dev-knobs` 捕获并逐张审阅 DX12 `--snap` / `--strip` 快照，确认 `cargo check --workspace --all-targets` 零警告、全仓 `.rs` 文件均 `< 800` 行且 `cargo test --workspace` 全绿通过

## Workflow follow-up

- 在全部无头交互测试、8 维矩阵、Parity 门禁与 DX12 视觉快照审阅通过后，使用 `/opsx-archive` 归档本变更并同步主规范库。
