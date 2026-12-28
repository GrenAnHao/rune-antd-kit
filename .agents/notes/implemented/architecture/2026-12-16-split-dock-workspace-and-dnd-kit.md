# Agent Note: SplitWorkspace/DockPanel 不可变树布局与 antd-primitives::dnd 共享拖拽基元

Status: implemented

## Problem

IDE 与工作台型桌面应用需要递归嵌套分屏、面板折叠、单面板最大化/恢复、布局 JSON 持久化，以及跨列表、表格、标签、看板与 Dock 页签的通用拖拽排序能力。若把拖拽碰撞检测、轴向修饰与浮层预览耦合进 `DockPanel` 或分散复制到各个组件中，会导致分屏把手累积漂移、`Escape` 取消行为不一与交互实现分裂。

## Decision

- **不可变递归树与零漂移分屏**（`crates/antd-desktop/src/dock/`）：`WorkspaceNode` 以不可变递归枚举表达水平/垂直分屏与多页签 `DockPanel`（承载 `ratios`、`min_sizes`、`collapsible` 与 `DockTabState`），原生提供 `serde` JSON 序列化（`WorkspaceNode::to_json` / `from_json`）。分屏把手通过 `antd_primitives::primitives::DragSession` 执行 1:1 拖拽、`Escape` 取消回滚、双击重置 `default_ratios` 与最小阈值吸附折叠；面板内容外层配置 `.frame_motion(Anim::INSTANT)` 与双轴裁剪避免外框缩放弹跳。
- **通用 `@dnd-kit` 风格拖拽基元下沉 `antd-primitives`**（`crates/antd-primitives/src/dnd/`）：提供 `DndContext`、`SortableContext`、`DraggableHandle` / `DroppableHandle`、`CollisionDetection`（`ClosestCenter`、`ClosestCenterX`、`ClosestCenterY`、`ClosestCorners`、`PointerWithin`、`RectIntersection`）、`DragModifier`、`DragOverlay` 以及 `array_move` / `reorder_keys_at`。全部运行态保存在作用域隔离的 `WidgetStore` 中（零 `thread_local!`），自带 `0.20s EASE_OUT` 兄弟位移动效与 `Escape` 取消飞回。`DockPanel` 页签重排与 `Listy`、`Table`、`Tabs`、`TagGroup` 共享同一套拖拽原语。

相关机制：[WidgetStore 实例隔离存储](../../implemented/architecture/2026-12-15-scoped-widget-store-zero-thread-local.md)、[共享基元与 DragSession](../../implemented/architecture/2026-12-15-shared-primitives-and-rune-rendering-invariants.md)。

## Alternatives considered

- **在 `antd-desktop::dock` 内部手写专属页签拖拽，不向 `antd-primitives` 抽离通用 `dnd` 模块** — 最强论据是无需提前设计碰撞策略与 `DragModifier` 抽象。否决原因：`Listy`、`Table`、`FormList`、`Tabs`、`TagGroup` 与 `VirtualDataGrid` 均需要拖拽排序与碰撞判定，不抽离会导致多套语义和取消行为各异的重复实现。
- **用可变图或 Arena ID 引用存储 Dock 布局，而非递归 `WorkspaceNode` 值树** — 最强论据是就地修改深层面板免于克隆上层路径。否决原因：难以直接 `serde` 序列化快照，且与 Rune 纯函数 `view(&S)` 不可变数据流及撤销/恢复整合复杂度更高。

## Consequences

- **收益**：任意 `El` 与组件均可组合统一拖拽排序；`WorkspaceNode` 天然支持 JSON 快照与恢复；零 `thread_local!` 且取消回滚行为一致。
- **代价与已知上限**：`WorkspaceNode` 每次布局变更需克隆树节点，在典型桌面工作区（<50 面板）下开销可忽略，但若未来出现数百面板超深布局树需重访增量结构；`DndContext` 要求调用方在 `on_drag_end` 中同步更新业务数据顺序，否则松手后视觉项会回弹至原序。

## Verification

- 通用拖拽基元验证：`cargo test --profile test-quick -p antd-primitives --features testing,native-host` — 实测 lib 单测 `104 passed; 0 failed`（含 `dnd::*` 碰撞与 `array_move` 测试）、`tests/dnd_kit_contract.rs` `5 passed; 0 failed`（含纵向/横向/2D 网格/跨容器看板与卸载 GC）。
- 桌面 Dock 与组合目标命令：`cargo test --profile test-quick -p antd-desktop dock --lib` 与 `cargo test --profile test-quick -p antd-rune --test dnd_composition --features testing`（本批未重编 `antd-desktop`，待后续完整构建窗口补跑）。
