//! Dedicated official Ant Design v6 `Listy` documentation page (`Data Display`).

use antd_rune::prelude::*;
use rune::{El, TextStyle, col, el, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::state::GalleryState;

#[derive(Clone)]
struct ListyDocState {
    infinite_count: usize,
    scroll_align: String,
    scroll_item_key: f64,
    scroll_group_key: String,
    scroll_target: Option<ListyScrollTo>,
    scroll_seq: u64,
    scroll_top: f32,
}

impl Default for ListyDocState {
    fn default() -> Self {
        Self {
            infinite_count: 50,
            scroll_align: "top".to_owned(),
            scroll_item_key: 40.0,
            scroll_group_key: "Group 3".to_owned(),
            scroll_target: None,
            scroll_seq: 0,
            scroll_top: 0.0,
        }
    }
}

fn parse_align(val: &str) -> ListyScrollAlign {
    match val {
        "bottom" => ListyScrollAlign::Bottom,
        "auto" => ListyScrollAlign::Auto,
        _ => ListyScrollAlign::Top,
    }
}

fn demo_basic(cx: &UiCtx) -> El {
    Listy::new(
        "listy-doc-basic",
        20,
        |i| format!("{i}").into(),
        |i, rcx| {
            let th = rcx.theme();
            text(format!("Item {i}")).font(th.font_base()).color(th.color_text).into()
        },
    )
    .height(400.0)
    .build(cx)
}

fn demo_row_hoverable(cx: &UiCtx) -> El {
    let theme = cx.theme();
    let make_side = |key: &'static str, title: &'static str, hoverable: bool| -> El {
        let heading = text(title)
            .font(TextStyle::new(16.0, 600.0).lh(24.0))
            .color(theme.color_text);
        let list = Listy::new(
            key,
            4,
            |i| format!("{i}").into(),
            |i, rcx| {
                let th = rcx.theme();
                text(format!("Item {i}")).font(th.font_base()).color(th.color_text).into()
            },
        )
        .row_hoverable(hoverable)
        .build(cx);
        col().w_full().gap(8.0).child(heading).child(list)
    };
    Row::new()
        .gutter(16.0, 16.0)
        .col(Col::new(12, make_side("listy-doc-hover-on", "Default", true)).xs(24).md(12))
        .col(
            Col::new(12, make_side("listy-doc-hover-off", "rowHoverable=false", false))
                .xs(24)
                .md(12),
        )
        .build(cx)
}

fn demo_virtual(cx: &UiCtx) -> El {
    Listy::new(
        "listy-doc-virtual",
        10_000,
        |i| format!("{i}").into(),
        |i, rcx| {
            let th = rcx.theme();
            text(format!("Item {i}")).font(th.font_base()).color(th.color_text).into()
        },
    )
    .virtual_scroll(true)
    .height(400.0)
    .build(cx)
}

fn demo_horizontal(cx: &UiCtx) -> El {
    el().w_full()
        .max_w(600.0)
        .child(
            Listy::new(
                "listy-doc-horizontal",
                1000,
                |i| format!("{i}").into(),
                |i, rcx| {
                    let th = rcx.theme();
                    let active = i % 2 == 1;
                    let status = if active { "Active" } else { "Inactive" };
                    let tag = Tag::new(status)
                        .color(if active { TagColor::Success } else { TagColor::Default })
                        .build(rcx);
                    row()
                        .gap(16.0)
                        .center_y()
                        .child(
                            el().w(100.0)
                                .shrink_by(0.0)
                                .child(text(format!("User {i}")).font(th.font_base()).color(th.color_text)),
                        )
                        .child(
                            el().w(220.0).shrink_by(0.0).child(
                                text(format!("user.{i}@ant.design"))
                                    .font(th.font_base())
                                    .color(th.color_text),
                            ),
                        )
                        .child(
                            el().w(480.0).shrink_by(0.0).child(
                                text(format!("No. {i} Zhongshan Road, Xihu District, Hangzhou, Zhejiang"))
                                    .font(th.font_base())
                                    .color(th.color_text),
                            ),
                        )
                        .child(tag)
                        .into()
                },
            )
            .virtual_scroll(true)
            .height(400.0)
            .scroll_width(1000.0)
            .sticky(true)
            .group_text(
                |i| (i / 50).to_string(),
                |gk| {
                    let g: usize = gk.parse().unwrap_or(0);
                    format!("User {} - {}", g * 50, g * 50 + 49)
                },
            )
            .build(cx),
        )
}

fn demo_group(cx: &UiCtx) -> El {
    const NAMES: [&str; 20] = [
        "Aaron Baker",
        "Alice Adams",
        "Bella Carter",
        "Brian Diaz",
        "Chloe Evans",
        "Colin Foster",
        "Daisy Garcia",
        "David Hayes",
        "Elena Ingram",
        "Eric Jensen",
        "Fiona Kim",
        "Frank Lopez",
        "Grace Miller",
        "Gavin Nguyen",
        "Hannah Ortiz",
        "Henry Parker",
        "Iris Quincy",
        "Ivan Reed",
        "Jack Smith",
        "Julia Turner",
    ];
    const COLORS: [u32; 5] = [0xF56A00, 0x7265E6, 0xFFBF00, 0x00A2AE, 0x87D068];
    Listy::new(
        "listy-doc-group",
        NAMES.len(),
        |i| format!("{i}").into(),
        |i, rcx| {
            let th = rcx.theme();
            let name = NAMES[i];
            let ch = name.as_bytes().first().copied().unwrap_or(b'A');
            let letter = (ch as char).to_string();
            let bg = hex(COLORS[(ch.saturating_sub(b'A') as usize) % COLORS.len()]);
            row()
                .gap(8.0)
                .center_y()
                .child(Avatar::text(&letter).size(AvatarSize::Small).bg(bg).build(rcx))
                .child(text(name).font(th.font_base()).color(th.color_text))
                .into()
        },
    )
    .height(400.0)
    .sticky(true)
    .group_text(
        |i| NAMES[i].chars().next().unwrap_or('A').to_string(),
        |gk| gk.to_owned(),
    )
    .build(cx)
}

fn demo_rich(cx: &UiCtx) -> El {
    const USERS: [&str; 8] = ["Olivia", "Liam", "Emma", "Noah", "Ava", "Ethan", "Sophia", "Lucas"];
    const MESSAGES: [&str; 6] = [
        "commented on your merge request",
        "invited you to the quarterly planning review. Please confirm your availability before Friday so the agenda can be finalized in time.",
        "mentioned you in the design review thread",
        "assigned you a task that is due next Monday. It covers the remaining accessibility issues found in the latest audit.",
        "starred the report you shared yesterday",
        "requested changes on your pull request. Most of the comments are about naming and the test coverage of the new cache layer.",
    ];
    const COLORS: [u32; 4] = [0xF56A00, 0x7265E6, 0xFFBF00, 0x00A2AE];
    Listy::new(
        "listy-doc-rich",
        12,
        |i| format!("{i}").into(),
        |i, rcx| {
            let th = rcx.theme();
            let u_idx = i % USERS.len();
            let user = USERS[u_idx];
            let msg = MESSAGES[i % MESSAGES.len()];
            let time = format!("{:02}:{:02}", (8 + i) % 24, (i * 17) % 60);
            let bg = hex(COLORS[u_idx % COLORS.len()]);
            let initial: String = user.chars().take(1).collect();
            row()
                .w_full()
                .gap(16.0)
                .items_start()
                .child(el().shrink_by(0.0).child(Avatar::text(initial).bg(bg).build(rcx)))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .child(
                            row()
                                .w_full()
                                .justify_between()
                                .gap(8.0)
                                .center_y()
                                .child(text(user).font(th.font_strong()).color(th.color_text))
                                .child(text(time).font(th.font_base()).color(th.color_text_secondary)),
                        )
                        .child(
                            text(msg)
                                .font(th.font_base())
                                .color(th.color_text_secondary)
                                .wrap(),
                        ),
                )
                .into()
        },
    )
    .height(400.0)
    .build(cx)
}

