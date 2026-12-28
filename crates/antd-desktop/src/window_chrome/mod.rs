//! Rune-native desktop window chrome (`TitleBar` and `WindowFrame`).
//!
//! When [`UiCtx`] carries live Rune window metrics via [`UiCtx::with_rune_window`], [`TitleBar`]
//! integrates directly with `rune::App::titlebar`, [`rune::ChromeInsets`],
//! [`El::window_drag`](rune::El::window_drag) / [`El::window_drag_only`](rune::El::window_drag_only) /
//! [`El::window_drag_thresholded`](rune::El::window_drag_thresholded), `Cx::window_focused`,
//! `Cx::is_maximized`, `Cx::is_full_screen`, and `Cx::window_actions`. On Windows with
//! `App::titlebar(Titlebar::new(h))`, empty drag spacers remain bare so Windows answers
//! `HTCAPTION` (preserving Aero Snap, double-click zoom, and the right-click window menu) and
//! reserves exact space for Rune's native caption buttons (preserving Windows 11 Snap Layouts).
//!
//! Without [`UiCtx::with_rune_window`] (e.g. embedded mock windows in `antd-gallery` or
//! standalone tests), [`TitleBar`] falls back automatically to `HostAction` mode backed by
//! `DesktopHost` and `WidgetStore` without dragging or closing the host OS window.

use std::rc::Rc;

use rune::{ChromeInsets, Color, Cursor, Drag, El, Phase, StateAccess, TextStyle, Tx, TxHandler, el, row};

use antd_primitives::context::{UiCtx, WindowChromeState};
use antd_primitives::host::WindowAction;
use antd_primitives::icons::{AntIcon, CLOSE};
use antd_primitives::primitives::{IconSource, PartModifiers, Slot};
use antd_tokens::locale::AntLocale;
use antd_tokens::theme::{AntTheme, DensityProfile};
use antd_tokens::types::hex;

use crate::locale::DesktopLocale;

mod frame;
#[cfg(test)]
mod tests;

pub use frame::WindowFrame;

/// Platform caption button presentation style for [`TitleBar`] and [`WindowFrame`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CaptionStyle {
    /// Resolves to [`Self::Native`] when synced with an OS/Rune-managed titlebar or explicit
    /// non-zero [`ChromeInsets`]; otherwise [`Self::MacOs`] on macOS and [`Self::Windows`]
    /// elsewhere.
    #[default]
    Auto,
    /// Delegates caption buttons to Rune / the OS (`App::titlebar`) and reserves
    /// [`ChromeInsets::leading`] and [`ChromeInsets::trailing`] space.
    Native,
    /// Right-aligned Windows 10/11 caption buttons (`Minimize`, `Maximize/Restore`, `Close`).
    Windows,
    /// Left-aligned macOS traffic-light circles (`Close`, `Minimize`, `Maximize/Zoom`).
    MacOs,
    /// Hides built-in platform caption buttons so callers can supply custom controls.
    None,
}

impl CaptionStyle {
    /// Resolves [`Self::Auto`] into a concrete self-drawn platform style (`MacOs` on macOS,
    /// `Windows` elsewhere).
    pub const fn resolve(self) -> Self {
        match self {
            Self::Auto if cfg!(target_os = "macos") => Self::MacOs,
            Self::Auto => Self::Windows,
            other => other,
        }
    }

    /// Resolves [`Self::Auto`] taking live Rune [`WindowChromeState`] and any explicit
    /// [`ChromeInsets`] override into account.
    pub fn resolve_for_chrome(
        self,
        chrome: Option<WindowChromeState>,
        explicit_insets: Option<ChromeInsets>,
    ) -> Self {
        match self {
            Self::Auto => {
                if explicit_insets.is_some_and(|i| i.leading > 0.0 || i.trailing > 0.0)
                    || chrome.is_some_and(|w| {
                        w.has_native_controls()
                            || w.full_screen
                            || w.decoration_mode == rune::DecorationMode::Server
                    })
                {
                    Self::Native
                } else {
                    Self::Auto.resolve()
                }
            }
            other => other,
        }
    }
}

