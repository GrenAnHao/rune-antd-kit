//! Dedicated Official Ant Design v6.7.3 `Table 表格` Core Documentation (`table_doc.rs`)
//! covering core selection, multi-column sorting, tree/search/custom filter panels, reset,
//! column defaults, pagination placement, and loading/empty/size states.

use std::collections::HashMap;
use antd_rune::data_display::table::ColumnWidth;
use antd_rune::data_display::table::SortOrder;
use antd_rune::data_display::table::Table;
use antd_rune::data_display::table::TableColumn;
use antd_rune::data_display::table::TableColumnDefaults;
use antd_rune::data_display::table::TableFilterDropdownCtx;
use antd_rune::data_display::table::TableFilterMode;
use antd_rune::data_display::table::TableFilterOption;
use antd_rune::data_display::table::TablePaginationConfig;
use antd_rune::data_display::table::TablePaginationPosition;
use antd_rune::data_display::table::TableRowSelection;
use antd_rune::data_display::table::TableSelectionItem;
use antd_rune::data_display::table::TableSelectionType;
use antd_rune::data_display::table::reset_table_filters_in_store;
use antd_rune::icons;
use antd_rune::prelude::*;
use rune::Align;
use rune::El;
use rune::Key;
use rune::KeyHandler;
use rune::TxHandler;
use rune::col;
use rune::el;
use rune::row;
use rune::text;
use crate::catalog::ComponentMeta;
use crate::code_box::ApiRow;
use crate::code_box::CodeBoxSpec;
use crate::code_box::TokenRow;
use crate::code_box::render_doc_page;
use crate::docs::mutate_doc;
use crate::docs::read_doc;
use crate::state::GalleryState;
use antd_rune::data_display::table::TableCellSpan;
use antd_rune::data_display::table::TableExpandable;
use antd_rune::data_display::table::TableFixed;
use rune::Color;
use antd_rune::data_display::table::TableSticky;
use antd_rune::data_display::table::TableSummaryCell;
use antd_rune::data_display::table::TableSummaryFixed;
use antd_rune::data_display::table::TableSummaryRow;

#[derive(Clone, Debug)]
struct PersonRow {
    key: &'static str,
    name: &'static str,
    age: u32,
    chinese: u32,
    math: u32,
    english: u32,
    address: &'static str,
}

fn sample_rows() -> Vec<PersonRow> {
    vec![
        PersonRow { key: "1", name: "John Brown", age: 32, chinese: 98, math: 60, english: 70, address: "New York No. 1 Lake Park" },
        PersonRow { key: "2", name: "Jim Green", age: 42, chinese: 98, math: 66, english: 89, address: "London No. 1 Lake Park" },
        PersonRow { key: "3", name: "Joe Black", age: 32, chinese: 98, math: 90, english: 70, address: "Sydney No. 1 Lake Park" },
        PersonRow { key: "4", name: "Jim Red", age: 32, chinese: 88, math: 99, english: 89, address: "London No. 2 Lake Park" },
    ]
}

