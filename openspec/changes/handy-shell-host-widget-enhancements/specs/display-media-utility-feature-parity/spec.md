# Spec Delta

## ADDED Requirements

### Requirement: Host-backed save-as and open-external actions in Image preview toolbar
图片单图与预览组灯箱工具栏 SHALL 支持开启桌面端文件落地操作按钮（对标 `ImageBrowser` 的“保存到本地”与“使用默认程序打开”）：点击时通过当前上下文的桌面宿主接口发起另存为或系统默认程序打开请求，且按钮悬浮提示与无障碍名称由 `AntLocale::image` 动态解析。

#### Scenario: Clicking Save and Open-External buttons in Image lightbox toolbar
- **WHEN** 开启桌面工具栏扩展的图片预览灯箱处于打开态且用户依次点击“保存到本地”与“使用默认程序打开”按钮
- **THEN** 组件通过上下文桌面宿主分别调用另存为与外部默认程序打开接口（附带当前激活图片源信息），且在中英文语言切换时提示文案自动本地化