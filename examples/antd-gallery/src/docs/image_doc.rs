//! Dedicated 1:1 Official Ant Design v6.7.3 `Image 图片` documentation page.

use antd_rune::data_display::image::{
    AntImage, ImageCoverPlacement, ImagePlaceholder, ImagePreviewGroup, PreviewImageItem,
};
use antd_rune::icons;
use antd_rune::prelude::*;
use rune::{Color, Cursor, El, TxHandler, col, el, row, text};

use super::image_assets::{
    ANT_LOGO_SVG, BASIC_PNG, METHOD_DRAW_SVG, OFFICIAL_FALLBACK_DATA_URI, PHOTO_1_WEBP,
    PHOTO_2_WEBP, PHOTO_3_WEBP,
};
use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::docs::{mutate_doc, read_doc};
use crate::state::GalleryState;

#[derive(Clone)]
struct ImageDocState {
    controlled_open: bool,
    scale_step: f32,
    reload_blur: bool,
    generating_pct: f32,
    generating: bool,
    nested_modal: bool,
    group_current: usize,
}

impl Default for ImageDocState {
    fn default() -> Self {
        Self {
            controlled_open: false,
            scale_step: 0.5,
            reload_blur: false,
            generating_pct: 0.0,
            generating: false,
            nested_modal: false,
            group_current: 0,
        }
    }
}

pub fn render(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    doc_image(meta, s, cx)
}

fn cached_pixels(s: &GalleryState, bytes: &'static [u8], max_side: u32) -> rune::Pixels {
    let key = (bytes.as_ptr() as usize, max_side);
    if let Some(p) = s.image_assets.borrow().get(&key) {
        return p.clone();
    }
    let trimmed = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let idx = trimmed
        .iter()
        .position(|b| !matches!(b, b' ' | b'\t' | b'\r' | b'\n'))
        .unwrap_or(trimmed.len());
    let head = &trimmed[idx..];
    let is_svg = head.get(..4).is_some_and(|p| p.eq_ignore_ascii_case(b"<svg"))
        || head.get(..5).is_some_and(|p| p.eq_ignore_ascii_case(b"<?xml"))
        || bytes.starts_with(&[0x1f, 0x8b]);
    let decoded = if is_svg {
        rune::image::svg_rgba_with_options(bytes, &rune::image::SvgRasterOptions::new(max_side)).ok()
    } else {
        let limits = rune::image::ImageLimits::new()
            .with_max_side(max_side)
            .with_max_source_side(8192);
        rune::image::raster_rgba_contain(bytes, max_side, max_side, limits).ok()
    };
    let pixels = match decoded {
        Some((w, h, rgba)) if w > 0 && h > 0 && rgba.len() == (w as usize) * (h as usize) * 4 => {
            rune::Pixels::from_rgba(w, h, rgba)
        }
        _ => rune::Pixels::from_rgba(1, 1, vec![0, 0, 0, 0]),
    };
    s.image_assets.borrow_mut().insert(key, pixels.clone());
    pixels
}

fn cached_data_uri_pixels(s: &GalleryState, uri: &'static str, max_side: u32) -> rune::Pixels {
    let key = (uri.as_ptr() as usize, max_side);
    if let Some(p) = s.image_assets.borrow().get(&key) {
        return p.clone();
    }
    let decoded = uri
        .strip_prefix("data:")
        .and_then(|rest| rest.split_once(','))
        .and_then(|(_, payload)| {
            // Simple RFC 4648 base64 decode for bundled PNG fallback URI.
            let mut out = Vec::with_capacity((payload.len() / 4) * 3);
            let mut buf = 0u32;
            let mut bits = 0u8;
            for b in payload.bytes() {
                let v = match b {
                    b'A'..=b'Z' => b - b'A',
                    b'a'..=b'z' => b - b'a' + 26,
                    b'0'..=b'9' => b - b'0' + 52,
                    b'+' | b'-' => 62,
                    b'/' | b'_' => 63,
                    b'=' => break,
                    b' ' | b'\n' | b'\r' | b'\t' => continue,
                    _ => return None,
                };
                buf = (buf << 6) | u32::from(v);
                bits += 6;
                if bits >= 8 {
                    bits -= 8;
                    out.push((buf >> bits) as u8);
                    buf &= (1u32 << bits) - 1;
                }
            }
            let limits = rune::image::ImageLimits::new()
                .with_max_side(max_side)
                .with_max_source_side(8192);
            rune::image::raster_rgba_contain(&out, max_side, max_side, limits).ok()
        });
    let pixels = match decoded {
        Some((w, h, rgba)) if w > 0 && h > 0 && rgba.len() == (w as usize) * (h as usize) * 4 => {
            rune::Pixels::from_rgba(w, h, rgba)
        }
        _ => rune::Pixels::from_rgba(1, 1, vec![0, 0, 0, 0]),
    };
    s.image_assets.borrow_mut().insert(key, pixels.clone());
    pixels
}

