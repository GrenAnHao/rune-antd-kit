//! Shared `@ant-design/plots` v2 primitives: annotations (`LineX`/`LineY`/`Region`/`RegionX`/
//! `Point`/`Text`), selection & interaction contracts, dual-axis crosshair with value capsule
//! badges, greedy collision-free data label placement, positioned legend with Shift/double-click
//! solo isolation, and zero-drift `BrushX` drag-to-filter X-range selection.
//!
//! Strict `#![forbid(unsafe_code)]`, zero `thread_local!`, strict `0-FPS` idle, WCAG AA contrast
//! across Light/Dark [`AntTheme`], and full boundary safety against empty or non-finite inputs.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::Duration;

use antd_primitives::context::UiCtx;
use antd_primitives::store::WidgetStore;
use antd_tokens::theme::AntTheme;
use antd_tokens::types::{hex, mix};
use rune::{
    Anim, Color, Cursor, Curve, Drag, DragHandler, Easing, El, ElementShader, LineCap, Live,
    LiveRev, Phase, ShaderSpec, ShaderStatus, ShaderUniforms, Shadow, Shape, Spring, StateAccess,
    TextStyle, Transition, Tween, Tx, TxHandler, col, el, row, text,
};

use super::common::{
    ChartLegendEntry, ChartTooltipRow, LegendMarkerKind, paint_dashed_segment, paint_disc,
    paint_ring_stroke,
};
use super::slider::ChartSliderRange;
use super::theme::{
    best_contrast_ink, chart_recessed, chart_surface, chart_tooltip_surface,
    ensure_chart_aa_contrast,
};

// ---------------------------------------------------------------------------
// 1. Annotations
// ---------------------------------------------------------------------------

/// Declarative chart annotation rendered over a cartesian plot area.
#[derive(Clone, Debug, PartialEq)]
pub enum ChartAnnotation {
    /// Vertical reference line at `value` (category index when `is_category_x`, else X domain).
    LineX {
        value: f64,
        label: Option<String>,
        color: Option<Color>,
        dashed: bool,
    },
    /// Horizontal reference line at Y-axis `value`.
    LineY {
        value: f64,
        label: Option<String>,
        color: Option<Color>,
        dashed: bool,
    },
    /// Translucent horizontal band spanning `[y_min, y_max]`.
    Region {
        y_min: f64,
        y_max: f64,
        label: Option<String>,
        color: Option<Color>,
    },
    /// Translucent vertical band spanning normalized X fractions `[x_start, x_end]` in `0.0..=1.0`.
    RegionX {
        x_start: f32,
        x_end: f32,
        label: Option<String>,
        color: Option<Color>,
    },
    /// Peak / highlight callout marker anchored at category/point index `x_idx` and Y value `y`.
    Point {
        x_idx: usize,
        y: f64,
        label: String,
        color: Option<Color>,
    },
    /// Free-placed text badge positioned at normalized `(x_frac, y_frac)` inside the plot box.
    Text {
        x_frac: f32,
        y_frac: f32,
        text: String,
        color: Option<Color>,
    },
}

impl ChartAnnotation {
    pub fn line_x(value: f64) -> Self {
        Self::LineX {
            value,
            label: None,
            color: None,
            dashed: true,
        }
    }

    pub fn line_x_labeled(value: f64, label: impl Into<String>) -> Self {
        Self::LineX {
            value,
            label: Some(label.into()),
            color: None,
            dashed: true,
        }
    }

    pub fn line_y(value: f64) -> Self {
        Self::LineY {
            value,
            label: None,
            color: None,
            dashed: true,
        }
    }

    pub fn line_y_labeled(value: f64, label: impl Into<String>) -> Self {
        Self::LineY {
            value,
            label: Some(label.into()),
            color: None,
            dashed: true,
        }
    }

    pub fn region(y_min: f64, y_max: f64) -> Self {
        Self::Region {
            y_min: y_min.min(y_max),
            y_max: y_min.max(y_max),
            label: None,
            color: None,
        }
    }

    pub fn region_labeled(y_min: f64, y_max: f64, label: impl Into<String>) -> Self {
        Self::Region {
            y_min: y_min.min(y_max),
            y_max: y_min.max(y_max),
            label: Some(label.into()),
            color: None,
        }
    }

    pub fn region_x(x_start: f32, x_end: f32) -> Self {
        Self::RegionX {
            x_start: x_start.min(x_end),
            x_end: x_start.max(x_end),
            label: None,
            color: None,
        }
    }

    pub fn region_x_labeled(x_start: f32, x_end: f32, label: impl Into<String>) -> Self {
        Self::RegionX {
            x_start: x_start.min(x_end),
            x_end: x_start.max(x_end),
            label: Some(label.into()),
            color: None,
        }
    }

    pub fn point(x_idx: usize, y: f64, label: impl Into<String>) -> Self {
        Self::Point {
            x_idx,
            y,
            label: label.into(),
            color: None,
        }
    }

    pub fn text(x_frac: f32, y_frac: f32, text: impl Into<String>) -> Self {
        Self::Text {
            x_frac,
            y_frac,
            text: text.into(),
            color: None,
        }
    }

    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        let lbl = label.into();
        match &mut self {
            Self::LineX { label: l, .. }
            | Self::LineY { label: l, .. }
            | Self::Region { label: l, .. }
            | Self::RegionX { label: l, .. } => *l = Some(lbl),
            Self::Point { label: l, .. } => *l = lbl,
            Self::Text { text: t, .. } => *t = lbl,
        }
        self
    }

    pub fn with_color(mut self, color: Color) -> Self {
        match &mut self {
            Self::LineX { color: c, .. }
            | Self::LineY { color: c, .. }
            | Self::Region { color: c, .. }
            | Self::RegionX { color: c, .. }
            | Self::Point { color: c, .. }
            | Self::Text { color: c, .. } => *c = Some(color),
        }
        self
    }

    pub fn with_dashed(mut self, dashed: bool) -> Self {
        match &mut self {
            Self::LineX { dashed: d, .. } | Self::LineY { dashed: d, .. } => *d = dashed,
            _ => {}
        }
        self
    }
}

/// Coordinate mapping descriptor passed to [`paint_annotations`].
#[derive(Clone, Copy, Debug)]
pub struct AnnotationLayout {
    pub plot_x: f32,
    pub plot_y: f32,
    pub plot_w: f32,
    pub plot_h: f32,
    pub x_min: f64,
    pub x_max: f64,
    pub y_min: f64,
    pub y_max: f64,
    pub cat_count: usize,
    pub is_category_x: bool,
    pub category_centered: bool,
}

impl AnnotationLayout {
    /// Continuous cartesian layout (`x` mapped over `[x_min, x_max]`, `y` over `[y_min, y_max]`).
    #[allow(clippy::too_many_arguments)]
    pub fn cartesian(
        plot_x: f32,
        plot_y: f32,
        plot_w: f32,
        plot_h: f32,
        x_min: f64,
        x_max: f64,
        y_min: f64,
        y_max: f64,
    ) -> Self {
        Self {
            plot_x,
            plot_y,
            plot_w: plot_w.max(1.0),
            plot_h: plot_h.max(1.0),
            x_min,
            x_max,
            y_min,
            y_max,
            cat_count: 0,
            is_category_x: false,
            category_centered: false,
        }
    }

    /// Categorical X layout (`LineX` and `Point` treat X as category indices `0..cat_count`).
    /// When `centered` is `true` (bars/columns/violins), categories sit at `(i + 0.5) / n`;
    /// when `false` (line/area), categories span `i / (n - 1)`.
    #[allow(clippy::too_many_arguments)]
    pub fn categorical(
        plot_x: f32,
        plot_y: f32,
        plot_w: f32,
        plot_h: f32,
        cat_count: usize,
        y_min: f64,
        y_max: f64,
        centered: bool,
    ) -> Self {
        Self {
            plot_x,
            plot_y,
            plot_w: plot_w.max(1.0),
            plot_h: plot_h.max(1.0),
            x_min: 0.0,
            x_max: cat_count.saturating_sub(1).max(1) as f64,
            y_min,
            y_max,
            cat_count,
            is_category_x: true,
            category_centered: centered,
        }
    }

    pub fn to_px_x(&self, v: f64) -> Option<f32> {
        if !v.is_finite() {
            return None;
        }
        if self.is_category_x {
            let n = self.cat_count;
            if n == 0 {
                return None;
            }
            let frac = if self.category_centered {
                ((v + 0.5) / n as f64).clamp(0.0, 1.0)
            } else if n == 1 {
                0.5
            } else {
                (v / (n - 1) as f64).clamp(0.0, 1.0)
            };
            Some(self.plot_x + self.plot_w * frac as f32)
        } else {
            let span = self.x_max - self.x_min;
            if !span.is_finite() || span.abs() < 1e-12 {
                return None;
            }
            let frac = ((v - self.x_min) / span).clamp(0.0, 1.0);
            Some(self.plot_x + self.plot_w * frac as f32)
        }
    }

    pub fn to_px_y(&self, v: f64) -> Option<f32> {
        if !v.is_finite() {
            return None;
        }
        let span = self.y_max - self.y_min;
        if !span.is_finite() || span.abs() < 1e-12 {
            return None;
        }
        let frac = ((v - self.y_min) / span).clamp(0.0, 1.0);
        Some(self.plot_y + self.plot_h * (1.0 - frac as f32))
    }

    pub fn cat_px_x(&self, idx: usize) -> Option<f32> {
        self.to_px_x(idx as f64)
    }

