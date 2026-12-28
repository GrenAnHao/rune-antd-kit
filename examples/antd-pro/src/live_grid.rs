//! High-density `ProToolbar` + `VirtualDataGrid` + `ContextMenuArea` route (`ProRoute::LiveGrid`)
//! for `antd-pro`.

use antd_rune::desktop::{
    ContextMenu, ContextMenuArea, ContextMenuItem, GridAlign,
    GridCellEditorKind, GridCellStyle, GridColumn, GridColumnGroup, GridFilterOption,
    GridPin, GridPinnedRow, GridRows, GridVisualCell, StandardEditAction,
    VirtualDataGrid,
};
use antd_rune::icons;
use antd_rune::prelude::*;
use rune::{Color, El, col, row, text};

use crate::locale::ProAppLocale;
use crate::{ProRoute, ProState};

/// Synthetic high-volume cluster event row generated lazily for `O(viewport)` scrolling.
#[derive(Clone, Debug)]
pub struct TelemetryEventRow {
    pub id: String,
    pub index: usize,
    pub service: &'static str,
    pub region: &'static str,
    pub tier: &'static str,
    pub latency_ms: u32,
    pub status: &'static str,
    pub disabled: bool,
}

const SERVICES: [&str; 5] = [
    "api-gateway",
    "gpu-scheduler",
    "auth-core",
    "edge-router",
    "metrics-ingest",
];
const REGIONS: [&str; 4] = ["cn-hangzhou-a", "cn-shanghai-b", "us-west-2", "eu-central-1"];
const TIERS: [&str; 3] = ["Standard", "Priority", "Critical"];
const STATUSES: [&str; 3] = ["Healthy", "Degraded", "Alert"];

impl TelemetryEventRow {
    pub fn write_id(index: usize, out: &mut String) {
        out.push_str("EVT-");
        let n = index + 1;
        if n <= 999_999 {
            let digits = [
                b'0' + ((n / 100_000) % 10) as u8,
                b'0' + ((n / 10_000) % 10) as u8,
                b'0' + ((n / 1_000) % 10) as u8,
                b'0' + ((n / 100) % 10) as u8,
                b'0' + ((n / 10) % 10) as u8,
                b'0' + (n % 10) as u8,
            ];
            for b in digits {
                out.push(b as char);
            }
        } else {
            use std::fmt::Write;
            let _ = write!(out, "{n:06}");
        }
    }

    pub fn synth(index: usize) -> Self {
        let mut id = String::with_capacity(10);
        Self::write_id(index, &mut id);
        Self {
            id,
            index,
            service: SERVICES[index % SERVICES.len()],
            region: REGIONS[(index / 3) % REGIONS.len()],
            tier: TIERS[(index / 5) % TIERS.len()],
            latency_ms: ((index * 19 + 7) % 140) as u32 + 3,
            status: STATUSES[(index / 13) % STATUSES.len()],
            disabled: index % 29 == 28,
        }
    }
}

fn status_tag(status: &str) -> TagColor {
    match status {
        "Healthy" => TagColor::Success,
        "Degraded" => TagColor::Warning,
        _ => TagColor::Error,
    }
}

fn status_label(status: &str, loc: &ProAppLocale) -> &'static str {
    match status {
        "Healthy" => loc.status_healthy,
        "Degraded" => loc.status_degraded,
        _ => loc.status_alert,
    }
}

