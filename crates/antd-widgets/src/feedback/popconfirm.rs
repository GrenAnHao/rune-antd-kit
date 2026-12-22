//! Ant Design `Popconfirm` anchored confirmation popover (`12 placements`, custom `IconSource`,
//! `okType`/`okDanger`/`okLoading`, `okButtonProps`/`cancelButtonProps`, async confirmation lifecycle,
//! `showCancel`, `showIcon`, `disabled`, `defaultOpen`, `onPopupClick`, v6 semantic `styles`/`styles_fn`,
//! `PopupTriggerController`, `MotionPrimitives::popup_transition`, `PopconfirmPart`, and
//! uncontrolled fallback state).

use std::rc::Rc;
use rune::El;
use rune::Tx;
use rune::TxHandler;
use rune::el;
pub use super::popconfirm_styles::{ PopconfirmButtonProps, PopconfirmPart, PopconfirmStyleInfo, PopconfirmStyles, };
use crate::context::UiCtx;
use crate::general::ButtonType;
use crate::primitives::IconSource;
use crate::primitives::OpenChangeFn;
use crate::primitives::PartModifiers;
use crate::primitives::PopupTriggerController;
use crate::primitives::PopupTriggerMode;
use crate::primitives::PopupTriggerState;
use crate::primitives::Slot;
use crate::types::Placement;
use rune::Align;
use rune::Anim;
use rune::AnimExt;
use rune::AnyPressHandler;
use rune::Curve;
use rune::Easing;
use rune::Live;
use rune::PointerButton;
use rune::Side;
use rune::Transition;
use rune::col;
use rune::row;
use rune::text;
use crate::general::Button;
use crate::icons::AntIcon;
use crate::primitives::MotionPrimitives;
use crate::primitives::PopupDismiss;
use crate::primitives::PopupSurface;
use crate::primitives::resolve_popup_arrow_cross_offset;
use crate::store::WidgetStore;
use crate::types::ComponentSize;

/// Anchored confirmation popover (`Popconfirm`) mounted into `UiCtx` popup overlay tier.
pub struct Popconfirm {
    pub(super) key: String,
    open: Option<bool>,
    default_open: bool,
    pub(super) title: Slot,
    pub(super) description: Option<Slot>,
    pub(super) placement: Placement,
    pub(super) arrow: bool,
    pub(super) arrow_point_at_center: bool,
    pub(super) auto_adjust_overflow: bool,
    pub(super) boundary_key: Option<String>,
    pub(super) width: Option<f32>,
    pub(super) ok_text: Option<String>,
    pub(super) cancel_text: Option<String>,
    pub(super) ok_type: ButtonType,
    pub(super) ok_danger: bool,
    pub(super) ok_loading: bool,
    ok_button_props: Option<PopconfirmButtonProps>,
    cancel_button_props: Option<PopconfirmButtonProps>,
    pub(super) async_confirm_secs: Option<f32>,
    pub(super) show_cancel: bool,
    pub(super) show_icon: bool,
    disabled: bool,
    pub(super) custom_icon: Option<El>,
    pub(super) icon_source: Option<IconSource>,
    trigger_modes: Vec<PopupTriggerMode>,
    mouse_enter_delay: f32,
    mouse_leave_delay: f32,
    trigger: El,
    pub(super) on_confirm: Option<TxHandler>,
    pub(super) on_cancel: Option<TxHandler>,
    pub(super) on_open_change: Option<OpenChangeFn>,
    pub(super) on_popup_click: Option<TxHandler>,
    styles: Option<PopconfirmStyles>,
    styles_fn: Option<Rc<dyn Fn(&PopconfirmStyleInfo) -> PopconfirmStyles>>,
    pub(super) parts: PartModifiers<PopconfirmPart>,
}

impl Popconfirm {
    pub fn new(key: impl Into<String>, open: bool, title: impl Into<Slot>, trigger: El) -> Self {
        Self {
            key: key.into(),
            open: Some(open),
            default_open: false,
            title: title.into(),
            description: None,
            placement: Placement::Top,
            arrow: true,
            arrow_point_at_center: false,
            auto_adjust_overflow: true,
            boundary_key: None,
            width: None,
            ok_text: None,
            cancel_text: None,
            ok_type: ButtonType::Primary,
            ok_danger: false,
            ok_loading: false,
            ok_button_props: None,
            cancel_button_props: None,
            async_confirm_secs: None,
            show_cancel: true,
            show_icon: true,
            disabled: false,
            custom_icon: None,
            icon_source: None,
            trigger_modes: vec![PopupTriggerMode::Click],
            mouse_enter_delay: 0.10,
            mouse_leave_delay: 0.10,
            trigger,
            on_confirm: None,
            on_cancel: None,
            on_open_change: None,
            on_popup_click: None,
            styles: None,
            styles_fn: None,
            parts: PartModifiers::new(),
        }
    }

