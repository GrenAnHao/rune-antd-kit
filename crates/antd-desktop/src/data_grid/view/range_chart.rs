//! Integrated Range Charting (`enable_charts`) using `effective_cell_text` (honors batch edits
//! & formulas) and Vertical Side Bar Strip (`show_side_bar`).

use std::rc::Rc;

use rune::{Color, Cursor, El, StateAccess, Tx, TxHandler, col, el, row, text};

use antd_primitives::context::UiCtx;
use antd_primitives::icons::{APPSTORE, AntIcon, BAR_CHART, FILTER, MORE, TABLE};
use antd_primitives::primitives::SelectionMode;

use crate::context_menu::ContextMenuItem;
use crate::data_grid::state::update_grid_state;
use crate::data_grid::types::{GridChartEvent, GridChartEventKind, GridSideBarPanel, icon_button};
use crate::data_grid::view::cell_render::effective_cell_text;
use crate::data_grid::view::charts::{GridChartKind, GridChartModel, GridChartSeries, render_grid_chart};
use crate::data_grid::{DataGridPart, GridPalette, GridPanelTab, GridShared, GridStoreState, normalized_cell_range};
use crate::locale::DataGridLocale;

const MAX_RANGE_CHART_CATEGORIES: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridActiveChart {
    pub kind: GridChartKind,
    pub source_range: Option<((usize, usize), (usize, usize))>,
    pub title: String,
}

pub fn create_range_chart(cx: &UiCtx, grid_key: &str, kind: GridChartKind, tx: &mut Tx) -> bool {
    update_grid_state(cx.store(), cx.scope(), grid_key, SelectionMode::Multiple, |st| {
        let source_range = st.normalized_cell_ranges().first().copied().or_else(|| st.cell_range.map(|(a, b)| normalized_cell_range(a, b)));
        st.active_chart = Some(GridActiveChart { kind, source_range, title: String::new() });
    });
    tx.instant();
    true
}

pub fn close_grid_chart(cx: &UiCtx, grid_key: &str, tx: &mut Tx) {
    update_grid_state(cx.store(), cx.scope(), grid_key, SelectionMode::Multiple, |st| st.active_chart = None);
    tx.instant();
}

// Private helper forwarding a chart lifecycle event into the bound store callback.
#[allow(clippy::too_many_arguments)]
fn emit_chart_event(cx_store: &antd_primitives::store::WidgetStore, scope: &str, key: &str, kind: GridChartEventKind, chart_kind: GridChartKind, source_range: Option<crate::data_grid::types::CellRange>, sa: StateAccess<'_>, tx: &mut Tx) {
    crate::data_grid::handle::fire_chart_event_if_bound(cx_store, scope, key, &GridChartEvent { kind, chart_kind, source_range }, sa, tx);
}

pub(in crate::data_grid) fn build_range_chart_model<T: 'static>(
    shared: &GridShared<T>, source_range: Option<((usize, usize), (usize, usize))>, title: &str, width: f32,
) -> GridChartModel {
    let mut model = GridChartModel::new(title).width(width.max(260.0)).height(160.0);
    if shared.columns.is_empty() || shared.display.is_empty() { return model; }
    let (row_indices, col_indices): (Vec<usize>, Vec<usize>) = if let Some(((r0, c0), (r1, c1))) = source_range {
        let (max_r, max_c) = (shared.display.len().saturating_sub(1), shared.columns.len().saturating_sub(1));
        (
            (r0.min(max_r)..=r1.min(max_r)).filter(|&r| shared.display.orig_index(r).is_some()).take(MAX_RANGE_CHART_CATEGORIES).collect(),
            (c0.min(max_c)..=c1.min(max_c)).collect(),
        )
    } else {
        (
            (0..shared.display.len()).filter(|&r| shared.display.orig_index(r).is_some()).take(12).collect(),
            (0..shared.columns.len()).collect(),
        )
    };
    let numeric_cols: Vec<usize> = col_indices.iter().copied().filter(|&ci| shared.columns[ci].def.numeric || shared.columns[ci].def.numeric_value.is_some()).collect();
    if row_indices.is_empty() || numeric_cols.is_empty() { return model; }
    let cat_col = col_indices.iter().copied().find(|ci| !numeric_cols.contains(ci))
        .or_else(|| shared.columns.iter().position(|c| !c.def.numeric && c.def.numeric_value.is_none()));
    let batch_non_empty = !shared.batch_edits.borrow().is_empty();
    for &d_idx in &row_indices {
        let Some(orig) = shared.display.orig_index(d_idx) else { continue };
        let label = cat_col.and_then(|ci| {
            shared.rows.with_row(orig, |item| effective_cell_text(shared, &shared.columns[ci], item, orig, batch_non_empty).0)
        }).unwrap_or_else(|| format!("#{}", d_idx + 1));
        model.categories.push(label);
    }
    for ci in numeric_cols {
        let col_res = &shared.columns[ci];
        let name = col_res.def.title.search_text().unwrap_or(&col_res.def.id).to_owned();
        let values = row_indices.iter().map(|&d_idx| {
            shared.display.orig_index(d_idx).and_then(|orig| {
                shared.rows.with_row(orig, |item| {
                    let (eff, is_err) = effective_cell_text(shared, col_res, item, orig, batch_non_empty);
                    (!is_err).then(|| col_res.def.extract_numeric_with_text(item, orig, &eff)).flatten()
                }).flatten()
            }).unwrap_or(0.0)
        }).collect();
        model.series.push(GridChartSeries { name, values });
    }
    model
}

