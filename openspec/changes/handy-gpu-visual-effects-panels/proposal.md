# Proposal

## Why

作为构建在 WGPU / DX12 原生渲染引擎上的桌面 UI 库，`antd-rune` 在着色器与几何布局上拥有 Web DOM 与传统 GDI 控件难以企及的硬件优势。对标 `HandyControls` 中最具视觉辨识度的特色控件群——液态波形进度器（`WaveProgressBar`）、环形径向轮盘与蜂窝拓扑面板（`CirclePanel` / `HoneycombPanel`）、机械翻页时钟（`FlipClock`）、SVG 矢量路径动态生长与描边轮廓字（`AnimationPath` / `OutlineText`）以及阶梯透视封面流（`CoverFlow`）——将这组视觉与拓扑控件移植入 `crates/antd-desktop`，能够直接覆盖集群监控大盘、径向快捷轮盘菜单、启动页品牌演出与多媒体画廊场景。

## What Changes

- 新增 `WaveProgressBar` 液态正弦波水位进度组件：基于 `OnceLock<ShaderSpec>` WGSL SDF 片段着色器实现 4× 抗锯齿圆形/圆角容器双正弦交错液面、垂直渐变填充、可调波浪描边与等宽百分比中心文本；在 `0%`、`100%` 或 `theme.motion = false` 时自动将着色器 `clock` 置为 `false` 回归 0-FPS 静止待机。
- 新增 `CirclePanel` 与 `HoneycombPanel` 几何拓扑容器：`CirclePanel` 按指定直径、起始偏移角与“子项保持垂直或切向朝向”将子元素均匀排布在圆周上（可直接构建桌面径向快捷轮盘菜单）；`HoneycombPanel` 以第 0 项为中心按六边形蜂窝螺旋环绕排布子项（适配服务器/GPU 节点健康拓扑大盘）。
- 新增 `FlipClock` 机械翻页时钟与倒计时组件：支持实时时间展示或目标截止时间倒计时模式（`HH:MM:SS` / `DD:HH:MM:SS`），数字变化瞬间触发上下半页折页翻转过渡动画，非翻转间隔期不产生连续空闲重绘。
- 新增 `AnimationPath` 与 `OutlineText` 矢量图形排版组件：`AnimationPath` 支持对任意 SVG 路径数据执行单次描边生长绘制、循环流光游走或按 `0.0..=1.0` 进度受控绘制；`OutlineText` 提供可配置描边粗细、描边色、填充色、对齐与换行的矢量轮廓突出标题字。
- 新增 `CoverFlow` 阶梯透视封面流组件：将封面集合以中心焦点放大置顶、左右两侧对称阶梯缩放与层叠偏移的画廊形态呈现，支持 `Loop` 首尾循环、点击侧卡平滑居中、`JumpTo(index)`、滚轮翻页与左右方向键导航。

## Capabilities

### New Capabilities
- `desktop-wave-progress-bar`: 基于 WGSL SDF 抗锯齿片段着色器的液态双正弦波水位进度器，支持边界进度与无动效模式下的 0-FPS 休眠。
- `desktop-radial-honeycomb-panels`: 支持圆周极坐标排布的 `CirclePanel`（径向菜单容器）与中心六边形螺旋排布的 `HoneycombPanel`（蜂窝拓扑矩阵）。
- `desktop-flip-clock`: 支持时钟与倒计时双模式、上下折页翻转过渡及秒间静止休眠的机械翻页时钟组件。
- `desktop-animation-path-outline-text`: 支持 SVG 路径动态描边生长/流光的 `AnimationPath` 与支持矢量内外轮廓描边的 `OutlineText`。
- `desktop-cover-flow`: 支持中心聚焦、两侧透视层叠缩放、循环滚动与键盘/滚轮导航的封面流画廊组件。

### Modified Capabilities

## Impact

- **桌面组件包 (`crates/antd-desktop` & `crates/antd-rune`)**：
  - 在 `crates/antd-desktop/src/` 新增 `wave_progress.rs`、`topology_panels.rs`（`CirclePanel` & `HoneycombPanel`）、`flip_clock.rs`、`animation_path.rs`、`outline_text.rs`、`cover_flow.rs`，扩展 `DesktopLocale`（如天/时/分/秒单位与无障碍读数）并在 `prelude` 重导出。
- **文档站与微缩图 (`examples/antd-gallery`)**：
  - 在「组件 -> 桌面原生」分类新增交互文档页、矢量微缩图及 `[tier2-desktop.*]` 清单条目。
- **自动化测试**：
  - 通过 `RuneTestHarness` + DX12 `--snap` / `--strip` 序列帧胶片验证 WGSL 波浪着色器抗锯齿与 `0%/100%` 停表 0-FPS、极坐标与蜂窝网格几何坐标精度、翻页时钟过渡及 `CoverFlow` 循环切换零过冲。