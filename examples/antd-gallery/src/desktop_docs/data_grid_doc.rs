//! Interactive Desktop Showcase for `VirtualDataGrid` (`desktop-data-grid`).

use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use rune::El;
use crate::catalog::ComponentMeta;
use crate::code_box::ApiRow;
use crate::code_box::CodeBoxSpec;
use crate::code_box::TokenRow;
use crate::code_box::render_doc_page;
use crate::state::GalleryState;
use antd_rune::desktop::GridAggFunc;
use antd_rune::desktop::GridAggregation;
use antd_rune::desktop::GridAlign;
use antd_rune::desktop::GridCellEditorKind;
use antd_rune::desktop::GridCellStyle;
use antd_rune::desktop::GridColumn;
use antd_rune::desktop::GridColumnGroup;
use antd_rune::desktop::GridColumnGroupShow;
use antd_rune::desktop::GridEditType;
use antd_rune::desktop::GridEditorOption;
use antd_rune::desktop::GridFillHandleDirection;
use antd_rune::desktop::GridFilterOption;
use antd_rune::desktop::GridGrandTotalPosition;
use antd_rune::desktop::GridGroupConfig;
use antd_rune::desktop::GridGroupDisplayType;
use antd_rune::desktop::GridPin;
use antd_rune::desktop::GridPinnedRow;
use antd_rune::desktop::GridRowGroupPanelShow;
use antd_rune::desktop::GridRows;
use antd_rune::desktop::GridToolbarItem;
use antd_rune::desktop::GridTotalRowPosition;
use antd_rune::desktop::GridVisualCell;
use antd_rune::desktop::VirtualDataGrid;
use antd_rune::desktop::snapshot_column_state;
use antd_rune::icons;
use rune::Color;
use rune::col;
use rune::row;
use rune::text;
use crate::desktop_docs::state::GridServiceRow;

fn hash_map_pairs<K: Ord + std::hash::Hash, V: std::hash::Hash>(m: &std::collections::HashMap<K, V>) -> u64 {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut keys: Vec<&K> = m.keys().collect();
    keys.sort();
    let mut h = DefaultHasher::new();
    keys.len().hash(&mut h);
    for k in keys {
        k.hash(&mut h);
        m[k].hash(&mut h);
    }
    h.finish()
}

fn hash_width_map(m: &std::collections::HashMap<String, f32>) -> u64 {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut keys: Vec<&String> = m.keys().collect();
    keys.sort();
    let mut h = DefaultHasher::new();
    keys.len().hash(&mut h);
    for k in keys {
        k.hash(&mut h);
        m[k].to_bits().hash(&mut h);
    }
    h.finish()
}

fn doc_memo_base(s: &GalleryState, cx: &UiCtx, is_zh: bool) -> u64 {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut h = DefaultHasher::new();
    s.dark.hash(&mut h);
    s.compact.hash(&mut h);
    s.density.hash(&mut h);
    s.preset.hash(&mut h);
    s.border_radius.to_bits().hash(&mut h);
    s.size.hash(&mut h);
    is_zh.hash(&mut h);
    ((cx.theme().screens().width / 16.0) as i32).hash(&mut h);
    h.finish()
}

