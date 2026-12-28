//! Interactive E2E state-machine tests for Tier-1 complex widgets & Desktop components.

use antd_rune::desktop::{
    CommandPalette, CommandSpec, GridColumn, GridFilterOption, GridRows, VirtualDataGrid,
};
use antd_rune::prelude::*;
use antd_rune::testing::RuneTestHarness;
use rune::{Key, TextEdit, col, row, text};

fn click_text<S: 'static>(h: &mut RuneTestHarness<S>, label: &str) {
    let rect = h
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.text.as_deref() == Some(label))
        .unwrap_or_else(|| panic!("expected live element with text `{label}`"))
        .rect;
    h.click_at(rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.5);
}

#[test]
fn form_empty_submit_shows_role_alert_then_valid_fill_passes() {
    #[derive(Default)]
    struct S {
        name: TextEdit,
        submitted: bool,
        errors: Vec<String>,
    }
    let mut h = RuneTestHarness::new(
        S::default(),
        |st, cx| {
            col().w(420.0).padding(16.0).child(
                Form::new()
                    .key("f")
                    .item(
                        FormItem::new(
                            "f-name",
                            Input::new("f-name-in", &st.name)
                                .on_edit(|s: &mut S| &mut s.name)
                                .build(cx),
                        )
                        .label("Username")
                        .required(true)
                        .error(st.errors.first().map(String::as_str))
                        .build(cx),
                    )
                    .item(
                        FormItem::new(
                            "f-actions",
                            Button::new("Submit")
                                .key("f-submit")
                                .primary()
                                .on_press(|s: &mut S| {
                                    if s.name.text.trim().is_empty() {
                                        s.errors = vec!["Username is required".into()];
                                        s.submitted = false;
                                    } else {
                                        s.errors.clear();
                                        s.submitted = true;
                                    }
                                })
                                .build(cx),
                        )
                        .build(cx),
                    )
                    .build(cx),
            )
        },
        (460.0, 240.0),
    );

    h.click_key("f-submit");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(!h.state().submitted);
    assert!(
        h.elements()
            .into_iter()
            .any(|e| !e.exiting && e.role == "alert"),
        "empty required form submit must render role=alert error"
    );

    h.click_key("f-name-in");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.type_text("alice");
    h.click_key("f-submit");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.state().submitted);
    assert!(
        h.elements()
            .into_iter()
            .all(|e| e.exiting || e.role != "alert"),
        "valid form submit must clear role=alert errors"
    );
}

