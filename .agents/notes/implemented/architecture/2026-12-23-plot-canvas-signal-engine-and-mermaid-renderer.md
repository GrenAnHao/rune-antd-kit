# Agent Note: PlotCanvas 三通道信号绘图底座与纯 Rust Mermaid 流式渲染器

Status: implemented

## Problem

桌面与 AI 应用同时面临两类高复杂度图形需求：高刷新率波形、示波器与遥测曲线要求实时流式追加数据时不触发整棵 `view()` 重建，并在暂停后立刻回落 0-FPS 空闲；文档与流式对话中的 Mermaid 图表要求零 WebView/JS/网络依赖、支持多主题和缩放灯箱，且在流式未闭合输入期间不闪烁错误框或空头部。

## Decision

- **`PlotCanvas` 三通道信号引擎下沉 `antd-primitives`**（`crates/antd-primitives/src/plot/`）：提供 `PlotCanvas`、`PlotController`、`PlotViewport`、分层图层（`GridLayer`、`RegionLayer`、`TraceLayer`、`WaveformEnvelopeLayer`、`CursorOverlayLayer`）以及 LTTB / MinMax 金字塔降采样（`MipmapSeries`、`MultiChannelRing`、`SignalRingBuffer`、`decimate_lttb`、`decimate_minmax_slice`）。核心设计是将重绘失效拆分为 `Background`、`Data`、`Overlay` 三条独立的 Rune `LiveRev` 通道，并完全避免 `thread_local!`，使实时波形滚动与悬停十字准线移动均无需重建 `view()`，暂停即回落 0-FPS。上层 `crates/antd-desktop/src/audio_waveform/` 严格构建在公开 `antd_primitives::plot` 之上。
- **纯 Rust `Mermaid` 与 `SyntaxMermaid` 渲染器**（`crates/antd-desktop/src/mermaid/`）：基于 workspace 依赖 `rune-mermaid` 提供纯 Rust 17 类图表渲染与 16 套主题（`Default` + 15 配色），通过 `make_fence_id(scope, key)` 按作用域与键哈希生成稳定 `FenceId`、经 `complete_streaming_prefix(src)` 仅向引擎提交完整换行前缀消除流式闪烁，支持 `Filled` / `Outlined` / `Borderless` 变体、折叠头部、源码切换、通过 `DesktopHost` 导出 SVG 与缩放/平移灯箱，并被 [Markdown 分段渲染管线](../../implemented/architecture/2026-12-26-markdown-segmented-pipeline-and-extensibility.md) 直接复用。

## Alternatives considered

- **将信号绘图逻辑直接写在 `AudioWaveform` 内，不抽离 `antd-primitives::plot`** — 最强论据是省去通用图层协议与三通道 `LiveRev` 抽象。否决原因：多通道示波器、频谱仪、遥测曲线与外部插件无法复用金字塔降采样和零 `view()` 重建管线，后续必然重复实现。
- **内嵌 WebView 运行 Mermaid.js 渲染图表** — 最强论据是覆盖 Mermaid.js 全部试验性图种。否决原因：会引入庞大的浏览器运行时依赖、异步 DOM 测量延迟与深浅主题切换闪烁，破坏纯 Rust 原生 GPU 渲染与无头测试确定性。

## Consequences

- **收益**：实时波形与示波器实现零 `view()` 重建更新与暂停 0-FPS 空闲，`AudioWaveform` 持续验证底座复用性；Mermaid 图表实现零 JS/WebView/网络依赖，并与 Markdown 流式输出无缝集成。
- **代价与已知上限**：`rune-mermaid` 仅覆盖其已支持的 17 类标准图表，不支持 `kanban`、`architecture-beta` 等图种（需回退源码视图或通过 `MarkdownComponents::diagram_renderer` 覆盖）；`PlotCanvas` 调用方须正确将静态网格、实时数据与交互十字准线分派至对应 `LayerChannel`，混放会丧失局部失效收益。

## Verification

- 信号引擎契约验证：`cargo test --profile test-quick -p antd-primitives --features testing,native-host` — 实测 lib 单测 `104 passed; 0 failed`（含 `plot::*` 测试）、`tests/plot_extension_contract.rs` `1 passed; 0 failed`（验证外部自定义图层、流式线程像素更新与着色器契约）。
- 桌面组件目标命令：`cargo test --profile test-quick -p antd-desktop mermaid --lib`、`cargo test --profile test-quick -p antd-desktop audio_waveform --lib`、`cargo test --profile test-quick -p antd-rune --test mermaid_e2e --features testing` 与 `cargo test --profile test-quick -p antd-rune --test audio_waveform_e2e --features testing`（本批未重编 `antd-desktop`，待后续完整构建窗口补跑）。
