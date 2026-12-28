//! Reactive, zero-`thread_local!` plot controller synchronizing independent [`LiveRev`]
//! invalidation channels (`Background`, `Data`, `Overlay`) and fixed-slot [`LiveText`] axis/HUD
//! readouts without rebuilding `view()`.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use rune::{LiveRev, LiveText};

use crate::context::UiCtx;

use super::layer::PlotCursorPair;
use super::ticks::{AxisUnit, format_axis_value};
use super::viewport::{AxisRange, AxisScale, PlotBounds, PlotTransform, PlotViewport};

pub(crate) const X_TICK_SLOTS: usize = 6;
pub(crate) const Y_TICK_SLOTS: usize = 5;

#[derive(Clone, Copy, Debug)]
pub(crate) enum ActiveDragKind {
    Pan { start_vp: PlotViewport },
    BoxZoom { start_px: [f32; 2], cur_px: [f32; 2], start_vp: PlotViewport },
    ScrubPlayhead { start_ph: Option<f64> },
    SelectRange { anchor_x: f64, prev_sel: Option<(f64, f64)> },
    SelectionStart { start_sel: (f64, f64) },
    SelectionEnd { start_sel: (f64, f64) },
    CursorXA { start: f64 },
    CursorXB { start: f64 },
    CursorYA { start: f64 },
    CursorYB { start: f64 },
    TriggerLevel { start: f32 },
}

pub(crate) struct PlotRuntime {
    pub viewport: PlotViewport,
    pub default_viewport: PlotViewport,
    pub bounds: PlotBounds,
    pub x_unit: AxisUnit,
    pub y_unit: AxisUnit,
    pub y_right_range: Option<AxisRange>,
    pub y_right_scale: AxisScale,
    pub y_right_unit: AxisUnit,
    pub zoom_box_px: Option<[f32; 4]>,
    pub playhead_x: Option<f64>,
    pub selection_x: Option<(f64, f64)>,
    pub cursors: PlotCursorPair,
    pub trigger_level: Option<f32>,
    pub trigger_y_range: Option<AxisRange>,
    pub hover_px: Option<[f32; 2]>,
    pub hover_placeholder: String,
    pub canvas_size: [f32; 2],
    pub drag: Option<ActiveDragKind>,
    pub playhead_tints_data: bool,
    pub linked_revs: Vec<LiveRev>,
}

pub(crate) type PlotRuntimeSnapshot = (
    PlotViewport,
    PlotBounds,
    [f32; 2],
    PlotCursorPair,
    Option<f64>,
    Option<(f64, f64)>,
    Option<f32>,
    Option<AxisRange>,
    Option<AxisRange>,
    AxisScale,
    Option<[f32; 4]>,
);

struct PlotControllerInner {
    rt: RefCell<PlotRuntime>,
    bg_rev: LiveRev,
    data_rev: LiveRev,
    overlay_rev: LiveRev,
    x_tick_labels: [LiveText; X_TICK_SLOTS],
    y_tick_labels: [LiveText; Y_TICK_SLOTS],
    y_right_tick_labels: [LiveText; Y_TICK_SLOTS],
    hover_readout: LiveText,
    playhead_readout: LiveText,
    delta_readout: LiveText,
}

/// Shareable handle controlling a [`super::PlotCanvas`] at display refresh rate with zero
/// `view()` rebuilds.
#[derive(Clone)]
pub struct PlotController {
    inner: Rc<PlotControllerInner>,
}

impl std::fmt::Debug for PlotController {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let vp = self.inner.rt.borrow().viewport;
        f.debug_struct("PlotController").field("viewport", &vp).finish()
    }
}

