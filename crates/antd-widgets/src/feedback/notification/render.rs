//! Shared notification card & stack renderer across Window, Canvas Container,
//! Desktop OS Overlay, and Desktop Preview surfaces.

use std::collections::HashSet;
use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::icons::AntIcon;
use antd_primitives::primitives::{CloseIconButton, IconSource, PartModifiers, Slot};
use antd_tokens::locale::is_zh_cn_tag;
use antd_tokens::theme::AntTheme;
use antd_tokens::types::{ComponentSize, alpha_over, mix};
use rune::{
    Anim, Color, Curve, Easing, El, PointerEvent, PointerHandler, Transition, Tx, TxHandler, col,
    el, row, text,
};

use crate::feedback::message::{NoticeKind, build_notice_icon, notice_color};
use crate::general::Button;
use crate::theme::AntThemeExt;

use super::types::{
    NotificationAskSpec, NotificationBeforeCloseFn, NotificationEntry, NotificationPart,
    NotificationPlacement, NotificationStackConfig, NotificationTransition, NotificationVariant,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct NotificationStackExpanded(pub(crate) bool);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct NotificationCardHovered(pub(crate) bool);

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

    fn card_width(&self, theme: &AntTheme) -> f32 {
        match self {
            Self::Window => 384.0_f32.min((theme.viewport_width - 32.0).max(240.0)),
            Self::Canvas {
                padding,
                max_card_width,
                available_width,
                ..
            } => {
                let avail = available_width.unwrap_or_else(|| (theme.viewport_width - 32.0).max(240.0));
                max_card_width.min((avail - *padding * 2.0).max(200.0))
            }
            Self::DesktopOverlay { card_width, .. } => *card_width,
            Self::DesktopPreview {
                card_width,
                available_width,
                ..
            } => {
                let avail = available_width.unwrap_or_else(|| (theme.viewport_width - 32.0).max(220.0));
                card_width.min((avail - 24.0).max(200.0))
            }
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
    pub actions: Option<&'a Slot>,
    pub ask: Option<&'a NotificationAskSpec>,
    pub bg: Option<Color>,
    pub on_before_close: Option<NotificationBeforeCloseFn>,
    pub on_confirm_handler: Option<TxHandler>,
    pub on_cancel_handler: Option<TxHandler>,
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
            actions: entry.actions.as_ref(),
            ask: entry.ask.as_ref(),
            bg: entry.bg,
            on_before_close: entry.on_before_close.clone(),
            on_confirm_handler: entry.on_confirm_handler.clone(),
            on_cancel_handler: entry.on_cancel_handler.clone(),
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
    dyn Fn(u64, NotificationActionRole, Option<NotificationBeforeCloseFn>, Option<TxHandler>)
        -> TxHandler,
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

#[allow(clippy::too_many_arguments)]
pub(crate) fn build_placement_stacks(
    cx: &UiCtx,
    items: &[RenderCardData<'_>],
    last_now: f64,
    stack_cfg: NotificationStackConfig,
    surface: &RenderSurface,
    callbacks: &RenderCallbacks,
    parts: &PartModifiers<NotificationPart>,
) -> Vec<(NotificationPlacement, El)> {
    let mut out = Vec::new();
    let theme = cx.theme();
    let store = cx.store();
    let scope = cx.scope();
    let card_w = surface.card_width(theme);
    let prefix = surface.key_prefix();

    for placement in NotificationPlacement::ALL {
        let group: Vec<&RenderCardData<'_>> =
            items.iter().filter(|n| n.placement == placement).collect();
        if group.is_empty() {
            continue;
        }
        let stack_key = surface.stack_key(placement);
        let exp_key = format!("{stack_key}-expanded");
        let is_stacked = stack_cfg.enabled && group.len() > stack_cfg.threshold;
        let expanded = !is_stacked
            || store
                .get::<NotificationStackExpanded>(scope, &exp_key)
                .is_some_and(|st| st.0);

        let mut stack = col()
            .key(stack_key)
            .gap(if is_stacked && !expanded { 6.0 } else { 16.0 })
            .transition(Transition::none())
            .transition_motion(Anim::INSTANT, Anim::INSTANT);

        let has_timed_pausable = group
            .iter()
            .any(|item| !item.stays_open && item.duration > 0.0 && item.pause_on_hover);
        if is_stacked || has_timed_pausable {
            let st_h = store.clone();
            let sc_h = scope.to_owned();
            let ek = exp_key;
            let on_sh = Rc::clone(&callbacks.on_stack_hover);
            stack = stack.on_hover_change_any(move |inside, tx| {
                if is_stacked {
                    st_h.set(&sc_h, &ek, NotificationStackExpanded(inside));
                }
                on_sh(placement, inside, tx);
            });
        }

        stack = match surface {
            RenderSurface::Window => {
                let top_inset = (cx.titlebar_top_inset() + 12.0).max(24.0);
                position_pinned_stack(stack, placement, card_w, 24.0, top_inset)
            }
            RenderSurface::Canvas { padding, .. } => {
                position_pinned_stack(stack, placement, card_w, *padding, *padding)
            }
            RenderSurface::DesktopPreview { .. } => {
                position_pinned_stack(stack, placement, card_w, 12.0, 12.0)
            }
            RenderSurface::DesktopOverlay { .. } => match placement {
                NotificationPlacement::Top | NotificationPlacement::Bottom => stack.items_center(),
                _ => stack.w(card_w),
            },
        };

        let hidden_count = if is_stacked && !expanded {
            group.len().saturating_sub(stack_cfg.threshold)
        } else {
            0
        };
        let visible_group = if hidden_count > 0 {
            &group[hidden_count..]
        } else {
            &group[..]
        };

        if surface.show_clear_bar() && group.len() >= 2
            && let Some(ref clear_h) = callbacks.on_clear_group
        {
            stack = stack.child(build_clear_bar(
                cx,
                &format!("{prefix}-clear-{}", placement.index()),
                group.len(),
                clear_h.clone(),
                surface.is_desktop_overlay(),
                parts,
            ));
        }

        for (idx, item) in visible_group.iter().enumerate() {
            let stack_depth = if is_stacked && !expanded && idx + 1 < visible_group.len() {
                (visible_group.len() - 1 - idx) as f32
            } else {
                0.0
            };
            let mut card = build_card(
                cx,
                item,
                card_w,
                last_now,
                is_stacked && !expanded && idx == 0,
                hidden_count,
                stack_depth,
                surface,
                callbacks,
                parts,
            );
            if stack_depth > 0.0 {
                card = card.scale((1.0 - stack_depth * 0.03).max(0.88));
            }
            stack = stack.child(card);
        }

        let stack = parts.apply_part(NotificationPart::Stack, stack, theme);
        out.push((placement, stack));
    }
    out
}

fn position_pinned_stack(
    stack: El,
    placement: NotificationPlacement,
    card_w: f32,
    inset: f32,
    top_inset: f32,
) -> El {
    match placement {
        NotificationPlacement::TopRight => {
            stack.w(card_w).pin(None, Some(top_inset), Some(inset), None)
        }
        NotificationPlacement::TopLeft => {
            stack.w(card_w).pin(Some(inset), Some(top_inset), None, None)
        }
        NotificationPlacement::Top => stack
            .items_center()
            .pin(Some(inset), Some(top_inset), Some(inset), None),
        NotificationPlacement::BottomRight => {
            stack.w(card_w).pin(None, None, Some(inset), Some(inset))
        }
        NotificationPlacement::BottomLeft => {
            stack.w(card_w).pin(Some(inset), None, None, Some(inset))
        }
        NotificationPlacement::Bottom => stack
            .items_center()
            .pin(Some(inset), None, Some(inset), Some(inset)),
    }
}

fn build_clear_bar(
    cx: &UiCtx,
    key: &str,
    count: usize,
    clear_h: TxHandler,
    hit_region: bool,
    parts: &PartModifiers<NotificationPart>,
) -> El {
    let theme = cx.theme();
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let label = if is_zh {
        format!("清空全部 ({count})")
    } else {
        format!("Clear All ({count})")
    };
    let mut bar_btn = Button::new(label)
        .key(key.to_owned())
        .size(ComponentSize::Small)
        .on_press_handler(clear_h)
        .build(cx);
    if hit_region {
        bar_btn = bar_btn.hit();
    }
    let bar = row()
        .w_full()
        .justify_end()
        .child(bar_btn);
    parts.apply_part(NotificationPart::ClearBar, bar, theme)
}

#[allow(clippy::too_many_arguments)]
fn build_card(
    cx: &UiCtx,
    item: &RenderCardData<'_>,
    card_w: f32,
    last_now: f64,
    show_stack_badge: bool,
    hidden_count: usize,
    stack_depth: f32,
    surface: &RenderSurface,
    callbacks: &RenderCallbacks,
    parts: &PartModifiers<NotificationPart>,
) -> El {
    let theme = cx.theme();
    let store = cx.store();
    let scope = cx.scope();
    let id = item.id;
    let prefix = surface.key_prefix();
    let sel_tint = theme.primary.base.alpha(0.22);
    let motion = item
        .transition
        .to_rune_transition(item.placement, theme.motion);

    let hov_key = format!("{prefix}-hov-{id}");
    let card_hovered = if item.close_on_hover {
        store
            .get::<NotificationCardHovered>(scope, &hov_key)
            .is_some_and(|v| v.0)
    } else {
        true
    };

    let mut header_row = row().w_full().gap(12.0).items_start();
    if item.show_icon {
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
        header_row = header_row.child(parts.apply_part(NotificationPart::Icon, ic, theme));
    }

    let title_el = parts.apply_part(
        NotificationPart::Title,
        text(item.title.to_owned())
            .font(theme.font_lg())
            .color(theme.color_text)
            .selectable(true)
            .selection_color(sel_tint)
            .wrap(),
        theme,
    );
    let mut text_col = col()
        .grow(1.0)
        .min_w(0.0)
        .selection_group(true)
        .gap(8.0)
        .child(title_el);
    if !item.description.is_empty() {
        let desc_el = parts.apply_part(
            NotificationPart::Description,
            text(item.description.to_owned())
                .font(theme.font_base())
                .color(theme.color_text)
                .selectable(true)
                .selection_color(sel_tint)
                .wrap(),
            theme,
        );
        text_col = text_col.child(desc_el);
    }
    if item.show_date_time
        && let Some(ts) = item.timestamp_text
        && !ts.is_empty()
    {
        let ts_el = parts.apply_part(
            NotificationPart::Timestamp,
            text(ts.to_owned())
                .font(theme.font_tabular(theme.font_size_sm))
                .color(theme.color_text_tertiary)
                .selectable(true)
                .selection_color(sel_tint),
            theme,
        );
        text_col = text_col.child(ts_el);
    }
    if show_stack_badge && hidden_count > 0 {
        text_col = text_col.child(
            text(format!("+{hidden_count} more notifications"))
                .font(theme.font_sm())
                .color(theme.color_text_tertiary),
        );
    }
    header_row = header_row.child(text_col);

    if item.closable {
        let close_handler = (callbacks.make_action)(
            id,
            NotificationActionRole::Close,
            item.on_before_close.clone(),
            None,
        );
        let close_btn = CloseIconButton::new()
            .key(format!("{prefix}-close-{id}"))
            .label("Close notification")
            .size(22.0)
            .icon_size(12.0)
            .on_press(close_handler)
            .build(cx)
            .opacity(if !item.close_on_hover || card_hovered {
                1.0
            } else {
                0.0
            });
        header_row = header_row.child(parts.apply_part(
            NotificationPart::CloseButton,
            close_btn,
            theme,
        ));
    }

    let is_fatal = item.variant == NotificationVariant::Fatal;
    let elevated = Color {
        a: 1.0,
        ..alpha_over(theme.color_bg_elevated, theme.color_bg_container)
    };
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
    if stack_depth > 0.0 {
        let w = (1.0 - stack_depth * 0.12).max(0.76);
        card_bg = Color {
            a: 1.0,
            ..mix(card_bg, theme.color_bg_container, w)
        };
    }

    let (enter_anim, exit_anim) = if theme.motion {
        (
            Curve::tween(0.20, Easing::EASE_OUT).into(),
            Curve::tween(0.16, Easing::EASE_IN).into(),
        )
    } else {
        (Anim::INSTANT, Anim::INSTANT)
    };
    let card = col()
        .key(format!("{prefix}-{id}"))
        .role("alert")
        .w(card_w)
        .px(24.0)
        .py(20.0)
        .gap(12.0)
        .radius(theme.border_radius_lg)
        .fill(card_bg)
        .hit()
        .transition(motion)
        .transition_motion(enter_anim, exit_anim);
    let mut card = card;

    if is_fatal {
        let accent = el()
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .radius(theme.border_radius_lg)
            .clip_soft(0.0)
            .child(
                el().pin(Some(0.0), Some(0.0), None, Some(0.0))
                    .w(4.0)
                    .fill(theme.error.base),
            );
        card = card.child(accent);
    }

    card = card.child(header_row);

    let timed_hover = !item.stays_open && item.pause_on_hover && item.duration > 0.0;
    if timed_hover || item.close_on_hover {
        let hov = Rc::clone(&callbacks.hovered_ids);
        let st_h = store.clone();
        let sc_h = scope.to_owned();
        let hk = hov_key;
        let track_close = item.close_on_hover;
        card = card.on_hover_change_any(move |inside, _tx| {
            if timed_hover {
                let mut set = hov.borrow_mut();
                if inside {
                    set.insert(id);
                } else {
                    set.remove(&id);
                }
            }
            if track_close {
                st_h.set(&sc_h, &hk, NotificationCardHovered(inside));
            }
        });
    }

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
        );
        let confirm_h = (callbacks.make_action)(
            id,
            NotificationActionRole::Confirm,
            item.on_before_close.clone(),
            item.on_confirm_handler.clone(),
        );
        let cancel_btn = parts.apply_part(
            NotificationPart::CancelButton,
            Button::new(cancel_label)
                .key(format!("{prefix}-cancel-{id}"))
                .size(ComponentSize::Small)
                .on_press_handler(cancel_h)
                .build(cx),
            theme,
        );
        let confirm_btn = parts.apply_part(
            NotificationPart::ConfirmButton,
            Button::new(confirm_label)
                .key(format!("{prefix}-confirm-{id}"))
                .primary()
                .size(ComponentSize::Small)
                .on_press_handler(confirm_h)
                .build(cx),
            theme,
        );
        let ask_row = parts.apply_part(
            NotificationPart::AskActions,
            row()
                .w_full()
                .justify_end()
                .gap(8.0)
                .child(cancel_btn)
                .child(confirm_btn),
            theme,
        );
        card = card.child(ask_row);
    }

    if let Some(actions_slot) = item.actions {
        let act_row = row().w_full().justify_end().child(actions_slot.render_el(cx));
        card = card.child(parts.apply_part(NotificationPart::Actions, act_row, theme));
    }

    if item.show_progress && !item.stays_open && item.duration > 0.0 {
        let frac = if let Some(rem) = item.paused_remaining {
            (rem / item.duration).clamp(0.0, 1.0) as f32
        } else {
            match item.expires_at {
                Some(due) => ((due - last_now) / item.duration).clamp(0.0, 1.0) as f32,
                None => 1.0,
            }
        };
        let bar_el = parts.apply_part(
            NotificationPart::ProgressBar,
            el().w_frac(frac).h(2.0).radius(1.0).linear_gradient(
                std::f32::consts::FRAC_PI_2,
                [
                    (0.0, theme.primary.border_hover),
                    (1.0, theme.primary.base),
                ],
            ),
            theme,
        );
        let track = parts.apply_part(
            NotificationPart::ProgressTrack,
            el().key(format!("{prefix}-prog-{id}"))
                .pin(
                    Some(theme.border_radius_lg),
                    None,
                    Some(theme.border_radius_lg),
                    Some(0.0),
                )
                .h(2.0)
                .radius(1.0)
                .fill(theme.color_fill_tertiary)
                .clip_soft(0.0)
                .child(bar_el),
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
    parts.apply_part(NotificationPart::Card, card, theme)
}
