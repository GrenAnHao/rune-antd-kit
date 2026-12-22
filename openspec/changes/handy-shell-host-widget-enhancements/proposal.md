# Proposal

## Why

除了独立新控件外，`HandyControls` 在桌面宿主协同与现有核心控件打磨上还有 4 处极高价值的桌面专属设计：系统托盘图标与闪烁气泡（`NotifyIcon`）加桌面悬浮快捷精灵（`Sprite`）、源自 Visual Studio 的窗口激活外辉光边框与磨砂透传材质（`GlowWindow` / `BlurWindow`）、图片浏览器灯箱顶/底栏的“另存到本地”与“用系统默认程序打开”落地操作（`ImageBrowser`），以及支持挂载到局部子面板并支持“确认/取消”持久询问卡片的通知流（`Growl`）。将这些能力分别注入 `DesktopHost`、`WindowFrame`、`AntImage` 与 `Notification`，可让现有基座与标准组件的桌面原生体验彻底闭环。

## What Changes

- 扩展 `DesktopHost` 宿主协议（`crates/antd-primitives/src/host.rs` & `host_native.rs`）：新增纯 Rust `TrayIconProvider`（对标 `NotifyIcon`：托盘图标注册/注销、悬浮提示、闪烁状态 `blink`、托盘气泡通知及单击/双击/菜单动作记录）以及文件落地辅助接口（`save_file` 另存为路径选择与 `open_external` 调用系统默认程序打开路径/文件），在 `HeadlessHost` 提供零弹窗内存断言桩并在 `native-host` 提供回调钩子适配。
- 新增 `FloatingSprite` 桌面悬浮快捷精灵组件（`crates/antd-desktop/src/sprite.rs`）：支持在工作区内自由拖拽定位与视口边缘磁吸停靠（`Escape` 回滚拖拽）、悬停浮现关闭按钮与快捷功能扇区/弹层，所有提示接入 `DesktopLocale`。
- 增强 `WindowFrame`（`crates/antd-desktop/src/window_chrome.rs`）：借鉴 `GlowWindow` 与 `BlurWindow`，新增 `active_glow_color` / `inactive_glow_color`（激活/失焦 1px+扩散外辉光边框）以及半透明背景磨砂着色模式（`backdrop_blur_tint`）。
- 反哺增强 `AntImage` / `ImagePreviewGroup`（`crates/antd-widgets/src/data_display/image*`）：借鉴 `ImageBrowser`，在预览灯箱工具栏新增可选的「保存到本地」与「使用默认程序打开」按钮（通过 `cx.host()` 派发，多语言提示由 `AntLocale::image` 驱动）。
- 反哺增强 `NotificationState`（`crates/antd-widgets/src/feedback/notification.rs`）：借鉴 `Growl`，新增局部容器内联挂载模式（`render_inline` 替代仅能全局 `OverlaySink::notifications` 挂载，允许每个子工作区面板拥有自己的右上角通知栈）、非激活窗口静默过滤开关，以及带“确认 / 取消”双动作按钮的持久询问型通知（`ask`）。

## Capabilities

### New Capabilities
- `desktop-floating-sprite`: 支持自由零漂移拖拽、视口边缘磁吸、悬停快捷操作与关闭按钮的桌面悬浮精灵球组件。

### Modified Capabilities
- `desktop-host-abstraction`: 扩展桌面宿主接口以涵盖系统托盘图标管理（提示、闪烁、托盘气泡）以及文件另存为与外部默认程序打开请求。
- `desktop-window-chrome`: 为无边框窗口框架增加激活/失焦双态外辉光边框（`GlowWindow`）与半透明磨砂背景透传模式（`BlurWindow`）。
- `display-media-utility-feature-parity`: 为图片预览灯箱工具栏增加对接桌面宿主的“保存到本地”与“使用系统默认程序打开”操作及对应多语言提示。
- `feedback-popups-dialogs-motion`: 为通知组件增加局部父容器内联挂载栈（`GrowlParent`）、窗口激活态过滤与带确认/取消回调的持久询问型通知卡片。

## Impact

- **原语宿主与语言包 (`crates/antd-tokens`, `crates/antd-primitives`)**：
  - `AntLocale::image` 与 `AntLocale::common` 补充“保存到本地 / 使用默认程序打开”中英文词条；`DesktopHost` / `HeadlessHost` / `NativeHost` 扩展托盘与另存/外部打开接口（默认构建仍保持零 OS 弹窗依赖）。
- **组件与桌面包 (`crates/antd-widgets`, `crates/antd-desktop`, `crates/antd-rune`)**：
  - 更新 `image_modal.rs` / `notification.rs` / `window_chrome.rs`（可按 `TitleBar` / `WindowFrame` 清晰职责视需要拆分为子模块，以保持内聚优先），新增 `sprite.rs`。
- **文档站与自动化测试 (`examples/antd-gallery`)**：
  - 更新 `Image`、`Notification`、`TitleBar & WindowFrame` 文档演示并在「组件 -> 桌面原生」新增 `FloatingSprite & TrayHost` 文档页与微缩图，全量通过 `RuneTestHarness` 与 DX12 快照验收。