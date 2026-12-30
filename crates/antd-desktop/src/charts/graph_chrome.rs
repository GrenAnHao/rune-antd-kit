//! Shared `@ant-design/graphs` viewport state, monochrome SVG vector toolbar, inline search
//! with match counter & prev/next jump, interactive real-time minimap, and detail-card chrome.
//!
//! Zero `thread_local!`, strict `0-FPS` idle, `#![forbid(unsafe_code)]`, 1:1 `canvas_with`
//! geometry, and 1:1 drag math with `Escape` rollback via `d.set_data_rect(...)`.

use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::core_icons::{
    APPSTORE, COMPRESS, DOWN, EXPAND, FULLSCREEN, RELOAD, SEARCH, UP, ZOOM_IN, ZOOM_OUT,
};
use antd_primitives::icons::AntIcon;
use antd_primitives::primitives::FieldClearButton;
use antd_tokens::alpha_over;
use antd_tokens::locale::is_zh_cn_tag;
use antd_tokens::theme::AntTheme;
use rune::{
    Align, Anim, Color, Cursor, Curve, Drag, DragHandler, El, Icon, InputPressHandler, Key,
    KeyHandler, LineCap, Live, Phase, Shape, TextEdit, TextStyle, Tx, TxHandler, canvas_with, col,
    el, row, text, text_input,
};

use super::plot_kit::ChartEasing;
use super::theme::{
    best_contrast_ink, chart_recessed, chart_tooltip_surface, ensure_chart_aa_contrast,
};

/// Minimum allowed user zoom factor shared across `@ant-design/graphs` widgets.
pub const GRAPH_MIN_ZOOM: f32 = 0.35;
/// Maximum allowed user zoom factor shared across `@ant-design/graphs` widgets.
pub const GRAPH_MAX_ZOOM: f32 = 2.6;
/// Maximum allowed absolute pan offset in logical pixels.
pub const GRAPH_MAX_PAN: f32 = 2400.0;
/// Minimum effective zoom threshold at which secondary subtitle / metric lines remain visible.
pub const GRAPH_SECONDARY_TEXT_ZOOM: f32 = 0.55;
/// Default minimap width in logical points.
pub const MINIMAP_DEFAULT_W: f32 = 152.0;
/// Default minimap height in logical points.
pub const MINIMAP_DEFAULT_H: f32 = 104.0;

/// Proportionally scaled typography, padding, corner radius, and handle dimensions derived
/// from an effective viewport zoom factor so graph cards behave as true vector geometry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScaledZoomMetrics {
    /// Sanitized positive effective zoom scale factor.
    pub scale: f32,
    /// Primary title font size in logical points.
    pub font_size: f32,
    /// Primary title line height in logical points.
    pub line_height: f32,
    /// Secondary subtitle / metric font size in logical points.
    pub secondary_font_size: f32,
    /// Secondary subtitle / metric line height in logical points.
    pub secondary_line_height: f32,
    /// Horizontal inner padding in logical points.
    pub pad_x: f32,
    /// Vertical inner padding in logical points.
    pub pad_y: f32,
    /// Node card corner radius in logical points.
    pub radius: f32,
    /// Circular expand/collapse junction handle radius in logical points.
    pub badge_r: f32,
    /// Card border width in logical points.
    pub border_w: f32,
    /// Connector stroke width scaled proportionally with zoom.
    pub stroke_w: f32,
    /// Whether secondary subtitle / metric lines remain visible (`eff_zoom >= 0.55`).
    pub show_secondary: bool,
}

/// Computes proportional vector-zoom metrics for a graph/tree node at `eff_zoom`.
///
/// Non-finite or non-positive zoom inputs fall back safely to `1.0`. Secondary labels hide
/// gracefully below [`GRAPH_SECONDARY_TEXT_ZOOM`] (`0.55`) to prevent clutter or overflow.
#[inline]
pub fn scaled_zoom_metrics(eff_zoom: f32) -> ScaledZoomMetrics {
    let raw = if eff_zoom.is_finite() && eff_zoom > 0.0 {
        eff_zoom
    } else {
        1.0
    };
    let s = raw.clamp(0.22, 3.0);
    ScaledZoomMetrics {
        scale: s,
        font_size: (11.0 * s).clamp(4.0, 28.0),
        line_height: (14.0 * s).clamp(5.0, 34.0),
        secondary_font_size: (9.5 * s).clamp(3.5, 24.0),
        secondary_line_height: (12.0 * s).clamp(4.5, 29.0),
        pad_x: (8.0 * s).clamp(1.5, 24.0),
        pad_y: (4.0 * s).clamp(1.0, 14.0),
        radius: (6.0 * s).clamp(1.5, 18.0),
        badge_r: (8.0 * s).clamp(3.0, 20.0),
        border_w: (1.0 * s).clamp(0.75, 2.5),
        stroke_w: (1.5 * s).clamp(0.85, 3.2),
        show_secondary: raw >= GRAPH_SECONDARY_TEXT_ZOOM,
    }
}

/// Estimates single-line rendered width in logical points for mixed CJK/Latin text.
/// Used to auto-size graph/tree node cards so common titles never truncate at `100%` zoom.
#[inline]
pub fn estimate_label_width(label: &str, font_size: f32) -> f32 {
    let fs = if font_size.is_finite() && font_size > 0.0 {
        font_size
    } else {
        11.0
    };
    let mut w = 0.0_f32;
    for ch in label.chars() {
        let adv = if ch.is_ascii() {
            if matches!(
                ch,
                'i' | 'l' | 'I' | '.' | ',' | ':' | ';' | '!' | '|' | ' ' | '-' | '\'' | '(' | ')'
            ) {
                0.38
            } else if ch.is_ascii_uppercase() || matches!(ch, 'm' | 'w' | 'M' | 'W' | '&' | '%' | '@')
            {
                0.72
            } else {
                0.56
            }
        } else if ('\u{1100}'..='\u{11FF}').contains(&ch)
            || ('\u{2E80}'..='\u{A4CF}').contains(&ch)
            || ('\u{AC00}'..='\u{D7A3}').contains(&ch)
            || ('\u{F900}'..='\u{FAFF}').contains(&ch)
            || ('\u{FE30}'..='\u{FE6F}').contains(&ch)
            || ('\u{FF00}'..='\u{FFEF}').contains(&ch)
            || ('\u{20000}'..='\u{2FFFF}').contains(&ch)
        {
            1.05
        } else {
            0.65
        };
        w += adv * fs;
    }
    w
}

/// Blends `fg` at effective opacity `opacity * fg.a` onto opaque `surface`, returning an
/// opaque (`a = 1.0`) color safe for Rune's fast segment/stroke paths and avoiding the
/// `Color::alpha` replacement trap on translucent tokens.
#[inline]
pub(crate) fn blend_opaque(fg: Color, opacity: f32, surface: Color) -> Color {
    let eff_a = (fg.a * opacity).clamp(0.0, 1.0);
    Color {
        a: 1.0,
        ..alpha_over(fg.alpha(eff_a), surface)
    }
}

/// Rounds sharp corners of an orthogonal polyline with quadratic arc bevels of radius `corner_r`.
pub(crate) fn sample_rounded_polyline(
    points: &[[f32; 2]],
    corner_r: f32,
    segs_per_corner: usize,
) -> Vec<[f32; 2]> {
    if points.len() < 3 || !corner_r.is_finite() || corner_r <= 0.25 {
        return points.to_vec();
    }
    let segs = segs_per_corner.max(2);
    let mut out = Vec::with_capacity(points.len() * (segs + 1));
    out.push(points[0]);
    for i in 1..(points.len() - 1) {
        let prev = points[i - 1];
        let curr = points[i];
        let next = points[i + 1];
        let v0 = [prev[0] - curr[0], prev[1] - curr[1]];
        let v1 = [next[0] - curr[0], next[1] - curr[1]];
        let l0 = v0[0].hypot(v0[1]);
        let l1 = v1[0].hypot(v1[1]);
        if !l0.is_finite() || !l1.is_finite() || l0 < 1.0 || l1 < 1.0 {
            out.push(curr);
            continue;
        }
        let r = corner_r.min(l0 * 0.45).min(l1 * 0.45);
        let p_in = [curr[0] + v0[0] / l0 * r, curr[1] + v0[1] / l0 * r];
        let p_out = [curr[0] + v1[0] / l1 * r, curr[1] + v1[1] / l1 * r];
        out.push(p_in);
        for s in 1..=segs {
            let t = s as f32 / segs as f32;
            let mt = 1.0 - t;
            out.push([
                mt * mt * p_in[0] + 2.0 * mt * t * curr[0] + t * t * p_out[0],
                mt * mt * p_in[1] + 2.0 * mt * t * curr[1] + t * t * p_out[1],
            ]);
        }
    }
    out.push(*points.last().unwrap());
    out
}

