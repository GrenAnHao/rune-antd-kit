//! Peripheral canvas chrome (`<Background />`, `<MiniMap />`,
//! `<Controls />`, `<NodeToolbar />`, `<NodeResizer />`, and shared helpers).

use std::collections::HashMap;
use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::core_icons;
use antd_primitives::icons::AntIcon;
use antd_primitives::primitives::PartModifiers;
use antd_primitives::theme_ext::AntThemeExt;
use antd_tokens::alpha_over;
use antd_tokens::theme::AntTheme;
use antd_tokens::types::{contrast_ratio, hex, mix};
use rune::{
    Color, Cursor, Drag, DragHandler, El, Icon, LineCap, Phase, Shape, TextStyle, TxHandler,
    WheelEvent, WheelHandler, canvas_with, col, el, row, text,
};

use super::canvas::{MinimapDragState, NodeGraphPart, NodeGraphUiState};
use super::custom::MinimapNodeColorFn;
use super::layout::{
    GROUP_HEADER_PAD_TOP, GROUP_PAD_BOTTOM, GROUP_PAD_X, GraphLayoutKind, auto_layout_document,
    find_non_overlapping_pos, push_apart_siblings_from_group, refit_group_containers,
};
use super::model::{
    BackgroundVariant, FitViewportInsets, GraphDocument, GraphSelection, GraphViewport,
    HANDLE_HIT_WORLD, LayoutDirection, NodeKind, clamp_viewport_pan,
    compute_fit_viewport_with_insets, snap_to_grid,
};
use crate::locale::NodeGraphLocale;

/// Computes smooth auto-pan delta `[dx, dy]` per ~16ms tick when pointer sits within `36px`
/// of any canvas edge. Returns `[0.0, 0.0]` when strictly inside the safe interior.
pub(crate) fn compute_auto_pan_delta(local_pt: [f32; 2], canvas_size: (f32, f32)) -> [f32; 2] {
    const MARGIN: f32 = 36.0;
    const MAX_STEP: f32 = 12.0;
    let cw = canvas_size.0.max(120.0);
    let ch = canvas_size.1.max(120.0);
    let mut dx = 0.0_f32;
    let mut dy = 0.0_f32;
    if local_pt[0] < MARGIN {
        let t = ((MARGIN - local_pt[0]) / MARGIN).clamp(0.0, 1.0);
        dx = MAX_STEP * (0.25 + 0.75 * t);
    } else if local_pt[0] > cw - MARGIN {
        let t = ((local_pt[0] - (cw - MARGIN)) / MARGIN).clamp(0.0, 1.0);
        dx = -MAX_STEP * (0.25 + 0.75 * t);
    }
    if local_pt[1] < MARGIN {
        let t = ((MARGIN - local_pt[1]) / MARGIN).clamp(0.0, 1.0);
        dy = MAX_STEP * (0.25 + 0.75 * t);
    } else if local_pt[1] > ch - MARGIN {
        let t = ((local_pt[1] - (ch - MARGIN)) / MARGIN).clamp(0.0, 1.0);
        dy = -MAX_STEP * (0.25 + 0.75 * t);
    }
    [dx, dy]
}

/// Computes safe canvas insets and overlay keep-out rectangles for `<Controls />`, `<MiniMap />`,
/// and top-right `<Panel />`.
pub(crate) fn compute_canvas_fit_insets(
    canvas_w: f32,
    canvas_h: f32,
    show_controls: bool,
    show_minimap: bool,
    has_top_right_panel: bool,
) -> FitViewportInsets {
    let mut avoid_rects = Vec::with_capacity(3);
    if show_minimap {
        avoid_rects.push([
            (canvas_w - 178.0).max(0.0),
            (canvas_h - 126.0).max(0.0),
            178.0,
            126.0,
        ]);
    }
    if show_controls {
        avoid_rects.push([0.0, (canvas_h - 180.0).max(0.0), 54.0, 180.0]);
    }
    if has_top_right_panel {
        avoid_rects.push([(canvas_w - 200.0).max(0.0), 0.0, 200.0, 48.0]);
    }
    FitViewportInsets {
        top: 24.0,
        right: 24.0,
        bottom: 24.0,
        left: 24.0,
        avoid_rects,
    }
}

/// Ensures readable WCAG AA (`>= 4.5:1`) foreground contrast over an explicit opaque background.
pub(crate) fn ensure_aa(fg: Color, bg: Color, dark: bool) -> Color {
    if contrast_ratio(fg, bg) >= 4.5 {
        return fg;
    }
    let target = if dark { Color::WHITE } else { hex(0x141414) };
    for step in 1..=18 {
        let c = mix(target, fg, step as f32 * 0.055);
        if contrast_ratio(c, bg) >= 4.6 {
            return c;
        }
    }
    target
}