fn demo_drag_sorting(cx: &UiCtx) -> El {
    Listy::new(
        "listy-doc-drag",
        20,
        |i| format!("{i}").into(),
        |i, rcx| {
            let th = rcx.theme();
            text(format!("Item {i}")).font(th.font_base()).color(th.color_text).into()
        },
    )
    .height(400.0)
    .drag_handle(true)
    .build(cx)
}

fn demo_infinite(cx: &UiCtx, doc_st: &ListyDocState) -> El {
    let theme = cx.theme();
    let count = doc_st.infinite_count.max(50);
    let st_more = cx.store().clone();
    let sc_more = cx.scope().to_owned();
    let list_el = Listy::new(
        "listy-doc-infinite",
        count,
        |i| format!("{i}").into(),
        |i, rcx| {
            let th = rcx.theme();
            text(format!("Item {i}")).font(th.font_base()).color(th.color_text).into()
        },
    )
    .virtual_scroll(true)
    .height(400.0)
    .on_scroll_near_bottom(200.0, move |_: &mut GalleryState| {
        st_more.update::<ListyDocState>(&sc_more, "listy-doc-state", ListyDocState::default, |d| {
            if d.infinite_count < 1000 {
                d.infinite_count += 50;
            }
        });
    })
    .build(cx);
    col()
        .w_full()
        .gap(8.0)
        .child(list_el)
        .child(
            row()
                .w_full()
                .h(24.0)
                .center()
                .child(
                    text(format!("{count} items loaded"))
                        .font(theme.font_base())
                        .color(theme.color_text_secondary),
                ),
        )
}