    pub fn frac_px_x(&self, frac: f32) -> f32 {
        let f = if frac.is_finite() {
            frac.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.plot_x + self.plot_w * f
    }

    pub fn frac_px_y(&self, frac: f32) -> f32 {
        let f = if frac.is_finite() {
            frac.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.plot_y + self.plot_h * f
    }
}

/// Overlay badge generated by [`paint_annotations`] and rendered as crisp Rune text by
/// [`render_annotation_badges`].
#[derive(Clone, Debug, PartialEq)]
pub struct AnnotationBadge {
    pub x: f32,
    pub y: f32,
    pub text: String,
    pub color: Color,
    pub filled: bool,
    pub align_right: bool,
}

/// Paints annotation geometry (translucent bands, dashed/solid reference lines, point callout
/// markers) onto `shape` and returns positioned capsule badge descriptors with WCAG-safe colors.
pub fn paint_annotations(
    mut shape: Shape,
    annotations: &[ChartAnnotation],
    layout: AnnotationLayout,
    theme: &AntTheme,
) -> (Shape, Vec<AnnotationBadge>) {
    let bg = chart_surface(theme);
    let mut badges = Vec::new();
    let x0 = layout.plot_x;
    let y0 = layout.plot_y;
    let x1 = x0 + layout.plot_w;
    let y1 = y0 + layout.plot_h;

    // Pass 1: translucent regions underneath lines and points.
    for ann in annotations {
        match ann {
            ChartAnnotation::Region {
                y_min,
                y_max,
                label,
                color,
            } => {
                if let (Some(py_hi), Some(py_lo)) =
                    (layout.to_px_y(*y_max), layout.to_px_y(*y_min))
                {
                    let top = py_hi.min(py_lo);
                    let bot = py_hi.max(py_lo);
                    let c = color.unwrap_or(theme.primary.base);
                    shape = shape.fill(
                        vec![[x0, top], [x1, top], [x1, bot], [x0, bot]],
                        c.alpha(if theme.dark { 0.14 } else { 0.08 }),
                    );
                    if let Some(lbl) = label
                        && !lbl.is_empty()
                    {
                        badges.push(AnnotationBadge {
                            x: x0 + 6.0,
                            y: top + 3.0,
                            text: lbl.clone(),
                            color: c,
                            filled: false,
                            align_right: false,
                        });
                    }
                }
            }
            ChartAnnotation::RegionX {
                x_start,
                x_end,
                label,
                color,
            } => {
                let s = if x_start.is_finite() { *x_start } else { 0.0 };
                let e = if x_end.is_finite() { *x_end } else { 0.0 };
                let left = layout.frac_px_x(s.min(e));
                let right = layout.frac_px_x(s.max(e));
                if (right - left) >= 1.0 {
                    let c = color.unwrap_or(theme.primary.base);
                    shape = shape.fill(
                        vec![[left, y0], [right, y0], [right, y1], [left, y1]],
                        c.alpha(if theme.dark { 0.14 } else { 0.08 }),
                    );
                    if let Some(lbl) = label
                        && !lbl.is_empty()
                    {
                        badges.push(AnnotationBadge {
                            x: left + 4.0,
                            y: y0 + 3.0,
                            text: lbl.clone(),
                            color: c,
                            filled: false,
                            align_right: false,
                        });
                    }
                }
            }
            _ => {}
        }
    }

    // Pass 2: reference lines, point callouts, and free text.
    for ann in annotations {
        match ann {
            ChartAnnotation::LineY {
                value,
                label,
                color,
                dashed,
            } => {
                if let Some(py) = layout.to_px_y(*value) {
                    let c = color.unwrap_or(theme.warning.base);
                    if *dashed {
                        shape = paint_dashed_segment(
                            shape,
                            [x0, py],
                            [x1, py],
                            1.25,
                            [6.0, 4.0],
                            c.alpha(0.90),
                        );
                    } else {
                        shape = shape.segment([x0, py], [x1, py], 1.25, LineCap::Butt, c.alpha(0.90));
                    }
                    if let Some(lbl) = label
                        && !lbl.is_empty()
                    {
                        badges.push(AnnotationBadge {
                            x: x1 - 4.0,
                            y: (py - 18.0).max(y0 + 2.0),
                            text: lbl.clone(),
                            color: c,
                            filled: false,
                            align_right: true,
                        });
                    }
                }
            }
            ChartAnnotation::LineX {
                value,
                label,
                color,
                dashed,
            } => {
                if let Some(px) = layout.to_px_x(*value) {
                    let c = color.unwrap_or(theme.info.base);
                    if *dashed {
                        shape = paint_dashed_segment(
                            shape,
                            [px, y0],
                            [px, y1],
                            1.25,
                            [5.0, 4.0],
                            c.alpha(0.90),
                        );
                    } else {
                        shape = shape.segment([px, y0], [px, y1], 1.25, LineCap::Butt, c.alpha(0.90));
                    }
                    if let Some(lbl) = label
                        && !lbl.is_empty()
                    {
                        let near_right = px > x0 + layout.plot_w * 0.72;
                        badges.push(AnnotationBadge {
                            x: if near_right { px - 4.0 } else { px + 4.0 },
                            y: y0 + 4.0,
                            text: lbl.clone(),
                            color: c,
                            filled: false,
                            align_right: near_right,
                        });
                    }
                }
            }
            ChartAnnotation::Point {
                x_idx,
                y,
                label,
                color,
            } => {
                if let (Some(px), Some(py)) = (layout.cat_px_x(*x_idx), layout.to_px_y(*y)) {
                    let c = color.unwrap_or(theme.primary.base);
                    shape = paint_disc(shape, px, py, 5.2, c);
                    shape = paint_disc(shape, px, py, 2.2, bg);
                    shape = paint_ring_stroke(shape, px, py, 7.5, 1.0, c.alpha(0.45));
                    if !label.is_empty() {
                        let near_right = px > x0 + layout.plot_w * 0.68;
                        badges.push(AnnotationBadge {
                            x: if near_right { px - 8.0 } else { px + 8.0 },
                            y: (py - 22.0).max(y0 + 2.0),
                            text: label.clone(),
                            color: c,
                            filled: true,
                            align_right: near_right,
                        });
                    }
                }
            }
            ChartAnnotation::Text {
                x_frac,
                y_frac,
                text: txt,
                color,
            } => {
                if !txt.is_empty() {
                    let px = layout.frac_px_x(*x_frac);
                    let py = layout.frac_px_y(*y_frac);
                    let c = color.unwrap_or(theme.color_text_secondary);
                    badges.push(AnnotationBadge {
                        x: px,
                        y: py,
                        text: txt.clone(),
                        color: c,
                        filled: false,
                        align_right: *x_frac > 0.72,
                    });
                }
            }
            ChartAnnotation::Region { .. } | ChartAnnotation::RegionX { .. } => {}
        }
    }

    (shape, badges)
}

/// Resolves non-overlapping badge boxes `(left, top, pill_w, pill_h)` inside the plot container
/// using vertical nudging so annotation labels never collide.
fn layout_annotation_badges(
    badges: &[AnnotationBadge],
    container_w: f32,
    container_h: f32,
) -> Vec<[f32; 4]> {
    let pad = 3.0_f32;
    let mut placed: Vec<[f32; 4]> = Vec::with_capacity(badges.len());
    for b in badges {
        let (bw, bh) = estimate_label_size(&b.text, 9.5);
        let pill_w = (bw + 10.0).min((container_w - 4.0).max(16.0));
        let pill_h = bh.max(16.0);
        let max_y = (container_h - pill_h - 2.0).max(2.0);
        let base_top = b.y.clamp(2.0, max_y);
        let left = if b.align_right {
            let right_off = (container_w - b.x).clamp(2.0, (container_w - pill_w - 2.0).max(2.0));
            (container_w - right_off - pill_w).max(2.0)
        } else {
            b.x.clamp(2.0, (container_w - pill_w - 2.0).max(2.0))
        };

        let step = pill_h + pad;
        let offsets = [0.0, -step, step, -2.0 * step, 2.0 * step, -3.0 * step, 3.0 * step];
        let mut chosen_top = base_top;
        for dy in offsets {
            let cand_top = (base_top + dy).clamp(2.0, max_y);
            let rect = [left, cand_top, pill_w, pill_h];
            if placed.iter().all(|&r| !rects_overlap(rect, r, pad - 0.5)) {
                chosen_top = cand_top;
                break;
            }
        }
        placed.push([left, chosen_top, pill_w, pill_h]);
    }
    placed
}

/// Renders [`AnnotationBadge`] items returned by [`paint_annotations`] as crisp inert Rune
/// capsule elements guaranteed to meet WCAG AA contrast against both Light and Dark surfaces,
/// with vertical collision avoidance so nearby badges never smash together.
pub fn render_annotation_badges(
    chart_key: &str,
    badges: Vec<AnnotationBadge>,
    container_w: f32,
    container_h: f32,
    theme: &AntTheme,
) -> Vec<El> {
    let tip_bg = chart_tooltip_surface(theme);
    let soft_border = if theme.dark {
        hex(0x303030)
    } else {
        hex(0xF0F0F0)
    };
    let boxes = layout_annotation_badges(&badges, container_w, container_h);
    let mut out = Vec::with_capacity(badges.len());
    for (i, (b, rect)) in badges.into_iter().zip(boxes).enumerate() {
        let [left, top, pill_w, pill_h] = rect;
        let (fill_c, border_c, fg_c) = if b.filled {
            (b.color, b.color, best_contrast_ink(b.color))
        } else {
            let fg = ensure_chart_aa_contrast(b.color, tip_bg, theme.dark);
            (tip_bg, soft_border, fg)
        };
        let mut badge = el()
            .key(format!("{chart_key}/kit-ann-{i}"))
            .px(5.0)
            .h(pill_h)
            .radius(4.0)
            .fill(fill_c)
            .border(1.0, border_c)
            .box_shadow(Shadow {
                x: 0.0,
                y: 1.0,
                blur: 4.0,
                spread: 0.0,
                color: Color::BLACK.alpha(if theme.dark { 0.30 } else { 0.07 }),
                ..Shadow::default()
            })
            .inert()
            .center()
            .child(
                text(b.text)
                    .font(TextStyle::new(9.5, 600.0).lh(12.0))
                    .color(fg_c)
                    .truncate(),
            );
        if b.align_right {
            let right_off = (container_w - (left + pill_w)).clamp(2.0, (container_w - pill_w - 2.0).max(2.0));
            badge = badge.pin(None, Some(top), Some(right_off), None);
        } else {
            let left_off = left.clamp(2.0, (container_w - pill_w - 2.0).max(2.0));
            badge = badge.pin(Some(left_off), Some(top), None, None);
        }
        out.push(badge);
    }
    out
}

// ---------------------------------------------------------------------------
// 2. Selection & Interaction Contracts
// ---------------------------------------------------------------------------

/// Payload emitted when a user selects a chart datum (`element_select`).
#[derive(Clone, Debug, PartialEq)]
pub struct ChartSelectEvent {
    pub series_id: String,
    pub category: String,
    pub index: usize,
    pub value: f64,
}

impl ChartSelectEvent {
    pub fn new(
        series_id: impl Into<String>,
        category: impl Into<String>,
        index: usize,
        value: f64,
    ) -> Self {
        Self {
            series_id: series_id.into(),
            category: category.into(),
            index,
            value,
        }
    }
}

/// Type-erased callback invoked when a chart element is selected.
pub type ChartSelectFn = Rc<dyn Fn(StateAccess<'_>, ChartSelectEvent, &mut Tx)>;

/// Convenience wrapper turning a typed closure into a [`ChartSelectFn`].
pub fn chart_select_cb<S: 'static>(
    f: impl Fn(&mut S, ChartSelectEvent, &mut Tx) + 'static,
) -> ChartSelectFn {
    Rc::new(move |sa, ev, tx| {
        f(sa.downcast::<S>(), ev, tx);
    })
}

/// Declarative interaction capabilities enabled on a chart (`@ant-design/plots` v2 parity).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChartInteraction {
    pub element_highlight: bool,
    pub highlight_mode: HighlightMode,
    pub element_select: bool,
    pub multi_select: bool,
    pub brush_x_filter: bool,
    pub state_style: ChartStateStyle,
}

impl Default for ChartInteraction {
    fn default() -> Self {
        Self {
            element_highlight: false,
            highlight_mode: HighlightMode::None,
            element_select: false,
            multi_select: false,
            brush_x_filter: false,
            state_style: ChartStateStyle::default(),
        }
    }
}

impl ChartInteraction {
    pub fn element_highlight(mut self, enabled: bool) -> Self {
        self.element_highlight = enabled;
        if enabled {
            if self.highlight_mode == HighlightMode::None {
                self.highlight_mode = HighlightMode::Single;
            }
        } else {
            self.highlight_mode = HighlightMode::None;
        }
        self
    }

    pub fn highlight_mode(mut self, mode: HighlightMode) -> Self {
        self.highlight_mode = mode;
        self.element_highlight = mode != HighlightMode::None;
        self
    }

    pub fn state_style(mut self, style: ChartStateStyle) -> Self {
        self.state_style = style;
        self
    }

    pub fn effective_highlight(&self) -> HighlightMode {
        if self.highlight_mode != HighlightMode::None {
            self.highlight_mode
        } else if self.element_highlight {
            HighlightMode::Single
        } else {
            HighlightMode::None
        }
    }

    pub fn element_select(mut self, enabled: bool) -> Self {
        self.element_select = enabled;
        self
    }

    pub fn multi_select(mut self, enabled: bool) -> Self {
        self.multi_select = enabled;
        self
    }

    pub fn brush_x_filter(mut self, enabled: bool) -> Self {
        self.brush_x_filter = enabled;
        self
    }
}

/// Element highlight scoping strategy aligned with `@ant-design/plots` v2.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum HighlightMode {
    #[default]
    None,
    Single,
    ByX,
    ByColor,
}

/// Canonical element interaction state token.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ElementStateToken {
    #[default]
    Default,
    Active,
    Inactive,
    Selected,
    Unselected,
}

impl ElementStateToken {
    pub fn opacity(self, style: &ChartStateStyle) -> f32 {
        match self {
            Self::Default => 1.0,
            Self::Active => style.active_opacity,
            Self::Inactive => style.inactive_opacity,
            Self::Selected => style.selected_opacity,
            Self::Unselected => style.unselected_opacity,
        }
    }
}

/// Opacity and stroke weights applied to [`ElementStateToken`] states.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChartStateStyle {
    pub active_opacity: f32,
    pub inactive_opacity: f32,
    pub selected_opacity: f32,
    pub unselected_opacity: f32,
    pub active_stroke_boost: f32,
    pub selected_border_width: f32,
}

impl Default for ChartStateStyle {
    fn default() -> Self {
        Self {
            active_opacity: 1.0,
            inactive_opacity: 0.45,
            selected_opacity: 1.0,
            unselected_opacity: 0.50,
            active_stroke_boost: 0.9,
            selected_border_width: 2.0,
        }
    }
}

/// Resolves the canonical [`ElementStateToken`] for an element given selection and hover flags.
pub fn resolve_state_token(
    is_selected: bool,
    has_selection: bool,
    is_hovered: bool,
    has_hover: bool,
    highlight_mode: HighlightMode,
) -> ElementStateToken {
    if is_selected {
        ElementStateToken::Selected
    } else if has_selection {
        ElementStateToken::Unselected
    } else if highlight_mode != HighlightMode::None && is_hovered {
        ElementStateToken::Active
    } else if highlight_mode != HighlightMode::None && has_hover {
        ElementStateToken::Inactive
    } else if is_hovered {
        ElementStateToken::Active
    } else {
        ElementStateToken::Default
    }
}

/// Payload emitted when hovering (or leaving) a chart datum.
#[derive(Clone, Debug, PartialEq)]
pub struct ChartHoverEvent {
    pub chart_key: String,
    pub series_id: Option<String>,
    pub category: String,
    pub index: usize,
    pub value: Option<f64>,
}

/// Type-erased callback invoked when a chart's hover focus changes (`None` on pointer leave).
pub type ChartHoverFn = Rc<dyn Fn(StateAccess<'_>, Option<ChartHoverEvent>, &mut Tx)>;

/// Convenience wrapper turning a typed closure into a [`ChartHoverFn`].
pub fn chart_hover_cb<S: 'static>(
    f: impl Fn(&mut S, Option<ChartHoverEvent>, &mut Tx) + 'static,
) -> ChartHoverFn {
    Rc::new(move |sa, ev, tx| {
        f(sa.downcast::<S>(), ev, tx);
    })
}

// ---------------------------------------------------------------------------
// 2b. Finite One-Shot Enter Animations, Sector Sweep Shader & Live Sync
// ---------------------------------------------------------------------------

/// Timing curve presets aligned with Ant Design Charts v2 / AntV G2 v5.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ChartEasing {
    /// `cubic-bezier(0.23, 1.0, 0.32, 1.0)` (AntV G2 / Ant Design enter benchmark).
    #[default]
    EaseOutQuint,
    /// `cubic-bezier(0.215, 0.61, 0.355, 1.0)` (smooth graph camera/layout tween).
    EaseOutCubic,
    EaseInOut,
    Linear,
}

impl ChartEasing {
    pub const fn to_rune_easing(self) -> Easing {
        match self {
            Self::EaseOutQuint => Easing::cubic(0.23, 1.0, 0.32, 1.0),
            Self::EaseOutCubic => Easing::cubic(0.215, 0.61, 0.355, 1.0),
            Self::EaseInOut => Easing::EASE_IN_OUT,
            Self::Linear => Easing::LINEAR,
        }
    }

    pub fn eval(self, t: f32) -> f32 {
        let x = if t.is_finite() {
            t.clamp(0.0, 1.0)
        } else {
            1.0
        };
        self.to_rune_easing().eval(x)
    }

    pub const fn shader_mode(self) -> f32 {
        match self {
            Self::EaseOutQuint => 0.0,
            Self::EaseOutCubic => 1.0,
            Self::EaseInOut => 2.0,
            Self::Linear => 3.0,
        }
    }
}

/// Finite one-shot enter animation shape for charts and graphs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AnimateType {
    GrowInX,
    GrowInY,
    ScaleInY,
    ScaleInX,
    PathIn,
    SectorIn,
    WaveIn,
    #[default]
    FadeIn,
    ZoomIn,
    Morphing,
    None,
}

/// Finite one-shot enter and update animation settings (strictly settles to `0 FPS` idle).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChartAnimate {
    pub enabled: bool,
    pub enter_type: AnimateType,
    pub duration_ms: u32,
    pub easing: ChartEasing,
    pub update_duration_ms: u32,
    pub respect_reduced_motion: bool,
}

impl Default for ChartAnimate {
    fn default() -> Self {
        Self {
            enabled: true,
            enter_type: AnimateType::FadeIn,
            duration_ms: 420,
            easing: ChartEasing::EaseOutQuint,
            update_duration_ms: 280,
            respect_reduced_motion: true,
        }
    }
}

impl ChartAnimate {
    pub const fn disabled() -> Self {
        Self {
            enabled: false,
            enter_type: AnimateType::None,
            duration_ms: 0,
            easing: ChartEasing::EaseOutQuint,
            update_duration_ms: 0,
            respect_reduced_motion: true,
        }
    }

    pub const fn enter(enter_type: AnimateType, duration_ms: u32) -> Self {
        Self {
            enabled: !matches!(enter_type, AnimateType::None) && duration_ms > 0,
            enter_type,
            duration_ms,
            easing: ChartEasing::EaseOutQuint,
            update_duration_ms: 280,
            respect_reduced_motion: true,
        }
    }

    pub const fn grow_in_x() -> Self {
        Self::enter(AnimateType::GrowInX, 420)
    }

    pub const fn scale_in_y() -> Self {
        Self::enter(AnimateType::ScaleInY, 420)
    }

    pub const fn scale_in_x() -> Self {
        Self::enter(AnimateType::ScaleInX, 420)
    }

    pub const fn sector_in() -> Self {
        Self {
            enabled: true,
            enter_type: AnimateType::SectorIn,
            duration_ms: 680,
            easing: ChartEasing::EaseOutCubic,
            update_duration_ms: 280,
            respect_reduced_motion: true,
        }
    }

    pub const fn wave_in() -> Self {
        Self::enter(AnimateType::WaveIn, 450)
    }

    pub const fn zoom_in() -> Self {
        Self::enter(AnimateType::ZoomIn, 400)
    }

    pub const fn fade_in() -> Self {
        Self::enter(AnimateType::FadeIn, 380)
    }

    pub const fn gauge_sweep() -> Self {
        Self::enter(AnimateType::SectorIn, 480)
    }

    pub const fn graph_tween() -> Self {
        Self {
            enabled: true,
            enter_type: AnimateType::Morphing,
            duration_ms: 250,
            easing: ChartEasing::EaseOutCubic,
            update_duration_ms: 250,
            respect_reduced_motion: true,
        }
    }

    pub const fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub const fn enter_type(mut self, enter_type: AnimateType) -> Self {
        self.enter_type = enter_type;
        self
    }

    pub const fn duration_ms(mut self, duration_ms: u32) -> Self {
        self.duration_ms = duration_ms;
        self
    }

    pub const fn easing(mut self, easing: ChartEasing) -> Self {
        self.easing = easing;
        self
    }

