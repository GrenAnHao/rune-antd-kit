//! Ant Design `Popover` floating card component emitted via `cx.push_popup(...)` with
//! `.anchored_fit`, viewport/boundary clamping, `PopupTriggerController` hover-bridge delays,
//! nested `hover-with-click` coordination, `MotionPrimitives::popup_transition`, unified
//! single-SDF [`PopupSurface`] bubble+arrow rendering, `PopoverPart`, `Slot`, and `WidgetStore`.

use std::rc::Rc;

use rune::{Align, Cursor, El, Tx, col, el, text};

use crate::context::UiCtx;
use crate::data_display::tooltip::side_align_to_placement;
use crate::primitives::{
    MotionPrimitives, OpenChangeFn, PartModifiers, PopupSurface, PopupTriggerController,
    PopupTriggerMode, PopupTriggerState, Slot, resolve_popup_arrow_cross_offset,
};
use crate::theme::AntTheme;
use crate::types::Placement;

/// Semantic sub-parts of [`Popover`] customizable via [`PartModifiers<PopoverPart>`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PopoverPart {
    Root,
    Trigger,
    Card,
    Arrow,
    Title,
    Body,
}

#[derive(Clone, Copy, Debug, Default)]
struct PopoverGeomState {
    trigger_rect: Option<[f32; 4]>,
    card_rect: Option<[f32; 4]>,
}

#[inline]
fn geom_changed(prev: Option<[f32; 4]>, next: [f32; 4]) -> bool {
    prev.is_none_or(|p| {
        (p[0] - next[0]).abs() > 0.5
            || (p[1] - next[1]).abs() > 0.5
            || (p[2] - next[2]).abs() > 0.5
            || (p[3] - next[3]).abs() > 0.5
    })
}

/// Trigger interaction mode for [`Popover`] (`Click`, `Hover`, `Focus`, `ContextMenu`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PopoverTrigger {
    #[default]
    Click,
    Hover,
    Focus,
    ContextMenu,
}

impl From<PopoverTrigger> for PopupTriggerMode {
    fn from(value: PopoverTrigger) -> Self {
        match value {
            PopoverTrigger::Click => Self::Click,
            PopoverTrigger::Hover => Self::Hover,
            PopoverTrigger::Focus => Self::Focus,
            PopoverTrigger::ContextMenu => Self::ContextMenu,
        }
    }
}

/// Floating `Popover` card mounted into `UiCtx` popup tier with `.anchored_fit`, scrim, Escape,
/// `focus_return`, unified single-SDF arrow surface, hover-bridge delays, and uncontrolled fallback.
pub struct Popover {
    key: String,
    title: Option<Slot>,
    content_el: Option<El>,
    content_slot: Option<Slot>,
    width: f32,
    open: Option<bool>,
    placement: Placement,
    arrow: bool,
    arrow_point_at_center: bool,
    auto_adjust_overflow: bool,
    boundary_key: Option<String>,
    disabled: bool,
    trigger_modes: Vec<PopoverTrigger>,
    mouse_enter_delay: f32,
    mouse_leave_delay: f32,
    trigger: El,
    on_close: Option<rune::TxHandler>,
    on_open_change: Option<OpenChangeFn>,
    parts: PartModifiers<PopoverPart>,
}

impl Popover {
    pub fn new(key: impl Into<String>, trigger: El, content: El) -> Self {
        Self {
            key: key.into(),
            title: None,
            content_el: Some(content),
            content_slot: None,
            width: 240.0,
            open: None,
            placement: Placement::Top,
            arrow: true,
            arrow_point_at_center: false,
            auto_adjust_overflow: true,
            boundary_key: None,
            disabled: false,
            trigger_modes: vec![PopoverTrigger::Click],
            mouse_enter_delay: 0.10,
            mouse_leave_delay: 0.10,
            trigger,
            on_close: None,
            on_open_change: None,
            parts: PartModifiers::new(),
        }
    }

    /// Creates a `Popover` whose body content is rendered lazily via a [`Slot`].
    pub fn with_slot(key: impl Into<String>, trigger: El, content: impl Into<Slot>) -> Self {
        let mut p = Self::new(key, trigger, el());
        p.content_el = None;
        p.content_slot = Some(content.into());
        p
    }

