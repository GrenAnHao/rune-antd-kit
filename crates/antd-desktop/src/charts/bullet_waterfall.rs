//! [`BulletChart`] (qualitative background bands + actual bar + target tick mark) and
//! [`WaterfallChart`] (auto-accumulating start/delta/total bars with dashed connector lines).
//! Strict `0-FPS` idle.

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use rune::{Color, El, LineCap, PointerEvent, PointerHandler, Shape, TextStyle, col, el, row, text};

use super::common::{
    ChartTooltipRow, build_tooltip_card, paint_dashed_segment, place_tooltip_x,
};
use super::theme::{
    chart_palette_10, chart_recessed, chart_surface, compute_nice_bounds, ensure_chart_aa_contrast,
    format_chart_number,
};
use crate::locale::DesktopLocale;

/// One qualitative range band inside [`BulletItem`].
#[derive(Clone, Debug)]
pub struct BulletRange {
    pub label: String,
    pub max: f64,
    pub color: Option<Color>,
}

impl BulletRange {
    pub fn new(label: impl Into<String>, max: f64) -> Self {
        Self {
            label: label.into(),
            max: max.max(0.0),
            color: None,
        }
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

/// One metric row displayed in [`BulletChart`].
#[derive(Clone, Debug)]
pub struct BulletItem {
    pub label: String,
    pub actual: f64,
    pub target: f64,
    pub ranges: Vec<BulletRange>,
    pub color: Option<Color>,
}

impl BulletItem {
    pub fn new(
        label: impl Into<String>,
        actual: f64,
        target: f64,
        ranges: Vec<BulletRange>,
    ) -> Self {
        Self {
            label: label.into(),
            actual: actual.max(0.0),
            target: target.max(0.0),
            ranges,
            color: None,
        }
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct BulletUiState {
    hover_idx: Option<usize>,
}

/// Semantic sub-parts exposed by [`BulletChart`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BulletPart {
    Root,
    Header,
    Rows,
    Tooltip,
}

/// Multi-row bullet chart (`@ant-design/plots` `Bullet`).
pub struct BulletChart {
    key: String,
    title: Option<String>,
    items: Vec<BulletItem>,
    unit: String,
    decimals: usize,
    row_height: f32,
    parts: PartModifiers<BulletPart>,
}

impl BulletChart {
    pub fn new(key: impl Into<String>, items: Vec<BulletItem>) -> Self {
        Self {
            key: key.into(),
            title: None,
            items,
            unit: String::new(),
            decimals: 0,
            row_height: 30.0,
            parts: PartModifiers::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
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

    pub fn row_height(mut self, height: f32) -> Self {
        self.row_height = height.clamp(22.0, 48.0);
        self
    }

    pub fn parts(mut self, parts: PartModifiers<BulletPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().charts;
        let palette = chart_palette_10(theme);
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let ui = store
            .get::<BulletUiState>(&scope, &self.key)
            .unwrap_or_default();
        let bg = chart_surface(theme);
        let rec = chart_recessed(theme);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);

        let default_band_colors = if theme.dark {
            [theme.error.base.alpha(0.32), theme.warning.base.alpha(0.30), theme.success.base.alpha(0.28)]
        } else {
            [theme.error.base.alpha(0.18), theme.warning.base.alpha(0.20), theme.success.base.alpha(0.18)]
        };

        let mut rows_col = col().w_full().min_w(0.0).gap(10.0);
        for (idx, item) in self.items.iter().enumerate() {
            let max_v = item
                .ranges
                .iter()
                .map(|r| r.max)
                .fold(item.actual.max(item.target), f64::max)
                .max(1.0);
            let is_hov = ui.hover_idx == Some(idx);
            let st_h = store.clone();
            let sc_h = scope.clone();
            let k_h = self.key.clone();

            let bar_w_max = 100.0_f32;
            let mut sh = Shape::with_capacity(item.ranges.len() + 4).view_box(bar_w_max, self.row_height);
            let mut prev = 0.0_f64;
            for (bi, band) in item.ranges.iter().enumerate() {
                let x0 = (prev / max_v).clamp(0.0, 1.0) as f32 * bar_w_max;
                let x1 = (band.max / max_v).clamp(0.0, 1.0) as f32 * bar_w_max;
                prev = band.max;
                let bc = band
                    .color
                    .unwrap_or(default_band_colors[bi % default_band_colors.len()]);
                sh = sh.fill(
                    vec![[x0, 2.0], [x1, 2.0], [x1, self.row_height - 2.0], [x0, self.row_height - 2.0]],
                    bc,
                );
            }
            let act_w = (item.actual / max_v).clamp(0.0, 1.0) as f32 * bar_w_max;
            let act_c = item.color.unwrap_or(palette[0]);
            sh = sh.rounded_rect([0.0, self.row_height * 0.28, act_w, self.row_height * 0.44], 2.0, act_c);
            let tgt_x = (item.target / max_v).clamp(0.0, 1.0) as f32 * bar_w_max;
            sh = sh.segment(
                [tgt_x, 3.0],
                [tgt_x, self.row_height - 3.0],
                2.0,
                LineCap::Butt,
                theme.color_text,
            );

            let r_el = row()
                .key(format!("{}/row-{idx}", self.key))
                .w_full()
                .min_w(0.0)
                .gap(10.0)
                .center_y()
                .px(4.0)
                .py(2.0)
                .radius(4.0)
                .fill(if is_hov { rec } else { Color::TRANSPARENT })
                .on_hover_change_any(move |inside, _| {
                    let cur = st_h
                        .get::<BulletUiState>(&sc_h, &k_h)
                        .unwrap_or_default()
                        .hover_idx;
                    if inside && cur != Some(idx) {
                        st_h.update(&sc_h, &k_h, BulletUiState::default, |u| u.hover_idx = Some(idx));
                    } else if !inside && cur == Some(idx) {
                        st_h.update(&sc_h, &k_h, BulletUiState::default, |u| u.hover_idx = None);
                    }
                })
                .child(
                    text(item.label.clone())
                        .w(88.0)
                        .shrink_by(0.0)
                        .font(TextStyle::new(11.5, 500.0).lh(15.0))
                        .color(theme.color_text)
                        .truncate(),
                )
                .child(
                    el().grow(1.0)
                        .min_w(120.0)
                        .h(self.row_height)
                        .radius(3.0)
                        .fill(rec)
                        .clip_x()
                        .child(
                            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                                .inert()
                                .shape(sh),
                        ),
                )
                .child(
                    text(format!(
                        "{}{} / {}{}",
                        format_chart_number(item.actual, self.decimals),
                        self.unit,
                        format_chart_number(item.target, self.decimals),
                        self.unit
                    ))
                    .w(92.0)
                    .shrink_by(0.0)
                    .font(theme.font_tabular(10.5).lh(14.0))
                    .color(sec_fg)
                    .truncate(),
                );
            rows_col = rows_col.child(r_el);
        }

        let mut root = col()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .padding(14.0)
            .gap(10.0)
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary);

        if let Some(t) = self.title {
            let hdr = row().w_full().justify_between().center_y().child(
                text(t).font(theme.font_strong()).color(theme.color_text).truncate(),
            ).child(
                text(format!("▮ {}   │ {}", loc.actual, loc.target))
                    .font(theme.font_tabular(10.5).lh(13.0))
                    .color(sec_fg),
            );
            root = root.child(self.parts.apply_part(BulletPart::Header, hdr, theme));
        }

        root = root.child(self.parts.apply_part(BulletPart::Rows, rows_col, theme));

        if let Some(hi) = ui.hover_idx
            && let Some(item) = self.items.get(hi)
        {
            let tip = build_tooltip_card(
                format!("{}/tooltip", self.key),
                item.label.clone(),
                vec![
                    ChartTooltipRow::new(
                        loc.actual.clone(),
                        format!("{}{}", format_chart_number(item.actual, self.decimals), self.unit),
                        Some(item.color.unwrap_or(palette[0])),
                    ),
                    ChartTooltipRow::new(
                        loc.target.clone(),
                        format!("{}{}", format_chart_number(item.target, self.decimals), self.unit),
                        None,
                    ),
                ],
                theme,
            );
            let tip = self.parts.apply_part(BulletPart::Tooltip, tip, theme);
            root = root.child(tip);
        }

        self.parts.apply_root(root, theme)
    }
}

/// Role of one bar inside [`WaterfallChart`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum WaterfallItemKind {
    Start,
    #[default]
    Delta,
    Total,
}

/// One bar entry inside [`WaterfallChart`].
#[derive(Clone, Debug)]
pub struct WaterfallItem {
    pub label: String,
    pub value: f64,
    pub kind: WaterfallItemKind,
}

impl WaterfallItem {
    pub fn start(label: impl Into<String>, value: f64) -> Self {
        Self {
            label: label.into(),
            value,
            kind: WaterfallItemKind::Start,
        }
    }

    pub fn delta(label: impl Into<String>, value: f64) -> Self {
        Self {
            label: label.into(),
            value,
            kind: WaterfallItemKind::Delta,
        }
    }

    pub fn total(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: 0.0,
            kind: WaterfallItemKind::Total,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct WaterfallUiState {
    hover_idx: Option<usize>,
    measured_w: f32,
}

impl Default for WaterfallUiState {
    fn default() -> Self {
        Self {
            hover_idx: None,
            measured_w: 520.0,
        }
    }
}

/// Semantic sub-parts exposed by [`WaterfallChart`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WaterfallPart {
    Root,
    Header,
    Plot,
    Tooltip,
}

/// Auto-accumulating waterfall chart (`@ant-design/plots` `Waterfall`) with dashed connector lines.
pub struct WaterfallChart {
    key: String,
    title: Option<String>,
    items: Vec<WaterfallItem>,
    height: f32,
    unit: String,
    decimals: usize,
    parts: PartModifiers<WaterfallPart>,
}

impl WaterfallChart {
    pub fn new(key: impl Into<String>, items: Vec<WaterfallItem>) -> Self {
        Self {
            key: key.into(),
            title: None,
            items,
            height: 230.0,
            unit: String::new(),
            decimals: 0,
            parts: PartModifiers::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(140.0);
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

    pub fn parts(mut self, parts: PartModifiers<WaterfallPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().charts;
        let palette = chart_palette_10(theme);
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let ui = store
            .get::<WaterfallUiState>(&scope, &self.key)
            .unwrap_or_default();

        let bg = chart_surface(theme);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);

        let mut spans: Vec<(f64, f64, f64, WaterfallItemKind)> = Vec::with_capacity(self.items.len());
        let mut running = 0.0_f64;
        let mut d_min = 0.0_f64;
        let mut d_max = 0.0_f64;
        for item in &self.items {
            match item.kind {
                WaterfallItemKind::Start => {
                    spans.push((0.0, item.value, item.value, item.kind));
                    running = item.value;
                }
                WaterfallItemKind::Delta => {
                    let lo = running;
                    running += item.value;
                    spans.push((lo, running, item.value, item.kind));
                }
                WaterfallItemKind::Total => {
                    spans.push((0.0, running, running, item.kind));
                }
            }
            d_min = d_min.min(0.0).min(running);
            d_max = d_max.max(running);
        }
        let (y_lo, y_hi, y_step) = compute_nice_bounds(d_min, d_max.max(1.0), true, 4);
        let y_span = (y_hi - y_lo).max(1e-6);

        let plot_w = if ui.measured_w > 80.0 {
            ui.measured_w
        } else {
            520.0
        };
        let plot_h = self.height;
        let pad_top = 18.0_f32;
        let pad_bot = 8.0_f32;
        let inner_h = (plot_h - pad_top - pad_bot).max(24.0);
        let to_y = |v: f64| pad_top + inner_h * (1.0 - ((v - y_lo) / y_span).clamp(0.0, 1.0) as f32);

        let n = self.items.len().max(1);
        let slot_w = plot_w / n as f32;
        let bar_w = (slot_w * 0.54).clamp(12.0, 58.0);
        let hover_idx = ui.hover_idx.filter(|&i| i < self.items.len());

        let mut shape = Shape::with_capacity(n * 3 + 6).view_box(plot_w, plot_h);
        let mut gv = y_lo;
        let mut guard = 0usize;
        while gv <= y_hi + y_step * 0.01 && guard < 12 {
            let py = to_y(gv);
            shape = shape.segment(
                [0.0, py],
                [plot_w, py],
                1.0,
                LineCap::Butt,
                if gv == 0.0 { theme.color_border } else { theme.color_split },
            );
            gv += y_step;
            guard += 1;
        }

        let mut bar_labels: Vec<(f32, f32, String, Color)> = Vec::new();
        for (i, &(v0, v1, val, kind)) in spans.iter().enumerate() {
            let bx = i as f32 * slot_w + (slot_w - bar_w) * 0.5;
            let py0 = to_y(v0);
            let py1 = to_y(v1);
            let top = py0.min(py1);
            let bh = (py1 - py0).abs().max(2.0);
            let color = match kind {
                WaterfallItemKind::Start | WaterfallItemKind::Total => palette[0],
                WaterfallItemKind::Delta => {
                    if val >= 0.0 {
                        theme.success.base
                    } else {
                        theme.error.base
                    }
                }
            };
            let alpha = if hover_idx.is_some() && hover_idx != Some(i) {
                0.42
            } else {
                0.92
            };
            shape = shape.rounded_rect([bx, top, bar_w, bh], 3.0_f32.min(bh * 0.5), color.alpha(alpha));
            if i + 1 < spans.len() {
                let conn_y = to_y(v1);
                let nx = (i + 1) as f32 * slot_w + (slot_w - bar_w) * 0.5;
                shape = paint_dashed_segment(
                    shape,
                    [bx + bar_w, conn_y],
                    [nx, conn_y],
                    1.0,
                    [4.0, 3.0],
                    theme.color_text_tertiary.alpha(0.75),
                );
            }
            let prefix = if kind == WaterfallItemKind::Delta && val > 0.0 {
                "+"
            } else {
                ""
            };
            bar_labels.push((
                bx + bar_w * 0.5,
                (top - 15.0).max(1.0),
                format!("{prefix}{}", format_chart_number(val, self.decimals)),
                color,
            ));
        }

        let st_lay = store.clone();
        let sc_lay = scope.clone();
        let k_lay = self.key.clone();
        let st_mv = store.clone();
        let sc_mv = scope.clone();
        let k_mv = self.key.clone();
        let st_ex = store.clone();
        let sc_ex = scope.clone();
        let k_ex = self.key.clone();

        let mut plot_box = el()
            .key(format!("{}/plot", self.key))
            .grow(1.0)
            .min_w(120.0)
            .h(plot_h)
            .clip_x()
            .on_layout_any(move |rect, _| {
                let prev = st_lay
                    .get::<WaterfallUiState>(&sc_lay, &k_lay)
                    .unwrap_or_default()
                    .measured_w;
                if rect[2] > 80.0 && (rect[2] - prev).abs() > 1.5 {
                    st_lay.update(&sc_lay, &k_lay, WaterfallUiState::default, |u| {
                        u.measured_w = rect[2];
                    });
                }
            })
            .on_pointer_move_local_handler(PointerHandler::from_erased(
                move |_, ev: PointerEvent, _| {
                    if n == 0 {
                        return;
                    }
                    let idx = ((ev.x / ev.w.max(1.0)) * n as f32)
                        .floor()
                        .clamp(0.0, (n - 1) as f32) as usize;
                    let cur = st_mv
                        .get::<WaterfallUiState>(&sc_mv, &k_mv)
                        .unwrap_or_default()
                        .hover_idx;
                    if cur != Some(idx) {
                        st_mv.update(&sc_mv, &k_mv, WaterfallUiState::default, |u| {
                            u.hover_idx = Some(idx);
                        });
                    }
                },
            ))
            .on_hover_change_any(move |inside, _| {
                if !inside {
                    let cur = st_ex
                        .get::<WaterfallUiState>(&sc_ex, &k_ex)
                        .unwrap_or_default()
                        .hover_idx;
                    if cur.is_some() {
                        st_ex.update(&sc_ex, &k_ex, WaterfallUiState::default, |u| {
                            u.hover_idx = None;
                        });
                    }
                }
            })
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert()
                    .shape(shape),
            );

        let lbl_slots: Vec<El> = bar_labels
            .into_iter()
            .enumerate()
            .map(|(i, (_cx_l, ly, txt, c))| {
                col()
                    .key(format!("{}/lbl-{i}", self.key))
                    .grow(1.0)
                    .w(0.0)
                    .min_w(0.0)
                    .h_full()
                    .pt(ly)
                    .items_center()
                    .justify_start()
                    .inert()
                    .child(
                        text(txt)
                            .font(theme.font_tabular(9.5).lh(12.0))
                            .color(ensure_chart_aa_contrast(c, bg, theme.dark)),
                    )
            })
            .collect();
        plot_box = plot_box.child(
            row()
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .inert()
                .children(lbl_slots),
        );

        if let Some(hi) = hover_idx
            && let Some(item) = self.items.get(hi)
            && let Some(&(_, end_v, val, kind)) = spans.get(hi)
        {
            let c = match kind {
                WaterfallItemKind::Start | WaterfallItemKind::Total => palette[0],
                WaterfallItemKind::Delta => {
                    if val >= 0.0 {
                        theme.success.base
                    } else {
                        theme.error.base
                    }
                }
            };
            let tip = build_tooltip_card(
                format!("{}/tooltip", self.key),
                item.label.clone(),
                vec![
                    ChartTooltipRow::new(
                        loc.actual.clone(),
                        format!("{}{}", format_chart_number(val, self.decimals), self.unit),
                        Some(c),
                    ),
                    ChartTooltipRow::new(
                        loc.total.clone(),
                        format!("{}{}", format_chart_number(end_v, self.decimals), self.unit),
                        None,
                    ),
                ],
                theme,
            );
            let tx_px = place_tooltip_x((hi as f32 + 0.5) * slot_w, plot_w, 148.0);
            let tip = self.parts.apply_part(WaterfallPart::Tooltip, tip, theme);
            plot_box = plot_box.child(tip.pin(Some(tx_px), Some(8.0), None, None));
        }

        let plot_box = self.parts.apply_part(WaterfallPart::Plot, plot_box, theme);

        let mut y_col = col()
            .w(44.0)
            .h(plot_h)
            .pt(pad_top - 4.0)
            .pb(pad_bot - 2.0)
            .pr(6.0)
            .shrink_by(0.0)
            .justify_between()
            .items_end();
        let mut ticks = Vec::new();
        let mut cur = y_lo;
        guard = 0;
        while cur <= y_hi + y_step * 0.01 && guard < 12 {
            ticks.push(cur);
            cur += y_step;
            guard += 1;
        }
        for tv in ticks.into_iter().rev() {
            y_col = y_col.child(
                text(format_chart_number(tv, if y_step < 1.0 { 1 } else { 0 }))
                    .font(theme.font_tabular(10.0).lh(13.0))
                    .color(sec_fg),
            );
        }

        let x_cats = row().w_full().pl(44.0).children(self.items.iter().map(|it| {
            el().grow(1.0).min_w(0.0).center().child(
                text(it.label.clone())
                    .font(TextStyle::new(10.5, 400.0).lh(14.0))
                    .color(sec_fg)
                    .truncate(),
            )
        }));

        let mut root = col()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .padding(14.0)
            .gap(8.0)
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary);

        if let Some(t) = self.title {
            let hdr = row().w_full().justify_between().center_y().child(
                text(t).font(theme.font_strong()).color(theme.color_text).truncate(),
            );
            root = root.child(self.parts.apply_part(WaterfallPart::Header, hdr, theme));
        }

        root = root
            .child(row().w_full().min_w(0.0).child(y_col).child(plot_box))
            .child(x_cats);

        self.parts.apply_root(root, theme)
    }
}
