//! Media cache (`data:image/*` + local paths) and zoom/pan modal image preview lightbox for
//! [`super::Markdown`].

use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use antd_primitives::context::UiCtx;
use antd_primitives::core_icons;
use antd_primitives::icons::AntIcon;
use antd_primitives::primitives::{IconSource, PartModifiers};
use antd_tokens::types::rgba;
use rune::{
    Anim, Color, Cursor, Curve, Drag, Easing, El, Image, ImageCache, Phase, Transition, Tx,
    TxHandler, col, el, row, text,
};

use super::render::MarkdownUiState;
use super::{MarkdownPart, MarkdownPreviewChangeFn};

const MIN_ZOOM: f32 = 0.25;
const MAX_ZOOM: f32 = 5.0;
const ZOOM_STEP: f32 = 1.25;
const MAX_CACHE_ENTRIES: usize = 128;

/// `WidgetStore`-scoped image decoder cache owned per Markdown subtree scope.
#[derive(Clone)]
pub(crate) struct MarkdownMediaCache {
    cache: Rc<ImageCache>,
    has_waker: bool,
    resolved: HashMap<String, Option<Image>>,
}

impl Default for MarkdownMediaCache {
    fn default() -> Self {
        Self {
            cache: Rc::new(ImageCache::new(Arc::new(|| {}))),
            has_waker: false,
            resolved: HashMap::new(),
        }
    }
}

fn make_image_cache(waker_info: Option<(rune::Waker, Arc<std::sync::atomic::AtomicU64>)>) -> (Rc<ImageCache>, bool) {
    if let Some((w, media_gen)) = waker_info {
        let cb: rune::Waker = Arc::new(move || {
            media_gen.fetch_add(1, std::sync::atomic::Ordering::Release);
            w();
        });
        (Rc::new(ImageCache::new(cb)), true)
    } else {
        (Rc::new(ImageCache::new(Arc::new(|| {}))), false)
    }
}

/// Decodes a `data:image/...` URI into `(mime, bytes)`.
pub(crate) fn decode_data_image_uri(uri: &str) -> Option<(String, Vec<u8>)> {
    let rest = uri.strip_prefix("data:")?;
    let comma = rest.find(',')?;
    let meta = &rest[..comma];
    let payload = &rest[comma + 1..];

    let mut is_base64 = false;
    let mut mime = "";
    for (idx, part) in meta.split(';').enumerate() {
        let p = part.trim();
        if idx == 0 {
            mime = p;
        } else if p.eq_ignore_ascii_case("base64") {
            is_base64 = true;
        }
    }
    if !mime.to_ascii_lowercase().starts_with("image/") {
        return None;
    }
    let bytes = if is_base64 {
        decode_base64(payload)?
    } else {
        percent_decode(payload)
    };
    (!bytes.is_empty()).then(|| (mime.to_ascii_lowercase(), bytes))
}

fn decode_base64(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf = 0u32;
    let mut bits = 0u8;
    for b in input.bytes() {
        if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
            continue;
        }
        if b == b'=' {
            break;
        }
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        };
        buf = (buf << 6) | u32::from(val);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
            buf &= (1u32 << bits) - 1;
        }
    }
    Some(out)
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn percent_decode(input: &str) -> Vec<u8> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    out
}

