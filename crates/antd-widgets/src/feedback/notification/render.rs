//! Shared notification card & stack renderer across Window, Canvas Container,
//! Desktop OS Overlay, and Desktop Preview surfaces.

use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Arc;

use antd_primitives::context::UiCtx;
use antd_primitives::icons::AntIcon;
use antd_primitives::primitives::{CloseIconButton, IconSource, PartModifiers, Slot};
use antd_tokens::locale::is_zh_cn_tag;
use antd_tokens::theme::AntTheme;
use antd_tokens::types::{ComponentSize, alpha_over, mix};
use rune::{
    Anim, Color, Cursor, Curve, Easing, El, PointerEvent, PointerHandler, Transition, Tx,
    TxHandler, col, el, row, text,
};

use crate::feedback::message::{NoticeKind, build_notice_icon, notice_color};
use crate::general::Button;
use crate::theme::AntThemeExt;

use super::ProgressLiveMap;
use super::types::{
    NotificationAskSpec, NotificationBeforeCloseFn, NotificationEntry, NotificationFill,
    NotificationPart, NotificationPlacement, NotificationStackConfig, NotificationTokens,
    NotificationTransition, NotificationTypeBgs, NotificationVariant,
};

const DEFAULT_ESTIMATED_CARD_HEIGHT: f32 = 108.0;
const STACK_PEEK_STEP: f32 = 8.0;
const STACK_EXPANDED_GAP: f32 = 16.0;
const STACK_VISIBLE_LAYERS: usize = 3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct NotificationStackExpanded(pub(crate) bool);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct NotificationCardHovered(pub(crate) bool);

#[derive(Clone, Copy, Debug, PartialEq)]
struct NotificationCardHeight(f32);

pub(crate) struct RenderConfig<'a> {
    pub last_now: f64,
    pub width: f32,
    pub top: f32,
    pub bottom: f32,
    pub rtl: bool,
    pub progress_bg: Option<&'a NotificationFill>,
    pub type_bgs: Option<&'a NotificationTypeBgs>,
    pub stack: NotificationStackConfig,
    pub progress_lives: &'a ProgressLiveMap,
    /// Optional cap on visible cards when expanded or unstacked (used by `DesktopOverlayState`
    /// to keep every visible card completely inside monitor `WorkArea`).
    pub max_visible_expanded: Option<usize>,
    /// Optional total item count override shown on the Clear All bar when overflow cards are hidden.
    pub total_count_override: Option<usize>,
}

pub(crate) fn measured_card_height(
    store: &antd_primitives::store::WidgetStore,
    scope: &str,
    prefix: &str,
    id: u64,
) -> Option<f32> {
    let hk = format!("{prefix}-h-{id}");
    store.get::<NotificationCardHeight>(scope, &hk).map(|h| h.0)
}

pub(crate) fn is_stack_expanded(
    store: &antd_primitives::store::WidgetStore,
    scope: &str,
    stack_key: &str,
) -> bool {
    let exp_key = format!("{stack_key}-expanded");
    store
        .get::<NotificationStackExpanded>(scope, &exp_key)
        .is_some_and(|st| st.0)
}

pub(crate) enum RenderSurface {
    Window,
    Canvas {
        token: String,
        padding: f32,
        max_card_width: f32,
        available_width: Option<f32>,
        right_click_clear: bool,
        show_clear_bar: bool,
    },
    DesktopOverlay {
        card_width: f32,
        right_click_clear: bool,
        show_clear_bar: bool,
    },
    DesktopPreview {
        card_width: f32,
        available_width: Option<f32>,
        right_click_clear: bool,
        show_clear_bar: bool,
    },
}

