//! Dedicated 1:1 Official Ant Design v6.7.3 `BorderBeam 边框流光` documentation page.

use antd_rune::other::border_beam::{BorderBeam, BorderBeamItem, BorderBeamPart};
use antd_rune::prelude::*;
use rune::{Color, El, col, el, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::docs::{mutate_doc, read_doc};
use crate::state::GalleryState;

#[derive(Clone, Default)]
struct BeamDocState {
    preset_key: usize,
}

struct BeamPreset {
    name: &'static str,
    usage: &'static str,
    description: &'static str,
    stops: [(f32, u32, &'static str); 3],
}

const COLOR_PRESETS: [BeamPreset; 6] = [
    BeamPreset {
        name: "Ocean",
        usage: "Dashboard",
        description: "A calm blue-green accent that works well for data views and cloud tooling.",
        stops: [
            (0.0, 0x1677ff, "#1677ff"),
            (52.0, 0x36cfc9, "#36cfc9"),
            (100.0, 0x95de64, "#95de64"),
        ],
    },
    BeamPreset {
        name: "Sunset",
        usage: "Upgrade",
        description: "A warm highlight for upgrade prompts, featured cards, and marketing blocks.",
        stops: [
            (0.0, 0xff7a45, "#ff7a45"),
            (49.0, 0xff4d4f, "#ff4d4f"),
            (100.0, 0xff85c0, "#ff85c0"),
        ],
    },
    BeamPreset {
        name: "Aurora",
        usage: "AI",
        description: "A vivid cool-toned beam suited for AI assistants, copilots, and automation panels.",
        stops: [
            (0.0, 0x7c3aed, "#7c3aed"),
            (57.0, 0x06b6d4, "#06b6d4"),
            (100.0, 0x67e8f9, "#67e8f9"),
        ],
    },
    BeamPreset {
        name: "Forest",
        usage: "Recommendation",
        description: "A bright natural palette that feels good on recommendation and growth-oriented cards.",
        stops: [
            (0.0, 0x22c55e, "#22c55e"),
            (54.0, 0xa3e635, "#a3e635"),
            (100.0, 0xfacc15, "#facc15"),
        ],
    },
    BeamPreset {
        name: "Ember",
        usage: "Alert",
        description: "A high-energy warm gradient for important alerts, launch cards, and hot paths.",
        stops: [
            (0.0, 0xfa541c, "#fa541c"),
            (46.0, 0xff7875, "#ff7875"),
            (100.0, 0xffd666, "#ffd666"),
        ],
    },
    BeamPreset {
        name: "Nebula",
        usage: "Labs",
        description: "A cool purple-pink mix that fits experimental modules and product lab surfaces.",
        stops: [
            (0.0, 0x2f54eb, "#2f54eb"),
            (44.0, 0x722ed1, "#722ed1"),
            (100.0, 0xff85c0, "#ff85c0"),
        ],
    },
];

pub fn render(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    doc_border_beam(meta, s, cx)
}

pub fn doc_border_beam(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let st: BeamDocState = read_doc(cx, "state");

    // 1. Basic (`demo/basic.tsx`)
    let d_basic = el().w_full().max_w(360.0).child(
        BorderBeam::new(
            Card::new()
                .key("bb-doc-basic-c")
                .title("Workspace overview")
                .child(
                    text("Review task status, deployment health, and recent automation activity in one panel.")
                        .font(theme.font_base())
                        .color(theme.color_text)
                        .wrap(),
                )
                .build(cx),
        )
        .key("bb-doc-basic")
        .build(cx),
    );

    // 2. Hover (`demo/hover.tsx`)
    let d_hover = el().w_full().max_w(360.0).child(
        BorderBeam::new(
            Card::new()
                .key("bb-doc-hover-c")
                .title("Hover over the card")
                .child(
                    text("The border beam appears when the pointer moves over this card.")
                        .font(theme.font_base())
                        .color(theme.color_text)
                        .wrap(),
                )
                .build(cx),
        )
        .key("bb-hover")
        .hover_only(true)
        .build(cx),
    );

    // 3. Count & Items (`demo/count.tsx`)
    let d_count = col()
        .w_full()
        .gap(16.0)
        .child(
            BorderBeam::new(
                Card::new()
                    .key("bb-doc-cnt3-c")
                    .title("Multiple beams")
                    .child(
                        text("Set count to distribute multiple beams evenly around the container border.")
                            .font(theme.font_base())
                            .color(theme.color_text)
                            .wrap(),
                    )
                    .build(cx),
            )
            .key("bb-doc-cnt3")
            .count(3)
            .build(cx),
        )
        .child(
            BorderBeam::new(
                Card::new()
                    .key("bb-doc-items-c")
                    .title("Configured beams")
                    .child(
                        text("Use items to customize the color and size of each beam.")
                            .font(theme.font_base())
                            .color(theme.color_text)
                            .wrap(),
                    )
                    .build(cx),
            )
            .key("bb-doc-items")
            .items(vec![
                BorderBeamItem::new(hex(0x1677FF)).size(48.0),
                BorderBeamItem::new(hex(0x52C41A)).size(72.0),
            ])
            .build(cx),
        );

    // 4. Custom Container (`demo/custom-container.tsx`)
    let d_custom_container = el().w_full().max_w(420.0).child(
        BorderBeam::new(
            col()
                .w_full()
                .padding(24.0)
                .radius(theme.border_radius_lg)
                .fill(theme.color_bg_container)
                .border(1.0, theme.color_border_secondary)
                .child(
                    col().w_full().min_h(160.0).child(
                        text("Review task status, deployment health, and recent automation activity in one custom container.")
                            .font(theme.font_base())
                            .color(theme.color_text)
                            .wrap(),
                    ),
                ),
        )
        .key("bb-doc-custom-cont")
        .build(cx),
    );

    // 5. Customized Color Presets (`demo/customized-color.tsx`)
    let p_idx = st.preset_key % COLOR_PRESETS.len();
    let preset = &COLOR_PRESETS[p_idx];
    let p_stops: Vec<(f32, Color)> = preset
        .stops
        .iter()
        .map(|&(pct, hx, _)| (pct, hex(hx)))
        .collect();
    let stop_tags = row()
        .w_full()
        .gap(8.0)
        .flex_wrap()
        .children(preset.stops.iter().map(|&(pct, hx, hex_str)| {
            Tag::new(format!("{hex_str} · {pct:.0}%"))
                .color(TagColor::Custom(hex(hx)))
                .variant(TagVariant::Filled)
                .build(cx)
        }));
    let d_customized_color = col()
        .w_full()
        .max_w(480.0)
        .gap(16.0)
        .child(
            Segmented::new(
                "bb-doc-col-seg",
                COLOR_PRESETS
                    .iter()
                    .enumerate()
                    .map(|(i, p)| SegmentedOption::new(i.to_string(), p.name))
                    .collect(),
                p_idx.to_string(),
            )
            .block(true)
            .on_change(|gs: &mut GalleryState, val, _| {
                if let Ok(i) = val.parse::<usize>() {
                    mutate_doc::<BeamDocState>(gs, "border-beam", "state", |d| d.preset_key = i);
                }
            })
            .build(cx),
        )
        .child(
            BorderBeam::new(
                Card::new()
                    .key("bb-doc-preset-c")
                    .title(preset.name)
                    .extra(Tag::new(preset.usage).variant(TagVariant::Filled).build(cx))
                    .child(
                        col()
                            .w_full()
                            .gap(16.0)
                            .child(
                                text(preset.description)
                                    .font(theme.font_base())
                                    .color(theme.color_text_secondary)
                                    .wrap(),
                            )
                            .child(stop_tags)
                            .child(
                                text("Stop positions use the public 0-100 input range.")
                                    .font(theme.font_base())
                                    .color(theme.color_text_secondary)
                                    .wrap(),
                            ),
                    )
                    .build(cx),
            )
            .key("bb-doc-preset")
            .color_stops(p_stops)
            .build(cx),
        );

    // 6. Duration (`demo/duration.tsx`)
    let durations = [
        ("Fast", 3.0, "A quick loop for temporary highlights and active modules."),
        ("Default", 6.0, "The original pacing for most emphasized containers."),
        ("Slow", 12.0, "A calmer loop for persistent panels and ambient surfaces."),
    ];
    let d_duration = row()
        .w_full()
        .gap(16.0)
        .flex_wrap()
        .children(durations.into_iter().map(|(name, secs, desc)| {
            el().w(220.0).child(
                BorderBeam::new(
                    Card::new()
                        .key(format!("bb-dur-c-{name}"))
                        .title(name)
                        .extra(Tag::new(format!("{secs:.0}s")).variant(TagVariant::Filled).build(cx))
                        .child(
                            text(desc)
                                .font(theme.font_base())
                                .color(theme.color_text_secondary)
                                .wrap(),
                        )
                        .build(cx),
                )
                .key(format!("bb-dur-{name}"))
                .duration(secs)
                .build(cx),
            )
        }));

    // 7. Size (`demo/size.tsx`)
    let size_card = |key: &str, title: &str, px_val: f32, body_h: f32, desc: &str| {
        BorderBeam::new(
            Card::new()
                .key(format!("{key}-c"))
                .title(title)
                .extra(Tag::new(format!("{px_val:.0}px")).variant(TagVariant::Filled).build(cx))
                .parts(
                    PartModifiers::new()
                        .map_part(CardPart::Body, move |e, _| e.min_h(body_h).justify_center()),
                )
                .child(
                    text(desc)
                        .font(theme.font_base())
                        .color(theme.color_text_secondary)
                        .wrap(),
                )
                .build(cx),
        )
        .key(key)
        .size(px_val)
        .build(cx)
    };
    let c_default = size_card(
        "bb-sz-default",
        "Default",
        100.0,
        112.0,
        "Uses the default 100px visible beam segment.",
    );
    let c_compact = size_card(
        "bb-sz-compact",
        "Compact",
        56.0,
        112.0,
        "Keeps the highlight shorter for dense card groups.",
    );
    let c_extended = size_card(
        "bb-sz-extended",
        "Extended",
        160.0,
        192.0,
        "Creates a longer highlight for wider feature panels.",
    );
    let top_row = if theme.screens().sm {
        row()
            .w_full()
            .gap(32.0)
            .child(el().grow(1.0).min_w(0.0).child(c_default))
            .child(el().grow(1.0).min_w(0.0).child(c_compact))
    } else {
        col().w_full().gap(32.0).child(c_default).child(c_compact)
    };
    let d_size = col()
        .w_full()
        .max_w(960.0)
        .gap(32.0)
        .child(top_row)
        .child(c_extended);

    // 8. LineWidth (`demo/line-width.tsx`)
    let d_line_width = el().w_full().max_w(360.0).child(
        BorderBeam::new(
            Card::new()
                .key("bb-lw-c")
                .title("Custom line width")
                .parts(
                    PartModifiers::new()
                        .map_root(|e, t| e.border(2.0, t.color_border_secondary)),
                )
                .child(
                    text("Set lineWidth to match the border width of this container.")
                        .font(theme.font_base())
                        .color(theme.color_text)
                        .wrap(),
                )
                .build(cx),
        )
        .key("bb-lw")
        .line_width(2.0)
        .build(cx),
    );

    // 9. Non-Uniform Radius (`demo/non-uniform-radius.tsx`)
    let d_non_uniform = el().w_full().max_w(360.0).child(
        BorderBeam::new(
            Card::new()
                .key("bb-nonuni-c")
                .title("Activity stream")
                .parts(PartModifiers::new().map_root(|e, _| {
                    e.corners([20.0, 20.0, 0.0, 0.0])
                        .clip_corners([20.0, 20.0, 0.0, 0.0])
                }))
                .child(
                    col()
                        .w_full()
                        .gap(16.0)
                        .child(
                            text("Use a multi-value `borderRadius` like `20px 20px 0 0` to keep the beam aligned with non-uniform corners.")
                                .font(theme.font_base())
                                .color(theme.color_text_secondary)
                                .wrap(),
                        )
                        .child(
                            row()
                                .w_full()
                                .justify_between()
                                .center_y()
                                .child(text("12 running jobs").font(theme.font_strong()).color(theme.color_text))
                                .child(
                                    Button::new("View queue")
                                        .key("bb-nonuni-queue-btn")
                                        .primary()
                                        .on_press_tx(|gs: &mut GalleryState, tx| {
                                            gs.feedback.message.push_timed(
                                                NoticeKind::Info,
                                                "Queue: 12 running jobs",
                                                tx,
                                            );
                                        })
                                        .build(cx),
                                ),
                        ),
                )
                .build(cx),
        )
        .key("bb-nonuni")
        .outset(0.0)
        .radii([20.0, 20.0, 0.0, 0.0])
        .parts(PartModifiers::<BorderBeamPart>::default())
        .build(cx),
    );

    render_doc_page(
        meta,
        s,
        cx,
        true,
        vec![
            CodeBoxSpec::new(
                "bb-basic",
                "基础用法 (basic)",
                "直接包裹 Card 等容器，为边框添加持续流动的装饰性高亮效果。",
                "BorderBeam::new(card).build(cx)",
                d_basic,
            ),
            CodeBoxSpec::new(
                "bb-hover",
                "鼠标悬浮时显示 (hover)",
                "hover_only 模式闲置时隐藏光束并保持 0 FPS 静止，仅在指针悬浮时激活。",
                "BorderBeam::new(card).hover_only(true).build(cx)",
                d_hover,
            ),
            CodeBoxSpec::new(
                "bb-count",
                "多条流光 (count)",
                "支持通过 count 均分多束流光，或使用 items 为每束流光定制颜色与像素长度。",
                "BorderBeam::new(card).count(3).build(cx)",
                d_count,
            ),
            CodeBoxSpec::new(
                "bb-custom-container",
                "自定义容器 (custom-container)",
                "包裹任意带圆角边框的自定义容器元素，无需依赖 Card 组件外观。",
                "BorderBeam::new(custom_panel).build(cx)",
                d_custom_container,
            ),
            CodeBoxSpec::new(
                "bb-customized-color",
                "渐变色 (customized-color)",
                "通过 color_stops 传入多段 (0-100, Color) 色标，并实时切换 6 组主题预设。",
                "BorderBeam::new(card).color_stops([(0.0, c1), (52.0, c2), (100.0, c3)]).build(cx)",
                d_customized_color,
            ),
            CodeBoxSpec::new(
                "bb-duration",
                "动画时长 (duration)",
                "调节单圈周期秒数（Fast 3s / Default 6s / Slow 12s），控制光束巡航速度。",
                "BorderBeam::new(card).duration(3.0).build(cx)",
                d_duration,
            ),
            CodeBoxSpec::new(
                "bb-size",
                "尺寸 (size)",
                "通过 size 调整流光可见段长度（Default 100px / Compact 56px / Extended 160px）。",
                "BorderBeam::new(card).size(160.0).build(cx)",
                d_size,
            ),
            CodeBoxSpec::new(
                "bb-line-width",
                "线宽 (lineWidth)",
                "设置 line_width 匹配容器边框厚度，保持流光边缘与边框严丝合缝。",
                "BorderBeam::new(card).line_width(2.0).build(cx)",
                d_line_width,
            ),
            CodeBoxSpec::new(
                "bb-non-uniform-radius",
                "不规则圆角 (non-uniform-radius)",
                "传入四角独立半径 [20, 20, 0, 0] 并配合 outset(0.0) 精准贴合异形容器圆角。",
                "BorderBeam::new(card).outset(0.0).radii([20.0, 20.0, 0.0, 0.0]).build(cx)",
                d_non_uniform,
            ),
        ],
        vec![
            ApiRow::new("color / colors / color_stops", "单色、双色或 0~100 渐变停靠点配置", "Color / Vec<(f32, Color)>", "-"),
            ApiRow::new("count / items", "均匀分布流光数量 / 每条流光独立颜色与尺寸配置", "usize / Vec<BorderBeamItem>", "1 / []"),
            ApiRow::new("duration", "流光完成一圈动画的时间（秒）", "f64", "6.0"),
            ApiRow::new("size", "流光可见段的像素尺寸", "f32", "100.0"),
            ApiRow::new("line_width", "流光线宽（像素）", "f32", "1.5"),
            ApiRow::new("outset", "流光层相对容器边缘的外扩距离", "f32", "0.0"),
            ApiRow::new("delay / reverse / hover_only", "相位延迟、逆时针转向与悬停显示模式", "f64 / bool / bool", "0.0 / false / false"),
            ApiRow::new("radii / parts", "四角独立圆角半径与语义化部位扩展", "[f32; 4] / PartModifiers<BorderBeamPart>", "borderRadiusLG"),
        ],
        vec![
            TokenRow::new("colorPrimary", "默认流光主色调", "Color", "#1677ff"),
            TokenRow::new("colorPrimaryHover", "默认流光渐变尾色调", "Color", "#4096ff"),
            TokenRow::new("lineWidth", "容器基础描边线宽参照", "f32", "1.0"),
        ],
    )
}
