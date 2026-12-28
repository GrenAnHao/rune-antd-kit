# Tasks

## 1. Modularize `DesktopLocale` & Land `PropertyGrid`

- [x] 1.1 Split `crates/antd-desktop/src/locale.rs` (currently ~768 lines) into `crates/antd-desktop/src/locale/` submodules (`< 800` lines each) and add `en-US` / `zh-CN` copy for `PropertyGrid`, `CompareSlider`, `PreviewSlider`, `TimeBar`, `Magnifier`, `ScreenshotOverlay`, and `Ribbon`, verifying locale resolution via `cargo test -p antd-desktop locale`
- [x] 1.2 Implement `PropertyGrid` under `crates/antd-desktop/src/property_grid/` (`mod.rs`, `editors.rs`, `render.rs`) with collapsible categories, live search filter, `DragSession` resizable label column (`Escape` rollback), bottom description pane, built-in typed editors, custom `Slot` editors, and `PartModifiers<PropertyGridPart>`; verify search, Escape column-resize rollback, typed edits, and 8-way Theme×Density×Locale matrix via `RuneTestHarness` (`cargo test -p antd-desktop property_grid`)

## 2. Land `CompareSlider`, `PreviewSlider` & `TimeBar`

- [x] 2.1 Implement `CompareSlider` (horizontal/vertical fixed-inner-size split curtain, anti-aliased concentric handle, `DragSession` + `Escape` rollback, keyboard step, localized Before/After badges) and `PreviewSlider` (hover-only `PreviewPosition` tracking + anchored preview slot popup without mutating committed value) in `crates/antd-desktop/src/compare_slider.rs` and `preview_slider.rs`; verify non-reflowing curtain clip, Escape rollback, hover preview isolation, and 0-FPS idle via `cargo test -p antd-desktop slider`
- [x] 2.2 Implement `TimeBar` in `crates/antd-desktop/src/time_bar.rs` with pointer-anchored wheel span zooming, `DragSession` panning, clipped multi-segment `Hotspots`, tabular timestamp ruler/cursor, and localized time formatting; verify anchor-preserving wheel zoom, hotspot click selection, and 0-FPS post-scrub idle via `RuneTestHarness` (`cargo test -p antd-desktop time_bar`)

## 3. Land `Magnifier`, `ScreenshotOverlay` & `Ribbon`

- [x] 3.1 Implement `Magnifier` (configurable zoom loupe, concentric circular/rounded frame, crosshair, coordinate/color HUD) and `ScreenshotOverlay` (4-rect dimmed cutout mask, draw/move/8-handle `DragSession` resize, `W × H` tabular HUD, localized action bar, `Enter` confirm & `Escape` rollback/cancel) in `crates/antd-desktop/src/magnifier.rs` and `screenshot.rs`; verify loupe activation, 8-handle resize + `Enter`/`Escape` lifecycle, and locale switching via `cargo test -p antd-desktop`
- [x] 3.2 Implement `Ribbon` (`RibbonTab`, `RibbonGroup`, QAT, large/compact command layouts, double-click tab collapse into `PopupFrame` overlay mode, KeyTip badges, and `PartModifiers<RibbonPart>`) under `crates/antd-desktop/src/ribbon/`, re-export all new widgets in `antd_desktop::prelude` and `antd_rune::prelude`, and verify tab indicator glide, collapse-to-popup mode, and KeyTip keyboard navigation via `cargo test -p antd-desktop ribbon`

## 4. Unified Gallery Integration, DX12 Snapshots & Workspace Gate

- [x] 4.1 Add interactive documentation pages, schematic vector miniatures, and `[tier2-desktop.*]` parity entries for the 5 new productivity suites under `examples/antd-gallery`（「组件 -> 桌面原生」分类）, run `uv run --project tools/parity parity manifest` and `parity check`, capture and inspect DX12 `--snap` PNGs via `--profile test-quick --features dev-knobs`, and verify `cargo check --workspace --all-targets` (0 warnings, all `.rs` files `< 800` lines) and `cargo test --workspace`

## Workflow follow-up

- Archive the change with `/opsx-archive` after all headless, parity, and DX12 visual checks pass.