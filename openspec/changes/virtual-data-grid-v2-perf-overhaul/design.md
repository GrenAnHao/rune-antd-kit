# Design: VirtualDataGrid v2 Architecture

## 1. Zero-Spill Nested Rendering Architecture

### Outer Shell (`Anchor` + `CodeBox`)
- `Anchor::bind_viewport` tracks viewport geometry via `chain_on_layout_any` stored inside `AnchorSpyState` (`vp_rect: [f32; 4]`) and emits `tx.live_only()`. No `.drawn_rect_into` is attached to scroll viewports.
- Passive scroll-spy transitions in `Anchor::bind_target` and `Anchor::bind_target_tx` emit `tx.instant()` so crossing sections during fast scroll never starts 300ms `matched` animations that clear `pure_scroll_stamp`. Explicit clicks in `press_handler` retain `tx.animated()` for smooth glide and ink-bar motion (preserving Tier-1 parity and `anchor_two_way` tests).
- `CodeBox` removes `.clip_x()` on `stage` so `pinh_clips.1` stays `NO_CLIP` around nested `VirtualDataGrid` instances.

### `VirtualDataGrid` 3-Pane Zero-Sticky Body
- Outer `frame` keeps `.radius(r)` and `.border(1.0, border_color)` without `.clip_rounded(r)`. Top-most child band gets `.corners([inner_r, inner_r, 0.0, 0.0])`; bottom-most child band gets `.corners([0.0, 0.0, inner_r, inner_r])`.
- When `allow_h && (has_left || has_right) && !has_spanning_rows && !draggable_rows`:
  - Outer `viewport` (`{key}-viewport`): vertical-only `.scroll(ScrollSpec { stick_bottom: false })`.
  - Inner `row().key("{key}-panes")` contains:
    - Left fixed `col` (`{key}-left-pane`, width `left_pinned_width`) with `virtual_rows` rendering system + left columns.
    - Center horizontal scrollport (`{key}-h-viewport`, `.grow(1.0).min_w(0.0).scroll_x()`) containing `virtual_rows` rendering lead spacer + visible center columns + trail spacer.
    - Right fixed `col` (`{key}-right-pane`, width `right_pinned_width`) with `virtual_rows` rendering right columns.
  - Zero `.sticky_left`/`.sticky_right` nodes; at most 2 scroll `SpatialNode`s per grid.
  - Canonical `{key}-row-{id}` key attaches to the primary pane (center if center columns exist, else left); secondary panes use `-L` / `-R` suffixes.
  - `OverlayScrollBar` uses `split_axes: true`, syncing vertical track via `sync_v` on `{key}-viewport` and horizontal track via `sync_h` on `{key}-h-viewport`.
  - `col_window.live_x` shares `state.col_window.live_x_handle()`.
- Fallback 1-Pane mode (`!use_3pane`) uses `.scroll_xy()` (or vertical `.scroll().clip_x()` when `!allow_h`) with a single combined `on_scroll_offset_handler` handling both `virtual_columns` re-anchoring and `group_row_sticky`.

## 2. Hot-Path Data Structures & Caches (Zero `thread_local!`)