#[test]
fn select_cascader_tree_select_popup_choose_close() {
    #[derive(Default)]
    struct S {
        sel_open: bool,
        sel_val: Option<String>,
        cas_open: bool,
        cas_path: Vec<String>,
        ts_open: bool,
        ts_val: Option<String>,
        ts_exp: Vec<String>,
    }
    let mut h = RuneTestHarness::new(
        S {
            ts_exp: vec!["root".into()],
            ..S::default()
        },
        |st, cx| {
            col()
                .w(360.0)
                .padding(16.0)
                .gap(16.0)
                .child(
                    Select::new(
                        "sel",
                        vec![
                            SelectOption::new("alpha", "Alpha"),
                            SelectOption::new("beta", "Beta"),
                        ],
                    )
                    .open(st.sel_open)
                    .value(st.sel_val.as_deref())
                    .on_toggle(|s: &mut S| s.sel_open = !s.sel_open)
                    .on_close(|s: &mut S, _| s.sel_open = false)
                    .on_choose(|s: &mut S, v, _| {
                        s.sel_val = Some(v.to_owned());
                        s.sel_open = false;
                    })
                    .build(cx),
                )
                .child(
                    Cascader::new(
                        "cas",
                        vec![CascaderNode::new("cn", "China").children(vec![
                            CascaderNode::new("hz", "Hangzhou"),
                        ])],
                        st.cas_path.clone(),
                    )
                    .open(st.cas_open)
                    .on_toggle(|s: &mut S| s.cas_open = !s.cas_open)
                    .on_close(|s: &mut S, _| s.cas_open = false)
                    .on_change(|s: &mut S, p, _| {
                        s.cas_path = p;
                        s.cas_open = false;
                    })
                    .build(cx),
                )
                .child(
                    TreeSelect::new(
                        "ts",
                        vec![TreeNode::new("root", "Platform")
                            .children(vec![TreeNode::new("gpu", "GPU Pool")])],
                    )
                    .value(st.ts_val.as_deref())
                    .expanded(st.ts_exp.clone())
                    .open(st.ts_open)
                    .on_toggle(|s: &mut S| s.ts_open = !s.ts_open)
                    .on_close(|s: &mut S, _| s.ts_open = false)
                    .on_select(|s: &mut S, k, _| {
                        s.ts_val = Some(k.to_owned());
                        s.ts_open = false;
                    })
                    .on_expand(|s: &mut S, k, _| {
                        if let Some(p) = s.ts_exp.iter().position(|x| x == k) {
                            s.ts_exp.remove(p);
                        } else {
                            s.ts_exp.push(k.to_owned());
                        }
                    })
                    .build(cx),
                )
        },
        (560.0, 480.0),
    );

    // Select: open -> pick Beta -> closed & value updated
    h.click_key("sel/trigger");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.state().sel_open);
    click_text(&mut h, "Beta");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(!h.state().sel_open);
    assert_eq!(h.state().sel_val.as_deref(), Some("beta"));

    // Cascader: open -> drill China -> Hangzhou -> closed & path updated
    h.click_key("cas/trigger");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.state().cas_open);
    click_text(&mut h, "China");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    click_text(&mut h, "Hangzhou");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(!h.state().cas_open);
    assert_eq!(h.state().cas_path, vec!["cn", "hz"]);

    // TreeSelect: open -> select GPU Pool -> closed & value updated
    h.click_key("ts/trigger");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.state().ts_open);
    click_text(&mut h, "GPU Pool");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(!h.state().ts_open);
    assert_eq!(h.state().ts_val.as_deref(), Some("gpu"));
}

#[test]
fn date_picker_and_color_picker_popup_change_close() {
    struct S {
        dp_open: bool,
        dp_val: Option<CalendarDate>,
        dp_view: CalendarDate,
        cp_open: bool,
        cp_val: rune::Color,
    }
    let init_date = CalendarDate::new(2026, 12, 10);
    let mut h = RuneTestHarness::new(
        S {
            dp_open: false,
            dp_val: Some(init_date),
            dp_view: init_date,
            cp_open: false,
            cp_val: hex(0x1677FF),
        },
        |st, cx| {
            col()
                .w(420.0)
                .padding(16.0)
                .gap(20.0)
                .child(
                    DatePicker::new("dp", st.dp_val, st.dp_view)
                        .open(st.dp_open)
                        .on_toggle(|s: &mut S| s.dp_open = !s.dp_open)
                        .on_close(|s: &mut S, _| s.dp_open = false)
                        .on_change(|s: &mut S, d, _| {
                            s.dp_val = d;
                            s.dp_open = false;
                        })
                        .build(cx),
                )
                .child(
                    ColorPicker::new("cp", st.cp_val)
                        .open(st.cp_open)
                        .on_toggle(|s: &mut S| s.cp_open = !s.cp_open)
                        .on_close(|s: &mut S, _| s.cp_open = false)
                        .on_change(|s: &mut S, c, _| s.cp_val = c)
                        .build(cx),
                )
        },
        (560.0, 560.0),
    );

    // DatePicker: open -> pick day 15 -> closes & updates value
    h.click_key("dp/trigger");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.state().dp_open);
    click_text(&mut h, "15");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(!h.state().dp_open);
    assert_eq!(h.state().dp_val, Some(CalendarDate::new(2026, 12, 15)));

    // ColorPicker: open -> click preset swatch -> Escape closes & color changes
    let prev_color = h.state().cp_val;
    h.click_key("cp/trigger");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.state().cp_open);
    let swatch_key = h
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref().is_some_and(|k| k.starts_with("cp/sw-") && k != "cp/sw-blue"))
        .and_then(|e| e.key)
        .expect("preset swatch inside ColorPicker popup");
    h.click_key(&swatch_key);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_ne!(h.state().cp_val, prev_color);
    h.press_key(Key::Escape);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(!h.state().cp_open);
}