#[derive(Clone)]
struct TableCoreLocal {
    sel_type: TableSelectionType,
    sel_keys: Vec<String>,
    op_sel_keys: Vec<String>,
    custom_sel_keys: Vec<String>,
    loading: bool,
    size: ComponentSize,
    bordered: bool,
    reset_filters: HashMap<String, Vec<String>>,
    reset_sort: Option<(&'static str, SortOrder)>,
    custom_filter_text: String,
    custom_filter_applied: String,
    page_pos: TablePaginationPosition,
    pager_page: usize,
}

impl Default for TableCoreLocal {
    fn default() -> Self {
        Self {
            sel_type: TableSelectionType::Checkbox,
            sel_keys: Vec::new(),
            op_sel_keys: Vec::new(),
            custom_sel_keys: Vec::new(),
            loading: false,
            size: ComponentSize::Large,
            bordered: false,
            reset_filters: HashMap::new(),
            reset_sort: None,
            custom_filter_text: String::new(),
            custom_filter_applied: String::new(),
            page_pos: TablePaginationPosition::BottomRight,
            pager_page: 1,
        }
    }
}

/// Entrypoint routed from `docs/mod.rs`.
pub fn render(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    doc_table(meta, s, cx)
}

#[allow(clippy::too_many_lines)]
pub fn doc_table(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let st: TableCoreLocal = read_doc(cx, "state");
    let rows = sample_rows();

    // 1. row-selection (Checkbox / Radio + disabled row)
    let d_sel = col()
        .gap(10.0)
        .child(
            RadioGroup::new(
                "tbl-doc-sel-ty",
                vec![
                    ChoiceOption::new("checkbox", "Checkbox"),
                    ChoiceOption::new("radio", "radio"),
                ],
                if st.sel_type == TableSelectionType::Checkbox {
                    "checkbox"
                } else {
                    "radio"
                },
            )
            .on_change(|g: &mut GalleryState, v, _| {
                mutate_doc::<TableCoreLocal>(g, "table", "state", |d| {
                    d.sel_type = if v == "radio" {
                        TableSelectionType::Radio
                    } else {
                        TableSelectionType::Checkbox
                    };
                });
            })
            .build(cx),
        )
        .child(
            Table::new(
                "tbl-doc-sel",
                vec![
                    TableColumn::text("name", "Name", ColumnWidth::Flex(1.0), |r: &PersonRow| r.name.into()),
                    TableColumn::text("age", "Age", ColumnWidth::Fixed(80.0), |r: &PersonRow| r.age.to_string()),
                    TableColumn::text("address", "Address", ColumnWidth::Flex(1.5), |r: &PersonRow| r.address.into()),
                ],
                &rows,
                |r| r.key.into(),
            )
            .row_selection_config(
                TableRowSelection::new()
                    .selection_type(st.sel_type)
                    .selected_row_keys(st.sel_keys.clone())
                    .get_disabled(|r: &PersonRow| r.name == "Disabled User" || r.key == "4")
                    .on_change(|g: &mut GalleryState, keys, _| {
                        mutate_doc::<TableCoreLocal>(g, "table", "state", |d| d.sel_keys = keys.to_vec());
                    }),
            )
            .build(cx),
        );

    // 2. row-selection-and-operation
    let has_sel = !st.op_sel_keys.is_empty();
    let d_sel_op = col()
        .gap(10.0)
        .child(
            row()
                .gap(10.0)
                .center_y()
                .child(
                    Button::new("Reload")
                        .primary()
                        .size(ComponentSize::Small)
                        .disabled(!has_sel)
                        .on_press(|g: &mut GalleryState| {
                            mutate_doc::<TableCoreLocal>(g, "table", "state", |d| d.op_sel_keys.clear());
                        })
                        .build(cx),
                )
                .child(
                    text(if has_sel {
                        format!("Selected {} items", st.op_sel_keys.len())
                    } else {
                        "Select rows to operate".to_owned()
                    })
                    .font(theme.font_sm())
                    .color(theme.color_text_secondary),
                ),
        )
        .child(
            Table::new(
                "tbl-doc-sel-op",
                vec![
                    TableColumn::text("name", "Name", ColumnWidth::Flex(1.0), |r: &PersonRow| r.name.into()),
                    TableColumn::text("age", "Age", ColumnWidth::Fixed(80.0), |r: &PersonRow| r.age.to_string()),
                    TableColumn::text("address", "Address", ColumnWidth::Flex(1.4), |r: &PersonRow| r.address.into()),
                ],
                &rows,
                |r| r.key.into(),
            )
            .row_selection_config(
                TableRowSelection::new()
                    .selected_row_keys(st.op_sel_keys.clone())
                    .on_change(|g: &mut GalleryState, keys, _| {
                        mutate_doc::<TableCoreLocal>(g, "table", "state", |d| d.op_sel_keys = keys.to_vec());
                    }),
            )
            .build(cx),
        );

    // 3. row-selection-custom
    let d_sel_custom = Table::new(
        "tbl-doc-sel-custom",
        vec![
            TableColumn::text("name", "Name", ColumnWidth::Flex(1.0), |r: &PersonRow| r.name.into()),
            TableColumn::text("age", "Age", ColumnWidth::Fixed(80.0), |r: &PersonRow| r.age.to_string()),
            TableColumn::text("address", "Address", ColumnWidth::Flex(1.4), |r: &PersonRow| r.address.into()),
        ],
        &rows,
        |r| r.key.into(),
    )
    .row_selection_config(
        TableRowSelection::new()
            .selected_row_keys(st.custom_sel_keys.clone())
            .selections(vec![
                TableSelectionItem::select_all("Select All Data"),
                TableSelectionItem::select_invert("Invert Current Page"),
                TableSelectionItem::select_none("Clear All Data"),
                TableSelectionItem::select_odd("Select Odd Row"),
                TableSelectionItem::select_even("Select Even Row"),
            ])
            .on_change(|g: &mut GalleryState, keys, _| {
                mutate_doc::<TableCoreLocal>(g, "table", "state", |d| {
                    d.custom_sel_keys = keys.to_vec();
                });
            }),
    )
    .build(cx);

    // 4. multiple-sorter
    let d_multi_sort = Table::new(
        "tbl-doc-msort",
        vec![
            TableColumn::text("name", "Name", ColumnWidth::Flex(1.0), |r: &PersonRow| r.name.into()),
            TableColumn::text("chinese", "Chinese Score", ColumnWidth::Fixed(130.0), |r: &PersonRow| r.chinese.to_string())
                .sorter_multiple(3)
                .comparator(|a, b| a.chinese.cmp(&b.chinese)),
            TableColumn::text("math", "Math Score", ColumnWidth::Fixed(120.0), |r: &PersonRow| r.math.to_string())
                .sorter_multiple(2)
                .comparator(|a, b| a.math.cmp(&b.math)),
            TableColumn::text("english", "English Score", ColumnWidth::Fixed(130.0), |r: &PersonRow| r.english.to_string())
                .sorter_multiple(1)
                .comparator(|a, b| a.english.cmp(&b.english)),
        ],
        &rows,
        |r| r.key.into(),
    )
    .build(cx);

    // 5. head + filter-in-tree + filter-search
    let d_filter_tree_search = Table::new(
        "tbl-doc-fts",
        vec![
            TableColumn::text("name", "Name", ColumnWidth::Flex(1.0), |r: &PersonRow| r.name.into())
                .filter_mode(TableFilterMode::Tree)
                .filter_search(true)
                .filters(vec![
                    TableFilterOption::new("Joe", "Joe"),
                    TableFilterOption::new("Submenu", "Submenu").children(vec![
                        TableFilterOption::new("Jim Green", "Jim Green"),
                        TableFilterOption::new("Jim Red", "Jim Red"),
                    ]),
                ])
                .on_filter_match(|r, v| r.name.contains(v)),
            TableColumn::text("age", "Age", ColumnWidth::Fixed(90.0), |r: &PersonRow| r.age.to_string())
                .sortable(true),
            TableColumn::text("address", "Address", ColumnWidth::Flex(1.5), |r: &PersonRow| r.address.into())
                .filter_search(true)
                .filters(vec![
                    TableFilterOption::new("London", "London"),
                    TableFilterOption::new("New York", "New York"),
                ])
                .on_filter_match(|r, v| r.address.contains(v)),
        ],
        &rows,
        |r| r.key.into(),
    )
    .build(cx);

    // 6. reset-filter
    let mut reset_rows = rows.clone();
    if let Some((sk, ord)) = st.reset_sort {
        reset_rows.sort_by(|a, b| {
            let c = match sk {
                "name" => a.name.cmp(b.name),
                "age" => a.age.cmp(&b.age),
                _ => a.address.cmp(b.address),
            };
            if ord == SortOrder::Descend { c.reverse() } else { c }
        });
    }
    let rf_ref = &st.reset_filters;
    reset_rows.retain(|r| {
        let ok_name = rf_ref.get("name").is_none_or(|v| v.is_empty() || v.iter().any(|x| r.name.contains(x)));
        let ok_addr = rf_ref.get("address").is_none_or(|v| v.is_empty() || v.iter().any(|x| r.address.contains(x)));
        ok_name && ok_addr
    });
    let d_reset = col()
        .gap(10.0)
        .child(
            row()
                .gap(8.0)
                .child(
                    Button::new("Sort age")
                        .size(ComponentSize::Small)
                        .on_press(|g: &mut GalleryState| {
                            mutate_doc::<TableCoreLocal>(g, "table", "state", |d| {
                                d.reset_sort = Some(("age", SortOrder::Descend));
                            });
                        })
                        .build(cx),
                )
                .child(
                    Button::new("Clear filters")
                        .size(ComponentSize::Small)
                        .on_press_tx(|g: &mut GalleryState, tx| {
                            let _ = tx;
                            mutate_doc::<TableCoreLocal>(g, "table", "state", |d| {
                                d.reset_filters.clear();
                            });
                        })
                        .build(cx),
                )
                .child(
                    Button::new("Clear filters & sorters")
                        .size(ComponentSize::Small)
                        .on_press(|g: &mut GalleryState| {
                            mutate_doc::<TableCoreLocal>(g, "table", "state", |d| {
                                d.reset_filters.clear();
                                d.reset_sort = None;
                            });
                        })
                        .build(cx),
                ),
        )
        .child(
            Table::new(
                "tbl-doc-reset",
                vec![
                    TableColumn::text("name", "Name", ColumnWidth::Flex(1.0), |r: &PersonRow| r.name.into())
                        .sortable(true)
                        .filters(vec![TableFilterOption::new("Joe", "Joe"), TableFilterOption::new("Jim", "Jim")]),
                    TableColumn::text("age", "Age", ColumnWidth::Fixed(80.0), |r: &PersonRow| r.age.to_string())
                        .sortable(true),
                    TableColumn::text("address", "Address", ColumnWidth::Flex(1.4), |r: &PersonRow| r.address.into())
                        .filters(vec![TableFilterOption::new("London", "London"), TableFilterOption::new("New York", "New York")]),
                ],
                &reset_rows,
                |r| r.key.into(),
            )
            .sort_opt(st.reset_sort)
            .filtered_values(&st.reset_filters)
            .on_sort(|g: &mut GalleryState, col_k, _| {
                let ck = match col_k { "name" => "name", "age" => "age", _ => "address" };
                mutate_doc::<TableCoreLocal>(g, "table", "state", |d| {
                    d.reset_sort = match d.reset_sort {
                        Some((k, SortOrder::Ascend)) if k == ck => Some((ck, SortOrder::Descend)),
                        Some((k, SortOrder::Descend)) if k == ck => None,
                        _ => Some((ck, SortOrder::Ascend)),
                    };
                });
            })
            .on_filter(|g: &mut GalleryState, ck, vals, _| {
                let key = ck.to_owned();
                let v = vals.to_vec();
                mutate_doc::<TableCoreLocal>(g, "table", "state", |d| {
                    if v.is_empty() { d.reset_filters.remove(&key); } else { d.reset_filters.insert(key, v); }
                });
            })
            .build(cx),
        );
    let _ = (reset_table_filters_in_store, &icons::SEARCH);

    // 7. custom-filter-panel
    let cfp_q = st.custom_filter_applied.trim().to_lowercase();
    let cfp_rows: Vec<PersonRow> = rows
        .iter()
        .filter(|r| cfp_q.is_empty() || r.name.to_lowercase().contains(&cfp_q))
        .cloned()
        .collect();
    let draft_q = st.custom_filter_text.clone();
    let d_custom_filter = Table::new(
        "tbl-doc-cfp",
        vec![
            TableColumn::text("name", "Name", ColumnWidth::Flex(1.0), |r: &PersonRow| r.name.into())
                .filter_dropdown(move |f_cx, f_ctx: &TableFilterDropdownCtx| {
                    let t = f_cx.theme();
                    let ctx_ok = f_ctx.clone();
                    let ctx_rst = f_ctx.clone();
                    let q_txt = draft_q.clone();
                    col()
                        .w(210.0)
                        .gap(8.0)
                        .padding(6.0)
                        .child(
                            el().key("tbl-doc-cfp-input")
                                .w_full()
                                .h(28.0)
                                .px(8.0)
                                .border(1.0, t.color_border)
                                .radius(t.border_radius_sm)
                                .focusable(true)
                                .child(text(if q_txt.is_empty() { "Search name".to_owned() } else { q_txt }).font(t.font_sm()).color(t.color_text))
                                .on_press(TxHandler::from_erased(|_, tx| tx.focus("tbl-doc-cfp-input", true)))
                                .on_key_handler(KeyHandler::from_erased(|s, ev, _| {
                                    let g = s.downcast::<GalleryState>();
                                    match &ev.key {
                                        Key::Text(ch) => {
                                            let c = ch.clone();
                                            mutate_doc::<TableCoreLocal>(g, "table", "state", |d| d.custom_filter_text.push_str(&c));
                                            true
                                        }
                                        Key::Backspace => {
                                            mutate_doc::<TableCoreLocal>(g, "table", "state", |d| { d.custom_filter_text.pop(); });
                                            true
                                        }
                                        _ => false,
                                    }
                                })),
                        )
                        .child(
                            row()
                                .gap(6.0)
                                .child(
                                    Button::new("Search")
                                        .primary()
                                        .size(ComponentSize::Small)
                                        .on_press_handler(TxHandler::from_erased(move |s, tx| {
                                            let g = s.downcast::<GalleryState>();
                                            mutate_doc::<TableCoreLocal>(g, "table", "state", |d| {
                                                d.custom_filter_applied = d.custom_filter_text.clone();
                                            });
                                            ctx_ok.close();
                                            let _ = tx;
                                        }))
                                        .build(f_cx),
                                )
                                .child(
                                    Button::new("Reset")
                                        .size(ComponentSize::Small)
                                        .on_press_handler(TxHandler::from_erased(move |mut s, tx| {
                                            {
                                                let g = s.reborrow().downcast::<GalleryState>();
                                                mutate_doc::<TableCoreLocal>(g, "table", "state", |d| {
                                                    d.custom_filter_text.clear();
                                                    d.custom_filter_applied.clear();
                                                });
                                            }
                                            ctx_rst.clear_filters(s, tx);
                                        }))
                                        .build(f_cx),
                                ),
                        )
                }),
            TableColumn::text("age", "Age", ColumnWidth::Fixed(80.0), |r: &PersonRow| r.age.to_string()),
            TableColumn::text("address", "Address", ColumnWidth::Flex(1.5), |r: &PersonRow| r.address.into()),
        ],
        &cfp_rows,
        |r| r.key.into(),
    )
    .build(cx);

    // 8. basic (`demo/basic.tsx`) + size-empty (size / bordered / loading / empty slot)
    let empty_rows: Vec<PersonRow> = Vec::new();
    let d_basic = Table::new(
        "tbl-doc-basic",
        vec![
            TableColumn::custom("name", "Name", ColumnWidth::Flex(0.9), |r: &PersonRow, _, c| {
                text(r.name).wrap().font(c.theme().font_base()).color(c.theme().primary.base)
            }),
            TableColumn::text("age", "Age", ColumnWidth::Fixed(64.0), |r: &PersonRow| r.age.to_string()),
            TableColumn::text("address", "Address", ColumnWidth::Flex(1.3), |r: &PersonRow| r.address.into()),
            TableColumn::custom("tag", "Tags", ColumnWidth::Flex(1.05), |r: &PersonRow, _, c| {
                let mut tags = row().w_full().min_w(0.0).gap(6.0).flex_wrap().center_y();
                match r.key {
                    "1" => {
                        tags = tags
                            .child(Tag::new("NICE").preset(PresetColor::Green).build(c))
                            .child(Tag::new("DEVELOPER").preset(PresetColor::Geekblue).build(c));
                    }
                    "2" => {
                        tags = tags.child(Tag::new("KAWAII").preset(PresetColor::Volcano).build(c));
                    }
                    _ => {
                        tags = tags
                            .child(Tag::new("COOL").preset(PresetColor::Green).build(c))
                            .child(Tag::new("TEACHER").preset(PresetColor::Geekblue).build(c));
                    }
                }
                tags
            }),
            TableColumn::custom("action", "Action", ColumnWidth::Flex(1.25), |r: &PersonRow, _, c| {
                row()
                    .w_full()
                    .min_w(0.0)
                    .gap(12.0)
                    .flex_wrap()
                    .center_y()
                    .child(text(format!("Invite {}", r.name)).wrap().font(c.theme().font_base()).color(c.theme().primary.base))
                    .child(text("Delete").font(c.theme().font_base()).color(c.theme().primary.base))
            }),
        ],
        &rows[..3],
        |r| r.key.into(),
    )
    .pagination(1, 10, 3)
    .build(cx);

    let d_size_empty = col()
        .gap(8.0)
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(
                    RadioGroup::new(
                        "tbl-doc-sz-rg",
                        vec![
                            ChoiceOption::new("sm", "Small"),
                            ChoiceOption::new("md", "Middle"),
                            ChoiceOption::new("lg", "Large"),
                        ],
                        match st.size {
                            ComponentSize::Small => "sm",
                            ComponentSize::Middle => "md",
                            ComponentSize::Large => "lg",
                        },
                    )
                    .option_type(RadioOptionType::Button)
                    .on_change(|g: &mut GalleryState, v, _| {
                        mutate_doc::<TableCoreLocal>(g, "table", "state", |d| {
                            d.size = match v {
                                "sm" => ComponentSize::Small,
                                "lg" => ComponentSize::Large,
                                _ => ComponentSize::Middle,
                            };
                        });
                    })
                    .build(cx),
                )
                .child(
                    Switch::new("tbl-doc-bdr-sw", st.bordered)
                        .label("bordered")
                        .on_change(|g: &mut GalleryState| {
                            mutate_doc::<TableCoreLocal>(g, "table", "state", |d| d.bordered = !d.bordered);
                        })
                        .build(cx),
                )
                .child(
                    Switch::new("tbl-doc-ld-sw", st.loading)
                        .label("loading")
                        .on_change(|g: &mut GalleryState| {
                            mutate_doc::<TableCoreLocal>(g, "table", "state", |d| d.loading = !d.loading);
                        })
                        .build(cx),
                ),
        )
        .child(
            Table::new(
                "tbl-doc-size-empty",
                vec![
                    TableColumn::text("name", "Name", ColumnWidth::Flex(1.0), |r: &PersonRow| r.name.into()),
                    TableColumn::text("age", "Age", ColumnWidth::Fixed(80.0), |r: &PersonRow| r.age.to_string()),
                ],
                &empty_rows,
                |r| r.key.into(),
            )
            .size(st.size)
            .bordered(st.bordered)
            .loading(st.loading)
            .empty_text("暂无匹配数据 (No matching rows)")
            .build(cx),
        );

