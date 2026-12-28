//! Ant Design `Image` (`AntImage`) and `ImagePreviewGroup` with real `rune::Pixels` decoding,
//! hover covers, watercolor progress placeholders, interactive lightbox (prev/next, zoom, wheel
//! zoom, double-click zoom, drag pan, rotate, flip X/Y), focus return, and semantic `ImagePart`
//! customization (`Data Display`).

use std::rc::Rc;

use rune::{Anim, Color, Cursor, Curve, El, SurfaceFit, Tx, col, el, row, text};

use crate::context::UiCtx;
use crate::icons::AntIcon;
use crate::primitives::{PartModifiers, Slot};
use crate::types::{hex, rgba};

#[path = "image_media.rs"]
pub mod image_media;
#[path = "image_modal.rs"]
mod image_modal;
#[path = "image_parts.rs"]
mod image_parts;
#[path = "image_preview.rs"]
pub mod image_preview;
#[path = "image_progress.rs"]
pub(crate) mod image_progress;
pub use image_media::ImageSource;
use image_media::ResolvedMedia;
use image_modal::build_preview_modal;
pub use image_parts::{
    ImageCoverPlacement, ImagePart, ImagePlaceholder, ImagePreviewCtx, ImageRenderFn,
    ImageTransform,
};
use image_parts::{ImageUiState, build_thumb_surface, resolve_thumb_dimensions};
pub use image_preview::{ImageGroupUiState, ImagePreviewGroup, PreviewImageItem};

/// Previewable `Image` frame (`AntImage`) with real decoded `Pixels`, hover preview cover,
/// lightbox mask blur/disable, watercolor progressive placeholders, fallback state, lazy
/// `cx.locale()` preview copy, and interactive lightbox modal emitted via `cx.push_modal(...)`.
pub struct AntImage {
    pub(crate) key: String,
    pub(crate) title: String,
    pub(crate) src: String,
    pub(crate) source: ImageSource,
    pub(crate) alt: String,
    pub(crate) alt_explicit: bool,
    pub(crate) preview_src: Option<String>,
    pub(crate) preview_source: ImageSource,
    pub(crate) blur_thumb: bool,
    pub(crate) width: Option<f32>,
    pub(crate) height: Option<f32>,
    pub(crate) radius: f32,
    pub(crate) fit: Option<SurfaceFit>,
    pub(crate) preview_enabled: bool,
    pub(crate) preview_text: Option<String>,
    pub(crate) preview_open: Option<bool>,
    pub(crate) hidden_trigger: bool,
    pub(crate) zoom: f32,
    pub(crate) rotation: f32,
    pub(crate) scale_step: f32,
    pub(crate) min_scale: f32,
    pub(crate) max_scale: f32,
    pub(crate) loading: bool,
    pub(crate) placeholder: Option<ImagePlaceholder>,
    pub(crate) fallback: bool,
    pub(crate) fallback_src: String,
    pub(crate) fallback_source: ImageSource,
    pub(crate) fallback_label: Option<String>,
    pub(crate) accent: Option<Color>,
    pub(crate) accent_end: Option<Color>,
    pub(crate) mask_enabled: bool,
    pub(crate) mask_blur: bool,
    pub(crate) cover_enabled: bool,
    pub(crate) cover: Option<Slot>,
    pub(crate) cover_placement: ImageCoverPlacement,
    pub(crate) custom_content: Option<Slot>,
    pub(crate) show_actions: bool,
    pub(crate) image_render: Option<ImageRenderFn>,
    pub(crate) toolbar_render: Option<ImageRenderFn>,
    pub(crate) on_open: Option<rune::TxHandler>,
    pub(crate) on_close: Option<rune::TxHandler>,
    pub(crate) on_open_change: Option<ImageBoolFn>,
    pub(crate) on_zoom: Option<ImageScalarFn>,
    pub(crate) on_rotate: Option<ImageScalarFn>,
    pub(crate) parts: PartModifiers<ImagePart>,
}

