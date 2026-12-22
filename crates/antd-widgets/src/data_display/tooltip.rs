//! Ant Design `Tooltip` (native `.help()` hover + explicit/colorful/group-shared/multi-trigger
//! dark spotlight popup via `cx.push_popup(...)`, `PopupArrow`, `PopupTriggerController`,
//! `MotionPrimitives`, and `WidgetStore`).

use rune::Anim;
use rune::Color;
use rune::Cursor;
use rune::Curve;
use rune::Easing;
use rune::El;
use rune::Transition;
use rune::Tx;
use rune::el;
use crate::context::UiCtx;
use crate::primitives::MotionPrimitives;
use crate::primitives::OpenChangeFn;
use crate::primitives::PartModifiers;
use crate::primitives::PopupFrame;
use crate::primitives::PopupTriggerController;
use crate::primitives::PopupTriggerMode;
use crate::primitives::Slot;
use crate::theme::AntTheme;
use crate::types::Placement;
use std::collections::HashMap;
use rune::Align;
use rune::Side;
use rune::Vec2;
use rune::text;
use crate::primitives::EASE_OUT_QUINT;
use crate::primitives::PopupSurface;
use crate::primitives::resolve_popup_arrow_cross_offset;
use crate::types::relative_luminance;

/// Semantic sub-parts of [`Tooltip`] customizable via [`PartModifiers<TooltipPart>`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TooltipPart {
    Root,
    Trigger,
    Popup,
    Arrow,
    Content,
}

/// Trigger interaction mode for [`Tooltip`] (`Hover`, `Click`, `Focus`, `ContextMenu`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TooltipTrigger {
    #[default]
    Hover,
    Click,
    Focus,
    ContextMenu,
}

impl From<TooltipTrigger> for PopupTriggerMode {
    fn from(value: TooltipTrigger) -> Self {
        match value {
            TooltipTrigger::Hover => Self::Hover,
            TooltipTrigger::Click => Self::Click,
            TooltipTrigger::Focus => Self::Focus,
            TooltipTrigger::ContextMenu => Self::ContextMenu,
        }
    }
}

/// Convenience factory sharing a smooth-glide group key across sibling [`Tooltip`] triggers
/// (`tooltip/demo/smooth-transition.tsx`).
#[derive(Clone, Debug)]
pub struct TooltipGroup {
    group_key: String,
    mouse_enter_delay: f64,
    mouse_leave_delay: f64,
}

impl TooltipGroup {
    pub fn new(group_key: impl Into<String>) -> Self {
        Self {
            group_key: group_key.into(),
            mouse_enter_delay: 0.1,
            mouse_leave_delay: 0.15,
        }
    }

    pub fn mouse_enter_delay(mut self, secs: f64) -> Self {
        self.mouse_enter_delay = secs.max(0.0);
        self
    }

    pub fn mouse_leave_delay(mut self, secs: f64) -> Self {
        self.mouse_leave_delay = secs.max(0.0);
        self
    }

    /// Creates a member [`Tooltip`] bound to this shared-transition group.
    pub fn tooltip(&self, key: impl Into<String>, title: impl Into<Slot>, trigger: El) -> Tooltip {
        Tooltip::new(key, title, trigger)
            .group(self.group_key.clone())
            .mouse_enter_delay(self.mouse_enter_delay)
            .mouse_leave_delay(self.mouse_leave_delay)
    }
}

/// Ant Design `Tooltip` (native `.help()` hover + explicit/colorful/group-shared dark spotlight popup via `cx.push_popup(...)`).
pub struct Tooltip {
    key: String,
    title: Option<Slot>,
    open: Option<bool>,
    placement: Placement,
    color: Option<Color>,
    arrow: bool,
    arrow_point_at_center: bool,
    auto_adjust_overflow: bool,
    click_toggle: bool,
    disabled: bool,
    gpu_popup: bool,
    max_width: f32,
    group: Option<String>,
    boundary_key: Option<String>,
    triggers: Vec<TooltipTrigger>,
    triggers_custom: bool,
    mouse_enter_delay: Option<f64>,
    mouse_leave_delay: Option<f64>,
    trigger: El,
    on_close: Option<rune::TxHandler>,
    on_open_change: Option<OpenChangeFn>,
    parts: PartModifiers<TooltipPart>,
}