    // 9. column-defaults + pagination
    let d_col_defaults = Table::new(
        "tbl-doc-defaults",
        vec![
            TableColumn::text("name", "Name", ColumnWidth::Flex(1.0), |r: &PersonRow| r.name.into()),
            TableColumn::text("age", "Age", ColumnWidth::Fixed(80.0), |r: &PersonRow| r.age.to_string()),
            TableColumn::text("address", "Address", ColumnWidth::Flex(1.2), |r: &PersonRow| r.address.into()),
        ],
        &rows,
        |r| r.key.into(),
    )
    .column_defaults(TableColumnDefaults {
        align: Some(Align::Center),
        ellipsis: Some(true),
        sort_directions: Some(vec![SortOrder::Descend, SortOrder::Ascend]),
        filter_multiple: Some(true),
        sorter_tooltip: None,
    })
    .pagination_config(
        TablePaginationConfig::new(st.pager_page, 2, rows.len())
            .position(vec![st.page_pos])
            .show_quick_jumper(true),
    )
    .build(cx);

    let mut all_demos = vec![
        CodeBoxSpec::new("tbl-basic", "基本用法 (basic)", "基础表格与列标签展示。", "Table::new(...).build(cx)", d_basic),
        CodeBoxSpec::new("tbl-row-selection", "可选择 (row-selection)", "Checkbox / Radio 单多选与禁选行控制。", "Table::new(...).row_selection_config(...).build(cx)", d_sel),
        CodeBoxSpec::new("tbl-row-selection-op", "选择和操作 (row-selection-and-operation)", "勾选行后触发批量操作与重置。", "TableRowSelection::new().on_change(...)", d_sel_op),
        CodeBoxSpec::new("tbl-row-selection-custom", "自定义选择项 (row-selection-custom)", "内置全选/反选/清空/奇偶行快捷菜单。", "TableRowSelection::new().selections(vec![...])", d_sel_custom),
        CodeBoxSpec::new("tbl-multiple-sorter", "多列排序 (multiple-sorter)", "sorter_multiple(rank) 支持多列优先级组合排序。", "TableColumn::text(...).sorter_multiple(3).comparator(...)", d_multi_sort),
        CodeBoxSpec::new("tbl-filter-tree-search", "树形/搜索筛选 (filter-in-tree / filter-search)", "支持树型级联筛选与弹层内关键字过滤。", "TableColumn::text(...).filter_mode(TableFilterMode::Tree).filter_search(true)", d_filter_tree_search),
        CodeBoxSpec::new("tbl-reset-filter", "可控筛选和排序 (reset-filter)", "通过按钮受控重置排序与列筛选条件。", "Table::new(...).sort_opt(...).filtered_values(...)", d_reset),
        CodeBoxSpec::new("tbl-custom-filter-panel", "自定义筛选菜单 (custom-filter-panel)", "filter_dropdown 通过 &UiCtx + PopupFrame 自定义任意搜索表单。", "TableColumn::text(...).filter_dropdown(...)", d_custom_filter),
        CodeBoxSpec::new("tbl-size-empty", "尺寸、边框、加载态与空状态 (size / custom-empty)", "动态切换 Small / Middle / Large、边框、loading 遮罩与自定义空文案。", "Table::new(...).size(sz).bordered(true).empty_text(...)", d_size_empty),
        CodeBoxSpec::new("tbl-column-defaults", "默认列配置与分页定位 (column-defaults / pagination)", "TableColumnDefaults 统一下发默认对齐/省略，配合 TablePaginationConfig 定位分页栏。", "Table::new(...).column_defaults(...).pagination_config(...)", d_col_defaults),
    ];
    all_demos.extend(extra_code_boxes(s, cx));
    all_demos.extend(more_code_boxes(s, cx));

