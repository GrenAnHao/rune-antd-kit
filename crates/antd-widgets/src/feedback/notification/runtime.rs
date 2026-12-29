//! Runtime timer loop (`tick`), target management, desktop presets, Window rendering,
//! Canvas container helpers, and Desktop preview stage for [`NotificationState`].

use std::rc::Rc;
use std::sync::Arc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::locale::is_zh_cn_tag;
use rune::{El, Tx, TxHandler, col, el, text};

use super::container::NotificationContainer;
use super::desktop::DesktopNotificationHost;
use super::render::{
    NotificationActionRole, RenderCallbacks, RenderCardData, RenderConfig, RenderSurface,
    build_placement_stacks, is_stack_expanded, measured_card_height,
};
use super::types::{
    DesktopNotificationEvent, DesktopNotificationEventKind, NotificationBeforeCloseFn,
    NotificationEntry, NotificationPart, NotificationPlacement, NotificationShowMode,
    NotificationSpec, NotificationTarget, NotificationVariant,
};
use super::{NotificationState, same_target_bucket};
use crate::feedback::message::NoticeKind;

impl NotificationState {
    /// Opens a timed `4.5s` `Success` notification at `default_placement`.
    pub fn success(
        &mut self,
        title: impl Into<String>,
        description: impl Into<String>,
        tx: &mut Tx,
    ) -> u64 {
        let pl = self.default_placement;
        self.open_entry(
            NotificationSpec::new(NoticeKind::Success, title, description).placement(pl),
            tx,
        )
    }

    /// Opens a timed `4.5s` `Info` notification at `default_placement`.
    pub fn info(
        &mut self,
        title: impl Into<String>,
        description: impl Into<String>,
        tx: &mut Tx,
    ) -> u64 {
        let pl = self.default_placement;
        self.open_entry(
            NotificationSpec::new(NoticeKind::Info, title, description).placement(pl),
            tx,
        )
    }

    /// Opens a timed `4.5s` `Warning` notification at `default_placement`.
    pub fn warning(
        &mut self,
        title: impl Into<String>,
        description: impl Into<String>,
        tx: &mut Tx,
    ) -> u64 {
        let pl = self.default_placement;
        self.open_entry(
            NotificationSpec::new(NoticeKind::Warning, title, description).placement(pl),
            tx,
        )
    }

    /// Opens a timed `4.5s` `Error` notification at `default_placement`.
    pub fn error(
        &mut self,
        title: impl Into<String>,
        description: impl Into<String>,
        tx: &mut Tx,
    ) -> u64 {
        let pl = self.default_placement;
        self.open_entry(
            NotificationSpec::new(NoticeKind::Error, title, description).placement(pl),
            tx,
        )
    }

    /// Dismisses notifications matching `key` (official Ant Design `notification.destroy(key)` alias).
    pub fn destroy(&mut self, key: &str) {
        self.dismiss_by_key(key);
    }

    pub fn desktop_info(
        &mut self,
        title: impl Into<String>,
        description: impl Into<String>,
        tx: &mut Tx,
    ) -> u64 {
        let pl = self.default_placement;
        self.open_entry(NotificationSpec::info(title, description).placement(pl), tx)
    }

    pub fn desktop_success(
        &mut self,
        title: impl Into<String>,
        description: impl Into<String>,
        tx: &mut Tx,
    ) -> u64 {
        let pl = self.default_placement;
        self.open_entry(NotificationSpec::success(title, description).placement(pl), tx)
    }

    pub fn desktop_warning(
        &mut self,
        title: impl Into<String>,
        description: impl Into<String>,
        tx: &mut Tx,
    ) -> u64 {
        let pl = self.default_placement;
        self.open_entry(NotificationSpec::warning(title, description).placement(pl), tx)
    }

    pub fn desktop_error(
        &mut self,
        title: impl Into<String>,
        description: impl Into<String>,
        tx: &mut Tx,
    ) -> u64 {
        let pl = self.default_placement;
        self.open_entry(NotificationSpec::error(title, description).placement(pl), tx)
    }

    pub fn desktop_fatal(
        &mut self,
        title: impl Into<String>,
        description: impl Into<String>,
        tx: &mut Tx,
    ) -> u64 {
        let pl = self.default_placement;
        self.open_entry(NotificationSpec::fatal(title, description).placement(pl), tx)
    }

