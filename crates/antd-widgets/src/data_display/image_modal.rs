//! Shared interactive lightbox modal for `AntImage` and `ImagePreviewGroup` (`Data Display`).
//!
//! Aligned with `@rc-component/image@1.10.1/es/Preview/{index,Footer}.js`,
//! `hooks/useImageTransform.js`, `hooks/useMouseEvent.js`, and Ant Design `image/style/index.ts`.

use std::rc::Rc;

use rune::{
    Anim, Color, Cursor, Curve, Drag, Easing, El, Key, KeyEvent, KeyHandler, Phase, SurfaceFit,
    Transition, Tx, col, el, row, text,
};

use super::image_media;
use super::image_parts::ImageUiState;
use super::image_preview::{ImageGroupUiState, PreviewImageItem};
use super::{ImagePart, ImagePreviewCtx, ImageRenderFn, ImageTransform};
use crate::context::UiCtx;
use crate::icons::AntIcon;
use crate::primitives::{IconSource, PartModifiers};
use crate::types::rgba;

#[derive(Clone, Copy, Debug)]
struct ModalViewport([f32; 2]);

fn apply_transform_update(
    store: &crate::store::WidgetStore,
    scope: &str,
    store_key: &str,
    grouped: bool,
    f: impl FnOnce(&mut ImageTransform),
) {
    if grouped {
        store.update(scope, store_key, ImageGroupUiState::default, |state| {
            f(&mut state.transform);
        });
    } else {
        store.update(scope, store_key, ImageUiState::default, |state| {
            state.interacted = true;
            f(&mut state.transform);
        });
    }
}

fn make_transform_handler(
    store: &crate::store::WidgetStore,
    scope: &str,
    store_key: &str,
    grouped: bool,
    mut_fn: impl Fn(&mut ImageTransform) + 'static,
) -> rune::TxHandler {
    let st = store.clone();
    let sc = scope.to_owned();
    let k = store_key.to_owned();
    rune::TxHandler::from_erased(move |_, _| {
        apply_transform_update(&st, &sc, &k, grouped, &mut_fn);
    })
}

fn compute_preview_box(
    item: &PreviewImageItem,
    intrinsic: Option<[u32; 2]>,
    win_w: f32,
    win_h: f32,
) -> (f32, f32) {
    let max_w = (win_w * 0.90).max(200.0);
    let max_h = (win_h * 0.70).max(160.0);
    let (nat_w, nat_h) = match intrinsic {
        Some([iw, ih]) if iw > 0 && ih > 0 => {
            let iw_f = iw as f32;
            let ih_f = ih as f32;
            // Upscale very small intrinsic assets gently to readable modal box, keep high-res <= bounds.
            let min_target = (item.width.max(item.height) * 1.5).max(240.0);
            let upscale = if iw_f.max(ih_f) < min_target {
                (min_target / iw_f.max(ih_f)).min(3.0)
            } else {
                1.0
            };
            (iw_f * upscale, ih_f * upscale)
        }
        _ => (item.width * 2.2, item.height * 2.2),
    };
    let ratio = (max_w / nat_w.max(1.0)).min(max_h / nat_h.max(1.0)).min(1.0);
    ((nat_w * ratio).max(48.0), (nat_h * ratio).max(48.0))
}

