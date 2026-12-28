//! Tier-2 extended vector catalog demos (brand icon sets + extended stroke icons)
//! appended to the unified `Icon 图标` documentation page using the single [`AntIcon`] base.

use antd_rune::icons;
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use rune::{Align, Cursor, Tx, col, el, row, text};

use crate::code_box::CodeBoxSpec;
use crate::docs::{mutate_doc, read_doc};
use crate::state::GalleryState;

#[derive(Clone)]
struct IconBrandState {
    brand_mode: String,     // "Color" | "Mono" | "Avatar"
    brand_category: String, // "All" | "Ai" | "Auth" | "Messaging"
    avatar_shape: String,   // "Circle" | "Square"
    avatar_size: f32,
    stroke_width: String, // "1.5" | "2.0" | "2.5"
    spin_preview: bool,
    show_all_brands: bool,
}

impl Default for IconBrandState {
    fn default() -> Self {
        Self {
            brand_mode: "Color".into(),
            brand_category: "All".into(),
            avatar_shape: "Circle".into(),
            avatar_size: 36.0,
            stroke_width: "2.0".into(),
            spin_preview: false,
            show_all_brands: false,
        }
    }
}

fn brand_const_path(meta: &BrandIconMeta, variant: BrandIconVariant) -> String {
    let base = meta.id.replace('-', "_").to_ascii_uppercase();
    match variant {
        BrandIconVariant::Mono => format!("&icons::{base}_MONO"),
        BrandIconVariant::Color if meta.has_color() => format!("&icons::{base}_COLOR"),
        BrandIconVariant::Color => format!("&icons::{base}_MONO"),
        BrandIconVariant::Inner if meta.has_inner() => format!("&icons::{base}_INNER"),
        BrandIconVariant::Inner => format!("&icons::{base}_MONO"),
    }
}

fn stroke_const_path(icon_name: &str) -> String {
    let base = icon_name
        .trim_start_matches("stroke-extra-")
        .replace('-', "_")
        .to_ascii_uppercase();
    format!("&icons::STROKE_{base}")
}