All caches live inside `GridStoreState` (instance-isolated via `WidgetStore`):
- `selectable_count_cache` keyed by `(scope, data_identity_hash, proj_hash)`. Header tri-state runs `O(1)` when `is_row_disabled.is_none()` and `O(S)` via cached `id_to_orig_cache` when rows are selected.
- `row_id_to_display` resolved lazily via `id_to_orig_cache` + projection reverse index without rebuilding a 100k `HashMap` every build.
- `RowHeightLayout` cached by `(proj_hash, row_height_bits, group_row_height_bits, auto_height_col_widths_hash)`.
- Sticky group interval table `Vec<(usize, u32, usize)>` for `O(log G)` `sticky_group_rows_at`.
- `formula_eval` cached by `(data_identity_hash, cell_formulas_rev, all_columns_sig)`.
- `pinned_data_cache` computed only when `is_row_pinned.is_some() || !pinned_data_rows.is_empty()` and invalidated by data/pin hash.
- Set filter cascading options cached by `(data_identity_hash, other_filters_hash, col_id)` and computed only when column menu or filter panel is open.
- `SafeRegex` compiled once into `FindIndex`, scanning in linear time with reusable scratch buffers and recursion depth limit `64`.
- `RowRenderSnap` snapshots `selected_ids: Option<Rc<BTreeSet<String>>>` once per frame, eliminating per-row `store.read_with`.
- `GridColumn` supports optional zero-alloc `write_text(&T, usize, &mut String)` used by `SearchTextCache` and exporters; sorting uses Schwartzian key pre-extraction (allocation-free numeric fast path).

## 3. 13-Cluster Consolidation Architecture (`33,032 → ≤17,000` prod LOC)

1. **Config/Column/State**: Shared `GridConfig<T>` + `PaginationConfig`, `col_inheritable_fields!` macro, `ControlledProp<T>`, unified `apply_column_state_entries`.
2. **Row Bands & Pointer Delegation**: Single `build_row_bands` across data, aligned group/footer/total, pinned data, pinned summary, and header rows; row/pane-level click/double-click/drag delegation via `resolve_col_at_x`.
3. **Reusable Panel/Menu/Toolbar Controls**: `mini_btn`, `toggle_pill`, `side_panel_shell`, `column_checkbox_section`, single `ordered_column_ids`, single `compute_auto_fit_width`.
4. **Unified `EditSession`**: Merge `editing` + `row_editing` into `EditSession { target, focused_col, cells }` and share `push_anchored_editor_popup`.
5. **Row Model / Infinite / Pivot / Tree / SearchCache**: Unified projection loop, bounded LRU `InfiniteCache` (64 blocks, visible-only initial fetch), flat `Vec<AggAcc>` pivot, cached `tree_model.rs` (`O(N)` `from_nested_tree`), unified `search_cache` builders.
6. **Unified `apply_cell_mutations`**: Single pipeline for editable/disabled/data-row checks, validation, `cell_formulas`, `batch_edits`, `mutable_handle` + `value_setter`, `on_cell_change`, flash, projection/find invalidation, and atomic undo; drop redundant `cell_range` mirror; merge `ranges.rs` sweep-lines.
7. **Keyboard & Selection**: Table-driven shortcut dispatch, IME multi-char typing, `note_open` guard, `ensure_row_visible` + `ensure_column_visible` for jumps past overscan.
8. **Unified Formula Engine**: Both calculated columns and cell A1 formulas share `expr_lexer` (extended with A1/Range tokens), one AST/evaluator over `GridCellValue`, and one function registry driving `autocomplete`.
9. **Unified Exporters**: Single streaming single/multi-sheet XLSX writer (1-table CRC32, sanitized sheet names, shifted formula refs) and single PDF page/assembler (`PdfCellEncoder`, coverage-checked cached font subsetting, `/ToUnicode` dedup).
10. **Find & SafeRegex**: `GridFindOptions` directly in state/cache keys, single match iterator, merged `Atom`/`AtomKind`, lazy quantifiers, persisted floating-filter `TextEdit`.
11. **Filter AST & Visual Builder**: `FilterBuilderNode::from_expression` built directly from `filter_expr::Expr` AST; shared ASCII-CI helpers; `||`/`&&`/`==`/unary `+`/`NOT IN`.
12. **Charts & Sparklines**: Shared `PlotFrame` with `min_v..max_v` Y-axis, clickable tooltip elements (no `.inert()`), `Shape::stroke` line chart, unified sparkline normalizer.
13. **Header / Group / Drag Geometry**: Shared `collect_level_groups` over visible window, shared pointer-to-`(row, col)` geometry using `RowHeightLayout` + column prefix sums.