/// Controls how empty regions of a [`TitleBar`] initiate window dragging.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TitleBarDragMode {
    /// Uses Rune native [`El::window_drag`] (or [`El::window_drag_only`] when double-click
    /// maximize is disabled or unavailable) when synced with a Rune window, and falls back to
    /// [`Self::HostAction`] for embedded mock previews.
    #[default]
    Auto,
    /// Attaches [`El::window_drag`] on the bar and keeps spacers bare (preserving `HTCAPTION`,
    /// double-click maximize, Aero Snap, and the Windows system menu).
    Native,
    /// Attaches [`El::window_drag_only`] on the bar and keeps spacers bare (dragging and system
    /// menu work, double-click zoom is suppressed).
    NativeDragOnly,
    /// Attaches [`El::window_drag_thresholded`] on the bar and keeps spacers bare so drags wait
    /// for the system drag threshold on Windows.
    NativeThresholded,
    /// Emits [`WindowAction::StartDrag`] (and optional `ToggleMaximize` on double press) via
    /// `DesktopHost` / `on_action` instead of attaching Rune's native `.window_drag*()`.
    HostAction,
    /// Disables dragging on the titlebar and spacers.
    Disabled,
}

/// Updates Rune's global caption-button accessibility labels (`rune::set_labels`) from
/// [`DesktopLocale::window_chrome`] for the supplied [`AntLocale`].
pub fn sync_rune_caption_labels(locale: &AntLocale) {
    let wc = locale.ext::<DesktopLocale>().window_chrome.clone();
    rune::set_labels(move |label| match label {
        rune::Label::Minimize => Some(wc.minimize.clone()),
        rune::Label::Maximize => Some(wc.maximize.clone()),
        rune::Label::Restore => Some(wc.restore.clone()),
        rune::Label::Close => Some(wc.close.clone()),
        _ => None,
    });
}

/// Semantic sub-part identifiers for [`TitleBar`] and [`WindowFrame`] customization via
/// [`PartModifiers<WindowChromePart>`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WindowChromePart {
    Root,
    TitleBar,
    DragSpacer,
    Leading,
    Center,
    Trailing,
    CaptionControls,
    MinimizeButton,
    MaximizeButton,
    CloseButton,
    Body,
}

/// Type-erased callback invoked when a titlebar drag or caption button emits a [`WindowAction`].
pub type WindowActionFn = Rc<dyn Fn(StateAccess<'_>, WindowAction, &mut Tx)>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct TitleBarRtState {
    pub(super) maximized: bool,
}

// Private caption button helper carrying layout, hover/press palette, and action handler.
#[allow(clippy::too_many_arguments)]
fn win_caption_btn(
    key: String,
    tip: &str,
    w: f32,
    h: f32,
    hover_bg: Color,
    press_bg: Color,
    hover_group: bool,
    handler: TxHandler,
    glyph: El,
) -> El {
    let mut btn = el()
        .key(key)
        .role("button")
        .label(tip.to_owned())
        .help(tip.to_owned())
        .w(w)
        .h(h)
        .center()
        .fill(Color::TRANSPARENT)
        .hover_fill(hover_bg)
        .press_fill(press_bg)
        .cursor(Cursor::Pointer)
        .focusable(true)
        .keyboard_focus_only()
        .press_on_return()
        .on_press(handler)
        .child(glyph);
    if hover_group {
        btn = btn.hover_group_pointer();
    }
    btn
}

fn mac_traffic_dot(
    key: String,
    tip: &str,
    rest_bg: Color,
    active_bg: Color,
    rim_color: Color,
    handler: TxHandler,
    glyph: El,
) -> El {
    let circle = el()
        .w(12.0)
        .h(12.0)
        .radius(6.0)
        .fill(rest_bg)
        .group_fill(active_bg)
        .border(0.5, rim_color)
        .center()
        .child(glyph.group_opacity(0.0, 1.0));
    el().key(key)
        .role("button")
        .label(tip.to_owned())
        .help(tip.to_owned())
        .w(14.0)
        .h(14.0)
        .center()
        .cursor(Cursor::Pointer)
        .focusable(true)
        .keyboard_focus_only()
        .press_on_return()
        .on_press(handler)
        .child(circle)
}

