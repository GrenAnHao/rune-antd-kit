//! Interactive viewport screenshot crop overlay (`ScreenshotOverlay`) using a zero-overhead
//! 4-rectangle dimmed cutout mask, 8-handle 1:1 `DragSession` resizing, tabular `W × H` HUD,
//! and localized action bar with `Enter` confirm and `Escape` rollback/cancel.

mod render;

use std::rc::Rc;

use rune::{El, StateAccess, Tx};

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::theme::AntTheme;

/// Semantic sub-parts exposed by [`ScreenshotOverlay`] for [`PartModifiers<ScreenshotPart>`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScreenshotPart {
    Overlay,
    Dimmer,
    SelectionBox,
    Handle,
    SizeHud,
    Toolbar,
}

/// Normalized rectangle in window coordinates returned by [`ScreenshotOverlay`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CropRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl CropRect {
    /// Creates a normalized crop rectangle with non-negative dimensions.
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        let nx = if width < 0.0 { x + width } else { x };
        let ny = if height < 0.0 { y + height } else { y };
        Self {
            x: nx.max(0.0),
            y: ny.max(0.0),
            width: width.abs(),
            height: height.abs(),
        }
    }

    /// Constructs a normalized rectangle from two arbitrary corner points inside `[0..max_w, 0..max_h]`.
    pub fn from_points(x0: f32, y0: f32, x1: f32, y1: f32, max_w: f32, max_h: f32) -> Self {
        let ax = x0.clamp(0.0, max_w);
        let ay = y0.clamp(0.0, max_h);
        let bx = x1.clamp(0.0, max_w);
        let by = y1.clamp(0.0, max_h);
        Self {
            x: ax.min(bx),
            y: ay.min(by),
            width: (bx - ax).abs(),
            height: (by - ay).abs(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.width < 1.0 || self.height < 1.0
    }
}

pub type ScreenshotSelectionFn = Rc<dyn Fn(StateAccess<'_>, Option<CropRect>, &mut Tx)>;
pub type ScreenshotConfirmFn = Rc<dyn Fn(StateAccess<'_>, CropRect, &mut Tx)>;
pub type ScreenshotActionFn = Rc<dyn Fn(StateAccess<'_>, &mut Tx)>;
pub type ScreenshotOpenFn = Rc<dyn Fn(StateAccess<'_>, bool, &mut Tx)>;

/// Full-viewport modal region cropper emitted into `cx.push_modal(...)` when active.
#[derive(Clone)]
pub struct ScreenshotOverlay {
    pub(crate) key: String,
    pub(crate) open: Option<bool>,
    pub(crate) default_open: bool,
    pub(crate) selection: Option<Option<CropRect>>,
    pub(crate) default_selection: Option<CropRect>,
    pub(crate) min_size: (f32, f32),
    pub(crate) backdrop_opacity: f32,
    pub(crate) focus_return: Option<String>,
    pub(crate) on_selection_change: Option<ScreenshotSelectionFn>,
    pub(crate) on_confirm: Option<ScreenshotConfirmFn>,
    pub(crate) on_copy: Option<ScreenshotConfirmFn>,
    pub(crate) on_cancel: Option<ScreenshotActionFn>,
    pub(crate) on_open_change: Option<ScreenshotOpenFn>,
    pub(crate) parts: PartModifiers<ScreenshotPart>,
}

impl ScreenshotOverlay {
    /// Creates an interactive [`ScreenshotOverlay`] scoped by `key`.
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            open: None,
            default_open: false,
            selection: None,
            default_selection: None,
            min_size: (12.0, 12.0),
            backdrop_opacity: 0.48,
            focus_return: None,
            on_selection_change: None,
            on_confirm: None,
            on_copy: None,
            on_cancel: None,
            on_open_change: None,
            parts: PartModifiers::default(),
        }
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    pub fn selection(mut self, rect: Option<CropRect>) -> Self {
        self.selection = Some(rect);
        self
    }

    pub fn default_selection(mut self, rect: Option<CropRect>) -> Self {
        self.default_selection = rect;
        self
    }

    pub fn min_size(mut self, min_w: f32, min_h: f32) -> Self {
        self.min_size = (min_w.max(4.0), min_h.max(4.0));
        self
    }

    pub fn backdrop_opacity(mut self, opacity: f32) -> Self {
        self.backdrop_opacity = opacity.clamp(0.1, 0.85);
        self
    }

    pub fn focus_return(mut self, key: impl Into<String>) -> Self {
        self.focus_return = Some(key.into());
        self
    }

    pub fn on_selection_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, Option<CropRect>, &mut Tx) + 'static,
    ) -> Self {
        let cb = Rc::new(f);
        self.on_selection_change = Some(Rc::new(move |sa, r, tx| {
            if let Some(s) = sa.cast::<S>() {
                cb(s, r, tx);
            }
        }));
        self
    }

    pub fn on_confirm<S: 'static>(
        mut self,
        f: impl Fn(&mut S, CropRect, &mut Tx) + 'static,
    ) -> Self {
        let cb = Rc::new(f);
        self.on_confirm = Some(Rc::new(move |sa, r, tx| {
            if let Some(s) = sa.cast::<S>() {
                cb(s, r, tx);
            }
        }));
        self
    }

    pub fn on_copy<S: 'static>(
        mut self,
        f: impl Fn(&mut S, CropRect, &mut Tx) + 'static,
    ) -> Self {
        let cb = Rc::new(f);
        self.on_copy = Some(Rc::new(move |sa, r, tx| {
            if let Some(s) = sa.cast::<S>() {
                cb(s, r, tx);
            }
        }));
        self
    }

    pub fn on_cancel<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        let cb = Rc::new(f);
        self.on_cancel = Some(Rc::new(move |sa, tx| {
            if let Some(s) = sa.cast::<S>() {
                cb(s, tx);
            }
        }));
        self
    }

    pub fn on_open_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, bool, &mut Tx) + 'static,
    ) -> Self {
        let cb = Rc::new(f);
        self.on_open_change = Some(Rc::new(move |sa, open, tx| {
            if let Some(s) = sa.cast::<S>() {
                cb(s, open, tx);
            }
        }));
        self
    }

    pub fn map_root<F>(mut self, f: F) -> Self
    where
        F: Fn(El, &AntTheme) -> El + 'static,
    {
        self.parts.push_root(f);
        self
    }

    pub fn map_part<F>(mut self, part: ScreenshotPart, f: F) -> Self
    where
        F: Fn(El, &AntTheme) -> El + 'static,
    {
        self.parts.push_part(part, f);
        self
    }

    pub fn parts(mut self, parts: PartModifiers<ScreenshotPart>) -> Self {
        self.parts.extend_from(parts);
        self
    }

    /// Emits the screenshot crop overlay via `cx.push_modal` when open and returns a zero-size stub.
    pub fn build(self, cx: &UiCtx) -> El {
        render::build_screenshot_overlay(self, cx)
    }
}

#[cfg(test)]
mod tests;
