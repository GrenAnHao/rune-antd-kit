//! Interactive Desktop Showcase for `Magnifier` & `ScreenshotOverlay`
//! (`desktop-magnifier-screenshot`).

use antd_rune::desktop::{CropRect, Magnifier, MagnifierShape, ScreenshotOverlay};
use antd_rune::icons;
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use rune::{El, col, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::state::GalleryState;

pub fn doc_magnifier_screenshot(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let ds = &s.desktop;

    // 1. Magnifier over crisp procedural RGBA pixel target (`dms-magnifier`)
    let shape_val = match ds.mag_shape {
        MagnifierShape::Circle => "circle",
        MagnifierShape::RoundedRect(_) => "rect",
    };
    let scale_str = format!("{}x", ds.mag_scale.round() as i32);

    let mag_controls = row()
        .w_full()
        .flex_wrap()
        .gap(8.0)
        .items_center()
        .child(
            Segmented::new(
                "dms-shape-seg",
                vec![
                    SegmentedOption::new("circle", if is_zh { "圆形镜头" } else { "Circle" }),
                    SegmentedOption::new("rect", if is_zh { "圆角矩形" } else { "Rounded" }),
                ],
                shape_val,
            )
            .on_change(|st: &mut GalleryState, v, _| {
                st.desktop.mag_shape = if v == "rect" {
                    MagnifierShape::RoundedRect(14.0)
                } else {
                    MagnifierShape::Circle
                };
            })
            .build(cx),
        )
        .child(
            Segmented::new(
                "dms-scale-seg",
                vec![
                    SegmentedOption::new("2x", "2x"),
                    SegmentedOption::new("4x", "4x"),
                    SegmentedOption::new("6x", "6x"),
                    SegmentedOption::new("8x", "8x"),
                ],
                &scale_str,
            )
            .on_change(|st: &mut GalleryState, v, _| {
                st.desktop.mag_scale = match v {
                    "2x" => 2.0,
                    "6x" => 6.0,
                    "8x" => 8.0,
                    _ => 4.0,
                };
            })
            .build(cx),
        );

    let sample_badge = match ds.mag_sample {
        Some(smp) => {
            let hex_s = smp
                .color
                .map(|[r, g, b, _]| format!("#{r:02X}{g:02X}{b:02X}"))
                .unwrap_or_else(|| "-".into());
            format!("({}, {})  {hex_s}", smp.pixel_x, smp.pixel_y)
        }
        None => if is_zh { "将指针移入下方测试图案以启动放大镜" } else { "Hover over the RGBA pattern below to inspect pixels" }.into(),
    };

    let d_magnifier = col()
        .w_full()
        .min_w(0.0)
        .gap(10.0)
        .child(mag_controls)
        .child(
            text(sample_badge)
                .font(theme.font_tabular(theme.font_size_sm))
                .color(theme.color_text_secondary),
        )
        .child(
            Magnifier::new("dms-loupe", ds.magnifier_pixels.0.clone())
                .size(360.0, 220.0)
                .scale(ds.mag_scale)
                .shape(ds.mag_shape)
                .on_sample_change::<GalleryState>(|st, smp, _| st.desktop.mag_sample = smp)
                .build(cx),
        );

    // 2. ScreenshotOverlay region cropper (`dms-screenshot`)
    let ss_overlay = ScreenshotOverlay::new("dms-ss-overlay")
        .open(ds.ss_open)
        .selection(ds.ss_rect)
        .focus_return("dms-launch-ss-btn")
        .on_open_change::<GalleryState>(|st, open, _| st.desktop.ss_open = open)
        .on_selection_change::<GalleryState>(|st, rect, _| st.desktop.ss_rect = rect)
        .on_confirm::<GalleryState>(|st, rect, _| {
            st.desktop.ss_status = format!(
                "Captured {:.0}×{:.0} @ ({:.0}, {:.0})",
                rect.width, rect.height, rect.x, rect.y
            );
        })
        .on_copy::<GalleryState>(|st, rect, _| {
            st.desktop.ss_status = format!(
                "Copied {:.0}×{:.0} to DesktopHost clipboard",
                rect.width, rect.height
            );
        })
        .on_cancel::<GalleryState>(|st, _| {
            st.desktop.ss_status = "Cancelled".into();
        })
        .build(cx);

    let rect_summary = ds
        .ss_rect
        .map(|r| format!("{:.0} × {:.0} ({:.0}, {:.0})", r.width, r.height, r.x, r.y))
        .unwrap_or_else(|| "None".into());

    let d_screenshot = col()
        .w_full()
        .min_w(0.0)
        .gap(10.0)
        .child(ss_overlay)
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(10.0)
                .items_center()
                .child(
                    Button::new(if is_zh { "启动截图框选覆盖层" } else { "Launch Screenshot Overlay" })
                        .key("dms-launch-ss-btn")
                        .button_type(ButtonType::Primary)
                        .icon(&icons::SCISSOR)
                        .on_press(|st: &mut GalleryState| {
                            if st.desktop.ss_rect.is_none() {
                                st.desktop.ss_rect = Some(CropRect::new(340.0, 126.0, 368.0, 224.0));
                            }
                            st.desktop.ss_open = true;
                        })
                        .build(cx),
                )
                .child(Tag::new(rect_summary).color(TagColor::Processing).build(cx))
                .child(
                    text(&ds.ss_status)
                        .font(theme.font_tabular(theme.font_size_sm))
                        .color(theme.color_text_secondary),
                ),
        )
        .child(
            col()
                .w_full()
                .min_w(0.0)
                .padding(14.0)
                .radius(theme.border_radius)
                .fill(theme.color_bg_layout)
                .border(1.0, theme.color_border_secondary)
                .child(
                    text(if is_zh {
                        "启动后可拖拽画布新建选区、拖拽内部平移、使用 8 控制柄 1:1 调整尺寸；支持 W×H 等宽 HUD、Escape 回滚、Enter 确认与 DesktopHost 剪贴板复制。"
                    } else {
                        "Drag anywhere to draw a region, drag inside to pan, resize via 8 handles (Escape rolls back / Enter confirms), and copy geometry to DesktopHost clipboard."
                    })
                    .font(theme.font_sm())
                    .color(theme.color_text_secondary)
                    .wrap(),
                ),
        );

    let demos = vec![
        CodeBoxSpec::new(
            "dms-magnifier",
            if is_zh { "像素采样放大镜 Magnifier" } else { "Pointer-Following Magnifier Loupe" },
            if is_zh {
                "GPU pixels_wrap 局部放大搭配双圆盘抗锯齿圆形/圆角镜头框、中心 1px 十字准星与实时 (X, Y) #RRGGBB 等宽读数，移出自动卸载。"
            } else {
                "Renders a GPU-magnified Pixels lens in an inert popup with anti-aliased concentric framing, 1px crosshair, tabular (X, Y) #RRGGBB HUD, and 0-FPS idle on exit."
            },
            r#"Magnifier::new("loupe", pixels.clone())
    .size(360.0, 220.0)
    .scale(6.0)
    .shape(MagnifierShape::Circle)
    .build(cx)"#,
            d_magnifier,
        ),
        CodeBoxSpec::new(
            "dms-screenshot",
            if is_zh { "交互式 8 控制柄截图覆盖层" } else { "8-Handle ScreenshotOverlay Cropper" },
            if is_zh {
                "在模态层用上/下/左/右 4 块半透明矩形围绕选区拼接锐利镂空，提供 8 个 1:1 缩放手柄、W×H 浮标及本地化操作栏。"
            } else {
                "4-rect cutout dimmer mask with 8 1:1 DragSession handles, tabular W×H badge, DesktopHost clipboard copy, Enter confirm, and Escape rollback."
            },
            r#"ScreenshotOverlay::new("cropper")
    .open(is_open)
    .selection(crop_rect)
    .on_confirm::<AppState>(|s, r, _| s.captured = Some(r))
    .build(cx)"#,
            d_screenshot,
        ),
    ];

    let api_rows = vec![
        ApiRow::new("scale", if is_zh { "放大镜采样倍率 [1.5..=16.0]" } else { "Magnification scale" }, "f32", "4.0"),
        ApiRow::new("shape", if is_zh { "镜框形状：Circle / RoundedRect" } else { "Loupe geometry" }, "MagnifierShape", "Circle"),
        ApiRow::new("open", if is_zh { "截图覆盖层激活态" } else { "Overlay visibility" }, "bool", "false"),
        ApiRow::new("on_confirm::<S>", if is_zh { "确认交付 CropRect 回调" } else { "Confirm CropRect callback" }, "Fn(&mut S, CropRect, &mut Tx)", "-"),
    ];
    let token_rows = vec![
        TokenRow::new("primary.base", if is_zh { "镜框与 8 手柄主色" } else { "Lens ring & crop handle color" }, "Color", "colorPrimary"),
        TokenRow::new("box_shadow_secondary", if is_zh { "放大镜与工具条浮层阴影" } else { "Loupe & toolbar elevation shadow" }, "Vec<Shadow>", "boxShadowSecondary"),
    ];

    render_doc_page(meta, s, cx, false, demos, api_rows, token_rows)
}
