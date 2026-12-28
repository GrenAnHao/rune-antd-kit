# Spec Delta

## Purpose

提供桌面级像素观察与区域选区裁剪能力：支持跟随指针局部放大的十字准星放大镜组件，以及带镂空暗化遮罩、8 控制柄缩放与像素尺寸 HUD 的交互式截图选区覆盖层。

## ADDED Requirements

### Requirement: Configurable pointer-following Magnifier lens
放大镜组件 MUST 支持绑定于目标图像或画布区域，在指针移入时于可配置偏移处弹出圆形或圆角矩形放大镜浮层（支持可调放大倍率、抗锯齿双圆盘边框、十字准星与坐标/色值读数），指针移出后自动隐藏并保持 0-FPS 待机。

#### Scenario: Hovering over image surface displays scaled magnifier loupe
- **WHEN** 用户将指针移入绑定了 `6x` 倍率圆形放大镜的图像表面 `(120, 80)` 处
- **THEN** 根浮层在指针偏移位置渲染以 `(120, 80)` 为采样中心的 `6x` 局部放大镜面与中心十字准星

### Requirement: Interactive 8-handle ScreenshotOverlay region cropper
截图框选覆盖层 MUST 提供全视口半透明暗化遮罩与清晰镂空选区框，支持按下拖拽新建选区、拖拽选区内部整体平移、拖拽 8 个边缘/角落手柄 1:1 调整选区边界（`Escape` 单步回滚拖拽或关闭截图态）、实时显示等宽像素尺寸 `W × H` 浮标及确认/复制/取消动作栏。

#### Scenario: Drawing crop selection, resizing via corner handle, and confirming with Enter
- **WHEN** 用户启动截图覆盖层框选出 `(100, 100, 300, 200)` 区域，拖动右下角手柄拉宽 `50px` 后按 `Enter`（或点击确认按钮）
- **THEN** 覆盖层向回调精确交付最终规范化选区矩形 `(100, 100, 350, 200)` 并自动关闭退出截图态

### Requirement: Localized screenshot toolbar and HUD hints
截图覆盖层的动作按钮（确认、复制到剪贴板、重选、取消）与快捷键提示文案 MUST 全部从 `DesktopLocale` 动态读取，禁止硬编码单一语种文本。

#### Scenario: Screenshot action bar switches labels between Chinese and English
- **WHEN** 截图覆盖层处于激活态且上下文语言由 `zh-CN` 切换为 `en-US`
- **THEN** 选区下方工具栏的按钮提示即时由 `"完成"` / `"取消"` 切换为 `"Capture"` / `"Cancel"`