    /// Creates an uncontrolled `Popconfirm` that automatically opens on trigger click and closes
    /// on confirm, cancel, outside click, or Escape without requiring app-owned open state.
    pub fn uncontrolled(key: impl Into<String>, title: impl Into<Slot>, trigger: El) -> Self {
        let mut p = Self::new(key, false, title, trigger);
        p.open = None;
        p
    }

    pub fn open(mut self, open: bool) -> Self { self.open = Some(open); self }
    pub fn default_open(mut self, default_open: bool) -> Self { self.default_open = default_open; self }
    pub fn description(mut self, desc: impl Into<Slot>) -> Self { self.description = Some(desc.into()); self }
    pub fn placement(mut self, placement: Placement) -> Self { self.placement = placement; self }
    pub fn arrow(mut self, show: bool) -> Self { self.arrow = show; self }
    pub fn arrow_point_at_center(mut self, center: bool) -> Self { self.arrow_point_at_center = center; self }
    pub fn auto_adjust_overflow(mut self, adjust: bool) -> Self { self.auto_adjust_overflow = adjust; self }
    pub fn boundary_key(mut self, key: impl Into<String>) -> Self { self.boundary_key = Some(key.into()); self }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width.is_finite().then_some(width.max(120.0));
        self
    }

    pub fn ok_text(mut self, text: impl Into<String>) -> Self { self.ok_text = Some(text.into()); self }
    pub fn cancel_text(mut self, text: impl Into<String>) -> Self { self.cancel_text = Some(text.into()); self }
    pub fn ok_type(mut self, ty: ButtonType) -> Self { self.ok_type = ty; self }
    pub fn ok_danger(mut self, danger: bool) -> Self { self.ok_danger = danger; self }
    pub fn ok_loading(mut self, loading: bool) -> Self { self.ok_loading = loading; self }
    pub fn ok_button_props(mut self, props: PopconfirmButtonProps) -> Self { self.ok_button_props = Some(props); self }
    pub fn cancel_button_props(mut self, props: PopconfirmButtonProps) -> Self { self.cancel_button_props = Some(props); self }

    /// Enables self-contained async confirm loading (`secs` seconds) before auto-closing
    /// (`popconfirm/demo/promise.tsx`).
    pub fn async_confirm(mut self, secs: f32) -> Self {
        self.async_confirm_secs = (secs.is_finite() && secs > 0.0).then_some(secs);
        self
    }

    pub fn show_cancel(mut self, show: bool) -> Self { self.show_cancel = show; self }
    pub fn show_icon(mut self, show: bool) -> Self { self.show_icon = show; self }

    /// Hides the leading confirmation icon (equivalent to Ant Design `icon={null}`).
    pub fn no_icon(mut self) -> Self { self.show_icon = false; self }

    pub fn disabled(mut self, disabled: bool) -> Self { self.disabled = disabled; self }

    pub fn icon(mut self, icon: El) -> Self {
        self.custom_icon = Some(icon);
        self.show_icon = true;
        self
    }

    pub fn icon_source(mut self, icon: impl Into<IconSource>) -> Self {
        self.icon_source = Some(icon.into());
        self.show_icon = true;
        self
    }

    pub fn trigger_mode(mut self, mode: PopupTriggerMode) -> Self {
        self.trigger_modes = vec![mode];
        self
    }

    pub fn trigger_modes(mut self, modes: impl IntoIterator<Item = PopupTriggerMode>) -> Self {
        self.trigger_modes = modes.into_iter().collect();
        if self.trigger_modes.is_empty() {
            self.trigger_modes.push(PopupTriggerMode::Click);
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

    pub fn on_confirm<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.on_confirm = Some(TxHandler::new(f));
        self
    }

    pub fn on_cancel<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.on_cancel = Some(TxHandler::new(f));
        self
    }

    /// Typed callback invoked when interaction attempts to open or close the `Popconfirm`
    /// (`popconfirm/demo/dynamic-trigger.tsx`).
    pub fn on_open_change<S: 'static>(mut self, f: impl Fn(&mut S, bool, &mut Tx) + 'static) -> Self {
        self.on_open_change = Some(Rc::new(move |s, open, tx| {
            f(s.downcast::<S>(), open, tx);
        }));
        self
    }

    /// Callback invoked when clicking inside the confirmation popover card (`onPopupClick`).
    pub fn on_popup_click<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.on_popup_click = Some(TxHandler::new(f));
        self
    }

    /// Applies static semantic structure styles (`popconfirm/demo/style-class.tsx`).
    pub fn styles(mut self, styles: PopconfirmStyles) -> Self {
        self.styles = Some(styles);
        self
    }

    /// Applies dynamic semantic structure styles based on resolved `Popconfirm` props.
    pub fn styles_fn(
        mut self,
        f: impl Fn(&PopconfirmStyleInfo) -> PopconfirmStyles + 'static,
    ) -> Self {
        self.styles_fn = Some(Rc::new(f));
        self
    }

    /// Attaches a [`PartModifiers<PopconfirmPart>`] collection for customizing root and sub-part elements.
    pub fn parts(mut self, parts: PartModifiers<PopconfirmPart>) -> Self {
        self.parts = parts;
        self
    }

    /// Appends a modifier targeting a specific [`PopconfirmPart`].
    pub fn map_part(
        mut self,
        part: PopconfirmPart,
        f: impl Fn(El, &crate::theme::AntTheme) -> El + 'static,
    ) -> Self {
        self.parts = self.parts.map_part(part, f);
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let store = cx.store();
        let scope = cx.scope();

        let trigger_key = format!("{}/trigger", self.key);
        let async_key = format!("{}/async", self.key);
        let place_key = format!("{}/place", self.key);
        let live_key = format!("{}/live-rects", self.key);
        let controlled = self.open.is_some();
        let has_hover = self.trigger_modes.contains(&PopupTriggerMode::Hover);
        let has_click = self.trigger_modes.contains(&PopupTriggerMode::Click);
        let has_ctx = self.trigger_modes.contains(&PopupTriggerMode::ContextMenu);

        let mut ctrl = PopupTriggerController::new(self.key.clone())
            .modes(self.trigger_modes.iter().copied())
            .mouse_enter_delay(self.mouse_enter_delay)
            .mouse_leave_delay(self.mouse_leave_delay)
            .disabled(self.disabled);
        if let Some(oc) = self.on_open_change.clone() {
            ctrl = ctrl.on_open_change_erased(oc);
        }

        if !controlled
            && self.default_open
            && !self.disabled
            && store.get::<PopupTriggerState>(scope, &self.key).is_none()
        {
            ctrl.set_open(cx, true);
        }

        let is_open = ctrl.is_open(cx, self.open);
        let trig_state = ctrl.state(cx);
        let mut async_st = store
            .get::<PopconfirmAsyncState>(scope, &async_key)
            .unwrap_or_default();
        if !is_open && async_st.pending {
            async_st.pending = false;
            async_st.seq = async_st.seq.wrapping_add(1);
            store.set(scope, &async_key, async_st);
        }
        let place_st = store
            .get::<PopconfirmPlaceState>(scope, &place_key)
            .unwrap_or_default();
        let live_rects = store.get_or_insert_with(scope, &live_key, PopconfirmLiveRects::default);

        let ok_props = self.ok_button_props.clone().unwrap_or_default();
        let cancel_props = self.cancel_button_props.clone().unwrap_or_default();

        let style_info = PopconfirmStyleInfo {
            placement: self.placement,
            arrow: self.arrow,
            disabled: self.disabled,
            open: is_open,
            show_cancel: self.show_cancel,
        };
        let mut resolved_styles = self.styles.clone().unwrap_or_default();
        if let Some(f) = &self.styles_fn {
            resolved_styles = resolved_styles.merge(f(&style_info));
        }

        // Wire trigger directly on `self.trigger` when uncontrolled or `on_open_change` is provided,
        // preserving caller-owned `on_press` buttons when controlled without `on_open_change`.
        let inner_trigger = if !self.disabled && (!controlled || self.on_open_change.is_some()) {
            ctrl.attach_trigger(cx, self.trigger.clone(), is_open, controlled)
        } else {
            self.trigger.clone()
        };
        let st_trig = store.clone();
        let sc_trig = scope.to_owned();
        let pk_trig = place_key.clone();
        let trigger = self.parts.apply_part(
            PopconfirmPart::Trigger,
            el().key(trigger_key.clone())
                .w_fit()
                .h_fit()
                .drawn_rect_into(&live_rects.trigger)
                .on_layout_any(move |rect, tx| {
                    let mut changed = false;
                    if valid_rect(rect).is_some() {
                        st_trig.update(&sc_trig, &pk_trig, PopconfirmPlaceState::default, |st| {
                            if rect_differs(st.trigger_rect, rect) {
                                st.trigger_rect = Some(rect);
                                changed = true;
                            }
                        });
                    }
                    if !(is_open && changed) {
                        tx.live_only();
                    }
                })
                .child(inner_trigger),
            theme,
        );

        let mut root = trigger;
        if let Some(rp) = resolved_styles.root_padding {
            root = root.padding(rp);
        }
        if let Some(rb) = resolved_styles.root_bg {
            root = root.fill(rb);
        }
        let root = self.parts.apply_part(PopconfirmPart::Root, root, theme);
        let root = self.parts.apply_root(root, theme);

        if is_open {
            push_popconfirm_popup(
                self,
                cx,
                &ctrl,
                PopupBuildInput {
                    trigger_key,
                    async_key,
                    place_key,
                    controlled,
                    has_hover,
                    has_click,
                    has_ctx,
                    trig_state,
                    async_st,
                    place_st,
                    live_rects,
                    ok_props,
                    cancel_props,
                    resolved_styles,
                },
            );
        }

        root
    }
}