    pub const fn update_duration_ms(mut self, update_duration_ms: u32) -> Self {
        self.update_duration_ms = update_duration_ms;
        self
    }

    pub const fn respect_reduced_motion(mut self, respect: bool) -> Self {
        self.respect_reduced_motion = respect;
        self
    }

    pub fn is_active(&self, theme: &AntTheme) -> bool {
        self.enabled
            && self.enter_type != AnimateType::None
            && self.duration_ms > 0
            && (!self.respect_reduced_motion || theme.motion)
    }

    pub fn enter_anim(&self, theme: &AntTheme) -> Anim {
        if self.is_active(theme) {
            Curve::tween_proportional(self.duration_ms as f32 / 1000.0, self.easing.to_rune_easing())
        } else {
            Anim::INSTANT
        }
    }

    pub fn update_anim(&self, theme: &AntTheme) -> Anim {
        if self.enabled
            && self.update_duration_ms > 0
            && (!self.respect_reduced_motion || theme.motion)
        {
            Curve::tween_proportional(
                self.update_duration_ms as f32 / 1000.0,
                self.easing.to_rune_easing(),
            )
        } else {
            Anim::INSTANT
        }
    }
}

const SECTOR_SWEEP_WGSL: &str = r#"
const TAU: f32 = 6.28318530718;

fn ease_progress(t_raw: f32, mode: u32) -> f32 {
    let t = clamp(t_raw, 0.0, 1.0);
    if (mode == 0u) {
        let u = 1.0 - t;
        return 1.0 - u * u * u * u * u;
    } else if (mode == 1u) {
        let u = 1.0 - t;
        return 1.0 - u * u * u;
    } else if (mode == 2u) {
        return select(
            1.0 - pow(-2.0 * t + 2.0, 3.0) * 0.5,
            4.0 * t * t * t,
            t < 0.5
        );
    }
    return t;
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let src = rune_sample(in.uv);
    let start_rad = u_rune.params[0u].x;
    let sweep_rad = u_rune.params[0u].y;
    let mode = u32(u_rune.params[0u].z + 0.5);
    let raw_t = u_rune.params[2u].x;
    let p = ease_progress(raw_t, mode);
    if (p >= 0.999 || sweep_rad <= 1e-4) {
        return src;
    }
    let revealed = sweep_rad * p;
    let size = u_rune.pixel_size;
    let center = size * 0.5;
    let base_p = in.uv * size - center;
    let edge_px = max(0.015, 1.25 / max(min(size.x, size.y) * 0.5, 12.0));

    var vis_sum = 0.0;
    for (var s = 0u; s < 4u; s = s + 1u) {
        var off = vec2<f32>(-0.125, 0.375);
        if (s == 0u) { off = vec2<f32>(-0.375, -0.125); }
        else if (s == 1u) { off = vec2<f32>(0.125, -0.375); }
        else if (s == 2u) { off = vec2<f32>(0.375, 0.125); }
        let sp = base_p + off;
        let rel_raw = atan2(sp.y, sp.x) - start_rad;
        let rel = rel_raw - TAU * floor(rel_raw / TAU);
        if (rel <= sweep_rad) {
            let vis = select(
                clamp((revealed - rel) / edge_px + 0.5, 0.0, 1.0),
                0.0,
                p <= 0.002
            );
            vis_sum = vis_sum + vis;
        } else {
            vis_sum = vis_sum + 1.0;
        }
    }
    return src * (vis_sum * 0.25);
}
"#;

static SECTOR_SWEEP_SHADER: OnceLock<ShaderSpec> = OnceLock::new();

/// Shared 4× RGSS WGSL clockwise angular sweep mask shader (`clock = false`, strict `0 FPS` idle).
pub fn chart_sector_sweep_shader_spec() -> ShaderSpec {
    SECTOR_SWEEP_SHADER
        .get_or_init(|| ShaderSpec::new(SECTOR_SWEEP_WGSL))
        .clone()
}

#[derive(Clone)]
struct ChartEnterStoreEntry {
    replay_token: u64,
    duration_ms: u32,
    enter_type: AnimateType,
    easing: ChartEasing,
    tween: Tween<f32>,
    scale_tween: Tween<f32>,
    trim_tween: Tween<[f32; 2]>,
}

#[derive(Clone)]
struct ChartRotTweenEntry {
    replay_token: u64,
    from_bits: u32,
    to_bits: u32,
    duration_ms: u32,
    tween: Tween<f32>,
}

/// Active or settled finite one-shot enter animation handle returned by [`chart_enter_progress`].
#[derive(Clone)]
pub struct ChartEnterAnim {
    active: bool,
    enter_type: AnimateType,
    duration_ms: u32,
    easing: ChartEasing,
    replay_token: u64,
    tween: Option<Tween<f32>>,
    scale_tween: Option<Tween<f32>>,
    trim_tween: Option<Tween<[f32; 2]>>,
}

impl ChartEnterAnim {
    pub fn settled() -> Self {
        Self {
            active: false,
            enter_type: AnimateType::None,
            duration_ms: 0,
            easing: ChartEasing::EaseOutQuint,
            replay_token: 0,
            tween: None,
            scale_tween: None,
            trim_tween: None,
        }
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn initial_progress(&self) -> f32 {
        if self.active { 0.0 } else { 1.0 }
    }

    pub fn eval_at(&self, elapsed_ms: f32) -> f32 {
        if !self.active || self.duration_ms == 0 {
            return 1.0;
        }
        let raw = (elapsed_ms / self.duration_ms as f32).clamp(0.0, 1.0);
        self.easing.eval(raw)
    }

    pub fn enter_type(&self) -> AnimateType {
        self.enter_type
    }

    pub fn duration_ms(&self) -> u32 {
        self.duration_ms
    }

    pub fn easing(&self) -> ChartEasing {
        self.easing
    }

    pub fn replay_token(&self) -> u64 {
        self.replay_token
    }

    pub fn progress_tween(&self) -> Option<&Tween<f32>> {
        self.tween.as_ref()
    }

    /// Returns a smoothed uniform binding (`(Binding<f32>, shader_easing_mode)`) suitable for
    /// `ShaderUniforms::live_f32` / `build_circular_arc_ctx_animated`. Setting `.rest_with(Anim::INSTANT)`
    /// opts into Rune's `Property::ShaderF32` live latch so render-time `Tween` ticks update GPU
    /// shader uniforms every frame and settle cleanly to strict `0 FPS` idle.
    pub fn shader_progress_binding(&self) -> Option<(rune::live::Binding<f32>, f32)> {
        if !self.active {
            return None;
        }
        let tw = self.tween.as_ref()?;
        Some((
            rune::live::Binding::from(tw).rest_with(Anim::INSTANT),
            self.easing.shader_mode(),
        ))
    }

    /// Wraps a chart's data layer in a fixed-topology `{chart_key}/enter-reveal` container driven
    /// by finite render-time [`Tween`] tracks that settle strictly to `0 FPS` idle.
    pub fn wrap_plot(&self, chart_key: &str, plot_layer: El) -> El {
        let base = el()
            .key(format!("{chart_key}/enter-reveal"))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert();
        if !self.active {
            return base.child(plot_layer);
        }
        let Some(ref tw) = self.tween else {
            return base.child(plot_layer);
        };
        match self.enter_type {
            AnimateType::GrowInX | AnimateType::ScaleInX => {
                base.origin(0.0, 0.5).clip_x().live_w_frac(tw).child(plot_layer)
            }
            AnimateType::ScaleInY | AnimateType::GrowInY => {
                base.origin(0.5, 1.0).clip_soft(0.0).live_h_frac(tw).child(plot_layer)
            }
            AnimateType::ZoomIn | AnimateType::SectorIn | AnimateType::WaveIn => {
                let stw = self.scale_tween.as_ref().unwrap_or(tw);
                base.origin(0.5, 0.5)
                    .live_scale(stw)
                    .live_opacity(tw)
                    .child(plot_layer)
            }
            AnimateType::PathIn => {
                let wrapped = if let Some(ref trim_tw) = self.trim_tween {
                    plot_layer.live_trim(trim_tw)
                } else {
                    plot_layer
                };
                base.child(wrapped)
            }
            AnimateType::FadeIn | AnimateType::Morphing => base.live_opacity(tw).child(plot_layer),
            AnimateType::None => base.child(plot_layer),
        }
    }

    /// Wraps a polar/radial chart layer with a clockwise WGSL premultiplied alpha sweep reveal
    /// directly on the isolated `plot_layer` subtree (`clock = false`, strict `0 FPS` idle once
    /// `t == 1.0`). Caller should keep tracks, center summaries, and text labels in sibling layers
    /// outside this wrapper so they are never sliced mid-sweep.
    pub fn wrap_sector_plot(
        &self,
        cx: &UiCtx,
        chart_key: &str,
        plot_layer: El,
        _bg: Color,
        start_rad: f32,
        sweep_rad: f32,
    ) -> El {
        let base = el()
            .key(format!("{chart_key}/enter-reveal"))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert();
        if !self.active {
            return base.child(plot_layer);
        }
        let Some((binding, easing_mode)) = self.shader_progress_binding() else {
            return base.child(plot_layer);
        };
        let spec = chart_sector_sweep_shader_spec();
        let status = cx.shader_status(&spec);
        if status == Some(ShaderStatus::Failed) {
            return base.child(plot_layer);
        }
        let ready_bit = if status == Some(ShaderStatus::Ready) {
            1.0
        } else {
            0.0
        };
        let uniforms = ShaderUniforms::new()
            .vec4([start_rad, sweep_rad, easing_mode, ready_bit])
            .vec4([0.0; 4])
            .live_f32(binding);
        base.shader(ElementShader::new(spec).uniforms(uniforms))
            .child(plot_layer)
    }

    /// Returns a `WidgetStore`-backed finite rotation tween (`from_rad -> to_rad`) synchronized
    /// with this enter animation (used by `GaugeChart` needle sweep).
    pub fn sync_rotation_tween(
        &self,
        cx: &UiCtx,
        key: &str,
        from_rad: f32,
        to_rad: f32,
    ) -> Option<Tween<f32>> {
        if !self.active || self.duration_ms == 0 {
            return None;
        }
        let from_bits = from_rad.to_bits();
        let to_bits = to_rad.to_bits();
        let store = cx.store();
        let scope = cx.scope();
        if let Some(entry) = store.get::<ChartRotTweenEntry>(scope, key)
            && entry.replay_token == self.replay_token
            && entry.from_bits == from_bits
            && entry.to_bits == to_bits
            && entry.duration_ms == self.duration_ms
        {
            return Some(entry.tween);
        }
        let tween = Tween::linear(
            from_rad,
            to_rad,
            Duration::from_millis(self.duration_ms as u64),
        );
        store.set_silent(
            scope,
            key,
            ChartRotTweenEntry {
                replay_token: self.replay_token,
                from_bits,
                to_bits,
                duration_ms: self.duration_ms,
                tween: tween.clone(),
            },
        );
        Some(tween)
    }
}

/// Returns a `WidgetStore`-backed finite one-shot enter animation handle keyed by
/// `(cx.scope(), chart_key)` and restarted whenever `replay_token` changes (zero `thread_local!`).
pub fn chart_enter_progress(
    cx: &UiCtx,
    chart_key: &str,
    animate: ChartAnimate,
    replay_token: u64,
) -> ChartEnterAnim {
    if !animate.is_active(cx.theme()) {
        return ChartEnterAnim::settled();
    }
    let store = cx.store();
    let scope = cx.scope();
    let key = format!("{chart_key}/enter-anim");
    if let Some(entry) = store.get::<ChartEnterStoreEntry>(scope, &key)
        && entry.replay_token == replay_token
        && entry.duration_ms == animate.duration_ms
        && entry.enter_type == animate.enter_type
        && entry.easing == animate.easing
    {
        return ChartEnterAnim {
            active: true,
            enter_type: entry.enter_type,
            duration_ms: entry.duration_ms,
            easing: entry.easing,
            replay_token: entry.replay_token,
            tween: Some(entry.tween),
            scale_tween: Some(entry.scale_tween),
            trim_tween: Some(entry.trim_tween),
        };
    }
    let dur = Duration::from_millis(animate.duration_ms as u64);
    let entry = ChartEnterStoreEntry {
        replay_token,
        duration_ms: animate.duration_ms,
        enter_type: animate.enter_type,
        easing: animate.easing,
        tween: Tween::linear(0.0_f32, 1.0_f32, dur),
        scale_tween: Tween::linear(0.84_f32, 1.0_f32, dur),
        trim_tween: Tween::linear([0.0_f32, 0.0_f32], [0.0_f32, 1.0_f32], dur),
    };
    store.set_silent(scope, &key, entry.clone());
    ChartEnterAnim {
        active: true,
        enter_type: entry.enter_type,
        duration_ms: entry.duration_ms,
        easing: entry.easing,
        replay_token: entry.replay_token,
        tween: Some(entry.tween),
        scale_tween: Some(entry.scale_tween),
        trim_tween: Some(entry.trim_tween),
    }
}

#[derive(Clone)]
struct ChartLiveF32Entry {
    live: Live<f32>,
    last: f32,
}

/// Syncs a `WidgetStore`-backed `Live<f32>` to `target`, snapping on first mount or reduced
/// motion and smoothly animating subsequent updates via `animate.update_anim(theme)`.
pub fn sync_chart_live_f32(
    cx: &UiCtx,
    key: &str,
    target: f32,
    animate: &ChartAnimate,
) -> rune::live::Binding<f32> {
    let val = if target.is_finite() { target } else { 0.0 };
    let store = cx.store();
    let scope = cx.scope();
    let anim_on = animate.enabled && animate.update_duration_ms > 0 && (!animate.respect_reduced_motion || cx.theme().motion);
    let live = match store.get::<ChartLiveF32Entry>(scope, key) {
        Some(mut entry) => {
            if (entry.last - val).abs() > 1e-4 {
                if anim_on {
                    entry.live.set(val);
                } else {
                    entry.live.snap(val);
                }
                entry.last = val;
                store.set_silent(scope, key, entry.clone());
            }
            entry.live
        }
        None => {
            let live = Live::new(val);
            store.set_silent(scope, key, ChartLiveF32Entry { live: live.clone(), last: val });
            live
        }
    };
    if anim_on {
        live.smooth_with(animate.update_anim(cx.theme()))
    } else {
        rune::live::Binding::from(&live)
    }
}

#[derive(Clone)]
struct ChartLiveVec2Entry {
    live: Live<[f32; 2]>,
    last: [f32; 2],
}

/// Syncs a `WidgetStore`-backed `Live<[f32; 2]>` to `target`, snapping on first mount or reduced
/// motion and smoothly animating subsequent updates via `animate.update_anim(theme)`.
pub fn sync_chart_live_vec2(
    cx: &UiCtx,
    key: &str,
    target: [f32; 2],
    animate: &ChartAnimate,
) -> rune::live::Binding<[f32; 2]> {
    let val = [
        if target[0].is_finite() { target[0] } else { 0.0 },
        if target[1].is_finite() { target[1] } else { 0.0 },
    ];
    let store = cx.store();
    let scope = cx.scope();
    let anim_on = animate.enabled && animate.update_duration_ms > 0 && (!animate.respect_reduced_motion || cx.theme().motion);
    let live = match store.get::<ChartLiveVec2Entry>(scope, key) {
        Some(mut entry) => {
            if (entry.last[0] - val[0]).abs() > 0.05 || (entry.last[1] - val[1]).abs() > 0.05 {
                if anim_on {
                    entry.live.set(val);
                } else {
                    entry.live.snap(val);
                }
                entry.last = val;
                store.set_silent(scope, key, entry.clone());
            }
            entry.live
        }
        None => {
            let live = Live::new(val);
            store.set_silent(scope, key, ChartLiveVec2Entry { live: live.clone(), last: val });
            live
        }
    };
    if anim_on {
        live.smooth_with(animate.update_anim(cx.theme()))
    } else {
        rune::live::Binding::from(&live)
    }
}

// ---------------------------------------------------------------------------
// 2c. Gliding `.g2-tooltip` v2 (Always-Mounted Persistent) & Cross-Chart Link Group
// ---------------------------------------------------------------------------

/// Placement policy for floating `.g2-tooltip` cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TooltipPlacement {
    /// Standard side-flipping placement inside plot bounds, automatically upgrading to `Top`
    /// when `bounds_h < 100.0` (compact Sparkline / Tiny micro-charts).
    #[default]
    Auto,
    /// Places the tooltip strictly above the chart (`y = -tip_h - 10.0`), raised above cards
    /// and clamped horizontally to viewport bounds so it never occludes the cursor or mini chart.
    Top,
}

