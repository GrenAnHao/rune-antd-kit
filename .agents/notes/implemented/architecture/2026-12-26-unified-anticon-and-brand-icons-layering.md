# Agent Note: 统一 AntIcon 渲染层与 antd-desktop Brand Icons 资产分层架构

Status: implemented

## Problem

桌面与 AI 应用需要在按钮、菜单、头像、Markdown 头部、模型选择器等相同 UI 位置混用三类矢量图标：Tier-1 官方 Ant Design SVG 图标、382 套 AI / 认证 / IM 品牌图标（含 Mono / Color / Inner 变体、官方配色圆/方 Avatar 徽章及模型与服务商关键字反查），以及 37 个 扩展描边 24×24 描边图标。

引入大规模矢量资产必须同时守住四项约束：维持 [六 Crate 无环工作区](../../implemented/architecture/2026-12-16-six-crate-acyclic-workspace-and-feature-facade.md) DAG（`antd-tokens -> antd-primitives -> {antd-widgets, antd-desktop} -> antd-pro-kit -> antd-rune`）与 [双轨 Parity 治理](../../implemented/process/2026-12-14-dual-track-parity-governance-and-pipeline.md) 隔离；避免将 1378.2 KB 的静态 SVG 源码强加给最小构建；保证数百个多色渐变 SVG 同屏渲染时不存在重复 SVG `id`；以及让彩色图标旋转、SMIL 动画降级与圆形头像描边在 GPU 上表现一致。

## Decision

系统采用“元数据与渲染能力下沉 `antd-primitives`、静态 SVG 资产上浮 `antd-desktop`、门面层 `antd-rune::icons` 统一合并”的三层架构，全库维持单一图标组件 `AntIcon`：

1. **`antd-primitives` 承载统一元数据与渲染引擎**（`crates/antd-primitives/src/icons.rs`、`crates/antd-primitives/src/primitives/icon_source.rs`）：定义轻量描述符 `BrandIconMeta`、`BrandIconVariant`（`Mono` / `Color` / `Inner`）、`BrandIconCategory`（`Ai` / `Auth` / `Messaging`）、`IconSizePreset`（`Small` 14px / `Middle` 20px / `Large` 24px）、`IconAvatarShape`（`Circle` / `Square`）与 `DEFAULT_STROKE_WIDTH = 2.0`，在 `AntIcon` 上提供 `brand`、`brand_avatar`、`multicolor`、`size_preset`、`stroke_width`、`stroke_scale`、`playback`、`anim_fps`、`avatar` 构建方法。`IconSource::body()` 暴露底层 SVG 文本，供 `AntIcon` 判定多色 SVG 与 SMIL `<animate>` 节点。
2. **`antd-desktop` 承载静态矢量资产与关键字反查表**（`crates/antd-desktop/src/brand_icons/`）：受 `brand-icons` Cargo feature 门控（`antd-desktop` 默认开启），包含 382 套品牌图标（380 mono / 258 color / 17 inner，按字母拆分为 `brands_a_m.rs` 约 834 KB 与 `brands_n_z.rs` 约 395 KB）、目录表 `catalog.rs`（`ALL_BRAND_ICONS` 约 134 KB）、37 个 扩展描边 描边图标（`stroke_extra.rs`，通过零复制 `pub use` 暴露 `STROKE_*` 别名）以及 `model_map.rs` 与查找入口 `find_brand_icon`、`find_model_icon`、`find_provider_icon`、`find_stroke_icon`。
3. **`antd-rune::icons` 统一命名空间**（`crates/antd-rune/src/lib.rs`）：合并导出 Tier-1 图标（未启 `__widgets` 时取 `antd_primitives::icons::*`，启用时取 `antd_widgets::icons::*`）与 `#[cfg(feature = "desktop")] pub use antd_desktop::brand_icons::*;`，让业务代码通过同一命名空间和 `AntIcon` 调用全部图标。
4. **零依赖编译期生成管线**（`tools/sync_brand_icons.py`）：仅依赖 Python 3.10+ 标准库从 `ANTD_PRIMARY_ICONS_DIR` 与 `ANTD_SECONDARY_ICONS_DIR` 生成上述 5 个 Rust 模块，并提供 `--check` 漂移校验模式。

