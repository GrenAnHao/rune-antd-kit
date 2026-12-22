//! Ant Design v6 `Tour` onboarding guide supporting modal cutout spotlight + synchronized 60fps
//! card & spotlight `slide_anim` glide (`TourGap`), `non-modal` (`mask = false`), per-step
//! placements, cover, unified single-SDF [`PopupSurface`] bubble+arrow rendering, `.ant-tour-primary`
//! high-contrast action buttons, `actionsRender` & `indicatorsRender` slots, lazy `cx.locale()`
//! labels, `PartModifiers<TourPart>`, `focus_return`, and `WidgetStore` uncontrolled fallback.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::OnceLock;

use rune::{
    Align, Anim, Color, Curve, Cursor, Easing, El, ElementShader, Live, ShaderSpec, ShaderUniforms,
    Side, Transition, Tx, TxHandler, col, el, row, text,
};

use crate::context::UiCtx;
use crate::general::Button;
use crate::icons::AntIcon;
use crate::primitives::{
    IconSource, PartModifiers, PopupSurface, Slot, resolve_popup_arrow_cross_offset,
};
use crate::store::WidgetStore;
use crate::theme::AntTheme;
use crate::types::{ComponentSize, Placement, linear_to_srgb};

/// Visual style of `Tour` card (`Default` neutral surface or `Primary` brand surface).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TourType {
    #[default]
    Default,
    Primary,
}

/// One onboarding step in `Tour`.
pub struct TourStep {
    pub title: Slot,
    pub description: Slot,
    pub target_key: Option<String>,
    pub placement: Placement,
    pub cover: Option<El>,
    pub mask: Option<bool>,
    pub mask_color: Option<Color>,
    pub step_type: Option<TourType>,
    pub gap: Option<TourGap>,
}

impl TourStep {
    pub fn new(title: impl Into<Slot>, description: impl Into<Slot>) -> Self {
        Self {
            title: title.into(),
            description: description.into(),
            target_key: None,
            placement: Placement::BottomLeft,
            cover: None,
            mask: None,
            mask_color: None,
            step_type: None,
            gap: None,
        }
    }

    pub fn target(mut self, key: impl Into<String>) -> Self {
        self.target_key = Some(key.into());
        self
    }

    pub fn placement(mut self, placement: Placement) -> Self {
        self.placement = placement;
        self
    }

    pub fn cover(mut self, cover: El) -> Self {
        self.cover = Some(cover);
        self
    }

    pub fn mask(mut self, mask: bool) -> Self {
        self.mask = Some(mask);
        self
    }

    pub fn mask_color(mut self, color: Color) -> Self {
        self.mask = Some(true);
        self.mask_color = Some(color);
        self
    }

    pub fn step_type(mut self, ty: TourType) -> Self {
        self.step_type = Some(ty);
        self
    }

    /// Overrides the spotlight gap padding and corner radius for this step (`gap` prop).
    pub fn gap(mut self, gap: TourGap) -> Self {
        self.gap = Some(gap);
        self
    }
}

/// Multi-step onboarding guide (`Tour`) aligned 1:1 with Ant Design v6.
pub struct Tour {
    key: String,
    open: bool,
    current: usize,
    steps: Vec<TourStep>,
    mask: bool,
    mask_color: Option<Color>,
    tour_type: TourType,
    gap: TourGap,
    focus_return_key: Option<String>,
    prev_text: Option<String>,
    next_text: Option<String>,
    finish_text: Option<String>,
    close_aria_label: Option<String>,
    close_icon: Option<IconSource>,
    actions_render: Option<ActionsRenderFn>,
    indicators_render: Option<IndicatorsRenderFn>,
    parts: PartModifiers<TourPart>,
    on_step: Option<Rc<dyn Fn(rune::StateAccess<'_>, usize, &mut Tx)>>,
    on_close: Option<rune::TxHandler>,
}

impl Tour {
    pub fn new(key: impl Into<String>, open: bool, current: usize, steps: Vec<TourStep>) -> Self {
        Self {
            key: key.into(),
            open,
            current,
            steps,
            mask: true,
            mask_color: None,
            tour_type: TourType::Default,
            gap: TourGap::default(),
            focus_return_key: None,
            prev_text: None,
            next_text: None,
            finish_text: None,
            close_aria_label: None,
            close_icon: None,
            actions_render: None,
            indicators_render: None,
            parts: PartModifiers::default(),
            on_step: None,
            on_close: None,
        }
    }

    /// Explicitly binds a target element's laid-out rectangle for spotlight highlighting & glide.
    pub fn bind_target(cx: &UiCtx, target_key: impl Into<String>, el: El) -> El {
        let tk = target_key.into();
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        el.on_layout_any(move |rect, tx| store_bound_target_rect(&store, &scope, &tk, rect, tx))
    }

