//! Deterministic pure-Rust Word Cloud ([`WordCloudChart`]) using an Archimedean spiral
//! (`r = a + b * theta`) with strict AABB collision rejection, [`WordCloudRotation`]
//! (`Horizontal` / `Orthogonal` `0°`/`90°` deterministic vertical glyph stacking), and accurate
//! CJK vs Latin glyph width estimation. Zero overlapping word boxes, zero out-of-bounds words,
//! WCAG AA foreground contrast, hover highlight + tooltip, click selection (`on_select`), and
//! `Esc` clear. Strict `0-FPS` idle.

use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::locale::is_zh_cn_tag;
use antd_tokens::types::mix;
use rune::{
    Color, Cursor, El, LineCap, PointerEvent, PointerHandler, Shape, StateAccess, TextStyle, Tx,
    TxHandler, canvas_with, col, el, row, text,
};

use super::common::{ChartTooltipRow, build_chip_button};
use super::plot_kit::{
    AnimateType, ChartAnimate, ChartInteraction, HighlightMode, chart_enter_progress,
    render_gliding_tooltip_placed, resolve_state_token,
};
use super::theme::{chart_palette_10, chart_surface, ensure_chart_aa_contrast, format_chart_number};

const DEFAULT_MIN_FONT: f32 = 11.0;
const DEFAULT_MAX_FONT: f32 = 32.0;
const OUTER_PAD: f32 = 8.0;
const BOX_GAP: f32 = 5.0;

/// Word orientation mode for [`WordCloudChart`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum WordCloudRotation {
    /// All words laid out horizontally (`0°`).
    #[default]
    Horizontal,
    /// Deterministic mix of horizontal (`0°`) and vertical stacked (`90°`) words.
    Orthogonal,
}

/// Pure-Rust silhouette mask constraining Archimedean spiral word placement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum WordCloudMask {
    #[default]
    None,
    Circle,
    Diamond,
    Heart,
    Cloud,
}

/// Pure-Rust SDF point-in-silhouette test for normalized coordinates `(nx, ny)` in `[-1.0, 1.0]`
/// (`ny` positive downward).
pub fn point_in_word_cloud_mask(mask: WordCloudMask, nx: f32, ny: f32) -> bool {
    if !nx.is_finite() || !ny.is_finite() {
        return false;
    }
    match mask {
        WordCloudMask::None => true,
        WordCloudMask::Circle => nx * nx + ny * ny <= 1.0,
        WordCloudMask::Diamond => nx.abs() + ny.abs() <= 1.0,
        WordCloudMask::Heart => {
            let x = nx * 1.18;
            let y = -ny * 1.18 + 0.14;
            let a = x * x + y * y - 1.0;
            a * a * a - x * x * y * y * y <= 0.0
        }
        WordCloudMask::Cloud => {
            let in_c = |cx: f32, cy: f32, r: f32| {
                let dx = nx - cx;
                let dy = ny - cy;
                dx * dx + dy * dy <= r * r
            };
            in_c(-0.46, 0.10, 0.40)
                || in_c(-0.18, -0.18, 0.44)
                || in_c(0.22, -0.12, 0.40)
                || in_c(0.48, 0.12, 0.36)
                || (nx.abs() <= 0.54 && (-0.06..=0.50).contains(&ny))
        }
    }
}

#[inline]
fn box_in_mask(mask: WordCloudMask, x: f32, y: f32, w: f32, h: f32, cw: f32, ch: f32) -> bool {
    if mask == WordCloudMask::None {
        return true;
    }
    let rx = (cw * 0.5 - OUTER_PAD).max(1.0);
    let ry = (ch * 0.5 - OUTER_PAD).max(1.0);
    let norm = |px: f32, py: f32| ((px - cw * 0.5) / rx, (py - ch * 0.5) / ry);
    let (cx, cy) = norm(x + w * 0.5, y + h * 0.5);
    if !point_in_word_cloud_mask(mask, cx, cy) {
        return false;
    }
    let ix = w * 0.35;
    let iy = h * 0.35;
    let (x0, y0) = norm(x + w * 0.5 - ix, y + h * 0.5 - iy);
    let (x1, y1) = norm(x + w * 0.5 + ix, y + h * 0.5 + iy);
    point_in_word_cloud_mask(mask, x0, y0)
        && point_in_word_cloud_mask(mask, x1, y0)
        && point_in_word_cloud_mask(mask, x0, y1)
        && point_in_word_cloud_mask(mask, x1, y1)
}

/// One weighted word entry in [`WordCloudChart`].
#[derive(Clone, Debug)]
pub struct WordCloudItem {
    pub text: String,
    pub weight: f64,
    pub color: Option<Color>,
    pub category: Option<String>,
}