    render_doc_page(
        meta,
        s,
        cx,
        false,
        all_demos,
        vec![
            ApiRow::new("row_selection_config", "单/多选、禁用判断、自定义菜单与父子联动配置", "TableRowSelection<T>", "-"),
            ApiRow::new("expandable / children_column", "详情展开行、嵌套表格或树形子数据提取", "TableExpandable / Fn", "-"),
            ApiRow::new("sticky / fixed", "吸顶表头/汇总与左右固定列", "TableSticky / TableFixed", "-"),
            ApiRow::new("on_cell / header_col_span", "跨行/跨列单元格与表头合并", "Fn(&T, usize) -> TableCellSpan", "-"),
            ApiRow::new("draggable_rows / draggable_columns", "行与列 1:1 拖拽重排（支持 Escape 回滚）", "bool", "false"),
            ApiRow::new("virtual_scroll / scroll_to", "虚拟滚动视口高度与指定行跳转", "Option<f32>", "None"),
            ApiRow::new(
            "show_scroll_bar",
            "自定义叠加滚动条显示策略（普通表格默认 Always，虚拟表格默认 Optional；支持 bool）",
            "ScrollBarVisibility | bool",
            "Always / Optional",
        ),
        ],
        vec![
            TokenRow::new("headerBg / headerColor", "表头底色与文字颜色", "Color", "colorFillAlter / colorText"),
            TokenRow::new("rowHoverBg / rowSelectedBg", "行悬停与选中高亮底色", "Color", "colorFillAlter / primary.bg"),
            TokenRow::new("borderColor", "表格边框与单元格分割线", "Color", "colorBorderSecondary"),
        ],
    )
}

#[derive(Clone, Debug)]
struct ExtraRow {
    key: String,
    name: String,
    age: u32,
    tel: String,
    phone: String,
    address: String,
    desc: String,
    children: Vec<ExtraRow>,
}

