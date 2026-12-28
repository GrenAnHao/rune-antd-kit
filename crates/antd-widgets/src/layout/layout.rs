//! Ant Design v6 `Layout` page structure (`Layout`, `Header`, `Sider`, `Content`, `Footer`).
//!
//! Aligned 1:1 with `.ref/ant-design/components/layout/`:
//! - `Layout` defaults to `colorBgLayout`, flex column (`has_sider(true)` switches to flex row).
//! - `Header` defaults to `headerHeight` (`64px`), `headerBg` (`#001529`), `headerPadding`
//!   (`0 50px`), `headerColor` (`colorText`), with zero-lag `.sticky(true)` support.
//! - `Sider` defaults to `width = 200px`, `collapsedWidth = 80px`, `siderBg = #001529`,
//!   borderless `Light` theme, official `BarsOutlined` zero-width floating tab anchored at
//!   `top = headerHeight`, live responsive `breakpoint` crossings, and in-place Taffy
//!   `El::animated_width` transitions so siblings and triggers stay locked together with zero
//!   rendering separation ("绘制分离").
//! - `Content` defaults to `0px` padding (matching `.ant-layout-content`), with opt-in scrolling.
//! - `Footer` defaults to `footerBg`, `footerPadding` (`24px 50px`), and `colorText`.

use std::rc::Rc;

use rune::{Anim, BoolHandler, Color, Cursor, El, StateAccess, Transition, Tx, TxHandler, col, el, row};

use super::grid::Breakpoint;
use super::scroll_area::{ScrollArea, ScrollBarVisibility};
use crate::context::UiCtx;
use crate::icons::AntIcon;
use crate::primitives::PartModifiers;
use crate::theme::AntTheme;
use crate::types::mix;

/// Semantic sub-parts of [`Layout`] / [`Header`] / [`Sider`] / [`Content`] / [`Footer`]
/// customisable via [`PartModifiers<LayoutPart>`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LayoutPart {
    Root,
    Header,
    Sider,
    SiderBody,
    Content,
    Footer,
    Trigger,
}

/// Reason a [`Sider`] collapsed or expanded (official Ant Design `CollapseType`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SiderCollapseType {
    ClickTrigger,
    Responsive,
}

type CollapseWithHandler = Rc<dyn Fn(StateAccess<'_>, bool, SiderCollapseType, &mut Tx)>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct SiderUiState {
    collapsed: bool,
    last_bp_broken: Option<bool>,
}

/// Visual theme of [`Sider`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SiderTheme {
    #[default]
    Dark,
    Light,
}

/// Top-level `Layout` container (`vertical` by default, or `has_sider(true)` horizontal).
pub struct Layout {
    key: Option<String>,
    has_sider: bool,
    grow: bool,
    transparent: bool,
    bg: Option<Color>,
    padding: Option<[f32; 4]>,
    min_height: Option<f32>,
    height: Option<f32>,
    width: Option<f32>,
    width_frac: Option<f32>,
    radius: Option<f32>,
    clipped: bool,
    children: Vec<El>,
    parts: PartModifiers<LayoutPart>,
}

impl Layout {
    pub fn new() -> Self {
        Self {
            key: None,
            has_sider: false,
            grow: true,
            transparent: false,
            bg: None,
            padding: None,
            min_height: None,
            height: None,
            width: None,
            width_frac: None,
            radius: None,
            clipped: false,
            children: Vec::new(),
            parts: PartModifiers::default(),
        }
    }

    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    pub fn has_sider(mut self, has_sider: bool) -> Self {
        self.has_sider = has_sider;
        self
    }

    /// Controls whether `Layout` sets `flex-grow: 1` inside its parent flex container (`true` by default).
    /// Pass `false` for standalone auto-height `Layout` blocks inside vertical document stacks.
    pub fn grow(mut self, grow: bool) -> Self {
        self.grow = grow;
        self
    }

    /// Appends a [`Sider`] child and automatically marks `has_sider(true)`.
    pub fn sider(mut self, sider: El) -> Self {
        self.has_sider = true;
        self.children.push(sider);
        self
    }

    /// Omits the default `layout_body_bg` background fill when children already tile 100% of the box.
    pub fn transparent(mut self) -> Self {
        self.transparent = true;
        self
    }

    /// Overrides the background fill color (`theme.components.layout_body_bg` by default).
    pub fn bg(mut self, color: Color) -> Self {
        self.bg = Some(color);
        self.transparent = false;
        self
    }

    pub fn padding(mut self, p: f32) -> Self {
        self.padding = Some([p, p, p, p]);
        self
    }

