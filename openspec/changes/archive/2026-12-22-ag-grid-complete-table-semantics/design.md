# Design

## Context

动机见 `proposal.md` - Why，规范契约见 `specs/desktop-virtual-data-grid/spec.md`。当前工作区采用严格的 6-Crate 单向无环分层（`antd-tokens -> antd-primitives -> {antd-widgets, antd-desktop} -> antd-pro-kit -> antd-rune`），所有 crate 强制 `#![forbid(unsafe_code)]` 与 `unused_must_use = "deny"`，禁止生产态 `thread_local!`，稳态保持 0-FPS 待机并守住 100k 行滚动帧预算。

依据 `AGENTS.md` 对大型复杂组件的要求（以 ~800–1200 行作为软可读性启发，按真实领域边界拆分，**当复杂组件 submodules 增多时应归入语义子目录而非平铺目录**），本设计将现有 54 个平铺 `.rs` 文件及新增模块重组为 6 个语义子目录，同时遵循用户已确认的四项决策：
1. **全部范围（P0 + P1 + P2）**；
2. **开发阶段直接重构，不保留历史兼容垫片**；
3. **行选择全面迁至稳定 `row_id` 主键**；
4. **PDF CJK 导出采用方案 A：零新外部依赖、纯 Rust SFNT/TTC 子集化 + 按需系统静态字体回退/调用方字节传入**。

### 语义投影管线

```mermaid
flowchart LR
    Src["数据源 (Client / Mutable / Infinite / Server-Side / Viewport)"] --> Val["值读写层 (DataType / Getter / Formatter / Parser / Setter / Formula DAG)"]
    Val --> Flt["筛选管线 (Set / Column / Multi / Floating / Quick / Advanced / External)"]
    Flt --> Srt["排序管线 (Multi-Sort / Custom / Nulls / Post-Sort)"]
    Srt --> Grp["结构投影 (Flat / Group+Agg / Live Pivot / Tree / Master-Detail / FullWidth)"]
    Grp --> Tot["汇总与固定行 (Group Total / Grand Total / Pinned Data & Summary Rows)"]
    Tot --> Pag["分页切片 (Optional Pagination)"]
    Pag --> Win["视口窗口 (RowHeightLayout + ColumnWindow + Sticky Group Headers)"]
    Win --> Act["交互语义 (row_id Selection / Edit / Batch / Fill / Undo / Find / Note / Export / Chart)"]
```

## Goals / Non-Goals

**Goals:**
- 完整覆盖 AG Grid 平台无关纯表格语义（数据模型与装载、值管线与数据类型、列布局/合并/锁定、动态行高与行冻结、排序/筛选/查找、分组/聚合/实时透视/树表/主从、主键选区与区域选区、编辑/批处理/填充/撤销/剪贴板、公式 DAG 与批注、导出/图表/全表状态快照/可扩展菜单与面板）。
- 零新增 Cargo 依赖、零仓库字体二进制膨胀、`#![forbid(unsafe_code)]` 全绿通过。
- 在十万行扁平统一行高快路径下维持零额外前缀和分配与原有滚动帧预算。
- 按 `AGENTS.md` 完成 `data_grid/` 语义子目录重组，并直接收敛出单一清晰的现代 API（无兼容包装层）。

**Non-Goals:**
- 不引入任何浏览器/DOM/CSS 专属概念（如 CSS 类名系统、浏览器粘性滚动条黑科技、响应式 CSS 断点等）。
- 不向 git 仓库提交任何第三方 `.ttf`/`.ttc` 字体文件。
- 不为旧 `orig_idx` 行选区签名、旧 `cell_text` 唯一通道或旧单列 `on_sort` 回调保留废弃垫片。
- 不引入 `unsafe`、外部 PDF/字体/正则 crate 或生产态 `thread_local!` 缓存。

## Decisions

### Decision 1: `crates/antd-desktop/src/data_grid/` 语义子目录架构

将现有 54 个平铺 `.rs` 文件（外加 `find/bar.rs` 与 `tests/*.rs`）及新增模块按职责分为顶层薄入口与 6 个语义子目录；顶层 `mod.rs` 统一 `pub use` 对外重导出，保持 `antd_desktop::data_grid::*` 与 `antd_desktop::prelude::*` 的扁平易用性：

