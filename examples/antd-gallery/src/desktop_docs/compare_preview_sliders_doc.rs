//! Interactive Desktop Showcase for `CompareSlider` & `PreviewSlider`
//! (`desktop-compare-preview-sliders`).

use antd_rune::desktop::{CompareOrientation, CompareSlider, PreviewSlider};
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use rune::{Color, El, col, el, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::state::GalleryState;

pub fn doc_compare_preview_sliders(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let ds = &s.desktop;

    // 1. Horizontal & Vertical non-reflowing CompareSlider (`dcps-compare`)
    let before_scene = Slot::render(move |scx| {
        let th = scx.theme();
        col()
            .w_full()
            .h_full()
            .pt(40.0)
            .px(18.0)
            .pb(16.0)
            .justify_between()
            .fill(Color::srgb(0x0F172A))
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .child(text("GPU Wireframe / CPU Baseline").font(th.font_strong()).color(Color::WHITE))
                    .child(
                        el().px(8.0)
                            .py(2.0)
                            .radius(th.border_radius_sm)
                            .fill(Color::WHITE.alpha(0.14))
                            .child(text("v1.0 Baseline").font(th.font_sm()).color(Color::WHITE)),
                    ),
            )
            .child(
                row()
                    .gap(12.0)
                    .items_end()
                    .children([44.0, 68.0, 32.0, 82.0, 54.0].into_iter().map(|h| {
                        el().w(36.0)
                            .h(h)
                            .radius(4.0)
                            .fill(Color::srgb(0x334155))
                            .border(1.0, Color::srgb(0x64748B))
                    })),
            )
            .child(
                text(if is_zh { "拖动分割线时此文字绝对固定、不随裁切边界挤压重排" } else { "Static inner geometry — zero reflow while dragging the split curtain" })
                    .font(th.font_sm())
                    .color(Color::srgb(0xCBD5E1)),
            )
    });

    let after_scene = Slot::render(move |scx| {
        let th = scx.theme();
        col()
            .w_full()
            .h_full()
            .pt(40.0)
            .px(18.0)
            .pb(16.0)
            .justify_between()
            .fill(th.primary.bg)
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .child(text("DX12 Shaded + Bloom + AA").font(th.font_strong()).color(th.primary.active))
                    .child(Tag::new("v2.0 Enhanced").color(TagColor::Processing).build(scx)),
            )
            .child(
                row()
                    .gap(12.0)
                    .items_end()
                    .children([44.0, 68.0, 32.0, 82.0, 54.0].into_iter().map(|h| {
                        el().w(36.0)
                            .h(h)
                            .radius(4.0)
                            .fill(th.primary.base)
                    })),
            )
            .child(
                text(if is_zh { "抗锯齿双圆盘拉手支持 Escape 回滚与左右方向键步进" } else { "Anti-aliased concentric handle with Escape rollback & keyboard stepping" })
                    .font(th.font_sm())
                    .color(th.primary.text_active),
            )
    });

    let h_compare = CompareSlider::new("dcps-horizontal", before_scene, after_scene)
        .height(210.0)
        .value(ds.cmp_ratio)
        .on_change::<GalleryState>(|st, r, _| st.desktop.cmp_ratio = r)
        .build(cx);

    let v_compare = CompareSlider::new(
        "dcps-vertical",
        Slot::render(|scx| {
            let th = scx.theme();
            col()
                .w_full()
                .h_full()
                .fill(th.warning.bg)
                .items_center()
                .justify_start()
                .pt(18.0)
                .child(text("Top Layer (Raw)").font(th.font_strong()).color(th.warning.text))
        }),
        Slot::render(|scx| {
            let th = scx.theme();
            col()
                .w_full()
                .h_full()
                .fill(th.success.bg)
                .items_center()
                .justify_end()
                .pb(18.0)
                .child(text("Bottom Layer (Processed)").font(th.font_strong()).color(th.success.text))
        }),
    )
    .orientation(CompareOrientation::Vertical)
    .height(140.0)
    .value(ds.cmp_vertical_ratio)
    .on_change::<GalleryState>(|st, r, _| st.desktop.cmp_vertical_ratio = r)
    .build(cx);

    let d_compare = col()
        .w_full()
        .min_w(0.0)
        .gap(12.0)
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .child(
                    text(format!("{}: {:.0}%", if is_zh { "水平分割比例" } else { "Split Ratio" }, ds.cmp_ratio * 100.0))
                        .font(theme.font_tabular(theme.font_size_sm))
                        .color(theme.color_text_secondary),
                )
                .child(
                    Button::new(if is_zh { "重置 50%" } else { "Reset 50%" })
                        .size(ComponentSize::Small)
                        .on_press(|st: &mut GalleryState| {
                            st.desktop.cmp_ratio = 0.5;
                            st.desktop.cmp_vertical_ratio = 0.42;
                        })
                        .build(cx),
                ),
        )
        .child(h_compare)
        .child(v_compare);

    // 2. PreviewSlider with hover-only live frame preview (`dcps-preview`)
    let hover_txt = match ds.preview_hover {
        Some(v) => format!("{}: {v:.0}s", if is_zh { "悬停候选帧" } else { "Hover Preview" }),
        None => if is_zh { "悬停轨道预览（未提交变更）" } else { "Hover track to preview (value unchanged)" }.into(),
    };
    let preview_slider = PreviewSlider::new("dcps-preview-bar")
        .range(0.0, 120.0)
        .step(1.0)
        .value(ds.preview_val)
        .preview_placement(Placement::Top)
        .preview_slot(move |val, scx| {
            let th = scx.theme();
            col()
                .w(128.0)
                .gap(4.0)
                .items_center()
                .child(
                    el().w_full()
                        .h(54.0)
                        .radius(4.0)
                        .fill(Color::srgb(0x1E293B))
                        .center()
                        .child(
                            text(format!("Frame {:04}", (val * 30.0).round() as i32))
                                .font(th.font_tabular(12.0))
                                .color(Color::WHITE),
                        ),
                )
                .child(
                    text(format!("{val:.0}s / 120s"))
                        .font(th.font_tabular(th.font_size_sm))
                        .color(th.primary.base),
                )
        })
        .on_change::<GalleryState>(|st, v, _| st.desktop.preview_val = v)
        .on_preview_change::<GalleryState>(|st, mv, _| st.desktop.preview_hover = mv)
        .build(cx);

    let d_preview = col()
        .w_full()
        .min_w(0.0)
        .gap(10.0)
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(10.0)
                .items_center()
                .child(Tag::new(format!("{}: {:.0}s", if is_zh { "已提交播放点" } else { "Committed" }, ds.preview_val)).color(TagColor::Processing).build(cx))
                .child(text(hover_txt).font(theme.font_tabular(theme.font_size_sm)).color(theme.color_text_secondary)),
        )
        .child(preview_slider);

    let demos = vec![
        CodeBoxSpec::new(
            "dcps-compare",
            if is_zh { "双层防重排图像对比卷帘" } else { "Horizontal & Vertical CompareSlider" },
            if is_zh {
                "顶层裁剪容器跟随拖动手柄改变可见宽高，内部绑定完整固定尺寸以免子内容在拖动过程重排版；支持水平/垂直方向、Escape 回滚及本地化 Before/After 角标。"
            } else {
                "Clips source overlay cleanly with fixed-size inner content (zero reflow), anti-aliased ConcentricRing handle, Escape rollback, and locale-aware Before/After badges."
            },
            r#"CompareSlider::new("cmp", before_slot, after_slot)
    .orientation(CompareOrientation::Horizontal)
    .height(210.0)
    .value(ratio)
    .on_change::<AppState>(|s, r, _| s.ratio = r)
    .build(cx)"#,
            d_compare,
        ),
        CodeBoxSpec::new(
            "dcps-preview",
            if is_zh { "悬停即时预览滑块 PreviewSlider" } else { "Hover-Preview Slider (Zero Side Effect)" },
            if is_zh {
                "在轨道上移动指针仅在 PopupFrame 浮层计算并渲染候选 PreviewPosition，直到鼠标按下或拖拽提交才修改已提交值。"
            } else {
                "Tracks pointer hover position and renders an anchored PreviewPosition card inside PopupFrame without mutating the committed slider value."
            },
            r#"PreviewSlider::new("scrub")
    .range(0.0, 120.0)
    .value(committed_sec)
    .preview_slot(|sec, cx| preview_card(sec, cx))
    .on_change::<AppState>(|s, v, _| s.committed_sec = v)
    .build(cx)"#,
            d_preview,
        ),
    ];

    let api_rows = vec![
        ApiRow::new("orientation", if is_zh { "分割卷帘方向" } else { "Split axis orientation" }, "CompareOrientation", "Horizontal"),
        ApiRow::new("value / default_value", if is_zh { "分割比例 [0.0, 1.0]" } else { "Split ratio [0.0, 1.0]" }, "f32", "0.5"),
        ApiRow::new("preview_slot", if is_zh { "悬停预览浮窗插槽" } else { "Hover preview popup slot" }, "Fn(f64, &UiCtx) -> El", "-"),
        ApiRow::new("on_preview_change::<S>", if is_zh { "仅悬停候选值回调（不改已提交值）" } else { "Hover candidate callback" }, "Fn(&mut S, Option<f64>, &mut Tx)", "-"),
    ];
    let token_rows = vec![
        TokenRow::new("primary.base", if is_zh { "对比手柄与激活轨道色" } else { "Handle ring & track fill" }, "Color", "colorPrimary"),
        TokenRow::new("color_bg_elevated", if is_zh { "预览浮层背景" } else { "Preview card surface" }, "Color", "colorBgElevated"),
    ];

    render_doc_page(meta, s, cx, false, demos, api_rows, token_rows)
}
