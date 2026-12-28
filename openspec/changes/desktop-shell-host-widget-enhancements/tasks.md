# Tasks

## 1. Extend `AntLocale` & `DesktopHost` (Tray, Save-As, Open-External)

- [ ] 1.1 Add localized `save_to_local` / `open_external` fields to `AntLocale::image` (`crates/antd-tokens/src/locale/`) and `FloatingSprite` / Tray copy to `DesktopLocale`, and extend `DesktopHost` / `HeadlessHost` / `host_native.rs` (`crates/antd-primitives/src/host*.rs`) with default-implemented tray icon management (`upsert_tray_icon`, `set_tray_blink`, `show_tray_balloon`, `remove_tray_icon`), `save_file`, and `open_external`; verify backwards compatibility with `custom_widget_contract` and headless host recording via `cargo test -p antd-primitives --all-features`

## 2. Land `FloatingSprite` & `WindowFrame` Glow/Backdrop Enhancements

- [ ] 2.1 Modularize `crates/antd-desktop/src/window_chrome.rs` by `TitleBar`/`WindowFrame` responsibility if helpful and add active/inactive outer glow borders (`GlowWindow` diffused `blur > 0.0` shadow + border transition) and translucent frosted backdrop mode (`BlurWindow`) to `WindowFrame`; verify focus-toggle glow transition and 0-FPS idle via `cargo test -p antd-desktop window_chrome`
- [ ] 2.2 Implement `FloatingSprite` (`crates/antd-desktop/src/sprite.rs`) with 1:1 `DragSession` movement, `Escape` rollback, optional `slide_anim` viewport-edge magnetic snapping, hover close button & quick-action `Slot`, and `DesktopLocale` tooltips, re-exporting in `antd_desktop::prelude` & `antd_rune::prelude`; verify edge-snap glide, Escape rollback, and 0-FPS post-snap idle via `RuneTestHarness` (`cargo test -p antd-desktop sprite`)

## 3. Backport `ImageBrowser` & Desktop Notification Capabilities to `AntImage` and `Notification`

- [ ] 3.1 Add optional host-backed Save-As and Open-External toolbar buttons (with localized `AntLocale::image` tooltips) to `AntImage` and `ImagePreviewGroup` (`crates/antd-widgets/src/data_display/image*.rs`); verify lightbox button clicks dispatch to `HeadlessHost` and switch `en-US`/`zh-CN` tooltips via `cargo test -p antd-rune --test image_parity`
- [ ] 3.2 Add container-scoped inline stack rendering (`render_in_container`), window-active display filtering, and persistent `Ask` confirm/cancel prompt cards to `NotificationState` (`crates/antd-widgets/src/feedback/notification*.rs`); verify local-pane containment, non-expiring Ask confirm/cancel callbacks, and `en-US`/`zh-CN` button labels via `cargo test -p antd-widgets notification`

## 4. Unified Gallery Integration, DX12 Snapshots & Workspace Gate

- [ ] 4.1 Update `Image`, `Notification`, and `TitleBar & WindowFrame` gallery docs and add the `FloatingSprite & TrayHost` documentation page, vector miniature, and `[tier2-desktop.*]` entry under `examples/antd-gallery`（「组件 -> 桌面原生」分类）, run `uv run --project tools/parity parity manifest` and `parity check`, capture & inspect DX12 `--snap` PNGs, and verify `cargo check --workspace --all-targets` (0 warnings) and `cargo test --workspace`

## Workflow follow-up

- Archive the change with `/opsx-archive` after headless, parity, and DX12 visual checks pass.