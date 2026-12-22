# Spec Delta

## Purpose

提供把任务启停切换与实时水平进度填充融为一体的桌面进度操作按钮，在不占用额外布局空间的条件下直观传达下载、构建或导出进度。

## ADDED Requirements

### Requirement: Integrated background fill progress and toggleable active state
进度按钮 MUST 在按钮固定外框内部以双层拓扑渲染底层轨道与按 `0.0..=100.0` 百分比裁剪填充的前景进度层，支持空闲态点击启动、进行中点击暂停/取消切换以及完成态视觉提示，且进度值平滑推进无回弹过冲。

#### Scenario: Clicking ProgressButton starts task and updates fill width smoothly
- **WHEN** 用户点击空闲态进度按钮使其进入激活态，且绑定进度从 `0%` 更新至 `65%`
- **THEN** 按钮触发激活切换回调，内部进度填充层平滑推进至按钮总宽度的 `65%` 且前景文字保持高对比度清晰可读

### Requirement: Localized status labels and accessibility progressbar semantics
进度按钮在未显式覆盖各阶段文案时 MUST 从 `DesktopLocale` 动态读取默认空闲/进行中/已完成文案（可附带等宽百分比读数），并同时暴露按钮交互与当前进度数值的无障碍属性。

#### Scenario: ProgressButton default status copy follows active locale
- **WHEN** 未指定自定义文本的进行中进度按钮（`42%`）在 `en-US` 与 `zh-CN` 之间切换语言
- **THEN** 按钮文案在英文默认进度模板与简体中文进度模板之间即时切换，且点击后不残留鼠标粘滞焦点环