/// Computed bounding rectangle for a floating chart tooltip card.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TooltipRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[inline]
fn estimate_tip_text_width(s: &str) -> f32 {
    let mut w = 0.0_f32;
    for ch in s.chars() {
        if ch.is_ascii() {
            w += 7.5;
        } else {
            w += 13.0;
        }
    }
    w
}

/// Estimates tooltip card `(width, height)` accurately for mixed ASCII/CJK text with generous
/// bottom padding so borders and drop shadows never clip.
pub fn estimate_tooltip_size(title: &str, rows: &[ChartTooltipRow]) -> (f32, f32) {
    let mut max_line_w = estimate_tip_text_width(title);
    for item in rows {
        let dot_w = if item.color.is_some() { 12.0 } else { 0.0 };
        let line_w = dot_w + estimate_tip_text_width(&item.label) + 18.0 + estimate_tip_text_width(&item.value);
        if line_w > max_line_w {
            max_line_w = line_w;
        }
    }
    let est_w = (max_line_w + 28.0).clamp(148.0, 320.0);
    let has_title = !title.trim().is_empty();
    let est_h = (if has_title { 28.0 } else { 10.0 }) + rows.len() as f32 * 22.0 + 26.0;
    (est_w, est_h)
}

/// Returns the tight rendered height of `style_g2_tooltip_card` (`py(10) + border(1)` = 22px,
/// 16px per title/row line, 5px gap between children) for crisp above-chart offset math.
pub fn estimate_tooltip_content_height(title: &str, rows: &[ChartTooltipRow]) -> f32 {
    let has_title = !title.trim().is_empty();
    let children = rows.len() + usize::from(has_title);
    22.0
        + if has_title { 16.0 } else { 0.0 }
        + rows.len() as f32 * 16.0
        + children.saturating_sub(1) as f32 * 5.0
}

/// Computes a non-occluding tooltip rectangle respecting [`TooltipPlacement`]. When `placement`
/// is [`TooltipPlacement::Top`] or `bounds_h < 100.0` (under `Auto`), places the card strictly
/// above `y = 0.0` (`bottom == -10.0`) centered over `anchor_x`. For normal-height plots, flips
/// left/up near edges and guards against clamping onto `(anchor_x, anchor_y)`.
pub fn compute_tooltip_rect_with_placement(
    anchor_x: f32,
    anchor_y: f32,
    bounds_w: f32,
    bounds_h: f32,
    title: &str,
    rows: &[ChartTooltipRow],
    placement: TooltipPlacement,
) -> TooltipRect {
    let ax = if anchor_x.is_finite() { anchor_x } else { 0.0 };
    let ay = if anchor_y.is_finite() { anchor_y } else { 0.0 };
    let bw = if bounds_w.is_finite() && bounds_w > 8.0 {
        bounds_w
    } else {
        320.0
    };
    let bh = if bounds_h.is_finite() && bounds_h > 8.0 {
        bounds_h
    } else {
        240.0
    };
    let use_top = placement == TooltipPlacement::Top
        || (placement == TooltipPlacement::Auto && bh < 100.0);
    let (est_w, est_h) = estimate_tooltip_size(title, rows);
    if use_top {
        let tip_h = estimate_tooltip_content_height(title, rows);
        let x = if bw >= est_w {
            (ax - est_w * 0.5).clamp(0.0, bw - est_w)
        } else {
            ax - est_w * 0.5
        };
        return TooltipRect {
            x,
            y: -tip_h - 10.0,
            w: est_w,
            h: tip_h,
        };
    }
    let raw_x = if ax + 14.0 + est_w <= bw - 6.0 {
        ax + 14.0
    } else {
        ax - est_w - 14.0
    };
    let raw_y = if ay + 10.0 + est_h <= bh - 6.0 {
        ay + 10.0
    } else {
        ay - est_h - 10.0
    };
    let max_x = (bw - est_w - 4.0).max(4.0);
    let max_y = (bh - est_h - 4.0).max(4.0);
    let x = raw_x.clamp(4.0, max_x);
    let mut y = raw_y.clamp(4.0, max_y);
    let tip_h = estimate_tooltip_content_height(title, rows);
    let covers_cursor = ax >= x - 6.0
        && ax <= x + est_w + 6.0
        && ay >= y - 6.0
        && ay <= y + tip_h + 6.0;
    if covers_cursor {
        if ay - tip_h - 10.0 >= 4.0 {
            y = ay - tip_h - 10.0;
        } else if ay + 12.0 + tip_h <= bh - 4.0 {
            y = ay + 12.0;
        } else if ay >= bh * 0.5 {
            y = (ay - tip_h - 10.0).max(4.0);
        } else {
            y = (ay + 12.0).min(max_y);
        }
    }
    TooltipRect {
        x,
        y,
        w: est_w,
        h: est_h,
    }
}

/// Computes an unclipped tooltip rectangle inside `[0, bounds_w] × [0, bounds_h]` with smart
/// horizontal left-flip and vertical upward-flip when near bottom/right edges (automatically
/// promoting plots shorter than `100.0px` to above-chart placement).
pub fn compute_tooltip_rect(
    anchor_x: f32,
    anchor_y: f32,
    bounds_w: f32,
    bounds_h: f32,
    title: &str,
    rows: &[ChartTooltipRow],
) -> TooltipRect {
    compute_tooltip_rect_with_placement(
        anchor_x,
        anchor_y,
        bounds_w,
        bounds_h,
        title,
        rows,
        TooltipPlacement::Auto,
    )
}

/// Snappy critically-damped chase spring (`bounce = 0.0`, `duration = 0.12s`,
/// `omega ≈ 52.36 rad/s`, `rest_within = 0.5px`) for `.g2-tooltip`:
/// - C¹ velocity-preserving retargets (`Blend::Merge` + `Velocity::Inherit`), zero starvation.
/// - Zero overshoot (`bounce = 0.0`); closes >96% of a cross-chart jump within 100ms
///   and tracks smooth sweeps within ~19px at 500 px/s.
/// - Converges within `0.5px` in ~160ms and immediately stops ticking -> strict `0 FPS` idle.
const TOOLTIP_CHASE_SPRING: Spring = Spring::new(0.12, 0.0);
const TOOLTIP_CHASE_REST_PX: f32 = 0.5;
const TOOLTIP_FADE_DURATION_S: f32 = 0.11;

#[derive(Clone)]
struct GlidingTooltipState {
    pos: Live<[f32; 2]>,
    opacity: Live<f32>,
    last_target: [f32; 2],
    last_title: String,
    last_rows: Vec<ChartTooltipRow>,
    is_visible: bool,
    has_shown: bool,
}

#[inline]
pub(crate) fn apply_persistent_tooltip_motion(
    tip: El,
    pos: &Live<[f32; 2]>,
    opacity: &Live<f32>,
    theme: &AntTheme,
) -> El {
    let tip = if theme.motion {
        tip.live_offset(
            pos.smooth(TOOLTIP_CHASE_SPRING)
                .rest_within(TOOLTIP_CHASE_REST_PX),
        )
        .live_opacity(opacity.smooth_with(Curve::tween_proportional(
            TOOLTIP_FADE_DURATION_S,
            Easing::EASE_OUT,
        )))
    } else {
        tip.live_offset(pos).live_opacity(opacity)
    };
    tip.transition(Transition::none())
        .transition_motion(Anim::INSTANT, Anim::INSTANT)
        .frame_motion(Anim::INSTANT)
}

#[inline]
fn style_g2_tooltip_card(
    key: String,
    title: &str,
    rows: &[ChartTooltipRow],
    theme: &AntTheme,
) -> El {
    let tip_bg = if theme.dark {
        hex(0x1F1F1F)
    } else {
        Color::WHITE.alpha(0.96)
    };
    let contrast_bg = chart_tooltip_surface(theme);
    let border_c = if theme.dark {
        hex(0x303030)
    } else {
        hex(0xF0F0F0)
    };
    let lbl_fg = ensure_chart_aa_contrast(theme.color_text_secondary, contrast_bg, theme.dark);
    let title_fg = ensure_chart_aa_contrast(theme.color_text, contrast_bg, theme.dark);
    let mut tip = col()
        .key(key)
        .pin(Some(0.0), Some(0.0), None, None)
        .min_w(120.0)
        .px(12.0)
        .py(10.0)
        .gap(5.0)
        .radius(4.0)
        .fill(tip_bg)
        .border(1.0, border_c)
        .box_shadow(Shadow {
            x: 0.0,
            y: 6.0,
            blur: 12.0,
            spread: 0.0,
            color: Color::BLACK.alpha(if theme.dark { 0.44 } else { 0.12 }),
            ..Shadow::default()
        })
        .inert();
    if !title.trim().is_empty() {
        tip = tip.child(
            text(title.to_owned())
                .font(TextStyle::new(12.0, 600.0).lh(16.0))
                .color(title_fg),
        );
    }
    for item in rows {
        let mut left = row().gap(6.0).center_y().shrink_by(0.0);
        if let Some(c) = item.color {
            left = left.child(el().size(6.0, 6.0).radius(3.0).shrink_by(0.0).fill(c));
        }
        left = left.child(
            text(item.label.clone())
                .font(TextStyle::new(12.0, 400.0).lh(16.0))
                .color(lbl_fg),
        );
        let mut val_font = theme.font_tabular(12.0).lh(16.0);
        val_font.weight = 600.0;
        let r = row()
            .w_full()
            .justify_between()
            .gap(16.0)
            .center_y()
            .child(left)
            .child(
                text(item.value.clone())
                    .font(val_font)
                    .color(title_fg)
                    .shrink_by(0.0),
            );
        tip = tip.child(r);
    }
    tip
}

/// Builds a `.g2-tooltip` card matching live `ant-design-charts.antgroup.com` styling:
/// `rgba(255,255,255,0.96)` (dark `#1F1F1F`), `0 6px 12px rgba(0,0,0,0.12)`, `4px` radius,
/// `10-12px` padding, `min-width: 120px`, `12px` text, `pointer-events: none` (`.inert()`),
/// bound to `pos` for snappy critically-damped chase settling to `0 FPS` idle.
pub fn build_gliding_tooltip_card(
    key: String,
    title: impl Into<String>,
    rows: Vec<ChartTooltipRow>,
    pos: &Live<[f32; 2]>,
    theme: &AntTheme,
) -> El {
    let title = title.into();
    let tip = style_g2_tooltip_card(key, &title, &rows, theme);
    if theme.motion {
        tip.live_offset(
            pos.smooth(TOOLTIP_CHASE_SPRING)
                .rest_within(TOOLTIP_CHASE_REST_PX),
        )
        .transition(Transition::none())
        .transition_motion(Anim::INSTANT, Anim::INSTANT)
        .frame_motion(Anim::INSTANT)
    } else {
        tip.live_offset(pos)
            .transition(Transition::none())
            .transition_motion(Anim::INSTANT, Anim::INSTANT)
            .frame_motion(Anim::INSTANT)
    }
}

/// Builds an always-mounted persistent `.g2-tooltip` card under key `"{chart_key}/g2-tooltip"`
/// bound to caller-owned `pos` and `opacity` `Live` handles (used by zero-rebuild `tx.live_only()`
/// maps such as `geo_map.rs`). Keeps a `0×0` inert placeholder when `content` is `None`.
pub fn build_persistent_live_tooltip_card(
    chart_key: &str,
    content: Option<(String, Vec<ChartTooltipRow>)>,
    pos: &Live<[f32; 2]>,
    opacity: &Live<f32>,
    theme: &AntTheme,
) -> El {
    let key = format!("{chart_key}/g2-tooltip");
    let base = match content {
        Some((title, rows)) if !title.trim().is_empty() || !rows.is_empty() => {
            style_g2_tooltip_card(key, &title, &rows, theme)
        }
        _ => el()
            .key(key)
            .pin(Some(0.0), Some(0.0), None, None)
            .size(0.0, 0.0)
            .inert(),
    };
    apply_persistent_tooltip_motion(base, pos, opacity, theme)
}

/// Renders an always-mounted `WidgetStore`-backed gliding `.g2-tooltip` under fixed key
/// `"{chart_key}/g2-tooltip"`.
///
/// - When transitioning `hidden -> visible`, snaps `(x, y)` directly to the initial target so it
///   fades in smoothly in place (never flies in from `(0, 0)`).
/// - When transitioning `Some(A) -> Some(B)` while visible, keeps `opacity = 1.0` and chases
///   `(x, y)` from `A` to `B` with a critically-damped `120ms` spring (rest threshold `0.5px`).
/// - When transitioning `visible -> hidden`, retains `last_title`/`last_rows` during the `110ms`
///   fade-out so text never blanks mid-fade, then settles cleanly to **`0 FPS` idle**.
/// - Before first hover (`!has_shown`), renders a `0×0` inert placeholder bound to the same
///   `Live` handles to avoid overflow warnings on tiny widgets while preserving binding identity.
pub fn render_persistent_tooltip(
    cx: &UiCtx,
    chart_key: &str,
    content: Option<(String, Vec<ChartTooltipRow>, [f32; 2])>,
) -> El {
    let store = cx.store();
    let scope = cx.scope();
    let tip_key = format!("{chart_key}/glide-tip");
    let theme = cx.theme();
    let sanitize = |p: [f32; 2]| {
        [
            if p[0].is_finite() { p[0] } else { 0.0 },
            if p[1].is_finite() { p[1] } else { 0.0 },
        ]
    };

    let state = match (store.get::<GlidingTooltipState>(scope, &tip_key), content) {
        (Some(mut st), Some((title, rows, raw_pos))) => {
            let target = sanitize(raw_pos);
            if !st.is_visible {
                // Hidden -> visible: snap position to entry target, fade opacity in smoothly.
                st.pos.snap(target);
                if theme.motion {
                    st.opacity.set(1.0);
                } else {
                    st.opacity.snap(1.0);
                }
            } else {
                // Visible A -> B: keep opacity at 1.0 and smoothly glide position.
                if (st.last_target[0] - target[0]).abs() > 0.25
                    || (st.last_target[1] - target[1]).abs() > 0.25
                {
                    if theme.motion {
                        st.pos.set(target);
                    } else {
                        st.pos.snap(target);
                    }
                }
                if st.opacity.get() < 0.999 {
                    if theme.motion {
                        st.opacity.set(1.0);
                    } else {
                        st.opacity.snap(1.0);
                    }
                }
            }
            st.last_target = target;
            st.last_title = title;
            st.last_rows = rows;
            st.is_visible = true;
            st.has_shown = true;
            store.set_silent(scope, &tip_key, st.clone());
            st
        }
        (Some(mut st), None) => {
            if st.is_visible {
                if theme.motion {
                    st.opacity.set(0.0);
                } else {
                    st.opacity.snap(0.0);
                }
                st.is_visible = false;
                store.set_silent(scope, &tip_key, st.clone());
            }
            st
        }
        (None, Some((title, rows, raw_pos))) => {
            let target = sanitize(raw_pos);
            let st = GlidingTooltipState {
                pos: Live::new(target),
                opacity: Live::new(1.0),
                last_target: target,
                last_title: title,
                last_rows: rows,
                is_visible: true,
                has_shown: true,
            };
            store.set_silent(scope, &tip_key, st.clone());
            st
        }
        (None, None) => {
            let st = GlidingTooltipState {
                pos: Live::new([0.0, 0.0]),
                opacity: Live::new(0.0),
                last_target: [0.0, 0.0],
                last_title: String::new(),
                last_rows: Vec::new(),
                is_visible: false,
                has_shown: false,
            };
            store.set_silent(scope, &tip_key, st.clone());
            st
        }
    };

    let card_content = if state.has_shown
        && (!state.last_title.trim().is_empty() || !state.last_rows.is_empty())
    {
        Some((state.last_title, state.last_rows))
    } else {
        None
    };
    build_persistent_live_tooltip_card(chart_key, card_content, &state.pos, &state.opacity, theme)
}