/// Paints the infinite zoom-synced `<Background />` (`Dots`, `Lines`, or `Cross`) in 1:1 local pixels.
pub(crate) fn paint_background(
    variant: BackgroundVariant,
    box_sz: [f32; 2],
    vp: GraphViewport,
    dark: bool,
) -> Shape {
    let cw = box_sz[0].max(1.0);
    let ch = box_sz[1].max(1.0);
    let step = (vp.grid_size * vp.zoom).clamp(10.0, 64.0);
    let off_x = vp.pan_x.rem_euclid(step);
    let off_y = vp.pan_y.rem_euclid(step);
    let mut shape = Shape::with_capacity(96);

    match variant {
        BackgroundVariant::Dots => {
            let dot_col = if dark {
                Color::WHITE.alpha(0.085)
            } else {
                Color::BLACK.alpha(0.11)
            };
            let dot = (2.0 * vp.zoom).clamp(1.5, 4.0);
            let half = dot * 0.5;
            let mut gx = off_x;
            while gx < cw {
                let mut gy = off_y;
                while gy < ch {
                    shape = shape.rect([gx - half, gy - half, dot, dot], dot_col);
                    gy += step;
                }
                gx += step;
            }
        }
        BackgroundVariant::Lines => {
            let line_col = if dark {
                Color::WHITE.alpha(0.065)
            } else {
                Color::BLACK.alpha(0.07)
            };
            let mut gx = off_x;
            while gx < cw {
                shape = shape.segment([gx, 0.0], [gx, ch], 1.0, LineCap::Butt, line_col);
                gx += step;
            }
            let mut gy = off_y;
            while gy < ch {
                shape = shape.segment([0.0, gy], [cw, gy], 1.0, LineCap::Butt, line_col);
                gy += step;
            }
        }
        BackgroundVariant::Cross => {
            let cross_col = if dark {
                Color::WHITE.alpha(0.11)
            } else {
                Color::BLACK.alpha(0.12)
            };
            let arm = (3.0 * vp.zoom).clamp(2.0, 6.0);
            let mut gx = off_x;
            while gx < cw {
                let mut gy = off_y;
                while gy < ch {
                    shape = shape.segment([gx - arm, gy], [gx + arm, gy], 1.0, LineCap::Butt, cross_col);
                    shape = shape.segment([gx, gy - arm], [gx, gy + arm], 1.0, LineCap::Butt, cross_col);
                    gy += step;
                }
                gx += step;
            }
        }
    }
    shape
}

/// Computes the world-to-minimap transform anchored on document bounds (with softly clamped
/// viewport expansion so dragging never feeds back into shrinking scale).
fn minimap_transform(
    doc: &GraphDocument,
    vp: GraphViewport,
    canvas_size: (f32, f32),
    mw: f32,
    mh: f32,
) -> (f32, f32, f32) {
    let Some([gx0, gy0, gw, gh]) = doc.world_bounds() else {
        return (0.0, 0.0, 0.1);
    };
    let g_pad = 80.0_f32;
    let gx1 = gx0 + gw;
    let gy1 = gy0 + gh;
    let span_x = gw.max(400.0);
    let span_y = gh.max(300.0);
    let vw0 = vp.screen_to_world([0.0, 0.0]);
    let vw1 = vp.screen_to_world([canvas_size.0.max(200.0), canvas_size.1.max(200.0)]);
    let min_x = (gx0 - g_pad).min(vw0[0].max(gx0 - span_x * 0.6));
    let min_y = (gy0 - g_pad).min(vw0[1].max(gy0 - span_y * 0.6));
    let max_x = (gx1 + g_pad).max(vw1[0].min(gx1 + span_x * 0.6));
    let max_y = (gy1 + g_pad).max(vw1[1].min(gy1 + span_y * 0.6));
    let bw = (max_x - min_x).max(1.0);
    let bh = (max_y - min_y).max(1.0);
    let scale = ((mw - 10.0) / bw).min((mh - 10.0) / bh).max(0.001);
    let ox = min_x - ((mw / scale) - bw) * 0.5;
    let oy = min_y - ((mh / scale) - bh) * 0.5;
    (ox, oy, scale)
}