| 目录 | 现有文件迁移映射 | 新增文件 | 核心职责 |
| --- | --- | --- | --- |
| `/`（根） | `mod.rs`, `builder.rs`, `types.rs`, `state.rs`, `layout_sync.rs`, `macros.rs`, `tests/*` | `state_snapshot.rs` | 组件构建器、共享上下文 `GridShared`、持久状态 `GridStoreState`、全表 `GridState` 快照、窗口与元数据同步 |
| `model/` | `column.rs`, `rows.rs`, `row_model.rs`, `row_group.rs`, `pivot.rs`, `tree_model.rs`, `infinite.rs` | `mod.rs`, `value.rs`, `transaction.rs`, `row_heights.rs` | 类型化值管线与 `GridDefaultColDef`、列定义/锁定、行数据源/事务/`ViewportRowModel`、动态行高与滚动定位、投影/分组/实时透视/树表/服务端块模型 |
| `query/` | `expr_lexer.rs`, `filter_expr.rs`, `filter_panel.rs`, `floating_filter.rs`, `search_cache.rs`, `find.rs`, `find/bar.rs` | `mod.rs`, `filter_builder.rs`, `regex_lite.rs` | 词法器、多条件与高级表达式筛选、动态 Set Filter、可视化查询构建器、浮动筛选、搜索缓存、线性时间安全正则、全表查找 |
| `interact/` | `ranges.rs`, `range_selection.rs`, `editing.rs`, `row_edit.rs`, `rich_select.rs`, `batch.rs`, `fill_series.rs`, `undo_redo.rs`, `clipboard.rs`, `keyboard.rs`, `excel_keys.rs`, `column_dnd.rs`, `notes.rs` | `mod.rs`, `selection.rs` | 稳定 `row_id` 行选区、二维多区域选区、内联/整行编辑与失焦策略、富下拉、批量编辑、2D 填充柄、统一撤销重做、剪贴板钩子、键盘导航、列拖拽锁、批注 |
| `formula/` | `formula.rs` -> `mod.rs`, `formula_column.rs` -> `column.rs` | `dag.rs`, `autocomplete.rs` | 同行表达式计算列、单元格级自由公式与跨行/区域引用 DAG 拓扑引擎、环检测与错误值、公式补全与引用高亮 |
| `export/` | `export_data.rs` -> `data.rs`, `excel.rs`, `pdf.rs` | `mod.rs`, `pdf_font.rs` | 共用导出提取与 CSV/TSV 序列化、增强 Excel `.xlsx`（多 Sheet/公式/批注/主从/样式）、PDF 1.4 书写器与方案 A 纯 Rust TrueType/TTC CJK 子集器 |
| `view/` | `header.rs`, `header_resize.rs`, `group_headers.rs`, `virtual_body.rs`, `cell_render.rs`, `cell_rows.rs`, `system_cells.rs`, `visual_cells.rs`, `empty_view.rs`, `status_bar.rs`, `toolbar.rs`, `tool_panel_menu.rs`, `column_actions.rs`, `row_group_panel.rs`, `pagination.rs`, `charts.rs`, `range_chart.rs` | `mod.rs` | 表头/列宽拖拽/分组头、虚拟主体（合并/通栏/吸顶分组头/冻结数据行）、系统列、可视化单元格（含 `SparklineArea`）、空态、可扩展状态栏/工具栏/侧栏/菜单、分页、集成图表（含 `Area`/`Scatter`） |

*迁移顺序*：Phase 1 仅执行纯文件移动与 `mod` / 路径调整，确保零行为变更且基线测试全绿后再开始 Phase 2 语义重构，降低合并排错难度。

### Decision 2: 类型化值管线与 `GridDefaultColDef` 解算顺序

- 定义 `GridCellValue`：`Blank | Text(String) | Number(f64) | Bool(bool) | Date(String) | Object(String)`，并提供 `is_blank()`、`as_text()`、`as_number()`、`as_bool()`、`as_date()`、`compare_for_sort(other, order, nulls_order, case_sensitive)` 与 `default_key()`。
- 定义 `GridCellDataType`：`Auto | Text | Number | Boolean | Date | Object | Custom(String)`；当为 `Auto` 时在首帧对前若干非空样本调用 `infer_data_type` 自动推断默认对齐、编辑器、筛选类型与默认解析器。
- 严格解耦五个职责：
  1. `value_getter: (row, orig_idx) -> GridCellValue`：原始值唯一来源（供排序、筛选、分组、透视、聚合、公式与比较）；
  2. `value_formatter: (val, row, orig_idx) -> String`：仅负责呈现与可选导出展示；
  3. `value_parser: &str -> Result<GridCellValue, String>`：编辑/粘贴/填充提交前清洗解析；
  4. `validator: &str -> Option<String>`：业务合法性拦截；
  5. `value_setter: (&mut T, &GridCellValue) -> bool`（以及状态回调 `on_cell_change`）：写回底层记录。
