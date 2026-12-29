//! Designated Canvas notification container (`NotificationContainer`),
//! rendering `NotificationTarget::Canvas(token)` cards strictly clipped inside its own layout bounds.

use std::rc::Rc;
use std::sync::Arc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::theme::AntTheme;
use rune::{El, TxHandler, el};

use super::render::{
    NotificationActionRole, RenderCallbacks, RenderCardData, RenderConfig, RenderSurface,
    build_placement_stacks,
};
use super::types::{NotificationPart, NotificationPlacement, NotificationTarget};
use super::NotificationState;

#[derive(Clone, Copy, Debug, PartialEq)]
struct CanvasMeasuredWidth(f32);

/// Clipped in-layout container rendering notifications sent to [`NotificationTarget::Canvas`]
/// with matching `token`.
pub struct NotificationContainer<'a, S: 'static> {
    key: Option<String>,
    token: String,
    state: &'a NotificationState,
    child: El,
    placement_override: Option<NotificationPlacement>,
    max_card_width: f32,
    padding: f32,
    radius: f32,
    right_click_clear: bool,
    show_clear_bar: bool,
    parts: PartModifiers<NotificationPart>,
    on_dismiss: Option<fn(&mut S, u64)>,
    on_clear: Option<fn(&mut S, &str)>,
}