fn sample_extra_rows() -> Vec<ExtraRow> {
    vec![
        ExtraRow {
            key: "1".into(),
            name: "John Brown".into(),
            age: 32,
            tel: "0571-22098909".into(),
            phone: "18889898989".into(),
            address: "New York No. 1 Lake Park".into(),
            desc: "My name is John Brown, I am 32 years old, living in New York No. 1 Lake Park.".into(),
            children: Vec::new(),
        },
        ExtraRow {
            key: "2".into(),
            name: "Jim Green".into(),
            age: 42,
            tel: "0571-22098333".into(),
            phone: "18889898888".into(),
            address: "London No. 1 Lake Park".into(),
            desc: "My name is Jim Green, I am 42 years old, living in London No. 1 Lake Park.".into(),
            children: Vec::new(),
        },
        ExtraRow {
            key: "3".into(),
            name: "Joe Black".into(),
            age: 32,
            tel: "0575-22098909".into(),
            phone: "18900010002".into(),
            address: "Sydney No. 1 Lake Park".into(),
            desc: "Not expandable".into(),
            children: Vec::new(),
        },
        ExtraRow {
            key: "4".into(),
            name: "Jim Red".into(),
            age: 18,
            tel: "0575-22098909".into(),
            phone: "18900010002".into(),
            address: "London No. 2 Lake Park".into(),
            desc: "My name is Jim Red, I am 18 years old, living in London No. 2 Lake Park.".into(),
            children: Vec::new(),
        },
        ExtraRow {
            key: "5".into(),
            name: "Jake White".into(),
            age: 18,
            tel: "0575-22098909".into(),
            phone: "18900010002".into(),
            address: "Dublin No. 2 Lake Park".into(),
            desc: "My name is Jake White, I am 18 years old, living in Dublin No. 2 Lake Park.".into(),
            children: Vec::new(),
        },
    ]
}

fn sample_tree_rows() -> Vec<ExtraRow> {
    vec![
        ExtraRow {
            key: "1".into(),
            name: "John Brown sr.".into(),
            age: 60,
            tel: "0571-1".into(),
            phone: "188".into(),
            address: "New York No. 1 Lake Park".into(),
            desc: String::new(),
            children: vec![
                ExtraRow {
                    key: "11".into(),
                    name: "John Brown".into(),
                    age: 42,
                    tel: "0571-11".into(),
                    phone: "188".into(),
                    address: "New York No. 2 Lake Park".into(),
                    desc: String::new(),
                    children: Vec::new(),
                },
                ExtraRow {
                    key: "12".into(),
                    name: "John Brown jr.".into(),
                    age: 30,
                    tel: "0571-12".into(),
                    phone: "188".into(),
                    address: "New York No. 3 Lake Park".into(),
                    desc: String::new(),
                    children: vec![ExtraRow {
                        key: "121".into(),
                        name: "Jimmy Brown".into(),
                        age: 16,
                        tel: "0571-121".into(),
                        phone: "188".into(),
                        address: "New York No. 4 Lake Park".into(),
                        desc: String::new(),
                        children: Vec::new(),
                    }],
                },
            ],
        },
        ExtraRow {
            key: "2".into(),
            name: "Joe Black".into(),
            age: 32,
            tel: "0571-2".into(),
            phone: "189".into(),
            address: "Sydney No. 1 Lake Park".into(),
            desc: String::new(),
            children: Vec::new(),
        },
    ]
}

#[derive(Clone)]
struct TableExtraLocal {
    tree_check_strictly: bool,
    hide_age: bool,
    hide_addr: bool,
}

impl Default for TableExtraLocal {
    fn default() -> Self {
        Self {
            tree_check_strictly: false,
            hide_age: false,
            hide_addr: false,
        }
    }
}