/// Returns the subtle connector line tone matching `@ant-design/graphs` (`#D9D9D9` light).
#[inline]
pub(crate) fn graph_connector_neutral(theme: &AntTheme) -> Color {
    if theme.dark {
        antd_tokens::types::hex(0x434343)
    } else {
        antd_tokens::types::hex(0xD9D9D9)
    }
}

/// Builds a crisp circular/pill expand-or-collapse junction button scaled proportionally by `eff_zoom`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_zoom_toggle_pill(
    key: String,
    a11y_label: String,
    is_collapsed: bool,
    hidden_count: usize,
    accent: Color,
    surface: Color,
    neutral_border: Color,
    eff_zoom: f32,
    theme: &AntTheme,
    on_press: TxHandler,
) -> El {
    let zm = scaled_zoom_metrics(eff_zoom);
    let btn_h = zm.badge_r * 2.0;
    let label_txt = if is_collapsed {
        format!("+{hidden_count}")
    } else {
        "−".to_owned()
    };
    let pill_fs = (9.5 * zm.scale).clamp(3.8, 22.0);
    let pill_lh = (11.0 * zm.scale).clamp(4.5, 24.0);
    let pill_w = if is_collapsed {
        (estimate_label_width(&label_txt, pill_fs) + zm.pad_x * 0.9).max(btn_h * 1.45)
    } else {
        btn_h
    };
    let (fill_c, border_c, ink_c) = if is_collapsed {
        (accent, accent, best_contrast_ink(accent))
    } else {
        (surface, neutral_border, ensure_chart_aa_contrast(accent, surface, theme.dark))
    };
    el().key(key)
        .role("button")
        .label(a11y_label)
        .size(pill_w, btn_h)
        .radius(btn_h * 0.5)
        .fill(fill_c)
        .border(zm.border_w, border_c)
        .clip_rounded(btn_h * 0.5)
        .cursor(Cursor::Pointer)
        .focusable(true)
        .keyboard_focus_only()
        .press_on_return()
        .center()
        .on_press(on_press)
        .child(
            text(label_txt)
                .font(theme.font_tabular(pill_fs).lh(pill_lh))
                .color(ink_c),
        )
}

/// Shared viewport, minimap, and search state stored inside `WidgetStore`.
#[derive(Clone, Debug)]
pub struct GraphViewportState {
    pub zoom: f32,
    pub pan: [f32; 2],
    pub measured_w: f32,
    pub minimap_open: bool,
    pub search_query: String,
    pub search_idx: usize,
}

impl Default for GraphViewportState {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            pan: [0.0, 0.0],
            measured_w: 680.0,
            minimap_open: false,
            search_query: String::new(),
            search_idx: 0,
        }
    }
}

impl GraphViewportState {
    /// Creates a new viewport state with an explicit initial width and minimap visibility.
    pub fn with_defaults(measured_w: f32, minimap_open: bool) -> Self {
        Self {
            measured_w: sanitize_extent(measured_w, 680.0, 180.0),
            minimap_open,
            ..Self::default()
        }
    }

    /// Sanitizes `zoom`, `pan`, and `measured_w` against `NaN`/`Infinity`.
    pub fn sanitize(&mut self) {
        self.zoom = sanitize_zoom(self.zoom);
        self.pan = clamp_pan(self.pan, GRAPH_MAX_PAN);
        self.measured_w = sanitize_extent(self.measured_w, 680.0, 180.0);
    }

    /// Resets zoom and pan back to the fitted resting view.
    pub fn reset_view(&mut self) {
        self.zoom = 1.0;
        self.pan = [0.0, 0.0];
    }

    /// Replaces `search_query`, resetting `search_idx` to `0` when the query text changes.
    pub fn sync_search_query(&mut self, query: String) {
        if self.search_query != query {
            self.search_query = query;
            self.search_idx = 0;
        }
    }

    /// Steps the active search match index with safe wrap-around.
    pub fn step_search(&mut self, delta: isize, total_matches: usize) {
        if total_matches == 0 {
            self.search_idx = 0;
            return;
        }
        let cur = (self.search_idx % total_matches) as isize;
        let next = (cur + delta).rem_euclid(total_matches as isize);
        self.search_idx = next as usize;
    }

    /// Returns the clamped active match index (`None` when `total_matches == 0`).
    pub fn clamped_search_idx(&self, total_matches: usize) -> Option<usize> {
        if total_matches == 0 {
            None
        } else {
            Some(self.search_idx % total_matches)
        }
    }
}

/// Clamps zoom safely into `[GRAPH_MIN_ZOOM, GRAPH_MAX_ZOOM]` (falling back to `1.0` on NaN).
#[inline]
pub fn sanitize_zoom(z: f32) -> f32 {
    if z.is_finite() {
        z.clamp(GRAPH_MIN_ZOOM, GRAPH_MAX_ZOOM)
    } else {
        1.0
    }
}

/// Clamps extent values to a finite minimum floor.
#[inline]
fn sanitize_extent(val: f32, fallback: f32, min_val: f32) -> f32 {
    if val.is_finite() && val >= min_val {
        val
    } else {
        fallback.max(min_val)
    }
}

/// Clamps a 2D pan offset safely within `[-max_abs, max_abs]` (zeroing non-finite components).
#[inline]
pub fn clamp_pan(pan: [f32; 2], max_abs: f32) -> [f32; 2] {
    let lim = if max_abs.is_finite() && max_abs > 0.0 {
        max_abs
    } else {
        GRAPH_MAX_PAN
    };
    [
        if pan[0].is_finite() {
            pan[0].clamp(-lim, lim)
        } else {
            0.0
        },
        if pan[1].is_finite() {
            pan[1].clamp(-lim, lim)
        } else {
            0.0
        },
    ]
}

/// Computes `(effective_zoom, content_center)` so `bounds = [min_x, min_y, max_x, max_y]`
/// fits cleanly inside a `[cw, ch]` viewport with `pad` logical points of margin, scaled by
/// `user_zoom`. Handles degenerate or non-finite bounds without panics or `NaN`.
pub fn fit_view_transform(
    bounds: [f32; 4],
    cw: f32,
    ch: f32,
    pad: f32,
    user_zoom: f32,
) -> (f32, [f32; 2]) {
    let finite_bounds = bounds.iter().all(|v| v.is_finite());
    let (min_x, min_y, max_x, max_y) = if finite_bounds && bounds[2] > bounds[0] && bounds[3] > bounds[1]
    {
        (bounds[0], bounds[1], bounds[2], bounds[3])
    } else if finite_bounds {
        let cx = (bounds[0] + bounds[2]) * 0.5;
        let cy = (bounds[1] + bounds[3]) * 0.5;
        (cx - 80.0, cy - 50.0, cx + 80.0, cy + 50.0)
    } else {
        (0.0, 0.0, 160.0, 100.0)
    };
    let bw = (max_x - min_x).max(1.0);
    let bh = (max_y - min_y).max(1.0);
    let safe_cw = sanitize_extent(cw, 680.0, 60.0);
    let safe_ch = sanitize_extent(ch, 360.0, 60.0);
    let safe_pad = if pad.is_finite() && pad >= 0.0 {
        pad
    } else {
        20.0
    };
    let zx = (safe_cw - safe_pad * 2.0).max(40.0) / bw;
    let zy = (safe_ch - safe_pad * 2.0).max(40.0) / bh;
    let base_z = zx.min(zy).clamp(0.28, 1.15);
    let eff_z = (base_z * sanitize_zoom(user_zoom)).clamp(0.22, 3.0);
    let center = [(min_x + max_x) * 0.5, (min_y + max_y) * 0.5];
    (eff_z, center)
}

