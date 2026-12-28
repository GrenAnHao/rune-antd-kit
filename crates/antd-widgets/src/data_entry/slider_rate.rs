//! Ant Design `Slider` (single, dual-thumb range, multi-handle, editable add/remove, horizontal &
//! vertical, marks, tooltip, reverse, draggable track, per-handle disable, `SliderPart`) and `Rate`.

#[path = "rate.rs"]
mod rate;

pub use rate::{Rate, RatePart};

use std::rc::Rc;

use rune::{
    Color, Cursor, Drag, DragHandler, El, Key, KeyEvent, KeyHandler, Phase, StepHandler, Tx, col,
    el, row, text,
};

use crate::context::UiCtx;
use crate::primitives::{ConcentricRing, PartModifiers};
use crate::theme::{AntTheme, AntThemeExt};

/// Ant Design `Slider` supporting single, dual-thumb range, 2+ multi-handle, `editable` dynamic
/// add/remove handles, per-handle `disabled_handles`, horizontal & vertical orientations, reverse
/// axis, 1:1 mouse drag with Escape cancel, keyboard steps, marks, `tip_formatter`,
/// `on_change_complete`, `SliderPart`, and uncontrolled fallback.
pub struct Slider {
    key: String,
    values: Vec<f32>,
    range_mode: bool,
    multi_mode: bool,
    min: f32,
    max: f32,
    step: f32,
    width: Option<f32>,
    height: Option<f32>,
    disabled: bool,
    disabled_handles: Vec<bool>,
    included: bool,
    reverse: bool,
    vertical: bool,
    dots: bool,
    marks_only: bool,
    draggable_track: bool,
    editable: bool,
    min_count: usize,
    max_count: Option<usize>,
    tooltip_mode: TooltipMode,
    tip_format: TipFormat,
    marks: Vec<SliderMark>,
    on_change: Option<SliderEmit>,
    on_range_change: Option<SliderRangeEmit>,
    on_multi_change: Option<MultiEmit>,
    on_change_complete: Option<SliderEmit>,
    on_range_change_complete: Option<SliderRangeEmit>,
    on_multi_change_complete: Option<MultiEmit>,
    parts: PartModifiers<SliderPart>,
}