fn demo_style_class(cx: &UiCtx) -> El {
    const USERS: [(usize, &str, &str); 8] = [
        (0, "Olivia", "Design"),
        (1, "Liam", "Design"),
        (2, "Emma", "Design"),
        (3, "Noah", "Engineering"),
        (4, "Ava", "Engineering"),
        (5, "Ethan", "Engineering"),
        (6, "Sophia", "Marketing"),
        (7, "Lucas", "Marketing"),
    ];
    Listy::new(
        "listy-doc-style-class",
        USERS.len(),
        |i| format!("{}", USERS[i].0).into(),
        |i, rcx| {
            let th = rcx.theme();
            text(USERS[i].1)
                .font(th.font_base().italic())
                .color(th.color_text)
                .into()
        },
    )
    .height(260.0)
    .sticky(true)
    .group(
        |i| USERS[i].2.to_owned(),
        |team, _, rcx| {
            let th = rcx.theme();
            text(team)
                .font(th.font_strong())
                .color(th.primary.base)
                .into()
        },
    )
    .map_part(ListyPart::Root, |el_in, theme| {
        let bdr = if theme.dark { theme.primary.border } else { hex(0x91CAFF) };
        el_in
            .border(1.0, bdr)
            .border_layout()
            .radius(8.0)
            .clip_rounded(8.0)
    })
    .map_part(ListyPart::GroupHeader, |el_in, theme| {
        let bg = if theme.dark { theme.primary.bg } else { hex(0xE6F4FF) };
        el_in.fill(bg)
    })
    .build(cx)
}

