# Design

## Context

动机见 `proposal.md` - Why，行为契约见 `specs/` 下 5 个能力规范。当前工作区已完成 6-Crate 分层（`antd-tokens -> antd-primitives -> {antd-widgets, antd-desktop} -> antd-pro-kit -> antd-rune`），所有桌面组件均置于 `crates/antd-desktop/src/` 下，通过 `UiCtx`、`WidgetStore`、`DesktopHost`、`DesktopLocale`、`DragSession`、`FieldChrome`、`PopupFrame` 与 `PartModifiers` 构建，并在 `examples/antd-gallery` 的「组件 -> 桌面原生」分类集中展示。

## Goals / Non-Goals

**Goals:**
- 在 `crates/antd-desktop` 内落地 `PropertyGrid`、`CompareSlider`、`PreviewSlider`、`TimeBar`、`Magnifier`、`ScreenshotOverlay` 与 `Ribbon`，必要时对 `PropertyGrid` 的内置子编辑器（如 `Switch`、`InputNumber`、`Select`、`ColorPicker`）通过轻量内部组件组合或可选 `antd-widgets` 基础特性复用，严守单向无环 DAG 与单文件 `< 800` 行红线。
- 全部拖拽/缩放操作复用 `DragSession`（`Phase::Down` 保存起始快照，`d.cancelled()` 即 `Escape` 零漂移回滚），全部数字读数（时间码、像素坐标、缩放倍率、属性数值）统一采用 `theme.font_tabular(size)`。
- 零 `thread_local!`、零 `unsafe`、静态稳态 0-FPS 待机。

**Non-Goals:**
- **不通过运行时反射生成属性编辑器**：Rust 无 C# 运行时反射，`PropertyGrid` 采用声明式类型安全 `PropertyItem` / `PropertyValue` 枚举与可选自定义 `Slot` 构建，兼顾零宏膨胀与强类型安全。
- **不在 `ScreenshotOverlay` 内强制绑定平台底层 GDI/X11 全操作系统桌面跨进程截屏**：默认提供窗口/画布内纯 GPU 选区框选裁剪与像素区域回调，跨进程全屏像素抓取若需扩展一律走可选 `DesktopHost` 接口。

## Decisions

### Decision 1: 声明式 `PropertySchema` + 双栏虚拟/分组布局实现 `PropertyGrid`

- **方案**：
  - 将 `crates/antd-desktop/src/property_grid/` 拆分为 `mod.rs`（Builder、`PropertyItem`、`PropertyKind`、`PropertyGridPart`）、`editors.rs`（布尔、数值、文本、枚举、颜色、日期时间、路径、对齐内置行内编辑器与自定义 `Slot`）和 `render.rs`（顶部搜索框、分类折叠组、`DragSession` 标题列分隔拖拽、底部 `Description` 说明栏）。
  - 非受控展开分类、搜索词、当前激活属性 key 与标题列宽统一存于 `cx.store()`；当启用 `IdeDense (24px)` 档位时行高自动收敛为高密度检查器形态。

### Decision 2: 双层固定拓扑 `.clip()` 卷帘与零副作用悬停采样实现 `CompareSlider` / `PreviewSlider`

- **方案**：
  - `CompareSlider`：外层固定尺寸容器同时挂载全尺寸底层 `target_slot` 与顶层裁剪包裹的 `source_slot`（水平模式限制顶层宽度 `ratio * total_w` 并 `.clip_x()`，内层保持总宽固定不发生重排挤压！），中间叠加 `DragSession` 分割线与双圆盘抗锯齿圆形拉手（严禁在圆形拉手上用 `.border()`）。
  - `PreviewSlider`：在滑轨上监听指针悬停移动（`on_hover` / `on_pointer_move`），以元素局部坐标 `x / w` 计算候选 `preview_val` 存入 `cx.store()`，通过 `PopupFrame` 在指针位置上方弹出 `preview_slot(preview_val, cx)`，绝不触碰已提交的 `value`。

### Decision 3: 基于锚点线性映射的 `TimeBar` 缩放与热区色带批渲染

- **方案**：
  - `TimeBar` 以 `(window_start_ms: i64, window_span_ms: i64)` 表示当前可视时间窗。滚轮缩放时记录指针处的相对比例 `u = local_x / width` 与锚点时间戳 `t_anchor = start + u * span`，按预设档位缩放 `new_span` 后解算 `new_start = t_anchor - u * new_span`，保证指针下方时间点纹丝不动。
  - `Hotspots`（`Vec<TimeHotspot { start_ms, end_ms, color, label }>`）仅裁剪绘制与 `[window_start_ms, window_start_ms + window_span_ms]` 相交的可见区段，避免海量历史区间造成无效节点开销。

### Decision 4: 基于 `Pixels` / 子视图采样的 `Magnifier` 与 4 块暗化遮罩拼接的 `ScreenshotOverlay`

- **方案**：
  - `Magnifier`：对绑定的 `Pixels` 图像源（或自定义放大渲染源）按指针相对 UV 与 `scale` 倍率裁剪放大渲染于 `OverlaySink::popups` 浮层中；圆形放大镜外框采用双圆盘抗锯齿圆环 + 中心 1px 十字准星与可选底部 `(X, Y) #RRGGBB` 读数条。
  - `ScreenshotOverlay`：在 `OverlaySink::modals` 层用 **上、下、左、右 4 块半透明暗化矩形** 围绕选区矩形拼接出零开销锐利镂空区，选区四角与四边挂载 8 个 `DragSession` 缩放手柄，选区下方自适应翻转挂载含尺寸 HUD 与确认/复制/取消动作的工具条。

### Decision 5: 支持常驻展开与折叠浮层双模态的 `Ribbon`

- **方案**：
  - 将 `crates/antd-desktop/src/ribbon/` 拆分为 `mod.rs`（`Ribbon`、`RibbonTab`、`RibbonGroup`、`RibbonCommand`）与 `render.rs`（页签头 + QAT + 常驻面板 vs `PopupFrame` 折叠浮层面板 + `Alt` KeyTips 角标层）。
  - 双击当前激活页签头切换 `collapsed: bool`（支持受控与 `cx.store()` 非受控）：展开态直接在页签栏下方渲染分组面板；折叠态隐藏主文档流面板，点击页签时将同一分组面板投递至 `cx.push_popup(...)` 并绑定 `scrim_handler` 与 `Escape` 自动收起。

## Risks / Trade-offs

- **[Risk] `CompareSlider` 裁剪顶层子树时若改变子容器宽度会导致内部文字或网格随拖动不断重换行** → **Mitigation**: 顶层裁剪壳（宽度 `ratio * W`，开启 `.clip_x()`）内部嵌套一个锁定完整宽度 `W` 的定宽内层容器承载 `source_slot`，确保拖动卷帘时两侧内容绝对静止、仅裁剪边界移动。
- **[Risk] `crates/antd-desktop/src/locale.rs` 目前已达 768 行，直接追加 5 个新组件的语言包会突破 800 行上限** → **Mitigation**: 第一步先将 `desktop/locale.rs` 拆分为 `desktop/locale/mod.rs` 与子模块（如 `locale/productivity.rs`），彻底解除行数瓶颈。