type SliderEmit = Rc<dyn Fn(rune::StateAccess<'_>, f32, &mut Tx)>;
type SliderRangeEmit = Rc<dyn Fn(rune::StateAccess<'_>, f32, f32, &mut Tx)>;

impl Slider {
    /// Creates a single-thumb `Slider` initialized at `value`.
    pub fn new(key: impl Into<String>, value: f32) -> Self {
        Self {
            key: key.into(),
            values: vec![value],
            range_mode: false,
            multi_mode: false,
            min: 0.0,
            max: 100.0,
            step: 1.0,
            width: None,
            height: None,
            disabled: false,
            disabled_handles: Vec::new(),
            included: true,
            reverse: false,
            vertical: false,
            dots: false,
            marks_only: false,
            draggable_track: false,
            editable: false,
            min_count: 1,
            max_count: None,
            tooltip_mode: TooltipMode::Hover,
            tip_format: TipFormat::Default,
            marks: Vec::new(),
            on_change: None,
            on_range_change: None,
            on_multi_change: None,
            on_change_complete: None,
            on_range_change_complete: None,
            on_multi_change_complete: None,
            parts: PartModifiers::new(),
        }
    }

    /// Creates a dual-thumb range `Slider` initialized at `(low, high)`.
    pub fn new_range(key: impl Into<String>, low: f32, high: f32) -> Self {
        let mut s = Self::new(key, low);
        s.values = vec![low.min(high), low.max(high)];
        s.range_mode = true;
        s
    }

    /// Creates a multi-handle range `Slider` initialized with 2+ sorted stops (`multiple`).
    pub fn new_multi(key: impl Into<String>, values: Vec<f32>) -> Self {
        let mut sorted = if values.is_empty() { vec![0.0] } else { values };
        sorted.sort_by(f32::total_cmp);
        let first = sorted[0];
        let mut s = Self::new(key, first);
        s.values = sorted;
        s.range_mode = true;
        s.multi_mode = true;
        s
    }

    /// Switches this `Slider` into dual-thumb range mode with `(low, high)`.
    pub fn values(mut self, low: f32, high: f32) -> Self {
        self.values = vec![low.min(high), low.max(high)];
        self.range_mode = true;
        self
    }

    /// Configures 2+ multi-handle values (`range` mode).
    pub fn multi_values(mut self, mut vals: Vec<f32>) -> Self {
        if vals.is_empty() {
            vals.push(self.min);
        }
        vals.sort_by(f32::total_cmp);
        self.values = vals;
        self.range_mode = true;
        self.multi_mode = true;
        self
    }

    pub fn range(mut self, min: f32, max: f32) -> Self {
        self.min = min;
        self.max = max.max(min + 0.001);
        self
    }

    pub fn min(mut self, min: f32) -> Self {
        self.min = min;
        if self.max <= min {
            self.max = min + 1.0;
        }
        self
    }

    pub fn max(mut self, max: f32) -> Self {
        self.max = max.max(self.min + 0.001);
        self
    }

    pub fn step(mut self, step: f32) -> Self {
        self.step = step.max(0.001);
        self
    }

    pub fn width(mut self, width: f32) -> Self { self.width = Some(width.max(48.0)); self }
    pub fn height(mut self, height: f32) -> Self { self.height = Some(height.max(64.0)); self }
    pub fn disabled(mut self, disabled: bool) -> Self { self.disabled = disabled; self }
    pub fn disabled_handles(mut self, per_handle: Vec<bool>) -> Self { self.disabled_handles = per_handle; self }
    pub fn included(mut self, included: bool) -> Self { self.included = included; self }
    pub fn reverse(mut self, reverse: bool) -> Self { self.reverse = reverse; self }
    pub fn vertical(mut self, vertical: bool) -> Self { self.vertical = vertical; self }
    pub fn dots(mut self, dots: bool) -> Self { self.dots = dots; self }
    pub fn marks_only(mut self, only: bool) -> Self { self.marks_only = only; self }
    pub fn draggable_track(mut self, draggable: bool) -> Self { self.draggable_track = draggable; self }
    pub fn editable(mut self, editable: bool) -> Self {
        self.editable = editable;
        if editable {
            self.range_mode = true;
            self.multi_mode = true;
        }
        self
    }
    pub fn min_count(mut self, min_c: usize) -> Self { self.min_count = min_c.max(1); self }
    pub fn max_count(mut self, max_c: usize) -> Self { self.max_count = Some(max_c.max(1)); self }

    pub fn tooltip(mut self, show: bool) -> Self {
        self.tooltip_mode = if show { TooltipMode::Hover } else { TooltipMode::Hidden };
        self
    }

    pub fn tooltip_open(mut self, open: bool) -> Self {
        self.tooltip_mode = if open { TooltipMode::Always } else { TooltipMode::Hidden };
        self
    }

    pub fn tip_formatter(mut self, f: impl Fn(f32) -> String + 'static) -> Self {
        self.tip_format = TipFormat::Custom(Rc::new(f));
        self
    }

    /// Disables the handle tooltip (`tooltip={{ formatter: null }}`).
    pub fn tip_formatter_none(mut self) -> Self {
        self.tip_format = TipFormat::Hidden;
        self
    }

    pub fn marks(mut self, marks: Vec<(f32, impl Into<String>)>) -> Self {
        self.marks = marks
            .into_iter()
            .map(|(value, label)| SliderMark { value, label: label.into(), color: None, strong: false })
            .collect();
        self
    }

    pub fn mark_styled(mut self, value: f32, label: impl Into<String>, color: Color, strong: bool) -> Self {
        self.marks.push(SliderMark { value, label: label.into(), color: Some(color), strong });
        self
    }

    pub fn on_change<S: 'static>(mut self, f: impl Fn(&mut S, f32, &mut Tx) + 'static) -> Self {
        self.on_change = Some(Rc::new(move |s: rune::StateAccess<'_>, v, tx| f(s.downcast::<S>(), v, tx)));
        self
    }

    pub fn on_range_change<S: 'static>(mut self, f: impl Fn(&mut S, f32, f32, &mut Tx) + 'static) -> Self {
        self.on_range_change = Some(Rc::new(move |s: rune::StateAccess<'_>, lo, hi, tx| f(s.downcast::<S>(), lo, hi, tx)));
        self
    }

    pub fn on_multi_change<S: 'static>(mut self, f: impl Fn(&mut S, Vec<f32>, &mut Tx) + 'static) -> Self {
        self.on_multi_change = Some(Rc::new(move |s: rune::StateAccess<'_>, vals, tx| f(s.downcast::<S>(), vals, tx)));
        self
    }

    pub fn on_change_complete<S: 'static>(mut self, f: impl Fn(&mut S, f32, &mut Tx) + 'static) -> Self {
        self.on_change_complete = Some(Rc::new(move |s: rune::StateAccess<'_>, v, tx| f(s.downcast::<S>(), v, tx)));
        self
    }

    pub fn on_range_change_complete<S: 'static>(mut self, f: impl Fn(&mut S, f32, f32, &mut Tx) + 'static) -> Self {
        self.on_range_change_complete = Some(Rc::new(move |s: rune::StateAccess<'_>, lo, hi, tx| f(s.downcast::<S>(), lo, hi, tx)));
        self
    }

    pub fn on_multi_change_complete<S: 'static>(mut self, f: impl Fn(&mut S, Vec<f32>, &mut Tx) + 'static) -> Self {
        self.on_multi_change_complete = Some(Rc::new(move |s: rune::StateAccess<'_>, vals, tx| f(s.downcast::<S>(), vals, tx)));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<SliderPart>) -> Self { self.parts.extend_from(parts); self }
    pub fn map_part(mut self, part: SliderPart, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self {
        self.parts.push_part(part, f); self
    }
    pub fn map_root(mut self, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self {
        self.parts.push_root(f); self
    }

    pub fn build(mut self, cx: &UiCtx) -> El {
        self.disabled = self.disabled || cx.field_disabled();
        let store = cx.store();
        let scope = cx.scope();

        let controlled_val =
            self.on_change.is_some() || self.on_range_change.is_some() || self.on_multi_change.is_some();
        let cur_values = if controlled_val {
            self.values
        } else {
            store
                .get::<SliderUiState>(scope, &self.key)
                .and_then(|u| u.values)
                .unwrap_or(self.values)
        };

        let (k_e, store_e, scope_e) = (self.key.clone(), store.clone(), scope.to_owned());
        let (uc_s, uc_r, uc_m) = (self.on_change, self.on_range_change, self.on_multi_change);
        let emit_live: MultiEmit = Rc::new(move |mut s, vals, tx| {
            if let Some(cb) = &uc_m {
                cb(s.reborrow(), vals.clone(), tx);
            } else if let Some(cb) = &uc_r {
                let lo = vals.first().copied().unwrap_or(0.0);
                let hi = vals.last().copied().unwrap_or(lo);
                cb(s.reborrow(), lo, hi, tx);
            } else if let Some(cb) = &uc_s {
                cb(s.reborrow(), vals.first().copied().unwrap_or(0.0), tx);
            } else {
                store_e.update(&scope_e, &k_e, SliderUiState::default, |u| u.values = Some(vals));
            }
        });

        let (ud_s, ud_r, ud_m) = (
            self.on_change_complete,
            self.on_range_change_complete,
            self.on_multi_change_complete,
        );
        let emit_done: MultiEmit = Rc::new(move |mut s, vals, tx| {
            if let Some(cb) = &ud_m {
                cb(s.reborrow(), vals.clone(), tx);
            }
            if let Some(cb) = &ud_r {
                let lo = vals.first().copied().unwrap_or(0.0);
                let hi = vals.last().copied().unwrap_or(lo);
                cb(s.reborrow(), lo, hi, tx);
            }
            if let Some(cb) = &ud_s {
                cb(s, vals.first().copied().unwrap_or(0.0), tx);
            }
        });

        let spec = SliderRenderSpec {
            key: self.key,
            min: self.min,
            max: self.max,
            step: self.step,
            width: self.width,
            height: self.height,
            disabled: self.disabled,
            disabled_handles: self.disabled_handles,
            included: self.included,
            reverse: self.reverse,
            vertical: self.vertical,
            dots: self.dots,
            marks_only: self.marks_only,
            draggable_track: self.draggable_track,
            editable: self.editable,
            min_count: self.min_count,
            max_count: self.max_count,
            single_handle_key: !self.range_mode && !self.multi_mode && !self.editable,
            tooltip_mode: self.tooltip_mode,
            tip_format: self.tip_format,
            marks: self.marks,
            parts: self.parts,
        };
        build_slider(spec, cur_values, emit_live, emit_done, cx)
    }
}

// ─── Merged from `slider_types.rs` ────────────────────────────────────────────────

const HANDLE_SZ: f32 = 14.0;
const HANDLE_R: f32 = HANDLE_SZ * 0.5;
const DOT_SZ: f32 = 8.0;
const DOT_INSET: f32 = HANDLE_R - DOT_SZ * 0.5;

/// Stabilized semantic sub-parts for `Slider`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SliderPart {
    Root,
    Rail,
    Track,
    Tracks,
    Handle,
    Tooltip,
    Marks,
}

#[derive(Clone, Copy)]
struct SliderRect([f32; 4]);

#[derive(Clone, Default)]
struct SliderUiState {
    pub(crate) values: Option<Vec<f32>>,
    pub(crate) active: usize,
    pub(crate) drag_snapshot: Option<Vec<f32>>,
    pub(crate) drag_base: Option<Vec<f32>>,
    pub(crate) drag_added: bool,
}

struct SliderMark {
    pub(crate) value: f32,
    pub(crate) label: String,
    pub(crate) color: Option<Color>,
    pub(crate) strong: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TooltipMode {
    Hover,
    Always,
    Hidden,
}

#[derive(Clone)]
enum TipFormat {
    Default,
    Hidden,
    Custom(Rc<dyn Fn(f32) -> String>),
}

type MultiEmit = Rc<dyn Fn(rune::StateAccess<'_>, Vec<f32>, &mut Tx)>;

struct SliderRenderSpec {
    pub(crate) key: String,
    pub(crate) min: f32,
    pub(crate) max: f32,
    pub(crate) step: f32,
    pub(crate) width: Option<f32>,
    pub(crate) height: Option<f32>,
    pub(crate) disabled: bool,
    pub(crate) disabled_handles: Vec<bool>,
    pub(crate) included: bool,
    pub(crate) reverse: bool,
    pub(crate) vertical: bool,
    pub(crate) dots: bool,
    pub(crate) marks_only: bool,
    pub(crate) draggable_track: bool,
    pub(crate) editable: bool,
    pub(crate) min_count: usize,
    pub(crate) max_count: Option<usize>,
    pub(crate) single_handle_key: bool,
    pub(crate) tooltip_mode: TooltipMode,
    pub(crate) tip_format: TipFormat,
    pub(crate) marks: Vec<SliderMark>,
    pub(crate) parts: PartModifiers<SliderPart>,
}

impl SliderRenderSpec {
    pub(crate) fn is_handle_disabled(&self, idx: usize) -> bool {
        self.disabled || self.disabled_handles.get(idx).copied().unwrap_or(false)
    }

    pub(crate) fn tooltip_visible(&self) -> bool {
        self.tooltip_mode != TooltipMode::Hidden && !matches!(self.tip_format, TipFormat::Hidden)
    }
}

fn format_slider_value(v: f32, step: f32, fmt: &TipFormat) -> String {
    if let TipFormat::Custom(f) = fmt {
        return f(v);
    }
    if step >= 1.0 || (v - v.round()).abs() < 1e-3 {
        format!("{:.0}", v.round())
    } else if step >= 0.1 {
        format!("{v:.1}")
    } else {
        format!("{v:.2}")
    }
}

fn value_to_axis(v: f32, min_v: f32, max_v: f32, reverse: bool, vertical: bool) -> f32 {
    let norm = ((v - min_v) / (max_v - min_v).max(1e-6)).clamp(0.0, 1.0);
    if vertical {
        if reverse { norm } else { 1.0 - norm }
    } else if reverse {
        1.0 - norm
    } else {
        norm
    }
}

fn snap_value(
    raw: f32,
    min_v: f32,
    max_v: f32,
    step: f32,
    marks_only: bool,
    mark_vals: &[f32],
) -> f32 {
    if marks_only && !mark_vals.is_empty() {
        return mark_vals
            .iter()
            .copied()
            .min_by(|a, b| (a - raw).abs().total_cmp(&(b - raw).abs()))
            .unwrap_or(min_v)
            .clamp(min_v, max_v);
    }
    (((raw - min_v) / step).round() * step + min_v).clamp(min_v, max_v)
}

// Private pointer-offset to slider-value conversion helper.
#[allow(clippy::too_many_arguments)]
fn pixel_to_value(
    local_pos: f32,
    usable: f32,
    min_v: f32,
    max_v: f32,
    step: f32,
    marks_only: bool,
    mark_vals: &[f32],
    reverse: bool,
    vertical: bool,
) -> f32 {
    let axis = ((local_pos - HANDLE_R) / usable.max(1.0)).clamp(0.0, 1.0);
    let norm = if vertical {
        if reverse { axis } else { 1.0 - axis }
    } else if reverse {
        1.0 - axis
    } else {
        axis
    };
    let raw = min_v + norm * (max_v - min_v).max(1e-6);
    snap_value(raw, min_v, max_v, step, marks_only, mark_vals)
}

fn step_in_marks(
    cur: f32,
    delta: isize,
    min_v: f32,
    max_v: f32,
    step: f32,
    marks_only: bool,
    marks: &[f32],
) -> f32 {
    if marks_only && !marks.is_empty() {
        let mut sorted = marks.to_vec();
        sorted.sort_by(f32::total_cmp);
        sorted.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
        let idx = sorted
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| (*a - cur).abs().total_cmp(&(*b - cur).abs()))
            .map_or(0, |(i, _)| i);
        let next = (idx as isize + delta).clamp(0, sorted.len().saturating_sub(1) as isize) as usize;
        return sorted[next].clamp(min_v, max_v);
    }
    (cur + (delta as f32) * step).clamp(min_v, max_v)
}

fn insert_sorted_with_active(base: &[f32], val: f32) -> (Vec<f32>, usize) {
    let mut out = base.to_vec();
    let pos = out.iter().position(|&x| val < x).unwrap_or(out.len());
    out.insert(pos, val);
    (out, pos)
}

// ─── Merged from `slider_drag.rs` ────────────────────────────────────────────────

fn attach_slider_interactions(
    mut bar: El,
    spec: &SliderRenderSpec,
    cur_values: Vec<f32>,
    mark_vals: Vec<f32>,
    emit_live: MultiEmit,
    emit_done: MultiEmit,
    cx: &UiCtx,
) -> El {
    let store = cx.store().clone();
    let scope = cx.scope().to_owned();
    let all_handles_disabled = !cur_values.is_empty()
        && (0..cur_values.len()).all(|i| spec.is_handle_disabled(i));

    if spec.disabled || all_handles_disabled {
        return bar.disabled(true).cursor(Cursor::NotAllowed);
    }

    bar = bar.hover_group().cursor(Cursor::Pointer);
    let (min_v, max_v, step) = (spec.min, spec.max, spec.step);
    let (rev, vert, mo) = (spec.reverse, spec.vertical, spec.marks_only);
    let (drag_track, editable, min_count, max_count) =
        (spec.draggable_track, spec.editable, spec.min_count, spec.max_count);
    let disabled_handles = spec.disabled_handles.clone();
    let dir_sign: isize = if rev { -1 } else { 1 };

    // Keyboard handler: Space cycles enabled handles, arrows step active handle, Delete removes handle when editable
    let (k_kb, st_kb, sc_kb) = (spec.key.clone(), store.clone(), scope.clone());
    let (vals_kb, dis_kb, mv_kb) = (cur_values.clone(), disabled_handles.clone(), mark_vals.clone());
    let (live_kb, done_kb) = (emit_live.clone(), emit_done.clone());

    bar = bar.on_key_handler(KeyHandler::from_erased(move |mut s, ev: &KeyEvent, tx| {
        if vals_kb.is_empty() {
            return false;
        }
        let enabled_indices: Vec<usize> = (0..vals_kb.len())
            .filter(|i| !dis_kb.get(*i).copied().unwrap_or(false))
            .collect();
        if enabled_indices.is_empty() {
            return false;
        }
        let cur_active = st_kb
            .get::<SliderUiState>(&sc_kb, &k_kb)
            .map(|u| u.active)
            .filter(|i| enabled_indices.contains(i))
            .unwrap_or_else(|| *enabled_indices.last().unwrap_or(&0));

        if matches!(&ev.key, Key::Text(t) if t == " ") && enabled_indices.len() > 1 {
            let pos = enabled_indices.iter().position(|&i| i == cur_active).unwrap_or(0);
            let next_act = enabled_indices[(pos + 1) % enabled_indices.len()];
            st_kb.update(&sc_kb, &k_kb, SliderUiState::default, |u| u.active = next_act);
            return true;
        }
        if matches!(ev.key, Key::Delete | Key::Backspace) && editable && vals_kb.len() > min_count {
            let mut next = vals_kb.clone();
            next.remove(cur_active);
            let next_act = cur_active.min(next.len().saturating_sub(1));
            st_kb.update(&sc_kb, &k_kb, SliderUiState::default, |u| u.active = next_act);
            live_kb(s.reborrow(), next.clone(), tx);
            done_kb(s, next, tx);
            return true;
        }

        let cur = vals_kb[cur_active];
        let next_v = match ev.key {
            Key::Right | Key::Up => step_in_marks(cur, dir_sign, min_v, max_v, step, mo, &mv_kb),
            Key::Left | Key::Down => step_in_marks(cur, -dir_sign, min_v, max_v, step, mo, &mv_kb),
            Key::Home => min_v,
            Key::End => max_v,
            _ => return false,
        };
        let mut base = vals_kb.clone();
        base.remove(cur_active);
        let (next, new_act) = insert_sorted_with_active(&base, next_v);
        st_kb.update(&sc_kb, &k_kb, SliderUiState::default, |u| u.active = new_act);
        live_kb(s.reborrow(), next.clone(), tx);
        done_kb(s, next, tx);
        true
    }));

    if cur_values.len() == 1 && !editable {
        let (live_st, done_st) = (emit_live.clone(), emit_done.clone());
        let (v0, mv_st) = (cur_values[0], mark_vals.clone());
        bar = bar.on_step_handler(StepHandler::from_erased(move |mut s, delta, tx| {
            let next = vec![step_in_marks(v0, delta as isize, min_v, max_v, step, mo, &mv_st)];
            live_st(s.reborrow(), next.clone(), tx);
            done_st(s, next, tx);
        }));
    }

    // 1:1 drag handler supporting N handles, track-shift, editable add/drag-off remove, and Escape rollback
    let (key_drag, focus_key, st_drag, sc_drag) = (spec.key.clone(), spec.key.clone(), store, scope);
    let (vals_drag, dis_drag, mv_drag) = (cur_values, disabled_handles, mark_vals);
    bar.on_drag_handler(DragHandler::from_erased(move |mut s, d: &mut Drag, tx| {
        if d.phase == Phase::Down {
            let measured = st_drag
                .get::<SliderRect>(&sc_drag, &key_drag)
                .map(|r| if vert { r.0[3] } else { r.0[2] })
                .filter(|&len| len > HANDLE_SZ + 1.0)
                .unwrap_or_else(|| (if vert { d.h } else { d.w }).max(HANDLE_SZ + 1.0));
            let usable = (measured - HANDLE_SZ).max(1.0);
            let pos = if vert { d.y } else { d.x };
            let clicked = pixel_to_value(pos, usable, min_v, max_v, step, mo, &mv_drag, rev, vert);

            let pxs: Vec<f32> = vals_drag
                .iter()
                .map(|&v| HANDLE_R + value_to_axis(v, min_v, max_v, rev, vert) * usable)
                .collect();
            let lo_px = pxs.iter().copied().fold(f32::INFINITY, f32::min);
            let hi_px = pxs.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            let in_track = drag_track && vals_drag.len() >= 2 && pos > lo_px + HANDLE_R && pos < hi_px - HANDLE_R;
            let track_blocked = (0..vals_drag.len()).any(|i| dis_drag.get(i).copied().unwrap_or(false));
            let near_any_handle = pxs.iter().any(|&hx| (pos - hx).abs() <= HANDLE_R + 4.0);

            if editable && !near_any_handle && !in_track && max_count.is_none_or(|m| vals_drag.len() < m) {
                let base_before = vals_drag.clone();
                let (next, new_act) = insert_sorted_with_active(&base_before, clicked);
                st_drag.update(&sc_drag, &key_drag, SliderUiState::default, |u| {
                    u.drag_snapshot = Some(vals_drag.clone());
                    u.drag_base = Some(base_before);
                    u.drag_added = true;
                    u.active = new_act;
                });
                d.set_data_rect([0.0, 0.0, usable, 0.0]);
                tx.focus(&focus_key, false);
                emit_live(s, next, tx);
                return;
            }

            if in_track && !track_blocked {
                let v_lo = vals_drag.iter().copied().fold(f32::INFINITY, f32::min);
                let v_hi = vals_drag.iter().copied().fold(f32::NEG_INFINITY, f32::max);
                st_drag.update(&sc_drag, &key_drag, SliderUiState::default, |u| {
                    u.drag_snapshot = Some(vals_drag.clone());
                    u.drag_base = Some(vals_drag.clone());
                    u.drag_added = false;
                });
                d.set_data_rect([v_lo, v_hi, usable, 2.0]);
                tx.focus(&focus_key, false);
                return;
            }

            // Pick closest handle; ignore drag if that closest handle is individually disabled
            let closest = pxs
                .iter()
                .enumerate()
                .min_by(|(ia, a), (ib, b)| {
                    ((*a - pos).abs()).total_cmp(&((*b - pos).abs())).then_with(|| {
                        let va = (vals_drag[*ia] - clicked).abs();
                        let vb = (vals_drag[*ib] - clicked).abs();
                        va.total_cmp(&vb)
                    })
                })
                .map_or(0, |(i, _)| i);
            if dis_drag.get(closest).copied().unwrap_or(false) {
                return;
            }
            let mut base = vals_drag.clone();
            base.remove(closest);
            let (next, new_act) = insert_sorted_with_active(&base, clicked);
            st_drag.update(&sc_drag, &key_drag, SliderUiState::default, |u| {
                u.drag_snapshot = Some(vals_drag.clone());
                u.drag_base = Some(base);
                u.drag_added = false;
                u.active = new_act;
            });
            d.set_data_rect([0.0, 0.0, usable, 0.0]);
            tx.focus(&focus_key, false);
            emit_live(s, next, tx);
            return;
        }

        let Some(ui_snap) = st_drag.get::<SliderUiState>(&sc_drag, &key_drag) else { return; };
        let Some(orig_snap) = ui_snap.drag_snapshot else { return; };
        let [start_lo, start_hi, usable, mode] = d.data_rect();

        if d.cancelled() {
            st_drag.update(&sc_drag, &key_drag, SliderUiState::default, |u| {
                u.drag_snapshot = None;
                u.drag_base = None;
                u.drag_added = false;
            });
            emit_live(s, orig_snap, tx);
            return;
        }

        let next = if mode >= 1.5 {
            let delta_px = if vert { d.dy } else { d.dx };
            let delta_axis = delta_px / usable.max(1.0);
            let delta_norm = if vert {
                if rev { delta_axis } else { -delta_axis }
            } else if rev {
                -delta_axis
            } else {
                delta_axis
            };
            let span = (start_hi - start_lo).max(0.0);
            let raw_lo = (start_lo + delta_norm * (max_v - min_v)).clamp(min_v, (max_v - span).max(min_v));
            let snapped_lo = snap_value(raw_lo, min_v, (max_v - span).max(min_v), step, false, &[]);
            let shift = snapped_lo - start_lo;
            orig_snap.iter().map(|&v| (v + shift).clamp(min_v, max_v)).collect()
        } else {
            let base = ui_snap.drag_base.unwrap_or_else(|| orig_snap.clone());
            let perp = if vert { d.dx.abs() } else { d.dy.abs() };
            if editable && perp > 28.0 && base.len() >= min_count {
                base
            } else {
                let pos = if vert { d.start_y + d.dy } else { d.start_x + d.dx };
                let v = pixel_to_value(pos, usable, min_v, max_v, step, mo, &mv_drag, rev, vert);
                let (sorted, new_act) = insert_sorted_with_active(&base, v);
                st_drag.update(&sc_drag, &key_drag, SliderUiState::default, |u| u.active = new_act);
                sorted
            }
        };

        if d.phase == Phase::Up {
            st_drag.update(&sc_drag, &key_drag, SliderUiState::default, |u| {
                u.drag_snapshot = None;
                u.drag_base = None;
                u.drag_added = false;
            });
            emit_live(s.reborrow(), next.clone(), tx);
            emit_done(s, next, tx);
        } else {
            emit_live(s, next, tx);
        }
    }))
}

// ─── Merged from `slider_build.rs` ────────────────────────────────────────────────

fn build_handle_slot(
    handle_key: String,
    val: f32,
    handle_disabled: bool,
    spec: &SliderRenderSpec,
    theme: &AntTheme,
) -> El {
    let disabled_ring = crate::types::alpha_over(theme.color_text_disabled, theme.color_bg_container);
    let handle_border = if handle_disabled { disabled_ring } else { theme.primary.border };
    let inner_sz = (HANDLE_SZ - 4.0).max(4.0);
    let mut ring = ConcentricRing::with_inner_size(
        HANDLE_SZ,
        inner_sz,
        handle_border,
        theme.color_bg_elevated,
    )
    .key(handle_key);
    if !handle_disabled {
        ring = ring.group_outer_color(theme.primary.base).group_scale(1.14);
    }
    let handle_circle = spec.parts.apply_part(SliderPart::Handle, ring.build(), theme);

    let mut slot = el().w(HANDLE_SZ).h(HANDLE_SZ).center();
    if !handle_disabled {
        slot = slot.hover_group_pointer();
    }
    let mut adornments = el().w(0.0).h(0.0).absolute(0.0, 0.0).inert();
    let mut has_adornments = false;
    if !handle_disabled {
        has_adornments = true;
        adornments = adornments.child(
            el().w(24.0)
                .h(24.0)
                .radius(12.0)
                .fill(theme.primary.base.alpha(0.20))
                .absolute(-5.0, -5.0)
                .group_opacity(0.0, 1.0)
                .inert(),
        );
    }
    if spec.tooltip_visible() && !handle_disabled {
        has_adornments = true;
        let tip = theme.apply_shadow(
            el().min_w(28.0)
                .px(7.0)
                .py(2.0)
                .center()
                .radius(theme.border_radius_sm)
                .fill(theme.color_bg_spotlight)
                .child(
                    text(format_slider_value(val, spec.step, &spec.tip_format))
                        .font(theme.font_sm())
                        .color(theme.color_text_light_solid),
                ),
            &theme.box_shadow_tertiary,
        );
        let tip = spec.parts.apply_part(SliderPart::Tooltip, tip, theme);
        let (ax, ay) = if spec.vertical { (22.0, -6.0) } else { (-25.0, -30.0) };
        let mut tip_wrap = row().w(64.0).center().absolute(ax, ay).inert().child(tip);
        if spec.tooltip_mode == TooltipMode::Hover {
            tip_wrap = tip_wrap.group_opacity(0.0, 1.0);
        }
        adornments = adornments.child(tip_wrap);
    }
    if has_adornments {
        // Zero-width anchor keeps decorative halo/tooltip out of HANDLE_SZ overflow checks.
        slot = slot.child(adornments);
    }
    slot.child(handle_circle)
}

fn collect_dot_values(spec: &SliderRenderSpec) -> Vec<f32> {
    let mut vals: Vec<f32> = spec.marks.iter().map(|m| m.value).collect();
    if spec.dots {
        let count = ((spec.max - spec.min) / spec.step).round() as usize;
        if count <= 25 {
            for i in 0..=count {
                let v = (spec.min + (i as f32) * spec.step).clamp(spec.min, spec.max);
                if !vals.iter().any(|x| (x - v).abs() < 1e-3) {
                    vals.push(v);
                }
            }
        }
    }
    vals
}

fn value_in_included(v: f32, values: &[f32], included: bool) -> bool {
    if !included || values.is_empty() {
        return false;
    }
    if values.len() == 1 {
        v <= values[0] + 1e-4
    } else {
        let lo = values.iter().copied().fold(f32::INFINITY, f32::min);
        let hi = values.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        v >= lo - 1e-4 && v <= hi + 1e-4
    }
}

fn build_track_bar(spec: &SliderRenderSpec, values: &[f32], theme: &AntTheme) -> El {
    let (min_v, max_v) = (spec.min, spec.max);
    let track_bg = if spec.disabled { theme.color_bg_container_disabled } else { theme.primary.border };

    let mut positions: Vec<f32> = if !spec.included || values.is_empty() {
        vec![0.0, 0.0]
    } else if values.len() == 1 {
        let a = value_to_axis(min_v, min_v, max_v, spec.reverse, spec.vertical);
        let b = value_to_axis(values[0], min_v, max_v, spec.reverse, spec.vertical);
        vec![a.min(b), a.max(b)]
    } else {
        let mut p: Vec<f32> = values
            .iter()
            .map(|&v| value_to_axis(v, min_v, max_v, spec.reverse, spec.vertical))
            .collect();
        p.sort_by(f32::total_cmp);
        p
    };
    if positions.len() < 2 {
        positions = vec![0.0, 0.0];
    }
    let overall_start = positions[0].clamp(0.0, 1.0);
    let overall_end = positions[positions.len() - 1].clamp(overall_start, 1.0);
    let overall_len = (overall_end - overall_start).max(0.0);
    let overall_tail = (1.0 - overall_end).max(0.0);

    let make_seg = |fraction: f32| -> El {
        let mut s = if spec.vertical {
            el().w(4.0).h(0.0).grow(fraction).radius(2.0).fill(track_bg)
        } else {
            el().w(0.0).grow(fraction).h(4.0).radius(2.0).fill(track_bg)
        };
        if !spec.disabled {
            s = s.group_fill(theme.primary.border_hover);
        }
        spec.parts.apply_part(SliderPart::Track, s, theme)
    };

    let mut tracks_inner = if spec.vertical {
        col().w(4.0).h(0.0).grow(overall_len).radius(2.0)
    } else {
        row().w(0.0).grow(overall_len).h(4.0).radius(2.0)
    };
    if overall_len > 1e-6 {
        for pair in positions.windows(2) {
            let sub = ((pair[1] - pair[0]) / overall_len).max(0.0);
            tracks_inner = tracks_inner.child(make_seg(sub));
        }
    }
    let tracks_el = spec.parts.apply_part(SliderPart::Tracks, tracks_inner, theme);

    let mut rail_track = if spec.vertical {
        col().w(4.0).h_full().radius(2.0).fill(theme.color_fill_tertiary)
            .child(el().w(4.0).h(0.0).grow(overall_start))
            .child(tracks_el)
            .child(el().w(4.0).h(0.0).grow(overall_tail))
    } else {
        row().w_full().h(4.0).radius(2.0).fill(theme.color_fill_tertiary)
            .child(el().w(0.0).grow(overall_start).h(4.0))
            .child(tracks_el)
            .child(el().w(0.0).grow(overall_tail).h(4.0))
    };
    if !spec.disabled {
        rail_track = rail_track.group_fill(theme.color_fill_secondary);
    }
    let rail_track = spec.parts.apply_part(SliderPart::Rail, rail_track, theme);
    if spec.vertical {
        col().w_full().h_full().py(HANDLE_R).items_center().child(rail_track)
    } else {
        el().w_full().px(HANDLE_R).child(rail_track)
    }
}

fn build_slider(
    spec: SliderRenderSpec,
    values: Vec<f32>,
    emit_live: MultiEmit,
    emit_done: MultiEmit,
    cx: &UiCtx,
) -> El {
    let theme = cx.theme();
    let store = cx.store();
    let scope = cx.scope();
    let _ = store.get::<SliderRect>(scope, &spec.key);
    let _ = store.get::<SliderUiState>(scope, &spec.key);

    let (min_v, max_v, step) = (spec.min, spec.max, spec.step);
    let mark_vals: Vec<f32> = spec.marks.iter().map(|m| m.value).collect();
    let rail = build_track_bar(&spec, &values, theme);

    let (k_lay, store_lay, scope_lay) = (spec.key.clone(), store.clone(), scope.to_owned());
    let summary: Vec<String> = values.iter().map(|&v| format_slider_value(v, step, &spec.tip_format)).collect();
    let mut bar = el()
        .key(spec.key.clone())
        .role("slider")
        .label(format!("Slider {}", summary.join(" - ")))
        .focusable(!spec.disabled)
        .keyboard_focus_only()
        .on_layout_any(move |rect, tx| {
            store_lay.set(&scope_lay, &k_lay, SliderRect(rect));
            tx.live_only();
        })
        .child(rail);

    bar = if spec.vertical {
        bar.w(24.0).h(spec.height.unwrap_or(200.0)).items_center()
    } else {
        let b = bar.h(22.0).center_y();
        if spec.marks.is_empty() {
            match spec.width {
                Some(w) => b.w(w),
                None => b.w_full().min_w(120.0),
            }
        } else {
            b.w_full()
        }
    };

    // Rail mark dots (concentric borderless circles)
    for dot_val in collect_dot_values(&spec) {
        let d_pos = value_to_axis(dot_val, min_v, max_v, spec.reverse, spec.vertical);
        let active = value_in_included(dot_val, &values, spec.included);
        let dot_c = if spec.disabled {
            theme.color_bg_container_disabled
        } else if active {
            theme.primary.border
        } else {
            theme.color_border_secondary
        };
        let inner_dot = (DOT_SZ - 4.0).max(2.0);
        let mut dot_ring = ConcentricRing::with_inner_size(
            DOT_SZ,
            inner_dot,
            dot_c,
            theme.color_bg_elevated,
        );
        if !spec.disabled {
            dot_ring = dot_ring.group_outer_color(if active {
                theme.primary.border_hover
            } else {
                theme.color_border
            });
        }
        let dot = dot_ring.build();
        let dot_layer = if spec.vertical {
            col().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).py(DOT_INSET).items_center().inert()
                .child(el().h(0.0).grow(d_pos)).child(dot).child(el().h(0.0).grow(1.0 - d_pos))
        } else {
            row().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).px(DOT_INSET).center_y().inert()
                .child(el().w(0.0).grow(d_pos)).child(dot).child(el().w(0.0).grow(1.0 - d_pos))
        };
        bar = bar.child(dot_layer);
    }

    // Handle slots
    for (i, &val) in values.iter().enumerate() {
        let pct = value_to_axis(val, min_v, max_v, spec.reverse, spec.vertical);
        let h_key = if spec.single_handle_key && values.len() == 1 {
            format!("{}/handle", spec.key)
        } else {
            format!("{}/handle-{i}", spec.key)
        };
        let slot = build_handle_slot(h_key, val, spec.is_handle_disabled(i), &spec, theme);
        let placed = if spec.vertical {
            col().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).items_center()
                .child(el().h(0.0).grow(pct).inert()).child(slot).child(el().h(0.0).grow(1.0 - pct).inert())
        } else {
            row().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).center_y()
                .child(el().w(0.0).grow(pct).inert()).child(slot).child(el().w(0.0).grow(1.0 - pct).inert())
        };
        bar = bar.child(placed);
    }

    bar = attach_slider_interactions(bar, &spec, values.clone(), mark_vals, emit_live.clone(), emit_done.clone(), cx);

    if spec.marks.is_empty() {
        return spec.parts.apply_root(bar, theme);
    }

    let build_mark_label = |label: String, color: Option<Color>, strong: bool, val: f32| {
        let active = value_in_included(val, &values, spec.included);
        let fg = if spec.disabled {
            theme.color_text_disabled
        } else if let Some(c) = color {
            c
        } else if active {
            theme.color_text
        } else {
            theme.color_text_tertiary
        };
        let font = if strong { rune::TextStyle::new(theme.font_size_sm, 600.0).lh(18.0) } else { theme.font_sm() };
        let mut lbl = text(label).font(font).color(fg);
        if !spec.disabled && !values.is_empty() {
            let target = val.clamp(min_v, max_v);
            let (live_m, done_m, vals_m, dis_m) =
                (emit_live.clone(), emit_done.clone(), values.clone(), spec.disabled_handles.clone());
            lbl = lbl.cursor(Cursor::Pointer).on_press(rune::TxHandler::from_erased(move |mut s, tx| {
                if let Some((idx, _)) = vals_m.iter().enumerate()
                    .filter(|(i, _)| !dis_m.get(*i).copied().unwrap_or(false))
                    .min_by(|(_, a), (_, b)| ((*a - target).abs()).total_cmp(&((*b - target).abs())))
                {
                    let mut next = vals_m.clone();
                    next[idx] = target;
                    next.sort_by(f32::total_cmp);
                    live_m(s.reborrow(), next.clone(), tx);
                    done_m(s, next, tx);
                }
            }));
        }
        lbl
    };

    if spec.vertical {
        let vh = spec.height.unwrap_or(200.0);
        let mut marks_layer = el().w(56.0).h(vh);
        for mark in spec.marks {
            let m_pos = value_to_axis(mark.value, min_v, max_v, spec.reverse, true);
            let lbl = build_mark_label(mark.label, mark.color, mark.strong, mark.value);
            marks_layer = marks_layer.child(
                col().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).items_start()
                    .child(el().h(0.0).grow(m_pos).inert()).child(lbl).child(el().h(0.0).grow(1.0 - m_pos).inert()),
            );
        }
        let marks_el = spec.parts.apply_part(SliderPart::Marks, marks_layer, theme);
        return spec.parts.apply_root(row().w_fit().h(vh).gap(6.0).child(bar).child(marks_el), theme);
    }

    let mut marks_layer = el().w_full().h(20.0);
    for mark in spec.marks {
        let m_pos = value_to_axis(mark.value, min_v, max_v, spec.reverse, false);
        let lbl = build_mark_label(mark.label, mark.color, mark.strong, mark.value);
        marks_layer = marks_layer.child(
            row().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).center_y()
                .child(el().w(0.0).grow(m_pos).inert()).child(lbl).child(el().w(0.0).grow(1.0 - m_pos).inert()),
        );
    }
    let marks_el = spec.parts.apply_part(SliderPart::Marks, marks_layer, theme);
    let outer = match spec.width { Some(w) => col().w(w), None => col().w_full().min_w(120.0) };
    spec.parts.apply_root(outer.gap(2.0).child(bar).child(marks_el), theme)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::locale::AntLocale;
    use crate::store::WidgetStore;
    use crate::theme::AntTheme;
    use antd_primitives::host::HeadlessHost;
    use rune::{AppSpec, Cx, Env, Key, KeyEvent, col};

    #[cfg(feature = "data-display")]
    use crate::app_root::AntApp;
    #[cfg(feature = "data-display")]
    use crate::data_display::{Badge, ColumnWidth, QrCode, QrStatus, SortOrder, Table, TableColumn, Tag};
    #[cfg(feature = "data-display")]
    use crate::data_entry::{
        CalendarDate, ChoiceOption, DatePicker, Input, InputNumber, RadioGroup, RadioOptionType,
        RangePicker, SearchInput, Switch, TimePicker, TimeValue, Transfer, TransferItem, TransferState,
    };
    #[cfg(feature = "data-display")]
    use crate::types::PresetColor;
    #[cfg(feature = "data-display")]
    use rune::{TextEdit, el};

    #[cfg(feature = "data-display")]
    struct AuditState {
        store: WidgetStore,
        txt: TextEdit, num: f64, radio: String, sw: bool, slider: f32, rate: f32,
        date: Option<CalendarDate>, date_view: CalendarDate, date_open: bool,
        r_start: Option<CalendarDate>, r_end: Option<CalendarDate>, r_open: bool,
        time: Option<TimeValue>, time_open: bool, transfer: TransferState,
        tbl_sel: Vec<String>, tbl_sort: Option<(&'static str, SortOrder)>, qr_refreshed: usize,
    }

    #[cfg(feature = "data-display")]
    fn init_state() -> AuditState {
        AuditState {
            store: WidgetStore::new(),
            txt: TextEdit::default(), num: 0.0, radio: "a".into(), sw: false, slider: 10.0, rate: 1.5,
            date: None, date_view: CalendarDate::new(2026, 6, 1), date_open: false,
            r_start: None, r_end: None, r_open: false, time: None, time_open: false,
            transfer: TransferState::default(), tbl_sel: Vec::new(), tbl_sort: None, qr_refreshed: 0,
        }
    }

    #[cfg(feature = "data-display")]
    fn view_audit(s: &AuditState, _cx: &mut Cx<AuditState>) -> El {
        let ui_cx = UiCtx::new(AntTheme::light(), AntLocale::en_us(), s.store.clone(), Rc::new(HeadlessHost::new()));
        let rows: Vec<(&'static str, &'static str)> = vec![("r1", "Alpha"), ("r2", "Beta")];
        let page = col().w(500.0).gap(8.0)
            .child(Input::new("a-inp", &s.txt).addon_before("https://").addon_after(".com").on_edit(|st: &mut AuditState| &mut st.txt).build(&ui_cx))
            .child(SearchInput::new("a-search", &s.txt).enter_button("Go").on_edit(|st: &mut AuditState| &mut st.txt).build(&ui_cx))
            .child(InputNumber::new("a-num", s.num).min(-50.0).max(100.0).step(5.0).on_change(|st: &mut AuditState, v, _| st.num = v).build(&ui_cx))
            .child(RadioGroup::new("a-rg", vec![ChoiceOption::new("a", "A"), ChoiceOption::new("b", "B"), ChoiceOption::new("c", "C")], s.radio.clone()).option_type(RadioOptionType::Button).on_change(|st: &mut AuditState, v, _| st.radio = v.to_owned()).build(&ui_cx))
            .child(Switch::new("a-sw", s.sw).on_change(|st: &mut AuditState| st.sw = !st.sw).build(&ui_cx))
            .child(Slider::new("a-sl", s.slider).width(200.0).step(10.0).on_change(|st: &mut AuditState, v, _| st.slider = v).build(&ui_cx))
            .child(Rate::new("a-rate", s.rate).allow_half(true).on_change(|st: &mut AuditState, v, _| st.rate = v).build(&ui_cx))
            .child(DatePicker::new("a-dp", s.date, s.date_view).open(s.date_open).on_toggle(|st: &mut AuditState| st.date_open = !st.date_open).on_close(|st: &mut AuditState, _| st.date_open = false).on_change(|st: &mut AuditState, d, _| st.date = d).on_view_change(|st: &mut AuditState, v, _| st.date_view = v).build(&ui_cx))
            .child(RangePicker::new("a-rp", s.r_start, s.r_end, CalendarDate::new(2026, 12, 1)).open(s.r_open).on_toggle(|st: &mut AuditState| st.r_open = !st.r_open).on_close(|st: &mut AuditState, _| st.r_open = false).on_pick(|st: &mut AuditState, d, _| { if st.r_start.is_none() || st.r_end.is_some() { (st.r_start, st.r_end) = (Some(d), None); } else { st.r_end = Some(d); } }).build(&ui_cx))
            .child(TimePicker::new("a-tp", s.time).open(s.time_open).on_toggle(|st: &mut AuditState| st.time_open = !st.time_open).on_close(|st: &mut AuditState, _| st.time_open = false).on_change(|st: &mut AuditState, t, _| st.time = Some(t)).build(&ui_cx))
            .child(Transfer::new("a-tr", vec![TransferItem::new("k1", "One"), TransferItem::new("k2", "Two")]).on_toggle_item(|st: &mut AuditState, right, k, _| if right { st.transfer.toggle_right(k) } else { st.transfer.toggle_left(k) }).on_toggle_all(|st: &mut AuditState, right, _| { if right { let rk = st.transfer.target_keys.clone(); st.transfer.toggle_all_right(&rk); } else { let lk: Vec<&str> = ["k1", "k2"].into_iter().filter(|k| !st.transfer.target_keys.iter().any(|t| t == k)).collect(); st.transfer.toggle_all_left(&lk); } }).on_move(|st: &mut AuditState, to_r, _| if to_r { st.transfer.move_to_right() } else { st.transfer.move_to_left() }).build(&s.transfer, &ui_cx))
            .child(Table::new("a-tbl", vec![TableColumn::text("name", "Name", ColumnWidth::Flex(1.0), |r: &(&str, &str)| r.1.into()).sortable(true)], &rows, |r| r.0.into()).row_selection(&s.tbl_sel).sort_opt(s.tbl_sort).on_toggle_all(|st: &mut AuditState, _| if st.tbl_sel.len() == 2 { st.tbl_sel.clear() } else { st.tbl_sel = vec!["r1".into(), "r2".into()] }).on_toggle_row(|st: &mut AuditState, k, _| { if let Some(p) = st.tbl_sel.iter().position(|x| x == k) { st.tbl_sel.remove(p); } else { st.tbl_sel.push(k.to_owned()); } }).on_sort(|st: &mut AuditState, _, _| st.tbl_sort = Some(("name", SortOrder::Ascend))).build(&ui_cx))
            .child(Tag::new("v6.7.0").key("a-tag").preset(PresetColor::Green).build(&ui_cx))
            .child(Badge::count(5, el().w(32.0).h(32.0)).key("a-badge").build(&ui_cx))
            .child(QrCode::new("a-qr", "https://ant.design").status(QrStatus::Expired).on_refresh(|st: &mut AuditState| st.qr_refreshed += 1).build(&ui_cx));
        AntApp::new(page).build(&ui_cx)
    }

    #[cfg(feature = "data-display")]
    #[test]
    fn headless_data_components_interactions_and_intrinsic_sizing() {
        let app = rune::App::new(AppSpec::new("audit", (1024.0, 1400.0), init_state, view_audit));
        let mut rt = app.headless_runtime((1024.0, 1400.0), Env::new(false, 1.0));
        for _ in 0..18 { rt.frame(0.016); }
        assert!(rt.duplicate_keys().is_empty());
        let tag_w = rt.presented("a-tag").unwrap().0[2];
        assert!(tag_w > 20.0 && tag_w < 120.0, "Tag stretched to {tag_w}");
        rt.click("a-num"); rt.frame(0.016);
        rt.key(KeyEvent::from(Key::Text("4".into()))); rt.frame(0.016);
        rt.key(KeyEvent::from(Key::Text("5".into()))); rt.frame(0.016);
        assert_eq!(rt.state.num, 45.0);
        rt.key(KeyEvent::from(Key::Backspace)); rt.frame(0.016);
        assert_eq!(rt.state.num, 4.0);
        rt.click("a-num/up"); rt.frame(0.016);
        assert_eq!(rt.state.num, 9.0);
        rt.click("a-rate/star-4-half"); rt.frame(0.016);
        assert!((rt.state.rate - 3.5).abs() < 0.01);
        rt.click("a-rate/star-4-full"); rt.frame(0.016);
        assert!((rt.state.rate - 4.0).abs() < 0.01);
        let sl_rect = rt.presented("a-sl").unwrap().0;
        rt.pointer_down(sl_rect[0] + sl_rect[2] * 0.75, sl_rect[1] + sl_rect[3] * 0.5); rt.frame(0.016);
        assert!((rt.state.slider - 80.0).abs() <= 10.0);
        rt.pointer_up(sl_rect[0] + sl_rect[2] * 0.75, sl_rect[1] + sl_rect[3] * 0.5); rt.frame(0.016);
        rt.click("a-dp/trigger"); rt.frame(0.016);
        rt.click("a-dp/ny"); rt.frame(0.016);
        assert_eq!(rt.state.date_view.year, 2027);
        let before_today = CalendarDate::today();
        rt.click("a-dp/today"); rt.frame(0.016);
        let after_today = CalendarDate::today();
        assert!(
            rt.state.date == Some(before_today) || rt.state.date == Some(after_today),
            "expected live today {before_today:?}..={after_today:?}, got {:?}",
            rt.state.date
        );
        assert!(!rt.state.date_open);
        rt.click("a-rp/trigger"); rt.frame(0.016);
        rt.click("a-rp-l/d-5"); rt.frame(0.016);
        assert!(rt.state.r_open);
        rt.click("a-rp-l/d-15"); rt.frame(0.016);
        assert_eq!(rt.state.r_start, Some(CalendarDate::new(2026, 12, 5)));
        assert_eq!(rt.state.r_end, Some(CalendarDate::new(2026, 12, 15)));
        assert!(!rt.state.r_open);
        rt.click("a-tp/trigger"); rt.frame(0.016);
        rt.click("a-tp/hr-3"); rt.frame(0.016);
        rt.click("a-tp/ok"); rt.frame(0.016);
        assert!(!rt.state.time_open);
        assert_eq!(rt.state.time, Some(TimeValue::new(3, 0, 0)));
        rt.click("a-tp/trigger"); rt.frame(0.016);
        let t_before = TimeValue::now();
        rt.click("a-tp/now"); rt.frame(0.016);
        let t_after = TimeValue::now();
        assert!(!rt.state.time_open);
        let picked_t = rt.state.time.expect("TimePicker Now sets time");
        let sod = |tv: TimeValue| u32::from(tv.hour) * 3_600 + u32::from(tv.minute) * 60 + u32::from(tv.second);
        let (a, lo, hi) = (sod(picked_t), sod(t_before), sod(t_after));
        assert!(
            if lo <= hi { lo <= a && a <= hi } else { a >= lo || a <= hi },
            "expected live now {t_before:?}..={t_after:?}, got {picked_t:?}"
        );
        rt.click("a-tr/left-all"); rt.frame(0.016);
        assert_eq!(rt.state.transfer.left_checked.len(), 2);
        rt.click("a-tr/to-right"); rt.frame(0.016);
        assert_eq!(rt.state.transfer.target_keys.len(), 2);
        rt.click("a-tbl/sel-all"); rt.frame(0.016);
        assert_eq!(rt.state.tbl_sel.len(), 2);
        rt.click("a-tbl/sel-all"); rt.frame(0.016);
        assert!(rt.state.tbl_sel.is_empty());
        rt.click("a-qr/refresh"); rt.frame(0.016);
        assert_eq!(rt.state.qr_refreshed, 1);
        assert!(rt.duplicate_keys().is_empty());
    }

    #[test]
    fn slider_tracks_mouse_one_to_one_at_arbitrary_width_and_cancels_on_escape() {
        struct S { store: WidgetStore, val: f32, rate: f32 }
        fn view(s: &S, _cx: &mut Cx<S>) -> El {
            let ui_cx = UiCtx::new(AntTheme::light(), AntLocale::en_us(), s.store.clone(), Rc::new(HeadlessHost::new()));
            let out = col().w_full().h_full().items_start().child(
                col().w(480.0).padding(20.0).gap(16.0)
                    .child(Slider::new("drag-sl", s.val).step(0.1).marks(vec![(0.0, "0"), (50.0, "50"), (100.0, "100")]).on_change(|st: &mut S, v, _| st.val = v).build(&ui_cx))
                    .child(Rate::new("kb-rate", s.rate).allow_half(true).on_change(|st: &mut S, v, _| st.rate = v).build(&ui_cx)),
            );
            let _ = ui_cx.finish_frame();
            out
        }

        let app = rune::App::new(AppSpec::new("sl-1to1", (640.0, 240.0), || S { store: WidgetStore::new(), val: 25.0, rate: 2.0 }, view));
        let mut rt = app.headless_runtime((640.0, 240.0), Env::new(true, 1.0));
        rt.frame(0.0); rt.frame(0.016);
        let bar = rt.presented("drag-sl").unwrap().0;
        assert!((bar[2] - 440.0).abs() <= 1.0, "expected responsive 440px bar, got {bar:?}");
        let h0 = rt.presented("drag-sl/handle").unwrap().0;
        let cx0 = h0[0] + h0[2] * 0.5;
        let cy = bar[1] + bar[3] * 0.5;
        rt.pointer_down(cx0, cy); rt.frame(0.032);
        rt.pointer_move(cx0 + 110.0, cy); rt.frame(0.048);
        rt.pointer_up(cx0 + 110.0, cy); rt.frame(0.064);
        let h1 = rt.presented("drag-sl/handle").unwrap().0;
        let cx1 = h1[0] + h1[2] * 0.5;
        assert!((cx1 - (cx0 + 110.0)).abs() <= 1.5, "Slider drifted! expected {}, got {}", cx0 + 110.0, cx1);
        let saved = rt.state.val;
        rt.pointer_down(cx1, cy); rt.frame(0.080);
        rt.pointer_move(cx1 + 140.0, cy); rt.frame(0.096);
        assert!((rt.state.val - saved).abs() > 10.0);
        rt.key(KeyEvent::from(Key::Escape)); rt.frame(0.112);
        assert!((rt.state.val - saved).abs() < 0.01, "Escape must restore {saved}, got {}", rt.state.val);
        rt.key(KeyEvent::from(Key::Tab)); rt.frame(0.128);
        rt.key(KeyEvent::from(Key::Right)); rt.frame(0.144);
        assert!((rt.state.rate - 2.5).abs() < 0.01, "Rate Right arrow expected 2.5, got {}", rt.state.rate);
    }
}