impl PlotController {
    /// Creates a new controller initialized to `viewport`.
    pub fn new(viewport: PlotViewport) -> Self {
        let ctrl = Self {
            inner: Rc::new(PlotControllerInner {
                rt: RefCell::new(PlotRuntime {
                    viewport,
                    default_viewport: viewport,
                    bounds: PlotBounds::default(),
                    x_unit: AxisUnit::Plain,
                    y_unit: AxisUnit::Plain,
                    y_right_range: None,
                    y_right_scale: AxisScale::Linear,
                    y_right_unit: AxisUnit::Plain,
                    zoom_box_px: None,
                    playhead_x: None,
                    selection_x: None,
                    cursors: PlotCursorPair::default(),
                    trigger_level: None,
                    trigger_y_range: None,
                    hover_px: None,
                    hover_placeholder: String::new(),
                    canvas_size: [480.0, 180.0],
                    drag: None,
                    playhead_tints_data: false,
                    linked_revs: Vec::new(),
                }),
                bg_rev: LiveRev::new(),
                data_rev: LiveRev::new(),
                overlay_rev: LiveRev::new(),
                x_tick_labels: std::array::from_fn(|_| LiveText::new("")),
                y_tick_labels: std::array::from_fn(|_| LiveText::new("")),
                y_right_tick_labels: std::array::from_fn(|_| LiveText::new("")),
                hover_readout: LiveText::new(""),
                playhead_readout: LiveText::new(""),
                delta_readout: LiveText::new(""),
            }),
        };
        ctrl.sync_axis_labels();
        ctrl
    }

    /// Retrieves or lazily creates a scoped [`PlotController`] inside `cx.store()`.
    pub fn for_key(cx: &UiCtx, key: &str, initial: PlotViewport) -> Self {
        cx.store()
            .get_or_insert_with(cx.scope(), format!("{key}::plot_ctrl"), || Self::new(initial))
    }

    pub fn bg_rev(&self) -> &LiveRev {
        &self.inner.bg_rev
    }

    pub fn data_rev(&self) -> &LiveRev {
        &self.inner.data_rev
    }

    pub fn overlay_rev(&self) -> &LiveRev {
        &self.inner.overlay_rev
    }

    pub fn x_tick_label(&self, idx: usize) -> &LiveText {
        &self.inner.x_tick_labels[idx.min(X_TICK_SLOTS - 1)]
    }

    pub fn y_tick_label(&self, idx: usize) -> &LiveText {
        &self.inner.y_tick_labels[idx.min(Y_TICK_SLOTS - 1)]
    }

    pub fn y_right_tick_label(&self, idx: usize) -> &LiveText {
        &self.inner.y_right_tick_labels[idx.min(Y_TICK_SLOTS - 1)]
    }

    pub fn y_right_range(&self) -> Option<AxisRange> {
        self.inner.rt.borrow().y_right_range
    }

    pub fn y_right_scale(&self) -> AxisScale {
        self.inner.rt.borrow().y_right_scale
    }

    pub fn zoom_box_px(&self) -> Option<[f32; 4]> {
        self.inner.rt.borrow().zoom_box_px
    }

    pub fn set_zoom_box_px(&self, rect: Option<[f32; 4]>) {
        let changed = {
            let mut rt = self.inner.rt.borrow_mut();
            if rt.zoom_box_px == rect {
                false
            } else {
                rt.zoom_box_px = rect;
                true
            }
        };
        if changed {
            self.inner.overlay_rev.bump();
        }
    }

    /// Configures the optional secondary right Y-axis (`range = None` disables it).
    pub fn set_y_right(&self, range: Option<AxisRange>, scale: AxisScale, unit: AxisUnit) {
        let changed = {
            let mut rt = self.inner.rt.borrow_mut();
            let same_r = rt.y_right_range == range;
            let same_s = rt.y_right_scale == scale;
            rt.y_right_range = range;
            rt.y_right_scale = scale;
            rt.y_right_unit = unit;
            !(same_r && same_s)
        };
        self.sync_axis_labels();
        if changed {
            self.bump_all();
        }
    }

    /// Switches X-axis scale between `Linear` and `Log10`, safely clamping positive bounds when needed.
    pub fn set_x_scale(&self, scale: AxisScale) {
        let y_scale = self.inner.rt.borrow().viewport.y_scale;
        self.set_scales(scale, y_scale);
    }

    /// Switches Y-axis scale between `Linear` and `Log10`, safely clamping positive bounds when needed.
    pub fn set_y_scale(&self, scale: AxisScale) {
        let x_scale = self.inner.rt.borrow().viewport.x_scale;
        self.set_scales(x_scale, scale);
    }

