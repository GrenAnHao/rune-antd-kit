//! Dedicated 1:1 Official Ant Design v6 documentation for `Skeleton`.

use antd_rune::icons;
use antd_rune::prelude::*;
use rune::{El, col, el, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::docs::{mutate_doc, read_doc};
use crate::state::GalleryState;

const SLOT_SLUG: &str = "skeleton";

#[derive(Clone)]
struct SkeletonDocState {
    skel_round: bool,
    skel_active: bool,
    skel_el_active: bool,
    skel_el_block: bool,
    skel_el_size: ComponentSize,
    skel_el_btn_shape: SkeletonShape,
    skel_el_av_shape: SkeletonShape,
    skel_list_loading: bool,
}

impl Default for SkeletonDocState {
    fn default() -> Self {
        Self {
            skel_round: false,
            skel_active: false,
            skel_el_active: false,
            skel_el_block: false,
            skel_el_size: ComponentSize::Middle,
            skel_el_btn_shape: SkeletonShape::Default,
            skel_el_av_shape: SkeletonShape::Circle,
            skel_list_loading: false,
        }
    }
}

fn read_demo(cx: &UiCtx) -> SkeletonDocState {
    read_doc(cx, "state")
}

fn mutate_demo(st: &mut GalleryState, f: impl FnOnce(&mut SkeletonDocState)) {
    mutate_doc::<SkeletonDocState>(st, SLOT_SLUG, "state", f);
}

pub fn render(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let d = read_demo(cx);
    let (skel_round, skel_active, el_active, el_block, el_size, el_btn_shape, el_av_shape) = (
        d.skel_round,
        d.skel_active,
        d.skel_el_active,
        d.skel_el_block,
        d.skel_el_size,
        d.skel_el_btn_shape,
        d.skel_el_av_shape,
    );
    let sel = theme.primary.base.alpha(0.22);

    let d1 = col()
        .gap(16.0)
        .child(Skeleton::new().active(skel_active).round(skel_round).avatar(true).rows(4).build(cx))
        .child(
            row()
                .flex_wrap()
                .gap(16.0)
                .child(row().gap(6.0).center_y().child(Switch::new("skel-sw-act", skel_active).label("Active 扫光动画").on_change(|st: &mut GalleryState| mutate_demo(st, |d| d.skel_active = !d.skel_active)).build(cx)).child(text("Active").font(theme.font_sm()).color(theme.color_text_secondary)))
                .child(row().gap(6.0).center_y().child(Switch::new("skel-sw-rnd", skel_round).label("Round 圆角段落").on_change(|st: &mut GalleryState| mutate_demo(st, |d| d.skel_round = !d.skel_round)).build(cx)).child(text("Round").font(theme.font_sm()).color(theme.color_text_secondary))),
        );

    let d2 = col()
        .gap(16.0)
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(Switch::new("skel-doc-sw", s.skeleton_loading).checked_children("Skeleton").unchecked_children("Content").label("切换骨架屏与真实内容").on_change(|st: &mut GalleryState| st.skeleton_loading = !st.skeleton_loading).build(cx))
                .child(text("切换骨架屏与真实内容").font(theme.font_sm()).color(theme.color_text_secondary)),
        )
        .child(
            Skeleton::new()
                .loading(s.skeleton_loading)
                .active(true)
                .avatar(true)
                .rows(3)
                .child(
                    col()
                        .gap(6.0)
                        .selection_group(true)
                        .child(text("Ant Design, a design language").font(theme.font_lg_strong()).color(theme.color_text).selectable(true).selection_color(sel))
                        .child(text("We supply a series of design principles, practical patterns and high quality GPU components.").font(theme.font_base()).color(theme.color_text_secondary).selectable(true).selection_color(sel).wrap()),
                )
                .build(cx),
        );

    let sz_key = match el_size { ComponentSize::Small => "Small", ComponentSize::Middle => "Middle", ComponentSize::Large => "Large" };
    let btn_sh_key = match el_btn_shape { SkeletonShape::Default => "Default", SkeletonShape::Round => "Round", SkeletonShape::Circle => "Circle", SkeletonShape::Square => "Square" };
    let av_sh_key = match el_av_shape { SkeletonShape::Square => "Square", _ => "Circle" };
    let d3 = col()
        .gap(16.0)
        .child(
            row()
                .flex_wrap()
                .gap(12.0)
                .center_y()
                .child(SkeletonButton::new().active(el_active).size(el_size).shape(el_btn_shape).block(el_block).build(cx))
                .child(SkeletonAvatar::new().active(el_active).size(el_size).shape(el_av_shape).build(cx))
                .child(SkeletonInput::new().active(el_active).size(el_size).block(el_block).build(cx)),
        )
        .child(
            row()
                .flex_wrap()
                .gap(16.0)
                .center_y()
                .child(SkeletonImage::new().active(el_active).build(cx))
                .child(SkeletonNode::new().active(el_active).child(AntIcon::new(&icons::BAR_CHART).size(36.0).color(theme.color_text_quaternary).build(cx)).build(cx)),
        )
        .child(el().w_full().h(1.0).fill(theme.color_split))
        .child(
            row()
                .flex_wrap()
                .gap(12.0)
                .center_y()
                .child(row().gap(6.0).center_y().child(Switch::new("skel-el-act", el_active).label("Active").on_change(|st: &mut GalleryState| mutate_demo(st, |d| d.skel_el_active = !d.skel_el_active)).build(cx)).child(text("Active").font(theme.font_sm()).color(theme.color_text_secondary)))
                .child(row().gap(6.0).center_y().child(Switch::new("skel-el-blk", el_block).label("Block").on_change(|st: &mut GalleryState| mutate_demo(st, |d| d.skel_el_block = !d.skel_el_block)).build(cx)).child(text("Block").font(theme.font_sm()).color(theme.color_text_secondary)))
                .child(
                    Segmented::new("skel-el-sz", vec![SegmentedOption::new("Small", "Small"), SegmentedOption::new("Middle", "Middle"), SegmentedOption::new("Large", "Large")], sz_key)
                        .size(ComponentSize::Small)
                        .on_change(|st: &mut GalleryState, v, _| mutate_demo(st, |d| d.skel_el_size = match v { "Small" => ComponentSize::Small, "Large" => ComponentSize::Large, _ => ComponentSize::Middle }))
                        .build(cx),
                )
                .child(
                    Segmented::new("skel-el-bsh", vec![SegmentedOption::new("Default", "Default"), SegmentedOption::new("Round", "Round"), SegmentedOption::new("Circle", "Circle"), SegmentedOption::new("Square", "Square")], btn_sh_key)
                        .size(ComponentSize::Small)
                        .on_change(|st: &mut GalleryState, v, _| mutate_demo(st, |d| d.skel_el_btn_shape = match v { "Round" => SkeletonShape::Round, "Circle" => SkeletonShape::Circle, "Square" => SkeletonShape::Square, _ => SkeletonShape::Default }))
                        .build(cx),
                )
                .child(
                    Segmented::new("skel-el-ash", vec![SegmentedOption::new("Circle", "Avatar Circle"), SegmentedOption::new("Square", "Avatar Square")], av_sh_key)
                        .size(ComponentSize::Small)
                        .on_change(|st: &mut GalleryState, v, _| mutate_demo(st, |d| d.skel_el_av_shape = if v == "Square" { SkeletonShape::Square } else { SkeletonShape::Circle }))
                        .build(cx),
                ),
        );

    let mut skel_demos = skeleton_extra_boxes(cx);
    skel_demos.extend([
        CodeBoxSpec::new("skel-complex", "复杂组合、动画与圆角段落", "支持 avatar 头像占位、4 行段落条、active 1.4s GPU 扫光与 round 胶囊圆角。", "Skeleton::new().active(true).round(true).avatar(true).rows(4).build(&theme)", d1),
        CodeBoxSpec::new("skel-sub", "包含子组件切换", "loading(true) 渲染占位骨架，关闭开关后无缝切换为真实正文。", "Skeleton::new().loading(s.loading).avatar(true).rows(3).child(article).build(&theme)", d2),
        CodeBoxSpec::new("skel-element", "按钮 / 头像 / 输入框 / 图像 / 自定义节点", "独立原子骨架组件 SkeletonButton / SkeletonAvatar / SkeletonInput / SkeletonImage / SkeletonNode，实时调节尺寸与形状。", "SkeletonButton::new().active(true).shape(SkeletonShape::Round).build(&theme)\nSkeletonInput::new().active(true).build(&theme)\nSkeletonImage::new().active(true).build(&theme)", d3),
    ]);

    render_doc_page(
        meta, s, cx, true,
        skel_demos,
        vec![
            ApiRow::new("loading / active / round", "显示骨架态 / 1.4s 扫光动画 / 胶囊圆角", "bool", "true / true / false"),
            ApiRow::new("avatar / title / rows", "头像占位 / 标题条 / 段落行数", "bool / bool / usize", "false / true / 3"),
            ApiRow::new("SkeletonButton / Avatar", "独立按钮与头像占位（支持 size / shape / block）", "struct", "Middle / Default"),
            ApiRow::new("SkeletonInput / Image / Node", "独立输入框、图像与自定义节点占位", "struct", "96x96"),
        ],
        vec![
            TokenRow::new("gradientFromColor", "骨架占位条基底色", "Color", "colorFillSecondary"),
            TokenRow::new("titleHeight / paragraphLiHeight", "标题与段落条高度", "f32", "16.0"),
            TokenRow::new("blockRadius", "默认矩形圆角", "f32", "borderRadiusSM (4.0)"),
        ],
    )
}