pub(in crate::data_grid) fn build_chart_panel<T: 'static>(
    cx: &UiCtx, shared: &Rc<GridShared<T>>, state: &GridStoreState, chart: &GridActiveChart,
    palette: &GridPalette, dl: &DataGridLocale,
) -> El {
    let theme = cx.theme();
    let title = if chart.title.is_empty() { dl.chart_range.clone() } else { chart.title.clone() };
    let model = build_range_chart_model(shared, chart.source_range, "", state.col_window.viewport_w.max(360.0) - 16.0);
    let kind_btn = |tag: &'static str, label: &str, kind: GridChartKind| {
        let (active, sh) = (chart.kind == kind, Rc::clone(shared));
        el().key(format!("{}-chart-kind-{tag}", shared.key)).role("button").label(label.to_owned()).a11y_selected(active)
            .h(22.0).px(8.0).center().radius(theme.border_radius_xs)
            .fill(if active { theme.primary.bg } else { Color::TRANSPARENT })
            .border(1.0, if active { theme.primary.border } else { Color::TRANSPARENT })
            .hover_fill(theme.color_bg_text_hover).cursor(Cursor::Pointer).focusable(true).keyboard_focus_only().press_on_return()
            .on_press(TxHandler::from_erased(move |sa, tx| {
                let mut src = None;
                sh.update(|st| { if let Some(c) = st.active_chart.as_mut() { c.kind = kind; src = c.source_range; } });
                emit_chart_event(&sh.store, &sh.scope, &sh.key, GridChartEventKind::KindChanged, kind, src, sa, tx);
                tx.instant();
            }))
            .child(text(label.to_owned()).font(theme.font_sm()).color(if active { theme.primary.base } else { theme.color_text_secondary }))
    };
    let (sh_close, prev_kind, prev_src) = (Rc::clone(shared), chart.kind, chart.source_range);
    let close_btn = icon_button(el().key(format!("{}-chart-close", shared.key)).role("button").label(dl.close_chart.clone()).help(dl.close_chart.clone()), theme, 22.0)
        .on_press(TxHandler::from_erased(move |sa, tx| {
            sh_close.update(|st| st.active_chart = None);
            emit_chart_event(&sh_close.store, &sh_close.scope, &sh_close.key, GridChartEventKind::Closed, prev_kind, prev_src, sa, tx);
            tx.instant();
        }))
        .child(text("×").font(theme.font_sm()).color(theme.color_text_tertiary));
    let hdr = row().w_full().h(28.0).gap(6.0).center_y()
        .child(text(title).font(theme.font_strong()).color(theme.color_text).grow(1.0).min_w(0.0).truncate())
        .child(kind_btn("bar", &dl.chart_bar, GridChartKind::Bar))
        .child(kind_btn("stacked", &dl.chart_stacked_bar, GridChartKind::StackedBar))
        .child(kind_btn("line", &dl.chart_line, GridChartKind::Line))
        .child(kind_btn("combo", "Combo", GridChartKind::Combo))
        .child(kind_btn("pie", &dl.chart_pie, GridChartKind::Pie))
        .child(close_btn);
    shared.parts.apply_part(
        DataGridPart::ChartPanel,
        col().key(format!("{}-chart-panel", shared.key)).w_full().h(240.0).shrink_by(0.0).px(8.0).py(6.0).gap(4.0)
            .fill(palette.surface_bg).border_sides([1.0, 0.0, 0.0, 0.0], palette.border_color)
            .child(hdr).child(render_grid_chart(cx, &format!("{}-active-chart", shared.key), &model, chart.kind)),
        theme,
    )
}

