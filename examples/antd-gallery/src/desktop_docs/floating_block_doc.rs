//! Interactive Desktop Showcase for `FloatingBlock` (`desktop-floating-block`),
//! porting HandyControls `FloatingBlockDemo` 1:1 plus rich custom motion demos.

use std::time::Duration;

use antd_rune::desktop::{
    FloatingBlock, FloatingBlockArea, FloatingBlockExt, FloatingEasing,
};
use antd_rune::icons::{self, AntIcon};
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use rune::{Cursor, El, col, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::state::GalleryState;

pub fn doc_floating_block(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let ds = &s.desktop;

    // 1. Exact 1:1 HandyControls `FloatingBlockDemo.xaml` presets (`dfb-handy-presets`)
    let btn_like = Button::icon_only(&icons::HEART_FILLED)
        .key("dfb-btn-like")
        .map_root(|e, _| e.w(180.0))
        .on_press(|st: &mut GalleryState| st.desktop.fb_like_count += 1)
        .build(cx);
    let b_like = FloatingBlock::new(
        "dfb-fb-like",
        Slot::render(|scx| {
            let th = scx.theme();
            AntIcon::new(&icons::HEART_FILLED)
                .size(16.0)
                .color(th.error.base)
                .build(scx)
        }),
    )
    .attach(cx, btn_like);

    let btn_good = Button::new("Good")
        .key("dfb-btn-good")
        .map_root(|e, _| e.w(180.0))
        .on_press(|st: &mut GalleryState| st.desktop.fb_like_count += 1)
        .build(cx);
    let b_good = FloatingBlock::new("dfb-fb-good", "Good").attach(cx, btn_good);

    let btn_diagonal = Button::icon_only(&icons::LIKE)
        .key("dfb-btn-diag")
        .map_root(|e, _| e.w(180.0))
        .on_press(|st: &mut GalleryState| st.desktop.fb_like_count += 1)
        .build(cx);
    let b_diagonal = FloatingBlock::new(
        "dfb-fb-diag",
        Slot::render(|scx| {
            let th = scx.theme();
            AntIcon::new(&icons::LIKE)
                .size(16.0)
                .color(th.primary.base)
                .build(scx)
        }),
    )
    .duration(Duration::from_secs(1))
    .vertical_offset(-20.0)
    .to(50.0, -80.0)
    .attach(cx, btn_diagonal);

    let d_handy = col()
        .w_full()
        .min_w(0.0)
        .gap(12.0)
        .items_center()
        .child(b_like)
        .child(b_good)
        .child(b_diagonal)
        .child(
            row()
                .w_full()
                .flex_wrap()
                .justify_center()
                .gap(8.0)
                .center_y()
                .child(
                    Tag::new(format!(
                        "{}: {}",
                        if is_zh { "已触发次数" } else { "Clicks" },
                        ds.fb_like_count
                    ))
                    .key("dfb-count-tag")
                    .color(TagColor::Processing)
                    .build(cx),
                )
                .child(
                    text(if is_zh {
                        "提示：点击任意按钮，红心或 Good 将在指针释放处上浮并渐隐（保留原按钮波纹与点击回调）。"
                    } else {
                        "Click any button to spawn floating feedback at the pointer while keeping button waves and callbacks."
                    })
                    .font(theme.font_sm())
                    .color(theme.color_text_secondary)
                    .grow(1.0)
                    .min_w(0.0)
                    .wrap(),
                ),
        );

    // 2. Custom Templates, Easing Curves & Clickable Card (`dfb-custom-motion`)
    let btn_plus_one = Button::new(if is_zh { "🔥 点赞 +1" } else { "🔥 Boost +1" })
        .key("dfb-btn-plus")
        .primary()
        .on_press(|st: &mut GalleryState| st.desktop.fb_boost_count += 1)
        .build(cx)
        .with_floating_block(
            cx,
            FloatingBlock::new(
                "dfb-fb-plus",
                Slot::render(|scx| {
                    let th = scx.theme();
                    row()
                        .gap(4.0)
                        .center_y()
                        .px(8.0)
                        .py(2.0)
                        .radius(999.0)
                        .fill(th.primary.bg)
                        .border(1.0, th.primary.border)
                        .child(
                            AntIcon::new(&icons::FIRE)
                                .size(13.0)
                                .color(th.primary.base)
                                .build(scx),
                        )
                        .child(text("+1").font(th.font_strong()).color(th.primary.base))
                }),
            )
            .easing(FloatingEasing::EaseOut)
            .duration_secs(1.2)
            .to(0.0, -72.0)
            .vertical_offset(-14.0),
        );

    let btn_left_drift = Button::new(if is_zh { "左上斜飘 (PowerInOut)" } else { "Drift Up-Left (-60, -90)" })
        .key("dfb-btn-left")
        .build(cx)
        .with_floating_block(
            cx,
            FloatingBlock::new(
                "dfb-fb-left",
                Slot::render(|scx| {
                    let th = scx.theme();
                    row()
                        .px(8.0)
                        .py(2.0)
                        .radius(999.0)
                        .fill(th.warning.bg)
                        .border(1.0, th.warning.border)
                        .child(
                            text("★ Combo!")
                                .font(th.font_strong())
                                .color(th.warning.base),
                        )
                }),
            )
            .easing(FloatingEasing::PowerInOut(2.0))
            .duration_secs(1.4)
            .to(-60.0, -90.0)
            .offset(0.0, -28.0),
        );

    let area_card = FloatingBlockArea::new(
        "dfb-area-card",
        col()
            .w_full()
            .min_w(0.0)
            .padding(16.0)
            .gap(6.0)
            .radius(theme.border_radius_lg)
            .fill(theme.color_fill_alter)
            .border(1.0, theme.color_border_secondary)
            .hover_fill(theme.color_fill_secondary)
            .cursor(Cursor::Pointer)
            .child(
                text(if is_zh {
                    "任意容器区域也可直接包裹 FloatingBlockArea（点击此处飘出徽章）"
                } else {
                    "Any container can use FloatingBlockArea (click anywhere inside to float a chip)"
                })
                .font(theme.font_strong())
                .color(theme.color_text)
                .wrap(),
            )
            .child(
                text(if is_zh {
                    "支持键盘 Tab + Enter 激活（自动从元素中心点生成上浮块），开启减弱动效时自动退化为原地短渐隐。"
                } else {
                    "Supports keyboard Tab + Enter activation (spawns from element center) and respects Reduce Motion."
                })
                .font(theme.font_sm())
                .color(theme.color_text_secondary)
                .wrap(),
            ),
    )
    .content(Slot::render(|scx| {
        Tag::new("Floating!")
            .color(TagColor::Success)
            .build(scx)
    }))
    .duration_secs(1.5)
    .to(24.0, -84.0)
    .build(cx);

    let d_custom = col()
        .w_full()
        .min_w(0.0)
        .gap(12.0)
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(10.0)
                .center_y()
                .child(btn_plus_one)
                .child(btn_left_drift)
                .child(
                    Tag::new(format!(
                        "{}: {}",
                        if is_zh { "连击" } else { "Boosts" },
                        ds.fb_boost_count
                    ))
                    .build(cx),
                ),
        )
        .child(area_card);

    let demos = vec![
        CodeBoxSpec::new(
            "dfb-handy-presets",
            if is_zh { "HandyControls 经典悬浮块预设" } else { "HandyControls Presets" },
            if is_zh {
                "1:1 复刻 HandyControls FloatingBlockDemo：默认 2s 上浮 100px 图标/文本，以及 1s 自定义偏移斜向漂浮。"
            } else {
                "1:1 port of HandyControls FloatingBlockDemo: default 2s -100px icon/text floaters and 1s diagonal offset trajectory."
            },
            r#"FloatingBlock::new("fb-diag", Slot::render(|cx| icon_el(cx)))
    .duration(Duration::from_secs(1))
    .vertical_offset(-20.0)
    .to(50.0, -80.0)
    .attach(cx, button)"#,
            d_handy,
        ),
        CodeBoxSpec::new(
            "dfb-custom-motion",
            if is_zh { "自定义模板、缓动曲线与通用区域" } else { "Custom Slots, Easing & FloatingBlockArea" },
            if is_zh {
                "支持任意 Slot 富内容模板、PowerInOut/EaseOut 等缓动曲线、FloatingBlockExt 链式扩展与无波纹区域包裹。"
            } else {
                "Supports rich Slot templates, PowerInOut/EaseOut easing curves, `.with_floating_block(...)`, and FloatingBlockArea."
            },
            r#"FloatingBlockArea::new("card-fb", card_el)
    .content(Slot::render(|cx| Tag::new("Floating!").build(cx)))
    .to(24.0, -84.0)
    .build(cx)"#,
            d_custom,
        ),
    ];

    let api_rows = vec![
        ApiRow::new("to_x / to_y / to", if is_zh { "相对起点漂移距离 (px)" } else { "Target travel offset" }, "f32", "0.0 / -100.0"),
        ApiRow::new("duration / duration_secs", if is_zh { "漂浮与渐隐总时长" } else { "Animation duration" }, "Duration / f64", "2s"),
        ApiRow::new("horizontal_offset / vertical_offset", if is_zh { "初始生成位置偏移" } else { "Initial spawn offset" }, "f32", "0.0"),
        ApiRow::new("easing", if is_zh { "位移与透明度缓动函数" } else { "Easing curve" }, "FloatingEasing", "PowerInOut(2.0)"),
        ApiRow::new("attach / build_area / tick", if is_zh { "挂载到元素 / 包裹区域 / poll 步进" } else { "Attach / Wrap / Poll tick" }, "El / bool", "-"),
    ];

    let token_rows = vec![
        TokenRow::new("motion", if is_zh { "减弱动效开关（禁用空间位移）" } else { "Reduced-motion flag" }, "bool", "true"),
        TokenRow::new("error.base / primary.base", if is_zh { "示例悬浮徽章强调色" } else { "Demo floater accent colors" }, "Color", "colorError / colorPrimary"),
    ];

    render_doc_page(meta, s, cx, false, demos, api_rows, token_rows)
}