    pub fn px(mut self, px: f32) -> Self {
        let [t, _, b, _] = self.padding.unwrap_or([0.0; 4]);
        self.padding = Some([t, px, b, px]);
        self
    }

    pub fn py(mut self, py: f32) -> Self {
        let [_, r, _, l] = self.padding.unwrap_or([0.0; 4]);
        self.padding = Some([py, r, py, l]);
        self
    }

    /// Sets padding in `[top, right, bottom, left]` order.
    pub fn padding_sides(mut self, sides: [f32; 4]) -> Self {
        self.padding = Some(sides);
        self
    }

    pub fn min_h(mut self, h: f32) -> Self {
        self.min_height = Some(h);
        self
    }

    pub fn h(mut self, h: f32) -> Self {
        self.height = Some(h);
        self
    }

    pub fn w(mut self, w: f32) -> Self {
        self.width = Some(w);
        self.width_frac = None;
        self
    }

    pub fn w_frac(mut self, frac: f32) -> Self {
        self.width_frac = Some(frac);
        self.width = None;
        self
    }

    pub fn radius(mut self, r: f32) -> Self {
        self.radius = Some(r);
        self
    }

    /// Clips overflowing descendants (e.g. `position: absolute` overlay siders or rounded corners).
    pub fn clipped(mut self, clipped: bool) -> Self {
        self.clipped = clipped;
        self
    }

    pub fn child(mut self, child: El) -> Self {
        self.children.push(child);
        self
    }

    pub fn children(mut self, children: impl IntoIterator<Item = El>) -> Self {
        self.children.extend(children);
        self
    }