    pub fn desktop_ask(
        &mut self,
        title: impl Into<String>,
        description: impl Into<String>,
        tx: &mut Tx,
    ) -> u64 {
        let pl = self.default_placement;
        self.open_entry(NotificationSpec::ask(title, description).placement(pl), tx)
    }

    pub fn open_with_duration(
        &mut self,
        kind: NoticeKind,
        title: impl Into<String>,
        description: impl Into<String>,
        duration_secs: f64,
        expires_at: Option<f64>,
    ) {
        self.next_id += 1;
        let target = NotificationTarget::Window;
        let entry = NotificationEntry {
            id: self.next_id,
            key: None,
            kind,
            placement: self.default_placement,
            title: title.into(),
            description: description.into(),
            duration: duration_secs.max(0.0),
            expires_at,
            paused_remaining: None,
            show_progress: false,
            pause_on_hover: true,
            show_icon: true,
            closable: true,
            custom_icon: None,
            close_icon: None,
            width: None,
            actions: None,
            bg: None,
            bg_fill: None,
            progress_bg: None,
            target: target.clone(),
            variant: NotificationVariant::Standard,
            transition: self.default_transition,
            show_date_time: false,
            created_at_ms: None,
            timestamp_text: None,
            close_on_hover: false,
            stays_open: false,
            ask: None,
            on_before_close: None,
            on_click_handler: None,
            on_close_handler: None,
            on_close_notify: None,
            on_confirm_handler: None,
            on_cancel_handler: None,
            parts: None,
        };
        match self.show_mode {
            NotificationShowMode::Append => self.items.push(entry),
            NotificationShowMode::Prepend => self.items.insert(0, entry),
        }
        self.trim_to_max_for(&target);
    }

    /// Returns whether notification `id` is currently paused by pointer hover.
    pub fn is_hovered(&self, id: u64) -> bool {
        self.hovered_ids.0.borrow().contains(&id)
    }

    pub fn dismiss(&mut self, id: u64) {
        self.hovered_ids.0.borrow_mut().remove(&id);
        self.progress_lives.remove(id);
        let was_desktop = self
            .items
            .iter()
            .any(|n| n.id == id && n.target == NotificationTarget::Desktop);
        self.items.retain(|n| n.id != id);
        if was_desktop
            && let Some(ref host) = self.desktop_host
        {
            host.dismiss(id);
        }
    }

    pub fn dismiss_by_key(&mut self, key: &str) {
        let had_desktop = self
            .items
            .iter()
            .any(|n| n.key.as_deref() == Some(key) && n.target == NotificationTarget::Desktop);
        self.items.retain(|n| n.key.as_deref() != Some(key));
        self.hovered_ids
            .0
            .borrow_mut()
            .retain(|id| self.items.iter().any(|n| n.id == *id));
        self.progress_lives
            .retain_by(|id| self.items.iter().any(|n| n.id == id));
        if had_desktop
            && let Some(ref host) = self.desktop_host
        {
            host.dismiss_by_key(key);
        }
    }

    pub fn clear_target(&mut self, target: &NotificationTarget) {
        self.items
            .retain(|n| !same_target_bucket(&n.target, target));
        self.hovered_ids
            .0
            .borrow_mut()
            .retain(|id| self.items.iter().any(|n| n.id == *id));
        self.progress_lives
            .retain_by(|id| self.items.iter().any(|n| n.id == id));
        if *target == NotificationTarget::Desktop
            && let Some(ref host) = self.desktop_host
        {
            host.clear_all();
        }
    }

    pub fn clear_window(&mut self, window_key: Option<&str>) {
        self.items
            .retain(|n| !n.target.matches_window(window_key));
        self.hovered_ids
            .0
            .borrow_mut()
            .retain(|id| self.items.iter().any(|n| n.id == *id));
        self.progress_lives
            .retain_by(|id| self.items.iter().any(|n| n.id == id));
    }

    pub fn clear_canvas(&mut self, token: &str) {
        self.clear_target(&NotificationTarget::Canvas(token.to_owned()));
    }

    pub fn clear_desktop(&mut self) {
        self.clear_target(&NotificationTarget::Desktop);
    }