impl RenderSurface {
    fn key_prefix(&self) -> &'static str {
        match self {
            Self::Window => "antd-notif",
            Self::Canvas { .. } => "antd-notif-canvas",
            Self::DesktopOverlay { .. } => "antd-notif-desktop",
            Self::DesktopPreview { .. } => "antd-notif-preview",
        }
    }

    fn is_desktop_overlay(&self) -> bool {
        matches!(self, Self::DesktopOverlay { .. })
    }

    fn right_click_clear(&self, global_flag: bool) -> bool {
        match self {
            Self::Window => global_flag,
            Self::Canvas {
                right_click_clear, ..
            }
            | Self::DesktopOverlay {
                right_click_clear, ..
            }
            | Self::DesktopPreview {
                right_click_clear, ..
            } => *right_click_clear,
        }
    }

    fn show_clear_bar(&self) -> bool {
        match self {
            Self::Window => false,
            Self::Canvas { show_clear_bar, .. }
            | Self::DesktopOverlay { show_clear_bar, .. }
            | Self::DesktopPreview { show_clear_bar, .. } => *show_clear_bar,
        }
    }

    fn max_allowed_width(&self, theme: &AntTheme) -> f32 {
        match self {
            Self::Window => (theme.viewport_width - 32.0).max(240.0),
            Self::Canvas {
                padding,
                available_width,
                ..
            } => {
                let vp_cap = (theme.viewport_width - 32.0).max(240.0);
                let avail = available_width.map_or(vp_cap, |w| w.min(vp_cap));
                (avail - *padding * 2.0).max(200.0)
            }
            Self::DesktopOverlay { card_width, .. } => *card_width,
            Self::DesktopPreview {
                available_width, ..
            } => {
                let avail =
                    available_width.unwrap_or_else(|| (theme.viewport_width - 32.0).max(220.0));
                (avail - 24.0).max(200.0)
            }
        }
    }

    fn base_card_width(&self, theme: &AntTheme, config_width: f32, token_width: f32) -> f32 {
        let max_avail = self.max_allowed_width(theme);
        match self {
            Self::Window => {
                let configured = if (config_width - 384.0).abs() > f32::EPSILON {
                    config_width
                } else {
                    token_width
                };
                configured.max(200.0).min(max_avail)
            }
            Self::Canvas { max_card_width, .. } => max_card_width.min(max_avail),
            Self::DesktopOverlay { card_width, .. } => *card_width,
            Self::DesktopPreview { card_width, .. } => card_width.min(max_avail),
        }
    }

    fn item_card_width(
        &self,
        theme: &AntTheme,
        base_w: f32,
        override_w: Option<f32>,
    ) -> f32 {
        match override_w {
            Some(w) => w.max(200.0).min(self.max_allowed_width(theme)),
            None => base_w,
        }
    }

    fn stack_key(&self, placement: NotificationPlacement) -> String {
        match self {
            Self::Window => placement.stack_key().to_owned(),
            Self::Canvas { token, .. } => format!("{}-canvas-{token}", placement.stack_key()),
            Self::DesktopOverlay { .. } => format!("{}-desktop-os", placement.stack_key()),
            Self::DesktopPreview { .. } => format!("{}-desktop-preview", placement.stack_key()),
        }
    }
}

pub(crate) struct RenderCardData<'a> {
    pub id: u64,
    pub kind: NoticeKind,
    pub variant: NotificationVariant,
    pub placement: NotificationPlacement,
    pub transition: NotificationTransition,
    pub title: &'a str,
    pub description: &'a str,
    pub duration: f64,
    pub expires_at: Option<f64>,
    pub paused_remaining: Option<f64>,
    pub stays_open: bool,
    pub show_progress: bool,
    pub pause_on_hover: bool,
    pub show_icon: bool,
    pub closable: bool,
    pub close_on_hover: bool,
    pub show_date_time: bool,
    pub timestamp_text: Option<&'a str>,
    pub custom_icon: Option<IconSource>,
    pub close_icon: Option<IconSource>,
    pub width: Option<f32>,
    pub actions: Option<&'a Slot>,
    pub ask: Option<&'a NotificationAskSpec>,
    pub bg: Option<Color>,
    pub bg_fill: Option<&'a NotificationFill>,
    pub progress_bg: Option<&'a NotificationFill>,
    pub on_before_close: Option<NotificationBeforeCloseFn>,
    pub on_click_handler: Option<TxHandler>,
    pub on_close_handler: Option<TxHandler>,
    pub on_close_notify: Option<Arc<dyn Fn() + Send + Sync>>,
    pub on_confirm_handler: Option<TxHandler>,
    pub on_cancel_handler: Option<TxHandler>,
    pub parts: Option<&'a PartModifiers<NotificationPart>>,
}

