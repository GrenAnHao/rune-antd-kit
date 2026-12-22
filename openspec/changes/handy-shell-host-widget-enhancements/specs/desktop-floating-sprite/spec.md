# Spec Delta

## Purpose

提供悬浮于应用视口之上的快捷精灵组件（FloatingSprite），支持零漂移自由拖拽、视口边缘磁吸停靠、悬停浮现关闭按钮及快捷动作弹层，方便用户在不打断当前主界面操作的前提下触发高频辅助功能。

## ADDED Requirements

### Requirement: Free zero-drift dragging with optional viewport edge snapping
桌面悬浮精灵组件 MUST 挂载于浮层层栈并支持指针按下记录起始位置、1:1 零漂移拖拽移动（限制在可视窗口边界内）、拖动中途按 `Escape` 回滚至起始位置，以及在开启边缘磁吸（`edge_snap = true`）时于释放指针后平滑吸附至最近的左右视口边缘。

#### Scenario: Dragging FloatingSprite and snapping to nearest viewport edge
- **WHEN** 开启边缘磁吸的悬浮精灵被从右侧拖至窗口左半侧 `(120, 300)` 处释放（或中途按 `Escape`）
- **THEN** 正常释放时精灵平滑滑行停靠至左边缘安全边距处并在到位后回归 0-FPS 待机；若中途按 `Escape` 则立即回滚至拖拽前的右侧坐标

### Requirement: Hover close action, quick-action slot, and localized labels
悬浮精灵在指针悬停或键盘聚焦时 SHALL 平滑显现右上角关闭按钮（或单击展开自定义快捷面板插槽），且精灵主体与关闭按钮的无障碍标签、悬浮提示全部从 `DesktopLocale` 动态读取。

#### Scenario: Hovering FloatingSprite reveals localized close button
- **WHEN** 用户在 `zh-CN` 语言环境下将鼠标悬停于悬浮精灵上并点击浮现的关闭按钮
- **THEN** 关闭按钮提示显示为 `"关闭悬浮窗"`，点击后触发 `on_close` 回调且不残留粘滞焦点