/// Computes the `pan` offset that places `node_center` directly at the canvas center under
/// `(content_center, eff_zoom)`.
pub fn center_on_node(node_center: [f32; 2], content_center: [f32; 2], eff_zoom: f32) -> [f32; 2] {
    if !node_center[0].is_finite()
        || !node_center[1].is_finite()
        || !content_center[0].is_finite()
        || !content_center[1].is_finite()
        || !eff_zoom.is_finite()
    {
        return [0.0, 0.0];
    }
    let raw = [
        -(node_center[0] - content_center[0]) * eff_zoom,
        -(node_center[1] - content_center[1]) * eff_zoom,
    ];
    clamp_pan(raw, GRAPH_MAX_PAN)
}

/// Scales `cur_zoom` by `factor` while keeping the point currently at the viewport center
/// stationary (proportional pan adjustment).
pub fn zoom_around_center(cur_zoom: f32, cur_pan: [f32; 2], factor: f32) -> (f32, [f32; 2]) {
    let z0 = sanitize_zoom(cur_zoom);
    let f = if factor.is_finite() && factor > 0.0 {
        factor
    } else {
        1.0
    };
    let z1 = sanitize_zoom(z0 * f);
    let ratio = z1 / z0.max(1e-4);
    let p0 = clamp_pan(cur_pan, GRAPH_MAX_PAN);
    let p1 = clamp_pan([p0[0] * ratio, p0[1] * ratio], GRAPH_MAX_PAN);
    (z1, p1)
}

/// Computes the visible `[x, y, w, h]` rectangle in world/graph coordinates for a canvas of
/// size `(cw, ch)` rendered with `(content_center, eff_zoom, pan)`.
pub fn compute_visible_world_rect(
    cw: f32,
    ch: f32,
    content_center: [f32; 2],
    eff_zoom: f32,
    pan: [f32; 2],
) -> [f32; 4] {
    let z = if eff_zoom.is_finite() && eff_zoom > 1e-4 {
        eff_zoom
    } else {
        1.0
    };
    let half_w = cw.max(1.0) * 0.5 / z;
    let half_h = ch.max(1.0) * 0.5 / z;
    let vis_cx = content_center[0] - pan[0] / z;
    let vis_cy = content_center[1] - pan[1] / z;
    [vis_cx - half_w, vis_cy - half_h, half_w * 2.0, half_h * 2.0]
}

/// Case-insensitive substring matcher returning `false` for empty/whitespace-only queries.
pub fn matches_query(query: &str, haystack: &str) -> bool {
    let q = query.trim();
    if q.is_empty() {
        return false;
    }
    haystack.to_lowercase().contains(&q.to_lowercase())
}

/// Returns matching node IDs in input order for a case-insensitive substring query.
pub fn collect_match_ids<'a, I>(items: I, query: &str) -> Vec<String>
where
    I: IntoIterator<Item = (&'a str, &'a str)>,
{
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    items
        .into_iter()
        .filter_map(|(id, text)| {
            if text.to_lowercase().contains(&q) {
                Some(id.to_owned())
            } else {
                None
            }
        })
        .collect()
}

/// Iterative descendant counter safe for arbitrarily deep hierarchies.
pub fn count_descendants<T>(children: &[T], children_of: impl Fn(&T) -> &[T]) -> usize {
    let mut count = 0usize;
    let mut stack: Vec<&T> = children.iter().collect();
    while let Some(node) = stack.pop() {
        count += 1;
        stack.extend(children_of(node));
    }
    count
}

/// Internal `WidgetStore` record keeping live `TextEdit` cursor/selection state for the
/// shared inline toolbar search box (zero `thread_local!`).
#[derive(Clone, Debug, Default)]
struct ToolbarSearchEdit {
    edit: TextEdit,
}

/// Builds a compact monochrome SVG icon button using official `antd_primitives::core_icons`.
pub fn graph_icon_button(
    key: String,
    label: impl Into<String>,
    icon: &'static Icon,
    active: bool,
    theme: &AntTheme,
    cx: &UiCtx,
    handler: TxHandler,
) -> El {
    let rec = chart_recessed(theme);
    let fill = if active { theme.primary.bg } else { rec };
    let fg = if active {
        ensure_chart_aa_contrast(theme.primary.text, fill, theme.dark)
    } else {
        ensure_chart_aa_contrast(theme.color_text_secondary, fill, theme.dark)
    };
    let border_c = if active {
        theme.primary.border
    } else {
        theme.color_border_secondary
    };
    el().key(key)
        .role("button")
        .label(label.into())
        .size(24.0, 24.0)
        .shrink_by(0.0)
        .radius(theme.border_radius_sm)
        .fill(fill)
        .border(1.0, border_c)
        .cursor(Cursor::Pointer)
        .focusable(true)
        .keyboard_focus_only()
        .press_on_return()
        .center()
        .on_press(handler)
        .child(AntIcon::new(icon).size(13.0).color(fg).build(cx))
}

/// Type-erased callback invoked when the toolbar search query changes.
pub type GraphSearchChangeFn = Rc<dyn Fn(String, &mut Tx)>;
/// Type-erased callback invoked when stepping to the previous/next search match.
pub type GraphSearchStepFn = Rc<dyn Fn(isize, &mut Tx)>;
/// Type-erased callback invoked when dragging or clicking the minimap updates pan offset.
pub type GraphPanChangeFn = Rc<dyn Fn([f32; 2], &mut Tx)>;

/// Callbacks wired into [`build_graph_toolbar`].
#[derive(Clone)]
pub struct GraphToolbarCallbacks {
    pub on_zoom_in: TxHandler,
    pub on_zoom_out: TxHandler,
    pub on_fit_view: TxHandler,
    pub on_reset: TxHandler,
    pub on_expand_all: Option<TxHandler>,
    pub on_collapse_all: Option<TxHandler>,
    pub on_toggle_minimap: Option<TxHandler>,
    pub on_search_change: Option<GraphSearchChangeFn>,
    pub on_search_step: Option<GraphSearchStepFn>,
}

/// Configuration for [`build_graph_toolbar`].
pub struct GraphToolbarSpec {
    pub key: String,
    pub title: Option<String>,
    pub controls_slot: Vec<El>,
    pub zoom: f32,
    pub minimap_open: bool,
    pub show_minimap_toggle: bool,
    pub show_search: bool,
    pub search_query: String,
    pub search_match_count: usize,
    pub search_active_idx: Option<usize>,
    pub callbacks: GraphToolbarCallbacks,
}