    /// Switches both axis scales atomically and refreshes ticks and layers.
    pub fn set_scales(&self, x_scale: AxisScale, y_scale: AxisScale) {
        let changed = {
            let mut rt = self.inner.rt.borrow_mut();
            let mut vp = rt.viewport;
            if x_scale == AxisScale::Log10 && vp.x.min <= 0.0 {
                let hi = vp.x.max.max(10.0);
                vp.x = AxisRange::new((hi * 1e-3).max(1e-3), hi);
            }
            if y_scale == AxisScale::Log10 && vp.y.min <= 0.0 {
                let hi = vp.y.max.max(10.0);
                vp.y = AxisRange::new((hi * 1e-3).max(1e-3), hi);
            }
            vp.x_scale = x_scale;
            vp.y_scale = y_scale;
            if rt.viewport == vp {
                false
            } else {
                rt.viewport = vp;
                true
            }
        };
        if changed {
            self.sync_axis_labels();
            self.sync_hover_readout();
            self.bump_all();
        }
    }

    pub fn hover_readout(&self) -> &LiveText {
        &self.inner.hover_readout
    }

    pub fn playhead_readout(&self) -> &LiveText {
        &self.inner.playhead_readout
    }

    pub fn delta_readout(&self) -> &LiveText {
        &self.inner.delta_readout
    }

    /// Registers an external layer [`LiveRev`] so viewport pan/zoom/reset also wake that layer.
    /// Deduplicated by underlying `Arc` pointer identity.
    pub fn link_rev(&self, rev: LiveRev) {
        let mut rt = self.inner.rt.borrow_mut();
        if !rt.linked_revs.iter().any(|existing| Arc::ptr_eq(&existing.source, &rev.source)) {
            rt.linked_revs.push(rev);
        }
    }

    pub fn set_playhead_tints_data(&self, enabled: bool) {
        self.inner.rt.borrow_mut().playhead_tints_data = enabled;
    }

    pub fn set_bounds(&self, bounds: PlotBounds) {
        let mut rt = self.inner.rt.borrow_mut();
        rt.bounds = bounds;
    }

    pub fn default_viewport(&self) -> PlotViewport {
        self.inner.rt.borrow().default_viewport
    }

    pub fn set_default_viewport(&self, vp: PlotViewport) {
        self.inner.rt.borrow_mut().default_viewport = vp;
    }

    pub fn set_hover_placeholder(&self, placeholder: impl Into<String>) {
        let next = placeholder.into();
        let update_live = {
            let mut rt = self.inner.rt.borrow_mut();
            if rt.hover_placeholder == next {
                false
            } else {
                rt.hover_placeholder = next;
                rt.hover_px.is_none()
            }
        };
        if update_live {
            let ph = self.inner.rt.borrow().hover_placeholder.clone();
            self.inner.hover_readout.set(ph);
        }
    }

    pub fn set_units(&self, x_unit: AxisUnit, y_unit: AxisUnit) {
        {
            let mut rt = self.inner.rt.borrow_mut();
            rt.x_unit = x_unit;
            rt.y_unit = y_unit;
        }
        self.sync_axis_labels();
        self.sync_playhead_readout();
        self.sync_delta_readout();
    }

    pub fn set_trigger_y_range(&self, range: Option<AxisRange>) {
        self.inner.rt.borrow_mut().trigger_y_range = range;
    }

    pub fn viewport(&self) -> PlotViewport {
        self.inner.rt.borrow().viewport
    }

    pub fn bounds(&self) -> PlotBounds {
        self.inner.rt.borrow().bounds
    }

    pub fn playhead_x(&self) -> Option<f64> {
        self.inner.rt.borrow().playhead_x
    }

    pub fn selection_x(&self) -> Option<(f64, f64)> {
        self.inner.rt.borrow().selection_x
    }

    pub fn cursors(&self) -> PlotCursorPair {
        self.inner.rt.borrow().cursors
    }

    pub fn trigger_level(&self) -> Option<f32> {
        self.inner.rt.borrow().trigger_level
    }

