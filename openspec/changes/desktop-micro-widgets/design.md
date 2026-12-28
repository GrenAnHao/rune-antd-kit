# Design

## Context

动机见 `proposal.md` - Why，行为契约见 `specs/` 下 5 个能力规范。本变更在 `crates/antd-desktop/src/` 中落地第二梯队 5 个高频现代桌面微组件（`ProgressButton`、`Shield`、`ChatBubble`、`RunningBlock`、`CoverView`），复用 `UiCtx`、`WidgetStore`、`MotionPrimitives`（`animated_disclosure_box` 与 `slide_anim`）、`DesktopLocale` 与 `PartModifiers`。

## Goals / Non-Goals

**Goals:**
- 所有 5 个组件均提供受控与非受控（`cx.store()`）双模式、零 `thread_local!`、零 `unsafe`，按内聚职责组织模块并完整接入 `DesktopLocale` 中英文语言包。
- `RunningBlock` 严格兑现“未溢出则 0-FPS 完全休眠”与“悬停精确在当前相位暂停”。
- `CoverView` 采用固定行级披露拓扑（每行下方预留固定 keyed 披露槽，仅激活行高度展开），杜绝切换行时整页网格重建抖动。

**Non-Goals:**
- `ChatBubble` 专注于单条/列表消息气泡呈现、状态与插槽定制，不绑定特定的网络传输或 LLM 流式 SDK 协议。

## Decisions

### Decision 1: 双层裁剪与反色高可读前景实现 `ProgressButton`

- **方案**：
  - 按钮外框为固定高度 `control_height`（跟随 `ComponentSize` 与 `DensityProfile`）的 `.clip_rounded(radius)` 容器：底层为未完成态底色，中层为 `.pin(Some(0.0), Some(0.0), None, Some(0.0))` 且宽度按 `(pct / 100.0) * measured_w`（使用 `slide_anim(theme)` 平滑过渡）填充的主题进度条层，顶层为居中图标与等宽进度标签文本，确保布局拓扑在 `0%..100%` 切换期间恒定不变。

### Decision 2: 无缝左右拼接胶囊实现 `Shield`

- **方案**：
  - 采用水平 `row()` 容器外层统一 `.radius(radius).clip_rounded(radius)`（或左右分段分别设置 `[r, 0, 0, r]` 与 `[0, r, r, 0]` 圆角）：左侧 `Subject` 段默认采用中性深底（浅色/深色主题自适应对比色），右侧 `Status` 段采用语义色并根据 `relative_luminance(status_bg)` 自动选择纯白或深色前景文字，保证任意自定义颜色下 WCAG 对比度达标。

### Decision 3: 基于容器与内容双尺寸测量的 `RunningBlock` 按需动画

- **方案**：
  - 在 `WidgetStore` 中存储 `{ container_len: f32, content_len: f32, offset: f32, dir: f32, hovered: bool, last_tick: Option<f64> }`，通过布局测量回调更新 `container_len` 与 `content_len`。
  - 当 `auto_run && content_len <= container_len + 0.5` 或 `!theme.motion` 时，偏移归零且不注册任何 `LoopSpec` / `tick` 唤醒（0-FPS）；仅当实际溢出且 `!hovered` 时推进位移（`Runaway` 循环模式下双份首尾无缝拼接，`AutoReverse` 模式下在 `[0, content_len - container_len]` 区间折返）。

### Decision 4: 行分组固定拓扑披露 + `slide_anim` 指向箭头实现 `CoverView`

- **方案**：
  - 按 `cols`（由显式列数或 `container_w / item_min_w` 决定）将 `items` 切分为行切片 `row_idx`；每一行固定由 `[CardsRow(row_idx), DetailDisclosureBox(row_idx)]` 两层组成。
  - 当选中项位于 `row_idx` 时，`DetailDisclosureBox(row_idx)` 通过 `MotionPrimitives::animated_disclosure_box(theme)` 平滑展开高度，其顶部的菱形/三角箭头水平偏移 `arrow_x = col_idx * (card_w + gap) + card_w * 0.5` 绑定 `slide_anim(theme)`，实现同行切换时箭头丝滑横移、跨行切换时旧行平滑收起新行平滑展开。

## Risks / Trade-offs

- **[Risk] `ChatBubble` 外层若绑定整块点击事件会抢占内部文本的鼠标拖拽框选复制** → **Mitigation**: 气泡文本节点默认开启 `.selectable(true)`，仅在头像、重试按钮或显式操作栏上绑定点击处理器，不在文本包裹层拦截主键拖拽。
- **[Risk] `RunningBlock` 在 `AutoRun` 首帧尚未拿到测量宽度时误启动动画** → **Mitigation**: 初始测量值默认为 `0.0`（视为未溢出静止），首帧布局回调写入真实 `content_len > container_len` 后才平滑启动滚动。