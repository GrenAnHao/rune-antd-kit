# Design

## Context

动机见 `proposal.md` - Why，行为契约见 `specs/` 下 5 个能力规范。本变更在 `crates/antd-desktop/src/` 中落地第三梯队 WGPU 视觉与拓扑组件群（`WaveProgressBar`、`CirclePanel`、`HoneycombPanel`、`FlipClock`、`AnimationPath`、`OutlineText`、`CoverFlow`），严格遵循 `AGENTS.md` 中的抗锯齿圆弧/着色器规范（`OnceLock<ShaderSpec>`、线性 sRGB 色彩、禁止手动重复 `srgb_to_linear` 造成暗部死黑、静止态 `clock = false` 0-FPS）。

## Goals / Non-Goals

**Goals:**
- `WaveProgressBar` 采用纯 WGSL 片段着色器（4× 旋转网格超采样或 `fwidth` 解析抗锯齿）绘制容器裁剪与双层交错正弦波，零 CPU 每帧顶点重建开销。
- `CirclePanel` 与 `HoneycombPanel` 采用精确数学定位（`.pin(...)` 绝对坐标在计算好的包围盒容器内排布 keyed 子节点），支持子项数量变化时的平滑过渡与完全独立的子项交互。
- 单次动画（`FlipClock` 单秒翻转、`AnimationPath` 单次生长、`CoverFlow` 切页）结束后严格停止时钟唤醒回归 0-FPS。

**Non-Goals:**
- `CoverFlow` 不引入外部重型 3D 网格引擎依赖，通过 Rune 2.5D 层叠定位、尺寸缩放、阴影景深与透明度衰减在纯 2D UI 树上达成零开销透视封面流效果。

## Decisions

### Decision 1: `OnceLock<ShaderSpec>` WGSL 双正弦液面着色器实现 `WaveProgressBar`

- **方案**：
  - Uniform 布局传入：`fill_top` / `fill_bottom`（线性 sRGB）、`stroke_color`、`(progress_01, corner_radius, stroke_width, phase_speed)`。
  - 在 WGSL 中以 `sd_rounded_box`（当 `radius == min(w, h) * 0.5` 时自然退化为精确圆球 SDF）计算外轮廓遮罩与平滑外环描边；内部叠加两层不同波长、相位差与透明度的正弦水位函数 `y_wave = (1.0 - progress) * h + amp * sin(k * x + u_rune.time * speed + phase)`。
  - `clock` 激活条件设为 `theme.motion && progress > 0.001 && progress < 0.999`：空载 `0%` 与满载 `100%` 自动切为静态着色（0-FPS）。

### Decision 2: 极坐标与轴向六边形螺旋算法实现 `CirclePanel` / `HoneycombPanel`

- **方案**：
  - `CirclePanel`：给定直径 `D`、子项盒子宽高 `(iw, ih)` 与起始角 `theta_0`（弧度），外框尺寸 `(D + iw, D + ih)`，第 `i` 项左上角精确置于 `((D * 0.5) * (1.0 + cos(theta_i)), (D * 0.5) * (1.0 + sin(theta_i)))`。
  - `HoneycombPanel`：采用标准六边形环绕步进（中心 `(0, 0)`，第 `r` 环沿 6 个方向各走 `r` 步生成精确轴向坐标 `(q, s)`，再映射到像素笛卡尔坐标 `x = spacing * 1.5 * q`, `y = spacing * sqrt(3) * (s + 0.5 * q)`，平移至最小坐标归零），保证任意 `N` 个节点紧密呈正蜂窝对称排布。

### Decision 3: 基于上次已呈现数值快照的 `FlipClock` 局部卡片折页动画

- **方案**：
  - 在 `WidgetStore` 保存上一次渲染的各位数字 `prev_digits` 与翻页起始时刻。当传入的新时间使某一位 `d_new != d_old` 时，该数位槽位内的上半新页、下半旧页与翻转折页层在 `~280ms` 窗口内通过裁剪高度/缩放比例插值完成翻页，其余未变化数位不触发任何过渡。

### Decision 4: 折线弧长采样 `canvas_with` 实现 `AnimationPath` 与多重偏移轮廓 / 画布描边实现 `OutlineText`

- **方案**：
  - `AnimationPath`：将 SVG 路径（`M/L/H/V/C/Q/Z`）离线或按缓存键采样为累计弧长折线段表存入缓存，渲染时按当前 `[start_t, end_t]` 弧长窗口在 `rune::canvas_with` 中截取精确子路径绘制（单次模式通过 `WidgetStore` 驱动到 `1.0` 后即停止 `tick`）。
  - `OutlineText`：利用 8 方向圆周亚像素环形描边叠底 + 顶层锐利填充文本层（固定拓扑 keyed 层并标记描边层 `.a11y_hidden()`），使任意系统字体（含中文 `Microsoft YaHei` / `PingFang SC` 与自动换行）无需拆解字形轮廓即可获得高对比度描边文本且 100% 静态 0-FPS。

### Decision 5: 按画家顺序（两侧向中心）排布 keyed 槽位实现 `CoverFlow`

- **方案**：
  - 在固定高度舞台容器内，为可见窗口 `[-max_side..=max_side]` 内的卡片按 `|dist|` **从大到小** 的顺序挂载到父容器（确保中心 `dist == 0` 最后绘制、始终处于最顶层遮挡两侧），每张卡片携带自身的原始 `item_key` 并绑定 `slide_anim(theme)`，从而在索引切换时获得连续平滑的位置、宽高缩放与不透明度过渡。

## Risks / Trade-offs

- **[Risk] `CoverFlow` 在 `loop = true` 首尾跨越时卡片横穿整个舞台产生视觉乱飞** → **Mitigation**: 计算最短环绕有符号距离 `signed_ring_delta(idx, active, len)` 决定卡片位于左侧还是右侧，仅处于 `|delta| <= visible_wings + 1` 的卡片参与舞台定位。
- **[Risk] 连续波浪或路径流光页面在切走后仍在后台消耗定时器** → **Mitigation**: `WaveProgressBar` 依赖元素级 `ElementShader`（组件卸载后 GPU 自动不再执行该 shader）；`AnimationPath` / `FlipClock` 仅在挂载帧刷新活跃标记，未挂载时 `tick` 自动跳过。