pub fn doc_data_grid(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let base = doc_memo_base(s, cx, is_zh);
    let ds = &s.desktop;
    let store = cx.store();
    let iso = if crate::code_box::is_capturing_demos() {
        None
    } else {
        s.isolate_demo.as_deref()
    };
    let want = |id: &str| iso.is_none() || iso == Some(id);
    let edits_hash = if want("ddg-virtual-100k") || want("ddg-range-edit") {
        hash_map_pairs(&ds.grid_edit_cells)
    } else {
        0
    };
    let mut demos = Vec::with_capacity(if iso.is_some() { 1 } else { 9 });

    if want("ddg-virtual-100k") {
        let v_cx = cx.with_scope("demo/ddg-virtual-100k");
        let v_rev = store.scope_revision(v_cx.scope());
        let v_deps = (
            base,
            ds.grid_row_count,
            &ds.grid_selected,
            hash_width_map(&ds.grid_widths),
            hash_map_pairs(&ds.grid_pins),
            hash_map_pairs(&ds.grid_filters),
            (&ds.grid_quick.text, ds.grid_quick.anchor, ds.grid_quick.focus, ds.grid_quick.focused),
            ds.grid_loading,
            edits_hash,
            v_rev,
        );
        let d_virtual = v_cx.memo("card", v_deps, |mcx| build_virtual_100k_demo(s, mcx, is_zh));
        store.touch_scope(v_cx.scope());
        demos.push(CodeBoxSpec::new(
            "ddg-virtual-100k",
            if is_zh { "十万行 × 超宽列：可折叠列分组 / 竖向 Side Bar / 集成图表 / Find 查找" }
            else { "100k × Wide: Collapsible Column Groups, Side Bar Strip, Charts & Find" },
            if is_zh {
                "GridRows::lazy 惰性生成 100,000 行并虚拟化水平列窗口；性能指标分组默认折叠（展示 Open/Closed/Always 列切换）；右侧竖向 Side Bar 标签条快捷切换 Columns / Filters 面板；工具栏 Chart 按钮及右键 Chart Range 打开实时内嵌图表。"
            } else {
                "Lazy 100,000-row grid with horizontal column virtualization, collapsible column groups (Open/Closed/Always), right-edge vertical Side Bar strip toggling Columns/Filters panels, toolbar Chart button & cascading context menu."
            },
            r#"let groups = vec![
    GridColumnGroup::new("perf", "Performance").open_by_default(false)
        .columns(["latency", "qps", "retries", "p99"]),
];
VirtualDataGrid::new("ddg-main-grid", cols, rows, |r| r.id.clone())
    .column_groups(groups)
    .show_side_bar(true)
    .enable_charts(true)
    .toolbar([GridToolbarItem::columns(), GridToolbarItem::filters(), GridToolbarItem::chart()])
    .build(cx)"#,
            d_virtual,
        ));
    }

    if want("ddg-finance-live") {
        let f_cx = cx.with_scope("demo/ddg-finance-live");
        let f_rev = store.scope_revision(f_cx.scope());
        let fin = &ds.finance;
        let f_deps = (
            base,
            fin.structure_version,
            fin.running,
            fin.interval_ms,
            fin.batch_size,
            f_rev,
        );
        let d_finance = f_cx.memo("card", f_deps, |mcx| {
            super::data_grid_finance::build_finance_live_demo(s, mcx, is_zh)
        });
        store.touch_scope(f_cx.scope());
        demos.push(CodeBoxSpec::new(
            "ddg-finance-live",
            if is_zh { "高频实时行情看板：24 柱走势图 / 涨跌闪烁胶囊 / 实时聚合" }
            else { "Live Finance Dashboard: 24-Bar Sparklines, Delta Flash Pills & Live Grouping" },
            if is_zh {
                "134 条债券/ETF/加密资产/股票实时持仓行情，含圆形标的徽标、24 根动态蓝色柱状走势图、带 ↑/↓ 涨跌箭头与渐隐红绿背景胶囊的盈亏与总市值列，以及可双击编辑重算的持仓量列。默认暂停保持 0 FPS 静止能耗，点击开启推送后通过 AppSpec::poll + tx.wake_after 按 60/150/500ms 调度。"
            } else {
                "134-instrument Bond/ETF/Crypto/Stock portfolio grid with vector ticker badges, 24-bar blue sparklines, directional ↑/↓ delta arrows with fading green/red flash pills, and editable Quantity recalculating P&L and Total Value live. Starts paused for 0 FPS idle; streams cooperatively via AppSpec::poll + tx.wake_after at 60/150/500ms."
            },
            r#"VirtualDataGrid::new("ddg-finance-grid", cols, GridRows::from(Rc::clone(&fin.rows)), |r| r.id.clone())
    .rows_version(fin.version)
    .row_group_panel(GridRowGroupPanelShow::Always)
    .group_by(GridGroupConfig::new([] as [&str; 0])
        .display_type(GridGroupDisplayType::AlignedColumns)
        .group_total_row(GridTotalRowPosition::Bottom))
    .on_cell_change::<GalleryState>(|st, orig, col, val, _| {
        if col == "quantity" { st.desktop.finance.update_quantity(orig, val); }
    })
    .build(cx)"#,
            d_finance,
        ));
    }

    if want("ddg-hr-org") {
        let hr_cx = cx.with_scope("demo/ddg-hr-org");
        let hr_rev = store.scope_revision(hr_cx.scope());
        let hr = &ds.hr;
        let hr_deps = (
            base,
            hr.version,
            hr.dept_filter.as_str(),
            (&hr.search.text, hr.search.anchor, hr.search.focus, hr.search.focused),
            hr.last_contact.as_str(),
            hr_rev,
        );
        let d_hr = hr_cx.memo("card", hr_deps, |mcx| {
            super::data_grid_hr::build_hr_org_demo(s, mcx, is_zh)
        });
        store.touch_scope(hr_cx.scope());
        demos.push(CodeBoxSpec::new(
            "ddg-hr-org",
            if is_zh { "人力资源与组织架构：4 层 Tree Data / 头像与部门标签 / 行内 RichSelect" }
            else { "HR Management & Org Chart: 4-Level Tree Data, Avatars & Inline RichSelect" },
            if is_zh {
                "24 名员工构成 CEO → VP → 经理 → IC 四级汇报树（tree_data_path），默认展开至第 2 层。左固定员工列含缩进导轨、圆形姓名首字母头像与双行职位信息，右固定联系操作列；支持部门外部筛选自动保留祖先链（IncludeAncestors），以及部门/用工类型/地点/入职日期/月薪/发薪方式/状态行内编辑。"
            } else {
                "24-employee 4-level reporting hierarchy (CEO → VP → Manager → IC) powered by tree_data_path with default_expanded_depth(2). Left-pinned Employee column renders indent guide bars, initials avatars & job titles; right-pinned Contact actions; IncludeAncestors department filter; and inline RichSelect/Date/Number editing."
            },
            r#"VirtualDataGrid::new("ddg-hr-org-grid", cols, GridRows::from(Rc::clone(&hr.rows)), |r| r.id.clone())
    .rows_version(proj_version)
    .tree_data_path(|r, _| r.org_hierarchy.clone())
    .default_expanded_depth(2)
    .tree_filter_mode(GridTreeFilterMode::IncludeAncestors)
    .on_cell_change::<GalleryState>(|st, orig, col, val, _| {
        st.desktop.hr.apply_cell_edit(orig, col, val);
    })
    .build(cx)"#,
            d_hr,
        ));
    }

    if want("ddg-inventory") {
        let inv_cx = cx.with_scope("demo/ddg-inventory");
        let inv_rev = store.scope_revision(inv_cx.scope());
        let inv = &ds.inventory;
        let inv_deps = (
            base,
            inv.version,
            inv.status_tab.as_str(),
            (&inv.search.text, inv.search.anchor, inv.search.focus, inv.search.focused),
            inv.last_event.as_str(),
            inv_rev,
        );
        let d_inv = inv_cx.memo("card", inv_deps, |mcx| {
            super::data_grid_inventory::build_inventory_demo(s, mcx, is_zh)
        });
        store.touch_scope(inv_cx.scope());
        demos.push(CodeBoxSpec::new(
            "ddg-inventory",
            if is_zh { "商品库存与规格管理：状态分栏 / 低库存预警 / 嵌套 SKU 子表" }
            else { "Inventory Management: Status Tabs, Low-Stock Alerts & Nested Master-Detail" },
            if is_zh {
                "16 款跨品类商品配合状态计数标签（全部/现货/已暂停/缺货）与跨 SKU/规格快速搜索；库存列低库存/缺货条件着色，预估利润随售价与库存编辑实时重算，操作列支持一键补货、暂停/恢复与移除。点击任意商品行「+」展开嵌套 SKU 规格子表（Master-Detail）并支持批量 +10 补货。"
            } else {
                "16 multi-category products with live-count status tabs (All / In Stock / Paused / Out of Stock), cross-variant SKU search, conditional low-stock cell highlighting, live Est. Profit, and row-level Restock / Pause / Delete actions. Expand any product row to inspect its nested SKU variants sub-grid (Master-Detail)."
            },
            r#"VirtualDataGrid::new("ddg-inv-grid", cols, GridRows::from(Rc::clone(&inv.rows)), |r| r.sku.clone())
    .is_row_master(|r, _| !r.variants.is_empty())
    .get_detail_row_height(|r, _| 90.0 + (r.variants.len() as f32) * 30.0)
    .detail_render(move |r, _, base_cx| render_detail_panel(r, is_zh, base_cx))
    .cell_style(move |r, _, col| match col {
        "stock" if r.stock == 0 => Some(GridCellStyle { bg: Some(err_bg), fg: Some(err_fg), bold: Some(true) }),
        "stock" if r.stock <= r.reorder_level => Some(GridCellStyle { bg: Some(warn_bg), fg: Some(warn_fg), bold: Some(true) }),
        _ => None,
    })
    .build(cx)"#,
            d_inv,
        ));
    }

    if want("ddg-range-edit") {
        let e_cx = cx.with_scope("demo/ddg-range-edit");
        let e_rev = store.scope_revision(e_cx.scope());
        let d_edit = e_cx.memo("card", (base, ds.grid_full_row_edit, edits_hash, e_rev), |mcx| {
            build_edit_demo(s, mcx, is_zh, edits_hash)
        });
        store.touch_scope(e_cx.scope());
        demos.push(CodeBoxSpec::new(
            "ddg-range-edit",
            if is_zh { "Undo/Redo + 整行编辑 + RichSelect/Date/LargeText + 2D 智能填充 + SparklineLine" }
            else { "Undo/Redo, Full-Row Edit, Rich/Date/LargeText, 2D Smart Fill & SparklineLine" },
            if is_zh {
                "支持单元格与整行编辑（FullRow）模式切换；开启 Ctrl+Z/Y/Shift+Z 撤销重做、表格快捷键（Ctrl+D/R 向下/右填充、Ctrl+Enter 批量填入、Ctrl+Space/Shift+Space 整列/整行选中、Ctrl+; 插入今日日期、Ctrl+方向键 数据边界跳转、选区内 Tab 循环与 Esc 收缩选区）；内置带边界步进 Number、严格日期 Date、多行弹窗 LargeText、RichSelect、双向智能填充柄与 SparklineLine。"
            } else {
                "Switch between Cell and Full-Row editing with Ctrl+Z/Y undo/redo, spreadsheet shortcuts (Ctrl+D/R fill down/right, Ctrl+Enter batch-fill range, Ctrl+Space/Shift+Space select column/row, Ctrl+; insert today, Ctrl+Arrow boundary jump, in-range Tab cycling, Esc collapse range), bounded Number steppers, ISO Date, LargeText popup, RichSelect, 2D smart fill handle, and SparklineLine."
            },
            r#"VirtualDataGrid::new("ddg-edit-grid", cols, rows, |r| r.id.clone())
    .cell_selection(true)
    .edit_type(GridEditType::FullRow)
    .undo_redo_cell_editing(true)
    .fill_handle_direction(GridFillHandleDirection::Both)
    .fill_handle_smart_series(true)
    .enable_charts(true)
    .toolbar([GridToolbarItem::undo(), GridToolbarItem::redo(), GridToolbarItem::chart()])
    .build(cx)"#,
            d_edit,
        ));
    }

    if want("ddg-group-summary") {
        let g_cx = cx.with_scope("demo/ddg-group-summary");
        let g_rev = store.scope_revision(g_cx.scope());
        let d_group = g_cx.memo("card", (base, g_rev), |mcx| build_group_demo(mcx, is_zh));
        store.touch_scope(g_cx.scope());
        demos.push(CodeBoxSpec::new(
            "ddg-group-summary",
            if is_zh { "动态行分组面板 + AlignedColumns 对齐组行 + 组小计与自动总计" }
            else { "Dynamic Row Group Panel, AlignedColumns, Subtotals & Live Grand Total" },
            if is_zh {
                "顶部常驻行分组筹码面板支持一键增删与调序；AlignedColumns 模式将聚合值对齐到对应列下方；底部组小计与 PinnedBottom 自动总计随筛选与折叠实时计算（支持 Sum/Avg/Count/Min/Max/First/Last）。"
            } else {
                "Always-visible top row-group chip panel with add/remove/reorder, AlignedColumns group rows aligned directly beneath headers, per-group bottom subtotals, and live PinnedBottom grand totals across Sum/Avg/Count/Min/Max/First/Last."
            },
            r#"let cfg = GridGroupConfig::new(["region"])
    .display_type(GridGroupDisplayType::AlignedColumns)
    .group_total_row(GridTotalRowPosition::Bottom)
    .aggregations([GridAggregation::new("qps", GridAggFunc::Sum)]);
VirtualDataGrid::new("ddg-group-grid", cols, rows, |r| r.id.clone())
    .group_by(cfg)
    .row_group_panel(GridRowGroupPanelShow::Always)
    .grand_total_row(GridGrandTotalPosition::PinnedBottom)
    .build(cx)"#,
            d_group,
        ));
    }

    if want("ddg-pagination") {
        let p_cx = cx.with_scope("demo/ddg-pagination");
        let p_rev = store.scope_revision(p_cx.scope());
        let d_page = p_cx.memo("card", (base, p_rev), |mcx| build_pagination_demo(mcx, is_zh));
        store.touch_scope(p_cx.scope());
        demos.push(CodeBoxSpec::new(
            "ddg-pagination",
            if is_zh { "客户端分页 + 页大小选择器 + 默认数值/文本排序" }
            else { "Client Pagination, Page-Size Selector & Default Sorting" },
            if is_zh {
                "200 行惰性数据集按每页 10/25/50 行切片，提供首/上/下/末页导航、页码自动钳制与行号偏移；仅设置 sortable(true) 即可按文本或数值自然排序。"
            } else {
                "200-row dataset sliced into pages of 10/25/50 with First/Prev/Next/Last buttons, filter-safe page clamping, offset row numbers, and zero-boilerplate sortable(true) text/numeric sorting."
            },
            r#"VirtualDataGrid::new("ddg-page-grid", cols, rows, |r| r.id.clone())
    .pagination(true)
    .pagination_page_size(10)
    .pagination_page_size_selector([10, 25, 50])
    .show_row_numbers(true)
    .build(cx)"#,
            d_page,
        ));
    }

    if want("ddg-tree-detail") {
        let t_cx = cx.with_scope("demo/ddg-tree-detail");
        let t_rev = store.scope_revision(t_cx.scope());
        let d_tree = t_cx.memo("card", (base, t_rev), |mcx| build_tree_demo(mcx, is_zh));
        store.touch_scope(t_cx.scope());
        demos.push(CodeBoxSpec::new(
            "ddg-tree-detail",
            if is_zh { "树形层级行 + Master/Detail 异高展开面板" }
            else { "Tree Rows & Variable-Height Master/Detail Panels" },
            if is_zh {
                "父子树形行按层级缩进折叠，支持 Left/Right 方向键导航与默认展开深度；点击展开按钮在行下方内联插入自定义异高详情面板。"
            } else {
                "Hierarchical tree rows with indentation and Left/Right navigation, plus inline variable-height master/detail panels expanded beneath master rows."
            },
            r#"VirtualDataGrid::new("ddg-tree-grid", cols, rows, |r| r.id.clone())
    .tree_parent(|r, i| r.parent(i))
    .default_expanded_depth(1)
    .detail_height(112.0)
    .detail_render(|r, orig, cx| detail_panel(r, orig, cx))
    .build(cx)"#,
            d_tree,
        ));
    }

    if want("ddg-interactive-cells") {
        let c_cx = cx.with_scope("demo/ddg-interactive-cells");
        let c_rev = store.scope_revision(c_cx.scope());
        let tiers_hash = hash_map_pairs(&ds.grid_tier_overrides);
        let d_cells = c_cx.memo("card", (base, tiers_hash, c_rev), |mcx| {
            build_nested_cells_demo(s, mcx, is_zh)
        });
        store.touch_scope(c_cx.scope());
        demos.push(CodeBoxSpec::new(
            "ddg-interactive-cells",
            if is_zh { "单元格嵌套 Select 与单元格焦点选择" } else { "Nested Select Cells & Cell Selection" },
            if is_zh {
                "自定义单元格渲染函数直接接收 &UiCtx，可无痛嵌套完整交互型 Select、Tag 等 Ant Design 组件，且保持虚拟滚动零泄漏。"
            } else {
                "Custom cell renderers receive &UiCtx so interactive Ant Design widgets like Select embed cleanly with WidgetStore isolation."
            },
            r#"GridColumn::new("tier", "Tier")
    .render(|row, _, cell_cx| Select::new(row.id, opts).value(Some(tier)).build(cell_cx))"#,
            d_cells,
        ));
    }

    let (api_rows, token_rows) = if iso.is_some() {
        (Vec::new(), Vec::new())
    } else {
        (
            vec![
                ApiRow::new("GridRows::lazy", if is_zh { "O(1) 惰性十万行数据源" } else { "O(1) lazy row generator" }, "GridRows<T>", "-"),
                ApiRow::new("rows_version / enable_cell_change_flash", if is_zh { "高频增量版本号驱动投影与聚合重算；支持按列关闭内置黄色闪烁以接入自定义红绿涨跌胶囊" } else { "Explicit version counter for live projection/aggregation refresh; per-column opt-out for custom directional flash pills" }, "u64 / bool", "None / true"),
                ApiRow::new("Spreadsheet Shortcuts", if is_zh { "Ctrl+D/R 填充、Ctrl+Enter 批量提交、Ctrl+Space/Shift+Space 整列/整行、Ctrl+; 今日日期、Ctrl+方向键 数据边界跳转、选区内 Tab 循环、Esc 收缩选区" } else { "Ctrl+D/R fill, Ctrl+Enter range commit, Ctrl+Space/Shift+Space col/row select, Ctrl+; today ISO date, Ctrl+Arrow data-boundary jump, in-range Tab cycle, Esc collapse range" }, "built-in", "on in cell_selection"),
                ApiRow::new("undo_redo_cell_editing / undo_redo_limit", if is_zh { "撤销/重做编辑栈（Ctrl+Z/Ctrl+Y/Ctrl+Shift+Z、批处理/粘贴/填充单事务、栈深度上限）" } else { "Undo/Redo cell edit stack (Ctrl+Z/Y/Shift+Z, compound paste/fill/batch, limit eviction)" }, "bool / usize", "false / 20"),
                ApiRow::new("pagination / pagination_page_size / pagination_page_size_selector", if is_zh { "客户端分页切片、分页栏、页大小选择与 suppress_pagination_panel" } else { "Client pagination slicing, paging panel, size selector & suppress_pagination_panel" }, "bool / usize / Vec<usize>", "false / 100"),
                ApiRow::new("edit_type (Cell / FullRow)", if is_zh { "整行编辑模式：同行 Tab 切列、原子校验提交、Esc 回滚、单一撤销记录" } else { "Full-row editing: Tab across columns, atomic validated commit, Esc rollback, single undo" }, "GridEditType", "Cell"),
                ApiRow::new("large_text_editor / date_editor / number_editor", if is_zh { "多行弹窗编辑、严格 ISO 日期校验与带边界/步进数值编辑器" } else { "Multiline popup editor, strict ISO date validator & bounded/stepped number editor" }, "GridColumn setters", "-"),
                ApiRow::new("row_group_panel / display_type / group_total_row / grand_total_row", if is_zh { "动态行分组面板、AlignedColumns 对齐组行、组小计与自动总计（含 First/Last）" } else { "Dynamic row-group panel, AlignedColumns rows, group footers & grand totals (incl. First/Last)" }, "GridRowGroupPanelShow / ...", "Never / FullWidth"),
                ApiRow::new("fill_handle_direction / fill_handle_smart_series", if is_zh { "2D 双向填充柄与可选最小二乘智能数值序列外推（默认关闭保持重复）" } else { "2D fill handle & opt-in least-squares smart numeric series (default repeat)" }, "GridFillHandleDirection / bool", "Both / false"),
                ApiRow::new("open_by_default / column_group_show", if is_zh { "多级列分组折叠展开与 Always/Open/Closed 子列显示策略" } else { "Collapsible column groups with Always/Open/Closed child visibility" }, "bool / GridColumnGroupShow", "true / Always"),
                ApiRow::new("enable_charts / create_range_chart / show_side_bar", if is_zh { "集成 Range Chart（Bar/Stacked/Line/Pie）与右侧竖向 Side Bar 标签条" } else { "Integrated Range Chart (Bar/Stacked/Line/Pie) & vertical right-edge Side Bar strip" }, "bool", "false"),
                ApiRow::new("GridVisualCell::Sparkline / SparklineLine", if is_zh { "迷你柱状图（展示最新值）与折线趋势单元格" } else { "Sparkline bars (latest value) & polyline trend cells" }, "GridVisualCell", "-"),
                ApiRow::new("infinite_row_model / server_side_grouped_row_model", if is_zh { "服务端/无限行模型与分组块缓存" } else { "Server-side/infinite row model & grouped block cache" }, "Fn(&GridInfiniteRequest)", "-"),
                ApiRow::new("floating_filters / multi_filters / advanced_filter", if is_zh { "浮动筛选、AND/OR 多条件与高级筛选表达式" } else { "Floating filters, AND/OR multi-filters & advanced filter expressions" }, "bool / HashMap / String", "-"),
                ApiRow::new("formula_column / start_batch_edit / build_pivot", if is_zh { "公式计算列、批处理编辑暂存与 Pivot 透视结果" } else { "Formula columns, batch edit staging & Pivot aggregation" }, "-", "-"),
                ApiRow::new("notes_enabled / on_export_xlsx / on_export_pdf", if is_zh { "单元格备注、XLSX (.xlsx) 与多页 PDF 字节导出" } else { "Cell notes, XLSX (.xlsx) & paginated PDF export callbacks" }, "bool / Fn", "-"),
                ApiRow::new("snapshot_column_state", if is_zh { "列宽/显隐/顺序/Pin/多列排序 JSON 快照" } else { "Column width/order/pin/sort JSON snapshot" }, "GridColumnState", "-"),
            ],
            vec![
                TokenRow::new("font_tabular", if is_zh { "数值列、页码与聚合状态栏等宽数字字体 (tnum)" } else { "Tabular numeric font for numbers, pagination & aggregations" }, "TextStyle", "tnum 1"),
                TokenRow::new("primary.bg", if is_zh { "选区、分组筹码与活动页大小高亮底色" } else { "Selected range, group chip & active page-size tint" }, "Color", "primary.bg"),
                TokenRow::new("error.base", if is_zh { "校验错误边框与告警色" } else { "Validation error outline & alerts" }, "Color", "error.base"),
            ],
        )
    };

    render_doc_page(meta, s, cx, false, demos, api_rows, token_rows)
}

