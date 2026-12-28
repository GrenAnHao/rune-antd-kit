//! Top-level desktop window frame (`WindowFrame`) pairing a [`TitleBar`] with an inner body,
//! automatic OS-managed vs borderless chrome adaptation, and Rune `.window_resize(...)` strips.

use rune::{BoolHandler, Color, El, ResizeEdge, col, el};

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::{PartModifiers, Slot};
use antd_tokens::theme::AntTheme;

use super::{CaptionStyle, TitleBar, TitleBarRtState, WindowChromePart};

const TOP_EDGE: f32 = 4.0;
const SIDE_EDGE: f32 = 5.0;
const CORNER: f32 = 8.0;
const TOP_CORNER_H: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct WindowFocusRtState {
    focused: bool,
}

impl Default for WindowFocusRtState {
    fn default() -> Self {
        Self { focused: true }
    }
}

/// Top-level frameless desktop window shell pairing a [`TitleBar`] with an inner body surface,
/// active/inactive border tinting, rounded corner clipping, OS-managed frame deduplication,
/// optional Rune borderless resize edges, and automatic focus tracking.
pub struct WindowFrame {
    key: String,
    title_bar: Option<TitleBar>,
    show_title_bar: bool,
    title: Option<Slot>,
    caption_style: CaptionStyle,
    native_window: Option<bool>,
    show_border: Option<bool>,
    resizable_edges: Option<bool>,
    focused: Option<bool>,
    maximized: Option<bool>,
    radius: Option<f32>,
    bg: Option<Color>,
    body: Option<El>,
    parts: PartModifiers<WindowChromePart>,
}