/// Renders an always-mounted persistent gliding `.g2-tooltip` under `"{chart_key}/g2-tooltip"`
/// honoring [`TooltipPlacement`]. When `Top` (or `Auto` with `bounds[1] < 100.0`), the tooltip
/// rises above the chart (`.raise()`), stays unclipped over neighboring KPI cards, and clamps
/// horizontally against the viewport when `host_rect` is supplied.
pub fn render_gliding_tooltip_with_placement(
    cx: &UiCtx,
    chart_key: &str,
    content: Option<(String, Vec<ChartTooltipRow>, [f32; 2])>,
    bounds: [f32; 2],
    placement: TooltipPlacement,
    host_rect: Option<[f32; 4]>,
) -> El {
    let use_top = placement == TooltipPlacement::Top
        || (placement == TooltipPlacement::Auto && bounds[1] < 100.0);
    let vp_w = cx.theme().screens().width.max(320.0);
    let placed = content.map(|(title, rows, anchor)| {
        let mut rect = compute_tooltip_rect_with_placement(
            anchor[0], anchor[1], bounds[0], bounds[1], &title, &rows, placement,
        );
        if use_top
            && let Some(hr) = host_rect
        {
            let min_local_x = 8.0 - hr[0];
            let max_local_x = (vp_w - 8.0 - rect.w) - hr[0];
            if min_local_x <= max_local_x {
                rect.x = rect.x.clamp(min_local_x, max_local_x);
            }
        }
        (title, rows, [rect.x, rect.y])
    });
    let el = render_persistent_tooltip(cx, chart_key, placed);
    if use_top { el.raise() } else { el }
}

/// Computes an unclipped auto-flipped [`TooltipRect`] inside `bounds = [bounds_w, bounds_h]` for
/// `content = Some((title, rows, [anchor_x, anchor_y]))` and renders an always-mounted
/// persistent gliding `.g2-tooltip` under `"{chart_key}/g2-tooltip"`.
pub fn render_gliding_tooltip_placed(
    cx: &UiCtx,
    chart_key: &str,
    content: Option<(String, Vec<ChartTooltipRow>, [f32; 2])>,
    bounds: [f32; 2],
) -> El {
    render_gliding_tooltip_with_placement(
        cx,
        chart_key,
        content,
        bounds,
        TooltipPlacement::Auto,
        None,
    )
}

/// Renders an always-mounted `WidgetStore`-backed gliding `.g2-tooltip` under fixed key
/// `"{chart_key}/g2-tooltip"` (delegates directly to [`render_persistent_tooltip`]).
pub fn render_gliding_tooltip(
    cx: &UiCtx,
    chart_key: &str,
    content: Option<(String, Vec<ChartTooltipRow>, [f32; 2])>,
) -> El {
    render_persistent_tooltip(cx, chart_key, content)
}

// ---------------------------------------------------------------------------
// 2d. Container-Level Gap-Bridging Hover Helpers
// ---------------------------------------------------------------------------

/// Maps container-local pointer `(x, y)` onto the nearest `(col, row)` inside a rectangular grid
/// spanning `[grid_x, grid_x + grid_w] × [grid_y, grid_y + grid_h]`. Sweeping across inter-cell
/// gaps always resolves cleanly to the nearest valid cell (`None` only outside bounds or empty).
#[allow(clippy::too_many_arguments)]
pub fn nearest_grid_cell(
    x: f32,
    y: f32,
    cols: usize,
    rows: usize,
    grid_x: f32,
    grid_y: f32,
    grid_w: f32,
    grid_h: f32,
) -> Option<(usize, usize)> {
    if cols == 0
        || rows == 0
        || !x.is_finite()
        || !y.is_finite()
        || !grid_x.is_finite()
        || !grid_y.is_finite()
        || !grid_w.is_finite()
        || !grid_h.is_finite()
        || grid_w <= 0.0
        || grid_h <= 0.0
    {
        return None;
    }
    if x < grid_x || x > grid_x + grid_w || y < grid_y || y > grid_y + grid_h {
        return None;
    }
    let col = (((x - grid_x) / grid_w) * cols as f32)
        .floor()
        .clamp(0.0, (cols - 1) as f32) as usize;
    let row = (((y - grid_y) / grid_h) * rows as f32)
        .floor()
        .clamp(0.0, (rows - 1) as f32) as usize;
    Some((col, row))
}

/// Maps a 1D coordinate `pos` inside `[start, start + span]` onto the nearest band index
/// `0..count`, eliminating `None` flicker across gaps between discrete bars or rows.
pub fn nearest_band_index(pos: f32, count: usize, start: f32, span: f32) -> Option<usize> {
    if count == 0
        || !pos.is_finite()
        || !start.is_finite()
        || !span.is_finite()
        || span <= 0.0
    {
        return None;
    }
    if pos < start || pos > start + span {
        return None;
    }
    let idx = (((pos - start) / span) * count as f32)
        .floor()
        .clamp(0.0, (count - 1) as f32) as usize;
    Some(idx)
}

/// Maps container-local pointer `(x, y)` onto the nearest valid calendar day index `week * days + day`
/// (`< total_cells`), bridging gaps between calendar cells without emitting `None`.
#[allow(clippy::too_many_arguments)]
pub fn nearest_calendar_cell(
    x: f32,
    y: f32,
    weeks: usize,
    days: usize,
    cell_pitch: f32,
    grid_x: f32,
    grid_y: f32,
    total_cells: usize,
) -> Option<usize> {
    if weeks == 0
        || days == 0
        || total_cells == 0
        || !x.is_finite()
        || !y.is_finite()
        || !cell_pitch.is_finite()
        || !grid_x.is_finite()
        || !grid_y.is_finite()
        || cell_pitch <= 0.0
    {
        return None;
    }
    let grid_w = weeks as f32 * cell_pitch;
    let grid_h = days as f32 * cell_pitch;
    if x < grid_x || x > grid_x + grid_w || y < grid_y || y > grid_y + grid_h {
        return None;
    }
    let week = (((x - grid_x) / cell_pitch).floor()).clamp(0.0, (weeks - 1) as f32) as usize;
    let day = (((y - grid_y) / cell_pitch).floor()).clamp(0.0, (days - 1) as f32) as usize;
    let idx = week * days + day;
    if idx < total_cells {
        Some(idx)
    } else {
        Some(total_cells - 1)
    }
}

// ---------------------------------------------------------------------------
// 2e. Shared Sprint 30 Official Sub-Variant Config Enums
// ---------------------------------------------------------------------------

/// Cell glyph shape rendered by matrix `Heatmap` variants.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum HeatmapShape {
    #[default]
    Square,
    Circle,
    SizeScaledRect,
    Diamond,
}

/// Extended color ramp presets shared by Matrix, Calendar, and Continuous Density heatmaps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum HeatmapColorScale {
    #[default]
    SequentialBlue,
    SequentialGreen,
    SequentialHeat,
    DivergingBlueRed,
    /// Smooth 6-stop spectral ramp (`blue → cyan → green → yellow → orange → red`).
    Spectral,
}

impl HeatmapColorScale {
    /// Maps normalized value `t_raw` in `0.0..=1.0` to a calibrated Light/Dark sRGB color.
    pub fn sample(self, t_raw: f32, dark: bool) -> Color {
        let t = if t_raw.is_finite() {
            t_raw.clamp(0.0, 1.0)
        } else {
            0.0
        };
        match self {
            Self::SequentialBlue => {
                super::theme::ChartColorScale::SequentialBlue.sample(t, dark)
            }
            Self::SequentialGreen => {
                super::theme::ChartColorScale::SequentialGreen.sample(t, dark)
            }
            Self::SequentialHeat => {
                super::theme::ChartColorScale::SequentialHeat.sample(t, dark)
            }
            Self::DivergingBlueRed => {
                super::theme::ChartColorScale::DivergingBlueRed.sample(t, dark)
            }
            Self::Spectral => {
                let stops = [
                    hex(0x1D4ED8), // blue
                    hex(0x06B6D4), // cyan
                    hex(0x22C55E), // green
                    hex(0xFACC15), // yellow
                    hex(0xF97316), // orange
                    hex(0xDC2626), // red
                ];
                let seg = (t * 5.0).min(4.9999);
                let idx = seg.floor() as usize;
                let local_t = seg - idx as f32;
                mix(stops[idx + 1], stops[idx], local_t)
            }
        }
    }
}

/// Configuration for continuous 2D Gaussian KDE `DensityHeatmapChart`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DensityHeatmapConfig {
    pub grid_cols: usize,
    pub grid_rows: usize,
    pub bandwidth: Option<f64>,
    pub color_scale: HeatmapColorScale,
    pub show_contours: bool,
    pub show_axes: bool,
}

impl Default for DensityHeatmapConfig {
    fn default() -> Self {
        Self {
            grid_cols: 64,
            grid_rows: 44,
            bandwidth: None,
            color_scale: HeatmapColorScale::Spectral,
            show_contours: false,
            show_axes: true,
        }
    }
}

impl DensityHeatmapConfig {
    pub fn grid_size(mut self, cols: usize, rows: usize) -> Self {
        self.grid_cols = cols.clamp(8, 128);
        self.grid_rows = rows.clamp(8, 96);
        self
    }

    pub fn bandwidth(mut self, bandwidth: f64) -> Self {
        self.bandwidth = (bandwidth.is_finite() && bandwidth > 0.0).then_some(bandwidth);
        self
    }

    pub fn color_scale(mut self, scale: HeatmapColorScale) -> Self {
        self.color_scale = scale;
        self
    }

    pub fn show_contours(mut self, show: bool) -> Self {
        self.show_contours = show;
        self
    }

    pub fn show_axes(mut self, show: bool) -> Self {
        self.show_axes = show;
        self
    }
}

/// Official `Funnel` layout variant shared across funnel builders.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FunnelVariant {
    #[default]
    Standard,
    Pyramid,
    DynamicHeight,
    Mirror,
}

/// Point marker silhouette for `ScatterChart` / `BubbleChart`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ScatterShape {
    #[default]
    Circle,
    Square,
    Triangle,
    Diamond,
    Plus,
    Cross,
}

/// Shared focus datum broadcast through a [`ChartLinkGroup`].
#[derive(Clone, Debug, PartialEq)]
pub struct ChartLinkFocus {
    pub source_chart: String,
    pub index: usize,
    pub category: String,
    pub series_id: Option<String>,
    pub value: Option<f64>,
}

/// Lightweight handle enabling bidirectional cross-chart hover, crosshair, and tooltip sync
/// (`Line <-> Column`). Backed by `Rc<RefCell<Option<ChartLinkFocus>>>` + `rune::LiveRev` (zero
/// `thread_local!`).
#[derive(Clone, Debug)]
pub struct ChartLinkGroup {
    id: String,
    focus: Rc<RefCell<Option<ChartLinkFocus>>>,
    rev: LiveRev,
}

impl Default for ChartLinkGroup {
    fn default() -> Self {
        Self::new("default")
    }
}

impl ChartLinkGroup {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            focus: Rc::new(RefCell::new(None)),
            rev: LiveRev::new(),
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn get(&self) -> Option<ChartLinkFocus> {
        self.focus.borrow().clone()
    }

    pub fn set(&self, focus: Option<ChartLinkFocus>) -> bool {
        let mut slot = self.focus.borrow_mut();
        if *slot == focus {
            return false;
        }
        *slot = focus;
        drop(slot);
        self.rev.bump();
        true
    }

    /// Clears focus only when it originated from `source_chart`, preventing sibling hover-leave
    /// events from clobbering another active chart's focus.
    pub fn clear_from(&self, source_chart: &str) -> bool {
        let mut slot = self.focus.borrow_mut();
        if slot
            .as_ref()
            .is_some_and(|f| f.source_chart == source_chart)
        {
            *slot = None;
            drop(slot);
            self.rev.bump();
            true
        } else {
            false
        }
    }

    /// Resolves the matching index inside `categories` (matching category label first, then
    /// falling back to `index < categories.len()`).
    pub fn resolve_index(&self, categories: &[String]) -> Option<usize> {
        let slot = self.focus.borrow();
        let f = slot.as_ref()?;
        if !f.category.is_empty()
            && let Some(pos) = categories.iter().position(|c| c == &f.category)
        {
            return Some(pos);
        }
        (f.index < categories.len()).then_some(f.index)
    }

    pub fn rev(&self) -> &LiveRev {
        &self.rev
    }
}

/// Visual interaction state resolved for one datum or series element.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ChartElementVisualState {
    #[default]
    Normal,
    Highlighted,
    Selected,
    Dimmed,
}

impl ChartElementVisualState {
    pub fn opacity_multiplier(self) -> f32 {
        match self {
            Self::Normal => 1.0,
            Self::Highlighted | Self::Selected => 1.0,
            Self::Dimmed => 0.28,
        }
    }

    pub fn stroke_boost(self) -> f32 {
        match self {
            Self::Selected => 1.6,
            Self::Highlighted => 0.9,
            Self::Normal | Self::Dimmed => 0.0,
        }
    }
}

/// Resolves the visual state of an element given selection and hover flags.
pub fn resolve_element_state(
    is_selected: bool,
    has_selection: bool,
    is_hovered: bool,
    has_hover: bool,
    highlight_enabled: bool,
) -> ChartElementVisualState {
    if is_selected {
        ChartElementVisualState::Selected
    } else if has_selection {
        if highlight_enabled && is_hovered {
            ChartElementVisualState::Highlighted
        } else {
            ChartElementVisualState::Dimmed
        }
    } else if highlight_enabled && is_hovered {
        ChartElementVisualState::Highlighted
    } else if highlight_enabled && has_hover {
        ChartElementVisualState::Dimmed
    } else {
        ChartElementVisualState::Normal
    }
}