fn status_tag_color(status: &str) -> TagColor {
    match status {
        "Healthy" => TagColor::Success,
        "Degraded" => TagColor::Warning,
        _ => TagColor::Error,
    }
}

fn save_gallery_export(
    st: &mut GalleryState,
    bytes: Vec<u8>,
    stem: &'static str,
    ext: &'static str,
    format_label: &'static str,
    is_zh: bool,
    tx: &mut rune::Tx,
) {
    let title = if is_zh {
        format!("导出 {format_label}")
    } else {
        format!("Export {format_label}")
    };
    let opts = FileDialogOptions::new()
        .title(title)
        .file_name(format!("{stem}.{ext}"))
        .filter(FileFilter::new(format_label, [ext]));
    let host = std::rc::Rc::clone(&st.host);
    host.request_save_file(
        HostState::Any(st),
        &opts,
        tx,
        Box::new(move |hs, path, tx| {
            let Some(mut path) = path else { return };
            let Some(st) = hs.cast::<GalleryState>() else { return };
            if path.extension().is_none() {
                path.set_extension(ext);
            }
            let file_name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(stem)
                .to_owned();
            match std::fs::write(&path, &bytes) {
                Ok(()) => {
                    let kb = bytes.len() as f64 / 1024.0;
                    let msg = if is_zh {
                        format!("已导出 {format_label}：{file_name}（{kb:.1} KB）")
                    } else {
                        format!("Exported {format_label}: {file_name} ({kb:.1} KB)")
                    };
                    st.feedback.message.success(msg);
                }
                Err(err) => {
                    let msg = if is_zh {
                        format!("导出 {format_label} 失败：{err}")
                    } else {
                        format!("Failed to export {format_label}: {err}")
                    };
                    st.feedback.message.error(msg);
                }
            }
            tx.instant();
        }),
    );
}

