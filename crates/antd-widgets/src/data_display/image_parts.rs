//! Shared types, placeholder/transform structs, intrinsic dimension solver, and thumbnail surface
//! builder for `AntImage` and `ImagePreviewGroup` (`Data Display`).

use std::rc::Rc;

use rune::{Color, El, SurfaceFit, col, el, text};

use crate::context::UiCtx;
use crate::icons::AntIcon;
use crate::primitives::Slot;
use crate::types::rgba;

/// Semantic sub-part keys for customizing `AntImage` and `ImagePreviewGroup`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImagePart {
    Root,
    Thumb,
    Mask,
    Cover,
    Modal,
    Canvas,
    Toolbar,
    Counter,
}

/// Vertical alignment of custom preview cover content inside the thumbnail mask.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImageCoverPlacement {
    #[default]
    Center,
    Top,
    Bottom,
}

/// Transform state active inside the image preview lightbox.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImageTransform {
    pub scale: f32,
    pub rotate: f32,
    pub flip_x: bool,
    pub flip_y: bool,
    pub x: f32,
    pub y: f32,
}

impl Default for ImageTransform {
    fn default() -> Self {
        Self {
            scale: 1.0,
            rotate: 0.0,
            flip_x: false,
            flip_y: false,
            x: 0.0,
            y: 0.0,
        }
    }
}

/// Snapshot & action handles passed into custom `image_render` / `toolbar_render` callbacks.
#[derive(Clone)]
pub struct ImagePreviewCtx {
    pub current: usize,
    pub total: usize,
    pub title: String,
    pub src: String,
    pub alt: String,
    pub width: f32,
    pub height: f32,
    pub accent: Color,
    pub accent_end: Color,
    pub transform: ImageTransform,
    pub min_scale: f32,
    pub max_scale: f32,
    pub can_prev: bool,
    pub can_next: bool,
    pub on_prev: Option<rune::TxHandler>,
    pub on_next: Option<rune::TxHandler>,
    pub on_flip_x: rune::TxHandler,
    pub on_flip_y: rune::TxHandler,
    pub on_rotate_left: rune::TxHandler,
    pub on_rotate_right: rune::TxHandler,
    pub on_zoom_out: rune::TxHandler,
    pub on_zoom_in: rune::TxHandler,
    pub on_reset: rune::TxHandler,
    pub on_close: rune::TxHandler,
}

pub type ImageRenderFn = Rc<dyn Fn(&ImagePreviewCtx, &UiCtx) -> El>;

/// Placeholder configuration for loading / progressive `AntImage` surfaces (`image/demo/placeholder.tsx`).
#[derive(Clone)]
pub enum ImagePlaceholder {
    /// Ant Design v6 watercolor frosted progress placeholder (`placeholder={{ progress: ... }}`).
    Progress {
        percent: Option<f32>,
        label: Option<String>,
    },
    /// Arbitrary custom placeholder element (`Slot`).
    Custom(Slot),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ImageUiState {
    pub(crate) open: bool,
    pub(crate) transform: ImageTransform,
    pub(crate) interacted: bool,
}

impl Default for ImageUiState {
    fn default() -> Self {
        Self {
            open: false,
            transform: ImageTransform::default(),
            interacted: false,
        }
    }
}

pub(crate) fn resolve_thumb_dimensions(
    width: Option<f32>,
    height: Option<f32>,
    intrinsic: Option<[u32; 2]>,
    fallback_size: (f32, f32),
) -> (f32, f32) {
    match (width, height) {
        (Some(w), Some(h)) => (w.max(24.0), h.max(24.0)),
        (Some(w), None) => {
            let h = match intrinsic {
                Some([iw, ih]) if iw > 0 && ih > 0 => w * (ih as f32 / iw as f32),
                _ => w,
            };
            (w.max(24.0), h.max(24.0))
        }
        (None, Some(h)) => {
            let w = match intrinsic {
                Some([iw, ih]) if iw > 0 && ih > 0 => h * (iw as f32 / ih as f32),
                _ => h,
            };
            (w.max(24.0), h.max(24.0))
        }
        (None, None) => match intrinsic {
            Some([iw, ih]) if iw > 0 && ih > 0 => {
                let w = 200.0_f32;
                (w, (w * (ih as f32 / iw as f32)).max(24.0))
            }
            _ => (fallback_size.0.max(24.0), fallback_size.1.max(24.0)),
        },
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn build_thumb_surface(
    cx: &UiCtx,
    thumb_key: &str,
    title: &str,
    alt: &str,
    alt_explicit: bool,
    preview_lbl: &str,
    width: f32,
    height: f32,
    radius: f32,
    c1: Color,
    c2: Color,
    preview_enabled: bool,
    blur_thumb: bool,
    pixels: Option<&rune::Pixels>,
    fit: Option<SurfaceFit>,
    custom_content: Option<Slot>,
) -> El {
    let theme = cx.theme();
    let label = if alt_explicit {
        alt.to_owned()
    } else if !title.is_empty() {
        format!("{preview_lbl} {title}")
    } else {
        preview_lbl.to_owned()
    };

    let mut thumb = col()
        .key(thumb_key)
        .role(if preview_enabled { "button" } else { "img" })
        .label(label)
        .w(width)
        .h(height)
        .radius(radius)
        .clip_rounded(radius);

    if let Some(px) = pixels {
        thumb = match fit {
            Some(f) => thumb.pixels_fit(px, f),
            None => thumb.pixels(px),
        };
    } else if let Some(content) = custom_content {
        thumb = thumb
            .linear_gradient(0.8, &[(0.0, c1), (1.0, c2)])
            .center()
            .child(content.render_el(cx));
    } else {
        thumb = thumb
            .linear_gradient(0.8, &[(0.0, c1), (1.0, c2)])
            .center()
            .gap(6.0)
            .child(
                AntIcon::new(&crate::icons::PICTURE)
                    .size(26.0)
                    .color(Color::WHITE)
                    .build(cx),
            )
            .child(text(title.to_owned()).font(theme.font_sm()).color(Color::WHITE));
    }

    if blur_thumb {
        thumb = thumb.child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .fill(rgba(255, 255, 255, 0.10))
                .backdrop_blur(6.0)
                .inert()
                .a11y_hidden(),
        );
    }
    thumb
}
