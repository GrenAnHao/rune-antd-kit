//! Composable multi-layer GPU plot surface ([`PlotCanvas`]) supporting zero-view-rebuild
//! streaming (`LiveRev` + `canvas_with_live` + `El::pixels` + `El::shader`), 1:1 drag/rollback
//! interactions, pointer-anchored wheel zoom, draggable A/B cursors & trigger handles, keyboard
//! navigation, and fixed-slot `LiveText` axis strips.

use std::rc::Rc;

use rune::{
    Cursor, Drag, DragHandler, El, Key, KeyHandler, Phase, PointerEvent, PointerHandler,
    StateAccess, Transition, Tx, WheelEvent, WheelHandler, canvas_with_live, col, el, row, text,
};

use crate::context::UiCtx;
use crate::primitives::PartModifiers;
use antd_tokens::theme::AntTheme;

use super::controller::{ActiveDragKind, PlotController, X_TICK_SLOTS, Y_TICK_SLOTS};
use super::layer::{
    LayerChannel, PlotCursorPair, PlotLayer, PlotLayerEntry, PlotPaintCtx, PlotTheme,
    PlotVisualPreset,
};
use super::ticks::AxisUnit;
use super::viewport::{AxisRange, AxisScale, ChannelLane, PlotBounds, PlotTransform, PlotViewport};

/// Primary or modifier drag behavior on [`PlotCanvas`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PlotDragMode {
    None,
    #[default]
    Pan,
    BoxZoom,
    ScrubPlayhead,
    SelectRange,
}

/// Interaction flags controlling mouse, wheel, cursor, and keyboard handling on [`PlotCanvas`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlotInteraction {
    pub primary_drag: PlotDragMode,
    pub shift_drag: PlotDragMode,
    pub wheel_zoom_x: bool,
    pub ctrl_wheel_zoom_y: bool,
    pub double_click_reset: bool,
    pub enable_crosshair: bool,
    pub enable_cursor_drag: bool,
    pub keyboard_nav: bool,
}

impl Default for PlotInteraction {
    fn default() -> Self {
        Self {
            primary_drag: PlotDragMode::Pan,
            shift_drag: PlotDragMode::SelectRange,
            wheel_zoom_x: true,
            ctrl_wheel_zoom_y: true,
            double_click_reset: true,
            enable_crosshair: true,
            enable_cursor_drag: true,
            keyboard_nav: true,
        }
    }
}

/// Visual configuration for an axis strip.
#[derive(Clone, Debug)]
pub struct AxisConfig {
    pub visible: bool,
    pub unit: AxisUnit,
    pub label: Option<String>,
    pub scale: AxisScale,
    pub range: Option<AxisRange>,
}

impl Default for AxisConfig {
    fn default() -> Self {
        Self {
            visible: true,
            unit: AxisUnit::Plain,
            label: None,
            scale: AxisScale::Linear,
            range: None,
        }
    }
}

impl AxisConfig {
    pub fn hidden() -> Self {
        Self {
            visible: false,
            unit: AxisUnit::Plain,
            label: None,
            scale: AxisScale::Linear,
            range: None,
        }
    }

    pub fn unit(mut self, unit: AxisUnit) -> Self {
        self.unit = unit;
        self
    }

    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn scale(mut self, scale: AxisScale) -> Self {
        self.scale = scale;
        self
    }

    pub fn range(mut self, range: AxisRange) -> Self {
        self.range = Some(range);
        self
    }
}

/// Semantic sub-parts exposed by [`PlotCanvas`] for [`PartModifiers<PlotPart>`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PlotPart {
    Root,
    Surface,
    XAxis,
    YAxis,
    YAxisRight,
    CursorBar,
    Readout,
}