pub(super) fn wire_gallery_export<T: 'static>(
    grid: VirtualDataGrid<T>,
    stem: &'static str,
    is_zh: bool,
) -> VirtualDataGrid<T> {
    grid.on_export_csv::<GalleryState>(move |st, csv, tx| {
        let mut bytes = Vec::with_capacity(3 + csv.len());
        bytes.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
        bytes.extend_from_slice(csv.as_bytes());
        save_gallery_export(st, bytes, stem, "csv", "CSV", is_zh, tx);
    })
    .on_export_xlsx::<GalleryState>(move |st, bytes, tx| {
        save_gallery_export(st, bytes.to_vec(), stem, "xlsx", "XLSX", is_zh, tx);
    })
    .on_export_pdf::<GalleryState>(move |st, bytes, tx| {
        save_gallery_export(st, bytes.to_vec(), stem, "pdf", "PDF", is_zh, tx);
    })
}

fn edited_cell(
    edits: &std::collections::HashMap<String, String>,
    row: &GridServiceRow,
    col: &str,
) -> Option<String> {
    edits.get(&format!("{}:{col}", row.index)).cloned()
}

fn main_grid_columns(
    is_zh: bool,
    edits: std::collections::HashMap<String, String>,
) -> Vec<GridColumn<GridServiceRow>> {
    vec![
        GridColumn::text("id", if is_zh { "节点 ID" } else { "Node ID" }, |r: &GridServiceRow| r.id.clone())
            .width(128.0)
            .min_width(114.0)
            .fixed(GridPin::Left)
            .enable_cell_change_flash(false)
            .sorter(|a, b| a.index.cmp(&b.index)),
        GridColumn::text("service", if is_zh { "微服务" } else { "Service" }, |r: &GridServiceRow| r.service.to_owned())
            .width(150.0)
            .min_width(128.0)
            .flex(1.0)
            .max_width(300.0)
            .sortable(true)
            .filters([
                GridFilterOption::new("gpu-compositor", "gpu-compositor"),
                GridFilterOption::new("rune-text-shaper", "rune-text-shaper"),
                GridFilterOption::new("layout-solver", "layout-solver"),
                GridFilterOption::new("dx12-swapchain", "dx12-swapchain"),
            ])
            .on_filter(|r, v| r.service == v)
            .enable_row_group(true)
            .enable_pivot(true)
            .enable_cell_change_flash(false)
            .show_overflow_tooltip(true),
        GridColumn::text("region", if is_zh { "区域" } else { "Region" }, |r: &GridServiceRow| r.region.to_owned())
            .width(92.0)
            .filters([
                GridFilterOption::new("hz-1", "hz-1"),
                GridFilterOption::new("sh-2", "sh-2"),
                GridFilterOption::new("us-west", "us-west"),
                GridFilterOption::new("eu-central", "eu-central"),
            ])
            .on_filter(|r, v| r.region == v)
            .enable_row_group(true)
            .enable_pivot(true)
            .enable_cell_change_flash(false),
        GridColumn::text("latency", if is_zh { "延迟 (ms)" } else { "Latency" }, |r: &GridServiceRow| {
            format!("{} ms", r.latency_ms)
        })
        .numeric_value(|r: &GridServiceRow, _| Some(r.latency_ms as f64))
        .width(132.0)
        .numeric(true)
        .align(GridAlign::Right)
        .sortable(true)
        .column_group_show(GridColumnGroupShow::Always)
        .enable_cell_change_flash(false)
        .visual(GridVisualCell::DataBar { max: 200.0, color: Color::srgb(0x1677FF) }),
        GridColumn::text("qps", "QPS", |r: &GridServiceRow| r.qps.to_string())
            .numeric_value(|r: &GridServiceRow, _| Some(r.qps as f64))
            .width(104.0)
            .numeric(true)
            .align(GridAlign::Right)
            .sortable(true)
            .column_group_show(GridColumnGroupShow::Closed)
            .enable_cell_change_flash(false)
            .visual(GridVisualCell::Progress { max: 10_000.0, color: Color::srgb(0x52C41A) }),
        GridColumn::text("retries", if is_zh { "重试" } else { "Retries" }, |r: &GridServiceRow| {
            format!("{}", (r.index * 3) % 9)
        })
        .width(84.0)
        .numeric(true)
        .align(GridAlign::Right)
        .column_group_show(GridColumnGroupShow::Open)
        .enable_cell_change_flash(false),
        GridColumn::text("p99", "P99", |r: &GridServiceRow| format!("{} ms", r.latency_ms + 40))
            .width(98.0)
            .numeric(true)
            .align(GridAlign::Right)
            .column_group_show(GridColumnGroupShow::Open)
            .enable_cell_change_flash(false),
        GridColumn::text("tier", if is_zh { "等级" } else { "Tier" }, |r: &GridServiceRow| r.tier.to_owned())
            .width(112.0)
            .enable_row_group(true)
            .enable_pivot(true)
            .enable_cell_change_flash(false),
        GridColumn::text("owner", if is_zh { "负责人" } else { "Owner" }, move |r: &GridServiceRow| {
            edited_cell(&edits, r, "owner").unwrap_or_else(|| format!("team-{}", r.index % 5))
        })
        .width(130.0)
        .sortable(true)
        .enable_row_group(true)
        .enable_pivot(true)
        .enable_cell_change_flash(false),
        GridColumn::text("version", if is_zh { "版本" } else { "Version" }, |r: &GridServiceRow| {
            format!("v2.{}.{}", r.index % 12, r.index % 7)
        })
        .width(112.0)
        .enable_row_group(true)
        .enable_pivot(true)
        .enable_cell_change_flash(false),
        GridColumn::new("status", if is_zh { "健康度" } else { "Health" })
            .width(96.0)
            .fixed(GridPin::Right)
            .enable_row_group(true)
            .enable_pivot(true)
            .enable_cell_change_flash(false)
            .cell_text(|r: &GridServiceRow, _| r.status.to_owned())
            .render(|r: &GridServiceRow, _, cell_cx| {
                Tag::new(r.status).color(status_tag_color(r.status)).build(cell_cx)
            }),
    ]
}

