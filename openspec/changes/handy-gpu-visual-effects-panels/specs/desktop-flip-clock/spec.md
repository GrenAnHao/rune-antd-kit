# Spec Delta

## Purpose

提供带上下半页机械折页翻转过渡动画的翻页时钟与倒计时组件，服务于监控大屏时钟、专注计时与发布倒计时场景。

## ADDED Requirements

### Requirement: Mechanical split-flap digit cards for clock and countdown modes
翻页时钟组件 MUST 支持时/分/秒（及可选天数段）的成对数字翻页卡排布，提供显示指定时分秒的时钟模式与距目标秒数的倒计时模式；当某一位数字发生跳变且 `theme.motion == true` 时，仅发生变化的数位卡片执行平滑上下折页翻转过渡。

#### Scenario: Digit rollover triggers split-flap transition only on changed cards
- **WHEN** 翻页倒计时从 `00:01:00` 递减跳变至 `00:00:59`
- **THEN** 小时两位保持静止不动，分钟个位与秒钟十位、个位同步播放单次折页翻转过渡并在过渡结束后停止重绘

### Requirement: Localized unit labels and idle sleep between ticks
翻页时钟的可选段标题（天、时、分、秒）与无障碍读屏摘要 MUST 从当前上下文 `DesktopLocale` 动态读取，且在两次秒级跳变之间的静止窗口内不触发持续高帧率空转。

#### Scenario: FlipClock unit captions localize between English and Simplified Chinese
- **WHEN** 开启底部单位说明的翻页倒计时在 `en-US` 与 `zh-CN` 语言环境间切换
- **THEN** 各组卡片下方的单位文本自动在 `"Days" / "Hours" / "Minutes" / "Seconds"` 与 `"天" / "时" / "分" / "秒"` 之间切换