    pub fn hover_px(&self) -> Option<[f32; 2]> {
        self.inner.rt.borrow().hover_px
    }

    pub fn canvas_size(&self) -> [f32; 2] {
        self.inner.rt.borrow().canvas_size
    }

    pub(crate) fn set_canvas_size(&self, size: [f32; 2]) -> bool {
        let mut rt = self.inner.rt.borrow_mut();
        if size[0] > 4.0
            && size[1] > 4.0
            && ((rt.canvas_size[0] - size[0]).abs() > 0.5 || (rt.canvas_size[1] - size[1]).abs() > 0.5)
        {
            rt.canvas_size = size;
            true
        } else {
            false
        }
    }

    pub(crate) fn active_drag(&self) -> Option<ActiveDragKind> {
        self.inner.rt.borrow().drag
    }

    pub(crate) fn set_active_drag(&self, drag: Option<ActiveDragKind>) {
        self.inner.rt.borrow_mut().drag = drag;
    }

    pub(crate) fn runtime_snapshot(&self) -> PlotRuntimeSnapshot {
        let rt = self.inner.rt.borrow();
        (
            rt.viewport,
            rt.bounds,
            rt.canvas_size,
            rt.cursors,
            rt.playhead_x,
            rt.selection_x,
            rt.trigger_level,
            rt.trigger_y_range,
            rt.y_right_range,
            rt.y_right_scale,
            rt.zoom_box_px,
        )
    }

    /// Sets the active viewport, refreshes axis `LiveText` slots, and wakes all layers.
    pub fn set_viewport(&self, viewport: PlotViewport) {
        let changed = {
            let mut rt = self.inner.rt.borrow_mut();
            let clamped = viewport.clamp_within(&rt.bounds);
            if clamped == rt.viewport {
                false
            } else {
                rt.viewport = clamped;
                true
            }
        };
        if changed {
            self.sync_axis_labels();
            self.sync_hover_readout();
            self.bump_all();
        }
    }

    /// Zooms X around `anchor` (`factor > 1.0` zooms in).
    pub fn zoom_x_around(&self, anchor: f64, factor: f64) -> PlotViewport {
        let next = {
            let rt = self.inner.rt.borrow();
            let x = rt.viewport.x.zoom_around_scaled(
                anchor,
                factor,
                rt.bounds.min_x_span,
                rt.bounds.max_x_span,
                rt.bounds.x,
                rt.viewport.x_scale,
            );
            PlotViewport { x, ..rt.viewport }
        };
        self.set_viewport(next);
        next
    }

    /// Zooms Y around `anchor` (`factor > 1.0` zooms in).
    pub fn zoom_y_around(&self, anchor: f64, factor: f64) -> PlotViewport {
        let next = {
            let rt = self.inner.rt.borrow();
            let y = rt.viewport.y.zoom_around_scaled(
                anchor,
                factor,
                rt.bounds.min_y_span,
                rt.bounds.max_y_span,
                rt.bounds.y,
                rt.viewport.y_scale,
            );
            PlotViewport { y, ..rt.viewport }
        };
        self.set_viewport(next);
        next
    }

    /// Shifts X range by `delta_x` data units.
    pub fn pan_x(&self, delta_x: f64) -> PlotViewport {
        let next = {
            let rt = self.inner.rt.borrow();
            PlotViewport {
                x: rt.viewport.x.pan_by(delta_x, rt.bounds.x),
                ..rt.viewport
            }
        };
        self.set_viewport(next);
        next
    }

    /// Shifts Y range by `delta_y` data units.
    pub fn pan_y(&self, delta_y: f64) -> PlotViewport {
        let next = {
            let rt = self.inner.rt.borrow();
            PlotViewport {
                y: rt.viewport.y.pan_by(delta_y, rt.bounds.y),
                ..rt.viewport
            }
        };
        self.set_viewport(next);
        next
    }

    /// Restores the initial/default viewport.
    pub fn reset_viewport(&self) -> PlotViewport {
        let def = self.inner.rt.borrow().default_viewport;
        self.set_viewport(def);
        def
    }