    /// Enables or disables the modal mask (`false` = non-modal tour, `tour/demo/non-modal.tsx`).
    pub fn mask(mut self, mask: bool) -> Self {
        self.mask = mask;
        self
    }

    pub fn mask_color(mut self, color: Color) -> Self {
        self.mask = true;
        self.mask_color = Some(color);
        self
    }

    pub fn tour_type(mut self, ty: TourType) -> Self {
        self.tour_type = ty;
        self
    }

    /// Configures spotlight padding (`offset_x`/`offset_y`) and corner `radius` (`tour/demo/gap.tsx`).
    pub fn gap(mut self, gap: TourGap) -> Self {
        self.gap = gap;
        self
    }

    pub fn focus_return(mut self, key: impl Into<String>) -> Self {
        self.focus_return_key = Some(key.into());
        self
    }

    /// Overrides the `"Previous"` step button label (defaults to `cx.locale().tour.previous`).
    pub fn prev_text(mut self, label: impl Into<String>) -> Self {
        self.prev_text = Some(label.into());
        self
    }

    /// Overrides the `"Next"` step button label (defaults to `cx.locale().tour.next`).
    pub fn next_text(mut self, label: impl Into<String>) -> Self {
        self.next_text = Some(label.into());
        self
    }

    /// Overrides the `"Finish"` step button label (defaults to `cx.locale().tour.finish`).
    pub fn finish_text(mut self, label: impl Into<String>) -> Self {
        self.finish_text = Some(label.into());
        self
    }

    /// Overrides the close button accessible label (defaults to `cx.locale().common.close`).
    pub fn close_aria_label(mut self, label: impl Into<String>) -> Self {
        self.close_aria_label = Some(label.into());
        self
    }

    /// Customizes the tour close icon (defaults to `CloseOutlined`).
    pub fn close_icon(mut self, icon: impl Into<IconSource>) -> Self {
        self.close_icon = Some(icon.into());
        self
    }

    /// Customizes action buttons (`actionsRender(origin_node, info, cx)`).
    pub fn actions_render(
        mut self,
        f: impl Fn(El, &ActionsRenderInfo, &UiCtx) -> El + 'static,
    ) -> Self {
        self.actions_render = Some(Rc::new(f));
        self
    }

    /// Customizes step indicators (`indicatorsRender(current, total, cx)`).
    pub fn indicators_render(
        mut self,
        f: impl Fn(usize, usize, &UiCtx) -> El + 'static,
    ) -> Self {
        self.indicators_render = Some(Rc::new(f));
        self
    }

    /// Attaches semantic part style/attribute overrides via [`PartModifiers<TourPart>`].
    pub fn parts(mut self, parts: PartModifiers<TourPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn on_step<S: 'static>(mut self, f: impl Fn(&mut S, usize, &mut Tx) + 'static) -> Self {
        self.on_step = Some(Rc::new(move |s: rune::StateAccess<'_>, idx, tx| {
            f(s.downcast::<S>(), idx, tx)
        }));
        self
    }

