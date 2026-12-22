//! AG Grid Enterprise Integrated Range Charting (`enable_charts`) and Vertical Side Bar Strip
//! (`show_side_bar`). Charts derive live data from the active cell range (or visible rows) and
//! render statically at 0-FPS idle.

use std::rc::Rc;

use rune::{Color, Cursor, El, Tx, TxHandler, col, el, row, text};

use antd_primitives::context::UiCtx;
use antd_primitives::icons::{self, APPSTORE, AntIcon, FILTER};
use antd_primitives::primitives::SelectionMode;

use crate::context_menu::ContextMenuItem;
use crate::locale::DataGridLocale;

use super::charts::{GridChartKind, GridChartModel, GridChartSeries, render_grid_chart};
use super::state::update_grid_state;
use super::{DataGridPart, GridPalette, GridPanelTab, GridShared, GridStoreState};

const MAX_RANGE_CHART_CATEGORIES: usize = 64;

/// Active embedded chart state persisted in `GridStoreState`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridActiveChart {
    pub kind: GridChartKind,
    pub source_range: Option<((usize, usize), (usize, usize))>,
    pub title: String,
}

/// Opens an integrated range chart panel from the active selection (or all visible rows if none).
pub fn create_range_chart(
    cx: &UiCtx,
    grid_key: &str,
    kind: GridChartKind,
    tx: &mut Tx,
) -> bool {
    let mut created = false;
    update_grid_state(cx.store(), cx.scope(), grid_key, SelectionMode::Multiple, |st| {
        let range = st.normalized_cell_ranges().first().copied().or_else(|| {
            st.cell_range.map(|(a, b)| super::normalized_cell_range(a, b))
        });
        st.active_chart = Some(GridActiveChart {
            kind,
            source_range: range,
            title: String::new(),
        });
        created = true;
    });
    tx.instant();
    created
}

/// Closes the active integrated chart panel for `grid_key`.
pub fn close_grid_chart(cx: &UiCtx, grid_key: &str, tx: &mut Tx) {
    update_grid_state(cx.store(), cx.scope(), grid_key, SelectionMode::Multiple, |st| {
        st.active_chart = None;
    });
    tx.instant();
}

/// Builds a live [`GridChartModel`] from `source_range` (or up to 64 visible rows when `None`).
pub(super) fn build_range_chart_model<T: 'static>(
    shared: &GridShared<T>,
    source_range: Option<((usize, usize), (usize, usize))>,
    title: &str,
    width: f32,
) -> GridChartModel {
    let mut model = GridChartModel::new(title).width(width.max(260.0)).height(160.0);
    if shared.columns.is_empty() || shared.display.is_empty() {
        return model;
    }
    let (row_indices, col_indices): (Vec<usize>, Vec<usize>) = if let Some(((r0, c0), (r1, c1))) =
        source_range
    {
        let max_r = shared.display.len().saturating_sub(1);
        let max_c = shared.columns.len().saturating_sub(1);
        let rs: Vec<usize> = (r0.min(max_r)..=r1.min(max_r))
            .filter(|&r| shared.display.orig_index(r).is_some())
            .take(MAX_RANGE_CHART_CATEGORIES)
            .collect();
        let cs: Vec<usize> = (c0.min(max_c)..=c1.min(max_c)).collect();
        (rs, cs)
    } else {
        let rs: Vec<usize> = (0..shared.display.len())
            .filter(|&r| shared.display.orig_index(r).is_some())
            .take(12)
            .collect();
        let cs: Vec<usize> = (0..shared.columns.len()).collect();
        (rs, cs)
    };
    if row_indices.is_empty() || col_indices.is_empty() {
        return model;
    }

    let numeric_cols: Vec<usize> = col_indices
        .iter()
        .copied()
        .filter(|&ci| shared.columns[ci].def.numeric || shared.columns[ci].def.numeric_value.is_some())
        .collect();
    if numeric_cols.is_empty() {
        return model;
    }
    // Category column: prefer the first non-numeric column in range, else the first non-numeric
    // column in the grid, else the row index.
    let cat_col: Option<usize> = col_indices
        .iter()
        .copied()
        .find(|ci| !numeric_cols.contains(ci))
        .or_else(|| {
            shared
                .columns
                .iter()
                .position(|c| !c.def.numeric && c.def.numeric_value.is_none())
        });

    for &d_idx in &row_indices {
        let Some(orig) = shared.display.orig_index(d_idx) else {
            continue;
        };
        let label = cat_col
            .and_then(|ci| {
                shared
                    .rows
                    .with_row(orig, |item| shared.columns[ci].def.extract_text(item, orig))
            })
            .unwrap_or_else(|| format!("#{}", d_idx + 1));
        model.categories.push(label);
    }

    for ci in numeric_cols {
        let col_def = &shared.columns[ci].def;
        let name = col_def
            .title
            .search_text()
            .unwrap_or(&col_def.id)
            .to_owned();
        let values: Vec<f64> = row_indices
            .iter()
            .map(|&d_idx| {
                shared
                    .display
                    .orig_index(d_idx)
                    .and_then(|orig| {
                        shared
                            .rows
                            .with_row(orig, |item| col_def.extract_numeric(item, orig))
                            .flatten()
                    })
                    .unwrap_or(0.0)
            })
            .collect();
        model.series.push(GridChartSeries { name, values });
    }
    model
}

