//! Dedicated 1:1 Official Ant Design v6 documentation for `Spin`.

use antd_rune::icons;
use antd_rune::prelude::*;
use rune::{El, col, el, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::docs::{mutate_doc, read_doc};
use crate::state::GalleryState;

const SLOT_SLUG: &str = "spin";

#[derive(Clone)]
struct SpinDocState {
    spin_fullscreen: bool,
    spin_percent: f32,
    spin_delay_on: bool,
}

impl Default for SpinDocState {
    fn default() -> Self {
        Self {
            spin_fullscreen: false,
            spin_percent: 65.0,
            spin_delay_on: false,
        }
    }
}

fn read_demo(cx: &UiCtx) -> SpinDocState {
    read_doc(cx, "state")
}

fn mutate_demo(st: &mut GalleryState, f: impl FnOnce(&mut SpinDocState)) {
    mutate_doc::<SpinDocState>(st, SLOT_SLUG, "state", f);
}

pub fn render(
    meta: &ComponentMeta,
    s: &GalleryState,
    cx: &UiCtx,
) -> El {
    let theme = cx.theme();
    let d = read_demo(cx);
    let (fullscreen, spin_pct) = (d.spin_fullscreen, d.spin_percent);

    let d_basic = Spin::new().key("spin-basic-dot").build(cx);

    let d_sizes = row()
        .flex_wrap()
        .gap(16.0)
        .center_y()
        .child(Spin::new().key("spin-sz-sm").size(ComponentSize::Small).build(cx))
        .child(Spin::new().key("spin-sz-md").size(ComponentSize::Middle).build(cx))
        .child(Spin::new().key("spin-sz-lg").size(ComponentSize::Large).build(cx));

    let d_custom = row()
        .flex_wrap()
        .gap(16.0)
        .center_y()
        .child(Spin::new().key("spin-cus-sm").indicator(AntIcon::new(&icons::LOADING).size(14.0).color(theme.primary.base).spin(theme.motion).build(cx)).build(cx))
        .child(Spin::new().key("spin-cus-md").indicator(AntIcon::new(&icons::LOADING).size(20.0).color(theme.primary.base).spin(theme.motion).build(cx)).build(cx))
        .child(Spin::new().key("spin-cus-lg").indicator(AntIcon::new(&icons::LOADING).size(32.0).color(theme.primary.base).spin(theme.motion).build(cx)).build(cx))
        .child(Spin::new().key("spin-cus-48").indicator(AntIcon::new(&icons::LOADING).size(48.0).color(theme.primary.base).spin(theme.motion).build(cx)).build(cx));

    let d2 = col()
        .gap(16.0)
        .child(
            Spin::new()
                .key("spin-nested-wrap")
                .spinning(s.spin_active)
                .content(
                    Alert::new("Alert message title")
                        .info()
                        .description("Further details about the context of this alert.")
                        .build(cx),
                )
                .build(cx),
        )
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(
                    text("Loading state：")
                        .font(theme.font_base())
                        .color(theme.color_text),
                )
                .child(
                    Switch::new("spin-doc-sw", s.spin_active)
                        .label("Loading state")
                        .on_change(|st: &mut GalleryState| st.spin_active = !st.spin_active)
                        .build(cx),
                ),
        );

    let tip_box = || el().w(100.0).h(100.0).radius(4.0).fill(theme.color_fill_quaternary);
    let d_tip = col()
        .gap(16.0)
        .child(
            row()
                .flex_wrap()
                .gap(16.0)
                .child(Spin::new().key("spin-tip-sm").size(ComponentSize::Small).description("Loading").content(tip_box()).build(cx))
                .child(Spin::new().key("spin-tip-md").size(ComponentSize::Middle).description("Loading").content(tip_box()).build(cx))
                .child(Spin::new().key("spin-tip-lg").size(ComponentSize::Large).description("Loading").content(tip_box()).build(cx)),
        )
        .child(
            Spin::new()
                .key("spin-tip-alert")
                .description("Loading...")
                .content(
                    Alert::new("Alert message title")
                        .info()
                        .description("Further details about the context of this alert.")
                        .build(cx),
                )
                .build(cx),
        );

    let d3 = col()
        .gap(14.0)
        .child(
            row()
                .flex_wrap()
                .gap(20.0)
                .center_y()
                .child(Spin::new().size(ComponentSize::Small).percent(spin_pct).build(cx))
                .child(Spin::new().size(ComponentSize::Middle).percent(spin_pct).build(cx))
                .child(Spin::new().size(ComponentSize::Large).percent(spin_pct).build(cx))
                .child(text(format!("{spin_pct:.0}%")).font(theme.font_sm()).color(theme.color_text_secondary)),
        )
        .child(Slider::new("spin-pct-slider", spin_pct).range(0.0, 100.0).step(5.0).on_change(|st: &mut GalleryState, v, _| mutate_demo(st, |d| d.spin_percent = v)).build(cx))
        .child(row().child(Button::new("Show Fullscreen Spin").key("spin-fs-btn").primary().on_press(|st: &mut GalleryState| mutate_demo(st, |d| d.spin_fullscreen = true)).build(cx)));

    Spin::new()
        .key("spin-doc-fullscreen")
        .spinning(fullscreen)
        .size(ComponentSize::Large)
        .tip("Fullscreen Loading... (点击遮罩或按 Escape 关闭)")
        .fullscreen(true)
        .on_close(|st: &mut GalleryState, _| mutate_demo(st, |d| d.spin_fullscreen = false))
        .build(cx);

    let mut spin_demos = vec![
        CodeBoxSpec::new("spin-basic", "基本用法", "一个简单的 loading 状态。", "Spin::new().build(&theme)", d_basic),
        CodeBoxSpec::new("spin-sizes", "各种大小", "小的用于文本加载，默认用于卡片容器级加载，大的用于页面级加载（Small 14px / Middle 20px / Large 32px）。", "Spin::new().size(ComponentSize::Small).build(&theme)\nSpin::new().build(&theme)\nSpin::new().size(ComponentSize::Large).build(&theme)", d_sizes),
        CodeBoxSpec::new("spin-custom-indicator", "自定义指示符", "使用自定义指示符替代默认 4 点加载图形，与官方 LoadingOutlined (1s 线性旋转) 同步。", "Spin::new().indicator(AntIcon::new(&icons::LOADING).spin(true).build(&theme)).build(&theme)", d_custom),
        CodeBoxSpec::new("spin-nested", "卡片加载中", "可以直接把内容内嵌到 Spin 中，将现有容器变为加载状态。", "Spin::new().spinning(s.loading).wrap_content(card, &theme)", d2),
        CodeBoxSpec::new("spin-tip", "自定义描述文案", "使用 description / tip 自定义描述文案，默认配合柔和文字投影直接居中悬浮于半透明遮罩之上。", "Spin::new().description(\"Loading...\").wrap_content(alert, &theme)", d_tip),
        CodeBoxSpec::new("spin-percent", "进度环模式与全屏遮罩 (Fullscreen)", "v5.18 percent 模式支持百分比圆环指示；v5.11 build_fullscreen 挂载全视口暗化加载遮罩（支持 Escape / 点击退出）。", "Spin::new().percent(65.0).size(ComponentSize::Large).build(&theme)\nSpin::new().spinning(open).fullscreen(true).build_fullscreen(&theme, &mut layer);", d3).ribbon("5.18.0"),
    ];
    spin_demos.extend(spin_extra_boxes(cx));

    render_doc_page(
        meta, s, cx, true,
        spin_demos,
        vec![
            ApiRow::new("spinning", "是否为加载中状态", "bool", "true"),
            ApiRow::new("size", "指示器尺寸规格", "ComponentSize (Small | Middle | Large)", "Middle"),
            ApiRow::new("tip / description", "加载描述文案", "Option<String>", "None"),
            ApiRow::new("indicator / percent", "自定义旋转指示符 / 百分比环形进度", "Option<El> / Option<f32>", "None"),
            ApiRow::new("wrap_content / build_fullscreen", "包裹局部内容遮罩 / 全屏遮罩浮层", "fn", "-"),
        ],
        vec![
            TokenRow::new("dotSizeSM", "小号指示器尺寸", "f32", "14.0"),
            TokenRow::new("dotSize", "默认指示器尺寸", "f32", "20.0"),
            TokenRow::new("dotSizeLG", "大号指示器尺寸", "f32", "32.0"),
            TokenRow::new("contentHeight", "嵌套内容默认高度上限", "f32", "400.0"),
        ],
    )
}