/// Builds the interactive bottom-right `<MiniMap />` with frozen drag transform, clamped panning,
/// optional wheel zoom, and custom `node_color` callback.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_minimap(
    key: &str,
    theme: &AntTheme,
    panel_bg: Color,
    doc: &Rc<GraphDocument>,
    vp: GraphViewport,
    selection: &GraphSelection,
    canvas_size: (f32, f32),
    zoomable: bool,
    node_color: Option<&MinimapNodeColorFn>,
    store: antd_primitives::store::WidgetStore,
    scope: String,
    parts: &PartModifiers<NodeGraphPart>,
) -> El {
    const MW: f32 = 156.0;
    const MH: f32 = 104.0;
    let (ox, oy, scale) = minimap_transform(doc, vp, canvas_size, MW, MH);
    let doc_draw = Rc::clone(doc);
    let sel_draw = selection.clone();
    let primary = theme.primary.base;
    let dark = theme.dark;
    let nc_draw = node_color.cloned();
    let map_bg = if dark {
        hex(0x141A22)
    } else {
        hex(0xF0F3F7)
    };

    let v0_init = vp.screen_to_world([0.0, 0.0]);
    let v1_init = vp.screen_to_world([canvas_size.0.max(200.0), canvas_size.1.max(200.0)]);
    let ind_rect = [
        (v0_init[0] - ox) * scale,
        (v0_init[1] - oy) * scale,
        ((v1_init[0] - v0_init[0]) * scale).max(8.0),
        ((v1_init[1] - v0_init[1]) * scale).max(8.0),
    ];

    let map_canvas = canvas_with(move |_sz, _sc| {
        let mut shape = Shape::with_capacity(doc_draw.nodes.len() + 6);
        // SubFlow groups first
        for n in doc_draw.nodes.iter().filter(|n| n.is_group()) {
            if doc_draw.is_node_effectively_hidden(&n.id) {
                continue;
            }
            let [nx, ny, nw, nh] = n.rect_world();
            let rx = (nx - ox) * scale;
            let ry = (ny - oy) * scale;
            let rw = (nw * scale).max(6.0);
            let rh = (nh * scale).max(6.0);
            let is_sel = sel_draw.contains_node(&n.id);
            let col = nc_draw.as_ref().map_or(n.accent, |f| f(n, is_sel));
            shape = shape.rounded_rect([rx, ry, rw, rh], 2.0, col.alpha(0.18));
        }
        // Standard nodes
        for n in doc_draw.nodes.iter().filter(|n| !n.is_group()) {
            if doc_draw.is_node_effectively_hidden(&n.id) {
                continue;
            }
            let [nx, ny, nw, nh] = n.rect_world();
            let rx = (nx - ox) * scale;
            let ry = (ny - oy) * scale;
            let rw = (nw * scale).max(5.0);
            let rh = (nh * scale).max(4.0);
            let is_sel = sel_draw.contains_node(&n.id);
            let col = match &nc_draw {
                Some(f) => f(n, is_sel),
                None if is_sel => primary,
                None => n.accent,
            };
            shape = shape.rounded_rect([rx, ry, rw, rh], 1.5, col.alpha(0.88));
        }
        // Current viewport highlight box
        let [vx, vy, vw, vh] = ind_rect;
        let box_pts = vec![
            [vx, vy],
            [vx + vw, vy],
            [vx + vw, vy + vh],
            [vx, vy + vh],
        ];
        shape = shape.rounded_rect([vx, vy, vw, vh], 2.0, primary.alpha(0.10));
        shape = shape.stroke_with(box_pts, true, 1.4, LineCap::Round, primary);
        let _ = dark;
        shape
    })
    .size(MW, MH)
    .inert();

    let st_m = store.clone();
    let sc_m = scope.clone();
    let k_m = key.to_owned();
    let doc_m = Rc::clone(doc);

    let mut mini = el()
        .key(format!("{key}/minimap"))
        .role("region")
        .label("MiniMap")
        .pin(None, None, Some(12.0), Some(12.0))
        .size(MW, MH)
        .radius(theme.border_radius)
        .fill(alpha_over(map_bg.alpha(0.95), panel_bg))
        .border(1.0, theme.color_border)
        .clip_rounded(theme.border_radius)
        .cursor(Cursor::Pointer)
        .on_drag_handler(DragHandler::from_erased(move |_, d: &mut Drag, _| {
            if d.cancelled() {
                st_m.update(&sc_m, &k_m, NodeGraphUiState::default, |u| {
                    if let Some(md) = u.minimap_drag.take() {
                        u.viewport.pan_x = md.orig_pan.0;
                        u.viewport.pan_y = md.orig_pan.1;
                    }
                });
                return;
            }
            match d.phase {
                Phase::Down => {
                    st_m.update(&sc_m, &k_m, NodeGraphUiState::default, |u| {
                        let orig_pan = (u.viewport.pan_x, u.viewport.pan_y);
                        let inside_box = d.start_x >= ind_rect[0] - 4.0
                            && d.start_x <= ind_rect[0] + ind_rect[2] + 4.0
                            && d.start_y >= ind_rect[1] - 4.0
                            && d.start_y <= ind_rect[1] + ind_rect[3] + 4.0;
                        let start_pan = if inside_box {
                            orig_pan
                        } else {
                            let wx = ox + d.start_x.clamp(0.0, MW) / scale;
                            let wy = oy + d.start_y.clamp(0.0, MH) / scale;
                            let cw = u.canvas_size.0.max(200.0);
                            let ch = u.canvas_size.1.max(200.0);
                            let centered = GraphViewport {
                                pan_x: cw * 0.5 - wx * u.viewport.zoom,
                                pan_y: ch * 0.5 - wy * u.viewport.zoom,
                                ..u.viewport
                            };
                            let clamped = clamp_viewport_pan(&doc_m, cw, ch, centered);
                            u.viewport = clamped;
                            (clamped.pan_x, clamped.pan_y)
                        };
                        u.minimap_drag = Some(MinimapDragState {
                            orig_pan,
                            start_pan,
                            start_scale: scale,
                            zoom: u.viewport.zoom,
                        });
                    });
                }
                Phase::Move => {
                    st_m.update(&sc_m, &k_m, NodeGraphUiState::default, |u| {
                        let Some(md) = u.minimap_drag else {
                            return;
                        };
                        let cw = u.canvas_size.0.max(200.0);
                        let ch = u.canvas_size.1.max(200.0);
                        let d_wx = d.dx / md.start_scale.max(0.001);
                        let d_wy = d.dy / md.start_scale.max(0.001);
                        let next_vp = GraphViewport {
                            pan_x: md.start_pan.0 - d_wx * md.zoom,
                            pan_y: md.start_pan.1 - d_wy * md.zoom,
                            ..u.viewport
                        };
                        u.viewport = clamp_viewport_pan(&doc_m, cw, ch, next_vp);
                    });
                }
                Phase::Up => {
                    st_m.update(&sc_m, &k_m, NodeGraphUiState::default, |u| {
                        let md = u.minimap_drag.take();
                        if d.dx.abs() < 2.0 && d.dy.abs() < 2.0 {
                            let s = md.map_or(scale, |m| m.start_scale);
                            let wx = ox + d.x.clamp(0.0, MW) / s.max(0.001);
                            let wy = oy + d.y.clamp(0.0, MH) / s.max(0.001);
                            let cw = u.canvas_size.0.max(200.0);
                            let ch = u.canvas_size.1.max(200.0);
                            let centered = GraphViewport {
                                pan_x: cw * 0.5 - wx * u.viewport.zoom,
                                pan_y: ch * 0.5 - wy * u.viewport.zoom,
                                ..u.viewport
                            };
                            u.viewport = clamp_viewport_pan(&doc_m, cw, ch, centered);
                        }
                    });
                }
            }
        }))
        .child(map_canvas);

    if zoomable {
        let (st_wh, sc_wh, k_wh, doc_wh) = (store, scope, key.to_owned(), Rc::clone(doc));
        mini = mini.on_wheel_handler(WheelHandler::from_erased(move |_, ev: WheelEvent, tx| {
            if ev.dy.is_finite() && ev.dy.abs() > 1e-4 {
                let steps = ev
                    .ticks
                    .filter(|t| t.is_finite() && t.abs() > 1e-4)
                    .unwrap_or_else(|| {
                        if ev.dy.abs() >= 40.0 {
                            ev.dy / 120.0
                        } else {
                            ev.dy / 60.0
                        }
                    })
                    .clamp(-3.0, 3.0);
                let factor = 1.15_f32.powf(steps);
                st_wh.update(&sc_wh, &k_wh, NodeGraphUiState::default, |u| {
                    let center = [u.canvas_size.0 * 0.5, u.canvas_size.1 * 0.5];
                    let zoomed = u.viewport.zoom_at_screen_point(center, u.viewport.zoom * factor);
                    u.viewport = clamp_viewport_pan(&doc_wh, u.canvas_size.0, u.canvas_size.1, zoomed);
                });
                tx.instant();
                true
            } else {
                false
            }
        }));
    }

    let mini = theme.apply_shadow(mini, &theme.box_shadow_secondary);
    parts.apply_part(NodeGraphPart::MiniMap, mini, theme)
}

