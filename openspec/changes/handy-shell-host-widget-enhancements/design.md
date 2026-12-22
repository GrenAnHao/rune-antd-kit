# Design

## Context

动机见 `proposal.md` - Why，行为契约见 `specs/` 下 1 个新能力与 4 个增量修订规范。本变更横跨 `antd-tokens`（补充图片另存/外部打开多语言词条）、`antd-primitives`（`DesktopHost` 扩展托盘与另存/打开默认应用）、`antd-widgets`（`AntImage` 工具栏与 `Notification` 局部容器/询问卡片反哺）以及 `antd-desktop`（`WindowFrame` 外辉光/磨砂与 `FloatingSprite` 组件），严格维持单向无环 Crate 依赖链与内聚的 Rust 模块边界。

## Goals / Non-Goals

**Goals:**
- `DesktopHost` 所有新增接口提供默认无副作用空实现（`NoopHost`）与可编程记录桩（`HeadlessHost`），保证默认特性零 OS 依赖、零弹窗阻塞测试。
- 若外辉光与磨砂增强使 `TitleBar` 与 `WindowFrame` 职责分化明显，可按组件语义拆分 `window_chrome` 子模块（不因物理行数做无语义切割）。
- `NotificationState` 的局部内联挂载与现有全局 `OverlaySink::notifications` 复用同一卡片渲染与进度/堆叠逻辑，零代码重复。

**Non-Goals:**
- 不在默认构建中绑定特定操作系统的 Win32 `Shell_NotifyIconW` `unsafe` FFI；真实 OS 托盘适配器如接入须置于可选 `native-host` 边界之后且维持工作区 `#![forbid(unsafe_code)]`。

## Decisions

### Decision 1: 向后兼容的 `TrayIconProvider` 与文件落地默认方法扩展

- **方案**：
  - 在 `crates/antd-primitives/src/host.rs` 中定义 `TrayIconSpec`、`TrayBalloon`（`NoticeKind` / 标题 / 正文）及 `TrayIconProvider`（合并入 `DesktopHost` 或提供默认空实现的宿主方法：`upsert_tray_icon`、`remove_tray_icon`、`set_tray_blink`、`show_tray_balloon`），并在 `FileDialogProvider` 增加默认返回 `None`/`false` 的 `save_file(&self, opts: &FileDialogOptions) -> Option<PathBuf>` 与 `open_external(&self, target: &Path) -> bool`。
  - 在 `HeadlessHost` 中记录 `tray_icons`、`tray_balloons`、`saved_paths`、`opened_externals` 供 `RuneTestHarness` 直接断言；在 `host_native.rs`（`native-host`）提供对应的异步/钩子桥接（如对接 `Tx::save_file`）。

### Decision 2: 拆分 `window_chrome` 并增加双态辉光外框与磨砂透传材质

- **方案**：
  - 将 `crates/antd-desktop/src/window_chrome.rs`（792 行）拆分为 `window_chrome/mod.rs`（`TitleBar`）与 `window_chrome/frame.rs`（`WindowFrame`）。
  - `WindowFrame` 新增 `.glow(active_color, inactive_color)`（使用 `blur > 0.0` + `.shadow_outside()` 扩散辉光配合 1px 边框色平滑插值）与 `.translucent_backdrop(alpha, blur_px)`（配合 `AntApp::transparent()` 透出磨砂底色）。

### Decision 3: `FloatingSprite` 视口磁吸与 `AntImage` / `Notification` 原地反哺

- **方案**：
  - `FloatingSprite`：通过 `DragSession` 在 `OverlaySink::popups`（或专属悬浮层）按绝对 `(x, y)` 定位，释放指针时若 `edge_snap == true` 则将目标 `x` 更新为 `margin` 或 `viewport_w - sprite_w - margin` 并借 `slide_anim(theme)` 平滑吸附，到位后 0-FPS 休眠。
  - `AntImage`：开启 `.desktop_file_actions(true)`（或绑定自定义回调）后，在 `image_modal.rs` 底部工具栏追加 `SAVE` 与 `EXPORT/EXTERNAL` 两个图标按钮，文案取自 `cx.locale().image.{save_to_local, open_external}`，点击调用 `cx.host().save_file(...)` / `open_external(...)`。
  - `NotificationState`：新增 `open_ask(key, title, desc)`（`duration = None` 持久不超时，渲染底部由 `cx.locale().common.{ok, cancel}` 驱动的确认/取消按钮，回调按 `(state, key, confirmed, tx)` 分发）以及 `render_in_container(&self, cx, ...)` 直接返回局部锚定 `El` 供任意分栏/停靠面板内嵌挂载，并支持 `.only_when_window_focused(window_focused)` 过滤非激活态展示。

## Risks / Trade-offs

- **[Risk] 在 `DesktopHost` / `FileDialogProvider` 新增方法破坏外部自定义 `DesktopHost` 实现** → **Mitigation**: 新增的托盘、`save_file` 与 `open_external` 方法均提供安全的默认无操作实现（Default trait methods），确保既有 `DesktopHost` 实现（包括 `custom_widget_contract.rs` 黑盒测试桩）无需修改即可继续编译通过。