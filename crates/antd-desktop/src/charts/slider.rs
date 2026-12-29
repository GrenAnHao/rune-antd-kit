//! Interactive X-axis range brush / data-zoom slider ([`ChartSlider`]) linking with
//! [`LineAreaChart`](super::LineAreaChart) and [`StockChart`](super::StockChart).
//!
//! Uses zero-drift `Phase::Down` start snapshots (`Drag::set_data_rect`) with exact `Escape`
//! rollback on left handle, right handle, and center window drags. Strict `0-FPS` idle.

use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use rune::{
    Color, Cursor, Drag, DragHandler, El, Phase, Shadow, Shape, StateAccess, Tx, el, row, text,
};

use super::theme::{chart_recessed, chart_surface, chart_tooltip_surface, ensure_chart_aa_contrast};
use crate::locale::DesktopLocale;

/// Normalized `[start, end]` X-axis zoom window in `0.0..=1.0`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChartSliderRange {
    pub start: f32,
    pub end: f32,
}

impl Default for ChartSliderRange {
    fn default() -> Self {
        Self {
            start: 0.0,
            end: 1.0,
        }
    }
}

impl ChartSliderRange {
    pub fn new(start: f32, end: f32) -> Self {
        Self::clamped(start, end, 0.05)
    }

    pub fn clamped(start: f32, end: f32, min_span: f32) -> Self {
        let ms = min_span.clamp(0.02, 0.95);
        let mut s = if start.is_finite() { start } else { 0.0 }.clamp(0.0, 1.0);
        let mut e = if end.is_finite() { end } else { 1.0 }.clamp(0.0, 1.0);
        if s > e {
            std::mem::swap(&mut s, &mut e);
        }
        if e - s < ms {
            if s + ms <= 1.0 {
                e = s + ms;
            } else {
                s = (1.0 - ms).max(0.0);
                e = 1.0;
            }
        }
        Self { start: s, end: e }
    }

    /// Maps the normalized range onto `[lo, hi)` slice indices for a series of length `total`.
    pub fn slice_indices(&self, total: usize) -> (usize, usize) {
        if total <= 2 {
            return (0, total);
        }
        let lo = ((self.start.clamp(0.0, 1.0) * (total - 1) as f32).floor() as usize)
            .min(total - 2);
        let hi = ((self.end.clamp(0.0, 1.0) * total as f32).ceil() as usize)
            .clamp(lo + 2, total);
        (lo, hi)
    }
}

#[derive(Clone, Copy, Debug)]
struct ChartSliderUiState {
    range: Option<ChartSliderRange>,
    measured_w: f32,
}

impl Default for ChartSliderUiState {
    fn default() -> Self {
        Self {
            range: None,
            measured_w: 520.0,
        }
    }
}

/// Semantic sub-parts exposed by [`ChartSlider`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChartSliderPart {
    Root,
    Track,
    Window,
    StartHandle,
    EndHandle,
    Preview,
}

