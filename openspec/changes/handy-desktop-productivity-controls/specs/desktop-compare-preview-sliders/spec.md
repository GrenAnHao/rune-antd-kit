# Spec Delta

## Purpose

提供面向视觉对比与时间轴预检的高阶滑块组件：支持水平/垂直双子树或图像实时卷帘对比的对比滑块，以及未点击轨道前即可跟随指针实时预览目标位置内容的预览滑块。

## ADDED Requirements

### Requirement: Horizontal and vertical split-curtain CompareSlider
对比滑块组件 MUST 在同一包围盒内叠放源内容（`Source`）与目标内容（`Target`）两个任意插槽子树，按当前比例值通过精确裁剪线分割展示，并支持指针 1:1 零漂移拖拽分割手柄、`Escape` 撤销回滚以及键盘方向键步进调节。

#### Scenario: Dragging vertical or horizontal CompareSlider curtain and cancelling
- **WHEN** 用户拖动水平对比滑块的中央分割手柄从 `50%` 移至 `80%`，随后在另一轮拖动中途按下 `Escape`
- **THEN** 第一轮释放时源与目标裁剪边界精确停在 `80%`，第二轮按下 `Escape` 时立即回滚至 `80%` 且不留粘滞鼠标焦点

### Requirement: Hover-tracking PreviewSlider without mutating committed value
预览滑块组件 MUST 在指针沿滑轨悬停移动但尚未按下确认时，实时解算指针对应的候选数值（`PreviewPosition`）、触发预览位置回调并在指针正上方/侧方锚定渲染自定义预览气泡插槽，同时保持滑块已提交的正式数值不变。

#### Scenario: Moving pointer along PreviewSlider track shows live preview bubble
- **WHEN** 正式值为 `200`（上限 `1000`）的预览滑块被指针悬停移动至轨道 `75%` 处但未点击
- **THEN** 预览气泡跟随指针定位在 `75%` 坐标并以 `750` 驱动自定义预览插槽渲染，而滑块拇指与正式绑定值仍保持在 `200`

### Requirement: Accessible slider labels and localized compare badges
对比滑块的可选前后角标（如 `"对比前"` / `"对比后"`）及无障碍角色读数 MUST 从当前渲染上下文的 `DesktopLocale` 动态读取并支持调用方覆盖，静止状态下严格保持 0-FPS 待机。

#### Scenario: CompareSlider corner badges localize with active context locale
- **WHEN** 开启默认前后角标的对比滑块在 `en-US` 与 `zh-CN` 语言环境间切换
- **THEN** 两侧角标自动在 `"Before"` / `"After"` 与 `"修改前"` / `"修改后"` 之间切换