/// Builds the compact vertical bottom-left `<Controls />` stack with unified monochrome SVG icons.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_controls(
    key: &str,
    cx: &UiCtx,
    loc: &NodeGraphLocale,
    panel_bg: Color,
    doc: &Rc<GraphDocument>,
    canvas_h: f32,
    locked: bool,
    layout_dir: LayoutDirection,
    show_minimap: bool,
    has_top_right_panel: bool,
    is_ctrl: bool,
    on_change: Option<super::canvas::GraphDocumentChangeFn>,
    store: antd_primitives::store::WidgetStore,
    scope: String,
    parts: &PartModifiers<NodeGraphPart>,
) -> El {
    let theme = cx.theme();
    let icon_btn = |sub_key: &str,
                    icon: &'static Icon,
                    rotate_deg: Option<f32>,
                    lbl: &str,
                    active: bool,
                    handler: TxHandler| {
        let fill = if active { theme.primary.bg } else { panel_bg };
        let fg = if active {
            ensure_aa(theme.primary.base, fill, theme.dark)
        } else {
            ensure_aa(theme.color_text, fill, theme.dark)
        };
        let mut ic = AntIcon::new(icon).size(14.0).color(fg);
        if let Some(deg) = rotate_deg {
            ic = ic.rotate(deg);
        }
        el().key(format!("{key}/controls-{sub_key}"))
            .role("button")
            .label(lbl.to_owned())
            .size(28.0, 28.0)
            .radius(theme.border_radius_xs)
            .fill(fill)
            .hover_fill(theme.color_bg_text_hover)
            .cursor(Cursor::Pointer)
            .focusable(true)
            .keyboard_focus_only()
            .press_on_return()
            .center()
            .on_press(handler)
            .child(ic.build(cx))
    };

    let (st1, sc1, k1) = (store.clone(), scope.clone(), key.to_owned());
    let (st2, sc2, k2) = (store.clone(), scope.clone(), key.to_owned());
    let (st3, sc3, k3) = (store.clone(), scope.clone(), key.to_owned());
    let (st4, sc4, k4) = (store.clone(), scope.clone(), key.to_owned());
    let (st5, sc5, k5) = (store, scope, key.to_owned());
    let doc_fit = Rc::clone(doc);
    let doc_lay = Rc::clone(doc);

    let next_dir = match layout_dir {
        LayoutDirection::LeftToRight => LayoutDirection::TopToBottom,
        LayoutDirection::TopToBottom => LayoutDirection::LeftToRight,
    };
    let layout_rot = if layout_dir == LayoutDirection::LeftToRight {
        Some(90.0)
    } else {
        None
    };
    let layout_label = if next_dir == LayoutDirection::LeftToRight {
        &loc.layout_lr
    } else {
        &loc.layout_tb
    };
    let lock_icon = if locked {
        &core_icons::LOCK
    } else {
        &core_icons::UNLOCK
    };
    let lock_label = if locked {
        &loc.unlock_canvas
    } else {
        &loc.lock_canvas
    };

    let doc_zi = Rc::clone(doc);
    let doc_zo = Rc::clone(doc);
    let bar = col()
        .key(format!("{key}/controls"))
        .pin(Some(12.0), None, None, Some(12.0))
        .padding(2.0)
        .gap(2.0)
        .fill(panel_bg)
        .radius(theme.border_radius)
        .border(1.0, theme.color_border)
        .child(icon_btn(
            "zoom-in",
            &core_icons::PLUS,
            None,
            &loc.zoom_in,
            false,
            TxHandler::from_erased(move |_, tx| {
                st1.update(&sc1, &k1, NodeGraphUiState::default, |u| {
                    let c = [u.canvas_size.0 * 0.5, canvas_h * 0.5];
                    let zoomed = u.viewport.zoom_at_screen_point(c, u.viewport.zoom * 1.18);
                    u.viewport = clamp_viewport_pan(&doc_zi, u.canvas_size.0, canvas_h, zoomed);
                });
                tx.instant();
            }),
        ))
        .child(icon_btn(
            "zoom-out",
            &core_icons::MINUS,
            None,
            &loc.zoom_out,
            false,
            TxHandler::from_erased(move |_, tx| {
                st2.update(&sc2, &k2, NodeGraphUiState::default, |u| {
                    let c = [u.canvas_size.0 * 0.5, canvas_h * 0.5];
                    let zoomed = u.viewport.zoom_at_screen_point(c, u.viewport.zoom / 1.18);
                    u.viewport = clamp_viewport_pan(&doc_zo, u.canvas_size.0, canvas_h, zoomed);
                });
                tx.instant();
            }),
        ))
        .child(icon_btn(
            "fit",
            &core_icons::EXPAND,
            None,
            &loc.zoom_fit,
            false,
            TxHandler::from_erased(move |_, tx| {
                st3.update(&sc3, &k3, NodeGraphUiState::default, |u| {
                    let insets = compute_canvas_fit_insets(
                        u.canvas_size.0,
                        canvas_h,
                        true,
                        show_minimap,
                        has_top_right_panel,
                    );
                    u.viewport = compute_fit_viewport_with_insets(
                        &doc_fit,
                        u.canvas_size.0,
                        canvas_h,
                        u.viewport,
                        &insets,
                    );
                });
                tx.instant();
            }),
        ))
        .child(el().w_full().h(1.0).fill(theme.color_split))
        .child(icon_btn(
            "lock",
            lock_icon,
            None,
            lock_label,
            locked,
            TxHandler::from_erased(move |_, _| {
                st4.update(&sc4, &k4, NodeGraphUiState::default, |u| {
                    u.locked = !u.locked;
                });
            }),
        ))
        .child(icon_btn(
            "layout",
            &core_icons::SWAP,
            layout_rot,
            layout_label,
            false,
            TxHandler::from_erased(move |sa, tx| {
                if locked {
                    return;
                }
                let mut next = (*doc_lay).clone();
                auto_layout_document(&mut next, next_dir);
                let next_rc = Rc::new(next.clone());
                st5.update(&sc5, &k5, NodeGraphUiState::default, |u| {
                    let prev_sel = u.selection.clone();
                    u.history.push_rc_with_selection(Rc::clone(&doc_lay), prev_sel);
                    u.layout_dir = next_dir;
                    u.layout_kind = if next_dir == LayoutDirection::LeftToRight {
                        GraphLayoutKind::LayeredLR
                    } else {
                        GraphLayoutKind::LayeredTB
                    };
                    if !is_ctrl {
                        u.doc = Some(next_rc);
                    }
                    let insets = compute_canvas_fit_insets(
                        u.canvas_size.0,
                        canvas_h,
                        true,
                        show_minimap,
                        has_top_right_panel,
                    );
                    u.viewport = compute_fit_viewport_with_insets(
                        &next,
                        u.canvas_size.0,
                        canvas_h,
                        u.viewport,
                        &insets,
                    );
                });
                if let Some(f) = &on_change {
                    f(sa, next, tx);
                }
            }),
        ));

    let bar = theme.apply_shadow(bar, &theme.box_shadow_secondary);
    parts.apply_part(NodeGraphPart::Controls, bar, theme)
}