/// Toggles `key` inside `selected`, respecting single vs multi/additive selection semantics.
/// Returns `true` if `key` is selected after the update.
pub fn toggle_selection_key(
    selected: &mut HashSet<String>,
    key: String,
    multi: bool,
    additive: bool,
) -> bool {
    if multi && additive {
        if selected.contains(&key) {
            selected.remove(&key);
            false
        } else {
            selected.insert(key);
            true
        }
    } else if selected.len() == 1 && selected.contains(&key) {
        selected.clear();
        false
    } else {
        selected.clear();
        selected.insert(key);
        true
    }
}

// ---------------------------------------------------------------------------
// 3. Crosshair with Axis Value Capsule Badges
// ---------------------------------------------------------------------------

/// Axis crosshair guide mode for hovered cartesian plots.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CrosshairMode {
    None,
    #[default]
    X,
    Y,
    XY,
}

/// Geometry and label descriptor passed to [`paint_axis_crosshair`].
#[derive(Clone, Copy, Debug)]
pub struct CrosshairSpec<'a> {
    pub mode: CrosshairMode,
    pub x_px: Option<f32>,
    pub y_px: Option<f32>,
    /// Plot inner bounds `[x, y, w, h]`.
    pub bounds: [f32; 4],
    pub x_label: Option<&'a str>,
    pub y_left_label: Option<&'a str>,
    pub y_right_label: Option<&'a str>,
}

/// Draws dashed crosshair guide lines for `spec.mode` and returns opaque high-contrast axis value
/// capsule badges anchored on X, left Y, and optional right Y edges.
pub fn paint_axis_crosshair(
    mut shape: Shape,
    spec: &CrosshairSpec<'_>,
    theme: &AntTheme,
) -> (Shape, Vec<El>) {
    if spec.mode == CrosshairMode::None {
        return (shape, Vec::new());
    }
    let [bx, by, bw, bh] = spec.bounds;
    let draw_x = matches!(spec.mode, CrosshairMode::X | CrosshairMode::XY);
    let draw_y = matches!(spec.mode, CrosshairMode::Y | CrosshairMode::XY);
    let line_c = if theme.dark {
        Color::WHITE.alpha(0.32)
    } else {
        Color::BLACK.alpha(0.28)
    };
    let cap_bg = chart_tooltip_surface(theme);
    let cap_border = if theme.dark {
        hex(0x303030)
    } else {
        hex(0xF0F0F0)
    };
    let cap_shadow = Shadow {
        x: 0.0,
        y: 1.0,
        blur: 4.0,
        spread: 0.0,
        color: Color::BLACK.alpha(if theme.dark { 0.34 } else { 0.08 }),
        ..Shadow::default()
    };
    let cap_fg = ensure_chart_aa_contrast(theme.color_text, cap_bg, theme.dark);
    let mut badges = Vec::new();
    let mut x_cap_rect: Option<[f32; 4]> = None;

    if draw_x
        && let Some(cx) = spec.x_px
        && cx.is_finite()
    {
        let clamped_x = cx.clamp(bx, bx + bw);
        shape = paint_dashed_segment(
            shape,
            [clamped_x, by],
            [clamped_x, by + bh],
            1.0,
            [4.0, 3.0],
            line_c,
        );
        if let Some(lbl) = spec.x_label
            && !lbl.is_empty()
        {
            let (lw, _) = estimate_label_size(lbl, 9.5);
            let pill_w = lw + 10.0;
            let px = (clamped_x - pill_w * 0.5).clamp(bx + 2.0, (bx + bw - pill_w - 2.0).max(bx + 2.0));
            let py = (by + bh - 18.0).max(by + 2.0);
            x_cap_rect = Some([px, py, pill_w, 16.0]);
            badges.push(
                el().key("crosshair-x")
                    .pin(Some(px), Some(py), None, None)
                    .px(5.0)
                    .h(16.0)
                    .radius(4.0)
                    .fill(cap_bg)
                    .border(1.0, cap_border)
                    .box_shadow(cap_shadow)
                    .inert()
                    .center()
                    .child(
                        text(lbl.to_owned())
                            .font(theme.font_tabular(9.5).lh(12.0))
                            .color(cap_fg)
                            .truncate(),
                    ),
            );
        }
    }

    if draw_y
        && let Some(cy) = spec.y_px
        && cy.is_finite()
    {
        let clamped_y = cy.clamp(by, by + bh);
        shape = paint_dashed_segment(
            shape,
            [bx, clamped_y],
            [bx + bw, clamped_y],
            1.0,
            [4.0, 3.0],
            line_c,
        );
        let mut badge_y = (clamped_y - 8.0).clamp(by + 2.0, (by + bh - 18.0).max(by + 2.0));
        if let Some(lbl) = spec.y_left_label
            && !lbl.is_empty()
        {
            let (lw, _) = estimate_label_size(lbl, 9.5);
            let pill_w = lw + 10.0;
            let px = bx + 2.0;
            if let Some(xr) = x_cap_rect
                && rects_overlap([px, badge_y, pill_w, 16.0], xr, 3.0)
            {
                badge_y = (xr[1] - 19.0).max(by + 2.0);
            }
            badges.push(
                el().key("crosshair-y-left")
                    .pin(Some(px), Some(badge_y), None, None)
                    .px(5.0)
                    .h(16.0)
                    .radius(4.0)
                    .fill(cap_bg)
                    .border(1.0, cap_border)
                    .box_shadow(cap_shadow)
                    .inert()
                    .center()
                    .child(
                        text(lbl.to_owned())
                            .font(theme.font_tabular(9.5).lh(12.0))
                            .color(cap_fg)
                            .truncate(),
                    ),
            );
        }
        if let Some(lbl) = spec.y_right_label
            && !lbl.is_empty()
        {
            let (lw, _) = estimate_label_size(lbl, 9.5);
            let pill_w = lw + 10.0;
            let px = (bx + bw - pill_w - 2.0).max(bx + 2.0);
            let mut ry = (clamped_y - 8.0).clamp(by + 2.0, (by + bh - 18.0).max(by + 2.0));
            if let Some(xr) = x_cap_rect
                && rects_overlap([px, ry, pill_w, 16.0], xr, 3.0)
            {
                ry = (xr[1] - 19.0).max(by + 2.0);
            }
            badges.push(
                el().key("crosshair-y-right")
                    .pin(Some(px), Some(ry), None, None)
                    .px(5.0)
                    .h(16.0)
                    .radius(4.0)
                    .fill(cap_bg)
                    .border(1.0, cap_border)
                    .box_shadow(cap_shadow)
                    .inert()
                    .center()
                    .child(
                        text(lbl.to_owned())
                            .font(theme.font_tabular(9.5).lh(12.0))
                            .color(cap_fg)
                            .truncate(),
                    ),
            );
        }
    }

    (shape, badges)
}

// ---------------------------------------------------------------------------
// 4. Data Label Placement & Greedy Anti-Collision Rejection
// ---------------------------------------------------------------------------

/// Placement strategy for chart value labels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DataLabelPlacement {
    #[default]
    None,
    Top,
    Inside,
    Auto,
}

/// Candidate label bounding box submitted to [`place_non_overlapping_labels`].
#[derive(Clone, Debug, PartialEq)]
pub struct LabelCandidate {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub text: String,
    pub color: Color,
    pub priority: i32,
    pub filled: bool,
}

/// Accepted non-overlapping label returned by [`place_non_overlapping_labels`].
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedLabel {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub text: String,
    pub color: Color,
    pub filled: bool,
}

/// Estimates pixel `(width, height)` for an ASCII/CJK label at `font_size`.
pub fn estimate_label_size(text: &str, font_size: f32) -> (f32, f32) {
    let fs = font_size.max(6.0);
    let mut w = 0.0_f32;
    for ch in text.chars() {
        if ch.is_ascii() {
            w += fs * 0.60;
        } else {
            w += fs * 1.05;
        }
    }
    (w.max(fs * 0.8), (fs * 1.45).max(13.0))
}

#[inline]
fn rects_overlap(a: [f32; 4], b: [f32; 4], pad: f32) -> bool {
    !(a[0] + a[2] + pad <= b[0]
        || b[0] + b[2] + pad <= a[0]
        || a[1] + a[3] + pad <= b[1]
        || b[1] + b[3] + pad <= a[1])
}

/// Greedily places high-priority labels while rejecting overlapping boxes inside `bounds`
/// (`[bx, by, bw, bh]`). Attempts small vertical offsets before dropping a colliding label.
pub fn place_non_overlapping_labels(
    mut candidates: Vec<LabelCandidate>,
    bounds: [f32; 4],
    padding: f32,
) -> Vec<PlacedLabel> {
    let [bx, by, bw, bh] = bounds;
    let pad = padding.max(0.0);
    candidates.sort_by_key(|a| std::cmp::Reverse(a.priority));
    let mut placed_rects: Vec<[f32; 4]> = Vec::with_capacity(candidates.len());
    let mut out = Vec::with_capacity(candidates.len());

    for cand in candidates {
        if cand.text.is_empty() || !cand.x.is_finite() || !cand.y.is_finite() {
            continue;
        }
        let w = cand.w.max(1.0);
        let h = cand.h.max(1.0);
        let max_x = (bx + bw - w).max(bx);
        let max_y = (by + bh - h).max(by);
        let cx = cand.x.clamp(bx, max_x);
        let offsets = [0.0_f32, -(h + pad + 1.0), h + pad + 1.0];
        for dy in offsets {
            let cy = (cand.y + dy).clamp(by, max_y);
            let rect = [cx, cy, w, h];
            if placed_rects.iter().all(|&r| !rects_overlap(rect, r, pad)) {
                placed_rects.push(rect);
                out.push(PlacedLabel {
                    x: cx,
                    y: cy,
                    w,
                    h,
                    text: cand.text,
                    color: cand.color,
                    filled: cand.filled,
                });
                break;
            }
        }
    }
    out
}

/// Renders accepted [`PlacedLabel`] entries as inert Rune elements with WCAG AA contrast.
pub fn render_placed_labels(
    chart_key: &str,
    labels: Vec<PlacedLabel>,
    bg: Color,
    theme: &AntTheme,
) -> Vec<El> {
    labels
        .into_iter()
        .enumerate()
        .map(|(i, lbl)| {
            let fg = if lbl.filled {
                best_contrast_ink(lbl.color)
            } else {
                ensure_chart_aa_contrast(lbl.color, bg, theme.dark)
            };
            let mut node = el()
                .key(format!("{chart_key}/dl-{i}"))
                .pin(Some(lbl.x), Some(lbl.y), None, None)
                .w(lbl.w)
                .h(lbl.h)
                .inert()
                .center();
            if lbl.filled {
                node = node.radius(3.0).fill(lbl.color);
            }
            node.child(
                text(lbl.text)
                    .font(theme.font_tabular(9.5).lh(12.0))
                    .color(fg)
                    .truncate(),
            )
        })
        .collect()
}

// ---------------------------------------------------------------------------
// 5. Positioned Legend with Click-Toggle + Shift/Double-Click Solo Isolation
// ---------------------------------------------------------------------------

/// Side where a chart's legend is docked relative to the plot body.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ChartLegendPosition {
    Top,
    #[default]
    Bottom,
    Left,
    Right,
}

/// Reusable interactive legend filter state supporting hide/show toggling AND solo isolation
/// via Shift-click or double-click.
#[derive(Clone, Debug, Default)]
pub struct LegendFilterState {
    pub hidden_ids: HashSet<String>,
    pub solo_id: Option<String>,
    pub hovered_id: Option<String>,
    last_solo_released: Option<(String, f64)>,
}

impl LegendFilterState {
    /// Returns `true` if series `id` should currently be rendered.
    pub fn is_visible(&self, id: &str, series_visible: bool) -> bool {
        if !series_visible {
            return false;
        }
        if let Some(ref solo) = self.solo_id {
            solo == id
        } else {
            !self.hidden_ids.contains(id)
        }
    }

    /// Handles a single click on legend item `id`. Returns `true` if `id` is visible afterward.
    /// Holding `Shift` toggles solo isolation on `id`.
    pub fn toggle_click(&mut self, id: &str, shift: bool, now_t: f64) -> bool {
        if shift {
            if self.solo_id.as_deref() == Some(id) {
                self.solo_id = None;
                self.last_solo_released = Some((id.to_owned(), now_t));
                !self.hidden_ids.contains(id)
            } else {
                self.solo_id = Some(id.to_owned());
                self.hidden_ids.remove(id);
                self.last_solo_released = None;
                true
            }
        } else if self.solo_id.as_deref() == Some(id) {
            self.solo_id = None;
            self.last_solo_released = Some((id.to_owned(), now_t));
            true
        } else if self.solo_id.is_some() {
            self.solo_id = Some(id.to_owned());
            self.hidden_ids.remove(id);
            self.last_solo_released = None;
            true
        } else if self.hidden_ids.contains(id) {
            self.hidden_ids.remove(id);
            true
        } else {
            self.hidden_ids.insert(id.to_owned());
            false
        }
    }

    /// Handles double-click solo isolation on legend item `id`.
    pub fn toggle_double_click(&mut self, id: &str, now_t: f64) {
        let recently_released = self
            .last_solo_released
            .as_ref()
            .is_some_and(|(lid, t)| lid == id && (now_t - t).abs() <= 0.65);
        if recently_released {
            self.last_solo_released = None;
            self.solo_id = None;
            return;
        }
        if self.solo_id.as_deref() == Some(id) {
            self.solo_id = None;
        } else {
            self.solo_id = Some(id.to_owned());
            self.hidden_ids.remove(id);
        }
    }

    /// Updates hovered legend item; returns `true` when changed.
    pub fn set_hover(&mut self, next: Option<String>) -> bool {
        if self.hovered_id != next {
            self.hovered_id = next;
            true
        } else {
            false
        }
    }
}