fn mac_zoom_glyph(key: String, is_restore: bool, ink: Color) -> El {
    if is_restore {
        let top_right = el()
            .w(3.0)
            .h(3.0)
            .border_sides([0.0, 0.0, 1.25, 1.25], ink)
            .pin(None, Some(0.0), Some(0.0), None);
        let bot_left = el()
            .w(3.0)
            .h(3.0)
            .border_sides([1.25, 1.25, 0.0, 0.0], ink)
            .pin(Some(0.0), None, None, Some(0.0));
        el().key(key).w(6.0).h(6.0).inert().child(top_right).child(bot_left)
    } else {
        let top_left = el()
            .w(3.5)
            .h(3.5)
            .border_sides([1.25, 0.0, 0.0, 1.25], ink)
            .pin(Some(0.0), Some(0.0), None, None);
        let bot_right = el()
            .w(3.5)
            .h(3.5)
            .border_sides([0.0, 1.25, 1.25, 0.0], ink)
            .pin(None, None, Some(0.0), Some(0.0));
        el().key(key).w(6.0).h(6.0).inert().child(top_left).child(bot_right)
    }
}

/// Customizable desktop title bar with isolated interactive slots, Rune-native drag regions or
/// host-action drag spacers, OS/platform caption controls, focus/unfocused tinting, and lazy
/// `DesktopLocale` tooltips.
pub struct TitleBar {
    pub(super) key: String,
    title: Option<Slot>,
    icon: Option<IconSource>,
    leading: Option<Slot>,
    center: Option<Slot>,
    trailing: Option<Slot>,
    caption_style: CaptionStyle,
    drag_mode: TitleBarDragMode,
    pub(super) native_window: Option<bool>,
    native_actions: Option<bool>,
    chrome_insets: Option<ChromeInsets>,
    pub(super) focused: Option<bool>,
    pub(super) maximized: Option<bool>,
    minimizable: bool,
    maximizable: bool,
    closable: bool,
    double_click_maximize: Option<bool>,
    height: Option<f32>,
    bg: Option<Color>,
    unfocused_bg: Option<Color>,
    show_bottom_border: bool,
    minimize_tooltip: Option<String>,
    maximize_tooltip: Option<String>,
    restore_tooltip: Option<String>,
    close_tooltip: Option<String>,
    on_action: Option<WindowActionFn>,
    parts: PartModifiers<WindowChromePart>,
}