impl Tooltip {
    pub fn new(key: impl Into<String>, title: impl Into<Slot>, trigger: El) -> Self {
        Self {
            key: key.into(),
            title: Some(title.into()),
            open: None,
            placement: Placement::Top,
            color: None,
            arrow: true,
            arrow_point_at_center: false,
            auto_adjust_overflow: true,
            click_toggle: false,
            disabled: false,
            gpu_popup: false,
            max_width: 250.0,
            group: None,
            boundary_key: None,
            triggers: vec![TooltipTrigger::Hover],
            triggers_custom: false,
            mouse_enter_delay: None,
            mouse_leave_delay: None,
            trigger,
            on_close: None,
            on_open_change: None,
            parts: PartModifiers::new(),
        }
    }

    /// Creates a `Tooltip` whose title may be `None` (suppresses tooltip when empty, matching `tooltip/demo/disabled.tsx`).
    pub fn optional(key: impl Into<String>, title: Option<Slot>, trigger: El) -> Self {
        let mut tip = Self::new(key, "", trigger);
        tip.title = title;
        tip
    }

    /// Overrides or clears the tooltip title slot (`None` hides the tooltip).
    pub fn title_opt(mut self, title: Option<Slot>) -> Self {
        self.title = title;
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

    /// Custom background color for colorful tooltips (`tooltip/demo/colorful.tsx`).
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Controls visibility of the S-curve pointer arrow (`tooltip/demo/arrow.tsx`).
    pub fn arrow(mut self, show: bool) -> Self {
        self.arrow = show;
        self
    }

    /// Points the tooltip arrow toward the center of the trigger element (`tooltip/demo/arrow.tsx`).
    pub fn arrow_point_at_center(mut self, center: bool) -> Self {
        self.arrow_point_at_center = center;
        self
    }

    /// Whether to flip/shift the popup automatically inside viewport or boundary bounds (default `true`).
    pub fn auto_adjust_overflow(mut self, adjust: bool) -> Self {
        self.auto_adjust_overflow = adjust;
        self
    }

    /// Enables uncontrolled click-to-toggle spotlight popup with scrim/Escape close.
    pub fn click_toggle(mut self, enable: bool) -> Self {
        self.click_toggle = enable;
        self
    }

    /// Suppresses tooltip emission when `disabled == true` (trigger remains interactive).
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Forces rich GPU popup rendering (`cx.push_popup`) even for plain hover tooltips.
    pub fn gpu_popup(mut self, force: bool) -> Self {
        self.gpu_popup = force;
        self
    }

    /// Sets maximum popup bubble width in logical points (default `250.0`).
    pub fn max_width(mut self, width: f32) -> Self {
        self.max_width = width.max(48.0);
        self
    }

    /// Shares a single floating tooltip bubble across peer triggers (`tooltip/demo/smooth-transition.tsx`).
    pub fn group(mut self, group_key: impl Into<String>) -> Self {
        self.group = Some(group_key.into());
        self
    }

    /// Confines popup collision adjustment inside the element keyed `boundary_key` (`El::anchored_in`).
    pub fn boundary_key(mut self, key: impl Into<String>) -> Self {
        self.boundary_key = Some(key.into());
        self
    }

    /// Sets a single trigger interaction mode (`Hover`, `Click`, `Focus`, `ContextMenu`).
    pub fn trigger_mode(mut self, mode: TooltipTrigger) -> Self {
        self.triggers = vec![mode];
        self.triggers_custom = true;
        self
    }

    /// Sets multiple trigger interaction modes.
    pub fn triggers(mut self, modes: impl IntoIterator<Item = TooltipTrigger>) -> Self {
        self.triggers = modes.into_iter().collect();
        if self.triggers.is_empty() {
            self.triggers.push(TooltipTrigger::Hover);
        }
        self.triggers_custom = true;
        self
    }

    /// Delay in seconds before showing on hover (`0.1` by default, matching Ant Design).
    pub fn mouse_enter_delay(mut self, secs: f64) -> Self {
        self.mouse_enter_delay = Some(secs.max(0.0));
        self
    }

    /// Delay in seconds before hiding after pointer leave (`0.1` by default).
    pub fn mouse_leave_delay(mut self, secs: f64) -> Self {
        self.mouse_leave_delay = Some(secs.max(0.0));
        self
    }

    pub fn on_close<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.on_close = Some(rune::TxHandler::new(f));
        self
    }