/// Demo 1: 100k x Wide virtual grid with collapsible column groups, Side Bar strip, charts & Find.
fn build_virtual_100k_demo(s: &GalleryState, cx: &UiCtx, is_zh: bool) -> El {
    let theme = cx.theme();
    let ds = &s.desktop;
    let rows_100k = GridRows::lazy(ds.grid_row_count, GridServiceRow::synth)
        .with_key_fn(GridServiceRow::write_id);
    let columns_100k = main_grid_columns(is_zh, ds.grid_edit_cells.clone());
    let groups = vec![
        GridColumnGroup::new("node", if is_zh { "节点" } else { "Node" }).columns(["id"]),
        GridColumnGroup::new("core", if is_zh { "服务与区域" } else { "Service & Region" })
            .columns(["service", "region"]),
        GridColumnGroup::new("perf", if is_zh { "性能" } else { "Perf" })
            .open_by_default(false)
            .columns(["latency", "qps", "retries", "p99"]),
        GridColumnGroup::new("runtime", if is_zh { "运行元数据" } else { "Runtime" })
            .columns(["tier", "owner", "version"]),
        GridColumnGroup::new("health", if is_zh { "健康度" } else { "Health" }).columns(["status"]),
    ];
    let command_red = theme.error.base;
    let warning = theme.warning.base;
    let disabled_bg = theme.color_bg_container_disabled;
    let total_label = format!("{} {}", if is_zh { "合计" } else { "TOTAL" }, ds.grid_row_count);
    let pinned_bottom = vec![
        GridPinnedRow::new()
            .cell("id", total_label)
            .cell("service", if is_zh { "筛选实时汇总" } else { "Live filtered summary" })
            .cell("qps", "Σ 4.8M"),
    ];
    let grid_main = wire_gallery_export(
        VirtualDataGrid::new("ddg-main-grid", columns_100k, rows_100k, |r| r.id.clone()),
        "ddg-main-grid",
        is_zh,
    )
        .selection_mode(SelectionMode::Multiple)
        .selected_row_ids(ds.grid_selected.iter().map(|i| {
            let mut id = String::with_capacity(10);
            GridServiceRow::write_id(*i, &mut id);
            id
        }))
        .column_widths(ds.grid_widths.clone())
        .draggable_columns(true)
        .pinned_columns(ds.grid_pins.clone())
        .filters(ds.grid_filters.clone())
        .column_groups(groups)
        .floating_filters(true)
        .quick_filter(ds.grid_quick.text.clone())
        .virtual_columns(true)
        .loading(ds.grid_loading)
        .show_checkbox_col(true)
        .show_row_numbers(true)
        .pinned_bottom_rows(pinned_bottom)
        .is_row_disabled(|r, _| r.disabled)
        .row_style(move |r, _| r.disabled.then_some(GridCellStyle::bg(disabled_bg)))
        .cell_style(move |r, _, col| {
            if col == "latency" && r.latency_ms > 140 {
                Some(GridCellStyle::fg(warning))
            } else if r.status == "Degraded" && col == "status" {
                Some(GridCellStyle::fg(command_red))
            } else {
                None
            }
        })
        .height(460.0)
        .row_height(30.0)
        .striped(true)
        .copy_enabled(true)
        .enable_charts(true)
        .show_side_bar(true)
        .show_find_bar(true)
        .copy_group_headers(true)
        .toolbar([
            GridToolbarItem::columns(),
            GridToolbarItem::filters(),
            GridToolbarItem::quick_filter(),
            GridToolbarItem::chart(),
        ])
        .on_selection_change::<GalleryState>(|st, sel, _| {
            st.desktop.grid_selected = sel.selected_indices.clone();
        })
        .on_column_resize::<GalleryState>(|st, col_id, w, _| {
            st.desktop.grid_widths.insert(col_id.to_owned(), w);
        })
        .on_pin_change::<GalleryState>(|st, col_id, pin, _| {
            st.desktop.grid_pins.insert(col_id.to_owned(), pin);
        })
        .on_filter_change::<GalleryState>(|st, col_id, vals, _| {
            if vals.is_empty() {
                st.desktop.grid_filters.remove(col_id);
            } else {
                st.desktop.grid_filters.insert(col_id.to_owned(), vals.to_vec());
            }
        })
        .on_copy::<GalleryState>(|st, tsv, _| {
            st.desktop.grid_last_tsv = tsv.to_owned();
        })
        .build(cx);

    let column_state_json = snapshot_column_state(cx, "ddg-main-grid")
        .to_json()
        .unwrap_or_default();
    let column_state_preview = if column_state_json.chars().count() > 180 {
        format!("{}…", column_state_json.chars().take(180).collect::<String>())
    } else {
        column_state_json
    };

    let controls = row()
        .w_full()
        .flex_wrap()
        .gap(8.0)
        .center_y()
        .child(
            Segmented::new(
                "ddg-count-seg",
                vec![
                    SegmentedOption::new("100k", if is_zh { "100,000 行 · 虚拟滚动" } else { "100,000 Rows" }),
                    SegmentedOption::new("1k", if is_zh { "1,000 行" } else { "1,000 Rows" }),
                ],
                if ds.grid_row_count >= 100_000 { "100k" } else { "1k" },
            )
            .on_change(|st: &mut GalleryState, val, _| {
                st.desktop.grid_row_count = if val == "100k" { 100_000 } else { 1_000 };
            })
            .build(cx),
        )
        .child(
            Input::new("ddg-quick-input", &ds.grid_quick)
                .width(180.0)
                .size(ComponentSize::Small)
                .placeholder(if is_zh { "跨列快搜…" } else { "Quick filter…" })
                .prefix_icon(&icons::SEARCH)
                .allow_clear(true)
                .on_edit(|st: &mut GalleryState| &mut st.desktop.grid_quick)
                .build(cx),
        )
        .child(
            Button::new(if ds.grid_loading {
                if is_zh { "结束加载" } else { "Stop Loading" }
            } else if is_zh {
                "模拟加载"
            } else {
                "Simulate Loading"
            })
            .key("ddg-loading-btn")
            .size(ComponentSize::Small)
            .on_press(|st: &mut GalleryState| {
                st.desktop.grid_loading = !st.desktop.grid_loading;
            })
            .build(cx),
        )
        .child(
            Tag::new(format!(
                "{}: {}",
                if is_zh { "已选行" } else { "Selected" },
                ds.grid_selected.len()
            ))
            .color(TagColor::Processing)
            .build(cx),
        )
        .child(
            Button::new(if is_zh { "重置列宽 / 固定列 / 筛选" } else { "Reset Columns" })
                .key("ddg-reset-cols-btn")
                .size(ComponentSize::Small)
                .icon(&icons::RELOAD)
                .on_press(|st: &mut GalleryState| {
                    st.desktop.grid_widths.clear();
                    st.desktop.grid_filters.clear();
                    st.desktop.grid_pins.clear();
                    st.desktop.grid_pins.insert("id".into(), GridPin::Left);
                    st.desktop.grid_pins.insert("status".into(), GridPin::Right);
                    st.desktop.grid_quick = rune::TextEdit::new("");
                    st.desktop.grid_loading = false;
                })
                .build(cx),
        );

    col()
        .w_full()
        .min_w(0.0)
        .gap(10.0)
        .child(controls)
        .child(grid_main)
        .child(
            text(if is_zh {
                "点击「性能指标（可展开）」表头切换按钮展开 P99/重试列；右侧竖向 Side Bar 标签条一键切换 Columns/Filters 面板；工具栏 Chart 按钮或右键「Chart Range」呼出实时内嵌图表。"
            } else {
                "Click the Performance header toggle to reveal Retries/P99; use the right-edge vertical Side Bar to toggle Columns/Filters panels; click Chart or right-click Chart Range for embedded live charts."
            }.to_owned())
            .font(theme.font_sm())
            .color(theme.color_text_secondary)
            .wrap(),
        )
        .child(
            text(format!(
                "{}: {}",
                if is_zh { "列状态 JSON 快照" } else { "ColumnState JSON snapshot" },
                if column_state_preview.is_empty() { "{}".to_owned() } else { column_state_preview }
            ))
            .key("ddg-col-state-preview")
            .font(theme.font_tabular(theme.font_size_sm))
            .color(theme.color_text_tertiary)
            .wrap(),
        )
}

