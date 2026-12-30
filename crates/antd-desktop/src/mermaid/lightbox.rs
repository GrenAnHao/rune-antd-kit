//! Zoomable, pannable Lightbox preview modal for [`super::Mermaid`] and [`super::SyntaxMermaid`].

use antd_primitives::context::UiCtx;
use antd_primitives::core_icons;
use antd_primitives::icons::AntIcon;
use antd_primitives::primitives::{IconSource, PartModifiers};
use antd_tokens::types::rgba;
use rune::{
    Anim, Color, Cursor, Curve, Drag, Easing, El, Phase, ScrollSpec, Transition, Tx, TxHandler,
    col, el, row, text,
};
use rune_mermaid::Hover;

use super::render::{
    MermaidUiState, copy_svg_handler, copy_text_handler, export_svg_handler, make_diagram_hover,
};
use super::themes::resolve_mermaid_theme;
use super::{
    MermaidExportSvgFn, MermaidHover, MermaidPart, MermaidTheme, MermaidVariant,
};

const MIN_ZOOM: f32 = 0.25;
const MAX_ZOOM: f32 = 5.0;
const ZOOM_STEP: f32 = 1.25;

#[derive(Clone, Copy, Debug)]
struct MermaidLightboxViewport([f32; 2]);

pub(crate) struct LightboxArgs<'a> {
    pub(crate) key: &'a str,
    pub(crate) source: &'a str,
    pub(crate) trigger_key: &'a str,
    pub(crate) file_name: Option<&'a str>,
    pub(crate) theme: MermaidTheme,
    pub(crate) variant: MermaidVariant,
    pub(crate) hover: MermaidHover,
    pub(crate) min_scale: f32,
    pub(crate) max_items: usize,
    pub(crate) state: &'a MermaidUiState,
    pub(crate) on_copy: Option<super::MermaidCopyFn>,
    pub(crate) on_export_svg: Option<MermaidExportSvgFn>,
    pub(crate) on_preview_change: Option<super::MermaidPreviewChangeFn>,
    pub(crate) parts: &'a PartModifiers<MermaidPart>,
}