impl WordCloudItem {
    pub fn new(text: impl Into<String>, weight: f64) -> Self {
        Self {
            text: text.into(),
            weight,
            color: None,
            category: None,
        }
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn category(mut self, category: impl Into<String>) -> Self {
        self.category = Some(category.into());
        self
    }
}

/// One placed word bounding box produced by [`compute_word_cloud_layout`] /
/// [`compute_word_cloud_layout_with_rotation`].
#[derive(Clone, Debug)]
pub struct WordCloudPlacement {
    pub index: usize,
    pub text: String,
    pub weight: f64,
    pub font_size: f32,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub color: Color,
    pub rank: usize,
    pub is_vertical: bool,
}

/// Payload emitted when a word is clicked inside [`WordCloudChart`].
#[derive(Clone, Debug)]
pub struct WordCloudSelectEvent {
    pub index: usize,
    pub text: String,
    pub weight: f64,
    pub rank: usize,
    pub is_vertical: bool,
}

/// Type-erased selection handler for [`WordCloudChart`].
pub type WordCloudSelectFn = Rc<dyn Fn(StateAccess<'_>, WordCloudSelectEvent, &mut Tx)>;

/// Semantic sub-parts exposed by [`WordCloudChart`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WordCloudPart {
    Root,
    Header,
    Plot,
    Tooltip,
}

#[derive(Clone, Debug)]
struct WordCloudUiState {
    hovered_idx: Option<usize>,
    selected_idx: Option<usize>,
    rotation_override: Option<WordCloudRotation>,
    mask_override: Option<WordCloudMask>,
    measured_w: f32,
}

impl Default for WordCloudUiState {
    fn default() -> Self {
        Self {
            hovered_idx: None,
            selected_idx: None,
            rotation_override: None,
            mask_override: None,
            measured_w: 520.0,
        }
    }
}

#[inline]
fn is_cjk_wide(ch: char) -> bool {
    matches!(
        ch as u32,
        0x1100..=0x115F
            | 0x2E80..=0xA4CF
            | 0xAC00..=0xD7A3
            | 0xF900..=0xFAFF
            | 0xFE10..=0xFE19
            | 0xFE30..=0xFE6F
            | 0xFF00..=0xFF60
            | 0xFFE0..=0xFFE6
            | 0x20000..=0x2FFFD
            | 0x30000..=0x3FFFD
    )
}

#[inline]
fn is_pure_cjk_word(word: &str) -> bool {
    let mut seen = false;
    for ch in word.chars() {
        if ch.is_whitespace() {
            continue;
        }
        if !is_cjk_wide(ch) {
            return false;
        }
        seen = true;
    }
    seen
}

/// Estimates word box `(width, height)` accurately for mixed CJK (~1.0em) and Latin (~0.58em)
/// strings so Chinese and English words never collide when rendered.
pub fn estimate_word_box(word: &str, font_size: f32) -> (f32, f32) {
    let fs = font_size.max(8.0);
    let mut em_w = 0.0_f32;
    for ch in word.chars() {
        let adv = if is_cjk_wide(ch) {
            1.04
        } else if matches!(ch, 'W' | 'M' | 'm' | 'w') {
            0.76
        } else if ch.is_ascii_uppercase() {
            0.64
        } else if matches!(ch, ' ' | '.' | ',' | ':' | ';' | '!' | '|' | '\'' | 'i' | 'l' | 'I') {
            0.34
        } else {
            0.58
        };
        em_w += adv;
    }
    let w = (em_w * fs + 8.0).max(fs * 0.9);
    let h = (fs * 1.24).ceil() + 2.0;
    (w, h)
}

/// Estimates vertical stacked column `(width, height)` for an orthogonal `90°` word.
fn estimate_vertical_word_box(word: &str, font_size: f32) -> (f32, f32) {
    let fs = font_size.max(8.0);
    let glyph_h = (fs * 1.02).ceil();
    let count = word.chars().filter(|c| !c.is_whitespace()).count().max(1);
    let w = (fs * 1.26).ceil() + 4.0;
    let h = count as f32 * glyph_h + 6.0;
    (w, h)
}

#[inline]
fn boxes_overlap(a: [f32; 4], b: [f32; 4], gap: f32) -> bool {
    a[0] < b[0] + b[2] + gap
        && a[0] + a[2] + gap > b[0]
        && a[1] < b[1] + b[3] + gap
        && a[1] + a[3] + gap > b[1]
}

/// Computes a deterministic, strictly non-overlapping, in-bounds horizontal Archimedean spiral
/// layout sorted descending by weight.
pub fn compute_word_cloud_layout(
    items: &[WordCloudItem],
    width: f32,
    height: f32,
    font_range: [f32; 2],
    palette: &[Color],
    bg: Color,
    dark: bool,
) -> Vec<WordCloudPlacement> {
    compute_word_cloud_layout_with_rotation(
        items,
        width,
        height,
        font_range,
        WordCloudRotation::Horizontal,
        palette,
        bg,
        dark,
    )
}

/// Computes a deterministic, strictly non-overlapping Archimedean spiral layout honoring
/// [`WordCloudRotation`] (`Horizontal` or `Orthogonal` `0°`/`90°` placement).
#[allow(clippy::too_many_arguments)]
pub fn compute_word_cloud_layout_with_rotation(
    items: &[WordCloudItem],
    width: f32,
    height: f32,
    font_range: [f32; 2],
    rotation: WordCloudRotation,
    palette: &[Color],
    bg: Color,
    dark: bool,
) -> Vec<WordCloudPlacement> {
    compute_word_cloud_layout_with_mask(
        items,
        width,
        height,
        font_range,
        rotation,
        WordCloudMask::None,
        palette,
        bg,
        dark,
    )
}

/// Computes a deterministic, strictly non-overlapping Archimedean spiral layout honoring both
/// [`WordCloudRotation`] and pure-Rust silhouette SDF [`WordCloudMask`] rejection.
#[allow(clippy::too_many_arguments)]
pub fn compute_word_cloud_layout_with_mask(
    items: &[WordCloudItem],
    width: f32,
    height: f32,
    font_range: [f32; 2],
    rotation: WordCloudRotation,
    mask: WordCloudMask,
    palette: &[Color],
    bg: Color,
    dark: bool,
) -> Vec<WordCloudPlacement> {
    if items.is_empty() || width < 40.0 || height < 40.0 || !width.is_finite() || !height.is_finite() {
        return Vec::new();
    }
    let min_f = font_range[0].clamp(8.0, 28.0);
    let max_f = font_range[1].clamp(min_f, 44.0);

    let mut valid: Vec<(usize, &WordCloudItem)> = items
        .iter()
        .enumerate()
        .filter(|(_, it)| !it.text.trim().is_empty() && it.weight.is_finite() && it.weight > 0.0)
        .collect();
    if valid.is_empty() {
        return Vec::new();
    }
    valid.sort_by(|a, b| {
        b.1.weight
            .total_cmp(&a.1.weight)
            .then_with(|| a.1.text.cmp(&b.1.text))
    });

    let max_w = valid[0].1.weight;
    let min_w = valid[valid.len() - 1].1.weight;
    let w_span = max_w - min_w;

    let cx = width * 0.5;
    let cy = height * 0.5;
    let rx_max = (width * 0.5 - OUTER_PAD).max(16.0);
    let ry_max = (height * 0.5 - OUTER_PAD).max(16.0);

    let total_valid = valid.len();
    let mut placed: Vec<WordCloudPlacement> = Vec::with_capacity(total_valid);
    for (rank, (orig_idx, item)) in valid.into_iter().enumerate() {
        let base_fs = if w_span.abs() < 1e-9 {
            (min_f + max_f) * 0.55
        } else {
            let t = ((item.weight - min_w) / w_span).clamp(0.0, 1.0) as f32;
            let eased = 0.25 * t + 0.75 * t.sqrt();
            min_f + (max_f - min_f) * eased
        };

        let raw_color = item.color.unwrap_or_else(|| {
            if palette.is_empty() {
                Color::WHITE
            } else {
                palette[rank % palette.len()]
            }
        });
        let color = ensure_chart_aa_contrast(raw_color, bg, dark);

        let char_count = item.text.chars().filter(|c| !c.is_whitespace()).count();
        // NEVER stack Latin/ASCII/numeric/mixed words vertically; only pure CJK words may stack
        // when `Orthogonal` orientation is explicitly enabled.
        let prefer_vertical = matches!(rotation, WordCloudRotation::Orthogonal)
            && rank > 0
            && rank % 3 == 2
            && is_pure_cjk_word(&item.text)
            && (2..=5).contains(&char_count);

        let orient_order: &[bool] = if prefer_vertical {
            &[true, false]
        } else {
            &[false]
        };
        let size_candidates = if base_fs > min_f + 2.0 {
            vec![base_fs, (base_fs * 0.84).max(min_f)]
        } else {
            vec![base_fs]
        };

        'try_place: for fs in size_candidates {
            for &is_vertical in orient_order {
                let (bw, bh) = if is_vertical {
                    estimate_vertical_word_box(&item.text, fs)
                } else {
                    estimate_word_box(&item.text, fs)
                };
                if bw > width - OUTER_PAD * 2.0 || bh > height - OUTER_PAD * 2.0 {
                    continue;
                }
                let phase = (rank as f32) * 2.399_963;
                // Normalized elliptical Archimedean spiral matching the card's exact width/height ratio.
                let mut theta = 0.0_f32;
                for _step in 0..1800usize {
                    let frac = theta / 48.0;
                    if frac > 1.05 {
                        break;
                    }
                    let ang = theta + phase;
                    let px = cx + frac * rx_max * ang.cos() - bw * 0.5;
                    let py = cy + frac * ry_max * ang.sin() - bh * 0.5;
                    if px >= OUTER_PAD
                        && py >= OUTER_PAD
                        && px + bw <= width - OUTER_PAD
                        && py + bh <= height - OUTER_PAD
                        && box_in_mask(mask, px, py, bw, bh, width, height)
                    {
                        let collides = placed
                            .iter()
                            .any(|p| boxes_overlap([px, py, bw, bh], [p.x, p.y, p.w, p.h], BOX_GAP));
                        if !collides {
                            placed.push(WordCloudPlacement {
                                index: orig_idx,
                                text: item.text.clone(),
                                weight: item.weight,
                                font_size: fs,
                                x: px,
                                y: py,
                                w: bw,
                                h: bh,
                                color,
                                rank: rank + 1,
                                is_vertical,
                            });
                            break 'try_place;
                        }
                    }
                    let dt = (0.28 / (frac * 3.0 + 0.65)).clamp(0.055, 0.34);
                    theta += dt;
                }
            }
        }
    }
    placed
}

