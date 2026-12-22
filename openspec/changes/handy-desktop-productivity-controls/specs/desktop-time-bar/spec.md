# Spec Delta

## Purpose

提供带时间刻度尺、多段事件热区色带、滚轮跨度缩放与拖拽平移的时间轴条组件，支撑音视频回放、监控录像定位与日志/APM 时间窗口寻址场景。

## ADDED Requirements

### Requirement: Zoomable and pannable time-axis ruler with tabular numerals
时间条组件 MUST 渲染带主次刻度的连续时间标尺，支持通过鼠标滚轮围绕当前指针时间点平滑切换时间跨度粒度（如分钟级、小时级、天级），支持指针水平拖拽平移时间视窗（`Escape` 回滚），且所有刻度与时间读数 MUST 使用等宽数字字体避免水平抖动。

#### Scenario: Wheel zooming TimeBar around hovered timestamp
- **WHEN** 用户将指针悬停在 `14:00:00` 刻度处并向上滚动滚轮放大时间比例尺
- **THEN** 刻度密度从多小时级细化至分钟级，且指针下方对应的世界时间点依然锚定在 `14:00:00` 附近不发生跳变

### Requirement: Multi-segment hotspot bands and interactive cursor scrubbing
时间条组件 SHALL 支持在刻度轨道上绘制多段带语义色彩与标签的时间区间热区（`Hotspots`），支持悬停显示候选时间浮标以及点击/拖拽游标提交当前选中时间（`SelectedTime`）。

#### Scenario: Clicking inside a hotspot range selects timestamp and updates cursor
- **WHEN** 时间条配置了 `10:00..11:00` 的告警热区色带且用户点击色带中部位置
- **THEN** 选中游标立即移动至对应时间点（约 `10:30:00`）并触发 `on_time_change` 回调

### Requirement: Locale-aware date-time formatting and 0-FPS idle stability
时间条的日期时间默认格式、无障碍提示与空热区图例说明 MUST 遵循当前上下文的 `DesktopLocale` / `AntLocale`，且在无指针拖动或缩放时严格维持 0-FPS 待机。

#### Scenario: TimeBar settles to 0-FPS idle after scrubbing completes
- **WHEN** 用户完成时间条平移或游标拖动并释放鼠标指针
- **THEN** 组件停止一切重绘唤醒并稳定处于 0-FPS 静止待机状态