/// Builds the unified monochrome SVG vector toolbar with optional layout chips, expand/collapse
/// all buttons, minimap toggle, and inline search input with match counter & prev/next jump.
pub fn build_graph_toolbar(spec: GraphToolbarSpec, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let store = cx.store().clone();
    let scope = cx.scope().to_owned();
    let rec = chart_recessed(theme);
    let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, rec, theme.dark);

    let mut header = row()
        .key(format!("{}/toolbar", spec.key))
        .w_full()
        .min_w(0.0)
        .justify_between()
        .center_y()
        .flex_wrap()
        .gap(8.0);

    if let Some(t) = spec.title {
        header = header.child(
            text(t)
                .min_w(0.0)
                .font(theme.font_strong())
                .color(theme.color_text)
                .truncate(),
        );
    }

    let mut ctrls = row().w_full().min_w(0.0).gap(4.0).flex_wrap().center_y();

    // Caller-provided direction / layout / mode chips.
    for chip in spec.controls_slot {
        ctrls = ctrls.child(chip);
    }

    // Inline search box with match counter and prev/next jump.
    if spec.show_search
        && let Some(on_change) = spec.callbacks.on_search_change.clone()
    {
        let search_store_key = format!("{}/search-edit", spec.key);
        let stored = store
            .get::<ToolbarSearchEdit>(&scope, &search_store_key)
            .unwrap_or_default();
        let active_edit = if stored.edit.text != spec.search_query {
            let synced = TextEdit::new(&spec.search_query);
            let sync_copy = synced.clone();
            store.update(&scope, &search_store_key, ToolbarSearchEdit::default, |s| {
                s.edit = sync_copy;
            });
            synced
        } else {
            stored.edit
        };

        let input_key = format!("{}/search", spec.key);
        let fkey = input_key.clone();
        let placeholder = if is_zh { "搜索节点…" } else { "Search…" };
        let (st_k, sc_k, k_k) = (store.clone(), scope.clone(), search_store_key.clone());
        let step_k = spec.callbacks.on_search_step.clone();
        let change_k = on_change.clone();

        let active_edit = cx.resolve_pooled_text_edit(&input_key, &active_edit);
        let pool_lens = cx.pooled_text_edit_lens(&input_key, active_edit.clone());
        let mut input = text_input(&active_edit, theme.font_sm())
            .key(input_key.clone())
            .label(if is_zh { "搜索图节点" } else { "Search graph nodes" })
            .single_line()
            .focusable(true)
            .grow(1.0)
            .min_w(44.0)
            .h(22.0)
            .align_y(Align::Center)
            .color(theme.color_text)
            .caret(theme.color_text, theme.primary.base.alpha(0.22))
            .placeholder(placeholder, theme.color_text_placeholder);
        if let Some(lens) = pool_lens {
            let lc = lens.clone();
            let (st_c, sc_c, k_c, ik_c) = (st_k.clone(), sc_k.clone(), k_k.clone(), input_key);
            let chg_c = change_k.clone();
            input = input
                .on_edit_handler(lens)
                .on_input_press_handler(InputPressHandler::any(move |_, tx| {
                    tx.focus(&fkey, false);
                    false
                }))
                .on_input_change_handler(TxHandler::from_erased(move |mut sa, tx| {
                    let Some(ed) = lc.try_call(sa.reborrow()) else { return };
                    let snap = ed.clone();
                    let next_q = snap.text.clone();
                    antd_primitives::mirror_slot_edit(&st_c, &sc_c, &ik_c, ed);
                    st_c.update(&sc_c, &k_c, ToolbarSearchEdit::default, |st| {
                        st.edit = snap;
                    });
                    chg_c(next_q, tx);
                }))
                .on_input_key_handler(KeyHandler::from_erased(move |_, ev, tx| {
                    if ev.key == Key::Enter
                        && let Some(ref step) = step_k
                    {
                        let delta = if ev.mods.shift { -1 } else { 1 };
                        step(delta, tx);
                        return true;
                    }
                    false
                }));
        } else {
            input = input
                .on_input_press_handler(InputPressHandler::any(move |_, tx| {
                    tx.focus(&fkey, false);
                    true
                }))
                .on_input_key_handler(KeyHandler::from_erased(move |_, ev, tx| {
                    if matches!(ev.key, Key::Escape | Key::Tab) {
                        return false;
                    }
                    if ev.key == Key::Enter {
                        if let Some(ref step) = step_k {
                            let delta = if ev.mods.shift { -1 } else { 1 };
                            step(delta, tx);
                            return true;
                        }
                        return false;
                    }
                    let mut next_query = None;
                    let mut handled = false;
                    st_k.update(&sc_k, &k_k, ToolbarSearchEdit::default, |st| {
                        let prev = st.edit.text.clone();
                        st.edit.set_return_inserts_newline(false);
                        let outcome = st.edit.key(ev, None);
                        if st.edit.text != prev {
                            next_query = Some(st.edit.text.clone());
                            handled = true;
                        } else {
                            handled = outcome.copy.is_some()
                                || matches!(
                                    ev.key,
                                    Key::Backspace | Key::Delete | Key::Left | Key::Right | Key::Home | Key::End
                                )
                                || ev.edit_command().is_some();
                        }
                    });
                    if let Some(q) = next_query {
                        change_k(q, tx);
                    }
                    handled
                }));
        }

        let mut search_bar = row()
            .w(158.0)
            .h(24.0)
            .px(6.0)
            .gap(4.0)
            .shrink_by(0.0)
            .radius(theme.border_radius_sm)
            .fill(theme.color_bg_container)
            .border(1.0, theme.color_border_secondary)
            .focus_within_ring(2.0, 0.0, theme.primary.base.alpha(0.18))
            .center_y()
            .child(
                AntIcon::new(&SEARCH)
                    .size(11.5)
                    .color(theme.color_text_quaternary)
                    .build(cx),
            )
            .child(input);

        if !spec.search_query.trim().is_empty() {
            let counter = match (spec.search_active_idx, spec.search_match_count) {
                (Some(i), n) if n > 0 => format!("{}/{n}", i + 1),
                _ => "0/0".to_owned(),
            };
            search_bar = search_bar.child(
                text(counter)
                    .font(theme.font_tabular(9.5).lh(12.0))
                    .color(if spec.search_match_count == 0 {
                        theme.error.base
                    } else {
                        sec_fg
                    })
                    .shrink_by(0.0),
            );
            let (st_c, sc_c, k_c) = (store, scope, search_store_key);
            let on_clr = on_change;
            search_bar = search_bar.child(
                FieldClearButton::new(
                    format!("{}/search-clear", spec.key),
                    if is_zh { "清除搜索" } else { "Clear search" },
                )
                .size(14.0)
                .icon_size(10.0)
                .focusable(false)
                .preserve_focus_on_press(true)
                .on_press(TxHandler::from_erased(move |_, tx| {
                    st_c.update(&sc_c, &k_c, ToolbarSearchEdit::default, |st| {
                        st.edit = TextEdit::default();
                    });
                    on_clr(String::new(), tx);
                }))
                .build(cx),
            );
        }

        ctrls = ctrls.child(search_bar);

        if let Some(step_cb) = spec.callbacks.on_search_step
            && !spec.search_query.trim().is_empty()
            && spec.search_match_count > 0
        {
            let prev_cb = step_cb.clone();
            let next_cb = step_cb;
            ctrls = ctrls
                .child(graph_icon_button(
                    format!("{}/search-prev", spec.key),
                    if is_zh { "上一个匹配" } else { "Previous match" },
                    &UP,
                    false,
                    theme,
                    cx,
                    TxHandler::from_erased(move |_, tx| prev_cb(-1, tx)),
                ))
                .child(graph_icon_button(
                    format!("{}/search-next", spec.key),
                    if is_zh { "下一个匹配" } else { "Next match" },
                    &DOWN,
                    false,
                    theme,
                    cx,
                    TxHandler::from_erased(move |_, tx| next_cb(1, tx)),
                ));
        }
    }

    // Optional Expand All / Collapse All buttons.
    if let Some(cb) = spec.callbacks.on_expand_all {
        ctrls = ctrls.child(graph_icon_button(
            format!("{}/expand-all", spec.key),
            if is_zh { "全部展开" } else { "Expand all" },
            &EXPAND,
            false,
            theme,
            cx,
            cb,
        ));
    }
    if let Some(cb) = spec.callbacks.on_collapse_all {
        ctrls = ctrls.child(graph_icon_button(
            format!("{}/collapse-all", spec.key),
            if is_zh { "全部折叠" } else { "Collapse all" },
            &COMPRESS,
            false,
            theme,
            cx,
            cb,
        ));
    }

    // Core Zoom / Fit / Reset monochrome vector controls.
    let zoom_pct = (sanitize_zoom(spec.zoom) * 100.0).round() as i32;
    ctrls = ctrls
        .child(graph_icon_button(
            format!("{}/zoom-in", spec.key),
            if is_zh { "放大" } else { "Zoom in" },
            &ZOOM_IN,
            false,
            theme,
            cx,
            spec.callbacks.on_zoom_in,
        ))
        .child(graph_icon_button(
            format!("{}/zoom-out", spec.key),
            if is_zh { "缩小" } else { "Zoom out" },
            &ZOOM_OUT,
            false,
            theme,
            cx,
            spec.callbacks.on_zoom_out,
        ))
        .child(
            el().px(4.0)
                .h(24.0)
                .shrink_by(0.0)
                .center()
                .child(
                    text(format!("{zoom_pct}%"))
                        .font(theme.font_tabular(10.0).lh(12.0))
                        .color(sec_fg),
                ),
        )
        .child(graph_icon_button(
            format!("{}/fit-view", spec.key),
            if is_zh { "适应画布" } else { "Fit view" },
            &FULLSCREEN,
            false,
            theme,
            cx,
            spec.callbacks.on_fit_view,
        ))
        .child(graph_icon_button(
            format!("{}/zoom-reset", spec.key),
            if is_zh { "重置视图" } else { "Reset view" },
            &RELOAD,
            false,
            theme,
            cx,
            spec.callbacks.on_reset,
        ));

    if spec.show_minimap_toggle
        && let Some(cb) = spec.callbacks.on_toggle_minimap
    {
        ctrls = ctrls.child(graph_icon_button(
            format!("{}/minimap-toggle", spec.key),
            if is_zh { "缩略图" } else { "Minimap" },
            &APPSTORE,
            spec.minimap_open,
            theme,
            cx,
            cb,
        ));
    }

    header.child(ctrls)
}