pub fn doc_image(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let st: ImageDocState = read_doc(cx, "state");
    let basic_px_400 = cached_pixels(s, BASIC_PNG, 400);
    let basic_px_256 = cached_pixels(s, BASIC_PNG, 256);
    let ant_logo_400 = cached_pixels(s, ANT_LOGO_SVG, 400);
    let ant_logo_256 = cached_pixels(s, ANT_LOGO_SVG, 256);
    let method_400 = cached_pixels(s, METHOD_DRAW_SVG, 400);
    let method_256 = cached_pixels(s, METHOD_DRAW_SVG, 256);
    let photo1_400 = cached_pixels(s, PHOTO_1_WEBP, 400);
    let photo2_400 = cached_pixels(s, PHOTO_2_WEBP, 400);
    let photo3_400 = cached_pixels(s, PHOTO_3_WEBP, 400);

    // 1. Basic (`demo/basic.tsx`)
    let d_basic = AntImage::new("img-doc-basic", "basic")
        .alt("basic")
        .width(200.0)
        .pixels(basic_px_400.clone())
        .build(cx);

    // 2. Fallback (`demo/fallback.tsx`)
    let d_fallback = AntImage::new("img-doc-fb-solo", "basic image")
        .alt("basic image")
        .size(200.0, 200.0)
        .src("error")
        .fallback_pixels(cached_data_uri_pixels(s, OFFICIAL_FALLBACK_DATA_URI, 400))
        .build(cx);

    // 3. PreviewSrc (`demo/previewSrc.tsx`)
    let d_preview_src = AntImage::new("img-doc-prv-solo", "basic image")
        .alt("basic image")
        .width(200.0)
        .pixels(basic_px_400.clone())
        .blur_thumb(true)
        .preview_pixels(basic_px_400.clone())
        .build(cx);

    // 4. PreviewGroup (`demo/preview-group.tsx`)
    let d_group = ImagePreviewGroup::new("img-doc-grp")
        .items([
            PreviewImageItem::new("svg image 1")
                .alt("svg image")
                .size(200.0, 200.0)
                .pixels(ant_logo_400.clone()),
            PreviewImageItem::new("svg image 2")
                .alt("svg image")
                .size(200.0, 200.0)
                .pixels(method_400.clone()),
        ])
        .on_change(|gs: &mut GalleryState, cur, _prev, _| {
            mutate_doc::<ImageDocState>(gs, "image", "state", |d| d.group_current = cur);
        })
        .build(cx);

    // 5. PreviewGroup Visible (`demo/preview-group-visible.tsx`)
    let d_group_visible = ImagePreviewGroup::new("img-doc-grp-visible")
        .items([
            PreviewImageItem::new("webp 1")
                .alt("webp image")
                .size(200.0, 200.0)
                .pixels(photo1_400),
            PreviewImageItem::new("webp 2")
                .alt("webp image")
                .size(200.0, 200.0)
                .pixels(photo2_400),
            PreviewImageItem::new("webp 3")
                .alt("webp image")
                .size(200.0, 200.0)
                .pixels(photo3_400),
        ])
        .visible_count(1)
        .build(cx);

    // 6. Controlled Preview (`demo/controlled-preview.tsx`)
    let d_controlled = col()
        .gap(16.0)
        .items_start()
        .child(
            row()
                .gap(6.0)
                .center_y()
                .child(text("scaleStep:").font(theme.font_base()).color(theme.color_text))
                .child(
                    InputNumber::new("img-doc-step", st.scale_step as f64)
                        .min(0.1)
                        .max(5.0)
                        .step(0.1)
                        .precision(1)
                        .width(90.0)
                        .on_change(|gs: &mut GalleryState, val, _| {
                            mutate_doc::<ImageDocState>(gs, "image", "state", |d| {
                                d.scale_step = val as f32;
                            });
                        })
                        .build(cx),
                ),
        )
        .child(
            row().child(
                Button::new("show image preview")
                    .key("img-doc-ctrl-btn")
                    .primary()
                    .on_press(|gs: &mut GalleryState| {
                        mutate_doc::<ImageDocState>(gs, "image", "state", |d| {
                            d.controlled_open = true;
                        });
                    })
                    .build(cx),
            ),
        )
        .child(
            AntImage::new("img-doc-controlled", "basic image")
                .alt("basic image")
                .width(200.0)
                .hidden_trigger(true)
                .pixels(basic_px_400.clone())
                .blur_thumb(true)
                .preview_pixels(basic_px_400.clone())
                .scale_step(st.scale_step)
                .open(st.controlled_open)
                .on_open_change(|gs: &mut GalleryState, next, _| {
                    mutate_doc::<ImageDocState>(gs, "image", "state", |d| {
                        d.controlled_open = next;
                    });
                })
                .build(cx),
        );

    // 7. Placeholder (`demo/placeholder.tsx`)
    let reload_blur_overlay = AntImage::new("img-doc-ph-reload", "basic image")
        .alt("basic image")
        .size(200.0, 200.0)
        .radius(theme.border_radius_lg)
        .pixels(basic_px_400.clone())
        .loading(st.reload_blur)
        .placeholder(ImagePlaceholder::Custom(Slot::render(|cx| {
            let t = cx.theme();
            el().w_full()
                .h_full()
                .radius(t.border_radius_lg)
                .fill(rgba(255, 255, 255, 0.30))
                .backdrop_blur(10.0)
        })))
        .build(cx);

    let gen_img = if st.generating_pct >= 100.0 && !st.generating {
        AntImage::new("img-doc-ph-gen", "basic image")
            .alt("basic image")
            .size(200.0, 200.0)
            .radius(theme.border_radius_lg)
            .pixels(basic_px_400.clone())
            .build(cx)
    } else {
        AntImage::new("img-doc-ph-gen", "")
            .size(200.0, 200.0)
            .radius(theme.border_radius_lg)
            .loading(true)
            .placeholder(ImagePlaceholder::Progress {
                percent: Some(st.generating_pct),
                label: Some(format!("Generating {:.0}%", st.generating_pct)),
            })
            .build(cx)
    };

    let d_placeholder = col()
        .gap(16.0)
        .child(
            row()
                .gap(16.0)
                .flex_wrap()
                .child(
                    AntImage::new("img-doc-ph-0", "")
                        .size(200.0, 200.0)
                        .radius(theme.border_radius_lg)
                        .loading(true)
                        .placeholder(ImagePlaceholder::Progress {
                            percent: None,
                            label: None,
                        })
                        .build(cx),
                )
                .child(
                    AntImage::new("img-doc-ph-custom", "")
                        .size(200.0, 200.0)
                        .radius(theme.border_radius_lg)
                        .loading(true)
                        .placeholder(ImagePlaceholder::Progress {
                            percent: None,
                            label: Some("loading...".into()),
                        })
                        .build(cx),
                )
                .child(
                    AntImage::new("img-doc-ph-50", "")
                        .size(200.0, 200.0)
                        .radius(theme.border_radius_lg)
                        .loading(true)
                        .placeholder(ImagePlaceholder::Progress {
                            percent: Some(50.0),
                            label: None,
                        })
                        .build(cx),
                )
                .child(
                    AntImage::new("img-doc-ph-75", "")
                        .size(200.0, 200.0)
                        .radius(theme.border_radius_lg)
                        .loading(true)
                        .placeholder(ImagePlaceholder::Progress {
                            percent: Some(75.0),
                            label: Some("Generating 75%".into()),
                        })
                        .build(cx),
                ),
        )
        .child(
            row()
                .gap(16.0)
                .flex_wrap()
                .child(
                    col()
                        .gap(8.0)
                        .items_start()
                        .child(
                            Button::new("Reload Image")
                                .key("img-doc-reload-btn")
                                .primary()
                                .on_press(|gs: &mut GalleryState| {
                                    mutate_doc::<ImageDocState>(gs, "image", "state", |d| {
                                        d.reload_blur = !d.reload_blur;
                                    });
                                })
                                .build(cx),
                        )
                        .child(reload_blur_overlay),
                )
                .child(
                    col()
                        .gap(8.0)
                        .items_start()
                        .child(
                            Button::new("Generate")
                                .key("img-doc-gen-btn")
                                .primary()
                                .on_press(|gs: &mut GalleryState| {
                                    mutate_doc::<ImageDocState>(gs, "image", "state", |d| {
                                        if d.generating_pct >= 100.0 {
                                            d.generating_pct = 0.0;
                                            d.generating = false;
                                        } else {
                                            d.generating_pct = (d.generating_pct + 25.0).min(100.0);
                                            d.generating = d.generating_pct < 100.0;
                                        }
                                    });
                                })
                                .build(cx),
                        )
                        .child(gen_img),
                ),
        );

    // 8. Mask (`demo/mask.tsx`)
    let d_mask = row()
        .gap(8.0)
        .flex_wrap()
        .child(
            AntImage::new("img-doc-mask-blur", "blur preview")
                .alt("blur preview")
                .width(100.0)
                .pixels(basic_px_256.clone())
                .mask_blur(true)
                .cover("blur")
                .build(cx),
        )
        .child(
            AntImage::new("img-doc-mask-dimmed", "Dimmed mask preview")
                .alt("Dimmed mask preview")
                .size(100.0, 100.0)
                .pixels(ant_logo_256)
                .cover("Dimmed mask")
                .build(cx),
        )
        .child(
            AntImage::new("img-doc-mask-none", "No mask preview")
                .alt("No mask preview")
                .size(100.0, 100.0)
                .pixels(method_256)
                .mask_enabled(false)
                .cover("No mask")
                .build(cx),
        );

    // 9. CoverPlacement (`demo/coverPlacement.tsx`)
    let cover_pill = |lbl: &'static str| {
        Slot::render(move |cx| {
            let t = cx.theme();
            row()
                .gap(6.0)
                .center_y()
                .child(AntIcon::new(&icons::ZOOM_IN).size(14.0).color(Color::WHITE).build(cx))
                .child(text(lbl).font(t.font_base()).color(Color::WHITE))
        })
    };
    let d_cover_placement = row()
        .gap(16.0)
        .flex_wrap()
        .child(
            AntImage::new("img-doc-cp-center", "basic image")
                .alt("basic image")
                .width(96.0)
                .pixels(basic_px_256.clone())
                .cover_placement(ImageCoverPlacement::Center)
                .cover(cover_pill("center"))
                .build(cx),
        )
        .child(
            AntImage::new("img-doc-cp-top", "image")
                .alt("image")
                .width(96.0)
                .pixels(basic_px_256.clone())
                .cover_placement(ImageCoverPlacement::Top)
                .cover(cover_pill("top"))
                .build(cx),
        )
        .child(
            AntImage::new("img-doc-cp-bottom", "image")
                .alt("image")
                .width(96.0)
                .pixels(basic_px_256)
                .cover_placement(ImageCoverPlacement::Bottom)
                .cover(cover_pill("bottom"))
                .build(cx),
        );

    // 10. Custom ImageRender (`demo/imageRender.tsx`)
    let d_custom = AntImage::new("img-doc-custom-media", "basic image")
        .alt("basic image")
        .width(200.0)
        .pixels(basic_px_400)
        .no_actions()
        .image_render(|info, cx| {
            let t = cx.theme();
            col()
                .w(420.0)
                .h(240.0)
                .radius(t.border_radius_lg)
                .fill(hex(0x141924))
                .center()
                .gap(8.0)
                .child(
                    AntIcon::new(&icons::PLAY_CIRCLE)
                        .size(44.0)
                        .color(t.primary.base)
                        .build(cx),
                )
                .child(
                    text(format!(
                        "{} | {:.0}x{:.0} @ {:.0}%",
                        info.alt,
                        info.width,
                        info.height,
                        info.transform.scale * 100.0
                    ))
                    .font(t.font_sm())
                    .color(Color::WHITE),
                )
        })
        .build(cx);

    // 11. Custom ToolbarRender (`demo/toolbarRender.tsx`)
    let d_toolbar = ImagePreviewGroup::new("img-doc-toolbar")
        .items([
            PreviewImageItem::new("image-0")
                .alt("image-0")
                .size(200.0, 200.0)
                .pixels(ant_logo_400.clone()),
            PreviewImageItem::new("image-1")
                .alt("image-1")
                .size(200.0, 200.0)
                .pixels(method_400.clone()),
        ])
        .scale_range(1.0, 50.0)
        .toolbar_render(|info, cx| {
            let t = cx.theme();
            let pill = |k: &str, lbl: &str, disabled: bool, h: Option<TxHandler>| {
                let mut btn = el()
                    .key(k.to_owned())
                    .role("button")
                    .label(lbl.to_owned())
                    .px(10.0)
                    .py(6.0)
                    .radius(14.0)
                    .fill(Color::WHITE.alpha(if disabled { 0.04 } else { 0.12 }))
                    .child(
                        text(lbl.to_owned())
                            .font(t.font_sm())
                            .color(Color::WHITE.alpha(if disabled { 0.3 } else { 1.0 })),
                    );
                if !disabled {
                    btn = btn.cursor(Cursor::Pointer);
                    if let Some(cb) = h {
                        btn = btn.on_press(cb);
                    }
                }
                btn
            };
            row()
                .gap(8.0)
                .px(16.0)
                .py(6.0)
                .radius(100.0)
                .fill(Color::BLACK.alpha(0.35))
                .child(pill("tb-prev", "Prev", !info.can_prev, info.on_prev.clone()))
                .child(pill("tb-next", "Next", !info.can_next, info.on_next.clone()))
                .child(pill("tb-flipy", "FlipY", false, Some(info.on_flip_y.clone())))
                .child(pill("tb-flipx", "FlipX", false, Some(info.on_flip_x.clone())))
                .child(pill("tb-rotl", "RotL", false, Some(info.on_rotate_left.clone())))
                .child(pill("tb-rotr", "RotR", false, Some(info.on_rotate_right.clone())))
                .child(pill("tb-zout", "Zoom-", info.transform.scale <= info.min_scale + 1e-3, Some(info.on_zoom_out.clone())))
                .child(pill("tb-zin", "Zoom+", info.transform.scale >= info.max_scale - 1e-3, Some(info.on_zoom_in.clone())))
                .child(pill("tb-reset", "Reset", false, Some(info.on_reset.clone())))
        })
        .build(cx);

    // 12. Nested in Modal (`demo/nested.tsx`)
    if st.nested_modal {
        let _ = Modal::new(
            "img-doc-modal",
            true,
            "Nested Preview",
            ImagePreviewGroup::new("img-doc-nested-grp")
                .items([
                    PreviewImageItem::new("svg image")
                        .alt("svg image")
                        .size(200.0, 200.0)
                        .pixels(ant_logo_400),
                    PreviewImageItem::new("method draw")
                        .alt("method draw")
                        .size(200.0, 200.0)
                        .pixels(method_400),
                ])
                .build(cx),
        )
        .on_cancel(|gs: &mut GalleryState, _| {
            mutate_doc::<ImageDocState>(gs, "image", "state", |d| d.nested_modal = false);
        })
        .on_ok(|gs: &mut GalleryState, _| {
            mutate_doc::<ImageDocState>(gs, "image", "state", |d| d.nested_modal = false);
        })
        .build(cx);
    }
    let d_nested = row().child(
        Button::new("showModal")
            .key("img-doc-nested-btn")
            .on_press(|gs: &mut GalleryState| {
                mutate_doc::<ImageDocState>(gs, "image", "state", |d| d.nested_modal = true);
            })
            .build(cx),
    );

    let _ = st.group_current;
    render_doc_page(
        meta,
        s,
        cx,
        true,
        vec![
            CodeBoxSpec::new("img-basic", "基本用法 (basic)", "点击可以放大图片（内置 PNG / JPEG / WebP / SVG 原生解码）。", "AntImage::new(\"img\", \"basic\").alt(\"basic\").width(200.0).bytes(BASIC_PNG).build(cx)", d_basic),
            CodeBoxSpec::new("img-placeholder", "渐进加载 (placeholder)", "大图使用水彩流光磨砂玻璃占位与进度条展示加载过程，减小视觉跳变。", "AntImage::new(\"img\", \"\").size(200.0, 200.0).loading(true).placeholder(ImagePlaceholder::Progress { .. }).build(cx)", d_placeholder),
            CodeBoxSpec::new("img-fallback", "容错处理 (fallback)", "加载失败显示 fallback_src 提供的图像或灰色破损容错占位。", "AntImage::new(\"img\", \"basic image\").size(200.0, 200.0).src(\"error\").fallback_src(DATA_URI).build(cx)", d_fallback),
            CodeBoxSpec::new("img-preview-group", "多图预览 (preview-group)", "点击左右切换或按键浏览多张图片。", "ImagePreviewGroup::new(\"grp\").items(items).build(cx)", d_group),
            CodeBoxSpec::new("img-preview-group-visible", "单张入口多图预览 (preview-group-visible)", "可见仅展示首图，在预览弹窗中可浏览完整图组。", "ImagePreviewGroup::new(\"grp\").items(items).visible_count(1).build(cx)", d_group_visible),
            CodeBoxSpec::new("img-preview", "自定义预览图片 (previewSrc)", "可以为缩略图与弹层大图指定不同清晰度的资源。", "AntImage::new(\"img\", \"basic image\").width(200.0).bytes(THUMB).preview_bytes(FULL).build(cx)", d_preview_src),
            CodeBoxSpec::new("img-controlled", "受控预览 (controlled-preview)", "通过外部状态 open / on_open_change 与 InputNumber 控制缩放倍率。", "AntImage::new(\"img\", \"ctrl\").hidden_trigger(true).open(open).scale_step(step).build(cx)", d_controlled),
            CodeBoxSpec::new("img-toolbar-render", "自定义工具栏 (toolbarRender)", "通过 toolbar_render 自定义预览弹窗底部的操作条内容。", "ImagePreviewGroup::new(\"grp\").toolbar_render(|info, cx| ...).build(cx)", d_toolbar),
            CodeBoxSpec::new("img-custom-render", "自定义预览节点 (imageRender)", "自定义弹窗内的媒体视图，可嵌入视频或增强信息面板。", "AntImage::new(...).no_actions().image_render(|info, cx| ...).build(cx)", d_custom),
            CodeBoxSpec::new("img-mask", "遮罩模糊与禁用 (mask)", "preview.mask 控制灯箱遮罩层的高斯模糊或关闭遮罩。", "AntImage::new(\"img\", \"blur\").mask_blur(true).cover(\"blur\").build(cx)", d_mask),
            CodeBoxSpec::new("img-cover-placement", "封面停靠方位 (coverPlacement)", "支持 center / top / bottom 停靠的缩略图悬停封面。", "AntImage::new(\"img\", \"top\").cover_placement(ImageCoverPlacement::Top).cover(\"top\").build(cx)", d_cover_placement),
            CodeBoxSpec::new("img-nested", "Modal 内嵌套预览 (nested)", "在打开的 Modal 中再弹出全屏灯箱，灯箱置于最上层并独立响应 Escape。", "Modal::new(..., ImagePreviewGroup::new(...).build(cx)).build(cx)", d_nested),
        ],
        vec![
            ApiRow::new("bytes / pixels / src", "原生解码静态字节、Pixels 句柄、本地路径或 data URI", "ImageSource / &str", "-"),
            ApiRow::new("preview_src / preview_bytes", "高清预览资源", "String / ImageSource", "None"),
            ApiRow::new("scale_step / scale_range", "缩放步进倍率与缩放范围", "f32 / (f32, f32)", "0.5 / (1.0, 50.0)"),
            ApiRow::new("mask_enabled / mask_blur", "预览弹窗全屏遮罩显隐与高斯模糊", "bool / bool", "true / false"),
            ApiRow::new("cover / cover_placement", "缩略图悬停封面内容与停靠位置", "Slot / ImageCoverPlacement", "Eye + 预览 / Center"),
            ApiRow::new("image_render / toolbar_render", "自定义预览媒体节点与底部工具栏", "Fn(&ImagePreviewCtx, &UiCtx) -> El", "None"),
            ApiRow::new("ImagePreviewGroup", "多图相册容器（前后切换、页脚计数器、键盘导航与拖拽）", "ImagePreviewGroup", "-"),
            ApiRow::new("parts", "语义化结构样式覆盖", "PartModifiers<ImagePart>", "Default"),
        ],
        vec![
            TokenRow::new("previewOperationSize", "工具栏按钮图标尺寸", "f32", "18.0"),
            TokenRow::new("coverBg", "缩略图悬停封面蒙层背景", "Color", "rgba(0,0,0,0.30)"),
            TokenRow::new("colorBgMask", "预览灯箱背景遮罩", "Color", "rgba(0,0,0,0.45)"),
        ],
    )
}