impl WindowFrame {
    /// Creates a new [`WindowFrame`] keyed `key`.
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            title_bar: None,
            show_title_bar: true,
            title: None,
            caption_style: CaptionStyle::Auto,
            native_window: None,
            show_border: None,
            resizable_edges: None,
            focused: None,
            maximized: None,
            radius: None,
            bg: None,
            body: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn title_bar(mut self, bar: TitleBar) -> Self { self.title_bar = Some(bar); self }
    /// Controls whether [`WindowFrame`] renders a [`TitleBar`] above its body (`true` by default).
    /// Set to `false` when the app embeds its own [`TitleBar`] inside a split layout or memoized header.
    pub fn show_title_bar(mut self, show: bool) -> Self { self.show_title_bar = show; self }
    pub fn title(mut self, title: impl Into<Slot>) -> Self { self.title = Some(title.into()); self }
    pub fn caption_style(mut self, style: CaptionStyle) -> Self { self.caption_style = style; self }
    /// Overrides auto-detection of whether this frame represents a real Rune host window.
    pub fn native_window(mut self, native: bool) -> Self { self.native_window = Some(native); self }
    /// Overrides whether the 1px outer perimeter border is drawn.
    pub fn show_border(mut self, show: bool) -> Self { self.show_border = Some(show); self }
    /// Overrides whether borderless Rune `.window_resize(...)` edge and corner strips are mounted.
    pub fn resizable_edges(mut self, enabled: bool) -> Self { self.resizable_edges = Some(enabled); self }
    /// Controlled active/inactive window focus state (follows `UiCtx::window_chrome` when synced,
    /// or root `on_window_focus` when mounted standalone as the root element).
    pub fn focused(mut self, focused: bool) -> Self { self.focused = Some(focused); self }
    pub fn maximized(mut self, maximized: bool) -> Self { self.maximized = Some(maximized); self }
    pub fn radius(mut self, radius: f32) -> Self { self.radius = Some(radius.max(0.0)); self }
    pub fn bg(mut self, color: Color) -> Self { self.bg = Some(color); self }
    pub fn body(mut self, body: El) -> Self { self.body = Some(body); self }
    pub fn parts(mut self, parts: PartModifiers<WindowChromePart>) -> Self { self.parts.extend_from(parts); self }
    pub fn map_part(mut self, part: WindowChromePart, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self {
        self.parts.push_part(part, f);
        self
    }

    /// Builds the [`WindowFrame`] container around [`TitleBar`], body content, and optional
    /// borderless resize-edge hit strips.
    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let wc = cx.window_chrome();
        let is_native_window = self.native_window.unwrap_or(wc.is_some());
        let os_managed_frame = is_native_window && wc.is_some_and(|w| w.has_os_managed_frame());
        let is_full_screen = wc.is_some_and(|w| w.full_screen);
        let tiled = wc.and_then(|w| w.tiled_edges).unwrap_or_default();
        let is_tiled = tiled.any();

        let focus_store_key = format!("{}/window-focus", self.key);
        let controlled_focus = self
            .focused
            .or_else(|| wc.map(|w| w.focused))
            .map(|focused| WindowFocusRtState { focused });
        let is_focused = cx
            .store()
            .resolve_state(
                cx.scope(),
                &focus_store_key,
                controlled_focus.as_ref(),
                WindowFocusRtState::default,
            )
            .focused;

        let bar_key = self
            .title_bar
            .as_ref()
            .map_or_else(|| format!("{}/title-bar", self.key), |tb| tb.key.clone());
        let is_maximized = self
            .maximized
            .or_else(|| wc.map(|w| w.maximized))
            .unwrap_or_else(|| {
                cx.store()
                    .get::<TitleBarRtState>(cx.scope(), &bar_key)
                    .is_some_and(|st| st.maximized)
            });

        let bar = if self.show_title_bar {
            Some(match self.title_bar {
                Some(mut tb) => {
                    if tb.focused.is_none() {
                        tb.focused = Some(is_focused);
                    }
                    if tb.maximized.is_none() && self.maximized.is_some() {
                        tb.maximized = self.maximized;
                    }
                    if tb.native_window.is_none() && self.native_window.is_some() {
                        tb.native_window = self.native_window;
                    }
                    tb
                }
                None => {
                    let mut tb = TitleBar::new(format!("{}/title-bar", self.key))
                        .caption_style(self.caption_style)
                        .focused(is_focused);
                    if let Some(title) = self.title {
                        tb = tb.title(title);
                    }
                    if let Some(max) = self.maximized {
                        tb = tb.maximized(max);
                    }
                    if let Some(native) = self.native_window {
                        tb = tb.native_window(native);
                    }
                    tb
                }
            })
        } else {
            None
        };

        let radius = if is_maximized || is_full_screen || is_tiled {
            0.0
        } else if os_managed_frame {
            self.radius.unwrap_or(0.0)
        } else {
            self.radius.unwrap_or(theme.border_radius_lg)
        };
        let show_border = self
            .show_border
            .unwrap_or(!os_managed_frame && !is_maximized && !is_full_screen && !is_tiled);
        let border_c = if is_focused {
            theme.color_border
        } else {
            theme.color_border_secondary
        };

        let body_wrap = self.parts.apply_part(
            WindowChromePart::Body,
            col()
                .key(format!("{}/body", self.key))
                .w_full()
                .min_w(0.0)
                .grow(1.0)
                .min_h(0.0)
                .children(self.body),
            theme,
        );

        let mut frame = col()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .h_full()
            .min_h(0.0)
            .radius(radius)
            .fill(self.bg.unwrap_or(theme.color_bg_container));
        if radius > 0.0 {
            frame = frame.clip_rounded(radius);
        }
        if show_border {
            frame = frame.border(1.0, border_c);
        }
        if is_native_window
            && let Some(top) = wc.map(|w| w.insets.top).filter(|&t| t > 0.0)
        {
            frame = frame.pt(top);
        }
        if self.focused.is_none() && wc.is_none() {
            let store = cx.store().clone();
            let scope = cx.scope().to_owned();
            frame = frame.on_window_focus_handler(BoolHandler::from_erased(move |_, active, _| {
                store.set(&scope, &focus_store_key, WindowFocusRtState { focused: active });
            }));
        }

        if let Some(tb) = bar {
            frame = frame.child(tb.build(cx));
        }
        frame = frame.child(body_wrap);

        let mount_resize = self
            .resizable_edges
            .unwrap_or(is_native_window && !os_managed_frame)
            && !is_maximized
            && !is_full_screen;
        if mount_resize {
            if !tiled.top {
                frame = frame.child(
                    el().key(format!("{}/resize-north", self.key))
                        .pin(Some(CORNER), Some(0.0), Some(CORNER), None)
                        .h(TOP_EDGE)
                        .window_resize(ResizeEdge::North),
                );
            }
            if !tiled.bottom {
                frame = frame.child(
                    el().key(format!("{}/resize-south", self.key))
                        .pin(Some(CORNER), None, Some(CORNER), Some(0.0))
                        .h(SIDE_EDGE)
                        .window_resize(ResizeEdge::South),
                );
            }
            if !tiled.left {
                frame = frame.child(
                    el().key(format!("{}/resize-west", self.key))
                        .pin(Some(0.0), Some(TOP_EDGE), None, Some(CORNER))
                        .w(SIDE_EDGE)
                        .window_resize(ResizeEdge::West),
                );
            }
            if !tiled.right {
                frame = frame.child(
                    el().key(format!("{}/resize-east", self.key))
                        .pin(None, Some(TOP_EDGE), Some(0.0), Some(CORNER))
                        .w(SIDE_EDGE)
                        .window_resize(ResizeEdge::East),
                );
            }
            if !tiled.top && !tiled.left {
                frame = frame.child(
                    el().key(format!("{}/resize-northwest", self.key))
                        .pin(Some(0.0), Some(0.0), None, None)
                        .size(CORNER, TOP_CORNER_H)
                        .window_resize(ResizeEdge::NorthWest),
                );
            }
            if !tiled.top && !tiled.right {
                frame = frame.child(
                    el().key(format!("{}/resize-northeast", self.key))
                        .pin(None, Some(0.0), Some(0.0), None)
                        .size(CORNER, TOP_CORNER_H)
                        .window_resize(ResizeEdge::NorthEast),
                );
            }
            if !tiled.bottom && !tiled.left {
                frame = frame.child(
                    el().key(format!("{}/resize-southwest", self.key))
                        .pin(Some(0.0), None, None, Some(0.0))
                        .size(CORNER, CORNER)
                        .window_resize(ResizeEdge::SouthWest),
                );
            }
            if !tiled.bottom && !tiled.right {
                frame = frame.child(
                    el().key(format!("{}/resize-southeast", self.key))
                        .pin(None, None, Some(0.0), Some(0.0))
                        .size(CORNER, CORNER)
                        .window_resize(ResizeEdge::SouthEast),
                );
            }
        }

        self.parts.apply_root(frame, theme)
    }
}