/// Scaled node rectangle painted inside the interactive [`build_graph_minimap`].
#[derive(Clone, Debug)]
pub struct MinimapNodeBox {
    pub id: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub color: Color,
    pub active: bool,
    pub matched: bool,
}

/// Scaled edge segment painted behind nodes inside [`build_graph_minimap`].
#[derive(Clone, Copy, Debug)]
pub struct MinimapEdgeSeg {
    pub p0: [f32; 2],
    pub p1: [f32; 2],
    pub color: Color,
}

/// Computes the isotropic `(scale, world_origin, map_origin)` mapping `graph_bounds` into
/// a `[mw, mh]` minimap canvas with `pad` logical points of margin.
pub fn minimap_transform(
    graph_bounds: [f32; 4],
    mw: f32,
    mh: f32,
    pad: f32,
) -> (f32, [f32; 2], [f32; 2]) {
    let finite = graph_bounds.iter().all(|v| v.is_finite());
    let (x0, y0, x1, y1) = if finite && graph_bounds[2] > graph_bounds[0] && graph_bounds[3] > graph_bounds[1]
    {
        (
            graph_bounds[0],
            graph_bounds[1],
            graph_bounds[2],
            graph_bounds[3],
        )
    } else {
        (0.0, 0.0, 200.0, 120.0)
    };
    let bw = (x1 - x0).max(1.0);
    let bh = (y1 - y0).max(1.0);
    let safe_pad = pad.max(0.0);
    let sx = (mw - safe_pad * 2.0).max(12.0) / bw;
    let sy = (mh - safe_pad * 2.0).max(12.0) / bh;
    let scale = sx.min(sy).max(1e-4);
    let world_center = [(x0 + x1) * 0.5, (y0 + y1) * 0.5];
    let map_center = [mw * 0.5, mh * 0.5];
    (scale, world_center, map_center)
}

/// Parameters for [`build_graph_minimap`].
pub struct GraphMinimapSpec {
    pub key: String,
    pub width: f32,
    pub height: f32,
    pub graph_bounds: [f32; 4],
    pub visible_world_rect: [f32; 4],
    pub content_center: [f32; 2],
    pub eff_zoom: f32,
    pub current_pan: [f32; 2],
    pub nodes: Vec<MinimapNodeBox>,
    pub edges: Vec<MinimapEdgeSeg>,
    pub on_pan_change: GraphPanChangeFn,
}

/// Builds a real-time scaled minimap supporting click-to-jump AND drag-viewport-rect-to-pan
/// with exact 1:1 drag math and `Escape` rollback.
pub fn build_graph_minimap(spec: GraphMinimapSpec, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let mw = sanitize_extent(spec.width, MINIMAP_DEFAULT_W, 88.0);
    let mh = sanitize_extent(spec.height, MINIMAP_DEFAULT_H, 60.0);
    let pad = 6.0_f32;
    let (scale, world_center, map_center) = minimap_transform(spec.graph_bounds, mw, mh, pad);

    let map_bg = chart_tooltip_surface(theme);
    let edge_fallback = theme.color_border;
    let vp_stroke = theme.primary.base;
    let vp_fill = theme.primary.base.alpha(if theme.dark { 0.16 } else { 0.12 });
    let match_ring = theme.warning.base;

    let nodes = spec.nodes;
    let edges = spec.edges;
    let vis_rect = spec.visible_world_rect;
    let to_mini = move |pt: [f32; 2]| -> [f32; 2] {
        [
            (pt[0] - world_center[0]) * scale + map_center[0],
            (pt[1] - world_center[1]) * scale + map_center[1],
        ]
    };

    let mini_vis_tl = to_mini([vis_rect[0], vis_rect[1]]);
    let mini_vis_rect = [
        mini_vis_tl[0],
        mini_vis_tl[1],
        (vis_rect[2] * scale).max(6.0),
        (vis_rect[3] * scale).max(6.0),
    ];

    let canvas_el = canvas_with(move |sz: [f32; 2], _sc: f32| {
        let cw = sz[0].max(1.0);
        let ch = sz[1].max(1.0);
        let (sc, wc, mc) = minimap_transform(spec.graph_bounds, cw, ch, pad);
        let mp = |pt: [f32; 2]| -> [f32; 2] {
            [(pt[0] - wc[0]) * sc + mc[0], (pt[1] - wc[1]) * sc + mc[1]]
        };
        let mut sh = Shape::with_capacity(edges.len() + nodes.len() * 2 + 4);

        for e in &edges {
            let c = if e.color.a > 0.05 {
                blend_opaque(e.color, 0.55, map_bg)
            } else {
                blend_opaque(edge_fallback, 0.55, map_bg)
            };
            sh = sh.segment(mp(e.p0), mp(e.p1), 1.0, LineCap::Butt, c);
        }

        for nd in &nodes {
            let tl = mp([nd.x, nd.y]);
            let w = (nd.w * sc).max(3.5);
            let h = (nd.h * sc).max(2.5);
            if nd.matched {
                sh = sh.fill(
                    vec![
                        [tl[0] - 1.5, tl[1] - 1.5],
                        [tl[0] + w + 1.5, tl[1] - 1.5],
                        [tl[0] + w + 1.5, tl[1] + h + 1.5],
                        [tl[0] - 1.5, tl[1] + h + 1.5],
                    ],
                    match_ring,
                );
            }
            let fill_c = if nd.active || nd.matched {
                nd.color
            } else {
                blend_opaque(nd.color, 0.85, map_bg)
            };
            sh = sh.fill(
                vec![tl, [tl[0] + w, tl[1]], [tl[0] + w, tl[1] + h], [tl[0], tl[1] + h]],
                fill_c,
            );
        }

        // Viewport indicator box clamped softly to canvas edges.
        let vtl = mp([vis_rect[0], vis_rect[1]]);
        let vx0 = vtl[0].clamp(1.0, cw - 3.0);
        let vy0 = vtl[1].clamp(1.0, ch - 3.0);
        let vx1 = (vtl[0] + (vis_rect[2] * sc).max(6.0)).clamp(vx0 + 4.0, cw - 1.0);
        let vy1 = (vtl[1] + (vis_rect[3] * sc).max(6.0)).clamp(vy0 + 4.0, ch - 1.0);
        let rect_pts = vec![[vx0, vy0], [vx1, vy0], [vx1, vy1], [vx0, vy1]];
        sh = sh.fill(rect_pts.clone(), vp_fill);
        sh = sh.stroke_with(rect_pts, true, 1.5, LineCap::Butt, vp_stroke);
        sh
    })
    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
    .inert();

    let on_pan = spec.on_pan_change;
    let orig_pan = clamp_pan(spec.current_pan, GRAPH_MAX_PAN);
    let content_center = spec.content_center;
    let eff_zoom = if spec.eff_zoom.is_finite() && spec.eff_zoom > 1e-4 {
        spec.eff_zoom
    } else {
        1.0
    };

    el().key(format!("{}/minimap", spec.key))
        .role("region")
        .label(if is_zh_cn_tag(cx.locale().lang_tag()) {
            "图缩略图导航"
        } else {
            "Graph minimap"
        })
        .size(mw, mh)
        .radius(theme.border_radius_sm)
        .fill(map_bg)
        .border(1.0, theme.color_border)
        .clip_rounded(theme.border_radius_sm)
        .cursor(Cursor::Pointer)
        .on_drag_handler(DragHandler::from_erased(move |_, d: &mut Drag, tx| {
            match d.phase {
                Phase::Down => {
                    let inside_vp = d.x >= mini_vis_rect[0]
                        && d.x <= mini_vis_rect[0] + mini_vis_rect[2]
                        && d.y >= mini_vis_rect[1]
                        && d.y <= mini_vis_rect[1] + mini_vis_rect[3];
                    let base_pan = if inside_vp {
                        orig_pan
                    } else {
                        let world_pt = [
                            (d.x - map_center[0]) / scale + world_center[0],
                            (d.y - map_center[1]) / scale + world_center[1],
                        ];
                        center_on_node(world_pt, content_center, eff_zoom)
                    };
                    // Store [base_pan_x, base_pan_y, orig_pan_x, orig_pan_y] for 1:1 drag + Escape rollback.
                    d.set_data_rect([base_pan[0], base_pan[1], orig_pan[0], orig_pan[1]]);
                    if !inside_vp {
                        on_pan(base_pan, tx);
                        tx.instant();
                    }
                }
                Phase::Move => {
                    let [bx, by, _, _] = d.data_rect();
                    let next_pan = clamp_pan(
                        [
                            bx - (d.dx / scale) * eff_zoom,
                            by - (d.dy / scale) * eff_zoom,
                        ],
                        GRAPH_MAX_PAN,
                    );
                    on_pan(next_pan, tx);
                    tx.instant();
                }
                Phase::Up => {
                    let [bx, by, ox, oy] = d.data_rect();
                    if d.cancelled() {
                        on_pan([ox, oy], tx);
                    } else {
                        let next_pan = clamp_pan(
                            [
                                bx - (d.dx / scale) * eff_zoom,
                                by - (d.dy / scale) * eff_zoom,
                            ],
                            GRAPH_MAX_PAN,
                        );
                        on_pan(next_pan, tx);
                    }
                    tx.instant();
                }
            }
        }))
        .child(canvas_el)
}

