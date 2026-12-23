# Proposal: AG Grid Reference Complete API Alignment

## Why

Following the systematic decomposition of AG Grid's Official Reference (`https://www.ag-grid.com/javascript-data-grid/reference/`) across 6 API surfaces × 20 platform-independent capability domains, `crates/antd-desktop/src/data_grid/` already covers core virtualization, selection, editing, grouping, pivoting, formulas, find, charts, export, and pagination. However, several key semantic contracts remain fragmented or missing:

1. No unified `GridHandle` runtime control object or read-only inspection structs (`GridRowNode`, `GridColumnInfo`, `GridColumnGroupInfo`, `GridDetailGridInfo`, `GridSchema`), leaving callers to assemble ~45 standalone free functions.
2. No `read_only_edit` mode or `on_cell_edit_request` interception, and missing granular lifecycle/interaction events (`on_row_click`, `on_cell_click`, double-click variants, editing start/stop, cell selection changed, state updated, find changed, body scroll, column visible, column/row group opened, pinned rows changed, chart events, store refreshed, batch edit lifecycle, async transactions flushed).
3. Missing column/group/type composition ergonomics (`column_types`, `data_type_definitions`, `ref_data`, `default_col_group_def`, `lock_visible`, `header_value_getter`, `cell_editor_selector`, `auto_size_strategy`, `auto_group_column_def`, `include_hidden_columns_in_quick_filter`, `get_find_text`), keyboard navigation/suppression hooks, flash/note timing options, and row-number click-to-select.
4. Remaining edge gaps: tree-mode master-detail skipping `is_row_master` / `detail_height_fn`, SSRM lacking pivot params / failed-block retry / route refresh / server `pinned_bottom_totals` / in-place transactions, async transactions lacking auto-flush window, missing cross-grid `GridRowDropZone`, missing `Combo` chart kind, and Excel export lacking `auto_filter`, `as_table`, and `column_widths`.

## What Changes

Five cohesive, backward-compatible bundles inside `crates/antd-desktop/src/data_grid/`:

- **Bundle 1 — Unified `GridHandle`, Runtime Objects & Schema (`handle.rs`)**: `GridHandle` (`Clone`, backed by `WidgetStore` + `O(1)` lazy closures — zero `thread_local!`, zero eager 100k-row materialization), `GridRowNode`, `GridColumnInfo`, `GridColumnGroupInfo`, `GridDetailGridInfo` (with automatic parent registration in `detail_render`), and `GridSchema` (`to_json()`).
- **Bundle 2 — Read-Only Edit & Granular Event Surface**: `read_only_edit(bool)` + `on_cell_edit_request` intercepting all mutation sources without touching backing rows or `on_cell_change`, plus all 20+ optional callbacks (`on_body_scroll` strictly gated when `Some` to preserve GPU spatial pure-scroll).
- **Bundle 3 — Column/Group/DataType Ergonomics & Keyboard Interception**: `column_types`, `data_type_definitions` (with `extends` chaining), `ref_data`, `default_col_group_def`, `lock_visible`, `header_value_getter`, `cell_editor_selector`, `auto_size_strategy`, `auto_group_column_def`, `include_hidden_columns_in_quick_filter`, `get_find_text`, `navigate_to_next_cell`, `tab_to_next_cell`, `suppress_keyboard_event`, flash/note timings, and row-number click-to-select.
- **Bundle 4 — Edge Gap Closures**: Tree-mode `is_row_master` + `detail_height_fn` parity; SSRM `pivot_mode`/`pivot_cols`/`value_cols`, `failed_blocks`, `retry_server_side_loads`, `refresh_server_side(route, purge)`, `pinned_bottom_totals`, and `apply_server_side_transaction`; `GridMutableRows::flush_async_if_due` auto-flush window; cross-grid `GridRowDropZone`; `GridChartKind::Combo` + `on_chart_event`; Excel `auto_filter`, `as_table`, and `column_widths`.
- **Bundle 5 — Verification**: Focused headless test suite `reference_api_completion.rs` covering every added surface, plus full workspace check (0 warnings), feature-gate check, and gallery scroll/stress regressions.

## Impact & Non-Goals

- **Backward Compatible**: All existing free functions, builder methods, and public types remain intact.
- **Zero Performance Regression**: 0-FPS idle, `O(1)` 100k-row build cost, and 0-commit GPU spatial pure-scroll (`try_spatial_pure_scroll`) are strictly preserved.
- **Non-Goals**: No Web DOM/CSS/JS-only concepts (e.g., `rowClass`, `cellRendererSelector` returning HTML strings, ARIA DOM mutation hooks, or React/Angular wrappers).