type ImageStepIndexFn = Rc<dyn Fn(rune::StateAccess<'_>, isize, &mut Tx)>;

#[allow(clippy::too_many_arguments)]
pub(crate) fn build_preview_modal(
    cx: &UiCtx,
    key: &str,
    focus_return_key: Option<&str>,
    items: &[PreviewImageItem],
    cur_idx: usize,
    transform: ImageTransform,
    scale_step: f32,
    min_scale: f32,
    max_scale: f32,
    mask_enabled: bool,
    mask_blur: bool,
    show_actions: bool,
    count_render: Option<&Rc<dyn Fn(usize, usize) -> String>>,
    image_render: Option<&ImageRenderFn>,
    toolbar_render: Option<&ImageRenderFn>,
    on_step_index: Option<ImageStepIndexFn>,
    _reserved: Option<()>,
    on_zoom: Option<super::ImageScalarFn>,
    on_rotate: Option<super::ImageScalarFn>,
    close_h: rune::TxHandler,
    group_store_key: Option<String>,
    parts: &PartModifiers<ImagePart>,
) -> El {
    let theme = cx.theme();
    let store = cx.store();
    let scope = cx.scope().to_owned();
    let total = items.len().max(1);
    let idx = cur_idx.min(total - 1);
    let item = &items[idx];
    let is_group = total > 1;
    let store_key = group_store_key.clone().unwrap_or_else(|| key.to_owned());
    let grouped = group_store_key.is_some();

    let vp_key = format!("{store_key}/__vp");
    let [win_w, win_h] = store
        .get::<ModalViewport>(&scope, &vp_key)
        .map(|v| v.0)
        .unwrap_or_else(|| {
            let vw = theme.viewport_width.max(320.0);
            [vw, (vw * 0.625).clamp(420.0, 900.0)]
        });

    // Resolve preview high-res media (prefer preview_source/preview_src, falling back to thumb source).
    let preview_src_str = item.preview_src.as_deref().unwrap_or(item.src.as_str());
    let preview_src_obj = if !item.preview_source.is_none() {
        &item.preview_source
    } else {
        &item.source
    };
    let resolved_preview = image_media::resolve_media(
        cx,
        &store_key,
        &format!("preview-{idx}"),
        preview_src_obj,
        preview_src_str,
        2048,
    );
    let (base_w, base_h) = compute_preview_box(item, resolved_preview.intrinsic, win_w, win_h);

    let flip_x_h = make_transform_handler(store, &scope, &store_key, grouped, |t| t.flip_x = !t.flip_x);
    let flip_y_h = make_transform_handler(store, &scope, &store_key, grouped, |t| t.flip_y = !t.flip_y);

    let reset_h = {
        let st = store.clone();
        let sc = scope.clone();
        let sk = store_key.clone();
        let oz = on_zoom.clone();
        let orot = on_rotate.clone();
        let reset_scale = 1.0_f32.clamp(min_scale, max_scale);
        rune::TxHandler::from_erased(move |mut s, tx| {
            apply_transform_update(&st, &sc, &sk, grouped, |t| {
                *t = ImageTransform {
                    scale: reset_scale,
                    ..ImageTransform::default()
                };
            });
            if let Some(zh) = &oz {
                zh(s.reborrow(), reset_scale, tx);
            }
            if let Some(rh) = &orot {
                rh(s, 0.0, tx);
            }
        })
    };

    let rot_l_h = {
        let st = store.clone();
        let sc = scope.clone();
        let sk = store_key.clone();
        let rh = on_rotate.clone();
        let next_deg = transform.rotate - 90.0;
        rune::TxHandler::from_erased(move |s, tx| {
            if let Some(cb) = &rh {
                cb(s, next_deg, tx);
            } else {
                apply_transform_update(&st, &sc, &sk, grouped, |t| t.rotate -= 90.0);
            }
        })
    };
    let rot_r_h = {
        let st = store.clone();
        let sc = scope.clone();
        let sk = store_key.clone();
        let rh = on_rotate.clone();
        let next_deg = transform.rotate + 90.0;
        rune::TxHandler::from_erased(move |s, tx| {
            if let Some(cb) = &rh {
                cb(s, next_deg, tx);
            } else {
                apply_transform_update(&st, &sc, &sk, grouped, |t| t.rotate += 90.0);
            }
        })
    };

    let mult = 1.0 + scale_step;
    let z_out_h = {
        let st = store.clone();
        let sc = scope.clone();
        let sk = store_key.clone();
        let zh = on_zoom.clone();
        let next_z = (transform.scale / mult).clamp(min_scale, max_scale);
        rune::TxHandler::from_erased(move |s, tx| {
            if let Some(cb) = &zh {
                cb(s, next_z, tx);
            } else {
                apply_transform_update(&st, &sc, &sk, grouped, move |t| {
                    t.scale = (t.scale / mult).clamp(min_scale, max_scale);
                    if t.scale <= min_scale + 1e-3 {
                        t.x = 0.0;
                        t.y = 0.0;
                    }
                });
            }
        })
    };
    let z_in_h = {
        let st = store.clone();
        let sc = scope.clone();
        let sk = store_key.clone();
        let zh = on_zoom.clone();
        let next_z = (transform.scale * mult).clamp(min_scale, max_scale);
        rune::TxHandler::from_erased(move |s, tx| {
            if let Some(cb) = &zh {
                cb(s, next_z, tx);
            } else {
                apply_transform_update(&st, &sc, &sk, grouped, move |t| {
                    t.scale = (t.scale * mult).clamp(min_scale, max_scale);
                });
            }
        })
    };

    let dbl_zoom_h = {
        let st = store.clone();
        let sc = scope.clone();
        let sk = store_key.clone();
        let zh = on_zoom.clone();
        let target_scale = if transform.scale > min_scale + 0.01 {
            min_scale
        } else {
            (min_scale + scale_step).min(max_scale)
        };
        rune::TxHandler::from_erased(move |s, tx| {
            if let Some(cb) = &zh {
                cb(s, target_scale, tx);
            }
            apply_transform_update(&st, &sc, &sk, grouped, move |t| {
                t.scale = target_scale;
                if t.scale <= min_scale + 0.01 {
                    t.x = 0.0;
                    t.y = 0.0;
                }
            });
        })
    };

    let can_prev = is_group && idx > 0;
    let can_next = is_group && idx + 1 < total;
    let prev_h = on_step_index
        .clone()
        .map(|f| rune::TxHandler::from_erased(move |s, tx| f(s, -1, tx)));
    let next_h = on_step_index
        .clone()
        .map(|f| rune::TxHandler::from_erased(move |s, tx| f(s, 1, tx)));

    let ctx_snapshot = ImagePreviewCtx {
        current: idx,
        total,
        title: item.title.clone(),
        src: preview_src_str.to_owned(),
        alt: item.alt.clone(),
        width: item.width,
        height: item.height,
        accent: item.accent,
        accent_end: item.accent_end,
        transform,
        min_scale,
        max_scale,
        can_prev,
        can_next,
        on_prev: prev_h.clone(),
        on_next: next_h.clone(),
        on_flip_x: flip_x_h.clone(),
        on_flip_y: flip_y_h.clone(),
        on_rotate_left: rot_l_h.clone(),
        on_rotate_right: rot_r_h.clone(),
        on_zoom_out: z_out_h.clone(),
        on_zoom_in: z_in_h.clone(),
        on_reset: reset_h.clone(),
        on_close: close_h.clone(),
    };

    let sx = if transform.flip_x { -1.0 } else { 1.0 };
    let sy = if transform.flip_y { -1.0 } else { 1.0 };

    let st_drag = store.clone();
    let sc_drag = scope.clone();
    let k_drag = store_key.clone();
    let cur_xy = [transform.x, transform.y];

    let pan_drag = rune::DragHandler::from_erased(move |_, d: &mut Drag, tx: &mut Tx| match d.phase {
        Phase::Down => d.set_data_rect([cur_xy[0], cur_xy[1], 0.0, 0.0]),
        Phase::Move => {
            if d.dx.abs() > 0.5 || d.dy.abs() > 0.5 {
                let [sx0, sy0, _, _] = d.data_rect();
                tx.instant();
                apply_transform_update(&st_drag, &sc_drag, &k_drag, grouped, |t| {
                    t.x = sx0 + d.dx;
                    t.y = sy0 + d.dy;
                });
            }
        }
        Phase::Up if d.cancelled() => {
            let [sx0, sy0, _, _] = d.data_rect();
            apply_transform_update(&st_drag, &sc_drag, &k_drag, grouped, |t| {
                t.x = sx0;
                t.y = sy0;
            });
        }
        Phase::Up => {}
    });

    let mut media = if let Some(renderer) = image_render {
        renderer(&ctx_snapshot, cx)
    } else if let Some(px) = &resolved_preview.pixels {
        el().w(base_w).h(base_h).pixels_fit(px, SurfaceFit::Fit)
    } else {
        let mut inner = col()
            .w(base_w)
            .h(base_h)
            .radius(item.radius)
            .linear_gradient(0.8, [(0.0, item.accent), (1.0, item.accent_end)])
            .center()
            .gap(10.0);
        if let Some(c) = &item.custom_content {
            inner = inner.child(c.clone().render_el(cx));
        } else {
            inner = inner
                .child(
                    AntIcon::new(&crate::icons::PICTURE)
                        .size(48.0)
                        .color(Color::WHITE)
                        .build(cx),
                )
                .child(
                    text(format!("{} ({:.0}%)", item.title, transform.scale * 100.0))
                        .font(theme.font_lg_strong())
                        .color(Color::WHITE),
                );
        }
        inner
    };

    let tf_anim = if theme.motion {
        Anim::from(Curve::tween(0.30, Easing::cubic(0.0, 0.0, 0.2, 1.0)))
    } else {
        Anim::INSTANT
    };
    media = media
        .key(format!("{key}/canvas"))
        .offset(transform.x, transform.y)
        .offset_motion(tf_anim)
        .scale(transform.scale)
        .scale_motion(tf_anim)
        .scale_xy(sx, sy)
        .rotate(transform.rotate.to_radians())
        .rotate_motion(tf_anim)
        .cursor(Cursor::Grab)
        .on_drag_handler(pan_drag)
        .on_double_press(dbl_zoom_h);
    if theme.motion {
        media = media
            .transition(Transition::scale(0.2).combined(Transition::opacity()))
            .transition_motion(tf_anim, tf_anim);
    } else {
        media = media
            .transition(Transition::none())
            .transition_motion(Anim::INSTANT, Anim::INSTANT);
    }
    let media = parts.apply_part(ImagePart::Canvas, media, theme);

    let toolbar_btn = |id: &str, lbl: &'static str, glyph: IconSource, rot: f32, disabled: bool, h: Option<rune::TxHandler>| {
        let mut ic = AntIcon::new(glyph)
            .size(18.0)
            .color(rgba(255, 255, 255, if disabled { 0.25 } else { 0.65 }));
        if rot.abs() > 0.1 {
            ic = ic.rotate(rot);
        }
        if !disabled {
            ic = ic.group_color(rgba(255, 255, 255, 0.85));
        }
        let mut b = el()
            .key(format!("{key}/{id}"))
            .role("button")
            .label(lbl)
            .w(42.0)
            .h(42.0)
            .center()
            .focusable(!disabled)
            .keyboard_focus_only()
            .child(ic.build(cx));
        if disabled {
            b.disabled(true).cursor(Cursor::NotAllowed)
        } else {
            b = b.hover_group_pointer().cursor(Cursor::Pointer);
            if let Some(cb) = h {
                b = b.on_press(cb);
            }
            b
        }
    };

    let single_circle_btn = |id: &str, lbl: &'static str, glyph: IconSource, disabled: bool, h: Option<rune::TxHandler>| {
        let mut ic = AntIcon::new(glyph)
            .size(18.0)
            .color(rgba(255, 255, 255, if disabled { 0.25 } else { 0.65 }));
        if !disabled {
            ic = ic.group_color(rgba(255, 255, 255, 0.85));
        }
        let mut b = el()
            .key(format!("{key}/{id}"))
            .role("button")
            .label(lbl)
            .w(42.0)
            .h(42.0)
            .radius(21.0)
            .fill(if disabled { Color::TRANSPARENT } else { rgba(0, 0, 0, 0.10) })
            .center()
            .focusable(!disabled)
            .keyboard_focus_only()
            .child(ic.build(cx));
        if disabled {
            b.disabled(true).cursor(Cursor::NotAllowed)
        } else {
            b = b
                .hover_group_pointer()
                .hover_fill(rgba(0, 0, 0, 0.20))
                .cursor(Cursor::Pointer);
            if let Some(cb) = h {
                b = b.on_press(cb);
            }
            b
        }
    };

    let close_btn = single_circle_btn("close", "close", (&crate::icons::CLOSE).into(), false, Some(close_h.clone()))
        .pin(None, Some(12.0), Some(12.0), None);

    let st_w = store.clone();
    let sc_w = scope.clone();
    let k_w = store_key.clone();
    let oz_w = on_zoom;

    let top_inset = cx.titlebar_top_inset();
    let mut modal = col()
        .key(format!("{key}/modal"))
        .role("dialog")
        .label(format!("{} preview", item.alt))
        .pin(Some(0.0), Some(top_inset), Some(0.0), Some(0.0))
        .paint_order(10)
        .fill(if mask_enabled {
            theme.color_bg_mask
        } else {
            Color::TRANSPARENT
        })
        .center();
    if mask_enabled && mask_blur {
        modal = modal.backdrop_blur(4.0);
    }
    if let Some(frk) = focus_return_key {
        modal = modal.focus_return(frk.to_owned());
    }
    let st_vp = store.clone();
    let sc_vp = scope.clone();
    let vp_k = vp_key;
    modal = modal
        .on_layout_any(move |rect, tx| {
            let w = rect[2].max(0.0);
            let h = rect[3].max(0.0);
            if w > 1.0 && h > 1.0 {
                let prev = st_vp.get::<ModalViewport>(&sc_vp, &vp_k).map(|v| v.0);
                let changed = prev.is_none_or(|p| (p[0] - w).abs() > 1.0 || (p[1] - h).abs() > 1.0);
                if changed {
                    st_vp.set(&sc_vp, &vp_k, ModalViewport([w, h]));
                    return;
                }
            }
            tx.live_only();
        })
        .child(rune_headless::scrim_handler(format!("{key}/backdrop"), close_h.clone()).a11y_hidden())
        .on_wheel_handler(rune::WheelHandler::from_erased(move |s, ev, tx| {
            let mag = (ev.dy.abs() / 100.0).min(1.0);
            if mag <= 1e-4 {
                return false;
            }
            let ratio = 1.0 + mag * scale_step;
            let zoom_in = ev.dy > 0.0;
            tx.instant();
            let next_z = if zoom_in {
                (transform.scale * ratio).clamp(min_scale, max_scale)
            } else {
                (transform.scale / ratio).clamp(min_scale, max_scale)
            };
            if let Some(cb) = &oz_w {
                cb(s, next_z, tx);
            } else {
                apply_transform_update(&st_w, &sc_w, &k_w, grouped, |t| {
                    t.scale = if zoom_in {
                        (t.scale * ratio).clamp(min_scale, max_scale)
                    } else {
                        (t.scale / ratio).clamp(min_scale, max_scale)
                    };
                    if t.scale <= min_scale + 1e-3 {
                        t.x = 0.0;
                        t.y = 0.0;
                    }
                });
            }
            true
        }));

    if let Some(step_fn) = on_step_index {
        modal = modal.on_key_handler(KeyHandler::from_erased(move |s, ev: &KeyEvent, tx| match ev.key {
            Key::Left => {
                tx.instant();
                step_fn(s, -1, tx);
                true
            }
            Key::Right => {
                tx.instant();
                step_fn(s, 1, tx);
                true
            }
            _ => false,
        }));
    }

    modal = modal.child(media);

    if is_group {
        let prev_btn = single_circle_btn("prev", "prev", (&crate::icons::LEFT).into(), !can_prev, prev_h)
            .pin(Some(12.0), None, None, None);
        let next_btn = single_circle_btn("next", "next", (&crate::icons::RIGHT).into(), !can_next, next_h)
            .pin(None, None, Some(12.0), None);
        modal = modal.child(prev_btn).child(next_btn);
    }

    if is_group || show_actions {
        let mut footer = col()
            .pin(Some(0.0), None, Some(0.0), Some(32.0))
            .center()
            .gap(16.0);
        if is_group {
            let count_txt = match count_render {
                Some(f) => f(idx + 1, total),
                None => format!("{} / {}", idx + 1, total),
            };
            let counter = el()
                .key(format!("{key}/counter"))
                .child(
                    text(count_txt)
                        .font(theme.font_tabular(theme.font_size))
                        .color(rgba(255, 255, 255, 0.65)),
                );
            footer = footer.child(parts.apply_part(ImagePart::Counter, counter, theme));
        }
        if show_actions {
            let toolbar = if let Some(tr) = toolbar_render {
                tr(&ctx_snapshot, cx)
            } else {
                let mut toolbar = row()
                    .key(format!("{key}/toolbar"))
                    .px(24.0)
                    .gap(12.0)
                    .center_y()
                    .radius(100.0)
                    .fill(rgba(0, 0, 0, 0.10))
                    .child(toolbar_btn("flipy", "flipY", (&crate::icons::SWAP).into(), 90.0, false, Some(flip_y_h)))
                    .child(toolbar_btn("flipx", "flipX", (&crate::icons::SWAP).into(), 0.0, false, Some(flip_x_h)))
                    .child(toolbar_btn("rotl", "rotateLeft", (&crate::icons::ROTATE_LEFT).into(), 0.0, false, Some(rot_l_h)))
                    .child(toolbar_btn("rotr", "rotateRight", (&crate::icons::ROTATE_RIGHT).into(), 0.0, false, Some(rot_r_h)))
                    .child(toolbar_btn("zout", "zoomOut", (&crate::icons::ZOOM_OUT).into(), 0.0, transform.scale <= min_scale + 0.001, Some(z_out_h)))
                    .child(toolbar_btn("zin", "zoomIn", (&crate::icons::ZOOM_IN).into(), 0.0, transform.scale >= max_scale - 0.001, Some(z_in_h)));
                if is_group {
                    toolbar = toolbar.child(toolbar_btn("reset", "reset", (&crate::icons::RELOAD).into(), 0.0, false, Some(reset_h)));
                }
                toolbar
            };
            footer = footer.child(parts.apply_part(ImagePart::Toolbar, toolbar, theme));
        }
        modal = modal.child(footer);
    }

    modal = modal.child(close_btn);
    if theme.motion {
        let m_anim = Anim::from(Curve::tween(0.30, Easing::cubic(0.0, 0.0, 0.2, 1.0)));
        modal = modal
            .transition(Transition::opacity())
            .transition_motion(m_anim, m_anim);
    } else {
        modal = modal
            .transition(Transition::none())
            .transition_motion(Anim::INSTANT, Anim::INSTANT);
    }
    modal = modal
        .modal_handler(false, close_h.clone())
        .on_escape_handler(close_h);
    parts.apply_part(ImagePart::Modal, modal, theme)
}