/// Computes the screen-space bounding box covering all selected nodes.
pub(crate) fn selected_nodes_screen_bbox(
    doc: &GraphDocument,
    sel_nodes: &[String],
    vp: GraphViewport,
) -> Option<[f32; 4]> {
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    let mut any = false;
    for n in &doc.nodes {
        if sel_nodes.iter().any(|id| id == &n.id) {
            any = true;
            let p0 = vp.world_to_screen([n.x, n.y]);
            let p1 = vp.world_to_screen([n.x + n.width(), n.y + n.height()]);
            min_x = min_x.min(p0[0]);
            min_y = min_y.min(p0[1]);
            max_x = max_x.max(p1[0]);
            max_y = max_y.max(p1[1]);
        }
    }
    any.then_some([min_x, min_y, max_x - min_x, max_y - min_y])
}

/// Duplicates selected nodes (and internal edges between them) into a non-overlapping visible
/// position preserving relative layout offsets.
pub(crate) fn duplicate_selection(
    doc: &GraphDocument,
    sel_nodes: &[String],
    vp: GraphViewport,
    canvas_size: [f32; 2],
    seq_start: &mut usize,
) -> (GraphDocument, Vec<String>) {
    let mut next = doc.clone();
    let targets = next.descendant_node_ids(sel_nodes);
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for n in &doc.nodes {
        if targets.contains(&n.id) {
            min_x = min_x.min(n.x);
            min_y = min_y.min(n.y);
            max_x = max_x.max(n.x + n.width());
            max_y = max_y.max(n.y + n.height());
        }
    }
    let (dx, dy) = if min_x.is_finite() {
        let bw = (max_x - min_x).max(140.0);
        let bh = (max_y - min_y).max(84.0);
        let dest = find_non_overlapping_pos(
            doc,
            vp,
            canvas_size,
            bw,
            bh,
            Some([min_x + 48.0, min_y + 48.0]),
        );
        (dest[0] - min_x, dest[1] - min_y)
    } else {
        (40.0, 40.0)
    };
    let mut id_map: HashMap<String, String> = HashMap::new();
    let mut new_ids: Vec<String> = Vec::new();
    for tid in &targets {
        let new_id = format!("copy-{}", *seq_start);
        *seq_start += 1;
        id_map.insert(tid.clone(), new_id.clone());
        new_ids.push(new_id);
    }
    let clones: Vec<_> = doc
        .nodes
        .iter()
        .filter(|n| targets.contains(&n.id))
        .map(|n| {
            let mut c = n.clone();
            c.id = id_map[&n.id].clone();
            c.x += dx;
            c.y += dy;
            c.parent_id = n.parent_id.as_ref().and_then(|p| id_map.get(p).cloned());
            c
        })
        .collect();
    next.nodes.extend(clones);

    let new_edges: Vec<_> = doc
        .edges
        .iter()
        .filter(|e| id_map.contains_key(&e.from_node) && id_map.contains_key(&e.to_node))
        .map(|e| {
            let mut ce = e.clone();
            ce.id = format!("e-copy-{}", *seq_start);
            *seq_start += 1;
            ce.from_node = id_map[&e.from_node].clone();
            ce.to_node = id_map[&e.to_node].clone();
            ce
        })
        .collect();
    next.edges.extend(new_edges);
    (next, new_ids)
}