pub type ViewportChangeFn = Rc<dyn Fn(StateAccess<'_>, PlotViewport, &mut Tx)>;
pub type PlayheadChangeFn = Rc<dyn Fn(StateAccess<'_>, f64, &mut Tx)>;
pub type SelectionChangeFn = Rc<dyn Fn(StateAccess<'_>, Option<(f64, f64)>, &mut Tx)>;
pub type CursorsChangeFn = Rc<dyn Fn(StateAccess<'_>, PlotCursorPair, &mut Tx)>;
pub type TriggerChangeFn = Rc<dyn Fn(StateAccess<'_>, f32, &mut Tx)>;
pub type HoverChangeFn = Rc<dyn Fn(StateAccess<'_>, Option<[f64; 2]>, &mut Tx)>;

/// Composable, multi-layer, high-refresh-rate GPU signal plotting canvas.
pub struct PlotCanvas {
    key: String,
    controller: Option<PlotController>,
    viewport: Option<PlotViewport>,
    bounds: Option<PlotBounds>,
    width: Option<f32>,
    height: f32,
    preset: PlotVisualPreset,
    x_axis: AxisConfig,
    y_axis: AxisConfig,
    y_axis_right: AxisConfig,
    show_cursor_bar: bool,
    interaction: PlotInteraction,
    layers: Vec<PlotLayerEntry>,
    playhead_tints_data: bool,
    aria_label: Option<String>,
    disabled: bool,
    on_viewport_change: Option<ViewportChangeFn>,
    on_playhead_change: Option<PlayheadChangeFn>,
    on_selection_change: Option<SelectionChangeFn>,
    on_cursors_change: Option<CursorsChangeFn>,
    on_trigger_change: Option<TriggerChangeFn>,
    on_hover_change: Option<HoverChangeFn>,
    parts: PartModifiers<PlotPart>,
}

impl PlotCanvas {
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            controller: None,
            viewport: None,
            bounds: None,
            width: None,
            height: 200.0,
            preset: PlotVisualPreset::AntStandard,
            x_axis: AxisConfig::default(),
            y_axis: AxisConfig::default(),
            y_axis_right: AxisConfig::hidden(),
            show_cursor_bar: false,
            interaction: PlotInteraction::default(),
            layers: Vec::new(),
            playhead_tints_data: false,
            aria_label: None,
            disabled: false,
            on_viewport_change: None,
            on_playhead_change: None,
            on_selection_change: None,
            on_cursors_change: None,
            on_trigger_change: None,
            on_hover_change: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn controller(mut self, ctrl: PlotController) -> Self {
        self.controller = Some(ctrl);
        self
    }

    pub fn viewport(mut self, vp: PlotViewport) -> Self {
        self.viewport = Some(vp);
        self
    }

    pub fn bounds(mut self, bounds: PlotBounds) -> Self {
        self.bounds = Some(bounds);
        self
    }

    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w.max(60.0));
        self
    }

    pub fn height(mut self, h: f32) -> Self {
        self.height = h.max(48.0);
        self
    }

    pub fn preset(mut self, preset: PlotVisualPreset) -> Self {
        self.preset = preset;
        self
    }

    pub fn x_axis(mut self, cfg: AxisConfig) -> Self {
        self.x_axis = cfg;
        self
    }

    pub fn y_axis(mut self, cfg: AxisConfig) -> Self {
        self.y_axis = cfg;
        self
    }

    /// Configures an optional independent secondary right Y-axis.
    pub fn y_axis_right(mut self, cfg: AxisConfig) -> Self {
        self.y_axis_right = cfg;
        self
    }

    /// Shows a compact measurement strip above the plot displaying `C1`/`C2` delta & slope readouts.
    pub fn show_cursor_bar(mut self, show: bool) -> Self {
        self.show_cursor_bar = show;
        self
    }

    pub fn interaction(mut self, interaction: PlotInteraction) -> Self {
        self.interaction = interaction;
        self
    }

    pub fn layer(mut self, layer: impl PlotLayer) -> Self {
        self.layers.push(PlotLayerEntry::vector(layer));
        self
    }

    pub fn layer_entry(mut self, entry: PlotLayerEntry) -> Self {
        self.layers.push(entry);
        self
    }

    pub fn layers(mut self, entries: impl IntoIterator<Item = PlotLayerEntry>) -> Self {
        self.layers.extend(entries);
        self
    }

    pub fn playhead_tints_data(mut self, enabled: bool) -> Self {
        self.playhead_tints_data = enabled;
        self
    }

    pub fn aria_label(mut self, label: impl Into<String>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_viewport_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, PlotViewport, &mut Tx) + 'static,
    ) -> Self {
        self.on_viewport_change = Some(Rc::new(move |sa, vp, tx| {
            if let Some(s) = sa.cast::<S>() {
                f(s, vp, tx);
            }
        }));
        self
    }

    pub fn on_playhead_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, f64, &mut Tx) + 'static,
    ) -> Self {
        self.on_playhead_change = Some(Rc::new(move |sa, ph, tx| {
            if let Some(s) = sa.cast::<S>() {
                f(s, ph, tx);
            }
        }));
        self
    }

    pub fn on_selection_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, Option<(f64, f64)>, &mut Tx) + 'static,
    ) -> Self {
        self.on_selection_change = Some(Rc::new(move |sa, sel, tx| {
            if let Some(s) = sa.cast::<S>() {
                f(s, sel, tx);
            }
        }));
        self
    }

    pub fn on_cursors_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, PlotCursorPair, &mut Tx) + 'static,
    ) -> Self {
        self.on_cursors_change = Some(Rc::new(move |sa, cur, tx| {
            if let Some(s) = sa.cast::<S>() {
                f(s, cur, tx);
            }
        }));
        self
    }

    pub fn on_trigger_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, f32, &mut Tx) + 'static,
    ) -> Self {
        self.on_trigger_change = Some(Rc::new(move |sa, lvl, tx| {
            if let Some(s) = sa.cast::<S>() {
                f(s, lvl, tx);
            }
        }));
        self
    }

    pub fn on_hover_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, Option<[f64; 2]>, &mut Tx) + 'static,
    ) -> Self {
        self.on_hover_change = Some(Rc::new(move |sa, pt, tx| {
            if let Some(s) = sa.cast::<S>() {
                f(s, pt, tx);
            }
        }));
        self
    }

    pub fn on_viewport_change_any(mut self, f: ViewportChangeFn) -> Self {
        self.on_viewport_change = Some(f);
        self
    }

    pub fn on_playhead_change_any(mut self, f: PlayheadChangeFn) -> Self {
        self.on_playhead_change = Some(f);
        self
    }

    pub fn on_selection_change_any(mut self, f: SelectionChangeFn) -> Self {
        self.on_selection_change = Some(f);
        self
    }

    pub fn on_cursors_change_any(mut self, f: CursorsChangeFn) -> Self {
        self.on_cursors_change = Some(f);
        self
    }

    pub fn on_trigger_change_any(mut self, f: TriggerChangeFn) -> Self {
        self.on_trigger_change = Some(f);
        self
    }

    pub fn on_hover_change_any(mut self, f: HoverChangeFn) -> Self {
        self.on_hover_change = Some(f);
        self
    }

    pub fn map_root(mut self, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self {
        self.parts.push_root(f);
        self
    }

    pub fn map_part(mut self, part: PlotPart, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self {
        self.parts.push_part(part, f);
        self
    }

    pub fn parts(mut self, parts: PartModifiers<PlotPart>) -> Self {
        self.parts.extend_from(parts);
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let plot_theme = PlotTheme::from_ant(theme, self.preset);
        let init_vp = self.viewport.unwrap_or_default();
        let ctrl = self
            .controller
            .unwrap_or_else(|| PlotController::for_key(cx, &self.key, init_vp));

        if let Some(b) = self.bounds {
            ctrl.set_bounds(b);
        }
        if let Some(vp) = self.viewport {
            ctrl.set_default_viewport(vp);
        }
        ctrl.set_playhead_tints_data(self.playhead_tints_data);
        ctrl.set_units(self.x_axis.unit.clone(), self.y_axis.unit.clone());
        if self.y_axis_right.visible {
            let rr = self.y_axis_right.range.unwrap_or_else(|| ctrl.viewport().y);
            ctrl.set_y_right(Some(rr), self.y_axis_right.scale, self.y_axis_right.unit.clone());
        } else {
            ctrl.set_y_right(None, AxisScale::Linear, AxisUnit::Plain);
        }

        // Partition vector layers by channel while preserving user Z-order, and link external revs.
        let mut layer_els: Vec<El> = Vec::with_capacity(self.layers.len() + 2);
        let mut bg_group: Vec<Rc<dyn PlotLayer>> = Vec::new();
        let mut data_group: Vec<Rc<dyn PlotLayer>> = Vec::new();
        let mut overlay_group: Vec<Rc<dyn PlotLayer>> = Vec::new();
        let mut media_els: Vec<(LayerChannel, El)> = Vec::new();
        let mut ext_data_layers: Vec<(Rc<dyn PlotLayer>, rune::LiveRev)> = Vec::new();

        for entry in self.layers {
            match entry {
                PlotLayerEntry::Vector(v) => {
                    if let Some(ext) = v.external_rev() {
                        ctrl.link_rev(ext.clone());
                        ext_data_layers.push((v, ext));
                    } else {
                        match v.channel() {
                            LayerChannel::Background => bg_group.push(v),
                            LayerChannel::Data => data_group.push(v),
                            LayerChannel::Overlay => overlay_group.push(v),
                        }
                    }
                }
                PlotLayerEntry::Pixels {
                    id,
                    pixels,
                    filter,
                    opacity,
                } => {
                    let pel = el()
                        .key(format!("{}/px-{id}", self.key))
                        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                        .pixels(&pixels)
                        .image_filter(filter)
                        .opacity(opacity)
                        .inert();
                    media_els.push((LayerChannel::Data, pel));
                }
                PlotLayerEntry::Shader { id, shader } => {
                    let sel = el()
                        .key(format!("{}/sh-{id}", self.key))
                        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                        .shader(*shader)
                        .inert();
                    media_els.push((LayerChannel::Data, sel));
                }
            }
        }

        if !bg_group.is_empty() {
            layer_els.push(mount_vector_group(
                format!("{}/layer-bg", self.key),
                ctrl.bg_rev(),
                ctrl.clone(),
                plot_theme,
                bg_group,
            ));
        }
        for (_, mel) in media_els {
            layer_els.push(mel);
        }
        if !data_group.is_empty() {
            layer_els.push(mount_vector_group(
                format!("{}/layer-data", self.key),
                ctrl.data_rev(),
                ctrl.clone(),
                plot_theme,
                data_group,
            ));
        }
        for (layer, ext_rev) in ext_data_layers {
            let lid = layer.id().to_owned();
            layer_els.push(mount_vector_group(
                format!("{}/layer-ext-{lid}", self.key),
                &ext_rev,
                ctrl.clone(),
                plot_theme,
                vec![layer],
            ));
        }
        if !overlay_group.is_empty() {
            layer_els.push(mount_vector_group(
                format!("{}/layer-overlay", self.key),
                ctrl.overlay_rev(),
                ctrl.clone(),
                plot_theme,
                overlay_group,
            ));
        }

        let inter = self.interaction;
        let cursor = if self.disabled {
            Cursor::NotAllowed
        } else {
            match inter.primary_drag {
                PlotDragMode::Pan => Cursor::Move,
                PlotDragMode::BoxZoom | PlotDragMode::ScrubPlayhead | PlotDragMode::SelectRange => {
                    Cursor::Crosshair
                }
                PlotDragMode::None => Cursor::Default,
            }
        };

        let mut surface = el()
            .key(format!("{}/surface", self.key))
            .role("region")
            .label(self.aria_label.unwrap_or_else(|| self.key.clone()))
            .grow(1.0)
            .min_w(0.0)
            .h(self.height)
            .radius(theme.border_radius_sm)
            .fill(plot_theme.surface_bg)
            .border(1.0, plot_theme.border)
            .clip_rounded(theme.border_radius_sm)
            .focusable(inter.keyboard_nav && !self.disabled)
            .keyboard_focus_only()
            .cursor(cursor)
            .transition(Transition::none())
            .children(layer_els);

        let ctrl_l = ctrl.clone();
        surface = surface.on_layout_any(move |rect, tx| {
            let _ = ctrl_l.set_canvas_size([rect[2], rect[3]]);
            tx.live_only();
        });

        if !self.disabled {
            if inter.enable_crosshair || self.on_hover_change.is_some() {
                let ctrl_pm = ctrl.clone();
                let cb_hv = self.on_hover_change.clone();
                surface = surface.on_pointer_move_local_handler(PointerHandler::from_erased(
                    move |sa, ev: PointerEvent, tx| {
                        if ctrl_pm.active_drag().is_some() {
                            tx.live_only();
                            return;
                        }
                        let inside = ev.w > 0.0
                            && ev.h > 0.0
                            && ev.x >= 0.0
                            && ev.x <= ev.w
                            && ev.y >= 0.0
                            && ev.y <= ev.h;
                        if inside {
                            ctrl_pm.set_hover_px(Some([ev.x, ev.y]));
                            if let Some(cb) = &cb_hv {
                                let (vp, _, sz, ..) = ctrl_pm.runtime_snapshot();
                                let tf = PlotTransform::new(sz, vp);
                                cb(sa, Some([tf.px_to_x(ev.x), tf.px_to_y(ev.y)]), tx);
                            } else {
                                tx.live_only();
                            }
                        } else {
                            ctrl_pm.set_hover_px(None);
                            if let Some(cb) = &cb_hv {
                                cb(sa, None, tx);
                            } else {
                                tx.live_only();
                            }
                        }
                    },
                ));

                let ctrl_ex = ctrl.clone();
                let cb_hvx = self.on_hover_change;
                surface = surface.on_hover_change_any(move |entered, tx| {
                    if !entered {
                        ctrl_ex.set_hover_px(None);
                        let _ = &cb_hvx;
                    }
                    tx.live_only();
                });
            }

            if inter.wheel_zoom_x || inter.ctrl_wheel_zoom_y {
                let ctrl_w = ctrl.clone();
                let cb_vp = self.on_viewport_change.clone();
                surface = surface.on_wheel_handler(WheelHandler::from_erased(
                    move |sa, ev: WheelEvent, tx| {
                        if !ev.dy.is_finite() || ev.dy.abs() < 1e-4 {
                            return false;
                        }
                        let factor = if ev.dy > 0.0 { 1.25 } else { 0.8 };
                        let (vp, _, sz, ..) = ctrl_w.runtime_snapshot();
                        let tf = PlotTransform::new(sz, vp);
                        let next_vp = if ev.mods.ctrl && inter.ctrl_wheel_zoom_y {
                            ctrl_w.zoom_y_around(tf.px_to_y(ev.y), factor)
                        } else if inter.wheel_zoom_x {
                            ctrl_w.zoom_x_around(tf.px_to_x(ev.x), factor)
                        } else {
                            return false;
                        };
                        if let Some(cb) = &cb_vp {
                            cb(sa, next_vp, tx);
                        } else {
                            tx.live_only();
                        }
                        true
                    },
                ));
            }

            // 1:1 drag handler with Escape rollback + cursor/trigger hit-testing
            let ctrl_d = ctrl.clone();
            let cb_vp_d = self.on_viewport_change.clone();
            let cb_ph_d = self.on_playhead_change.clone();
            let cb_sel_d = self.on_selection_change.clone();
            let cb_cur_d = self.on_cursors_change.clone();
            let cb_trg_d = self.on_trigger_change.clone();
            surface = surface.on_drag_handler(DragHandler::from_erased(
                move |mut sa, d: &mut Drag, tx| {
                    let (vp, bounds, sz, cursors, playhead, selection, trigger, trig_yr, ..) =
                        ctrl_d.runtime_snapshot();
                    let w = d.w.max(sz[0]).max(1.0);
                    let h = d.h.max(sz[1]).max(1.0);
                    let tf = PlotTransform::new([w, h], vp);

                    match d.phase {
                        Phase::Down => {
                            if d.clicks == 2 && inter.double_click_reset {
                                ctrl_d.set_zoom_box_px(None);
                                let reset = ctrl_d.reset_viewport();
                                if let Some(cb) = &cb_vp_d {
                                    cb(sa, reset, tx);
                                } else {
                                    tx.live_only();
                                }
                                return;
                            }
                            let sel_hit = hit_test_selection(d.start_x, &tf, selection);
                            let hit_drag = sel_hit.or_else(|| {
                                if inter.enable_cursor_drag {
                                    hit_test_handles(
                                        d.start_x,
                                        d.start_y,
                                        w,
                                        &tf,
                                        cursors,
                                        trigger,
                                        trig_yr,
                                    )
                                } else {
                                    None
                                }
                            });
                            let kind = if let Some(h_kind) = hit_drag {
                                h_kind
                            } else {
                                let mode = if d.press_mods.shift {
                                    inter.shift_drag
                                } else {
                                    inter.primary_drag
                                };
                                match mode {
                                    PlotDragMode::Pan => ActiveDragKind::Pan { start_vp: vp },
                                    PlotDragMode::BoxZoom => ActiveDragKind::BoxZoom {
                                        start_px: [d.start_x.clamp(0.0, w), d.start_y.clamp(0.0, h)],
                                        cur_px: [d.start_x.clamp(0.0, w), d.start_y.clamp(0.0, h)],
                                        start_vp: vp,
                                    },
                                    PlotDragMode::ScrubPlayhead => {
                                        let next_x = clamp_x_opt(tf.px_to_x(d.start_x), bounds.x);
                                        ctrl_d.set_playhead(Some(next_x));
                                        if let Some(cb) = &cb_ph_d {
                                            cb(sa.reborrow(), next_x, tx);
                                        } else {
                                            tx.live_only();
                                        }
                                        ActiveDragKind::ScrubPlayhead { start_ph: playhead }
                                    }
                                    PlotDragMode::SelectRange => ActiveDragKind::SelectRange {
                                        anchor_x: clamp_x_opt(tf.px_to_x(d.start_x), bounds.x),
                                        prev_sel: selection,
                                    },
                                    PlotDragMode::None => return,
                                }
                            };
                            ctrl_d.set_active_drag(Some(kind));
                            if !matches!(kind, ActiveDragKind::ScrubPlayhead { .. }) {
                                tx.live_only();
                            }
                        }
                        Phase::Move => {
                            let Some(kind) = ctrl_d.active_drag() else {
                                tx.live_only();
                                return;
                            };
                            match kind {
                                ActiveDragKind::Pan { start_vp } => {
                                    let du_x = -f64::from(d.dx) / f64::from(w);
                                    let du_y = f64::from(d.dy) / f64::from(h);
                                    let next_vp = PlotViewport {
                                        x: start_vp.x.pan_by_scaled(du_x, bounds.x, start_vp.x_scale),
                                        y: start_vp.y.pan_by_scaled(du_y, bounds.y, start_vp.y_scale),
                                        ..start_vp
                                    };
                                    ctrl_d.set_viewport(next_vp);
                                    if let Some(cb) = &cb_vp_d {
                                        cb(sa, next_vp, tx);
                                    } else {
                                        tx.live_only();
                                    }
                                }
                                ActiveDragKind::BoxZoom { start_px, start_vp, .. } => {
                                    let cx_px = d.x.clamp(0.0, w);
                                    let cy_px = d.y.clamp(0.0, h);
                                    let bx = start_px[0].min(cx_px);
                                    let by = start_px[1].min(cy_px);
                                    let bw = (cx_px - start_px[0]).abs();
                                    let bh = (cy_px - start_px[1]).abs();
                                    ctrl_d.set_active_drag(Some(ActiveDragKind::BoxZoom {
                                        start_px,
                                        cur_px: [cx_px, cy_px],
                                        start_vp,
                                    }));
                                    ctrl_d.set_zoom_box_px(Some([bx, by, bw, bh]));
                                    tx.live_only();
                                }
                                ActiveDragKind::ScrubPlayhead { .. } => {
                                    let next_x = clamp_x_opt(tf.px_to_x(d.x), bounds.x);
                                    ctrl_d.set_playhead(Some(next_x));
                                    if let Some(cb) = &cb_ph_d {
                                        cb(sa, next_x, tx);
                                    } else {
                                        tx.live_only();
                                    }
                                }
                                ActiveDragKind::SelectRange { anchor_x, .. } => {
                                    if d.dx.abs() >= 2.0 {
                                        let cur_x = clamp_x_opt(tf.px_to_x(d.x), bounds.x);
                                        let next_sel = Some(if anchor_x <= cur_x {
                                            (anchor_x, cur_x)
                                        } else {
                                            (cur_x, anchor_x)
                                        });
                                        ctrl_d.set_selection(next_sel);
                                        if let Some(cb) = &cb_sel_d {
                                            cb(sa, next_sel, tx);
                                        } else {
                                            tx.live_only();
                                        }
                                    } else {
                                        tx.live_only();
                                    }
                                }
                                ActiveDragKind::SelectionStart { start_sel } => {
                                    let min_gap = vp.x.span() * 0.005;
                                    let next_a = clamp_x_opt(tf.px_to_x(d.x), bounds.x)
                                        .min(start_sel.1 - min_gap);
                                    let next_sel = Some((next_a, start_sel.1));
                                    ctrl_d.set_selection(next_sel);
                                    if let Some(cb) = &cb_sel_d {
                                        cb(sa, next_sel, tx);
                                    } else {
                                        tx.live_only();
                                    }
                                }
                                ActiveDragKind::SelectionEnd { start_sel } => {
                                    let min_gap = vp.x.span() * 0.005;
                                    let next_b = clamp_x_opt(tf.px_to_x(d.x), bounds.x)
                                        .max(start_sel.0 + min_gap);
                                    let next_sel = Some((start_sel.0, next_b));
                                    ctrl_d.set_selection(next_sel);
                                    if let Some(cb) = &cb_sel_d {
                                        cb(sa, next_sel, tx);
                                    } else {
                                        tx.live_only();
                                    }
                                }
                                ActiveDragKind::CursorXA { .. } => {
                                    let next = PlotCursorPair {
                                        x_a: Some(clamp_x_opt(tf.px_to_x(d.x), Some(vp.x))),
                                        ..cursors
                                    };
                                    ctrl_d.set_cursors(next);
                                    if let Some(cb) = &cb_cur_d {
                                        cb(sa, next, tx);
                                    } else {
                                        tx.live_only();
                                    }
                                }
                                ActiveDragKind::CursorXB { .. } => {
                                    let next = PlotCursorPair {
                                        x_b: Some(clamp_x_opt(tf.px_to_x(d.x), Some(vp.x))),
                                        ..cursors
                                    };
                                    ctrl_d.set_cursors(next);
                                    if let Some(cb) = &cb_cur_d {
                                        cb(sa, next, tx);
                                    } else {
                                        tx.live_only();
                                    }
                                }
                                ActiveDragKind::CursorYA { .. } => {
                                    let next = PlotCursorPair {
                                        y_a: Some(clamp_x_opt(tf.px_to_y(d.y), Some(vp.y))),
                                        ..cursors
                                    };
                                    ctrl_d.set_cursors(next);
                                    if let Some(cb) = &cb_cur_d {
                                        cb(sa, next, tx);
                                    } else {
                                        tx.live_only();
                                    }
                                }
                                ActiveDragKind::CursorYB { .. } => {
                                    let next = PlotCursorPair {
                                        y_b: Some(clamp_x_opt(tf.px_to_y(d.y), Some(vp.y))),
                                        ..cursors
                                    };
                                    ctrl_d.set_cursors(next);
                                    if let Some(cb) = &cb_cur_d {
                                        cb(sa, next, tx);
                                    } else {
                                        tx.live_only();
                                    }
                                }
                                ActiveDragKind::TriggerLevel { .. } => {
                                    let yr = trig_yr.unwrap_or(vp.y);
                                    let u = (1.0 - (f64::from(d.y) / f64::from(h))).clamp(0.0, 1.0);
                                    let next_lvl = (yr.min + u * yr.span()) as f32;
                                    ctrl_d.set_trigger_level(Some(next_lvl));
                                    if let Some(cb) = &cb_trg_d {
                                        cb(sa, next_lvl, tx);
                                    } else {
                                        tx.live_only();
                                    }
                                }
                            }
                        }
                        Phase::Up => {
                            let kind = ctrl_d.active_drag();
                            ctrl_d.set_active_drag(None);
                            ctrl_d.set_zoom_box_px(None);
                            if let Some(k) = kind {
                                if d.cancelled() {
                                    match k {
                                        ActiveDragKind::Pan { start_vp }
                                        | ActiveDragKind::BoxZoom { start_vp, .. } => {
                                            ctrl_d.set_viewport(start_vp);
                                            if let Some(cb) = &cb_vp_d {
                                                cb(sa, start_vp, tx);
                                            } else {
                                                tx.live_only();
                                            }
                                        }
                                        ActiveDragKind::ScrubPlayhead { start_ph } => {
                                            ctrl_d.set_playhead(start_ph);
                                            if let (Some(cb), Some(orig)) = (&cb_ph_d, start_ph) {
                                                cb(sa, orig, tx);
                                            } else {
                                                tx.live_only();
                                            }
                                        }
                                        ActiveDragKind::SelectRange { prev_sel, .. } => {
                                            ctrl_d.set_selection(prev_sel);
                                            if let Some(cb) = &cb_sel_d {
                                                cb(sa, prev_sel, tx);
                                            } else {
                                                tx.live_only();
                                            }
                                        }
                                        ActiveDragKind::SelectionStart { start_sel }
                                        | ActiveDragKind::SelectionEnd { start_sel } => {
                                            ctrl_d.set_selection(Some(start_sel));
                                            if let Some(cb) = &cb_sel_d {
                                                cb(sa, Some(start_sel), tx);
                                            } else {
                                                tx.live_only();
                                            }
                                        }
                                        ActiveDragKind::CursorXA { start } => {
                                            let next = PlotCursorPair { x_a: Some(start), ..cursors };
                                            ctrl_d.set_cursors(next);
                                            if let Some(cb) = &cb_cur_d { cb(sa, next, tx); } else { tx.live_only(); }
                                        }
                                        ActiveDragKind::CursorXB { start } => {
                                            let next = PlotCursorPair { x_b: Some(start), ..cursors };
                                            ctrl_d.set_cursors(next);
                                            if let Some(cb) = &cb_cur_d { cb(sa, next, tx); } else { tx.live_only(); }
                                        }
                                        ActiveDragKind::CursorYA { start } => {
                                            let next = PlotCursorPair { y_a: Some(start), ..cursors };
                                            ctrl_d.set_cursors(next);
                                            if let Some(cb) = &cb_cur_d { cb(sa, next, tx); } else { tx.live_only(); }
                                        }
                                        ActiveDragKind::CursorYB { start } => {
                                            let next = PlotCursorPair { y_b: Some(start), ..cursors };
                                            ctrl_d.set_cursors(next);
                                            if let Some(cb) = &cb_cur_d { cb(sa, next, tx); } else { tx.live_only(); }
                                        }
                                        ActiveDragKind::TriggerLevel { start } => {
                                            ctrl_d.set_trigger_level(Some(start));
                                            if let Some(cb) = &cb_trg_d { cb(sa, start, tx); } else { tx.live_only(); }
                                        }
                                    }
                                } else if let ActiveDragKind::BoxZoom { start_px, cur_px, start_vp } = k {
                                    let x0 = start_px[0].min(cur_px[0]);
                                    let x1 = start_px[0].max(cur_px[0]);
                                    let y0 = start_px[1].min(cur_px[1]);
                                    let y1 = start_px[1].max(cur_px[1]);
                                    if x1 - x0 >= 8.0 && y1 - y0 >= 8.0 {
                                        let stf = PlotTransform::new([w, h], start_vp);
                                        let next_x = AxisRange::new(stf.px_to_x(x0), stf.px_to_x(x1));
                                        let next_y = AxisRange::new(stf.px_to_y(y1), stf.px_to_y(y0));
                                        let next_vp = PlotViewport {
                                            x: next_x,
                                            y: next_y,
                                            ..start_vp
                                        };
                                        ctrl_d.set_viewport(next_vp);
                                        if let Some(cb) = &cb_vp_d {
                                            cb(sa, next_vp, tx);
                                        } else {
                                            tx.live_only();
                                        }
                                    } else {
                                        tx.live_only();
                                    }
                                } else {
                                    tx.live_only();
                                }
                            } else {
                                tx.live_only();
                            }
                        }
                    }
                },
            ));

            if inter.keyboard_nav {
                let ctrl_k = ctrl.clone();
                let cb_vp_k = self.on_viewport_change;
                let cb_ph_k = self.on_playhead_change;
                let cb_sel_k = self.on_selection_change;
                surface = surface.on_key_handler(KeyHandler::from_erased(
                    move |sa, ev, tx| {
                        let (vp, bounds, _, _, playhead, selection, ..) = ctrl_k.runtime_snapshot();
                        let step = vp.x.span() * if ev.mods.shift { 0.1 } else { 0.02 };
                        match &ev.key {
                            Key::Left => {
                                if let Some(ph) = playhead {
                                    let next = clamp_x_opt(ph - step, bounds.x);
                                    ctrl_k.set_playhead(Some(next));
                                    if let Some(cb) = &cb_ph_k { cb(sa, next, tx); } else { tx.live_only(); }
                                } else {
                                    let next = ctrl_k.pan_x(-step);
                                    if let Some(cb) = &cb_vp_k { cb(sa, next, tx); } else { tx.live_only(); }
                                }
                                true
                            }
                            Key::Right => {
                                if let Some(ph) = playhead {
                                    let next = clamp_x_opt(ph + step, bounds.x);
                                    ctrl_k.set_playhead(Some(next));
                                    if let Some(cb) = &cb_ph_k { cb(sa, next, tx); } else { tx.live_only(); }
                                } else {
                                    let next = ctrl_k.pan_x(step);
                                    if let Some(cb) = &cb_vp_k { cb(sa, next, tx); } else { tx.live_only(); }
                                }
                                true
                            }
                            Key::Home => {
                                let lo = bounds.x.map_or(vp.x.min, |b| b.min);
                                ctrl_k.set_playhead(Some(lo));
                                if let Some(cb) = &cb_ph_k { cb(sa, lo, tx); } else { tx.live_only(); }
                                true
                            }
                            Key::End => {
                                let hi = bounds.x.map_or(vp.x.max, |b| b.max);
                                ctrl_k.set_playhead(Some(hi));
                                if let Some(cb) = &cb_ph_k { cb(sa, hi, tx); } else { tx.live_only(); }
                                true
                            }
                            Key::Escape if selection.is_some() => {
                                ctrl_k.set_selection(None);
                                if let Some(cb) = &cb_sel_k { cb(sa, None, tx); } else { tx.live_only(); }
                                true
                            }
                            Key::Text(s) if s == "+" || s == "=" => {
                                let next = ctrl_k.zoom_x_around(vp.x.center(), 1.5);
                                if let Some(cb) = &cb_vp_k { cb(sa, next, tx); } else { tx.live_only(); }
                                true
                            }
                            Key::Text(s) if s == "-" => {
                                let next = ctrl_k.zoom_x_around(vp.x.center(), 1.0 / 1.5);
                                if let Some(cb) = &cb_vp_k { cb(sa, next, tx); } else { tx.live_only(); }
                                true
                            }
                            Key::Text(s) if s == "0" => {
                                let next = ctrl_k.reset_viewport();
                                if let Some(cb) = &cb_vp_k { cb(sa, next, tx); } else { tx.live_only(); }
                                true
                            }
                            _ => false,
                        }
                    },
                ));
            }
        }

        let surface = self.parts.apply_part(PlotPart::Surface, surface, theme);

        // Fixed-width tabular `LiveText` axis strips (zero view rebuilds during zoom/pan!)
        let y_axis_w = if self.y_axis.visible { 56.0 } else { 0.0 };
        let y_right_w = if self.y_axis_right.visible { 56.0 } else { 0.0 };
        let tick_font = theme.font_tabular((theme.font_size_sm - 1.0).max(10.0)).lh(14.0);
        let tick_fg = plot_theme.text_secondary;

        let mut main_row = row().w_full().min_w(0.0).gap(4.0);
        if self.y_axis.visible {
            let y_col = col()
                .key(format!("{}/y-axis", self.key))
                .w(y_axis_w)
                .h(self.height)
                .justify_between()
                .items_end()
                .shrink_by(0.0)
                .children((0..Y_TICK_SLOTS).map(|j| {
                    text("")
                        .key(format!("{}/y-tick-{j}", self.key))
                        .w(y_axis_w)
                        .font(tick_font)
                        .color(tick_fg)
                        .align(rune::Align::End)
                        .truncate()
                        .live_text(ctrl.y_tick_label(j))
                }));
            main_row = main_row.child(self.parts.apply_part(PlotPart::YAxis, y_col, theme));
        }
        main_row = main_row.child(surface);
        if self.y_axis_right.visible {
            let yr_fg = {
                let bg = plot_theme.surface_bg;
                let mut c = plot_theme.cursor_b;
                if antd_tokens::types::contrast_ratio(c, bg) < 4.5 {
                    let target = if antd_tokens::types::contrast_ratio(rune::Color::BLACK, bg)
                        >= antd_tokens::types::contrast_ratio(rune::Color::WHITE, bg)
                    {
                        rune::Color::BLACK
                    } else {
                        rune::Color::WHITE
                    };
                    for step in 1..=10 {
                        let cand = antd_tokens::types::mix(plot_theme.cursor_b, target, step as f32 / 10.0);
                        if antd_tokens::types::contrast_ratio(cand, bg) >= 4.5 {
                            c = cand;
                            break;
                        }
                    }
                }
                c
            };
            let yr_col = col()
                .key(format!("{}/y-axis-right", self.key))
                .w(y_right_w)
                .h(self.height)
                .justify_between()
                .items_start()
                .shrink_by(0.0)
                .children((0..Y_TICK_SLOTS).map(|j| {
                    text("")
                        .key(format!("{}/yr-tick-{j}", self.key))
                        .w(y_right_w)
                        .font(tick_font)
                        .color(yr_fg)
                        .align(rune::Align::Start)
                        .truncate()
                        .live_text(ctrl.y_right_tick_label(j))
                }));
            main_row = main_row.child(self.parts.apply_part(PlotPart::YAxisRight, yr_col, theme));
        }

        let mut root_col = col().key(self.key.clone()).gap(2.0);
        if self.show_cursor_bar {
            let bar_bg = if plot_theme.surface_bg.r < 0.15 {
                plot_theme.surface_bg
            } else {
                theme.color_fill_quaternary
            };
            let bar_fg = if plot_theme.surface_bg.r < 0.15 {
                plot_theme.text_primary
            } else {
                theme.color_text
            };
            let bar_el = row()
                .key(format!("{}/cursor-bar", self.key))
                .w_full()
                .min_w(0.0)
                .px(8.0)
                .h(22.0)
                .gap(6.0)
                .center_y()
                .justify_between()
                .radius(theme.border_radius_sm)
                .fill(bar_bg)
                .border(1.0, plot_theme.border)
                .clip_x()
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .min_w(0.0)
                        .grow(1.0)
                        .child(
                            text("C1/C2")
                                .font(theme.font_tabular((theme.font_size_sm - 2.0).max(9.5)))
                                .color(plot_theme.text_secondary)
                                .shrink_by(0.0),
                        )
                        .child(
                            text("")
                                .key(format!("{}/cursor-delta", self.key))
                                .min_w(0.0)
                                .grow(1.0)
                                .font(theme.font_tabular((theme.font_size_sm - 1.0).max(10.0)))
                                .color(bar_fg)
                                .truncate()
                                .live_text(ctrl.delta_readout()),
                        ),
                )
                .child(
                    text("")
                        .key(format!("{}/cursor-hover", self.key))
                        .min_w(0.0)
                        .shrink_by(1.0)
                        .font(theme.font_tabular((theme.font_size_sm - 1.0).max(10.0)))
                        .color(plot_theme.text_secondary)
                        .align(rune::Align::End)
                        .truncate()
                        .live_text(ctrl.hover_readout()),
                );
            root_col = root_col.child(self.parts.apply_part(PlotPart::CursorBar, bar_el, theme));
        }
        root_col = root_col.child(main_row);
        if self.x_axis.visible {
            let x_inner = el()
                .key(format!("{}/x-axis-inner", self.key))
                .w_full()
                .h(18.0)
                .children((0..X_TICK_SLOTS).map(|i| {
                    let u = i as f32 / (X_TICK_SLOTS - 1) as f32;
                    let lbl = text("")
                        .key(format!("{}/x-tick-{i}", self.key))
                        .font(tick_font)
                        .color(tick_fg)
                        .truncate()
                        .live_text(ctrl.x_tick_label(i));
                    if i == 0 {
                        lbl.w(88.0)
                            .align(rune::Align::Start)
                            .pin(Some(0.0), Some(2.0), None, None)
                    } else if i == X_TICK_SLOTS - 1 {
                        lbl.w(88.0)
                            .align(rune::Align::End)
                            .pin(None, Some(2.0), Some(0.0), None)
                    } else {
                        let anchored = lbl
                            .w(76.0)
                            .align(rune::Align::Center)
                            .pin(Some(-38.0), Some(2.0), None, None);
                        row()
                            .key(format!("{}/x-tick-row-{i}", self.key))
                            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                            .inert()
                            .child(el().grow(u).flex_basis(0.0).min_w(0.0))
                            .child(el().w(0.0).h_full().child(anchored))
                            .child(el().grow((1.0 - u).max(0.0)).flex_basis(0.0).min_w(0.0))
                    }
                }));
            let x_row = row()
                .key(format!("{}/x-axis", self.key))
                .w_full()
                .min_w(0.0)
                .pl(if self.y_axis.visible { y_axis_w + 4.0 } else { 0.0 })
                .pr(if self.y_axis_right.visible { y_right_w + 4.0 } else { 0.0 })
                .h(18.0)
                .child(x_inner);
            root_col = root_col.child(self.parts.apply_part(PlotPart::XAxis, x_row, theme));
        }

        root_col = if let Some(w) = self.width {
            root_col.w(w)
        } else {
            root_col.w_full().min_w(0.0)
        };
        let root = self.parts.apply_part(PlotPart::Root, root_col, theme);
        self.parts.apply_root(root, theme)
    }
}