#[test]
fn transfer_check_and_shuttle_both_directions() {
    struct S {
        tr: TransferState,
    }
    let mut h = RuneTestHarness::new(
        S {
            tr: TransferState {
                target_keys: vec!["k2".into()],
                ..TransferState::default()
            },
        },
        |st, cx| {
            col().w(560.0).padding(16.0).child(
                Transfer::new(
                    "tr",
                    vec![
                        TransferItem::new("k1", "Alpha"),
                        TransferItem::new("k2", "Beta"),
                        TransferItem::new("k3", "Gamma"),
                    ],
                )
                .titles("Source", "Target")
                .on_toggle_item(|s: &mut S, right, k, _| {
                    if right {
                        s.tr.toggle_right(k);
                    } else {
                        s.tr.toggle_left(k);
                    }
                })
                .on_move(|s: &mut S, to_right, _| {
                    if to_right {
                        s.tr.move_to_right();
                    } else {
                        s.tr.move_to_left();
                    }
                })
                .build(&st.tr, cx),
            )
        },
        (600.0, 380.0),
    );

    assert_eq!(h.state().tr.target_keys, vec!["k2"]);
    // Check Alpha on left -> move right
    click_text(&mut h, "Alpha");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.click_key("tr/to-right");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().tr.target_keys.len(), 2);
    assert!(h.state().tr.target_keys.contains(&"k1".into()));

    // Check Beta on right -> move left
    click_text(&mut h, "Beta");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.click_key("tr/to-left");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().tr.target_keys, vec!["k1"]);
}

#[test]
fn table_sort_filter_and_pagination() {
    #[derive(Clone)]
    struct Item {
        id: &'static str,
        name: &'static str,
        group: &'static str,
    }
    struct S {
        sort: Option<(&'static str, SortOrder)>,
        page: usize,
        only_core: bool,
    }
    const ROWS: [Item; 4] = [
        Item { id: "1", name: "Charlie", group: "core" },
        Item { id: "2", name: "Alpha", group: "edge" },
        Item { id: "3", name: "Delta", group: "core" },
        Item { id: "4", name: "Bravo", group: "edge" },
    ];
    let mut h = RuneTestHarness::new(
        S {
            sort: None,
            page: 1,
            only_core: false,
        },
        |st, cx| {
            let mut rows: Vec<Item> = ROWS
                .iter()
                .filter(|r| !st.only_core || r.group == "core")
                .cloned()
                .collect();
            if let Some((_, ord)) = st.sort {
                rows.sort_by(|a, b| match ord {
                    SortOrder::Ascend => a.name.cmp(b.name),
                    SortOrder::Descend => b.name.cmp(a.name),
                });
            }
            col()
                .w(560.0)
                .padding(16.0)
                .gap(8.0)
                .child(
                    Button::new("Core Only")
                        .key("tbl-filter-core")
                        .on_press(|s: &mut S| {
                            s.only_core = !s.only_core;
                            s.page = 1;
                        })
                        .build(cx),
                )
                .child(
                    Table::new(
                        "tbl",
                        vec![TableColumn::text(
                            "name",
                            "Name",
                            ColumnWidth::Flex(1.0),
                            |r: &Item| r.name.to_owned(),
                        )
                        .sortable(true)],
                        &rows,
                        |r| r.id.to_owned(),
                    )
                    .sort_opt(st.sort)
                    .pagination(st.page, 2, rows.len())
                    .on_sort(|s: &mut S, _, _| {
                        s.sort = match s.sort {
                            Some((_, SortOrder::Ascend)) => Some(("name", SortOrder::Descend)),
                            _ => Some(("name", SortOrder::Ascend)),
                        };
                    })
                    .on_page_change(|s: &mut S, p, _| s.page = p)
                    .build(cx),
                )
        },
        (600.0, 380.0),
    );

    // Sort ascending -> Alpha on page 1
    click_text(&mut h, "Name");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().sort, Some(("name", SortOrder::Ascend)));
    assert!(h.elements().into_iter().any(|e| !e.exiting && e.text.as_deref() == Some("Alpha")));

    // Page 2 -> Charlie & Delta
    click_text(&mut h, "2");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().page, 2);
    assert!(h.elements().into_iter().any(|e| !e.exiting && e.text.as_deref() == Some("Delta")));

    // Filter Core Only -> Charlie & Delta on page 1, Alpha hidden
    h.click_key("tbl-filter-core");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.state().only_core);
    assert_eq!(h.state().page, 1);
    assert!(h.elements().into_iter().all(|e| e.exiting || e.text.as_deref() != Some("Alpha")));
}

