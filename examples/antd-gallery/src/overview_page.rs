//! Component overview (`overview`) & changelog (`changelog`).

use antd_rune::icons;
use antd_rune::prelude::*;
use rune::{Cursor, El, TextStyle, col, el, row, text};

use crate::ai_docs::AI_SUITES;
use crate::catalog::{ALL_COMPONENTS, CATEGORY_GROUPS, ComponentMeta};
use crate::charts_docs::CHART_SUITES;
use crate::desktop_docs::DESKTOP_SUITES;
use crate::devtools_docs::DEVTOOLS_SUITES;
use crate::industrial_docs::INDUSTRIAL_SUITES;
use crate::node_graph_docs::NODE_GRAPH_SUITES;
use crate::signal_docs::SIGNAL_SUITES;
use crate::miniatures::render_miniature;
use crate::official_covers::official_cover;
use crate::state::{GalleryChromeTokens, GalleryShellLocale, GalleryState};

pub fn render_overview(s: &GalleryState, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let shell_loc = cx.locale_ext::<GalleryShellLocale>();
    let chrome_tok = cx.theme_ext::<GalleryChromeTokens>();
    let active_query = if !s.overview_search.text.trim().is_empty() {
        s.overview_search.text.trim().to_owned()
    } else {
        s.search.text.trim().to_owned()
    };

    let sel_tint = theme.primary.base.alpha(0.22);

    let std_count = ALL_COMPONENTS.len();
    let desk_count = DESKTOP_SUITES.len();
    let sig_count = SIGNAL_SUITES.len();
    let ai_count = AI_SUITES.len();
    let ind_count = INDUSTRIAL_SUITES.len();
    let chart_count = CHART_SUITES.len();
    let dev_count = DEVTOOLS_SUITES.len();
    let ng_count = NODE_GRAPH_SUITES.len();
    let total_count = std_count + desk_count + sig_count + ai_count + ind_count + chart_count + dev_count + ng_count;
    let is_zh = antd_rune::locale::is_zh_cn_tag(cx.locale().lang_tag());
    let intro_text = if is_zh {
        format!(
            "antd-rune 为应用提供了丰富的基础 UI 组件，我们还将持续探索企业级应用的最佳 UI 实践。除了 {std_count} 个官方组件，我们也提供了 扩展组件、信号绘图、AI 工作台、工控仪表、数据图表、开发者工作台与节点画布（{desk_count} 扩展 / {sig_count} 信号 / {ai_count} AI / {ind_count} 工控 / {chart_count} 图表 / {dev_count} 开发工具 / {ng_count} 节点画布），全部 {total_count} 项均基于 Rune WGPU 原生渲染。"
        )
    } else {
        format!(
            "antd-rune provides {std_count} Ant Design base components plus Extensions, Signal Plot, AI Workbench, Industrial SCADA, Data Charts, Dev Workbench & Node Flow Canvas ({desk_count} / {sig_count} / {ai_count} / {ind_count} / {chart_count} / {dev_count} / {ng_count}) — all {total_count} entries rendered natively via Rune WGPU."
        )
    };
    let link_phrase = if is_zh {
        "扩展组件、信号绘图、AI 工作台、工控仪表、数据图表、开发者工作台与节点画布"
    } else {
        "Extensions, Signal Plot, AI Workbench, Industrial SCADA, Data Charts, Dev Workbench & Node Flow Canvas"
    };
    let code_end = "antd-rune".len();
    let mut intro_el = text(intro_text.clone())
        .w_full()
        .min_w(0.0)
        .font(theme.font_base())
        .color(theme.color_text)
        .selectable(true)
        .selection_color(sel_tint)
        .wrap()
        .span_family(0..code_end, rune::Family::SystemMono)
        .span_box(
            0..code_end,
            rune::SpanBox::new()
                .bg(theme.color_fill_tertiary)
                .border(theme.color_border_secondary, 1.0)
                .pad_x(5.0, 5.0)
                .corners([4.0; 4]),
        );
    if let Some(link_start) = intro_text.find(link_phrase) {
        let link_end = link_start + link_phrase.len();
        intro_el = intro_el.spans([rune::Span::new(link_start, link_end).color(theme.link.base)]);
    }

    // 1. H1 "组件总览" + Intro Paragraph matching Screenshot 3 & ComponentOverview
    let header = col()
        .key("gal-doc-top")
        .w_full()
        .selection_group(true)
        .gap(16.0)
        .child(
            row()
                .w_full()
                .flex_wrap()
                .justify_between()
                .center_y()
                .gap(8.0)
                .child(
                    text(shell_loc.overview_title)
                        .font(TextStyle::new(if theme.screens().is_mobile() { 24.0 } else { 30.0 }, 600.0).lh(if theme.screens().is_mobile() { 32.0 } else { 38.0 }))
                        .color(theme.color_text)
                        .selectable(true)
                        .selection_color(sel_tint),
                )
                .child(
                    Tag::new(format!("{} · {}", chrome_tok.density_label, cx.locale().lang_tag()))
                        .key("ov-ctx-badge")
                        .preset(s.preset)
                        .build(cx),
                ),
        )
        .child(intro_el);

    // 2. Full-width Borderless 20px "搜索组件" Live Search Bar between top/bottom split lines
    //    (1:1 `.dumi/theme/builtins/ComponentOverview/index.tsx`: zero blue focus box!)
    let search_bar = col()
        .w_full()
        .py(10.0)
        .border_sides([1.0, 0.0, 1.0, 0.0], theme.color_split)
        .child(
            Input::new("ov-search-input", &s.overview_search)
                .variant(Variant::Borderless)
                .font_size(20.0)
                .padding_x(0.0)
                .placeholder(shell_loc.overview_search_placeholder)
                .allow_clear(true)
                .suffix(
                    AntIcon::new(&icons::SEARCH)
                        .size(18.0)
                        .color(theme.color_text_quaternary)
                        .build(cx),
                )
                .on_edit(|st: &mut GalleryState| &mut st.overview_search)
                .on_clear(|st: &mut GalleryState, _| st.overview_search = rune::TextEdit::default())
                .build(cx),
        );

    // 3. Category Sections (`通用 4`, `布局 7`, `导航 7`, `数据录入 18`, `数据展示 20`, `反馈 11`, `其他 4`)
    let mut sections_col = col().w_full().gap(32.0);
    let mut total_matched = 0usize;

    for cat in CATEGORY_GROUPS {
        let comps: Vec<&'static ComponentMeta> = ALL_COMPONENTS
            .iter()
            .filter(|c| c.category == cat.key && c.matches_query(&active_query))
            .collect();

        if comps.is_empty() {
            continue;
        }
        total_matched += comps.len();

        let count_badge = el()
            .px(7.0)
            .h(20.0)
            .radius(4.0)
            .fill(theme.color_fill_tertiary)
            .border(1.0, theme.color_border_secondary)
            .center()
            .child(
                text(format!("{}", comps.len()))
                    .font(TextStyle::new(12.0, 500.0).mono())
                    .color(theme.color_text_secondary),
            );

        let cat_header = row()
            .gap(10.0)
            .center_y()
            .child(
                text(cat.zh)
                    .font(TextStyle::new(24.0, 500.0).lh(32.0))
                    .color(theme.color_text)
                    .selectable(true)
                    .selection_color(sel_tint),
            )
            .child(count_badge);

        // Responsive 4 / 3 / 2 / 1-column Ant Design Grid (`xs=24, sm=12, lg=8, xl=6`, `gutter={[20..24]}`)
        let g_xy = if theme.screens().is_mobile() { 14.0 } else { 24.0 };
        let grid_rows = Row::new()
            .gutter(g_xy, g_xy)
            .cols(comps.into_iter().map(|comp| {
                Col::new(6, render_preview_card(comp, cx))
                    .xs(24)
                    .sm(12)
                    .lg(8)
                    .xl(6)
            }))
            .build(cx);

        sections_col = sections_col.child(
            col()
                .key(format!("ov-cat-{}", cat.key))
                .w_full()
                .gap(20.0)
                .child(cat_header)
                .child(grid_rows),
        );
    }

    // 8th Category: Desktop Native Components (15 suites unified inside Component Overview)
    let desktop_comps: Vec<&'static ComponentMeta> = DESKTOP_SUITES
        .iter()
        .filter(|c| c.matches_query(&active_query))
        .collect();
    if !desktop_comps.is_empty() {
        total_matched += desktop_comps.len();
        let count_badge = el()
            .px(7.0)
            .h(20.0)
            .radius(4.0)
            .fill(theme.color_fill_tertiary)
            .border(1.0, theme.color_border_secondary)
            .center()
            .child(
                text(format!("{}", desktop_comps.len()))
                    .font(TextStyle::new(12.0, 500.0).mono())
                    .color(theme.color_text_secondary),
            );
        let workbench_btn = Button::new(shell_loc.desktop_overview_title)
            .key("ov-desktop-workbench-btn")
            .link_btn()
            .size(ComponentSize::Small)
            .on_press(|st: &mut GalleryState| st.open_doc("desktop"))
            .build(cx);
        let cat_header = row()
            .w_full()
            .justify_between()
            .center_y()
            .child(
                row()
                    .gap(10.0)
                    .center_y()
                    .child(
                        text(shell_loc.desktop_category_title)
                            .font(TextStyle::new(24.0, 500.0).lh(32.0))
                            .color(theme.color_text)
                            .selectable(true)
                            .selection_color(sel_tint),
                    )
                    .child(count_badge),
            )
            .child(workbench_btn);
        let g_xy = if theme.screens().is_mobile() { 14.0 } else { 24.0 };
        let grid_rows = Row::new()
            .gutter(g_xy, g_xy)
            .cols(desktop_comps.into_iter().map(|comp| {
                Col::new(6, render_preview_card(comp, cx))
                    .xs(24)
                    .sm(12)
                    .lg(8)
                    .xl(6)
            }))
            .build(cx);
        sections_col = sections_col.child(
            col()
                .key("ov-cat-desktop")
                .w_full()
                .gap(20.0)
                .child(cat_header)
                .child(grid_rows),
        );
    }

    // 9th Category: Signal & Plot (PlotCanvas, AudioWaveform, Oscilloscope)
    let signal_comps: Vec<&'static ComponentMeta> = SIGNAL_SUITES
        .iter()
        .filter(|c| c.matches_query(&active_query))
        .collect();
    if !signal_comps.is_empty() {
        total_matched += signal_comps.len();
        let count_badge = el()
            .px(7.0)
            .h(20.0)
            .radius(4.0)
            .fill(theme.color_fill_tertiary)
            .border(1.0, theme.color_border_secondary)
            .center()
            .child(
                text(format!("{}", signal_comps.len()))
                    .font(TextStyle::new(12.0, 500.0).mono())
                    .color(theme.color_text_secondary),
            );
        let cat_header = row()
            .w_full()
            .justify_between()
            .center_y()
            .child(
                row()
                    .gap(10.0)
                    .center_y()
                    .child(
                        text(shell_loc.signal_category_title)
                            .font(TextStyle::new(24.0, 500.0).lh(32.0))
                            .color(theme.color_text)
                            .selectable(true)
                            .selection_color(sel_tint),
                    )
                    .child(count_badge),
            )
            .child(
                Button::new(if is_zh { "打开 DSP 实验室" } else { "Open DSP Lab" })
                    .key("ov-signal-lab-btn")
                    .link_btn()
                    .size(ComponentSize::Small)
                    .on_press(|st: &mut GalleryState| st.open_doc("signal-dsp-lab"))
                    .build(cx),
            );
        let g_xy = if theme.screens().is_mobile() { 14.0 } else { 24.0 };
        let grid_rows = Row::new()
            .gutter(g_xy, g_xy)
            .cols(signal_comps.into_iter().map(|comp| {
                Col::new(6, render_preview_card(comp, cx))
                    .xs(24)
                    .sm(12)
                    .lg(8)
                    .xl(6)
            }))
            .build(cx);
        sections_col = sections_col.child(
            col()
                .key("ov-cat-signal")
                .w_full()
                .gap(20.0)
                .child(cat_header)
                .child(grid_rows),
        );
    }

    // 10th Category: AI & Chat Workbench (8 suites)
    let ai_comps: Vec<&'static ComponentMeta> = AI_SUITES
        .iter()
        .filter(|c| c.matches_query(&active_query))
        .collect();
    if !ai_comps.is_empty() {
        total_matched += ai_comps.len();
        let count_badge = el()
            .px(7.0)
            .h(20.0)
            .radius(4.0)
            .fill(theme.color_fill_tertiary)
            .border(1.0, theme.color_border_secondary)
            .center()
            .child(
                text(format!("{}", ai_comps.len()))
                    .font(TextStyle::new(12.0, 500.0).mono())
                    .color(theme.color_text_secondary),
            );
        let wb_btn = Button::new(if is_zh { "打开 AI 工作台" } else { "Open AI Workbench" })
            .key("ov-ai-workbench-btn")
            .link_btn()
            .size(ComponentSize::Small)
            .on_press(|st: &mut GalleryState| st.open_doc("ai-workbench"))
            .build(cx);
        let cat_header = row()
            .w_full()
            .justify_between()
            .center_y()
            .child(
                row()
                    .gap(10.0)
                    .center_y()
                    .child(
                        text(shell_loc.ai_category_title)
                            .font(TextStyle::new(24.0, 500.0).lh(32.0))
                            .color(theme.color_text)
                            .selectable(true)
                            .selection_color(sel_tint),
                    )
                    .child(count_badge),
            )
            .child(wb_btn);
        let g_xy = if theme.screens().is_mobile() { 14.0 } else { 24.0 };
        let grid_rows = Row::new()
            .gutter(g_xy, g_xy)
            .cols(ai_comps.into_iter().map(|comp| {
                Col::new(6, render_preview_card(comp, cx))
                    .xs(24)
                    .sm(12)
                    .lg(8)
                    .xl(6)
            }))
            .build(cx);
        sections_col = sections_col.child(
            col()
                .key("ov-cat-ai")
                .w_full()
                .gap(20.0)
                .child(cat_header)
                .child(grid_rows),
        );
    }

    // 11th Category: Industrial & SCADA (10 suites)
    let ind_comps: Vec<&'static ComponentMeta> = INDUSTRIAL_SUITES
        .iter()
        .filter(|c| c.matches_query(&active_query))
        .collect();
    if !ind_comps.is_empty() {
        total_matched += ind_comps.len();
        let count_badge = el()
            .px(7.0)
            .h(20.0)
            .radius(4.0)
            .fill(theme.color_fill_tertiary)
            .border(1.0, theme.color_border_secondary)
            .center()
            .child(
                text(format!("{}", ind_comps.len()))
                    .font(TextStyle::new(12.0, 500.0).mono())
                    .color(theme.color_text_secondary),
            );
        let scada_btn = Button::new(if is_zh { "打开 SCADA 监控台" } else { "Open SCADA Console" })
            .key("ov-ind-scada-btn")
            .link_btn()
            .size(ComponentSize::Small)
            .on_press(|st: &mut GalleryState| st.open_doc("ind-scada-dashboard"))
            .build(cx);
        let cat_header = row()
            .w_full()
            .justify_between()
            .center_y()
            .child(
                row()
                    .gap(10.0)
                    .center_y()
                    .child(
                        text(shell_loc.industrial_category_title)
                            .font(TextStyle::new(24.0, 500.0).lh(32.0))
                            .color(theme.color_text)
                            .selectable(true)
                            .selection_color(sel_tint),
                    )
                    .child(count_badge),
            )
            .child(scada_btn);
        let g_xy = if theme.screens().is_mobile() { 14.0 } else { 24.0 };
        let grid_rows = Row::new()
            .gutter(g_xy, g_xy)
            .cols(ind_comps.into_iter().map(|comp| {
                Col::new(6, render_preview_card(comp, cx))
                    .xs(24)
                    .sm(12)
                    .lg(8)
                    .xl(6)
            }))
            .build(cx);
        sections_col = sections_col.child(
            col()
                .key("ov-cat-industrial")
                .w_full()
                .gap(20.0)
                .child(cat_header)
                .child(grid_rows),
        );
    }

    // 12th–14th Categories: Data Charts (12), Dev Workbench (9), Node Flow Canvas (1)
    type ExtraGroupCta<'a> = (&'a str, &'a str, &'a str);
    type ExtraGroupEntry<'a> = (&'a str, &'a str, &'static [ComponentMeta], Option<ExtraGroupCta<'a>>);
    let extra_groups: &[ExtraGroupEntry<'_>] = &[
        ("charts", shell_loc.charts_category_title, &CHART_SUITES, Some(("ov-chart-dash-btn", if is_zh { "打开数据大屏" } else { "Open Charts Dashboard" }, "chart-dashboard"))),
        ("devtools", shell_loc.devtools_category_title, &DEVTOOLS_SUITES, Some(("ov-dev-wb-btn", if is_zh { "打开开发工作台" } else { "Open Dev Workbench" }, "dev-workbench"))),
        ("node-graph", shell_loc.node_graph_category_title, &NODE_GRAPH_SUITES, Some(("ov-ng-btn", if is_zh { "打开节点画布" } else { "Open FlowCanvas" }, "node-graph-canvas"))),
    ];
    for &(cat_key, cat_title, suite_slice, link_info) in extra_groups {
        let matched: Vec<&'static ComponentMeta> = suite_slice
            .iter()
            .filter(|c| c.matches_query(&active_query))
            .collect();
        if matched.is_empty() {
            continue;
        }
        total_matched += matched.len();
        let count_badge = el()
            .px(7.0)
            .h(20.0)
            .radius(4.0)
            .fill(theme.color_fill_tertiary)
            .border(1.0, theme.color_border_secondary)
            .center()
            .child(
                text(format!("{}", matched.len()))
                    .font(TextStyle::new(12.0, 500.0).mono())
                    .color(theme.color_text_secondary),
            );
        let mut cat_header = row().w_full().justify_between().center_y().child(
            row()
                .gap(10.0)
                .center_y()
                .child(
                    text(cat_title)
                        .font(TextStyle::new(24.0, 500.0).lh(32.0))
                        .color(theme.color_text)
                        .selectable(true)
                        .selection_color(sel_tint),
                )
                .child(count_badge),
        );
        if let Some((btn_key, btn_lbl, target_slug)) = link_info {
            cat_header = cat_header.child(
                Button::new(btn_lbl)
                    .key(btn_key)
                    .link_btn()
                    .size(ComponentSize::Small)
                    .on_press(move |st: &mut GalleryState| st.open_doc(target_slug))
                    .build(cx),
            );
        }
        let g_xy = if theme.screens().is_mobile() { 14.0 } else { 24.0 };
        let grid_rows = Row::new()
            .gutter(g_xy, g_xy)
            .cols(matched.into_iter().map(|comp| {
                Col::new(6, render_preview_card(comp, cx))
                    .xs(24)
                    .sm(12)
                    .lg(8)
                    .xl(6)
            }))
            .build(cx);
        sections_col = sections_col.child(
            col()
                .key(format!("ov-cat-{cat_key}"))
                .w_full()
                .gap(20.0)
                .child(cat_header)
                .child(grid_rows),
        );
    }

    if total_matched == 0 {
        sections_col = sections_col.child(
            Empty::new()
                .key("ov-empty")
                .description(format!("未找到匹配 \"{active_query}\" 的组件"))
                .build(cx),
        );
    }

    let right_pad = if theme.screens().xl { 44.0 } else { 0.0 };
    col()
        .w_full()
        .min_w(0.0)
        .pr(right_pad)
        .pb(48.0)
        .gap(24.0)
        .child(header)
        .child(search_bar)
        .child(sections_col)
}

