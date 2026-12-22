//! Dedicated 1:1 Official Ant Design v6 documentation for `Watermark`.

use antd_rune::prelude::*;
use rune::{El, col, el, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::docs::{mutate_doc, read_doc};
use crate::state::GalleryState;

const SLOT_SLUG: &str = "watermark";

#[derive(Clone)]
struct WatermarkDocState {
    wm_rotate: f32,
    wm_opacity: f32,
    wm_font_size: f32,
    wm_gap: f32,
    wm_modal_open: bool,
    wm_drawer_open: bool,
    wm_noinherit_drawer: bool,
}

impl Default for WatermarkDocState {
    fn default() -> Self {
        Self {
            wm_rotate: -22.0,
            wm_opacity: 0.15,
            wm_font_size: 16.0,
            wm_gap: 100.0,
            wm_modal_open: false,
            wm_drawer_open: false,
            wm_noinherit_drawer: false,
        }
    }
}

fn read_demo(cx: &UiCtx) -> WatermarkDocState {
    read_doc(cx, "state")
}

fn mutate_demo(st: &mut GalleryState, f: impl FnOnce(&mut WatermarkDocState)) {
    mutate_doc::<WatermarkDocState>(st, SLOT_SLUG, "state", f);
}

pub fn render(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let d = read_demo(cx);
    let (wm_rot, wm_alpha, wm_fs, wm_gap) = (d.wm_rotate, d.wm_opacity, d.wm_font_size, d.wm_gap);

    let d1 = Watermark::new("Ant Design", el().w_full().h(500.0)).build(cx);

    let d2 = col()
        .gap(14.0)
        .child(
            Row::new()
                .gutter(16.0, 12.0)
                .col(Col::new(6, col().gap(4.0).child(text(format!("Rotate 角度: {wm_rot:.0}°")).font(theme.font_sm()).color(theme.color_text_secondary)).child(Slider::new("wm-sl-rot", wm_rot).range(-90.0, 90.0).step(2.0).on_change(|st: &mut GalleryState, v, _| mutate_demo(st, |d| d.wm_rotate = v)).build(cx))))
                .col(Col::new(6, col().gap(4.0).child(text(format!("Opacity 不透明度: {wm_alpha:.2}")).font(theme.font_sm()).color(theme.color_text_secondary)).child(Slider::new("wm-sl-alpha", wm_alpha * 100.0).range(5.0, 45.0).step(1.0).on_change(|st: &mut GalleryState, v, _| mutate_demo(st, |d| d.wm_opacity = v / 100.0)).build(cx))))
                .col(Col::new(6, col().gap(4.0).child(text(format!("FontSize 字号: {wm_fs:.0}px")).font(theme.font_sm()).color(theme.color_text_secondary)).child(Slider::new("wm-sl-fs", wm_fs).range(12.0, 24.0).step(1.0).on_change(|st: &mut GalleryState, v, _| mutate_demo(st, |d| d.wm_font_size = v)).build(cx))))
                .col(Col::new(6, col().gap(4.0).child(text(format!("Gap 间距: {wm_gap:.0}px")).font(theme.font_sm()).color(theme.color_text_secondary)).child(Slider::new("wm-sl-gap", wm_gap).range(64.0, 160.0).step(8.0).on_change(|st: &mut GalleryState, v, _| mutate_demo(st, |d| d.wm_gap = v)).build(cx))))
                .build(cx),
        )
        .child(
            Watermark::multi_line(
                ["Ant Design", "Confidential"],
                col()
                    .w_full()
                    .h(180.0)
                    .padding(24.0)
                    .gap(8.0)
                    .radius(theme.border_radius_lg)
                    .fill(theme.color_bg_container)
                    .border(1.0, theme.color_border_secondary)
                    .child(text("自定义参数实时预览区").font(theme.font_lg_strong()).color(theme.color_text))
                    .child(text("拖动上方滑块实时调整旋转角度、透明度、字号与平铺间距。").font(theme.font_base()).color(theme.color_text_secondary).wrap()),
            )
            .rotate(wm_rot)
            .opacity(wm_alpha)
            .font_size(wm_fs)
            .gap(wm_gap)
            .build(cx),
        );

    let mut wm_demos = vec![
        CodeBoxSpec::new("wm-basic", "基本水印与多行水印", "默认 -22° 交错排布、裁剪边界且完全指针穿透；支持 multi_line 多行文本印章。", "Watermark::new(\"Ant Design\", box_el).build(cx)\nWatermark::multi_line([\"Ant Design\", \"Happy Working\"], box_el).build(cx)", d1),
        CodeBoxSpec::new("wm-custom", "自定义配置 (角度 / 透明度 / 字号 / 间距)", "实时调节 rotate、opacity、font_size 与 gap 预览水印视觉密度。", "Watermark::multi_line([\"Ant Design\", \"Confidential\"], box_el)\n    .rotate(-22.0).opacity(0.15).font_size(16.0).gap(100.0)\n    .build(cx)", d2),
    ];
    wm_demos.extend(watermark_extra_boxes(cx));

    render_doc_page(
        meta, s, cx, false,
        wm_demos,
        vec![
            ApiRow::new("Watermark::new / multi_line", "单行或多行水印文字内容", "String / IntoIterator<String>", "-"),
            ApiRow::new("rotate / opacity", "倾斜旋转角度（度） / 文字不透明度", "f32 / f32", "-22.0 / 0.15"),
            ApiRow::new("font_size / color", "水印字号 / 自定义前景色", "f32 / Option<Color>", "16.0 / colorText(0.15)"),
            ApiRow::new("gap / gap_xy / offset", "水印横纵间距与左上角偏移", "f32 / (f32, f32)", "100.0 / (20.0, 28.0)"),
        ],
        vec![
            TokenRow::new("rotate", "官方默认倾斜角度", "f32", "-22deg"),
            TokenRow::new("font.color", "默认水印文字颜色", "Color", "rgba(0,0,0,0.15)"),
            TokenRow::new("font.fontSize", "默认水印字号", "f32", "16.0"),
        ],
    )
}

fn watermark_extra_boxes(cx: &UiCtx) -> Vec<CodeBoxSpec> {
    let theme = cx.theme();
    let st = read_demo(cx);

    let d_multi = Watermark::multi_line(
        ["Ant Design", "Happy Working"],
        el().w_full()
            .h(180.0)
            .padding(24.0)
            .radius(theme.border_radius_lg)
            .fill(theme.color_bg_container)
            .border(1.0, theme.color_border_secondary)
            .child(text("Multi-line watermark array.").font(theme.font_base()).color(theme.color_text_secondary)),
    )
    .build(cx);

    let d_img = Watermark::brand_logo(
        130.0,
        30.0,
        el().w_full()
            .h(180.0)
            .padding(24.0)
            .radius(theme.border_radius_lg)
            .fill(theme.color_bg_container)
            .border(1.0, theme.color_border_secondary)
            .child(text("Image logo watermark rendered cleanly offline via IconSource.").font(theme.font_base()).color(theme.color_text_secondary)),
    )
    .opacity(0.28)
    .build(cx);

    let placeholder = || {
        el().w_full()
            .h(300.0)
            .center()
            .fill(theme.color_fill_secondary)
            .child(text("A mock height").font(theme.font_base()).color(theme.color_text))
    };

    let d_portal = col()
        .gap(12.0)
        .child(
            row()
                .flex_wrap()
                .gap(16.0)
                .child(Button::new("Show in Modal").key("wm-portal-mod").primary().on_press(|g: &mut GalleryState| mutate_demo(g, |d| d.wm_modal_open = true)).build(cx))
                .child(Button::new("Show in Drawer").key("wm-portal-drw").primary().on_press(|g: &mut GalleryState| mutate_demo(g, |d| d.wm_drawer_open = true)).build(cx))
                .child(Button::new("Not Show in Drawer").key("wm-portal-nodrw").primary().on_press(|g: &mut GalleryState| mutate_demo(g, |d| d.wm_noinherit_drawer = true)).build(cx)),
        )
        .child(
            Watermark::new("Ant Design", el())
                .key("wm-p-inh")
                .inherit(true)
                .build_scoped(cx, |wcx| {
                    Modal::new("wm-p-dlg", st.wm_modal_open, "Modal", placeholder())
                        .on_ok(|g: &mut GalleryState, _| mutate_demo(g, |d| d.wm_modal_open = false))
                        .on_cancel(|g: &mut GalleryState, _| mutate_demo(g, |d| d.wm_modal_open = false))
                        .build(wcx);
                    Drawer::new("wm-p-drw", st.wm_drawer_open, "Drawer", placeholder())
                        .on_close(|g: &mut GalleryState, _| mutate_demo(g, |d| d.wm_drawer_open = false))
                        .build(wcx);
                    el().w_full().h(0.0)
                }),
        )
        .child(
            Watermark::new("Ant Design", el())
                .key("wm-p-noinh")
                .inherit(false)
                .build_scoped(cx, |wcx| {
                    Drawer::new("wm-p-nodrw", st.wm_noinherit_drawer, "Drawer", placeholder())
                        .on_close(|g: &mut GalleryState, _| mutate_demo(g, |d| d.wm_noinherit_drawer = false))
                        .build(wcx);
                    el().w_full().h(0.0)
                }),
        );

    vec![
        CodeBoxSpec::new("wm-multi-line", "多行水印", "通过 multi_line 构造多行文本印章。", "Watermark::multi_line([\"Ant Design\", \"Happy Working\"], box).build(cx)", d_multi),
        CodeBoxSpec::new("wm-image", "图片水印", "使用 brand_logo / with_image 渲染矢量图形水印。", "Watermark::brand_logo(130.0, 30.0, box).build(cx)", d_img),
        CodeBoxSpec::new("wm-portal", "弹窗/抽屉水印继承 (inherit)", "build_scoped 默认将水印透传至内部打开的 Modal / Drawer（inherit(false) 可关闭）。", "Watermark::new(\"Ant\", el()).inherit(true).build_scoped(cx, |wcx| { ... })", d_portal),
    ]
}