pub fn view(s: &ProState, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let loc = cx.locale_ext::<ProAppLocale>();

    let rows =
        GridRows::lazy(s.grid_row_count, TelemetryEventRow::synth).with_key_fn(TelemetryEventRow::write_id);
    let overrides = s.grid_tier_overrides.clone();
    let cell_edits = s.grid_edit_cells.clone();
    let latency_edit = cell_edits.clone();
    let cols = vec![
        GridColumn::text("id", loc.grid_col_id, |r: &TelemetryEventRow| r.id.clone())
            .width(148.0)
            .min_width(128.0)
            .fixed(GridPin::Left)
            .sorter(|a, b| a.index.cmp(&b.index)),
        GridColumn::text("service", loc.grid_col_service, |r: &TelemetryEventRow| {
            r.service.to_owned()
        })
        .width(144.0)
        .min_width(116.0)
        .flex(1.0)
        .max_width(280.0)
        .show_overflow_tooltip(true)
        .sorter(|a, b| a.service.cmp(b.service))
        .filters([
            GridFilterOption::new("api-gateway", "api-gateway"),
            GridFilterOption::new("gpu-scheduler", "gpu-scheduler"),
            GridFilterOption::new("auth-core", "auth-core"),
        ])
        .on_filter(|r, val| r.service == val),
        GridColumn::text("region", loc.grid_col_region, |r: &TelemetryEventRow| {
            r.region.to_owned()
        })
        .width(124.0)
        .filters([
            GridFilterOption::new("cn-hangzhou-a", "cn-hangzhou-a"),
            GridFilterOption::new("cn-shanghai-b", "cn-shanghai-b"),
            GridFilterOption::new("us-west-2", "us-west-2"),
        ])
        .on_filter(|r, val| r.region == val),
        GridColumn::new("tier", loc.grid_col_tier)
            .width(134.0)
            .cell_text(move |r: &TelemetryEventRow, _| {
                overrides
                    .get(&r.index)
                    .map_or(r.tier, String::as_str)
                    .to_owned()
            })
            .render({
                let ov = s.grid_tier_overrides.clone();
                move |r: &TelemetryEventRow, _, cell_cx| {
                    let cur = ov
                        .get(&r.index)
                        .map_or(r.tier, String::as_str)
                        .to_owned();
                    let row_idx = r.index;
                    Select::new(
                        format!("pro-grid-tier-{}", r.id),
                        vec![
                            SelectOption::new("Standard", "Standard"),
                            SelectOption::new("Priority", "Priority"),
                            SelectOption::new("Critical", "Critical"),
                        ],
                    )
                    .value(Some(cur.as_str()))
                    .size(ComponentSize::Small)
                    .width(110.0)
                    .on_choose::<ProState>(move |st, val, _| {
                        st.grid_tier_overrides.insert(row_idx, val.to_owned());
                    })
                    .build(cell_cx)
                }
            }),
        GridColumn::text("latency", loc.grid_col_latency, move |r: &TelemetryEventRow| {
            latency_edit
                .get(&format!("{}:latency", r.index))
                .cloned()
                .unwrap_or_else(|| r.latency_ms.to_string())
        })
        .width(132.0)
        .numeric(true)
        .align(GridAlign::Right)
        .editor(GridCellEditorKind::Number)
        .validator(|txt| {
            txt.trim()
                .parse::<f64>()
                .ok()
                .filter(|v| *v > 0.0)
                .map(|_| None)
                .unwrap_or_else(|| Some("Latency must be > 0".to_owned()))
        })
        .visual(GridVisualCell::DataBar { max: 150.0, color: Color::srgb(0x1677FF) })
        .sorter(|a, b| a.latency_ms.cmp(&b.latency_ms)),
        GridColumn::text("spark", loc.grid_col_trend, |r: &TelemetryEventRow| {
            format!("{},{},{},{},{}", 8 + (r.index % 6), 18, 12 + (r.index % 4), 28, 22)
        })
        .width(96.0)
        .visual(GridVisualCell::Sparkline { color: Color::srgb(0x722ED1) }),
        GridColumn::new("status", loc.grid_col_status)
            .width(96.0)
            .fixed(GridPin::Right)
            .cell_text(|r: &TelemetryEventRow, _| r.status.to_owned())
            .render(|r: &TelemetryEventRow, _, cell_cx| {
                let cell_loc = cell_cx.locale_ext::<ProAppLocale>();
                Tag::new(status_label(r.status, &cell_loc))
                    .color(status_tag(r.status))
                    .build(cell_cx)
            }),
    ];

    let grid = VirtualDataGrid::new("pro-live-grid", cols, rows, |r| r.id.clone())
        .selection_mode(SelectionMode::Multiple)
        .selected_row_ids(s.grid_selected.iter().map(|i| {
            let mut id = String::with_capacity(12);
            TelemetryEventRow::write_id(*i, &mut id);
            id
        }))
        .column_widths(s.grid_widths.clone())
        .draggable_columns(true)
        .pinned_columns(s.grid_pins.clone())
        .filters(s.grid_filters.clone())
        .column_groups(vec![
            GridColumnGroup::new("event", loc.grid_grp_event)
                .columns(["id"]),
            GridColumnGroup::new("deployment", loc.grid_grp_deployment)
                .columns(["service", "region"]),
            GridColumnGroup::new("telemetry", loc.grid_grp_telemetry)
                .columns(["latency", "spark"]),
        ])
        .floating_filters(true)
        .show_checkbox_col(true)
        .show_row_numbers(true)
        .cell_selection(true)
        .builtin_context_menu(false)
        .is_row_disabled(|r, _| r.disabled)
        .row_style(|r: &TelemetryEventRow, _| {
            r.status.eq("Alert").then_some(GridCellStyle::default().bold(true))
        })
        .cell_style(|r: &TelemetryEventRow, _, col| {
            (col == "latency" && r.latency_ms > 120).then_some(GridCellStyle::fg(Color::srgb(0xCF1322)))
        })
        .pinned_bottom_rows([
            GridPinnedRow::new()
                .cell("id", if antd_rune::locale::is_zh_cn_tag(cx.locale().lang_tag()) { "合计" } else { "TOTAL" })
                .cell(
                    "service",
                    if antd_rune::locale::is_zh_cn_tag(cx.locale().lang_tag()) {
                        format!("{} 条事件", s.grid_row_count)
                    } else {
                        format!("{} events", s.grid_row_count)
                    },
                )
                .cell(
                    "latency",
                    if antd_rune::locale::is_zh_cn_tag(cx.locale().lang_tag()) {
                        if s.grid_row_count >= 20_000 { "均值 72 ms" } else { "均值 68 ms" }
                    } else if s.grid_row_count >= 20_000 {
                        "avg 72 ms"
                    } else {
                        "avg 68 ms"
                    },
                ),
        ])
        .detail_height(120.0)
        .detail_render(|r: &TelemetryEventRow, orig, cell_cx| {
            let t = cell_cx.theme();
            row()
                .key(format!("pro-grid-detail-{orig}"))
                .w_full()
                .h_full()
                .gap(10.0)
                .px(16.0)
                .py(10.0)
                .fill(t.color_fill_tertiary)
                .child(
                    col()
                        .gap(4.0)
                        .child(
                            text(format!("{} · {}", r.id, r.service))
                                .font(t.font_strong())
                                .color(t.color_text),
                        )
                        .child(
                            text(format!(
                                "{} · {} ms latency · region {}",
                                r.status, r.latency_ms, r.region
                            ))
                            .font(t.font_tabular(t.font_size_sm))
                            .color(t.color_text_secondary),
                        ),
                )
        })
        .height({
            let t = cx.theme();
            let header_h = t.control_height.max(30.0);
            let aux_h = (t.control_height_sm + 8.0).max(28.0);
            let row_h = 38.0_f32;
            let visible_rows = 7.0_f32;
            // 1 group header + 1 leaf header + 1 floating filter + 1px pinned divider
            // + 1 pinned TOTAL row + 1 footer (outer `.border(1.0)` takes 0 layout inset).
            header_h * 2.0 + aux_h * 2.0 + 1.0 + row_h * (visible_rows + 1.0)
        })
        .row_height(38.0)
        .striped(true)
        .copy_enabled(true)
        .on_selection_change::<ProState>(|st, sel, _| {
            st.grid_selected = sel.selected_indices.clone();
        })
        .on_cell_change::<ProState>(|st, orig, col, val, _| {
            st.grid_edit_cells.insert(format!("{orig}:{col}"), val.to_owned());
        })
        .on_column_resize::<ProState>(|st, col_id, w, _| {
            st.grid_widths.insert(col_id.to_owned(), w);
        })
        .on_pin_change::<ProState>(|st, col_id, pin, _| {
            st.grid_pins.insert(col_id.to_owned(), pin);
        })
        .on_filter_change::<ProState>(|st, col_id, vals, _| {
            if vals.is_empty() {
                st.grid_filters.remove(col_id);
            } else {
                st.grid_filters.insert(col_id.to_owned(), vals.to_vec());
            }
        })
        .on_copy::<ProState>(|st, tsv, _| {
            st.grid_last_tsv = tsv.to_owned();
            st.messages.success("Copied grid rows TSV to clipboard");
        })
        .build(cx);

    let grid_area = ContextMenuArea::new("pro-grid-cm-area", grid)
        .menu(
            ContextMenu::new("pro-grid-cm")
                .item(ContextMenuItem::edit(StandardEditAction::Copy))
                .item(ContextMenuItem::new("new-wo", loc.cm_new_order).icon(&icons::PLUS))
                .item(ContextMenuItem::divider())
                .item(ContextMenuItem::new("reset-filters", loc.cm_reset_filters).icon(&icons::RELOAD))
                .on_select::<ProState>(|st, id, _| {
                    st.cm_last_action = id.to_owned();
                    match id {
                        "new-wo" => {
                            st.route = ProRoute::WorkOrders;
                            st.modal_open = true;
                        }
                        "reset-filters" => {
                            st.grid_filters.clear();
                            st.grid_sort = None;
                            st.grid_widths.clear();
                        }
                        "copy" => {
                            let msg = format!("EVT-SUMMARY\tselected={}", st.grid_selected.len());
                            let _ = st.host.write_clipboard_text(&msg);
                            st.grid_last_tsv = msg;
                            st.messages.info("Copied event selection summary");
                        }
                        _ => {}
                    }
                }),
        )
        .build(cx);

    let toolbar = ProToolbar::new("pro-grid-toolbar")
        .title(loc.grid_title)
        .total_count(s.grid_row_count)
        .bordered(true)
        .show_search(false)
        .view_options(vec![
            ProToolbarViewOption::new("20k", loc.grid_rows_btn_20k),
            ProToolbarViewOption::new("1k", loc.grid_rows_btn_1k),
        ])
        .active_view(if s.grid_row_count >= 20_000 { "20k" } else { "1k" })
        .on_view_change(|st: &mut ProState, val, _| {
            st.grid_row_count = if val == "20k" { 20_000 } else { 1_000 };
        })
        .show_density(true)
        .density(s.density)
        .on_density_change(|st: &mut ProState, d, _| {
            st.density = d;
            st.compact = d.is_compact();
        })
        .show_reset(true)
        .on_reset(|st: &mut ProState, _| {
            st.grid_filters.clear();
            st.grid_sort = None;
            st.grid_widths.clear();
        })
        .selected_count(s.grid_selected.len())
        .on_clear_selection(|st: &mut ProState, _| st.grid_selected.clear())
        .bulk_action(
            ProBulkAction::new("copy-tsv", loc.cm_copy_summary)
                .icon(&icons::COPY)
                .on_press::<ProState>(|st, _| {
                    let tsv = st
                        .grid_selected
                        .iter()
                        .map(|idx| {
                            let r = TelemetryEventRow::synth(*idx);
                            format!("{}\t{}\t{}\t{}ms", r.id, r.service, r.region, r.latency_ms)
                        })
                        .collect::<Vec<_>>()
                        .join("\n");
                    let _ = st.host.write_clipboard_text(&tsv);
                    st.grid_last_tsv = tsv;
                    st.messages.success("Copied selected grid summary TSV");
                }),
        )
        .build(cx);

    let grid_card = Card::new()
        .key("pro-live-grid-card")
        .child(
            col()
                .w_full()
                .min_w(0.0)
                .gap(10.0)
                .child(grid_area)
                .child(
                    text(loc.grid_hint)
                        .font(theme.font_sm())
                        .color(theme.color_text_secondary)
                        .wrap(),
                ),
        )
        .build(cx);

    col().w_full().gap(16.0).child(toolbar).child(grid_card)
}
