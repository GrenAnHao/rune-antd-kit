# Tasks: VirtualDataGrid v2 Performance, Correctness & 50% Consolidation Overhaul

## Phase 0 — OpenSpec Baseline
- [x] Create `.openspec.yaml`, `proposal.md`, `design.md`, `tasks.md`, and delta specs under `openspec/changes/virtual-data-grid-v2-perf-overhaul/`

## Phase 1 — Cliff Drop Fix, Hot-Path Speedups & All 17 P0 Bugs
- [x] **1.1** Refactor `Anchor::bind_viewport` (`Rc<Cell<[f32; 4]>>` + `on_layout_any` + `tx.live_only()`) and passive `bind_target`/`bind_target_tx` (`tx.instant()`), preserving `tx.animated()` on clicks; remove `.clip_x()` from `CodeBox::stage`
- [x] **1.2** Remove `.clip_rounded` over `viewport` (corner radii on top/bottom bands); implement Zero-Sticky 3-Pane body (`Left | Center(.scroll_x()) | Right` inside vertical `.scroll()`) with `OverlayScrollBar` (`split_axes: false` + `sync_v`/`sync_h`), `col_window.live_x` direct handle, and combined 1-Pane `on_scroll_offset_handler`; update the 5 internal horizontal-scroll tests
- [x] **1.3** Eliminate hot-path `O(N)` & allocation storms: cached header tri-state (`O(1)`/`O(S)`), skip 100k `disabled_row_ids` on single checkbox click, cached tree descendant ranges, cheap `GridStoreState` sync, guarded/cached pinned data scan, lazy `draggable_rows` IDs, cached `formula_eval`, `O(log G)` `sticky_group_rows_at`, cached `RowHeightLayout`, cached cascading Set filter options, single-compile linear-time `SafeRegex`, `RowRenderSnap` `selected_ids`
- [x] **1.4** Fix all 17 verified P0 bugs (UTF-8 filter builder & Add Rule, UTF-8/mojibake/Range-OOM formula DAG, `||` lexer, `SingleColumn`/`MultipleColumns` grouping over `all_columns`, `ensure_row_visible(RowId)`, `col_window.live_x`, `FullRow` `RichSelect`/`Switch`/`Select`, editable/disabled/validation guards + undo safety, exact non-contiguous row Clear/Cut, `MutableRows` Undo/Redo & Batch Commit, `cell_formulas` sync, `group_row_sticky` + `virtual_columns`, column group header alignment, pagination cache sync, `.xlsx` correctness, `parse_leading_f64` & `format_number`, duplicate element keys)
- [x] **1.5** Phase 1 checkpoint: `cargo check --workspace --all-targets`, `cargo test --profile test-quick --workspace`, `python tools/perf/data_grid_bench.py`

## Phase 2 — ~50% Production LOC Consolidation (`33,032 → ≤17,000`)
- [x] **2A.1** Cluster 1: `GridConfig<T>`, `col_inheritable_fields!`, `ControlledProp<T>`, `apply_column_state_entries`, delete dead fields
- [x] **2A.2** Cluster 8: Unify formula engines (`formula/mod.rs` + `formula/dag.rs` + `expr_lexer.rs` + `autocomplete.rs`)
- [x] **2A.3** Cluster 11: AST-driven `FilterBuilder`, shared ASCII-CI helpers, compact condition dispatch
- [x] **2A.4** Cluster 10: `GridFindOptions` in state/cache, single match iterator, merged `Atom`/`AtomKind`, lazy quantifiers, persistent floating-filter `TextEdit`
- [x] **2A.5** Cluster 9: Unified streaming Excel & PDF writers, coverage-checked font subsetting, effective text export
- [x] **2A.6** Cluster 5: Unified `resolve_projection`, bounded LRU `InfiniteCache`, flat pivot, cached `O(N)` `tree_model.rs`, unified `search_cache`, `AggAcc` finiteness guard
- [x] **2B.1** Clusters 2 & 13: Unified `build_row_bands`, row/pane-level pointer delegation, clean header/group/drag geometry, fix `row_span` cap & `layout_sync` pinning & `column_dnd` hidden preservation & multi-row drag index
- [x] **2B.2** Cluster 4: Unified `EditSession` & `push_anchored_editor_popup`, fix `commit_edit_move` snapshot ordering & `FullWidth` group-edit guard & `stop_editing_when_cells_lose_focus` & `LargeText` caret & `set_note`
- [x] **2B.3** Cluster 6: Unified `apply_cell_mutations`, remove duplicate TSV path & `cell_range` mirror, merge `ranges.rs` sweep-lines, fix `perform_paste` empty selection & `CopyFlashTracker` expiry & drag coordinates
- [x] **2B.4** Cluster 7: Table-driven keyboard dispatch, IME multi-char typing, `note_open` guard, `ensure_row_visible`/`ensure_column_visible` jumps, `selection.rs` dedup & disabled tri-state
- [x] **2B.5** Clusters 3 & 12: Reusable panel/menu/toolbar helpers, persistent Quick Filter/Panel Search `TextEdit`, fix Auto-fit/Size-to-fit/Collapse-All/panel DnD/Pivot callback/toolbar separator/pagination callback, unified `PlotFrame` & sparklines with working tooltips & negative Y-axis

## Phase 3 — Columnar Schwartzian Sort, Zero-Alloc Text & Final Verification
- [x] **3.1** Add Schwartzian columnar sort fast paths and optional zero-alloc `GridColumn::write_text` wired into `SearchTextCache` and exporters
- [x] **3.2** Add `bench_nested_outer_scroll_multi_grid_zero_spill` and comprehensive P0/P1 regression tests
- [x] **3.3** Measure final pure production LOC (`≤17,000` target), run `cargo check --workspace --all-targets`, `antd-rune` feature subset check, `cargo test --profile test-quick --workspace`, `python tools/perf/data_grid_bench.py`
- [x] **3.4** Run Tier-1 parity checks for `anchor` (`uv run --project tools/parity parity run --component anchor`, `parity check`, `pytest tools/parity/tests -q`)
- [x] **3.5** Capture and inspect DX12 `--snap` PNGs (`desktop-data-grid` light/dark/scrolled & `anchor`), check off all tasks, report metrics