    /// Typed callback invoked when interaction opens or closes the tooltip.
    pub fn on_open_change<S: 'static>(mut self, f: impl Fn(&mut S, bool, &mut Tx) + 'static) -> Self {
        self.on_open_change = Some(std::rc::Rc::new(move |s, open, tx| {
            f(s.downcast::<S>(), open, tx);
        }));
        self
    }

    /// Attaches a [`PartModifiers<TooltipPart>`] collection for customizing root and sub-part elements.
    pub fn parts(mut self, parts: PartModifiers<TooltipPart>) -> Self {
        self.parts = parts;
        self
    }

    /// Appends a modifier targeting a specific [`TooltipPart`].
    pub fn map_part(mut self, part: TooltipPart, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self {
        self.parts = self.parts.map_part(part, f);
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let store = cx.store();
        let scope = cx.scope();
        let trigger_key = format!("{}/trigger", self.key);

        let title_slot = self.title.filter(|slot| match slot {
            Slot::Text(s) => !s.trim().is_empty(),
            Slot::Custom { .. } => true,
        });

        let has_focus_press = !self.disabled
            && self.triggers.contains(&TooltipTrigger::Focus)
            && !self.click_toggle
            && !self.triggers.contains(&TooltipTrigger::Click);
        let trigger_child = if has_focus_press {
            self.trigger.focus_on_press()
        } else {
            self.trigger
        };
        let mut base_trigger = el().key(trigger_key.clone()).w_fit().h_fit().child(trigger_child);
        base_trigger = self.parts.apply_part(TooltipPart::Trigger, base_trigger, theme);

        let Some(title_slot) = title_slot.filter(|_| !self.disabled) else {
            let root = self.parts.apply_part(TooltipPart::Root, base_trigger, theme);
            return self.parts.apply_root(root, theme);
        };

        let is_slot_custom = matches!(title_slot, Slot::Custom { .. });
        let use_gpu = self.gpu_popup
            || self.open.is_some()
            || self.group.is_some()
            || self.color.is_some()
            || !self.arrow
            || self.arrow_point_at_center
            || self.boundary_key.is_some()
            || !self.auto_adjust_overflow
            || self.click_toggle
            || self.triggers_custom
            || self.mouse_leave_delay.is_some()
            || self.on_open_change.is_some()
            || is_slot_custom;

        let (side, align) = self.placement.to_side_align();
        let enter_secs = self.mouse_enter_delay.unwrap_or(0.1) as f32;
        let leave_secs = self.mouse_leave_delay.unwrap_or(0.1) as f32;

        if !use_gpu {
            if let Some(plain) = title_slot.search_text() {
                base_trigger = base_trigger
                    .help(plain.to_owned())
                    .help_side(side)
                    .help_delay(self.mouse_enter_delay.unwrap_or(0.1));
            }
            let root = self.parts.apply_part(TooltipPart::Root, base_trigger, theme);
            return self.parts.apply_root(root, theme);
        }

        if let Some(group_key) = &self.group {
            let group_state = store
                .get::<TooltipGroupState>(scope, group_key)
                .unwrap_or_default();
            let group_has_active = group_state.active_item.is_some();
            let is_active = self.open.unwrap_or_else(|| {
                group_state.active_item.as_deref() == Some(self.key.as_str())
            });

            let (st_gl, sc_gl, gk_gl, ik_gl) = (
                store.clone(),
                scope.to_owned(),
                group_key.clone(),
                self.key.clone(),
            );
            base_trigger = base_trigger.on_layout_any(move |rect, tx| {
                if rect[2].is_finite() && rect[3].is_finite() && rect[2] > 0.5 && rect[3] > 0.5 {
                    let mut active_moved = false;
                    st_gl.update(&sc_gl, &gk_gl, TooltipGroupState::default, |gs| {
                        let prev = gs.trigger_rects.insert(ik_gl.clone(), rect);
                        if rect_changed(prev, rect)
                            && gs.active_item.as_deref() == Some(ik_gl.as_str())
                        {
                            gs.last_active_rect = Some(rect);
                            active_moved = true;
                        }
                    });
                    if active_moved {
                        return;
                    }
                }
                tx.live_only();
            });

            if self.open.is_none() {
                let eff_enter = if group_has_active {
                    std::time::Duration::ZERO
                } else {
                    std::time::Duration::from_secs_f32(enter_secs.max(0.0))
                };
                let eff_leave = std::time::Duration::from_secs_f32(leave_secs.max(0.05));
                let st = store.clone();
                let sc = scope.to_owned();
                let gk = group_key.clone();
                let ik = self.key.clone();
                let oc = self.on_open_change.clone();
                base_trigger = base_trigger
                    .hover_delays(eff_enter, eff_leave)
                    .chain_on_hover_change_handler(rune::BoolHandler::from_erased(
                        move |s, inside, tx| {
                            let mut became = None;
                            st.update(&sc, &gk, TooltipGroupState::default, |gs| {
                                let had_active = gs.active_item.is_some();
                                gs.hovered_items.retain(|k| k != &ik);
                                if inside {
                                    gs.hovered_items.push(ik.clone());
                                    if gs.active_item.as_deref() != Some(ik.as_str()) {
                                        gs.can_glide = had_active && gs.last_active_rect.is_some();
                                        gs.active_item = Some(ik.clone());
                                        if let Some(&r) = gs.trigger_rects.get(&ik) {
                                            gs.last_active_rect = Some(r);
                                        }
                                        became = Some(true);
                                    }
                                } else if gs.active_item.as_deref() == Some(ik.as_str()) {
                                    gs.active_item = gs.hovered_items.last().cloned();
                                    if let Some(ref next_k) = gs.active_item {
                                        gs.can_glide = gs.last_active_rect.is_some();
                                        if let Some(&r) = gs.trigger_rects.get(next_k) {
                                            gs.last_active_rect = Some(r);
                                        }
                                    } else {
                                        gs.can_glide = false;
                                        gs.last_active_rect = None;
                                        became = Some(false);
                                    }
                                }
                            });
                            if let Some(next_open) = became {
                                if let Some(cb) = &oc {
                                    cb(s, next_open, tx);
                                }
                            } else {
                                tx.live_only();
                            }
                        },
                    ));
            }

            if is_active {
                let target_rect = group_state
                    .trigger_rects
                    .get(&self.key)
                    .copied()
                    .or(group_state.last_active_rect);
                let anchor_target = if let Some([tx, ty, tw, th]) = target_rect {
                    let proxy_key = format!("{group_key}/anchor");
                    let mut proxy = el()
                        .key(proxy_key.clone())
                        .absolute(tx, ty)
                        .w(tw)
                        .h(th)
                        .fill(Color::TRANSPARENT)
                        .inert()
                        .a11y_hidden()
                        .transition(if theme.motion {
                            Transition::opacity()
                        } else {
                            Transition::none()
                        })
                        .transition_motion(
                            Anim::INSTANT,
                            if theme.motion {
                                Curve::tween(TOOLTIP_EXIT_DURATION, Easing::EASE_IN).into()
                            } else {
                                Anim::INSTANT
                            },
                        );
                    if theme.motion && group_state.can_glide {
                        proxy = proxy
                            .animated_changes()
                            .frame_motion(MotionPrimitives::slide_anim(theme));
                    } else {
                        proxy = proxy.instant_changes().frame_motion(Anim::INSTANT);
                    }
                    cx.push_popup(proxy);
                    proxy_key
                } else {
                    trigger_key.clone()
                };

                let tip_key = format!("{group_key}/tip");
                let resolved_placement = self
                    .auto_adjust_overflow
                    .then(|| rune::memo::anchor_placement(&tip_key))
                    .flatten();
                let geom_k = geom_store_key(group_key);
                let geom = store
                    .get::<TooltipGeomState>(scope, &geom_k)
                    .unwrap_or_default();
                let bubble = build_tooltip_bubble(
                    group_key,
                    &anchor_target,
                    title_slot,
                    self.placement,
                    resolved_placement,
                    self.color,
                    self.arrow,
                    self.arrow_point_at_center,
                    self.auto_adjust_overflow,
                    self.max_width,
                    self.boundary_key.as_deref(),
                    true,
                    target_rect,
                    geom.bubble_rect,
                    None,
                    cx,
                    &self.parts,
                );
                cx.push_popup(bubble);
            }

            let root = self.parts.apply_part(TooltipPart::Root, base_trigger, theme);
            return self.parts.apply_root(root, theme);
        }

        let mut modes: Vec<PopupTriggerMode> = self.triggers.iter().copied().map(Into::into).collect();
        if self.click_toggle && !modes.contains(&PopupTriggerMode::Click) {
            modes.push(PopupTriggerMode::Click);
        }
        let controlled = self.open.is_some();
        let mut ctrl = PopupTriggerController::new(self.key.clone())
            .modes(modes.iter().copied())
            .mouse_enter_delay(enter_secs)
            .mouse_leave_delay(leave_secs)
            .disabled(self.disabled);
        if let Some(oc) = self.on_open_change.clone() {
            ctrl = ctrl.on_open_change_erased(oc);
        }

        let is_open = ctrl.is_open(cx, self.open);
        let trig_state = ctrl.state(cx);
        let has_click = modes.contains(&PopupTriggerMode::Click);

        if has_click && !controlled {
            let st = store.clone();
            let sc = scope.to_owned();
            let k = self.key.clone();
            let oc = self.on_open_change.clone();
            let hit_lbl = title_slot
                .search_text()
                .unwrap_or("Toggle tooltip")
                .to_owned();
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
                    let mut next = false;
                    st.update(
                        &sc,
                        &k,
                        crate::primitives::PopupTriggerState::default,
                        |state| {
                            next = !state.open;
                            state.open = next;
                            state.opened_by_hover = false;
                        },
                    );
                    if let Some(cb) = &oc {
                        cb(s, next, tx);
                    }
                }));
            base_trigger = base_trigger.child(hit);
        }

        let attach_modes: Vec<PopupTriggerMode> = modes
            .iter()
            .copied()
            .filter(|m| *m != PopupTriggerMode::Click || (controlled && self.on_open_change.is_some()))
            .collect();
        if !attach_modes.is_empty() {
            let mut attach_ctrl = PopupTriggerController::new(self.key.clone())
                .modes(attach_modes)
                .mouse_enter_delay(enter_secs)
                .mouse_leave_delay(leave_secs)
                .disabled(self.disabled)
                .focus_on_press(!has_click);
            if let Some(oc) = self.on_open_change.clone() {
                attach_ctrl = attach_ctrl.on_open_change_erased(oc);
            }
            base_trigger = attach_ctrl.attach_trigger(cx, base_trigger, is_open, controlled);
        }

        let geom_k = geom_store_key(&self.key);
        let geom = store
            .get::<TooltipGeomState>(scope, &geom_k)
            .unwrap_or_default();
        let (st_tr, sc_tr, gk_tr, tk_tr) = (
            store.clone(),
            scope.to_owned(),
            geom_k,
            trigger_key.clone(),
        );
        let _ = store.trigger_width(scope, &trigger_key);
        let trigger = base_trigger.on_layout_any(move |rect, tx| {
            let mut changed = false;
            if rect[2].is_finite() && rect[3].is_finite() && rect[2] > 0.0 && rect[3] > 0.0 {
                let _ = st_tr.set_trigger_width(&sc_tr, &tk_tr, rect[2]);
                st_tr.update(&sc_tr, &gk_tr, TooltipGeomState::default, |g| {
                    if rect_changed(g.trigger_rect, rect) {
                        g.trigger_rect = Some(rect);
                        changed = true;
                    }
                });
            }
            if !(is_open && changed) {
                tx.live_only();
            }
        });
        let _ = PopupFrame::measured_trigger_width(cx, &trigger_key);

        if is_open {
            let close_h = if let Some(ch) = self.on_close.clone() {
                Some(ch)
            } else if !controlled && (has_click || modes.contains(&PopupTriggerMode::ContextMenu)) {
                Some(ctrl.close_handler(cx, false, None))
            } else {
                None
            };

            if !trig_state.opened_by_hover
                && (has_click || modes.contains(&PopupTriggerMode::ContextMenu))
                && let Some(ch) = close_h.clone()
            {
                crate::primitives::PopupDismiss::new(format!("{}/scrim", self.key), ch)
                    .protect_popup(format!("{}/tip", self.key))
                    .protect_trigger_opt(has_click.then(|| trigger_key.clone()))
                    .push(cx);
            }

            let can_hover_drive = modes.contains(&PopupTriggerMode::Hover)
                && (!controlled || self.on_open_change.is_some());
            let uses_hover_bridge =
                can_hover_drive && (trig_state.opened_by_hover || !has_click);
            let anchor_key = if uses_hover_bridge {
                format!("{}/bridge", self.key)
            } else {
                format!("{}/tip", self.key)
            };
            let resolved_placement = self
                .auto_adjust_overflow
                .then(|| rune::memo::anchor_placement(&anchor_key))
                .flatten();
            let bubble = build_tooltip_bubble(
                &self.key,
                &trigger_key,
                title_slot,
                self.placement,
                resolved_placement,
                self.color,
                self.arrow,
                self.arrow_point_at_center,
                self.auto_adjust_overflow,
                self.max_width,
                self.boundary_key.as_deref(),
                !uses_hover_bridge,
                geom.trigger_rect,
                geom.bubble_rect,
                close_h,
                cx,
                &self.parts,
            );

            if uses_hover_bridge {
                let mut bridged = ctrl.wrap_popup_hover_bridge(
                    cx,
                    format!("{}/bridge", self.key),
                    trigger_key,
                    side,
                    align,
                    10.0,
                    controlled,
                    bubble,
                );
                if let Some(bk) = &self.boundary_key {
                    bridged = bridged.anchored_in(bk.clone());
                }
                cx.push_popup(bridged);
            } else {
                cx.push_popup(bubble);
            }
        }

        let root = self.parts.apply_part(TooltipPart::Root, trigger, theme);
        self.parts.apply_root(root, theme)
    }
}

