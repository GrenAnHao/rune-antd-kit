# Spec Delta

## Purpose

提供具备溢出自动感知能力的跑马灯/往返滚动容器组件，仅在内容超出可视区域（或显式强制运行）时平滑滚动，内容可完整容纳时严格维持 0-FPS 静止待机。

## ADDED Requirements

### Requirement: Overflow-aware AutoRun with strict 0-FPS idle when content fits
当开启 `AutoRun`（溢出自动滚动）模式时，滚动块组件 MUST 对比子内容测量尺寸与可视裁剪框尺寸：若内容未超出容器则静态对齐展示且零持续动画唤醒（0-FPS）；仅当内容超出容器（或显式设为强制连续滚动）且 `theme.motion == true` 时才启动滚动。

#### Scenario: Non-overflowing text in AutoRun mode idles at zero FPS
- **WHEN** 宽度为 `240px` 的自动滚动块承载实际测量宽度仅 `110px` 的标题文本
- **THEN** 标题文本静止原位展示，运行时不产生任何循环定时器或持续动画帧唤醒

### Requirement: Continuous loop, ping-pong AutoReverse, and pause-on-hover
滚动块 SHALL 支持水平与垂直两种滚动方向，支持首尾无缝循环模式与到达边界平滑反向的乒乓往返模式（`AutoReverse`），支持按像素每秒速度（`speed`）或单周期时长（`duration`）控制节奏，并支持指针悬停时自动暂停滚动、移出后从当前位移平滑续播。

#### Scenario: Hovering over active RunningBlock pauses scroll at current offset
- **WHEN** 正在水平滚动的超长告警文本块被用户移入鼠标指针悬停
- **THEN** 文本块立即停在当前滚动偏移位置供用户阅读或查看，鼠标移出后从该偏移处平滑恢复滚动