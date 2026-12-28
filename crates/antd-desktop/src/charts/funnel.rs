//! Conversion Funnel chart ([`FunnelChart`]) featuring trapezoid layers, share percentages,
//! **adjacent step conversion-rate arrows**, vertical/horizontal layout toggle, and hover tooltip.
//! Strict `0-FPS` idle.

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use rune::{Color, El, PointerEvent, PointerHandler, Shape, TxHandler, col, el, row, text};

use super::common::{ChartTooltipRow, build_chip_button, build_tooltip_card};
use super::theme::{
    chart_palette_10, best_contrast_ink, chart_recessed, chart_surface, ensure_chart_aa_contrast,
    format_chart_number,
};
use crate::locale::DesktopLocale;

/// Layout orientation for [`FunnelChart`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FunnelOrientation {
    #[default]
    Vertical,
    Horizontal,
}

/// One sequential conversion stage inside [`FunnelChart`].
#[derive(Clone, Debug)]
pub struct FunnelStage {
    pub label: String,
    pub value: f64,
    pub color: Option<Color>,
}

impl FunnelStage {
    pub fn new(label: impl Into<String>, value: f64) -> Self {
        Self {
            label: label.into(),
            value: value.max(0.0),
            color: None,
        }
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct FunnelUiState {
    orient_override: Option<FunnelOrientation>,
    hover_idx: Option<usize>,
}

/// Semantic sub-parts exposed by [`FunnelChart`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FunnelPart {
    Root,
    Header,
    Plot,
    Tooltip,
}

/// Layered conversion funnel chart (`@ant-design/plots` `Funnel`) with adjacent conversion badges.
pub struct FunnelChart {
    key: String,
    title: Option<String>,
    stages: Vec<FunnelStage>,
    orientation: Option<FunnelOrientation>,
    default_orientation: FunnelOrientation,
    show_orientation_toggle: bool,
    show_conversion: bool,
    height: f32,
    unit: String,
    decimals: usize,
    parts: PartModifiers<FunnelPart>,
}

impl FunnelChart {
    pub fn new(key: impl Into<String>, stages: Vec<FunnelStage>) -> Self {
        Self {
            key: key.into(),
            title: None,
            stages,
            orientation: None,
            default_orientation: FunnelOrientation::Vertical,
            show_orientation_toggle: false,
            show_conversion: true,
            height: 250.0,
            unit: String::new(),
            decimals: 0,
            parts: PartModifiers::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn orientation(mut self, orient: FunnelOrientation) -> Self {
        self.orientation = Some(orient);
        self
    }

    pub fn default_orientation(mut self, orient: FunnelOrientation) -> Self {
        self.default_orientation = orient;
        self
    }

    pub fn show_orientation_toggle(mut self, show: bool) -> Self {
        self.show_orientation_toggle = show;
        self
    }

    pub fn show_conversion(mut self, show: bool) -> Self {
        self.show_conversion = show;
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(150.0);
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

    pub fn parts(mut self, parts: PartModifiers<FunnelPart>) -> Self {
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
            .get::<FunnelUiState>(&scope, &self.key)
            .unwrap_or_default();

        let bg = chart_surface(theme);
        let rec = chart_recessed(theme);
        let ctrl_orient = self.orientation.is_some();
        let active_orient = self
            .orientation
            .unwrap_or_else(|| ui.orient_override.unwrap_or(self.default_orientation));

        let n = self.stages.len();
        let max_v = self
            .stages
            .iter()
            .map(|s| s.value)
            .fold(0.0_f64, f64::max)
            .max(1.0);
        let first_v = self.stages.first().map_or(max_v, |s| s.value.max(1.0));
        let plot_w = 100.0_f32;
        let plot_h = self.height;
        let hover_idx = ui.hover_idx.filter(|&i| i < n);

        let mut shape = Shape::with_capacity(n * 2).view_box(plot_w, plot_h);
        let mut vert_rows: Vec<El> = Vec::new();
        let mut horiz_cols: Vec<El> = Vec::new();

        if n > 0 {
            match active_orient {
                FunnelOrientation::Vertical => {
                    let gap = 3.0_f32;
                    let stage_h = ((plot_h - gap * (n as f32 - 1.0)) / n as f32).max(20.0);
                    let trap_max_w = 96.0_f32;
                    let center_x = 50.0_f32;
                    for i in 0..n {
                        let s = &self.stages[i];
                        let next_v = if i + 1 < n {
                            self.stages[i + 1].value
                        } else {
                            s.value * 0.72
                        };
                        let w_top = ((s.value / max_v).clamp(0.18, 1.0) as f32) * trap_max_w;
                        let w_bot = ((next_v / max_v).clamp(0.14, 1.0) as f32) * trap_max_w;
                        let y0 = i as f32 * (stage_h + gap);
                        let y1 = y0 + stage_h;
                        let c = s.color.unwrap_or(palette[i % palette.len()]);
                        let alpha = if hover_idx.is_some() && hover_idx != Some(i) {
                            0.45
                        } else {
                            1.0
                        };
                        shape = shape.fill(
                            vec![
                                [center_x - w_top * 0.5, y0],
                                [center_x + w_top * 0.5, y0],
                                [center_x + w_bot * 0.5, y1],
                                [center_x - w_bot * 0.5, y1],
                            ],
                            c.alpha(alpha),
                        );
                        let txt = format!(
                            "{}  {}{}  ({:.0}%)",
                            s.label,
                            format_chart_number(s.value, self.decimals),
                            self.unit,
                            (s.value / first_v) * 100.0
                        );
                        let pill = el()
                            .key(format!("{}/lbl-{i}", self.key))
                            .px(8.0)
                            .h(20.0)
                            .radius(4.0)
                            .fill(c)
                            .center()
                            .inert()
                            .child(
                                text(txt)
                                    .font(theme.font_tabular(10.5).lh(13.0))
                                    .color(best_contrast_ink(c))
                                    .truncate(),
                            );
                        let mut r_el = row().w_full().grow(1.0).center_y();
                        r_el = r_el.child(el().grow(1.0).center().child(pill));
                        if self.show_conversion {
                            if i + 1 < n {
                                let conv = if s.value > 0.0 {
                                    (self.stages[i + 1].value / s.value) * 100.0
                                } else {
                                    0.0
                                };
                                let badge = el()
                                    .key(format!("{}/conv-{i}", self.key))
                                    .px(6.0)
                                    .h(18.0)
                                    .radius(4.0)
                                    .fill(rec)
                                    .border(1.0, theme.color_border_secondary)
                                    .center()
                                    .inert()
                                    .child(
                                        text(format!("↓ {} {:.1}%", loc.conversion, conv))
                                            .font(theme.font_tabular(9.5).lh(12.0))
                                            .color(ensure_chart_aa_contrast(theme.color_text_secondary, rec, theme.dark)),
                                    );
                                r_el = r_el.child(el().w(104.0).shrink_by(0.0).justify_end().items_end().child(badge));
                            } else {
                                r_el = r_el.child(el().w(104.0).shrink_by(0.0));
                            }
                        }
                        vert_rows.push(r_el);
                    }
                }
                FunnelOrientation::Horizontal => {
                    let gap = 1.2_f32;
                    let stage_w = ((plot_w - gap * (n as f32 - 1.0)) / n as f32).max(4.0);
                    let trap_max_h = (plot_h - if self.show_conversion { 40.0 } else { 16.0 }).max(70.0);
                    let center_y = trap_max_h * 0.5 + 8.0;
                    for i in 0..n {
                        let s = &self.stages[i];
                        let next_v = if i + 1 < n {
                            self.stages[i + 1].value
                        } else {
                            s.value * 0.72
                        };
                        let h_l = ((s.value / max_v).clamp(0.18, 1.0) as f32) * trap_max_h;
                        let h_r = ((next_v / max_v).clamp(0.14, 1.0) as f32) * trap_max_h;
                        let x0 = i as f32 * (stage_w + gap);
                        let x1 = x0 + stage_w;
                        let c = s.color.unwrap_or(palette[i % palette.len()]);
                        let alpha = if hover_idx.is_some() && hover_idx != Some(i) {
                            0.45
                        } else {
                            1.0
                        };
                        shape = shape.fill(
                            vec![
                                [x0, center_y - h_l * 0.5],
                                [x1, center_y - h_r * 0.5],
                                [x1, center_y + h_r * 0.5],
                                [x0, center_y + h_l * 0.5],
                            ],
                            c.alpha(alpha),
                        );
                        let pill = el()
                            .key(format!("{}/lbl-{i}", self.key))
                            .px(6.0)
                            .py(3.0)
                            .radius(4.0)
                            .fill(c)
                            .center()
                            .inert()
                            .child(
                                text(format!("{} {}", s.label, format_chart_number(s.value, self.decimals)))
                                    .font(theme.font_tabular(10.0).lh(13.0))
                                    .color(best_contrast_ink(c))
                                    .truncate(),
                            );
                        let mut c_el = col().grow(1.0).min_w(0.0).h_full().justify_between().items_center().py(6.0);
                        c_el = c_el.child(el().grow(1.0).center().child(pill));
                        if self.show_conversion {
                            if i + 1 < n {
                                let conv = if s.value > 0.0 {
                                    (self.stages[i + 1].value / s.value) * 100.0
                                } else {
                                    0.0
                                };
                                c_el = c_el.child(
                                    el().key(format!("{}/conv-{i}", self.key))
                                        .px(6.0)
                                        .h(18.0)
                                        .radius(4.0)
                                        .fill(rec)
                                        .border(1.0, theme.color_border_secondary)
                                        .center()
                                        .inert()
                                        .child(
                                            text(format!("→ {:.0}%", conv))
                                                .font(theme.font_tabular(9.5).lh(12.0))
                                                .color(ensure_chart_aa_contrast(theme.color_text_secondary, rec, theme.dark)),
                                        ),
                                );
                            } else {
                                c_el = c_el.child(el().h(18.0));
                            }
                        }
                        horiz_cols.push(c_el);
                    }
                }
            }
        }

        let st_mv = store.clone();
        let sc_mv = scope.clone();
        let k_mv = self.key.clone();
        let st_ex = store.clone();
        let sc_ex = scope.clone();
        let k_ex = self.key.clone();

        let overlay_layer = match active_orient {
            FunnelOrientation::Vertical => col()
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .gap(3.0)
                .inert()
                .children(vert_rows),
            FunnelOrientation::Horizontal => row()
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .gap(4.0)
                .inert()
                .children(horiz_cols),
        };
        let shape_right = if active_orient == FunnelOrientation::Vertical && self.show_conversion {
            108.0
        } else {
            0.0
        };

        let mut plot_box = el()
            .key(format!("{}/plot", self.key))
            .w_full()
            .min_w(120.0)
            .h(plot_h)
            .clip_x()
            .on_pointer_move_local_handler(PointerHandler::from_erased(
                move |_, ev: PointerEvent, _tx| {
                    if n == 0 {
                        return;
                    }
                    let idx = match active_orient {
                        FunnelOrientation::Vertical => {
                            ((ev.y / ev.h.max(1.0)) * n as f32).floor() as usize
                        }
                        FunnelOrientation::Horizontal => {
                            ((ev.x / ev.w.max(1.0)) * n as f32).floor() as usize
                        }
                    }
                    .min(n - 1);
                    let cur = st_mv
                        .get::<FunnelUiState>(&sc_mv, &k_mv)
                        .unwrap_or_default()
                        .hover_idx;
                    if cur != Some(idx) {
                        st_mv.update(&sc_mv, &k_mv, FunnelUiState::default, |u| {
                            u.hover_idx = Some(idx);
                        });
                    }
                },
            ))
            .on_hover_change_any(move |inside, _tx| {
                if !inside {
                    let cur = st_ex
                        .get::<FunnelUiState>(&sc_ex, &k_ex)
                        .unwrap_or_default()
                        .hover_idx;
                    if cur.is_some() {
                        st_ex.update(&sc_ex, &k_ex, FunnelUiState::default, |u| {
                            u.hover_idx = None;
                        });
                    }
                }
            })
            .child(
                el().pin(Some(0.0), Some(0.0), Some(shape_right), Some(0.0))
                    .inert()
                    .shape(shape),
            )
            .child(overlay_layer);

        if let Some(hi) = hover_idx
            && let Some(s) = self.stages.get(hi)
        {
            let c = s.color.unwrap_or(palette[hi % palette.len()]);
            let mut rows = vec![
                ChartTooltipRow::new(
                    loc.actual.clone(),
                    format!("{}{}", format_chart_number(s.value, self.decimals), self.unit),
                    Some(c),
                ),
                ChartTooltipRow::new(
                    loc.total.clone(),
                    format!("{:.1}%", (s.value / first_v) * 100.0),
                    None,
                ),
            ];
            if hi > 0 && self.stages[hi - 1].value > 0.0 {
                rows.push(ChartTooltipRow::new(
                    loc.conversion.clone(),
                    format!("{:.1}%", (s.value / self.stages[hi - 1].value) * 100.0),
                    None,
                ));
            }
            let tip = build_tooltip_card(format!("{}/tooltip", self.key), s.label.clone(), rows, theme);
            let tip = self.parts.apply_part(FunnelPart::Tooltip, tip, theme);
            plot_box = plot_box.child(tip.pin(Some(8.0), Some(8.0), None, None));
        }

        let plot_box = self.parts.apply_part(FunnelPart::Plot, plot_box, theme);

        let mut header = row()
            .w_full()
            .min_w(0.0)
            .justify_between()
            .center_y()
            .flex_wrap()
            .gap(8.0);
        if let Some(t) = self.title {
            header = header.child(
                text(t)
                    .font(theme.font_strong())
                    .color(theme.color_text)
                    .truncate(),
            );
        }
        if self.show_orientation_toggle {
            let mut or_row = row().gap(4.0).center_y();
            for (o, lbl) in [
                (FunnelOrientation::Vertical, loc.orient_vertical.as_str()),
                (FunnelOrientation::Horizontal, loc.orient_horizontal.as_str()),
            ] {
                let st_o = store.clone();
                let sc_o = scope.clone();
                let k_o = self.key.clone();
                or_row = or_row.child(build_chip_button(
                    format!("{}/orient-{o:?}", self.key),
                    lbl,
                    active_orient == o,
                    theme,
                    TxHandler::from_erased(move |_, _| {
                        if !ctrl_orient {
                            st_o.update(&sc_o, &k_o, FunnelUiState::default, |u| {
                                u.orient_override = Some(o);
                            });
                        }
                    }),
                ));
            }
            header = header.child(or_row);
        }
        let header = self.parts.apply_part(FunnelPart::Header, header, theme);

        let root = col()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .padding(14.0)
            .gap(10.0)
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary)
            .child(header)
            .child(plot_box);

        self.parts.apply_root(root, theme)
    }
}
