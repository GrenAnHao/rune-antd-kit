//! Documentation pages for `ai-code-snippet`, `ai-workbench-primitives`, and `ai-nav-panel`.

use antd_rune::desktop::{
    ActionIcon, ActionIconSize, ActionIconVariant, BlockVariant, CodeBlock, DraggablePanel,
    DraggablePanelPlacement, EditableText, EditableTextTrigger, ModelBadge, SearchBar, SideNav,
    SideNavItem, Snippet, TokenTag, TokenTagMode, TokenTagStyle,
};
use antd_rune::icons::{self, AntIcon};
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use rune::{El, col, el, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::state::GalleryState;

const SAMPLE_RS: &str = r#"use antd_rune::desktop::{CodeBlock, BlockVariant};

pub fn render_code(cx: &UiCtx) -> El {
    CodeBlock::new("snippet", "fn main() { println!(\"hello\"); }")
        .language("rust")
        .title("src/main.rs")
        .variant(BlockVariant::Outlined)
        .line_numbers(true)
        .build(cx)
}
"#;

pub fn render_code_snippet(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let variant = s.ai.code_variant;

    let demos = vec![
        CodeBoxSpec::new(
            "ai-code-demo",
            if is_zh { "代码块与变体切换" } else { "CodeBlock & Variants" },
            if is_zh {
                "复用通用 BlockChrome：支持语言徽章、行号开关、自动换行开关、折叠展开与零定时器悬停复位复制。"
            } else {
                "Built directly on universal BlockChrome: language badge, line numbers toggle, line wrap toggle, collapse, and zero-timer pointer-leave copy reset."
            },
            r#"CodeBlock::new("demo", code)
    .language("rust")
    .title("src/main.rs")
    .variant(BlockVariant::Outlined)
    .line_numbers(true)
    .build(cx);"#,
            col()
                .w_full()
                .gap(12.0)
                .child(
                    Segmented::new(
                        "ai-code-var-seg",
                        vec![
                            SegmentedOption::new("filled", "Filled"),
                            SegmentedOption::new("outlined", "Outlined"),
                            SegmentedOption::new("borderless", "Borderless"),
                        ],
                        match variant {
                            BlockVariant::Filled => "filled",
                            BlockVariant::Outlined => "outlined",
                            BlockVariant::Borderless => "borderless",
                        },
                    )
                    .on_change(|st: &mut GalleryState, val, _| {
                        st.ai.code_variant = match val {
                            "outlined" => BlockVariant::Outlined,
                            "borderless" => BlockVariant::Borderless,
                            _ => BlockVariant::Filled,
                        };
                    })
                    .build(cx),
                )
                .child(
                    CodeBlock::new("ai-code-block-demo", SAMPLE_RS)
                        .language("rust")
                        .title("src/render_code.rs")
                        .variant(variant)
                        .line_numbers(true)
                        .build(cx),
                ),
        )
        .full_width(true),
        CodeBoxSpec::new(
            "ai-snippet-demo",
            if is_zh { "单行命令片段 Snippet" } else { "Single-Line Command Snippet" },
            if is_zh {
                "点击复制按钮自动复制不含前缀的纯命令内容，指针移出后自动复位（零定时器）。"
            } else {
                "Copies raw command text (excluding prompt prefix) and resets the checkmark on pointer leave with zero timers."
            },
            r#"Snippet::new("add", "cargo add antd-rune --features ai")
    .prefix("$")
    .variant(BlockVariant::Filled)
    .build(cx);"#,
            col()
                .w_full()
                .gap(10.0)
                .child(
                    Snippet::new("ai-snip-1", "cargo add antd-rune --features ai")
                        .prefix("$")
                        .variant(BlockVariant::Filled)
                        .build(cx),
                )
                .child(
                    Snippet::new("ai-snip-2", "cargo check --workspace --all-targets")
                        .prefix(">")
                        .variant(BlockVariant::Outlined)
                        .build(cx),
                ),
        )
        .full_width(true),
    ];

    let api = vec![
        ApiRow::new("CodeBlock::language", "Language lexer tag (190 languages)", "text", "String"),
        ApiRow::new("CodeBlock::line_numbers", "Initial line-number gutter visibility", "true", "bool"),
        ApiRow::new("Snippet::prefix", "Leading prompt symbol excluded from copy", "$", "Option<String>"),
        ApiRow::new("variant", "Filled / Outlined / Borderless (shared BlockVariant)", "Filled", "BlockVariant"),
    ];
    let tokens = vec![
        TokenRow::new("colorFillQuaternary / colorBorderSecondary", "Opaque pre-composited BlockChrome surface", "Color", "theme"),
    ];
    render_doc_page(meta, s, cx, false, demos, api, tokens)
}

pub fn render_primitives(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let theme = cx.theme();
    let ai = &s.ai;
    let pct_samples: [(u64, u64); 3] = [(36_000, 128_000), (96_000, 128_000), (122_000, 128_000)];
    let (used, max) = pct_samples[ai.token_pct_idx % pct_samples.len()];

    let demos = vec![
        CodeBoxSpec::new(
            "ai-prim-action-icon",
            "ActionIcon",
            if is_zh {
                "紧凑方形图标按钮，支持 Small/Middle/Large、Text/Filled/Outlined/Borderless 四种变体、激活态、加载态与 Tooltip。"
            } else {
                "Compact square icon button with Small/Middle/Large sizes, four variants, active/loading states, and floating tooltips."
            },
            r#"ActionIcon::new("pin", &icons::PUSHPIN)
    .variant(ActionIconVariant::Outlined)
    .active(pinned)
    .tooltip("Pin")
    .build(cx);"#,
            row()
                .w_full()
                .flex_wrap()
                .gap(10.0)
                .center_y()
                .child(
                    ActionIcon::new("ai-ai-bdr", &icons::PUSHPIN)
                        .variant(ActionIconVariant::Borderless)
                        .size(ActionIconSize::Small)
                        .active(ai.action_demo_pinned)
                        .tooltip(if is_zh { "置顶" } else { "Pin" })
                        .on_press::<GalleryState>(|st, _| st.ai.action_demo_pinned = !st.ai.action_demo_pinned)
                        .build(cx),
                )
                .child(
                    ActionIcon::new("ai-ai-fill", &icons::STAR)
                        .variant(ActionIconVariant::Filled)
                        .size(ActionIconSize::Middle)
                        .active(ai.action_demo_starred)
                        .tooltip(if is_zh { "收藏" } else { "Star" })
                        .on_press::<GalleryState>(|st, _| st.ai.action_demo_starred = !st.ai.action_demo_starred)
                        .build(cx),
                )
                .child(
                    ActionIcon::new("ai-ai-out", &icons::SYNC)
                        .variant(ActionIconVariant::Outlined)
                        .size(ActionIconSize::Large)
                        .loading(ai.action_demo_loading)
                        .tooltip(if is_zh { "切换加载态" } else { "Toggle loading" })
                        .on_press::<GalleryState>(|st, _| st.ai.action_demo_loading = !st.ai.action_demo_loading)
                        .build(cx),
                )
                .child(
                    ActionIcon::new("ai-ai-danger", &icons::DELETE)
                        .variant(ActionIconVariant::Text)
                        .danger(true)
                        .tooltip(if is_zh { "删除" } else { "Delete" })
                        .build(cx),
                ),
        ),
        CodeBoxSpec::new(
            "ai-prim-editable-search",
            "EditableText & SearchBar",
            if is_zh {
                "单击/双击就地重命名（Enter 提交、Escape 取消）与带 Ctrl+K 快捷键徽章及筛选槽位的 SearchBar。"
            } else {
                "Click/double-click inline editing (Enter commit, Escape cancel) and SearchBar with Ctrl+K badge + filter slot."
            },
            r#"EditableText::controlled("t", title).on_commit::<S>(...).build(cx);
SearchBar::controlled("s", &edit).shortcut_hint("Ctrl+K").build(cx);"#,
            col()
                .w_full()
                .gap(12.0)
                .child(
                    EditableText::controlled(
                        "ai-et-click",
                        ai.editable_title.clone().unwrap_or_else(|| {
                            if is_zh {
                                "GPU 渲染架构评审".into()
                            } else {
                                "GPU Render Architecture".into()
                            }
                        }),
                    )
                    .trigger(EditableTextTrigger::Click)
                    .on_commit::<GalleryState>(|st, next, _| {
                        st.ai.editable_title = Some(next.to_owned());
                    })
                    .build(cx),
                )
                .child(
                    EditableText::controlled(
                        "ai-et-dbl",
                        ai.editable_dbl_title.clone().unwrap_or_else(|| {
                            if is_zh {
                                "双击重命名此会话".into()
                            } else {
                                "Double-click to rename".into()
                            }
                        }),
                    )
                    .trigger(EditableTextTrigger::DoubleClick)
                    .on_commit::<GalleryState>(|st, next, _| {
                        st.ai.editable_dbl_title = Some(next.to_owned());
                    })
                    .build(cx),
                )
                .child(
                    SearchBar::controlled("ai-sb-demo", &ai.search_demo)
                        .shortcut_hint("Ctrl+K")
                        .filter_slot(
                            ActionIcon::new("ai-sb-filter", &icons::FILTER)
                                .size(ActionIconSize::Small)
                                .tooltip(if is_zh { "筛选条件" } else { "Filters" })
                                .build(cx),
                        )
                        .on_edit::<GalleryState>(|st| &mut st.ai.search_demo)
                        .on_submit::<GalleryState>(|st, q, _| st.ai.search_submitted = Some(q.to_owned()))
                        .on_clear::<GalleryState>(|st, _| st.ai.search_demo = rune::TextEdit::default())
                        .build(cx),
                )
                .child(
                    text(match &ai.search_submitted {
                        Some(q) => {
                            if is_zh {
                                format!("已提交：{q}")
                            } else {
                                format!("Submitted: {q}")
                            }
                        }
                        None => {
                            if is_zh {
                                "在搜索框中输入内容并按 Enter".into()
                            } else {
                                "Type a query and press Enter".into()
                            }
                        }
                    })
                    .font(theme.font_sm())
                    .color(theme.color_text_tertiary),
                ),
        ),
        CodeBoxSpec::new(
            "ai-prim-model-token",
            "ModelBadge & TokenTag",
            if is_zh {
                "自动从 brand_icons 解析 AI 厂商矢量徽标，并用正常 / 告警 (>=70%) / 危险 (>=90%) 阈值色展示 Token 上下文占用。"
            } else {
                "Resolves AI vendor logos automatically from brand_icons and displays context usage with Normal / Warning (>=70%) / Danger (>=90%) colors."
            },
            r#"ModelBadge::new("mb", "nova-3.5-pro").show_provider(true).build(cx);
TokenTag::new("tt", 96_000, 128_000).style(TokenTagStyle::Bar).build(cx);"#,
            col()
                .w_full()
                .gap(12.0)
                .child(
                    row()
                        .w_full()
                        .flex_wrap()
                        .gap(8.0)
                        .child(ModelBadge::new("ai-mb-1", "atlas-4o").show_provider(true).build(cx))
                        .child(ModelBadge::new("ai-mb-2", "nova-3.5-pro").build(cx))
                        .child(ModelBadge::new("ai-mb-3", "horizon-2.5-pro").build(cx))
                        .child(ModelBadge::new("ai-mb-4", "prism-r1").build(cx))
                        .child(ModelBadge::new("ai-mb-5", "orbit-72b").build(cx)),
                )
                .child(
                    row()
                        .w_full()
                        .flex_wrap()
                        .gap(8.0)
                        .center_y()
                        .child(
                            Button::new(if is_zh { "切换占用比例" } else { "Cycle usage" })
                                .key("ai-tt-cycle")
                                .size(ComponentSize::Small)
                                .on_press(|st: &mut GalleryState| {
                                    st.ai.token_pct_idx = (st.ai.token_pct_idx + 1) % 3;
                                })
                                .build(cx),
                        )
                        .child(TokenTag::new("ai-tt-bar", used, max).style(TokenTagStyle::Bar).mode(ai.token_mode).build(cx))
                        .child(TokenTag::new("ai-tt-ring", used, max).style(TokenTagStyle::Ring).mode(TokenTagMode::Remained).build(cx))
                        .child(TokenTag::new("ai-tt-compact", used, max).style(TokenTagStyle::Compact).build(cx)),
                ),
        )
        .full_width(true),
    ];

    let api = vec![
        ApiRow::new("ActionIcon::variant", "Borderless / Text / Filled / Outlined", "Borderless", "ActionIconVariant"),
        ApiRow::new("EditableText::trigger", "Click / DoubleClick / IconOnly", "Click", "EditableTextTrigger"),
        ApiRow::new("SearchBar::shortcut_hint", "Keycap hint badge hidden while focused", "None", "Option<String>"),
        ApiRow::new("ModelBadge::model", "Lookup key mapped via brand_icons::find_model_icon", "—", "String"),
        ApiRow::new("TokenTag::thresholds", "Warning / Danger ratio thresholds", "0.70 / 0.90", "(f32, f32)"),
    ];
    let tokens = vec![
        TokenRow::new("warning.text / error.text", "Accessible threshold labels", "Color", "theme"),
    ];
    render_doc_page(meta, s, cx, false, demos, api, tokens)
}

pub fn render_nav_panel(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let theme = cx.theme();
    let ai = &s.ai;

    let stage = col()
        .w_full()
        .h(380.0)
        .radius(theme.border_radius_lg)
        .fill(theme.color_bg_container)
        .border(1.0, theme.color_border_secondary)
        .clip_rounded(theme.border_radius_lg)
        .child(
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .child(
                    SideNav::new("ai-np-rail")
                        .brand(
                            el().size(30.0, 30.0)
                                .radius(8.0)
                                .fill(theme.primary.bg)
                                .center()
                                .child(AntIcon::new(&icons::ANT_DESIGN).size(16.0).color(theme.primary.text).build(cx)),
                        )
                        .selected(ai.nav_demo_selected.clone())
                        .items([
                            SideNavItem::new("chat", if is_zh { "对话" } else { "Chat" }, &icons::MESSAGE),
                            SideNavItem::new("prompts", if is_zh { "提示词" } else { "Prompts" }, &icons::COMPASS).badge_dot(true),
                            SideNavItem::new("docs", if is_zh { "知识库" } else { "Docs" }, &icons::BOOK).badge_count(5),
                        ])
                        .bottom_items([
                            SideNavItem::new("settings", if is_zh { "设置" } else { "Settings" }, &icons::SETTING),
                        ])
                        .on_select::<GalleryState>(|st, id, _| st.ai.nav_demo_selected = id.to_owned())
                        .build(cx),
                )
                .child(
                    DraggablePanel::new(
                        "ai-np-left",
                        col().padding(12.0).gap(6.0)
                            .child(text(if is_zh { "左侧栏内容" } else { "Left sidebar" }).font(theme.font_strong()).color(theme.color_text))
                            .child(text(if is_zh { "拖动右缘调整宽度，按 Escape 回滚。" } else { "Drag right edge; Escape cancels." }).font(theme.font_sm()).color(theme.color_text_secondary).wrap()),
                    )
                    .placement(DraggablePanelPlacement::Left)
                    .size(ai.panel_demo_left_w)
                    .min_size(140.0)
                    .max_size(280.0)
                    .title(if is_zh { "导航" } else { "Nav" })
                    .on_size_change::<GalleryState>(|st, w, _| st.ai.panel_demo_left_w = w)
                    .build(cx),
                )
                .child(
                    col()
                        .grow(1.0)
                        .h_full()
                        .min_w(0.0)
                        .center()
                        .gap(6.0)
                        .child(text(format!("{} · {}", if is_zh { "当前视图" } else { "Active" }, ai.nav_demo_selected)).font(theme.font_strong()).color(theme.color_text))
                        .child(
                            text(format!(
                                "L={:.0}px · R={:.0}px · B={:.0}px",
                                ai.panel_demo_left_w, ai.panel_demo_right_w, ai.panel_demo_bottom_h
                            ))
                            .font(theme.font_tabular(12.0).lh(16.0))
                            .color(theme.color_text_secondary),
                        ),
                )
                .child(
                    DraggablePanel::new(
                        "ai-np-right",
                        col().padding(12.0).gap(6.0)
                            .child(text(if is_zh { "右侧检视器" } else { "Right inspector" }).font(theme.font_strong()).color(theme.color_text))
                            .child(text(if is_zh { "向左拖动变宽，点击折叠按钮收起。" } else { "Drag left to widen or toggle collapse." }).font(theme.font_sm()).color(theme.color_text_secondary).wrap()),
                    )
                    .placement(DraggablePanelPlacement::Right)
                    .size(ai.panel_demo_right_w)
                    .min_size(150.0)
                    .max_size(320.0)
                    .expanded(ai.panel_demo_right_open)
                    .title(if is_zh { "属性" } else { "Inspector" })
                    .on_size_change::<GalleryState>(|st, w, _| st.ai.panel_demo_right_w = w)
                    .on_expand_change::<GalleryState>(|st, e, _| st.ai.panel_demo_right_open = e)
                    .build(cx),
                ),
        )
        .child(
            DraggablePanel::new(
                "ai-np-bottom",
                col().padding(10.0).child(
                    text(if is_zh { "底部控制台面板（拖动上缘调整高度）" } else { "Bottom console panel (drag top edge)" })
                        .font(theme.font_sm())
                        .color(theme.color_text_secondary),
                ),
            )
            .placement(DraggablePanelPlacement::Bottom)
            .size(ai.panel_demo_bottom_h)
            .min_size(64.0)
            .max_size(180.0)
            .on_size_change::<GalleryState>(|st, h, _| st.ai.panel_demo_bottom_h = h)
            .build(cx),
        );

    let demos = vec![
        CodeBoxSpec::new(
            "ai-nav-panel-demo",
            if is_zh { "SideNav + 左/右/底可拖拽面板" } else { "SideNav + Left/Right/Bottom DraggablePanels" },
            if is_zh {
                "完整展示紧凑图标轨导航（含滑块指示条与角标）以及零漂移 DragSession 三向面板缩放与折叠。"
            } else {
                "Compact icon rail with sliding indicator and badges paired with zero-drift DragSession Left/Right/Bottom resizable panels."
            },
            r#"DraggablePanel::new("right", body)
    .placement(DraggablePanelPlacement::Right)
    .min_size(150.0)
    .max_size(320.0)
    .build(cx);"#,
            stage,
        )
        .full_width(true)
        .compact(true),
    ];

    let api = vec![
        ApiRow::new("SideNav::width", "Compact vertical icon rail width", "56.0", "f32"),
        ApiRow::new("SideNav::avoid_titlebar", "Pads top for frameless window chrome inset", "false", "bool"),
        ApiRow::new("DraggablePanel::placement", "Left / Right / Bottom", "Right", "DraggablePanelPlacement"),
        ApiRow::new("DraggablePanel::expandable", "Shows collapse/expand toggle even when collapsed", "true", "bool"),
    ];
    let tokens = vec![
        TokenRow::new("primary.base", "Active sliding rail indicator bar", "Color", "theme"),
    ];
    render_doc_page(meta, s, cx, false, demos, api, tokens)
}