impl<'a, S: 'static> NotificationContainer<'a, S> {
    /// Creates a container wrapping `child` and scoping notifications targeted at `token`.
    pub fn new(token: impl Into<String>, state: &'a NotificationState, child: El) -> Self {
        Self {
            key: None,
            token: token.into(),
            state,
            child,
            placement_override: None,
            max_card_width: 360.0,
            padding: 12.0,
            radius: 0.0,
            right_click_clear: true,
            show_clear_bar: false,
            parts: PartModifiers::new(),
            on_dismiss: None,
            on_clear: None,
        }
    }

    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Overrides card placement inside this canvas regardless of individual notification placements.
    pub fn placement(mut self, placement: NotificationPlacement) -> Self {
        self.placement_override = Some(placement);
        self
    }

    pub fn max_card_width(mut self, width: f32) -> Self {
        self.max_card_width = width.max(200.0);
        self
    }

    pub fn padding(mut self, padding: f32) -> Self {
        self.padding = padding.max(0.0);
        self
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius.max(0.0);
        self
    }

    pub fn right_click_clear(mut self, enabled: bool) -> Self {
        self.right_click_clear = enabled;
        self
    }

    pub fn show_clear_bar(mut self, show: bool) -> Self {
        self.show_clear_bar = show;
        self
    }

    pub fn parts(mut self, parts: PartModifiers<NotificationPart>) -> Self {
        self.parts.extend_from(parts);
        self
    }

    pub fn map_part(
        mut self,
        part: NotificationPart,
        f: impl Fn(El, &AntTheme) -> El + 'static,
    ) -> Self {
        self.parts.push_part(part, f);
        self
    }

    pub fn map_root(mut self, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self {
        self.parts.push_root(f);
        self
    }

    pub fn on_dismiss(mut self, f: fn(&mut S, u64)) -> Self {
        self.on_dismiss = Some(f);
        self
    }

    pub fn on_clear(mut self, f: fn(&mut S, &str)) -> Self {
        self.on_clear = Some(f);
        self
    }

    /// Builds the clipped container and mounts matching scoped notifications inside it.
    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let store = cx.store();
        let scope = cx.scope();
        let container_key = self
            .key
            .unwrap_or_else(|| format!("antd-notif-canvas-box-{}", self.token));
        let width_store_key = format!("antd-notif-canvas-w-{}", self.token);
        let measured_w = store
            .get::<CanvasMeasuredWidth>(scope, &width_store_key)
            .map(|w| w.0);

        let mut root = el()
            .key(container_key)
            .w_full()
            .min_w(0.0)
            .clip_soft(self.radius)
            .child(self.child);

        let st_lay = store.clone();
        let sc_lay = scope.to_owned();
        let wk_lay = width_store_key;
        root = root.on_layout_any(move |rect, tx| {
            let w = rect[2];
            if w.is_finite() && w > 0.0 {
                let changed = st_lay
                    .get::<CanvasMeasuredWidth>(&sc_lay, &wk_lay)
                    .is_none_or(|prev| (prev.0 - w).abs() > 1.0);
                st_lay.set(&sc_lay, &wk_lay, CanvasMeasuredWidth(w));
                if !changed {
                    tx.live_only();
                }
            } else {
                tx.live_only();
            }
        });

        let matching: Vec<RenderCardData<'_>> = self
            .state
            .items
            .iter()
            .filter(|n| matches!(&n.target, NotificationTarget::Canvas(t) if t == &self.token))
            .map(|entry| {
                let mut data = RenderCardData::from_entry(entry);
                if let Some(pl) = self.placement_override {
                    data.placement = pl;
                }
                data
            })
            .collect();

        if !matching.is_empty() {
            let matching_ids: Vec<u64> = matching.iter().map(|d| d.id).collect();
            let dismiss_fn = self.on_dismiss;
            let clear_fn = self.on_clear;
            let tok_clear = self.token.clone();

            let on_clear_group: Option<TxHandler> = if clear_fn.is_some() || dismiss_fn.is_some() {
                Some(TxHandler::from_erased(move |mut s, _tx| {
                    if let Some(cf) = clear_fn {
                        cf(s.downcast::<S>(), &tok_clear);
                    } else if let Some(df) = dismiss_fn {
                        for id in &matching_ids {
                            df(s.reborrow().downcast::<S>(), *id);
                        }
                    }
                }))
            } else {
                None
            };

            let make_action = Rc::new(
                move |id: u64,
                      role: NotificationActionRole,
                      before_close: Option<super::types::NotificationBeforeCloseFn>,
                      extra: Option<TxHandler>,
                      notify: Option<Arc<dyn Fn() + Send + Sync>>| {
                    TxHandler::from_erased(move |mut s, tx| {
                        if before_close.as_ref().is_none_or(|f| f(role.is_confirm())) {
                            if let Some(df) = dismiss_fn {
                                df(s.reborrow().downcast::<S>(), id);
                            }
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

            let stack_hov = Rc::clone(&self.state.stack_hovered.0);
            let on_stack_hover = Rc::new(move |pl: NotificationPlacement, inside: bool, tx: &mut rune::Tx| {
                let mut set = stack_hov.borrow_mut();
                if inside {
                    set.insert(pl);
                } else {
                    set.remove(&pl);
                }
                tx.wake_at(tx.clock());
            });

            let surface = RenderSurface::Canvas {
                token: self.token,
                padding: self.padding,
                max_card_width: self.max_card_width,
                available_width: measured_w,
                right_click_clear: self.right_click_clear,
                show_clear_bar: self.show_clear_bar,
            };
            let callbacks = RenderCallbacks {
                make_action,
                on_clear_group,
                hovered_ids: Rc::clone(&self.state.hovered_ids.0),
                on_stack_hover,
                clear_on_right_click_global: self.state.clear_on_right_click,
            };

            let render_cfg = RenderConfig {
                last_now: self.state.last_now,
                width: self.state.width,
                top: self.padding,
                bottom: self.padding,
                rtl: self.state.rtl,
                progress_bg: self.state.progress_bg.as_ref(),
                type_bgs: Some(&self.state.type_bgs),
                stack: self.state.stack,
                progress_lives: &self.state.progress_lives,
                max_visible_expanded: None,
                total_count_override: None,
            };
            let stacks = build_placement_stacks(
                cx,
                &matching,
                &render_cfg,
                &surface,
                &callbacks,
                &self.parts,
            );
            for (_pl, stack_el) in stacks {
                root = root.child(stack_el);
            }
        }

        let root = self
            .parts
            .apply_part(NotificationPart::Container, root, theme);
        self.parts.apply_root(root, theme)
    }
}