pub(in crate::data_grid) fn build_chart_context_menu_item<T: 'static>(
    shared: &Rc<GridShared<T>>, has_selection: bool, dl: &DataGridLocale,
) -> Option<ContextMenuItem> {
    if !shared.enable_charts || !has_selection { return None; }
    let mk = |tag: &'static str, label: String, kind: GridChartKind| {
        let sh = Rc::clone(shared);
        ContextMenuItem::new(format!("ctx-chart-{tag}"), label).on_press_any(TxHandler::from_erased(move |sa, tx| {
            let mut src = None;
            sh.update(|st| {
                src = st.normalized_cell_ranges().first().copied().or_else(|| st.cell_range.map(|(a, b)| normalized_cell_range(a, b)));
                st.active_chart = Some(GridActiveChart { kind, source_range: src, title: String::new() });
            });
            emit_chart_event(&sh.store, &sh.scope, &sh.key, GridChartEventKind::Created, kind, src, sa, tx);
            tx.instant();
        }))
    };
    Some(ContextMenuItem::submenu("ctx-chart", dl.chart_range.clone(), vec![
        mk("bar", dl.chart_bar.clone(), GridChartKind::Bar),
        mk("stacked", dl.chart_stacked_bar.clone(), GridChartKind::StackedBar),
        mk("line", dl.chart_line.clone(), GridChartKind::Line),
        mk("combo", "Combo".to_owned(), GridChartKind::Combo),
        mk("area", dl.chart_area.clone(), GridChartKind::Area),
        mk("scatter", dl.chart_scatter.clone(), GridChartKind::Scatter),
        mk("pie", dl.chart_pie.clone(), GridChartKind::Pie),
    ]).icon(&BAR_CHART))
}

pub(in crate::data_grid) fn build_side_bar_strip<T: 'static>(
    cx: &UiCtx, shared: &Rc<GridShared<T>>, state: &GridStoreState, palette: &GridPalette, dl: &DataGridLocale,
) -> El {
    let theme = cx.theme();
    let tab_btn = |key: String, icon: &'static rune::Icon, label: String, tab: GridPanelTab, focus_kb: bool| {
        let (active, sh) = (state.column_panel_open && state.panel_tab == tab, Rc::clone(shared));
        let mut b = col().key(key).role("tab").label(label.clone()).help(label).a11y_selected(active)
            .w(28.0).h(34.0).center().shrink_by(0.0)
            .fill(if active { theme.primary.bg } else { Color::TRANSPARENT })
            .border_sides([0.0, 0.0, 0.0, if active { 2.0 } else { 0.0 }], theme.primary.base)
            .hover_fill(theme.color_bg_text_hover).cursor(Cursor::Pointer)
            .on_press(TxHandler::from_erased(move |_, tx| {
                let t = tab.clone();
                sh.update(|st| {
                    if st.column_panel_open && st.panel_tab == t { st.column_panel_open = false; }
                    else { st.column_panel_open = true; st.panel_tab = t; }
                });
                tx.instant();
            }))
            .child(AntIcon::new(icon).size(14.0).color(if active { theme.primary.base } else { theme.color_text_secondary }).build(cx));
        if focus_kb { b = b.focusable(true).keyboard_focus_only().press_on_return(); }
        b
    };
    let mut strip = col().key(format!("{}-sidebar", shared.key)).role("tablist").label(dl.columns_panel_title.clone())
        .w(28.0).h_full().shrink_by(0.0).py(4.0).gap(2.0).items_center()
        .fill(palette.header_bg).border_sides([0.0, 0.0, 0.0, 1.0], palette.border_color)
        .child(tab_btn(format!("{}-sidebar-columns", shared.key), &APPSTORE, dl.columns_panel_title.clone(), GridPanelTab::Columns, true))
        .child(tab_btn(format!("{}-sidebar-filters", shared.key), &FILTER, dl.panel_tab_filters.clone(), GridPanelTab::Filters, true))
        .child(tab_btn(format!("{}-sidebar-pivot", shared.key), &TABLE, dl.panel_tab_pivot.clone(), GridPanelTab::Pivot, true));
    for panel in &shared.side_bar_panels {
        if let GridSideBarPanel::Custom { id, title, .. } = panel {
            strip = strip.child(tab_btn(format!("{}-sidebar-custom-{id}", shared.key), &MORE, title.clone(), GridPanelTab::Custom(id.clone()), false));
        }
    }
    shared.parts.apply_part(DataGridPart::SideBar, strip, theme)
}