pub(crate) type LegendClickFn = Rc<dyn Fn(StateAccess<'_>, String, bool, &mut Tx)>;
pub(crate) type LegendSoloFn = Rc<dyn Fn(StateAccess<'_>, String, &mut Tx)>;

/// Builds an interactive legend docked for `position` (`Top`/`Bottom` wrapping row, `Left`/`Right`
/// vertical stack) with click-to-toggle, Shift/double-click solo isolation, and hover focus.
/// Preserves exact element keys `{chart_key}/legend-{id}`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_positioned_legend(
    chart_key: &str,
    entries: Vec<ChartLegendEntry>,
    position: ChartLegendPosition,
    solo_id: Option<&str>,
    theme: &AntTheme,
    on_click: LegendClickFn,
    on_double_click: LegendSoloFn,
    on_hover: Rc<dyn Fn(Option<String>)>,
) -> El {
    let rec = chart_recessed(theme);
    let is_vertical = matches!(position, ChartLegendPosition::Left | ChartLegendPosition::Right);
    let mut container = if is_vertical {
        col().w(148.0).shrink_by(0.0).gap(6.0).items_stretch()
    } else {
        row().w_full().flex_wrap().gap(6.0).center_y()
    };

    for entry in entries {
        let id_c = entry.id.clone();
        let id_d = entry.id.clone();
        let id_h = entry.id.clone();
        let on_c = on_click.clone();
        let on_d = on_double_click.clone();
        let on_h = on_hover.clone();
        let is_solo = solo_id == Some(entry.id.as_str());
        let fg = ensure_chart_aa_contrast(theme.color_text, rec, theme.dark);
        let swatch_c = if entry.visible {
            entry.color
        } else {
            theme.color_text_quaternary
        };
        let swatch = match entry.marker {
            LegendMarkerKind::Square => el().size(9.0, 9.0).radius(2.0).shrink_by(0.0).fill(swatch_c),
            LegendMarkerKind::Circle => el().size(8.0, 8.0).radius(4.0).shrink_by(0.0).fill(swatch_c),
            LegendMarkerKind::Line => el().w(12.0).h(3.0).radius(1.5).shrink_by(0.0).fill(swatch_c),
            LegendMarkerKind::Dash => row()
                .gap(2.0)
                .center_y()
                .shrink_by(0.0)
                .child(el().w(5.0).h(2.5).radius(1.0).fill(swatch_c))
                .child(el().w(5.0).h(2.5).radius(1.0).fill(swatch_c)),
        };
        let pill_op = if !entry.visible {
            0.46
        } else if entry.dimmed {
            0.56
        } else {
            1.0
        };
        let border_c = if is_solo || entry.focused {
            entry.color
        } else if entry.visible {
            entry.color.alpha(0.55)
        } else {
            theme.color_border_secondary
        };
        let a11y = match &entry.suffix {
            Some(suf) => format!("{} {suf}", entry.label),
            None => entry.label.clone(),
        };
        let mut pill = row()
            .key(format!("{chart_key}/legend-{}", entry.id))
            .role("button")
            .label(a11y)
            .checked(entry.visible)
            .px(8.0)
            .h(24.0)
            .gap(6.0)
            .radius(theme.border_radius_sm)
            .fill(rec)
            .border(if is_solo { 1.5 } else { 1.0 }, border_c)
            .opacity(pill_op)
            .cursor(Cursor::Pointer)
            .focusable(true)
            .keyboard_focus_only()
            .press_on_return()
            .center_y()
            .on_hover_change_any(move |inside, _tx| {
                if inside {
                    on_h(Some(id_h.clone()));
                } else {
                    on_h(None);
                }
            })
            .on_press(TxHandler::from_erased(move |sa, tx| {
                let shift = tx.mods.shift;
                on_c(sa, id_c.clone(), shift, tx);
            }))
            .on_double_press(TxHandler::from_erased(move |sa, tx| {
                on_d(sa, id_d.clone(), tx);
            }))
            .child(swatch)
            .child(
                text(entry.label)
                    .font(TextStyle::new(11.5, if is_solo { 600.0 } else { 500.0 }).lh(15.0))
                    .color(fg)
                    .truncate(),
            );
        if let Some(suf) = entry.suffix {
            let suf_fg = ensure_chart_aa_contrast(theme.color_text_secondary, rec, theme.dark);
            pill = pill.child(
                text(suf)
                    .font(theme.font_tabular(10.5).lh(14.0))
                    .color(suf_fg),
            );
        }
        if is_solo {
            pill = pill.child(
                el().px(4.0)
                    .h(14.0)
                    .radius(2.0)
                    .fill(entry.color)
                    .center()
                    .child(
                        text("S")
                            .font(TextStyle::new(9.0, 700.0).lh(11.0))
                            .color(best_contrast_ink(entry.color)),
                    ),
            );
        }
        container = container.child(pill);
    }

    container
}

/// Composes optional header, plot body, and optional legend according to [`ChartLegendPosition`].
pub fn wrap_chart_with_legend(
    header: Option<El>,
    plot: El,
    legend: Option<El>,
    pos: ChartLegendPosition,
) -> El {
    let mut outer = col().w_full().min_w(0.0).gap(10.0);
    if let Some(h) = header {
        outer = outer.child(h);
    }
    match (legend, pos) {
        (None, _) => outer.child(plot),
        (Some(leg), ChartLegendPosition::Top) => outer.child(leg).child(plot),
        (Some(leg), ChartLegendPosition::Bottom) => outer.child(plot).child(leg),
        (Some(leg), ChartLegendPosition::Left) => outer.child(
            row()
                .w_full()
                .min_w(0.0)
                .flex_wrap()
                .gap(12.0)
                .items_start()
                .child(leg)
                .child(col().grow(1.0).min_w(0.0).child(plot)),
        ),
        (Some(leg), ChartLegendPosition::Right) => outer.child(
            row()
                .w_full()
                .min_w(0.0)
                .flex_wrap()
                .gap(12.0)
                .items_start()
                .child(col().grow(1.0).min_w(0.0).child(plot))
                .child(leg),
        ),
    }
}

// ---------------------------------------------------------------------------
// 6. Reusable BrushX Drag-to-Filter X-Range Selection
// ---------------------------------------------------------------------------

/// Persisted X-range brush zoom state stored inside `WidgetStore`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BrushXState {
    pub range: ChartSliderRange,
    pub drag_preview: Option<(f32, f32)>,
}

impl BrushXState {
    pub fn is_zoomed(&self) -> bool {
        self.range.start > 0.005 || self.range.end < 0.995
    }

    pub fn slice_indices(&self, total: usize) -> (usize, usize) {
        self.range.slice_indices(total)
    }

    pub fn reset(&mut self) {
        self.range = ChartSliderRange::default();
        self.drag_preview = None;
    }

    /// Maps a local drag span `[a, b]` inside the current zoomed range onto a new global range.
    pub fn zoom_subrange(&mut self, a: f32, b: f32, min_span: f32) {
        let lo = a.min(b).clamp(0.0, 1.0);
        let hi = a.max(b).clamp(0.0, 1.0);
        if hi - lo < 0.03 {
            self.drag_preview = None;
            return;
        }
        let span = (self.range.end - self.range.start).max(0.01);
        let ns = self.range.start + lo * span;
        let ne = self.range.start + hi * span;
        self.range = ChartSliderRange::clamped(ns, ne, min_span);
        self.drag_preview = None;
    }
}

/// Reads current [`BrushXState`] stored under `"{chart_key}/brush"`.
pub fn read_brush_x(store: &WidgetStore, scope: &str, chart_key: &str) -> BrushXState {
    store
        .get::<BrushXState>(scope, &format!("{chart_key}/brush"))
        .unwrap_or_default()
}

/// Writes an explicit range into `BrushXState` under `"{chart_key}/brush"`.
pub fn write_brush_x(
    store: &WidgetStore,
    scope: &str,
    chart_key: &str,
    range: ChartSliderRange,
) {
    let key = format!("{chart_key}/brush");
    store.update(scope, &key, BrushXState::default, |u| {
        u.range = range;
        u.drag_preview = None;
    });
}