// ─── Merged from `tooltip_bubble.rs (bubble layout & single-SDF arrow)` ────────────────────────────────────────────────

/// Fast enter duration (`0.10s`) matching Ant Design `zoom-big-fast` (`app_root.rs` `HelpLook`).
const TOOLTIP_ENTER_DURATION: f32 = 0.10;

/// Crisp exit duration (`0.08s`) preventing dual-bubble collision when switching adjacent triggers.
const TOOLTIP_EXIT_DURATION: f32 = 0.08;

#[derive(Clone, Debug, Default)]
struct TooltipGroupState {
    active_item: Option<String>,
    hovered_items: Vec<String>,
    trigger_rects: HashMap<String, [f32; 4]>,
    last_active_rect: Option<[f32; 4]>,
    can_glide: bool,
}

#[derive(Clone, Copy, Debug, Default)]
struct TooltipGeomState {
    trigger_rect: Option<[f32; 4]>,
    bubble_rect: Option<[f32; 4]>,
}

fn geom_store_key(key: &str) -> String {
    format!("{key}::geom")
}

#[inline]
fn rect_changed(prev: Option<[f32; 4]>, next: [f32; 4]) -> bool {
    prev.is_none_or(|p| {
        (p[0] - next[0]).abs() > 0.5
            || (p[1] - next[1]).abs() > 0.5
            || (p[2] - next[2]).abs() > 0.5
            || (p[3] - next[3]).abs() > 0.5
    })
}