    /// Updates the playhead position (waking overlay, plus data layers when `playhead_tints_data`).
    pub fn set_playhead(&self, x: Option<f64>) {
        let (changed, tint_data, linked) = {
            let mut rt = self.inner.rt.borrow_mut();
            let same = match (rt.playhead_x, x) {
                (Some(a), Some(b)) => (a - b).abs() < 1e-9,
                (None, None) => true,
                _ => false,
            };
            if same {
                (false, false, Vec::new())
            } else {
                rt.playhead_x = x;
                let rev_list = if rt.playhead_tints_data {
                    rt.linked_revs.clone()
                } else {
                    Vec::new()
                };
                (true, rt.playhead_tints_data, rev_list)
            }
        };
        if changed {
            self.sync_playhead_readout();
            self.inner.overlay_rev.bump();
            if tint_data {
                self.inner.data_rev.bump();
                for r in linked {
                    r.bump();
                }
            }
        }
    }

    /// Sets the active selection/loop range `[x0, x1]`.
    pub fn set_selection(&self, range: Option<(f64, f64)>) {
        let changed = {
            let mut rt = self.inner.rt.borrow_mut();
            let norm = range.map(|(a, b)| if a <= b { (a, b) } else { (b, a) });
            if rt.selection_x == norm {
                false
            } else {
                rt.selection_x = norm;
                true
            }
        };
        if changed {
            self.sync_delta_readout();
            self.inner.overlay_rev.bump();
        }
    }

    /// Sets the A/B measurement cursors and refreshes `delta_readout`.
    pub fn set_cursors(&self, cursors: PlotCursorPair) {
        let changed = {
            let mut rt = self.inner.rt.borrow_mut();
            if rt.cursors == cursors {
                false
            } else {
                rt.cursors = cursors;
                true
            }
        };
        if changed {
            self.sync_delta_readout();
            self.inner.overlay_rev.bump();
        }
    }

    /// Updates the horizontal trigger line value.
    pub fn set_trigger_level(&self, level: Option<f32>) {
        let changed = {
            let mut rt = self.inner.rt.borrow_mut();
            if rt.trigger_level == level {
                false
            } else {
                rt.trigger_level = level;
                true
            }
        };
        if changed {
            self.inner.overlay_rev.bump();
        }
    }

    /// Updates hover pointer position, waking strictly `overlay_rev` and `hover_readout`.
    pub fn set_hover_px(&self, pos: Option<[f32; 2]>) {
        let changed = {
            let mut rt = self.inner.rt.borrow_mut();
            if rt.hover_px == pos {
                false
            } else {
                rt.hover_px = pos;
                true
            }
        };
        if changed {
            self.sync_hover_readout();
            self.inner.overlay_rev.bump();
        }
    }

    pub fn bump_data(&self) {
        let linked = self.inner.rt.borrow().linked_revs.clone();
        self.inner.data_rev.bump();
        for r in linked {
            r.bump();
        }
    }

    pub fn bump_overlay(&self) {
        self.inner.overlay_rev.bump();
    }

    pub fn bump_all(&self) {
        let linked = self.inner.rt.borrow().linked_revs.clone();
        self.inner.bg_rev.bump();
        self.inner.data_rev.bump();
        self.inner.overlay_rev.bump();
        for r in linked {
            r.bump();
        }
    }

    pub fn sync_axis_labels(&self) {
        let (vp, x_unit, y_unit, yr_range, yr_scale, yr_unit) = {
            let rt = self.inner.rt.borrow();
            (
                rt.viewport,
                rt.x_unit.clone(),
                rt.y_unit.clone(),
                rt.y_right_range,
                rt.y_right_scale,
                rt.y_right_unit.clone(),
            )
        };
        let x_span = vp.x.span();
        for (i, slot) in self.inner.x_tick_labels.iter().enumerate() {
            let u = i as f64 / (X_TICK_SLOTS - 1) as f64;
            let val = vp.x.denormalize(u, vp.x_scale);
            slot.set(format_axis_value(val, x_span, &x_unit));
        }
        let y_span = vp.y.span();
        for (j, slot) in self.inner.y_tick_labels.iter().enumerate() {
            let u = 1.0 - (j as f64 / (Y_TICK_SLOTS - 1) as f64);
            let val = vp.y.denormalize(u, vp.y_scale);
            slot.set(format_axis_value(val, y_span, &y_unit));
        }
        if let Some(rr) = yr_range {
            let r_span = rr.span();
            for (j, slot) in self.inner.y_right_tick_labels.iter().enumerate() {
                let u = 1.0 - (j as f64 / (Y_TICK_SLOTS - 1) as f64);
                let val = rr.denormalize(u, yr_scale);
                slot.set(format_axis_value(val, r_span, &yr_unit));
            }
        } else {
            for slot in &self.inner.y_right_tick_labels {
                slot.set("");
            }
        }
    }

