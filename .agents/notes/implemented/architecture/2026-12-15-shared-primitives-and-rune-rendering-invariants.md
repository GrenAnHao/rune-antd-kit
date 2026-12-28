# Agent Note: antd-primitives 共享基元边界与 Rune GPU/交互硬不变量

Status: implemented

## Problem

71 个标准组件、桌面套件与 Pro 构建器反复涉及四变体输入边框、清除按钮、浮层定位与外部点击关闭、菜单键盘/指针悬停互斥、三态复选框、圆形描边与圆弧进度、零漂移拖拽手势以及三层定制插槽。若各组件域各自编写本地拷贝，除跨 crate 代码重复外，还会反复触发 Rune GPU 与事件引擎的隐蔽缺陷：细圆 `.border()` 锯齿、菜单悬停残影、拖拽累积漂移、节点深度切换导致弹簧弹跳、阴影硬边化与静态页面空转掉帧。

## Decision

在 `crates/antd-primitives/src/primitives/` 集中沉淀共享构建块并向 `antd-widgets`、`antd-desktop`、`antd-pro-kit` 与外部组件作者统一导出，严禁在兄弟 crate 中平行复制（跨 2 个及以上兄弟 crate 复用的新基元须下沉至 `antd-primitives`）：

- **交互与外壳基元**：`FieldChrome`（`Outlined` / `Filled` / `Underlined` / `Borderless` 4 变体与焦点光晕）、`FieldClearButton`、`PopupFrame` / `PopupSurface` / `PopupArrow` / `PopupDismiss` / `PopupTriggerController` / `PopupSearchBox`、`MenuSurfaceCard` / `MenuRow` / `MenuFocusState`、`CheckIndicator`、`CloseIconButton`、`OverlayScrollBar`、`SelectionModel`、`DragSession`。
- **视觉与动效基元**：`ConcentricRing`、`CircularArc`（`crates/antd-primitives/src/circular_arc.rs`）、`MotionPrimitives`（`motion.rs`）与扩散 `<Wave />` 光晕（`wave.rs`）。
- **三层定制契约**：`IconSource`、`Slot`、`PartModifiers<P>`（默认空 `Vec` 零堆分配）。

## 编码进基元的 Rune 核心不变量

- **抗锯齿圆环与圆弧**：圆形描边严禁使用 `.border(...)`（Rune 的 `border_over` 在细圆上产生锯齿），统一由 `ConcentricRing` 用偶奇对齐的同心无边框双圆盘构建（内盘填充精准表面色或预合成 `alpha_over`）；圆形进度弧统一复用 `CircularArc`（`OnceLock<ShaderSpec>` WGSL 4× RGSS `sd_arc`，`clock = false` 维持 0-FPS 空闲）。
- **零残影菜单与统一关闭语义**：`PopupFrame` 对 `"menu" | "listbox" | "tree"` 自动施加 `.hover_motion_within(Anim::INSTANT, Anim::INSTANT)`，`MenuRow` 强制 `Spring::NONE` + `Anim::INSTANT`（规避 Rune 默认 `100ms` `P_HOVER` 退场与 `0.3s` `P_FILL` 弹簧拖尾）；指针悬停通过 `update_in_place_silent` + `tx.live_only()` 静默追踪并与键盘高亮项互斥，禁用 `El::focus_highlight` 防止窃取窗口焦点。浮层关闭统一走 `PopupDismiss`（或 `attach_outside_press`）、`.on_escape_handler` 与 `.focus_return`。
- **1:1 零漂移拖拽**：`DragSession` 在 `Phase::Down` 通过 `set_data` / `set_data_rect` 保存起点快照，拖动时按起点加偏移或元素局部坐标计算绝对目标值，并在 `d.cancelled()`（`Escape`）时精确还原起点，严禁逐帧累加增量。
- **固定拓扑动效、零粘滞焦点与阴影色值**：跨状态切换保持节点树深度固定并使用无过冲 `Curve::tween` / `slide_anim`；`configure_cx` 与可点击控件统一挂 `.keyboard_focus_only()` 防止鼠标点击留下粘滞焦点环；软扩散阴影与 `<Wave />` 必须 `blur > 0.0` + `.shadow_outside()`（若使用 `blur: 0.0` 会命中硬边矩形路径）；不手动对 `.linear_gradient()` 颜色停点二次施加 `srgb_to_linear`（防止双 gamma 暗压）。

相关决策：[六 Crate 无环工作区](../../implemented/architecture/2026-12-16-six-crate-acyclic-workspace-and-feature-facade.md)、[统一 AntIcon 渲染层](../../implemented/architecture/2026-12-26-unified-anticon-and-brand-icons-layering.md)、[SplitWorkspace 与 dnd-kit 基元](../../implemented/architecture/2026-12-16-split-dock-workspace-and-dnd-kit.md)。

## Alternatives considered

- **允许各组件域就地维护轻量外壳与浮层关闭闭包** — 最强论据是局部修改免动公共原语签名，开发初期迭代快。否决原因：实证会重复产生悬停残影、双层边框、漏加 `keyboard_focus_only` 的粘滞焦点与不一致的外部点击关闭行为，且修复无法跨 crate 自动共享。
- **将全部共享基元保留在 `antd-widgets` 内，令 `antd-desktop` 依赖 `antd-widgets`** — 最强论据是减少一个中间 crate。否决原因：破坏最小桌面构建与第三方自定义组件的轻依赖边界（参见[六 Crate 无环工作区](../../implemented/architecture/2026-12-16-six-crate-acyclic-workspace-and-feature-facade.md)）。

## Consequences

- **收益**：Rune 底层渲染与交互约束在原语层一次性封口；兄弟 crate 与外部组件共享同等视觉、无障碍与动效质量；默认 `PartModifiers<P>` 零堆分配。
- **代价与已知上限**：调整公共基元签名会影响多个上层 crate，须依赖契约测试守住兼容性。若 Rune 引擎未来原生修复细圆 `border_over` 抗锯齿或提供无残影菜单悬停原语，可重访简化 `ConcentricRing` 与显式 `Spring::NONE` 覆盖。

## Verification

- 基元单测与黑盒契约测试：`cargo test --profile test-quick -p antd-primitives --features testing,native-host` — 实测 lib 单测 `104 passed; 0 failed`（含 `popup_frame_listbox_fast_sweep_has_zero_ghosting`、`popup_trigger_controller_hover_delays_and_gap_bridge_prevent_flicker`、`wave_state_is_store_isolated_ttl_bounded_and_gc_reclaimed`）、`tests/custom_widget_contract.rs` `7 passed; 0 failed`（含 `all_four_field_chrome_variants_and_field_scope_inherit_cleanly`）、doc-tests `8 passed; 0 failed`。
