<p align="center"><a href="https://grenanhao.github.io/rune-antd-kit/?locale=zh-CN"><img src="docs/assets/social-preview.png" alt="Ant Design Rune — 142 个纯 Safe Rust 原生 GPU 组件" width="100%" /></a></p>

<h1 align="center">Ant Design Rune (<code>antd-rune</code>)</h1>

<p align="center">
  <strong>142 个 100% Safe Rust 原生 GPU 组件全家桶 — Ant Design v6 · 示波器/FFT/逻辑分析仪 · 工控 SCADA · FlowCanvas 节点流 · Blockly IDE · 5 区原生 IDE · 19 页 GPU 图表</strong><br />
  <sub><code>v1.0.3</code> 稳定版 · ~45 万行 <code>#![forbid(unsafe_code)]</code> · 零 Electron / 零 DOM / 零 WebView · 严格 <code>0 FPS</code> 静止 · 一套代码编译 DX12 / Metal / Vulkan / WebGPU (WASM)</sub>
</p>

<p align="center">
  <a href="README.md">English</a> ·
  <strong>简体中文</strong> ·
  <a href="https://grenanhao.github.io/rune-antd-kit/?locale=zh-CN"><strong>▶ 打开在线 WebGPU / WASM 演示</strong></a> ·
  <a href="https://github.com/GrenAnHao/rune-antd-kit/releases/latest"><strong>⬇ 下载三端原生桌面二进制 (Win / Mac / Linux)</strong></a>
</p>

<p align="center">
  <a href="https://github.com/GrenAnHao/rune-antd-kit/stargazers"><img src="https://img.shields.io/github/stars/GrenAnHao/rune-antd-kit?style=flat-square&color=1677FF&logo=github" alt="GitHub Stars" /></a>
  <a href="https://grenanhao.github.io/rune-antd-kit/?locale=zh-CN"><img src="https://img.shields.io/badge/在线体验-WebGPU%20%2F%20WASM-13C2C2?style=flat-square&logo=webassembly&logoColor=white" alt="在线 Web Demo" /></a>
  <a href="https://github.com/GrenAnHao/rune-antd-kit/releases/latest"><img src="https://img.shields.io/badge/Release-v1.0.3%20Stable-52C41A?style=flat-square" alt="v1.0.3 Stable" /></a>
  <a href="#-一套代码跨平台交叉编译与原生-gpu-渲染"><img src="https://img.shields.io/badge/GPU-DX12%20%7C%20Metal%20%7C%20Vulkan%20%7C%20WebGPU-1677FF?style=flat-square" alt="原生 GPU 后端" /></a>
  <a href="Cargo.toml"><img src="https://img.shields.io/badge/Rust-2024%20Edition-DEA584?style=flat-square&logo=rust&logoColor=white" alt="Rust 2024" /></a>
  <a href="Cargo.toml"><img src="https://img.shields.io/badge/Safety-100%25%20Safe%20Rust-52C41A?style=flat-square" alt="100% Safe Rust" /></a>
  <a href="#-分类组件矩阵v103"><img src="https://img.shields.io/badge/路由总数-142%20组件%20%2B%203%20框架%20%3D%20145-722ED1?style=flat-square" alt="145 Gallery Routes" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-F5222D?style=flat-square" alt="MIT License" /></a>
</p>

<p align="center">
  <a href="#-零安装在线试玩浏览器直连-webgpu--wasm">在线试玩</a> ·
  <a href="#-一套代码跨平台交叉编译与原生-gpu-渲染">跨平台编译</a> ·
  <a href="#-分类组件矩阵v103">组件矩阵</a> ·
  <a href="#-性能与内存亮点">性能摘要</a> ·
  <a href="#-原生桌面七大支柱实机展示">七大支柱</a> ·
  <a href="#-应用与主题实机预览">应用预览</a> ·
  <a href="#-71-个组件全览快照">71 个组件</a> ·
  <a href="#-桌面原生组件套件-16">桌面套件 (16)</a> ·
  <a href="#-工作区架构">工作区架构</a> ·
  <a href="#-快速开始热开发与快照生成">快速开始</a> ·
  <a href="CHANGELOG.md">更新日志</a>
</p>

---

## ▶ 零安装在线试玩（浏览器直连 WebGPU / WASM）

同一套纯 Safe Rust GPU 代码直接编译到浏览器 **WebGPU / WASM**（不支持 WebGPU 时自动无感回退 CPU），点击下方任意场景即可秒进实机交互：

