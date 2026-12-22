# Spec Delta

## Purpose

提供两种非正交几何拓扑容器：将子元素沿指定直径圆周等角排布的圆形径向面板（支撑径向轮盘快捷菜单），以及从中心向外按六边形蜂窝螺旋环绕排布的蜂窝矩阵面板（支撑集群节点状态图）。

## ADDED Requirements

### Requirement: Polar-coordinate CirclePanel layout for radial menus and dials
圆形布局容器 MUST 根据配置的直径（`diameter`）与起始偏移角度（`offset_angle`），将任意 `N` 个子元素按 `360° / N` 等角定位在圆周轨道上，支持子元素保持水平正立（`keep_vertical = true`）及增删子项时的平滑坐标过渡。

#### Scenario: Arranging four action buttons at cardinal points on CirclePanel
- **WHEN** 直径 `200px`、起始角 `-90°` 的圆形布局容器挂载 4 个动作按钮
- **THEN** 4 个按钮的几何中心精确落在上（`-90°`）、右（`0°`）、下（`90°`）、左（`180°`）四个极坐标点上且均可正常响应点击与键盘焦点

### Requirement: Spiral axial-grid HoneycombPanel layout
蜂窝布局容器 MUST 将第 `0` 个子元素置于中心原点，并将后续第 `1..K` 个子元素按六边形轴向环绕坐标（第 1 圈 6 项、第 2 圈 12 项……）等间距排布，自动计算整体外接包围盒宽高以便嵌入滚动区或卡片容器。

#### Scenario: Rendering seven cluster nodes in a central honeycomb ring
- **WHEN** 蜂窝布局容器传入 7 个相同单元尺寸的节点徽章元素
- **THEN** 第 `0` 个节点位于正中心，第 `1..=6` 个节点均匀环绕中心形成无重叠的正六边形第一环，且静止时严格保持 0-FPS 待机