/// Resolves an image source from caller resolver, inline `data:image/*` URI, or local path,
/// storing decoded handles inside `cx.store()` under `(cx.scope(), cache_key)`.
pub(crate) fn resolve_image_cached(
    cx: &UiCtx,
    cache_key: &str,
    src: &str,
    custom: Option<&super::MarkdownImageResolver>,
    scale: f32,
) -> Option<Image> {
    if let Some(resolver) = custom
        && let Some(img) = resolver(src)
    {
        return Some(img);
    }

    let store = cx.store();
    let scope = cx.scope();
    let waker_info = super::render::media_waker_handle(store);
    let has_live_waker = waker_info.is_some();
    if let Some(entry) = store.get::<MarkdownMediaCache>(scope, cache_key)
        && (entry.has_waker || !has_live_waker)
        && let Some(cached) = entry.resolved.get(src)
    {
        return match cached {
            Some(img) if img.error().is_some() => {
                // Prune failed async handle so we stop retaining its error state.
                store.update_silent(scope, cache_key, MarkdownMediaCache::default, |mc| {
                    mc.resolved.insert(src.to_owned(), None);
                });
                None
            }
            Some(img) => Some(img.clone()),
            None => None,
        };
    }

    let is_data = src.starts_with("data:");
    let is_remote = src.starts_with("http://")
        || src.starts_with("https://")
        || src.starts_with("blob:")
        || src.starts_with("//");
    if !is_data && is_remote {
        return None;
    }

    let mut decoded: Option<Image> = None;
    let init_waker = waker_info.clone();
    store.update_silent(scope, cache_key, move || {
        let (cache, has_waker) = make_image_cache(init_waker);
        MarkdownMediaCache {
            cache,
            has_waker,
            resolved: HashMap::new(),
        }
    }, |mc| {
        if !mc.has_waker && let Some(w) = waker_info {
            let (cache, has_waker) = make_image_cache(Some(w));
            mc.cache = cache;
            mc.has_waker = has_waker;
            mc.resolved.clear();
        }
        if mc.resolved.len() >= MAX_CACHE_ENTRIES {
            mc.resolved.clear();
        }
        if is_data {
            if let Some((mime, bytes)) = decode_data_image_uri(src) {
                let img = mc.cache.load_mime(bytes, &mime, 512.0, scale.max(1.0));
                #[cfg(not(target_arch = "wasm32"))]
                {
                    let _ = img.wait();
                    let ok = img.is_ready() && img.error().is_none();
                    decoded = ok.then_some(img);
                    mc.resolved.insert(src.to_owned(), decoded.clone());
                }
                #[cfg(target_arch = "wasm32")]
                {
                    // `Image::wait()` cannot block on wasm32, and `ImageCache` holds only a Weak
                    // handle while `rune-kit-core` immediately drops unready images in `.filter()`.
                    // Retain the pending `Image` in `mc.resolved` so the browser async decode task
                    // stays alive until it finishes and wakes Rune via `SharedMediaWaker`.
                    if img.error().is_some() {
                        mc.resolved.insert(src.to_owned(), None);
                    } else {
                        decoded = Some(img.clone());
                        mc.resolved.insert(src.to_owned(), Some(img));
                    }
                }
            } else {
                mc.resolved.insert(src.to_owned(), None);
            }
        } else {
            let path = Path::new(src);
            if path.is_file() {
                let img = mc.cache.file(path, 512.0, scale.max(1.0));
                if img.error().is_some() {
                    mc.resolved.insert(src.to_owned(), None);
                } else {
                    decoded = Some(img.clone());
                    mc.resolved.insert(src.to_owned(), Some(img));
                }
            } else {
                mc.resolved.insert(src.to_owned(), None);
            }
        }
    });
    decoded
}

pub(crate) struct ImageLightboxArgs<'a> {
    pub(crate) root_key: &'a str,
    pub(crate) image: &'a Image,
    pub(crate) alt: &'a str,
    pub(crate) trigger_key: &'a str,
    pub(crate) state: &'a MarkdownUiState,
    pub(crate) on_preview_change: Option<MarkdownPreviewChangeFn>,
    pub(crate) parts: &'a PartModifiers<MarkdownPart>,
}

