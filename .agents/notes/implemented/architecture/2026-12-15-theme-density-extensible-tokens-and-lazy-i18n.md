# Agent Note: 四档桌面密度、TypeId 开放扩展 Token 与惰性国际化架构

Status: implemented

## Problem

桌面与 IDE 工作台需要在同一套 Ant Design 视觉语义下支持从 Web 32px 到高密度 24px 的控件缩放、不发生数字抖动的等宽数字排版、下游与桌面子系统的类型安全自定义 Token，以及支持同一窗口内局部子树并排切换中英文且杜绝硬编码默认文案的国际化机制。

## Decision

1. **四档 `DensityProfile` 与等宽数字**（`crates/antd-tokens/src/theme/density.rs`、`token.rs`）：提供 `Standard`（`controlHeight: 32px` / `fontSize: 14px`）、`Compact`（`28px` / `13px`，向后兼容 `ThemeAlgorithm::Compact`）、`DesktopCompact`（`26px` / `13px`）与 `IdeDense`（`24px` / `12px`），由 `resolve_metrics` 按比例同步派生字号、行高、圆角、间距、`control_height_*`、`menu_item_height`（`40/32/28/24`）与 `layout_header_height`（`64/52/44/36`）。`DensityProfile::resolve(explicit, compact_algorithm)` 保证显式档位优先于兼容布尔标志。数值显示统一使用 `theme.font_tabular(size)` 启用 `'tnum' 1` 等宽数字特性。
2. **类型安全开放扩展 `CustomToken`**（`crates/antd-tokens/src/theme/ext.rs`）：定义 `trait CustomToken: 'static { fn derive(theme: &AntTheme) -> Self; }`。经 `ThemeConfig::register_token::<T>()` 或 `ConfigProvider::register_token::<T>()` 注册的扩展在主题解析时按注册顺序一次性派生并缓存到 `HashMap<TypeId, Rc<dyn Any>>`（`ThemeExtensions`）；查询未注册扩展时，`theme.ext::<T>()` 与 `cx.theme_ext::<T>()` 安全回退至 `T::derive(theme)`，永不 panic。
3. **惰性 `AntLocale` 与开放扩展 `CustomLocale`**（`crates/antd-tokens/src/locale/{mod,en_us,zh_cn,ext}.rs`）：内置 `AntLocale::en_us()` 与 `AntLocale::zh_cn()` 覆盖核心组件文案、日历星期/月份/`first_day_of_week` 顺序规则及计数格式化器。组件构建器必须将可定制默认文案存为 `Option<String>`（`::new()` 默认为 `None`），统一在 `.build(cx)` 期惰性读取 `cx.locale()`，严禁在构造期硬编码英文。领域语言包（如 `DesktopLocale`、`ProLocale` 及第三方 crate）实现 `CustomLocale::for_locale(lang_tag)`，通过 `cx.locale_ext::<T>()` 解析并支持 `AntLocale::with_ext(...)` 显式覆盖。

相关机制：[六 Crate 无环工作区](../../implemented/architecture/2026-12-16-six-crate-acyclic-workspace-and-feature-facade.md)、[RuneTestHarness 8 维矩阵](../../implemented/testing/2026-12-15-rune-test-harness-and-8way-matrix.md)。

## Alternatives considered

- **使用 `HashMap<String, ...>` 存自定义 Token、用全局单例 `set_locale()` + 字符串键查文案** — 最强论据是无需定义额外结构体与 `TypeId` 注册协议，写法直观。否决原因：丢失编译期类型与字段完整性检查，且全局语言单例无法在同一窗口内同时并排预览中英文局部子树。
- **仅保留 Ant Design Web 的两档密度（32px / 28px），在桌面组件内硬编码 24px 常量** — 最强论据是减少主题度量计算分支。否决原因：嵌入桌面面板的基础控件（`Button`、`Input`、`Select`、`Menu`）会与宿主桌面组件出现高度错位和圆角/间距割裂。

## Consequences

- **收益**：密度缩放、等宽数字、自定义 Token 与多语言均具备编译期类型安全并支持局部子树覆盖；`antd-tokens` 保持零 UI 构建依赖，可被全部上层与外部 crate 复用。
- **代价与已知上限**：支持默认文案的组件字段均需以 `Option<String>` 存储并在 `.build(cx)` 中解包；未预注册的 `CustomToken` 或未缓存的 `CustomLocale` 在每次 `.ext::<T>()` 查询时都会现场派生并分配 `Rc`，高频热路径需通过 `register_token` / `with_ext` 预缓存。

## Verification

- `cargo test --profile test-quick -p antd-tokens` — 实测 unit tests `24 passed; 0 failed`（含 `density` 四档缩放与 `font_tabular`、`ext` 预注册/依赖顺序/回退、`locale` 双语包与 `CustomLocale` 覆盖）、doc-tests `4 passed; 0 failed`。
- 等宽数字排版与外部扩展契约：`cargo test --profile test-quick -p antd-primitives --features testing,native-host` — 实测含 `app_root::tests::font_tabular_shapes_with_equal_advance_width`（lib `104 passed`）与 `custom_widget_contract.rs` 的 `custom_token_and_custom_locale_derive_register_and_override`（`7 passed`）。