fn mount_vector_group(
    key: String,
    rev: &rune::LiveRev,
    ctrl: PlotController,
    plot_theme: PlotTheme,
    layers: Vec<Rc<dyn PlotLayer>>,
) -> El {
    canvas_with_live(rev, move |box_sz, scale, mut shape| {
        let (vp, _, _, cursors, playhead, selection, trigger, _, y_right, y_right_scale, zoom_box_px) =
            ctrl.runtime_snapshot();
        let hover_px = ctrl.hover_px();
        let transform = PlotTransform::new(box_sz, vp);
        let hover_data = hover_px.map(|[hx, hy]| [transform.px_to_x(hx), transform.px_to_y(hy)]);
        shape = shape.view_box(box_sz[0].max(1.0), box_sz[1].max(1.0));
        let pctx = PlotPaintCtx {
            size: box_sz,
            scale,
            viewport: vp,
            transform,
            y_right,
            y_right_scale,
            zoom_box_px,
            hover_px,
            hover_data,
            playhead_x: playhead,
            selection_x: selection,
            cursors,
            trigger_level: trigger,
            theme: &plot_theme,
        };
        for layer in &layers {
            shape = layer.paint(&pctx, shape);
        }
        shape
    })
    .key(key)
    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
    .inert()
    .transition(Transition::none())
}

