# Agent Note: 六 Crate 无环分层工作区与 antd-rune 特性门控门面

Status: implemented

## Problem

若将全部 Token、基础原语、71 个标准 Ant Design 组件、700+ 官方矢量图标、重型桌面组件（`VirtualDataGrid`、`Dock`、`Mermaid`、`Markdown`、`brand_icons`）和企业级 Pro 构建器置于单一 crate 中，任意局部修改都会触发全量重编译，无法由编译器阻止底层原语反向依赖上层组件，且纯基础层或自定义组件作者会被迫承担全量图标与桌面组件的编译和体积开销。

## Decision

工作区物理拆分为严格无环的 6 个库 crate（`Cargo.toml`），由 Cargo 依赖图将分层固化为编译器级约束：

```text
antd-tokens -> antd-primitives -> {antd-widgets, antd-desktop} -> antd-pro-kit -> antd-rune
```

- **`antd-tokens`**：零 UI 节点构建依赖，承载色彩/sRGB 算法、`SeedToken` / `AntTheme` / `DensityProfile` / `CustomToken`、`AntLocale` / `CustomLocale` 与日期时间模型。
- **`antd-primitives`**：承载 `UiCtx`、`OverlayCollector` / `AntApp`、`WidgetStore`、`DesktopHost`（及可选 `native-host`）、`AntIcon` 与内置高频核心图标（`core_icons`）、全部 `primitives/*`、`dnd`、`plot` 与可选 `testing` 特性。
- **`antd-widgets`**：承载 71 个 Tier-1 标准组件，按 `general`、`layout`、`navigation`、`data-entry`、`data-display`、`feedback`、`other`、`tree-transfer`、`widgets-full` 与 `full-icons` 拆分 Cargo features。
- **`antd-desktop`**：与 `antd-widgets` 保持兄弟隔离（不反向也不跨兄弟强依赖 71 个标准组件），承载桌面专属套件、`DesktopLocale` 与默认开启的可选 `brand-icons` feature。
- **`antd-pro-kit`**：承载可复用的 `SchemaForm`、`CrudToolbar` 与 `ProLocale`。
- **`antd-rune`**：统一门面 crate，`default = ["widgets-full", "desktop", "full-icons"]`，支持按需关闭默认特性并组合 `general`..`other`、`widgets-full`、`desktop`、`pro`、`native-host`、`full-icons`、`testing`，要求每一特性子集均零编译警告；下游经 `antd_rune::prelude::*` 保持源码稳定。

相关机制：[共享基元与 Rune 不变量](../../implemented/architecture/2026-12-15-shared-primitives-and-rune-rendering-invariants.md)、[统一 AntIcon 与 brand_icons 分层](../../implemented/architecture/2026-12-26-unified-anticon-and-brand-icons-layering.md)、[RuneTestHarness 与外部契约测试](../../implemented/testing/2026-12-15-rune-test-harness-and-8way-matrix.md)。

## Alternatives considered

- **维持单 crate 目录模块化，仅靠代码评审约束单向依赖** — 最强论据是省去跨 crate 重导出与 Cargo feature 传播样板。否决原因：缺乏编译器级单向依赖防线，容易出现原语层误引业务组件，且无法为外部自定义组件作者独立编译轻量的 `antd-tokens` + `antd-primitives` 子集。
- **按组件拆分为 70+ 个独立微 crate** — 最强论据是达到理论最小单组件编译粒度。否决原因：Cargo 元数据解析、跨 crate 版本同步与内部交叉复用（如 `Table` 复用 `Pagination`、`Checkbox`、`Spin`）的维护代价过高。

## Consequences

- **收益**：编译器强制锁死无环 DAG；最小构建与自定义组件开发无需编译 71 个标准组件和全量图标；兄弟 crate 共享能力被迫下沉至 `antd-primitives`。
- **代价与已知上限**：新增跨 crate 公共类型需同步维护 `antd-primitives` 与 `antd-rune` 两处重导出和 `prelude`；`antd-widgets` 内部分类交叉引用必须精确声明 feature 依赖链并在多特性子集下验证零警告；`antd-rune` 默认开启 `desktop` 与 `full-icons`，体积或编译耗时敏感的下游须显式使用 `default-features = false`。

## Verification

- 底层零上层依赖闭环：`cargo test --profile test-quick -p antd-tokens`（unit `24 passed`、doc-tests `4 passed`）与 `cargo test --profile test-quick -p antd-primitives --features testing,native-host`（lib `104 passed`、`tests/custom_widget_contract.rs` `7 passed`、`tests/dnd_kit_contract.rs` `5 passed`、`tests/plot_extension_contract.rs` `1 passed`、doc-tests `8 passed`）。
- 全工作区与门面特征子集检查：`cargo check --workspace --all-targets` 与 `cargo check -p antd-rune --no-default-features` 等子集组合（本批未重编 `antd-desktop` / 全工作区）。