#[allow(clippy::too_many_lines)]
fn extra_code_boxes(_s: &GalleryState, cx: &UiCtx) -> Vec<CodeBoxSpec> {
    let theme = cx.theme();
    let st: TableExtraLocal = read_doc(cx, "extra_state");
    let rows = sample_extra_rows();
    let tree_rows = sample_tree_rows();

    // 1. expand + expand-all
    let d_expand = Table::new(
        "tbl-doc-expand",
        vec![
            TableColumn::text("name", "Name", ColumnWidth::Flex(1.0), |r: &ExtraRow| r.name.clone()),
            TableColumn::text("age", "Age", ColumnWidth::Fixed(80.0), |r: &ExtraRow| r.age.to_string()),
            TableColumn::text("address", "Address", ColumnWidth::Flex(1.4), |r: &ExtraRow| r.address.clone()),
        ],
        &rows,
        |r| r.key.clone(),
    )
    .expandable(
        TableExpandable::new()
            .show_expand_all(true)
            .row_expandable(|r: &ExtraRow| r.name != "Joe Black")
            .expanded_row_render(|r: &ExtraRow, _, c| {
                text(r.desc.clone())
                    .font(c.theme().font_base())
                    .color(c.theme().color_text_secondary)
                    .wrap()
            }),
    )
    .build(cx);

    // 2. nested-table
    #[derive(Clone)]
    struct SubItem {
        key: &'static str,
        date: &'static str,
        name: &'static str,
        status: &'static str,
    }
    let d_nested = Table::new(
        "tbl-doc-nested",
        vec![
            TableColumn::text("name", "Name", ColumnWidth::Flex(1.0), |r: &ExtraRow| r.name.clone()),
            TableColumn::text("age", "Age", ColumnWidth::Fixed(80.0), |r: &ExtraRow| r.age.to_string()),
        ],
        &rows[..2],
        |r| r.key.clone(),
    )
    .expandable(
        TableExpandable::new()
            .default_expanded_row_keys(vec!["1".into()])
            .expanded_row_render(|r: &ExtraRow, _, sub_cx| {
                let sub_rows = vec![
                    SubItem { key: "s1", date: "2026-12-01", name: "Production Node A", status: "Finished" },
                    SubItem { key: "s2", date: "2026-12-05", name: "Canary Check B", status: "Running" },
                ];
                Table::new(
                    format!("tbl-sub-{}", r.key),
                    vec![
                        TableColumn::text("date", "Date", ColumnWidth::Fixed(120.0), |sr: &SubItem| sr.date.into()),
                        TableColumn::text("name", "Name", ColumnWidth::Flex(1.0), |sr: &SubItem| sr.name.into()),
                        TableColumn::custom("st", "Status", ColumnWidth::Fixed(100.0), |sr: &SubItem, _, c| {
                            Badge::status(BadgeStatus::Success, sr.status).build(c)
                        }),
                    ],
                    &sub_rows,
                    |sr| sr.key.into(),
                )
                .size(ComponentSize::Small)
                .build(sub_cx)
            }),
    )
    .build(cx);

    // 3. tree-data
    let d_tree = col()
        .gap(8.0)
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(
                    Switch::new("tbl-doc-tree-strict", st.tree_check_strictly)
                        .label("checkStrictly")
                        .on_change(|g: &mut GalleryState| {
                            mutate_doc::<TableExtraLocal>(g, "table", "extra_state", |d| {
                                d.tree_check_strictly = !d.tree_check_strictly;
                            });
                        })
                        .build(cx),
                )
                .child(
                    text("checkStrictly")
                        .font(theme.font_sm())
                        .color(theme.color_text_secondary),
                ),
        )
        .child(
            Table::new(
                "tbl-doc-tree",
                vec![
                    TableColumn::text("name", "Name", ColumnWidth::Flex(1.2), |r: &ExtraRow| r.name.clone()),
                    TableColumn::text("age", "Age", ColumnWidth::Fixed(80.0), |r: &ExtraRow| r.age.to_string()),
                    TableColumn::text("address", "Address", ColumnWidth::Flex(1.4), |r: &ExtraRow| r.address.clone()),
                ],
                &tree_rows,
                |r| r.key.clone(),
            )
            .children_column(|r: &ExtraRow| r.children.as_slice())
            .indent_size(16.0)
            .row_selection_config(
                TableRowSelection::new()
                    .check_strictly(st.tree_check_strictly)
                    .default_selected_row_keys(vec!["11".into()]),
            )
            .expandable(TableExpandable::new().default_expanded_row_keys(vec!["1".into()]))
            .build(cx),
        );

    // 4. order-column + hidden-columns
    let d_order_hidden = col()
        .gap(8.0)
        .child(
            row()
                .gap(12.0)
                .center_y()
                .child(
                    Checkbox::new("tbl-hide-age", st.hide_age)
                        .label("Hide Age")
                        .on_change(|g: &mut GalleryState| {
                            mutate_doc::<TableExtraLocal>(g, "table", "extra_state", |d| {
                                d.hide_age = !d.hide_age;
                            });
                        })
                        .build(cx),
                )
                .child(
                    Checkbox::new("tbl-hide-addr", st.hide_addr)
                        .label("Hide Address")
                        .on_change(|g: &mut GalleryState| {
                            mutate_doc::<TableExtraLocal>(g, "table", "extra_state", |d| {
                                d.hide_addr = !d.hide_addr;
                            });
                        })
                        .build(cx),
                ),
        )
        .child(
            Table::new(
                "tbl-doc-order",
                vec![
                    TableColumn::text("name", "Name", ColumnWidth::Flex(1.0), |r: &ExtraRow| r.name.clone()),
                    TableColumn::selection_column(),
                    TableColumn::text("age", "Age", ColumnWidth::Fixed(80.0), |r: &ExtraRow| r.age.to_string())
                        .hidden(st.hide_age),
                    TableColumn::expand_column(),
                    TableColumn::text("address", "Address", ColumnWidth::Flex(1.4), |r: &ExtraRow| r.address.clone())
                        .hidden(st.hide_addr),
                ],
                &rows[..3],
                |r| r.key.clone(),
            )
            .row_selection_config(TableRowSelection::new())
            .expandable(TableExpandable::new().expanded_row_render(|r: &ExtraRow, _, c| {
                text(r.desc.clone()).font(c.theme().font_sm()).color(c.theme().color_text)
            }))
            .build(cx),
        );

    // 5. colspan-rowspan
    let d_spans = Table::new(
        "tbl-doc-spans",
        vec![
            TableColumn::text("key", "Row", ColumnWidth::Fixed(64.0), |r: &ExtraRow| r.key.clone())
                .on_cell(|_, idx| {
                    if idx == 4 { TableCellSpan::hidden() } else { TableCellSpan::default() }
                }),
            TableColumn::text("name", "Name", ColumnWidth::Fixed(130.0), |r: &ExtraRow| r.name.clone())
                .on_cell(|_, idx| {
                    if idx == 4 { TableCellSpan::new(5, 1) } else { TableCellSpan::default() }
                }),
            TableColumn::text("age", "Age", ColumnWidth::Fixed(70.0), |r: &ExtraRow| r.age.to_string())
                .on_cell(|_, idx| {
                    if idx == 4 { TableCellSpan::hidden() } else { TableCellSpan::default() }
                }),
            TableColumn::text("tel", "Home phone", ColumnWidth::Fixed(130.0), |r: &ExtraRow| r.tel.clone())
                .header_col_span(2)
                .on_cell(|_, idx| match idx {
                    2 => TableCellSpan::new(1, 2),
                    3 | 4 => TableCellSpan::hidden(),
                    _ => TableCellSpan::default(),
                }),
            TableColumn::text("phone", "Phone", ColumnWidth::Fixed(120.0), |r: &ExtraRow| r.phone.clone())
                .header_col_span(0)
                .on_cell(|_, idx| {
                    if idx == 4 { TableCellSpan::hidden() } else { TableCellSpan::default() }
                }),
            TableColumn::text("address", "Address", ColumnWidth::Flex(1.0), |r: &ExtraRow| r.address.clone())
                .on_cell(|_, idx| {
                    if idx == 4 { TableCellSpan::hidden() } else { TableCellSpan::default() }
                }),
        ],
        &rows,
        |r| r.key.clone(),
    )
    .bordered(true)
    .build(cx);

    // 6. grouping-columns
    let d_group = Table::new(
        "tbl-doc-group",
        vec![
            TableColumn::text("name", "Name", ColumnWidth::Fixed(120.0), |r: &ExtraRow| r.name.clone()),
            TableColumn::group(
                "other",
                "Other",
                vec![
                    TableColumn::text("age", "Age", ColumnWidth::Fixed(80.0), |r: &ExtraRow| r.age.to_string())
                        .align(Align::Center),
                    TableColumn::group(
                        "addr_grp",
                        "Address",
                        vec![
                            TableColumn::text("street", "Street", ColumnWidth::Fixed(150.0), |r: &ExtraRow| r.address.clone()),
                            TableColumn::text("tel", "Tel", ColumnWidth::Fixed(130.0), |r: &ExtraRow| r.tel.clone()),
                        ],
                    ),
                ],
            ),
        ],
        &rows[..3],
        |r| r.key.clone(),
    )
    .bordered(true)
    .size(ComponentSize::Small)
    .build(cx);

    // 7. ellipsis-custom-tooltip
    let d_ellipsis = Table::new(
        "tbl-doc-ellipsis",
        vec![
            TableColumn::text("name", "Name", ColumnWidth::Fixed(120.0), |r: &ExtraRow| r.name.clone()),
            TableColumn::ellipsis_text("address", "Long Address", ColumnWidth::Flex(1.0), |r: &ExtraRow| r.desc.clone())
                .ellipsis_tooltip(|r: &ExtraRow, _, c| {
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(el().child(AntIcon::new(&icons::INFO_CIRCLE).size(12.0).color(Color::WHITE).build(c)))
                        .child(text(r.desc.clone()).font(c.theme().font_sm()).color(Color::WHITE))
                }),
        ],
        &rows[..3],
        |r| r.key.clone(),
    )
    .build(cx);

    // 8. fixed-header + fixed-columns + fixed-columns-header
    let d_fixed_both = Table::new(
        "tbl-doc-fixed",
        vec![
            TableColumn::text("name", "Full Name", ColumnWidth::Fixed(120.0), |r: &ExtraRow| r.name.clone())
                .fixed(TableFixed::Left),
            TableColumn::text("age", "Age", ColumnWidth::Fixed(80.0), |r: &ExtraRow| r.age.to_string())
                .fixed(TableFixed::Left),
            TableColumn::text("tel", "Telephone", ColumnWidth::Fixed(150.0), |r: &ExtraRow| r.tel.clone()),
            TableColumn::text("phone", "Mobile", ColumnWidth::Fixed(150.0), |r: &ExtraRow| r.phone.clone()),
            TableColumn::text("address", "Address", ColumnWidth::Fixed(240.0), |r: &ExtraRow| r.address.clone()),
            TableColumn::custom("act", "Action", ColumnWidth::Fixed(100.0), |_, _, c| {
                Button::new("action").link_btn().size(ComponentSize::Small).build(c)
            })
            .fixed(TableFixed::Right),
        ],
        &rows,
        |r| r.key.clone(),
    )
    .scroll_x(760.0)
    .scroll_y(180.0)
    .build(cx);

    vec![
        CodeBoxSpec::new("tbl-expand", "可展开 (expand / expand-all)", "支持单行折叠、全局全部展开按钮及不可展开行拦截。", "Table::new(...).expandable(TableExpandable::new().show_expand_all(true)...)", d_expand),
        CodeBoxSpec::new("tbl-nested-table", "嵌套子表格 (nested-table)", "展开详情内嵌独立子表格。", "expanded_row_render(|r, _, c| Table::new(...).build(c))", d_nested),
        CodeBoxSpec::new("tbl-tree-data", "树形数据展示 (tree-data)", "通过 children_column 自动缩进层级节点并支持严格/级联勾选。", "Table::new(...).children_column(|r| r.children.as_slice()).indent_size(16.0)", d_tree),
        CodeBoxSpec::new("tbl-order-hidden", "特殊列排序与隐藏列 (order-column / hidden-columns)", "使用 SELECTION_COLUMN / EXPAND_COLUMN 自定义放置位置，支持动态 hidden 列。", "TableColumn::selection_column() / TableColumn::expand_column()", d_order_hidden),
        CodeBoxSpec::new("tbl-colspan-rowspan", "表格行/列合并 (colspan-rowspan)", "header_col_span 与 on_cell 返回 TableCellSpan 实现任意行列合并。", "TableColumn::text(...).on_cell(|r, i| TableCellSpan::new(c, r))", d_spans),
        CodeBoxSpec::new("tbl-grouping-columns", "表头分组 (grouping-columns)", "TableColumn::group 嵌套构造多级合并表头。", "TableColumn::group(\"other\", \"Other\", vec![...])", d_group),
        CodeBoxSpec::new("tbl-ellipsis", "自定义提示省略号 (ellipsis-custom-tooltip)", "超长文本省略并支持自定义悬浮提示内容。", "TableColumn::ellipsis_text(...).ellipsis_tooltip(...)", d_ellipsis),
        CodeBoxSpec::new("tbl-fixed-columns-header", "固定表头与固定列 (fixed-header / fixed-columns)", "scroll_x + scroll_y 与 TableFixed::Left/Right 协同锁定表头与首尾列。", "Table::new(...).scroll_x(760.0).scroll_y(180.0)", d_fixed_both),
    ]
}