pub(crate) fn side_align_to_placement(side: Side, align: Align) -> Placement {
    match (side, align) {
        (Side::Top, Align::Start) => Placement::TopLeft,
        (Side::Top, Align::End) => Placement::TopRight,
        (Side::Top, _) => Placement::Top,
        (Side::Bottom, Align::Start) => Placement::BottomLeft,
        (Side::Bottom, Align::End) => Placement::BottomRight,
        (Side::Bottom, _) => Placement::Bottom,
        (Side::Left, Align::Start) => Placement::LeftTop,
        (Side::Left, Align::End) => Placement::LeftBottom,
        (Side::Left, _) => Placement::Left,
        (Side::Right, Align::Start) => Placement::RightTop,
        (Side::Right, Align::End) => Placement::RightBottom,
        (Side::Right, _) => Placement::Right,
    }
}

fn apply_tooltip_transition(el: El, placement: Placement, theme: &AntTheme) -> El {
    if !theme.motion {
        return el
            .transition(Transition::none())
            .transition_motion(Anim::INSTANT, Anim::INSTANT);
    }
    let ([ax, ay], [ox, oy]) = MotionPrimitives::popup_origin_and_offset(placement);
    let tr = Transition::scale_anchor(0.92, Vec2::new(ax, ay))
        .combined(Transition::offset(ox, oy))
        .combined(Transition::opacity());
    el.origin(ax, ay).transition(tr).transition_motion(
        Curve::tween(TOOLTIP_ENTER_DURATION, EASE_OUT_QUINT),
        Curve::tween(TOOLTIP_EXIT_DURATION, Easing::EASE_IN),
    )
}