/// Renders the embedded range chart panel below the grid body (0-FPS idle static chart).
pub(super) fn build_chart_panel<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    state: &GridStoreState,
    chart: &GridActiveChart,
    palette: &GridPalette,
    dl: &DataGridLocale,
) -> El {
    let theme = cx.theme();
    let title = if chart.title.is_empty() {
        dl.chart_range.clone()
    } else {
        chart.title.clone()
    };
    let chart_w = state.col_window.viewport_w.max(360.0) - 16.0;
    let model = build_range_chart_model(shared, chart.source_range, "", chart_w);

    let kind_btn = |tag: &'static str, label: &str, kind: GridChartKind| -> El {
        let active = chart.kind == kind;
        let sh = Rc::clone(shared);
        el().key(format!("{}-chart-kind-{tag}", shared.key))
            .role("button")
            .label(label.to_owned())
            .a11y_selected(active)
            .h(22.0)
            .px(8.0)
            .center()
            .radius(theme.border_radius_xs)
            .fill(if active { theme.primary.bg } else { Color::TRANSPARENT })
            .border(1.0, if active { theme.primary.border } else { Color::TRANSPARENT })
            .hover_fill(theme.color_bg_text_hover)
            .cursor(Cursor::Pointer)
            .focusable(true)
            .keyboard_focus_only()
            .press_on_return()
            .on_press(TxHandler::from_erased(move |_, tx| {
                sh.update(|st| {
                    if let Some(c) = st.active_chart.as_mut() {
                        c.kind = kind;
                    }
                });
                tx.instant();
            }))
            .child(
                text(label.to_owned())
                    .font(theme.font_sm())
                    .color(if active { theme.primary.base } else { theme.color_text_secondary }),
            )
    };

    let sh_close = Rc::clone(shared);
    let close_btn = super::types::icon_button(
        el().key(format!("{}-chart-close", shared.key))
            .role("button")
            .label(dl.close_chart.clone())
            .help(dl.close_chart.clone()),
        theme,
        22.0,
    )
    .on_press(TxHandler::from_erased(move |_, tx| {
        sh_close.update(|st| {
            st.active_chart = None;
        });
        tx.instant();
    }))
    .child(text("×").font(theme.font_sm()).color(theme.color_text_tertiary));

    let hdr = row()
        .w_full()
        .h(28.0)
        .gap(6.0)
        .center_y()
        .child(
            text(title)
                .font(theme.font_strong())
                .color(theme.color_text)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
        .child(kind_btn("bar", &dl.chart_bar, GridChartKind::Bar))
        .child(kind_btn("stacked", &dl.chart_stacked_bar, GridChartKind::StackedBar))
        .child(kind_btn("line", &dl.chart_line, GridChartKind::Line))
        .child(kind_btn("pie", &dl.chart_pie, GridChartKind::Pie))
        .child(close_btn);

    let panel = col()
        .key(format!("{}-chart-panel", shared.key))
        .w_full()
        .h(240.0)
        .shrink_by(0.0)
        .px(8.0)
        .py(6.0)
        .gap(4.0)
        .fill(palette.surface_bg)
        .border_sides([1.0, 0.0, 0.0, 0.0], palette.border_color)
        .child(hdr)
        .child(render_grid_chart(
            cx,
            &format!("{}-active-chart", shared.key),
            &model,
            chart.kind,
        ));
    shared.parts.apply_part(DataGridPart::ChartPanel, panel, theme)
}