#[derive(Clone, Debug)]
struct AdvRow {
    key: String,
    name: String,
    borrow: u32,
    repayment: u32,
    department: String,
}

fn adv_sample_rows(count: usize) -> Vec<AdvRow> {
    (0..count)
        .map(|i| AdvRow {
            key: format!("row-{i}"),
            name: format!("Member #{}", i + 1),
            borrow: 10 + (i as u32 * 7) % 90,
            repayment: 5 + (i as u32 * 5) % 60,
            department: if i % 2 == 0 {
                "Engineering".into()
            } else {
                "Design Systems".into()
            },
        })
        .collect()
}

#[derive(Clone)]
struct TableMoreLocal {
    drag_rows: Vec<AdvRow>,
    handle_rows: Vec<AdvRow>,
    col_order: Vec<String>,
    auto_dense_count: usize,
    virtual_scroll_seq: (String, u64),
    ajax_loading: bool,
    ajax_page: usize,
}

impl Default for TableMoreLocal {
    fn default() -> Self {
        Self {
            drag_rows: adv_sample_rows(4),
            handle_rows: adv_sample_rows(4),
            col_order: vec!["name".into(), "borrow".into(), "repayment".into(), "dept".into()],
            auto_dense_count: 2,
            virtual_scroll_seq: ("row-0".into(), 0),
            ajax_loading: false,
            ajax_page: 1,
        }
    }
}