#[allow(clippy::too_many_arguments)]
fn build_tooltip_bubble(
    key: &str,
    anchor_target_key: &str,
    title: Slot,
    placement: Placement,
    resolved_placement: Option<(Side, Align)>,
    color: Option<Color>,
    arrow: bool,
    arrow_point_at_center: bool,
    auto_adjust_overflow: bool,
    max_width: f32,
    boundary_key: Option<&str>,
    use_anchor: bool,
    trigger_rect: Option<[f32; 4]>,
    bubble_rect: Option<[f32; 4]>,
    close_h: Option<rune::TxHandler>,
    cx: &UiCtx,
    parts: &PartModifiers<TooltipPart>,
) -> El {
    let theme = cx.theme();
    let (side, align) = placement.to_side_align();
    let (resolved_side, resolved_align) = resolved_placement.unwrap_or((side, align));
    let effective_placement = side_align_to_placement(resolved_side, resolved_align);
    let bg = color.unwrap_or(theme.color_bg_spotlight);
    let fg = if let Some(c) = color {
        if relative_luminance(c) > 0.62 {
            Color::BLACK.alpha(0.88)
        } else {
            theme.color_text_light_solid
        }
    } else {
        theme.color_text_light_solid
    };
    let radius = match resolved_side {
        Side::Left | Side::Right => theme.border_radius.min(6.0),
        _ => theme.border_radius,
    };

    let arrow_align = if arrow_point_at_center {
        Align::Center
    } else {
        resolved_align
    };
    let cross_offset = resolve_popup_arrow_cross_offset(
        resolved_side,
        resolved_align,
        arrow_point_at_center,
        trigger_rect,
        bubble_rect,
    );
    let surface = PopupSurface::new(resolved_side, bg)
        .align(arrow_align)
        .arrow(arrow)
        .radius(radius)
        .cross_offset_opt(cross_offset)
        .shadow_alpha(if theme.dark { 0.30 } else { 0.16 })
        .shadow_dy(3.5);

    let (st_b, sc_b, gk_b) = (
        cx.store().clone(),
        cx.scope().to_owned(),
        geom_store_key(key),
    );
    let mut bubble = el()
        .key(format!("{key}/tip"))
        .role("tooltip")
        .hit()
        .w_fit()
        .min_w(32.0)
        .max_w(max_width)
        .min_h(theme.control_height)
        .h_fit()
        .px(8.0)
        .py(6.0)
        .center_y()
        .radius(radius)
        .focus_return(anchor_target_key.to_owned())
        .on_layout_any(move |rect, tx| {
            let mut changed = false;
            if rect[2].is_finite() && rect[3].is_finite() && rect[2] > 0.0 && rect[3] > 0.0 {
                st_b.update(&sc_b, &gk_b, TooltipGeomState::default, |g| {
                    if rect_changed(g.bubble_rect, rect) {
                        g.bubble_rect = Some(rect);
                        changed = true;
                    }
                });
            }
            if !changed {
                tx.live_only();
            }
        });

    if use_anchor {
        bubble = if auto_adjust_overflow {
            bubble.anchored_fit(anchor_target_key.to_owned(), side, align, 10.0)
        } else {
            bubble.anchored(anchor_target_key.to_owned(), side, align, 10.0)
        };
        if let Some(bk) = boundary_key {
            bubble = bubble.anchored_in(bk.to_owned());
        }
    }

    // 1. Unified single-SDF surface (rounded box + S-curve arrow + contour shadow in one pass).
    bubble = bubble.child(surface.build_canvas().key(format!("{key}/surface")));

    // 2. Stable keyed content node.
    let content_raw = match title {
        Slot::Text(s) => text(s)
            .font(theme.font_base())
            .color(fg)
            .shrink()
            .min_w(0.0)
            .wrap(),
        Slot::Custom { render, .. } => render(cx),
    }
    .key(format!("{key}/content"))
    .frame_motion(Anim::INSTANT);
    bubble = bubble.child(parts.apply_part(TooltipPart::Content, content_raw, theme));

    // 3. Zero-pixel transparent probe strictly for `PartModifiers<TooltipPart::Arrow>` consumers.
    if arrow {
        let probe = surface.build_arrow_probe().key(format!("{key}/arrow"));
        bubble = bubble.child(parts.apply_part(TooltipPart::Arrow, probe, theme));
    }

    if let Some(ch) = close_h {
        bubble = bubble.on_escape_handler(ch);
    }
    bubble = apply_tooltip_transition(bubble, effective_placement, theme);
    parts.apply_part(TooltipPart::Popup, bubble, theme)
}