pub type ChartSliderChangeFn = Rc<dyn Fn(StateAccess<'_>, ChartSliderRange, &mut Tx)>;

/// X-axis Brush / DataZoom slider with draggable start/end handles and pan window.
pub struct ChartSlider {
    key: String,
    range: Option<ChartSliderRange>,
    default_range: ChartSliderRange,
    min_span: f32,
    height: f32,
    labels: Vec<String>,
    preview_values: Vec<f64>,
    on_change: Option<ChartSliderChangeFn>,
    parts: PartModifiers<ChartSliderPart>,
}

impl ChartSlider {
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            range: None,
            default_range: ChartSliderRange::default(),
            min_span: 0.1,
            height: 28.0,
            labels: Vec::new(),
            preview_values: Vec::new(),
            on_change: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn range(mut self, start: f32, end: f32) -> Self {
        self.range = Some(ChartSliderRange::clamped(start, end, self.min_span));
        self
    }

    pub fn default_range(mut self, start: f32, end: f32) -> Self {
        self.default_range = ChartSliderRange::clamped(start, end, self.min_span);
        self
    }

    pub fn min_span(mut self, min_span: f32) -> Self {
        self.min_span = min_span.clamp(0.05, 0.85);
        self.default_range = ChartSliderRange::clamped(
            self.default_range.start,
            self.default_range.end,
            self.min_span,
        );
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height.clamp(22.0, 48.0);
        self
    }

    pub fn labels(mut self, labels: Vec<String>) -> Self {
        self.labels = labels;
        self
    }

    pub fn preview_values(mut self, values: Vec<f64>) -> Self {
        self.preview_values = values;
        self
    }

    pub fn on_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, ChartSliderRange, &mut Tx) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(move |sa, r, tx| {
            f(sa.downcast::<S>(), r, tx);
        }));
        self
    }

    pub(crate) fn on_change_rc(mut self, cb: ChartSliderChangeFn) -> Self {
        self.on_change = Some(cb);
        self
    }

    pub fn parts(mut self, parts: PartModifiers<ChartSliderPart>) -> Self {
        self.parts = parts;
        self
    }

    /// Reads the live uncontrolled range stored for `key`, falling back to `default`.
    pub fn read_range(cx: &UiCtx, key: &str, default: ChartSliderRange) -> ChartSliderRange {
        cx.store()
            .get::<ChartSliderUiState>(cx.scope(), key)
            .and_then(|u| u.range)
            .unwrap_or(default)
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().charts;
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let ui = store
            .get::<ChartSliderUiState>(&scope, &self.key)
            .unwrap_or_default();
        let ctrl = self.range.is_some();
        let active = ChartSliderRange::clamped(
            self.range
                .or(ui.range)
                .unwrap_or(self.default_range)
                .start,
            self.range
                .or(ui.range)
                .unwrap_or(self.default_range)
                .end,
            self.min_span,
        );
        let track_w = if ui.measured_w > 60.0 {
            ui.measured_w
        } else {
            520.0
        };
        let h = self.height;
        let rec = chart_recessed(theme);
        let surf = chart_surface(theme);
        let handle_bg = chart_tooltip_surface(theme);
        let mask_c = if theme.dark {
            Color::BLACK.alpha(0.28)
        } else {
            Color::BLACK.alpha(0.06)
        };
        let handle_shadow = Shadow {
            x: 0.0,
            y: 1.0,
            blur: 4.0,
            spread: 0.0,
            color: Color::BLACK.alpha(if theme.dark { 0.36 } else { 0.14 }),
            ..Shadow::default()
        };
        let grip_c = theme.primary.base.alpha(0.75);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, surf, theme.dark);

        let handle_w = 10.0_f32;
        let left_frac = active.start.clamp(0.0, 1.0);
        let mid_frac = (active.end - active.start).clamp(0.02, 1.0);
        let right_frac = (1.0 - active.end).clamp(0.0, 1.0);

        // Background sparkline preview
        let mut preview_shape = Shape::with_capacity(2).view_box(track_w, h);
        let finite: Vec<f64> = self
            .preview_values
            .iter()
            .copied()
            .filter(|v| v.is_finite())
            .collect();
        if finite.len() >= 2 {
            let min_v = finite.iter().copied().fold(f64::INFINITY, f64::min);
            let max_v = finite.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            let span = (max_v - min_v).max(1e-6);
            let pts: Vec<[f32; 2]> = finite
                .iter()
                .enumerate()
                .map(|(i, &v)| {
                    let tx = i as f32 / (finite.len() - 1) as f32;
                    let ty = ((v - min_v) / span) as f32;
                    [tx * track_w, 4.0 + (h - 8.0) * (1.0 - ty)]
                })
                .collect();
            let mut poly = Vec::with_capacity(pts.len() + 2);
            poly.push([0.0, h]);
            poly.extend_from_slice(&pts);
            poly.push([track_w, h]);
            preview_shape = preview_shape
                .fill(poly, theme.primary.base.alpha(0.14))
                .stroke(pts, 1.25, theme.primary.base.alpha(0.55));
        }

        let make_drag = |mode: u8| {
            let st_d = store.clone();
            let sc_d = scope.clone();
            let k_d = self.key.clone();
            let cb = self.on_change.clone();
            let min_span = self.min_span;
            DragHandler::from_erased(move |sa, d: &mut Drag, tx: &mut Tx| {
                let ui_now = st_d
                    .get::<ChartSliderUiState>(&sc_d, &k_d)
                    .unwrap_or_default();
                let span_px = ui_now.measured_w.max(60.0);
                let next = match d.phase {
                    Phase::Down => {
                        let cur = active;
                        d.set_data_rect([cur.start, cur.end, span_px, 0.0]);
                        cur
                    }
                    Phase::Move | Phase::Up => {
                        let [s0, e0, w0, _] = d.data_rect();
                        if d.phase == Phase::Up && d.cancelled() {
                            ChartSliderRange { start: s0, end: e0 }
                        } else {
                            let delta = d.dx / w0.max(60.0);
                            match mode {
                                // Start handle
                                0 => {
                                    let ns = (s0 + delta).clamp(0.0, (e0 - min_span).max(0.0));
                                    ChartSliderRange { start: ns, end: e0 }
                                }
                                // End handle
                                1 => {
                                    let ne = (e0 + delta).clamp((s0 + min_span).min(1.0), 1.0);
                                    ChartSliderRange { start: s0, end: ne }
                                }
                                // Window pan
                                _ => {
                                    let len = (e0 - s0).clamp(min_span, 1.0);
                                    let ns = (s0 + delta).clamp(0.0, (1.0 - len).max(0.0));
                                    ChartSliderRange {
                                        start: ns,
                                        end: ns + len,
                                    }
                                }
                            }
                        }
                    }
                };
                if !ctrl {
                    st_d.update(&sc_d, &k_d, ChartSliderUiState::default, |u| {
                        u.range = Some(next);
                    });
                }
                if let Some(f) = &cb {
                    f(sa, next, tx);
                }
            })
        };

        let st_lay = store.clone();
        let sc_lay = scope.clone();
        let k_lay = self.key.clone();

        let preview = el()
            .key(format!("{}/preview", self.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert()
            .shape(preview_shape);
        let preview = self
            .parts
            .apply_part(ChartSliderPart::Preview, preview, theme);

        let window_el = el()
            .key(format!("{}/window", self.key))
            .role("slider")
            .label(loc.slider_window.clone())
            .grow(1.0)
            .min_w(4.0)
            .h_full()
            .fill(theme.primary.base.alpha(if theme.dark { 0.16 } else { 0.09 }))
            .border_sides([1.0, 0.0, 1.0, 0.0], theme.primary.base.alpha(0.32))
            .cursor(Cursor::Grab)
            .focusable(true)
            .keyboard_focus_only()
            .on_drag_handler(make_drag(2));
        let window_el = self
            .parts
            .apply_part(ChartSliderPart::Window, window_el, theme);

        let grip_h = (h * 0.42).max(8.0);
        let grip_pair = || {
            row()
                .gap(2.0)
                .center()
                .child(el().w(1.25).h(grip_h).radius(0.75).fill(grip_c))
                .child(el().w(1.25).h(grip_h).radius(0.75).fill(grip_c))
        };

        let start_handle = el()
            .key(format!("{}/handle-start", self.key))
            .role("slider")
            .label(loc.slider_start.clone())
            .w(handle_w)
            .h_full()
            .shrink_by(0.0)
            .radius(4.0)
            .fill(handle_bg)
            .border(1.0, theme.primary.base.alpha(0.80))
            .box_shadow(handle_shadow)
            .cursor(Cursor::ResizeEw)
            .focusable(true)
            .keyboard_focus_only()
            .center()
            .on_drag_handler(make_drag(0))
            .child(grip_pair());
        let start_handle = self
            .parts
            .apply_part(ChartSliderPart::StartHandle, start_handle, theme);

        let end_handle = el()
            .key(format!("{}/handle-end", self.key))
            .role("slider")
            .label(loc.slider_end.clone())
            .w(handle_w)
            .h_full()
            .shrink_by(0.0)
            .radius(4.0)
            .fill(handle_bg)
            .border(1.0, theme.primary.base.alpha(0.80))
            .box_shadow(handle_shadow)
            .cursor(Cursor::ResizeEw)
            .focusable(true)
            .keyboard_focus_only()
            .center()
            .on_drag_handler(make_drag(1))
            .child(grip_pair());
        let end_handle = self
            .parts
            .apply_part(ChartSliderPart::EndHandle, end_handle, theme);

        let mut overlay_row = row()
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .items_stretch();
        if left_frac > 0.0005 {
            overlay_row = overlay_row.child(
                el().grow(left_frac)
                    .min_w(0.0)
                    .h_full()
                    .fill(mask_c)
                    .inert(),
            );
        }
        let active_group = row()
            .grow(mid_frac)
            .min_w(24.0)
            .h_full()
            .items_stretch()
            .child(start_handle)
            .child(window_el)
            .child(end_handle);
        overlay_row = overlay_row.child(active_group);
        if right_frac > 0.0005 {
            overlay_row = overlay_row.child(
                el().grow(right_frac)
                    .min_w(0.0)
                    .h_full()
                    .fill(mask_c)
                    .inert(),
            );
        }

        let track = el()
            .key(format!("{}/track", self.key))
            .w_full()
            .min_w(0.0)
            .h(h)
            .radius(theme.border_radius_sm)
            .fill(rec)
            .border(1.0, theme.color_border_secondary)
            .clip_rounded(theme.border_radius_sm)
            .on_layout_any(move |rect, _tx| {
                let prev = st_lay
                    .get::<ChartSliderUiState>(&sc_lay, &k_lay)
                    .unwrap_or_default()
                    .measured_w;
                if rect[2] > 60.0 && (rect[2] - prev).abs() > 1.5 {
                    st_lay.update(&sc_lay, &k_lay, ChartSliderUiState::default, |u| {
                        u.measured_w = rect[2];
                    });
                }
            })
            .child(preview)
            .child(overlay_row);
        let track = self.parts.apply_part(ChartSliderPart::Track, track, theme);

        let root = if self.labels.len() >= 2 {
            let (lo, hi) = active.slice_indices(self.labels.len());
            let l_lbl = self.labels.get(lo).cloned().unwrap_or_default();
            let r_lbl = self
                .labels
                .get(hi.saturating_sub(1))
                .cloned()
                .unwrap_or_default();
            rune::col()
                .key(self.key.clone())
                .w_full()
                .min_w(0.0)
                .gap(2.0)
                .child(track)
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .child(
                            text(l_lbl)
                                .font(theme.font_tabular(10.0).lh(12.0))
                                .color(sec_fg),
                        )
                        .child(
                            text(format!(
                                "{:.0}%–{:.0}%",
                                active.start * 100.0,
                                active.end * 100.0
                            ))
                            .font(theme.font_tabular(10.0).lh(12.0))
                            .color(sec_fg),
                        )
                        .child(
                            text(r_lbl)
                                .font(theme.font_tabular(10.0).lh(12.0))
                                .color(sec_fg),
                        ),
                )
        } else {
            el().key(self.key.clone())
                .w_full()
                .min_w(0.0)
                .child(track)
        };

        self.parts.apply_root(root, theme)
    }
}

#[cfg(test)]
mod tests {
    use antd_tokens::theme::AntTheme;

    use super::*;

    #[test]
    fn builds_chart_slider_with_sleek_handles_and_subtle_mask() {
        let vals = vec![10.0, 14.0, 12.0, 18.0, 22.0, 19.0];
        let labels = vec!["D1", "D2", "D3", "D4", "D5", "D6"]
            .into_iter()
            .map(String::from)
            .collect::<Vec<_>>();
        for theme in [AntTheme::light(), AntTheme::dark()] {
            let cx = UiCtx::standalone(&theme);
            let _ = ChartSlider::new("sl-test")
                .range(0.2, 0.75)
                .labels(labels.clone())
                .preview_values(vals.clone())
                .build(&cx);
        }
    }
}