/// Demo 2: Undo/Redo, Cell vs Full-Row Edit, RichSelect/Date/LargeText/Number steppers,
/// 2D Smart Series Fill Handle, SparklineLine & integrated Charts.
fn build_edit_demo(s: &GalleryState, cx: &UiCtx, is_zh: bool, edits_version: u64) -> El {
    let theme = cx.theme();
    let ds = &s.desktop;
    let edit_rows: Vec<GridServiceRow> = (0..12).map(GridServiceRow::synth).collect();
    let edits_base = ds.grid_edit_cells.clone();
    let mk_text = |col: &'static str, fallback: fn(&GridServiceRow) -> String| {
        let edits = edits_base.clone();
        move |r: &GridServiceRow| edited_cell(&edits, r, col).unwrap_or_else(|| fallback(r))
    };
    let alert_color = theme.error.text;
    let edit_cols = vec![
        GridColumn::text("id", "ID", |r: &GridServiceRow| r.id.clone())
            .width(96.0)
            .editor(GridCellEditorKind::None),
        GridColumn::text(
            "service",
            if is_zh { "微服务" } else { "Service" },
            mk_text("service", |r| r.service.to_owned()),
        )
        .width(156.0)
        .min_width(140.0)
        .flex(1.0)
        .editor(GridCellEditorKind::Text)
        .validator(move |txt| (txt.trim().len() < 3).then(|| if is_zh { "至少 3 字符" } else { "Min 3 chars" }.to_owned()))
        .show_overflow_tooltip(true),
        GridColumn::text(
            "tier",
            if is_zh { "等级 (RichSelect)" } else { "Tier (Rich)" },
            mk_text("tier", |r| r.tier.to_owned()),
        )
        .width(152.0)
        .rich_select([
            GridEditorOption::new("Standard", "Standard"),
            GridEditorOption::new("Priority", "Priority"),
            GridEditorOption::new("Dedicated", "Dedicated"),
        ]),
        GridColumn::text(
            "latency",
            if is_zh { "延迟 (ms)" } else { "Latency (ms)" },
            mk_text("latency", |r| r.latency_ms.to_string()),
        )
        .width(108.0)
        .numeric(true)
        .align(GridAlign::Right)
        .editor(GridCellEditorKind::Number)
        .number_editor(Some(1.0), Some(500.0), 5.0, Some(0))
        .visual(GridVisualCell::DataBar { max: 220.0, color: Color::srgb(0x1677FF) }),
        GridColumn::text(
            "due",
            if is_zh { "维护日期" } else { "Date" },
            mk_text("due", |r| format!("2026-12-{:02}", (r.index % 28) + 1)),
        )
        .width(114.0)
        .date_editor(Some("2020-01-01".into()), Some("2030-12-31".into())),
        GridColumn::text(
            "note",
            if is_zh { "备注 (多行)" } else { "Note (Large)" },
            mk_text("note", |r| format!("Node {} OK", r.index + 1)),
        )
        .width(136.0)
        .min_width(130.0)
        .flex(0.8)
        .large_text_editor(4, Some(240)),
        GridColumn::text("trend", if is_zh { "趋势线" } else { "Trend Line" }, |r: &GridServiceRow| {
            format!("{},{},{},{},{}", 10 + (r.index % 7), 22 + (r.index % 5), 15, 34, 28 + (r.index % 9))
        })
        .width(126.0)
        .visual(GridVisualCell::SparklineLine { color: Color::srgb(0x722ED1) }),
        GridColumn::new("status", if is_zh { "状态" } else { "Status" })
            .width(108.0)
            .cell_text(|r: &GridServiceRow, _| r.status.to_owned())
            .render(|r: &GridServiceRow, _, cell_cx| {
                Tag::new(r.status).color(status_tag_color(r.status)).build(cell_cx)
            }),
    ];
    let mode_toggle = Segmented::new(
        "ddg-edit-mode",
        vec![
            SegmentedOption::new("cell", if is_zh { "单元格编辑" } else { "Cell Edit" }),
            SegmentedOption::new("row", if is_zh { "整行编辑 (FullRow)" } else { "Full-Row Edit" }),
        ],
        if ds.grid_full_row_edit { "row" } else { "cell" },
    )
    .on_change(|st: &mut GalleryState, val, _| {
        st.desktop.grid_full_row_edit = val == "row";
    })
    .build(cx);

    let grid = wire_gallery_export(
        VirtualDataGrid::new("ddg-edit-grid", edit_cols, GridRows::from(edit_rows), |r| r.id.clone()),
        "ddg-edit-grid",
        is_zh,
    )
        .rows_version(edits_version)
        .selection_mode(SelectionMode::Multiple)
        .cell_selection(true)
        .edit_type(if ds.grid_full_row_edit { GridEditType::FullRow } else { GridEditType::Cell })
        .undo_redo_cell_editing(true)
        .fill_handle_direction(GridFillHandleDirection::Both)
        .fill_handle_smart_series(true)
        .enable_charts(true)
        .show_checkbox_col(true)
        .toolbar([
            GridToolbarItem::undo(),
            GridToolbarItem::redo(),
            GridToolbarItem::separator(),
            GridToolbarItem::chart(),
        ])
        .height(340.0)
        .row_height(36.0)
        .striped(true)
        .copy_enabled(true)
        .cell_style(move |r: &GridServiceRow, _, col| {
            (col == "latency" && r.latency_ms > 140).then_some(GridCellStyle::fg(alert_color))
        })
        .on_cell_change::<GalleryState>(|st, orig, col, val, _| {
            st.desktop.grid_edit_cells.insert(format!("{orig}:{col}"), val.to_owned());
        })
        .build(cx);
    col().w_full().min_w(0.0).gap(10.0).child(mode_toggle).child(grid)
}