    pub fn on_close<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.on_close = Some(rune::TxHandler::new(f));
        self
    }

    pub fn build(mut self, cx: &UiCtx) -> El {
        let store = cx.store();
        let scope = cx.scope();

        let step_controlled = self.on_step.is_some();
        let open_controlled = self.on_close.is_some();
        let mut ui = store.get::<TourUiState>(scope, &self.key).unwrap_or_default();

        let effective_open = if open_controlled {
            self.open
        } else {
            ui.open.unwrap_or(self.open)
        };
        if !effective_open || self.steps.is_empty() {
            ui.was_open = false;
            ui.had_spotlight = false;
            ui.had_anchor = false;
            ui.live_hole.set([0.0; 4]);
            if open_controlled {
                ui.open = Some(self.open);
                ui.current = Some(self.current);
            }
            store.set(scope, &self.key, ui);
            let empty = self
                .parts
                .apply_part(TourPart::Root, el().key(self.key), cx.theme());
            return self.parts.apply_root(empty, cx.theme());
        }

        let effective_current = if step_controlled {
            self.current
        } else {
            ui.current.unwrap_or(self.current)
        };

        push_viewport_probe(cx, &self.key);

        let mut unique_targets: Vec<String> = Vec::new();
        for s in &self.steps {
            if let Some(ref tk) = s.target_key
                && !unique_targets.iter().any(|x| x == tk)
            {
                unique_targets.push(tk.clone());
            }
        }
        if !unique_targets.is_empty() {
            push_target_probes(cx, &self.key, &unique_targets);
        }

        let theme = cx.theme();
        let locale = cx.locale();
        let total = self.steps.len();
        let idx = effective_current.min(total - 1);
        let step = self.steps.swap_remove(idx);
        let is_primary = step.step_type.unwrap_or(self.tour_type) == TourType::Primary;
        let show_mask = step.mask.unwrap_or(self.mask);
        let mask_bg = step
            .mask_color
            .or(self.mask_color)
            .unwrap_or(theme.color_bg_mask);
        let eff_gap = step.gap.unwrap_or(self.gap);

        let has_target = step.target_key.is_some();
        let target_rect = step
            .target_key
            .as_deref()
            .and_then(|tk| resolve_target_rect(store, scope, &ui, tk));
        let spotlight_rect = if show_mask {
            target_rect.map(|[tx, ty, tw, th]| {
                [
                    (tx - eff_gap.offset_x).max(0.0),
                    (ty - eff_gap.offset_y).max(0.0),
                    tw + eff_gap.offset_x * 2.0,
                    th + eff_gap.offset_y * 2.0,
                ]
            })
        } else {
            None
        };

        let card_rect_snap = ui.card_rect;
        let viewport_snap = ui.viewport.unwrap_or([1280.0, 720.0]);
        let proxy_anchor_rect: Option<[f32; 4]> = if has_target {
            if show_mask {
                spotlight_rect
            } else {
                target_rect
            }
        } else {
            let est_h = card_rect_snap
                .map(|r| r[3])
                .filter(|&h| h > 20.0)
                .unwrap_or(146.0);
            Some([
                viewport_snap[0] * 0.5,
                (viewport_snap[1] + est_h) * 0.5,
                0.0,
                0.0,
            ])
        };

        let can_glide_spot = ui.was_open && ui.had_spotlight;
        let can_glide_anchor = ui.was_open && ui.had_anchor;
        ui.was_open = true;
        ui.had_spotlight = spotlight_rect.is_some();
        if proxy_anchor_rect.is_some() {
            ui.had_anchor = true;
        }
        let live_hole = ui.live_hole.clone();
        if let Some(sr) = spotlight_rect
            && !can_glide_spot
        {
            live_hole.set(sr);
        } else if spotlight_rect.is_none() {
            live_hole.set([0.0; 4]);
        }
        store.set(scope, &self.key, ui);

        let anchor_key = format!("{}/anchor", self.key);
        if let Some([ax, ay, aw, ah]) = proxy_anchor_rect {
            let mut anchor_el = el()
                .key(anchor_key.clone())
                .absolute(ax, ay)
                .w(aw)
                .h(ah)
                .fill(Color::TRANSPARENT)
                .transition(Transition::none())
                .inert()
                .a11y_hidden();
            if theme.motion && can_glide_anchor {
                anchor_el = anchor_el
                    .frame_motion(crate::motion::slide_anim(theme))
                    .animated_changes();
            } else {
                anchor_el = anchor_el.frame_motion(Anim::INSTANT).instant_changes();
            }
            cx.push_popup(anchor_el);
        }

        let card_bg = if is_primary {
            theme.primary.base
        } else {
            theme.color_bg_elevated
        };
        let title_fg = if is_primary {
            theme.color_text_light_solid
        } else {
            theme.color_text
        };
        let desc_fg = if is_primary {
            theme.color_text_light_solid.alpha(0.92)
        } else {
            theme.color_text
        };
        let muted_fg = if is_primary {
            theme.color_text_light_solid.alpha(0.72)
        } else {
            theme.color_text_tertiary
        };
        let sel_tint = theme.primary.base.alpha(0.22);
        let card_w = 320.0;
        let inner_w = card_w - 32.0;

        let make_close_handler = || -> rune::TxHandler {
            if let Some(ref ch) = self.on_close {
                ch.clone()
            } else {
                let st_c = store.clone();
                let sc_c = scope.to_owned();
                let tk_c = self.key.clone();
                rune::TxHandler::from_erased(move |_, _| {
                    st_c.update(&sc_c, &tk_c, TourUiState::default, |st| {
                        st.open = Some(false);
                        st.was_open = false;
                        st.had_spotlight = false;
                        st.had_anchor = false;
                    });
                })
            }
        };
        let close_trap_handler = make_close_handler();

        let close_lbl = self
            .close_aria_label
            .unwrap_or_else(|| locale.common.close.clone());
        let close_src = self
            .close_icon
            .unwrap_or_else(|| (&crate::icons::CLOSE).into());
        let mut close_icon = el()
            .key(format!("{}/close", self.key))
            .role("button")
            .label(close_lbl)
            .w(22.0)
            .h(22.0)
            .radius(theme.border_radius_sm)
            .center()
            .hover_group_pointer()
            .hover_fill(if is_primary {
                Color::WHITE.alpha(0.18)
            } else {
                theme.color_bg_text_hover
            })
            .cursor(Cursor::Pointer)
            .focusable(true)
            .keyboard_focus_only()
            .frame_motion(Anim::INSTANT)
            .transition(Transition::none())
            .on_press(make_close_handler())
            .child(
                AntIcon::new(close_src)
                    .size(12.0)
                    .color(muted_fg)
                    .group_color(title_fg)
                    .build(cx),
            );
        close_icon = self
            .parts
            .apply_part(TourPart::CloseButton, close_icon, theme);

        let indicator_raw = if let Some(ref ind_fn) = self.indicators_render {
            ind_fn(idx, total, cx)
        } else {
            let mut dots = row().gap(6.0).center_y().frame_motion(Anim::INSTANT);
            for i in 0..total {
                let dot_c = if is_primary {
                    if i == idx {
                        Color::WHITE
                    } else {
                        Color::WHITE.alpha(0.35)
                    }
                } else if i == idx {
                    theme.primary.base
                } else {
                    theme.color_fill
                };
                dots = dots.child(
                    el().w(6.0)
                        .h(6.0)
                        .radius(3.0)
                        .fill(dot_c)
                        .frame_motion(Anim::INSTANT),
                );
            }
            dots
        };
        let indicator = self
            .parts
            .apply_part(TourPart::Indicators, indicator_raw, theme);

        let mut actions_row = row()
            .gap(8.0)
            .center_y()
            .frame_motion(Anim::INSTANT)
            .instant_changes();
        let make_step_handler = |target_step: usize| -> rune::TxHandler {
            if let Some(ref sh) = self.on_step {
                let sh_c = sh.clone();
                rune::TxHandler::from_erased(move |s, tx| sh_c(s, target_step, tx))
            } else {
                let st_s = store.clone();
                let sc_s = scope.to_owned();
                let tk_s = self.key.clone();
                rune::TxHandler::from_erased(move |_, _| {
                    st_s.update(&sc_s, &tk_s, TourUiState::default, |st| {
                        st.current = Some(target_step);
                    });
                })
            }
        };

        if idx > 0 {
            let prev_lbl = self
                .prev_text
                .unwrap_or_else(|| locale.tour.previous.clone());
            let prev_key = format!("{}/prev", self.key);
            let prev_h = make_step_handler(idx - 1);
            let prev_el = if is_primary {
                build_primary_prev_btn(prev_key, prev_lbl, prev_h, theme)
            } else {
                Button::new(prev_lbl)
                    .key(prev_key)
                    .size(ComponentSize::Small)
                    .on_press_handler(prev_h)
                    .build(cx)
                    .frame_motion(Anim::INSTANT)
                    .transition(Transition::none())
                    .transition_motion(Anim::INSTANT, Anim::INSTANT)
                    .instant_changes()
            };
            actions_row = actions_row.child(prev_el);
        }

        let is_last = idx + 1 == total;
        let next_lbl = if is_last {
            self.finish_text
                .unwrap_or_else(|| locale.tour.finish.clone())
        } else {
            self.next_text
                .unwrap_or_else(|| locale.tour.next.clone())
        };
        let next_key = format!("{}/next", self.key);
        let next_h = if is_last {
            make_close_handler()
        } else {
            make_step_handler(idx + 1)
        };
        let next_el = if is_primary {
            build_primary_next_btn(next_key, next_lbl, next_h, theme)
        } else {
            Button::new(next_lbl)
                .key(next_key)
                .size(ComponentSize::Small)
                .primary()
                .on_press_handler(next_h)
                .build(cx)
                .frame_motion(Anim::INSTANT)
                .transition(Transition::none())
                .transition_motion(Anim::INSTANT, Anim::INSTANT)
                .instant_changes()
        };
        actions_row = actions_row.child(next_el);

        let actions = if let Some(ref act_fn) = self.actions_render {
            act_fn(
                actions_row,
                &ActionsRenderInfo {
                    current: idx,
                    total,
                },
                cx,
            )
        } else {
            actions_row
        }
        .frame_motion(Anim::INSTANT)
        .instant_changes();
        let actions = self.parts.apply_part(TourPart::Actions, actions, theme);

        let a11y_title = step
            .title
            .search_text()
            .unwrap_or("Tour step")
            .to_owned();
        let title_el = step.title.render_text_with(cx, |txt, _| {
            text(txt)
                .grow(1.0)
                .min_w(0.0)
                .font(theme.font_strong())
                .color(title_fg)
                .selectable(true)
                .selection_color(sel_tint)
                .wrap()
        });
        let title_el = self.parts.apply_part(TourPart::Title, title_el, theme);

        let header = self.parts.apply_part(
            TourPart::Header,
            row()
                .key(format!("{}/header", self.key))
                .w(inner_w)
                .pr(if step.cover.is_none() { 26.0 } else { 0.0 })
                .items_start()
                .frame_motion(Anim::INSTANT)
                .instant_changes()
                .child(title_el),
            theme,
        );

        let desc_el = step.description.render_text_with(cx, |txt, _| {
            text(txt)
                .w(inner_w)
                .font(theme.font_base())
                .color(desc_fg)
                .selectable(true)
                .selection_color(sel_tint)
                .wrap()
        });
        let desc_el = self.parts.apply_part(
            TourPart::Description,
            desc_el
                .key(format!("{}/desc", self.key))
                .frame_motion(Anim::INSTANT),
            theme,
        );

        let footer = self.parts.apply_part(
            TourPart::Footer,
            row()
                .key(format!("{}/footer", self.key))
                .w(inner_w)
                .justify_between()
                .center_y()
                .pt(8.0)
                .frame_motion(Anim::INSTANT)
                .instant_changes()
                .child(indicator)
                .child(actions),
            theme,
        );

        let card_key = format!("{}/card", self.key);
        let (raw_side, raw_align) = step.placement.to_side_align();
        let (resolved_side, resolved_align) = if has_target {
            rune::memo::anchor_placement(&card_key).unwrap_or((raw_side, raw_align))
        } else {
            (Side::Top, Align::Center)
        };
        let cross_offset = if has_target {
            resolve_popup_arrow_cross_offset(
                resolved_side,
                resolved_align,
                false,
                target_rect,
                card_rect_snap,
            )
        } else {
            None
        };
        let card_border =
            (theme.dark && !is_primary).then_some((1.0, theme.color_border_secondary));
        let surface = PopupSurface::new(resolved_side, card_bg)
            .align(resolved_align)
            .arrow(has_target)
            .radius(theme.border_radius_lg)
            .border_opt(card_border)
            .cross_offset_opt(cross_offset)
            .shadow_alpha(if theme.dark { 0.36 } else { 0.16 });

        let (st_cd, sc_cd, tk_cd) = (store.clone(), scope.to_owned(), self.key.clone());
        let mut card = col()
            .key(card_key)
            .role("dialog")
            .label(a11y_title)
            .hit()
            .selection_group(true)
            .w(card_w)
            .h_fit()
            .padding(16.0)
            .gap(8.0)
            .radius(theme.border_radius_lg)
            .frame_motion(Anim::INSTANT)
            .instant_changes()
            .on_layout_any(move |rect, tx| {
                let mut changed = false;
                if rect[2] > 1.0 && rect[3] > 1.0 {
                    st_cd.update(&sc_cd, &tk_cd, TourUiState::default, |st| {
                        let diff = st.card_rect.is_none_or(|p| {
                            (p[0] - rect[0]).abs() > 0.5
                                || (p[1] - rect[1]).abs() > 0.5
                                || (p[2] - rect[2]).abs() > 0.5
                                || (p[3] - rect[3]).abs() > 0.5
                        });
                        if diff {
                            st.card_rect = Some(rect);
                            changed = true;
                        }
                    });
                }
                if !changed {
                    tx.live_only();
                }
            })
            .child(surface.build_canvas().key(format!("{}/surface", self.key)));

        if let Some(cov) = step.cover {
            let cov_box = self.parts.apply_part(
                TourPart::Cover,
                el().key(format!("{}/cover", self.key))
                    .w(inner_w)
                    .pt(26.0)
                    .frame_motion(Anim::INSTANT)
                    .transition(Transition::none())
                    .transition_motion(Anim::INSTANT, Anim::INSTANT)
                    .instant_changes()
                    .child(
                        el().w_full()
                            .radius(theme.border_radius)
                            .clip_rounded(theme.border_radius)
                            .child(cov),
                    ),
                theme,
            );
            card = card.child(cov_box);
        }
        card = card
            .child(header)
            .child(desc_el)
            .child(footer)
            .child(close_icon.pin(None, Some(14.0), Some(14.0), None));
        if theme.motion {
            card = card.transition(Transition::scale(0.95).combined(Transition::opacity()));
        }
        if let Some(fk) = self.focus_return_key {
            card = card.focus_return(fk);
        }
        card = self.parts.apply_part(TourPart::Card, card, theme);

        // Anchor `{key}/card` uniformly so its parent path under `antd-app-root` NEVER changes
        // across `target <-> center` or `mask=true <-> step.mask(false)` step transitions.
        card = if let Some(ref target) = step.target_key {
            if proxy_anchor_rect.is_some() {
                let clearance = if show_mask { 8.0 } else { 10.0 };
                card.anchored_fit(anchor_key, raw_side, raw_align, clearance)
            } else {
                let raw_gap = if show_mask {
                    eff_gap.offset_x.max(eff_gap.offset_y) + 8.0
                } else {
                    10.0
                };
                card.anchored_fit(target.clone(), raw_side, raw_align, raw_gap)
            }
        } else {
            card.anchored(anchor_key, Side::Top, Align::Center, 0.0)
        };

        if show_mask {
            card = card
                .modal_handler(false, close_trap_handler.clone())
                .on_escape_handler(close_trap_handler);

            let mut mask = el()
                .key(format!("{}/mask", self.key))
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
            if let Some([sx, sy, sw, sh]) = spotlight_rect {
                let mut spot = el()
                    .key(format!("{}/spotlight", self.key))
                    .absolute(sx, sy)
                    .w(sw)
                    .h(sh)
                    .radius(eff_gap.radius)
                    .fill(Color::TRANSPARENT)
                    .transition(Transition::none())
                    .drawn_rect_into(&live_hole)
                    .inert();
                if theme.motion && can_glide_spot {
                    spot = spot
                        .frame_motion(crate::motion::slide_anim(theme))
                        .animated_changes();
                } else {
                    spot = spot.frame_motion(Anim::INSTANT).instant_changes();
                }
                spot = self.parts.apply_part(TourPart::Spotlight, spot, theme);
                mask = mask
                    .child(build_cutout_mask_el(&live_hole, mask_bg, eff_gap.radius))
                    .child(spot);
            } else {
                mask = mask.fill(mask_bg);
            }
            mask = self.parts.apply_part(TourPart::Mask, mask, theme);

            cx.push_modal(mask);
            cx.push_modal(card);
        } else {
            card = card.on_escape_handler(close_trap_handler);
            cx.push_popup(card);
        }

        let root = self
            .parts
            .apply_part(TourPart::Root, el().key(self.key), theme);
        self.parts.apply_root(root, theme)
    }
}