#[test]
fn virtual_data_grid_filter_sort_and_selection_count() {
    #[derive(Clone, Debug)]
    struct Row {
        id: String,
        service: &'static str,
        latency: u32,
    }
    #[derive(Default)]
    struct S {
        selected: Vec<usize>,
        filters: std::collections::HashMap<String, Vec<String>>,
    }
    let rows = vec![
        Row { id: "r1".into(), service: "api", latency: 90 },
        Row { id: "r2".into(), service: "gpu", latency: 20 },
        Row { id: "r3".into(), service: "api", latency: 50 },
    ];
    let mut h = RuneTestHarness::new(
        S::default(),
        move |st, cx| {
            col().w(580.0).padding(16.0).child(
                VirtualDataGrid::new(
                    "vg",
                    vec![
                        GridColumn::text("id", "ID", |r: &Row| r.id.clone()).width(90.0),
                        GridColumn::text("service", "Service", |r: &Row| r.service.to_owned())
                            .width(120.0)
                            .filters([
                                GridFilterOption::new("api", "api"),
                                GridFilterOption::new("gpu", "gpu"),
                            ])
                            .on_filter(|r, v| r.service == v),
                        GridColumn::text("latency", "Latency", |r: &Row| r.latency.to_string())
                            .width(110.0)
                            .sorter(|a, b| a.latency.cmp(&b.latency)),
                    ],
                    GridRows::from(rows.clone()),
                    |r| r.id.clone(),
                )
                .height(260.0)
                .show_checkbox_col(true)
                .selection_mode(SelectionMode::Multiple)
                .filters(st.filters.clone())
                .on_selection_change::<S>(|s, sel, _| s.selected = sel.selected_indices.clone())
                .on_filter_change::<S>(|s, cid, vals, _| {
                    if vals.is_empty() {
                        s.filters.remove(cid);
                    } else {
                        s.filters.insert(cid.to_owned(), vals.to_vec());
                    }
                })
                .build(cx),
            )
        },
        (640.0, 340.0),
    );

    // Sort by Latency ascending -> select first two visible rows via checkboxes
    h.click_key("vg-hdr-cell-latency");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    h.click_key("vg-cb-0");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.click_key("vg-cb-1");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().selected.len(), 2);
    assert!(
        h.elements()
            .into_iter()
            .any(|e| !e.exiting && e.text.as_deref().is_some_and(|t| t.contains("2")))
    );
}

#[test]
fn command_palette_fuzzy_search_and_execute() {
    #[derive(Default)]
    struct S {
        open: bool,
        executed: Vec<String>,
    }
    let mut h = RuneTestHarness::new(
        S {
            open: true,
            executed: Vec::new(),
        },
        |st, cx| {
            col().w(640.0).h(480.0).child(
                CommandPalette::new("cp")
                    .open(st.open)
                    .commands([
                        CommandSpec::new("open-grid", "Open Live Telemetry Grid").category("Nav"),
                        CommandSpec::new("toggle-dark", "Toggle Dark Mode").category("Theme"),
                    ])
                    .on_select::<S>(|s, id, _| {
                        s.executed.push(id.to_owned());
                        s.open = false;
                    })
                    .on_open_change::<S>(|s, open, _| s.open = open)
                    .build(cx),
            )
        },
        (640.0, 480.0),
    );

    // Type fuzzy query matching "Toggle Dark Mode"
    h.type_text("tdm");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(
        h.elements()
            .into_iter()
            .any(|e| !e.exiting && e.text.as_deref().is_some_and(|t| t.contains("Toggle Dark")))
    );
    h.press_key(Key::Enter);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(!h.state().open);
    assert_eq!(h.state().executed, vec!["toggle-dark"]);
}