/// Content spec for [`build_detail_card`].
pub struct DetailCardSpec<'a> {
    pub key: &'a str,
    pub title: &'a str,
    pub subtitle: Option<&'a str>,
    pub badge: Option<(&'a str, Color)>,
    pub metrics: &'a [(String, String)],
    pub footer_rows: Vec<(String, String)>,
    pub on_close: TxHandler,
}

/// Builds a shared opaque docked Node Detail Side Card with AA-calibrated typography and
/// `{key}/detail-card` + `{key}/detail-close` keys.
pub fn build_detail_card(spec: DetailCardSpec<'_>, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let card_bg = chart_tooltip_surface(theme);
    let rec = chart_recessed(theme);
    let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, card_bg, theme.dark);

    let mut card = col()
        .key(format!("{}/detail-card", spec.key))
        .w(216.0)
        .min_w(0.0)
        .shrink_by(0.0)
        .padding(12.0)
        .gap(8.0)
        .radius(theme.border_radius)
        .fill(card_bg)
        .border(1.0, theme.color_border)
        .clip_x()
        .child(
            row()
                .w_full()
                .min_w(0.0)
                .justify_between()
                .center_y()
                .gap(6.0)
                .child(
                    text(spec.title.to_owned())
                        .grow(1.0)
                        .min_w(0.0)
                        .font(theme.font_strong())
                        .color(theme.color_text)
                        .truncate(),
                )
                .child(
                    el().key(format!("{}/detail-close", spec.key))
                        .role("button")
                        .label(if is_zh { "关闭详情卡片" } else { "Close detail card" })
                        .size(20.0, 20.0)
                        .radius(4.0)
                        .fill(rec)
                        .cursor(Cursor::Pointer)
                        .focusable(true)
                        .keyboard_focus_only()
                        .press_on_return()
                        .center()
                        .on_press(spec.on_close)
                        .child(
                            text("×")
                                .font(TextStyle::new(13.0, 600.0).lh(14.0))
                                .color(theme.color_text),
                        ),
                ),
        );

    if let Some(sub) = spec.subtitle {
        card = card.child(text(sub.to_owned()).font(theme.font_sm()).color(sec_fg));
    }
    if let Some((b_lbl, c)) = spec.badge {
        card = card.child(
            row().child(
                el().px(6.0).h(20.0).radius(4.0).fill(c).center_y().child(
                    text(b_lbl.to_owned())
                        .font(TextStyle::new(10.5, 600.0).lh(13.0))
                        .color(best_contrast_ink(c)),
                ),
            ),
        );
    }
    for (k, v) in spec.metrics {
        card = card.child(
            row()
                .w_full()
                .min_w(0.0)
                .justify_between()
                .gap(6.0)
                .child(text(k.clone()).font(theme.font_sm()).color(sec_fg).truncate())
                .child(
                    text(v.clone())
                        .font(theme.font_tabular(11.5).lh(15.0))
                        .color(theme.color_text),
                ),
        );
    }
    for (k, v) in spec.footer_rows {
        card = card.child(
            row()
                .w_full()
                .justify_between()
                .child(text(k).font(theme.font_sm()).color(sec_fg))
                .child(
                    text(v)
                        .font(theme.font_tabular(11.0).lh(14.0))
                        .color(theme.color_text),
                ),
        );
    }
    card
}

// ---------------------------------------------------------------------------
// Finite Camera/Layout Transitions & Chain/Neighbor Highlighting
// ---------------------------------------------------------------------------

/// Default finite graph layout and camera transition duration (`~250ms EaseOutCubic`).
pub const GRAPH_TRANSITION_MS: u32 = 250;

/// Returns the finite `250ms EaseOutCubic` curve for graph layout & camera transitions,
/// collapsing to [`Anim::INSTANT`] when reduced motion is active.
pub fn graph_layout_anim(theme: &AntTheme) -> Anim {
    if theme.motion {
        Curve::tween_proportional(
            GRAPH_TRANSITION_MS as f32 / 1000.0,
            ChartEasing::EaseOutCubic.to_rune_easing(),
        )
    } else {
        Anim::INSTANT
    }
}

/// Applies smooth finite layout & opacity motion to a positioned graph node card while keeping
/// live drags instant (`animated = false`).
pub fn apply_graph_node_motion(node_el: El, theme: &AntTheme, animated: bool) -> El {
    if animated && theme.motion {
        node_el
            .animated_changes()
            .frame_motion(graph_layout_anim(theme))
            .opacity_motion(Curve::tween_proportional(
                0.20,
                ChartEasing::EaseOutCubic.to_rune_easing(),
            ))
    } else {
        node_el.instant_changes().frame_motion(Anim::INSTANT)
    }
}

#[derive(Clone)]
struct GraphCamStoreState {
    pan: Live<[f32; 2]>,
    zoom: Live<f32>,
    last_pan: [f32; 2],
    last_zoom: f32,
}

/// `WidgetStore`-backed live camera transform handle for finite `250ms EaseOutCubic` transitions
/// on Fit View, Reset, Search Jump, Zoom buttons, and Direction switches.
#[derive(Clone)]
pub struct GraphCameraTransition {
    pan: Live<[f32; 2]>,
    zoom: Live<f32>,
    animated: bool,
}

impl GraphCameraTransition {
    pub fn pan_binding(&self, theme: &AntTheme) -> rune::live::Binding<[f32; 2]> {
        if self.animated && theme.motion {
            self.pan.smooth_with(graph_layout_anim(theme))
        } else {
            rune::live::Binding::from(&self.pan)
        }
    }

    pub fn zoom_binding(&self, theme: &AntTheme) -> rune::live::Binding<f32> {
        if self.animated && theme.motion {
            self.zoom.smooth_with(graph_layout_anim(theme))
        } else {
            rune::live::Binding::from(&self.zoom)
        }
    }

    pub fn pan_live(&self) -> &Live<[f32; 2]> {
        &self.pan
    }

    pub fn zoom_live(&self) -> &Live<f32> {
        &self.zoom
    }

    /// Wraps `canvas_el` inside nested pan/zoom transform containers that animate smoothly via
    /// `250ms EaseOutCubic` and settle strictly to `0 FPS` idle.
    pub fn apply_transform(&self, canvas_el: El, theme: &AntTheme) -> El {
        el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .live_offset(self.pan_binding(theme))
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .origin(0.5, 0.5)
                    .live_scale(self.zoom_binding(theme))
                    .child(canvas_el),
            )
    }
}