// ─── Merged from `tour_parts.rs (TourGap, TourPart, spotlight probes)` ────────────────────────────────────────────────

/// Semantic part identifiers for `Tour` styling overrides via `PartModifiers<TourPart>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TourPart {
    Root,
    Mask,
    Spotlight,
    Card,
    Cover,
    Header,
    Title,
    CloseButton,
    Description,
    Footer,
    Indicators,
    Actions,
}

/// Spotlight padding (`offset_x`, `offset_y`) and corner radius around a `Tour` target (`gap` prop).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TourGap {
    pub offset_x: f32,
    pub offset_y: f32,
    pub radius: f32,
}

impl Default for TourGap {
    fn default() -> Self {
        Self {
            offset_x: 6.0,
            offset_y: 6.0,
            radius: 2.0,
        }
    }
}

impl TourGap {
    /// Creates uniform horizontal & vertical padding with default `2.0px` corner radius.
    pub fn uniform(offset: f32) -> Self {
        Self {
            offset_x: offset.max(0.0),
            offset_y: offset.max(0.0),
            radius: 2.0,
        }
    }

    /// Sets uniform horizontal and vertical spotlight offset in points.
    pub fn offset(mut self, offset: f32) -> Self {
        let v = offset.max(0.0);
        self.offset_x = v;
        self.offset_y = v;
        self
    }