pub(crate) fn build_lightbox_modal(cx: &UiCtx, args: LightboxArgs<'_>) -> El {
    let ant = cx.theme();
    let loc = &cx.locale_ext::<crate::locale::DesktopLocale>().mermaid;
    let store = cx.store();
    let scope = cx.scope().to_owned();
    let key = args.key;
    let trimmed = args.source;

    let vp_key = format!("{key}/__lb_vp");
    let [win_w, win_h] = store
        .get::<MermaidLightboxViewport>(&scope, &vp_key)
        .map(|v| v.0)
        .unwrap_or_else(|| {
            let vw = ant.viewport_width.max(320.0);
            [vw, (vw * 0.65).clamp(420.0, 900.0)]
        });

    let high_res_max_w = (win_w * 0.84).clamp(640.0, 1400.0);
    let lb_variant = match args.variant {
        MermaidVariant::Borderless => MermaidVariant::Outlined,
        other => other,
    };
    let lb_theme = resolve_mermaid_theme(
        args.theme,
        ant,
        lb_variant,
        high_res_max_w,
        0.0_f32.min(args.min_scale),
        args.max_items,
        false,
    );

    let zoom = args.state.zoom.clamp(MIN_ZOOM, MAX_ZOOM);
    let pan = args.state.pan;
    let hover = make_diagram_hover(args.hover);

    let close_h = {
        let st = store.clone();
        let sc = scope.clone();
        let k = key.to_owned();
        let cb = args.on_preview_change.clone();
        TxHandler::from_erased(move |sa, tx| {
            st.update(&sc, &k, MermaidUiState::default, |s| {
                s.preview_open = false;
                s.zoom = 1.0;
                s.pan = [0.0, 0.0];
            });
            if let Some(f) = &cb {
                f(sa, false, tx);
            }
        })
    };

    let zoom_out_h = {
        let st = store.clone();
        let sc = scope.clone();
        let k = key.to_owned();
        TxHandler::from_erased(move |_, _| {
            st.update(&sc, &k, MermaidUiState::default, |s| {
                s.zoom = (s.zoom / ZOOM_STEP).clamp(MIN_ZOOM, MAX_ZOOM);
                if s.zoom <= 1.0 + 1e-3 {
                    s.pan = [0.0, 0.0];
                }
            });
        })
    };

    let zoom_in_h = {
        let st = store.clone();
        let sc = scope.clone();
        let k = key.to_owned();
        TxHandler::from_erased(move |_, _| {
            st.update(&sc, &k, MermaidUiState::default, |s| {
                s.zoom = (s.zoom * ZOOM_STEP).clamp(MIN_ZOOM, MAX_ZOOM);
            });
        })
    };

    let reset_h = {
        let st = store.clone();
        let sc = scope.clone();
        let k = key.to_owned();
        TxHandler::from_erased(move |_, _| {
            st.update(&sc, &k, MermaidUiState::default, |s| {
                s.zoom = 1.0;
                s.pan = [0.0, 0.0];
            });
        })
    };

    let dbl_zoom_h = {
        let st = store.clone();
        let sc = scope.clone();
        let k = key.to_owned();
        TxHandler::from_erased(move |_, _| {
            st.update(&sc, &k, MermaidUiState::default, |s| {
                if (s.zoom - 1.0).abs() > 0.05 {
                    s.zoom = 1.0;
                    s.pan = [0.0, 0.0];
                } else {
                    s.zoom = 1.75;
                }
            });
        })
    };

    let pan_drag = {
        let st = store.clone();
        let sc = scope.clone();
        let k = key.to_owned();
        let start_pan = pan;
        rune::DragHandler::from_erased(move |_, d: &mut Drag, tx: &mut Tx| match d.phase {
            Phase::Down => d.set_data_rect([start_pan[0], start_pan[1], 0.0, 0.0]),
            Phase::Move => {
                if d.dx.abs() > 0.5 || d.dy.abs() > 0.5 {
                    let [sx0, sy0, _, _] = d.data_rect();
                    tx.instant();
                    st.update(&sc, &k, MermaidUiState::default, |s| {
                        s.pan = [sx0 + d.dx, sy0 + d.dy];
                    });
                }
            }
            Phase::Up if d.cancelled() => {
                let [sx0, sy0, _, _] = d.data_rect();
                st.update(&sc, &k, MermaidUiState::default, |s| {
                    s.pan = [sx0, sy0];
                });
            }
            Phase::Up => {}
        })
    };

    let framed_ok = |el_node: El, height: f32| {
        let max_stage_h = (win_h * 0.72).max(200.0);
        let inner = el()
            .key(format!("{key}/lightbox-diagram"))
            .child(el_node);
        let mut framed = col()
            .padding(24.0)
            .radius(ant.border_radius_lg)
            .fill(lb_theme.style.surface)
            .border(1.0, lb_theme.border)
            .box_shadow(rune::Shadow {
                y: 12.0,
                blur: 32.0,
                color: Color::BLACK.alpha(0.32),
                ..rune::Shadow::default()
            })
            .items_center()
            .justify_center();
        if height > max_stage_h {
            framed = framed
                .h(max_stage_h)
                .scroll(ScrollSpec { stick_bottom: false });
        }
        framed.child(inner)
    };
    let error_card = |err: rune_mermaid::MermaidError| {
        col()
            .padding(24.0)
            .gap(8.0)
            .radius(ant.border_radius_lg)
            .fill(ant.color_bg_container)
            .border(1.0, ant.error.border)
            .child(
                text(loc.error_title.clone())
                    .font(ant.font_strong())
                    .color(ant.error.text),
            )
            .child(
                text(err.to_string())
                    .font(ant.font_sm())
                    .color(ant.color_text_secondary)
                    .wrap(),
            )
    };
    #[cfg(target_arch = "wasm32")]
    let diagram_card = {
        let job_key = super::web_queue::MermaidJobKey::new(
            trimmed,
            &lb_theme.style,
            hover,
            lb_theme.accent,
            super::web_queue::MermaidJobKind::Drawing,
            rune::text::font_epoch(),
        );
        let lb_owner = super::web_queue::MermaidOwnerKey::new(&scope, key, true);
        match super::web_queue::acquire(store, lb_owner, job_key.clone()) {
            super::web_queue::AcquireStatus::Cached(super::web_queue::SettledDiagram::Drawing { el, size }) => {
                framed_ok(el, size[1])
            }
            super::web_queue::AcquireStatus::Cached(super::web_queue::SettledDiagram::Card(card)) => {
                framed_ok(card, 0.0)
            }
            super::web_queue::AcquireStatus::Cached(super::web_queue::SettledDiagram::Error(err)) => {
                error_card(err)
            }
            super::web_queue::AcquireStatus::Queued => {
                col()
                    .padding(24.0)
                    .min_w(220.0)
                    .radius(ant.border_radius_lg)
                    .fill(lb_theme.style.surface)
                    .border(1.0, lb_theme.border)
                    .child(super::render::render_loading_placeholder(cx, key, &lb_theme))
            }
            super::web_queue::AcquireStatus::Active { attempt } => {
                let dispatch_style = super::web_queue::style_for_attempt(lb_theme.style, attempt);
                match rune_mermaid::try_render_drawing(trimmed, &dispatch_style, hover, lb_theme.accent) {
                    Ok(drawing) => {
                        let size = drawing.size;
                        let el = drawing.el;
                        super::web_queue::complete(
                            store,
                            job_key,
                            super::web_queue::SettledDiagram::Drawing {
                                el: el.clone(),
                                size,
                            },
                        );
                        framed_ok(el, size[1])
                    }
                    Err(rune_mermaid::MermaidError::ModuleUnavailable) => {
                        col()
                            .padding(24.0)
                            .min_w(220.0)
                            .radius(ant.border_radius_lg)
                            .fill(lb_theme.style.surface)
                            .border(1.0, lb_theme.border)
                            .child(super::render::render_loading_placeholder(cx, key, &lb_theme))
                    }
                    Err(err) => {
                        if super::web_queue::complete(
                            store,
                            job_key,
                            super::web_queue::SettledDiagram::Error(err.clone()),
                        ) {
                            col()
                                .padding(24.0)
                                .min_w(220.0)
                                .radius(ant.border_radius_lg)
                                .fill(lb_theme.style.surface)
                                .border(1.0, lb_theme.border)
                                .child(super::render::render_loading_placeholder(cx, key, &lb_theme))
                        } else {
                            error_card(err)
                        }
                    }
                }
            }
        }
    };
    #[cfg(not(target_arch = "wasm32"))]
    let diagram_card = match rune_mermaid::try_render_drawing(trimmed, &lb_theme.style, hover, lb_theme.accent) {
        Ok(drawing) => framed_ok(drawing.el, drawing.size[1]),
        Err(err) => error_card(err),
    };

    let tf_anim = if ant.motion {
        Anim::from(Curve::tween(0.20, Easing::cubic(0.0, 0.0, 0.2, 1.0)))
    } else {
        Anim::INSTANT
    };
    let stage_node = el()
        .key(format!("{key}/lightbox-stage"))
        .offset(pan[0], pan[1])
        .offset_motion(tf_anim)
        .scale(zoom)
        .scale_motion(tf_anim)
        .cursor(Cursor::Grab)
        .on_drag_handler(pan_drag)
        .on_double_press(dbl_zoom_h)
        .child(diagram_card);

    let toolbar_btn = |id: &str,
                       lbl: &str,
                       glyph: IconSource,
                       tint: Option<Color>,
                       disabled: bool,
                       handler: Option<TxHandler>| {
        let fg = tint.unwrap_or(rgba(255, 255, 255, if disabled { 0.30 } else { 0.85 }));
        let mut ic = AntIcon::new(glyph).size(16.0).color(fg);
        if !disabled && tint.is_none() {
            ic = ic.group_color(Color::WHITE);
        }
        let mut btn = el()
            .key(format!("{key}/lb-{id}"))
            .role("button")
            .label(lbl.to_owned())
            .size(36.0, 36.0)
            .radius(18.0)
            .center()
            .focusable(!disabled)
            .keyboard_focus_only()
            .press_on_return()
            .child(ic.build(cx));
        if disabled {
            btn.disabled(true).cursor(Cursor::NotAllowed)
        } else {
            btn = btn
                .hover_group_pointer()
                .hover_fill(rgba(255, 255, 255, 0.14))
                .cursor(Cursor::Pointer);
            if let Some(h) = handler {
                btn = btn.on_press(h);
            }
            btn
        }
    };

    let src_hash = super::render::hash_str(trimmed);
    let is_copied = args.state.copied_hash == Some(src_hash);
    let copy_src_h = copy_text_handler(
        cx,
        key,
        trimmed.to_owned(),
        src_hash,
        args.on_copy.clone(),
    );
    let copy_svg_h = copy_svg_handler(cx, key, 0, trimmed.to_owned(), lb_theme.style, Hover::Off);
    let export_svg_h = export_svg_handler(
        cx,
        key,
        0,
        trimmed.to_owned(),
        args.file_name.map(str::to_owned),
        lb_theme.style,
        args.on_export_svg.clone(),
    );

    let zoom_pct = format!("{}%", (zoom * 100.0).round() as i32);
    let toolbar = row()
        .key(format!("{key}/lightbox-toolbar"))
        .px(12.0)
        .py(4.0)
        .gap(4.0)
        .center_y()
        .radius(999.0)
        .fill(rgba(20, 20, 24, 0.78))
        .border(1.0, rgba(255, 255, 255, 0.14))
        .child(toolbar_btn(
            "zout",
            &loc.zoom_out,
            (&core_icons::ZOOM_OUT).into(),
            None,
            zoom <= MIN_ZOOM + 1e-3,
            Some(zoom_out_h),
        ))
        .child(
            el().px(6.0).min_w(52.0).center().child(
                text(zoom_pct)
                    .font(ant.font_tabular((ant.font_size - 1.0).max(12.0)))
                    .color(rgba(255, 255, 255, 0.90)),
            ),
        )
        .child(toolbar_btn(
            "zin",
            &loc.zoom_in,
            (&core_icons::ZOOM_IN).into(),
            None,
            zoom >= MAX_ZOOM - 1e-3,
            Some(zoom_in_h),
        ))
        .child(toolbar_btn(
            "reset",
            &loc.reset_zoom,
            (&core_icons::RELOAD).into(),
            None,
            false,
            Some(reset_h),
        ))
        .child(el().w(1.0).h(18.0).fill(rgba(255, 255, 255, 0.18)))
        .child(toolbar_btn(
            "copy",
            if is_copied { &loc.copied } else { &loc.copy_code },
            if is_copied {
                (&core_icons::CHECK).into()
            } else {
                (&core_icons::COPY).into()
            },
            is_copied.then_some(ant.success.base),
            false,
            Some(copy_src_h),
        ))
        .child(toolbar_btn(
            "copy-svg",
            &loc.copy_svg,
            (&core_icons::CODE).into(),
            None,
            false,
            Some(copy_svg_h),
        ))
        .child(toolbar_btn(
            "export-svg",
            &loc.export_svg,
            (&core_icons::DOWNLOAD).into(),
            None,
            false,
            Some(export_svg_h),
        ));
    let toolbar = args
        .parts
        .apply_part(MermaidPart::LightboxToolbar, toolbar, ant);

    let footer = col()
        .pin(Some(0.0), None, Some(0.0), Some(24.0))
        .items_center()
        .gap(8.0)
        .child(toolbar)
        .child(
            el().px(10.0)
                .py(3.0)
                .radius(999.0)
                .fill(rgba(20, 20, 24, 0.56))
                .child(
                    text(loc.lightbox_hint.clone())
                        .font(ant.font_sm())
                        .color(rgba(255, 255, 255, 0.88)),
                ),
        );

    let close_btn = el()
        .key(format!("{key}/lightbox-close"))
        .role("button")
        .label(loc.close_preview.clone())
        .pin(None, Some(16.0), Some(16.0), None)
        .size(40.0, 40.0)
        .radius(20.0)
        .fill(rgba(20, 20, 24, 0.56))
        .border(1.0, rgba(255, 255, 255, 0.16))
        .hover_group_pointer()
        .hover_fill(rgba(20, 20, 24, 0.78))
        .center()
        .cursor(Cursor::Pointer)
        .focusable(true)
        .keyboard_focus_only()
        .press_on_return()
        .on_press(close_h.clone())
        .child(
            AntIcon::new(&core_icons::CLOSE)
                .size(16.0)
                .color(rgba(255, 255, 255, 0.88))
                .build(cx),
        );

    let st_vp = store.clone();
    let sc_vp = scope.clone();
    let vp_k = vp_key;
    let st_w = store.clone();
    let sc_w = scope;
    let k_w = key.to_owned();

    let top_inset = cx.titlebar_top_inset();
    let mut modal = col()
        .key(format!("{key}/lightbox"))
        .role("dialog")
        .label(format!(
            "{} preview",
            args.file_name.unwrap_or(loc.default_title.as_str())
        ))
        .pin(Some(0.0), Some(top_inset), Some(0.0), Some(0.0))
        .paint_order(10)
        .fill(ant.color_bg_mask)
        .center()
        .focus_return(args.trigger_key.to_owned())
        .on_layout_any(move |rect, tx| {
            let w = rect[2].max(0.0);
            let h = rect[3].max(0.0);
            if w > 1.0 && h > 1.0 {
                let prev = st_vp
                    .get::<MermaidLightboxViewport>(&sc_vp, &vp_k)
                    .map(|v| v.0);
                if prev.is_none_or(|p| (p[0] - w).abs() > 2.0 || (p[1] - h).abs() > 2.0) {
                    st_vp.set(&sc_vp, &vp_k, MermaidLightboxViewport([w, h]));
                    return;
                }
            }
            tx.live_only();
        })
        .child(rune_headless::scrim_handler(format!("{key}/lightbox-scrim"), close_h.clone()).a11y_hidden())
        .on_wheel_handler(rune::WheelHandler::from_erased(move |_, ev, tx| {
            if !ev.dy.is_finite() || ev.dy.abs() < 1e-4 {
                return false;
            }
            let ratio = if ev.dy > 0.0 { 1.0 / 1.15 } else { 1.15 };
            tx.instant();
            st_w.update(&sc_w, &k_w, MermaidUiState::default, |s| {
                s.zoom = (s.zoom * ratio).clamp(MIN_ZOOM, MAX_ZOOM);
                if s.zoom <= 1.0 + 1e-3 {
                    s.pan = [0.0, 0.0];
                }
            });
            true
        }))
        .child(stage_node)
        .child(footer)
        .child(close_btn);

    if ant.motion {
        let m_anim = Anim::from(Curve::tween(0.24, Easing::cubic(0.0, 0.0, 0.2, 1.0)));
        modal = modal
            .transition(Transition::opacity())
            .transition_motion(m_anim, m_anim);
    } else {
        modal = modal
            .transition(Transition::none())
            .transition_motion(Anim::INSTANT, Anim::INSTANT);
    }

    let modal = modal
        .modal_handler(false, close_h.clone())
        .on_escape_handler(close_h);

    args.parts.apply_part(MermaidPart::Lightbox, modal, ant)
}