#[inline]
fn clamp_x_opt(v: f64, bounds: Option<AxisRange>) -> f64 {
    match bounds {
        Some(b) => v.clamp(b.min, b.max),
        None => v,
    }
}

fn hit_test_selection(
    x: f32,
    tf: &PlotTransform,
    selection: Option<(f64, f64)>,
) -> Option<ActiveDragKind> {
    const TOL: f32 = 8.0;
    if let Some((s0, s1)) = selection {
        let (lo, hi) = if s0 <= s1 { (s0, s1) } else { (s1, s0) };
        if (hi - lo) > tf.viewport.x.span() * 0.005 {
            if (x - tf.x_to_px(lo)).abs() <= TOL {
                return Some(ActiveDragKind::SelectionStart { start_sel: (lo, hi) });
            }
            if (x - tf.x_to_px(hi)).abs() <= TOL {
                return Some(ActiveDragKind::SelectionEnd { start_sel: (lo, hi) });
            }
        }
    }
    None
}

fn hit_test_handles(
    x: f32,
    y: f32,
    w: f32,
    tf: &PlotTransform,
    cursors: PlotCursorPair,
    trigger: Option<f32>,
    trig_yr: Option<AxisRange>,
) -> Option<ActiveDragKind> {
    const TOL: f32 = 8.0;
    if let Some(xa) = cursors.x_a
        && (x - tf.x_to_px(xa)).abs() <= TOL
    {
        return Some(ActiveDragKind::CursorXA { start: xa });
    }
    if let Some(xb) = cursors.x_b
        && (x - tf.x_to_px(xb)).abs() <= TOL
    {
        return Some(ActiveDragKind::CursorXB { start: xb });
    }
    if let Some(ya) = cursors.y_a
        && (y - tf.y_to_px(ya)).abs() <= TOL
    {
        return Some(ActiveDragKind::CursorYA { start: ya });
    }
    if let Some(yb) = cursors.y_b
        && (y - tf.y_to_px(yb)).abs() <= TOL
    {
        return Some(ActiveDragKind::CursorYB { start: yb });
    }
    if let Some(lvl) = trigger
        && x >= w - 26.0
    {
        let yr = trig_yr.unwrap_or(tf.viewport.y);
        let ty = tf.y_to_px_in_lane(f64::from(lvl), yr, ChannelLane::full());
        if (y - ty).abs() <= TOL + 2.0 {
            return Some(ActiveDragKind::TriggerLevel { start: lvl });
        }
    }
    None
}
