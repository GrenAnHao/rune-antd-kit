# Spec Delta

## Purpose

提供基于矢量画布的 SVG 路径动态描边生长/流光组件与带描边轮廓的高对比度标题文本组件，支撑启动页品牌图形动画、节点连线流动指示与装饰性排版。

## ADDED Requirements

### Requirement: Progressive and looping SVG stroke AnimationPath
动画路径组件 MUST 支持解析标准 SVG 路径几何数据并按设定线宽、端点样式与色彩绘制描边，支持受控进度绘制（`progress: 0.0..=1.0`）、单次描边生长动画（完成后自动停表回归 0-FPS）以及循环脉冲流光模式。

#### Scenario: One-shot AnimationPath completes stroke draw and settles to 0-FPS
- **WHEN** 配置为单次播放（`repeat = false`）的矢量路径组件完成设定的生长周期时长
- **THEN** 路径呈现 `100%` 完整闭合描边，且动画计时器停止请求后续重绘帧

### Requirement: High-contrast stroked OutlineText typography
轮廓文本组件 SHALL 支持同时配置文字填充色、轮廓描边色与描边粗细（当粗细为 `0` 时退化为普通填充文本），支持左/中/右对齐、单行省略与自动换行，并保持无障碍文本标签可读。

#### Scenario: Rendering OutlineText with custom stroke and fill across light and dark themes
- **WHEN** 调用方构建字号 `28px`、描边粗细 `2.0px` 的轮廓标题并在浅色与深色主题下渲染
- **THEN** 文本轮廓与内部填充在两种主题背景下均保持清晰锐利边缘且严格处于 0-FPS 静止状态