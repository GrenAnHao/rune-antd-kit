# Agent Note: RuneTestHarness 多帧无头测试基建与 8 维矩阵测试策略

Status: implemented

## Problem

单帧瞬时点击或孤立 `Runtime<()>` 无法复现桌面应用中的关键交互缺陷：多帧按住/释放提前失焦、拖拽中途按 `Escape` 回滚、触发器与浮层间悬停间隙闪烁、动效曲线过冲、静态页面空转掉帧以及暗色/高密度/中文模式下的布局或文案断裂。同时，外部自定义组件作者缺少可直接复用的公开测试框架。

## Decision

在 `crates/antd-primitives/src/testing/`（受可选 `testing` Cargo feature 门控，并经 `antd_rune::testing` 重导出）建立统一无头测试基建 `RuneTestHarness<S>`：

- **完整生命周期封装**（`testing/mod.rs`）：捆绑 `rune::Runtime<S>`、`WidgetStore`、`HeadlessHost`、`ThemeConfig`/`AntTheme`、`AntLocale` 与 `AntApp::build`，每帧自动同步 `configure_cx` 与 `UiCtx::finish_frame()`。由于 Rune 视图入口为静态函数指针 `fn(&S, &mut Cx<S>)`，测试桩内部使用按唯一 `window_key` 索引的 `HARNESS_REGISTRY` 路由并在 `Drop` 时清理；该机制严格限定在 `testing` feature 下，不进入生产源码。
- **多帧真实交互驱动**（`testing/drivers.rs`）：提供 `press_hold_release`、`drag_and_cancel_with_escape`、`hover_bridge` 及右键坐标派发驱动，取代脆弱的单帧模拟点击。
- **不变量断言集**（`testing/assertions.rs`）：封装 `assert_no_duplicate_keys`、`assert_no_sticky_mouse_focus`、`assert_focus_returned`、`assert_motion_curve_and_zero_fps_idle`、`assert_motion_and_reduced_motion` 与 `assert_store_gc_clean`。
- **8 维正交矩阵**（`testing/matrix.rs`）：`run_matrix` / `run_matrix_with` 自动巡检 `Light/Dark × Standard/IdeDense × en-US/zh-CN` 共 8 种组合。
- **无 BOM 脚本构造器**（`testing/script.rs`）：`ScriptBuilder` 产出无 BOM UTF-8 JSON（`{"events": [...]}`），用于驱动真机 DX12 `--snap` 与 `--strip` 校验。
- **外部作者黑盒契约**：`crates/antd-primitives/tests/custom_widget_contract.rs` 仅依赖 `antd_tokens`、`antd_primitives`（含 `testing`）与 `rune`，端到端验证外部组件可独立走通多帧交互、动效收敛、8 维矩阵与 GC 回收。

相关机制：[纯 Rust DesktopHost 与 HeadlessHost](../../implemented/architecture/2026-12-15-pure-rust-desktop-host-and-native-host-feature.md)、[双轨 Parity 治理](../../implemented/process/2026-12-14-dual-track-parity-governance-and-pipeline.md)。

## Alternatives considered

- **全部交互验证依赖外部 GUI 自动化与真机 DX12 截屏脚本** — 最强论据是直接经过真实窗口与 GPU 渲染管线。否决原因：执行慢、受窗口焦点与显卡环境影响，无法在毫秒级单测中精确断言 `WidgetStore` 回收计数、逐帧动效曲线单调性与零粘滞焦点。
- **将测试辅助留在各 crate 内部的 `#[cfg(test)]` 私有模块中** — 最强论据是免维护公开 `testing` feature。否决原因：外部集成测试 `tests/` 与第三方自定义组件作者无法复用 `RuneTestHarness` 和 8 维矩阵，会导致各处重复封装 `Runtime`。

## Consequences

- **收益**：交互、动效、0-FPS 空闲、GC 回收与 8 维主题/密度/语言覆盖统一收口为可复用门禁，并向外部作者开放。
- **代价与已知上限**：无头 `Runtime` 不执行真实 DX12 GPU 着色器绘制与系统字体光栅化，像素、渐变、抗锯齿与响应式布局仍必须配合真机 DX12 `--snap` 截屏核查；`HARNESS_REGISTRY` 虽限 `testing` feature 且随 `Drop` 释放，跨线程共享仍受 `window_key` 单线程约束。

## Verification

- `cargo test --profile test-quick -p antd-primitives --features testing,native-host` — 实测 lib 单测 `104 passed; 0 failed`（含 `testing::*` 驱动、断言、8 维矩阵、无 BOM `ScriptBuilder` 及 `motion_assertion_catches_spring_overshoot`）、`tests/custom_widget_contract.rs` `7 passed; 0 failed`、`tests/dnd_kit_contract.rs` `5 passed; 0 failed`、`tests/plot_extension_contract.rs` `1 passed; 0 failed`、doc-tests `8 passed; 0 failed`。
