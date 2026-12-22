# Proposal

## Why

在现代桌面客户端（AI 辅助工具、启动器/下载器、开发者状态栏、素材/插件市场与媒体播放器）中，除重型面板外还需要一组紧凑高表现力的微交互组件：`HandyControls` 中的进度一体化按钮（`ProgressButton`）、双段式状态胶囊徽章（`Shield`）、多角色对话气泡（`ChatBubble`）、仅溢出时才唤醒的智能跑马灯（`RunningBlock`）以及类 Finder/iTunes 的网格行内推开详情视图（`CoverView`）。这些控件在官方 Web 版 Ant Design 中完全空白，移植至 `crates/antd-desktop` 可显著提升桌面界面紧凑度与表现力。

## What Changes

- 新增 `ProgressButton` 进度一体化切换按钮：将操作触发、按钮背景平滑进度填充层（`0%..100%`）、进行中暂停/取消切换以及完成态反馈融合进单一按钮高度内，支持语义色彩变体、`DesktopLocale` 状态文案与无障碍 `progressbar` 语义。
- 新增 `Shield` 双段式状态徽章：复刻 Shields.io 风格 `[Subject | Status]` 左右拼合胶囊（支持前缀 `IconSource`、预设/自定义右侧状态色、等宽数值排版、可选点击链接/回调及键盘无粘滞焦点），适配桌面 `StatusBar` 与仪表盘。
- 新增 `ChatBubble` 对话气泡组件：支持发送方/接收方/系统角色左右对齐、头像与时间戳、发送中/已送达/已读/失败重试状态、气泡文本自由框选复制、富内容 `Slot`（代码块、工具调用卡片、图片）以及右键快捷操作菜单接入。
- 新增 `RunningBlock` 智能溢出滚动块：支持 `AutoRun`（仅当内容实际测量尺寸超出可视容器时才启动循环或 `AutoReverse` 乒乓滚动，放得下时严格保持 0-FPS 静止！）、水平/垂直方向、速度或周期配置、鼠标悬停自动暂停与 `theme.motion = false` 静态省略退化。
- 新增 `CoverView` 网格行内详情展开视图：支持多列自适应封面网格，点击任意封面卡片时在当前卡片所在行的正下方以固定拓扑平滑推开一整行详情面板，并渲染指向当前激活卡片的零过冲横移三角指示箭头，支持键盘方向键切换与 `Escape` 收起。

## Capabilities

### New Capabilities
- `desktop-progress-button`: 按钮背景内嵌平滑进度填充层与进行中暂停/取消切换的一体化进度操作按钮。
- `desktop-shield-badge`: 由主题段与状态值段拼接而成的双色紧凑状态徽章组件（支持图标、点击交互与等宽读数）。
- `desktop-chat-bubble`: 面向 IM 与桌面内嵌 AI 助手的多角色对话气泡组件，支持状态标记、可选中文本与富内容插槽。
- `desktop-running-block`: 具备溢出自动检测（未溢出严格 0-FPS）、单向循环/乒乓往返及悬停暂停的跑马灯滚动块。
- `desktop-cover-view`: 点击网格项在当前行正下方平滑推开全宽详情面板并带滑行指向箭头的封面详情视图。

### Modified Capabilities

## Impact

- **桌面组件包 (`crates/antd-desktop` & `crates/antd-rune`)**：
  - 在 `crates/antd-desktop/src/` 新增 `progress_button.rs`、`shield.rs`、`chat_bubble.rs`、`running_block.rs`、`cover_view.rs`，扩展 `DesktopLocale` 中英文文案并在 `prelude` 重导出。
- **文档站与微缩图 (`examples/antd-gallery`)**：
  - 在「组件 -> 桌面原生」分类新增演示文档页、微缩矢量图与 `[tier2-desktop.*]` 清单条目。
- **自动化测试**：
  - 通过 `RuneTestHarness` 校验 `RunningBlock` 未溢出 0-FPS 休眠与悬停暂停、`CoverView` 同行横移箭头与跨行展开高度过渡、`ProgressButton`/`ChatBubble`/`Shield` 8 维矩阵与 DX12 快照。