/// Builds the `"Chart Range"` cascading context menu submenu when `enable_charts` is true.
pub(super) fn build_chart_context_menu_item<T: 'static>(
    shared: &Rc<GridShared<T>>,
    has_selection: bool,
    dl: &DataGridLocale,
) -> Option<ContextMenuItem> {
    if !shared.enable_charts || !has_selection {
        return None;
    }
    let mk = |tag: &'static str, label: String, kind: GridChartKind| {
        let sh = Rc::clone(shared);
        ContextMenuItem::new(format!("ctx-chart-{tag}"), label)
            .on_press_any(TxHandler::from_erased(move |_, tx| {
                sh.update(|st| {
                    let range = st.normalized_cell_ranges().first().copied().or_else(|| {
                        st.cell_range.map(|(a, b)| super::normalized_cell_range(a, b))
                    });
                    st.active_chart = Some(GridActiveChart {
                        kind,
                        source_range: range,
                        title: String::new(),
                    });
                });
                tx.instant();
            }))
    };
    Some(
        ContextMenuItem::submenu(
            "ctx-chart",
            dl.chart_range.clone(),
            vec![
                mk("bar", dl.chart_bar.clone(), GridChartKind::Bar),
                mk("stacked", dl.chart_stacked_bar.clone(), GridChartKind::StackedBar),
                mk("line", dl.chart_line.clone(), GridChartKind::Line),
                mk("pie", dl.chart_pie.clone(), GridChartKind::Pie),
            ],
        )
        .icon(&icons::BAR_CHART),
    )
}

/// Builds the AG Grid Enterprise vertical Side Bar strip on the right edge (`show_side_bar`).
pub(super) fn build_side_bar_strip<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    state: &GridStoreState,
    palette: &GridPalette,
    dl: &DataGridLocale,
) -> El {
    let theme = cx.theme();
    let tab_btn = |tag: &'static str, icon: &'static rune::Icon, label: String, tab: GridPanelTab| {
        let active = state.column_panel_open && state.panel_tab == tab;
        let sh = Rc::clone(shared);
        col()
            .key(format!("{}-sidebar-{tag}", shared.key))
            .role("tab")
            .label(label.clone())
            .help(label)
            .a11y_selected(active)
            .w(28.0)
            .h(34.0)
            .center()
            .shrink_by(0.0)
            .fill(if active { theme.primary.bg } else { Color::TRANSPARENT })
            .border_sides(
                [0.0, 0.0, 0.0, if active { 2.0 } else { 0.0 }],
                theme.primary.base,
            )
            .hover_fill(theme.color_bg_text_hover)
            .cursor(Cursor::Pointer)
            .focusable(true)
            .keyboard_focus_only()
            .press_on_return()
            .on_press(TxHandler::from_erased(move |_, tx| {
                sh.update(|st| {
                    if st.column_panel_open && st.panel_tab == tab {
                        st.column_panel_open = false;
                    } else {
                        st.column_panel_open = true;
                        st.panel_tab = tab;
                    }
                });
                tx.instant();
            }))
            .child(
                AntIcon::new(icon)
                    .size(14.0)
                    .color(if active { theme.primary.base } else { theme.color_text_secondary })
                    .build(cx),
            )
    };
    let strip = col()
        .key(format!("{}-sidebar", shared.key))
        .role("tablist")
        .label(dl.columns_panel_title.clone())
        .w(28.0)
        .h_full()
        .shrink_by(0.0)
        .py(4.0)
        .gap(2.0)
        .items_center()
        .fill(palette.header_bg)
        .border_sides([0.0, 0.0, 0.0, 1.0], palette.border_color)
        .child(tab_btn("columns", &APPSTORE, dl.columns_panel_title.clone(), GridPanelTab::Columns))
        .child(tab_btn("filters", &FILTER, dl.panel_tab_filters.clone(), GridPanelTab::Filters));
    shared.parts.apply_part(DataGridPart::SideBar, strip, theme)
}
