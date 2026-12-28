# Agent Note: 纯 Rust DesktopHost 能力抽象与可选 native-host 特性隔离

Status: implemented

## Problem

桌面组件（`Upload`、`FilePicker`、代码与表格复制、`TitleBar` 窗口控制、`Mermaid` SVG 导出、根级粘贴与拖放文件）需要调用文件/目录选择器、剪贴板读写与窗口管理动作。若组件直接依赖阻塞式 OS 对话框库或平台系统 API，无头自动化测试会被真实弹窗阻塞而失去确定性，且默认构建会被迫链接平台原生依赖或引入 `unsafe` 代码。

## Decision

在 `crates/antd-primitives/src/host.rs` 定义纯 Rust 组合 trait `DesktopHost: FileDialogProvider + ClipboardProvider + WindowControlProvider`，要求全部组件仅经 `cx.host()` 请求宿主能力：

- **同步与非阻塞双接口**：文件侧提供 `pick_files`、`pick_folder`、`save_file` 及非阻塞 `request_files`、`request_folder`、`request_save_file`、`attach_file_drop`、`load_image_file`、`load_image_bytes`；剪贴板侧提供 `read_clipboard_text`、`write_clipboard_text`、`request_clipboard`、`request_write_clipboard`、`attach_root_paste`；窗口侧通过 `WindowAction::{Minimize, ToggleMaximize, Close, StartDrag}` 提供 `window_action` 与直通事务方法 `dispatch_tx(&mut Tx)`。跨异步/同步回调通过类型擦除的 `HostState<'_>` 传递应用状态。
- **内置零弹窗纯 Rust 实现**：`NoopHost`（零分配空实现，用于 `UiCtx::standalone`）与 `HeadlessHost`（可脚本化队列 `push_files`、`push_folder`、`set_clipboard_text`、`window_actions()`，用于确定性无头测试断言）。
- **可选 `native-host` 隔离**（`crates/antd-primitives/src/host_native.rs`）：真实原生适配位于可选 Cargo feature `native-host` 后，全文件维持 `#![forbid(unsafe_code)]`，提供可插拔闭包适配器 `NativeHost` 以及基于 Rune 异步原生对话框、OS 拖放、剪贴板和 GPU `ImageCache`（配合 `Waker` 唤醒）的 `RuneNativeHost<S>`。默认构建不启用 `native-host` 且不链接外部 OS 对话框 crate。

相关机制：[UiCtx 上下文](../../implemented/architecture/2026-12-15-uictx-overlay-collector-and-memo-replay.md)、[无边框窗口集成](../../implemented/architecture/2026-12-16-frameless-window-chrome-and-top-inset.md)、[RuneTestHarness](../../implemented/testing/2026-12-15-rune-test-harness-and-8way-matrix.md)。

## Alternatives considered

- **在组件内直接调用 `rfd` / `arboard` 等原生 OS crate** — 最强论据是省去 `DesktopHost` 抽象层，组件开箱即具备系统弹窗。否决原因：阻塞式原生弹窗无法在无头测试中拦截或脚本化，且默认构建会被迫承担跨平台原生链接依赖。
- **在 `UiCtx` 上分别挂载文件、剪贴板、窗口三组独立可选回调** — 最强论据是调用方可按需只填单类回调。否决原因：构造与传递 `UiCtx` 的样板显著增多；合并为单一 `Rc<dyn DesktopHost>` 并在 `native-host` 下整体替换实现更利于测试桩与原生宿主切换。

## Consequences

- **收益**：所有涉及文件、剪贴板与窗口控制的组件均可在无头测试中零弹窗确定性断言；默认构建零外部 OS 对话框依赖且全仓保持 `#![forbid(unsafe_code)]`。
- **代价与已知上限**：`RuneNativeHost<S>` 绑定应用状态类型 `S`，且异步缩略图解码唤醒需宿主在 `AppSpec::setup` 中显式调用 `set_waker`。未开启 `native-host` 或采用 `NoopHost` 时文件选择返回空结果，真实桌面二进制须显式启用 `native-host` 并挂载 `RuneNativeHost<S>` 或自定义 `DesktopHost`。

## Verification

- 单元测试与特性编译：`cargo test --profile test-quick -p antd-primitives --features testing,native-host` — 实测 lib 单测 `104 passed; 0 failed`（含 `host::tests` 与 `host_native` 编译）；实机剪贴板探针 `tests/clipboard_native_probe.rs` 为 opt-in 忽略测试（`1 ignored`，防止自动覆盖用户系统剪贴板）。