impl<'a> RenderCardData<'a> {
    pub(crate) fn from_entry(entry: &'a NotificationEntry) -> Self {
        Self {
            id: entry.id,
            kind: entry.kind,
            variant: entry.variant,
            placement: entry.placement,
            transition: entry.transition,
            title: &entry.title,
            description: &entry.description,
            duration: entry.duration,
            expires_at: entry.expires_at,
            paused_remaining: entry.paused_remaining,
            stays_open: entry.stays_open,
            show_progress: entry.show_progress,
            pause_on_hover: entry.pause_on_hover,
            show_icon: entry.show_icon,
            closable: entry.closable,
            close_on_hover: entry.close_on_hover,
            show_date_time: entry.show_date_time,
            timestamp_text: entry.timestamp_text.as_deref(),
            custom_icon: entry.custom_icon.clone(),
            close_icon: entry.close_icon.clone(),
            width: entry.width,
            actions: entry.actions.as_ref(),
            ask: entry.ask.as_ref(),
            bg: entry.bg,
            bg_fill: entry.bg_fill.as_ref(),
            progress_bg: entry.progress_bg.as_ref(),
            on_before_close: entry.on_before_close.clone(),
            on_click_handler: entry.on_click_handler.clone(),
            on_close_handler: entry.on_close_handler.clone(),
            on_close_notify: entry.on_close_notify.clone(),
            on_confirm_handler: entry.on_confirm_handler.clone(),
            on_cancel_handler: entry.on_cancel_handler.clone(),
            parts: entry.parts.as_ref(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum NotificationActionRole {
    Close,
    Confirm,
    Cancel,
}

impl NotificationActionRole {
    pub(crate) const fn is_confirm(self) -> bool {
        matches!(self, Self::Confirm)
    }
}

type MakeNotificationActionFn = Rc<
    dyn Fn(
        u64,
        NotificationActionRole,
        Option<NotificationBeforeCloseFn>,
        Option<TxHandler>,
        Option<Arc<dyn Fn() + Send + Sync>>,
    ) -> TxHandler,
>;
type NotificationStackHoverFn = Rc<dyn Fn(NotificationPlacement, bool, &mut Tx)>;

pub(crate) struct RenderCallbacks {
    /// Builds a dismiss handler for `Close`, `Confirm`, or `Cancel`.
    pub make_action: MakeNotificationActionFn,
    pub on_clear_group: Option<TxHandler>,
    pub hovered_ids: Rc<std::cell::RefCell<HashSet<u64>>>,
    pub on_stack_hover: NotificationStackHoverFn,
    pub clear_on_right_click_global: bool,
}

pub(crate) fn build_placement_stacks(
    cx: &UiCtx,
    items: &[RenderCardData<'_>],
    config: &RenderConfig<'_>,
    surface: &RenderSurface,
    callbacks: &RenderCallbacks,
    parts: &PartModifiers<NotificationPart>,
) -> Vec<(NotificationPlacement, El)> {
    let mut out = Vec::new();
    let theme = cx.theme();
    let store = cx.store();
    let scope = cx.scope();
    let ntf_tokens = theme.ext::<NotificationTokens>();
    let base_w = surface.base_card_width(theme, config.width, ntf_tokens.width);
    let prefix = surface.key_prefix();
    let stack_anim: Anim = if theme.motion {
        Curve::tween(0.24, Easing::EASE_IN_OUT).into()
    } else {
        Anim::INSTANT
    };
    let stack_op_anim: Anim = if theme.motion {
        Curve::tween(0.20, Easing::EASE_IN_OUT).into()
    } else {
        Anim::INSTANT
    };

    for placement in NotificationPlacement::ALL {
        let group: Vec<&RenderCardData<'_>> =
            items.iter().filter(|n| n.placement == placement).collect();
        if group.is_empty() {
            continue;
        }
        let stack_key = surface.stack_key(placement);
        let exp_key = format!("{stack_key}-expanded");
        let is_stacked = config.stack.enabled && group.len() > config.stack.threshold;
        let expanded = !is_stacked
            || store
                .get::<NotificationStackExpanded>(scope, &exp_key)
                .is_some_and(|st| st.0);
        let is_bottom = matches!(
            placement,
            NotificationPlacement::Bottom
                | NotificationPlacement::BottomLeft
                | NotificationPlacement::BottomRight
        );
        let is_right = matches!(
            placement,
            NotificationPlacement::TopRight | NotificationPlacement::BottomRight
        );
        let is_center = matches!(
            placement,
            NotificationPlacement::Top | NotificationPlacement::Bottom
        );

        let card_widths: Vec<f32> = group
            .iter()
            .map(|item| surface.item_card_width(theme, base_w, item.width))
            .collect();
        let max_card_w = card_widths
            .iter()
            .copied()
            .fold(base_w, f32::max);

        let total_count = config.total_count_override.unwrap_or(group.len());
        let visible_cap = config.max_visible_expanded;
        let overflow_count = if (expanded || !is_stacked)
            && let Some(cap) = visible_cap
            && total_count > cap
        {
            total_count.saturating_sub(cap)
        } else {
            0
        };
        let show_clear =
            (surface.show_clear_bar() && total_count >= 2) || overflow_count > 0;
        let clear_bar_el = show_clear.then(|| {
            callbacks.on_clear_group.as_ref().map(|clear_h| {
                build_clear_bar(
                    cx,
                    &format!("{prefix}-clear-{}", placement.index()),
                    total_count,
                    overflow_count,
                    clear_h.clone(),
                    surface.is_desktop_overlay(),
                    parts,
                )
            })
        }).flatten();

        let has_timed_pausable = group
            .iter()
            .any(|item| !item.stays_open && item.duration > 0.0 && item.pause_on_hover);

        let mut stack = if is_stacked {
            // Order newest -> oldest so `depth == 0` is always the front card.
            let mut ordered: Vec<(usize, &RenderCardData<'_>, f32)> = group
                .iter()
                .zip(card_widths.iter().copied())
                .enumerate()
                .map(|(i, (item, cw))| (i, *item, cw))
                .collect();
            ordered.sort_by_key(|a| std::cmp::Reverse(a.1.id));

            let heights: Vec<f32> = ordered
                .iter()
                .map(|(_, item, _)| {
                    measured_card_height(store, scope, prefix, item.id)
                        .unwrap_or(DEFAULT_ESTIMATED_CARD_HEIGHT)
                })
                .collect();
            let front_h = heights
                .first()
                .copied()
                .unwrap_or(DEFAULT_ESTIMATED_CARD_HEIGHT);
            let front_w = ordered.first().map_or(base_w, |(_, _, cw)| *cw);
            let visible_layers = ordered.len().min(STACK_VISIBLE_LAYERS);
            let expanded_visible_count = visible_cap
                .map_or(ordered.len(), |cap| cap.max(1).min(ordered.len()));
            let deck_h = if !expanded {
                front_h + (visible_layers.saturating_sub(1) as f32) * STACK_PEEK_STEP
            } else {
                heights.iter().take(expanded_visible_count).sum::<f32>()
                    + (expanded_visible_count.saturating_sub(1) as f32) * STACK_EXPANDED_GAP
            };

            let mut deck = el()
                .key(format!("{stack_key}-deck"))
                .w(max_card_w)
                .h(deck_h)
                .frame_motion(stack_anim)
                .transition(Transition::none())
                .transition_motion(Anim::INSTANT, Anim::INSTANT);

            let mut cumulative_y = 0.0_f32;
            for (depth, (_, item, cw)) in ordered.iter().enumerate() {
                let nat_h = heights[depth];
                let overflow_hidden = expanded && depth >= expanded_visible_count;
                let collapsed_back = (!expanded && depth >= 1) || overflow_hidden;
                let effective_w = if collapsed_back {
                    (*cw).min(front_w)
                } else {
                    *cw
                };
                let (scale, opacity, edge_off, p_order, inert, constrain_h) = if !expanded {
                    match depth {
                        0 => (1.0_f32, 1.0_f32, 0.0_f32, 100_i16, false, None),
                        1 => (
                            0.94_f32,
                            1.0_f32,
                            STACK_PEEK_STEP,
                            99_i16,
                            true,
                            Some(front_h),
                        ),
                        2 => (
                            0.88_f32,
                            1.0_f32,
                            STACK_PEEK_STEP * 2.0,
                            98_i16,
                            true,
                            Some(front_h),
                        ),
                        _ => (
                            0.88_f32,
                            0.0_f32,
                            STACK_PEEK_STEP * 2.0,
                            97_i16.saturating_sub(depth.min(90) as i16),
                            true,
                            Some(front_h),
                        ),
                    }
                } else if overflow_hidden {
                    (
                        0.88_f32,
                        0.0_f32,
                        0.0_f32,
                        0_i16,
                        true,
                        Some(front_h),
                    )
                } else {
                    let y = cumulative_y;
                    cumulative_y += nat_h + STACK_EXPANDED_GAP;
                    (
                        1.0_f32,
                        1.0_f32,
                        y,
                        100_i16.saturating_sub(depth.min(90) as i16),
                        false,
                        Some(nat_h),
                    )
                };

                let stack_depth = if collapsed_back {
                    depth.min(2) as f32
                } else {
                    0.0
                };
                let card = build_card(
                    cx,
                    item,
                    effective_w,
                    config,
                    &ntf_tokens,
                    stack_depth,
                    collapsed_back,
                    constrain_h.filter(|_| collapsed_back),
                    stack_anim,
                    stack_op_anim,
                    surface,
                    callbacks,
                    parts,
                );
                let slot = wrap_motion_slot(
                    item,
                    prefix,
                    effective_w,
                    theme.motion,
                    card,
                );
                let left_off = if is_center {
                    ((max_card_w - effective_w) * 0.5).max(0.0)
                } else if is_right {
                    (max_card_w - effective_w).max(0.0)
                } else {
                    0.0
                };
                let mut slot = if is_bottom {
                    slot.origin(0.5, 0.0)
                        .pin(Some(left_off), None, None, Some(edge_off))
                } else {
                    slot.origin(0.5, 1.0)
                        .pin(Some(left_off), Some(edge_off), None, None)
                };
                if let Some(sh) = constrain_h {
                    slot = slot.h(sh);
                }
                slot = slot
                    .scale(scale)
                    .opacity(opacity)
                    .paint_order(p_order)
                    .frame_motion(stack_anim)
                    .opacity_motion(stack_op_anim);
                if inert {
                    slot = slot.inert();
                }
                deck = deck.child(slot);
            }

            let mut container = col()
                .key(stack_key.clone())
                .w(max_card_w)
                .gap(8.0)
                .transition(Transition::none())
                .transition_motion(Anim::INSTANT, Anim::INSTANT);
            if let Some(bar) = clear_bar_el {
                container = container.child(bar);
            }
            container.child(deck)
        } else {
            let mut container = col()
                .key(stack_key.clone())
                .w(max_card_w)
                .gap(STACK_EXPANDED_GAP)
                .transition(Transition::none())
                .transition_motion(Anim::INSTANT, Anim::INSTANT);
            container = if is_center {
                container.items_center()
            } else if is_right {
                container.items_end()
            } else {
                container.items_start()
            };
            if let Some(bar) = clear_bar_el {
                container = container.child(bar);
            }
            let keep_indices: HashSet<usize> = match visible_cap {
                Some(cap) if group.len() > cap => {
                    let mut by_newest: Vec<(usize, u64)> =
                        group.iter().enumerate().map(|(i, it)| (i, it.id)).collect();
                    by_newest.sort_by_key(|a| std::cmp::Reverse(a.1));
                    by_newest.into_iter().take(cap.max(1)).map(|(i, _)| i).collect()
                }
                _ => (0..group.len()).collect(),
            };
            for (idx, (item, cw)) in group.iter().zip(card_widths.iter().copied()).enumerate() {
                if !keep_indices.contains(&idx) {
                    continue;
                }
                let card = build_card(
                    cx,
                    item,
                    cw,
                    config,
                    &ntf_tokens,
                    0.0,
                    false,
                    None,
                    stack_anim,
                    stack_op_anim,
                    surface,
                    callbacks,
                    parts,
                );
                let slot = wrap_motion_slot(item, prefix, cw, theme.motion, card)
                    .frame_motion(stack_anim)
                    .opacity_motion(stack_op_anim);
                container = container.child(slot);
            }
            container
        };

        if is_stacked || has_timed_pausable {
            let st_h = store.clone();
            let sc_h = scope.to_owned();
            let ek = exp_key;
            let on_sh = Rc::clone(&callbacks.on_stack_hover);
            stack = stack.hit().on_hover_change_any(move |inside, tx| {
                if is_stacked {
                    st_h.set(&sc_h, &ek, NotificationStackExpanded(inside));
                } else {
                    tx.live_only();
                }
                on_sh(placement, inside, tx);
            });
        }

        let stack = parts.apply_part(NotificationPart::Stack, stack, theme);
        let positioned = match surface {
            RenderSurface::Window => {
                let top_inset = (cx.titlebar_top_inset() + 12.0).max(config.top);
                let bottom_inset = config.bottom.max(0.0);
                position_pinned_stack(stack, &stack_key, placement, 24.0, top_inset, bottom_inset)
            }
            RenderSurface::Canvas { padding, .. } => {
                position_pinned_stack(stack, &stack_key, placement, *padding, *padding, *padding)
            }
            RenderSurface::DesktopPreview { .. } => {
                position_pinned_stack(stack, &stack_key, placement, 12.0, 12.0, 12.0)
            }
            RenderSurface::DesktopOverlay { .. } => stack,
        };
        out.push((placement, positioned));
    }
    out
}

fn wrap_motion_slot(
    item: &RenderCardData<'_>,
    prefix: &str,
    card_w: f32,
    motion_enabled: bool,
    card: El,
) -> El {
    let motion = item
        .transition
        .to_rune_transition(item.placement, motion_enabled);
    let (enter_anim, exit_anim): (Anim, Anim) = if motion_enabled {
        (
            Curve::tween(0.24, Easing::EASE_OUT).into(),
            Curve::tween(0.20, Easing::EASE_IN).into(),
        )
    } else {
        (Anim::INSTANT, Anim::INSTANT)
    };
    el().key(format!("{prefix}-slot-{}", item.id))
        .w(card_w)
        .transition(motion)
        .transition_motion(enter_anim, exit_anim)
        .child(card)
}

fn position_pinned_stack(
    stack: El,
    stack_key: &str,
    placement: NotificationPlacement,
    edge_inset: f32,
    top_inset: f32,
    bottom_inset: f32,
) -> El {
    match placement {
        NotificationPlacement::TopRight => stack.pin(None, Some(top_inset), Some(edge_inset), None),
        NotificationPlacement::TopLeft => stack.pin(Some(edge_inset), Some(top_inset), None, None),
        NotificationPlacement::Top => row()
            .key(format!("{stack_key}-center"))
            .justify_center()
            .pin(Some(edge_inset), Some(top_inset), Some(edge_inset), None)
            .child(stack),
        NotificationPlacement::BottomRight => {
            stack.pin(None, None, Some(edge_inset), Some(bottom_inset))
        }
        NotificationPlacement::BottomLeft => {
            stack.pin(Some(edge_inset), None, None, Some(bottom_inset))
        }
        NotificationPlacement::Bottom => row()
            .key(format!("{stack_key}-center"))
            .justify_center()
            .pin(Some(edge_inset), None, Some(edge_inset), Some(bottom_inset))
            .child(stack),
    }
}

fn build_clear_bar(
    cx: &UiCtx,
    key: &str,
    count: usize,
    overflow_count: usize,
    clear_h: TxHandler,
    hit_region: bool,
    parts: &PartModifiers<NotificationPart>,
) -> El {
    let theme = cx.theme();
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let label = match (is_zh, overflow_count > 0) {
        (true, true) => format!("清空全部 ({count}) · 另有 {overflow_count} 条"),
        (true, false) => format!("清空全部 ({count})"),
        (false, true) => format!("Clear All ({count}) · +{overflow_count} more"),
        (false, false) => format!("Clear All ({count})"),
    };
    let mut bar_btn = Button::new(label)
        .key(key.to_owned())
        .size(ComponentSize::Small)
        .on_press_handler(clear_h)
        .build(cx);
    if hit_region {
        bar_btn = bar_btn.hit();
    }
    let bar = row().w_full().justify_end().child(bar_btn);
    parts.apply_part(NotificationPart::ClearBar, bar, theme)
}

fn apply_both_parts(
    part: NotificationPart,
    el: El,
    global_parts: &PartModifiers<NotificationPart>,
    item_parts: Option<&PartModifiers<NotificationPart>>,
    theme: &AntTheme,
) -> El {
    let out = global_parts.apply_part(part, el, theme);
    match item_parts {
        Some(ip) => ip.apply_part(part, out, theme),
        None => out,
    }
}

#[allow(clippy::too_many_arguments)]
fn build_card(
    cx: &UiCtx,
    item: &RenderCardData<'_>,
    card_w: f32,
    config: &RenderConfig<'_>,
    ntf_tokens: &NotificationTokens,
    stack_depth: f32,
    collapsed_back: bool,
    clipped_height: Option<f32>,
    stack_anim: Anim,
    stack_op_anim: Anim,
    surface: &RenderSurface,
    callbacks: &RenderCallbacks,
    parts: &PartModifiers<NotificationPart>,
) -> El {
    let theme = cx.theme();
    let store = cx.store();
    let scope = cx.scope();
    let id = item.id;
    let rtl = config.rtl;
    let prefix = surface.key_prefix();
    let sel_tint = theme.primary.base.alpha(0.22);
    let item_parts = item.parts;
    let content_opacity = if collapsed_back { 0.0 } else { 1.0 };

    let hov_key = format!("{prefix}-hov-{id}");
    let card_hovered = if item.close_on_hover {
        store
            .get::<NotificationCardHovered>(scope, &hov_key)
            .is_some_and(|v| v.0)
    } else {
        true
    };

    let mut header_row = row().w_full().gap(12.0).items_start();
    let icon_el = item.show_icon.then(|| {
        let ic = if let Some(ref src) = item.custom_icon {
            src.render(cx, 24.0, notice_color(item.kind, theme))
        } else if item.variant == NotificationVariant::Ask {
            AntIcon::new(&crate::icons::QUESTION_CIRCLE)
                .size(24.0)
                .color(theme.primary.base)
                .build(cx)
        } else if item.variant == NotificationVariant::Fatal {
            AntIcon::new(&crate::icons::CLOSE_CIRCLE_FILLED)
                .size(24.0)
                .color(theme.error.base)
                .build(cx)
        } else {
            build_notice_icon(item.kind, 24.0, cx)
        };
        let icon_box = el()
            .key(format!("{prefix}-icon-{id}"))
            .size(24.0, 24.0)
            .shrink_by(0.0)
            .center()
            .child(ic);
        apply_both_parts(NotificationPart::Icon, icon_box, parts, item_parts, theme)
    });

    let close_pad = if item.closable { 28.0 } else { 0.0 };
    let mut title_el = text(item.title.to_owned())
        .font(theme.font_lg())
        .color(theme.color_text)
        .selectable(true)
        .selection_color(sel_tint)
        .wrap();
    if close_pad > 0.0 {
        title_el = if rtl {
            title_el.pl(close_pad)
        } else {
            title_el.pr(close_pad)
        };
    }
    let title_el = apply_both_parts(NotificationPart::Title, title_el, parts, item_parts, theme);

    let mut text_col = col()
        .grow(1.0)
        .min_w(0.0)
        .selection_group(true)
        .gap(8.0);
    if !item.title.is_empty() {
        text_col = text_col.child(title_el);
    }
    if !item.description.is_empty() {
        let mut desc_el = text(item.description.to_owned())
            .font(theme.font_base())
            .color(theme.color_text)
            .selectable(true)
            .selection_color(sel_tint)
            .wrap();
        if item.title.is_empty() && close_pad > 0.0 {
            desc_el = if rtl {
                desc_el.pl(close_pad)
            } else {
                desc_el.pr(close_pad)
            };
        }
        let desc_el = apply_both_parts(
            NotificationPart::Description,
            desc_el,
            parts,
            item_parts,
            theme,
        );
        text_col = text_col.child(desc_el);
    }
    if item.show_date_time
        && let Some(ts) = item.timestamp_text
        && !ts.is_empty()
    {
        let ts_el = apply_both_parts(
            NotificationPart::Timestamp,
            text(ts.to_owned())
                .font(theme.font_tabular(theme.font_size_sm))
                .color(theme.color_text_tertiary)
                .selectable(true)
                .selection_color(sel_tint),
            parts,
            item_parts,
            theme,
        );
        text_col = text_col.child(ts_el);
    }

    if rtl {
        header_row = header_row.child(text_col);
        if let Some(ic) = icon_el {
            header_row = header_row.child(ic);
        }
    } else {
        if let Some(ic) = icon_el {
            header_row = header_row.child(ic);
        }
        header_row = header_row.child(text_col);
    }

    let st_lay = store.clone();
    let sc_lay = scope.to_owned();
    let hk_lay = format!("{prefix}-h-{id}");
    let mut body_col = col()
        .key(format!("{prefix}-content-{id}"))
        .w_full()
        .shrink_by(0.0)
        .opacity(content_opacity)
        .opacity_motion(stack_op_anim)
        .transition(Transition::none())
        .transition_motion(Anim::INSTANT, Anim::INSTANT)
        .frame_motion(Anim::INSTANT)
        .px(24.0)
        .py(20.0)
        .gap(12.0)
        .child(header_row)
        .on_layout_any(move |rect, tx| {
            let h = rect[3];
            if h.is_finite() && h > 1.0 {
                let prev = st_lay
                    .get::<NotificationCardHeight>(&sc_lay, &hk_lay)
                    .map(|v| v.0);
                if prev.is_none_or(|p| (p - h).abs() > 0.5) {
                    st_lay.set(&sc_lay, &hk_lay, NotificationCardHeight(h));
                } else {
                    tx.live_only();
                }
            } else {
                tx.live_only();
            }
        });

    if item.variant == NotificationVariant::Ask {
        let loc = &cx.locale().common;
        let cancel_label = item
            .ask
            .and_then(|a| a.cancel_text.as_deref())
            .unwrap_or(loc.cancel.as_str())
            .to_owned();
        let confirm_label = item
            .ask
            .and_then(|a| a.confirm_text.as_deref())
            .unwrap_or(loc.confirm.as_str())
            .to_owned();
        let cancel_h = (callbacks.make_action)(
            id,
            NotificationActionRole::Cancel,
            item.on_before_close.clone(),
            item.on_cancel_handler.clone(),
            None,
        );
        let confirm_h = (callbacks.make_action)(
            id,
            NotificationActionRole::Confirm,
            item.on_before_close.clone(),
            item.on_confirm_handler.clone(),
            None,
        );
        let cancel_btn = apply_both_parts(
            NotificationPart::CancelButton,
            Button::new(cancel_label)
                .key(format!("{prefix}-cancel-{id}"))
                .size(ComponentSize::Small)
                .on_press_handler(cancel_h)
                .build(cx),
            parts,
            item_parts,
            theme,
        );
        let confirm_btn = apply_both_parts(
            NotificationPart::ConfirmButton,
            Button::new(confirm_label)
                .key(format!("{prefix}-confirm-{id}"))
                .primary()
                .size(ComponentSize::Small)
                .on_press_handler(confirm_h)
                .build(cx),
            parts,
            item_parts,
            theme,
        );
        let mut ask_row = row().w_full().gap(8.0).child(cancel_btn).child(confirm_btn);
        ask_row = if rtl {
            ask_row.justify_start()
        } else {
            ask_row.justify_end()
        };
        body_col = body_col.child(apply_both_parts(
            NotificationPart::AskActions,
            ask_row,
            parts,
            item_parts,
            theme,
        ));
    }

    if let Some(actions_slot) = item.actions {
        let mut act_row = row().w_full().child(actions_slot.render_el(cx));
        act_row = if rtl {
            act_row.justify_start()
        } else {
            act_row.justify_end()
        };
        body_col = body_col.child(apply_both_parts(
            NotificationPart::Actions,
            act_row,
            parts,
            item_parts,
            theme,
        ));
    }

    let is_fatal = item.variant == NotificationVariant::Fatal;
    let elevated = Color {
        a: 1.0,
        ..alpha_over(theme.color_bg_elevated, theme.color_bg_container)
    };
    let resolved_fill: Option<&NotificationFill> = item.bg_fill.or_else(|| {
        if item.bg.is_some() {
            None
        } else {
            config
                .type_bgs
                .and_then(|tb| tb.for_kind(item.kind))
                .or(match item.kind {
                    NoticeKind::Success => ntf_tokens.color_success_bg.as_ref(),
                    NoticeKind::Info => ntf_tokens.color_info_bg.as_ref(),
                    NoticeKind::Warning => ntf_tokens.color_warning_bg.as_ref(),
                    NoticeKind::Error => ntf_tokens.color_error_bg.as_ref(),
                    NoticeKind::Loading => None,
                })
        }
    });

    let mut card = col()
        .key(format!("{prefix}-{id}"))
        .role("alert")
        .w(card_w)
        .radius(theme.border_radius_lg)
        .transition(Transition::none())
        .transition_motion(Anim::INSTANT, Anim::INSTANT)
        .frame_motion(stack_anim);

    if let Some(h) = clipped_height {
        card = card.h(h);
    }

    if let Some(fill) = resolved_fill {
        card = fill.apply_opaque_over(card, elevated);
    } else {
        let raw_bg = item.bg.unwrap_or_else(|| {
            if is_fatal {
                mix(
                    elevated,
                    theme.error.bg,
                    if theme.dark { 0.42 } else { 0.55 },
                )
            } else {
                elevated
            }
        });
        let mut card_bg = Color {
            a: 1.0,
            ..alpha_over(raw_bg, elevated)
        };
        if stack_depth > 0.0 && item.bg.is_none() {
            let w = (1.0 - stack_depth * 0.12).max(0.76);
            card_bg = Color {
                a: 1.0,
                ..mix(card_bg, theme.color_bg_container, w)
            };
        }
        card = card.fill(card_bg);
    }

    card = if let Some(click_h) = item.on_click_handler.clone() {
        card.cursor(Cursor::Pointer).on_press(click_h)
    } else {
        card.hit()
    };

    if is_fatal {
        let accent_bar = if rtl {
            el().pin(None, Some(0.0), Some(0.0), Some(0.0))
                .w(4.0)
                .fill(theme.error.base)
        } else {
            el().pin(Some(0.0), Some(0.0), None, Some(0.0))
                .w(4.0)
                .fill(theme.error.base)
        };
        let accent = el()
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .radius(theme.border_radius_lg)
            .clip_rounded(theme.border_radius_lg)
            .opacity(content_opacity)
            .opacity_motion(stack_op_anim)
            .child(accent_bar);
        card = card.child(accent);
    }

    // Keep fixed topology across front/expanded and collapsed-back states; clip inner content
    // only while a back card is height-constrained so outer box shadows stay unclipped.
    let mut clip_wrap = col()
        .w_full()
        .transition(Transition::none())
        .transition_motion(Anim::INSTANT, Anim::INSTANT)
        .frame_motion(stack_anim)
        .child(body_col);
    if let Some(h) = clipped_height {
        clip_wrap = clip_wrap.h(h).clip_rounded(theme.border_radius_lg);
    }
    card = card.child(clip_wrap);

    if item.closable {
        let close_handler = (callbacks.make_action)(
            id,
            NotificationActionRole::Close,
            item.on_before_close.clone(),
            item.on_close_handler.clone(),
            item.on_close_notify.clone(),
        );
        let mut close_builder = CloseIconButton::new()
            .key(format!("{prefix}-close-{id}"))
            .label("Close notification")
            .size(22.0)
            .icon_size(12.0)
            .on_press(close_handler);
        if let Some(ref ci) = item.close_icon {
            close_builder = close_builder.icon(ci.clone());
        }
        let close_btn = close_builder
            .build(cx)
            .opacity(if collapsed_back {
                0.0
            } else if !item.close_on_hover || card_hovered {
                1.0
            } else {
                0.0
            })
            .opacity_motion(stack_op_anim);
        let close_btn = if rtl {
            close_btn.pin(Some(24.0), Some(20.0), None, None)
        } else {
            close_btn.pin(None, Some(20.0), Some(24.0), None)
        }
        .frame_motion(Anim::INSTANT);
        card = card.child(apply_both_parts(
            NotificationPart::CloseButton,
            close_btn,
            parts,
            item_parts,
            theme,
        ));
    }

    let timed_hover = !item.stays_open && item.pause_on_hover && item.duration > 0.0;
    if timed_hover || item.close_on_hover {
        let hov = Rc::clone(&callbacks.hovered_ids);
        let st_h = store.clone();
        let sc_h = scope.to_owned();
        let hk = hov_key;
        let track_close = item.close_on_hover;
        card = card.on_hover_change_any(move |inside, tx| {
            if timed_hover {
                let mut set = hov.borrow_mut();
                if inside {
                    set.insert(id);
                } else {
                    set.remove(&id);
                }
                tx.wake_at(tx.clock());
            }
            if track_close {
                st_h.set(&sc_h, &hk, NotificationCardHovered(inside));
            } else {
                tx.live_only();
            }
        });
    }

    if item.show_progress && !item.stays_open && item.duration > 0.0 {
        let initial_frac = if let Some(rem) = item.paused_remaining {
            (rem / item.duration).clamp(0.0, 1.0) as f32
        } else {
            match item.expires_at {
                Some(due) => ((due - config.last_now) / item.duration).clamp(0.0, 1.0) as f32,
                None => 1.0,
            }
        };
        let prog_live = config.progress_lives.get_or_init(id, initial_frac);
        let mut bar = el()
            .w_full()
            .h(2.5)
            .radius(1.25)
            .origin(0.0, 0.5)
            .live_w_frac(&prog_live);
        if let Some(fill) = item
            .progress_bg
            .or(config.progress_bg)
            .or(ntf_tokens.progress_bg.as_ref())
        {
            bar = fill.apply(bar);
        } else {
            bar = bar.linear_gradient(
                std::f32::consts::FRAC_PI_2,
                [
                    (0.0, theme.primary.border_hover),
                    (1.0, theme.primary.base),
                ],
            );
        }
        let bar_el = apply_both_parts(
            NotificationPart::ProgressBar,
            bar,
            parts,
            item_parts,
            theme,
        );
        let track = apply_both_parts(
            NotificationPart::ProgressTrack,
            el().key(format!("{prefix}-prog-{id}"))
                .pin(
                    Some(theme.border_radius_lg),
                    None,
                    Some(theme.border_radius_lg),
                    Some(0.0),
                )
                .h(2.5)
                .radius(1.25)
                .fill(theme.color_fill_tertiary)
                .clip_rounded(1.25)
                .opacity(content_opacity)
                .opacity_motion(stack_op_anim)
                .child(bar_el),
            parts,
            item_parts,
            theme,
        );
        card = card.child(track);
    }

    if surface.right_click_clear(callbacks.clear_on_right_click_global)
        && let Some(ref clear_h) = callbacks.on_clear_group
    {
        let clear_clone = clear_h.clone();
        card = card.chain_on_secondary_press_local_handler(PointerHandler::from_erased(
            move |s, _ev: PointerEvent, tx: &mut Tx| {
                clear_clone.call(s, tx);
            },
        ));
    }

    if is_fatal {
        card = card.border(1.0, theme.error.border_hover);
    } else if theme.dark {
        card = card.border(1.0, theme.color_border_secondary);
    }
    card = theme.apply_shadow(card, &theme.box_shadow);
    card = apply_both_parts(NotificationPart::Card, card, parts, item_parts, theme);
    if let Some(ip) = item_parts {
        card = ip.apply_root(card, theme);
    }
    card
}