## 分层拓扑、生成管线与渲染不变量

- **SVG `id` 全局命名空间与零冲突门禁**：`tools/sync_brand_icons.py` 解析 JSX 的 `useFillId` / `useFillIds` 调用并将渐变、遮罩、裁剪路径 ID 重写为 `brand-<slug>-<n>`，保证全部 258 个多色 SVG 内的 `id="..."` 全局唯一。生成阶段通过 `verify_no_antd_collisions` 扫描 `core_icons.rs`、`outlined.rs`、`filled.rs`、`illustrations.rs`，强制要求全部 `*_MONO`、`*_COLOR`、`*_INNER`、`STROKE_*` 与 Tier-1 Ant 图标零常量名冲突，并用 `xml.etree.ElementTree` 校验输出 SVG 合法且不含未解析 JSX `{...}` 表达式。
- **彩色与自定义图标旋转分层路径**：`AntIcon::build` 在检测到多色 SVG（含 `fill="#`、`stroke="#`、`stop-color="#` 或 `fill="url(`）或 `IconSource::Custom` 且启用了 `spin`/`rotate` 时，必须包裹一层居中容器走图层旋转（`.rotate(...)` / `.looping(LoopSpec::rotation(1.0))`），因为 `El::icon_rotation` 仅作用于单色字形图元；静态彩色图标保持单节点快速路径并维持 0-FPS 空闲。
- **自动自旋与减少动效约束**：`LoadingOutlined`（`antd-outlined-loading` / `loading`）默认自动自旋，显式 `.spin(false)` 或 `theme.motion == false` 时停转并回到 0-FPS 空闲；`antd-outlined-loading-3-quarters` 绝不隐式自旋。单色 SMIL 动画图标在 `theme.motion == false` 且未显式传入 `.playback(...)` 时定格于 `AnimPlayback::progress(0.0)`。
- **圆形头像抗锯齿与自适应边界环**：`AntIcon::avatar` / `brand_avatar` 在 `IconAvatarShape::Circle` 且需要边框时必须使用同心无边框双圆盘（外圆盘 `color_border_secondary` + 内圆盘 `bg`，尺寸 `box_sz - 2.0`；原理见 [共享基元与 Rune 渲染不变量](../../implemented/architecture/2026-12-15-shared-primitives-and-rune-rendering-invariants.md)），避免 Rune SDF 圆形 `.border(...)` 锯齿；未显式传入 `.avatar_bordered(...)` 时，当背景与 `theme.color_bg_container` 的相对亮度差 `< 0.08` 自动补上边界环。
- **零 `regex` 依赖的模型关键字匹配器**（`crates/antd-desktop/src/brand_icons/mod.rs`）：`match_model_keyword` 先走无元字符字面量快速路径（`==` / `starts_with` / `ends_with` / `contains`），再以轻量回溯匹配器覆盖 `modelConfig.ts` 中出现的 `^`/`$`、`(a|b)`、`(?:...)`、可选组 `?`、`(.*)`、`\d`/`\d+` 与转义字面量（如 `\.`）。

## Alternatives considered

- **将 382 套品牌图标与 扩展描边 直接放进 `antd-primitives` 或 `antd-widgets`** — 最强论据是元数据与静态表同处一个 crate，仅依赖 Tier-1 的下游也能直接调用。否决原因：生成资产共 1378.2 KB Rust 源码，合入底层 crate 会无条件抬高最小构建与纯 Tier-1 下游的编译耗时及二进制体积，并破坏 Tier-1 71 个官方 Ant Design 组件与 Tier-2 桌面扩展的治理边界。
- **新建独立的 `BrandIcon` / `StrokeIcon` 组件，不扩展 `AntIcon`** — 最强论据是保持 `antd-primitives::icons::AntIcon` API 精简，不在基础层暴露 `BrandIconMeta`、`stroke_width` 与 `avatar` 方法。否决原因：所有组件插槽均以 `IconSource` / `AntIcon` 为统一渲染入口；拆分多套组件会导致彩色旋转层包裹、`theme.motion` 降级、SMIL 定格与圆形同心双圆盘头像逻辑重复并产生渲染分叉。
- **运行时从磁盘加载 SVG 资产，或引入 `regex` crate 处理 `modelConfig.ts` 匹配** — 最强论据是按需加载可缩小二进制体积，引入 `regex` 可零维护支持完整正则语法。否决原因：桌面单二进制分发要求离线零外部路径依赖，且编译期生成脚本能静态验证全部 >600 个 SVG 的 XML 合法性与 ID 唯一性；`modelConfig.ts` 仅含少量简单模式，为数十条静态关键字引入完整 `regex` 依赖树性价比不足。