// ─────────────────────────────────────────────────────────────────────────────
// 11. Watermark
// ─────────────────────────────────────────────────────────────────────────────

fn spin_extra_boxes(cx: &UiCtx) -> Vec<CodeBoxSpec> {
    let theme = cx.theme();
    let st = read_demo(cx);

    let d_delay = col()
        .gap(12.0)
        .child(
            Spin::new()
                .key("spin-doc-delay")
                .spinning(st.spin_delay_on)
                .delay(500)
                .content(
                    Alert::new("Alert message title")
                        .info()
                        .description("Further details about the context of this alert.")
                        .build(cx),
                )
                .build(cx),
        )
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(
                    Switch::new("spin-delay-sw", st.spin_delay_on)
                        .label("Loading state (500ms debounce)")
                        .on_change(|g: &mut GalleryState| {
                            mutate_demo(g, |d| d.spin_delay_on = !d.spin_delay_on);
                        })
                        .build(cx),
                )
                .child(text("延迟 500ms 显示 Spin，快速关闭可取消闪烁").font(theme.font_sm()).color(theme.color_text_secondary)),
        );

    vec![CodeBoxSpec::new(
        "spin-delay",
        "延迟防抖 (delay = 500ms)",
        "延迟显示 loading 效果。当 spinning 状态在 delay 时间内结束时，不会显示 loading 闪烁。",
        "Spin::new().spinning(s.loading).delay(500).content(alert).build(cx)",
        d_delay,
    )]
}
