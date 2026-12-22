# Spec Delta

## Purpose

提供中心焦点放大置顶、左右两侧对称阶梯缩放与层叠排布的封面流（CoverFlow）画廊组件，支持循环翻页、点击侧卡直达及滚轮/键盘漫游。

## ADDED Requirements

### Requirement: Center-focused stepped perspective deck with smooth transitions
封面流组件 MUST 按当前激活页索引（`page_index`）将中心封面以 `1.0` 比例最高层级居中渲染，将左右相邻多级封面按距离递减缩放、降低不透明度并对称层叠排列；切换索引时所有可见封面沿零过冲减速曲线平滑插值过渡到新层叠姿态。

#### Scenario: Clicking side card or calling jump_to centers target card smoothly
- **WHEN** 封面流当前位于第 2 项且用户点击右侧层叠的第 4 项（或受控跳转至第 4 项）
- **THEN** 第 4 项零过冲平滑放大滑行至舞台正中心最高绘制层级，原中心项退至左侧层叠区，过渡结束后回落至 0-FPS 待机

### Requirement: Loop wrapping, wheel scrubbing, and keyboard arrow navigation
封面流组件 SHALL 支持开启首尾无缝循环模式（`loop = true`），并在聚焦或指针悬停交互下支持左右方向键、`Home`/`End` 以及鼠标滚轮步进翻页。

#### Scenario: Pressing ArrowRight at last cover wraps around when loop is enabled
- **WHEN** 开启 `loop = true` 的 6 项封面流处于最后一项（索引 `5`）且用户按下 `ArrowRight`
- **THEN** 激活页平滑回绕至第 0 项，右侧层叠区无缝补齐第 1、2 项而不发生空白断层