/// Synchronizes a `WidgetStore`-backed [`GraphCameraTransition`] with `(pan, zoom)`.
/// Snaps immediately on first mount, when `snap == true` (live dragging), or under reduced motion.
pub fn sync_graph_camera_transition(
    cx: &UiCtx,
    graph_key: &str,
    pan: [f32; 2],
    zoom: f32,
    snap: bool,
) -> GraphCameraTransition {
    let clean_pan = clamp_pan(pan, GRAPH_MAX_PAN);
    let clean_zoom = sanitize_zoom(zoom);
    let store = cx.store();
    let scope = cx.scope();
    let key = format!("{graph_key}/cam-tx");
    let animated = !snap && cx.theme().motion;
    let (pan_live, zoom_live) = match store.get::<GraphCamStoreState>(scope, &key) {
        Some(mut st) => {
            let pan_changed = (st.last_pan[0] - clean_pan[0]).abs() > 0.25
                || (st.last_pan[1] - clean_pan[1]).abs() > 0.25;
            let zoom_changed = (st.last_zoom - clean_zoom).abs() > 1e-4;
            if pan_changed {
                if animated {
                    st.pan.set(clean_pan);
                } else {
                    st.pan.snap(clean_pan);
                }
                st.last_pan = clean_pan;
            }
            if zoom_changed {
                if animated {
                    st.zoom.set(clean_zoom);
                } else {
                    st.zoom.snap(clean_zoom);
                }
                st.last_zoom = clean_zoom;
            }
            if pan_changed || zoom_changed {
                store.set_silent(scope, &key, st.clone());
            }
            (st.pan, st.zoom)
        }
        None => {
            let pan_live = Live::new(clean_pan);
            let zoom_live = Live::new(clean_zoom);
            store.set_silent(
                scope,
                &key,
                GraphCamStoreState {
                    pan: pan_live.clone(),
                    zoom: zoom_live.clone(),
                    last_pan: clean_pan,
                    last_zoom: clean_zoom,
                },
            );
            (pan_live, zoom_live)
        }
    };
    GraphCameraTransition {
        pan: pan_live,
        zoom: zoom_live,
        animated,
    }
}

/// Active highlighted node IDs and edge indices produced by chain/neighborhood BFS helpers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ActiveGraphChain {
    pub nodes: HashSet<String>,
    pub edge_indices: HashSet<usize>,
}

/// Cycle-safe upstream + downstream chain trace for directed DAGs/workflows (`hover-activate-chain`).
pub fn compute_graph_active_chain(
    focus_id: &str,
    edges: &[(String, String)],
) -> ActiveGraphChain {
    let mut fwd: HashMap<&str, Vec<(&str, usize)>> = HashMap::new();
    let mut rev: HashMap<&str, Vec<(&str, usize)>> = HashMap::new();
    for (i, (src, dst)) in edges.iter().enumerate() {
        fwd.entry(src.as_str()).or_default().push((dst.as_str(), i));
        rev.entry(dst.as_str()).or_default().push((src.as_str(), i));
    }
    let mut nodes = HashSet::new();
    let mut edge_indices = HashSet::new();
    nodes.insert(focus_id.to_owned());

    let mut q = VecDeque::new();
    let mut seen_fwd = HashSet::new();
    seen_fwd.insert(focus_id);
    q.push_back(focus_id);
    while let Some(cur) = q.pop_front() {
        if let Some(adj) = fwd.get(cur) {
            for &(next, eidx) in adj {
                edge_indices.insert(eidx);
                if seen_fwd.insert(next) {
                    nodes.insert(next.to_owned());
                    q.push_back(next);
                }
            }
        }
    }

    let mut seen_rev = HashSet::new();
    seen_rev.insert(focus_id);
    q.push_back(focus_id);
    while let Some(cur) = q.pop_front() {
        if let Some(adj) = rev.get(cur) {
            for &(prev, eidx) in adj {
                edge_indices.insert(eidx);
                if seen_rev.insert(prev) {
                    nodes.insert(prev.to_owned());
                    q.push_back(prev);
                }
            }
        }
    }

    ActiveGraphChain {
        nodes,
        edge_indices,
    }
}

/// Ancestors up to root + descendants down to leaves for hierarchical trees (`hover-activate-chain`).
pub fn compute_tree_active_chain(
    focus_id: &str,
    edges: &[(String, String)],
) -> ActiveGraphChain {
    compute_graph_active_chain(focus_id, edges)
}

/// Undirected `max_hops`-hop neighborhood trace for general network graphs (`hover-activate-neighbors`).
pub fn compute_graph_active_neighbors(
    focus_id: &str,
    edges: &[(String, String)],
    max_hops: usize,
) -> ActiveGraphChain {
    let mut adj: HashMap<&str, Vec<(&str, usize)>> = HashMap::new();
    for (i, (src, dst)) in edges.iter().enumerate() {
        adj.entry(src.as_str()).or_default().push((dst.as_str(), i));
        adj.entry(dst.as_str()).or_default().push((src.as_str(), i));
    }
    let mut nodes = HashSet::new();
    let mut edge_indices = HashSet::new();
    let mut visited: HashMap<&str, usize> = HashMap::new();
    let mut q = VecDeque::new();
    nodes.insert(focus_id.to_owned());
    visited.insert(focus_id, 0);
    q.push_back((focus_id, 0usize));

    while let Some((cur, depth)) = q.pop_front() {
        if depth >= max_hops {
            continue;
        }
        if let Some(list) = adj.get(cur) {
            for &(nb, eidx) in list {
                edge_indices.insert(eidx);
                if !visited.contains_key(nb) {
                    visited.insert(nb, depth + 1);
                    nodes.insert(nb.to_owned());
                    q.push_back((nb, depth + 1));
                }
            }
        }
    }

    ActiveGraphChain {
        nodes,
        edge_indices,
    }
}

/// Standard dimming opacity multiplier for nodes/edges during chain or neighborhood highlight.
#[inline]
pub fn graph_chain_opacity(is_active: bool, has_focus: bool) -> f32 {
    if !has_focus || is_active { 1.0 } else { 0.32 }
}

#[cfg(test)]
mod tests {
    use antd_tokens::theme::AntTheme;

    use super::*;

    #[test]
    fn fit_view_and_center_on_node_math_is_exact_and_finite() {
        let (z, c) = fit_view_transform([0.0, 0.0, 400.0, 200.0], 800.0, 400.0, 20.0, 1.0);
        assert!((c[0] - 200.0).abs() < 1e-3 && (c[1] - 100.0).abs() < 1e-3);
        assert!(z > 0.2 && z <= 1.15);

        let pan = center_on_node([350.0, 180.0], c, z);
        // Screen position of [350, 180] must land exactly at canvas center [400, 200].
        let sx = (350.0 - c[0]) * z + 400.0 + pan[0];
        let sy = (180.0 - c[1]) * z + 200.0 + pan[1];
        assert!((sx - 400.0).abs() < 1e-3);
        assert!((sy - 200.0).abs() < 1e-3);

        // NaN & degenerate guards.
        let (z_nan, c_nan) = fit_view_transform([f32::NAN, 0.0, 10.0, 10.0], 0.0, f32::NAN, -5.0, f32::INFINITY);
        assert!(z_nan.is_finite() && c_nan[0].is_finite() && c_nan[1].is_finite());
        assert_eq!(center_on_node([f32::NAN, 0.0], c, z), [0.0, 0.0]);
    }

    #[test]
    fn zoom_around_center_and_clamp_pan_preserve_stability() {
        let (z1, p1) = zoom_around_center(1.0, [40.0, -20.0], 1.5);
        assert!((z1 - 1.5).abs() < 1e-4);
        assert!((p1[0] - 60.0).abs() < 1e-3);
        assert!((p1[1] + 30.0).abs() < 1e-3);

        let clamped = clamp_pan([9999.0, f32::NAN], 500.0);
        assert_eq!(clamped, [500.0, 0.0]);
    }