impl TitleBar {
    /// Creates a new [`TitleBar`] keyed `key` with [`CaptionStyle::Auto`] and default caption controls.
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            title: None,
            icon: None,
            leading: None,
            center: None,
            trailing: None,
            caption_style: CaptionStyle::Auto,
            drag_mode: TitleBarDragMode::Auto,
            native_window: None,
            native_actions: None,
            chrome_insets: None,
            focused: None,
            maximized: None,
            minimizable: true,
            maximizable: true,
            closable: true,
            double_click_maximize: None,
            height: None,
            bg: None,
            unfocused_bg: None,
            show_bottom_border: true,
            minimize_tooltip: None,
            maximize_tooltip: None,
            restore_tooltip: None,
            close_tooltip: None,
            on_action: None,
            parts: PartModifiers::new(),
        }
    }

    /// Title / icon / leading / center / trailing slots and caption style.
    pub fn title(mut self, title: impl Into<Slot>) -> Self { self.title = Some(title.into()); self }
    pub fn icon(mut self, icon: impl Into<IconSource>) -> Self { self.icon = Some(icon.into()); self }
    pub fn leading(mut self, slot: impl Into<Slot>) -> Self { self.leading = Some(slot.into()); self }
    pub fn center(mut self, slot: impl Into<Slot>) -> Self { self.center = Some(slot.into()); self }
    pub fn trailing(mut self, slot: impl Into<Slot>) -> Self { self.trailing = Some(slot.into()); self }
    pub fn caption_style(mut self, style: CaptionStyle) -> Self { self.caption_style = style; self }
    /// Selects whether titlebar drag spacers use Rune native `.window_drag*()`, `HostAction`, or no drag.
    pub fn drag_mode(mut self, mode: TitleBarDragMode) -> Self { self.drag_mode = mode; self }
    /// Overrides auto-detection of whether this bar controls a real Rune host window.
    pub fn native_window(mut self, native: bool) -> Self { self.native_window = Some(native); self }
    /// Overrides whether self-drawn caption buttons dispatch [`WindowAction::dispatch_tx`] automatically.
    pub fn native_actions(mut self, enabled: bool) -> Self { self.native_actions = Some(enabled); self }
    /// Overrides the [`ChromeInsets`] reserved under [`CaptionStyle::Native`] (useful for previews).
    pub fn chrome_insets(mut self, insets: ChromeInsets) -> Self { self.chrome_insets = Some(insets); self }
    /// Controls active/unfocused window contrast tinting (when omitted, follows `UiCtx::window_chrome`).
    pub fn focused(mut self, focused: bool) -> Self { self.focused = Some(focused); self }
    /// Controlled maximized state (renders Restore when `true`, Maximize when `false`).
    pub fn maximized(mut self, maximized: bool) -> Self { self.maximized = Some(maximized); self }
    pub fn minimizable(mut self, enabled: bool) -> Self { self.minimizable = enabled; self }
    pub fn maximizable(mut self, enabled: bool) -> Self { self.maximizable = enabled; self }
    pub fn closable(mut self, enabled: bool) -> Self { self.closable = enabled; self }
    pub fn double_click_maximize(mut self, enabled: bool) -> Self { self.double_click_maximize = Some(enabled); self }
    pub fn height(mut self, height: f32) -> Self {
        if height.is_finite() && height > 0.0 { self.height = Some(height); }
        self
    }
    pub fn bg(mut self, color: Color) -> Self { self.bg = Some(color); self }
    pub fn unfocused_bg(mut self, color: Color) -> Self { self.unfocused_bg = Some(color); self }
    pub fn show_bottom_border(mut self, show: bool) -> Self { self.show_bottom_border = show; self }
    pub fn minimize_tooltip(mut self, text: impl Into<String>) -> Self { self.minimize_tooltip = Some(text.into()); self }
    pub fn maximize_tooltip(mut self, text: impl Into<String>) -> Self { self.maximize_tooltip = Some(text.into()); self }
    pub fn restore_tooltip(mut self, text: impl Into<String>) -> Self { self.restore_tooltip = Some(text.into()); self }
    pub fn close_tooltip(mut self, text: impl Into<String>) -> Self { self.close_tooltip = Some(text.into()); self }

    /// Typed callback notified whenever a [`WindowAction`] is dispatched (in addition to `cx.host()`).
    pub fn on_action<S: 'static>(mut self, f: impl Fn(&mut S, WindowAction, &mut Tx) + 'static) -> Self {
        self.on_action = Some(Rc::new(move |s, action, tx| f(s.downcast::<S>(), action, tx)));
        self
    }

    /// State-independent callback notified whenever a [`WindowAction`] is dispatched.
    pub fn on_action_any(mut self, f: impl Fn(WindowAction, &mut Tx) + 'static) -> Self {
        self.on_action = Some(Rc::new(move |_, action, tx| f(action, tx)));
        self
    }

    /// Attaches a [`PartModifiers<WindowChromePart>`] collection.
    pub fn parts(mut self, parts: PartModifiers<WindowChromePart>) -> Self { self.parts.extend_from(parts); self }

    /// Appends a modifier targeting a specific [`WindowChromePart`].
    pub fn map_part(mut self, part: WindowChromePart, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self {
        self.parts.push_part(part, f);
        self
    }

    fn default_height(theme: &AntTheme) -> f32 {
        match theme.density {
            DensityProfile::IdeDense => 30.0,
            DensityProfile::DesktopCompact => 34.0,
            DensityProfile::Compact => 36.0,
            DensityProfile::Standard => 40.0,
        }
    }

    fn resolved_colors(&self, theme: &AntTheme, focused: bool) -> (Color, Color, Color) {
        if focused {
            (self.bg.unwrap_or(theme.color_bg_container), theme.color_text, theme.color_text)
        } else {
            (self.unfocused_bg.unwrap_or(theme.color_bg_layout), theme.color_text_tertiary, theme.color_text_tertiary)
        }
    }

    // Private title-bar drag spacer builder parameterized by host mode and maximize flags.
    #[allow(clippy::too_many_arguments)]
    fn build_drag_spacer(
        &self,
        cx: &UiCtx,
        spacer_key: String,
        drag_label: &str,
        bar_h: f32,
        effective_drag_mode: TitleBarDragMode,
        effective_maximizable: bool,
        controlled_max: bool,
    ) -> El {
        let theme = cx.theme();
        let spacer = if effective_drag_mode == TitleBarDragMode::HostAction {
            let host = Rc::clone(cx.host());
            let on_act = self.on_action.clone();
            let has_cb = on_act.is_some();

            let mut s = el()
                .key(spacer_key)
                .label(drag_label.to_owned())
                .grow(1.0)
                .min_w(12.0)
                .h(bar_h)
                .cursor(Cursor::Default)
                .on_drag_handler(rune::DragHandler::from_erased(move |state, d: &mut Drag, tx| {
                    if d.phase == Phase::Down {
                        host.window_action(WindowAction::StartDrag);
                        if let Some(cb) = &on_act {
                            cb(state, WindowAction::StartDrag, tx);
                        }
                    }
                    if !has_cb {
                        tx.live_only();
                    }
                }));

            if self.double_click_maximize.unwrap_or(false) && effective_maximizable {
                let host_dbl = Rc::clone(cx.host());
                let store = cx.store().clone();
                let scope = cx.scope().to_owned();
                let key = self.key.clone();
                let on_act_dbl = self.on_action.clone();
                s = s.on_double_press(TxHandler::from_erased(move |state, tx| {
                    if !controlled_max {
                        store.update(&scope, &key, TitleBarRtState::default, |st| st.maximized = !st.maximized);
                    }
                    host_dbl.window_action(WindowAction::ToggleMaximize);
                    if let Some(cb) = &on_act_dbl {
                        cb(state, WindowAction::ToggleMaximize, tx);
                    }
                }));
            }
            s
        } else {
            // Bare spacer under Rune native drag modes (and Disabled) so Win32 `WM_NCHITTEST`
            // answers `HTCAPTION` (preserving Aero Snap, double-click zoom, and window menu).
            el().key(spacer_key).grow(1.0).min_w(12.0).h(bar_h)
        };

        self.parts.apply_part(WindowChromePart::DragSpacer, spacer, theme)
    }

    fn action_press_handler(
        &self,
        cx: &UiCtx,
        action: WindowAction,
        toggle_max: bool,
        controlled_max: bool,
        dispatch_native: bool,
    ) -> TxHandler {
        let host = Rc::clone(cx.host());
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let key = self.key.clone();
        let on_act = self.on_action.clone();

        TxHandler::from_erased(move |s, tx| {
            if toggle_max && !controlled_max {
                store.update(&scope, &key, TitleBarRtState::default, |st| st.maximized = !st.maximized);
            }
            if dispatch_native {
                action.dispatch_tx(tx);
            }
            host.window_action(action);
            if let Some(cb) = &on_act {
                cb(s, action, tx);
            }
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn build_windows_controls(
        &self,
        cx: &UiCtx,
        bar_bg: Color,
        caption_ink: Color,
        bar_h: f32,
        is_maximized: bool,
        controlled_max: bool,
        dispatch_native: bool,
        allowed: (bool, bool, bool),
        tips: (&str, &str, &str),
    ) -> El {
        let theme = cx.theme();
        let btn_w = if theme.density == DensityProfile::IdeDense { 38.0 } else { 46.0 };
        let (minimizable, maximizable, closable) = allowed;
        let (min_tip, max_tip, close_tip) = tips;
        let mut group = row().key(format!("{}/caption-controls", self.key)).h(bar_h).shrink_by(0.0);

        if minimizable {
            let icon = el().key(format!("{}/icon-minimize", self.key)).w(10.0).h(1.0).fill(caption_ink);
            let btn = win_caption_btn(
                format!("{}/minimize", self.key), min_tip, btn_w, bar_h,
                theme.color_bg_text_hover, theme.color_bg_text_active, false,
                self.action_press_handler(cx, WindowAction::Minimize, false, controlled_max, dispatch_native),
                icon,
            );
            group = group.child(self.parts.apply_part(WindowChromePart::MinimizeButton, btn, theme));
        }

        if maximizable {
            let glyph = if is_maximized {
                let rear = el().w(8.0).h(8.0).border(1.0, caption_ink).radius(1.0).pin(None, Some(0.0), Some(0.0), None);
                let front = el().w(8.0).h(8.0).fill(bar_bg).border(1.0, caption_ink).radius(1.0).pin(Some(0.0), None, None, Some(0.0));
                el().key(format!("{}/icon-restore", self.key)).w(10.0).h(10.0).child(rear).child(front)
            } else {
                el().key(format!("{}/icon-maximize", self.key)).w(10.0).h(10.0).border(1.0, caption_ink).radius(1.0)
            };
            let btn = win_caption_btn(
                format!("{}/maximize", self.key), max_tip, btn_w, bar_h,
                theme.color_bg_text_hover, theme.color_bg_text_active, false,
                self.action_press_handler(cx, WindowAction::ToggleMaximize, true, controlled_max, dispatch_native),
                glyph,
            );
            group = group.child(self.parts.apply_part(WindowChromePart::MaximizeButton, btn, theme));
        }

        if closable {
            let icon = AntIcon::new(&CLOSE)
                .size(10.0)
                .color(caption_ink)
                .group_color(theme.color_text_light_solid)
                .build(cx)
                .key(format!("{}/icon-close", self.key));
            let btn = win_caption_btn(
                format!("{}/close", self.key), close_tip, btn_w, bar_h,
                hex(0xC42B1C), hex(0xB12113), true,
                self.action_press_handler(cx, WindowAction::Close, false, controlled_max, dispatch_native),
                icon,
            );
            group = group.child(self.parts.apply_part(WindowChromePart::CloseButton, btn, theme));
        }

        self.parts.apply_part(WindowChromePart::CaptionControls, group, theme)
    }

    #[allow(clippy::too_many_arguments)]
    fn build_macos_controls(
        &self,
        cx: &UiCtx,
        focused: bool,
        is_maximized: bool,
        controlled_max: bool,
        dispatch_native: bool,
        allowed: (bool, bool, bool),
        tips: (&str, &str, &str),
    ) -> El {
        let theme = cx.theme();
        let (minimizable, maximizable, closable) = allowed;
        let (min_tip, max_tip, close_tip) = tips;
        let muted = if theme.dark { hex(0x434343) } else { hex(0xD9D9D9) };
        let rim = if theme.dark { Color::WHITE.alpha(0.10) } else { Color::BLACK.alpha(0.12) };
        let mut capsule = row()
            .key(format!("{}/caption-controls", self.key))
            .pl(theme.padding_sm)
            .pr(theme.padding_xs)
            .gap(6.0)
            .center_y()
            .shrink_by(0.0)
            .hover_group();

        if closable {
            let glyph = AntIcon::new(&CLOSE)
                .size(6.5)
                .color(hex(0x4D0000))
                .build(cx)
                .key(format!("{}/icon-close", self.key));
            let active_c = hex(0xFF5F57);
            let rest_c = if focused { active_c } else { muted };
            let btn = mac_traffic_dot(
                format!("{}/close", self.key),
                close_tip,
                rest_c,
                active_c,
                rim,
                self.action_press_handler(cx, WindowAction::Close, false, controlled_max, dispatch_native),
                glyph,
            );
            capsule = capsule.child(self.parts.apply_part(WindowChromePart::CloseButton, btn, theme));
        }

        if minimizable {
            let glyph = el()
                .key(format!("{}/icon-minimize", self.key))
                .w(6.0)
                .h(1.25)
                .radius(0.5)
                .fill(hex(0x995700))
                .inert();
            let active_c = hex(0xFEBC2E);
            let rest_c = if focused { active_c } else { muted };
            let btn = mac_traffic_dot(
                format!("{}/minimize", self.key),
                min_tip,
                rest_c,
                active_c,
                rim,
                self.action_press_handler(cx, WindowAction::Minimize, false, controlled_max, dispatch_native),
                glyph,
            );
            capsule = capsule.child(self.parts.apply_part(WindowChromePart::MinimizeButton, btn, theme));
        }

        if maximizable {
            let icon_key = if is_maximized {
                format!("{}/icon-restore", self.key)
            } else {
                format!("{}/icon-maximize", self.key)
            };
            let glyph = mac_zoom_glyph(icon_key, is_maximized, hex(0x006500));
            let active_c = hex(0x28C840);
            let rest_c = if focused { active_c } else { muted };
            let btn = mac_traffic_dot(
                format!("{}/maximize", self.key),
                max_tip,
                rest_c,
                active_c,
                rim,
                self.action_press_handler(cx, WindowAction::ToggleMaximize, true, controlled_max, dispatch_native),
                glyph,
            );
            capsule = capsule.child(self.parts.apply_part(WindowChromePart::MaximizeButton, btn, theme));
        }

        self.parts.apply_part(WindowChromePart::CaptionControls, capsule, theme)
    }

    /// Builds the title bar [`El`] using `cx.theme()`, `cx.locale_ext::<DesktopLocale>()`,
    /// `cx.store()`, and optional `cx.window_chrome()`.
    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let dl = cx.locale_ext::<DesktopLocale>();
        let wc = cx.window_chrome();
        let is_native_window = self.native_window.unwrap_or(wc.is_some());
        let insets = self
            .chrome_insets
            .or_else(|| wc.map(|w| w.insets))
            .unwrap_or_default();
        let style = self.caption_style.resolve_for_chrome(wc, self.chrome_insets);
        let bar_h = self.height.unwrap_or_else(|| {
            if insets.height > 0.0 {
                insets.height
            } else {
                Self::default_height(theme)
            }
        });
        let focused = self.focused.unwrap_or_else(|| wc.is_none_or(|w| w.focused));

        let effective_max_prop = self.maximized.or_else(|| wc.map(|w| w.maximized));
        let controlled_max = effective_max_prop.is_some();
        let controlled_rt = effective_max_prop.map(|maximized| TitleBarRtState { maximized });
        let is_maximized = cx
            .store()
            .resolve_state(cx.scope(), &self.key, controlled_rt.as_ref(), TitleBarRtState::default)
            .maximized;

        let effective_minimizable =
            self.minimizable && wc.is_none_or(|w| w.window_actions.minimize != Some(false));
        let effective_maximizable =
            self.maximizable && wc.is_none_or(|w| w.window_actions.maximize != Some(false));
        let effective_closable =
            self.closable && wc.is_none_or(|w| w.window_actions.close != Some(false));
        let allowed = (effective_minimizable, effective_maximizable, effective_closable);

        let effective_drag_mode = match self.drag_mode {
            TitleBarDragMode::Auto if is_native_window => {
                if self.double_click_maximize.unwrap_or(true) && effective_maximizable {
                    TitleBarDragMode::Native
                } else {
                    TitleBarDragMode::NativeDragOnly
                }
            }
            TitleBarDragMode::Auto => TitleBarDragMode::HostAction,
            TitleBarDragMode::Native if !effective_maximizable => TitleBarDragMode::NativeDragOnly,
            other => other,
        };

        let dispatch_native = self
            .native_actions
            .unwrap_or(is_native_window && self.on_action.is_none());

        let (bar_bg, ink, caption_ink) = self.resolved_colors(theme, focused);

        let min_tip = self.minimize_tooltip.as_deref().unwrap_or(&dl.window_chrome.minimize);
        let max_tip = if is_maximized {
            self.restore_tooltip.as_deref().unwrap_or(&dl.window_chrome.restore)
        } else {
            self.maximize_tooltip.as_deref().unwrap_or(&dl.window_chrome.maximize)
        };
        let close_tip = self.close_tooltip.as_deref().unwrap_or(&dl.window_chrome.close);
        let drag_label = dl.window_chrome.drag_region.as_str();

        let mut bar = row()
            .key(self.key.clone())
            .role("banner")
            .w_full()
            .h(bar_h)
            .fill(bar_bg)
            .center_y();
        if self.show_bottom_border {
            bar = bar.border_sides([0.0, 0.0, 1.0, 0.0], theme.color_split);
        }
        bar = match effective_drag_mode {
            TitleBarDragMode::Native => bar.window_drag(),
            TitleBarDragMode::NativeDragOnly => bar.window_drag_only(),
            TitleBarDragMode::NativeThresholded => bar.window_drag_thresholded(),
            TitleBarDragMode::HostAction | TitleBarDragMode::Disabled | TitleBarDragMode::Auto => bar,
        };

        if style == CaptionStyle::Native && insets.leading > 0.0 {
            bar = bar.child(
                el().key(format!("{}/chrome-leading-inset", self.key))
                    .w(insets.leading)
                    .h(bar_h)
                    .shrink_by(0.0)
                    .inert(),
            );
        } else if style == CaptionStyle::MacOs {
            bar = bar.child(self.build_macos_controls(
                cx,
                focused,
                is_maximized,
                controlled_max,
                dispatch_native,
                allowed,
                (min_tip, max_tip, close_tip),
            ));
        }

        if self.icon.is_some() || self.title.is_some() || self.leading.is_some() {
            let mut lead = row()
                .key(format!("{}/leading", self.key))
                .pl(theme.padding_sm)
                .pr(theme.padding_xs)
                .gap(theme.margin_xs)
                .h_full()
                .center_y()
                .shrink_by(0.0);
            if let Some(ref ic) = self.icon {
                lead = lead.child(AntIcon::new(ic.clone()).size(theme.font_size_lg).color(ink).build(cx));
            }
            if let Some(ref title_slot) = self.title {
                let title_style = TextStyle::new(theme.font_size.min(14.0), theme.font_weight_strong)
                    .lh(theme.line_height_base);
                lead = lead.child(
                    title_slot
                        .render_styled(cx, title_style, ink)
                        .key(format!("{}/title", self.key)),
                );
            }
            if let Some(ref slot) = self.leading {
                lead = lead.child(slot.render_el(cx));
            }
            bar = bar.child(self.parts.apply_part(WindowChromePart::Leading, lead, theme));
        }

        bar = bar.child(self.build_drag_spacer(
            cx,
            format!("{}/drag-spacer", self.key),
            drag_label,
            bar_h,
            effective_drag_mode,
            effective_maximizable,
            controlled_max,
        ));

        if let Some(ref center_slot) = self.center {
            let center_wrap = row()
                .key(format!("{}/center", self.key))
                .h_full()
                .center_y()
                .shrink_by(0.0)
                .child(center_slot.render_el(cx));
            bar = bar.child(self.parts.apply_part(WindowChromePart::Center, center_wrap, theme));
            bar = bar.child(self.build_drag_spacer(
                cx,
                format!("{}/drag-spacer-right", self.key),
                drag_label,
                bar_h,
                effective_drag_mode,
                effective_maximizable,
                controlled_max,
            ));
        }

        if let Some(ref trailing_slot) = self.trailing {
            let trail = row()
                .key(format!("{}/trailing", self.key))
                .px(theme.padding_xs)
                .gap(theme.margin_xs)
                .h_full()
                .center_y()
                .shrink_by(0.0)
                .child(trailing_slot.render_el(cx));
            bar = bar.child(self.parts.apply_part(WindowChromePart::Trailing, trail, theme));
        }

        if style == CaptionStyle::Native && insets.trailing > 0.0 {
            bar = bar.child(
                el().key(format!("{}/chrome-trailing-inset", self.key))
                    .w(insets.trailing)
                    .h(bar_h)
                    .shrink_by(0.0)
                    .inert(),
            );
        } else if style == CaptionStyle::Windows {
            bar = bar.child(self.build_windows_controls(
                cx,
                bar_bg,
                caption_ink,
                bar_h,
                is_maximized,
                controlled_max,
                dispatch_native,
                allowed,
                (min_tip, max_tip, close_tip),
            ));
        }

        let bar = self.parts.apply_part(WindowChromePart::TitleBar, bar, theme);
        self.parts.apply_root(bar, theme)
    }
}
