//! Dedicated 1:1 Official Ant Design v6 documentation for `Divider`.

use antd_rune::prelude::*;
use rune::{El, col, row};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::state::GalleryState;

pub fn render(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let para = "Lorem ipsum dolor sit amet, consectetur adipiscing elit. Sed nonne merninisti licere mihi ista probare, quae sunt a te dicta? Refert tamen, quo modo.";

    // 1. Horizontal (solid + dashed)
    let d_horiz = col()
        .w_full()
        .child(Paragraph::new(para).build(cx))
        .child(Divider::new().key("div-h-solid").build(cx))
        .child(Paragraph::new(para).build(cx))
        .child(Divider::new().key("div-h-dashed").dashed(true).build(cx))
        .child(Paragraph::new(para).build(cx));

    // 2. With text & orientationMargin
    let d_text = col()
        .w_full()
        .child(Paragraph::new(para).build(cx))
        .child(Divider::new().key("div-t-center").text("Text").build(cx))
        .child(Paragraph::new(para).build(cx))
        .child(Divider::new().key("div-t-left").orientation(DividerOrientation::Left).text("Left Text").build(cx))
        .child(Paragraph::new(para).build(cx))
        .child(Divider::new().key("div-t-right").orientation(DividerOrientation::Right).text("Right Text").build(cx))
        .child(Paragraph::new(para).build(cx))
        .child(Divider::new().key("div-t-m0").orientation(DividerOrientation::Left).orientation_margin(0.0).text("Left Text margin with 0").build(cx))
        .child(Paragraph::new(para).build(cx))
        .child(Divider::new().key("div-t-r50").orientation(DividerOrientation::Right).orientation_margin(50.0).text("Right Text margin with 50px").build(cx))
        .child(Paragraph::new(para).build(cx));

    // 3. Size (v5.25.0: small / medium / large)
    let d_size = col()
        .w_full()
        .child(Paragraph::new(para).build(cx))
        .child(Divider::new().key("div-sz-sm").size(ComponentSize::Small).build(cx))
        .child(Paragraph::new(para).build(cx))
        .child(Divider::new().key("div-sz-md").size(ComponentSize::Middle).build(cx))
        .child(Paragraph::new(para).build(cx))
        .child(Divider::new().key("div-sz-lg").size(ComponentSize::Large).build(cx))
        .child(Paragraph::new(para).build(cx));

    // 4. Plain text style
    let d_plain = col()
        .w_full()
        .child(Paragraph::new(para).build(cx))
        .child(Divider::new().plain(true).text("Text").build(cx))
        .child(Paragraph::new(para).build(cx))
        .child(Divider::new().orientation(DividerOrientation::Left).plain(true).text("Left Text").build(cx))
        .child(Paragraph::new(para).build(cx))
        .child(Divider::new().orientation(DividerOrientation::Right).plain(true).text("Right Text").build(cx))
        .child(Paragraph::new(para).build(cx));

    // 5. Variant (v5.20.0: solid / dotted / dashed with custom borderColor)
    let green = hex(0x7CB305);
    let d_variant = col()
        .w_full()
        .child(Paragraph::new(para).build(cx))
        .child(Divider::new().key("div-v-solid").variant(DividerVariant::Solid).color(green).text("Solid").build(cx))
        .child(Paragraph::new(para).build(cx))
        .child(Divider::new().key("div-v-dotted").variant(DividerVariant::Dotted).color(green).text("Dotted").build(cx))
        .child(Paragraph::new(para).build(cx))
        .child(Divider::new().key("div-v-dashed").variant(DividerVariant::Dashed).color(green).text("Dashed").build(cx))
        .child(Paragraph::new(para).build(cx));

    // 6. Vertical inline divider
    let d_vert = row()
        .center_y()
        .child(Text::new("Text").build(cx))
        .child(Divider::vertical().build(cx))
        .child(Link::new("Link").key("div-v-lnk1").on_press(|st: &mut GalleryState| st.feedback.message.info("Clicked Link 1")).build(cx))
        .child(Divider::vertical().build(cx))
        .child(Link::new("Link").key("div-v-lnk2").on_press(|st: &mut GalleryState| st.feedback.message.info("Clicked Link 2")).build(cx));

    render_doc_page(
        meta,
        s,
        cx,
        true,
        vec![
            CodeBoxSpec::new("div-horiz", "水平分割线", "默认为水平实线分割线，开启 dashed(true) 切换为虚线样式。", "Divider::new().build(&theme)\nDivider::new().dashed(true).build(&theme)", d_horiz),
            CodeBoxSpec::new("div-text", "带文字的分割线", "分割线中带有文字，支持 Left / Center / Right 方位以及 orientation_margin 精确边缘距离。", "Divider::new().orientation(DividerOrientation::Left).orientation_margin(0.0).text(\"Left\").build(&theme)", d_text),
            CodeBoxSpec::new("div-size", "设置分割线的间距大小", "通过 size(ComponentSize::{Small, Middle, Large}) 分别设置 8px / 16px / 24px 纵向间距。", "Divider::new().size(ComponentSize::Small).build(&theme)", d_size).ribbon("5.25.0"),
            CodeBoxSpec::new("div-plain", "分割文字使用正文样式", "开启 plain(true) 使分割线内的文字呈现普通正文 14px / 400 字重。", "Divider::new().plain(true).text(\"Plain Text\").build(&theme)", d_plain),
            CodeBoxSpec::new("div-variant", "变体 (Solid / Dotted / Dashed)", "支持 Solid 实线、Dotted 点线与 Dashed 虚线变体，并支持 .color(...) 自定义描边色。", "Divider::new().variant(DividerVariant::Dotted).color(hex(0x7CB305)).text(\"Dotted\").build(&theme)", d_variant).ribbon("5.20.0"),
            CodeBoxSpec::new("div-vert", "垂直分割线", "使用 Divider::vertical() 设置为行内垂直分割线，适用于表格操作列。", "Divider::vertical().build(&theme)", d_vert),
        ],
        vec![
            ApiRow::new("orientation / title_placement", "嵌套标题位置", "DividerOrientation (Left | Center | Right)", "Center"),
            ApiRow::new("orientation_margin", "标题距最近左右边界的像素宽度（0 隐藏该侧线条）", "Option<f32>", "None (5%)"),
            ApiRow::new("variant", "分割线变体（实线、虚线、点线）(5.20.0)", "DividerVariant (Solid | Dashed | Dotted)", "Solid"),
            ApiRow::new("size", "水平分割线纵向间距大小 (5.25.0)", "Option<ComponentSize>", "Middle"),
            ApiRow::new("dashed / plain", "是否虚线 / 文字是否使用正文样式", "bool", "false"),
            ApiRow::new("color", "自定义分割线描边颜色", "Option<Color>", "theme.color_split"),
        ],
        vec![
            TokenRow::new("color_split", "分割线描边颜色", "Color", "rgba(5,5,5,0.06)"),
            TokenRow::new("margin_xs / margin / margin_lg", "Small / Middle / Large 纵向外边距", "f32", "8 / 16 / 24"),
            TokenRow::new("font_size_lg", "非 plain 嵌入标题字号", "f32", "16.0"),
        ],
    )
}