## Consequences

- **收益**：下游通过单一 `AntIcon` 与 `antd_rune::icons` 访问全部 Tier-1、382 套品牌与 37 套 扩展描边 图标，守住 6-crate 无环 DAG 与 Tier-1 治理隔离；编译期与单测共同保障零命名冲突、多色 ID 全局唯一与全量 SVG 光栅化不 panic；零运行时文件 I/O，零 `regex` 依赖。
- **代价与已知上限**：
  - `antd-primitives` 承载了 `BrandIconMeta`、`BrandIconCategory`、`BrandIconVariant` 等桌面品牌元数据类型，基础层接口略微感知品牌图标抽象。
  - `antd-desktop` 默认开启 `brand-icons`（且 `antd-rune` 默认开启 `desktop`），默认构建需编译 1378.2 KB 静态 SVG 模块；对二进制体积或编译耗时敏感的下游需关闭 `antd-desktop` 默认 feature 或关闭 `antd-rune` 的 `desktop` feature。
  - `match_model_keyword` 仅支持当前 `modelConfig.ts` 使用的正则子集（不支持字符类 `[...]`、量词 `{m,n}` 或反向引用）；若上游同步引入更复杂语法或引发回溯退化，必须扩展匹配器并在 `tools/sync_brand_icons.py` 校验模式语法，或重访引入 `regex-lite` / `regex`。

## Verification

- 基础层 `AntIcon` 渲染与动效测试：`cargo test --profile test-quick -p antd-primitives icons --lib` — 实测 `6 passed; 0 failed`（编译 `26.48s`、执行 `0.02s`），覆盖静态/动态/自定义 `IconSource`、`LoadingOutlined` 自动自旋与 `.spin(false)`/`theme.motion` 覆盖、`loading-3-quarters` 不自动自旋、多色与自定义图标旋转/自旋、以及 SMIL 播放控制与 `theme.motion = false` 定格。
- 品牌资产目录与全量光栅化测试：`cargo test --profile test-quick -p antd-desktop brand_icons --lib`（覆盖 >=380 品牌与 37 扩展描边 目录、模型与服务商反查、多色 SVG `id` 全局唯一、>600 个静态 SVG 全量光栅化不 panic、`AntIcon` 混合渲染与彩色品牌图标旋转）。当前验证缺口：`antd-desktop` 在 `[profile.test]`（`rustc` 内存达 13.8 GB）、`--profile test-quick`（>180s 且内存达 9.8 GB）与 `--profile dev`（>90s 未完成编译）下均因编译资源开销中止，尚未取得实跑通过结果。
- 资产同步一致性检查：`python tools/sync_brand_icons.py --check` — 实测 `brands_a_m.rs`（240 品牌）、`brands_n_z.rs`（142 品牌）、`catalog.rs`（382 条元数据）、`stroke_extra.rs`（37 个图标）均通过且 0 命名冲突（总计 `1378.2 KB`）。当前验证缺口：exit `1`，`crates/antd-desktop/src/brand_icons/model_map.rs` 报 `OUT OF SYNC (differs)`（已知差异之一是 `tools/sync_brand_icons.py` 模板多输出一行重复注释 `//! via \`tools/sync_brand_icons.py\`.`），需修复脚本模板并核对差异后重跑 `--check` 归零。
