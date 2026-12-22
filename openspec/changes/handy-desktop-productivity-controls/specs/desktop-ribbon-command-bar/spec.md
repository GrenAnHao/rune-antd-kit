# Spec Delta

## Purpose

提供面向工程、办公与创作类桌面软件的多页签功能区命令栏（Ribbon），支持快捷访问工具栏、分组大小按钮混排、折叠浮层模式、键盘快捷键角标提示及与自定义标题栏融合。

## ADDED Requirements

### Requirement: Tabbed Ribbon groups with large and compact command layouts
功能区命令栏 MUST 支持多个 `RibbonTab` 页签（带零过冲滑动激活指示条），每个页签下按 `RibbonGroup` 划分为带底部组标题的功能区，支持大图标主动作按钮、多行紧凑小按钮、分割下拉按钮及自定义控件插槽混排，并支持顶栏快捷访问工具栏（QAT）。

#### Scenario: Switching Ribbon tabs updates command groups with smooth indicator
- **WHEN** 用户点击或通过左右方向键从功能区的第 1 个页签切换到第 2 个页签
- **THEN** 激活指示条无过冲滑行至第 2 个页签，下方命令区同步切换展示第 2 页签的所有 `RibbonGroup` 分组

### Requirement: Collapsible popup Ribbon mode and keyboard KeyTip badges
功能区命令栏 SHALL 支持通过折叠按钮或双击激活页签头在“常驻展开态”与“紧凑折叠态”之间切换：折叠态下仅保留页签栏高度，点击页签时以锚定浮层形式临时弹出对应命令面板并在执行命令或按 `Escape` 后自动收起；同时支持按键激活快捷键角标（KeyTips）导航。

#### Scenario: Double-clicking Ribbon tab collapses ribbon into popup overlay mode
- **WHEN** 用户双击当前激活的功能区页签头使其进入折叠态，随后单击任意页签头
- **THEN** 主布局中功能区高度收缩为单行页签条，单击页签后命令组通过根浮层平滑弹出且按 `Escape` 可关闭归还焦点

### Requirement: Localized Ribbon collapse controls and overflow tooltips
功能区的展开/收起按钮提示、更多溢出菜单按钮及快捷访问工具栏无障碍标签 MUST 全部由 `DesktopLocale` 动态解析。

#### Scenario: Ribbon collapse toggle tooltip follows active locale
- **WHEN** 应用语言在 `zh-CN` 与 `en-US` 之间切换且用户悬停于功能区右侧的折叠/固定切换按钮
- **THEN** 悬浮提示与无障碍标签自动在 `"收起功能区"` / `"固定功能区"` 与英文对应文案之间切换