#[allow(clippy::too_many_lines)]
fn more_code_boxes(_s: &GalleryState, cx: &UiCtx) -> Vec<CodeBoxSpec> {
    let st: TableMoreLocal = read_doc(cx, "more_state");
    let sticky_rows = adv_sample_rows(12);
    let total_borrow: u32 = sticky_rows.iter().map(|r| r.borrow).sum();
    let total_repay: u32 = sticky_rows.iter().map(|r| r.repayment).sum();

    // 1. sticky + summary
    let d_sticky_summary = Table::new(
        "tbl-doc-sticky",
        vec![
            TableColumn::text("name", "Name", ColumnWidth::Fixed(140.0), |r: &AdvRow| r.name.clone())
                .fixed(TableFixed::Left),
            TableColumn::text("borrow", "Borrow", ColumnWidth::Fixed(110.0), |r: &AdvRow| r.borrow.to_string()),
            TableColumn::text("repay", "Repayment", ColumnWidth::Fixed(120.0), |r: &AdvRow| r.repayment.to_string()),
            TableColumn::text("dept", "Department", ColumnWidth::Flex(1.0), |r: &AdvRow| r.department.clone()),
        ],
        &sticky_rows,
        |r| r.key.clone(),
    )
    .scroll_y(250.0)
    .sticky_config(TableSticky::new().offset_header(0.0).offset_scroll(0.0))
    .summary_rows(vec![TableSummaryRow::new(vec![
        TableSummaryCell::new("Total"),
        TableSummaryCell::new(total_borrow.to_string()).align(Align::Start),
        TableSummaryCell::new(total_repay.to_string()).align(Align::Start),
        TableSummaryCell::new("Settled Summary"),
    ])
    .fixed(TableSummaryFixed::Bottom)])
    .build(cx);

    // 2. drag-sorting (whole row)
    let d_drag_rows = Table::new(
        "tbl-doc-drag-rows",
        vec![
            TableColumn::text("name", "Name", ColumnWidth::Flex(1.0), |r: &AdvRow| r.name.clone()),
            TableColumn::text("borrow", "Borrow", ColumnWidth::Fixed(100.0), |r: &AdvRow| r.borrow.to_string()),
            TableColumn::text("dept", "Department", ColumnWidth::Flex(1.0), |r: &AdvRow| r.department.clone()),
        ],
        &st.drag_rows,
        |r| r.key.clone(),
    )
    .draggable_rows(true)
    .on_row_reorder(|g: &mut GalleryState, order, _| {
        let ord = order.to_vec();
        mutate_doc::<TableMoreLocal>(g, "table", "more_state", |d| {
            d.drag_rows.sort_by_key(|r| ord.iter().position(|k| k == &r.key).unwrap_or(usize::MAX));
        });
    })
    .build(cx);

    // 3. drag-sorting-handler (grip handle column)
    let d_drag_handle = Table::new(
        "tbl-doc-drag-handle",
        vec![
            TableColumn::drag_handle_column("sort", "Drag"),
            TableColumn::text("name", "Name", ColumnWidth::Flex(1.0), |r: &AdvRow| r.name.clone()),
            TableColumn::text("dept", "Department", ColumnWidth::Flex(1.0), |r: &AdvRow| r.department.clone()),
        ],
        &st.handle_rows,
        |r| r.key.clone(),
    )
    .draggable_rows(true)
    .on_row_reorder(|g: &mut GalleryState, order, _| {
        let ord = order.to_vec();
        mutate_doc::<TableMoreLocal>(g, "table", "more_state", |d| {
            d.handle_rows.sort_by_key(|r| ord.iter().position(|k| k == &r.key).unwrap_or(usize::MAX));
        });
    })
    .build(cx);

    // 4. drag-column-sorting
    let mut drag_cols = vec![
        TableColumn::text("name", "Name", ColumnWidth::Flex(1.0), |r: &AdvRow| r.name.clone()),
        TableColumn::text("borrow", "Borrow", ColumnWidth::Fixed(100.0), |r: &AdvRow| r.borrow.to_string()),
        TableColumn::text("repayment", "Repay", ColumnWidth::Fixed(100.0), |r: &AdvRow| r.repayment.to_string()),
        TableColumn::text("dept", "Department", ColumnWidth::Flex(1.2), |r: &AdvRow| r.department.clone()),
    ];
    drag_cols.sort_by_key(|c| {
        st.col_order
            .iter()
            .position(|k| k == &c.key)
            .unwrap_or(usize::MAX)
    });
    let d_drag_cols = Table::new(
        "tbl-doc-drag-cols",
        drag_cols,
        &sticky_rows[..4],
        |r| r.key.clone(),
    )
    .draggable_columns(true)
    .on_col_reorder(|g: &mut GalleryState, order, _| {
        let ord = order.to_vec();
        mutate_doc::<TableMoreLocal>(g, "table", "more_state", |d| {
            d.col_order = ord;
        });
    })
    .build(cx);

    // 5. virtual-list + scroll_to
    let big_rows = adv_sample_rows(300);
    let d_virtual = col()
        .gap(8.0)
        .child(
            row()
                .gap(8.0)
                .child(
                    Button::new("Scroll to #150")
                        .size(ComponentSize::Small)
                        .on_press(|g: &mut GalleryState| {
                            mutate_doc::<TableMoreLocal>(g, "table", "more_state", |d| {
                                let seq = d.virtual_scroll_seq.1 + 1;
                                d.virtual_scroll_seq = ("row-149".into(), seq);
                            });
                        })
                        .build(cx),
                )
                .child(
                    Button::new("Scroll Top")
                        .size(ComponentSize::Small)
                        .on_press(|g: &mut GalleryState| {
                            mutate_doc::<TableMoreLocal>(g, "table", "more_state", |d| {
                                let seq = d.virtual_scroll_seq.1 + 1;
                                d.virtual_scroll_seq = ("row-0".into(), seq);
                            });
                        })
                        .build(cx),
                ),
        )
        .child(
            Table::new(
                "tbl-doc-virtual",
                vec![
                    TableColumn::text("name", "Member (300 rows)", ColumnWidth::Flex(1.0), |r: &AdvRow| r.name.clone()),
                    TableColumn::text("borrow", "Borrow", ColumnWidth::Fixed(100.0), |r: &AdvRow| r.borrow.to_string()),
                    TableColumn::text("dept", "Department", ColumnWidth::Flex(1.2), |r: &AdvRow| r.department.clone()),
                ],
                &big_rows,
                |r| r.key.clone(),
            )
            .virtual_scroll(220.0)
            .virtual_row_height(38.0)
            .scroll_to(st.virtual_scroll_seq.0.clone(), st.virtual_scroll_seq.1)
            .build(cx),
        );

    // 6. auto-height + ajax loading
    let ah_rows = adv_sample_rows(st.auto_dense_count);
    let d_auto_ajax = col()
        .gap(8.0)
        .child(
            row()
                .gap(8.0)
                .child(
                    Button::new("Toggle 2 / 10 Rows (autoHeight)")
                        .size(ComponentSize::Small)
                        .on_press(|g: &mut GalleryState| {
                            mutate_doc::<TableMoreLocal>(g, "table", "more_state", |d| {
                                d.auto_dense_count = if d.auto_dense_count == 2 { 10 } else { 2 };
                            });
                        })
                        .build(cx),
                )
                .child(
                    Button::new(if st.ajax_loading { "Finish Fetch" } else { "Simulate Ajax Fetch" })
                        .size(ComponentSize::Small)
                        .on_press(|g: &mut GalleryState| {
                            mutate_doc::<TableMoreLocal>(g, "table", "more_state", |d| {
                                d.ajax_loading = !d.ajax_loading;
                                if !d.ajax_loading {
                                    d.ajax_page = (d.ajax_page % 3) + 1;
                                }
                            });
                        })
                        .build(cx),
                ),
        )
        .child(
            Table::new(
                "tbl-doc-auto-ajax",
                vec![
                    TableColumn::text("name", "Name", ColumnWidth::Flex(1.0), |r: &AdvRow| r.name.clone()),
                    TableColumn::text("borrow", "Borrow", ColumnWidth::Fixed(100.0), |r: &AdvRow| r.borrow.to_string()),
                    TableColumn::text("dept", "Department", ColumnWidth::Flex(1.0), |r: &AdvRow| r.department.clone()),
                ],
                &ah_rows,
                |r| r.key.clone(),
            )
            .scroll_y(200.0)
            .auto_height(true)
            .loading(st.ajax_loading)
            .pagination(st.ajax_page, 5, 15)
            .on_page_change(|g: &mut GalleryState, p, _| {
                mutate_doc::<TableMoreLocal>(g, "table", "more_state", |d| {
                    d.ajax_page = p;
                });
            })
            .build(cx),
        );

    vec![
        CodeBoxSpec::new("tbl-sticky", "吸顶表头与固定汇总栏 (sticky / summary)", "滚动容器内吸顶表头与底部汇总行对齐显示。", "Table::new(...).sticky_config(...).summary_rows(...)", d_sticky_summary),
        CodeBoxSpec::new("tbl-drag-sorting", "整行拖拽排序 (drag-sorting)", "拖拽任意行重新排序，按 Escape 取消回滚。", "Table::new(...).draggable_rows(true).on_row_reorder(...)", d_drag_rows),
        CodeBoxSpec::new("tbl-drag-sorting-handler", "拖拽手柄排序 (drag-sorting-handler)", "使用 TableColumn::drag_handle_column 指定手柄列拖动重排。", "TableColumn::drag_handle_column(\"sort\", \"Drag\")", d_drag_handle),
        CodeBoxSpec::new("tbl-drag-column-sorting", "列拖拽重排 (drag-column-sorting)", "横向拖拽表头列动态交换列顺序，按 Escape 取消回滚。", "Table::new(...).draggable_columns(true).on_col_reorder(...)", d_drag_cols),
        CodeBoxSpec::new("tbl-virtual-list", "虚拟列表 (virtual-list)", "virtual_rows_erased 驱动大数据集有界节点挂载并支持 scroll_to。", "Table::new(...).virtual_scroll(220.0).scroll_to(...)", d_virtual),
        CodeBoxSpec::new("tbl-auto-height-ajax", "自适应最大高度与异步分页 (auto-height / ajax)", "少量行自适应高度、超限垂直滚动，并支持 loading 遮罩切换。", "Table::new(...).scroll_y(200.0).auto_height(true).loading(...)", d_auto_ajax),
    ]
}