/// Builds the 3 Tier-2 extended icon showcases appended to `icon_doc.rs`.
pub fn icon_brand_boxes(s: &GalleryState, cx: &UiCtx) -> Vec<CodeBoxSpec> {
    let theme = cx.theme();
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let local: IconBrandState = read_doc(cx, "brand-state");

    let all_brands = icons::brand_icons();
    let ai_count = all_brands
        .iter()
        .filter(|b| b.category == BrandIconCategory::Ai)
        .count();
    let auth_count = all_brands
        .iter()
        .filter(|b| b.category == BrandIconCategory::Auth)
        .count();
    let msg_count = all_brands
        .iter()
        .filter(|b| b.category == BrandIconCategory::Messaging)
        .count();

    let shape = if local.avatar_shape == "Square" {
        IconAvatarShape::Square
    } else {
        IconAvatarShape::Circle
    };
    let stroke_w: f32 = local.stroke_width.parse().unwrap_or(2.0);
    let query = s.brand_icon_search.text.trim().to_ascii_lowercase();

    // 1. Unified `AntIcon` features + live catalog preview (`icon-brand-features`)
    let color_brands: Vec<&'static BrandIconMeta> =
        all_brands.iter().filter(|b| b.has_color()).collect();
    let preview_grad = color_brands.first().copied();
    let preview_color = color_brands.get(1).copied();
    let preview_rot = color_brands.get(2).copied();
    let avatar_samples: Vec<&'static BrandIconMeta> = all_brands.iter().take(12).collect();
    let chip_samples: Vec<&'static BrandIconMeta> = color_brands.iter().take(8).copied().collect();

    let d_features = col()
        .w_full()
        .gap(14.0)
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(10.0)
                .center_y()
                .child(
                    Segmented::new(
                        "icon-brand-stroke-seg",
                        vec![
                            SegmentedOption::new("1.5", "stroke 1.5"),
                            SegmentedOption::new("2.0", "stroke 2.0"),
                            SegmentedOption::new("2.5", "stroke 2.5"),
                        ],
                        local.stroke_width.clone(),
                    )
                    .on_change(|gs: &mut GalleryState, v, _| {
                        mutate_doc::<IconBrandState>(gs, "icon", "brand-state", |st| {
                            st.stroke_width = v.to_owned();
                        });
                    })
                    .build(cx),
                )
                .child(
                    Segmented::new(
                        "icon-brand-av-shape-seg",
                        vec![
                            SegmentedOption::new("Circle", if is_zh { "圆形头像" } else { "Circle" }),
                            SegmentedOption::new("Square", if is_zh { "方形头像" } else { "Square" }),
                        ],
                        local.avatar_shape.clone(),
                    )
                    .on_change(|gs: &mut GalleryState, v, _| {
                        mutate_doc::<IconBrandState>(gs, "icon", "brand-state", |st| {
                            st.avatar_shape = v.to_owned();
                        });
                    })
                    .build(cx),
                )
                .child(
                    Segmented::new(
                        "icon-brand-av-size-seg",
                        vec![
                            SegmentedOption::new("28", "28px"),
                            SegmentedOption::new("36", "36px"),
                            SegmentedOption::new("48", "48px"),
                        ],
                        format!("{:.0}", local.avatar_size),
                    )
                    .on_change(|gs: &mut GalleryState, v, _| {
                        if let Ok(sz) = v.parse::<f32>() {
                            mutate_doc::<IconBrandState>(gs, "icon", "brand-state", |st| {
                                st.avatar_size = sz;
                            });
                        }
                    })
                    .build(cx),
                )
                .child(
                    Button::new(if local.spin_preview {
                        if is_zh { "停止旋转" } else { "Stop Spin" }
                    } else if is_zh {
                        "开启旋转"
                    } else {
                        "Spin"
                    })
                    .key("icon-brand-spin-btn")
                    .size(ComponentSize::Small)
                    .on_press(|gs: &mut GalleryState| {
                        mutate_doc::<IconBrandState>(gs, "icon", "brand-state", |st| {
                            st.spin_preview = !st.spin_preview;
                        });
                    })
                    .build(cx),
                ),
        )
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(20.0)
                .center_y()
                .child(
                    col()
                        .key("ilf-sm")
                        .gap(4.0)
                        .center()
                        .child(
                            AntIcon::new(&icons::STROKE_MCP)
                                .small()
                                .stroke_width(stroke_w)
                                .color(theme.primary.base)
                                .spin(local.spin_preview)
                                .build(cx),
                        )
                        .child(text("Small 14").font(theme.font_sm()).color(theme.color_text_secondary)),
                )
                .child(
                    col()
                        .key("ilf-md")
                        .gap(4.0)
                        .center()
                        .child(
                            AntIcon::new(&icons::STROKE_MCP)
                                .middle()
                                .stroke_width(stroke_w)
                                .color(theme.primary.base)
                                .spin(local.spin_preview)
                                .build(cx),
                        )
                        .child(text("Middle 20").font(theme.font_sm()).color(theme.color_text_secondary)),
                )
                .child(
                    col()
                        .key("ilf-lg")
                        .gap(4.0)
                        .center()
                        .child(
                            AntIcon::new(&icons::STROKE_MCP)
                                .large()
                                .stroke_width(stroke_w)
                                .color(theme.primary.base)
                                .spin(local.spin_preview)
                                .build(cx),
                        )
                        .child(text("Large 24").font(theme.font_sm()).color(theme.color_text_secondary)),
                )
                .children(preview_grad.into_iter().map(|b| {
                    col()
                        .key("ilf-grad")
                        .gap(4.0)
                        .center()
                        .child(
                            AntIcon::brand(b, BrandIconVariant::Color)
                                .size(28.0)
                                .spin(local.spin_preview)
                                .build(cx),
                        )
                        .child(text("Gradient").font(theme.font_sm()).color(theme.color_text_secondary))
                }))
                .children(preview_color.into_iter().map(|b| {
                    col()
                        .key("ilf-color")
                        .gap(4.0)
                        .center()
                        .child(
                            AntIcon::brand(b, BrandIconVariant::Color)
                                .size(28.0)
                                .spin(local.spin_preview)
                                .build(cx),
                        )
                        .child(text("Multicolor").font(theme.font_sm()).color(theme.color_text_secondary))
                }))
                .children(preview_rot.into_iter().map(|b| {
                    col()
                        .key("ilf-rot")
                        .gap(4.0)
                        .center()
                        .child(
                            AntIcon::brand(b, BrandIconVariant::Color)
                                .size(28.0)
                                .rotate(45.0)
                                .build(cx),
                        )
                        .child(text("Rotate 45°").font(theme.font_sm()).color(theme.color_text_secondary))
                })),
        )
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(12.0)
                .center_y()
                .children(avatar_samples.into_iter().map(|b| {
                    col()
                        .key(format!("ilf-av-{}", b.id))
                        .gap(4.0)
                        .center()
                        .child(
                            AntIcon::brand_avatar(b)
                                .size(local.avatar_size)
                                .avatar_shape(shape)
                                .build(cx),
                        )
                        .child(text(b.title).font(theme.font_sm()).color(theme.color_text_tertiary))
                }))
                .child(
                    col()
                        .key("ilf-av-mcp")
                        .gap(4.0)
                        .center()
                        .child(
                            AntIcon::new(&icons::STROKE_MCP)
                                .size(local.avatar_size)
                                .avatar(theme.primary.base)
                                .avatar_shape(shape)
                                .color(hex(0xFFFFFF))
                                .stroke_width(stroke_w)
                                .label("MCP")
                                .build(cx),
                        )
                        .child(text("MCP").font(theme.font_sm()).color(theme.color_text_tertiary)),
                ),
        )
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(8.0)
                .center_y()
                .children(chip_samples.into_iter().map(|meta| {
                    let variant = if meta.has_color() {
                        BrandIconVariant::Color
                    } else {
                        BrandIconVariant::Mono
                    };
                    row()
                        .key(format!("ilf-chip-{}", meta.id))
                        .px(10.0)
                        .h(28.0)
                        .gap(6.0)
                        .center_y()
                        .radius(theme.border_radius)
                        .fill(theme.color_fill_quaternary)
                        .border(1.0, theme.color_border_secondary)
                        .child(AntIcon::brand(meta, variant).size(16.0).build(cx))
                        .child(text(meta.id).font(theme.font_sm()).color(theme.color_text))
                })),
        );

    // 2. Full 382-brand catalog (`icon-brand-catalog`)
    let filtered_brands: Vec<&'static BrandIconMeta> = all_brands
        .iter()
        .filter(|b| match local.brand_category.as_str() {
            "Ai" => b.category == BrandIconCategory::Ai,
            "Auth" => b.category == BrandIconCategory::Auth,
            "Messaging" => b.category == BrandIconCategory::Messaging,
            _ => true,
        })
        .filter(|b| {
            query.is_empty()
                || b.title.to_ascii_lowercase().contains(&query)
                || b.id.contains(&query)
        })
        .collect();
    let matched_len = filtered_brands.len();
    let limit = if local.show_all_brands || !query.is_empty() {
        matched_len
    } else {
        36.min(matched_len)
    };

    let d_brands = col()
        .w_full()
        .gap(12.0)
        .child(
            col()
                .w_full()
                .gap(8.0)
                .child(
                    row()
                        .w_full()
                        .flex_wrap()
                        .justify_between()
                        .center_y()
                        .gap(8.0)
                        .child(
                            Segmented::new(
                                "icon-brand-mode-seg",
                                vec![
                                    SegmentedOption::new("Color", if is_zh { "彩色" } else { "Color" }),
                                    SegmentedOption::new("Mono", if is_zh { "单色" } else { "Mono" }),
                                    SegmentedOption::new("Avatar", if is_zh { "头像" } else { "Avatar" }),
                                ],
                                local.brand_mode.clone(),
                            )
                            .on_change(|gs: &mut GalleryState, v, _| {
                                mutate_doc::<IconBrandState>(gs, "icon", "brand-state", |st| {
                                    st.brand_mode = v.to_owned();
                                });
                            })
                            .build(cx),
                        )
                        .child(
                            Segmented::new(
                                "icon-brand-cat-seg",
                                vec![
                                    SegmentedOption::new("All", format!("{} ({})", if is_zh { "全部" } else { "All" }, all_brands.len())),
                                    SegmentedOption::new("Ai", format!("AI ({ai_count})")),
                                    SegmentedOption::new("Auth", format!("{} ({auth_count})", if is_zh { "认证" } else { "Auth" })),
                                    SegmentedOption::new("Messaging", format!("{} ({msg_count})", if is_zh { "通讯" } else { "IM" })),
                                ],
                                local.brand_category.clone(),
                            )
                            .on_change(|gs: &mut GalleryState, v, _| {
                                mutate_doc::<IconBrandState>(gs, "icon", "brand-state", |st| {
                                    st.brand_category = v.to_owned();
                                });
                            })
                            .build(cx),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .flex_wrap()
                        .center_y()
                        .gap(8.0)
                        .child(
                            Input::new("icon-brand-search", &s.brand_icon_search)
                                .width(220.0)
                                .size(ComponentSize::Small)
                                .allow_clear(true)
                                .prefix(AntIcon::new(&icons::SEARCH).size(12.0).color(theme.color_text_quaternary).build(cx))
                                .placeholder(if is_zh { "搜索品牌..." } else { "Search brands..." })
                                .on_edit(|gs: &mut GalleryState| &mut gs.brand_icon_search)
                                .on_clear(|gs: &mut GalleryState, _| {
                                    gs.brand_icon_search = rune::TextEdit::default();
                                })
                                .build(cx),
                        )
                        .child(
                            Button::new(if local.show_all_brands {
                                if is_zh { "收起" } else { "Collapse" }
                            } else if is_zh {
                                "展开全部"
                            } else {
                                "Expand All"
                            })
                            .key("icon-brand-toggle-all")
                            .size(ComponentSize::Small)
                            .on_press(|gs: &mut GalleryState| {
                                mutate_doc::<IconBrandState>(gs, "icon", "brand-state", |st| {
                                    st.show_all_brands = !st.show_all_brands;
                                });
                            })
                            .build(cx),
                        ),
                ),
        )
        .child(
            text(if is_zh {
                format!("显示 {limit} / {matched_len} 套品牌图标（点击卡片复制 &icons::... 常量）")
            } else {
                format!("Showing {limit} of {matched_len} brands (click a tile to copy &icons::... constant)")
            })
            .font(theme.font_sm())
            .color(theme.color_text_tertiary),
        )
        .child(
            el().w_full()
                .auto_fill_columns(118.0)
                .gaps(10.0, 10.0)
                .instant_changes()
                .instant_entrances()
                .child_exit(rune::Transition::none())
                .transition(rune::Transition::none())
                .frame_motion(rune::Anim::INSTANT)
                .children(
                filtered_brands.into_iter().take(limit).map(|b| {
                    let glyph = match local.brand_mode.as_str() {
                        "Mono" => AntIcon::brand(b, BrandIconVariant::Mono)
                            .size(26.0)
                            .color(theme.color_text)
                            .group_color(theme.primary.base)
                            .build(cx),
                        "Avatar" => AntIcon::brand_avatar(b)
                            .size(32.0)
                            .avatar_shape(shape)
                            .build(cx),
                        _ => AntIcon::brand(b, BrandIconVariant::Color).size(26.0).build(cx),
                    };
                    let snippet = match local.brand_mode.as_str() {
                        "Mono" => brand_const_path(b, BrandIconVariant::Mono),
                        "Avatar" => format!("AntIcon::brand_avatar(icons::find_brand_icon(\"{}\").unwrap())", b.id),
                        _ => brand_const_path(b, BrandIconVariant::Color),
                    };
                    let badge = match local.brand_mode.as_str() {
                        "Color" if !b.has_color() => "Mono",
                        "Avatar" if b.has_inner() => "Inner",
                        _ => match b.category {
                            BrandIconCategory::Ai => "AI",
                            BrandIconCategory::Auth => "Auth",
                            BrandIconCategory::Messaging => "IM",
                        },
                    };
                    col()
                        .key(format!("ilb-{}", b.id))
                        .role("button")
                        .label(b.title)
                        .min_w(0.0)
                        .py(10.0)
                        .px(8.0)
                        .gap(4.0)
                        .center()
                        .radius(theme.border_radius)
                        .fill(theme.color_fill_quaternary)
                        .hover_group_pointer()
                        .hover_fill(theme.primary.bg)
                        .cursor(Cursor::Pointer)
                        .focusable(true)
                        .keyboard_focus_only()
                        .transition(rune::Transition::none())
                        .frame_motion(rune::Anim::INSTANT)
                        .on_press(move |gs: &mut GalleryState, tx: &mut Tx| {
                            tx.copy(snippet.clone());
                            gs.copied_count += 1;
                            gs.feedback.message.success(format!(
                                "{}: {snippet}",
                                if is_zh { "已复制" } else { "Copied" }
                            ));
                        })
                        .child(el().h(32.0).center().child(glyph))
                        .child(
                            text(b.title)
                                .w_full()
                                .align(Align::Center)
                                .font(theme.font_sm())
                                .color(theme.color_text)
                                .truncate(),
                        )
                        .child(
                            text(badge)
                                .font(theme.font_sm())
                                .color(theme.color_text_tertiary),
                        )
                }),
            ),
        );

    // 3. All 37 extended stroke icons (`icon-stroke-extra`)
    let d_stroke = el()
        .w_full()
        .auto_fill_columns(118.0)
        .gaps(10.0, 10.0)
        .instant_changes()
        .instant_entrances()
        .child_exit(rune::Transition::none())
        .transition(rune::Transition::none())
        .frame_motion(rune::Anim::INSTANT)
        .children(
        icons::stroke_extra_icons().iter().map(|(name, ic)| {
            let snippet = stroke_const_path(ic.name);
            col()
                .key(format!("ill-{}", ic.name))
                .role("button")
                .label(*name)
                .min_w(0.0)
                .py(10.0)
                .px(8.0)
                .gap(6.0)
                .center()
                .radius(theme.border_radius)
                .fill(theme.color_fill_quaternary)
                .hover_group_pointer()
                .hover_fill(theme.primary.bg)
                .cursor(Cursor::Pointer)
                .focusable(true)
                .keyboard_focus_only()
                .transition(rune::Transition::none())
                .frame_motion(rune::Anim::INSTANT)
                .on_press(move |gs: &mut GalleryState, tx: &mut Tx| {
                    tx.copy(snippet.clone());
                    gs.copied_count += 1;
                    gs.feedback.message.success(format!(
                        "{}: {snippet}",
                        if is_zh { "已复制" } else { "Copied" }
                    ));
                })
                .child(
                    AntIcon::new(*ic)
                        .size(22.0)
                        .stroke_width(stroke_w)
                        .color(theme.color_text)
                        .group_color(theme.primary.base)
                        .build(cx),
                )
                .child(
                    text(*name)
                        .w_full()
                        .align(Align::Center)
                        .font(theme.font_sm())
                        .color(theme.color_text_secondary)
                        .truncate(),
                )
        }),
    );

    vec![
        CodeBoxSpec::new(
            "icon-brand-features",
            if is_zh { "统一底座特性" } else { "Unified AntIcon" },
            if is_zh {
                "全部扩展图标复用统一的 AntIcon 组件：支持 Small/Middle/Large 预设尺寸、stroke_width 描边缩放、multicolor 渐变保留、Circle/Square 自适应环头像（无描边同心双圆盘），以及官方 find_model_icon / find_provider_icon 模型路由。"
            } else {
                "All extended icons render through the single AntIcon base: size presets, stroke_width scaling, multicolor gradients, anti-aliased Circle/Square avatars, and official find_model_icon / find_provider_icon lookups."
            },
            "AntIcon::brand(meta, BrandIconVariant::Color).size(24.0).build(cx);\nAntIcon::brand_avatar(meta).size(36.0).build(cx);",
            d_features,
        ),
        CodeBoxSpec::new(
            "icon-brand-catalog",
            if is_zh {
                "品牌图标库"
            } else {
                "Brand Icons"
            },
            if is_zh {
                "内置 382 套 AI (360) 与认证/消息 (22) 品牌图标，全部以 &icons::XXX 常量暴露。支持 Color/Mono/Avatar 切换、AI/Auth/IM 分类筛选、关键词搜索与点击复制。"
            } else {
                "Built-in catalog of 382 AI (360) and auth/messaging (22) brand icons, all exposed as &icons::XXX constants with Color/Mono/Avatar modes, category filter, live search, and click-to-copy."
            },
            "AntIcon::brand(icons::find_brand_icon(id).unwrap(), BrandIconVariant::Color).build(cx)",
            d_brands,
        )
        .full_width(true),
        CodeBoxSpec::new(
            "icon-stroke-extra",
            if is_zh { "扩展描边图标" } else { "Stroke Icons" },
            if is_zh {
                "内置 37 个 24×24 描边扩展图标，统一以 &icons::STROKE_* 常量暴露，联动上方 stroke 调节与点击复制。"
            } else {
                "All 37 vendored 24×24 stroke icons exposed as &icons::STROKE_* constants, wired to the stroke selector above and click-to-copy."
            },
            "AntIcon::new(&icons::STROKE_MCP).large().stroke_width(2.0).build(cx)",
            d_stroke,
        )
        .full_width(true),
    ]
}