| 旗舰套件 | 核心看点 | 一键在线试玩 |
| --- | --- | --- |
| **145 路由完整组件画廊** | 71 个 Ant Design v6 规范组件、实时 Token Playground、亮暗切换与双语切换 | [**打开完整画廊 →**](https://grenanhao.github.io/rune-antd-kit/?locale=zh-CN) |
| **Signal 与 GPU DSP 实验室** | 双通道示波器、**67.9 µs** 2048 点 Radix-2 FFT、5 配色 STFT 语谱图、`SPI`/`I2C`/`UART` 逻辑分析仪 | [**直达 DSP 实验室 →**](https://grenanhao.github.io/rune-antd-kit/?scene=signal-dsp-lab-dark&locale=zh-CN) |
| **FlowCanvas 节点流画布** | 8 套创意预设（AI 视频流 / 3D PBR / 游戏蓝图 / 无限白板 / 120+ 虚拟化）、11 种自动布局与 DAG 脉冲 | [**直达节点画布 →**](https://grenanhao.github.io/rune-antd-kit/?scene=node-graph-video-dark&locale=zh-CN) |
| **工控 SCADA 与物理开关** | ISA-101 PID 面板、P&amp;ID 工艺图、可连续掀开的防护盖安全开关（&ge;65% 锁定）与旋转复位蘑菇头急停 | [**直达 SCADA 看板 →**](https://grenanhao.github.io/rune-antd-kit/?scene=ind-scada-dashboard-dark&locale=zh-CN) |
| **BlocklyWorkspace 积木 IDE** | 9 分类 / 45 积木、`Zelos`/`Geras`/`Thrasos` 三套渲染器、Python/JS/Rust/Lua 实时代码生成与虚拟硬件运行 | [**直达积木 IDE →**](https://grenanhao.github.io/rune-antd-kit/?scene=blockly-workspace-dark&locale=zh-CN) |
| **5 区原生开发者工作台 (IDE)** | 多区停靠 IDE、语法级 `DiffViewer`、**十万行 `LogViewer`（3ms P95）**、`JsonTree`、`.env` 编辑与 ANSI 终端 | [**直达原生 IDE →**](https://grenanhao.github.io/rune-antd-kit/?scene=dev-workbench-dark&locale=zh-CN) |
| **19 页 GPU 图表与离线地图** | K 线图、组织架构/脑图、桑基图、旭日图、小提琴图、力导向网络图及离线矢量世界/中国 34 省地图 | [**直达图表看板 →**](https://grenanhao.github.io/rune-antd-kit/?scene=chart-dashboard-dark&locale=zh-CN) |
| **十万行实时金融数据表** | `VirtualDataGrid`（**10 万行 6ms P95**）、柱状迷你图、涨跌闪烁胶囊、实时分组汇总与暂停 `0 FPS` 休眠 | [**直达金融行情表 →**](https://grenanhao.github.io/rune-antd-kit/?scene=desktop-data-grid-finance&locale=zh-CN) |
| **AI 与对话工作台** | `ChatList`、`ThoughtChain` 思维链、语法 `CodeBlock`、内嵌 `Mermaid` 与 382 枚 AI/品牌矢量图标 | [**直达 AI 工作台 →**](https://grenanhao.github.io/rune-antd-kit/?scene=ai-workbench-dark&locale=zh-CN) |

> 想体验原生桌面满血帧率？直接前往 [**GitHub Releases**](https://github.com/GrenAnHao/rune-antd-kit/releases/latest) 下载 **Windows (DX12)**、**macOS Apple Silicon (Metal)**、**Linux (Vulkan)** 预编译可执行文件。

### 🎬 原生 GPU 实机交互动图预览（Windows DX12 60 FPS 无头直出）

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="https://grenanhao.github.io/rune-antd-kit/?scene=ind-mechanical-switches-dark&locale=zh-CN">
        <img src="docs/assets/demos/switches.gif" alt="连续物理行程防护盖开关与旋转复位急停" width="100%" />
      </a><br />
      <strong>真实物理行程工控安全开关</strong><br />
      <sub>防护盖连续掀开 &ge;65% 机械锁定、投入拨杆、拍下急停并旋转 60&deg; 复位 — <a href="https://grenanhao.github.io/rune-antd-kit/?scene=ind-mechanical-switches-dark&locale=zh-CN">在线拖拉体验 →</a></sub>
    </td>
    <td width="50%" valign="top">
      <a href="https://grenanhao.github.io/rune-antd-kit/?scene=signal-dsp-lab-dark&locale=zh-CN">
        <img src="docs/assets/demos/dsp-lab.gif" alt="信号与 GPU DSP 实验室实机演示" width="100%" />
      </a><br />
      <strong>信号与 GPU DSP 实验室（67.9 µs FFT）</strong><br />
      <sub>60 FPS 双通道示波器、2048 点 Radix-2 FFT、5 配色语谱图与 SPI/I2C/UART 解码 — <a href="https://grenanhao.github.io/rune-antd-kit/?scene=signal-dsp-lab-dark&locale=zh-CN">在线体验 →</a></sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="https://grenanhao.github.io/rune-antd-kit/?scene=node-graph-video-dark&locale=zh-CN">
        <img src="docs/assets/demos/flow-canvas.gif" alt="FlowCanvas 节点流画布实机演示" width="100%" />
      </a><br />
      <strong>FlowCanvas · DAG 脉冲与 120+ 虚拟化大图</strong><br />
      <sub>贝塞尔连线实时柔性随动、DAG 执行脉冲、3D PBR 与 124 节点视口裁剪 — <a href="https://grenanhao.github.io/rune-antd-kit/?scene=node-graph-video-dark&locale=zh-CN">在线体验 →</a></sub>
    </td>
    <td width="50%" valign="top">
      <a href="https://grenanhao.github.io/rune-antd-kit/?scene=desktop-data-grid-finance&locale=zh-CN">
        <img src="docs/assets/demos/finance-grid.gif" alt="十万行实时金融数据网格实机演示" width="100%" />
      </a><br />
      <strong>十万行实时金融 VirtualDataGrid</strong><br />
      <sub>60ms 高频推流、24 柱迷你图、红绿涨跌闪烁与实时分组聚合（暂停严格 0 FPS） — <a href="https://grenanhao.github.io/rune-antd-kit/?scene=desktop-data-grid-finance&locale=zh-CN">在线体验 →</a></sub>
    </td>
  </tr>
</table>

---

## 🌐 一套代码跨平台交叉编译与原生 GPU 渲染

**原生 GPU 渲染 + 一套纯 Rust 代码跨平台交叉编译**（`#![forbid(unsafe_code)]`，零 DOM、零 Electron、零 WebView）：同一套组件库与 `antd-gallery` 无需重写，即可直接交叉编译为三端原生桌面二进制与浏览器 WASM / WebGPU 应用，在不支持 WebGPU 的浏览器上自动回退 CPU 渲染，静态画面严格 `0 FPS` 休眠：

| 平台 | 目标三元组 | GPU 后端 | 分发方式 |
| --- | --- | --- | --- |
| **Windows** | `x86_64-pc-windows-msvc` | DirectX 12 | 原生 `.exe`（[GitHub Releases](https://github.com/GrenAnHao/rune-antd-kit/releases)） |
| **macOS** | `aarch64-apple-darwin` | Metal | 原生 Apple Silicon 二进制（[GitHub Releases](https://github.com/GrenAnHao/rune-antd-kit/releases)） |
| **Linux** | `x86_64-unknown-linux-gnu` | Vulkan | 原生 Wayland/X11 二进制（[GitHub Releases](https://github.com/GrenAnHao/rune-antd-kit/releases)） |
| **Web（浏览器）** | `wasm32-unknown-unknown` | WebGPU + 自动 CPU 回退 | 静态 WASM 产物（[在线 Web Demo](https://grenanhao.github.io/rune-antd-kit/?locale=zh-CN)） |

---

## 📦 分类组件矩阵（`v1.0.3`）

`antd-rune` `v1.0.3` 完整提供 **8 大分组共 142 个组件页 + 3 个框架页（`overview`、`changelog`、`desktop`）= 145 个交互式 `antd-gallery` 路由**，并附带 `antd-pro-kit` 企业级复合模式（`antd-pro`），全面覆盖 **7 大原生桌面核心支柱**（`BlocklyWorkspace`、`FlowCanvas`、升级至 **19 页** 的 Ant Design Charts v2、5 区 IDE `Dev Workbench`、工控仪表与物理行程开关、Signal/DSP 分析套件及 AI 对话工作台）：

| 分组 / 层次 | Feature Flag | 页面数 | 包含模块与组件 |
| --- | --- | :---: | --- |
| **1. Ant Design v6.7.3 官方核心** | `widgets-full` *(默认)* | **71** | **通用 (4)**：`Button`, `FloatButton`, `Icon`, `Typography` · **布局 (7)**：`Divider`, `Flex`, `Grid`, `Layout`, `Masonry`, `Space`, `Splitter` · **导航 (7)**：`Anchor`, `Breadcrumb`, `Dropdown`, `Menu`, `Pagination`, `Steps`, `Tabs` · **数据录入 (18)**：`AutoComplete`, `Cascader`, `Checkbox`, `ColorPicker`, `DatePicker`, `Form`, `Input`, `InputNumber`, `Mentions`, `Radio`, `Rate`, `Select`, `Slider`, `Switch`, `TimePicker`, `Transfer`, `TreeSelect`, `Upload` · **数据展示 (20)**：`Avatar`, `Badge`, `Calendar`, `Card`, `Carousel`, `Collapse`, `Descriptions`, `Empty`, `Image`, `Listy`, `Popover`, `QRCode`, `Segmented`, `Statistic`, `Table`, `Tag`, `Timeline`, `Tooltip`, `Tour`, `Tree` · **反馈 (11)**：`Alert`, `Drawer`, `Message`, `Modal`, `Notification`, `Popconfirm`, `Progress`, `Result`, `Skeleton`, `Spin`, `Watermark` · **其他 (4)**：`Affix`, `App`, `BorderBeam`, `ConfigProvider` |
| **2. 原生桌面扩展套件** | `desktop` *(默认)* | **16** | `TitleBar`/`WindowFrame`, `ContextMenu`, `CommandPalette`/`Shortcuts`, `FilePicker`/`DropZone`, `VirtualDataGrid`（十万行）, `SplitWorkspace`/`DockPanel`, `FloatingBlock`, `ConfettiCannon`, `PropertyGrid`, `CompareSlider`/`PreviewSlider`, `TimeBar`（多轨 APM/NVR/NLE 泳道）, `Magnifier`/`ScreenshotOverlay`, `Ribbon`, `Mermaid`（17 类图 / 16 主题）, `Markdown`（`BlockChrome` / GFM / LaTeX）, `BlocklyWorkspace`（9 分类 / 45 积木、`Zelos`/`Geras`/`Thrasos`、4 语言代码生成、虚拟硬件运行时），及统一 `AntIcon` 扩展图标目录（`382` 品牌/AI + `37` 扩展描边） |
| **3. Signal 与 GPU DSP 套件** | `signal` *(默认)* | **8** | `Signal &amp; DSP Lab` 旗舰实验室、`PlotCanvas`（双 Y 轴/Log10/框选/斜率游标）、`AudioWaveform`（百万采样/Loop/Cue/Minimap/dB 标尺）、`Oscilloscope`（Math/触发/自动测量/`XY` 李萨如）、`SpectrumAnalyzer`（Radix-2 FFT/dBFS/峰值保持/THD/SNR）、`Spectrogram`（STFT/5 套配色）、`LogicAnalyzer`（8/16 通道 `SPI`/`I2C`/`UART` 解码气泡与 Hex 总线）、`BodePlot`（`GM`/`PM`）/`EyeDiagram`/`ConstellationPlot` |
| **4. AI 与对话工作台** | `ai` *(默认)* | **8** | `AI Workbench` 旗舰工作台 + 7 个专题页（涵盖 11+ 原语）：`ChatBubble`/`ChatList`, `ChatComposer`, `ThoughtChain`/`ThinkingPanel`, `WelcomeBanner`/`PromptSuggestions`, `CodeBlock`/`Snippet`, `ActionIcon`/`EditableText`/`SearchBar`/`ModelBadge`/`TokenTag`, `SideNav`/`DraggablePanel` |
| **5. 工控仪表与物理行程开关** | `industrial` *(默认)* | **10** | `SCADA Dashboard` 旗舰面板、`RealtimeTrend`、`DialGauge`/`RadialGauge`/`LevelMeter`/`TankGauge`/`BargraphMeter`/`ThermometerGauge`、`StatusLamp`/`AlarmBanner`、`DigitalReadout`/`SevenSegment`/`RotaryKnob`、`PIDFaceplate`、`ValveActuator`/`PumpMotor`/`PipeFlow`、`CompassHeading`/`AttitudeIndicator`/`Synchroscope`/`AnalogMultimeter`、`BitRegister`，及全套连续物理行程可拖拉开关（`SafetySwitch`、`EStopButton`、`CircuitBreaker`、`KnifeSwitch`、`ToggleSwitch`、`SelectorSwitch`、`LinearFader`/`ThrottleLever`、`KeySwitch`） |
| **6. Ant Design Charts（GPU）** | `charts` *(默认)* | **19** | `Charts Dashboard`、`LineAreaChart`/`Sparkline`、`BarChart`、`PieDonutChart`、`Heatmap`（矩阵/日历）、`DualAxesChart`/`WaterfallChart`/`BulletChart`、`RadarChart`/`Scatter`/`Bubble`/`BoxPlot`、`RoseChart`/`FunnelChart`/`LiquidChart`（`0 FPS` 静止）/`RadialBarChart`、`TreemapChart`/`SankeyChart`、`StockChart`/`CandlestickChart`、`ViolinChart`/`HistogramChart`、`BidirectionalBarChart`/`MixChart`/`TinyProgress`/`TinyRing`、`GaugeChart`/`VennChart`、`WordCloudChart`/`CirclePackingChart`、`SunburstChart`/`ChordChart`、`RelationGraph`（`OrganizationChart` 四向 `TB`/`BT`/`LR`/`RL` 与 `-`/`+N` 折叠计数、`MindMap`、`FlowDirectionGraph`）、`IndentedTree`/`FishboneGraph`/`DendrogramGraph`、`NetworkGraph`、离线矢量 `ChoroplethMap`/`GeoScatterMap`（Natural Earth 110m 世界与 Albers 中国 34 省 + 南海诸岛附图）以及共享 `plot_kit` 与 `graph_chrome` |
| **7. 开发者工作台（原生 IDE）** | `devtools` *(默认)* | **9** | 5 区 `SplitWorkspace` `Dev Workbench`（Activity Bar/多标签 Breadcrumb/Status Bar）、`DiffViewer`（语法着色/斜线空行/Stage &amp; Revert）、`LogViewer`（十万行虚拟/正则高亮/JSON 抽屉）、`JsonTree`/`ObjectInspector`、`KeyValueEditor`（Table↔Bulk .env/预设/cURL）、`KanbanBoard`（跨列拖拽/抽屉/筛选）、`FileTree`（矢量图标/CRUD）、`TerminalPanel`（ANSI/`0 FPS`）、`DiagnosticsPanel` |
| **8. `FlowCanvas`** | `node-graph` *(默认)* | **1** | `NodeGraph` / `FlowCanvas`：**8 套旗舰创意预设**（`AI Agent`、`AI 视频生成流`、`3D PBR 着色器`、`无限白板画布`、`游戏逻辑蓝图`、`120+ 虚拟化拓扑大图`、`SCADA 工艺流`、`嵌套 SubFlow`）、**19 种纯矢量 `Shape` 自定义 `NodeRenderer`**（`default_custom_node_renderers`、`nodrag`/`nowheel` 隔离、`0.25×–2.5×` 等比缩放）、**5 种边型**（`Bezier`/`SmoothStep`/`Step`/`Straight`/`Floating` 动态悬浮边 + 平行边偏移/Waypoints/`EdgeLabelRenderer` 胶囊）、**11 种确定性复合安全自动布局**（`GraphLayoutKind`：层级 `LR`/`TB`/`RL`/`BT`、紧凑树 `LR`/`TB`、径向、力导向、环形、网格、泳道）、`FlowController`、`Quick-Add`、`Ctrl+F` 搜索跳转、DAG 脉冲执行（`compute_dag_waves`）、Space/中键平移、全屏专注画布、`120+` 视口裁剪（`only_render_visible_elements`）、Undo/Redo、JSON 快照与严格 `0 FPS` 静止 |
| **框架壳页面** | *`antd-gallery`* | **3** | `overview`, `changelog`, `desktop` 工作台（*71+16+8+8+10+19+9+1 + 3 = **145 路由***） |
| **企业级复合模式** | `pro` | *kit* | `SchemaForm`, `ProToolbar`, `CrudToolbar`, `ProLocale`（`antd-pro-kit`，见 `examples/antd-pro`） |

---

## ⚡ 性能与内存亮点

**Sprint 14** 收官阶段在 Windows 11（i9-12900H）下使用 `--profile test-quick`（`[optimized]`）无头实测（`examples/antd-gallery/tests/perf_bench.rs`），完整对比（含 Sprint 8/Sprint 5 基线）与内存曲线详见 **[`docs/PERFORMANCE.md`](docs/PERFORMANCE.md)**（测试套件同时包含 `LargeBlueprint120` 124 节点 / 185 边虚拟化对比基准 `bench_08_node_graph_large_blueprint_120_virtualization`）：

| 基准负载 | P50 (ms) | P95 (ms) | 说明 |
| --- | ---: | ---: | --- |
| **全量 137 路由 Cold / Hot 切换** | 12.578 / 12.722 | 39.873 / 24.645 | 相比 Sprint 8（119 路由），Cold P99 **95.711 ms（-1.2%）** |
| **`VirtualDataGrid` 100k / `Listy` 50k 虚拟滚动** | 3.341 / 0.962 | **6.008 / 1.454** | 严格 `O(可见行)` DOM |
| **`LogViewer` 100k 滚动 / 级别过滤（20×）** | 2.317 / 1.909 | **3.049 / 2.338** | 1-byte/行 `LogLevelIndex` 缓存，仅 25 行 DOM；正则过滤后滚动 **0.173 ms P95** |
| **`Dev Workbench` `SplitWorkspace` 分栏拖拽（40f）** | 6.750 | **8.062** | `< 49%` 帧预算，静止 `0 FPS` |
| **Ant Design Charts（`DualAxes`/`Treemap`/`Sankey`/`Stock`/`GeoMap`）** | 0.003–1.077 | **0.003–1.961** | `LineArea` `2.244`，`Heatmap` `3.041`，全静态 `0 FPS` |
| **`FlowCanvas` / `NodeGraph` 综合（11 节点，162f）** | 3.647 | **5.849** | 平移拖拽 `4.647`、`SubFlow` 预设 `6.769`、`Shift` 多选+`MiniMap` `5.446` |
| **工控（`SafetySwitch` / `PIDFaceplate` / `SCADA Dashboard`）** | 0.773–4.799 | **0.928–6.806** | 连续物理行程与全看板 `< 41%` 帧预算 |
| **Signal &amp; DSP（`FFT 2048` / `STFT` / `Logic` / `BodePlot`）** | 0.002–0.871 | **0.002–1.423** | **2048 点 Radix-2 FFT `67.9 µs` P50**，`SPI/I2C/UART` 解码 `2 µs` |
| **3 轮完整遍历内存 &amp; `WidgetStore` GC（137×3 + 20 切换）** | — | — | `Non-idle static pages == 0`；峰值恒定 `542 -> 6`；R1→R3 **`+20.25 MiB`** |

---

## ✨ 核心特性

| 维度 | 实现细节 |
| --- | --- |
| **1:1 官方设计规范与 618 枚统一图标** | 完整复刻 Ant Design v6 三层 Design Token（`SeedToken` → `MapToken` → `AliasToken` + `ResolvedComponentTokens`）并严格校验 `@ant-design/colors`，内置 **618 枚统一 `AntIcon` 矢量图标**：**199** 枚官方同步 `1024×1024` Ant Design 图标（`163` Outlined + `36` Filled/TwoTone）、**382** 枚内置品牌/AI/LLM/认证/通信图标（`find_model_icon` / `find_provider_icon`）及 **37** 枚扩展描边图标（`STROKE_*`）。 |
| **零 DOM 原生 GPU 渲染与跨平台交叉编译** | 直接构建于 Rune 原生图形管线（**`DX12 / Metal / Vulkan / WebGPU`**），配合 `DesktopHost` 宿主抽象、`rune::time` 跨平台时钟、三端原生 Release CI 与 GitHub Pages Web 自动部署实现**一套代码跨平台交叉编译**；全工作区启用 `#![forbid(unsafe_code)]`、`unused_must_use = "deny"`、零生产 `thread_local!`，默认严格 `0 FPS` 静止，自定义 WGSL Shader 统一通过 `antd_rune::builtin_shaders()` 预热并具备 `UiCtx::shader_status` CPU/Shape 回退。 |
| **真实交互、桌面体验与响应式布局** | 原生无边框 `TitleBar`/`WindowFrame` 窗体外壳、4 档 `DensityProfile`（`Standard`/`Compact`/`DesktopCompact`/`IdeDense`）、惰性双语 `AntLocale`（`en-US`/`zh-CN`）+ `CustomLocale`、OS 级置顶 `Notification` 桌面浮层、仅键盘触发焦点环（`.keyboard_focus_only()`）、`1:1` 拖拽零漂移（`Splitter` / `Slider` / `ColorPicker`）、`Button` / `Switch` 弥散波纹、`Anchor` 双向绑定平滑滚动、`< 768px` 自动收起为 `Drawer` 侧栏。 |
| **Web vs Rune 自动化对拍** | 内置 [`tools/parity`](tools/parity/pyproject.toml) 自动化 Playwright vs Rune 对比流水线、[`tools/dev_watch.ps1`](tools/dev_watch.ps1) 热重载并排对照与 [`tools/capture_readme_snaps.py`](tools/capture_readme_snaps.py) 全量无头快照脚本。 |

---

## 🖼️ 应用与主题实机预览

以下画面均由 Windows DX12 后端通过 `--snap` 无头实机渲染生成（非 Web 截图）：

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/showcase/overview-light.png">
        <img src="docs/assets/showcase/overview-light.png" alt="组件总览 · Light 模式" width="100%" />
      </a><br />
      <strong>组件总览 · 浅色主题 (Light)</strong><br />
      <sub>8 大分组共 142 个组件页、1:1 官方顶栏与即时搜索过滤（<code>antd-gallery --scene overview</code>）</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/showcase/overview-dark.png">
        <img src="docs/assets/showcase/overview-dark.png" alt="组件总览 · Dark 模式" width="100%" />
      </a><br />
      <strong>组件总览 · 深色主题 (Dark)</strong><br />
      <sub>暗色色板梯度与语义表面自动派生（<code>antd-gallery --scene dark</code>）</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/showcase/spec-introduce.png">
        <img src="docs/assets/showcase/spec-introduce.png" alt="设计规范与 Token Playground" width="100%" />
      </a><br />
      <strong>设计规范 &amp; 实时 Token Playground</strong><br />
      <sub>5 个设计规范页签 + 主色/圆角/尺寸实时派生实验室（<code>antd-gallery --scene spec</code>）</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/showcase/overview-mobile.png">
        <img src="docs/assets/showcase/overview-mobile.png" alt="响应式窄屏视图 480x820" width="100%" />
      </a><br />
      <strong>响应式窄屏重构 (480×820)</strong><br />
      <sub>低于 768px 自动切换移动导航抽屉与自适应卡片网格</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/showcase/pro-dashboard.png">
        <img src="docs/assets/showcase/pro-dashboard.png" alt="Ant Design Pro Dashboard" width="100%" />
      </a><br />
      <strong>Ant Design Pro · 监控概览台</strong><br />
      <sub>深色 <code>#001529</code> 可折叠侧栏、KPI 统计卡片、时间轴与日历（<code>antd-pro --scene dashboard</code>）</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/showcase/pro-table.png">
        <img src="docs/assets/showcase/pro-table.png" alt="Ant Design Pro Work Orders Table" width="100%" />
      </a><br />
      <strong>Ant Design Pro · 工单管理表格</strong><br />
      <sub>排序、全选/反选、状态标签、Popconfirm 与 Drawer/Modal 联动（<code>antd-pro --scene table</code>）</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/showcase/desktop-workbench.png">
        <img src="docs/assets/showcase/desktop-workbench.png" alt="原生桌面组件工作台" width="100%" />
      </a><br />
      <strong>原生桌面套件工作台</strong><br />
      <sub>集成 <code>WindowFrame</code> + <code>SplitWorkspace</code> + 万行 <code>VirtualDataGrid</code> + <code>ContextMenu</code> + <code>CommandPalette</code> 与 16 张套件入口卡片（<code>antd-gallery --scene desktop</code>）</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/showcase/data-grid-finance.png">
        <img src="docs/assets/showcase/data-grid-finance.png" alt="VirtualDataGrid 实时金融行情看板" width="100%" />
      </a><br />
      <strong>VirtualDataGrid · 实时金融行情看板</strong><br />
      <sub>暗色高密度仪表盘：24 柱迷你走势图、红绿涨跌闪烁胶囊、可编辑持仓量、动态行分组，暂停时严格 0 FPS（<code>antd-gallery --scene desktop-data-grid-finance</code>）</sub>
    </td>
  </tr>
</table>

---

## 🚀 原生桌面七大支柱实机展示

以下 56 张精选画面均由 Windows DX12 后端通过 `--snap` 无头实机渲染生成，直观展示七大原生桌面支柱（默认严格 `0 FPS` 静止）：

### BlocklyWorkspace — 可视化积木编程 (2)

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/blockly-ide.png">
        <img src="docs/assets/pillars/blockly-ide.png" alt="BlocklyWorkspace 积木编程工作台" width="100%" />
      </a><br />
      <strong>BlocklyWorkspace · 可视化积木工作台</strong><br />
      <sub>9 大分类 45 种积木、影子积木自动替换/恢复、Mutator 变形器、Python/JS/Rust/Lua 四语言实时代码生成、虚拟 GPIO/PWM/Sensor 单步解释器与 JSON 往返（<code>--scene blockly-workspace-dark --demo blockly-workspace/blk-ide-workbench</code>）</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/blockly-renderer-styles.png">
        <img src="docs/assets/pillars/blockly-renderer-styles.png" alt="BlocklyWorkspace 三种官方渲染风格" width="100%" />
      </a><br />
      <strong>三种官方渲染风格 · Zelos / Geras / Thrasos</strong><br />
      <sub>支持圆润 Scratch 3（<code>Zelos</code>）、经典立体斜角（<code>Geras</code>）与现代几何扁平（<code>Thrasos</code>）实时切换，字段/标签/变形器随缩放等比清晰（<code>--scene blockly-workspace --demo blockly-workspace/blk-renderer-styles</code>）</sub>
    </td>
  </tr>
</table>

### NodeGraph / FlowCanvas (6)

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/node-graph-video.png">
        <img src="docs/assets/pillars/node-graph-video.png" alt="FlowCanvas AI 视频生成流预设" width="100%" />
      </a><br />
      <strong>AI 视频生成流 · 自定义矢量节点</strong><br />
      <sub>三分法分镜预览、步进器、运镜轨迹、音频波形与胶片齿孔节点，内嵌交互通过 <code>nodrag</code>/<code>nowheel</code> 隔离（<code>--scene node-graph-video-dark</code>）</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/node-graph-3d.png">
        <img src="docs/assets/pillars/node-graph-3d.png" alt="FlowCanvas 3D PBR 着色器预设" width="100%" />
      </a><br />
      <strong>3D 程序化建模与 PBR 着色器</strong><br />
      <sub>等轴测线框、程序化噪点高度场、CSG 布尔运算与实时着色 BSDF 球体及色板（<code>--scene node-graph-3d-dark</code>）</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/node-graph-whiteboard.png">
        <img src="docs/assets/pillars/node-graph-whiteboard.png" alt="FlowCanvas 无限白板画布预设" width="100%" />
      </a><br />
      <strong>无限白板画布 · 动态悬浮边</strong><br />
      <sub>双向边界动态 <code>Floating</code> 悬浮边、可切换色点便签、可勾选任务清单与 Markdown 卡片（<code>--scene node-graph-whiteboard</code>）</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/node-graph-subflow.png">
        <img src="docs/assets/pillars/node-graph-subflow.png" alt="FlowCanvas 嵌套 SubFlow 预设" width="100%" />
      </a><br />
      <strong>嵌套 SubFlow 父子容器</strong><br />
      <sub>多层可折叠分组容器、<code>NodeExtent::Parent</code> 边界约束、MiniMap 缩略图、右侧检查器与 JSON 快照（<code>--scene node-graph-subflow-dark</code>）</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/node-graph-blueprint.png">
        <img src="docs/assets/pillars/node-graph-blueprint.png" alt="FlowCanvas 游戏逻辑蓝图预设" width="100%" />
      </a><br />
      <strong>游戏逻辑蓝图 · 宏分组容器</strong><br />
      <sub>类型化 Exec/数据连线、可折叠 Combat Logic 宏容器、阈值滑块与双向反馈连线（<code>--scene node-graph-blueprint-dark</code>）</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/node-graph-120.png">
        <img src="docs/assets/pillars/node-graph-120.png" alt="FlowCanvas 120+ 大型拓扑虚拟化蓝图" width="100%" />
      </a><br />
      <strong>120+ 拓扑蓝图 · 视口虚拟化</strong><br />
      <sub>124 节点 / 185 连线 / 4 嵌套分组，自动启用视口裁剪（<code>34 / 124</code> 可见），配实时统计芯片与 <code>Ctrl+F</code> 跳转（<code>--scene node-graph-120-dark</code>）</sub>
    </td>
  </tr>
</table>

### Ant Design Charts — GPU 统计图、关系图与离线地图 (24)

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-dashboard.png">
        <img src="docs/assets/pillars/charts-dashboard.png" alt="数据大屏总览" width="100%" />
      </a><br />
      <strong>数据大屏总览 · 旗舰 BI 看板</strong><br />
      <sub>融合 <code>Sparkline</code>、<code>RingProgress</code>、带 <code>ChartSlider</code> 的堆叠折线面积图、外置蜘蛛标签环形图、柱状图与热力图（<code>--scene chart-dashboard-dark</code>）</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-stock.png">
        <img src="docs/assets/pillars/charts-stock.png" alt="金融 K 线图" width="100%" />
      </a><br />
      <strong>Stock / Candlestick 金融 K 线图</strong><br />
      <sub>OHLC 蜡烛图、MA5/MA10 均线开关、底部成交量副图与联动 <code>ChartSlider</code> 区间缩放（<code>--scene chart-stock-dark</code>）</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-relation.png">
        <img src="docs/assets/pillars/charts-relation.png" alt="RelationGraph 组织架构图" width="100%" />
      </a><br />
      <strong>RelationGraph · 组织架构 / 导图 / 流向图</strong><br />
      <sub>三模式关系图谱支持四向 <code>TB/BT/LR/RL</code>、<code>-/+N</code> 折叠计数徽标及统一 <code>graph_chrome</code> SVG 工具栏、搜索定位与实时缩略图（<code>--scene chart-relation-graph-dark</code>）</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-geo-map.png">
        <img src="docs/assets/pillars/charts-geo-map.png" alt="离线世界区域填色分级图" width="100%" />
      </a><br />
      <strong>离线矢量 ChoroplethMap 区域填色图</strong><br />
      <sub>内置 Natural Earth 110m 世界与 Albers 中国 34 省 + 南海诸岛附图，三层缓存绘制、16&times;8 空间索引命中、多投影/分级/配色切换与无重叠标签（<code>--scene chart-geo-map-dark</code>）</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-geo-scatter.png">
        <img src="docs/assets/pillars/charts-geo-scatter.png" alt="GeoScatterMap 全球骨干节点与飞线图" width="100%" />
      </a><br />
      <strong>GeoScatterMap · 全球节点与飞线图</strong><br />
      <sub>复用三层离线底图，绘制贝塞尔航线飞线、等比气泡、无重叠城市标签与可选脉冲环，默认静止 <code>0 FPS</code>（<code>--demo chart-geo-map/chart-geo-scatter-demo</code>）</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-flow-dir.png">
        <img src="docs/assets/pillars/charts-flow-dir.png" alt="FlowDirectionGraph 流向分析图" width="100%" />
      </a><br />
      <strong>FlowDirectionGraph · 多指标卡片与链路高亮</strong><br />
      <sub>内置主数值、同比涨跌徽章与行内进度条，悬停任意节点自动高亮完整上下游链路（<code>--demo chart-relation-graph/chart-flow-dir-demo</code>）</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-treemap.png">
        <img src="docs/assets/pillars/charts-treemap.png" alt="TreemapChart 下钻矩形树图" width="100%" />
      </a><br />
      <strong>TreemapChart · Squarified 下钻矩形树图</strong><br />
      <sub>纯 Rust Squarified 矩形树图布局，支持点击分组逐层下钻与面包屑返回（<code>--demo chart-treemap-sankey/chart-treemap-demo</code>）</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-sankey.png">
        <img src="docs/assets/pillars/charts-sankey.png" alt="SankeyChart 桑基流向图" width="100%" />
      </a><br />
      <strong>SankeyChart · 贝塞尔流向桑基图</strong><br />
      <sub>三次贝塞尔流带，支持 Left/Justify/Right 对齐切换、点击锁定与流入/流出/净额提示（<code>--demo chart-treemap-sankey/chart-sankey-demo</code>）</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-liquid.png">
        <img src="docs/assets/pillars/charts-liquid.png" alt="LiquidChart 水波球" width="100%" />
      </a><br />
      <strong>LiquidChart · WGSL 水波球仪表</strong><br />
      <sub>双正弦波液位球，支持圆形/菱形/圆角矩形容器，默认严格静止 <code>0 FPS</code>（<code>--demo chart-rose-funnel-liquid/chart-liquid-demo</code>）</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-radar.png">
        <img src="docs/assets/pillars/charts-radar.png" alt="RadarChart 多维雷达图" width="100%" />
      </a><br />
      <strong>RadarChart · 多边形 / 圆形雷达图</strong><br />
      <sub>多系列能力雷达图，支持网格形状切换、图例聚焦与顶点悬停提示（<code>--demo chart-radar-scatter-box/chart-radar-demo</code>）</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-violin.png">
        <img src="docs/assets/pillars/charts-violin.png" alt="ViolinChart 小提琴分布图" width="100%" />
      </a><br />
      <strong>ViolinChart · 高斯 KDE 与内嵌箱线</strong><br />
      <sub>Silverman 带宽核密度瓣配内嵌四分位箱线、SLO 参考线、XY 十字准星与图例独显（<code>--demo chart-violin-histogram/chart-violin-demo</code>）</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-histogram.png">
        <img src="docs/assets/pillars/charts-histogram.png" alt="HistogramChart 自动分箱直方图" width="100%" />
      </a><br />
      <strong>HistogramChart · 自动分箱与 KDE 曲线</strong><br />
      <sub>支持 Sturges / Freedman-Diaconis 自动分箱、频数/密度切换、防重叠标签、平滑 KDE 曲线与阈值竖线（<code>--demo chart-violin-histogram/chart-histogram-fd</code>）</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-bidirectional-bar.png">
        <img src="docs/assets/pillars/charts-bidirectional-bar.png" alt="BidirectionalBarChart 对称条形图" width="100%" />
      </a><br />
      <strong>BidirectionalBarChart · 对称条形图</strong><br />
      <sub>共享对称比例尺背靠背条形对比，支持横/纵向切换、图例独显、选中高亮与差值/比值提示（<code>--demo chart-bidirectional-mix/chart-bibar-demo</code>）</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-mix.png">
        <img src="docs/assets/pillars/charts-mix.png" alt="MixChart 多视图组合看板" width="100%" />
      </a><br />
      <strong>MixChart · 多视图组合与 Tiny 五件套</strong><br />
      <sub>联动 <code>LineAreaChart</code>、<code>BarChart</code>、<code>RingProgress</code> 与 <code>TinyProgress</code>，支持多布局切换与单图聚焦（<code>Esc</code> 还原）（<code>--demo chart-bidirectional-mix/chart-mix-demo</code>）</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-gauge.png">
        <img src="docs/assets/pillars/charts-gauge.png" alt="GaugeChart 仪表盘" width="100%" />
      </a><br />
      <strong>GaugeChart · 标准与刻度表模式</strong><br />
      <sub>1:1 真圆 240&deg; 扫描弧，配分段色带、主次刻度、锥形抗锯齿指针、同心枢轴与样式切换（<code>--demo chart-gauge-venn/chart-gauge-demo</code>）</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-venn.png">
        <img src="docs/assets/pillars/charts-venn.png" alt="VennChart 三集合韦恩图" width="100%" />
      </a><br />
      <strong>VennChart · 双/三集合重叠分析</strong><br />
      <sub>按面积比例解析布局，悬停或点击高亮交集透镜并显示 Jaccard 系数与图例过滤（<code>--demo chart-gauge-venn/chart-venn-3-demo</code>）</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-wordcloud.png">
        <img src="docs/assets/pillars/charts-wordcloud.png" alt="WordCloudChart 词云图" width="100%" />
      </a><br />
      <strong>WordCloudChart · 中英混排螺线词云</strong><br />
      <sub>确定性阿基米德螺线与中英文宽度感知 AABB 防碰撞布局，支持 0&deg;/90&deg; 正交排布切换（<code>--demo chart-wordcloud-packing/chart-wordcloud-demo</code>）</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-circle-packing.png">
        <img src="docs/assets/pillars/charts-circle-packing.png" alt="CirclePackingChart 层级圆填充图" width="100%" />
      </a><br />
      <strong>CirclePackingChart · 层级圆堆积下钻</strong><br />
      <sub>纯 Rust 递归前链算法 1:1 真圆渲染，支持点击分组下钻、面包屑与 <code>Esc</code> 返回（<code>--demo chart-wordcloud-packing/chart-circle-packing-demo</code>）</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-sunburst.png">
        <img src="docs/assets/pillars/charts-sunburst.png" alt="SunburstChart 多层旭日图" width="100%" />
      </a><br />
      <strong>SunburstChart · 多层同心旭日图</strong><br />
      <sub>1:1 同心扇环按分支调制明暗，悬停高亮完整祖先-后代路径，支持点击下钻与中心环/面包屑返回（<code>--demo chart-sunburst-chord/chart-sunburst-demo</code>）</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-chord.png">
        <img src="docs/assets/pillars/charts-chord.png" alt="ChordChart 有向和弦图" width="100%" />
      </a><br />
      <strong>ChordChart · 有向流量和弦图</strong><br />
      <sub>目标端微内缩区分流入/流出，支持自环、悬停弱化、点击锁定与流入/流出/净额明细（<code>--demo chart-sunburst-chord/chart-chord-directed-demo</code>）</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-indented-tree.png">
        <img src="docs/assets/pillars/charts-indented-tree.png" alt="IndentedTree 缩进树图" width="100%" />
      </a><br />
      <strong>IndentedTree · LR / RL / H 缩进树</strong><br />
      <sub>支持方向切换、祖先链高亮、全部展开/折叠、<code>+N</code> 计数徽标、搜索定位与实时缩略图（<code>--demo chart-tree-graphs/chart-indented-tree-demo</code>）</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-fishbone.png">
        <img src="docs/assets/pillars/charts-fishbone.png" alt="FishboneGraph 鱼骨因果图" width="100%" />
      </a><br />
      <strong>FishboneGraph · 石川鱼骨因果图</strong><br />
      <sub>悬停或点击叶因/子因精确高亮经父类肋骨直达鱼头主脊的完整因果路径（<code>--demo chart-tree-graphs/chart-fishbone-demo</code>）</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-dendrogram.png">
        <img src="docs/assets/pillars/charts-dendrogram.png" alt="DendrogramGraph 聚类树状图" width="100%" />
      </a><br />
      <strong>DendrogramGraph · 距离刻度尺与辐射环</strong><br />
      <sub>终端叶节点严格对齐，水平/垂直模式附距离刻度尺，辐射模式绘制 1:1 同心真圆环与双链高亮（<code>--demo chart-tree-graphs/chart-dendrogram-demo</code>）</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-network-graph.png">
        <img src="docs/assets/pillars/charts-network-graph.png" alt="NetworkGraph 关系网络图" width="100%" />
      </a><br />
      <strong>NetworkGraph · 力导向与 Tarjan 桥边</strong><br />
      <sub>支持力导向/环形/径向布局、拖拽节点（<code>Esc</code> 回滚）、1-hop/2-hop 邻域高亮、平行曲边与虚线桥边标识（<code>--demo chart-network-graph/chart-network-demo</code>）</sub>
    </td>
  </tr>
</table>

### 开发者工作台 — 5 区原生 IDE (6)

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/devtools-workbench.png">
        <img src="docs/assets/pillars/devtools-workbench.png" alt="5 区原生 IDE 开发者工作台" width="100%" />
      </a><br />
      <strong>Dev Workbench · 5 区 <code>SplitWorkspace</code> IDE</strong><br />
      <sub>Activity Bar、矢量图标 <code>FileTree</code>、多标签 Breadcrumb <code>DiffViewer</code>、ANSI <code>TerminalPanel</code>、十万行 <code>LogViewer</code> 与 Status Bar（<code>--scene dev-workbench-dark</code>）</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/devtools-diff-viewer.png">
        <img src="docs/assets/pillars/devtools-diff-viewer.png" alt="Split DiffViewer 代码差异对比" width="100%" />
      </a><br />
      <strong>DiffViewer · 语法着色与 Hunk 暂存</strong><br />
      <sub>并排/统一代码差异对比：语法高亮、斜线填充空行、行内字符差异高亮与 Stage/Revert 操作（<code>--scene dev-diff-viewer-dark</code>）</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/devtools-kanban.png">
        <img src="docs/assets/pillars/devtools-kanban.png" alt="KanbanBoard 任务看板与详情抽屉" width="100%" />
      </a><br />
      <strong>KanbanBoard · 跨列拖拽与详情抽屉</strong><br />
      <sub>指针跨列拖拽放置、WIP 上限告警、顶部筛选条、列折叠与右侧卡片编辑抽屉（<code>--scene dev-kanban-drawer-dark</code>）</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/devtools-log-viewer.png">
        <img src="docs/assets/pillars/devtools-log-viewer.png" alt="LogViewer 十万行虚拟日志" width="100%" />
      </a><br />
      <strong>LogViewer · 十万行虚拟日志流</strong><br />
      <sub><code>O(可见行)</code> 100k 虚拟滚动（22 DOM 行）、1-byte/行级别索引胶囊、正则/大小写搜索与 JSON 详情抽屉（<code>--scene dev-log-viewer-dark</code>）</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/devtools-json-tree.png">
        <img src="docs/assets/pillars/devtools-json-tree.png" alt="JsonTree 对象树检查器" width="100%" />
      </a><br />
      <strong>JsonTree · 内联编辑与 Raw 切换</strong><br />
      <sub>垂直缩进参考线、<code>D1</code>/<code>D2</code>/<code>D3</code>/全部 深度预设、搜索高亮、原语内联编辑及 Tree &harr; Raw JSON 切换（<code>--scene dev-json-tree-dark</code>）</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/devtools-kv-editor.png">
        <img src="docs/assets/pillars/devtools-kv-editor.png" alt="KeyValueEditor 环境变量编辑器" width="100%" />
      </a><br />
      <strong>KeyValueEditor · Table &harr; Bulk <code>.env</code></strong><br />
      <sub>重复键告警、密钥掩码开关、行上下排序、预设（Rust/LLM/SCADA）及 <code>.env</code>/JSON/cURL 导出预览（<code>--scene dev-kv-editor-dark</code>）</sub>
    </td>
  </tr>
</table>

### 工控与 SCADA — 连续物理行程开关与遥测面板 (6)

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/industrial-scada.png">
        <img src="docs/assets/pillars/industrial-scada.png" alt="SCADA 综合监控面板" width="100%" />
      </a><br />
      <strong>SCADA Dashboard · 综合监控控制台</strong><br />
      <sub>集成 <code>AlarmBanner</code>、<code>SevenSegment</code> 数码管、<code>RealtimeTrend</code>、ISA-101 <code>PIDFaceplate</code>、P&amp;ID 工艺图元、<code>TankGauge</code> 与 4× RGSS 表盘（<code>--scene ind-scada-dashboard-dark</code>）</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/industrial-switches.png">
        <img src="docs/assets/pillars/industrial-switches.png" alt="机械开关与物理行程" width="100%" />
      </a><br />
      <strong>机械开关与连续物理行程</strong><br />
      <sub>防护盖联锁 <code>SafetySwitch</code>（&ge;65% 锁定）、旋转复位 <code>EStopButton</code>（&ge;55&deg;）、<code>CircuitBreaker</code>、<code>ToggleSwitch</code>、<code>LinearFader</code> 与 <code>KeySwitch</code>（<code>--scene ind-mechanical-switches-dark</code>）</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/industrial-pid-faceplate.png">
        <img src="docs/assets/pillars/industrial-pid-faceplate.png" alt="ISA-101 PIDFaceplate 控制回路面板" width="100%" />
      </a><br />
      <strong>PIDFaceplate · ISA-101 控制回路</strong><br />
      <sub>PV/SP/MV 柱状显示、自动/手动/串级模式切换、Kp/Ki/Kd 整定与可选步进仿真（暂停 <code>0 FPS</code>）（<code>--demo ind-pid-mimics/ind-pid-faceplate-demo</code>）</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/industrial-compass-adi.png">
        <img src="docs/assets/pillars/industrial-compass-adi.png" alt="CompassHeading 与 AttitudeIndicator" width="100%" />
      </a><br />
      <strong>CompassHeading &amp; AttitudeIndicator</strong><br />
      <sub>360&deg; 可拖目标游标磁罗盘航向仪与裁剪俯仰/横滚人工地平仪 ADI（<code>--demo ind-compass-power/ind-compass-adi-demo</code>）</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/industrial-sync-multimeter.png">
        <img src="docs/assets/pillars/industrial-sync-multimeter.png" alt="Synchroscope 与 AnalogMultimeter" width="100%" />
      </a><br />
      <strong>Synchroscope &amp; AnalogMultimeter</strong><br />
      <sub>发电机并网同步指示表（慢 &larr; 12 点 &rarr; 快）与带防视差镜像刻度及量程旋钮的指针万用表（<code>--demo ind-compass-power/ind-sync-multimeter-demo</code>）</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/industrial-bit-register.png">
        <img src="docs/assets/pillars/industrial-bit-register.png" alt="PLC BitRegister 寄存器矩阵" width="100%" />
      </a><br />
      <strong>BitRegister · 8 / 16 / 32 位 PLC IO</strong><br />
      <sub>只读 DI 与可点击翻转 DO 线圈矩阵，实时同步 HEX / DEC / BIN 读数（<code>--demo ind-safety-io/ind-reg-demo</code>）</sub>
    </td>
  </tr>
</table>

### Signal 与 GPU DSP 分析套件 (8)

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/signal-dsp-lab.png">
        <img src="docs/assets/pillars/signal-dsp-lab.png" alt="Signal & DSP Lab 综合实验室" width="100%" />
      </a><br />
      <strong>Signal &amp; DSP Lab · 四合一综合实验室</strong><br />
      <sub>一站式联动 <code>Oscilloscope</code>、Radix-2 FFT <code>SpectrumAnalyzer</code>、5 套科学配色 STFT <code>Spectrogram</code> 与 <code>LogicAnalyzer</code>，默认 0-FPS 待机（<code>--demo signal-dsp-lab/dsp-lab-flagship</code>）</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/signal-logic-analyzer.png">
        <img src="docs/assets/pillars/signal-logic-analyzer.png" alt="LogicAnalyzer 协议解码" width="100%" />
      </a><br />
      <strong>LogicAnalyzer · 多协议气泡解码</strong><br />
      <sub>8/16 通道数字波形配纯 Rust <code>SPI</code>/<code>I2C</code>/<code>UART</code> 解码气泡、并行 <code>BUS Hex</code> 轨道与边沿吸附游标 T1/T2（<code>--demo signal-logic-analyzer/la-protocol-decoder</code>）</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/signal-oscilloscope.png">
        <img src="docs/assets/pillars/signal-oscilloscope.png" alt="Oscilloscope 多通道示波器" width="100%" />
      </a><br />
      <strong>Oscilloscope · 数学通道、触发与自动测量</strong><br />
      <sub>双通道波形配 <code>CH1+CH2</code> 运算曲线、C1/C2 斜率游标、边沿触发手柄及 Vpp/Vrms/Freq/Duty 测量栏（<code>--demo signal-oscilloscope/osc-dual-channel</code>）</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/signal-spectrum-fft.png">
        <img src="docs/assets/pillars/signal-spectrum-fft.png" alt="SpectrumAnalyzer Radix-2 FFT 频谱仪" width="100%" />
      </a><br />
      <strong>SpectrumAnalyzer · Radix-2 FFT 频谱仪</strong><br />
      <sub>纯 Rust 256..2048 点 FFT、5 种窗函数、dBFS/Log10、峰值保持、H1..H5 谐波及 THD/SNR/RBW 遥测（<code>--demo signal-spectrum-fft/fft-analyzer-main</code>）</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/signal-spectrogram.png">
        <img src="docs/assets/pillars/signal-spectrogram.png" alt="Spectrogram 时频瀑布图" width="100%" />
      </a><br />
      <strong>Spectrogram · 2D STFT 时频瀑布图</strong><br />
      <sub>基于 GPU <code>Pixels</code> 的时频热力图，内置 Viridis/Magma/Inferno/Plasma/Turbo 五套配色与 dB 色标（<code>--demo signal-spectrogram/sg-main-demo</code>）</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/signal-audio-waveform.png">
        <img src="docs/assets/pillars/signal-audio-waveform.png" alt="AudioWaveform 立体声音频波形编辑器" width="100%" />
      </a><br />
      <strong>AudioWaveform · 百万采样立体声编辑</strong><br />
      <sub>Peak+RMS 立体声包络、可拖 Loop <code>[A, B]</code> 把手、命名 Cue 标记、全局缩略导航条与右侧 dB 标尺（<code>--demo signal-audio-waveform/daw-audio-editor</code>）</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/signal-bode-plot.png">
        <img src="docs/assets/pillars/signal-bode-plot.png" alt="BodePlot 伯德图" width="100%" />
      </a><br />
      <strong>BodePlot · 上下联动幅频与相频</strong><br />
      <sub>Log10 频率响应自动解算穿越频率与 GM/PM 稳定裕度徽章（<code>--demo signal-bode-rf/bode-gm-pm-demo</code>）</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/signal-rf-eye-constellation.png">
        <img src="docs/assets/pillars/signal-rf-eye-constellation.png" alt="EyeDiagram 眼图与 ConstellationPlot 星座图" width="100%" />
      </a><br />
      <strong>EyeDiagram &amp; ConstellationPlot</strong><br />
      <sub>2-UI 高速 SerDes 眼图（眼高/眼宽/抖动/模板）与 QPSK/16-QAM/64-QAM 星座图（EVM/SNR）（<code>--demo signal-bode-rf/rf-eye-constellation-demo</code>）</sub>
    </td>
  </tr>
</table>

### AI 与对话工作台 (4)

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/ai-workbench.png">
        <img src="docs/assets/pillars/ai-workbench.png" alt="AI 对话工作台" width="100%" />
      </a><br />
      <strong>AI Workbench · 综合智能助手</strong><br />
      <sub>串接 <code>SideNav</code>、<code>SearchBar</code>、<code>ModelBadge</code>、<code>TokenTag</code>、<code>ThoughtChain</code>、<code>CodeBlock</code>、内嵌 <code>Mermaid</code>、<code>ChatComposer</code> 与 <code>DraggablePanel</code>（<code>--scene ai-workbench-dark</code>）</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/ai-chat.png">
        <img src="docs/assets/pillars/ai-chat.png" alt="ChatBubble 与 ChatList" width="100%" />
      </a><br />
      <strong>ChatBubble &amp; ChatList 对话流</strong><br />
      <sub>支持气泡/通栏多角色布局、附件标签、内置厂商徽标、语法高亮 <code>CodeBlock</code> 与内嵌图表（<code>--scene ai-chat</code>）</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/ai-thought-chain.png">
        <img src="docs/assets/pillars/ai-thought-chain.png" alt="ThoughtChain 思维链与思考面板" width="100%" />
      </a><br />
      <strong>ThoughtChain &amp; ThinkingPanel</strong><br />
      <sub>可折叠推理时间线，支持 Pending/Running/Success/Error 状态、等宽耗时、可展开 I/O 框与完成后 <code>0 FPS</code> 待机（<code>--demo ai-thought-chain/ai-thought-demo</code>）</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/ai-welcome.png">
        <img src="docs/assets/pillars/ai-welcome.png" alt="WelcomeBanner 与 PromptSuggestions" width="100%" />
      </a><br />
      <strong>WelcomeBanner &amp; PromptSuggestions</strong><br />
      <sub>对话空状态欢迎横幅、快捷操作按钮、响应式推荐引导卡片与可点击追问 Chip（<code>--demo ai-welcome/ai-welcome-demo</code>）</sub>
    </td>
  </tr>
</table>

---

## 🧩 71 个组件全览快照

全量覆盖 Ant Design v6 全部 **7** 大分类、**71** 个组件（点击下方分类可快速跳转，点击任意卡片图片可查看大图）：

| 分类 | 数量 | 包含组件 |
| --- | :---: | --- |
| [**通用 General**](#通用-general-4) | 4 | `Button`, `FloatButton`, `Icon`, `Typography` |
| [**布局 Layout**](#布局-layout-7) | 7 | `Divider`, `Flex`, `Grid`, `Layout`, `Masonry`, `Space`, `Splitter` |
| [**导航 Navigation**](#导航-navigation-7) | 7 | `Anchor`, `Breadcrumb`, `Dropdown`, `Menu`, `Pagination`, `Steps`, `Tabs` |
| [**数据录入 Data Entry**](#数据录入-data-entry-18) | 18 | `AutoComplete`, `Cascader`, `Checkbox`, `ColorPicker`, `DatePicker`, `Form`, `Input`, `InputNumber`, `Mentions`, `Radio`, `Rate`, `Select`, `Slider`, `Switch`, `TimePicker`, `Transfer`, `TreeSelect`, `Upload` |
| [**数据展示 Data Display**](#数据展示-data-display-20) | 20 | `Avatar`, `Badge`, `Calendar`, `Card`, `Carousel`, `Collapse`, `Descriptions`, `Empty`, `Image`, `Listy`, `Popover`, `QRCode`, `Segmented`, `Statistic`, `Table`, `Tag`, `Timeline`, `Tooltip`, `Tour`, `Tree` |
| [**反馈 Feedback**](#反馈-feedback-11) | 11 | `Alert`, `Drawer`, `Message`, `Modal`, `Notification`, `Popconfirm`, `Progress`, `Result`, `Skeleton`, `Spin`, `Watermark` |
| [**其他 Other**](#其他-other-4) | 4 | `Affix`, `App`, `BorderBeam`, `ConfigProvider` |
| [**桌面原生 Desktop Native**](#-桌面原生组件套件-16) *(Tier-2)* | 16 | `TitleBar` / `WindowFrame`, `ContextMenu`, `CommandPalette` / `Shortcuts`, `FilePicker` / `DropZone`, `VirtualDataGrid`, `SplitWorkspace` / `DockPanel`, `FloatingBlock`, `ConfettiCannon`, `PropertyGrid`, `CompareSlider` / `PreviewSlider`, `TimeBar`, `Magnifier` / `ScreenshotOverlay`, `Ribbon`, `Mermaid`, `Markdown`, `BlocklyWorkspace` |

<details>
<summary><strong>点击展开全部 71 个 Ant Design v6 标准组件 DX12 实机快照（通用 · 布局 · 导航 · 数据录入 · 数据展示 · 反馈 · 其他）</strong></summary>

### 通用 General (4)

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/button.png">
        <img src="docs/assets/components/button.png" alt="Button 按钮" width="100%" />
      </a><br />
      <strong>Button 按钮</strong> · <code>ButtonGroup</code><br />
      <sub>按钮用于开始一个即时操作。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/float-button.png">
        <img src="docs/assets/components/float-button.png" alt="FloatButton 悬浮按钮" width="100%" />
      </a><br />
      <strong>FloatButton 悬浮按钮</strong> · <code>FloatButtonGroup</code><br />
      <sub>悬浮于页面右下角的全局快捷操作按钮。</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/icon.png">
        <img src="docs/assets/components/icon.png" alt="Icon 图标" width="100%" />
      </a><br />
      <strong>Icon 图标</strong> · <code>AntIcon</code><br />
      <sub>语义化的矢量图形，零系统字体依赖由 GPU 直接光栅化。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/typography.png">
        <img src="docs/assets/components/typography.png" alt="Typography 排版" width="100%" />
      </a><br />
      <strong>Typography 排版</strong> · <code>Title · Text · Paragraph · Link</code><br />
      <sub>文本的基本格式，包含标题、正文、段落、代码标记与可复制文本。</sub>
    </td>
  </tr>
</table>

### 布局 Layout (7)

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/divider.png">
        <img src="docs/assets/components/divider.png" alt="Divider 分割线" width="100%" />
      </a><br />
      <strong>Divider 分割线</strong><br />
      <sub>区隔内容的分割线。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/flex.png">
        <img src="docs/assets/components/flex.png" alt="Flex 弹性布局" width="100%" />
      </a><br />
      <strong>Flex 弹性布局</strong><br />
      <sub>用于对齐与分布子元素的弹性盒布局容器。</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/grid.png">
        <img src="docs/assets/components/grid.png" alt="Grid 栅格" width="100%" />
      </a><br />
      <strong>Grid 栅格</strong> · <code>Row · Col</code><br />
      <sub>24 栅格系统（Row / Col）。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/layout.png">
        <img src="docs/assets/components/layout.png" alt="Layout 布局" width="100%" />
      </a><br />
      <strong>Layout 布局</strong> · <code>Header · Sider · Content · Footer</code><br />
      <sub>协助进行页面级整体布局（Header / Sider / Content / Footer）。</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/masonry.png">
        <img src="docs/assets/components/masonry.png" alt="Masonry 瀑布流" width="100%" />
      </a><br />
      <strong>Masonry 瀑布流</strong><br />
      <sub>用于展示高度不均的多列卡片瀑布流布局。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/space.png">
        <img src="docs/assets/components/space.png" alt="Space 间距" width="100%" />
      </a><br />
      <strong>Space 间距</strong> · <code>SpaceCompact</code><br />
      <sub>设置组件之间的间距，支持 Space.Compact 紧凑组合模式。</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/splitter.png">
        <img src="docs/assets/components/splitter.png" alt="Splitter 分隔面板" width="100%" />
      </a><br />
      <strong>Splitter 分隔面板</strong><br />
      <sub>自由切分并拖拽调整尺寸的工作区面板。</sub>
    </td>
    <td width="50%"></td>
  </tr>
</table>

### 导航 Navigation (7)

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/anchor.png">
        <img src="docs/assets/components/anchor.png" alt="Anchor 锚点" width="100%" />
      </a><br />
      <strong>Anchor 锚点</strong><br />
      <sub>用于跳转到页面指定位置的目录导航。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/breadcrumb.png">
        <img src="docs/assets/components/breadcrumb.png" alt="Breadcrumb 面包屑" width="100%" />
      </a><br />
      <strong>Breadcrumb 面包屑</strong><br />
      <sub>显示当前页面在系统层级结构中的位置，并能向上返回。</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/dropdown.png">
        <img src="docs/assets/components/dropdown.png" alt="Dropdown 下拉菜单" width="100%" />
      </a><br />
      <strong>Dropdown 下拉菜单</strong> · <code>DropdownButton</code><br />
      <sub>向下弹出的命令菜单列表，包含 DropdownButton 分体按钮。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/menu.png">
        <img src="docs/assets/components/menu.png" alt="Menu 导航菜单" width="100%" />
      </a><br />
      <strong>Menu 导航菜单</strong><br />
      <sub>为页面和功能提供导航的菜单列表。</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/pagination.png">
        <img src="docs/assets/components/pagination.png" alt="Pagination 分页" width="100%" />
      </a><br />
      <strong>Pagination 分页</strong><br />
      <sub>采用分页的形式分隔长列表，每次只加载一个页面。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/steps.png">
        <img src="docs/assets/components/steps.png" alt="Steps 步骤条" width="100%" />
      </a><br />
      <strong>Steps 步骤条</strong><br />
      <sub>引导用户按照流程完成任务的导航条。</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/tabs.png">
        <img src="docs/assets/components/tabs.png" alt="Tabs 标签页" width="100%" />
      </a><br />
      <strong>Tabs 标签页</strong><br />
      <sub>选项卡切换组件。</sub>
    </td>
    <td width="50%"></td>
  </tr>
</table>

### 数据录入 Data Entry (18)

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/auto-complete.png">
        <img src="docs/assets/components/auto-complete.png" alt="AutoComplete 自动完成" width="100%" />
      </a><br />
      <strong>AutoComplete 自动完成</strong><br />
      <sub>输入框自动完成功能。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/cascader.png">
        <img src="docs/assets/components/cascader.png" alt="Cascader 级联选择" width="100%" />
      </a><br />
      <strong>Cascader 级联选择</strong><br />
      <sub>级联选择框，逐级钻取树形分类集合。</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/checkbox.png">
        <img src="docs/assets/components/checkbox.png" alt="Checkbox 多选框" width="100%" />
      </a><br />
      <strong>Checkbox 多选框</strong> · <code>CheckboxGroup</code><br />
      <sub>收集用户的多项选择，支持半选（indeterminate）与 CheckboxGroup。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/color-picker.png">
        <img src="docs/assets/components/color-picker.png" alt="ColorPicker 颜色选择器" width="100%" />
      </a><br />
      <strong>ColorPicker 颜色选择器</strong><br />
      <sub>用于选择和预览品牌与主题颜色的控件。</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/date-picker.png">
        <img src="docs/assets/components/date-picker.png" alt="DatePicker 日期选择框" width="100%" />
      </a><br />
      <strong>DatePicker 日期选择框</strong> · <code>RangePicker</code><br />
      <sub>输入或选择日期/日期范围（DatePicker &amp; RangePicker）的控件。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/form.png">
        <img src="docs/assets/components/form.png" alt="Form 表单" width="100%" />
      </a><br />
      <strong>Form 表单</strong> · <code>FormItem</code><br />
      <sub>高性能表单控件，自带布局切换、必填星号与无障碍实时校验提示。</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/input.png">
        <img src="docs/assets/components/input.png" alt="Input 输入框" width="100%" />
      </a><br />
      <strong>Input 输入框</strong> · <code>SearchInput · PasswordInput · TextArea · OtpInput</code><br />
      <sub>通过鼠标或键盘输入内容，是最基础的表单域包装（含 Search / Password / TextArea / OTP）。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/input-number.png">
        <img src="docs/assets/components/input-number.png" alt="InputNumber 数字输入框" width="100%" />
      </a><br />
      <strong>InputNumber 数字输入框</strong><br />
      <sub>通过鼠标步进按钮或键盘直接输入标准数值。</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/mentions.png">
        <img src="docs/assets/components/mentions.png" alt="Mentions 提及" width="100%" />
      </a><br />
      <strong>Mentions 提及</strong><br />
      <sub>用于在输入中提及某人或某事（@ 触发候选浮层）。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/radio.png">
        <img src="docs/assets/components/radio.png" alt="Radio 单选框" width="100%" />
      </a><br />
      <strong>Radio 单选框</strong> · <code>RadioGroup · RadioButton</code><br />
      <sub>用于在多个备选项中选中单个状态（含 Radio.Button 按钮式单选组合）。</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/rate.png">
        <img src="docs/assets/components/rate.png" alt="Rate 评分" width="100%" />
      </a><br />
      <strong>Rate 评分</strong><br />
      <sub>评分组件，支持整星与半星（allow_half）精确点击评分。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/select.png">
        <img src="docs/assets/components/select.png" alt="Select 选择器" width="100%" />
      </a><br />
      <strong>Select 选择器</strong><br />
      <sub>下拉选择器，支持单选、多选标签（Multiple）、搜索过滤与一键清除。</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/slider.png">
        <img src="docs/assets/components/slider.png" alt="Slider 滑动输入条" width="100%" />
      </a><br />
      <strong>Slider 滑动输入条</strong><br />
      <sub>滑动型输入器，展示当前值和可选范围。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/switch.png">
        <img src="docs/assets/components/switch.png" alt="Switch 开关" width="100%" />
      </a><br />
      <strong>Switch 开关</strong><br />
      <sub>使用开关切换两种状态。</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/time-picker.png">
        <img src="docs/assets/components/time-picker.png" alt="TimePicker 时间选择框" width="100%" />
      </a><br />
      <strong>TimePicker 时间选择框</strong><br />
      <sub>当用户需要输入一个时间（时 / 分 / 秒）时点击弹出三列选择面板。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/transfer.png">
        <img src="docs/assets/components/transfer.png" alt="Transfer 穿梭框" width="100%" />
      </a><br />
      <strong>Transfer 穿梭框</strong><br />
      <sub>双栏穿梭选择框。</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/tree-select.png">
        <img src="docs/assets/components/tree-select.png" alt="TreeSelect 树选择" width="100%" />
      </a><br />
      <strong>TreeSelect 树选择</strong><br />
      <sub>树型下拉选择控件。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/upload.png">
        <img src="docs/assets/components/upload.png" alt="Upload 上传" width="100%" />
      </a><br />
      <strong>Upload 上传</strong><br />
      <sub>文件选择上传和拖拽上传（Dragger）控件。</sub>
    </td>
  </tr>
</table>

### 数据展示 Data Display (20)

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/avatar.png">
        <img src="docs/assets/components/avatar.png" alt="Avatar 头像" width="100%" />
      </a><br />
      <strong>Avatar 头像</strong> · <code>AvatarGroup</code><br />
      <sub>用来代表用户或事物，支持字符、图标及 AvatarGroup 叠放组合。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/badge.png">
        <img src="docs/assets/components/badge.png" alt="Badge 徽标数" width="100%" />
      </a><br />
      <strong>Badge 徽标数</strong> · <code>BadgeRibbon</code><br />
      <sub>图标右上角的圆形徽标数字、状态点或卡片缎带（Badge.Ribbon）。</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/calendar.png">
        <img src="docs/assets/components/calendar.png" alt="Calendar 日历" width="100%" />
      </a><br />
      <strong>Calendar 日历</strong><br />
      <sub>按照日历形式展示数据的容器。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/card.png">
        <img src="docs/assets/components/card.png" alt="Card 卡片" width="100%" />
      </a><br />
      <strong>Card 卡片</strong> · <code>CardMeta</code><br />
      <sub>通用卡片容器，支持标题栏、操作区、骨架加载与 CardMeta。</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/carousel.png">
        <img src="docs/assets/components/carousel.png" alt="Carousel 走马灯" width="100%" />
      </a><br />
      <strong>Carousel 走马灯</strong><br />
      <sub>旋转木马，一组轮播的区域。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/collapse.png">
        <img src="docs/assets/components/collapse.png" alt="Collapse 折叠面板" width="100%" />
      </a><br />
      <strong>Collapse 折叠面板</strong><br />
      <sub>可以折叠/展开的内容区域。</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/descriptions.png">
        <img src="docs/assets/components/descriptions.png" alt="Descriptions 描述列表" width="100%" />
      </a><br />
      <strong>Descriptions 描述列表</strong><br />
      <sub>成组展示多个只读字段。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/empty.png">
        <img src="docs/assets/components/empty.png" alt="Empty 空状态" width="100%" />
      </a><br />
      <strong>Empty 空状态</strong><br />
      <sub>空状态时的展示占位图。</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/image.png">
        <img src="docs/assets/components/image.png" alt="Image 图片" width="100%" />
      </a><br />
      <strong>Image 图片</strong> · <code>AntImage</code><br />
      <sub>可预览与缩放的图片展示组件（AntImage）。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/listy.png">
        <img src="docs/assets/components/listy.png" alt="Listy 虚拟列表" width="100%" />
      </a><br />
      <strong>Listy 虚拟列表</strong> · <code>v6.6.0</code><br />
      <sub>高性能列表，支持非虚拟/虚拟滚动、分组吸顶、横向滚动、拖拽排序与命令式 <code>scrollTo</code>。</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/popover.png">
        <img src="docs/assets/components/popover.png" alt="Popover 气泡卡片" width="100%" />
      </a><br />
      <strong>Popover 气泡卡片</strong><br />
      <sub>点击或触发元素，弹出气泡式的卡片浮层。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/qrcode.png">
        <img src="docs/assets/components/qrcode.png" alt="QRCode 二维码" width="100%" />
      </a><br />
      <strong>QRCode 二维码</strong> · <code>QrCode</code><br />
      <sub>纯 Rust ISO/IEC 18004 编码并由矢量画布渲染的二维码组件。</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/segmented.png">
        <img src="docs/assets/components/segmented.png" alt="Segmented 分段控制器" width="100%" />
      </a><br />
      <strong>Segmented 分段控制器</strong><br />
      <sub>分段控制器，用于展示多个选项并允许用户选择其中单个选项。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/statistic.png">
        <img src="docs/assets/components/statistic.png" alt="Statistic 统计数值" width="100%" />
      </a><br />
      <strong>Statistic 统计数值</strong> · <code>Countdown</code><br />
      <sub>展示统计数值与倒计时（Countdown）。</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/table.png">
        <img src="docs/assets/components/table.png" alt="Table 表格" width="100%" />
      </a><br />
      <strong>Table 表格</strong><br />
      <sub>展示行列数据，支持列排序、全选/单选复选框、自定义单元格渲染与分页。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/tag.png">
        <img src="docs/assets/components/tag.png" alt="Tag 标签" width="100%" />
      </a><br />
      <strong>Tag 标签</strong> · <code>CheckableTag</code><br />
      <sub>进行标记和分类的小标签（含 13 种预设色彩、状态标签与 CheckableTag）。</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/timeline.png">
        <img src="docs/assets/components/timeline.png" alt="Timeline 时间轴" width="100%" />
      </a><br />
      <strong>Timeline 时间轴</strong><br />
      <sub>垂直展示的时间流信息。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/tooltip.png">
        <img src="docs/assets/components/tooltip.png" alt="Tooltip 文字提示" width="100%" />
      </a><br />
      <strong>Tooltip 文字提示</strong><br />
      <sub>简单的文字提示气泡框。</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/tour.png">
        <img src="docs/assets/components/tour.png" alt="Tour 漫游式引导" width="100%" />
      </a><br />
      <strong>Tour 漫游式引导</strong><br />
      <sub>用于分步引导用户了解产品功能的气泡组件。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/tree.png">
        <img src="docs/assets/components/tree.png" alt="Tree 树形控件" width="100%" />
      </a><br />
      <strong>Tree 树形控件</strong><br />
      <sub>多层次的结构列表，支持展开/收起与父子三态级联勾选。</sub>
    </td>
  </tr>
</table>

### 反馈 Feedback (11)

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/alert.png">
        <img src="docs/assets/components/alert.png" alt="Alert 警告提示" width="100%" />
      </a><br />
      <strong>Alert 警告提示</strong><br />
      <sub>警告提示，展现需要关注的信息。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/drawer.png">
        <img src="docs/assets/components/drawer.png" alt="Drawer 抽屉" width="100%" />
      </a><br />
      <strong>Drawer 抽屉</strong><br />
      <sub>屏幕边缘滑出的浮层面板。</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/message.png">
        <img src="docs/assets/components/message.png" alt="Message 全局提示" width="100%" />
      </a><br />
      <strong>Message 全局提示</strong> · <code>MessageState</code><br />
      <sub>全局展示操作反馈信息（顶部居中轻量气泡）。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/modal.png">
        <img src="docs/assets/components/modal.png" alt="Modal 对话框" width="100%" />
      </a><br />
      <strong>Modal 对话框</strong><br />
      <sub>模态对话框，挂载于 OverlayLayer::modals 并支持焦点陷阱与焦点归还。</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/notification.png">
        <img src="docs/assets/components/notification.png" alt="Notification 通知提醒框" width="100%" />
      </a><br />
      <strong>Notification 通知提醒框</strong> · <code>NotificationState</code><br />
      <sub>全局通知提醒，支持桌面 OS 级置顶浮窗、指定 Canvas 容器裁剪与独立 Window 路由（Fatal / Ask / 时间戳 / 栈序）。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/popconfirm.png">
        <img src="docs/assets/components/popconfirm.png" alt="Popconfirm 气泡确认框" width="100%" />
      </a><br />
      <strong>Popconfirm 气泡确认框</strong><br />
      <sub>点击元素，弹出气泡式的确认框。</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/progress.png">
        <img src="docs/assets/components/progress.png" alt="Progress 进度条" width="100%" />
      </a><br />
      <strong>Progress 进度条</strong><br />
      <sub>展示操作的当前进度（Line / Circle / Dashboard / Steps）。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/result.png">
        <img src="docs/assets/components/result.png" alt="Result 结果" width="100%" />
      </a><br />
      <strong>Result 结果</strong> · <code>ResultView</code><br />
      <sub>用于反馈一系列操作任务的处理结果（Success / Info / Warning / Error / 403 / 404 / 500）。</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/skeleton.png">
        <img src="docs/assets/components/skeleton.png" alt="Skeleton 骨架屏" width="100%" />
      </a><br />
      <strong>Skeleton 骨架屏</strong><br />
      <sub>在需要等待加载内容的位置提供一个占位图形组合。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/spin.png">
        <img src="docs/assets/components/spin.png" alt="Spin 加载中" width="100%" />
      </a><br />
      <strong>Spin 加载中</strong><br />
      <sub>用于页面和区块的加载中状态（经典四瓣圆点指示器）。</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/watermark.png">
        <img src="docs/assets/components/watermark.png" alt="Watermark 水印" width="100%" />
      </a><br />
      <strong>Watermark 水印</strong><br />
      <sub>给页面的某个区域加上平铺防截屏水印。</sub>
    </td>
    <td width="50%"></td>
  </tr>
</table>

### 其他 Other (4)

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/affix.png">
        <img src="docs/assets/components/affix.png" alt="Affix 固钉" width="100%" />
      </a><br />
      <strong>Affix 固钉</strong><br />
      <sub>将页面元素钉在可视范围。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/app.png">
        <img src="docs/assets/components/app.png" alt="App 包裹组件" width="100%" />
      </a><br />
      <strong>App 包裹组件</strong> · <code>AntApp · OverlayLayer · AppFeedback</code><br />
      <sub>提供应用级根表面背景色与四层 OverlayLayer 浮层合成容器（AntApp + AppFeedback）。</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/border-beam.png">
        <img src="docs/assets/components/border-beam.png" alt="BorderBeam 边框流光" width="100%" />
      </a><br />
      <strong>BorderBeam 边框流光</strong> · <code>v6.4.0</code><br />
      <sub>为容器边框提供持续流动的装饰性高亮效果，支持悬停显示（闲置 0 FPS）、渐变色、尺寸、线宽与不规则圆角。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/config-provider.png">
        <img src="docs/assets/components/config-provider.png" alt="ConfigProvider 全局化配置" width="100%" />
      </a><br />
      <strong>ConfigProvider 全局化配置</strong><br />
      <sub>为组件提供统一的全局化设计与三层 Design Token 派生配置。</sub>
    </td>
  </tr>
</table>

</details>

---

## 💻 桌面原生组件套件 (16)

位于 [`crates/antd-desktop`](crates/antd-desktop/src/lib.rs) 的 Tier-2 原生桌面生产力、富文本、图表与 GPU 特效套件（独立于 `antd-widgets`，在 `tools/parity/mapping.toml` 中按 `[tier2-desktop.*]` 管理）：

| 套件 | 模块 | 预览场景 | 核心能力 |
| --- | --- | --- | --- |
| **TitleBar & WindowFrame** 桌面标题栏与窗体 | `window_chrome` | `desktop-window-chrome` | 无边框标题栏、独立拖拽空白区、Windows/macOS 窗口按钮样式、失焦弱化与 `DesktopHost` 动作 |
| **ContextMenu** 指针上下文菜单 | `context_menu` | `desktop-context-menu` | 指针锚定右键菜单、标准编辑项、复选/单选分组、多级子菜单与视口边界翻转 |
| **CommandPalette & Shortcuts** 命令面板与快捷键 | `command_palette`, `shortcuts` | `desktop-command-palette` | 全局 `Mod+K` 面板、子序列模糊匹配、LRU 最近使用与作用域 `ShortcutRegistry` 冲突检测 |
| **FilePicker & DropZone** 文件挑选与拖拽区 | `file_picker` | `desktop-file-picker` | 纯 Rust `DesktopHost` 文件/目录拾取、`PathInput` 路径规范化与强类型 `FileDropZone` 校验 |
| **VirtualDataGrid** 十万行虚拟数据网格 | `data_grid` | `desktop-data-grid` | O(视口) 十万行级网格：固定列、行分组/透视、公式、撤销重做、迷你图/图表、查找、分页与 CSV/XLSX/PDF/TSV 导出 |
| **SplitWorkspace & DockPanel** 分栏与停靠工作区 | `dock` | `desktop-dock-workspace` | 嵌套分栏与页签停靠面板、拖拽页签重排、零漂移分割拖拽、最大化/还原与 JSON 快照 |
| **FloatingBlock** 悬浮反馈块 | `floating_block` | `desktop-floating-block` | 指针原点漂浮反馈块、`FloatingBlockArea` / `FloatingBlockExt`、斜向偏移与 `PowerInOut` 缓动 |
| **ConfettiCannon** 礼炮粒子 | `confetti_cannon` | `desktop-confetti-cannon` | 二维弹道阻尼、3D 翻转摆动、方形/圆形/星形网格、烟花/飘雪/校园庆典演出、容器裁剪与闲置 0 FPS |
| **PropertyGrid** 属性检查器 | `property_grid` | `desktop-property-grid` | 双栏桌面属性检查器：实时搜索过滤、分类折叠、Escape 回滚列宽拖拽、类型化/Slot 编辑器与底部描述栏 |
| **Compare & Preview Sliders** 对比卷帘与预览滑块 | `compare_slider`, `preview_slider` | `desktop-compare-preview-sliders` | 零重排水平/垂直 `CompareSlider` 对比卷帘与无副作用悬停 `PreviewSlider` 预览浮层 |
| **TimeBar** 时间轴刻度条 | `time_bar` | `desktop-time-bar` | 指针锚点滚轮缩放与多轨 APM/NVR/NLE 泳道时间轴、裁剪语义热区色带、等宽数字刻度与闲置 0 FPS |
| **Magnifier & Screenshot** 放大镜与区域截图 | `magnifier`, `screenshot` | `desktop-magnifier-screenshot` | 跟随指针 GPU 像素放大镜（坐标/HEX HUD）与 8 控制柄模态 `ScreenshotOverlay` 区域裁剪复制 |
| **Ribbon Command Bar** 功能区命令栏 | `ribbon` | `desktop-ribbon` | 多页签功能区、QAT 快捷栏、大/紧凑/分体/Slot 命令、零过冲指示条、折叠浮层与 Alt/F10 KeyTips |
| **Mermaid Diagrams** 原生图表 | `mermaid` | `desktop-mermaid` | 纯 Rust `rune-mermaid` 17 类图表、16 套内置主题、悬停连线高亮、流式安全围栏、SVG 导出与灯箱预览 |
| **Markdown Renderer** 富文本渲染 | `markdown` | `desktop-markdown` | GFM 富文本、`BlockChrome` 表面、语法高亮代码块、表格、告警块、LaTeX 公式、引用卡片与流式揭示 |
| **BlocklyWorkspace** 可视化积木编程 | `blockly` | `blockly-workspace` | 纯 Rust 可视化积木编辑器：9 分类 45 积木、影子积木自动替换/恢复、Mutator、`Zelos`/`Geras`/`Thrasos` 渲染风格、JSON 往返、4 语言代码生成、虚拟硬件单步解释器与专注模式 |

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/desktop/window-chrome.png">
        <img src="docs/assets/desktop/window-chrome.png" alt="TitleBar & WindowFrame 桌面标题栏与窗体" width="100%" />
      </a><br />
      <strong>TitleBar &amp; WindowFrame 桌面标题栏与窗体</strong><br />
      <sub>无边框窗体标题栏、独立拖拽空白区、Windows/macOS 按钮样式、失焦弱化与 <code>DesktopHost</code> 动作。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/desktop/context-menu.png">
        <img src="docs/assets/desktop/context-menu.png" alt="ContextMenu 指针上下文菜单" width="100%" />
      </a><br />
      <strong>ContextMenu 指针上下文菜单</strong><br />
      <sub>指针锚定右键菜单，支持标准编辑动作、复选/单选分组、多级子菜单与边界翻转。</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/desktop/command-palette.png">
        <img src="docs/assets/desktop/command-palette.png" alt="CommandPalette & Shortcuts 命令面板与快捷键" width="100%" />
      </a><br />
      <strong>CommandPalette &amp; Shortcuts 命令面板与快捷键</strong><br />
      <sub>全局 <code>Mod+K</code> 模糊搜索命令面板（LRU 最近记录）与层级作用域 <code>ShortcutRegistry</code> 冲突检测。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/desktop/file-picker.png">
        <img src="docs/assets/desktop/file-picker.png" alt="FilePicker & DropZone 文件挑选与拖拽区" width="100%" />
      </a><br />
      <strong>FilePicker &amp; DropZone 文件挑选与拖拽区</strong><br />
      <sub>基于纯 Rust <code>DesktopHost</code> 的文件/目录选择器、路径规范化输入框与强类型拖拽校验区。</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/desktop/data-grid.png">
        <img src="docs/assets/desktop/data-grid.png" alt="VirtualDataGrid 十万行虚拟数据网格" width="100%" />
      </a><br />
      <strong>VirtualDataGrid 十万行虚拟数据网格</strong><br />
      <sub>十万行虚拟数据网格：列固定、分组透视、公式、查找栏、浮动筛选、图表、撤销重做与多格式导出。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/desktop/dock-workspace.png">
        <img src="docs/assets/desktop/dock-workspace.png" alt="SplitWorkspace & DockPanel 分栏与停靠工作区" width="100%" />
      </a><br />
      <strong>SplitWorkspace &amp; DockPanel 分栏与停靠工作区</strong><br />
      <sub>嵌套分栏与页签停靠面板，支持拖拽重排页签、零漂移拖拽分隔、最大化/还原与 JSON 布局快照。</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/desktop/floating-block.png">
        <img src="docs/assets/desktop/floating-block.png" alt="FloatingBlock 悬浮反馈块" width="100%" />
      </a><br />
      <strong>FloatingBlock 悬浮反馈块</strong><br />
      <sub>指针原点漂浮反馈块、斜向偏移、<code>PowerInOut</code> 缓动与 <code>FloatingBlockArea</code> 点击特效包装。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/desktop/confetti-cannon.png">
        <img src="docs/assets/desktop/confetti-cannon.png" alt="ConfettiCannon 礼炮粒子" width="100%" />
      </a><br />
      <strong>ConfettiCannon 礼炮粒子</strong><br />
      <sub>弹道阻尼粒子爆发、持续烟花/飘雪/校园庆典演出与容器内裁剪 <code>ConfettiCannonContainer</code>（结束后回归 0 FPS）。</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/desktop/property-grid.png">
        <img src="docs/assets/desktop/property-grid.png" alt="PropertyGrid 属性检查器" width="100%" />
      </a><br />
      <strong>PropertyGrid 属性检查器</strong><br />
      <sub>双栏桌面属性检查器：实时搜索、分类折叠、Escape 回滚列宽拖拽与类型化 / <code>Slot</code> 编辑器。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/desktop/compare-preview-sliders.png">
        <img src="docs/assets/desktop/compare-preview-sliders.png" alt="Compare & Preview Sliders 对比卷帘与预览滑块" width="100%" />
      </a><br />
      <strong>Compare &amp; Preview Sliders 对比卷帘与预览滑块</strong><br />
      <sub>不重排水平/垂直 <code>CompareSlider</code> 对比卷帘与无副作用悬停 <code>PreviewSlider</code> 实时预览浮层。</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/desktop/time-bar.png">
        <img src="docs/assets/desktop/time-bar.png" alt="TimeBar 时间轴刻度条" width="100%" />
      </a><br />
      <strong>TimeBar 时间轴刻度条</strong><br />
      <sub>可缩放平移时间轴标尺：多轨 APM/NVR/NLE 泳道、指针锚点滚轮缩放、裁剪语义热区色带、等宽数字时间戳与游标寻址。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/desktop/magnifier-screenshot.png">
        <img src="docs/assets/desktop/magnifier-screenshot.png" alt="Magnifier & Screenshot 放大镜与区域截图" width="100%" />
      </a><br />
      <strong>Magnifier &amp; Screenshot 放大镜与区域截图</strong><br />
      <sub>跟随指针 GPU 像素放大镜（坐标/HEX HUD）与 8 控制柄模态区域裁剪截图（对接 <code>DesktopHost</code> 剪贴板）。</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/desktop/ribbon.png">
        <img src="docs/assets/desktop/ribbon.png" alt="Ribbon Command Bar 功能区命令栏" width="100%" />
      </a><br />
      <strong>Ribbon Command Bar 功能区命令栏</strong><br />
      <sub>多页签功能区、QAT 快捷栏、大/紧凑/分体/<code>Slot</code> 命令、零过冲指示条、折叠浮层与 Alt/F10 KeyTips。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/desktop/mermaid.png">
        <img src="docs/assets/desktop/mermaid.png" alt="Mermaid Diagrams 原生图表" width="100%" />
      </a><br />
      <strong>Mermaid Diagrams 原生图表</strong><br />
      <sub>纯 Rust <code>rune-mermaid</code> 17 类图表、16 套内置主题、悬停连线高亮、流式安全围栏、SVG 导出与灯箱预览。</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/desktop/markdown.png">
        <img src="docs/assets/desktop/markdown.png" alt="Markdown Renderer 富文本渲染" width="100%" />
      </a><br />
      <strong>Markdown Renderer 富文本渲染</strong><br />
      <sub>基于 <code>BlockChrome</code> 的 GFM 富文本渲染：语法高亮代码块、表格、告警块、沙箱 LaTeX 公式、引用卡片与流式揭示。</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/desktop/blockly-workspace.png">
        <img src="docs/assets/desktop/blockly-workspace.png" alt="BlocklyWorkspace 可视化积木编程" width="100%" />
      </a><br />
      <strong>BlocklyWorkspace 可视化积木编程</strong><br />
      <sub>9 大分类 45 种积木、<code>Zelos</code>/<code>Geras</code>/<code>Thrasos</code> 渲染风格、4 语言实时代码生成、虚拟硬件单步解释器与专注模式。</sub>
    </td>
  </tr>
</table>


---

## 🎨 Design Token 与 Linear-sRGB 管线

1. **Seed Tokens (`SeedToken`)**：`color_primary`（`#1677FF`）、`color_success`（`#52C41A`）、`color_warning`（`#FAAD14`）、`color_error`（`#FF4D4F`）、`color_info`、`font_size`（`14.0`）、`border_radius`（`6.0`）、`control_height`（`32.0`）、`size_unit`、`size_step`。
2. **IEC 61966-2-1 精确色彩与 HSV 派生（`@ant-design/colors`）**：`hex(0xRRGGBB)` 与 `rgba(r, g, b, a)` 通过 256 项 `const fn` LUT 转入 WGPU `Rgba8UnormSrgb` 线性空间；`generate_palette` 在 sRGB/HSV 空间完成与 CSS 完全一致的 10 阶明暗色板计算（`#E6F4FF` .. `#001D66`）。
3. **可组合算法（`ThemeAlgorithm`）**：在 `ConfigProvider` 中自由组合 `Default`、`Dark` 与 `Compact`。

```rust
use std::rc::Rc;
use antd_rune::prelude::*;

let theme = ConfigProvider::new()
    .primary(PresetColor::Blue.seed())
    .dark(false)
    .density(DensityProfile::Standard)
    .border_radius(6.0)
    .component_size(ComponentSize::Middle)
    .resolve();

let ui = UiCtx::new(theme, AntLocale::zh_cn(), store.clone(), Rc::new(NoopHost));
let body = Button::new("Primary Action")
    .primary()
    .on_press(|st: &mut AppState| st.clicked += 1)
    .build(&ui);

AntApp::new(body).build(&ui)
```

---

## 📦 工作区架构

`antd-rune` 采用严格单向无环（DAG）的 **6 包分层 Cargo Workspace**（外加 2 个桌面示例应用），全工作区统一开启 `#![forbid(unsafe_code)]`、`unused_must_use = "deny"` 与零编译警告约束：

```text
antd-tokens       (线性 sRGB 色彩、三层 Token、DensityProfile、CustomToken、AntLocale、CustomLocale)
     │
     ▼
antd-primitives   (UiCtx、四层 OverlayCollector、WidgetStore、DesktopHost、AntApp、核心图标、dnd/*、primitives/*、testing/*)
     │
     ├───────────────────┐
     ▼                   ▼
antd-widgets       antd-desktop         (71 个标准组件 + full-icons；16 桌面 + 8 信号/DSP + 8 AI + 10 工控 + 19 图表 + 9 开发工具 + 1 节点画布)
     │                   │
     └─────────┬─────────┘
               ▼
          antd-pro-kit                  (SchemaForm、ProToolbar、CrudToolbar、ProLocale)
               │
               ▼
           antd-rune                    (模块化 Cargo Feature 裁剪伞状门面包)
```

| 路径 | 职责说明 |
| --- | --- |
| [`crates/antd-tokens`](crates/antd-tokens/src/lib.rs) | 纯 Rust 线性 sRGB 色彩算法、三层 Design Token、`DensityProfile`、`CustomToken`、`AntLocale` 与 `CustomLocale` |
| [`crates/antd-primitives`](crates/antd-primitives/src/lib.rs) | `UiCtx`、四层 `OverlayCollector`、帧代 GC `WidgetStore`、纯 Rust `DesktopHost`、`AntApp`、核心系统图标、`dnd/*`、`primitives/*`（含弹层表面/箭头/关闭与覆盖滚动条）及可选 `testing` 套件（`RuneTestHarness`） |
| [`crates/antd-widgets`](crates/antd-widgets/src/lib.rs) | 7 大分类共 71 个标准 Ant Design v6 GPU 组件与官方 `1024×1024` SVG 矢量图标目录 |
| [`crates/antd-desktop`](crates/antd-desktop/src/lib.rs) | 16 大原生桌面套件（含 `BlocklyWorkspace`）+ 信号绘图、AI 工作台、工控 SCADA、19 个 GPU 图表路由、开发者工作台（含十万行 `LogViewer`）、`NodeGraph`/`FlowCanvas` 及 `DesktopLocale` |
| [`crates/antd-pro-kit`](crates/antd-pro-kit/src/lib.rs) | 企业级高阶复合组件（`SchemaForm`、`ProToolbar`、`CrudToolbar`）与 `ProLocale` 多语言包 |
| [`crates/antd-rune`](crates/antd-rune/src/lib.rs) | 顶层伞状门面包，在根模块与 `antd_rune::prelude::*` 按需重导出已启用的组件与原语层 |
| [`examples/antd-gallery`](examples/antd-gallery/src/lib.rs) | 文档与组件展示站点 — `设计`（5 篇设计规范 + Token Playground）、8 大分组 142 个组件页 + 3 个框架页 = **145 路由**及交互式 `CodeBox` + `API` + `Design Token` 文档页 |
| [`examples/antd-pro`](examples/antd-pro/src/lib.rs) | 企业级控制台示例 — `#001529` 可折叠深色侧栏、KPI 看板、`CrudToolbar` + `SchemaForm` 工单 CRUD、2 万行 `VirtualDataGrid` + `ProToolbar` + `ContextMenu`、`CommandPalette` 与三步发布向导 |
| [`docs/PERFORMANCE.md`](docs/PERFORMANCE.md) | 可复现量化性能、内存 RSS、`WidgetStore` GC 与 `0-FPS` 闲置体检报告（`examples/antd-gallery/tests/perf_bench.rs`） |
| [`docs/CUSTOM_WIDGET_GUIDE.md`](docs/CUSTOM_WIDGET_GUIDE.md) | 自定义组件扩展开发指南：基于 `antd-tokens` + `antd-primitives` 实现 `CustomToken`、`CustomLocale` 与 `RuneTestHarness` 自动化测试 |
| [`docs/REACT_TO_ANTD_RUNE.md`](docs/REACT_TO_ANTD_RUNE.md) | React `antd` JSX → `antd-rune` Rust 迁移对照指南 |
| [`tools/capture_readme_snaps.py`](tools/capture_readme_snaps.py) | 自动化批量渲染并优化本 README 展示图、71 张标准组件与桌面原生套件 DX12 快照的 Python 脚本 |
| [`tools/dev_watch.ps1`](tools/dev_watch.ps1) | 监听 `crates/*/src` 与 `examples/antd-gallery/src` 自动编译重启，配合官方 Demo 并排热调试 |
| [`tools/parity`](tools/parity/pyproject.toml) | 官方 React Web (`Playwright`) vs `antd-rune` 像素与几何结构自动化对比门禁（详见 [coverage.md](tools/parity/coverage.md)） |

### Cargo Feature 裁剪矩阵（`antd-rune`）

`antd-rune` 默认开启 `default = ["widgets-full", "desktop", "ai", "industrial", "charts", "devtools", "node-graph", "signal", "full-icons"]`。内部对 `antd-desktop` 显式启用 `default-features = false`，因此轻量级桌面客户端可配置 `default-features = false` 并仅编译所需子集（所有组合均经验证 **0 警告**）：

| Feature | 启用内容 | 说明 |
| --- | --- | --- |
| `widgets-full` | `general`, `layout`, `navigation`, `data-entry`, `data-display`, `feedback`, `other` | `antd-widgets` 全部 71 个标准组件 |
| `general`, `layout`, `navigation`, `data-entry`, `data-display`, `feedback`, `other`, `tree-transfer` | 细粒度标准组件分类子集 | 自动按需拉取必要内部依赖分类（如 `data-entry` 自动开启 `general`、`feedback`） |
| `desktop` | `antd-desktop` + `brand-icons` | 16 个原生桌面专属套件（含 `BlocklyWorkspace`，通过 `antd_rune::blockly::*` 与 `antd_rune::desktop::*` 导出）+ `brand-icons`（`382` 品牌/AI + `37` 扩展描边 矢量图标）+ `PlotCanvas`/`AudioWaveform` 集成 |
| `ai` | `desktop` + `antd-desktop/ai` | 导出 `antd_rune::ai::*`（8 个画廊页 / 11+ 个 ChatAI 与 AI 工作台原语） |
| `industrial` | `desktop` + `antd-desktop/industrial` | 导出 `antd_rune::industrial::*`（**10** 个画廊页 / 20+ 个工控、P&amp;ID 图元、航姿/电力仪表与连续物理行程开关原语：`RealtimeTrend`、`DialGauge`/`RadialGauge`、`LevelMeter`/`TankGauge`、`BargraphMeter`、`ThermometerGauge`、`PIDFaceplate`、`ValveActuator`/`PumpMotor`/`PipeFlow`、`CompassHeading`/`AttitudeIndicator`/`Synchroscope`/`AnalogMultimeter`、`SafetySwitch`、`EStopButton`、`CircuitBreaker`/`KnifeSwitch`、`ToggleSwitch`、`SelectorSwitch`、`LinearFader`/`ThrottleLever`、`KeySwitch`、`BitRegister`） |
| `charts` | `desktop` + `antd-desktop/charts` | 导出 `antd_rune::charts::*`（**19** 个画廊页：`LineAreaChart`/`Sparkline`、`BarChart`/`ColumnChart`、`PieDonutChart`、`Heatmap`、`DualAxesChart`、`WaterfallChart`、`BulletChart`、`RadarChart`、`ScatterChart`/`BubbleChart`、`BoxPlot`、`RoseChart`、`FunnelChart`、`LiquidChart`、`RadialBarChart`、`TreemapChart`、`SankeyChart`、`StockChart`/`CandlestickChart`、`ViolinChart`、`HistogramChart`、`BidirectionalBarChart`、`MixChart`、`TinyProgress`、`GaugeChart`、`VennChart`、`WordCloudChart`、`CirclePackingChart`、`SunburstChart`、`ChordChart`、`OrganizationChart`、`MindMap`、`FlowDirectionGraph`、`IndentedTree`、`FishboneGraph`、`DendrogramGraph`、`NetworkGraph`、`ChoroplethMap`/`GeoScatterMap`） |
| `devtools` | `desktop` + `antd-desktop/devtools` | 导出 `antd_rune::devtools::*`（**9** 个画廊页：5 区 IDE `Dev Workbench`、`DiffViewer`、十万行 `LogViewer`、`JsonTree`/`ObjectInspector`、`KeyValueEditor`、`KanbanBoard`、`FileTree`、`TerminalPanel`/`CommandConsole`、`DiagnosticsPanel`/`ProblemsList`） |
| `node-graph` | `desktop` + `antd-desktop/node-graph` | 导出 `antd_rune::node_graph::*`（`NodeGraph`、`FlowCanvas`、`FlowController`、8 套预设、19 种自定义 `NodeRenderer`、11 种 `GraphLayoutKind` 自动布局、含 `Floating` 在内 5 种边型、`120+` 视口裁剪） |
| `signal` | `desktop` + `antd-desktop/signal` | 导出 `antd_rune::signal::*`（**8** 个画廊页：`Signal &amp; DSP Lab`、`PlotCanvas`、`AudioWaveform`、`Oscilloscope`、`SpectrumAnalyzer`/`FftPlot`、`Spectrogram`/`WaterfallPlot`、`LogicAnalyzer`、`BodePlot`、`EyeDiagram`、`ConstellationPlot`） |
| `pro` | `antd-pro-kit` + `desktop` + 核心标准组件域 | `SchemaForm`、`ProToolbar`、`CrudToolbar`、`ProLocale` |
| `full-icons` | 全量官方同步 Ant Design SVG 图标目录（`antd-widgets/full-icons`） | **199** 枚图标（`163` Outlined + `36` Filled/TwoTone）；省略时仅保留内置核心 UI 图标静态定义（`antd-primitives` 中 `94` 枚） |
| `native-host` | `antd-primitives/native-host`（并向已启用的 `antd-widgets` 透传） | 可选原生系统对话框/剪贴板宿主适配开关 |
| `testing` | `antd-primitives/testing`（并透传至已启用的上层测试支持） | 公开 `RuneTestHarness`、`HeadlessHost`、`run_matrix` 与 `ScriptBuilder` |

```toml
# Cargo.toml — 默认全量（v1.0.3，当前通过 Git 依赖引入）
antd-rune = { git = "https://github.com/GrenAnHao/rune-antd-kit", tag = "v1.0.3" }

# 或按需裁剪轻量级子集（如仅 Charts + DevTools + NodeGraph）
antd-rune = { git = "https://github.com/GrenAnHao/rune-antd-kit", tag = "v1.0.3", default-features = false, features = ["desktop", "charts", "devtools", "node-graph"] }
```

> **关于 crates.io 发布说明**：由于底层图形运行时 `rune` 目前以固定 Git revision 方式引入，外部项目请通过上方 Git 依赖接入 `antd-rune`；待上游 `rune` 发布稳定 crate 后将同步上架 crates.io。

```rust
use antd_rune::prelude::*;          // 统一访问所有已启用套件
use antd_rune::ai::{ChatBubble, ChatComposer, ChatRole, ModelBadge};
use antd_rune::blockly::{BlocklyPreset, BlocklyRendererStyle, BlocklyWorkspace, CodeTarget};
use antd_rune::charts::{CandlestickChart, ChoroplethMap, GaugeChart, LineAreaChart, NetworkGraph, PieDonutChart, RelationGraph, SunburstChart, ViolinChart};
use antd_rune::devtools::{DiagnosticsPanel, DiffViewer, KanbanBoard, LogViewer, TerminalPanel};
use antd_rune::industrial::{DialGauge, EStopButton, PIDFaceplate, SafetySwitch, TankGauge};
use antd_rune::node_graph::{FlowCanvas, FlowController, GraphLayoutKind, NodeGraphPreset};
use antd_rune::signal::{BodePlot, LogicAnalyzer, Oscilloscope, Spectrogram, SpectrumAnalyzer};
```

### 自定义组件扩展与无头自动化测试（`antd-primitives/testing`）

第三方或业务扩展包可仅依赖 `antd-tokens` 与 `antd-primitives`（无需引入 `antd-widgets`、`antd-desktop` 或 `antd-rune`），即可构建完整支持 `CustomToken`、中英文 `CustomLocale` 联动、4 变体 `FieldChrome`、锚定 `PopupFrame` 与 `WidgetStore` 的自定义组件，并在 `[dev-dependencies]` 开启 `antd-primitives/testing` 使用 `RuneTestHarness`：

- 多帧指针交互驱动（`press_hold_release`、`drag_and_cancel_with_escape`、`hover_bridge`）与核心合规断言（`assert_no_duplicate_keys`、`assert_no_sticky_mouse_focus`、`assert_focus_returned`、`assert_motion_curve_and_zero_fps_idle`、`assert_store_gc_clean`）。
- 8 维矩阵巡检 `run_matrix`（`Light/Dark × Standard/IdeDense × en-US/zh-CN`）与无 BOM `ScriptBuilder`（配合 `--script` / `--strip` 导出 DX12 动效胶片条）。
- 详见 [`docs/CUSTOM_WIDGET_GUIDE.md`](docs/CUSTOM_WIDGET_GUIDE.md) 与黑盒契约测试 [`crates/antd-primitives/tests/custom_widget_contract.rs`](crates/antd-primitives/tests/custom_widget_contract.rs)。

---

## 🚀 快速开始、热开发与快照生成

```powershell
# 1. 启动文档与 142 组件（145 路由）展示站点
cargo run -p antd-gallery

# 2. 启动 Ant Design Pro 企业级控制台示例（集成 ProToolbar / CrudToolbar / SchemaForm）
cargo run -p antd-pro

# 3. 本地构建并预览 Web (WASM / WebGPU) 端
python tools/build_web.py --dev --serve
python tools/build_web.py --release --opt --serve

# 4. 校验模块化 Feature 裁剪矩阵（0 警告）并运行测试与性能压测
cargo check -p antd-rune --no-default-features
cargo check -p antd-rune --all-features
cargo check -p antd-rune --no-default-features --features desktop,charts
cargo check -p antd-rune --no-default-features --features desktop,devtools
cargo check -p antd-rune --no-default-features --features desktop,industrial
cargo check -p antd-rune --no-default-features --features desktop,signal
cargo check -p antd-rune --no-default-features --features desktop,ai
cargo check -p antd-rune --no-default-features --features desktop,node-graph
cargo check -p antd-rune --no-default-features --features pro
cargo check -p antd-pro
cargo test --workspace
cargo test --profile test-quick -p antd-gallery --test perf_bench -- --ignored --nocapture --test-threads=1

# 5. 一键重新渲染并优化 README 展示图（8）、七大支柱旗舰图（56）、71 张组件与 16 张桌面原生套件 DX12 快照
cargo build --profile test-quick -p antd-gallery --features dev-knobs
cargo build --profile test-quick -p antd-pro
uv run --project tools/parity python tools/capture_readme_snaps.py

# 6. 启动单组件热开发并排对照 & 运行官方一致性校验
./tools/dev_watch.ps1 -Component menu -OfficialDemo menu/horizontal -Knobs
uv run --project tools/parity parity check
```

---

## 📄 开源协议、参与贡献与致谢

- 基于 [MIT License](LICENSE) 开源。
- 欢迎提交 Issue、PR 与想法建议，详见 [CONTRIBUTING.md](CONTRIBUTING.md)。
- 设计语言、Token 体系与组件范式致敬 [`ant-design`](https://ant.design)；原生 WGPU 渲染与交互运行时由 Rune 强力驱动。
- 如果 `antd-rune` 对你有帮助或启发，欢迎点一颗 **Star** 支持一下，让更多 Rust / 工控 / 信号处理 / 桌面开发同学看到它！