// ─── Merged from `popconfirm_card.rs (popup card layout & async sentinel)` ────────────────────────────────────────────────

fn side_align_to_placement(side: Side, align: Align) -> Placement {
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

#[inline]
fn valid_rect(r: [f32; 4]) -> Option<[f32; 4]> {
    (r[0].is_finite()
        && r[1].is_finite()
        && r[2].is_finite()
        && r[3].is_finite()
        && r[2] > 0.5
        && r[3] > 0.5)
        .then_some(r)
}

#[inline]
fn rect_differs(prev: Option<[f32; 4]>, next: [f32; 4]) -> bool {
    prev.is_none_or(|p| {
        (p[0] - next[0]).abs() > 0.5
            || (p[1] - next[1]).abs() > 0.5
            || (p[2] - next[2]).abs() > 0.5
            || (p[3] - next[3]).abs() > 0.5
    })
}

fn reset_async(store: &WidgetStore, scope: &str, async_key: &str) {
    store.update(scope, async_key, PopconfirmAsyncState::default, |st| {
        if st.pending {
            st.pending = false;
            st.seq = st.seq.wrapping_add(1);
        }
    });
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct PopconfirmAsyncState {
    pending: bool,
    seq: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct PopconfirmPlaceState {
    trigger_rect: Option<[f32; 4]>,
    card_rect: Option<[f32; 4]>,
    placed_side: Option<Side>,
}

#[derive(Clone)]
struct PopconfirmLiveRects {
    trigger: Live<[f32; 4]>,
    card: Live<[f32; 4]>,
}

impl Default for PopconfirmLiveRects {
    fn default() -> Self {
        Self {
            trigger: Live::new([f32::NAN; 4]),
            card: Live::new([f32::NAN; 4]),
        }
    }
}

struct PopupBuildInput {
    trigger_key: String,
    async_key: String,
    place_key: String,
    controlled: bool,
    has_hover: bool,
    has_click: bool,
    has_ctx: bool,
    trig_state: PopupTriggerState,
    async_st: PopconfirmAsyncState,
    place_st: PopconfirmPlaceState,
    live_rects: PopconfirmLiveRects,
    ok_props: PopconfirmButtonProps,
    cancel_props: PopconfirmButtonProps,
    resolved_styles: PopconfirmStyles,
}

fn build_dismiss_handler(
    cx: &UiCtx,
    ctrl: &PopupTriggerController,
    controlled: bool,
    async_key: &str,
    on_open_change: &Option<OpenChangeFn>,
) -> Option<TxHandler> {
    let store = cx.store().clone();
    let scope = cx.scope().to_owned();
    let ak = async_key.to_owned();
    if !controlled {
        let ctrl_close = ctrl.close_handler(cx, false, None);
        Some(TxHandler::from_erased(move |s, tx| {
            reset_async(&store, &scope, &ak);
            ctrl_close.call(s, tx);
        }))
    } else if let Some(oc) = on_open_change.clone() {
        Some(TxHandler::from_erased(move |s, tx| {
            reset_async(&store, &scope, &ak);
            oc(s, false, tx);
        }))
    } else {
        None
    }
}

#[allow(clippy::too_many_arguments)]
fn build_cancel_handler(
    cx: &UiCtx,
    ctrl: &PopupTriggerController,
    controlled: bool,
    async_key: &str,
    on_open_change: &Option<OpenChangeFn>,
    on_cancel: Option<TxHandler>,
    cancel_disabled: bool,
    cancel_loading: bool,
    cancel_on_click: Option<TxHandler>,
) -> Option<TxHandler> {
    if cancel_disabled || cancel_loading {
        return None;
    }
    let store = cx.store().clone();
    let scope = cx.scope().to_owned();
    let ak = async_key.to_owned();
    let ctrl_close = (!controlled).then(|| ctrl.close_handler(cx, false, None));
    let oc = on_open_change.clone();
    Some(TxHandler::from_erased(move |mut s, tx| {
        reset_async(&store, &scope, &ak);
        if let Some(cc) = &ctrl_close {
            cc.call(s.reborrow(), tx);
        } else if let Some(cb) = &oc {
            cb(s.reborrow(), false, tx);
        }
        if let Some(uc) = &on_cancel {
            uc.call(s.reborrow(), tx);
        }
        if let Some(ck) = &cancel_on_click {
            ck.call(s, tx);
        }
    }))
}

#[allow(clippy::too_many_arguments)]
fn build_confirm_handler(
    cx: &UiCtx,
    ctrl: &PopupTriggerController,
    controlled: bool,
    async_key: &str,
    async_enabled: bool,
    on_open_change: &Option<OpenChangeFn>,
    on_confirm: Option<TxHandler>,
    eff_loading: bool,
    ok_disabled: bool,
    ok_on_click: Option<TxHandler>,
) -> Option<TxHandler> {
    if eff_loading || ok_disabled {
        return None;
    }
    if async_enabled {
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let ak = async_key.to_owned();
        return Some(TxHandler::from_erased(move |mut s, tx| {
            store.update(&scope, &ak, PopconfirmAsyncState::default, |st| {
                st.pending = true;
                st.seq = st.seq.wrapping_add(1);
            });
            tx.animated();
            if let Some(uo) = &on_confirm {
                uo.call(s.reborrow(), tx);
            }
            if let Some(ck) = &ok_on_click {
                ck.call(s, tx);
            }
        }));
    }
    let ctrl_close = (!controlled).then(|| ctrl.close_handler(cx, false, None));
    let oc = on_open_change.clone();
    Some(TxHandler::from_erased(move |mut s, tx| {
        if let Some(uo) = &on_confirm {
            uo.call(s.reborrow(), tx);
        }
        if let Some(cc) = &ctrl_close {
            cc.call(s.reborrow(), tx);
        } else if let Some(cb) = &oc {
            cb(s.reborrow(), false, tx);
        }
        if let Some(ck) = &ok_on_click {
            ck.call(s, tx);
        }
    }))
}

fn push_popconfirm_popup(
    mut p: Popconfirm,
    cx: &UiCtx,
    ctrl: &PopupTriggerController,
    in_ctx: PopupBuildInput,
) {
    let theme = cx.theme();
    let locale = cx.locale();
    let store = cx.store();
    let scope = cx.scope();

    let PopupBuildInput {
        trigger_key,
        async_key,
        place_key,
        controlled,
        has_hover,
        has_click,
        has_ctx,
        trig_state,
        async_st,
        place_st,
        live_rects,
        ok_props,
        cancel_props,
        resolved_styles,
    } = in_ctx;

    let ok_type = ok_props.button_type.unwrap_or(p.ok_type);
    let ok_danger = ok_props.danger.unwrap_or(p.ok_danger);
    let ok_disabled = ok_props.disabled.unwrap_or(false);
    let eff_loading = p.ok_loading || ok_props.loading.unwrap_or(false) || async_st.pending;
    let cancel_type = cancel_props.button_type.unwrap_or(ButtonType::Default);
    let cancel_danger = cancel_props.danger.unwrap_or(false);
    let cancel_disabled = cancel_props.disabled.unwrap_or(false);
    let cancel_loading = cancel_props.loading.unwrap_or(false);

    let dismiss_h = build_dismiss_handler(cx, ctrl, controlled, &async_key, &p.on_open_change);
    let cancel_h = build_cancel_handler(
        cx,
        ctrl,
        controlled,
        &async_key,
        &p.on_open_change,
        p.on_cancel.take(),
        cancel_disabled,
        cancel_loading,
        cancel_props.on_click.clone(),
    );
    let confirm_h = build_confirm_handler(
        cx,
        ctrl,
        controlled,
        &async_key,
        p.async_confirm_secs.is_some(),
        &p.on_open_change,
        p.on_confirm.take(),
        eff_loading,
        ok_disabled,
        ok_props.on_click.clone(),
    );

    if let Some(pc) = p.on_popup_click.take() {
        let card_live = live_rects.card.clone();
        let fallback_card = place_st.card_rect;
        cx.push_popup(
            el().key(format!("{}/popup-click", p.key))
                .role("none")
                .absolute(0.0, 0.0)
                .w(1.0)
                .h(1.0)
                .a11y_hidden()
                .frame_motion(Anim::INSTANT)
                .transition(Transition::none())
                .instant_changes()
                .on_any_press_handler(AnyPressHandler::from_erased(move |s, btn, ev, tx| {
                    if btn != PointerButton::Primary {
                        tx.live_only();
                        return;
                    }
                    let rect = valid_rect(card_live.get()).or(fallback_card);
                    let inside = rect.is_some_and(|r| {
                        ev.window_x >= r[0]
                            && ev.window_x <= r[0] + r[2]
                            && ev.window_y >= r[1]
                            && ev.window_y <= r[1] + r[3]
                    });
                    if inside {
                        pc.call(s, tx);
                    } else {
                        tx.live_only();
                    }
                })),
        );
    }

    let needs_scrim = !has_hover || (!trig_state.opened_by_hover && (has_click || has_ctx));
    if needs_scrim
        && (has_click || has_ctx || controlled)
        && let Some(dh) = dismiss_h.clone()
    {
        let protect_trig = (has_click && (!controlled || p.on_open_change.is_some()))
            .then(|| trigger_key.clone());
        PopupDismiss::new(format!("{}/scrim", p.key), dh)
            .protect_popup(format!("{}/card", p.key))
            .protect_trigger_opt(protect_trig)
            .push(cx);
    }

    let ok_label = p
        .ok_text
        .take()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| locale.popconfirm.ok_text.clone());
    let cancel_label = p
        .cancel_text
        .take()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| locale.popconfirm.cancel_text.clone());

    let mut ok_b = Button::new(ok_label)
        .key(format!("{}/yes", p.key))
        .button_type(ok_type)
        .danger(ok_danger)
        .disabled(ok_disabled)
        .loading(eff_loading)
        .size(ComponentSize::Small);
    ok_b = ok_props.apply_visuals(ok_b);
    if let Some(oh) = confirm_h {
        ok_b = ok_b.on_press_handler(oh);
    }
    let ok_el = p
        .parts
        .apply_part(PopconfirmPart::OkButton, ok_b.build(cx), theme);

    let mut footer = row().w_full().justify_end().gap(8.0);
    if p.show_cancel {
        let mut cancel_b = Button::new(cancel_label)
            .key(format!("{}/no", p.key))
            .button_type(cancel_type)
            .danger(cancel_danger)
            .disabled(cancel_disabled)
            .loading(cancel_loading)
            .size(ComponentSize::Small);
        cancel_b = cancel_props.apply_visuals(cancel_b);
        if let Some(ch) = cancel_h {
            cancel_b = cancel_b.on_press_handler(ch);
        }
        let cancel_el = p
            .parts
            .apply_part(PopconfirmPart::CancelButton, cancel_b.build(cx), theme);
        footer = footer.child(cancel_el);
    }
    footer = p
        .parts
        .apply_part(PopconfirmPart::Footer, footer.child(ok_el), theme);

    let a11y_title = p
        .title
        .search_text()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&locale.common.confirm)
        .to_owned();
    let has_desc = p.description.is_some();
    let sel_tint = theme.primary.base.alpha(0.22);
    let pad = resolved_styles.container_padding.unwrap_or(12.0);
    let icon_size = resolved_styles.icon_size.unwrap_or(14.0);
    let icon_color = resolved_styles.icon_color.unwrap_or(theme.warning.base);
    let title_color = resolved_styles.title_color.unwrap_or(theme.color_text);
    let content_color = resolved_styles.content_color.unwrap_or(theme.color_text);
    let max_card_w = 360.0_f32;
    let max_msg_w = (max_card_w - pad * 2.0).max(120.0);
    let max_text_w = if p.show_icon {
        (max_msg_w - icon_size - 8.0).max(80.0)
    } else {
        max_msg_w
    };

    let title_el = match p.title {
        Slot::Text(s) => {
            let t = text(s)
                .font(if has_desc {
                    theme.font_strong()
                } else {
                    theme.font_base()
                })
                .color(title_color)
                .selectable(true)
                .selection_color(sel_tint)
                .wrap();
            if p.width.is_some() {
                t.w_full()
            } else {
                t.shrink().min_w(0.0)
            }
        }
        Slot::Custom { render, .. } => render(cx),
    };
    let mut msg_col = col()
        .selection_group(true)
        .gap(4.0)
        .child(p.parts.apply_part(PopconfirmPart::Title, title_el, theme));
    msg_col = if p.width.is_some() {
        msg_col.grow(1.0).min_w(0.0)
    } else {
        msg_col.shrink().min_w(0.0).max_w(max_text_w)
    };

    if let Some(desc_slot) = p.description.take() {
        let desc_el = match desc_slot {
            Slot::Text(desc) => {
                let d = text(desc)
                    .font(theme.font_base())
                    .color(content_color)
                    .selectable(true)
                    .selection_color(sel_tint)
                    .wrap();
                if p.width.is_some() {
                    d.w_full()
                } else {
                    d.shrink().min_w(0.0)
                }
            }
            Slot::Custom { render, .. } => render(cx),
        };
        msg_col = msg_col.child(p.parts.apply_part(
            PopconfirmPart::Description,
            desc_el,
            theme,
        ));
    }

    let mut msg_row = row().gap(8.0).items_start();
    msg_row = if p.width.is_some() {
        msg_row.w_full()
    } else {
        msg_row.w_fit().max_w(max_msg_w)
    };
    if p.show_icon {
        let icon_el = if let Some(src) = p.icon_source.take() {
            src.render(cx, icon_size, icon_color)
        } else if let Some(custom) = p.custom_icon.take() {
            custom
        } else {
            AntIcon::new(&crate::icons::EXCLAMATION_CIRCLE_FILLED)
                .size(icon_size)
                .color(icon_color)
                .build(cx)
        };
        let icon_top = ((theme.line_height_base - icon_size) * 0.5).max(0.0);
        let icon_wrap = p.parts.apply_part(
            PopconfirmPart::Icon,
            el().w(icon_size).pt(icon_top).child(icon_el),
            theme,
        );
        msg_row = msg_row.child(icon_wrap);
    }
    msg_row = msg_row.child(msg_col);

    let trig_rect_eff = valid_rect(live_rects.trigger.get()).or(place_st.trigger_rect);
    let card_rect_eff = valid_rect(live_rects.card.get()).or(place_st.card_rect);
    let est_card_w = p
        .width
        .or_else(|| card_rect_eff.map(|r| r[2]))
        .unwrap_or(260.0);

    let (side, align) = p.placement.to_side_align();
    let probe_key = if has_hover {
        format!("{}/bridge", p.key)
    } else {
        format!("{}/card", p.key)
    };
    let memo_placed = p
        .auto_adjust_overflow
        .then(|| rune::memo::anchor_placement(&probe_key))
        .flatten();
    let (arrow_side, resolved_align) = if let Some((ms, ma)) = memo_placed {
        (ms, ma)
    } else if p.auto_adjust_overflow {
        let s_side = if let Some(ps) = place_st.placed_side {
            ps
        } else if let Some(tr) = trig_rect_eff {
            match side {
                Side::Top if tr[1] < 115.0 => Side::Bottom,
                Side::Left if tr[0] < est_card_w + 16.0 => Side::Right,
                _ => side,
            }
        } else {
            side
        };
        (s_side, align)
    } else {
        (side, align)
    };
    let eff_placement = side_align_to_placement(arrow_side, resolved_align);
    let arrow_align = if p.arrow_point_at_center {
        Align::Center
    } else {
        resolved_align
    };
    let cross_offset = resolve_popup_arrow_cross_offset(
        arrow_side,
        resolved_align,
        p.arrow_point_at_center,
        trig_rect_eff,
        card_rect_eff,
    );
    let surf_bg = resolved_styles
        .container_bg
        .unwrap_or(theme.color_bg_elevated);
    let surf_radius = resolved_styles
        .container_radius
        .unwrap_or(theme.border_radius_lg);
    let surf_border = resolved_styles
        .container_border
        .filter(|(w, _)| *w > 0.0)
        .or_else(|| {
            (theme.dark && resolved_styles.container_bg.is_none())
                .then_some((1.0, theme.color_border_secondary))
        });
    let surf_shadow = resolved_styles
        .container_shadow_alpha
        .unwrap_or(if theme.dark { 0.34 } else { 0.14 });
    let mut surface = PopupSurface::new(arrow_side, surf_bg)
        .align(arrow_align)
        .arrow(p.arrow)
        .radius(surf_radius)
        .border_opt(surf_border)
        .shadow_alpha(surf_shadow)
        .cross_offset_opt(cross_offset);
    if p.arrow && arrow_align == Align::Center {
        let fallback_off = cross_offset.unwrap_or_else(|| match arrow_side {
            Side::Top | Side::Bottom => card_rect_eff.map_or(130.0, |r| r[2] * 0.5),
            Side::Left | Side::Right => card_rect_eff.map_or(52.0, |r| r[3] * 0.5),
        });
        surface = surface.live_arrow_rects(&live_rects.trigger, &live_rects.card, fallback_off);
    }

    let mut card = col()
        .key(format!("{}/card", p.key))
        .role("dialog")
        .label(a11y_title)
        .hit()
        .h_fit()
        .padding(pad)
        .gap(8.0)
        .radius(surf_radius)
        .drawn_rect_into(&live_rects.card)
        .focus_return(trigger_key.clone())
        .child(surface.build_canvas().key(format!("{}/surface", p.key)));
    card = if let Some(w) = p.width {
        card.w(w)
    } else {
        card.w_fit().max_w(max_card_w)
    };

    let st_card = store.clone();
    let sc_card = scope.to_owned();
    let pk_card = place_key;
    card = card.on_layout_any(move |rect, tx| {
        let mut changed = false;
        st_card.update(&sc_card, &pk_card, PopconfirmPlaceState::default, |st| {
            if valid_rect(rect).is_some() && rect_differs(st.card_rect, rect) {
                st.card_rect = Some(rect);
                changed = true;
            }
            if let Some(tr) = st.trigger_rect {
                let resolved = match side {
                    Side::Top | Side::Bottom => {
                        if rect[1] >= tr[1] + tr[3] - 4.0 {
                            Side::Bottom
                        } else if rect[1] + rect[3] <= tr[1] + 4.0 {
                            Side::Top
                        } else {
                            side
                        }
                    }
                    Side::Left | Side::Right => {
                        if rect[0] >= tr[0] + tr[2] - 4.0 {
                            Side::Right
                        } else if rect[0] + rect[2] <= tr[0] + 4.0 {
                            Side::Left
                        } else {
                            side
                        }
                    }
                };
                if st.placed_side != Some(resolved) {
                    st.placed_side = Some(resolved);
                    changed = true;
                }
            }
        });
        if !changed {
            tx.live_only();
        }
    });

    card = card.child(msg_row).child(footer);
    if p.arrow {
        let probe = surface.build_arrow_probe().key(format!("{}/arrow", p.key));
        card = card.child(p.parts.apply_part(PopconfirmPart::Arrow, probe, theme));
    }

    if let Some(delay_secs) = p.async_confirm_secs {
        let token = if async_st.pending {
            async_st.seq.max(1)
        } else {
            0
        };
        let store_done = store.clone();
        let scope_done = scope.to_owned();
        let ak_done = async_key;
        let key_done = p.key.clone();
        let oc_done = p.on_open_change.clone();
        let mut timer = el()
            .key(format!("{}/async-timer", p.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert()
            .a11y_hidden()
            .transition(Transition::none())
            .animated_changes()
            .opacity(if async_st.pending { 1.0 } else { 0.0 });
        if async_st.pending {
            timer = timer
                .opacity_motion(Curve::tween(delay_secs, Easing::LINEAR).completion(token))
                .on_anim_complete_handler(move |s, tok, finished, tx| {
                    if tok == token && finished {
                        let mut matched = false;
                        store_done.update(
                            &scope_done,
                            &ak_done,
                            PopconfirmAsyncState::default,
                            |st| {
                                if st.pending && st.seq == token {
                                    st.pending = false;
                                    matched = true;
                                }
                            },
                        );
                        if matched {
                            if !controlled {
                                store_done.update(
                                    &scope_done,
                                    &key_done,
                                    PopupTriggerState::default,
                                    |st| {
                                        st.open = false;
                                        st.opened_by_hover = false;
                                    },
                                );
                            }
                            if let Some(oc) = &oc_done {
                                oc(s, false, tx);
                            }
                            tx.animated();
                        }
                    }
                });
        } else {
            timer = timer.opacity_motion(Anim::INSTANT);
        }
        card = card.child(timer);
    }

    if !has_hover {
        card = if p.auto_adjust_overflow {
            card.anchored_fit(trigger_key.clone(), side, align, 10.0)
        } else {
            card.anchored(trigger_key.clone(), side, align, 10.0)
        };
        if let Some(bk) = &p.boundary_key {
            card = card.anchored_in(bk.clone());
        }
    }
    card = MotionPrimitives::popup_transition(card, eff_placement, theme);
    if let Some(dh) = dismiss_h {
        card = card.on_escape_handler(dh);
    }
    card = p.parts.apply_part(PopconfirmPart::Card, card, theme);

    if has_hover {
        let mut bridged = ctrl.wrap_popup_hover_bridge(
            cx,
            format!("{}/bridge", p.key),
            trigger_key,
            side,
            align,
            10.0,
            controlled,
            card,
        );
        if let Some(bk) = &p.boundary_key {
            bridged = bridged.anchored_in(bk.clone());
        }
        cx.push_popup(bridged);
    } else {
        cx.push_popup(card);
    }
}