    pub fn title(mut self, title: impl Into<Slot>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn content_slot(mut self, content: impl Into<Slot>) -> Self {
        self.content_el = None;
        self.content_slot = Some(content.into());
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width.max(177.0);
        self
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    pub fn placement(mut self, placement: Placement) -> Self {
        self.placement = placement;
        self
    }

    pub fn arrow(mut self, show: bool) -> Self {
        self.arrow = show;
        self
    }

    pub fn arrow_point_at_center(mut self, center: bool) -> Self {
        self.arrow_point_at_center = center;
        self
    }

    pub fn auto_adjust_overflow(mut self, adjust: bool) -> Self {
        self.auto_adjust_overflow = adjust;
        self
    }

    /// Confines popup collision clamping inside `boundary_key` (`El::anchored_in`).
    pub fn boundary_key(mut self, key: impl Into<String>) -> Self {
        self.boundary_key = Some(key.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn trigger_mode(mut self, mode: PopoverTrigger) -> Self {
        self.trigger_modes = vec![mode];
        self
    }

    /// Configures multiple trigger interaction modes (e.g. `[Hover, Click]`).
    pub fn trigger_modes(mut self, modes: impl IntoIterator<Item = PopoverTrigger>) -> Self {
        self.trigger_modes = modes.into_iter().collect();
        if self.trigger_modes.is_empty() {
            self.trigger_modes.push(PopoverTrigger::Click);
        }
        self
    }

    pub fn mouse_enter_delay(mut self, secs: f32) -> Self {
        self.mouse_enter_delay = if secs.is_finite() { secs.max(0.0) } else { 0.0 };
        self
    }

    pub fn mouse_leave_delay(mut self, secs: f32) -> Self {
        self.mouse_leave_delay = if secs.is_finite() { secs.max(0.0) } else { 0.0 };
        self
    }

    pub fn on_close<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.on_close = Some(rune::TxHandler::new(f));
        self
    }

    /// Typed callback invoked when interaction changes the popover open state.
    pub fn on_open_change<S: 'static>(mut self, f: impl Fn(&mut S, bool, &mut Tx) + 'static) -> Self {
        self.on_open_change = Some(Rc::new(move |s, open, tx| {
            f(s.downcast::<S>(), open, tx);
        }));
        self
    }

    /// Attaches a [`PartModifiers<PopoverPart>`] collection for customizing root and sub-part elements.
    pub fn parts(mut self, parts: PartModifiers<PopoverPart>) -> Self {
        self.parts = parts;
        self
    }

    /// Appends a modifier targeting a specific [`PopoverPart`].
    pub fn map_part(mut self, part: PopoverPart, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self {
        self.parts = self.parts.map_part(part, f);
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let store = cx.store();
        let scope = cx.scope();

        let trigger_key = format!("{}/trigger", self.key);
        let geom_key = format!("{}::geom", self.key);
        let controlled = self.open.is_some();
        let modes: Vec<PopupTriggerMode> = self.trigger_modes.iter().copied().map(Into::into).collect();
        let mut ctrl = PopupTriggerController::new(self.key.clone())
            .modes(modes.iter().copied())
            .mouse_enter_delay(self.mouse_enter_delay)
            .mouse_leave_delay(self.mouse_leave_delay)
            .disabled(self.disabled);
        if let Some(oc) = self.on_open_change.clone() {
            ctrl = ctrl.on_open_change_erased(oc);
        }

        let is_open = ctrl.is_open(cx, self.open);
        let trig_state = ctrl.state(cx);
        let geom_snap = store.get::<PopoverGeomState>(scope, &geom_key).unwrap_or_default();
        let has_click = modes.contains(&PopupTriggerMode::Click);
        let has_hover = modes.contains(&PopupTriggerMode::Hover);
        let has_focus = modes.contains(&PopupTriggerMode::Focus);
        let has_ctx = modes.contains(&PopupTriggerMode::ContextMenu);

        let trigger_child = if has_focus && !has_click && !self.disabled {
            self.trigger.focus_on_press()
        } else {
            self.trigger
        };
        let mut base_trigger = el().key(trigger_key.clone()).w_fit().h_fit().child(trigger_child);
        base_trigger = self.parts.apply_part(PopoverPart::Trigger, base_trigger, theme);

        let title_label = self
            .title
            .as_ref()
            .and_then(Slot::search_text)
            .map(str::to_owned);

        if !self.disabled {
            if has_click && (!controlled || self.on_open_change.is_some()) {
                let st = store.clone();
                let sc = scope.to_owned();
                let k = self.key.clone();
                let oc = self.on_open_change.clone();
                let cur_open = is_open;
                let hit_lbl = title_label.clone().unwrap_or_else(|| "Toggle popover".into());
                let hit = el()
                    .key(format!("{}/hit", self.key))
                    .role("button")
                    .label(hit_lbl)
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .cursor(Cursor::Pointer)
                    .hover_passes_below()
                    .focusable(true)
                    .keyboard_focus_only()
                    .on_press(rune::TxHandler::from_erased(move |s, tx| {
                        let mut next = !cur_open;
                        st.update(&sc, &k, PopupTriggerState::default, |state| {
                            if !controlled {
                                next = !state.open;
                                state.open = next;
                            }
                            state.opened_by_hover = false;
                            if !next {
                                state.popup_hovered = false;
                            }
                        });
                        if let Some(cb) = &oc {
                            cb(s, next, tx);
                        }
                    }));
                base_trigger = base_trigger.child(hit);
            }

            let non_click_modes: Vec<PopupTriggerMode> = modes
                .iter()
                .copied()
                .filter(|m| *m != PopupTriggerMode::Click)
                .collect();
            if !non_click_modes.is_empty() {
                let mut attach_ctrl = PopupTriggerController::new(self.key.clone())
                    .modes(non_click_modes)
                    .mouse_enter_delay(self.mouse_enter_delay)
                    .mouse_leave_delay(self.mouse_leave_delay)
                    .disabled(self.disabled)
                    .focus_on_press(!has_click);
                if let Some(oc) = self.on_open_change.clone() {
                    attach_ctrl = attach_ctrl.on_open_change_erased(oc);
                }
                base_trigger = attach_ctrl.attach_trigger(cx, base_trigger, is_open, controlled);
            }
        }

        let _ = store.trigger_width(scope, &trigger_key);
        let (st_tr, sc_tr, tk_tr, gk_tr) = (
            store.clone(),
            scope.to_owned(),
            trigger_key.clone(),
            geom_key.clone(),
        );
        let trigger = base_trigger.on_layout_any(move |rect, tx| {
            let mut changed = rect[2].is_finite()
                && rect[2] > 0.0
                && st_tr.set_trigger_width(&sc_tr, &tk_tr, rect[2]);
            if rect[2].is_finite() && rect[3].is_finite() && rect[2] > 0.0 && rect[3] > 0.0 {
                st_tr.update(&sc_tr, &gk_tr, PopoverGeomState::default, |g| {
                    if geom_changed(g.trigger_rect, rect) {
                        g.trigger_rect = Some(rect);
                        changed = true;
                    }
                });
            }
            if !(is_open && changed) {
                tx.live_only();
            }
        });

        if is_open {
            let close_h = if let Some(ch) = self.on_close.clone() {
                Some(ch)
            } else if !controlled || self.on_open_change.is_some() {
                Some(ctrl.close_handler(cx, controlled, None))
            } else {
                None
            };

            let needs_scrim =
                !has_hover || (!trig_state.opened_by_hover && (has_click || has_ctx));
            if needs_scrim
                && (has_click || has_ctx || controlled)
                && let Some(ch) = close_h.clone()
            {
                crate::primitives::PopupDismiss::new(format!("{}/scrim", self.key), ch)
                    .protect_popup(format!("{}/card", self.key))
                    .protect_trigger_opt(has_click.then(|| trigger_key.clone()))
                    .push(cx);
            }

            let (side, align) = self.placement.to_side_align();
            let anchor_probe_key = if has_hover {
                format!("{}/bridge", self.key)
            } else {
                format!("{}/card", self.key)
            };
            let (resolved_side, resolved_align) = self
                .auto_adjust_overflow
                .then(|| rune::memo::anchor_placement(&anchor_probe_key))
                .flatten()
                .unwrap_or((side, align));
            let eff_placement = side_align_to_placement(resolved_side, resolved_align);

            let arrow_align = if self.arrow_point_at_center {
                Align::Center
            } else {
                resolved_align
            };
            let cross_offset = resolve_popup_arrow_cross_offset(
                resolved_side,
                resolved_align,
                self.arrow_point_at_center,
                geom_snap.trigger_rect,
                geom_snap.card_rect,
            );
            let surface = PopupSurface::elevated(resolved_side, arrow_align, theme)
                .arrow(self.arrow)
                .cross_offset_opt(cross_offset);

            let a11y_lbl = title_label.unwrap_or_else(|| "Popover".into());
            let sel_tint = theme.primary.base.alpha(0.22);
            let inner_w = (self.width - 24.0).max(120.0);
            let (st_cd, sc_cd, gk_cd) = (store.clone(), scope.to_owned(), geom_key);

            let mut card = col()
                .key(format!("{}/card", self.key))
                .role("dialog")
                .label(a11y_lbl)
                .hit()
                .selection_group(true)
                .w(self.width)
                .h_fit()
                .padding(12.0)
                .gap(8.0)
                .radius(theme.border_radius_lg)
                .on_layout_any(move |rect, tx| {
                    let mut changed = false;
                    if rect[2].is_finite() && rect[3].is_finite() && rect[2] > 0.0 && rect[3] > 0.0 {
                        st_cd.update(&sc_cd, &gk_cd, PopoverGeomState::default, |g| {
                            if geom_changed(g.card_rect, rect) {
                                g.card_rect = Some(rect);
                                changed = true;
                            }
                        });
                    }
                    if !changed {
                        tx.live_only();
                    }
                })
                .child(surface.build_canvas().key(format!("{}/surface", self.key)));

            if !has_focus || has_click {
                card = card.focus_return(trigger_key.clone());
            }
            if !has_hover {
                card = if self.auto_adjust_overflow {
                    card.anchored_fit(trigger_key.clone(), side, align, 10.0)
                } else {
                    card.anchored(trigger_key.clone(), side, align, 10.0)
                };
                if let Some(bk) = &self.boundary_key {
                    card = card.anchored_in(bk.clone());
                }
            }

            card = MotionPrimitives::popup_transition(card, eff_placement, theme);
            if has_focus {
                card = card.preserve_focus_on_press(true);
            }
            if let Some(ch) = close_h {
                card = card.on_escape_handler(ch);
            }

            if let Some(title_slot) = self.title {
                let title_inner = match title_slot {
                    Slot::Text(t) => text(t)
                        .w_full()
                        .font(theme.font_strong())
                        .color(theme.color_text)
                        .selectable(true)
                        .selection_color(sel_tint)
                        .wrap(),
                    Slot::Custom { render, .. } => render(cx),
                };
                let mut hdr = el().w(inner_w).child(title_inner);
                if theme.wireframe {
                    hdr = hdr.pb(8.0).border_sides([0.0, 0.0, 1.0, 0.0], theme.color_split);
                }
                card = card.child(self.parts.apply_part(PopoverPart::Title, hdr, theme));
            }
            let body_content = if let Some(slot) = self.content_slot {
                slot.render_el(cx)
            } else {
                self.content_el.unwrap_or_else(rune::el)
            };
            let body_wrap = self
                .parts
                .apply_part(PopoverPart::Body, col().w(inner_w).child(body_content), theme);
            card = card.child(body_wrap);

            if self.arrow {
                let probe = surface.build_arrow_probe().key(format!("{}/arrow", self.key));
                card = card.child(self.parts.apply_part(PopoverPart::Arrow, probe, theme));
            }
            card = self.parts.apply_part(PopoverPart::Card, card, theme);

            if has_hover {
                let bridge_key = format!("{}/bridge", self.key);
                let pad = 10.0_f32;
                let shell = match resolved_side {
                    rune::Side::Bottom => el().key(bridge_key).pt(pad).child(card),
                    rune::Side::Top => el().key(bridge_key).pb(pad).child(card),
                    rune::Side::Right => el().key(bridge_key).pl(pad).child(card),
                    rune::Side::Left => el().key(bridge_key).pr(pad).child(card),
                };
                let anchored_shell = if self.auto_adjust_overflow {
                    shell.anchored_fit(trigger_key, side, align, 0.0)
                } else {
                    shell.anchored(trigger_key, side, align, 0.0)
                };
                let mut bridged = ctrl.attach_popup_hover(cx, anchored_shell, controlled);
                if let Some(bk) = &self.boundary_key {
                    bridged = bridged.anchored_in(bk.clone());
                }
                cx.push_popup(bridged);
            } else {
                cx.push_popup(card);
            }
        }

        let root = self.parts.apply_part(PopoverPart::Root, trigger, theme);
        self.parts.apply_root(root, theme)
    }
}