    /// Sets independent `[offset_x, offset_y]` spotlight padding around the target.
    pub fn offset_xy(mut self, offset_x: f32, offset_y: f32) -> Self {
        self.offset_x = offset_x.max(0.0);
        self.offset_y = offset_y.max(0.0);
        self
    }

    /// Sets corner radius of the spotlight hole in points.
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius.max(0.0);
        self
    }
}

/// Context passed into `Tour::actions_render` (`actionsRender(originNode, { current, total })`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionsRenderInfo {
    pub current: usize,
    pub total: usize,
}

type ActionsRenderFn = Rc<dyn Fn(El, &ActionsRenderInfo, &UiCtx) -> El>;
type IndicatorsRenderFn = Rc<dyn Fn(usize, usize, &UiCtx) -> El>;

#[derive(Clone, Debug)]
struct TourUiState {
    pub(crate) current: Option<usize>,
    pub(crate) open: Option<bool>,
    pub(crate) tl: HashMap<String, [f32; 2]>,
    pub(crate) br: HashMap<String, [f32; 2]>,
    pub(crate) viewport: Option<[f32; 2]>,
    pub(crate) card_rect: Option<[f32; 4]>,
    pub(crate) was_open: bool,
    pub(crate) had_spotlight: bool,
    pub(crate) had_anchor: bool,
    pub(crate) live_hole: Live<[f32; 4]>,
}