/// Demo 3: Dynamic Row Grouping Panel, AlignedColumns group rows, GroupFooter & PinnedBottom Grand Total.
fn build_group_demo(cx: &UiCtx, is_zh: bool) -> El {
    let group_rows: Vec<GridServiceRow> = (0..24).map(GridServiceRow::synth).collect();
    let group_cols = vec![
        GridColumn::text("id", "ID", |r: &GridServiceRow| r.id.clone()).width(116.0),
        GridColumn::text("region", if is_zh { "区域" } else { "Region" }, |r: &GridServiceRow| r.region.to_owned())
            .width(120.0)
            .enable_row_group(true),
        GridColumn::text("tier", if is_zh { "等级" } else { "Tier" }, |r: &GridServiceRow| r.tier.to_owned())
            .width(110.0)
            .enable_row_group(true),
        GridColumn::text("service", if is_zh { "服务" } else { "Service" }, |r: &GridServiceRow| r.service.to_owned())
            .width(150.0)
            .min_width(140.0)
            .flex(1.0),
        GridColumn::text("latency", if is_zh { "延迟" } else { "Latency" }, |r: &GridServiceRow| format!("{} ms", r.latency_ms))
            .width(110.0)
            .numeric(true)
            .align(GridAlign::Right)
            .sortable(true)
            .agg_func(GridAggFunc::Avg),
        GridColumn::text("qps", "QPS", |r: &GridServiceRow| r.qps.to_string())
            .width(120.0)
            .min_width(120.0)
            .flex(0.5)
            .numeric(true)
            .align(GridAlign::Right)
            .sortable(true)
            .agg_func(GridAggFunc::Sum)
            .visual(GridVisualCell::Progress { max: 10_000.0, color: Color::srgb(0x52C41A) }),
    ];
    let grid = wire_gallery_export(
        VirtualDataGrid::new("ddg-group-grid", group_cols, GridRows::from(group_rows), |r| r.id.clone()),
        "ddg-group-grid",
        is_zh,
    )
        .rows_version(1)
        .group_by(
            GridGroupConfig::new(["region"])
                .display_type(GridGroupDisplayType::AlignedColumns)
                .group_total_row(GridTotalRowPosition::Bottom)
                .aggregations([
                    GridAggregation::new("qps", GridAggFunc::Sum),
                    GridAggregation::new("latency", GridAggFunc::Avg),
                ])
                .group_row_height(32.0),
        )
        .row_group_panel(GridRowGroupPanelShow::Always)
        .grand_total_row(GridGrandTotalPosition::PinnedBottom)
        .toolbar([GridToolbarItem::columns(), GridToolbarItem::quick_filter()])
        .cell_selection(true)
        .height(460.0)
        .row_height(30.0)
        .striped(true)
        .build(cx);
    col().w_full().min_w(0.0).child(grid)
}