    fn sync_hover_readout(&self) {
        let (hover_px, size, vp, x_unit, y_unit, placeholder) = {
            let rt = self.inner.rt.borrow();
            (
                rt.hover_px,
                rt.canvas_size,
                rt.viewport,
                rt.x_unit.clone(),
                rt.y_unit.clone(),
                rt.hover_placeholder.clone(),
            )
        };
        if let Some([hx, hy]) = hover_px {
            let tx = PlotTransform::new(size, vp);
            let xd = tx.px_to_x(hx);
            let yd = tx.px_to_y(hy);
            let xs = format_axis_value(xd, vp.x.span(), &x_unit);
            let ys = format_axis_value(yd, vp.y.span(), &y_unit);
            self.inner.hover_readout.set(format!("{xs}  |  {ys}"));
        } else {
            self.inner.hover_readout.set(placeholder);
        }
    }

    fn sync_playhead_readout(&self) {
        let (ph, vp, bounds_x, x_unit) = {
            let rt = self.inner.rt.borrow();
            (rt.playhead_x, rt.viewport, rt.bounds.x, rt.x_unit.clone())
        };
        if let Some(p) = ph {
            let ref_range = bounds_x.unwrap_or(vp.x);
            let cur = format_axis_value(p, ref_range.span(), &x_unit);
            let total = format_axis_value(ref_range.max, ref_range.span(), &x_unit);
            self.inner.playhead_readout.set(format!("{cur} / {total}"));
        } else {
            self.inner.playhead_readout.set("");
        }
    }

    fn sync_delta_readout(&self) {
        let (cursors, sel, x_unit, y_unit, vp) = {
            let rt = self.inner.rt.borrow();
            (rt.cursors, rt.selection_x, rt.x_unit.clone(), rt.y_unit.clone(), rt.viewport)
        };
        let mut parts: Vec<String> = Vec::with_capacity(4);
        if let Some(dx) = cursors.delta_x() {
            parts.push(format!("ΔX {}", format_axis_value(dx, dx.max(vp.x.span() * 0.1), &x_unit)));
            if matches!(x_unit, AxisUnit::Seconds | AxisUnit::Timecode)
                && let Some(hz) = cursors.freq_hz()
            {
                parts.push(format!("1/ΔX {}", format_axis_value(hz, hz, &AxisUnit::FrequencyHz)));
            }
        }
        if let Some(dy) = cursors.delta_y() {
            parts.push(format!("ΔY {}", format_axis_value(dy, vp.y.span(), &y_unit)));
        }
        if let Some(slope) = cursors.slope() {
            let mag = slope.abs();
            let s_txt = if mag >= 1000.0 {
                format!("{slope:.0}")
            } else if mag >= 10.0 {
                format!("{slope:.2}")
            } else {
                format!("{slope:.3}")
            };
            parts.push(format!("ΔY/ΔX {s_txt}"));
        }
        if parts.is_empty()
            && let Some((a, b)) = sel
            && (b - a).abs() > 1e-6
        {
            let dur = (b - a).abs();
            parts.push(format!(
                "{} – {} (Δ {})",
                format_axis_value(a, vp.x.span(), &x_unit),
                format_axis_value(b, vp.x.span(), &x_unit),
                format_axis_value(dur, vp.x.span(), &x_unit),
            ));
        }
        self.inner.delta_readout.set(parts.join("  ·  "));
    }
}
