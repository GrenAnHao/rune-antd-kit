# Spec Delta

## ADDED Requirements

### Requirement: Container-scoped inline notification stack and persistent Ask prompts
通知提醒控制器 SHALL 支持局部父容器内联渲染模式（对标 `Growl` 局部挂载容器），允许将通知栈直接渲染在指定子工作区面板内部角落而不局限于全局窗口顶层，并支持可选的“仅当宿主窗口处于激活态时推入/展示”开关以及自带“确认 / 取消”双按钮的持久询问型通知卡片（确认或取消按钮文案默认取自当前上下文 `AntLocale`）。

#### Scenario: Rendering persistent Ask notification inside a local workspace pane
- **WHEN** 调用方向局部面板的通知队列推入一条询问型通知并在面板内联容器中渲染，随后用户点击卡片上的确认按钮
- **THEN** 该通知卡片被约束在目标子面板区域内展示且不自动超时消失，点击确认后触发确认回调并平滑退场移除