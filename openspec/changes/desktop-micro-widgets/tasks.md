# Tasks

## 1. Land `ProgressButton`, `Shield` & `ChatBubble`

- [ ] 1.1 Extend `DesktopLocale` (`en-US` & `zh-CN`) and implement `ProgressButton` (`crates/antd-desktop/src/progress_button.rs`) and `Shield` (`crates/antd-desktop/src/shield.rs`) with `PartModifiers`, WCAG auto-contrast status ink, and `.keyboard_focus_only()`, verifying progress fill interpolation, zero sticky focus, and 8-way Theme×Density×Locale matrix via `RuneTestHarness` (`cargo test -p antd-desktop`)
- [ ] 1.2 Implement `ChatBubble` (`crates/antd-desktop/src/chat_bubble.rs`) supporting Sender/Receiver/System alignments, avatar/timestamp headers, delivery/read/failed-retry states, selectable text, custom rich `Slot` payloads, and `DesktopLocale` status labels; verify retry callback, text selectability, and locale switching via `cargo test -p antd-desktop chat_bubble`

## 2. Land `RunningBlock` & `CoverView`

- [ ] 2.1 Implement `RunningBlock` (`crates/antd-desktop/src/running_block.rs`) with overflow-aware `AutoRun`, continuous loop & `AutoReverse` ping-pong modes, pause-on-hover, and `theme.motion = false` static fallback; verify via `RuneTestHarness` that non-overflowing content stays strictly at 0-FPS idle while overflowing content scrolls and pauses cleanly on pointer hover (`cargo test -p antd-desktop running_block`)
- [ ] 2.2 Implement `CoverView` (`crates/antd-desktop/src/cover_view.rs`) with responsive multi-column cover rows, fixed-topology inline row detail disclosure, `slide_anim` horizontal pointer arrow glide, keyboard arrow/`Escape` navigation, and `PartModifiers<CoverViewPart>`, re-exporting all 5 widgets in `antd_desktop::prelude` & `antd_rune::prelude`; verify same-row arrow glide, cross-row disclosure, and 0-FPS post-settle idle via `cargo test -p antd-desktop cover_view`

## 3. Unified Gallery Integration, DX12 Snapshots & Workspace Gate

- [ ] 3.1 Add interactive documentation pages, schematic vector miniatures, and `[tier2-desktop.*]` parity entries for the 5 micro-widgets under `examples/antd-gallery`（「组件 -> 桌面原生」分类）, run `uv run --project tools/parity parity manifest` and `parity check`, capture and inspect DX12 `--snap` PNGs via `--profile test-quick --features dev-knobs`, and verify `cargo check --workspace --all-targets` (0 warnings) and `cargo test --workspace`

## Workflow follow-up

- Archive the change with `/opsx-archive` after headless, parity, and DX12 visual verification pass.