- 提供 `key_creator: &GridCellValue -> String`（供 Set Filter / 分组 / 透视稳定键）与 `equals: (&GridCellValue, &GridCellValue) -> bool`（抑制无变化刷新与闪烁）。
- `GridDefaultColDef<T>` 定义所有列级可选默认值；`GridColumn<T>` 内部对应字段改为 `Option<...>`，在构建期由 `resolve_column_defaults` 统一合并（列自身显式值优先于 `default_col_def`，后者优先于内建默认）。

### Decision 3: 稳定 `row_id` 主键选区与 8 条核心语义不变量

- `GridRowSelection` 以 `selected_ids: BTreeSet<String>`、`anchor_id: Option<String>` 与 `mode: SelectionMode` 作为唯一真相源；移除对 `orig_idx` 裸索引选区集合的依赖。
- 在构建 `ProjectedRows` 时按需维护 `row_id -> orig_idx` 与 `row_id -> display_idx` 映射（扁平大表走惰性生成，避免每帧无谓哈希分配）。
- 支持 `GridSelectAllScope::{All, Filtered, CurrentPage}`（取消全选时仅清除当前作用域内的主键）与 `GridGroupSelects::{SelfOnly, Descendants, FilteredDescendants}` 三态勾选/半选计算。
- `on_selection_change` 回调统一接收 `&GridSelectionSnapshot { selected_ids, selected_indices, active_cell }`；`on_sort` 统一接收完整 `&[GridSortState]`。

**8 条不可破坏的语义不变量**：
1. **主键一致性**：选中态、展开态、批注、公式覆盖、脏批处理记录、编辑草稿、变更闪烁均锚定稳定 `row_id`（与 `(row_id, col_id)`）。
2. **显示与数据分离**：`value_formatter` 不影响数值比较、排序、筛选、聚合与公式求值。
3. **单一投影真相源**：视口渲染、选中统计、复制/导出、查找命中、`PageUp/PageDown` 与键盘跳转共用同一份 `ProjectedRows`。
4. **虚拟化透明性**：行/列裁剪只影响挂载集合，不得丢失编辑焦点/草稿、选区、查找计数、导出数据或滚动锚点。
5. **事务原子性**：整行编辑、区域粘贴、填充柄、批处理提交与 Undo/Redo 回放满足“全校验通过才写入、单次撤销整体还原、无递归入栈”。
6. **过滤与汇总自洽**：折叠/展开分组不改变 `Grand Total`；筛选变更须同步失效聚合、小计、总计、分页总页数与查找缓存（并钳制页码）。
7. **空值与误差显式化**：解析失败、除零、循环引用、非法日期、无字体回退均显式表达错误或状态，禁止静默吞错或错序。
8. **环安全与受控稳定性**：环状 `tree_parent`、父节点被过滤、循环公式依赖均安全降级；未变的受控属性不得无谓失效投影哈希。

### Decision 4: 增量事务（`GridTransaction`）与推送式 `ViewportRowModel`

- `GridTransaction<T>` 携带 `add`、`add_index`、`update`、`remove_ids`。
- 新增 `GridRows::Mutable(GridMutableRows<T>)`（`Rc<RefCell<Vec<T>>>` + 版本计数器 + `VecDeque<GridTransaction<T>>` 异步队列），支持 `apply` 同步原子更新与 `apply_async` / `flush_async` 合批更新，并精准标记 `(row_id, col_id)` 变更闪烁与使受影响的投影/聚合/查找缓存失效。
- 新增 `GridRows::Viewport(GridViewportFeed<T>)`：由外部数据源推送 `set_row_count(n)` 与 `push_rows(start, items)`（可 `evict_outside` 驱逐远端行），网格滚动变化时回调 `on_range_change(first_row, last_row)`。

### Decision 5: 动态行高前缀和、表体合并、冻结数据行与吸顶分组头