#[inline(never)]
fn render_preview_card(comp: &'static ComponentMeta, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let slug = comp.slug;
    let title = comp.display_title();

    let mut hdr = row()
        .w_full()
        .h(44.0)
        .px(18.0)
        .center_y()
        .justify_between()
        .gap(6.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.color_border_secondary)
        .child(
            text(title.clone())
                .grow(1.0)
                .min_w(0.0)
                .truncate()
                .font(TextStyle::new(13.5, 600.0).lh(22.0))
                .color(theme.color_text),
        );

    if let Some(ver) = comp.version_tag {
        let tag_color = if ver == "Desktop" || ver == "Base" {
            TagColor::Processing
        } else {
            TagColor::Success
        };
        hdr = hdr.child(Tag::new(ver).color(tag_color).bordered(false).build(cx));
    }

    let preview_visual = if comp.slug == "border-beam" {
        render_miniature(comp.slug, cx)
    } else if let Some(cover_svg) = official_cover(comp.slug, theme.dark) {
        let icon_sz = cover_svg.view_box().map_or(144.0, |[_, _, vw, vh]| vw.max(vh));
        rune::icon(cover_svg, icon_sz)
    } else {
        render_miniature(comp.slug, cx)
    };

    // 1:1 `ComponentOverview/index.tsx`: Card size="small" body padding (12px) + `.componentsOverviewImg` (152px) = 176px
    let body = el()
        .w_full()
        .h(176.0)
        .padding(12.0)
        .center()
        .clip_soft(0.0)
        .child(preview_visual);

    // 1:1 `ComponentOverview/index.tsx`: crisp 1px border at rest (NO muddy static drop-shadow)
    col()
        .key(format!("ov-card-{}", comp.slug))
        .role("button")
        .label(title)
        .w_full()
        .radius(theme.border_radius_lg)
        .fill(theme.color_bg_container)
        .border(1.0, theme.color_border_secondary)
        .hover_border(theme.primary.border_hover)
        .cursor(Cursor::Pointer)
        .focusable(true)
        .keyboard_focus_only()
        .on_press(move |st: &mut GalleryState| st.open_doc(slug))
        .child(hdr)
        .child(body)
}

