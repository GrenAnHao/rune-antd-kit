# Spec Delta

## Purpose

提供由左半段主题名（Subject）与右半段状态值（Status）拼接而成的双段式状态徽章控件，适用于桌面状态栏、版本环境标签与实时指标胶囊。

## ADDED Requirements

### Requirement: Two-segment Subject and Status capsule with semantic coloring
双段徽章组件 MUST 由左侧深/中性底色的主题标签段与右侧语义色（预设色、成功/警告/错误/主色或自定义线性 sRGB 色）的状态值段无缝拼合构成圆角胶囊，支持左侧可选 `IconSource` 图标及右侧等宽数值排版。

#### Scenario: Rendering Shield with icon, subject, and semantic status color
- **WHEN** 调用方构建主题为 `"GPU"`、状态为 `"DX12 · 165Hz"` 且状态色为成功绿的双段徽章
- **THEN** 左右两段仅在外侧四角呈现圆角而在中间接缝处严密贴合零缝隙，且前景文字自动保持高对比度反白或语义文本色

### Requirement: Optional interactive press action with keyboard-only focus ring
当调用方为双段徽章绑定点击回调时，组件 SHALL 启用指针手型光标、悬停亮度反馈、`Enter`/`Space` 键盘激活与仅键盘触发的焦点环；未绑定点击回调时保持静态可选中文本呈现且无多余交互热区。

#### Scenario: Clicking interactive Shield triggers callback without sticky focus
- **WHEN** 用户用鼠标点击绑定了动作回调的双段徽章
- **THEN** 回调立即执行一次，且鼠标释放后徽章外围不残留粘滞键盘焦点框