fn demo_scroll_to(cx: &UiCtx, doc_st: &ListyDocState) -> El {
    let theme = cx.theme();
    let store = cx.store();
    let scope = cx.scope();

    let (st1, sc1) = (store.clone(), scope.to_owned());
    let align_seg = Segmented::new(
        "listy-doc-align",
        vec![
            SegmentedOption::new("top", "top"),
            SegmentedOption::new("bottom", "bottom"),
            SegmentedOption::new("auto", "auto"),
        ],
        &doc_st.scroll_align,
    )
    .on_change(move |_: &mut GalleryState, val, _| {
        st1.update::<ListyDocState>(&sc1, "listy-doc-state", ListyDocState::default, |d| {
            d.scroll_align = val.to_owned();
        });
    })
    .build(cx);

    let (st2, sc2) = (store.clone(), scope.to_owned());
    let key_input = InputNumber::new("listy-doc-key-num", doc_st.scroll_item_key)
        .label("Target item key")
        .min(0.0)
        .max(59.0)
        .width(70.0)
        .on_change(move |_: &mut GalleryState, val, _| {
            st2.update::<ListyDocState>(&sc2, "listy-doc-state", ListyDocState::default, |d| {
                d.scroll_item_key = val;
            });
        })
        .build(cx);

    let (st3, sc3) = (store.clone(), scope.to_owned());
    let btn_item = Button::new("Scroll to item")
        .key("listy-doc-btn-item")
        .on_press(move |_: &mut GalleryState| {
            st3.update::<ListyDocState>(&sc3, "listy-doc-state", ListyDocState::default, |d| {
                let key = (d.scroll_item_key.round() as i64).clamp(0, 59);
                d.scroll_seq += 1;
                d.scroll_target = Some(ListyScrollTo::key(
                    key.to_string(),
                    parse_align(&d.scroll_align),
                    0.0,
                ));
            });
        })
        .build(cx);

    let (st4, sc4) = (store.clone(), scope.to_owned());
    let group_opts: Vec<SelectOption> = (0..6)
        .map(|g| {
            let lbl = format!("Group {g}");
            SelectOption::new(lbl.clone(), lbl)
        })
        .collect();
    let grp_sel = Select::new("listy-doc-grp-sel", group_opts)
        .value(Some(&doc_st.scroll_group_key))
        .width(110.0)
        .on_choose(move |_: &mut GalleryState, val, _| {
            st4.update::<ListyDocState>(&sc4, "listy-doc-state", ListyDocState::default, |d| {
                d.scroll_group_key = val.to_owned();
            });
        })
        .build(cx);

    let (st5, sc5) = (store.clone(), scope.to_owned());
    let btn_group = Button::new("Scroll to group")
        .key("listy-doc-btn-group")
        .on_press(move |_: &mut GalleryState| {
            st5.update::<ListyDocState>(&sc5, "listy-doc-state", ListyDocState::default, |d| {
                d.scroll_seq += 1;
                d.scroll_target = Some(ListyScrollTo::group_key(
                    d.scroll_group_key.clone(),
                    parse_align(&d.scroll_align),
                    0.0,
                ));
            });
        })
        .build(cx);

    let (st6, sc6) = (store.clone(), scope.to_owned());
    let btn_top = Button::new("Back to top")
        .key("listy-doc-btn-top")
        .on_press(move |_: &mut GalleryState| {
            st6.update::<ListyDocState>(&sc6, "listy-doc-state", ListyDocState::default, |d| {
                d.scroll_seq += 1;
                d.scroll_target = Some(ListyScrollTo::offset(0.0));
            });
        })
        .build(cx);

    let (st_sc, sc_sc) = (store.clone(), scope.to_owned());
    let mut listy = Listy::new(
        "listy-doc-scroll-to",
        60,
        |i| format!("{i}").into(),
        |i, rcx| {
            let th = rcx.theme();
            text(format!("Item {i}")).font(th.font_base()).color(th.color_text).into()
        },
    )
    .height(400.0)
    .sticky(true)
    .group_text(|i| format!("Group {}", i / 10), |gk| gk.to_owned())
    .on_scroll(move |pos| {
        let rounded = pos.offset[1].round();
        st_sc.update::<ListyDocState>(&sc_sc, "listy-doc-state", ListyDocState::default, |d| {
            d.scroll_top = rounded;
        });
    });
    if let Some(ref target) = doc_st.scroll_target
        && doc_st.scroll_seq > 0
    {
        listy = listy.scroll_to(target.clone(), doc_st.scroll_seq);
    }

    col()
        .w_full()
        .gap(16.0)
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(8.0)
                .center_y()
                .child(align_seg)
                .child(row().center_y().gap(4.0).child(key_input).child(btn_item))
                .child(row().center_y().gap(4.0).child(grp_sel).child(btn_group))
                .child(btn_top),
        )
        .child(listy.build(cx))
        .child(
            text(format!("scrollTop: {}px", doc_st.scroll_top.round() as i32))
                .font(theme.font_base())
                .color(theme.color_text_secondary),
        )
}

