# Tasks

## 1. Land `WaveProgressBar` WGSL Shader & `CirclePanel` / `HoneycombPanel`

- [ ] 1.1 Extend `DesktopLocale` (`en-US` & `zh-CN` unit/a11y labels) and implement `WaveProgressBar` (`crates/antd-desktop/src/wave_progress.rs`) using `OnceLock<ShaderSpec>` WGSL SDF dual-sine wave shader with `clock = false` deactivation at `0%`, `100%`, and `theme.motion = false`; verify 0%/100% 0-FPS idle settle, intermediate wave active clock, and 8-way matrix via `RuneTestHarness` + DX12 `--snap` inspection (`cargo test -p antd-desktop wave_progress`)
- [ ] 1.2 Implement `CirclePanel` and `HoneycombPanel` (`crates/antd-desktop/src/topology_panels.rs`) with polar cardinal placement and axial hexagonal spiral placement + `PartModifiers`; verify exact 4-point cardinal coordinates, 7-node honeycomb ring non-overlap, child clickability, and 0-FPS idle via `cargo test -p antd-desktop topology_panels`

## 2. Land `FlipClock`, `AnimationPath`, `OutlineText` & `CoverFlow`

- [ ] 2.1 Implement `FlipClock` (`crates/antd-desktop/src/flip_clock.rs`) supporting time & countdown modes, changed-digit-only split-flap transitions, tabular numerals, and localized unit captions; verify digit rollover isolation, locale unit switching, and post-flip 0-FPS idle via `cargo test -p antd-desktop flip_clock`
- [ ] 2.2 Implement `AnimationPath` (`crates/antd-desktop/src/animation_path.rs` with arc-length SVG polyline stroke progression, one-shot 0-FPS settle & loop mode) and `OutlineText` (`crates/antd-desktop/src/outline_text.rs` with high-contrast stroke ring + `.a11y_hidden()` backing layers); verify one-shot completion 0-FPS settle and Light/Dark stroke contrast via `cargo test -p antd-desktop`
- [ ] 2.3 Implement `CoverFlow` (`crates/antd-desktop/src/cover_flow.rs`) with painter-ordered stepped perspective wings, `Loop` shortest-ring wrapping, side-card click & `jump_to`, wheel/arrow navigation, and `PartModifiers<CoverFlowPart>`, re-exporting all new widgets in `antd_desktop::prelude` & `antd_rune::prelude`; verify loop wrap-around, zero-overshoot glide, and 0-FPS post-glide idle via `cargo test -p antd-desktop cover_flow`

## 3. Unified Gallery Integration, DX12 Filmstrips & Workspace Gate

- [ ] 3.1 Add interactive documentation pages, schematic vector miniatures, and `[tier2-desktop.*]` parity entries for the new visual & topology suites under `examples/antd-gallery`（「组件 -> 桌面原生」分类，将含连续演示动画的文档页按规同步登记进 `gallery_patrol_71.rs` 连续动效白名单并校验离开页面后回归 0-FPS）, run `uv run --project tools/parity parity manifest` and `parity check`, capture & inspect DX12 `--snap` / `--strip` PNGs, and verify `cargo check --workspace --all-targets` (0 warnings) and `cargo test --workspace`

## Workflow follow-up

- Archive the change with `/opsx-archive` after headless, parity, and DX12 GPU shader/filmstrip verification pass.