/// Renders the changelog page for the current `antd-rune` crate version.
pub fn render_changelog(cx: &UiCtx) -> El {
    let theme = cx.theme();
    let shell_loc = cx.locale_ext::<GalleryShellLocale>();
    let is_zh = antd_rune::locale::is_zh_cn_tag(cx.locale().lang_tag());
    let sel_tint = theme.primary.base.alpha(0.22);
    let right_pad = if theme.screens().xl { 44.0 } else { 0.0 };
    let info_msg = if is_zh {
        "Ant Design Rune (antd-rune) 严格遵循语义化版本控制（SemVer 2.0），版本号以当前仓库发布版本为准；画廊共收录 134 个组件页 + 3 个框架页（合计 137 路由），持续对齐 Ant Design v6 与 ant-design-charts。"
    } else {
        "Ant Design Rune (antd-rune) strictly follows SemVer 2.0. The gallery hosts 134 component pages + 3 framework pages (137 routes total) with full Ant Design v6 & ant-design-charts parity."
    };
    let timeline_items = if is_zh {
        vec![
            TimelineItem::new("核心稳定性 v1.0.0：6-Crate 严格无环 DAG 架构（antd-tokens → antd-primitives → {antd-widgets, antd-desktop} → antd-pro-kit → antd-rune），全仓 #![forbid(unsafe_code)]、零生产 thread_local!、WidgetStore 帧代回收与 0-FPS 静止待机。")
                .label("Core")
                .color(TimelineColor::Green),
            TimelineItem::new("71 个 Ant Design v6 标准 Tier-1 组件（通用 4 / 布局 7 / 导航 7 / 数据录入 18 / 数据展示 20 / 反馈 11 / 其他 4），三层 Design Token、IEC 61966-2-1 色彩管线与 1024×1024 官方矢量图标 1:1 对齐。")
                .label("Tier-1 (71)")
                .color(TimelineColor::Blue),
            TimelineItem::new("15 个原生桌面扩展套件及 8 个信号绘图与专业 DSP 分析页面（Sprint 13 扩容：PlotCanvas 双 Y 轴/Log10/框选缩放/斜率游标、Oscilloscope Math/Trigger/Auto-Meas/XY、AudioWaveform Loop/Cue/Minimap/dB 标尺、SpectrumAnalyzer Radix-2 FFT、Spectrogram 5 套科学配色瀑布图、LogicAnalyzer 8/16 通道 SPI/I2C/UART 协议气泡解码、BodePlot GM/PM、EyeDiagram、ConstellationPlot 与旗舰 Signal & DSP Lab，默认全静止 0 FPS）。")
                .label("Signal & DSP (8)")
                .color(TimelineColor::Blue),
            TimelineItem::new("8 个 AI 与对话工作台页面（11+ 原语：ChatBubble / ChatList、ChatComposer、ThoughtChain / ThinkingPanel、WelcomeBanner / PromptSuggestions、ActionIcon、CodeBlock / Snippet、EditableText、SearchBar、DraggablePanel、SideNav、ModelBadge / TokenTag）。")
                .label("AI Suite (8)")
                .color(TimelineColor::Green),
            TimelineItem::new("10 个工控与 SCADA 监控页面（Sprint 12 物理行程升级：SafetySwitch 掀盖 ≥65% 锁定、EStopButton 拧动 ≥55° 复位，新增 CircuitBreaker / KnifeSwitch、ToggleSwitch、SelectorSwitch、LinearFader / ThrottleLever、KeySwitch、BargraphMeter、ThermometerGauge、PIDFaceplate、ValveActuator / PumpMotor / PipeFlow、CompassHeading、AttitudeIndicator、Synchroscope 与 AnalogMultimeter，默认静止 0 FPS）。")
                .label("Industrial (10)")
                .color(TimelineColor::Green),
            TimelineItem::new("12 个原生 GPU 数据图表页面（Sprint 10 全面对标 ant-design-charts：10/20 色板、ChartSlider 缩放、LineArea 堆叠/归一化、Bar 100%/排序/轨道、PieDonut 1px 分隔线与蜘蛛标签、Heatmap 日历模式、DualAxes、Radar、Scatter/Bubble、Rose、Funnel、Liquid 静止 0 FPS 水波球、Bullet/Waterfall、Treemap 下钻、Sankey、Stock K 线、BoxPlot、RadialBar、RelationGraph 三模式与离线 World/China 矢量地图）。")
                .label("Charts (12)")
                .color(TimelineColor::Green),
            TimelineItem::new("9 个开发者工作台页面（Sprint 11 重构为 5 区 SplitWorkspace IDE：Activity Bar、多标签 Breadcrumb、Status Bar、DiffViewer 语法色/斜线空行/Hunk 暂存还原、100k LogViewer 正则高亮/JSON 详情抽屉/突发模拟、JsonTree 内联编辑/Raw、KeyValueEditor Table↔Bulk 同步/预设/cURL、KanbanBoard 指针跨列拖拽/详情抽屉/筛选/新增列、FileTree 矢量图标/CRUD、新增 TerminalPanel ANSI 0-FPS 终端与 DiagnosticsPanel 问题面板）。")
                .label("DevTools (9)")
                .color(TimelineColor::Blue),
            TimelineItem::new("1 个 AI/工控双栖节点流程画布（NodeGraph / FlowCanvas，Sprint 9：Handle 拖线/重连校验、边标签悬浮胶囊、4 种边型、MiniMap、Controls、Background、框选多选、NodeResizer / NodeToolbar、SubFlow 父子容器、分层自动布局、Undo / Redo、JSON 快照与 3 套预设）。")
                .label("NodeGraph (1)")
                .color(TimelineColor::Green),
            TimelineItem::new("Sprint 14 终局收官与全量门禁：8 项实机 QA 打磨（FlowCanvas BackTop 留白与 SubFlow 间距、MindMap 呼吸边距、Dev Workbench Explorer 删除按钮、KeyValueEditor 文案、Oscilloscope XY 居中、LogicAnalyzer 不透明气泡与游标裁剪、ConstellationPlot 空底栏）、ext.rs 测试 thread_local! 清除、WGSL 预热与 StatusLamp 回退审查、137 路由 perf_bench 与 5 大支柱压测（Non-idle static pages == 0）及全量 Feature 编译矩阵零警告。")
                .label("Sprint 14 QA")
                .color(TimelineColor::Green),
        ]
    } else {
        vec![
            TimelineItem::new("Core stability (v1.0.0): Strictly acyclic 6-crate DAG, workspace-wide #![forbid(unsafe_code)], zero production thread_local!, WidgetStore epoch GC, and strict 0-FPS idle.")
                .label("Core")
                .color(TimelineColor::Green),
            TimelineItem::new("71 Ant Design v6 Tier-1 standard components across all 7 categories with 3-tier Design Tokens, IEC 61966-2-1 linear-sRGB color math, and synced official 1024×1024 SVG icons.")
                .label("Tier-1 (71)")
                .color(TimelineColor::Blue),
            TimelineItem::new("15 native desktop extension suites and 8 Signal & DSP pages (Sprint 13: Dual-Y/Log10/Box-Zoom/Slope PlotCanvas, Math/Trigger/XY/Auto-Meas Oscilloscope, Loop/Cue/Minimap/dB AudioWaveform, Radix-2 FFT SpectrumAnalyzer, 5-colormap Spectrogram, 8/16-ch SPI/I2C/UART LogicAnalyzer, GM/PM BodePlot, EyeDiagram, ConstellationPlot & flagship Signal & DSP Lab; 0-FPS idle by default).")
                .label("Signal & DSP (8)")
                .color(TimelineColor::Blue),
            TimelineItem::new("8 AI & Chat Workbench pages covering 11+ primitives (ChatBubble / ChatList, ChatComposer, ThoughtChain / ThinkingPanel, WelcomeBanner / PromptSuggestions, ActionIcon, CodeBlock / Snippet, EditableText, SearchBar, DraggablePanel, SideNav, ModelBadge / TokenTag).")
                .label("AI Suite (8)")
                .color(TimelineColor::Green),
            TimelineItem::new("10 Industrial & SCADA pages (Sprint 12: continuous physical-travel SafetySwitch >=65% cover latch, EStopButton sink + 0..60° twist >=55° reset, CircuitBreaker / KnifeSwitch, ToggleSwitch, SelectorSwitch, LinearFader / ThrottleLever, KeySwitch, BargraphMeter, ThermometerGauge, PIDFaceplate, ValveActuator / PumpMotor / PipeFlow, CompassHeading, AttitudeIndicator, Synchroscope & AnalogMultimeter; strictly 0-FPS idle by default).")
                .label("Industrial (10)")
                .color(TimelineColor::Green),
            TimelineItem::new("12 Native GPU Data Charts pages (Sprint 10 full ant-design-charts parity: 10/20 palettes, ChartSlider, LineArea stacked/100%, Bar 100%/sort/track, PieDonut 1px dividers & spider labels, Heatmap Calendar, DualAxes, Radar, Scatter/Bubble, Rose, Funnel, static 0-FPS Liquid, Bullet/Waterfall, Treemap drilldown, Sankey, Stock K-line, BoxPlot, RadialBar, 3-mode RelationGraph, and offline World/China vector maps).")
                .label("Charts (12)")
                .color(TimelineColor::Green),
            TimelineItem::new("9 Dev Workbench pages (Sprint 11 5-zone SplitWorkspace IDE with Activity Bar, multi-tab Breadcrumb & Status Bar, DiffViewer syntax/hatched spacers/Stage & Revert, 100k LogViewer regex/JSON drawer/burst, JsonTree inline edit/Raw, KeyValueEditor Table↔Bulk sync/presets/cURL, KanbanBoard pointer DnD/drawer/filters/add column, FileTree vector icons/CRUD, plus TerminalPanel 0-FPS ANSI console and DiagnosticsPanel).")
                .label("DevTools (9)")
                .color(TimelineColor::Blue),
            TimelineItem::new("1 dual-domain NodeGraph / FlowCanvas page (Sprint 9: Handle drag / reconnect validation, edge-label pills, 4 edge types, MiniMap, Controls, Background, marquee multi-select, NodeResizer / NodeToolbar, SubFlow containers, layered auto-layout, Undo / Redo, JSON snapshots & 3 presets).")
                .label("NodeGraph (1)")
                .color(TimelineColor::Green),
            TimelineItem::new("Sprint 14 final sign-off: 8 real-device QA polish fixes (FlowCanvas BackTop gutter & SubFlow spacing, MindMap margin, Dev Workbench Explorer delete icon, KeyValueEditor prose, Oscilloscope XY centering, LogicAnalyzer opaque bubbles & cursor clip, ConstellationPlot empty footer), ext.rs test thread_local! removal, WGSL prewarm & StatusLamp fallback audit, 137-route + 5-pillar perf_bench (Non-idle static pages == 0), and 0-warning feature matrix.")
                .label("Sprint 14 QA")
                .color(TimelineColor::Green),
        ]
    };

    col()
        .key("gal-doc-top")
        .w_full()
        .min_w(0.0)
        .selection_group(true)
        .pr(right_pad)
        .pb(36.0)
        .gap(20.0)
        .child(
            row()
                .gap(12.0)
                .center_y()
                .child(
                    text(shell_loc.changelog_title)
                        .font(TextStyle::new(30.0, 600.0).lh(38.0))
                        .color(theme.color_text)
                        .selectable(true)
                        .selection_color(sel_tint),
                )
                .child(Tag::new(crate::APP_VERSION_TAG).color(TagColor::Success).build(cx)),
        )
        .child(
            Alert::new(info_msg)
                .alert_type(AlertType::Info)
                .show_icon(true)
                .build(cx),
        )
        .child(
            Card::new()
                .key("cl-card-current")
                .title(format!("v{} (2026-12-27)", crate::APP_VERSION))
                .extra(Tag::new("Stable Release").color(TagColor::Success).build(cx))
                .child(Timeline::new(timeline_items).build(cx))
                .build(cx),
        )
}