/// Callback invoked when a pointer gesture inside a brushable plot resolves to a click rather
/// than a horizontal drag. Arguments: `(sa, x, y, w, h, additive, tx)`.
pub type PlotClickFn = Rc<dyn Fn(StateAccess<'_>, f32, f32, f32, f32, bool, &mut Tx)>;

/// Composes `BrushX` drag-to-zoom, Escape rollback/reset, double-click reset, AND optional
/// point click selection onto ONE `on_drag_handler` slot (never stacking duplicate handlers).
#[allow(clippy::too_many_arguments)]
pub fn attach_brush_x(
    mut target: El,
    store: WidgetStore,
    scope: String,
    chart_key: String,
    active_range: ChartSliderRange,
    min_span: f32,
    pad_x: f32,
    brush_enabled: bool,
    on_click_point: Option<PlotClickFn>,
) -> El {
    let b_key = format!("{chart_key}/brush");
    if brush_enabled {
        target = target.cursor(Cursor::Crosshair);
    }

    let (st_d, sc_d, bk_d) = (store.clone(), scope.clone(), b_key.clone());
    if brush_enabled || on_click_point.is_some() {
        target = target
            .label(format!("{chart_key} plot"))
            .on_drag_handler(DragHandler::from_erased(
            move |sa, d: &mut Drag, tx: &mut Tx| {
                let eff_w = (d.w - pad_x * 2.0).max(16.0);
                let local_frac = |x: f32| ((x - pad_x) / eff_w).clamp(0.0, 1.0);
                match d.phase {
                    Phase::Down => {
                        let f0 = local_frac(d.x);
                        d.set_data_rect([active_range.start, active_range.end, eff_w, f0]);
                        if brush_enabled {
                            st_d.update(&sc_d, &bk_d, BrushXState::default, |u| {
                                u.range = active_range;
                                u.drag_preview = None;
                            });
                        }
                    }
                    Phase::Move => {
                        if brush_enabled && d.dx.abs() >= 4.0 {
                            let [_, _, _, f0] = d.data_rect();
                            let f1 = local_frac(d.x);
                            st_d.update(&sc_d, &bk_d, BrushXState::default, |u| {
                                u.drag_preview = Some((f0.min(f1), f0.max(f1)));
                            });
                        }
                    }
                    Phase::Up => {
                        let [s0, e0, _, f0] = d.data_rect();
                        if d.cancelled() {
                            if brush_enabled {
                                st_d.update(&sc_d, &bk_d, BrushXState::default, |u| {
                                    u.range = ChartSliderRange { start: s0, end: e0 };
                                    u.drag_preview = None;
                                });
                            }
                        } else if brush_enabled && d.dx.abs() >= 6.0 {
                            let f1 = local_frac(d.x);
                            st_d.update(&sc_d, &bk_d, BrushXState::default, |u| {
                                u.range = ChartSliderRange { start: s0, end: e0 };
                                u.zoom_subrange(f0, f1, min_span);
                            });
                        } else {
                            if brush_enabled {
                                st_d.update(&sc_d, &bk_d, BrushXState::default, |u| {
                                    u.drag_preview = None;
                                });
                            }
                            if let Some(ref cb) = on_click_point {
                                let additive = d.press_mods.shift || d.press_mods.ctrl || d.press_mods.cmd;
                                cb(sa, d.x, d.y, d.w, d.h, additive, tx);
                            }
                        }
                    }
                }
            },
        ));
    }

    if brush_enabled {
        let (st_dbl, sc_dbl, bk_dbl) = (store.clone(), scope.clone(), b_key.clone());
        let (st_esc, sc_esc, bk_esc) = (store, scope, b_key);
        target = target
            .focusable(true)
            .keyboard_focus_only()
            .on_double_press(TxHandler::from_erased(move |_, _| {
                st_dbl.update(&sc_dbl, &bk_dbl, BrushXState::default, |u| {
                    u.reset();
                });
            }))
            .on_escape_handler(TxHandler::from_erased(move |_, _| {
                st_esc.update(&sc_esc, &bk_esc, BrushXState::default, |u| {
                    u.reset();
                });
            }));
    }

    target
}

/// Paints the live drag-selection brush band directly onto `shape`.
pub(crate) fn paint_brush_band(
    mut shape: Shape,
    state: BrushXState,
    plot_w: f32,
    plot_h: f32,
    pad_x: f32,
    theme: &AntTheme,
) -> Shape {
    if let Some((a, b)) = state.drag_preview {
        let eff_w = (plot_w - pad_x * 2.0).max(1.0);
        let x0 = pad_x + a.min(b).clamp(0.0, 1.0) * eff_w;
        let x1 = pad_x + a.max(b).clamp(0.0, 1.0) * eff_w;
        if x1 - x0 >= 1.5 {
            shape = shape
                .fill(
                    vec![[x0, 0.0], [x1, 0.0], [x1, plot_h], [x0, plot_h]],
                    theme.primary.base.alpha(if theme.dark { 0.22 } else { 0.14 }),
                )
                .segment([x0, 0.0], [x0, plot_h], 1.2, LineCap::Butt, theme.primary.base)
                .segment([x1, 0.0], [x1, plot_h], 1.2, LineCap::Butt, theme.primary.base);
        }
    }
    shape
}

/// Builds the reset-zoom chip overlay shown when a [`BrushXState`] is zoomed in.
pub fn build_brush_x_overlay(
    chart_key: &str,
    state: BrushXState,
    is_zh: bool,
    theme: &AntTheme,
    on_reset: TxHandler,
) -> Vec<El> {
    if !state.is_zoomed() {
        return Vec::new();
    }
    let bg = chart_tooltip_surface(theme);
    let fg = ensure_chart_aa_contrast(theme.primary.text, bg, theme.dark);
    let label = if is_zh { "重置缩放" } else { "Reset zoom" };
    vec![
        el().key(format!("{chart_key}/brush-reset"))
            .pin(None, Some(6.0), Some(6.0), None)
            .role("button")
            .label(label)
            .px(8.0)
            .h(20.0)
            .radius(theme.border_radius_sm)
            .fill(bg)
            .border(1.0, theme.primary.border)
            .cursor(Cursor::Pointer)
            .focusable(true)
            .keyboard_focus_only()
            .press_on_return()
            .center()
            .on_press(on_reset)
            .child(
                text(label)
                    .font(TextStyle::new(10.0, 500.0).lh(12.0))
                    .color(fg),
            ),
    ]
}

#[cfg(test)]
mod tests {
    use antd_primitives::context::UiCtx;

    use super::*;

    #[test]
    fn annotations_handle_all_variants_and_nan() {
        let theme = AntTheme::light();
        let layout = AnnotationLayout::categorical(10.0, 10.0, 400.0, 200.0, 5, 0.0, 100.0, false);
        let anns = vec![
            ChartAnnotation::line_x_labeled(2.0, "Pivot"),
            ChartAnnotation::line_y_labeled(75.0, "SLA").with_dashed(false),
            ChartAnnotation::region_labeled(20.0, 60.0, "Healthy"),
            ChartAnnotation::region_x_labeled(0.25, 0.5, "Promo"),
            ChartAnnotation::point(3, 92.0, "Peak"),
            ChartAnnotation::text(0.85, 0.12, "Note"),
            ChartAnnotation::line_y(f64::NAN),
            ChartAnnotation::line_x(f64::INFINITY),
        ];
        let (_, badges) = paint_annotations(Shape::new(), &anns, layout, &theme);
        assert_eq!(badges.len(), 6);
        assert!(badges.iter().any(|b| b.filled && b.text == "Peak"));
        let cx = UiCtx::standalone(&theme);
        let els = render_annotation_badges("t", badges, 420.0, 220.0, cx.theme());
        assert_eq!(els.len(), 6);
    }

    #[test]
    fn selection_and_visual_state_contracts() {
        let mut set = HashSet::new();
        assert!(toggle_selection_key(&mut set, "a".into(), false, false));
        assert_eq!(set.len(), 1);
        assert!(toggle_selection_key(&mut set, "b".into(), false, false));
        assert!(set.contains("b") && !set.contains("a"));
        assert!(!toggle_selection_key(&mut set, "b".into(), false, false));
        assert!(set.is_empty());

        assert!(toggle_selection_key(&mut set, "a".into(), true, true));
        assert!(toggle_selection_key(&mut set, "b".into(), true, true));
        assert_eq!(set.len(), 2);
        assert!(!toggle_selection_key(&mut set, "a".into(), true, true));
        assert_eq!(set.len(), 1);

        assert_eq!(
            resolve_element_state(true, true, false, false, true),
            ChartElementVisualState::Selected
        );
        assert_eq!(
            resolve_element_state(false, true, false, false, true),
            ChartElementVisualState::Dimmed
        );
        assert_eq!(
            resolve_element_state(false, false, true, true, true),
            ChartElementVisualState::Highlighted
        );
        assert_eq!(
            resolve_element_state(false, false, false, true, false),
            ChartElementVisualState::Normal
        );
    }

    #[test]
    fn crosshair_modes_emit_expected_badges() {
        let theme = AntTheme::dark();
        let (_, b_none) = paint_axis_crosshair(
            Shape::new(),
            &CrosshairSpec {
                mode: CrosshairMode::None,
                x_px: Some(100.0),
                y_px: Some(80.0),
                bounds: [0.0, 0.0, 300.0, 200.0],
                x_label: Some("Mar"),
                y_left_label: Some("50"),
                y_right_label: Some("20%"),
            },
            &theme,
        );
        assert!(b_none.is_empty());

        let (_, b_xy) = paint_axis_crosshair(
            Shape::new(),
            &CrosshairSpec {
                mode: CrosshairMode::XY,
                x_px: Some(120.0),
                y_px: Some(80.0),
                bounds: [0.0, 0.0, 300.0, 200.0],
                x_label: Some("Mar"),
                y_left_label: Some("50"),
                y_right_label: Some("20%"),
            },
            &theme,
        );
        assert_eq!(b_xy.len(), 3);
    }

    #[test]
    fn greedy_label_placement_drops_or_nudges_collisions() {
        let (w, h) = estimate_label_size("120ms", 9.5);
        assert!(w > 20.0 && h >= 13.0);
        let (cw, _) = estimate_label_size("峰值", 9.5);
        assert!(cw > 18.0);

        let cands = vec![
            LabelCandidate {
                x: 100.0,
                y: 50.0,
                w: 40.0,
                h: 14.0,
                text: "HI".into(),
                color: Color::WHITE,
                priority: 10,
                filled: false,
            },
            LabelCandidate {
                x: 100.0,
                y: 50.0,
                w: 40.0,
                h: 14.0,
                text: "NUDGE".into(),
                color: Color::WHITE,
                priority: 5,
                filled: false,
            },
            LabelCandidate {
                x: 100.0,
                y: 50.0,
                w: 40.0,
                h: 14.0,
                text: "DROP_OR_NUDGE".into(),
                color: Color::WHITE,
                priority: 1,
                filled: false,
            },
            LabelCandidate {
                x: f32::NAN,
                y: 10.0,
                w: 40.0,
                h: 14.0,
                text: "BAD".into(),
                color: Color::WHITE,
                priority: 100,
                filled: false,
            },
        ];
        let placed = place_non_overlapping_labels(cands, [0.0, 0.0, 200.0, 200.0], 2.0);
        assert_eq!(placed[0].text, "HI");
        for i in 0..placed.len() {
            for j in (i + 1)..placed.len() {
                let a = [placed[i].x, placed[i].y, placed[i].w, placed[i].h];
                let b = [placed[j].x, placed[j].y, placed[j].w, placed[j].h];
                assert!(!rects_overlap(a, b, 1.5), "labels overlapped: {a:?} vs {b:?}");
            }
        }
    }

    #[test]
    fn legend_filter_click_and_solo_isolation() {
        let mut st = LegendFilterState::default();
        assert!(st.is_visible("a", true));
        assert!(!st.toggle_click("a", false, 1.0));
        assert!(!st.is_visible("a", true));
        assert!(st.is_visible("b", true));

        // Shift-click isolates "a" even if previously hidden.
        assert!(st.toggle_click("a", true, 2.0));
        assert!(st.is_visible("a", true));
        assert!(!st.is_visible("b", true));

        // Shift-click again clears solo and restores all visible series.
        assert!(st.toggle_click("a", true, 3.0));
        assert!(st.is_visible("a", true) && st.is_visible("b", true));

        // Double-click isolates "b"; clicking "b" once exits solo cleanly; immediate double-click
        // second callback keeps solo cleared.
        st.toggle_double_click("b", 5.0);
        assert!(st.is_visible("b", true) && !st.is_visible("a", true));
        st.toggle_click("b", false, 6.0);
        st.toggle_double_click("b", 6.1);
        assert!(st.is_visible("a", true) && st.is_visible("b", true));
    }

    #[test]
    fn brush_x_subrange_zoom_and_reset() {
        let mut br = BrushXState::default();
        assert!(!br.is_zoomed());
        br.zoom_subrange(0.2, 0.7, 0.1);
        assert!(br.is_zoomed());
        assert!((br.range.start - 0.2).abs() < 1e-4);
        assert!((br.range.end - 0.7).abs() < 1e-4);

        // Nested zoom compounds inside the current range.
        br.zoom_subrange(0.0, 0.5, 0.1);
        assert!((br.range.start - 0.2).abs() < 1e-4);
        assert!((br.range.end - 0.45).abs() < 1e-4);

        // Tiny drag does not zoom.
        br.zoom_subrange(0.4, 0.41, 0.1);
        assert!((br.range.end - 0.45).abs() < 1e-4);

        br.reset();
        assert!(!br.is_zoomed());
    }

    #[test]
    fn wrap_chart_with_legend_all_positions_light_dark() {
        for theme in [AntTheme::light(), AntTheme::dark()] {
            let cx = UiCtx::standalone(&theme);
            for pos in [
                ChartLegendPosition::Top,
                ChartLegendPosition::Bottom,
                ChartLegendPosition::Left,
                ChartLegendPosition::Right,
            ] {
                let leg = build_positioned_legend(
                    "wk",
                    vec![ChartLegendEntry {
                        id: "s1".into(),
                        label: "Series".into(),
                        color: theme.primary.base,
                        visible: true,
                        focused: false,
                        dimmed: false,
                        suffix: None,
                        marker: LegendMarkerKind::Line,
                    }],
                    pos,
                    Some("s1"),
                    cx.theme(),
                    Rc::new(|_, _, _, _| {}),
                    Rc::new(|_, _, _| {}),
                    Rc::new(|_| {}),
                );
                let _ = wrap_chart_with_legend(
                    Some(text("Header").font(theme.font_strong())),
                    el().size(300.0, 180.0),
                    Some(leg),
                    pos,
                );
            }
        }
    }

    #[test]
    fn annotation_badges_avoid_vertical_collisions() {
        let badges = vec![
            AnnotationBadge {
                x: 400.0,
                y: 40.0,
                text: "SLO 35ms".into(),
                color: hex(0xFAAD14),
                filled: false,
                align_right: true,
            },
            AnnotationBadge {
                x: 400.0,
                y: 42.0,
                text: "P95 Target".into(),
                color: hex(0x5B8FF9),
                filled: false,
                align_right: true,
            },
        ];
        let boxes = layout_annotation_badges(&badges, 420.0, 220.0);
        assert_eq!(boxes.len(), 2);
        assert!(
            !rects_overlap(boxes[0], boxes[1], 1.5),
            "annotation badges collided: {:?} vs {:?}",
            boxes[0],
            boxes[1]
        );
    }

    #[test]
    fn chart_animate_and_state_token_contracts() {
        let light = AntTheme::light();
        let no_motion = antd_tokens::theme::ConfigProvider::new().motion(false).resolve();
        let anim = ChartAnimate::grow_in_x();
        assert!(anim.is_active(&light));
        assert!(!anim.is_active(&no_motion));
        assert_ne!(anim.enter_anim(&light), Anim::INSTANT);
        assert_eq!(anim.enter_anim(&no_motion), Anim::INSTANT);
        assert!(!ChartAnimate::disabled().is_active(&light));
        assert!((ChartEasing::EaseOutQuint.eval(0.0) - 0.0).abs() < 1e-4);
        assert!((ChartEasing::EaseOutQuint.eval(1.0) - 1.0).abs() < 1e-4);
        assert!(ChartEasing::EaseOutQuint.eval(0.5) > 0.75);

        let st = ChartStateStyle::default();
        assert_eq!(st.unselected_opacity, 0.50);
        assert_eq!(
            resolve_state_token(true, true, false, false, HighlightMode::None),
            ElementStateToken::Selected
        );
        assert_eq!(
            resolve_state_token(false, true, false, false, HighlightMode::None),
            ElementStateToken::Unselected
        );
        assert_eq!(
            resolve_state_token(false, false, false, true, HighlightMode::None),
            ElementStateToken::Default
        );
        assert_eq!(
            resolve_state_token(false, false, false, true, HighlightMode::Single),
            ElementStateToken::Inactive
        );
        assert_eq!(ElementStateToken::Unselected.opacity(&st), 0.50);
    }

    #[test]
    fn enter_progress_gliding_tooltip_and_link_group_work() {
        let light = AntTheme::light();
        let cx = UiCtx::standalone(&light);

        let e0 = chart_enter_progress(&cx, "c1", ChartAnimate::grow_in_x(), 0);
        assert!(e0.is_active());
        assert_eq!(e0.initial_progress(), 0.0);
        assert!(e0.eval_at(0.0) < 0.01 && e0.eval_at(420.0) >= 0.999);
        assert!(e0.sync_rotation_tween(&cx, "c1/rot", 0.0, 2.0).is_some());

        let settled = chart_enter_progress(&cx, "c2", ChartAnimate::disabled(), 0);
        assert!(!settled.is_active());
        assert_eq!(settled.initial_progress(), 1.0);
        assert!(settled.sync_rotation_tween(&cx, "c2/rot", 0.0, 2.0).is_none());

        let no_motion_cx = UiCtx::standalone(
            &antd_tokens::theme::ConfigProvider::new().motion(false).resolve(),
        );
        let reduced = chart_enter_progress(&no_motion_cx, "c3", ChartAnimate::scale_in_y(), 0);
        assert!(!reduced.is_active());
        assert_eq!(reduced.initial_progress(), 1.0);

        // Gliding tooltip v2 stays persistently mounted even when hidden (0x0 placeholder before first show).
        let _ = render_gliding_tooltip(&cx, "gt", None);
        let _ = render_gliding_tooltip(
            &cx,
            "gt",
            Some((
                "Jan".into(),
                vec![ChartTooltipRow::new("Rev", "42", Some(hex(0x5B8FF9)))],
                [80.0, 40.0],
            )),
        );
        let _ = render_gliding_tooltip(&cx, "gt", None);
        let st = cx
            .store()
            .get::<GlidingTooltipState>(cx.scope(), "gt/glide-tip")
            .unwrap();
        assert!(!st.is_visible && st.has_shown && st.last_title == "Jan" && st.last_rows.len() == 1);
        assert_eq!(st.opacity.get(), 0.0);

        // ChartLinkGroup bidirectional sync & clear_from isolation.
        let link = ChartLinkGroup::new("sync");
        assert!(link.set(Some(ChartLinkFocus {
            source_chart: "line".into(),
            index: 1,
            category: "Tue".into(),
            series_id: None,
            value: Some(42.0),
        })));
        assert_eq!(link.rev().get(), 1);
        let cats = vec!["Mon".into(), "Tue".into(), "Wed".into()];
        assert_eq!(link.resolve_index(&cats), Some(1));
        assert_eq!(link.resolve_index(&["Wed".into(), "Tue".into()]), Some(1));
        assert!(!link.clear_from("bar"));
        assert!(link.get().is_some());
        assert!(link.clear_from("line"));
        assert!(link.get().is_none());
    }

    #[test]
    fn tooltip_bounds_cjk_flip_gap_bridging_and_spectral_scale() {
        let rows = vec![
            ChartTooltipRow::new("2025 基期", "28k", Some(hex(0x5B8FF9))),
            ChartTooltipRow::new("2026 本期", "34k", Some(hex(0x5AD8A6))),
            ChartTooltipRow::new("差值 (右-左)", "+6k", None),
            ChartTooltipRow::new("比值 (右/左)", "1.21×", None),
        ];
        let (ew, eh) = estimate_tooltip_size("65+", &rows);
        assert!((148.0..=320.0).contains(&ew));
        assert!((eh - (28.0 + 4.0 * 22.0 + 26.0)).abs() < 1e-3);

        // Bottom row `65+` flips upward cleanly and stays strictly inside bounds.
        let rect = compute_tooltip_rect(420.0, 245.0, 540.0, 264.0, "65+", &rows);
        assert!(rect.x >= 4.0 && rect.x + rect.w <= 540.0 - 4.0 + 1e-3);
        assert!(rect.y >= 4.0 && rect.y + rect.h <= 264.0 - 4.0 + 1e-3);
        assert!(rect.y < 245.0, "bottom row tooltip must flip upward above anchor");

        // Top-left anchor stays below-right with clearance.
        let tl = compute_tooltip_rect(20.0, 20.0, 540.0, 264.0, "18-24", &rows);
        assert!((tl.x - 34.0).abs() < 1e-3);
        assert!((tl.y - 30.0).abs() < 1e-3);

        // Non-finite inputs clamp cleanly.
        let bad = compute_tooltip_rect(f32::NAN, f32::INFINITY, 200.0, 120.0, "T", &[]);
        assert!(bad.x.is_finite() && bad.y.is_finite() && bad.x >= 4.0 && bad.y >= 4.0);

        // Container-level gap-bridging helpers never emit None inside bounds.
        assert_eq!(nearest_grid_cell(10.0, 10.0, 4, 3, 10.0, 10.0, 200.0, 120.0), Some((0, 0)));
        assert_eq!(nearest_grid_cell(59.9, 50.0, 4, 3, 10.0, 10.0, 200.0, 120.0), Some((0, 1)));
        assert_eq!(nearest_grid_cell(60.1, 50.0, 4, 3, 10.0, 10.0, 200.0, 120.0), Some((1, 1)));
        assert_eq!(nearest_grid_cell(9.9, 50.0, 4, 3, 10.0, 10.0, 200.0, 120.0), None);
        assert_eq!(nearest_grid_cell(210.1, 50.0, 4, 3, 10.0, 10.0, 200.0, 120.0), None);
        assert_eq!(nearest_grid_cell(50.0, 50.0, 0, 3, 0.0, 0.0, 100.0, 100.0), None);

        assert_eq!(nearest_band_index(0.0, 6, 0.0, 240.0), Some(0));
        assert_eq!(nearest_band_index(40.0, 6, 0.0, 240.0), Some(1));
        assert_eq!(nearest_band_index(240.0, 6, 0.0, 240.0), Some(5));
        assert_eq!(nearest_band_index(-1.0, 6, 0.0, 240.0), None);

        assert_eq!(nearest_calendar_cell(18.0, 18.0, 10, 7, 18.0, 0.0, 0.0, 68), Some(8));
        assert_eq!(nearest_calendar_cell(179.0, 125.0, 10, 7, 18.0, 0.0, 0.0, 68), Some(67));
        assert_eq!(nearest_calendar_cell(-0.5, 10.0, 10, 7, 18.0, 0.0, 0.0, 68), None);

        // Spectral ramp spans blue -> cyan -> green -> yellow -> orange -> red.
        let c0 = HeatmapColorScale::Spectral.sample(0.0, false);
        let c5 = HeatmapColorScale::Spectral.sample(0.5, false);
        let c1 = HeatmapColorScale::Spectral.sample(1.0, false);
        assert!(c0.b > c0.r, "t=0.0 should be bluish: {c0:?}");
        assert!(c5.g > 0.3, "t=0.5 should be greenish/yellowish: {c5:?}");
        assert!(c1.r > c1.b, "t=1.0 should be reddish: {c1:?}");

        let cfg = DensityHeatmapConfig::default()
            .grid_size(48, 32)
            .bandwidth(1.2)
            .color_scale(HeatmapColorScale::Spectral)
            .show_contours(true);
        assert_eq!((cfg.grid_cols, cfg.grid_rows), (48, 32));
        assert_eq!(cfg.bandwidth, Some(1.2));
        assert!(cfg.show_contours && cfg.show_axes);
    }
}
