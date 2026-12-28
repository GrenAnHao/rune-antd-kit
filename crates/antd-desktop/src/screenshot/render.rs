use rune::{
    Anim, Color, Cursor, Drag, DragHandler, El, Key, KeyHandler, Phase, StateAccess, Tx, TxHandler,
    el, row, text,
};

use antd_primitives::core_icons::{CHECK, CLOSE, COPY, SCISSOR};
use antd_primitives::context::UiCtx;
use antd_primitives::icons::AntIcon;
use antd_primitives::theme_ext::AntThemeExt;

use crate::locale::DesktopLocale;

use super::{CropRect, ScreenshotOverlay, ScreenshotPart};

#[derive(Clone, Copy, Debug)]
struct ScreenshotStoreState {
    open: bool,
    rect: Option<CropRect>,
    anchor_rect: Option<CropRect>,
    draw_origin: Option<(f32, f32)>,
    vp_w: f32,
    vp_h: f32,
}

#[derive(Clone, Copy, Debug)]
enum HandleDir {
    Nw,
    N,
    Ne,
    E,
    Se,
    S,
    Sw,
    W,
}

impl HandleDir {
    const ALL: [Self; 8] = [
        Self::Nw,
        Self::N,
        Self::Ne,
        Self::E,
        Self::Se,
        Self::S,
        Self::Sw,
        Self::W,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Nw => "nw",
            Self::N => "n",
            Self::Ne => "ne",
            Self::E => "e",
            Self::Se => "se",
            Self::S => "s",
            Self::Sw => "sw",
            Self::W => "w",
        }
    }

    fn cursor(self) -> Cursor {
        match self {
            Self::Nw | Self::Se => Cursor::ResizeNwse,
            Self::Ne | Self::Sw => Cursor::ResizeNesw,
            Self::N | Self::S => Cursor::ResizeNs,
            Self::E | Self::W => Cursor::ResizeEw,
        }
    }

    fn pos(self, r: CropRect) -> (f32, f32) {
        let mid_x = r.x + r.width * 0.5;
        let mid_y = r.y + r.height * 0.5;
        let (cx, cy) = match self {
            Self::Nw => (r.x, r.y),
            Self::N => (mid_x, r.y),
            Self::Ne => (r.x + r.width, r.y),
            Self::E => (r.x + r.width, mid_y),
            Self::Se => (r.x + r.width, r.y + r.height),
            Self::S => (mid_x, r.y + r.height),
            Self::Sw => (r.x, r.y + r.height),
            Self::W => (r.x, mid_y),
        };
        (cx - 6.0, cy - 6.0)
    }

    // Private resize-handle delta math clamping crop rect against min size and viewport bounds.
    #[allow(clippy::too_many_arguments)]
    fn apply_delta(self, orig: CropRect, dx: f32, dy: f32, min_w: f32, min_h: f32, vp_w: f32, vp_h: f32) -> CropRect {
        let mut left = orig.x;
        let mut right = orig.x + orig.width;
        let mut top = orig.y;
        let mut bottom = orig.y + orig.height;
        match self {
            Self::Nw => {
                left = (orig.x + dx).clamp(0.0, right - min_w);
                top = (orig.y + dy).clamp(0.0, bottom - min_h);
            }
            Self::N => top = (orig.y + dy).clamp(0.0, bottom - min_h),
            Self::Ne => {
                right = (orig.x + orig.width + dx).clamp(left + min_w, vp_w);
                top = (orig.y + dy).clamp(0.0, bottom - min_h);
            }
            Self::E => right = (orig.x + orig.width + dx).clamp(left + min_w, vp_w),
            Self::Se => {
                right = (orig.x + orig.width + dx).clamp(left + min_w, vp_w);
                bottom = (orig.y + orig.height + dy).clamp(top + min_h, vp_h);
            }
            Self::S => bottom = (orig.y + orig.height + dy).clamp(top + min_h, vp_h),
            Self::Sw => {
                left = (orig.x + dx).clamp(0.0, right - min_w);
                bottom = (orig.y + orig.height + dy).clamp(top + min_h, vp_h);
            }
            Self::W => left = (orig.x + dx).clamp(0.0, right - min_w),
        }
        CropRect {
            x: left,
            y: top,
            width: (right - left).max(min_w),
            height: (bottom - top).max(min_h),
        }
    }
}

