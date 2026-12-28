//! Collapsible, mouse-draggable side/bottom panel ([`DraggablePanel`]) using zero-drift
//! [`DragSession`] resize math with `Escape` rollback and dual-axis clipping.

use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::core_icons;
use antd_primitives::icons::AntIcon;
use antd_primitives::primitives::{DragOutcome, DragSession, PartModifiers, Slot};
use antd_tokens::alpha_over;
use rune::{Anim, Color, Cursor, Drag, DragHandler, El, Phase, StateAccess, Tx, TxHandler, col, el, row, text};

use crate::locale::DesktopLocale;

/// Edge where [`DraggablePanel`] docks inside its parent container.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DraggablePanelPlacement {
    Left,
    #[default]
    Right,
    Bottom,
}

impl DraggablePanelPlacement {
    pub const fn is_vertical(self) -> bool {
        matches!(self, Self::Bottom)
    }
}

/// Semantic sub-parts exposed by [`DraggablePanel`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DraggablePanelPart {
    Root,
    Header,
    Body,
    Handle,
    ToggleButton,
}

#[derive(Clone, Copy, Debug, Default)]
struct DraggablePanelUiState {
    expanded: Option<bool>,
    size: Option<f32>,
}

pub type PanelSizeChangeFn = Rc<dyn Fn(StateAccess<'_>, f32, &mut Tx)>;
pub type PanelExpandChangeFn = Rc<dyn Fn(StateAccess<'_>, bool, &mut Tx)>;

/// Collapsible, resizable `Left` / `Right` / `Bottom` workbench panel with zero-drift
/// [`DragSession`] resizing, `Escape` rollback, min/max clamping, and collapse toggle handle.
pub struct DraggablePanel {
    key: String,
    placement: DraggablePanelPlacement,
    default_size: f32,
    size: Option<f32>,
    min_size: f32,
    max_size: f32,
    default_expand: bool,
    expanded: Option<bool>,
    expandable: bool,
    show_border: bool,
    collapse_threshold: Option<f32>,
    title: Option<String>,
    header: Option<Slot>,
    body: El,
    bg_override: Option<Color>,
    on_size_change: Option<PanelSizeChangeFn>,
    on_expand_change: Option<PanelExpandChangeFn>,
    parts: PartModifiers<DraggablePanelPart>,
}

impl DraggablePanel {
    pub fn new(key: impl Into<String>, body: El) -> Self {
        Self {
            key: key.into(),
            placement: DraggablePanelPlacement::Right,
            default_size: 280.0,
            size: None,
            min_size: 180.0,
            max_size: 520.0,
            default_expand: true,
            expanded: None,
            expandable: true,
            show_border: true,
            collapse_threshold: None,
            title: None,
            header: None,
            body,
            bg_override: None,
            on_size_change: None,
            on_expand_change: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn placement(mut self, placement: DraggablePanelPlacement) -> Self {
        self.placement = placement;
        self
    }

    pub fn default_size(mut self, size: f32) -> Self {
        if size.is_finite() && size > 0.0 {
            self.default_size = size;
        }
        self
    }

    pub fn size(mut self, size: f32) -> Self {
        if size.is_finite() && size > 0.0 {
            self.size = Some(size);
        }
        self
    }

    pub fn min_size(mut self, min: f32) -> Self {
        if min.is_finite() && min >= 48.0 {
            self.min_size = min;
        }
        self
    }

    pub fn max_size(mut self, max: f32) -> Self {
        if max.is_finite() && max >= 80.0 {
            self.max_size = max;
        }
        self
    }

    pub fn default_expand(mut self, expanded: bool) -> Self {
        self.default_expand = expanded;
        self
    }

    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = Some(expanded);
        self
    }

    pub fn expandable(mut self, expandable: bool) -> Self {
        self.expandable = expandable;
        self
    }

    pub fn show_border(mut self, show: bool) -> Self {
        self.show_border = show;
        self
    }

    /// Optional size threshold below which releasing a drag collapses the panel automatically.
    pub fn collapse_threshold(mut self, threshold: f32) -> Self {
        self.collapse_threshold = (threshold.is_finite() && threshold > 0.0).then_some(threshold);
        self
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn header(mut self, header: impl Into<Slot>) -> Self {
        self.header = Some(header.into());
        self
    }

    pub fn bg(mut self, bg: Color) -> Self {
        self.bg_override = Some(bg);
        self
    }

    pub fn on_size_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, f32, &mut Tx) + 'static,
    ) -> Self {
        self.on_size_change = Some(Rc::new(move |sa, next, tx| f(sa.downcast::<S>(), next, tx)));
        self
    }

    pub fn on_expand_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, bool, &mut Tx) + 'static,
    ) -> Self {
        self.on_expand_change = Some(Rc::new(move |sa, exp, tx| {
            f(sa.downcast::<S>(), exp, tx);
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<DraggablePanelPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().ai;
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();

        let min_s = self.min_size.min(self.max_size);
        let max_s = self.max_size.max(min_s);

        let ui = store
            .get::<DraggablePanelUiState>(&scope, &self.key)
            .unwrap_or_default();
        let is_ctrl_exp = self.expanded.is_some();
        let is_ctrl_size = self.size.is_some();

        let expanded = self
            .expanded
            .unwrap_or_else(|| ui.expanded.unwrap_or(self.default_expand));
        let cur_size = self
            .size
            .unwrap_or_else(|| ui.size.unwrap_or(self.default_size))
            .clamp(min_s, max_s);

        let bg = self.bg_override.unwrap_or_else(|| {
            if theme.dark {
                alpha_over(theme.color_bg_container, Color::BLACK)
            } else {
                Color::WHITE
            }
        });
        let vertical = self.placement.is_vertical();
        let border_sides = match self.placement {
            DraggablePanelPlacement::Left => [0.0, 1.0, 0.0, 0.0],
            DraggablePanelPlacement::Right => [0.0, 0.0, 0.0, 1.0],
            DraggablePanelPlacement::Bottom => [1.0, 0.0, 0.0, 0.0],
        };

        let st_tog = store.clone();
        let sc_tog = scope.clone();
        let k_tog = self.key.clone();
        let on_exp = self.on_expand_change;
        let next_exp = !expanded;
        let toggle_h = TxHandler::from_erased(move |sa, tx| {
            if !is_ctrl_exp {
                st_tog.update(&sc_tog, &k_tog, DraggablePanelUiState::default, |s| {
                    s.expanded = Some(next_exp);
                });
            }
            if let Some(cb) = &on_exp {
                cb(sa, next_exp, tx);
            }
        });

        let toggle_icon = match (self.placement, expanded) {
            (DraggablePanelPlacement::Left, true) | (DraggablePanelPlacement::Right, false) => {
                &core_icons::LEFT
            }
            (DraggablePanelPlacement::Left, false) | (DraggablePanelPlacement::Right, true) => {
                &core_icons::RIGHT
            }
            (DraggablePanelPlacement::Bottom, true) => &core_icons::DOWN,
            (DraggablePanelPlacement::Bottom, false) => &core_icons::UP,
        };
        let toggle_label = if expanded {
            loc.collapse_panel.clone()
        } else {
            loc.expand_panel.clone()
        };

        // Zero-drift DragSession matching placement polarity:
        // Left: +dx increases width; Right: -dx increases width; Bottom: -dy increases height.
        let session = match self.placement {
            DraggablePanelPlacement::Left => DragSession::horizontal().range(min_s, max_s),
            DraggablePanelPlacement::Right => {
                DragSession::horizontal().reversed(true).range(min_s, max_s)
            }
            DraggablePanelPlacement::Bottom => {
                DragSession::vertical().reversed(true).range(min_s, max_s)
            }
        };

        let st_drag = store;
        let sc_drag = scope;
        let k_drag = self.key.clone();
        let on_sz = self.on_size_change;
        let collapse_thr = self.collapse_threshold;
        let on_exp_drag = collapse_thr.is_some();
        let _ = on_exp_drag;
        let start_size_fallback = cur_size;
        let drag_handler = DragHandler::from_erased(move |sa, d: &mut Drag, tx: &mut Tx| {
            let start = if d.phase == Phase::Down {
                if is_ctrl_size {
                    start_size_fallback
                } else {
                    st_drag
                        .get::<DraggablePanelUiState>(&sc_drag, &k_drag)
                        .and_then(|s| s.size)
                        .unwrap_or(start_size_fallback)
                }
            } else {
                d.data
            };
            let outcome = session.step_delta(d, start, 1.0);
            let next_val = outcome.value();
            if matches!(outcome, DragOutcome::Commit(_))
                && let Some(thr) = collapse_thr
                && next_val <= thr
                && !is_ctrl_exp
            {
                st_drag.update(&sc_drag, &k_drag, DraggablePanelUiState::default, |s| {
                    s.expanded = Some(false);
                });
                return;
            }
            if !is_ctrl_size {
                st_drag.update(&sc_drag, &k_drag, DraggablePanelUiState::default, |s| {
                    s.size = Some(next_val);
                });
            }
            if let Some(cb) = &on_sz {
                cb(sa, next_val, tx);
            }
        });

        let handle_thickness = 6.0;
        let mut handle = el()
            .key(format!("{}/handle", self.key))
            .role("separator")
            .label(loc.resize_panel.clone())
            .cursor(if vertical {
                Cursor::ResizeNs
            } else {
                Cursor::ResizeEw
            })
            .hover_fill(theme.primary.base.alpha(0.32))
            .on_drag_handler(drag_handler);

        handle = if vertical {
            handle
                .pin(Some(0.0), Some(0.0), Some(0.0), None)
                .h(handle_thickness)
        } else if self.placement == DraggablePanelPlacement::Left {
            handle
                .pin(None, Some(0.0), Some(0.0), Some(0.0))
                .w(handle_thickness)
        } else {
            handle
                .pin(Some(0.0), Some(0.0), None, Some(0.0))
                .w(handle_thickness)
        };
        let handle = self
            .parts
            .apply_part(DraggablePanelPart::Handle, handle, theme);

        let has_header = self.header.is_some() || self.title.is_some();
        let build_toggle_btn = |inline_in_header: bool| -> Option<El> {
            self.expandable.then(|| {
                let mut btn = el()
                    .key(format!("{}/toggle", self.key))
                    .role("button")
                    .label(toggle_label.clone())
                    .help(toggle_label.clone())
                    .center()
                    .shrink_by(0.0)
                    .fill(if inline_in_header {
                        Color::TRANSPARENT
                    } else if theme.dark {
                        theme.color_bg_elevated
                    } else {
                        Color::WHITE
                    })
                    .hover_fill(theme.color_fill_tertiary)
                    .border(
                        1.0,
                        if inline_in_header {
                            Color::TRANSPARENT
                        } else {
                            theme.color_border_secondary
                        },
                    )
                    .hover_border(theme.primary.border_hover)
                    .cursor(Cursor::Pointer)
                    .focusable(true)
                    .keyboard_focus_only()
                    .press_on_return()
                    .on_press(toggle_h.clone())
                    .child(
                        AntIcon::new(toggle_icon)
                            .size(11.0)
                            .color(theme.color_text_secondary)
                            .build(cx),
                    );
                btn = if inline_in_header {
                    btn.size(22.0, 22.0).radius(theme.border_radius_sm)
                } else if vertical {
                    btn.w(36.0).h(16.0).radius(8.0)
                } else {
                    btn.w(16.0).h(36.0).radius(8.0)
                };
                self.parts
                    .apply_part(DraggablePanelPart::ToggleButton, btn, theme)
            })
        };

        // Collapsed state keeps a clean narrow toggle stub so the panel can always be reopened.
        if !expanded {
            let mut collapsed = el()
                .key(self.key.clone())
                .fill(bg)
                .center()
                .shrink_by(0.0);
            collapsed = if vertical {
                collapsed.w_full().h(if self.expandable { 24.0 } else { 0.0 })
            } else {
                collapsed.h_full().w(if self.expandable { 24.0 } else { 0.0 })
            };
            if self.show_border {
                collapsed = collapsed.border_sides(border_sides, theme.color_border_secondary);
            }
            if let Some(tb) = build_toggle_btn(false) {
                collapsed = collapsed.child(tb);
            }
            return self.parts.apply_root(collapsed, theme);
        }

        let inline_toggle = if has_header {
            build_toggle_btn(true)
        } else {
            None
        };
        let floating_toggle = if !has_header {
            build_toggle_btn(false)
        } else {
            None
        };

        let header_el = if let Some(hdr) = self.header {
            let mut h = row()
                .key(format!("{}/header", self.key))
                .w_full()
                .min_w(0.0)
                .px(10.0)
                .py(7.0)
                .gap(6.0)
                .center_y()
                .justify_between()
                .border_sides([0.0, 0.0, 1.0, 0.0], theme.color_border_secondary);
            if self.placement == DraggablePanelPlacement::Right
                && let Some(tb) = inline_toggle
            {
                h = h.child(tb).child(el().grow(1.0).min_w(0.0).child(hdr.render_el(cx)));
            } else {
                h = h.child(el().grow(1.0).min_w(0.0).child(hdr.render_el(cx)));
                if let Some(tb) = inline_toggle {
                    h = h.child(tb);
                }
            }
            Some(h)
        } else {
            self.title.map(|t| {
                let title_txt = text(t)
                    .font(theme.font_strong())
                    .color(theme.color_text)
                    .truncate()
                    .grow(1.0)
                    .min_w(0.0);
                let mut h = row()
                    .key(format!("{}/header", self.key))
                    .w_full()
                    .min_w(0.0)
                    .px(10.0)
                    .py(7.0)
                    .gap(6.0)
                    .center_y()
                    .justify_between()
                    .border_sides([0.0, 0.0, 1.0, 0.0], theme.color_border_secondary);
                if self.placement == DraggablePanelPlacement::Right
                    && let Some(tb) = inline_toggle
                {
                    h = h.child(tb).child(title_txt);
                } else {
                    h = h.child(title_txt);
                    if let Some(tb) = inline_toggle {
                        h = h.child(tb);
                    }
                }
                h
            })
        };

        let mut inner = col()
            .key(format!("{}/inner", self.key))
            .w_full()
            .h_full()
            .min_w(0.0)
            .min_h(0.0)
            .frame_motion(Anim::INSTANT)
            .clip_x()
            .clip_y();

        if let Some(h_el) = header_el {
            inner = inner.child(self.parts.apply_part(DraggablePanelPart::Header, h_el, theme));
        }
        let body_wrap = col()
            .key(format!("{}/body", self.key))
            .w_full()
            .grow(1.0)
            .min_w(0.0)
            .min_h(0.0)
            .clip_x()
            .clip_y()
            .child(self.body);
        inner = inner.child(self.parts.apply_part(DraggablePanelPart::Body, body_wrap, theme));

        let mut root = el()
            .key(self.key.clone())
            .fill(bg)
            .frame_motion(Anim::INSTANT)
            .shrink_by(0.0)
            .child(inner)
            .child(handle);

        root = if vertical {
            root.w_full().h(cur_size)
        } else {
            root.h_full().w(cur_size)
        };
        if self.show_border {
            root = root.border_sides(border_sides, theme.color_border_secondary);
        }
        if let Some(tb) = floating_toggle {
            let positioned = match self.placement {
                DraggablePanelPlacement::Left => tb.pin(None, Some(10.0), Some(8.0), None),
                DraggablePanelPlacement::Right => tb.pin(Some(8.0), Some(10.0), None, None),
                DraggablePanelPlacement::Bottom => tb.pin(None, Some(6.0), Some(12.0), None),
            };
            root = root.child(positioned);
        }

        self.parts.apply_root(root, theme)
    }
}
