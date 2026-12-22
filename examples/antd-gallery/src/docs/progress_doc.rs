//! Dedicated 1:1 Official Ant Design v6 documentation for `Progress`.

use antd_rune::prelude::*;
use rune::{El, col, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::docs::{mutate_doc, read_doc};
use crate::state::GalleryState;

const SLOT_SLUG: &str = "progress";

#[derive(Clone)]
struct ProgressDocState {
    prog_dash_gap: f32,
    prog_dash_place: ProgressGapPlacement,
}

impl Default for ProgressDocState {
    fn default() -> Self {
        Self {
            prog_dash_gap: 50.0,
            prog_dash_place: ProgressGapPlacement::Bottom,
        }
    }
}

fn read_demo(cx: &UiCtx) -> ProgressDocState {
    read_doc(cx, "state")
}

fn mutate_demo(st: &mut GalleryState, f: impl FnOnce(&mut ProgressDocState)) {
    mutate_doc::<ProgressDocState>(st, SLOT_SLUG, "state", f);
}

pub fn render(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let d = read_demo(cx);
    let (dash_gap, dash_place) = (d.prog_dash_gap, d.prog_dash_place);

    let d1 = col()
        .gap(8.0)
        .child(Progress::new(30.0).build(cx))
        .child(Progress::new(50.0).status(ProgressStatus::Active).build(cx))
        .child(Progress::new(70.0).status(ProgressStatus::Exception).build(cx))
        .child(Progress::new(100.0).build(cx))
        .child(Progress::new(50.0).show_info(false).build(cx));

    let d2 = row()
        .flex_wrap()
        .gap(8.0)
        .center_y()
        .child(Progress::new(75.0).key("prog-circle-1").progress_type(ProgressType::Circle).size(120.0).build(cx))
        .child(Progress::new(70.0).progress_type(ProgressType::Circle).status(ProgressStatus::Exception).size(120.0).build(cx))
        .child(Progress::new(100.0).progress_type(ProgressType::Circle).size(120.0).build(cx));

    let gap_key = if (dash_gap - 100.0).abs() < 1.0 { "100" } else { "50" };
    let place_key = match dash_place {
        ProgressGapPlacement::Bottom => "bottom",
        ProgressGapPlacement::Top => "top",
        ProgressGapPlacement::Start => "start",
        ProgressGapPlacement::End => "end",
    };
    let d3 = col()
        .gap(20.0)
        .child(
            row()
                .flex_wrap()
                .gap(8.0)
                .center_y()
                .child(text("gapDegree:").font(theme.font_base()).color(theme.color_text))
                .child(
                    Segmented::new(
                        "prog-dash-gap-seg",
                        vec![SegmentedOption::new("50", "50"), SegmentedOption::new("100", "100")],
                        gap_key,
                    )
                    .on_change(|st: &mut GalleryState, v, _| mutate_demo(st, |d| d.prog_dash_gap = if v == "100" { 100.0 } else { 50.0 }))
                    .build(cx),
                ),
        )
        .child(
            row()
                .flex_wrap()
                .gap(8.0)
                .center_y()
                .child(text("gapPlacement:").font(theme.font_base()).color(theme.color_text))
                .child(
                    Segmented::new(
                        "prog-dash-pl-seg",
                        vec![
                            SegmentedOption::new("start", "start"),
                            SegmentedOption::new("end", "end"),
                            SegmentedOption::new("top", "top"),
                            SegmentedOption::new("bottom", "bottom"),
                        ],
                        place_key,
                    )
                    .on_change(|st: &mut GalleryState, v, _| {
                        mutate_demo(st, |d| {
                            d.prog_dash_place = match v {
                                "top" => ProgressGapPlacement::Top,
                                "start" => ProgressGapPlacement::Start,
                                "end" => ProgressGapPlacement::End,
                                _ => ProgressGapPlacement::Bottom,
                            };
                        });
                    })
                    .build(cx),
                ),
        )
        .child(
            Progress::new(30.0)
                .progress_type(ProgressType::Dashboard)
                .gap_degree(dash_gap)
                .gap_placement(dash_place)
                .size(120.0)
                .build(cx),
        );

    let (c_blue, c_green, c_gold, c_coral) = (hex(0x108EE9), hex(0x87D068), hex(0xFFE58F), hex(0xFFCCC7));
    let d4 = col()
        .gap(14.0)
        .child(Progress::new(99.9).stroke_gradient(c_blue, c_green).build(cx))
        .child(Progress::new(50.0).status(ProgressStatus::Active).stroke_gradient(c_blue, c_green).build(cx))
        .child(
            row()
                .flex_wrap()
                .gap(16.0)
                .center_y()
                .child(Progress::new(90.0).progress_type(ProgressType::Circle).size(88.0).stroke_gradient(c_blue, c_green).build(cx))
                .child(Progress::new(93.0).progress_type(ProgressType::Circle).size(88.0).stroke_gradient_stops(vec![(0.0, c_green), (0.5, c_gold), (1.0, c_coral)]).build(cx))
                .child(Progress::new(90.0).progress_type(ProgressType::Dashboard).size(88.0).stroke_gradient(c_blue, c_green).build(cx)),
        );

    let d5 = col()
        .gap(12.0)
        .child(Progress::new(50.0).steps(3).build(cx))
        .child(Progress::new(s.progress_pct).steps(5).stroke_color(theme.success.base).build(cx))
        .child(Progress::new(60.0).steps(5).step_colors(vec![theme.success.base, theme.success.base, theme.error.base]).build(cx))
        .child(Progress::new(60.0).success_percent(30.0).build(cx))
        .child(
            row()
                .flex_wrap()
                .gap(16.0)
                .center_y()
                .child(Progress::new(60.0).progress_type(ProgressType::Circle).steps(8).size(84.0).build(cx))
                .child(Progress::new(60.0).progress_type(ProgressType::Circle).success_percent(30.0).size(84.0).build(cx)),
        );

    let d6 = col()
        .gap(12.0)
        .child(
            row()
                .flex_wrap()
                .gap(16.0)
                .center_y()
                .child(Progress::new(75.0).progress_type(ProgressType::Circle).size(88.0).format_fn(|p, _| format!("{p:.0} Days")).build(cx))
                .child(Progress::new(100.0).progress_type(ProgressType::Circle).size(88.0).format("Done").build(cx))
                .child(Progress::new(75.0).progress_type(ProgressType::Circle).stroke_linecap(ProgressLineCap::Butt).size(88.0).build(cx)),
        )
        .child(Progress::new(60.0).percent_position(ProgressPercentAlign::End, ProgressPercentType::Inner).build(cx))
        .child(Progress::new(45.0).percent_position(ProgressPercentAlign::Start, ProgressPercentType::Outer).stroke_linecap(ProgressLineCap::Square).build(cx));

    let mut prog_demos = vec![
        CodeBoxSpec::new("prog-line", "标准进度条与动态调节", "默认 8px 胶囊轨道，Active 态含 2.4s GPU 扫光动画，100% 自动切换绿色完成图标。", "Progress::new(50.0).status(ProgressStatus::Active).build(&theme)", d1),
        CodeBoxSpec::new("prog-circle", "进度圈与小型进度条", "360° 圆角环形进度圈（含完成/异常居中图标）与 6px Small 紧凑线形条。", "Progress::new(75.0).progress_type(ProgressType::Circle).size(96.0).build(&theme)", d2),
        CodeBoxSpec::new("prog-dashboard", "仪表盘与缺口方位", "交互式切换 gapDegree 与四方向 gapPlacement (bottom / top / start / end)。", "Progress::new(70.0).progress_type(ProgressType::Dashboard).gap_degree(75.0).gap_placement(ProgressGapPlacement::Bottom).build(&theme)", d3),
        CodeBoxSpec::new("prog-gradient", "自定义渐变色进度条与环", "线形使用原生 GPU 线性渐变，环形/仪表盘采用 sRGB 空间多段插值无暗沉渐变。", "Progress::new(99.9).stroke_gradient(hex(0x108EE9), hex(0x87D068)).build(&theme)", d4),
        CodeBoxSpec::new("prog-steps", "步骤条、步骤圈与分段进度", "支持 steps 离散砖块（含逐格独立配色）、圆形步骤环及 success_percent 双段叠层。", "Progress::new(60.0).steps(5).step_colors(vec![green, green, red]).build(&theme)\nProgress::new(60.0).success_percent(30.0).build(&theme)", d5),
        CodeBoxSpec::new("prog-format", "自定义文字、边缘形状与数值位置", "支持 format_fn 自定义文案、Butt/Square 端点形状以及 Inner/Outer 数值位置。", "Progress::new(75.0).progress_type(ProgressType::Circle).format_fn(|p, _| format!(\"{p:.0} Days\")).build(&theme)", d6),
    ];
    prog_demos.extend(progress_extra_boxes(s, cx));

    render_doc_page(
        meta, s, cx, true,
        prog_demos,
        vec![
            ApiRow::new("progress_type", "进度形态", "ProgressType (Line | Circle | Dashboard)", "Line"),
            ApiRow::new("status", "状态色、Active 扫光与完成/错误图标", "ProgressStatus (Normal | Success | Exception | Active)", "Normal"),
            ApiRow::new("stroke_color / stroke_gradient", "纯色或线性/环形多段渐变色", "Color / Vec<(f32, Color)>", "colorInfo"),
            ApiRow::new("steps / step_colors", "步骤段数（支持线形与环形）与逐段色表", "Option<usize> / Option<Vec<Color>>", "None"),
            ApiRow::new("success_percent", "成功已完成分段百分比", "Option<f32>", "None"),
            ApiRow::new("gap_degree / gap_placement", "仪表盘缺口角度与缺口方位", "f32 / ProgressGapPlacement", "75.0 / Bottom"),
            ApiRow::new("format / percent_position", "自定义文案函数 / 数值内外与水平位置", "Fn / (Align, Type)", "Outer End"),
            ApiRow::new("stroke_linecap / rail_color", "边缘形状 / 未完成轨道背景色", "ProgressLineCap / Color", "Round / colorFillSecondary"),
        ],
        vec![
            TokenRow::new("defaultColor", "默认进度条填充色", "Color", "colorInfo (#1677FF)"),
            TokenRow::new("remainingColor", "未完成轨道填充色", "Color", "colorFillSecondary"),
            TokenRow::new("lineBorderRadius", "线形胶囊圆角", "f32", "100 (capsule)"),
        ],
    )
}

// ─────────────────────────────────────────────────────────────────────────────
// 8. Result
// ─────────────────────────────────────────────────────────────────────────────

fn progress_extra_boxes(s: &GalleryState, cx: &UiCtx) -> Vec<CodeBoxSpec> {
    let theme = cx.theme();

    let d_dyn = col()
        .gap(12.0)
        .child(Progress::new(s.progress_pct).build(cx))
        .child(
            row()
                .gap(12.0)
                .center_y()
                .child(Progress::new(s.progress_pct).progress_type(ProgressType::Circle).size(84.0).build(cx))
                .child(
                    ButtonGroup::new()
                        .child(Button::new("-10%").key("prog-dyn-dec").size(ComponentSize::Small).on_press(|st: &mut GalleryState| st.progress_pct = (st.progress_pct - 10.0).max(0.0)).build(cx))
                        .child(Button::new("+10%").key("prog-dyn-inc").size(ComponentSize::Small).on_press(|st: &mut GalleryState| st.progress_pct = (st.progress_pct + 10.0).min(100.0)).build(cx))
                        .build(cx),
                ),
        );

    let d_seg = col()
        .gap(12.0)
        .child(Progress::new(60.0).success_percent(30.0).build(cx))
        .child(Progress::new(85.0).segments(vec![(30.0, theme.success.base), (60.0, theme.primary.base), (85.0, theme.warning.base)]).build(cx))
        .child(
            row()
                .flex_wrap()
                .gap(16.0)
                .child(Progress::new(60.0).progress_type(ProgressType::Circle).success_percent(30.0).size(88.0).build(cx))
                .child(Progress::new(60.0).progress_type(ProgressType::Dashboard).success_percent(30.0).size(88.0).build(cx)),
        );

    let d_size = col()
        .gap(10.0)
        .child(Progress::new(50.0).line_size(300.0, 20.0).build(cx))
        .child(Progress::new(50.0).line_size(200.0, 12.0).build(cx))
        .child(Progress::new(50.0).small(true).build(cx))
        .child(
            row()
                .gap(14.0)
                .center_y()
                .child(Progress::new(50.0).progress_type(ProgressType::Circle).size(80.0).build(cx))
                .child(Progress::new(50.0).progress_type(ProgressType::Circle).size(32.0).show_info(false).build(cx)),
        );

    let d_info_pos = col()
        .gap(10.0)
        .child(Progress::new(40.0).info_position(ProgressPercentAlign::Start, ProgressPercentType::Outer).build(cx))
        .child(Progress::new(55.0).info_position(ProgressPercentAlign::Center, ProgressPercentType::Outer).build(cx))
        .child(Progress::new(60.0).info_position(ProgressPercentAlign::End, ProgressPercentType::Inner).build(cx))
        .child(Progress::new(80.0).info_position(ProgressPercentAlign::Start, ProgressPercentType::Inner).build(cx));

    vec![
        CodeBoxSpec::new("prog-dynamic", "动态展示", "会动的进度条才是好进度条，支持线形与环形同步变更。", "Progress::new(pct).build(cx)", d_dyn),
        CodeBoxSpec::new("prog-segment", "多色彩分段与成功叠层", "支持 success_percent 与多段 segments 自定义分段色。", "Progress::new(60.0).success_percent(30.0).build(cx)", d_seg),
        CodeBoxSpec::new("prog-size", "多种尺寸规格 (size)", "line_size(width, height) 支持自由配置线宽与高度。", "Progress::new(50.0).line_size(300.0, 20.0).build(cx)", d_size),
        CodeBoxSpec::new("prog-info-position", "进度数值内外与对齐方位", "支持 Start / Center / End × Outer / Inner 组合定位。", "Progress::new(60.0).info_position(ProgressPercentAlign::End, ProgressPercentType::Inner).build(cx)", d_info_pos),
    ]
}