/// Interactive deterministic Word Cloud (`@ant-design/plots` `WordCloud`). Strict `0-FPS` idle.
pub struct WordCloudChart {
    key: String,
    title: Option<String>,
    items: Vec<WordCloudItem>,
    height: f32,
    min_font_size: f32,
    max_font_size: f32,
    rotation: Option<WordCloudRotation>,
    default_rotation: WordCloudRotation,
    show_rotation_toggle: bool,
    mask: Option<WordCloudMask>,
    default_mask: WordCloudMask,
    show_mask_toggle: bool,
    unit: String,
    decimals: usize,
    interaction: ChartInteraction,
    animate: ChartAnimate,
    replay_token: u64,
    on_select: Option<WordCloudSelectFn>,
    parts: PartModifiers<WordCloudPart>,
}

impl WordCloudChart {
    pub fn new(key: impl Into<String>, items: Vec<WordCloudItem>) -> Self {
        Self {
            key: key.into(),
            title: None,
            items,
            height: 280.0,
            min_font_size: DEFAULT_MIN_FONT,
            max_font_size: DEFAULT_MAX_FONT,
            rotation: None,
            default_rotation: WordCloudRotation::Horizontal,
            show_rotation_toggle: false,
            mask: None,
            default_mask: WordCloudMask::None,
            show_mask_toggle: false,
            unit: String::new(),
            decimals: 0,
            interaction: ChartInteraction::default().element_select(true),
            animate: ChartAnimate::zoom_in(),
            replay_token: 0,
            on_select: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(160.0);
        self
    }

    pub fn min_font_size(mut self, size: f32) -> Self {
        self.min_font_size = size.clamp(10.0, 22.0);
        self
    }

    pub fn max_font_size(mut self, size: f32) -> Self {
        self.max_font_size = size.clamp(14.0, 42.0);
        self
    }

    pub fn rotation(mut self, rotation: WordCloudRotation) -> Self {
        self.rotation = Some(rotation);
        self
    }

    pub fn default_rotation(mut self, rotation: WordCloudRotation) -> Self {
        self.default_rotation = rotation;
        self
    }

    pub fn show_rotation_toggle(mut self, show: bool) -> Self {
        self.show_rotation_toggle = show;
        self
    }

    pub fn mask(mut self, mask: WordCloudMask) -> Self {
        self.mask = Some(mask);
        self
    }

    pub fn default_mask(mut self, mask: WordCloudMask) -> Self {
        self.default_mask = mask;
        self
    }

    pub fn show_mask_toggle(mut self, show: bool) -> Self {
        self.show_mask_toggle = show;
        self
    }

    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = unit.into();
        self
    }

    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals.min(2);
        self
    }

    pub fn interaction(mut self, interaction: ChartInteraction) -> Self {
        self.interaction = interaction;
        self
    }

    pub fn element_select(mut self, enabled: bool) -> Self {
        self.interaction.element_select = enabled;
        self
    }

    pub fn element_highlight(mut self, enabled: bool) -> Self {
        self.interaction = self.interaction.element_highlight(enabled);
        self
    }

    pub fn highlight_mode(mut self, mode: HighlightMode) -> Self {
        self.interaction = self.interaction.highlight_mode(mode);
        self
    }

    pub fn animate(mut self, animate: ChartAnimate) -> Self {
        self.animate = animate;
        self
    }

    pub fn replay_token(mut self, token: u64) -> Self {
        self.replay_token = token;
        self
    }

    pub fn on_select<S: 'static>(
        mut self,
        f: impl Fn(&mut S, WordCloudSelectEvent, &mut Tx) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(move |sa, ev, tx| {
            f(sa.downcast::<S>(), ev, tx);
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<WordCloudPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
        let palette = chart_palette_10(theme);
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let ui = store
            .get::<WordCloudUiState>(&scope, &self.key)
            .unwrap_or_default();
        let enter = chart_enter_progress(cx, &self.key, self.animate, self.replay_token);
        let hl_mode = self.interaction.effective_highlight();
        let state_style = self.interaction.state_style;
        let enable_select = self.interaction.element_select;

        let ctrl_rot = self.rotation.is_some();
        let active_rot = self
            .rotation
            .unwrap_or_else(|| ui.rotation_override.unwrap_or(self.default_rotation));
        let ctrl_mask = self.mask.is_some();
        let active_mask = self
            .mask
            .unwrap_or_else(|| ui.mask_override.unwrap_or(self.default_mask));

        let bg = chart_surface(theme);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);
        let text_fg = ensure_chart_aa_contrast(theme.color_text, bg, theme.dark);

        let plot_h = self.height;
        let plot_w = if ui.measured_w > 120.0 {
            ui.measured_w
        } else {
            520.0
        };
        let min_f = self.min_font_size;
        let max_f = self.max_font_size.max(min_f);
        let placements = compute_word_cloud_layout_with_mask(
            &self.items,
            plot_w,
            plot_h,
            [min_f, max_f],
            active_rot,
            active_mask,
            &palette,
            bg,
            theme.dark,
        );

        let mut header = row()
            .w_full()
            .min_w(0.0)
            .justify_between()
            .center_y()
            .flex_wrap()
            .gap(8.0);
        if let Some(t) = &self.title {
            header = header.child(
                text(t.clone())
                    .font(theme.font_strong())
                    .color(text_fg)
                    .truncate(),
            );
        }
        let mut right = row().gap(6.0).flex_wrap().center_y();
        if self.show_rotation_toggle {
            for (mode, lbl) in [
                (WordCloudRotation::Horizontal, if is_zh { "水平" } else { "Horizontal" }),
                (WordCloudRotation::Orthogonal, if is_zh { "正交 0/90°" } else { "Orthogonal" }),
            ] {
                let (st_r, sc_r, k_r) = (store.clone(), scope.clone(), self.key.clone());
                right = right.child(build_chip_button(
                    format!("{}/rot-{mode:?}", self.key),
                    lbl,
                    active_rot == mode,
                    theme,
                    TxHandler::from_erased(move |_, _| {
                        if !ctrl_rot {
                            st_r.update(&sc_r, &k_r, WordCloudUiState::default, |u| {
                                u.rotation_override = Some(mode);
                            });
                        }
                    }),
                ));
            }
        }
        if self.show_mask_toggle {
            for (m, lbl) in [
                (WordCloudMask::None, if is_zh { "自由" } else { "None" }),
                (WordCloudMask::Circle, if is_zh { "圆形" } else { "Circle" }),
                (WordCloudMask::Diamond, if is_zh { "菱形" } else { "Diamond" }),
                (WordCloudMask::Heart, if is_zh { "心形" } else { "Heart" }),
                (WordCloudMask::Cloud, if is_zh { "云朵" } else { "Cloud" }),
            ] {
                let (st_m, sc_m, k_m) = (store.clone(), scope.clone(), self.key.clone());
                right = right.child(build_chip_button(
                    format!("{}/mask-{m:?}", self.key),
                    lbl,
                    active_mask == m,
                    theme,
                    TxHandler::from_erased(move |_, _| {
                        if !ctrl_mask {
                            st_m.update(&sc_m, &k_m, WordCloudUiState::default, |u| {
                                u.mask_override = Some(m);
                            });
                        }
                    }),
                ));
            }
        }
        if !placements.is_empty() {
            right = right.child(
                text(if is_zh {
                    format!("{} 个词条", placements.len())
                } else {
                    format!("{} terms", placements.len())
                })
                .font(theme.font_tabular(11.0).lh(14.0))
                .color(sec_fg)
                .truncate(),
            );
        }
        header = header.child(right);
        let header = self.parts.apply_part(WordCloudPart::Header, header, theme);

        let (st_esc_r, sc_esc_r, k_esc_r) = (store.clone(), scope.clone(), self.key.clone());
        let mut root = col()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .padding(14.0)
            .gap(8.0)
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary)
            .on_escape_handler(TxHandler::from_erased(move |_, _| {
                st_esc_r.update(&sc_esc_r, &k_esc_r, WordCloudUiState::default, |u| {
                    u.selected_idx = None;
                    u.hovered_idx = None;
                });
            }))
            .child(header);

        if placements.is_empty() {
            let empty = el()
                .key(format!("{}/empty", self.key))
                .w_full()
                .h(plot_h)
                .center()
                .child(
                    text(if is_zh { "暂无数据" } else { "No data" })
                        .font(TextStyle::new(12.0, 500.0).lh(16.0))
                        .color(sec_fg),
                );
            root = root.child(self.parts.apply_part(WordCloudPart::Plot, empty, theme));
            return self.parts.apply_root(root, theme);
        }

        let total_weight: f64 = self
            .items
            .iter()
            .filter(|i| i.weight.is_finite() && i.weight > 0.0)
            .map(|i| i.weight)
            .sum::<f64>()
            .max(1e-9);
        let active_idx = ui.hovered_idx.or(ui.selected_idx);

        let draw_box = active_idx.and_then(|idx| {
            placements
                .iter()
                .find(|p| p.index == idx)
                .map(|p| ([p.x, p.y, p.w, p.h], p.color, ui.selected_idx == Some(idx)))
        });
        let is_dark = theme.dark;
        let bg_canvas = canvas_with(move |_sz: [f32; 2], _sc: f32| {
            let mut sh = Shape::with_capacity(6);
            if let Some(([x, y, w, h], c, is_sel)) = draw_box {
                let tint = Color {
                    a: 1.0,
                    ..mix(c, bg, if is_dark { 0.24 } else { 0.12 })
                };
                sh = sh.rounded_rect([x, y, w, h], 6.0, tint);
                if is_sel {
                    sh = sh.stroke_with(
                        vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h]],
                        true,
                        1.4,
                        LineCap::Round,
                        c,
                    );
                }
            }
            sh
        })
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert();

        let (st_lay, sc_lay, k_lay) = (store.clone(), scope.clone(), self.key.clone());
        let (st_mv, sc_mv, k_mv) = (store.clone(), scope.clone(), self.key.clone());
        let (st_ex, sc_ex, k_ex) = (store.clone(), scope.clone(), self.key.clone());
        let (st_esc, sc_esc, k_esc) = (store.clone(), scope.clone(), self.key.clone());
        let mv_boxes: Vec<(usize, [f32; 4])> = placements
            .iter()
            .map(|p| (p.index, [p.x, p.y, p.w, p.h]))
            .collect();
        let mut plot = el()
            .key(format!("{}/plot", self.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .clip_rounded(0.0)
            .role("group")
            .label(self.title.clone().unwrap_or_else(|| {
                if is_zh { "词云图" } else { "Word Cloud" }.into()
            }))
            .on_escape_handler(TxHandler::from_erased(move |_, _| {
                st_esc.update(&sc_esc, &k_esc, WordCloudUiState::default, |u| {
                    u.selected_idx = None;
                    u.hovered_idx = None;
                });
            }))
            .on_pointer_move_local_handler(PointerHandler::from_erased(
                move |_, ev: PointerEvent, _| {
                    let hit = mv_boxes
                        .iter()
                        .find(|&&(_, [x, y, w, h])| {
                            ev.x >= x - 2.0 && ev.x <= x + w + 2.0 && ev.y >= y - 2.0 && ev.y <= y + h + 2.0
                        })
                        .map(|&(idx, _)| idx);
                    if let Some(idx) = hit {
                        let cur = st_mv
                            .get::<WordCloudUiState>(&sc_mv, &k_mv)
                            .unwrap_or_default()
                            .hovered_idx;
                        if cur != Some(idx) {
                            st_mv.update(&sc_mv, &k_mv, WordCloudUiState::default, |u| {
                                u.hovered_idx = Some(idx);
                            });
                        }
                    }
                },
            ))
            .on_hover_change_any(move |inside, _| {
                if !inside {
                    let cur = st_ex
                        .get::<WordCloudUiState>(&sc_ex, &k_ex)
                        .unwrap_or_default()
                        .hovered_idx;
                    if cur.is_some() {
                        st_ex.update(&sc_ex, &k_ex, WordCloudUiState::default, |u| {
                            u.hovered_idx = None;
                        });
                    }
                }
            })
            .on_layout_any(move |rect, _| {
                let prev = st_lay
                    .get::<WordCloudUiState>(&sc_lay, &k_lay)
                    .unwrap_or_default()
                    .measured_w;
                if rect[2] > 120.0 && (rect[2] - prev).abs() > 1.5 {
                    st_lay.update(&sc_lay, &k_lay, WordCloudUiState::default, |u| {
                        u.measured_w = rect[2];
                    });
                }
            });
        let mut words_stage = el()
            .key(format!("{}/words-stage", self.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .child(bg_canvas);

        for p in &placements {
            let idx = p.index;
            let is_hov = ui.hovered_idx == Some(idx);
            let is_sel = ui.selected_idx == Some(idx);
            let is_active = is_hov || is_sel;
            let tok = resolve_state_token(
                is_sel,
                ui.selected_idx.is_some(),
                is_hov,
                ui.hovered_idx.is_some(),
                hl_mode,
            );
            let word_op = tok.opacity(&state_style);
            let (st_h, sc_h, k_h) = (store.clone(), scope.clone(), self.key.clone());
            let (st_p, sc_p, k_p) = (store.clone(), scope.clone(), self.key.clone());
            let on_sel_cb = self.on_select.clone();
            let ev_text = p.text.clone();
            let ev_weight = p.weight;
            let ev_rank = p.rank;
            let ev_vert = p.is_vertical;
            let weight_num = if is_active || p.rank <= 3 {
                700.0
            } else if p.rank <= (placements.len() / 2).max(4) {
                600.0
            } else {
                500.0
            };

            let label_el = if p.is_vertical {
                let glyph_h = (p.font_size * 1.02).ceil();
                col()
                    .items_center()
                    .justify_center()
                    .children(p.text.chars().filter(|c| !c.is_whitespace()).map(|ch| {
                        text(ch.to_string())
                            .font(TextStyle::new(p.font_size, weight_num).lh(glyph_h))
                            .color(p.color)
                    }))
            } else {
                col().center().child(
                    text(p.text.clone())
                        .font(TextStyle::new(p.font_size, weight_num).lh((p.font_size * 1.18).ceil()))
                        .color(p.color)
                        .truncate(),
                )
            };

            let word_el = el()
                .key(format!("{}/w-{idx}", self.key))
                .role("button")
                .label(format!(
                    "{} ({}{}, #{})",
                    p.text,
                    format_chart_number(p.weight, self.decimals),
                    self.unit,
                    p.rank
                ))
                .w(p.w)
                .h(p.h)
                .pin(Some(p.x), Some(p.y), None, None)
                .center()
                .cursor(Cursor::Pointer)
                .focusable(true)
                .keyboard_focus_only()
                .press_on_return()
                .opacity(word_op)
                .on_hover_change_any(move |inside, _| {
                    if inside {
                        let cur = st_h
                            .get::<WordCloudUiState>(&sc_h, &k_h)
                            .unwrap_or_default()
                            .hovered_idx;
                        if cur != Some(idx) {
                            st_h.update(&sc_h, &k_h, WordCloudUiState::default, |u| {
                                u.hovered_idx = Some(idx);
                            });
                        }
                    }
                })
                .on_press(TxHandler::from_erased(move |sa, tx| {
                    if !enable_select {
                        return;
                    }
                    st_p.update(&sc_p, &k_p, WordCloudUiState::default, |u| {
                        u.selected_idx = if u.selected_idx == Some(idx) {
                            None
                        } else {
                            Some(idx)
                        };
                    });
                    if let Some(cb) = &on_sel_cb {
                        cb(
                            sa,
                            WordCloudSelectEvent {
                                index: idx,
                                text: ev_text.clone(),
                                weight: ev_weight,
                                rank: ev_rank,
                                is_vertical: ev_vert,
                            },
                            tx,
                        );
                    }
                }))
                .child(label_el);
            words_stage = words_stage.child(word_el);
        }

        // Apply finite enter animation WITHOUT `.inert()` so word buttons remain fully clickable.
        if enter.is_active()
            && let Some(tw) = enter.progress_tween()
        {
            words_stage = match enter.enter_type() {
                AnimateType::ZoomIn | AnimateType::SectorIn | AnimateType::WaveIn => {
                    if let Some(stw) =
                        enter.sync_rotation_tween(cx, &format!("{}/enter-scale", self.key), 0.84, 1.0)
                    {
                        words_stage.origin(0.5, 0.5).live_scale(&stw).live_opacity(tw)
                    } else {
                        words_stage.live_opacity(tw)
                    }
                }
                AnimateType::None => words_stage,
                _ => words_stage.live_opacity(tw),
            };
        }
        plot = plot.child(words_stage);

        let tip_content = active_idx
            .and_then(|aidx| placements.iter().find(|x| x.index == aidx))
            .map(|p| {
                let share = (p.weight / total_weight * 100.0).clamp(0.0, 100.0);
                let mut rows = vec![
                    ChartTooltipRow::new(
                        if is_zh { "权重" } else { "Weight" },
                        format!("{}{}", format_chart_number(p.weight, self.decimals), self.unit),
                        Some(p.color),
                    ),
                    ChartTooltipRow::new(
                        if is_zh { "占比" } else { "Share" },
                        format!("{share:.1}%"),
                        None,
                    ),
                    ChartTooltipRow::new(
                        if is_zh { "排名" } else { "Rank" },
                        format!("#{}", p.rank),
                        None,
                    ),
                ];
                if let Some(cat) = self.items.get(p.index).and_then(|i| i.category.as_ref()) {
                    rows.push(ChartTooltipRow::new(
                        if is_zh { "分类" } else { "Category" },
                        cat.clone(),
                        None,
                    ));
                }
                (p.text.clone(), rows, [p.x + p.w * 0.5, p.y + p.h * 0.5])
            });
        let tip = self.parts.apply_part(
            WordCloudPart::Tooltip,
            render_gliding_tooltip_placed(cx, &self.key, tip_content, [plot_w, plot_h]),
            theme,
        );
        let plot = self.parts.apply_part(WordCloudPart::Plot, plot, theme);
        let plot_wrap = el()
            .key(format!("{}/plot-wrap", self.key))
            .w_full()
            .min_w(0.0)
            .h(plot_h)
            .child(plot)
            .child(tip);
        root = root.child(plot_wrap);
        self.parts.apply_root(root, theme)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use antd_tokens::theme::AntTheme;

    fn assert_strictly_valid(placements: &[WordCloudPlacement], w: f32, h: f32) {
        for p in placements {
            assert!(p.x.is_finite() && p.y.is_finite() && p.w.is_finite() && p.h.is_finite());
            assert!(p.x >= -0.01 && p.y >= -0.01);
            assert!(p.x + p.w <= w + 0.01 && p.y + p.h <= h + 0.01);
        }
        for i in 0..placements.len() {
            for j in (i + 1)..placements.len() {
                let a = &placements[i];
                let b = &placements[j];
                let overlap = boxes_overlap([a.x, a.y, a.w, a.h], [b.x, b.y, b.w, b.h], 0.0);
                assert!(
                    !overlap,
                    "overlap between '{}' ({:?}) and '{}' ({:?})",
                    a.text,
                    (a.x, a.y, a.w, a.h),
                    b.text,
                    (b.x, b.y, b.w, b.h)
                );
            }
        }
    }

    #[test]
    fn mixed_cjk_latin_layout_has_zero_overlaps_and_is_deterministic() {
        let items = vec![
            WordCloudItem::new("Ant Design Rune", 98.0),
            WordCloudItem::new("WGSL 着色器", 84.0),
            WordCloudItem::new("零开销抽象", 76.0),
            WordCloudItem::new("VirtualDataGrid", 68.0),
            WordCloudItem::new("无障碍 A11y", 60.0),
            WordCloudItem::new("DX12 渲染", 55.0),
            WordCloudItem::new("双语 i18n", 48.0),
            WordCloudItem::new("Rust 2024", 44.0),
            WordCloudItem::new("CirclePacking", 36.0),
            WordCloudItem::new("0-FPS 静止", 32.0),
            WordCloudItem::new("词云布局", 24.0),
            WordCloudItem::new("Gauge", 18.0),
        ];
        let theme = AntTheme::light();
        let pal = chart_palette_10(&theme);
        let bg = chart_surface(&theme);
        let p1 = compute_word_cloud_layout(&items, 520.0, 280.0, [11.0, 32.0], &pal, bg, false);
        let p2 = compute_word_cloud_layout(&items, 520.0, 280.0, [11.0, 32.0], &pal, bg, false);
        assert_eq!(p1.len(), p2.len());
        assert!(p1.len() >= 10);
        assert_strictly_valid(&p1, 520.0, 280.0);
        for pair in p1.windows(2) {
            assert!(pair[0].weight >= pair[1].weight);
            assert_eq!(pair[0].rank + 1, pair[1].rank);
        }
        let (cw, _) = estimate_word_box("数据图表", 16.0);
        let (lw, _) = estimate_word_box("data", 16.0);
        assert!(cw > lw);
    }

    #[test]
    fn orthogonal_rotation_places_vertical_words_without_overlap() {
        let items = vec![
            WordCloudItem::new("Ant Rune", 98.0),
            WordCloudItem::new("WGSL", 88.0),
            WordCloudItem::new("零开销", 76.0),
            WordCloudItem::new("DataGrid", 68.0),
            WordCloudItem::new("DX12", 62.0),
            WordCloudItem::new("无障碍", 58.0),
            WordCloudItem::new("Rust", 52.0),
            WordCloudItem::new("双语", 48.0),
            WordCloudItem::new("词云", 40.0),
            WordCloudItem::new("Gauge", 36.0),
            WordCloudItem::new("Venn", 30.0),
            WordCloudItem::new("0-FPS 静止", 26.0),
            WordCloudItem::new("图表", 24.0),
        ];
        let theme = AntTheme::light();
        let pal = chart_palette_10(&theme);
        let bg = chart_surface(&theme);
        let p1 = compute_word_cloud_layout_with_rotation(
            &items,
            560.0,
            320.0,
            [11.0, 30.0],
            WordCloudRotation::Orthogonal,
            &pal,
            bg,
            false,
        );
        let p2 = compute_word_cloud_layout_with_rotation(
            &items,
            560.0,
            320.0,
            [11.0, 30.0],
            WordCloudRotation::Orthogonal,
            &pal,
            bg,
            false,
        );
        assert_eq!(p1.len(), p2.len());
        assert!(p1.iter().any(|p| p.is_vertical), "Orthogonal must place >= 1 pure CJK vertical word");
        assert!(p1.iter().any(|p| !p.is_vertical), "Orthogonal must keep horizontal hero words");
        for p in &p1 {
            if p.is_vertical {
                assert!(
                    is_pure_cjk_word(&p.text),
                    "Latin/mixed word '{}' must NEVER stack vertically",
                    p.text
                );
            }
        }
        assert_strictly_valid(&p1, 560.0, 320.0);
    }

    #[test]
    fn builds_edge_cases_light_dark() {
        for theme in [AntTheme::light(), AntTheme::dark()] {
            let cx = UiCtx::standalone(&theme);
            let _ = WordCloudChart::new("wc-empty", vec![]).build(&cx);
            let _ = WordCloudChart::new(
                "wc-bad",
                vec![
                    WordCloudItem::new("", 10.0),
                    WordCloudItem::new("Zero", 0.0),
                    WordCloudItem::new("Neg", -5.0),
                    WordCloudItem::new("NaN", f64::NAN),
                ],
            )
            .build(&cx);
            let _ = WordCloudChart::new("wc-orth", vec![WordCloudItem::new("Single", 42.0)])
                .default_rotation(WordCloudRotation::Orthogonal)
                .show_rotation_toggle(true)
                .build(&cx);
        }
    }

    #[test]
    fn silhouette_masks_reject_outside_corners_and_stay_non_overlapping() {
        assert!(point_in_word_cloud_mask(WordCloudMask::Circle, 0.0, 0.0));
        assert!(!point_in_word_cloud_mask(WordCloudMask::Circle, 0.9, 0.9));
        assert!(point_in_word_cloud_mask(WordCloudMask::Diamond, 0.4, 0.4));
        assert!(!point_in_word_cloud_mask(WordCloudMask::Diamond, 0.65, 0.65));
        assert!(point_in_word_cloud_mask(WordCloudMask::Heart, 0.0, 0.0));
        assert!(!point_in_word_cloud_mask(WordCloudMask::Heart, 0.95, 0.95));
        assert!(point_in_word_cloud_mask(WordCloudMask::Cloud, 0.0, 0.0));
        assert!(!point_in_word_cloud_mask(WordCloudMask::Cloud, 0.98, -0.98));

        let items = vec![
            WordCloudItem::new("Rune", 100.0),
            WordCloudItem::new("WGSL", 80.0),
            WordCloudItem::new("DX12", 70.0),
            WordCloudItem::new("Chart", 60.0),
            WordCloudItem::new("Rust", 50.0),
            WordCloudItem::new("Plot", 40.0),
        ];
        let theme = AntTheme::light();
        let pal = chart_palette_10(&theme);
        let bg = chart_surface(&theme);
        for mask in [
            WordCloudMask::Circle,
            WordCloudMask::Diamond,
            WordCloudMask::Heart,
            WordCloudMask::Cloud,
        ] {
            let p = compute_word_cloud_layout_with_mask(
                &items,
                520.0,
                300.0,
                [11.0, 28.0],
                WordCloudRotation::Horizontal,
                mask,
                &pal,
                bg,
                false,
            );
            assert!(!p.is_empty(), "mask {mask:?} should place words");
            assert_strictly_valid(&p, 520.0, 300.0);
        }
    }
}