pub(crate) type ImageBoolFn = Rc<dyn Fn(rune::StateAccess<'_>, bool, &mut Tx)>;
pub(crate) type ImageScalarFn = Rc<dyn Fn(rune::StateAccess<'_>, f32, &mut Tx)>;

impl AntImage {
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        let title_str = title.into();
        Self {
            key: key.into(),
            src: String::new(),
            source: ImageSource::None,
            alt: title_str.clone(),
            alt_explicit: false,
            title: title_str,
            preview_src: None,
            preview_source: ImageSource::None,
            blur_thumb: false,
            width: None,
            height: None,
            radius: 0.0,
            fit: None,
            preview_enabled: true,
            preview_text: None,
            preview_open: None,
            hidden_trigger: false,
            zoom: 1.0,
            rotation: 0.0,
            scale_step: 0.5,
            min_scale: 1.0,
            max_scale: 50.0,
            loading: false,
            placeholder: None,
            fallback: false,
            fallback_src: String::new(),
            fallback_source: ImageSource::None,
            fallback_label: None,
            accent: None,
            accent_end: None,
            mask_enabled: true,
            mask_blur: false,
            cover_enabled: true,
            cover: None,
            cover_placement: ImageCoverPlacement::Center,
            custom_content: None,
            show_actions: true,
            image_render: None,
            toolbar_render: None,
            on_open: None,
            on_close: None,
            on_open_change: None,
            on_zoom: None,
            on_rotate: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn size(mut self, w: f32, h: f32) -> Self {
        self.width = Some(w.max(24.0));
        self.height = Some(h.max(24.0));
        self
    }

    /// Explicit thumbnail width in points; height preserves intrinsic aspect ratio when omitted.
    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w.max(24.0));
        self
    }

    /// Explicit thumbnail height in points; width preserves intrinsic aspect ratio when omitted.
    pub fn height(mut self, h: f32) -> Self {
        self.height = Some(h.max(24.0));
        self
    }

    /// Thumbnail corner radius (defaults to `0.0` matching Ant Design v6 `<Image>`).
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius.max(0.0);
        self
    }

    /// Image scaling mode (`SurfaceFit::Fit` or `SurfaceFit::Fill`) for decoded pixels.
    pub fn fit(mut self, fit: SurfaceFit) -> Self {
        self.fit = Some(fit);
        self
    }

    pub fn src(mut self, src: impl Into<String>) -> Self {
        self.src = src.into();
        self
    }

    /// Supplies a decoded `rune::Pixels` handle for the thumbnail.
    pub fn pixels(mut self, pixels: rune::Pixels) -> Self {
        self.source = ImageSource::Pixels(pixels);
        self
    }

    /// Supplies compressed bytes (`&'static [u8]`, `Arc<[u8]>`, `Vec<u8>`) decoded via Rune codecs.
    pub fn bytes(mut self, bytes: impl Into<ImageSource>) -> Self {
        self.source = bytes.into();
        self
    }

    /// Supplies an explicit [`ImageSource`] payload.
    pub fn source(mut self, source: ImageSource) -> Self {
        self.source = source;
        self
    }

    pub fn alt(mut self, alt: impl Into<String>) -> Self {
        self.alt = alt.into();
        self.alt_explicit = true;
        self
    }

    /// Sets a separate high-res preview image URL/data-URI/label shown in the lightbox modal.
    pub fn preview_src(mut self, src: impl Into<String>) -> Self {
        self.preview_src = Some(src.into());
        self
    }

    /// Sets a separate `rune::Pixels` handle for the lightbox modal.
    pub fn preview_pixels(mut self, pixels: rune::Pixels) -> Self {
        self.preview_source = ImageSource::Pixels(pixels);
        self
    }

    /// Sets separate compressed bytes for the lightbox modal.
    pub fn preview_bytes(mut self, bytes: impl Into<ImageSource>) -> Self {
        self.preview_source = bytes.into();
        self
    }

    /// Sets an explicit [`ImageSource`] for the lightbox modal.
    pub fn preview_source(mut self, source: ImageSource) -> Self {
        self.preview_source = source;
        self
    }

    /// Toggles blurred low-res thumbnail styling.
    pub fn blur_thumb(mut self, blurred: bool) -> Self {
        self.blur_thumb = blurred;
        self
    }

    /// Enables or disables click-to-preview lightbox (`Image preview={false}`).
    pub fn preview(mut self, enabled: bool) -> Self {
        self.preview_enabled = enabled;
        self
    }

    /// Hides the thumbnail trigger element (`display: none`) while still hosting controlled lightbox state.
    pub fn hidden_trigger(mut self, hidden: bool) -> Self {
        self.hidden_trigger = hidden;
        self
    }

    /// Overrides the hover veil preview copy (defaults to `cx.locale().image.preview`).
    pub fn preview_text(mut self, label: impl Into<String>) -> Self {
        self.preview_text = Some(label.into());
        self
    }

    /// Sets controlled open state and initial zoom factor.
    pub fn preview_open(mut self, open: bool, zoom: f32) -> Self {
        self.preview_open = Some(open);
        self.zoom = zoom.clamp(self.min_scale, self.max_scale);
        self
    }

    /// Controlled preview modal open flag (`preview.open`).
    pub fn open(mut self, open: bool) -> Self {
        self.preview_open = Some(open);
        self
    }

    pub fn rotation(mut self, degrees: f32) -> Self {
        self.rotation = degrees;
        self
    }

    /// Zoom step multiplier increment (`preview.scaleStep`, default `0.5`).
    pub fn scale_step(mut self, step: f32) -> Self {
        self.scale_step = step.clamp(0.05, 5.0);
        self
    }

    /// Minimum and maximum scale bounds (default `1.0..=50.0`).
    pub fn scale_range(mut self, min_scale: f32, max_scale: f32) -> Self {
        let min_s = min_scale.max(0.1);
        let max_s = max_scale.max(min_s + 0.1);
        self.min_scale = min_s;
        self.max_scale = max_s;
        self.zoom = self.zoom.clamp(min_s, max_s);
        self
    }

    /// Toggles active placeholder/loading presentation (`placeholder`).
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// Configures progressive watercolor or custom loading placeholder (`image/demo/placeholder.tsx`).
    pub fn placeholder(mut self, placeholder: ImagePlaceholder) -> Self {
        self.placeholder = Some(placeholder);
        self
    }

    /// Forces official broken-image fallback surface (`image/demo/fallback.tsx`).
    pub fn fallback(mut self, failed: bool) -> Self {
        self.fallback = failed;
        self
    }

    /// Sets fallback image URL / data URI rendered when image loading fails.
    pub fn fallback_src(mut self, src: impl Into<String>) -> Self {
        self.fallback_src = src.into();
        self
    }

    /// Sets fallback compressed image bytes rendered when loading fails.
    pub fn fallback_bytes(mut self, bytes: impl Into<ImageSource>) -> Self {
        self.fallback_source = bytes.into();
        self
    }

    /// Sets fallback `rune::Pixels` handle rendered when loading fails.
    pub fn fallback_pixels(mut self, pixels: rune::Pixels) -> Self {
        self.fallback_source = ImageSource::Pixels(pixels);
        self
    }

    /// Sets explicit fallback [`ImageSource`] rendered when loading fails.
    pub fn fallback_source(mut self, source: ImageSource) -> Self {
        self.fallback_source = source;
        self
    }

    pub fn fallback_label(mut self, label: impl Into<String>) -> Self {
        self.fallback_label = Some(label.into());
        self
    }

    pub fn accent(mut self, color: Color) -> Self {
        self.accent = Some(color);
        self
    }

    pub fn gradient(mut self, start: Color, end: Color) -> Self {
        self.accent = Some(start);
        self.accent_end = Some(end);
        self
    }

    /// Controls lightbox modal backdrop dimming (`preview.mask: false` hides the dark backdrop).
    pub fn mask_enabled(mut self, enabled: bool) -> Self {
        self.mask_enabled = enabled;
        self
    }

    /// Applies backdrop blur onto the lightbox modal mask (`preview.mask: { blur: true }`).
    pub fn mask_blur(mut self, blur: bool) -> Self {
        self.mask_blur = blur;
        self
    }

    /// Enables or disables the thumbnail hover cover (`preview.cover`).
    pub fn cover_enabled(mut self, enabled: bool) -> Self {
        self.cover_enabled = enabled;
        self
    }

    /// Custom cover element displayed on hover (`preview.cover`).
    pub fn cover(mut self, cover: impl Into<Slot>) -> Self {
        self.cover = Some(cover.into());
        self
    }

    /// Alignment of preview cover inside the thumbnail (`preview.cover.placement`).
    pub fn cover_placement(mut self, placement: ImageCoverPlacement) -> Self {
        self.cover_placement = placement;
        self
    }

    /// Custom visual artwork inside the thumbnail frame (e.g. brand SVG or vector card).
    pub fn custom_content(mut self, content: impl Into<Slot>) -> Self {
        self.custom_content = Some(content.into());
        self
    }

    /// Hides the bottom action toolbar (`actionsRender: () => null`).
    pub fn no_actions(mut self) -> Self {
        self.show_actions = false;
        self
    }

    /// Custom lightbox media renderer (`preview.imageRender`).
    pub fn image_render(mut self, f: impl Fn(&ImagePreviewCtx, &UiCtx) -> El + 'static) -> Self {
        self.image_render = Some(Rc::new(f));
        self
    }

    /// Custom lightbox bottom toolbar renderer (`preview.actionsRender` / `toolbarRender`).
    pub fn toolbar_render(mut self, f: impl Fn(&ImagePreviewCtx, &UiCtx) -> El + 'static) -> Self {
        self.toolbar_render = Some(Rc::new(f));
        self
    }

    pub fn on_open<S: 'static>(mut self, f: impl Fn(&mut S) + 'static) -> Self {
        self.on_open = Some(rune::TxHandler::new(move |s: &mut S, _| f(s)));
        self
    }

    pub fn on_close<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.on_close = Some(rune::TxHandler::new(f));
        self
    }

    /// Controlled preview visibility callback (`preview.onOpenChange`).
    pub fn on_open_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, bool, &mut Tx) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(move |s: rune::StateAccess<'_>, open, tx| {
            f(s.downcast::<S>(), open, tx)
        }));
        self
    }

    pub fn on_zoom<S: 'static>(mut self, f: impl Fn(&mut S, f32, &mut Tx) + 'static) -> Self {
        self.on_zoom = Some(Rc::new(move |s: rune::StateAccess<'_>, z, tx| {
            f(s.downcast::<S>(), z, tx)
        }));
        self
    }

    pub fn on_rotate<S: 'static>(mut self, f: impl Fn(&mut S, f32, &mut Tx) + 'static) -> Self {
        self.on_rotate = Some(Rc::new(move |s: rune::StateAccess<'_>, d, tx| {
            f(s.downcast::<S>(), d, tx)
        }));
        self
    }

    /// Replaces semantic part modifiers for this `AntImage`.
    pub fn parts(mut self, parts: PartModifiers<ImagePart>) -> Self {
        self.parts = parts;
        self
    }

    /// Appends a root-level modifier on this `AntImage`.
    pub fn map_root(mut self, f: impl Fn(El, &crate::theme::AntTheme) -> El + 'static) -> Self {
        self.parts.push_root(f);
        self
    }

    /// Appends a modifier targeting a specific [`ImagePart`].
    pub fn map_part(
        mut self,
        part: ImagePart,
        f: impl Fn(El, &crate::theme::AntTheme) -> El + 'static,
    ) -> Self {
        self.parts.push_part(part, f);
        self
    }

    pub fn build(mut self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let locale = cx.locale();
        let store = cx.store();
        let scope = cx.scope();
        let thumb_key = format!("{}/thumb", self.key);

        let thumb_max_side =
            ((self.width.or(self.height).unwrap_or(240.0) * 2.0).ceil() as u32).clamp(256, 1024);
        let resolved_thumb = if self.hidden_trigger || self.fallback {
            ResolvedMedia::default()
        } else {
            image_media::resolve_media(
                cx,
                &self.key,
                "thumb",
                &self.source,
                &self.src,
                thumb_max_side,
            )
        };

        let (eff_w, eff_h) = resolve_thumb_dimensions(
            self.width,
            self.height,
            resolved_thumb.intrinsic,
            (180.0, 120.0),
        );

        let progress_only = matches!(&self.placeholder, Some(ImagePlaceholder::Progress { .. }))
            && self.source.is_none()
            && self.src.is_empty();
        if !self.hidden_trigger && (self.loading || progress_only)
            && let Some(ph) = self.placeholder.take() {
                return self.build_placeholder_box(cx, &thumb_key, eff_w, eff_h, ph);
            }

        if !self.hidden_trigger && (self.fallback || resolved_thumb.failed) {
            let fb_media = image_media::resolve_media(
                cx,
                &self.key,
                "fallback",
                &self.fallback_source,
                &self.fallback_src,
                thumb_max_side,
            );
            let (fb_w, fb_h) = resolve_thumb_dimensions(
                self.width,
                self.height,
                fb_media.intrinsic,
                (eff_w, eff_h),
            );
            let lbl = if self.alt_explicit {
                self.alt.clone()
            } else if let Some(fl) = &self.fallback_label {
                fl.clone()
            } else {
                self.alt.clone()
            };
            let thumb = if let Some(fb_px) = fb_media.pixels {
                el().key(thumb_key)
                    .role("img")
                    .label(lbl)
                    .w(fb_w)
                    .h(fb_h)
                    .radius(self.radius)
                    .clip_rounded(self.radius)
                    .pixels_fit(&fb_px, self.fit.unwrap_or(SurfaceFit::Fit))
            } else {
                let mut box_el = col()
                    .key(thumb_key)
                    .role("img")
                    .label(lbl)
                    .w(fb_w)
                    .h(fb_h)
                    .radius(self.radius)
                    .clip_rounded(self.radius)
                    .fill(if theme.dark {
                        theme.color_fill_tertiary
                    } else {
                        hex(0xF5F5F5)
                    })
                    .center()
                    .gap(8.0)
                    .child(
                        AntIcon::new(&crate::icons::PICTURE)
                            .size(28.0)
                            .color(theme.color_text_quaternary)
                            .build(cx),
                    );
                if let Some(fl) = self.fallback_label {
                    box_el = box_el.child(
                        text(fl)
                            .font(theme.font_sm())
                            .color(theme.color_text_tertiary),
                    );
                }
                box_el
            };
            let thumb = self.parts.apply_part(ImagePart::Thumb, thumb, theme);
            return self.parts.apply_root(thumb, theme);
        }

        let snap = store
            .get::<ImageUiState>(scope, &self.key)
            .unwrap_or_default();
        let controlled_open =
            self.preview_open.is_some() || self.on_open.is_some() || self.on_open_change.is_some();
        let is_open = self.preview_enabled && self.preview_open.unwrap_or(snap.open);
        let mut transform = snap.transform;
        if self.on_zoom.is_some() || (!snap.interacted && (self.zoom - 1.0).abs() > 1e-4) {
            transform.scale = self.zoom;
        }
        if self.on_rotate.is_some() || (!snap.interacted && self.rotation.abs() > 1e-4) {
            transform.rotate = self.rotation;
        }

        let c1 = self.accent.unwrap_or(theme.primary.base);
        let c2 = self.accent_end.unwrap_or(theme.info.hover);
        let preview_lbl = self
            .preview_text
            .clone()
            .unwrap_or_else(|| locale.image.preview.clone());

        let thumb = if self.hidden_trigger {
            el().key(thumb_key.clone()).size(0.0, 0.0).a11y_hidden()
        } else {
            let mut t_el = build_thumb_surface(
                cx,
                &thumb_key,
                &self.title,
                &self.alt,
                self.alt_explicit,
                &preview_lbl,
                eff_w,
                eff_h,
                self.radius,
                c1,
                c2,
                self.preview_enabled,
                self.blur_thumb,
                resolved_thumb.pixels.as_ref(),
                self.fit,
                self.custom_content.clone(),
            );

            if self.preview_enabled {
                if self.cover_enabled || self.cover.is_some() {
                    let fade_anim = if theme.motion {
                        Anim::from(Curve::tween(0.30, rune::Easing::EASE))
                    } else {
                        Anim::INSTANT
                    };
                    let mut cover_wrap = match self.cover_placement {
                        ImageCoverPlacement::Center => col()
                            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                            .center(),
                        ImageCoverPlacement::Top => col()
                            .pin(Some(0.0), Some(0.0), Some(0.0), None)
                            .py(8.0)
                            .center(),
                        ImageCoverPlacement::Bottom => col()
                            .pin(Some(0.0), None, Some(0.0), Some(0.0))
                            .py(8.0)
                            .center(),
                    }
                    .radius(self.radius)
                    .fill(rgba(0, 0, 0, 0.30))
                    .group_opacity(0.0, 1.0)
                    .group_motion(fade_anim, fade_anim)
                    .a11y_hidden();
                    let cover_el = match self.cover.clone() {
                        Some(slot) => slot.render_styled(cx, theme.font_base(), Color::WHITE),
                        None => row()
                            .center_y()
                            .gap(6.0)
                            .child(
                                AntIcon::new(&crate::icons::EYE)
                                    .size(15.0)
                                    .color(Color::WHITE)
                                    .build(cx),
                            )
                            .child(
                                text(preview_lbl.clone())
                                    .font(theme.font_base())
                                    .color(Color::WHITE),
                            ),
                    };
                    let cover_el = self.parts.apply_part(ImagePart::Cover, cover_el, theme);
                    cover_wrap = self
                        .parts
                        .apply_part(ImagePart::Mask, cover_wrap.child(cover_el), theme);
                    t_el = t_el.child(cover_wrap);
                }

                t_el = t_el
                    .hover_group_pointer()
                    .cursor(Cursor::Pointer)
                    .focusable(true)
                    .keyboard_focus_only()
                    .press_on_return();

                let open_change = self.on_open_change.clone();
                let user_open = self.on_open.clone();
                let st = store.clone();
                let sc = scope.to_owned();
                let k = self.key.clone();
                let init_zoom = self.zoom;
                let init_rot = self.rotation;
                t_el = t_el.on_press(rune::TxHandler::from_erased(move |mut s, tx| {
                    if !controlled_open {
                        st.update(&sc, &k, ImageUiState::default, |state| {
                            state.open = true;
                            state.interacted = false;
                            state.transform = ImageTransform {
                                scale: init_zoom,
                                rotate: init_rot,
                                ..ImageTransform::default()
                            };
                        });
                    }
                    if let Some(oc) = &open_change {
                        oc(s.reborrow(), true, tx);
                    }
                    if let Some(oh) = &user_open {
                        oh.call(s, tx);
                    }
                }));
            }
            t_el
        };

        if is_open {
            let st_cl = store.clone();
            let sc_cl = scope.to_owned();
            let k_cl = self.key.clone();
            let user_close = self.on_close.clone();
            let open_change = self.on_open_change.clone();
            let close_h = rune::TxHandler::from_erased(move |mut s, tx| {
                st_cl.update(&sc_cl, &k_cl, ImageUiState::default, |state| {
                    state.open = false;
                });
                if let Some(oc) = &open_change {
                    oc(s.reborrow(), false, tx);
                }
                if let Some(ch) = &user_close {
                    ch.call(s, tx);
                }
            });

            let has_separate_preview = !self.preview_source.is_none() || self.preview_src.is_some();
            let modal_src = if let Some(ps) = &self.preview_src {
                ps.clone()
            } else if self.src.is_empty() {
                self.title.clone()
            } else {
                self.src.clone()
            };
            let modal_source = if has_separate_preview {
                self.preview_source.clone()
            } else if let Some(px) = resolved_thumb.pixels.clone() {
                ImageSource::Pixels(px)
            } else {
                self.source.clone()
            };

            let item = PreviewImageItem {
                title: self.title.clone(),
                src: modal_src,
                source: modal_source,
                preview_src: self.preview_src.clone(),
                preview_source: self.preview_source.clone(),
                alt: self.alt.clone(),
                alt_explicit: self.alt_explicit,
                width: eff_w,
                height: eff_h,
                radius: self.radius,
                blur_thumb: self.blur_thumb,
                fit: self.fit,
                accent: c1,
                accent_end: c2,
                custom_content: self.custom_content.clone(),
            };

            let modal = build_preview_modal(
                cx,
                &self.key,
                (!self.hidden_trigger).then_some(thumb_key.as_str()),
                &[item],
                0,
                transform,
                self.scale_step,
                self.min_scale,
                self.max_scale,
                self.mask_enabled,
                self.mask_blur,
                self.show_actions,
                None,
                self.image_render.as_ref(),
                self.toolbar_render.as_ref(),
                None,
                None,
                self.on_zoom.clone(),
                self.on_rotate.clone(),
                close_h,
                None,
                &self.parts,
            );
            cx.push_modal(modal);
        }

        let thumb = self.parts.apply_part(ImagePart::Thumb, thumb, theme);
        self.parts.apply_root(thumb, theme)
    }

    fn build_placeholder_box(
        &self,
        cx: &UiCtx,
        thumb_key: &str,
        width: f32,
        height: f32,
        placeholder: ImagePlaceholder,
    ) -> El {
        let theme = cx.theme();
        let mut box_el = col()
            .key(thumb_key)
            .role("status")
            .w(width)
            .h(height)
            .radius(self.radius)
            .clip_rounded(self.radius)
            .center();
        box_el = match placeholder {
            ImagePlaceholder::Progress { percent, label } => {
                box_el.child(image_progress::build_watercolor_progress(cx, percent, label, self.radius))
            }
            ImagePlaceholder::Custom(slot) => box_el
                .fill(theme.color_fill_quaternary)
                .child(slot.render_el(cx)),
        };
        let box_el = self.parts.apply_part(ImagePart::Thumb, box_el, theme);
        self.parts.apply_root(box_el, theme)
    }
}