    #[test]
    fn search_match_collection_and_step_wrap_around() {
        let items = [("a", "Order Engine"), ("b", "Payment Hub"), ("c", "Order DB")];
        assert!(collect_match_ids(items, "   ").is_empty());
        let matches = collect_match_ids(items, "order");
        assert_eq!(matches, vec!["a", "c"]);

        let mut vp = GraphViewportState::default();
        vp.sync_search_query("order".into());
        vp.step_search(-1, matches.len());
        assert_eq!(vp.clamped_search_idx(matches.len()), Some(1));
        vp.step_search(1, matches.len());
        assert_eq!(vp.clamped_search_idx(matches.len()), Some(0));
        vp.sync_search_query("pay".into());
        assert_eq!(vp.search_idx, 0);
    }

    #[test]
    fn minimap_transform_and_visible_world_rect_invert_cleanly() {
        let bounds = [-100.0, -50.0, 300.0, 150.0];
        let (sc, wc, mc) = minimap_transform(bounds, 160.0, 100.0, 10.0);
        assert!((wc[0] - 100.0).abs() < 1e-3 && (wc[1] - 50.0).abs() < 1e-3);
        assert!((mc[0] - 80.0).abs() < 1e-3 && (mc[1] - 50.0).abs() < 1e-3);
        assert!(sc > 0.0 && sc.is_finite());

        let vis = compute_visible_world_rect(600.0, 400.0, wc, 2.0, [100.0, -40.0]);
        assert!((vis[2] - 300.0).abs() < 1e-3);
        assert!((vis[3] - 200.0).abs() < 1e-3);
        assert!((vis[0] + vis[2] * 0.5 - 50.0).abs() < 1e-3);
        assert!((vis[1] + vis[3] * 0.5 - 70.0).abs() < 1e-3);
    }

    #[test]
    fn count_descendants_is_iterative_and_exact() {
        #[derive(Debug)]
        struct N(Vec<N>);
        let root = N(vec![N(vec![N(vec![]), N(vec![])]), N(vec![])]);
        assert_eq!(count_descendants(&root.0, |n| &n.0), 4);
    }

    #[test]
    fn scaled_zoom_metrics_scale_linearly_and_hide_secondary_below_threshold() {
        let z04 = scaled_zoom_metrics(0.4);
        let z07 = scaled_zoom_metrics(0.7);
        let z10 = scaled_zoom_metrics(1.0);
        let z15 = scaled_zoom_metrics(1.5);
        let z20 = scaled_zoom_metrics(2.0);

        assert!(!z04.show_secondary);
        assert!(!scaled_zoom_metrics(0.549).show_secondary);
        assert!(scaled_zoom_metrics(0.55).show_secondary);
        assert!(z07.show_secondary && z10.show_secondary && z15.show_secondary && z20.show_secondary);

        assert!(z04.font_size < z07.font_size);
        assert!(z07.font_size < z10.font_size);
        assert!(z10.font_size < z15.font_size);
        assert!(z15.font_size < z20.font_size);
        assert!(z04.line_height < z10.line_height && z10.line_height < z20.line_height);
        assert!(z04.pad_x < z10.pad_x && z10.pad_x < z20.pad_x);
        assert!(z04.badge_r < z10.badge_r && z10.badge_r < z20.badge_r);
        assert!((z10.font_size - 11.0).abs() < 1e-4);
        assert!((z20.font_size - 22.0).abs() < 1e-4);
        assert!((z04.font_size - 4.4).abs() < 1e-4);

        let z_nan = scaled_zoom_metrics(f32::NAN);
        assert!((z_nan.scale - 1.0).abs() < 1e-4);
        assert!(estimate_label_width("antd-rune 工作空间", 11.0) > 80.0);
        let rounded = sample_rounded_polyline(&[[0.0, 0.0], [0.0, 40.0], [40.0, 40.0]], 6.0, 4);
        assert!(rounded.len() >= 6);
    }

    #[test]
    fn toolbar_and_minimap_render_in_light_and_dark() {
        for theme in [AntTheme::light(), AntTheme::dark()] {
            let cx = UiCtx::standalone(&theme);
            let _tb = build_graph_toolbar(
                GraphToolbarSpec {
                    key: "g".into(),
                    title: Some("Demo".into()),
                    controls_slot: vec![],
                    zoom: 1.0,
                    minimap_open: true,
                    show_minimap_toggle: true,
                    show_search: true,
                    search_query: "core".into(),
                    search_match_count: 2,
                    search_active_idx: Some(0),
                    callbacks: GraphToolbarCallbacks {
                        on_zoom_in: TxHandler::any(|_| {}),
                        on_zoom_out: TxHandler::any(|_| {}),
                        on_fit_view: TxHandler::any(|_| {}),
                        on_reset: TxHandler::any(|_| {}),
                        on_expand_all: Some(TxHandler::any(|_| {})),
                        on_collapse_all: Some(TxHandler::any(|_| {})),
                        on_toggle_minimap: Some(TxHandler::any(|_| {})),
                        on_search_change: Some(Rc::new(|_, _| {})),
                        on_search_step: Some(Rc::new(|_, _| {})),
                    },
                },
                &cx,
            );
            let _mm = build_graph_minimap(
                GraphMinimapSpec {
                    key: "g".into(),
                    width: MINIMAP_DEFAULT_W,
                    height: MINIMAP_DEFAULT_H,
                    graph_bounds: [0.0, 0.0, 400.0, 200.0],
                    visible_world_rect: [50.0, 20.0, 200.0, 120.0],
                    content_center: [200.0, 100.0],
                    eff_zoom: 1.0,
                    current_pan: [0.0, 0.0],
                    nodes: vec![MinimapNodeBox {
                        id: "a".into(),
                        x: 40.0,
                        y: 40.0,
                        w: 100.0,
                        h: 40.0,
                        color: theme.primary.base,
                        active: true,
                        matched: true,
                    }],
                    edges: vec![MinimapEdgeSeg {
                        p0: [90.0, 60.0],
                        p1: [200.0, 120.0],
                        color: theme.color_border,
                    }],
                    on_pan_change: Rc::new(|_, _| {}),
                },
                &cx,
            );
        }
    }

    #[test]
    fn graph_chain_neighbors_and_camera_transition_helpers() {
        let edges = vec![
            ("a".into(), "b".into()),
            ("b".into(), "c".into()),
            ("c".into(), "d".into()),
            ("c".into(), "e".into()),
            ("x".into(), "y".into()),
        ];
        let chain = compute_graph_active_chain("b", &edges);
        assert!(chain.nodes.contains("a") && chain.nodes.contains("b") && chain.nodes.contains("c"));
        assert!(chain.nodes.contains("d") && chain.nodes.contains("e"));
        assert!(!chain.nodes.contains("x") && !chain.nodes.contains("y"));
        assert!(chain.edge_indices.contains(&0) && chain.edge_indices.contains(&3));
        assert!(!chain.edge_indices.contains(&4));

        let tree_chain = compute_tree_active_chain("c", &edges);
        assert!(tree_chain.nodes.contains("a") && tree_chain.nodes.contains("e"));

        let n1 = compute_graph_active_neighbors("b", &edges, 1);
        assert!(n1.nodes.contains("a") && n1.nodes.contains("b") && n1.nodes.contains("c"));
        assert!(!n1.nodes.contains("d"));
        let n2 = compute_graph_active_neighbors("b", &edges, 2);
        assert!(n2.nodes.contains("d") && n2.nodes.contains("e"));

        assert_eq!(graph_chain_opacity(true, true), 1.0);
        assert_eq!(graph_chain_opacity(false, false), 1.0);
        assert!((graph_chain_opacity(false, true) - 0.32).abs() < 1e-4);

        let light = AntTheme::light();
        let cx = UiCtx::standalone(&light);
        let cam0 = sync_graph_camera_transition(&cx, "g1", [0.0, 0.0], 1.0, false);
        assert_eq!(cam0.pan_live().get(), [0.0, 0.0]);
        let cam1 = sync_graph_camera_transition(&cx, "g1", [50.0, -25.0], 1.5, false);
        assert_eq!(cam1.pan_live().get(), [50.0, -25.0]);
        assert!((cam1.zoom_live().get() - 1.5).abs() < 1e-4);
        let _ = apply_graph_node_motion(el().size(80.0, 32.0), &light, true);
        let _ = cam1.apply_transform(el().size(200.0, 120.0), &light);
    }
}
