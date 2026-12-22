# Spec Delta

## ADDED Requirements

### Requirement: Zero-commit dual-axis overlay scrollbar primitive
原语层 MUST 提供共享的双轴可视化滚动条原语，支持 `Always`（溢出常驻）、`Optional`（悬停及滚动后短时显现并自动淡出）与 `Never` 三种可见性策略，支持顶部吸顶表头与左右固定区的轨道避让内边距，且在滚轮滚动、轨道点击定位与拖拽滑块全过程中 MUST 保持零视图重建并在静止后回落至 0-FPS 待机，同时支持拖拽中按 `Escape` 无漂移回滚至起始滚动位置。

#### Scenario: Dragging scrollbar thumb scrubs viewport with Escape rollback
- **WHEN** 用户按下垂直或水平滚动条滑块将其拖拽至新偏移位置，并在松开指针前按下 `Escape` 键
- **THEN** 滚动视口实时跟随滑块移动且不触发整树视图重建，按下 `Escape` 后视口滚动偏移立即恢复至按下滑块前的起始位置

#### Scenario: Scrollbar tracks respect sticky header and pinned column insets
- **WHEN** 滚动容器配置了顶部表头避让高度与左/右固定列避让宽度且内容在垂直与水平方向同时溢出
- **THEN** 垂直滚动条轨道精确起始于表头下方，水平滚动条轨道仅横跨左右固定列之间的中间可滚动区域并在右下角自动预留双轴交汇避让空间