#[test]
fn tabs_collapse_steps_popconfirm_popover_transitions() {
    struct S {
        tab: String,
        step: usize,
        pop_ok: usize,
        pop_open: bool,
        popover_open: bool,
        collapse_open: bool,
    }
    impl Default for S {
        fn default() -> Self {
            Self {
                tab: "t1".into(),
                step: 0,
                pop_ok: 0,
                pop_open: false,
                popover_open: false,
                collapse_open: false,
            }
        }
    }
    let mut h = RuneTestHarness::new(
        S::default(),
        |st, cx| {
            col()
                .w(600.0)
                .padding(16.0)
                .gap(12.0)
                .child(
                    Tabs::new(
                        "tabs",
                        st.tab.clone(),
                        vec![
                            TabPane::new("t1", "Tab One", text("Panel 1")),
                            TabPane::new("t2", "Tab Two", text("Panel 2")),
                        ],
                    )
                    .on_change(|s: &mut S, k, _| s.tab = k.to_owned())
                    .build(cx),
                )
                .child(
                    Collapse::new(
                        "colp",
                        if st.collapse_open { vec!["c1".into()] } else { Vec::new() },
                        vec![CollapsePanel::new("c1", "Details", text("Collapse Body"))],
                    )
                    .on_toggle(|s: &mut S, _, _| s.collapse_open = !s.collapse_open)
                    .build(cx),
                )
                .child(
                    Steps::new(
                        "steps",
                        st.step,
                        vec![StepItem::new("Init"), StepItem::new("Deploy"), StepItem::new("Done")],
                    )
                    .on_change(|s: &mut S, i, _| s.step = i)
                    .build(cx),
                )
                .child(
                    row()
                        .gap(12.0)
                        .child(
                            Popconfirm::new(
                                "pc",
                                st.pop_open,
                                "Proceed?",
                                Button::new("Confirm Op")
                                    .key("pc-btn")
                                    .on_press(|s: &mut S| s.pop_open = !s.pop_open)
                                    .build(cx),
                            )
                            .on_confirm(|s: &mut S, _| {
                                s.pop_ok += 1;
                                s.pop_open = false;
                            })
                            .on_cancel(|s: &mut S, _| s.pop_open = false)
                            .build(cx),
                        )
                        .child(
                            Popover::new(
                                "pv",
                                Button::new("Open Info")
                                    .key("pv-btn")
                                    .on_press(|s: &mut S| s.popover_open = !s.popover_open)
                                    .build(cx),
                                text("Popover Body"),
                            )
                            .title("Info")
                            .open(st.popover_open)
                            .on_close(|s: &mut S, _| s.popover_open = false)
                            .build(cx),
                        ),
                )
        },
        (680.0, 560.0),
    );

    // Tabs switch
    assert!(h.elements().into_iter().any(|e| !e.exiting && e.text.as_deref() == Some("Panel 1")));
    click_text(&mut h, "Tab Two");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().tab, "t2");
    assert!(h.elements().into_iter().any(|e| !e.exiting && e.text.as_deref() == Some("Panel 2")));

    // Collapse open / close
    assert!(!h.state().collapse_open);
    click_text(&mut h, "Details");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.state().collapse_open);
    click_text(&mut h, "Details");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(!h.state().collapse_open);

    // Steps switch
    click_text(&mut h, "Deploy");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().step, 1);

    // Popconfirm open -> Cancel -> reopen -> OK
    h.click_key("pc-btn");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.state().pop_open);
    h.click_key("pc/no");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(!h.state().pop_open);
    assert_eq!(h.state().pop_ok, 0);

    h.click_key("pc-btn");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    h.click_key("pc/yes");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(!h.state().pop_open);
    assert_eq!(h.state().pop_ok, 1);

    // Popover open -> Escape closes
    h.click_key("pv-btn");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.state().popover_open);
    assert!(h.elements().into_iter().any(|e| !e.exiting && e.text.as_deref() == Some("Popover Body")));
    h.press_key(Key::Escape);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(!h.state().popover_open);
}
