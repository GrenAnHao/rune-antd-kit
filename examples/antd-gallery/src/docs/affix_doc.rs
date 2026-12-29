//! Dedicated 1:1 Official Ant Design v6.7.3 `Affix 固钉` documentation page.

use antd_rune::other::affix::{Affix, AffixPart};
use antd_rune::prelude::*;
use rune::{El, ScrollSpec, col, el, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::docs::{mutate_doc, read_doc};
use crate::state::GalleryState;

#[derive(Clone)]
struct AffixDocState {
    offset_top: f32,
    offset_bottom: f32,
    on_change_affixed: bool,
    change_count: usize,
}

impl Default for AffixDocState {
    fn default() -> Self {
        Self {
            offset_top: 100.0,
            offset_bottom: 100.0,
            on_change_affixed: false,
            change_count: 0,
        }
    }
}

pub fn render(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    doc_affix(meta, s, cx)
}

pub fn doc_affix(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let st: AffixDocState = read_doc(cx, "state");

    // 1. Basic (`demo/basic.tsx`) — real page-viewport scroll pinning for both top and bottom
    let ruler_ticks = col()
        .w_full()
        .h(480.0)
        .justify_between()
        .px(12.0)
        .py(8.0)
        .radius(theme.border_radius_sm)
        .border(1.0, theme.color_border_secondary)
        .fill(theme.color_fill_quaternary)
        .children([0, 120, 240, 360, 480].into_iter().map(|y| {
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    text(format!("+{y}px"))
                        .font(theme.font_tabular(12.0))
                        .color(theme.color_text_tertiary),
                )
                .child(el().grow(1.0).min_w(0.0).h(1.0).fill(theme.color_split))
        }));

    let d_basic = col()
        .w_full()
        .items_start()
        .gap(12.0)
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(8.0)
                .center_y()
                .child(
                    Tag::new(format!("offsetTop: {:.0}px", st.offset_top))
                        .preset(PresetColor::Blue)
                        .build(cx),
                )
                .child(
                    Tag::new(format!("offsetBottom: {:.0}px", st.offset_bottom))
                        .color(TagColor::Default)
                        .build(cx),
                ),
        )
        .child(
            Affix::new(
                Button::new("Affix top")
                    .key("aff-doc-btn")
                    .primary()
                    .on_press(|gs: &mut GalleryState| {
                        mutate_doc::<AffixDocState>(gs, "affix", "state", |a| {
                            a.offset_top += 10.0;
                        });
                    })
                    .build(cx),
            )
            .key("affix-doc-basic")
            .offset_top(st.offset_top)
            .build(cx),
        )
        .child(ruler_ticks)
        .child(
            row().w_full().justify_end().child(
                Affix::new(
                    Button::new("Affix bottom")
                        .key("aff-bot-btn")
                        .primary()
                        .on_press(|gs: &mut GalleryState| {
                            mutate_doc::<AffixDocState>(gs, "affix", "state", |a| {
                                a.offset_bottom += 10.0;
                            });
                        })
                        .build(cx),
                )
                .key("affix-doc-bottom")
                .offset_bottom(st.offset_bottom)
                .build(cx),
            ),
        );

    // 2. OnChange (`demo/on-change.tsx`) — real scroll threshold transition callbacks
    let mut parts = PartModifiers::default();
    parts.push_part(AffixPart::Root, |e, t| e.radius(t.border_radius));
    let d_on_change = col()
        .w_full()
        .items_start()
        .gap(12.0)
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(8.0)
                .center_y()
                .child(
                    Tag::new(format!("Affixed: {}", st.on_change_affixed))
                        .preset(if st.on_change_affixed {
                            PresetColor::Green
                        } else {
                            PresetColor::Blue
                        })
                        .build(cx),
                )
                .child(
                    Tag::new(format!("onChange calls: {}", st.change_count))
                        .color(TagColor::Default)
                        .build(cx),
                ),
        )
        .child(
            row().w_full().justify_end().child(
                Affix::new(
                    Button::new("120px to affix top")
                        .key("aff-onchange-btn")
                        .build(cx),
                )
                .key("affix-doc-onchange")
                .offset_top(120.0)
                .on_change(|gs: &mut GalleryState, affixed, tx| {
                    mutate_doc::<AffixDocState>(gs, "affix", "state", |a| {
                        a.on_change_affixed = affixed;
                        a.change_count += 1;
                    });
                    gs.feedback.message.push_timed(
                        NoticeKind::Info,
                        format!("Affix onChange({affixed})"),
                        tx,
                    );
                })
                .parts(parts)
                .build(cx),
            ),
        );

    // 3. Target (`demo/target.tsx`) — real custom scrollable container with clipped sticky button
    let target_border = hex(0x1677FF);
    let target_track = el()
        .w_full()
        .h(1000.0)
        .children((1..=9).map(|i| {
            let py = (i * 100) as f32;
            row()
                .pin(Some(12.0), Some(py), Some(12.0), None)
                .gap(10.0)
                .center_y()
                .child(
                    text(format!("Line {py:.0}px"))
                        .font(theme.font_tabular(12.0))
                        .color(theme.color_text_secondary),
                )
                .child(el().grow(1.0).min_w(0.0).h(1.0).fill(theme.color_split))
        }))
        .child(
            col()
                .w_full()
                .items_start()
                .pt(36.0)
                .px(12.0)
                .child(
                    Affix::new(
                        Button::new("Fixed at the top of container")
                            .key("aff-tgt-btn")
                            .primary()
                            .build(cx),
                    )
                    .key("affix-doc-target")
                    .target("affix-demo-target")
                    .offset_top(0.0)
                    .build(cx),
                ),
        );

    let d_target = col().w_full().gap(10.0).child(
        el().w_full()
            .padding(1.0)
            .border(1.0, target_border)
            .fill(theme.color_bg_layout)
            .child(Affix::bind_target(
                cx,
                "affix-demo-target",
                col()
                    .key("affix-demo-target-box")
                    .w_full()
                    .h(158.0)
                    .clip_rounded(0.0)
                    .scroll(ScrollSpec { stick_bottom: false })
                    .child(target_track),
            )),
    );

    let demos = vec![
        CodeBoxSpec::new(
            "affix-basic",
            "基本 (basic)",
            "滚动页面时自动将元素钉在距顶部或底部指定偏移处；点击按钮可实时增加偏移量。",
            "Affix::new(btn).key(\"top\").offset_top(offset).build(cx)",
            d_basic,
        ),
        CodeBoxSpec::new(
            "affix-target",
            "滚动容器 (target)",
            "通过 Affix::bind_target 与 .target(...) 将固钉限定在自定义可滚动容器内并严格裁剪。",
            "Affix::bind_target(cx, \"box\", scroll.child(Affix::new(btn).target(\"box\").build(cx)))",
            d_target,
        ),
        CodeBoxSpec::new(
            "affix-on-change",
            "固定状态改变的回调 (on-change)",
            "滚动跨越 offset_top (120px) 阈值时自动触发 on_change 状态切换通知。",
            "Affix::new(btn).key(\"cb\").offset_top(120.0).on_change(|s, affixed, tx| ...).build(cx)",
            d_on_change,
        ),
    ];

    let apis = vec![
        ApiRow::new("offset_top / offset_bottom", "距滚动容器顶部或底部的触发偏移量", "Option<f32>", "Some(0.0) / None"),
        ApiRow::new("target", "绑定自定义滚动容器键名（配合 Affix::bind_target）", "Option<String>", "None"),
        ApiRow::new("bind_viewport / bind_target", "注册页面默认或自定义滚动视口", "fn(&UiCtx, ..., El) -> El", "-"),
        ApiRow::new("affixed / scroll_offset", "受控指定激活态或手动传入滚动偏移量", "Option<bool> / Option<f32>", "None"),
        ApiRow::new("elevate", "固钉时是否附加浮层背景、分割线与阴影", "Option<bool>", "live: false / controlled: true"),
        ApiRow::new("z_index", "固钉激活时提升的绘制层级（zIndexPopup）", "i16", "20"),
        ApiRow::new("on_change", "固定状态真实切换时的回调函数", "Fn(&mut S, bool, &mut Tx)", "None"),
        ApiRow::new("parts", "语义子部件样式注入", "PartModifiers<AffixPart>", "Default"),
    ];

    let tokens = vec![
        TokenRow::new("color_bg_elevated", "受控或 elevate(true) 固钉容器表面色", "Color", "#FFFFFF"),
        TokenRow::new("box_shadow_tertiary", "受控或 elevate(true) 悬浮层三级阴影", "Vec<Shadow>", "boxShadowTertiary"),
    ];

    render_doc_page(meta, s, cx, true, demos, apis, tokens)
}
