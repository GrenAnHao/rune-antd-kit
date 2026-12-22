# Spec Delta

## Purpose

提供基于 GPU 抗锯齿距离场片段着色器的液态正弦波水位进度指示器，在直观展示水位百分比的同时确保满/空边界与无动效模式下的 0-FPS 零能耗待机。

## ADDED Requirements

### Requirement: Anti-aliased WGSL liquid wave shader with gradient and stroke options
波形进度条 MUST 使用 GPU 距离场片段着色器在圆形球体或圆角容器内绘制前/后双层交错正弦液面，支持自定义主色/垂直渐变填充、外框厚度与描边色，以及可选居中显示的等宽百分比或自定义文本插槽。

#### Scenario: Rendering spherical WaveProgressBar at intermediate percentage
- **WHEN** 圆形波形进度条配置为 `60%` 进度并设置自定义渐变色与居中显示百分比
- **THEN** 液面基准高度精确处于容器垂直 `60%` 水位线且外圆边缘呈现平滑无锯齿过渡，中心清晰渲染 `"60%"`

### Requirement: Automatic shader clock deactivation at boundary values and reduced motion
当进度值为 `0%`、达到 `100%` 或上下文 `theme.motion` 为 `false` 时，波形进度条 MUST 关闭着色器时间驱动（`clock = false`），使页面在空载、满载或关闭动效时不产生持续帧唤醒。

#### Scenario: WaveProgressBar at 0% or 100% settles to zero FPS idle
- **WHEN** 波形进度条数值从 `50%` 变更为 `100%`（或 `theme.motion` 切换为 `false`）
- **THEN** 容器切换为满填充静态态且渲染运行时不再请求连续着色器时钟重绘帧