- `RowHeightLayout` 仅在存在动态条件（`row_height_fn`、`detail_height_fn`、`has_auto_height_cols`、异高 `DisplayRowNode`）时分配并构建 `heights` 与 `prefix_y`；均匀固定行高 100k 行快路径返回 `None`，维持零分配与 `O(1)` 位置换算。
- `wrap_text + auto_height` 根据列解析宽、水平内边距、字号及 ASCII/CJK 字符宽比估算折行行数与高度。
- 表体 `col_span` 受限在同一固定分区（`Left / Center / Right`）内跳过被覆盖相邻列；`row_span`（显式回调或连续同值自动合并）按视口边界裁剪绘制，避免跨虚拟窗口撕裂。
- 通用 `is_full_width_row` + `full_width_render` 复用通栏渲染路径，与分组通栏行、明细面板共享同一 `DisplayRowNode` 模型。
- `enable_row_pinning` / `is_row_pinned` 将指定数据行置入顶/底冻结区并保持与主体同视口水平同步及可编辑性，右键菜单提供 `Pin Top / Pin Bottom / Unpin`。
- `group_row_sticky` 基于当前 `scroll_y` 与 `RowHeightLayout` 计算锚点所属的展开中祖先分组栈，渲染吸顶覆盖层而不打断虚拟滚动偏移。
- 公开 `ensure_row_visible(cx, grid_key, GridScrollTarget::{Index, RowId}, GridScrollAlign::{Nearest, Top, Middle, Bottom}, tx)` 与 `ensure_column_visible(cx, grid_key, col_id, tx)`。

### Decision 6: 实时表内 `Pivot Mode` 与单元格级公式 DAG

- **实时 `Pivot Mode`**：在 `GridStoreState` 中保存 `pivot_mode: bool`、`pivot_columns: Vec<String>`、`value_columns: Vec<GridAggregation>`；开启后投影管线实时按多级 `pivot_columns` 生成嵌套 `GridColumnGroup`、交叉汇总列与总计行，侧栏提供 `Pivot Mode` 开关以及 `Row Groups / Column Labels (Pivot) / Values` 拖拽管理区。独立函数 `build_pivot` 同步升级支持多级 `pivot_fields`。
- **单元格级公式 DAG (`formula/dag.rs`)**：
  - 保留并复用 `formula/mod.rs` 安全词法/语法器，新增单元格引用（`A1`、`$B$2`）与区域引用（`A1:B10`）及聚合/逻辑/文本函数（`SUM / AVG / MIN / MAX / COUNT / IF / ROUND / ABS / CONCAT / LEN / LOWER / UPPER / COALESCE`）。
  - 用户在可编辑单元格输入 `=...` 时写入 `GridStoreState::cell_formulas: HashMap<(String, String), String>`，维护双向依赖邻接表（precedents / dependents），值变更时按拓扑序增量重算受影响单元格。
  - 显式检测并输出标准错误值：`#CIRC!`（环引用）、`#DIV/0!`、`#REF!`、`#NAME?`、`#VALUE!`、`#NUM!`。
  - `formula/autocomplete.rs` 在编辑 `=...` 时提供列名与函数补全浮层，并在视口内高亮当前公式引用的单元格或矩形区域。

### Decision 7: 方案 A — 零依赖纯 Rust PDF 内嵌 CJK 字体 (`export/pdf_font.rs`)

- **策略选择**：不增加任何外部 crate，不向仓库提交任何 `.ttf`/`.ttc` 文件，严守 `#![forbid(unsafe_code)]`。
- **字体来源模型 (`GridPdfFont`)**：
  - `SystemFallback`（默认）：当导出文本全部为 ASCII 时直接走内置 Type1 Helvetica 快速路径（零字体解析与体积开销）；一旦检测到非 ASCII 字符，按平台顺序懒加载静态 `glyf` CJK 字体（Windows：`simhei.ttf`、`Deng.ttf`、`msyh.ttc`、`simsun.ttc`、`NotoSansSC-VF.ttf`；macOS：`PingFang.ttc`、`Hiragino Sans GB.ttc`、`STHeiti Light.ttc`、`Arial Unicode.ttf`；Linux：`NotoSansCJK-Regular.ttc`、`NotoSansSC-Regular.ttf`、`wqy-microhei.ttc`、`DejaVuSans.ttf`）。
  - `Bytes { data: Rc<[u8]>, face_index: u32 }`：调用方显式传入 TTF/TTC 字节（保障无系统字体的容器/CI 确定性）。
  - `AsciiOnly`：强制走 Helvetica（非 ASCII 显式替换为 `?`）。