fn state_key(key: &str) -> String {
    format!("{key}::screenshot")
}

fn close_overlay(
    mut sa: StateAccess<'_>,
    tx: &mut Tx,
    store: &antd_primitives::WidgetStore,
    scope: &str,
    st_key: &str,
    ctrl_open: Option<bool>,
    on_open: &Option<super::ScreenshotOpenFn>,
) {
    if let Some(st) = store.get::<ScreenshotStoreState>(scope, st_key) {
        if ctrl_open.is_none() {
            store.set(scope, st_key, ScreenshotStoreState { open: false, anchor_rect: None, draw_origin: None, ..st });
        } else {
            store.set(scope, st_key, ScreenshotStoreState { anchor_rect: None, draw_origin: None, ..st });
        }
    }
    if let Some(cb) = on_open {
        cb(sa.reborrow(), false, tx);
    }
}

pub(crate) fn build_screenshot_overlay(ss: ScreenshotOverlay, cx: &UiCtx) -> El {
    let store = cx.store().clone();
    let scope = cx.scope().to_owned();
    let st_key = state_key(&ss.key);

    let theme = cx.theme();
    let dl = cx.locale_ext::<DesktopLocale>();
    let sl = &dl.screenshot;
    let init_vp_w = theme.viewport_width.max(320.0);
    let init_vp_h = theme.viewport_height.max(240.0);
    let mut state = store.get_or_insert_with(&scope, &st_key, || ScreenshotStoreState {
        open: ss.default_open,
        rect: ss.default_selection,
        anchor_rect: None,
        draw_origin: None,
        vp_w: init_vp_w,
        vp_h: init_vp_h,
    });
    let is_open = ss.open.unwrap_or(state.open);
    if !is_open {
        if (state.vp_w - init_vp_w).abs() > 0.5 || (state.vp_h - init_vp_h).abs() > 0.5 {
            state.vp_w = init_vp_w;
            state.vp_h = init_vp_h;
            store.set(&scope, &st_key, state);
        }
        return el().key(format!("{}/stub", ss.key)).size(0.0, 0.0);
    }

    let vp_w = state.vp_w.max(320.0);
    let vp_h = state.vp_h.max(240.0);
    let (min_w, min_h) = ss.min_size;
    let cur_rect = ss.selection.unwrap_or(state.rect).filter(|r| !r.is_empty());
    let dim_color = Color::BLACK.alpha(ss.backdrop_opacity);

    let mut layer_children: Vec<El> = Vec::new();
    let ctrl_rect = ss.selection.is_some();
    let ctrl_open = ss.open;

    // Backdrop draw surface catches drags outside selection to draw a new crop rect.
    let (st_bg, sc_bg, sk_bg, cb_sel_bg) = (
        store.clone(),
        scope.clone(),
        st_key.clone(),
        ss.on_selection_change.clone(),
    );
    let bg_draw = el()
        .key(format!("{}/bg-draw", ss.key))
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .cursor(Cursor::Pointer)
        .on_drag_handler(DragHandler::from_erased(move |sa, d: &mut Drag, tx| {
            let Some(cur) = st_bg.get::<ScreenshotStoreState>(&sc_bg, &sk_bg) else { return };
            match d.phase {
                Phase::Down => {
                    st_bg.set(
                        &sc_bg,
                        &sk_bg,
                        ScreenshotStoreState {
                            anchor_rect: cur.rect,
                            draw_origin: Some((d.start_x, d.start_y)),
                            ..cur
                        },
                    );
                }
                Phase::Move => {
                    let Some((ox, oy)) = cur.draw_origin else { return };
                    let r = CropRect::from_points(ox, oy, d.x, d.y, vp_w, vp_h);
                    if !ctrl_rect {
                        st_bg.set(&sc_bg, &sk_bg, ScreenshotStoreState { rect: Some(r), ..cur });
                    }
                    if let Some(cb) = &cb_sel_bg {
                        cb(sa, Some(r), tx);
                    }
                }
                Phase::Up => {
                    if d.cancelled() {
                        let orig = cur.anchor_rect;
                        if !ctrl_rect {
                            st_bg.set(&sc_bg, &sk_bg, ScreenshotStoreState { rect: orig, anchor_rect: None, draw_origin: None, ..cur });
                        } else {
                            st_bg.set(&sc_bg, &sk_bg, ScreenshotStoreState { anchor_rect: None, draw_origin: None, ..cur });
                        }
                        if let Some(cb) = &cb_sel_bg {
                            cb(sa, orig, tx);
                        }
                    } else {
                        st_bg.set(&sc_bg, &sk_bg, ScreenshotStoreState { anchor_rect: None, draw_origin: None, ..cur });
                    }
                }
            }
        }));
    layer_children.push(bg_draw);

    if let Some(r) = cur_rect {
        let rx = r.x.clamp(0.0, vp_w);
        let ry = r.y.clamp(0.0, vp_h);
        let rw = r.width.clamp(1.0, (vp_w - rx).max(1.0));
        let rh = r.height.clamp(1.0, (vp_h - ry).max(1.0));
        let rb = CropRect { x: rx, y: ry, width: rw, height: rh };

        // 4-rect dimmed cutout mask around selection
        let dims = [
            ("dimmer-top", 0.0, 0.0, vp_w, ry),
            ("dimmer-bottom", 0.0, ry + rh, vp_w, (vp_h - (ry + rh)).max(0.0)),
            ("dimmer-left", 0.0, ry, rx, rh),
            ("dimmer-right", rx + rw, ry, (vp_w - (rx + rw)).max(0.0), rh),
        ];
        for (dk, dx, dy, dw, dh) in dims {
            if dw > 0.0 && dh > 0.0 {
                let d_el = el()
                    .key(format!("{}/{dk}", ss.key))
                    .pin(Some(dx), Some(dy), None, None)
                    .size(dw, dh)
                    .fill(dim_color)
                    .inert();
                layer_children.push(ss.parts.apply_part(ScreenshotPart::Dimmer, d_el, theme));
            }
        }

        // Movable selection frame
        let (st_mv, sc_mv, sk_mv, cb_sel_mv) = (
            store.clone(),
            scope.clone(),
            st_key.clone(),
            ss.on_selection_change.clone(),
        );
        let sel_box = el()
            .key(format!("{}/selection", ss.key))
            .pin(Some(rx), Some(ry), None, None)
            .size(rw, rh)
            .border(1.5, theme.primary.base)
            .frame_motion(Anim::INSTANT)
            .cursor(Cursor::Move)
            .on_drag_handler(DragHandler::from_erased(move |sa, d: &mut Drag, tx| {
                let Some(cur) = st_mv.get::<ScreenshotStoreState>(&sc_mv, &sk_mv) else { return };
                match d.phase {
                    Phase::Down => {
                        st_mv.set(&sc_mv, &sk_mv, ScreenshotStoreState { anchor_rect: Some(rb), ..cur });
                    }
                    Phase::Move => {
                        let Some(orig) = cur.anchor_rect else { return };
                        let next = CropRect {
                            x: (orig.x + d.dx).clamp(0.0, (vp_w - orig.width).max(0.0)),
                            y: (orig.y + d.dy).clamp(0.0, (vp_h - orig.height).max(0.0)),
                            width: orig.width,
                            height: orig.height,
                        };
                        if !ctrl_rect {
                            st_mv.set(&sc_mv, &sk_mv, ScreenshotStoreState { rect: Some(next), ..cur });
                        }
                        if let Some(cb) = &cb_sel_mv {
                            cb(sa, Some(next), tx);
                        }
                    }
                    Phase::Up => {
                        let orig = cur.anchor_rect;
                        if d.cancelled() {
                            if !ctrl_rect {
                                st_mv.set(&sc_mv, &sk_mv, ScreenshotStoreState { rect: orig, anchor_rect: None, ..cur });
                            } else {
                                st_mv.set(&sc_mv, &sk_mv, ScreenshotStoreState { anchor_rect: None, ..cur });
                            }
                            if let Some(cb) = &cb_sel_mv {
                                cb(sa, orig, tx);
                            }
                        } else {
                            st_mv.set(&sc_mv, &sk_mv, ScreenshotStoreState { anchor_rect: None, ..cur });
                        }
                    }
                }
            }));
        layer_children.push(ss.parts.apply_part(ScreenshotPart::SelectionBox, sel_box, theme));

        // 8 resize handles
        for dir in HandleDir::ALL {
            let (hx, hy) = dir.pos(rb);
            let (st_h, sc_h, sk_h, cb_sel_h) = (
                store.clone(),
                scope.clone(),
                st_key.clone(),
                ss.on_selection_change.clone(),
            );
            let handle = el()
                .key(format!("{}/handle-{}", ss.key, dir.name()))
                .pin(Some(hx), Some(hy), None, None)
                .size(12.0, 12.0)
                .center()
                .frame_motion(Anim::INSTANT)
                .cursor(dir.cursor())
                .child(
                    el()
                        .size(8.0, 8.0)
                        .fill(theme.primary.base)
                        .border(1.0, Color::WHITE)
                        .inert(),
                )
                .on_drag_handler(DragHandler::from_erased(move |sa, d: &mut Drag, tx| {
                    let Some(cur) = st_h.get::<ScreenshotStoreState>(&sc_h, &sk_h) else { return };
                    match d.phase {
                        Phase::Down => {
                            st_h.set(&sc_h, &sk_h, ScreenshotStoreState { anchor_rect: Some(rb), ..cur });
                        }
                        Phase::Move => {
                            let Some(orig) = cur.anchor_rect else { return };
                            let next = dir.apply_delta(orig, d.dx, d.dy, min_w, min_h, vp_w, vp_h);
                            if !ctrl_rect {
                                st_h.set(&sc_h, &sk_h, ScreenshotStoreState { rect: Some(next), ..cur });
                            }
                            if let Some(cb) = &cb_sel_h {
                                cb(sa, Some(next), tx);
                            }
                        }
                        Phase::Up => {
                            let orig = cur.anchor_rect;
                            if d.cancelled() {
                                if !ctrl_rect {
                                    st_h.set(&sc_h, &sk_h, ScreenshotStoreState { rect: orig, anchor_rect: None, ..cur });
                                } else {
                                    st_h.set(&sc_h, &sk_h, ScreenshotStoreState { anchor_rect: None, ..cur });
                                }
                                if let Some(cb) = &cb_sel_h {
                                    cb(sa, orig, tx);
                                }
                            } else {
                                st_h.set(&sc_h, &sk_h, ScreenshotStoreState { anchor_rect: None, ..cur });
                            }
                        }
                    }
                }));
            layer_children.push(ss.parts.apply_part(ScreenshotPart::Handle, handle, theme));
        }

        // Tabular W x H HUD above selection top-left (flips inside if close to top)
        let hud_y = if ry >= 28.0 { ry - 26.0 } else { ry + 6.0 };
        let hud_lbl = format!("{} × {}", rw.round() as i32, rh.round() as i32);
        let hud = el()
            .key(format!("{}/size-hud", ss.key))
            .role("status")
            .label(sl.size_aria.clone())
            .pin(Some(rx.clamp(4.0, (vp_w - 110.0).max(4.0))), Some(hud_y), None, None)
            .px(8.0)
            .py(3.0)
            .radius(theme.border_radius_sm)
            .fill(Color::BLACK.alpha(0.72))
            .inert()
            .child(text(hud_lbl).font(theme.font_tabular(theme.font_size_sm)).color(Color::WHITE));
        layer_children.push(ss.parts.apply_part(ScreenshotPart::SizeHud, hud, theme));

        // Localized toolbar anchored below bottom-right (flips above when near viewport bottom)
        let tb_y = if ry + rh + 42.0 <= vp_h { ry + rh + 8.0 } else { (ry - 38.0).max(8.0) };
        let tb_x = (rx + rw - 290.0).clamp(8.0, (vp_w - 298.0).max(8.0));
        let host = cx.host().clone();

        let action_btn = |id_suffix: &str, icon_spec: &'static rune::Icon, lbl: &str, primary: bool| {
            el()
                .key(format!("{}/{id_suffix}", ss.key))
                .role("button")
                .label(lbl.to_owned())
                .px(8.0)
                .py(4.0)
                .radius(theme.border_radius_sm)
                .fill(if primary { theme.primary.base } else { Color::TRANSPARENT })
                .hover_fill(if primary { theme.primary.hover } else { theme.color_fill_tertiary })
                .focusable(true)
                .keyboard_focus_only()
                .preserve_focus_on_press(true)
                .cursor(Cursor::Pointer)
                .child(
                    row()
                        .gap(4.0)
                        .items_center()
                        .child(
                            AntIcon::new(icon_spec)
                                .size(13.0)
                                .color(if primary { Color::WHITE } else { theme.color_text })
                                .build(cx),
                        )
                        .child(
                            text(lbl)
                                .font(theme.font_sm())
                                .color(if primary { Color::WHITE } else { theme.color_text }),
                        ),
                )
        };

        let (st_re, sc_re, sk_re, cb_sel_re) = (store.clone(), scope.clone(), st_key.clone(), ss.on_selection_change.clone());
        let btn_reselect = action_btn("reselect-btn", &SCISSOR, &sl.reselect, false).on_press(TxHandler::from_erased(move |sa, tx| {
            if let Some(cur) = st_re.get::<ScreenshotStoreState>(&sc_re, &sk_re)
                && !ctrl_rect {
                    st_re.set(&sc_re, &sk_re, ScreenshotStoreState { rect: None, anchor_rect: None, ..cur });
                }
            if let Some(cb) = &cb_sel_re {
                cb(sa, None, tx);
            }
        }));

        let (st_ca, sc_ca, sk_ca, cb_ca, cb_op_ca) = (
            store.clone(),
            scope.clone(),
            st_key.clone(),
            ss.on_cancel.clone(),
            ss.on_open_change.clone(),
        );
        let btn_cancel = action_btn("cancel-btn", &CLOSE, &sl.cancel, false).on_press(TxHandler::from_erased(move |mut sa, tx| {
            if let Some(cb) = &cb_ca {
                cb(sa.reborrow(), tx);
            }
            close_overlay(sa, tx, &st_ca, &sc_ca, &sk_ca, ctrl_open, &cb_op_ca);
        }));

        let (st_cp, sc_cp, sk_cp, cb_cp, cb_op_cp) = (
            store.clone(),
            scope.clone(),
            st_key.clone(),
            ss.on_copy.clone(),
            ss.on_open_change.clone(),
        );
        let host_cp = host;
        let btn_copy = action_btn("copy-btn", &COPY, &sl.copy, false).on_press(TxHandler::from_erased(move |mut sa, tx| {
            let clip_str = format!("{}x{}@({},{})", rb.width.round() as i32, rb.height.round() as i32, rb.x.round() as i32, rb.y.round() as i32);
            let _ = host_cp.write_clipboard_text(&clip_str);
            if let Some(cb) = &cb_cp {
                cb(sa.reborrow(), rb, tx);
            }
            close_overlay(sa, tx, &st_cp, &sc_cp, &sk_cp, ctrl_open, &cb_op_cp);
        }));

        let (st_ok, sc_ok, sk_ok, cb_ok, cb_op_ok) = (
            store.clone(),
            scope.clone(),
            st_key.clone(),
            ss.on_confirm.clone(),
            ss.on_open_change.clone(),
        );
        let btn_confirm = action_btn("confirm-btn", &CHECK, &sl.confirm, true).on_press(TxHandler::from_erased(move |mut sa, tx| {
            if let Some(cb) = &cb_ok {
                cb(sa.reborrow(), rb, tx);
            }
            close_overlay(sa, tx, &st_ok, &sc_ok, &sk_ok, ctrl_open, &cb_op_ok);
        }));

        let toolbar = row()
            .key(format!("{}/toolbar", ss.key))
            .pin(Some(tb_x), Some(tb_y), None, None)
            .px(6.0)
            .py(4.0)
            .gap(4.0)
            .radius(theme.border_radius)
            .fill(theme.color_bg_elevated)
            .border(1.0, theme.color_border_secondary)
            .child(btn_reselect)
            .child(btn_cancel)
            .child(btn_copy)
            .child(btn_confirm);
        let toolbar = theme.apply_shadow(toolbar, &theme.box_shadow);
        layer_children.push(ss.parts.apply_part(ScreenshotPart::Toolbar, toolbar, theme));
    } else {
        let full_dim = el()
            .key(format!("{}/dimmer-full", ss.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .fill(dim_color)
            .center()
            .inert()
            .child(
                el()
                    .px(12.0)
                    .py(6.0)
                    .radius(theme.border_radius)
                    .fill(Color::BLACK.alpha(0.72))
                    .child(text(&sl.hint).font(theme.font_base()).color(Color::WHITE)),
            );
        layer_children.push(ss.parts.apply_part(ScreenshotPart::Dimmer, full_dim, theme));
    }

    let (st_kl, sc_kl, sk_kl, cb_ok_kl, cb_ca_kl, cb_op_kl) = (
        store.clone(),
        scope.clone(),
        st_key.clone(),
        ss.on_confirm,
        ss.on_cancel,
        ss.on_open_change,
    );
    let (st_vl, sc_vl, sk_vl) = (store, scope, st_key);
    let mut modal = el()
        .key(format!("{}/overlay", ss.key))
        .role("dialog")
        .label(sl.overlay_aria.clone())
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .focusable(true)
        .frame_motion(Anim::INSTANT)
        .on_layout_any(move |rect, tx| {
            if let Some(prev) = st_vl.get::<ScreenshotStoreState>(&sc_vl, &sk_vl) {
                if rect[2].is_finite()
                    && rect[3].is_finite()
                    && rect[2] > 10.0
                    && rect[3] > 10.0
                    && ((prev.vp_w - rect[2]).abs() > 0.5 || (prev.vp_h - rect[3]).abs() > 0.5)
                {
                    st_vl.set(&sc_vl, &sk_vl, ScreenshotStoreState { vp_w: rect[2], vp_h: rect[3], ..prev });
                } else {
                    tx.live_only();
                }
            } else {
                tx.live_only();
            }
        })
        .children(layer_children)
        .key_layer_handler(KeyHandler::from_erased(move |mut sa, ev, tx| {
            let Some(cur) = st_kl.get::<ScreenshotStoreState>(&sc_kl, &sk_kl) else { return false };
            if cur.anchor_rect.is_some() || cur.draw_origin.is_some() {
                return false;
            }
            match ev.key {
                Key::Enter => {
                    if let Some(r) = ss.selection.unwrap_or(cur.rect).filter(|r| !r.is_empty()) {
                        if let Some(cb) = &cb_ok_kl {
                            cb(sa.reborrow(), r, tx);
                        }
                        close_overlay(sa, tx, &st_kl, &sc_kl, &sk_kl, ctrl_open, &cb_op_kl);
                        return true;
                    }
                    false
                }
                Key::Escape => {
                    if let Some(cb) = &cb_ca_kl {
                        cb(sa.reborrow(), tx);
                    }
                    close_overlay(sa, tx, &st_kl, &sc_kl, &sk_kl, ctrl_open, &cb_op_kl);
                    true
                }
                _ => false,
            }
        }));
    if let Some(ret) = ss.focus_return {
        modal = modal.focus_return(ret);
    }
    let modal = ss.parts.apply_part(ScreenshotPart::Overlay, modal, theme);
    cx.push_modal(ss.parts.apply_root(modal, theme));

    el().key(format!("{}/stub", ss.key)).size(0.0, 0.0)
}