/// Builds the modal zoom/pan image preview lightbox emitted via `cx.push_modal`.
pub(crate) fn build_image_lightbox_modal(cx: &UiCtx, args: ImageLightboxArgs<'_>) -> El {
    let ant = cx.theme();
    let loc = &cx.locale_ext::<crate::locale::DesktopLocale>().markdown;
    let store = cx.store();
    let scope = cx.scope().to_owned();
    let key = args.root_key;
    let zoom = args.state.lb_zoom.clamp(MIN_ZOOM, MAX_ZOOM);
    let pan = args.state.lb_pan;

    let close_h = {
        let st = store.clone();
        let sc = scope.clone();
        let k = key.to_owned();
        let cb = args.on_preview_change.clone();
        TxHandler::from_erased(move |sa, tx| {
            st.update(&sc, &k, MarkdownUiState::default, |s| {
                s.lb_open = false;
                s.lb_src.clear();
                s.lb_alt.clear();
                s.lb_zoom = 1.0;
                s.lb_pan = [0.0, 0.0];
            });
            if let Some(f) = &cb {
                f(sa, false, tx);
            }
        })
    };

    let zoom_out_h = {
        let st = store.clone();
        let sc = scope.clone();
        let k = key.to_owned();
        TxHandler::from_erased(move |_, _| {
            st.update(&sc, &k, MarkdownUiState::default, |s| {
                s.lb_zoom = (s.lb_zoom / ZOOM_STEP).clamp(MIN_ZOOM, MAX_ZOOM);
                if s.lb_zoom <= 1.0 + 1e-3 {
                    s.lb_pan = [0.0, 0.0];
                }
            });
        })
    };

    let zoom_in_h = {
        let st = store.clone();
        let sc = scope.clone();
        let k = key.to_owned();
        TxHandler::from_erased(move |_, _| {
            st.update(&sc, &k, MarkdownUiState::default, |s| {
                s.lb_zoom = (s.lb_zoom * ZOOM_STEP).clamp(MIN_ZOOM, MAX_ZOOM);
            });
        })
    };

    let reset_h = {
        let st = store.clone();
        let sc = scope.clone();
        let k = key.to_owned();
        TxHandler::from_erased(move |_, _| {
            st.update(&sc, &k, MarkdownUiState::default, |s| {
                s.lb_zoom = 1.0;
                s.lb_pan = [0.0, 0.0];
            });
        })
    };

    let dbl_zoom_h = {
        let st = store.clone();
        let sc = scope.clone();
        let k = key.to_owned();
        TxHandler::from_erased(move |_, _| {
            st.update(&sc, &k, MarkdownUiState::default, |s| {
                if (s.lb_zoom - 1.0).abs() > 0.05 {
                    s.lb_zoom = 1.0;
                    s.lb_pan = [0.0, 0.0];
                } else {
                    s.lb_zoom = 1.75;
                }
            });
        })
    };

    let pan_drag = {
        let st = store.clone();
        let sc = scope.clone();
        let k = key.to_owned();
        let start_pan = pan;
        rune::DragHandler::from_erased(move |_, d: &mut Drag, tx: &mut Tx| match d.phase {
            Phase::Down => d.set_data_rect([start_pan[0], start_pan[1], 0.0, 0.0]),
            Phase::Move => {
                if d.dx.abs() > 0.5 || d.dy.abs() > 0.5 {
                    let [sx0, sy0, _, _] = d.data_rect();
                    tx.instant();
                    st.update(&sc, &k, MarkdownUiState::default, |s| {
                        s.lb_pan = [sx0 + d.dx, sy0 + d.dy];
                    });
                }
            }
            Phase::Up if d.cancelled() => {
                let [sx0, sy0, _, _] = d.data_rect();
                st.update(&sc, &k, MarkdownUiState::default, |s| {
                    s.lb_pan = [sx0, sy0];
                });
            }
            Phase::Up => {}
        })
    };

    let [iw, ih] = args.image.size().unwrap_or([320, 200]);
    let max_stage_w = (ant.viewport_width * 0.82).clamp(260.0, 1280.0);
    let max_stage_h = 620.0_f32.min((ant.viewport_width * 0.56).max(240.0));
    let fit_scale = (max_stage_w / (iw.max(1) as f32))
        .min(max_stage_h / (ih.max(1) as f32))
        .min(1.5);
    let draw_w = ((iw.max(1) as f32) * fit_scale).max(48.0);
    let draw_h = ((ih.max(1) as f32) * fit_scale).max(48.0);

    let img_card = col()
        .padding(16.0)
        .radius(ant.border_radius_lg)
        .fill(ant.color_bg_container)
        .border(1.0, ant.color_border_secondary)
        .box_shadow(rune::Shadow {
            y: 12.0,
            blur: 32.0,
            color: Color::BLACK.alpha(0.32),
            ..rune::Shadow::default()
        })
        .center()
        .child(
            el().key(format!("{key}/lightbox-image"))
                .role("img")
                .label(if args.alt.is_empty() {
                    loc.preview_image.clone()
                } else {
                    args.alt.to_owned()
                })
                .size(draw_w, draw_h)
                .radius(ant.border_radius)
                .pixels(args.image.pixels()),
        );

    let tf_anim = if ant.motion {
        Anim::from(Curve::tween(0.20, Easing::cubic(0.0, 0.0, 0.2, 1.0)))
    } else {
        Anim::INSTANT
    };
    let stage = el()
        .key(format!("{key}/lightbox-stage"))
        .offset(pan[0], pan[1])
        .offset_motion(tf_anim)
        .scale(zoom)
        .scale_motion(tf_anim)
        .cursor(Cursor::Grab)
        .on_drag_handler(pan_drag)
        .on_double_press(dbl_zoom_h)
        .child(img_card);

    let tb_btn = |id: &str,
                  lbl: &str,
                  icon_src: IconSource,
                  disabled: bool,
                  handler: TxHandler| {
        let fg = rgba(255, 255, 255, if disabled { 0.30 } else { 0.88 });
        let btn = el()
            .key(format!("{key}/lb-{id}"))
            .role("button")
            .label(lbl.to_owned())
            .size(34.0, 34.0)
            .radius(17.0)
            .center()
            .focusable(!disabled)
            .keyboard_focus_only()
            .press_on_return()
            .child(AntIcon::new(icon_src).size(15.0).color(fg).build(cx));
        if disabled {
            btn.disabled(true).cursor(Cursor::NotAllowed)
        } else {
            btn.hover_fill(rgba(255, 255, 255, 0.14))
                .cursor(Cursor::Pointer)
                .on_press(handler)
        }
    };

    let zoom_pct = format!("{}%", (zoom * 100.0).round() as i32);
    let toolbar = row()
        .key(format!("{key}/lightbox-toolbar"))
        .px(10.0)
        .py(4.0)
        .gap(4.0)
        .center_y()
        .radius(999.0)
        .fill(rgba(20, 20, 24, 0.78))
        .border(1.0, rgba(255, 255, 255, 0.14))
        .child(tb_btn(
            "zout",
            &loc.zoom_out,
            (&core_icons::ZOOM_OUT).into(),
            zoom <= MIN_ZOOM + 1e-3,
            zoom_out_h,
        ))
        .child(
            el().px(6.0).min_w(52.0).center().child(
                text(zoom_pct)
                    .font(ant.font_tabular((ant.font_size - 1.0).max(12.0)))
                    .color(rgba(255, 255, 255, 0.92)),
            ),
        )
        .child(tb_btn(
            "zin",
            &loc.zoom_in,
            (&core_icons::ZOOM_IN).into(),
            zoom >= MAX_ZOOM - 1e-3,
            zoom_in_h,
        ))
        .child(tb_btn(
            "reset",
            &loc.reset_zoom,
            (&core_icons::RELOAD).into(),
            false,
            reset_h,
        ));

    let footer = col()
        .pin(Some(0.0), None, Some(0.0), Some(24.0))
        .items_center()
        .gap(8.0)
        .child(toolbar)
        .child(
            el().px(10.0)
                .py(3.0)
                .radius(999.0)
                .fill(rgba(20, 20, 24, 0.56))
                .child(
                    text(loc.lightbox_hint.clone())
                        .font(ant.font_sm())
                        .color(rgba(255, 255, 255, 0.88)),
                ),
        );

    let close_btn = el()
        .key(format!("{key}/lightbox-close"))
        .role("button")
        .label(loc.close_preview.clone())
        .pin(None, Some(16.0), Some(16.0), None)
        .size(38.0, 38.0)
        .radius(19.0)
        .fill(rgba(20, 20, 24, 0.56))
        .border(1.0, rgba(255, 255, 255, 0.16))
        .hover_fill(rgba(20, 20, 24, 0.80))
        .center()
        .cursor(Cursor::Pointer)
        .focusable(true)
        .keyboard_focus_only()
        .press_on_return()
        .on_press(close_h.clone())
        .child(
            AntIcon::new(&core_icons::CLOSE)
                .size(15.0)
                .color(rgba(255, 255, 255, 0.90))
                .build(cx),
        );

    let st_w = store.clone();
    let sc_w = scope;
    let k_w = key.to_owned();
    let top_inset = cx.titlebar_top_inset();
    let mut modal = col()
        .key(format!("{key}/lightbox"))
        .role("dialog")
        .label(if args.alt.is_empty() {
            loc.preview_image.clone()
        } else {
            args.alt.to_owned()
        })
        .pin(Some(0.0), Some(top_inset), Some(0.0), Some(0.0))
        .paint_order(10)
        .fill(ant.color_bg_mask)
        .center()
        .focus_return(args.trigger_key.to_owned())
        .child(
            rune_headless::scrim_handler(format!("{key}/lightbox-scrim"), close_h.clone())
                .a11y_hidden(),
        )
        .on_wheel_handler(rune::WheelHandler::from_erased(move |_, ev, tx| {
            if !ev.dy.is_finite() || ev.dy.abs() < 1e-4 {
                return false;
            }
            let ratio = if ev.dy > 0.0 { 1.0 / 1.15 } else { 1.15 };
            tx.instant();
            st_w.update(&sc_w, &k_w, MarkdownUiState::default, |s| {
                s.lb_zoom = (s.lb_zoom * ratio).clamp(MIN_ZOOM, MAX_ZOOM);
                if s.lb_zoom <= 1.0 + 1e-3 {
                    s.lb_pan = [0.0, 0.0];
                }
            });
            true
        }))
        .child(stage)
        .child(footer)
        .child(close_btn);

    if ant.motion {
        let m_anim = Anim::from(Curve::tween(0.24, Easing::cubic(0.0, 0.0, 0.2, 1.0)));
        modal = modal
            .transition(Transition::opacity())
            .transition_motion(m_anim, m_anim);
    } else {
        modal = modal
            .transition(Transition::none())
            .transition_motion(Anim::INSTANT, Anim::INSTANT);
    }

    let modal = modal
        .modal_handler(false, close_h.clone())
        .on_escape_handler(close_h);

    args.parts.apply_part(MarkdownPart::Lightbox, modal, ant)
}