pub fn doc_listy(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let doc_st = cx
        .store()
        .get::<ListyDocState>(cx.scope(), "listy-doc-state")
        .unwrap_or_default();
    render_doc_page(
        meta,
        s,
        cx,
        false,
        vec![
            CodeBoxSpec::new(
                "listy-basic",
                "基础用法 (Basic)",
                "基础列表展示（默认不开启虚拟滚动），设置 height 后支持容器滚动。",
                "Listy::new(\"basic\", 20, |i| format!(\"{i}\").into(), |i, cx| text(format!(\"Item {i}\")).into()).height(400.0).build(cx)",
                demo_basic(cx),
            ),
            CodeBoxSpec::new(
                "listy-row-hoverable",
                "关闭行悬浮效果 (Row Hoverable)",
                "通过 row_hoverable(false) 控制列表行 hover 背景交互，与默认行为对照展示。",
                "Listy::new(\"list\", 4, row_key, item_render).row_hoverable(false).build(cx)",
                demo_row_hoverable(cx),
            )
            .ribbon("6.7.0"),
            CodeBoxSpec::new(
                "listy-virtual",
                "虚拟滚动 (Virtual)",
                "面对 10,000 条大数据开启 virtual_scroll(true) 与 height，仅挂载可视区域行节点。",
                "Listy::new(\"virt\", 10_000, row_key, item_render).virtual_scroll(true).height(400.0).build(cx)",
                demo_virtual(cx),
            ),
            CodeBoxSpec::new(
                "listy-horizontal",
                "横向滚动 (Horizontal)",
                "通过 scroll_width(1000.0) 启用横纵双向滚动，并配合分组标题吸顶。",
                "Listy::new(\"horiz\", 1000, row_key, item_render).virtual_scroll(true).height(400.0).scroll_width(1000.0).sticky(true).build(cx)",
                demo_horizontal(cx),
            )
            .ribbon("6.7.0"),
            CodeBoxSpec::new(
                "listy-group",
                "分组与吸顶 (Group & Sticky)",
                "按组键自动归组（支持非相邻合并）并在滚动时吸顶当前分组标题。",
                "Listy::new(\"grp\", items.len(), row_key, item_render).height(400.0).sticky(true).group_text(key_fn, title_fn).build(cx)",
                demo_group(cx),
            ),
            CodeBoxSpec::new(
                "listy-rich",
                "复杂内容 (Rich Content)",
                "非虚拟变高行支持 Avatar、标题时间行与自动换行消息文本。",
                "Listy::new(\"rich\", 12, row_key, rich_item_render).height(400.0).build(cx)",
                demo_rich(cx),
            ),
            CodeBoxSpec::new(
                "listy-drag-sorting",
                "拖拽排序 (Drag Sorting)",
                "内置 HolderOutlined 手柄拖拽排序，支持 Drop 指示线与 Escape 回滚。",
                "Listy::new(\"drag\", 20, row_key, item_render).height(400.0).drag_handle(true).build(cx)",
                demo_drag_sorting(cx),
            ),
            CodeBoxSpec::new(
                "listy-infinite",
                "无限加载 (Infinite Scroll)",
                "监听 on_scroll_near_bottom 在接近底部时自动追加下一批数据。",
                "Listy::new(\"inf\", count, row_key, item_render).virtual_scroll(true).height(400.0).on_scroll_near_bottom(200.0, load_more).build(cx)",
                demo_infinite(cx, &doc_st),
            ),
            CodeBoxSpec::new(
                "listy-style-class",
                "自定义语义结构 (Semantic Styles)",
                "使用 PartModifiers<ListyPart>（Root / GroupHeader / Item）定制视觉样式与颜色继承。",
                "Listy::new(...).map_part(ListyPart::Root, ...).map_part(ListyPart::GroupHeader, ...).build(cx)",
                demo_style_class(cx),
            ),
            CodeBoxSpec::new(
                "listy-scroll-to",
                "滚动控制 (Scroll To)",
                "通过 scroll_to / scroll_to_*_tx 滚动到像素偏移、指定行（top/bottom/auto）或分组标题。",
                "Listy::new(...).scroll_to(ListyScrollTo::key(\"40\", ListyScrollAlign::Top, 0.0), seq).build(cx)",
                demo_scroll_to(cx, &doc_st),
            ),
        ],
        vec![
            ApiRow::new("count / from_items", "列表条目数量或数据源切片与 rowKey / itemRender 回调", "usize / Rc<[T]>", "-"),
            ApiRow::new("height", "滚动容器高度；未设置时按内容自适应高度", "Option<f32>", "None"),
            ApiRow::new("virtual_scroll", "是否开启虚拟滚动（需配合 height 使用）", "bool", "false"),
            ApiRow::new("item_height", "虚拟滚动预估单行高度（默认由主题 Token 推导）", "Option<f32>", "47.0"),
            ApiRow::new("scroll_width", "横向滚动内容最小宽度，支持横纵双向滚动", "Option<f32>", "None"),
            ApiRow::new("row_hoverable", "列表行是否开启 hover 高亮背景", "bool", "true"),
            ApiRow::new(
            "show_scroll_bar",
            "自定义叠加滚动条显示策略（Optional 悬停/滚动显隐，Always 常驻，Never 隐藏；支持 bool）",
            "ScrollBarVisibility | bool",
            "ScrollBarVisibility::Optional",
        ),
            ApiRow::new("split", "是否显示 1px 底部分隔线", "bool", "true"),
            ApiRow::new("bordered", "是否展示外层容器边框", "bool", "false"),
            ApiRow::new("sticky", "分组标题是否在滚动视口顶部吸顶", "bool", "false"),
            ApiRow::new("group / group_text", "分组配置（key 计算分组键与标题渲染）", "Option<ListyGroupSpec>", "None"),
            ApiRow::new("draggable / drag_handle", "开启整行拖拽或 HolderOutlined 手柄拖拽排序", "bool", "false"),
            ApiRow::new("on_reorder", "拖拽重排提交回调 (state, from, to, tx)", "Option<ListyReorderHandler>", "None"),
            ApiRow::new("scroll_to", "命令式/声明式滚动目标（Offset / Position / Key / GroupKey）", "Option<(ListyScrollTo, u64)>", "None"),
            ApiRow::new("on_scroll / on_scroll_near_bottom", "原生滚动位置回调与触底阈值加载回调", "ScrollPos / (f32, Fn)", "None"),
            ApiRow::new("parts / map_part / map_root", "语义结构样式覆写（Root / Item / GroupHeader / Header / Body / Footer）", "PartModifiers<ListyPart>", "Default"),
        ],
        vec![
            TokenRow::new("listy_item_padding_block", "列表项上下内边距（itemPaddingBlock）", "f32", "12 (paddingSM)"),
            TokenRow::new("listy_item_padding_inline", "列表项左右内边距（itemPaddingInline）", "f32", "16 (padding)"),
            TokenRow::new("colorFillAlter", "分组标题吸顶背景色", "Color", "colorFillAlter over bgContainer"),
            TokenRow::new("colorTextTertiary", "分组标题默认文字颜色", "Color", "rgba(0,0,0,0.45)"),
            TokenRow::new("colorFillTertiary", "列表行悬浮高亮背景色（controlItemBgHover）", "Color", "rgba(0,0,0,0.04)"),
            TokenRow::new("colorSplit", "列表项底部分隔线颜色", "Color", "rgba(5,5,5,0.06)"),
        ],
    )
}