/// Groups selected top-level standard nodes into a new SubFlow container (pushing any overlapping
/// unselected siblings cleanly outside the new group bounds), or ungroups if a single group is
/// selected.
pub(crate) fn toggle_group_selection(
    doc: &GraphDocument,
    sel_nodes: &[String],
    group_title: &str,
    snap_grid: bool,
    grid_size: f32,
    seq_start: &mut usize,
) -> (GraphDocument, GraphSelection) {
    let mut next = doc.clone();
    if sel_nodes.len() == 1
        && let Some(g) = next.nodes.iter().find(|n| n.id == sel_nodes[0] && n.is_group())
    {
        let gid = g.id.clone();
        for ch in &mut next.nodes {
            if ch.parent_id.as_deref() == Some(gid.as_str()) {
                ch.parent_id = None;
            }
        }
        next.nodes.retain(|n| n.id != gid);
        return (next, GraphSelection::None);
    }

    let std_sel: Vec<String> = next
        .nodes
        .iter()
        .filter(|n| !n.is_group() && sel_nodes.iter().any(|id| id == &n.id))
        .map(|n| n.id.clone())
        .collect();
    if std_sel.is_empty() {
        return (next, GraphSelection::from_sets(sel_nodes.to_vec(), Vec::new()));
    }

    let gid = format!("grp-{}", *seq_start);
    *seq_start += 1;
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for n in &mut next.nodes {
        if std_sel.contains(&n.id) {
            n.parent_id = Some(gid.clone());
            min_x = min_x.min(n.x);
            min_y = min_y.min(n.y);
            max_x = max_x.max(n.x + n.width());
            max_y = max_y.max(n.y + n.height());
        }
    }
    let x0 = min_x - GROUP_PAD_X;
    let y0 = min_y - GROUP_HEADER_PAD_TOP;
    let x1 = max_x + GROUP_PAD_X;
    let y1 = max_y + GROUP_PAD_BOTTOM;
    next.nodes.insert(
        0,
        super::model::GraphNode {
            id: gid.clone(),
            title: group_title.to_owned(),
            subtitle: "SubFlow".into(),
            category: "SubFlow".into(),
            accent: hex(0x722ED1),
            status: super::model::NodeStatus::Idle,
            x: x0,
            y: y0,
            inputs: vec![],
            outputs: vec![],
            params: vec![],
            kind: NodeKind::Group,
            parent_id: None,
            width: Some((x1 - x0).max(220.0)),
            height: Some((y1 - y0).max(140.0)),
            ..super::model::GraphNode::default()
        },
    );
    refit_group_containers(&mut next);
    push_apart_siblings_from_group(&mut next, &gid, 32.0, snap_grid, grid_size);
    (next, GraphSelection::Node(gid))
}

/// Computes the screen-space `[x, y]` for `<NodeToolbar />`, flipping below the node whenever
/// top clearance is insufficient so it never covers the node header or ports.
pub(crate) fn compute_node_toolbar_pos(
    bbox: [f32; 4],
    canvas_w: f32,
    canvas_h: f32,
) -> [f32; 2] {
    const TB_W: f32 = 248.0;
    const TB_H: f32 = 28.0;
    let centered_x = (bbox[0] + bbox[2] * 0.5 - TB_W * 0.5).clamp(8.0, (canvas_w - TB_W - 8.0).max(8.0));
    let above_y = bbox[1] - (TB_H + 8.0);
    let below_y = bbox[1] + bbox[3] + 8.0;
    if above_y >= 8.0 {
        [centered_x, above_y]
    } else if below_y + TB_H <= canvas_h - 8.0 {
        [centered_x, below_y]
    } else if bbox[0] + bbox[2] + 8.0 + TB_W <= canvas_w - 8.0 {
        [bbox[0] + bbox[2] + 8.0, bbox[1].clamp(8.0, (canvas_h - TB_H - 8.0).max(8.0))]
    } else {
        [centered_x, (canvas_h - TB_H - 8.0).max(8.0)]
    }
}