- **SFNT/TTC 子集化管线**：
  1. 解析 SFNT 表目录（识别 `ttcf` 头并按 `face_index` 定位目标字体）；若缺少 `glyf` 表（例如纯 `CFF` OTF），返回 `None` 自动跳过到下一候选字体。
  2. 读取 `head`、`hhea`、`maxp`、`hmtx`、`loca`、`glyf`、`cmap`（优先 format 12 全 Unicode，回退 format 4 BMP）与可选 `OS/2`。
  3. 仅收集导出内容实际使用的字符映射至原始 GID（始终保留 `.notdef = 0`），并迭代解析复合字形（`numContours < 0`、`MORE_COMPONENTS` 标志）求传递闭包。
  4. 将存活 GID 紧缩重排为 `0..=K`，重写复合字形内的组件 GID，输出强制长格式 `loca`、对齐的 `glyf`、重排 `hmtx`、最小 `post` v3.0 与更新后的 `head` / `hhea` / `maxp`（正确计算各表校验和及 `head.checkSumAdjustment`）。
- **PDF 1.4 编码与可检索性**：
  - 输出 `Type0`（`/Encoding /Identity-H`）+ `/DescendantFonts [CIDFontType2]`（`/CIDSystemInfo`、`/CIDToGIDMap /Identity`、`/FontDescriptor` + `/FontFile2`、`/W` 精确千分比字宽表）。
  - 同步生成完整 `/ToUnicode` CMap（支持非 BMP UTF-16 代理对），保证导出 PDF 中的中文/Unicode 在主流阅读器中可正确渲染、精确截断对齐、选中复制与全文搜索。
  - 内容流中的字符编码为 2 字节大端新 GID 十六进制串 `<GGGG...>`；宽度测量直接使用真实字形 advance width。
  - 若无可用字体，优雅降级为 Helvetica 并在导出元信息中显式标志 `font_fallback_ascii: true`，绝不 panic。

### Decision 8: 安全线性时间正则 (`query/regex_lite.rs`) 与统一 `GridState` 快照

- **安全正则**：实现零依赖 Thompson NFA 仿真器，支持 `.`、`*`、`+`、`?`、`^`、`$`、`[a-z]`/`[^...]`、`\d`/`\w`/`\s`、`|` 与括号分组，保证线性时间匹配、免疫 ReDoS 灾难性回溯。
- **全表 `GridState` (`state_snapshot.rs`)**：将既有 `GridColumnState` 扩展/统一为可序列化 JSON 的 `GridState`，涵盖 `columns`（宽/序/显隐/固定/弹性）、`sorts`、`filters`、`floating_filters`、`multi_filters`、`advanced_filter`、`quick_filter`、`row_groups`、`pivot_mode`、`pivot_columns`、`value_columns`、`expanded_groups`、`expanded_tree`、`collapsed_tree`、`expanded_detail`、`selected_row_ids`、`pagination_page`、`pagination_page_size` 与 `active_chart`。

## Risks / Trade-offs

- **[Risk] 值管线枚举化（`GridCellValue`）与 `row_id` 索引可能拖慢 100k 行滚动/排序基准** → **Mitigation**: 保持 `ProjectedBacking::Identity` 零分配快路径、惰性 `RowHeightLayout`（统一行高返回 `None`）、`extract_text` 在 ASCII 文本/数值上零多余拷贝，并在 Phase 9 使用 `tools/perf/data_grid_bench.py` 与既有基线逐项比对。
- **[Risk] 54 个平铺文件移动 + 去掉兼容垫片会一次性影响大量内部路径及外部示例/测试** → **Mitigation**: Phase 1 先完成**零语义改动**的目录重组并通过全量测试基线；Phase 2–8 按垂直切片分批提交编译验证；Phase 9 统一迁移全部调用方并过 `cargo check --workspace --all-targets` + `cargo test --workspace`。
- **[Risk] 纯 Rust TrueType 子集器遇到 TTC、可变字体或 CFF 字体边界用例** → **Mitigation**: 候选列表静态 `glyf` 字体优先；显式校验 `glyf` 存在性并跳过纯 CFF 字体；为 `export/pdf_font.rs` 编写针对最小合成 TTF 夹具及真实系统 CJK 字体的单元测试（校验表头校验和、复合字形闭包、`cmap` f4/f12、`/ToUnicode` CMap 与 `/CIDFontType2` 结构）。
- **[Risk] 表体 `row_span` 与虚拟窗口裁剪边界叠加时易出现顶部截断或闪烁** → **Mitigation**: 仅在当前视口窗口范围内计算并锚定跨行矩形几何（或扩展扫描区间覆盖起点在视口上方的活动 span），保持 `virtual_rows` 挂载数有界。
- **[Risk] `group_row_sticky` 与 `cell_formulas` DAG 可能导致动态唤醒违背 0-FPS 待机** → **Mitigation**: 两者均纯事件/滚动驱动计算，禁止 `poll` 轮询，静止后严格保持 0-FPS 待机。