/// Demo 4: Dedicated Pagination demo (200 rows, selector [10, 25, 50], default sorters & row numbers).
fn build_pagination_demo(cx: &UiCtx, is_zh: bool) -> El {
    let page_rows = GridRows::lazy(200, GridServiceRow::synth).with_key_fn(GridServiceRow::write_id);
    let page_cols = vec![
        GridColumn::text("id", "ID", |r: &GridServiceRow| r.id.clone()).width(98.0).sortable(true),
        GridColumn::text("service", if is_zh { "服务" } else { "Service" }, |r: &GridServiceRow| r.service.to_owned())
            .width(150.0)
            .min_width(132.0)
            .flex(1.0)
            .sortable(true),
        GridColumn::text("region", if is_zh { "区域" } else { "Region" }, |r: &GridServiceRow| r.region.to_owned())
            .width(90.0)
            .sortable(true),
        GridColumn::text("latency", if is_zh { "延迟 (ms)" } else { "Latency (ms)" }, |r: &GridServiceRow| format!("{} ms", r.latency_ms))
            .width(116.0)
            .numeric(true)
            .align(GridAlign::Right)
            .sortable(true),
        GridColumn::text("qps", "QPS", |r: &GridServiceRow| r.qps.to_string())
            .width(90.0)
            .numeric(true)
            .align(GridAlign::Right)
            .sortable(true),
        GridColumn::text("status", if is_zh { "状态" } else { "Status" }, |r: &GridServiceRow| r.status.to_owned())
            .width(100.0),
    ];
    let grid = wire_gallery_export(
        VirtualDataGrid::new("ddg-page-grid", page_cols, page_rows, |r| r.id.clone()),
        "ddg-page-grid",
        is_zh,
    )
        .pagination(true)
        .pagination_page_size(10)
        .pagination_page_size_selector([10, 25, 50])
        .floating_filters(true)
        .show_row_numbers(true)
        .toolbar([GridToolbarItem::quick_filter()])
        .height(380.0)
        .row_height(28.0)
        .striped(true)
        .build(cx);
    col().w_full().min_w(0.0).child(grid)
}

/// Demo 5: Tree rows + variable-height master/detail expanded panels.
fn build_tree_demo(cx: &UiCtx, is_zh: bool) -> El {
    let tree_rows: Vec<GridServiceRow> = (0..10).map(GridServiceRow::synth).collect();
    let tree_cols = vec![
        GridColumn::text("id", "ID", |r: &GridServiceRow| r.id.clone()).width(184.0).min_width(164.0),
        GridColumn::text("service", if is_zh { "树形节点" } else { "Tree Node" }, |r: &GridServiceRow| r.service.to_owned()).width(180.0).min_width(160.0).flex(1.0),
        GridColumn::text("region", if is_zh { "区域" } else { "Region" }, |r: &GridServiceRow| r.region.to_owned()).width(120.0).min_width(110.0).flex(0.5),
        GridColumn::new("status", if is_zh { "状态" } else { "Status" })
            .width(110.0)
            .cell_text(|r: &GridServiceRow, _| r.status.to_owned())
            .render(|r: &GridServiceRow, _, cell_cx| {
                Tag::new(r.status).color(status_tag_color(r.status)).build(cell_cx)
            }),
    ];
    let grid = wire_gallery_export(
        VirtualDataGrid::new("ddg-tree-grid", tree_cols, GridRows::from(tree_rows), |r| r.id.clone()),
        "ddg-tree-grid",
        is_zh,
    )
        .rows_version(1)
        .tree_parent(|r: &GridServiceRow, _| match r.index {
            1..=3 => Some((0, false)),
            5 | 6 => Some((4, false)),
            8 | 9 => Some((7, false)),
            _ => None,
        })
        .default_expanded_depth(1)
        .detail_height(112.0)
        .detail_render(move |r: &GridServiceRow, orig, cell_cx| {
            let t = cell_cx.theme();
            row()
                .key(format!("ddg-tree-detail-{orig}"))
                .w_full()
                .h_full()
                .gap(12.0)
                .px(16.0)
                .py(10.0)
                .fill(t.color_fill_tertiary)
                .child(
                    col()
                        .gap(4.0)
                        .child(text(format!("{} · {}", r.id, r.service)).font(t.font_strong()).color(t.color_text))
                        .child(
                            text(format!(
                                "{}: {} ms   QPS: {}   {}: {}",
                                if is_zh { "延迟" } else { "Latency" },
                                r.latency_ms,
                                r.qps,
                                if is_zh { "等级" } else { "Tier" },
                                r.tier,
                            ))
                            .font(t.font_tabular(t.font_size_sm))
                            .color(t.color_text_secondary),
                        ),
                )
                .child(Tag::new(r.status).color(status_tag_color(r.status)).build(cell_cx))
        })
        .cell_selection(true)
        .show_row_numbers(true)
        .height(330.0)
        .row_height(32.0)
        .striped(true)
        .build(cx);
    col().w_full().min_w(0.0).child(grid)
}

/// Demo 6: Nested interactive Select cells.
fn build_nested_cells_demo(s: &GalleryState, cx: &UiCtx, is_zh: bool) -> El {
    let cell_rows = GridRows::lazy(12, GridServiceRow::synth).with_key_fn(GridServiceRow::write_id);
    let tier_overrides = s.desktop.grid_tier_overrides.clone();
    let cell_cols = vec![
        GridColumn::text("id", "ID", |r: &GridServiceRow| r.id.clone()).width(118.0),
        GridColumn::text("service", if is_zh { "组件服务" } else { "Service" }, |r: &GridServiceRow| r.service.to_owned()).width(156.0).min_width(150.0).flex(1.0),
        GridColumn::new("tier", if is_zh { "调度等级 (嵌套 Select)" } else { "Tier (Nested Select)" })
            .width(172.0)
            .cell_text({
                let tier_overrides = tier_overrides.clone();
                move |r: &GridServiceRow, _| {
                    tier_overrides.get(&r.index).map_or(r.tier, String::as_str).to_owned()
                }
            })
            .render({
                let overrides = tier_overrides;
                move |r: &GridServiceRow, _, cell_cx| {
                    let cur = overrides.get(&r.index).map_or(r.tier, String::as_str).to_owned();
                    let row_idx = r.index;
                    Select::new(
                        format!("ddg-cell-tier-{}", r.id),
                        vec![
                            SelectOption::new("Standard", "Standard"),
                            SelectOption::new("Priority", "Priority"),
                            SelectOption::new("Dedicated", "Dedicated"),
                        ],
                    )
                    .value(Some(cur.as_str()))
                    .size(ComponentSize::Small)
                    .width(142.0)
                    .on_choose::<GalleryState>(move |st, val, _| {
                        st.desktop.grid_tier_overrides.insert(row_idx, val.to_owned());
                    })
                    .build(cell_cx)
                }
            }),
        GridColumn::new("status", if is_zh { "状态" } else { "Status" })
            .width(116.0)
            .min_width(116.0)
            .flex(0.4)
            .cell_text(|r: &GridServiceRow, _| r.status.to_owned())
            .render(|r: &GridServiceRow, _, cell_cx| {
                Tag::new(r.status).color(status_tag_color(r.status)).build(cell_cx)
            }),
    ];
    let grid = wire_gallery_export(
        VirtualDataGrid::new("ddg-cells-grid", cell_cols, cell_rows, |r| r.id.clone()),
        "ddg-cells-grid",
        is_zh,
    )
        .selection_mode(SelectionMode::Single)
        .cell_selection(true)
        .height(260.0)
        .row_height(38.0)
        .build(cx);
    col().w_full().min_w(0.0).child(grid)
}
