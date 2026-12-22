# Spec Delta

## Purpose

为原生桌面工具与检查器侧栏提供高密度双栏属性编辑面板，支持分类折叠、即时关键字过滤、可调标题列宽、激活属性底部说明栏以及多类型内置与自定义插槽编辑器。

## ADDED Requirements

### Requirement: Categorized collapsible property rows with live search and description pane
属性检查器组件 MUST 支持按分类名称将属性聚合并支持折叠/展开各分类，提供顶部搜索框按属性名、显示标签或分类名即时过滤可见行，并在面板底部展示当前聚焦或选中属性行的详细说明文本（未选中时展示本地化占位提示）。

#### Scenario: Filtering properties by keyword and viewing active property description
- **WHEN** 用户在属性检查器搜索框输入 `"radius"` 并点击匹配到的圆角属性行
- **THEN** 面板仅保留匹配的属性行及其所属分类标题，且底部说明栏立即切换展示该圆角属性的描述信息

### Requirement: Zero-drift resizable label column with Escape rollback
属性名列与编辑器值列之间的垂直分隔线 SHALL 支持通过指针拖动 1:1 调整列宽（受最小与最大标题列宽钳制），并在拖动中途按下 `Escape` 时精确回滚至拖动前宽度。

#### Scenario: Dragging property label splitter and cancelling with Escape
- **WHEN** 用户按下属性检查器中间分隔线向右拖动 `60px` 后未松开指针直接按 `Escape`
- **THEN** 标题列宽立即无漂移回滚至拖动起始值

### Requirement: Built-in typed editors, custom slot editors, and full i18n copy
属性检查器 MUST 内置布尔开关、数值步进、单行文本、只读文本、枚举下拉、颜色选择、日期/时间、本地路径拾取及对齐方式编辑器，同时允许任意属性行覆盖为自定义 `Slot` 渲染器，且搜索占位符、空匹配提示与未分类默认组名全部由 `DesktopLocale` 动态解析。

#### Scenario: Editing typed properties and switching locale
- **WHEN** 用户在 `zh-CN` 与 `en-US` 语言环境间切换并修改布尔开关属性与本地路径属性
- **THEN** 搜索框占位符与默认分组标题随语种即时切换，且各类型编辑器触发结构化的属性值变更回调