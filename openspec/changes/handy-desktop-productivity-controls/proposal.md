# Proposal

## Why

对照 `HandyControls` 的专业桌面扩展控件矩阵，当前 `antd-desktop` 虽已具备窗口外壳、右键菜单、命令面板、本地文件选择、十万行数据网格与停靠工作区，但在 IDE/设计器/工业监控/音视频工具场景仍缺少 5 类高频生产力核心控件：高密度双栏属性检查器（`PropertyGrid`）、前后差异卷帘与悬停预检滑块（`CompareSlider` / `PreviewSlider`）、带告警热区与缩放刻度的连续时间轴（`TimeBar`）、像素级局部放大镜与框选截图层（`Magnifier` / `ScreenshotOverlay`），以及重型工程软件标准的多分组功能区命令栏（`Ribbon`）。本变更旨在将这第一梯队 5 大生产力套件按 `antd-rune` 原生 GPU 标准（统一 `&UiCtx`、`WidgetStore`、完整 `DesktopLocale` 中英文国际化、`PartModifiers` 与 0-FPS 静止待机）落地至 `crates/antd-desktop` 并统一归入 `antd-gallery`「组件 -> 桌面原生」分类。

## What Changes

- 新增 `PropertyGrid` 双栏属性检查器组件：支持按 `Category` 折叠分组、顶部即时搜索过滤、`DragSession` 1:1 拖拽调整属性名列宽（`Escape` 回滚）、底部激活属性说明栏（`Description`），内置布尔（`Switch`）、数值（`InputNumber`）、文本/只读文本、枚举下拉、颜色块、日期时间、本地路径（`DesktopHost`）及水平/垂直对齐等类型编辑器，并支持自定义 `Slot` 属性编辑器与完整 `DesktopLocale` 多语言文案。
- 新增 `CompareSlider` 与 `PreviewSlider` 高阶滑块套件：`CompareSlider` 支持水平/垂直双向分割卷帘对比任意两个 `Slot` 子树或图像并支持键盘步进与 `Escape` 拖拽回滚；`PreviewSlider` 支持指针在轨道悬停移动（尚未点击改值）时实时计算 `PreviewPosition` 并跟随指针弹出自定义预览气泡。
- 新增 `TimeBar` 热区刻度时间轴组件：支持滚轮以指针为中心缩放时间跨度、拖拽平移时间窗口、渲染多段高亮 `Hotspots`（事件/录像/告警区间色带）、悬停时间游标读数与点击/拖拽定位 `SelectedTime`，全部数值采用 `font_tabular` 等宽排版。
- 新增 `Magnifier` 与 `ScreenshotOverlay` 视觉拾取套件：`Magnifier` 支持对目标区域提供可配置倍率（如 `2x..12x`）、圆/方视窗、十字准星与像素网格的局部放大浮层；`ScreenshotOverlay` 提供全窗口暗化镂空遮罩、框选与 8 方向控制柄调整、像素宽高坐标 HUD、角部放大镜预览、`Enter`/工具栏确认及 `Escape` 取消。
- 新增 `Ribbon` 功能区命令栏组件：支持 `RibbonTab`、`RibbonGroup`、快捷访问工具栏（QAT）、大图标主按钮与紧凑多行小按钮混排、双击页签头自动折叠为弹出浮层模式、键盘快捷键角标提示（KeyTips）以及与 `TitleBar` 的一体化融合挂载。

## Capabilities

### New Capabilities
- `desktop-property-grid`: 支持分类折叠、即时搜索、可调列宽、底部说明栏、多类型内置编辑器与自定义插槽的双栏高密度属性检查器面板。
- `desktop-compare-preview-sliders`: 支持双子树/图像实时卷帘对比的 `CompareSlider` 与支持未点击轨道悬停位置预检气泡的 `PreviewSlider`。
- `desktop-time-bar`: 支持滚轮时间跨度缩放、拖拽平移、多段热区色带（`Hotspots`）与等宽时间游标的连续时间轴刻度条。
- `desktop-magnifier-screenshot`: 支持可调倍率十字准星局部放大的 `Magnifier` 与支持 8 控制柄镂空选区裁剪、尺寸 HUD 的 `ScreenshotOverlay`。
- `desktop-ribbon-command-bar`: 支持多页签功能组、快捷访问栏、大小按钮自适应分组、折叠收起模式与快捷键角标的 `Ribbon` 命令栏。

### Modified Capabilities

## Impact

- **桌面组件包 (`crates/antd-desktop` & `crates/antd-rune`)**：
  - 在 `crates/antd-desktop/src/` 新增 `property_grid/`、`compare_slider.rs`、`preview_slider.rs`、`time_bar.rs`、`magnifier.rs`、`screenshot.rs`、`ribbon/` 模块（每文件严格 `< 800` 行，零 `thread_local!`，零 `unsafe`），扩展 `DesktopLocale` 中英文词条并在 `antd_desktop::prelude` 与 `antd_rune::prelude` 重导出。
- **文档站与微缩图 (`examples/antd-gallery`)**：
  - 在「组件 -> 桌面原生」分类新增对应文档页、矢量微缩图及 `[tier2-desktop.*]` 对拍豁免条目。
- **自动化测试**：
  - 全量接入 `RuneTestHarness`（8 维主题×密度×中英文矩阵、多帧拖拽+`Escape`回滚、滚轮缩放与 0-FPS 待机断言）及 DX12 `--snap` / `--strip` 视觉校验。