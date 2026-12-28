# Agent Note: Rune 原生无边框窗口（TitleBar / WindowFrame）与 titlebar_top_inset 跨层透传

Status: implemented

## Problem

无边框桌面窗口面临三类平台与架构约束：仅靠鼠标事件手动模拟窗口拖拽会丢失 Windows 原生 Aero Snap、双击最大化、系统右键菜单与 Windows 11 Snap Layouts；文档页内嵌的模拟窗口预览若启用真实 OS 拖拽会直接拖走宿主窗口；且 `Modal`、`Drawer` 与各类图片/图表灯箱若不感知活跃自定义标题栏高度，会遮挡顶部原生窗口按钮或迫使每个调用点手工传入偏移像素。

## Decision

1. **上下文同步实时窗口指标**（`crates/antd-primitives/src/context.rs`）：`UiCtx` 携带 `Option<WindowChromeState>`（经 `with_rune_window` 或 `with_rune_window_titlebar_height` 从 `rune::Cx` 同步 `ChromeInsets`、`focused`、`maximized`、`full_screen`、`decoration_mode`、`tiled_edges` 与 `window_actions`，并同步标题栏按钮前景色）。`UiCtx::titlebar_top_inset() -> f32` 返回当前无边框标题栏顶部安全留白（使用原生 OS 边框时返回 `0.0`）；`without_window_chrome()` 清除窗口状态，供文档页内的模拟窗口隔离宿主状态。
2. **原生与模拟双模式自适应**（`crates/antd-desktop/src/window_chrome/{mod,frame}.rs`）：
   - `CaptionStyle::Auto` 经 `resolve_for_chrome` 在检测到非零 `ChromeInsets`、全屏或服务端装饰时自动解析为 `Native`（仅按 `leading`/`trailing` 预留空间并保留 Rune/OS 按钮及 Windows 11 Snap Layouts），否则按平台回退 `MacOs` 或 `Windows` 自绘按钮。
   - `TitleBarDragMode::Auto` 在绑定真实 Rune 窗口时启用原生 `.window_drag()` / `.window_drag_only()` / `.window_drag_thresholded()` 并保持空白间隔区裸露以保留 `HTCAPTION` 语义；未绑定真实窗口（模拟预览或无头测试）时自动回退 `HostAction` 模式，经 `DesktopHost` 与 `WidgetStore` 处理动作而不影响宿主窗口。
   - `WindowFrame` 根据 `os_managed_frame`、`maximized`、`full_screen` 与 `tiled_edges` 自动去重外框圆角与 1px 边框，仅在非托管无边框窗口下挂载 `.window_resize(...)` 边缘与角落热区条；提供 `sync_rune_caption_labels(&AntLocale)` 同步原生按钮无障碍标签。
3. **浮层顶距自动避让**：`Drawer`、`Modal`、`Markdown` 与 `Mermaid` 灯箱统一读取 `cx.titlebar_top_inset()` 设定顶边 `pin(..., Some(top_inset), ...)`，消除逐组件手写标题栏高度偏移。

相关机制：[UiCtx 上下文](../../implemented/architecture/2026-12-15-uictx-overlay-collector-and-memo-replay.md)、[纯 Rust DesktopHost](../../implemented/architecture/2026-12-15-pure-rust-desktop-host-and-native-host-feature.md)、[Markdown 图片灯箱](../../implemented/architecture/2026-12-26-markdown-segmented-pipeline-and-extensibility.md)。

## Alternatives considered

- **完全屏蔽系统装饰，所有平台统一使用自绘按钮与 `WindowAction::StartDrag` 手动拖拽** — 最强论据是跨平台像素与逻辑完全一致。否决原因：丧失 Windows 11 Snap Layouts、Aero Snap 停靠与系统右键菜单，且高 DPI 与边缘平铺状态需大量平台特判。
- **不在 `UiCtx` 中暴露 `WindowChromeState` / `titlebar_top_inset()`，改为每个覆盖层手动传入 `top_offset`** — 最强论据是减少 `UiCtx` 字段。否决原因：十余类全屏或侧边覆盖层只要漏传一处就会遮挡标题按钮，且内嵌模拟窗口无法统一屏蔽宿主偏移。

## Consequences

- **收益**：真机无边框窗口保留原生系统交互；文档内嵌模拟窗口零误触宿主窗口；全库浮层与灯箱自动避让活跃标题栏高度。
- **代价与已知上限**：真实无边框应用必须在根视图调用 `UiCtx::with_rune_window` 或 `with_rune_window_titlebar_height`，若漏调则会退回 `HostAction` 且 `titlebar_top_inset()` 返回 `0.0`；文档内嵌模拟窗口预览必须调用 `without_window_chrome()`，否则会继承宿主窗口的焦点与最大化状态。

## Verification

- 基础上下文验证：`cargo test --profile test-quick -p antd-primitives --features testing,native-host` — 实测 lib 单测 `104 passed; 0 failed`（含 `UiCtx` 与 `WindowChromeState` 测试）。
- 桌面组件目标命令：`cargo test --profile test-quick -p antd-desktop window_chrome --lib` 与 `cargo test --profile test-quick -p antd-rune --test desktop_suite_e2e --features testing`（本批未重编 `antd-desktop`，待后续完整构建窗口补跑）。