impl Default for TourUiState {
    fn default() -> Self {
        Self {
            current: None,
            open: None,
            tl: HashMap::new(),
            br: HashMap::new(),
            viewport: None,
            card_rect: None,
            was_open: false,
            had_spotlight: false,
            had_anchor: false,
            live_hole: Live::new([0.0; 4]),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct TourBoundRect([f32; 4]);

fn target_store_key(target: &str) -> String {
    format!("__antd_tour_target/{target}")
}

fn resolve_target_rect(
    store: &WidgetStore,
    scope: &str,
    ui: &TourUiState,
    target: &str,
) -> Option<[f32; 4]> {
    if let Some(bound) = store.get::<TourBoundRect>(scope, &target_store_key(target)) {
        let r = bound.0;
        if r[2] > 0.5 && r[3] > 0.5 {
            return Some(r);
        }
    }
    let tl = ui.tl.get(target)?;
    let br = ui.br.get(target)?;
    let w = br[0] - tl[0];
    let h = br[1] - tl[1];
    (w > 0.5 && h > 0.5).then_some([tl[0], tl[1], w, h])
}

fn push_viewport_probe(cx: &UiCtx, tour_key: &str) {
    let store = cx.store().clone();
    let scope = cx.scope().to_owned();
    let tk = tour_key.to_owned();
    let probe = el()
        .key(format!("{tour_key}/vp"))
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(Color::TRANSPARENT)
        .inert()
        .a11y_hidden()
        .transition(Transition::none())
        .on_layout_any(move |rect, tx| {
            let mut changed = false;
            if rect[2] > 1.0 && rect[3] > 1.0 {
                store.update(&scope, &tk, TourUiState::default, |st| {
                    let next = [rect[2], rect[3]];
                    if st
                        .viewport
                        .is_none_or(|p| (p[0] - next[0]).abs() > 0.5 || (p[1] - next[1]).abs() > 0.5)
                    {
                        st.viewport = Some(next);
                        changed = true;
                    }
                });
            }
            if changed {
                tx.instant();
            } else {
                tx.live_only();
            }
        });
    cx.push_popup(probe);
}

fn push_target_probes(cx: &UiCtx, tour_key: &str, targets: &[String]) {
    let store = cx.store().clone();
    let scope = cx.scope().to_owned();
    let bound_prefix_check =
        |t: &str| store.contains::<TourBoundRect>(&scope, &target_store_key(t));

    for target in targets {
        if bound_prefix_check(target) {
            continue;
        }
        let k_tl = tour_key.to_owned();
        let t_tl = target.clone();
        let st_tl = store.clone();
        let sc_tl = scope.clone();
        let probe_tl = el()
            .key(format!("{tour_key}/probe-tl-{target}"))
            .w(0.0)
            .h(0.0)
            .inert()
            .anchored(target.clone(), Side::Top, Align::Start, 0.0)
            .anchored_margin(0.0)
            .on_layout_any(move |rect, tx| {
                let mut changed = false;
                st_tl.update(&sc_tl, &k_tl, TourUiState::default, |st| {
                    let prev = st.tl.get(&t_tl).copied();
                    let next = [rect[0], rect[1]];
                    if prev
                        .is_none_or(|p| (p[0] - next[0]).abs() > 0.5 || (p[1] - next[1]).abs() > 0.5)
                    {
                        st.tl.insert(t_tl.clone(), next);
                        changed = true;
                    }
                });
                if changed {
                    tx.instant();
                } else {
                    tx.live_only();
                }
            });

        let k_br = tour_key.to_owned();
        let t_br = target.clone();
        let st_br = store.clone();
        let sc_br = scope.clone();
        let probe_br = el()
            .key(format!("{tour_key}/probe-br-{target}"))
            .w(0.0)
            .h(0.0)
            .inert()
            .anchored(target.clone(), Side::Bottom, Align::End, 0.0)
            .anchored_margin(0.0)
            .on_layout_any(move |rect, tx| {
                let mut changed = false;
                st_br.update(&sc_br, &k_br, TourUiState::default, |st| {
                    let prev = st.br.get(&t_br).copied();
                    let next = [rect[0], rect[1]];
                    if prev
                        .is_none_or(|p| (p[0] - next[0]).abs() > 0.5 || (p[1] - next[1]).abs() > 0.5)
                    {
                        st.br.insert(t_br.clone(), next);
                        changed = true;
                    }
                });
                if changed {
                    tx.instant();
                } else {
                    tx.live_only();
                }
            });

        cx.push_popup(probe_tl);
        cx.push_popup(probe_br);
    }
}

/// Official Ant Design v6 `.ant-tour-primary .ant-tour-prev-btn` button:
/// translucent white hairline outline + crisp white text across rest/hover/press states
/// (never turning blue-on-blue on a primary brand card).
fn build_primary_prev_btn(
    key: String,
    label: String,
    handler: TxHandler,
    theme: &AntTheme,
) -> El {
    let mut btn = row()
        .key(key)
        .role("button")
        .label(label.clone())
        .h(theme.control_height_sm)
        .px(7.0)
        .center()
        .radius(theme.border_radius_sm)
        .fill(Color::TRANSPARENT)
        .hover_fill(Color::WHITE.alpha(0.16))
        .press_fill(Color::WHITE.alpha(0.24))
        .border(1.0, Color::WHITE.alpha(0.35))
        .border_layout()
        .hover_border(Color::WHITE.alpha(0.72))
        .press_border(Color::WHITE)
        .cursor(Cursor::Pointer)
        .focusable(true)
        .keyboard_focus_only()
        .press_on_return()
        .focus_ring(3.0, 1.0, Color::WHITE.alpha(0.65))
        .frame_motion(Anim::INSTANT)
        .transition(Transition::none())
        .transition_motion(Anim::INSTANT, Anim::INSTANT)
        .instant_changes()
        .on_press(handler)
        .child(text(label).font(theme.font_base()).color(Color::WHITE));
    if theme.motion {
        let ease = Curve::tween(0.16, Easing::cubic(0.645, 0.045, 0.355, 1.0));
        let down = Curve::tween(0.08, Easing::EASE_OUT);
        btn = btn.hover_motion(ease, ease).press_motion(down, ease);
    }
    btn
}

/// Official Ant Design v6 `.ant-tour-primary .ant-tour-next-btn` button:
/// solid pure-white pill with primary brand text in both Light and Dark themes.
fn build_primary_next_btn(
    key: String,
    label: String,
    handler: TxHandler,
    theme: &AntTheme,
) -> El {
    let mut btn = row()
        .key(key)
        .role("button")
        .label(label.clone())
        .h(theme.control_height_sm)
        .px(7.0)
        .center()
        .radius(theme.border_radius_sm)
        .fill(Color::WHITE)
        .hover_fill(Color::WHITE.alpha(0.90))
        .press_fill(Color::WHITE.alpha(0.82))
        .cursor(Cursor::Pointer)
        .focusable(true)
        .keyboard_focus_only()
        .press_on_return()
        .focus_ring(3.0, 1.0, Color::WHITE.alpha(0.65))
        .frame_motion(Anim::INSTANT)
        .transition(Transition::none())
        .transition_motion(Anim::INSTANT, Anim::INSTANT)
        .instant_changes()
        .on_press(handler)
        .child(
            text(label)
                .font(theme.font_base())
                .color(theme.primary.base),
        );
    if theme.motion {
        let ease = Curve::tween(0.16, Easing::cubic(0.645, 0.045, 0.355, 1.0));
        let down = Curve::tween(0.08, Easing::EASE_OUT);
        btn = btn.hover_motion(ease, ease).press_motion(down, ease);
    }
    btn
}

const TOUR_CUTOUT_WGSL: &str = r#"
@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let sc = max(u_rune.scale, 0.1);
    let hole = u_rune.params[0u];
    let mask_c = u_rune.params[1u];
    let radius = max(u_rune.params[2u].x, 0.0);

    var cov = 1.0;
    if (hole.z > 0.5 && hole.w > 0.5) {
        let pt = in.uv * (u_rune.pixel_size / sc);
        let h_half = hole.zw * 0.5;
        let center = hole.xy + h_half;
        let r = min(radius, min(h_half.x, h_half.y));
        let q = abs(pt - center) - h_half + vec2<f32>(r, r);
        let sd = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
        cov = clamp(0.5 + sd * sc, 0.0, 1.0);
    }

    let out_a = clamp(mask_c.a * cov, 0.0, 1.0);
    if (out_a <= 1e-5) {
        return vec4<f32>(0.0);
    }
    return rune_from_srgb(vec4<f32>(mask_c.rgb, out_a));
}
"#;

static TOUR_CUTOUT_SHADER: OnceLock<ShaderSpec> = OnceLock::new();

fn build_cutout_mask_el(live_hole: &Live<[f32; 4]>, mask_bg: Color, radius: f32) -> El {
    let spec = TOUR_CUTOUT_SHADER
        .get_or_init(|| ShaderSpec::new(TOUR_CUTOUT_WGSL))
        .clone();
    let mask_srgb = [
        linear_to_srgb(mask_bg.r),
        linear_to_srgb(mask_bg.g),
        linear_to_srgb(mask_bg.b),
        mask_bg.a.clamp(0.0, 1.0),
    ];
    let uniforms = ShaderUniforms::new()
        .live_vec4(live_hole)
        .vec4(mask_srgb)
        .vec4([radius.max(0.0), 0.0, 0.0, 0.0]);
    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert()
        .shader(ElementShader::new(spec).uniforms(uniforms))
}

fn store_bound_target_rect(
    store: &WidgetStore,
    scope: &str,
    target_key: &str,
    rect: [f32; 4],
    tx: &mut Tx,
) {
    let sk = target_store_key(target_key);
    let prev = store.get::<TourBoundRect>(scope, &sk);
    let diff = prev.is_none_or(|p| {
        (p.0[0] - rect[0]).abs() > 0.5
            || (p.0[1] - rect[1]).abs() > 0.5
            || (p.0[2] - rect[2]).abs() > 0.5
            || (p.0[3] - rect[3]).abs() > 0.5
    });
    if diff {
        store.set(scope, &sk, TourBoundRect(rect));
        tx.instant();
    } else {
        tx.live_only();
    }
}
