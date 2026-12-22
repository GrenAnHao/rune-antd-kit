# Spec Delta

## Purpose

提供面向即时通讯与桌面内嵌 AI 助手侧栏的多角色对话气泡组件，支持收发方镜像对齐、投递/已读/失败状态、自由文本选择及富媒体插槽负载。

## ADDED Requirements

### Requirement: Role-aligned message bubbles with selectable text and rich slots
对话气泡组件 MUST 支持发送方（右对齐主色/填充表面）、接收方（左对齐容器表面）与系统提示（居中轻量胶囊）三种角色布局，支持头像、发送者名称与时间戳展示，允许气泡内文本自由框选复制，并支持挂载任意自定义 `Slot`（图片、代码块或 AI 工具结果卡片）。

#### Scenario: Rendering sender and receiver bubbles with selectable text
- **WHEN** 对话列表中依次渲染接收方文本气泡与发送方富卡片气泡且用户拖拽框选接收方文字
- **THEN** 两侧气泡按角色镜像排布且文本保持可框选复制，不被外层容器吞没指针选择事件

### Requirement: Delivery status indicators, retry action, and localized status hints
对话气泡 SHALL 支持发送中、已送达、已读、未读红点与发送失败五种状态；失败态气泡旁 MUST 提供可点击重试按钮，且“已读/未读/重试”提示文案全部从 `DesktopLocale` 动态读取。

#### Scenario: Clicking retry on failed ChatBubble and switching locale
- **WHEN** 发送失败态的对话气泡被点击重试图标，或应用语言在 `en-US` 与 `zh-CN` 之间切换
- **THEN** 点击重试触发 `on_retry` 回调，且已读/未读及重试无障碍提示自动随当前上下文语种切换