fn skeleton_extra_boxes(cx: &UiCtx) -> Vec<CodeBoxSpec> {
    let theme = cx.theme();
    let st = read_demo(cx);
    let loading = !st.skel_list_loading;

    let d_basic = Skeleton::new().active(false).rows(3).build(cx);
    let d_active = Skeleton::new().active(true).rows(3).build(cx);
    let d_list = col()
        .gap(12.0)
        .child(
            row().gap(8.0).center_y()
                .child(
                    Switch::new("skel-list-sw", loading)
                        .label("Loading")
                        .on_change(|g: &mut GalleryState| {
                            mutate_demo(g, |d| d.skel_list_loading = !d.skel_list_loading);
                        })
                        .build(cx),
                )
                .child(text("Switch off to show loaded list cards").font(theme.font_sm()).color(theme.color_text_secondary)),
        )
        .children((0..3).map(|i| {
            Skeleton::new()
                .key(format!("skel-list-{i}"))
                .loading(loading)
                .active(true)
                .avatar(true)
                .rows(2)
                .child(
                    col()
                        .padding(8.0)
                        .gap(4.0)
                        .border_sides([0.0, 0.0, 1.0, 0.0], theme.color_split)
                        .child(text(format!("ant design part {}", i + 1)).font(theme.font_lg_strong()).color(theme.color_text))
                        .child(text("Ant Design, a design language for background applications.").font(theme.font_base()).color(theme.color_text_secondary)),
                )
                .build(cx)
        }));

    vec![
        CodeBoxSpec::new("skel-basic", "基本用法", "最简单的占位效果（无动画静态骨架）。", "Skeleton::new().active(false).build(cx)", d_basic),
        CodeBoxSpec::new("skel-active", "动画效果", "显示 1.4s 线性渐变扫光动画（自动遵循 theme.motion 开关）。", "Skeleton::new().active(true).build(cx)", d_active),
        CodeBoxSpec::new("skel-list", "列表骨架切换", "在列表条目中切换骨架占位与实际卡片内容。", "Skeleton::new().loading(loading).avatar(true).child(item).build(cx)", d_list),
    ]
}
