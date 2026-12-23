# Delta: desktop-virtual-data-grid

## ADDED Requirements

### Requirement: Zero-spill nested multi-grid scrolling and 3-pane pinned viewport
`VirtualDataGrid` MUST avoid attaching `.clip_rounded` over its scroll viewport and MUST avoid per-row `.sticky_left` / `.sticky_right` when rendering pinned columns in horizontal-scroll flat grids. Instead it SHALL use Rune's axis-split 3-pane viewport (`Left | Center(.scroll_x()) | Right` inside one vertical `.scroll()` with `OverlayScrollBar` `split_axes: true`) when horizontal scrolling and pinned columns are active without spanning rows or row dragging, so neither internal grid scrolling nor rapid outer-page scrolling across 7 stacked grids spills Rune's `SpatialTree` or exceeds `MAX_SPATIAL_NODES`.

#### Scenario: Rapid outer scrolling across 7 stacked grids triggers zero cliff drop
- **WHEN** an outer `.scroll()` container hosts 7 stacked `VirtualDataGrid` instances (including a 100k-row grid with pinned left/right columns, selected rows, and disabled rows) and scrolls rapidly down and back up
- **THEN** scrolling preserves pure-scroll eligibility without per-row sticky spill or `MAX_SPATIAL_NODES` overflow, and mounted row counts stay strictly `O(viewport)`

### Requirement: Constant/selected-proportional header tri-state and cached engine lookups
Header select-all tri-state, single-row checkbox toggling, tree descendant lookup, dynamic row-height layouts, sticky ancestor group rows, formula DAG evaluation, pinned data rows, and cascading Set filter options MUST be served from version-keyed caches inside `WidgetStore` rather than scanning all `N` rows or allocating `O(N)` `String`s on every build or click. `SafeRegex` MUST compile once per search query and run in linear time with bounded recursion depth.

#### Scenario: 100k grid with 2 selected rows rebuilds without allocating 100k row IDs
- **WHEN** a 100,000-row grid with `is_row_disabled` and 2 selected rows renders its header select-all checkbox and handles a single non-Shift row checkbox click
- **THEN** neither header tri-state evaluation nor single checkbox toggling allocates a `Vec<String>` or `HashSet<String>` of all 100,000 rows

## MODIFIED Requirements

### Requirement: Correctness invariants across editing, grouping, formulas, pagination, and exports
- `SingleColumn` and `MultipleColumns` row grouping SHALL resolve group and aggregation columns from `all_columns` even when auto-hidden from display.
- `FilterBuilder`, advanced filter expressions (`||`, `&&`, `==`, unary `+`, `NOT IN`), and formula DAG lexing/evaluation SHALL be UTF-8 char-boundary safe, preserve non-ASCII string literals, and clamp/reject oversized ranges before allocation.
- `FullRow` editing SHALL preserve initial `RichSelect` values and support `Switch`/`Select`/`RichSelect` via the unified `EditSession`.
- All cell mutations (inline edit, FullRow, paste, clear, cut, fill, `Ctrl+D`/`R`/`Enter`, batch commit, undo/redo) SHALL flow through one pipeline enforcing `editable_fn`, disabled rows, `data_orig_index`, validation, `cell_formulas` sync, `MutableRows` `value_setter`, and exact non-contiguous row selection.
- `ensure_row_visible(GridScrollTarget::RowId(..))` and `ensure_column_visible` (both left and right) SHALL operate on live projection indices and shared `col_window.live_x_handle()`.
- `group_row_sticky` and `virtual_columns` SHALL coexist without overwriting scroll handlers; column group headers SHALL align accurately under `virtual_columns`.
- Pagination changes SHALL update `projection_hash` and invalidate `find`, selection caches, and transient range/menu state.
- `.xlsx` export SHALL sanitize/deduplicate sheet names, omit empty `<cols>`, shift formula row references past headers, preserve leading-zero strings, and emit deterministic comments.
- `parse_leading_f64` SHALL handle `.5`, `-.5`, scientific notation, and reject interior-space merging (`"12 34"`); `format_number` and `step_number_draft` SHALL guard non-finite and overflow values.
