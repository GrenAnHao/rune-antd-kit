# Spec Delta

## ADDED Requirements

### Requirement: System tray icon and balloon notification host interface
桌面宿主接口 SHALL 提供纯 Rust 定义的系统托盘管理协议（对标 `NotifyIcon`），支持按标识注册/更新/注销托盘图标、设置悬浮提示文本、切换闪烁提醒状态（`blink`）以及发送托盘气泡提示，并在无头测试宿主中完整记录所有托盘状态变更以便确定性断言。

#### Scenario: Updating tray blink state and sending balloon tip in HeadlessHost
- **WHEN** 应用通过上下文桌面宿主注册托盘图标、开启闪烁提醒并派发一条成功类型的托盘气泡通知
- **THEN** 无头宿主在不触发任何操作系统弹窗的前提下精确记录该托盘标识的闪烁状态与气泡标题/正文供测试校验

### Requirement: Save-file dialog and open-in-default-application host actions
桌面宿主文件能力接口 MUST 支持发起“另存为”目标路径选择请求（含建议文件名与扩展名过滤）以及请求使用操作系统默认关联程序打开指定本地路径或导出内容。

#### Scenario: Headless test mocks save-file destination and verifies external open request
- **WHEN** 测试向无头宿主预置另存为返回路径 `"/exports/diagram.png"` 并触发组件的另存与外部程序打开请求
- **THEN** 调用方同步获得预置的保存目标路径，且无头宿主准确记录外部打开请求的目标路径参数