    pub fn destroy_all(&mut self) {
        self.hovered_ids.0.borrow_mut().clear();
        self.stack_hovered.0.borrow_mut().clear();
        self.progress_lives.clear();
        self.items.clear();
        if let Some(ref host) = self.desktop_host {
            host.clear_all();
        }
    }

    pub fn count_for_target(&self, target: &NotificationTarget) -> usize {
        self.items
            .iter()
            .filter(|n| same_target_bucket(&n.target, target))
            .count()
    }

    pub fn items_for_target<'a>(
        &'a self,
        target: &'a NotificationTarget,
    ) -> impl Iterator<Item = &'a NotificationEntry> {
        self.items
            .iter()
            .filter(move |n| same_target_bucket(&n.target, target))
    }

    /// Advances notification expiry timers from `AppSpec::poll`, draining desktop overlay events,
    /// pausing hovered entries, and settling to 0-FPS idle when paused/empty.
    pub fn tick(&mut self, now: f64, tx: &mut Tx) -> bool {
        let mut drained_any = false;
        if let Some(ref host) = self.desktop_host {
            let events = host.drain_events();
            if !events.is_empty() {
                drained_any = true;
                self.apply_desktop_events(&events);
                self.pending_desktop_events.extend(events);
            }
        }
        if self.items.is_empty() {
            self.hovered_ids.0.borrow_mut().clear();
            self.stack_hovered.0.borrow_mut().clear();
            self.progress_lives.clear();
            return drained_any;
        }
        self.last_now = now;
        let live_desktop = self
            .desktop_host
            .as_ref()
            .is_some_and(DesktopNotificationHost::is_live);
        let hovered_snapshot = self.hovered_ids.0.borrow().clone();
        let stack_hov_snapshot = self.stack_hovered.0.borrow().clone();
        let mut next_deadline: Option<f64> = None;
        let mut has_progress = false;

        for item in &mut self.items {
            if item.target == NotificationTarget::Desktop && live_desktop {
                continue;
            }
            if item.stays_open || item.duration <= 0.0 {
                continue;
            }
            if item.pause_on_hover
                && (hovered_snapshot.contains(&item.id)
                    || stack_hov_snapshot.contains(&item.placement))
            {
                if item.paused_remaining.is_none() {
                    let rem = item
                        .expires_at
                        .map_or(item.duration, |due| (due - now).max(0.0));
                    item.paused_remaining = Some(rem);
                }
                item.expires_at = None;
                if item.show_progress
                    && let Some(rem) = item.paused_remaining
                {
                    let frac = (rem / item.duration).clamp(0.0, 1.0) as f32;
                    self.progress_lives.snap(item.id, frac);
                }
                continue;
            }
            if let Some(rem) = item.paused_remaining.take() {
                item.expires_at = Some(now + rem);
            }
            let due = *item.expires_at.get_or_insert(now + item.duration);
            if due > now {
                next_deadline = Some(next_deadline.map_or(due, |d| d.min(due)));
                if item.show_progress {
                    has_progress = true;
                    let frac = ((due - now) / item.duration).clamp(0.0, 1.0) as f32;
                    self.progress_lives.snap(item.id, frac);
                }
            }
        }

        let before = self.items.len();
        let mut expired_desktop = Vec::new();
        let mut notify_cbs: Vec<Arc<dyn Fn() + Send + Sync>> = Vec::new();
        self.items.retain(|n| {
            if n.target == NotificationTarget::Desktop && live_desktop {
                return true;
            }
            let keep = n.stays_open
                || n.duration <= 0.0
                || n.paused_remaining.is_some()
                || n.expires_at.is_none_or(|due| due > now);
            if !keep {
                if let Some(ref cb) = n.on_close_notify {
                    notify_cbs.push(Arc::clone(cb));
                }
                if n.target == NotificationTarget::Desktop {
                    expired_desktop.push(DesktopNotificationEvent {
                        id: n.id,
                        key: n.key.clone(),
                        placement: n.placement,
                        kind: DesktopNotificationEventKind::Expired,
                    });
                }
            }
            keep
        });
        let removed_any = !expired_desktop.is_empty();
        if let Some(ref host) = self.desktop_host {
            for ev in &expired_desktop {
                host.dismiss(ev.id);
            }
        }
        self.pending_desktop_events.extend(expired_desktop);

        let local_removed = self.items.len() != before;
        self.hovered_ids
            .0
            .borrow_mut()
            .retain(|id| self.items.iter().any(|n| n.id == *id));
        self.progress_lives
            .retain_by(|id| self.items.iter().any(|n| n.id == id));

        if local_removed || removed_any {
            tx.animated();
        }
        for cb in notify_cbs {
            cb();
        }

        if let Some(due) = next_deadline {
            let wake = if has_progress {
                (now + 1.0 / 60.0).min(due)
            } else {
                due
            };
            tx.wake_at(wake);
        }
        drained_any || removed_any || local_removed
    }

    /// Renders notifications targeting the current window (`cx.window_key()`).
    pub fn render<S: 'static>(&self, cx: &UiCtx, on_dismiss: fn(&mut S, u64)) {
        self.render_with_parts(cx, on_dismiss, &PartModifiers::new());
    }

    /// Convenience wrapper rendering notifications targeting explicit `window_key`.
    pub fn render_for_window<S: 'static>(
        &self,
        cx: &UiCtx,
        window_key: &str,
        on_dismiss: fn(&mut S, u64),
    ) {
        let scoped = cx.with_window_key(window_key);
        self.render(&scoped, on_dismiss);
    }

    /// Renders notifications matching `cx.window_key()` with optional [`PartModifiers<NotificationPart>`].
    pub fn render_with_parts<S: 'static>(
        &self,
        cx: &UiCtx,
        on_dismiss: fn(&mut S, u64),
        parts: &PartModifiers<NotificationPart>,
    ) {
        self.sync_desktop_appearance(cx.theme(), cx.locale());
        if let Some(ref host) = self.desktop_host {
            host.sync_settings(self.show_mode, self.stack, self.max_count);
        }
        let win_key = cx.window_key();
        let matching: Vec<RenderCardData<'_>> = self
            .items
            .iter()
            .filter(|n| n.target.matches_window(win_key))
            .map(RenderCardData::from_entry)
            .collect();
        if matching.is_empty() {
            return;
        }

        let matching_ids: Vec<u64> = matching.iter().map(|d| d.id).collect();
        let on_clear_group = Some(TxHandler::from_erased(move |mut s, _tx| {
            for id in &matching_ids {
                on_dismiss(s.reborrow().downcast::<S>(), *id);
            }
        }));
        let make_action = Rc::new(
            move |id: u64,
                  role: NotificationActionRole,
                  before_close: Option<NotificationBeforeCloseFn>,
                  extra: Option<TxHandler>,
                  notify: Option<Arc<dyn Fn() + Send + Sync>>| {
                TxHandler::from_erased(move |mut s, tx| {
                    if before_close.as_ref().is_none_or(|f| f(role.is_confirm())) {
                        on_dismiss(s.reborrow().downcast::<S>(), id);
                        if matches!(role, NotificationActionRole::Close)
                            && let Some(ref cb) = notify
                        {
                            cb();
                        }
                        if let Some(ref ex) = extra {
                            ex.call(s.reborrow(), tx);
                        }
                    }
                })
            },
        );
        let stack_hov = Rc::clone(&self.stack_hovered.0);
        let on_stack_hover = Rc::new(move |pl: NotificationPlacement, inside: bool, tx: &mut Tx| {
            let mut set = stack_hov.borrow_mut();
            if inside {
                set.insert(pl);
            } else {
                set.remove(&pl);
            }
            tx.wake_at(tx.clock());
        });
        let callbacks = RenderCallbacks {
            make_action,
            on_clear_group,
            hovered_ids: Rc::clone(&self.hovered_ids.0),
            on_stack_hover,
            clear_on_right_click_global: self.clear_on_right_click,
        };
        let render_cfg = RenderConfig {
            last_now: self.last_now,
            width: self.width,
            top: self.top,
            bottom: self.bottom,
            rtl: self.rtl,
            progress_bg: self.progress_bg.as_ref(),
            type_bgs: Some(&self.type_bgs),
            stack: self.stack,
            progress_lives: &self.progress_lives,
            max_visible_expanded: None,
            total_count_override: None,
        };
        let stacks = build_placement_stacks(
            cx,
            &matching,
            &render_cfg,
            &RenderSurface::Window,
            &callbacks,
            parts,
        );
        for (_pl, stack) in stacks {
            cx.push_notification(stack);
        }
    }

    /// Wraps `child` in a clipped [`NotificationContainer`] displaying [`NotificationTarget::Canvas`]
    /// entries matching `token`.
    pub fn wrap_canvas<'a, S: 'static>(
        &'a self,
        token: impl Into<String>,
        child: El,
        on_dismiss: fn(&mut S, u64),
    ) -> NotificationContainer<'a, S> {
        NotificationContainer::new(token, self, child).on_dismiss(on_dismiss)
    }

    /// Renders a compact, clipped simulated desktop stage displaying active [`NotificationTarget::Desktop`]
    /// cards for inline previewing or single-window snapshots.
    pub fn render_desktop_preview<S: 'static>(
        &self,
        cx: &UiCtx,
        height: f32,
        on_dismiss: fn(&mut S, u64),
        on_clear_desktop: Option<fn(&mut S)>,
    ) -> El {
        let theme = cx.theme();
        let store = cx.store();
        let scope = cx.scope();
        let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
        #[derive(Clone, Copy)]
        struct DesktopPreviewMeasuredWidth(f32);
        let measured_w = store
            .get::<DesktopPreviewMeasuredWidth>(scope, "antd-desktop-preview-w")
            .map(|w| w.0);

        let desktop_items: Vec<RenderCardData<'_>> = self
            .items
            .iter()
            .filter(|n| n.target == NotificationTarget::Desktop)
            .map(RenderCardData::from_entry)
            .collect();

        let status_label = if is_zh {
            format!(
                "Desktop Overlay 活动通知: {} 条（实际触发时将在桌面 WorkArea 独立浮窗显示）",
                desktop_items.len()
            )
        } else {
            format!(
                "Desktop Overlay active: {} (live triggers float directly over OS desktop work_area)",
                desktop_items.len()
            )
        };
        let tip_label = if desktop_items.is_empty() {
            if is_zh {
                "点击上方“桌面级”触发按钮，将同时在 OS 桌面角落与此处预览区展示浮动通知卡片。"
            } else {
                "Trigger any Desktop button above to pop a transparent topmost OS overlay + preview here."
            }
        } else if is_zh {
            "提示：右键点击卡片或点击 Clear All 可清空桌面通知；Ask 卡片支持 Confirm / Cancel。"
        } else {
            "Tip: Right-click any card or click Clear All to dismiss; Ask supports Confirm / Cancel."
        };

        let header_bar = col()
            .w_full()
            .px(14.0)
            .py(10.0)
            .gap(4.0)
            .border_sides([0.0, 0.0, 1.0, 0.0], theme.color_border_secondary)
            .fill(theme.color_bg_container)
            .child(
                text(status_label)
                    .font(theme.font_strong())
                    .color(theme.color_text_secondary)
                    .wrap(),
            )
            .child(
                text(tip_label)
                    .font(theme.font_sm())
                    .color(theme.color_text_tertiary)
                    .wrap(),
            );

        let mut max_stack_h = 0.0_f32;
        for placement in NotificationPlacement::ALL {
            let group: Vec<&RenderCardData<'_>> = desktop_items
                .iter()
                .filter(|d| d.placement == placement)
                .collect();
            if group.is_empty() {
                continue;
            }
            let est_h = |d: &RenderCardData<'_>| {
                measured_card_height(store, scope, "antd-notif-preview", d.id).unwrap_or(
                    if d.variant == NotificationVariant::Ask || d.show_date_time {
                        138.0
                    } else {
                        112.0
                    },
                )
            };
            let count = group.len();
            let is_stacked = self.stack.enabled && count > self.stack.threshold;
            let stack_key = format!("{}-desktop-preview", placement.stack_key());
            let expanded = !is_stacked || is_stack_expanded(store, scope, &stack_key);
            let clear_bar_h = if count >= 2 { 36.0 } else { 0.0 };
            let stack_h = if is_stacked && !expanded {
                let front_h = group.iter().max_by_key(|d| d.id).map_or(112.0, |d| est_h(d));
                front_h + (count.min(3).saturating_sub(1) as f32) * 8.0 + clear_bar_h
            } else {
                let sum_h: f32 = group.iter().map(|d| est_h(d)).sum();
                sum_h + (count.saturating_sub(1) as f32) * 16.0 + clear_bar_h
            };
            max_stack_h = max_stack_h.max(stack_h);
        }
        let stage_h = if desktop_items.is_empty() {
            height
        } else {
            height.max(max_stack_h + 44.0)
        };

        let st_lay = store.clone();
        let sc_lay = scope.to_owned();
        let mut stage = el()
            .key("antd-desktop-preview-stage")
            .w_full()
            .h(stage_h)
            .fill(if theme.dark {
                rune::Color::srgb(0x111927)
            } else {
                rune::Color::srgb(0xF0F5FF)
            })
            .on_layout_any(move |rect, tx| {
                let w = rect[2];
                if w.is_finite() && w > 0.0 {
                    let changed = st_lay
                        .get::<DesktopPreviewMeasuredWidth>(&sc_lay, "antd-desktop-preview-w")
                        .is_none_or(|prev| (prev.0 - w).abs() > 1.0);
                    st_lay.set(&sc_lay, "antd-desktop-preview-w", DesktopPreviewMeasuredWidth(w));
                    if !changed {
                        tx.live_only();
                    }
                } else {
                    tx.live_only();
                }
            });

        if !desktop_items.is_empty() {
            let ids: Vec<u64> = desktop_items.iter().map(|d| d.id).collect();
            let on_clear_group = Some(TxHandler::from_erased(move |mut s, _tx| {
                if let Some(cf) = on_clear_desktop {
                    cf(s.downcast::<S>());
                } else {
                    for id in &ids {
                        on_dismiss(s.reborrow().downcast::<S>(), *id);
                    }
                }
            }));
            let make_action = Rc::new(
                move |id: u64,
                      role: NotificationActionRole,
                      before_close: Option<NotificationBeforeCloseFn>,
                      extra: Option<TxHandler>,
                      notify: Option<Arc<dyn Fn() + Send + Sync>>| {
                    TxHandler::from_erased(move |mut s, tx| {
                        if before_close.as_ref().is_none_or(|f| f(role.is_confirm())) {
                            on_dismiss(s.reborrow().downcast::<S>(), id);
                            if matches!(role, NotificationActionRole::Close)
                                && let Some(ref cb) = notify
                            {
                                cb();
                            }
                            if let Some(ref ex) = extra {
                                ex.call(s.reborrow(), tx);
                            }
                        }
                    })
                },
            );
            let stack_hov = Rc::clone(&self.stack_hovered.0);
            let on_stack_hover = Rc::new(move |pl: NotificationPlacement, inside: bool, tx: &mut Tx| {
                let mut set = stack_hov.borrow_mut();
                if inside {
                    set.insert(pl);
                } else {
                    set.remove(&pl);
                }
                tx.wake_at(tx.clock());
            });
            let callbacks = RenderCallbacks {
                make_action,
                on_clear_group,
                hovered_ids: Rc::clone(&self.hovered_ids.0),
                on_stack_hover,
                clear_on_right_click_global: true,
            };
            let surface = RenderSurface::DesktopPreview {
                card_width: 340.0,
                available_width: measured_w,
                right_click_clear: true,
                show_clear_bar: true,
            };
            let parts = PartModifiers::new();
            let render_cfg = RenderConfig {
                last_now: self.last_now,
                width: self.width,
                top: 12.0,
                bottom: 12.0,
                rtl: self.rtl,
                progress_bg: self.progress_bg.as_ref(),
                type_bgs: Some(&self.type_bgs),
                stack: self.stack,
                progress_lives: &self.progress_lives,
                max_visible_expanded: None,
                total_count_override: None,
            };
            let stacks = build_placement_stacks(
                cx,
                &desktop_items,
                &render_cfg,
                &surface,
                &callbacks,
                &parts,
            );
            for (_pl, stack_el) in stacks {
                stage = stage.child(stack_el);
            }
        }
        col()
            .key("antd-desktop-preview-root")
            .w_full()
            .border(1.0, theme.color_border_secondary)
            .radius(theme.border_radius_lg)
            .clip_soft(theme.border_radius_lg)
            .child(header_bar)
            .child(stage)
    }
}
