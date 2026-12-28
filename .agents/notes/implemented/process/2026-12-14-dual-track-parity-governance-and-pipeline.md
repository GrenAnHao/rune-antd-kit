# Agent Note: Tier-1 与 tier2-desktop 双轨 Parity 治理与自动化对照流水线

Status: implemented

## Problem

仓库同时承担两项长期目标：一方面对官方 Ant Design v6.7.3（71 个标准组件 / 72 个 `.ref/ant-design` demo 目录）维持 1:1 视觉与交互对齐，另一方面建设面向原生桌面场景的高密度视图与专属扩展组件。若缺乏硬性口径分离，桌面专属演示会被混入官方覆盖率制造虚假 100%，或官方 Tier-1 缺口会被归入桌面扩展绕过像素对照。

## Decision

在 `tools/parity/`（`parity/{manifest,cli,config,baselines,scenarios,web_capture,rune_capture,compare_pixels,compare_tree,compare_motion,report}.py`、`mapping.toml`、`manifest.json`、`coverage.md`）确立双轨治理制度：

- **Tier-1 轨道**：覆盖全部 71 个官方 Ant Design v6.7.3 标准组件。`tools/parity/coverage.md` 记录全部 912 个官方可见 demo（`762 mapped`、`0 missing`、`150 skip`，剔除跳过项后覆盖率 `100.0%`；其中 P0 16 个组件 `229` 可见 / `188 mapped` / `41 skip`）。跳过原因仅限纯 CSS 类名或 CSS-in-JS 演示的 `skip = "no-css-class-model"`。
- **Tier-2 轨道（`tier2-desktop`）**：在 `tools/parity/mapping.toml` 严格限定于 `[tier2-desktop.<suite>]` 表（标注 `verify = "headless+dx12"` 与 `reason`），仅用于原生桌面专属扩展（如 `IdeDense` / `DesktopCompact` 展示、`antd-desktop`、`antd-pro-kit`）。`tools/parity` 在 `manifest` 与 `check` 阶段强制拒绝任何将 Tier-1 官方组件或官方 demo 伪装为 `tier2-desktop` 的配置。
- **验证分流**：Tier-1 走 Playwright Web 捕获与 DX12 `--snap` 捕获（经 `compare_pixels`、`compare_tree`、`compare_motion` 对比）并锁入 `tools/parity/baselines/<c>.json`；Tier-2 跳过 Web Playwright 像素对照，通过 [RuneTestHarness 无头测试基建](../../implemented/testing/2026-12-15-rune-test-harness-and-8way-matrix.md) 与 DX12 `--snap` 捕获验证。

## Alternatives considered

- **单轨要求所有桌面扩展同步编写 Web React 参照页并运行 Playwright 对照** — 最强论据是全仓统一使用同一套像素 diff 指标。否决原因：无边框原生窗口壳、10 万行虚拟网格、系统文件/剪贴板宿主与 `IdeDense` 桌面控件在 Web DOM 中缺乏等价参照，构造替代网页会引入高维护成本且失真。
- **放弃自动化覆盖率账本与像素对照，仅依赖人工目检截屏** — 最强论据是省去 Python/Playwright 管线与 `baselines/*.json` 维护开销。否决原因：71 个组件与 912 个 demo 在持续重构下容易出现静默样式回归或漏映射，人工目检无法守住 1:1 覆盖底线。

## Consequences

- **收益**：Tier-1 覆盖率透明且防伪装，Tier-2 原生桌面演进不受 Web DOM 模型束缚，两轨各有明确的自动化门禁。
- **代价与已知上限**：需要持续维护 `mapping.toml`、`manifest.json`、`baselines/*.json` 及 Playwright 浏览器环境；跨主机字体微渲染差异需要同步维护阈值与捕获脚本。若上游 `.ref/ant-design` 升级大版本，须整体重建官方参照清单与 baseline。

## Verification

- 治理与对照逻辑单测：`uv run --project tools/parity pytest tools/parity/tests -q` — 实测 `45 passed in 1.39s`（含 `test_tier2_governance.py`、`test_manifest.py`、`test_scenarios.py`、`test_compare_pixels.py`、`test_compare_tree.py`、`test_compare_motion.py`、`test_rune_capture.py`）。
- 一致性门禁：`uv run --project tools/parity parity check` 与 `uv run --project tools/parity parity manifest`（涉及 Tier-1 demo 变更时同步刷新 `coverage.md` 与对应 `baselines/<c>.json`）。