/// Builds the floating `<NodeToolbar />` positioned above (or flipped below) the selected node(s).
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_node_toolbar(
    key: &str,
    theme: &AntTheme,
    loc: &NodeGraphLocale,
    panel_bg: Color,
    doc: &Rc<GraphDocument>,
    sel_nodes: &[String],
    bbox: [f32; 4],
    vp: GraphViewport,
    canvas_w: f32,
    canvas_h: f32,
    is_ctrl: bool,
    on_change: Option<super::canvas::GraphDocumentChangeFn>,
    store: antd_primitives::store::WidgetStore,
    scope: String,
    parts: &PartModifiers<NodeGraphPart>,
) -> El {
    let [tx_pos, ty_pos] = compute_node_toolbar_pos(bbox, canvas_w, canvas_h);
    let is_single_group = sel_nodes.len() == 1
        && doc.nodes.iter().any(|n| n.id == sel_nodes[0] && n.is_group());

    let pill_btn = |sub: &str, lbl: String, danger: bool, handler: TxHandler| {
        let fg = if danger {
            ensure_aa(theme.error.base, panel_bg, theme.dark)
        } else {
            ensure_aa(theme.color_text, panel_bg, theme.dark)
        };
        el().key(format!("{key}/node-toolbar-{sub}"))
            .role("button")
            .label(lbl.clone())
            .px(7.0)
            .h(22.0)
            .radius(theme.border_radius_xs)
            .fill(panel_bg)
            .hover_fill(theme.color_bg_text_hover)
            .cursor(Cursor::Pointer)
            .focusable(true)
            .keyboard_focus_only()
            .press_on_return()
            .center()
            .on_press(handler)
            .child(text(lbl).font(TextStyle::new(10.5, 500.0).lh(13.0)).color(fg))
    };

    let (st_dup, sc_dup, k_dup, doc_dup, cb_dup) = (store.clone(), scope.clone(), key.to_owned(), Rc::clone(doc), on_change.clone());
    let sel_dup = sel_nodes.to_vec();
    let (st_cyc, sc_cyc, k_cyc, doc_cyc, cb_cyc) = (store.clone(), scope.clone(), key.to_owned(), Rc::clone(doc), on_change.clone());
    let sel_cyc = sel_nodes.to_vec();
    let (st_grp, sc_grp, k_grp, doc_grp, cb_grp) = (store.clone(), scope.clone(), key.to_owned(), Rc::clone(doc), on_change.clone());
    let sel_grp = sel_nodes.to_vec();
    let grp_title = loc.group_title.clone();
    let (st_del, sc_del, k_del, doc_del, cb_del) = (store, scope, key.to_owned(), Rc::clone(doc), on_change);
    let sel_del = sel_nodes.to_vec();

    let bar = row()
        .key(format!("{key}/node-toolbar"))
        .pin(Some(tx_pos), Some(ty_pos), None, None)
        .padding(3.0)
        .gap(2.0)
        .fill(panel_bg)
        .radius(theme.border_radius)
        .border(1.0, theme.color_border)
        .center_y()
        .child(pill_btn(
            "duplicate",
            loc.duplicate.clone(),
            false,
            TxHandler::from_erased(move |sa, tx| {
                let mut seq = 1usize;
                st_dup.update(&sc_dup, &k_dup, NodeGraphUiState::default, |u| {
                    seq = u.next_node_seq;
                });
                let (next, new_ids) = duplicate_selection(
                    &doc_dup,
                    &sel_dup,
                    vp,
                    [canvas_w, canvas_h],
                    &mut seq,
                );
                let next_rc = Rc::new(next.clone());
                st_dup.update(&sc_dup, &k_dup, NodeGraphUiState::default, |u| {
                    let prev_sel = u.selection.clone();
                    u.history.push_rc_with_selection(Rc::clone(&doc_dup), prev_sel);
                    u.next_node_seq = seq;
                    if !is_ctrl {
                        u.doc = Some(next_rc);
                    }
                    u.selection = GraphSelection::from_sets(new_ids, Vec::new());
                });
                if let Some(f) = &cb_dup {
                    f(sa, next, tx);
                }
            }),
        ))
        .child(pill_btn(
            "status",
            loc.cycle_status.clone(),
            false,
            TxHandler::from_erased(move |sa, tx| {
                let mut next = (*doc_cyc).clone();
                for n in &mut next.nodes {
                    if sel_cyc.iter().any(|id| id == &n.id) {
                        n.status = n.status.next_cycle();
                    }
                }
                let next_rc = Rc::new(next.clone());
                st_cyc.update(&sc_cyc, &k_cyc, NodeGraphUiState::default, |u| {
                    let prev_sel = u.selection.clone();
                    u.history.push_rc_with_selection(Rc::clone(&doc_cyc), prev_sel);
                    if !is_ctrl {
                        u.doc = Some(next_rc);
                    }
                });
                if let Some(f) = &cb_cyc {
                    f(sa, next, tx);
                }
            }),
        ))
        .child(pill_btn(
            "group",
            if is_single_group {
                loc.ungroup.clone()
            } else {
                loc.group_selected.clone()
            },
            false,
            TxHandler::from_erased(move |sa, tx| {
                let mut seq = 1usize;
                st_grp.update(&sc_grp, &k_grp, NodeGraphUiState::default, |u| {
                    seq = u.next_node_seq;
                });
                let (next, next_sel) = toggle_group_selection(
                    &doc_grp,
                    &sel_grp,
                    &grp_title,
                    vp.snap_grid,
                    vp.grid_size,
                    &mut seq,
                );
                let next_rc = Rc::new(next.clone());
                st_grp.update(&sc_grp, &k_grp, NodeGraphUiState::default, |u| {
                    let prev_sel = u.selection.clone();
                    u.history.push_rc_with_selection(Rc::clone(&doc_grp), prev_sel);
                    u.next_node_seq = seq;
                    if !is_ctrl {
                        u.doc = Some(next_rc);
                    }
                    u.selection = next_sel;
                });
                if let Some(f) = &cb_grp {
                    f(sa, next, tx);
                }
            }),
        ))
        .child(pill_btn(
            "delete",
            loc.delete_selected.clone(),
            true,
            TxHandler::from_erased(move |sa, tx| {
                let mut next = (*doc_del).clone();
                let mut remove_ids = sel_del.clone();
                for gid in &sel_del {
                    for n in &mut next.nodes {
                        if n.parent_id.as_deref() == Some(gid.as_str()) {
                            n.parent_id = None;
                        }
                    }
                }
                remove_ids.sort();
                remove_ids.dedup();
                next.nodes.retain(|n| !remove_ids.contains(&n.id));
                next.edges
                    .retain(|e| !remove_ids.contains(&e.from_node) && !remove_ids.contains(&e.to_node));
                let next_rc = Rc::new(next.clone());
                st_del.update(&sc_del, &k_del, NodeGraphUiState::default, |u| {
                    let prev_sel = u.selection.clone();
                    u.history.push_rc_with_selection(Rc::clone(&doc_del), prev_sel);
                    if !is_ctrl {
                        u.doc = Some(next_rc);
                    }
                    u.selection = GraphSelection::None;
                });
                if let Some(f) = &cb_del {
                    f(sa, next, tx);
                }
            }),
        ));

    let bar = theme.apply_shadow(bar, &theme.box_shadow_secondary);
    parts.apply_part(NodeGraphPart::NodeToolbar, bar, theme)
}