    /// Customises semantic sub-parts (`Root`).
    pub fn parts(mut self, parts: PartModifiers<LayoutPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn map_root(mut self, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self {
        self.parts.push_root(f);
        self
    }

    pub fn map_part(
        mut self,
        part: LayoutPart,
        f: impl Fn(El, &AntTheme) -> El + 'static,
    ) -> Self {
        self.parts.push_part(part, f);
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let mut container = if self.has_sider { row() } else { col() }.min_w(0.0);
        if self.grow {
            container = container.grow(1.0).min_h(self.min_height.unwrap_or(0.0));
        } else {
            if self.width.is_none() && self.width_frac.is_none() {
                container = container.w_full();
            }
            if let Some(mh) = self.min_height {
                container = container.min_h(mh);
            }
        }

        if let Some(h) = self.height {
            container = container.h(h);
        }
        if let Some(w) = self.width {
            container = container.w(w);
        } else if let Some(frac) = self.width_frac {
            container = container.w_frac(frac);
        }
        if let Some([t, r, b, l]) = self.padding {
            container = apply_padding(container, [t, r, b, l]);
        }
        if let Some(r) = self.radius {
            container = container.radius(r);
        }
        if self.clipped || self.radius.is_some_and(|r| r > 0.0) {
            container = container.clip_rounded(self.radius.unwrap_or(0.0));
        }
        if !self.transparent {
            container = container.fill(self.bg.unwrap_or(theme.components.layout_body_bg));
        }
        if let Some(key) = self.key {
            container = container.key(key);
        }
        let root = self
            .parts
            .apply_part(LayoutPart::Root, container.children(self.children), theme);
        self.parts.apply_root(root, theme)
    }
}

impl Default for Layout {
    fn default() -> Self {
        Self::new()
    }
}

/// Page top `Layout.Header` (`headerHeight = 64px`, `headerBg = #001529`, `headerPadding = 0 50px`).
pub struct Header {
    key: Option<String>,
    bg: Option<Color>,
    fg: Option<Color>,
    height: Option<f32>,
    padding_inline: Option<f32>,
    centered: bool,
    sticky: bool,
    children: Vec<El>,
    parts: PartModifiers<LayoutPart>,
}

impl Header {
    pub fn new() -> Self {
        Self {
            key: None,
            bg: None,
            fg: None,
            height: None,
            padding_inline: None,
            centered: false,
            sticky: false,
            children: Vec::new(),
            parts: PartModifiers::default(),
        }
    }

    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    pub fn bg(mut self, bg: Color) -> Self {
        self.bg = Some(bg);
        self
    }

    pub fn fg(mut self, fg: Color) -> Self {
        self.fg = Some(fg);
        self
    }

    pub fn height(mut self, h: f32) -> Self {
        self.height = Some(h);
        self
    }

    pub fn px(mut self, px: f32) -> Self {
        self.padding_inline = Some(px);
        self
    }

    pub fn centered(mut self, centered: bool) -> Self {
        self.centered = centered;
        self
    }

    /// Pins the header to the top edge of its enclosing vertical scroll viewport (`position: sticky; top: 0; z-index: 5`).
    pub fn sticky(mut self, sticky: bool) -> Self {
        self.sticky = sticky;
        self
    }

    pub fn child(mut self, child: El) -> Self {
        self.children.push(child);
        self
    }

    pub fn children(mut self, children: impl IntoIterator<Item = El>) -> Self {
        self.children.extend(children);
        self
    }

    pub fn parts(mut self, parts: PartModifiers<LayoutPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn map_root(mut self, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self {
        self.parts.push_root(f);
        self
    }

    pub fn map_part(
        mut self,
        part: LayoutPart,
        f: impl Fn(El, &AntTheme) -> El + 'static,
    ) -> Self {
        self.parts.push_part(part, f);
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let h = self.height.unwrap_or(theme.components.layout_header_height);
        let bg = self.bg.unwrap_or(theme.components.layout_header_bg);
        let fg = self.fg.unwrap_or(theme.components.layout_header_color);
        let px = self
            .padding_inline
            .unwrap_or(theme.components.layout_header_padding_inline);

        let mut hdr = row()
            .w_full()
            .min_w(0.0)
            .shrink_by(0.0)
            .h(h)
            .px(px)
            .center_y()
            .color(fg)
            .fill(bg);
        if self.centered {
            hdr = hdr.justify_center();
        }
        if self.sticky {
            hdr = hdr.sticky_top(0.0).paint_order(5);
        }
        if let Some(key) = self.key {
            hdr = hdr.key(key);
        }
        let hdr = self
            .parts
            .apply_part(LayoutPart::Header, hdr.children(self.children), theme);
        self.parts.apply_root(hdr, theme)
    }
}

impl Default for Header {
    fn default() -> Self {
        Self::new()
    }
}

/// Collapsible `Layout.Sider` (`200px` expanded ↔ `80px` collapsed by default) driven by
/// in-place Taffy `El::animated_width` so sibling panes and overhanging zero-width triggers
/// remain locked together on every animation frame.
pub struct Sider {
    key: String,
    width: f32,
    width_frac: Option<f32>,
    collapsed_width: f32,
    collapsed: Option<bool>,
    default_collapsed: bool,
    collapsible: bool,
    hide_trigger: bool,
    custom_trigger: Option<El>,
    overlay: bool,
    reverse_arrow: bool,
    breakpoint: Option<Breakpoint>,
    sider_theme: SiderTheme,
    bg: Option<Color>,
    bordered: bool,
    sticky: bool,
    height: Option<f32>,
    self_start: bool,
    centered: bool,
    zero_trigger_top: Option<f32>,
    children: Vec<El>,
    on_collapse: Option<TxHandler>,
    on_collapse_with: Option<CollapseWithHandler>,
    on_breakpoint: Option<BoolHandler>,
    parts: PartModifiers<LayoutPart>,
}

impl Sider {
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            width: 200.0,
            width_frac: None,
            collapsed_width: 80.0,
            collapsed: None,
            default_collapsed: false,
            collapsible: false,
            hide_trigger: false,
            custom_trigger: None,
            overlay: false,
            reverse_arrow: false,
            breakpoint: None,
            sider_theme: SiderTheme::Dark,
            bg: None,
            bordered: false,
            sticky: false,
            height: None,
            self_start: false,
            centered: false,
            zero_trigger_top: None,
            children: Vec::new(),
            on_collapse: None,
            on_collapse_with: None,
            on_breakpoint: None,
            parts: PartModifiers::default(),
        }
    }

    pub fn width(mut self, w: f32) -> Self {
        self.width = w;
        self.width_frac = None;
        self
    }

    /// Sets a percentage width (e.g. `0.25` for `25%`, matching `layout/demo/basic.tsx`).
    pub fn width_frac(mut self, frac: f32) -> Self {
        self.width_frac = Some(frac);
        self
    }

    pub fn collapsed_width(mut self, w: f32) -> Self {
        self.collapsed_width = w;
        self
    }

    pub fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = Some(collapsed);
        self
    }

    pub fn default_collapsed(mut self, collapsed: bool) -> Self {
        self.default_collapsed = collapsed;
        self
    }

    pub fn collapsible(mut self, collapsible: bool) -> Self {
        self.collapsible = collapsible;
        self
    }

    /// Hides the built-in trigger (matching Ant Design `trigger={null}` for custom triggers).
    pub fn hide_trigger(mut self, hide: bool) -> Self {
        self.hide_trigger = hide;
        self
    }

    /// Supplies a custom toggle trigger element inside the sider footer bar or zero-width tab.
    pub fn custom_trigger(mut self, trigger: El) -> Self {
        self.custom_trigger = Some(trigger);
        self.hide_trigger = false;
        self
    }

    /// Floats the sider over content without shifting content width (`layout/demo/collapsible-overlay.tsx`).
    pub fn overlay(mut self, overlay: bool) -> Self {
        self.overlay = overlay;
        self
    }

    /// Reverses the collapse arrow direction and docks zero-width trigger on the left (right-side `Sider`).
    pub fn reverse_arrow(mut self, reverse: bool) -> Self {
        self.reverse_arrow = reverse;
        self
    }

    /// Automatically collapses/expands the uncontrolled `Sider` when the viewport crosses `bp`.
    pub fn breakpoint(mut self, bp: Breakpoint) -> Self {
        self.breakpoint = Some(bp);
        self
    }

    pub fn sider_theme(mut self, theme: SiderTheme) -> Self {
        self.sider_theme = theme;
        self
    }

    pub fn bg(mut self, color: Color) -> Self {
        self.bg = Some(color);
        self
    }

    /// Optional trailing divider border (`false` by default to match Ant Design `style/sider.ts`).
    pub fn bordered(mut self, bordered: bool) -> Self {
        self.bordered = bordered;
        self
    }

    /// Pins the sider vertically inside its enclosing scroll viewport (`position: sticky; top: 0`).
    pub fn sticky(mut self, sticky: bool) -> Self {
        self.sticky = sticky;
        self
    }

    pub fn h(mut self, h: f32) -> Self {
        self.height = Some(h);
        self
    }

    pub fn self_start(mut self, self_start: bool) -> Self {
        self.self_start = self_start;
        self
    }

    pub fn centered(mut self, centered: bool) -> Self {
        self.centered = centered;
        self
    }

    /// Overrides the vertical offset of the zero-width trigger (`headerHeight` by default).
    pub fn zero_width_trigger_top(mut self, top: f32) -> Self {
        self.zero_trigger_top = Some(top);
        self
    }

    pub fn child(mut self, child: El) -> Self {
        self.children.push(child);
        self
    }

    pub fn children(mut self, children: impl IntoIterator<Item = El>) -> Self {
        self.children.extend(children);
        self
    }

    pub fn on_collapse<S: 'static>(mut self, f: impl Fn(&mut S) + 'static) -> Self {
        self.on_collapse = Some(TxHandler::new(move |s: &mut S, _| f(s)));
        self
    }

