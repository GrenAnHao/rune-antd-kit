//! Dedicated 1:1 Official Ant Design v6 documentation for `Flex`.

use antd_rune::icons;
use antd_rune::prelude::*;
use rune::{El, col, el};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::docs::{mutate_doc, read_doc};
use crate::state::GalleryState;

#[derive(Clone)]
struct FlexLocal { is_vert: bool, just_str: String, align_str: String, gap_mode: String, gap_px: f32 }
impl Default for FlexLocal {
    fn default() -> Self {
        Self { is_vert: false, just_str: "flex-start".into(), align_str: "flex-start".into(), gap_mode: "small".into(), gap_px: 18.0 }
    }
}

pub fn render(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let local: FlexLocal = read_doc(cx, "flex");
    let is_vert = local.is_vert;
    let just_str = local.just_str;
    let align_str = local.align_str;
    let gap_mode = local.gap_mode;
    let gap_px = local.gap_px;

    let justify = match just_str.as_str() {
        "center" => FlexJustify::Center,
        "flex-end" => FlexJustify::End,
        "space-between" => FlexJustify::SpaceBetween,
        "space-around" => FlexJustify::SpaceAround,
        "space-evenly" => FlexJustify::SpaceEvenly,
        _ => FlexJustify::Start,
    };
    let align = match align_str.as_str() {
        "flex-start" => FlexAlign::Start,
        "flex-end" => FlexAlign::End,
        _ => FlexAlign::Center,
    };
    let gap = match gap_mode.as_str() {
        "small" => FlexGap::Small,
        "middle" => FlexGap::Middle,
        "large" => FlexGap::Large,
        _ => FlexGap::Px(gap_px),
    };

    // 1. Basic horizontal/vertical toggle (demo/basic.tsx)
    let d_basic = col()
        .w_full()
        .gap(12.0)
        .child(
            RadioGroup::new(
                "flex-dir-rg",
                vec![
                    ChoiceOption::new("horizontal", "horizontal"),
                    ChoiceOption::new("vertical", "vertical"),
                ],
                if is_vert { "vertical" } else { "horizontal" },
            )
            .on_change(|st: &mut GalleryState, v, _| {
                mutate_doc::<FlexLocal>(st, "flex", "flex", |f| f.is_vert = v == "vertical");
            })
            .build(cx),
        )
        .child(
            Flex::new()
                .key("flex-basic-box")
                .vertical(is_vert)
                .full_width(true)
                .children((0..4).map(|i| {
                    let c = if i % 2 == 0 { theme.primary.base.alpha(0.75) } else { theme.primary.base };
                    if is_vert {
                        el().w(170.0).h(54.0).fill(c)
                    } else {
                        el().w(0.0).grow(1.0).h(54.0).fill(c)
                    }
                }))
                .build(cx),
        );

    // 2. Align & Justify interactive matrix (demo/align.tsx)
    let d_align = col()
        .w_full()
        .gap(12.0)
        .child(Paragraph::new("Select justify :").build(cx))
        .child(
            Segmented::new(
                "flex-just-seg",
                vec![
                    SegmentedOption::new("flex-start", "flex-start"),
                    SegmentedOption::new("center", "center"),
                    SegmentedOption::new("flex-end", "flex-end"),
                    SegmentedOption::new("space-between", "space-between"),
                    SegmentedOption::new("space-around", "space-around"),
                    SegmentedOption::new("space-evenly", "space-evenly"),
                ],
                just_str,
            )
            .on_change(|st: &mut GalleryState, v, _| {
                mutate_doc::<FlexLocal>(st, "flex", "flex", |f| f.just_str = v.to_owned());
            })
            .build(cx),
        )
        .child(Paragraph::new("Select align :").build(cx))
        .child(
            Segmented::new(
                "flex-align-seg",
                vec![
                    SegmentedOption::new("flex-start", "flex-start"),
                    SegmentedOption::new("center", "center"),
                    SegmentedOption::new("flex-end", "flex-end"),
                ],
                align_str,
            )
            .on_change(|st: &mut GalleryState, v, _| {
                mutate_doc::<FlexLocal>(st, "flex", "flex", |f| f.align_str = v.to_owned());
            })
            .build(cx),
        )
        .child(
            el().w_full()
                .h(120.0)
                .radius(theme.border_radius)
                .border(1.0, hex(0x40A9FF))
                .child(
                    Flex::new()
                        .key("flex-align-stage")
                        .full_width(true)
                        .wrap(true)
                        .justify(justify)
                        .align(align)
                        .child(Button::new("Primary").key("flex-al-b1").primary().build(cx))
                        .child(Button::new("Primary").key("flex-al-b2").primary().build(cx))
                        .child(Button::new("Primary").key("flex-al-b3").primary().build(cx))
                        .child(Button::new("Primary").key("flex-al-b4").primary().build(cx))
                        .build(cx)
                        .h_full(),
                ),
        );

    // 3. Gap (small / middle / large / custom Slider, demo/gap.tsx)
    let d_gap = col()
        .w_full()
        .gap(10.0)
        .child(
            RadioGroup::new(
                "flex-gap-rg",
                vec![
                    ChoiceOption::new("small", "small"),
                    ChoiceOption::new("middle", "middle"),
                    ChoiceOption::new("large", "large"),
                    ChoiceOption::new("customize", "customize"),
                ],
                gap_mode.clone(),
            )
            .on_change(|st: &mut GalleryState, v, _| {
                mutate_doc::<FlexLocal>(st, "flex", "flex", |f| f.gap_mode = v.to_owned());
            })
            .build(cx),
        )
        .children((gap_mode == "customize").then(|| {
            Slider::new("flex-gap-sl", gap_px)
                .range(0.0, 48.0)
                .step(2.0)
                .on_change(|st: &mut GalleryState, v, _| {
                    mutate_doc::<FlexLocal>(st, "flex", "flex", |f| f.gap_px = v);
                })
                .build(cx)
        }))
        .child(
            Flex::new()
                .gap(gap)
                .wrap(true)
                .child(Button::new("Primary").primary().build(cx))
                .child(Button::new("Default").build(cx))
                .child(Button::new("Dashed").dashed().build(cx))
                .child(Button::new("Link").link_btn().build(cx))
                .build(cx),
        );

    // 4. Wrap (demo/wrap.tsx) + Combination card (demo/combination.tsx)
    let d_wrap = Flex::new()
        .wrap(true)
        .gap(FlexGap::Small)
        .children((1..=14).map(|i| Button::new(format!("Button {i}")).primary().size(ComponentSize::Small).build(cx)))
        .build(cx);

    let d_combo = el()
        .w_full()
        .radius(theme.border_radius_lg)
        .border(1.0, theme.color_border_secondary)
        .fill(theme.color_bg_container)
        .clip_x()
        .child(
            Flex::new()
                .full_width(true)
                .justify(FlexJustify::SpaceBetween)
                .child(
                    el().w(168.0)
                        .h(120.0)
                        .fill(theme.primary.bg)
                        .center()
                        .child(AntIcon::new(&icons::ANT_DESIGN).size(42.0).color(theme.primary.base).build(cx)),
                )
                .child(
                    Flex::new()
                        .vertical(true)
                        .justify(FlexJustify::SpaceBetween)
                        .align(FlexAlign::End)
                        .child(Title::new("“antd is an enterprise-class UI design language and GPU UI library.”", 5).build(cx))
                        .child(
                            Button::new("Get Started")
                                .primary()
                                .on_press(|st: &mut GalleryState| st.open_doc("overview"))
                                .build(cx),
                        )
                        .build(cx)
                        .grow(1.0)
                        .min_w(0.0)
                        .padding(16.0),
                )
                .build(cx),
        );

    render_doc_page(
        meta,
        s,
        cx,
        true,
        vec![
            CodeBoxSpec::new("flex-basic", "基本布局 (水平 / 垂直切换)", "通过 vertical(true | false) 实时切换水平或垂直弹性排列方向。", "Flex::new().vertical(is_vert).full_width(true).children(...).build(&theme)", d_basic),
            CodeBoxSpec::new("flex-align", "主轴与交叉轴对齐方式", "实时切换 6 种 FlexJustify 与 3 种 FlexAlign 组合预览对齐效果。", "Flex::new().justify(FlexJustify::SpaceBetween).align(FlexAlign::Center).build(&theme)", d_align).full_width(true),
            CodeBoxSpec::new("flex-gap", "设置间隙 (预设与自定义像素)", "支持 Small (8px) / Middle (16px) / Large (24px) 及 FlexGap::Px(f32) 自由滑块调节。", "Flex::new().gap(FlexGap::Middle).build(&theme)", d_gap),
            CodeBoxSpec::new("flex-wrap", "自动换行 (Wrap)", "开启 .wrap(true) 使超长按钮组根据容器宽度自动换行。", "Flex::new().wrap(true).gap(FlexGap::Small).children(...).build(&theme)", d_wrap),
            CodeBoxSpec::new("flex-combo", "嵌套组合卡片布局", "水平与垂直 Flex 嵌套组合实现图文分栏卡片与底部右对齐按钮。", "Flex::new().child(cover).child(Flex::new().vertical(true).justify(FlexJustify::SpaceBetween)...).build(&theme)", d_combo),
        ],
        vec![
            ApiRow::new("vertical", "主轴是否垂直方向", "bool", "false"),
            ApiRow::new("wrap", "是否多行自动换行", "bool", "false"),
            ApiRow::new("justify", "主轴对齐方式", "FlexJustify (Start | Center | End | SpaceBetween | SpaceAround | SpaceEvenly)", "Start"),
            ApiRow::new("align", "交叉轴对齐方式", "FlexAlign (Stretch | Start | Center | End | Baseline)", "Stretch"),
            ApiRow::new("gap", "预设或自定义像素间距", "FlexGap (Small | Middle | Large | Px(f32))", "None"),
            ApiRow::new("full_width", "是否横向撑满父容器 (w_full)", "bool", "false"),
        ],
        vec![TokenRow::new("padding_xs / padding / padding_lg", "Small / Middle / Large 对应间距", "f32", "8 / 16 / 24")],
    )
}
