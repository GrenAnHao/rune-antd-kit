# Design: AG Grid Reference Complete API Alignment

## 1. Unified `GridHandle` & Zero-Allocation `O(1)` Runtime Bridge

- `GridHandle` is a lightweight `Clone` value holding `(store: WidgetStore, scope: String, key: String)`. No `thread_local!` or global `OnceLock<Mutex<...>>` registries are used.
- During `VirtualDataGrid::build`, a `StoredRuntimeBridge` is stored inside `GridStoreState` containing `O(1)` closures cloned over `Rc<GridShared<T>>`. It never materializes `Vec<GridRowNode>` eagerly for 100k-row tables; iteration methods (`for_each_node_after_filter_and_sort`, `for_each_leaf_node`, `displayed_row_at`, `row_node`) resolve rows lazily through `ProjectedRows`, `RowHeightLayout`, and `GridRows<T>`.
- Scroll-tick telemetry (`last_scroll_y`, `last_viewport_h`, `last_rendered_range`) is stored in `Cell` fields on `GridScrollSyncHandles` (already allocated under `{key}/sb_sync`) rather than `GridStoreState`, so scrolling never clones or dirties `GridStoreState`.

## 2. Master-Detail Registry (`GridDetailGridInfo`)

- When `DisplayRowRef::Detail` builds a child subtree, the parent pushes `(parent_scope, parent_key, master_row_id)` onto a `WidgetStore` marker slot (`"__antd_grid_active_detail_parent__"`) and restores the previous marker immediately after the closure returns (supporting nested master-detail).
- Any child `VirtualDataGrid::build` observes that marker (or an explicit `.parent_master_grid(scope, key, master_row_id)`) and registers `(child_scope, child_key)` in the parent's `GridStoreState::detail_grids`.

## 3. Read-Only Edit Chokepoint

- `GridEditSource` classifies every edit attempt (`Inline`, `FullRow`, `Paste`, `Fill`, `Clear`, `Api`, `BatchCommit`).
- Inside `emit_cell_change_with_source`, when `shared.read_only_edit` is enabled, the grid computes `old_value`, skips `GridMutableRows` mutation, skips batch staging, skips `on_cell_change`, and emits `on_cell_edit_request(sa, &GridCellEditRequest { ... }, tx)`.

## 4. Scroll Performance & Zero-Commit Pure-Scroll Guard

- `on_body_scroll` is strictly gated: when `None`, the scroll callback keeps the existing `tx.live_only()` path without reading or cloning `GridStoreState` or invoking user closures.

## 5. Async Transaction Auto-Flush

- `GridMutableRows<T>` tracks `pending_since_ms: RefCell<Option<f64>>` and `async_wait_ms: Cell<u64>` (default `50`).
- `flush_async_if_due(now_ms, row_key)` flushes the queued ops once `now_ms - since >= async_wait_ms`, returning `Option<GridTransactionResult>` and firing `on_async_transactions_flushed`.
- When the queue is empty, zero timers or animations are scheduled (strict 0-FPS idle).

## 6. Cross-Grid Row Drop Zone

- Registered `GridRowDropZone` entries are stored in `WidgetStore` under `"__antd_grid_drop_zones__"` keyed by target grid key (zero `thread_local!`).
- Both pointer drag completion outside the source grid and `dispatch_row_drop_to_zone` share the same lookup and dispatch helper.

## 7. Column/DataType Composition Priority

When resolving `GridColumn<T>` during `build()`:
1. `default_col_def` (lowest)
2. `data_type_definitions` (walking `extends` chain up to depth 8 to guard against cycles)
3. `column_types` matching `col.col_types` in declared order
4. Explicit per-column fields on `GridColumn<T>` (highest)

`default_col_group_def` is applied recursively to `GridColumnGroup` nodes for unset optional defaults.