    /// Callback receiving `(collapsed, SiderCollapseType, &mut Tx)` on collapse/expand toggles.
    pub fn on_collapse_with<S: 'static>(
        mut self,
        f: impl Fn(&mut S, bool, SiderCollapseType, &mut Tx) + 'static,
    ) -> Self {
        self.on_collapse_with = Some(Rc::new(move |s: StateAccess<'_>, collapsed, ty, tx| {
            f(s.downcast::<S>(), collapsed, ty, tx);
        }));
        self
    }

    pub fn on_breakpoint<S: 'static>(
        mut self,
        f: impl Fn(&mut S, bool, &mut Tx) + 'static,
    ) -> Self {
        self.on_breakpoint = Some(BoolHandler::from_erased(move |s, broken, tx| {
            f(s.downcast::<S>(), broken, tx);
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<LayoutPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn map_root(mut self, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self {
        self.parts.push_root(f);
        self
    }

    pub fn map_part(
        mut self,
        part: LayoutPart,
        f: impl Fn(El, &AntTheme) -> El + 'static,
    ) -> Self {
        self.parts.push_part(part, f);
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let store = cx.store();
        let scope = cx.scope();

        let bp_broken = self.breakpoint.is_some_and(|bp| theme.breakpoint() < bp);
        let def_col = self.default_collapsed || bp_broken;
        let has_bp = self.breakpoint.is_some();

        let is_collapsed = match self.collapsed {
            Some(ctrl) => ctrl,
            None if has_bp => {
                let mut resolved = def_col;
                store.update(
                    scope,
                    &self.key,
                    || SiderUiState {
                        collapsed: def_col,
                        last_bp_broken: Some(bp_broken),
                    },
                    |st| {
                        if st.last_bp_broken != Some(bp_broken) {
                            st.collapsed = if st.last_bp_broken.is_none() {
                                def_col
                            } else {
                                bp_broken
                            };
                            st.last_bp_broken = Some(bp_broken);
                        }
                        resolved = st.collapsed;
                    },
                );
                resolved
            }
            None => store
                .get::<SiderUiState>(scope, &self.key)
                .map_or(def_col, |st| st.collapsed),
        };

        let w = if is_collapsed {
            self.collapsed_width
        } else {
            self.width
        };
        let (default_bg, trigger_bg, trigger_fg) = match self.sider_theme {
            SiderTheme::Dark => (
                theme.components.layout_sider_bg,
                theme.components.layout_trigger_bg,
                theme.components.layout_trigger_color,
            ),
            SiderTheme::Light => (
                theme.components.layout_light_sider_bg,
                theme.components.layout_light_trigger_bg,
                theme.components.layout_light_trigger_color,
            ),
        };
        let bg = self.bg.unwrap_or(default_bg);

        let is_zero_width_mode = self.collapsed_width <= 0.5;
        let show_zero_trigger =
            !self.hide_trigger && is_zero_width_mode && (self.collapsible || bp_broken);
        let show_bottom_trigger =
            self.collapsible && !self.hide_trigger && !is_zero_width_mode;

        let sider_anim: Anim = if theme.motion {
            crate::motion::slide_anim(theme)
        } else {
            Anim::INSTANT
        };

        // Clipped inner content viewport locked to root's Taffy width (no lag/separation).
        let mut body = col()
            .key(format!("{}/body", self.key))
            .w_full()
            .min_w(0.0)
            .grow(1.0)
            .min_h(0.0)
            .clip_soft(0.0)
            .instant_entrances()
            .frame_motion(Anim::INSTANT);
        if is_zero_width_mode {
            let mut inner = col()
                .key(format!("{}/inner", self.key))
                .w(self.width)
                .min_w(self.width)
                .grow(1.0)
                .min_h(0.0)
                .frame_motion(Anim::INSTANT)
                .children(self.children);
            if self.centered {
                inner = inner.center();
            }
            if is_collapsed {
                inner = inner.inert();
            }
            body = body.child(inner);
        } else {
            if self.centered {
                body = body.center();
            }
            body = body.children(self.children);
        }
        let body = self.parts.apply_part(LayoutPart::SiderBody, body, theme);

        let mut root = col()
            .key(self.key.clone())
            .min_w(0.0)
            .shrink_by(0.0)
            .fill(bg)
            .frame_motion(Anim::INSTANT);
        if let Some(frac) = self.width_frac {
            root = root.w_frac(frac);
        } else {
            root = root.w(w).animated_width(w, sider_anim);
        }
        if theme.motion {
            root = root.animated_changes();
        } else {
            root = root.instant_changes();
        }
        if let Some(h) = self.height {
            root = root.h(h);
        }
        if self.self_start {
            root = root.self_start();
        }
        if self.sticky {
            root = root.sticky_top(0.0);
        }
        if self.overlay || show_zero_trigger {
            root = root.paint_order(10);
        }
        if self.bordered {
            let sides = if self.reverse_arrow {
                [0.0, 0.0, 0.0, 1.0]
            } else {
                [0.0, 1.0, 0.0, 0.0]
            };
            root = root.border_sides(sides, theme.color_border_secondary);
        }

        root = root.child(body);

        if show_zero_trigger {
            let zero_w = theme.components.layout_zero_trigger_width;
            let zero_h = theme.components.layout_zero_trigger_height;
            let top = self
                .zero_trigger_top
                .unwrap_or(theme.components.layout_header_height);
            let r_lg = theme.border_radius_lg;

            let store_toggle = store.clone();
            let scope_toggle = scope.to_owned();
            let key_for_toggle = self.key.clone();
            let controlled = self.collapsed.is_some();
            let user_h = self.on_collapse;
            let user_h_with = self.on_collapse_with;
            let user_bp = self.on_breakpoint;
            let inner_icon = self.custom_trigger.unwrap_or_else(|| {
                AntIcon::new(&crate::icons::BARS)
                    .size(theme.font_size_xl)
                    .color(trigger_fg)
                    .build(cx)
            });

            let mut tab = el()
                .key(format!("{}/zero-trigger", self.key))
                .role("button")
                .label(if is_collapsed {
                    "Expand sidebar"
                } else {
                    "Collapse sidebar"
                })
                .w(zero_w)
                .h(zero_h)
                .center()
                .fill(bg)
                .hover_fill(match self.sider_theme {
                    SiderTheme::Dark => mix(Color::WHITE, bg, 0.20),
                    SiderTheme::Light => theme.color_fill_tertiary,
                })
                .hover_motion(Anim::INSTANT, Anim::INSTANT)
                .frame_motion(Anim::INSTANT)
                .transition(Transition::none())
                .cursor(Cursor::Pointer)
                .focusable(true)
                .keyboard_focus_only()
                .raise()
                .child(inner_icon);

            let anchor = if self.reverse_arrow {
                tab = tab
                    .pin(None, Some(0.0), Some(0.0), None)
                    .corners([r_lg, 0.0, 0.0, r_lg]);
                if self.sider_theme == SiderTheme::Light {
                    tab = tab.border_sides([1.0, 0.0, 1.0, 1.0], theme.components.layout_body_bg);
                }
                el().key(format!("{}/zero-anchor", self.key))
                    .w(0.0)
                    .h(0.0)
                    .pin(Some(0.0), Some(top), None, None)
                    .frame_motion(Anim::INSTANT)
                    .transition(Transition::none())
            } else {
                tab = tab
                    .pin(Some(0.0), Some(0.0), None, None)
                    .corners([0.0, r_lg, r_lg, 0.0]);
                if self.sider_theme == SiderTheme::Light {
                    tab = tab.border_sides([1.0, 1.0, 1.0, 0.0], theme.components.layout_body_bg);
                }
                el().key(format!("{}/zero-anchor", self.key))
                    .w(0.0)
                    .h(0.0)
                    .pin(None, Some(top), Some(0.0), None)
                    .frame_motion(Anim::INSTANT)
                    .transition(Transition::none())
            };

            tab = tab.on_press(TxHandler::from_erased(move |mut s, tx| {
                let mut next = !is_collapsed;
                if !controlled {
                    store_toggle.update(
                        &scope_toggle,
                        &key_for_toggle,
                        || SiderUiState {
                            collapsed: def_col,
                            last_bp_broken: has_bp.then_some(bp_broken),
                        },
                        |st| {
                            st.collapsed = !st.collapsed;
                            next = st.collapsed;
                        },
                    );
                }
                if let Some(bp_h) = &user_bp {
                    bp_h.call(s.reborrow(), bp_broken, tx);
                }
                if let Some(h) = &user_h_with {
                    h(s.reborrow(), next, SiderCollapseType::ClickTrigger, tx);
                }
                if let Some(h) = &user_h {
                    h.call(s, tx);
                }
            }));

            root = root.child(anchor.child(self.parts.apply_part(LayoutPart::Trigger, tab, theme)));
        } else if show_bottom_trigger {
            let show_right = is_collapsed ^ self.reverse_arrow;
            let icon_glyph = if show_right {
                &crate::icons::RIGHT
            } else {
                &crate::icons::LEFT
            };
            let store_toggle = store.clone();
            let scope_toggle = scope.to_owned();
            let key_for_toggle = self.key.clone();
            let controlled = self.collapsed.is_some();
            let user_h = self.on_collapse;
            let user_h_with = self.on_collapse_with;
            let user_bp = self.on_breakpoint;
            let inner_icon = self.custom_trigger.unwrap_or_else(|| {
                AntIcon::new(icon_glyph)
                    .size(14.0)
                    .color(trigger_fg)
                    .build(cx)
                    .key(format!("{}/trigger-icon", self.key))
                    .frame_motion(Anim::INSTANT)
            });
            let mut trigger = el()
                .key(format!("{}/trigger", self.key))
                .role("button")
                .label(if is_collapsed {
                    "Expand sidebar"
                } else {
                    "Collapse sidebar"
                })
                .w_full()
                .min_w(0.0)
                .h(theme.components.layout_trigger_height)
                .clip_soft(0.0)
                .sticky_bottom(0.0)
                .center()
                .fill(trigger_bg)
                .hover_fill(if self.sider_theme == SiderTheme::Dark {
                    crate::types::hex(0x002C55)
                } else {
                    theme.color_fill_tertiary
                })
                .hover_motion(Anim::INSTANT, Anim::INSTANT)
                .frame_motion(Anim::INSTANT)
                .cursor(Cursor::Pointer)
                .focusable(true)
                .keyboard_focus_only()
                .child(inner_icon)
                .on_press(TxHandler::from_erased(move |mut s, tx| {
                    let mut next = !is_collapsed;
                    if !controlled {
                        store_toggle.update(
                            &scope_toggle,
                            &key_for_toggle,
                            || SiderUiState {
                                collapsed: def_col,
                                last_bp_broken: has_bp.then_some(bp_broken),
                            },
                            |st| {
                                st.collapsed = !st.collapsed;
                                next = st.collapsed;
                            },
                        );
                    }
                    if let Some(bp_h) = &user_bp {
                        bp_h.call(s.reborrow(), bp_broken, tx);
                    }
                    if let Some(h) = &user_h_with {
                        h(s.reborrow(), next, SiderCollapseType::ClickTrigger, tx);
                    }
                    if let Some(h) = &user_h {
                        h.call(s, tx);
                    }
                }));
            if self.sider_theme == SiderTheme::Light {
                trigger = trigger.border_sides([1.0, 0.0, 0.0, 0.0], theme.color_border_secondary);
            }
            root = root.child(self.parts.apply_part(LayoutPart::Trigger, trigger, theme));
        }

        let styled_sider = self.parts.apply_part(LayoutPart::Sider, root, theme);
        let out = if self.overlay {
            let pinned = if self.reverse_arrow {
                styled_sider.pin(None, Some(0.0), Some(0.0), Some(0.0))
            } else {
                styled_sider.pin(Some(0.0), Some(0.0), None, Some(0.0))
            };
            el().key(format!("{}/overlay-slot", self.key))
                .w(self.collapsed_width)
                .min_w(self.collapsed_width)
                .shrink_by(0.0)
                .paint_order(10)
                .child(pinned)
        } else {
            styled_sider
        };
        self.parts.apply_root(out, theme)
    }
}

/// Main `Layout.Content` region (`0px` default padding per Ant Design `style/index.ts`), with
/// opt-in vertical scrolling and overlay scrollbar via [`Content::scrollable`].
pub struct Content {
    key: Option<String>,
    padding: Option<[f32; 4]>,
    margin: Option<[f32; 4]>,
    min_height: Option<f32>,
    bg: Option<Color>,
    radius: Option<f32>,
    centered: bool,
    scrollable: bool,
    scrollbar: ScrollBarVisibility,
    children: Vec<El>,
    parts: PartModifiers<LayoutPart>,
}

impl Content {
    pub fn new() -> Self {
        Self {
            key: None,
            padding: None,
            margin: None,
            min_height: None,
            bg: None,
            radius: None,
            centered: false,
            scrollable: false,
            scrollbar: ScrollBarVisibility::Always,
            children: Vec::new(),
            parts: PartModifiers::default(),
        }
    }

    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    pub fn padding(mut self, p: f32) -> Self {
        self.padding = Some([p, p, p, p]);
        self
    }

    pub fn px(mut self, px: f32) -> Self {
        let [t, _, b, _] = self.padding.unwrap_or([0.0; 4]);
        self.padding = Some([t, px, b, px]);
        self
    }

    pub fn py(mut self, py: f32) -> Self {
        let [_, r, _, l] = self.padding.unwrap_or([0.0; 4]);
        self.padding = Some([py, r, py, l]);
        self
    }

    /// Sets padding in `[top, right, bottom, left]` order.
    pub fn padding_sides(mut self, sides: [f32; 4]) -> Self {
        self.padding = Some(sides);
        self
    }

    /// Sets margin in `[top, right, bottom, left]` order.
    pub fn margin(mut self, sides: [f32; 4]) -> Self {
        self.margin = Some(sides);
        self
    }

    pub fn mx(mut self, mx: f32) -> Self {
        let [t, _, b, _] = self.margin.unwrap_or([0.0; 4]);
        self.margin = Some([t, mx, b, mx]);
        self
    }

    pub fn my(mut self, my: f32) -> Self {
        let [_, r, _, l] = self.margin.unwrap_or([0.0; 4]);
        self.margin = Some([my, r, my, l]);
        self
    }

    pub fn min_h(mut self, h: f32) -> Self {
        self.min_height = Some(h);
        self
    }

    pub fn bg(mut self, bg: Color) -> Self {
        self.bg = Some(bg);
        self
    }

    pub fn radius(mut self, r: f32) -> Self {
        self.radius = Some(r);
        self
    }

    pub fn centered(mut self, centered: bool) -> Self {
        self.centered = centered;
        self
    }

    /// Enables vertical scrolling with an overlay scrollbar on this `Layout.Content` region.
    pub fn scrollable(mut self, scrollable: bool) -> Self {
        self.scrollable = scrollable;
        self
    }

    /// Sets overlay scrollbar visibility used when [`Content::scrollable`] is `true`.
    pub fn scrollbar(mut self, visibility: impl Into<ScrollBarVisibility>) -> Self {
        self.scrollbar = visibility.into();
        self
    }

    pub fn child(mut self, child: El) -> Self {
        self.children.push(child);
        self
    }

    pub fn children(mut self, children: impl IntoIterator<Item = El>) -> Self {
        self.children.extend(children);
        self
    }

    pub fn parts(mut self, parts: PartModifiers<LayoutPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn map_root(mut self, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self {
        self.parts.push_root(f);
        self
    }

    pub fn map_part(
        mut self,
        part: LayoutPart,
        f: impl Fn(El, &AntTheme) -> El + 'static,
    ) -> Self {
        self.parts.push_part(part, f);
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let pad = self.padding.unwrap_or([0.0; 4]);
        let built = if self.scrollable {
            let mut area = ScrollArea::new(self.key.unwrap_or_else(|| "antd-layout-content".into()))
                .grow(1.0)
                .padding_sides(pad)
                .scrollbar(self.scrollbar)
                .children(self.children);
            if let Some(bg) = self.bg {
                area = area.bg(bg);
            }
            let mut el_out = area.build(cx);
            if let Some(m) = self.margin {
                el_out = apply_margin(el_out, m);
            }
            if let Some(r) = self.radius {
                el_out = el_out.radius(r);
            }
            if let Some(mh) = self.min_height {
                el_out = el_out.min_h(mh);
            }
            el_out
        } else {
            let mut c = col().grow(1.0).min_w(0.0).children(self.children);
            c = apply_padding(c, pad);
            if let Some(m) = self.margin {
                c = apply_margin(c, m);
            }
            if let Some(mh) = self.min_height {
                c = c.min_h(mh);
            }
            if let Some(bg) = self.bg {
                c = c.fill(bg);
            }
            if let Some(r) = self.radius {
                c = c.radius(r);
            }
            if self.centered {
                c = c.center();
            }
            if let Some(key) = self.key {
                c = c.key(key);
            }
            c
        };
        let out = self.parts.apply_part(LayoutPart::Content, built, theme);
        self.parts.apply_root(out, theme)
    }
}

impl Default for Content {
    fn default() -> Self {
        Self::new()
    }
}

/// Page `Layout.Footer` (`footerBg = colorBgLayout`, `footerPadding = 24px 50px`).
pub struct Footer {
    key: Option<String>,
    bg: Option<Color>,
    fg: Option<Color>,
    padding_inline: Option<f32>,
    padding_block: Option<f32>,
    centered: bool,
    children: Vec<El>,
    parts: PartModifiers<LayoutPart>,
}

impl Footer {
    pub fn new() -> Self {
        Self {
            key: None,
            bg: None,
            fg: None,
            padding_inline: None,
            padding_block: None,
            centered: false,
            children: Vec::new(),
            parts: PartModifiers::default(),
        }
    }

    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    pub fn bg(mut self, bg: Color) -> Self {
        self.bg = Some(bg);
        self
    }

    pub fn fg(mut self, fg: Color) -> Self {
        self.fg = Some(fg);
        self
    }

    pub fn px(mut self, px: f32) -> Self {
        self.padding_inline = Some(px);
        self
    }

    pub fn py(mut self, py: f32) -> Self {
        self.padding_block = Some(py);
        self
    }

    pub fn centered(mut self, centered: bool) -> Self {
        self.centered = centered;
        self
    }

    pub fn child(mut self, child: El) -> Self {
        self.children.push(child);
        self
    }

    pub fn children(mut self, children: impl IntoIterator<Item = El>) -> Self {
        self.children.extend(children);
        self
    }

    pub fn parts(mut self, parts: PartModifiers<LayoutPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn map_root(mut self, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self {
        self.parts.push_root(f);
        self
    }

    pub fn map_part(
        mut self,
        part: LayoutPart,
        f: impl Fn(El, &AntTheme) -> El + 'static,
    ) -> Self {
        self.parts.push_part(part, f);
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let px = self
            .padding_inline
            .unwrap_or(theme.components.layout_footer_padding_inline);
        let py = self
            .padding_block
            .unwrap_or(theme.components.layout_footer_padding_block);
        let bg = self.bg.unwrap_or(theme.components.layout_footer_bg);
        let fg = self.fg.unwrap_or(theme.color_text);

        let mut f = col()
            .w_full()
            .min_w(0.0)
            .shrink_by(0.0)
            .px(px)
            .py(py)
            .color(fg)
            .fill(bg)
            .children(self.children);
        if self.centered {
            f = f.items_center();
        }
        if let Some(key) = self.key {
            f = f.key(key);
        }
        let out = self.parts.apply_part(LayoutPart::Footer, f, theme);
        self.parts.apply_root(out, theme)
    }
}

impl Default for Footer {
    fn default() -> Self {
        Self::new()
    }
}

fn apply_padding(mut el: El, [t, r, b, l]: [f32; 4]) -> El {
    if t != 0.0 {
        el = el.pt(t);
    }
    if r != 0.0 {
        el = el.pr(r);
    }
    if b != 0.0 {
        el = el.pb(b);
    }
    if l != 0.0 {
        el = el.pl(l);
    }
    el
}

fn apply_margin(mut el: El, [t, r, b, l]: [f32; 4]) -> El {
    if t != 0.0 {
        el = el.mt(t);
    }
    if r != 0.0 {
        el = el.mr(r);
    }
    if b != 0.0 {
        el = el.mb(b);
    }
    if l != 0.0 {
        el = el.ml(l);
    }
    el
}