/// Builds the 4 corner `<NodeResizer />` drag handles for a single selected node.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_node_resizer_handles(
    key: &str,
    theme: &AntTheme,
    doc: &Rc<GraphDocument>,
    node_id: &str,
    vp: GraphViewport,
    is_ctrl: bool,
    on_change: Option<super::canvas::GraphDocumentChangeFn>,
    store: antd_primitives::store::WidgetStore,
    scope: String,
) -> Vec<El> {
    let Some(node) = doc.nodes.iter().find(|n| n.id == node_id) else {
        return Vec::new();
    };
    let [nx, ny, nw, nh] = node.rect_world();
    let p0 = vp.world_to_screen([nx, ny]);
    let p1 = vp.world_to_screen([nx + nw, ny + nh]);
    let corners = [
        ("nw", p0[0], p0[1], Cursor::ResizeNwse, -1.0_f32, -1.0_f32),
        ("ne", p1[0], p0[1], Cursor::ResizeNesw, 1.0_f32, -1.0_f32),
        ("sw", p0[0], p1[1], Cursor::ResizeNesw, -1.0_f32, 1.0_f32),
        ("se", p1[0], p1[1], Cursor::ResizeNwse, 1.0_f32, 1.0_f32),
    ];

    let z = vp.zoom.clamp(0.25, 2.5);
    let vis_sz = (8.0 * z).clamp(5.0, 18.0);
    let vis_r = (2.0 * z).clamp(1.2, 4.5);
    let vis_border = (1.0 * z).clamp(0.75, 2.0);
    let hit_sz = (12.0 * z).clamp(10.0, 20.0).max(vis_sz + 2.0);
    let port_pts: Vec<[f32; 2]> = node
        .all_ports()
        .filter_map(|p| node.port_screen_pos_with_side(&p.id, vp).map(|(sp, _, _, _)| sp))
        .collect();
    let port_hit_r = (HANDLE_HIT_WORLD * z).max(16.0) * 0.5;

    let mut out = Vec::with_capacity(4);
    for (tag, sx, sy, cursor, sign_x, sign_y) in corners {
        let st_r = store.clone();
        let sc_r = scope.clone();
        let k_r = key.to_owned();
        let nid = node_id.to_owned();
        let doc_r = Rc::clone(doc);
        let cb_r = on_change.clone();
        let min_w = node.min_width();
        let min_h = node.min_height();
        let port_pts_c = port_pts.clone();
        let min_corner_dist = port_pts
            .iter()
            .map(|p| (sx - p[0]).hypot(sy - p[1]))
            .fold(f32::INFINITY, f32::min);
        // Yield any pointer-down inside a port handle's hit circle while keeping the corner's own
        // center draggable (even on compact nodes at low zoom).
        let yield_r = port_hit_r.min((min_corner_dist - 3.5).max(0.0));

        let h_el = el()
            .key(format!("{key}/resizer-{node_id}-{tag}"))
            .role("button")
            .label(format!("Resize {node_id} {tag}"))
            .pin(
                Some(sx - hit_sz * 0.5),
                Some(sy - hit_sz * 0.5),
                None,
                None,
            )
            .size(hit_sz, hit_sz)
            .cursor(cursor)
            .center()
            .on_drag_handler(DragHandler::from_erased(move |sa, d: &mut Drag, tx| {
                if d.cancelled() {
                    let prev_opt = st_r
                        .get::<NodeGraphUiState>(&sc_r, &k_r)
                        .and_then(|u| u.resize_start_doc.clone());
                    st_r.update(&sc_r, &k_r, NodeGraphUiState::default, |u| {
                        u.resize_start_doc = None;
                        u.resize_start_rect = None;
                        if let Some(prev) = &prev_opt
                            && !is_ctrl
                        {
                            u.doc = Some(prev.clone());
                        }
                    });
                    if let (Some(prev), Some(f)) = (prev_opt, &cb_r) {
                        f(sa, (*prev).clone(), tx);
                    }
                    return;
                }
                match d.phase {
                    Phase::Down => {
                        let down_sc = [sx - hit_sz * 0.5 + d.start_x, sy - hit_sz * 0.5 + d.start_y];
                        if port_pts_c
                            .iter()
                            .any(|p| (down_sc[0] - p[0]).hypot(down_sc[1] - p[1]) <= yield_r)
                        {
                            st_r.update(&sc_r, &k_r, NodeGraphUiState::default, |u| {
                                u.resize_start_doc = None;
                                u.resize_start_rect = None;
                            });
                            return;
                        }
                        st_r.update(&sc_r, &k_r, NodeGraphUiState::default, |u| {
                            u.resize_start_doc = Some(Rc::clone(&doc_r));
                            u.resize_start_rect = Some([nx, ny, nw, nh]);
                        });
                    }
                    Phase::Move | Phase::Up => {
                        let (base_rect, base_doc) = st_r
                            .get::<NodeGraphUiState>(&sc_r, &k_r)
                            .map(|u| (u.resize_start_rect, u.resize_start_doc.clone()))
                            .unwrap_or((None, None));
                        let Some(base_doc_rc) = base_doc else {
                            return;
                        };
                        let [bx, by, bw, bh] = base_rect.unwrap_or([nx, ny, nw, nh]);
                        let z = vp.zoom.max(0.25);
                        let dw = d.dx / z;
                        let dh = d.dy / z;
                        let (tx0, ty0, tw, th);
                        if sign_x > 0.0 {
                            tx0 = bx;
                            tw = snap_to_grid(bw + dw, vp.snap_grid, vp.grid_size).max(min_w);
                        } else {
                            let right = bx + bw;
                            let cand_x = snap_to_grid(bx + dw, vp.snap_grid, vp.grid_size)
                                .min(right - min_w);
                            tx0 = cand_x;
                            tw = right - cand_x;
                        }
                        if sign_y > 0.0 {
                            ty0 = by;
                            th = snap_to_grid(bh + dh, vp.snap_grid, vp.grid_size).max(min_h);
                        } else {
                            let bot = by + bh;
                            let cand_y = snap_to_grid(by + dh, vp.snap_grid, vp.grid_size)
                                .min(bot - min_h);
                            ty0 = cand_y;
                            th = bot - cand_y;
                        }
                        let mut next = (*base_doc_rc).clone();
                        if let Some(target) = next.nodes.iter_mut().find(|n| n.id == nid) {
                            target.x = tx0;
                            target.y = ty0;
                            target.width = Some(tw);
                            target.height = Some(th);
                        }
                        let next_rc = Rc::new(next.clone());
                        st_r.update(&sc_r, &k_r, NodeGraphUiState::default, |u| {
                            if !is_ctrl {
                                u.doc = Some(next_rc);
                            }
                            if d.phase == Phase::Up {
                                if *base_doc_rc != next {
                                    let prev_sel = u.selection.clone();
                                    u.history.push_rc_with_selection(base_doc_rc, prev_sel);
                                }
                                u.resize_start_doc = None;
                                u.resize_start_rect = None;
                            }
                        });
                        if let Some(f) = &cb_r {
                            f(sa, next, tx);
                        }
                    }
                }
            }))
                .child(
                    el().size(vis_sz, vis_sz)
                        .radius(vis_r)
                        .fill(theme.primary.base)
                        .border(vis_border, Color::WHITE),
                );
        out.push(h_el);
    }
    out
}
