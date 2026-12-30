<p align="center"><a href="https://grenanhao.github.io/rune-antd-kit/?locale=en-US"><img src="docs/assets/social-preview.png" alt="Ant Design Rune — 142 GPU-Rendered UI Components in 100% Safe Rust" width="100%" /></a></p>

<h1 align="center">Ant Design Rune (<code>antd-rune</code>)</h1>

<p align="center">
  <strong>142 GPU-rendered UI components in 100% Safe Rust — Ant Design v6, DSP/Oscilloscope, Industrial SCADA, FlowCanvas, Blockly IDE, 5-Zone Dev Workbench &amp; 19-Page GPU Charts</strong><br />
  <sub><code>v1.0.4</code> Stable · ~450K LOC <code>#![forbid(unsafe_code)]</code> · Zero Electron / Zero DOM / Zero WebView · Strict <code>0 FPS</code> Idle · DX12 / Metal / Vulkan / WebGPU (WASM)</sub>
</p>

<p align="center">
  <strong>English</strong> ·
  <a href="README.zh-CN.md">简体中文</a> ·
  <a href="https://grenanhao.github.io/rune-antd-kit/?locale=en-US"><strong>▶ Launch Live WebGPU / WASM Demo</strong></a> ·
  <a href="https://github.com/GrenAnHao/rune-antd-kit/releases/latest"><strong>⬇ Download Native Binaries (Win / Mac / Linux)</strong></a>
</p>

<p align="center">
  <a href="https://github.com/GrenAnHao/rune-antd-kit/stargazers"><img src="https://img.shields.io/github/stars/GrenAnHao/rune-antd-kit?style=flat-square&color=1677FF&logo=github" alt="GitHub Stars" /></a>
  <a href="https://grenanhao.github.io/rune-antd-kit/?locale=en-US"><img src="https://img.shields.io/badge/Live%20Demo-WebGPU%20%2F%20WASM-13C2C2?style=flat-square&logo=webassembly&logoColor=white" alt="Live Web Demo" /></a>
  <a href="https://github.com/GrenAnHao/rune-antd-kit/releases/latest"><img src="https://img.shields.io/badge/Release-v1.0.4%20Stable-52C41A?style=flat-square" alt="v1.0.4 Stable" /></a>
  <a href="#-cross-platform-compilation--native-gpu-backends"><img src="https://img.shields.io/badge/GPU-DX12%20%7C%20Metal%20%7C%20Vulkan%20%7C%20WebGPU-1677FF?style=flat-square" alt="Native GPU Backends" /></a>
  <a href="Cargo.toml"><img src="https://img.shields.io/badge/Rust-2024%20Edition-DEA584?style=flat-square&logo=rust&logoColor=white" alt="Rust 2024" /></a>
  <a href="Cargo.toml"><img src="https://img.shields.io/badge/Safety-100%25%20Safe%20Rust-52C41A?style=flat-square" alt="100% Safe Rust" /></a>
  <a href="#-component-matrix-v104"><img src="https://img.shields.io/badge/Routes-142%20Comp%20%2B%203%20Shell%20%3D%20145-722ED1?style=flat-square" alt="145 Gallery Routes" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-F5222D?style=flat-square" alt="MIT License" /></a>
</p>

<p align="center">
  <a href="#-try-it-live-in-your-browser-zero-install">Try Live</a> ·
  <a href="#-cross-platform-compilation--native-gpu-backends">Cross-Platform</a> ·
  <a href="#-component-matrix-v104">Component Matrix</a> ·
  <a href="#-performance--memory-highlights">Performance</a> ·
  <a href="#-native-desktop-pillars-showcase">7 Pillars</a> ·
  <a href="#-live-app-previews">Previews</a> ·
  <a href="#-all-71-components-showcase">71 AntD v6</a> ·
  <a href="#-desktop-native-suites-16">Desktop (16)</a> ·
  <a href="#-workspace-architecture">Architecture</a> ·
  <a href="#-quick-start-and-snapshots">Quick Start</a> ·
  <a href="CHANGELOG.md">Changelog</a>
</p>

---

## ▶ Try It Live in Your Browser (Zero Install)

Experience the exact same Rust GPU codebase running live in your browser via **WebGPU / WASM** (with automatic CPU fallback when WebGPU is unavailable) — jump straight into any flagship suite in one click:

| Flagship Suite | Highlights | 1-Click Live Web Demo |
| --- | --- | --- |
| **Full 145-Route Gallery** | All 71 Ant Design v6 components, live Token Playground, Light/Dark &amp; bilingual switcher | [**Open Gallery →**](https://grenanhao.github.io/rune-antd-kit/?locale=en-US) |
| **Signal &amp; GPU DSP Lab** | Dual-ch `Oscilloscope`, **67.9 µs** 2048-pt Radix-2 FFT, 5-colormap STFT `Spectrogram`, `SPI`/`I2C`/`UART` `LogicAnalyzer` | [**Launch DSP Lab →**](https://grenanhao.github.io/rune-antd-kit/?scene=signal-dsp-lab-dark&locale=en-US) |
| **FlowCanvas / NodeGraph** | 8 presets (AI Video, 3D PBR, Game Blueprint, Whiteboard, 120+ virtualized), 11 auto-layouts, DAG pulse | [**Launch FlowCanvas →**](https://grenanhao.github.io/rune-antd-kit/?scene=node-graph-video-dark&locale=en-US) |
| **Industrial SCADA &amp; Switches** | ISA-101 `PIDFaceplate`, P&amp;ID mimics, continuous physical-travel `SafetySwitch` (&ge;65% guard) &amp; twist-reset `EStopButton` | [**Launch SCADA →**](https://grenanhao.github.io/rune-antd-kit/?scene=ind-scada-dashboard-dark&locale=en-US) |
| **BlocklyWorkspace IDE** | 9 categories / 45 blocks, `Zelos`/`Geras`/`Thrasos` renderers, live Python/JS/Rust/Lua codegen &amp; IoT runtime | [**Launch Blockly IDE →**](https://grenanhao.github.io/rune-antd-kit/?scene=blockly-workspace-dark&locale=en-US) |
| **5-Zone Native Dev Workbench** | Split IDE, syntax `DiffViewer`, **100k-row `LogViewer` (3ms P95)**, `JsonTree`, `.env` `KeyValueEditor`, `KanbanBoard`, ANSI Terminal | [**Launch Dev IDE →**](https://grenanhao.github.io/rune-antd-kit/?scene=dev-workbench-dark&locale=en-US) |
| **19-Page GPU Charts &amp; Maps** | Stock Candlestick, `RelationGraph`, `Sankey`, `Sunburst`, `Violin`, `NetworkGraph` &amp; offline vector World/China maps | [**Launch Charts BI →**](https://grenanhao.github.io/rune-antd-kit/?scene=chart-dashboard-dark&locale=en-US) |
| **100k Live Finance Grid** | High-density `VirtualDataGrid` (**6ms P95** @ 100k rows), sparklines, delta flash pills, grouping &amp; `0 FPS` paused idle | [**Launch Finance Grid →**](https://grenanhao.github.io/rune-antd-kit/?scene=desktop-data-grid-finance&locale=en-US) |
| **AI &amp; Chat Workbench** | `ChatList`, `ThoughtChain`, `CodeBlock`, embedded `Mermaid`, `ChatComposer` &amp; 382 vendored AI/brand vector icons | [**Launch AI Workbench →**](https://grenanhao.github.io/rune-antd-kit/?scene=ai-workbench-dark&locale=en-US) |

> Prefer native desktop performance? Download prebuilt **Windows (DX12)**, **macOS Apple Silicon (Metal)**, and **Linux (Vulkan)** executables directly from [**GitHub Releases**](https://github.com/GrenAnHao/rune-antd-kit/releases/latest).

### 🎬 Real-Time GPU Interaction Previews (Recorded Headlessly on DX12 @ 60 FPS)

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="https://grenanhao.github.io/rune-antd-kit/?scene=ind-mechanical-switches-dark&locale=en-US">
        <img src="docs/assets/demos/switches.gif" alt="Continuous Physical-Travel SafetySwitch and Twist-Reset E-Stop" width="100%" />
      </a><br />
      <strong>Continuous Physical-Travel Switches</strong><br />
      <sub>Drag safety cover &ge;65% to latch, engage rocker, slam E-Stop, and twist 60&deg; to reset — <a href="https://grenanhao.github.io/rune-antd-kit/?scene=ind-mechanical-switches-dark&locale=en-US">Try live →</a></sub>
    </td>
    <td width="50%" valign="top">
      <a href="https://grenanhao.github.io/rune-antd-kit/?scene=signal-dsp-lab-dark&locale=en-US">
        <img src="docs/assets/demos/dsp-lab.gif" alt="Signal and GPU DSP Lab live Oscilloscope FFT Spectrogram and Logic Analyzer" width="100%" />
      </a><br />
      <strong>Signal &amp; GPU DSP Lab (67.9 µs FFT)</strong><br />
      <sub>Live 60 FPS Oscilloscope, 2048-pt Radix-2 FFT, 5-colormap STFT &amp; SPI/I2C/UART decode — <a href="https://grenanhao.github.io/rune-antd-kit/?scene=signal-dsp-lab-dark&locale=en-US">Try live →</a></sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="https://grenanhao.github.io/rune-antd-kit/?scene=node-graph-video-dark&locale=en-US">
        <img src="docs/assets/demos/flow-canvas.gif" alt="FlowCanvas live DAG pulse node drag and 120+ virtualized graph" width="100%" />
      </a><br />
      <strong>FlowCanvas · DAG Pulse &amp; 120+ Virtualized Nodes</strong><br />
      <sub>Real-time Bezier wire flexing, animated execution waves, 3D PBR &amp; 124-node culling — <a href="https://grenanhao.github.io/rune-antd-kit/?scene=node-graph-video-dark&locale=en-US">Try live →</a></sub>
    </td>
    <td width="50%" valign="top">
      <a href="https://grenanhao.github.io/rune-antd-kit/?scene=desktop-data-grid-finance&locale=en-US">
        <img src="docs/assets/demos/finance-grid.gif" alt="VirtualDataGrid 100k Finance Live Feed" width="100%" />
      </a><br />
      <strong>100K-Row Live Finance VirtualDataGrid</strong><br />
      <sub>60ms streaming sparklines, directional delta flashes &amp; live row grouping (0 FPS paused) — <a href="https://grenanhao.github.io/rune-antd-kit/?scene=desktop-data-grid-finance&locale=en-US">Try live →</a></sub>
    </td>
  </tr>
</table>

---

## 🌐 Cross-Platform Compilation & Native GPU Backends

Write your UI once in **100% Safe Rust** (`#![forbid(unsafe_code)]` — zero DOM, zero Electron, zero WebView) and cross-compile the exact same component library and `antd-gallery` across desktop operating systems and browsers with direct GPU rendering, automatic CPU fallback where WebGPU is unavailable, and strict `0 FPS` idle:

| Platform | Target Triple | GPU Backend | Distribution |
| --- | --- | --- | --- |
| **Windows** | `x86_64-pc-windows-msvc` | DirectX 12 | Native `.exe` via [GitHub Releases](https://github.com/GrenAnHao/rune-antd-kit/releases) |
| **macOS** | `aarch64-apple-darwin` | Metal | Native Apple Silicon binary via [GitHub Releases](https://github.com/GrenAnHao/rune-antd-kit/releases) |
| **Linux** | `x86_64-unknown-linux-gnu` | Vulkan | Native Wayland/X11 binary via [GitHub Releases](https://github.com/GrenAnHao/rune-antd-kit/releases) |
| **Web (Browser)** | `wasm32-unknown-unknown` | WebGPU + auto CPU fallback | Static WASM bundle live at [GitHub Pages](https://grenanhao.github.io/rune-antd-kit/?locale=en-US) |

---

## 📦 Component Matrix (`v1.0.4`)

`antd-rune` `v1.0.4` ships **142 component pages** across **8 groups** plus **3 framework pages** (`overview`, `changelog`, `desktop`) = **145 interactive `antd-gallery` routes**, alongside the `antd-pro-kit` enterprise composite layer (`antd-pro`), highlighting **7 native desktop pillars** (`BlocklyWorkspace`, `FlowCanvas`, expanded Ant Design Charts v2 across **19 pages**, 5-Zone IDE `Dev Workbench`, Industrial SCADA &amp; continuous physical-travel switches, Signal &amp; GPU DSP suite, and AI &amp; Chat Workbench):

| Group / Layer | Feature Flag | Pages | Modules &amp; Components |
| --- | --- | :---: | --- |
| **1. Ant Design v6.7.3 Tier-1** | `widgets-full` *(default)* | **71** | **General (4)**: `Button`, `FloatButton`, `Icon`, `Typography` · **Layout (7)**: `Divider`, `Flex`, `Grid`, `Layout`, `Masonry`, `Space`, `Splitter` · **Navigation (7)**: `Anchor`, `Breadcrumb`, `Dropdown`, `Menu`, `Pagination`, `Steps`, `Tabs` · **Data Entry (18)**: `AutoComplete`, `Cascader`, `Checkbox`, `ColorPicker`, `DatePicker`, `Form`, `Input`, `InputNumber`, `Mentions`, `Radio`, `Rate`, `Select`, `Slider`, `Switch`, `TimePicker`, `Transfer`, `TreeSelect`, `Upload` · **Data Display (20)**: `Avatar`, `Badge`, `Calendar`, `Card`, `Carousel`, `Collapse`, `Descriptions`, `Empty`, `Image`, `Listy`, `Popover`, `QRCode`, `Segmented`, `Statistic`, `Table`, `Tag`, `Timeline`, `Tooltip`, `Tour`, `Tree` · **Feedback (11)**: `Alert`, `Drawer`, `Message`, `Modal`, `Notification`, `Popconfirm`, `Progress`, `Result`, `Skeleton`, `Spin`, `Watermark` · **Other (4)**: `Affix`, `App`, `BorderBeam`, `ConfigProvider` |
| **2. Native Desktop Extensions** | `desktop` *(default)* | **16** | `TitleBar`/`WindowFrame`, `ContextMenu`, `CommandPalette`/`Shortcuts`, `FilePicker`/`DropZone`, `VirtualDataGrid` (100k rows), `SplitWorkspace`/`DockPanel`, `FloatingBlock`, `ConfettiCannon`, `PropertyGrid`, `CompareSlider`/`PreviewSlider`, `TimeBar` (multi-track APM/NVR/NLE swimlanes), `Magnifier`/`ScreenshotOverlay`, `Ribbon`, `Mermaid` (17 diagrams / 16 themes), `Markdown` (`BlockChrome` / GFM / LaTeX), `BlocklyWorkspace` (9 categories / 45 blocks, `Zelos`/`Geras`/`Thrasos`, 4-lang codegen, IoT runtime), plus unified `AntIcon` extended catalog (`382` brand/AI + `37` extended stroke) |
| **3. Signal &amp; GPU DSP Suite** | `signal` *(default)* | **8** | `Signal &amp; DSP Lab` flagship, `PlotCanvas` (dual-Y, Log10, box-zoom, slope cursors), `AudioWaveform` (1M samples, Loop `[A,B]`, Cue, Minimap, dB ruler), `Oscilloscope` (Math/Trigger/Auto-Meas/`XY` Lissajous), `SpectrumAnalyzer` (Radix-2 FFT, dBFS, Peak-Hold, THD/SNR), `Spectrogram` (STFT, 5 colormaps), `LogicAnalyzer` (8/16-ch `SPI`/`I2C`/`UART` bubbles &amp; Hex bus), `BodePlot` (`GM`/`PM`) / `EyeDiagram` / `ConstellationPlot` |
| **4. AI &amp; Chat Workbench** | `ai` *(default)* | **8** | `AI Workbench` flagship + 11+ primitives across 7 pages: `ChatBubble`/`ChatList`, `ChatComposer`, `ThoughtChain`/`ThinkingPanel`, `WelcomeBanner`/`PromptSuggestions`, `CodeBlock`/`Snippet`, `ActionIcon`/`EditableText`/`SearchBar`/`ModelBadge`/`TokenTag`, `SideNav`/`DraggablePanel` |
| **5. Industrial &amp; SCADA** | `industrial` *(default)* | **10** | `SCADA Dashboard` flagship, `RealtimeTrend`, `DialGauge`/`RadialGauge`/`LevelMeter`/`TankGauge`/`BargraphMeter`/`ThermometerGauge`, `StatusLamp`/`AlarmBanner`, `DigitalReadout`/`SevenSegment`/`RotaryKnob`, `PIDFaceplate`, `ValveActuator`/`PumpMotor`/`PipeFlow`, `CompassHeading`/`AttitudeIndicator`/`Synchroscope`/`AnalogMultimeter`, `BitRegister`, plus continuous physical-travel `SafetySwitch`, `EStopButton`, `CircuitBreaker`, `KnifeSwitch`, `ToggleSwitch`, `SelectorSwitch`, `LinearFader`/`ThrottleLever`, `KeySwitch` |
| **6. Ant Design Charts (GPU)** | `charts` *(default)* | **19** | `Charts Dashboard`, `LineAreaChart`/`Sparkline`, `BarChart`, `PieDonutChart`, `Heatmap` (matrix/calendar), `DualAxesChart`/`WaterfallChart`/`BulletChart`, `RadarChart`/`Scatter`/`Bubble`/`BoxPlot`, `RoseChart`/`FunnelChart`/`LiquidChart` (`0 FPS` static)/`RadialBarChart`, `TreemapChart`/`SankeyChart`, `StockChart`/`CandlestickChart`, `ViolinChart`/`HistogramChart`, `BidirectionalBarChart`/`MixChart`/`TinyProgress`/`TinyRing`, `GaugeChart`/`VennChart`, `WordCloudChart`/`CirclePackingChart`, `SunburstChart`/`ChordChart`, `RelationGraph` (`OrganizationChart` 4-way `TB`/`BT`/`LR`/`RL` + `-`/`+N` collapse pills, `MindMap`, `FlowDirectionGraph`), `IndentedTree`/`FishboneGraph`/`DendrogramGraph`, `NetworkGraph`, offline `ChoroplethMap`/`GeoScatterMap` (Natural Earth 110m World &amp; Albers China 34 provinces + SCS inset), plus shared `plot_kit` &amp; `graph_chrome` |
| **7. Developer Workbench (IDE)** | `devtools` *(default)* | **9** | 5-Zone `SplitWorkspace` `Dev Workbench` flagship (Activity Bar, multi-tab Breadcrumb, Status Bar), `DiffViewer` (syntax, hatched spacers, Stage/Revert), `LogViewer` (100k virtual, regex/case, JSON drawer), `JsonTree`/`ObjectInspector`, `KeyValueEditor` (Table↔Bulk `.env`, presets, cURL), `KanbanBoard` (pointer DnD, drawer, filters), `FileTree` (vector icons, CRUD), `TerminalPanel` (ANSI, `0 FPS`), `DiagnosticsPanel` |
| **8. `FlowCanvas`** | `node-graph` *(default)* | **1** | `NodeGraph` / `FlowCanvas` : **8 flagship creative presets** (`AI Agent`, `AI Video Pipeline`, `3D PBR Shader`, `Infinite Whiteboard`, `Game Blueprint`, `120+ Scale Virtualized Graph`, `SCADA Process Flow`, `Nested SubFlow`), **19 pure-vector `Shape` custom `NodeRenderer`s** (`default_custom_node_renderers`, `nodrag`/`nowheel` isolation, `0.25×–2.5×` scaling), **5 edge types** (`Bezier`/`SmoothStep`/`Step`/`Straight`/`Floating` + parallel offsets, waypoints, `EdgeLabelRenderer` pills), **11 deterministic compound-safe auto-layout algorithms** (`GraphLayoutKind`: Layered `LR`/`TB`/`RL`/`BT`, Tidy Tree `LR`/`TB`, `Radial`, `Force-Directed`, `Circular`, `Grid`, `Swimlane`), `FlowController`, `Quick-Add`, `Ctrl+F` search &amp; jump, DAG Trace Runner (`compute_dag_waves`), Space/middle-mouse pan, Focus Canvas mode, `120+` virtualization (`only_render_visible_elements`), Undo/Redo, JSON snapshots, strict `0 FPS` idle |
| **Framework Shell Pages** | *`antd-gallery`* | **3** | `overview`, `changelog`, `desktop` workbench *(71+16+8+8+10+19+9+1 + 3 = **145 routes**)* |
| **Enterprise Patterns** | `pro` | *kit* | `SchemaForm`, `ProToolbar`, `CrudToolbar`, `ProLocale` (`antd-pro-kit`, showcased in `examples/antd-pro`) |

---

## ⚡ Performance & Memory Highlights

Measured headlessly during the **Sprint 14** sign-off in `--profile test-quick` (`[optimized]`) on Windows 11 (i9-12900H, `examples/antd-gallery/tests/perf_bench.rs`). Full methodology, Sprint 8/Sprint 5 baseline deltas, and memory checkpoints are in **[`docs/PERFORMANCE.md`](docs/PERFORMANCE.md)** (which also tracks the `LargeBlueprint120` 124-node / 185-edge virtualization comparison benchmark `bench_08_node_graph_large_blueprint_120_virtualization`):

| Workload | P50 (ms) | P95 (ms) | Notes |
| --- | ---: | ---: | --- |
| **All 137 Routes — Cold / Hot Switch** | 12.578 / 12.722 | 39.873 / 24.645 | Cold P99 **95.711 ms (-1.2%)** vs Sprint 8 (119 routes) |
| **`VirtualDataGrid` 100k / `Listy` 50k scroll** | 3.341 / 0.962 | **6.008 / 1.454** | Strictly `O(visible)` DOM |
| **`LogViewer` 100k scroll / level filter (20×)** | 2.317 / 1.909 | **3.049 / 2.338** | Cached 1-byte/row `LogLevelIndex`, 25 DOM rows; post-regex scroll **0.173 ms P95** |
| **`Dev Workbench` `SplitWorkspace` sash drag (40f)** | 6.750 | **8.062** | `< 49%` of 16.6 ms budget, `0 FPS` idle |
| **Ant Design Charts (`DualAxes`/`Treemap`/`Sankey`/`Stock`/`GeoMap`)** | 0.003–1.077 | **0.003–1.961** | `LineArea` `2.244`, `Heatmap` `3.041`, all `0 FPS` idle |
| **`FlowCanvas` / `NodeGraph` combined (11 nodes, 162f)** | 3.647 | **5.849** | Pan/drag `4.647`, `SubFlow` preset `6.769`, `Shift` multi+`MiniMap` `5.446` |
| **Industrial (`SafetySwitch` / `PIDFaceplate` / `SCADA Dashboard`)** | 0.773–4.799 | **0.928–6.806** | Continuous physical travel + full dashboard `< 41%` of 16.6 ms |
| **Signal &amp; DSP (`FFT 2048` / `STFT` / `Logic` / `BodePlot`)** | 0.002–0.871 | **0.002–1.423** | **2048-pt Radix-2 FFT `67.9 µs` P50**, `SPI/I2C/UART` decode `2 µs` |
| **3-Round Memory &amp; `WidgetStore` GC (137×3 + 20 toggles)** | — | — | `Non-idle static pages == 0`; store peak flat `542 -> 6`; R1→R3 **`+20.25 MiB`** |

---

## ✨ Key Features

| Dimension | Implementation Details |
| --- | --- |
| **1:1 Official Spec & 618 Unified Icons** | Complete Ant Design v6 3-tier Design Token system (`SeedToken` → `MapToken` → `AliasToken` + `ResolvedComponentTokens`) verified against `@ant-design/colors`, plus **618 unified `AntIcon` vector icons**: **199** official synced `1024×1024` Ant Design icons (`163` Outlined + `36` Filled/TwoTone), **382** vendored brand/AI/LLM/auth/messaging icons (`find_model_icon` / `find_provider_icon`), and **37** extended stroke icons (`STROKE_*`). |
| **Zero-DOM Native GPU Rendering & Cross-Platform Builds** | Direct GPU rendering via Rune across **DirectX 12 / Metal / Vulkan / WebGPU (`wasm32`)** with **single-codebase cross-platform compilation** (desktop + browser via `DesktopHost`, `rune::time`, 3-platform release CI, and automated GitHub Pages Web deployment), workspace-wide `#![forbid(unsafe_code)]`, `unused_must_use = "deny"`, zero production `thread_local!`, strict `0 FPS` idle, and prewarmed WGSL shaders (`antd_rune::builtin_shaders()`) with `UiCtx::shader_status` CPU/Shape fallback. |
| **Genuine Interaction, Desktop UX & Responsive Layout** | Frameless Rune-native `TitleBar`/`WindowFrame` chrome, 4 `DensityProfile`s (`Standard`/`Compact`/`DesktopCompact`/`IdeDense`), lazy bilingual `AntLocale` (`en-US`/`zh-CN`) + `CustomLocale`, OS-level topmost `Notification` desktop overlays, keyboard-only focus rings (`.keyboard_focus_only()`), 1:1 zero-drift pointer drag (`Splitter` / `Slider` / `ColorPicker`), diffused `Button` / `Switch` wave ripples, two-way smooth `Anchor` scroll, and automatic `Drawer` navigation below `768px`. |
| **Automated Web vs Rune Parity** | Includes [`tools/parity`](tools/parity/pyproject.toml) for Playwright vs Rune visual/structural checks, [`tools/dev_watch.ps1`](tools/dev_watch.ps1) for side-by-side hot reload, and [`tools/capture_readme_snaps.py`](tools/capture_readme_snaps.py) for headless DX12 snapshot generation. |

---

## 🖼️ Live App Previews

All previews below are rendered directly on Windows DX12 via headless `--snap` (not Web screenshots):

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/showcase/overview-light.png">
        <img src="docs/assets/showcase/overview-light.png" alt="Component Overview - Light Mode" width="100%" />
      </a><br />
      <strong>Component Overview · Light Theme</strong><br />
      <sub>142 component pages across 8 groups, 1:1 top navigation bar, and instant search filtering (<code>antd-gallery --scene overview</code>)</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/showcase/overview-dark.png">
        <img src="docs/assets/showcase/overview-dark.png" alt="Component Overview - Dark Mode" width="100%" />
      </a><br />
      <strong>Component Overview · Dark Theme</strong><br />
      <sub>Algorithmic dark palette steps and automatic semantic surface derivation (<code>antd-gallery --scene dark</code>)</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/showcase/spec-introduce.png">
        <img src="docs/assets/showcase/spec-introduce.png" alt="Design Specs & Live Token Playground" width="100%" />
      </a><br />
      <strong>Design Specs &amp; Live Token Playground</strong><br />
      <sub>5 Design Spec sections + interactive primary color, border radius, and size lab (<code>antd-gallery --scene spec</code>)</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/showcase/overview-mobile.png">
        <img src="docs/assets/showcase/overview-mobile.png" alt="Responsive Mobile View 480x820" width="100%" />
      </a><br />
      <strong>Responsive Mobile Layout (480×820)</strong><br />
      <sub>Collapses side navigation into a Drawer below 768px with adaptive card grid reflow</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/showcase/pro-dashboard.png">
        <img src="docs/assets/showcase/pro-dashboard.png" alt="Ant Design Pro Dashboard" width="100%" />
      </a><br />
      <strong>Ant Design Pro · Monitoring Dashboard</strong><br />
      <sub>Collapsible <code>#001529</code> dark sider, KPI statistic cards, timeline, and calendar (<code>antd-pro --scene dashboard</code>)</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/showcase/pro-table.png">
        <img src="docs/assets/showcase/pro-table.png" alt="Ant Design Pro Work Orders Table" width="100%" />
      </a><br />
      <strong>Ant Design Pro · Work Orders Table</strong><br />
      <sub>Column sorting, row selection, status tags, Popconfirm, and Drawer/Modal integration (<code>antd-pro --scene table</code>)</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/showcase/desktop-workbench.png">
        <img src="docs/assets/showcase/desktop-workbench.png" alt="Native Desktop Workbench" width="100%" />
      </a><br />
      <strong>Native Desktop Workbench</strong><br />
      <sub>Integrated <code>WindowFrame</code> + <code>SplitWorkspace</code> + 10k <code>VirtualDataGrid</code> + <code>ContextMenu</code> + <code>CommandPalette</code> and 16 suite cards (<code>antd-gallery --scene desktop</code>)</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/showcase/data-grid-finance.png">
        <img src="docs/assets/showcase/data-grid-finance.png" alt="VirtualDataGrid Live Finance Dashboard" width="100%" />
      </a><br />
      <strong>VirtualDataGrid · Live Finance Dashboard</strong><br />
      <sub>Dark high-density dashboard with 24-bar sparklines, directional delta flash pills, editable quantities, grouping, and 0 FPS idle when paused (<code>antd-gallery --scene desktop-data-grid-finance</code>)</sub>
    </td>
  </tr>
</table>

---

## 🚀 Native Desktop Pillars Showcase

All 56 curated captures below showcase the 7 flagship native desktop pillars rendered directly on Windows DX12 via headless `--snap` (strict `0 FPS` idle by default):

### BlocklyWorkspace — Visual Block Programming (2)

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/blockly-ide.png">
        <img src="docs/assets/pillars/blockly-ide.png" alt="BlocklyWorkspace IDE Workbench" width="100%" />
      </a><br />
      <strong>BlocklyWorkspace · Visual Block IDE</strong><br />
      <sub>9 categories / 45 blocks, shadow auto-replace/restore, Mutator, 4-language live codegen (Python/JS/Rust/Lua), virtual GPIO/PWM/Sensor step interpreter, and JSON round-trip (<code>--scene blockly-workspace-dark --demo blockly-workspace/blk-ide-workbench</code>)</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/blockly-renderer-styles.png">
        <img src="docs/assets/pillars/blockly-renderer-styles.png" alt="BlocklyWorkspace Official Renderer Styles" width="100%" />
      </a><br />
      <strong>Official Renderer Styles · Zelos / Geras / Thrasos</strong><br />
      <sub>Live switching among rounded Scratch 3 (<code>Zelos</code>), classic beveled puzzle lug (<code>Geras</code>), and crisp flat geometry (<code>Thrasos</code>) with zoom-scaled fields &amp; mutators (<code>--scene blockly-workspace --demo blockly-workspace/blk-renderer-styles</code>)</sub>
    </td>
  </tr>
</table>

### NodeGraph / FlowCanvas (6)

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/node-graph-video.png">
        <img src="docs/assets/pillars/node-graph-video.png" alt="FlowCanvas AI Video Pipeline Preset" width="100%" />
      </a><br />
      <strong>AI Video Pipeline · Custom Vector Nodes</strong><br />
      <sub>Rule-of-thirds storyboard, interactive steppers, camera path, audio waveform, and filmstrip nodes with <code>nodrag</code>/<code>nowheel</code> isolation (<code>--scene node-graph-video-dark</code>)</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/node-graph-3d.png">
        <img src="docs/assets/pillars/node-graph-3d.png" alt="FlowCanvas 3D PBR Shader Preset" width="100%" />
      </a><br />
      <strong>3D Procedural Modeling &amp; PBR Shader</strong><br />
      <sub>Isometric wireframes, procedural noise heightfield, CSG Venn boolean, and live-shaded BSDF sphere &amp; swatches (<code>--scene node-graph-3d-dark</code>)</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/node-graph-whiteboard.png">
        <img src="docs/assets/pillars/node-graph-whiteboard.png" alt="FlowCanvas Infinite Whiteboard Preset" width="100%" />
      </a><br />
      <strong>Infinite Whiteboard · Floating Edges</strong><br />
      <sub>Dynamic border-to-border <code>Floating</code> edges, color-swatched sticky notes, checkable task list, and Markdown doc card (<code>--scene node-graph-whiteboard</code>)</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/node-graph-subflow.png">
        <img src="docs/assets/pillars/node-graph-subflow.png" alt="FlowCanvas Nested SubFlow Preset" width="100%" />
      </a><br />
      <strong>Nested SubFlow Containers</strong><br />
      <sub>Multi-level collapsible group containers with <code>NodeExtent::Parent</code> constraints, MiniMap, Inspector, and JSON snapshot (<code>--scene node-graph-subflow-dark</code>)</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/node-graph-blueprint.png">
        <img src="docs/assets/pillars/node-graph-blueprint.png" alt="FlowCanvas Game Logic Blueprint Preset" width="100%" />
      </a><br />
      <strong>Game Logic Blueprint · Macro Group</strong><br />
      <sub>Typed Exec/data wires, collapsible Combat Logic macro container, interactive threshold slider, and parallel feedback edges (<code>--scene node-graph-blueprint-dark</code>)</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/node-graph-120.png">
        <img src="docs/assets/pillars/node-graph-120.png" alt="FlowCanvas 120+ Scale Virtualized Blueprint" width="100%" />
      </a><br />
      <strong>120+ Scale Virtualized Blueprint</strong><br />
      <sub>124 nodes / 185 edges / 4 nested groups with automatic viewport culling (<code>34 / 124</code> visible), live stats chip, and <code>Ctrl+F</code> node jump (<code>--scene node-graph-120-dark</code>)</sub>
    </td>
  </tr>
</table>

### Ant Design Charts — GPU Plots, Graphs & Maps (24)

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-dashboard.png">
        <img src="docs/assets/pillars/charts-dashboard.png" alt="Charts Dashboard" width="100%" />
      </a><br />
      <strong>Charts Dashboard · Flagship BI Suite</strong><br />
      <sub>Sparklines, <code>RingProgress</code>, stacked <code>LineAreaChart</code> with <code>ChartSlider</code>, <code>PieDonutChart</code> spider labels, <code>BarChart</code>, and <code>Heatmap</code> (<code>--scene chart-dashboard-dark</code>)</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-stock.png">
        <img src="docs/assets/pillars/charts-stock.png" alt="Stock Candlestick Chart" width="100%" />
      </a><br />
      <strong>Stock / Candlestick Chart</strong><br />
      <sub>OHLC bodies, MA5/MA10 moving averages, volume sub-chart, and linked <code>ChartSlider</code> zoom (<code>--scene chart-stock-dark</code>)</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-relation.png">
        <img src="docs/assets/pillars/charts-relation.png" alt="RelationGraph Org Chart" width="100%" />
      </a><br />
      <strong>RelationGraph · Org / MindMap / Flow</strong><br />
      <sub>3-mode graph viewer with 4-way <code>TB/BT/LR/RL</code>, <code>-/+N</code> collapse pills, and shared <code>graph_chrome</code> SVG toolbar, inline search, minimap &amp; detail card (<code>--scene chart-relation-graph-dark</code>)</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-geo-map.png">
        <img src="docs/assets/pillars/charts-geo-map.png" alt="Offline World Choropleth Map" width="100%" />
      </a><br />
      <strong>Offline Vector ChoroplethMap</strong><br />
      <sub>Embedded Natural Earth 110m World &amp; Albers China 34 provinces + SCS inset, 3-layer cached rendering, 16&times;8 spatial hit testing, projections, color ramps &amp; collision-free labels (<code>--scene chart-geo-map-dark</code>)</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-geo-scatter.png">
        <img src="docs/assets/pillars/charts-geo-scatter.png" alt="GeoScatterMap Global Hub Fly-Lines" width="100%" />
      </a><br />
      <strong>GeoScatterMap · Global Fly-Lines</strong><br />
      <sub>Reuses the 3-layer offline basemap with curved Bezier fly-lines, scaled city bubbles, collision-free labels, and optional pulse rings at <code>0 FPS</code> static idle (<code>--demo chart-geo-map/chart-geo-scatter-demo</code>)</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-flow-dir.png">
        <img src="docs/assets/pillars/charts-flow-dir.png" alt="FlowDirectionGraph KPI Cards" width="100%" />
      </a><br />
      <strong>FlowDirectionGraph · KPI &amp; Chain Highlight</strong><br />
      <sub>Multi-metric business cards with primary value, YoY badge, and inline progress bar plus full upstream + downstream chain highlight on hover (<code>--demo chart-relation-graph/chart-flow-dir-demo</code>)</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-treemap.png">
        <img src="docs/assets/pillars/charts-treemap.png" alt="TreemapChart Drilldown" width="100%" />
      </a><br />
      <strong>TreemapChart · Squarified Drilldown</strong><br />
      <sub>Pure-Rust squarified hierarchy layout with click-to-drilldown groups and breadcrumb return (<code>--demo chart-treemap-sankey/chart-treemap-demo</code>)</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-sankey.png">
        <img src="docs/assets/pillars/charts-sankey.png" alt="SankeyChart Flow Ribbons" width="100%" />
      </a><br />
      <strong>SankeyChart · Flow Ribbons</strong><br />
      <sub>Cubic Bezier flow ribbons with Left/Justify/Right alignment, click-to-lock, and In/Out/Net tooltip breakdown (<code>--demo chart-treemap-sankey/chart-sankey-demo</code>)</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-liquid.png">
        <img src="docs/assets/pillars/charts-liquid.png" alt="LiquidChart Static 0-FPS Gauge" width="100%" />
      </a><br />
      <strong>LiquidChart · WGSL Wave Gauge</strong><br />
      <sub>Dual sine-wave progress gauge supporting circle/diamond/rounded-rect masks and strict static <code>0 FPS</code> default (<code>--demo chart-rose-funnel-liquid/chart-liquid-demo</code>)</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-radar.png">
        <img src="docs/assets/pillars/charts-radar.png" alt="RadarChart Multi-Axis" width="100%" />
      </a><br />
      <strong>RadarChart · Polygon &amp; Circle Grid</strong><br />
      <sub>Multi-series spider chart with Polygon/Circle grid toggle, interactive legend focus, and polar vertex tooltips (<code>--demo chart-radar-scatter-box/chart-radar-demo</code>)</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-violin.png">
        <img src="docs/assets/pillars/charts-violin.png" alt="ViolinChart KDE Distribution" width="100%" />
      </a><br />
      <strong>ViolinChart · KDE &amp; Embedded IQR</strong><br />
      <sub>Silverman-bandwidth Gaussian KDE lobes with inner quartile box, SLO reference annotation, XY crosshair capsules, and solo legend isolation (<code>--demo chart-violin-histogram/chart-violin-demo</code>)</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-histogram.png">
        <img src="docs/assets/pillars/charts-histogram.png" alt="HistogramChart Auto-Binning" width="100%" />
      </a><br />
      <strong>HistogramChart · Auto-Binning &amp; KDE</strong><br />
      <sub>Sturges / Freedman-Diaconis binning, frequency/density toggle, collision-free top labels, smooth KDE fit curve, and SLA threshold line (<code>--demo chart-violin-histogram/chart-histogram-fd</code>)</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-bidirectional-bar.png">
        <img src="docs/assets/pillars/charts-bidirectional-bar.png" alt="BidirectionalBarChart" width="100%" />
      </a><br />
      <strong>BidirectionalBarChart · Cohort Compare</strong><br />
      <sub>Shared symmetric scale back-to-back bars with Horizontal/Vertical toggle, solo legend, element selection, and delta/ratio tooltips (<code>--demo chart-bidirectional-mix/chart-bibar-demo</code>)</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-mix.png">
        <img src="docs/assets/pillars/charts-mix.png" alt="MixChart Composite Dashboard" width="100%" />
      </a><br />
      <strong>MixChart · Multi-View &amp; Tiny Suite</strong><br />
      <sub>Composes <code>LineAreaChart</code>, <code>BarChart</code>, <code>RingProgress</code>, and <code>TinyProgress</code> across Grid/Row/Column/MasterDetail layouts with maximize &amp; Esc restore (<code>--demo chart-bidirectional-mix/chart-mix-demo</code>)</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-gauge.png">
        <img src="docs/assets/pillars/charts-gauge.png" alt="GaugeChart Standard and Meter" width="100%" />
      </a><br />
      <strong>GaugeChart · Standard &amp; Meter</strong><br />
      <sub>True 1:1 circular 240&deg; arc with range bands, radial ticks, tapered needle, concentric pivot hub, and Standard/Meter/pointer toggles (<code>--demo chart-gauge-venn/chart-gauge-demo</code>)</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-venn.png">
        <img src="docs/assets/pillars/charts-venn.png" alt="VennChart 3-Set Intersection" width="100%" />
      </a><br />
      <strong>VennChart · 2/3-Set Overlap</strong><br />
      <sub>Area-informed circle layout highlighting pairwise and triple lenses with Jaccard %, legend filtering, and Esc selection clear (<code>--demo chart-gauge-venn/chart-venn-3-demo</code>)</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-wordcloud.png">
        <img src="docs/assets/pillars/charts-wordcloud.png" alt="WordCloudChart CJK and Latin Spiral" width="100%" />
      </a><br />
      <strong>WordCloudChart · CJK / Latin Spiral</strong><br />
      <sub>Deterministic Archimedean spiral with AABB collision rejection aware of CJK vs Latin widths and Horizontal/Orthogonal rotation toggle (<code>--demo chart-wordcloud-packing/chart-wordcloud-demo</code>)</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-circle-packing.png">
        <img src="docs/assets/pillars/charts-circle-packing.png" alt="CirclePackingChart Recursive Drilldown" width="100%" />
      </a><br />
      <strong>CirclePackingChart · Nested Drilldown</strong><br />
      <sub>Pure-Rust recursive front-chain circle packing rendered as 1:1 true circles with click-to-drilldown, breadcrumbs, and Esc return (<code>--demo chart-wordcloud-packing/chart-circle-packing-demo</code>)</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-sunburst.png">
        <img src="docs/assets/pillars/charts-sunburst.png" alt="SunburstChart Multi-Ring Drilldown" width="100%" />
      </a><br />
      <strong>SunburstChart · Multi-Ring Drilldown</strong><br />
      <sub>True 1:1 concentric rings with branch-inherited depth shading, ancestor-to-descendant hover highlight, and center/breadcrumb/Esc return (<code>--demo chart-sunburst-chord/chart-sunburst-demo</code>)</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-chord.png">
        <img src="docs/assets/pillars/charts-chord.png" alt="ChordChart Directed Flow Ribbons" width="100%" />
      </a><br />
      <strong>ChordChart · Directed Flow Ribbons</strong><br />
      <sub>Directional target-end insets with self-loops, hover dimming, click-to-lock nodes/ribbons, and Out/In/Net flow breakdown tooltips (<code>--demo chart-sunburst-chord/chart-chord-directed-demo</code>)</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-indented-tree.png">
        <img src="docs/assets/pillars/charts-indented-tree.png" alt="IndentedTree LR/RL/H" width="100%" />
      </a><br />
      <strong>IndentedTree · LR / RL / H</strong><br />
      <sub>Structured hierarchy tree with direction toggle, ancestor highlight, expand/collapse all, <code>+N</code> badges, search jump, and live minimap (<code>--demo chart-tree-graphs/chart-indented-tree-demo</code>)</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-fishbone.png">
        <img src="docs/assets/pillars/charts-fishbone.png" alt="FishboneGraph Ishikawa RCA" width="100%" />
      </a><br />
      <strong>FishboneGraph · Ishikawa RCA</strong><br />
      <sub>Root-cause diagram highlighting exact causal paths from leaf/sub-cause through parent rib and spine to the Fish Head (<code>--demo chart-tree-graphs/chart-fishbone-demo</code>)</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-dendrogram.png">
        <img src="docs/assets/pillars/charts-dendrogram.png" alt="DendrogramGraph Ruler and Radial" width="100%" />
      </a><br />
      <strong>DendrogramGraph · Ruler &amp; Radial</strong><br />
      <sub>Aligned leaf cluster tree with linear distance ruler (Horizontal/Vertical) or 1:1 concentric Radial rings and full lineage highlight (<code>--demo chart-tree-graphs/chart-dendrogram-demo</code>)</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/charts-network-graph.png">
        <img src="docs/assets/pillars/charts-network-graph.png" alt="NetworkGraph Force and Tarjan Bridges" width="100%" />
      </a><br />
      <strong>NetworkGraph · Force &amp; Bridges</strong><br />
      <sub>Force/Circular/Radial topology with live node dragging (Escape rollback), 1-hop/2-hop neighborhood highlight, parallel curved edges, and dashed Tarjan bridge edges (<code>--demo chart-network-graph/chart-network-demo</code>)</sub>
    </td>
  </tr>
</table>

### Developer Workbench — 5-Zone Native IDE (6)

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/devtools-workbench.png">
        <img src="docs/assets/pillars/devtools-workbench.png" alt="5-Zone Native IDE Dev Workbench" width="100%" />
      </a><br />
      <strong>Dev Workbench · 5-Zone <code>SplitWorkspace</code> IDE</strong><br />
      <sub>Activity Bar, vector-icon <code>FileTree</code>, multi-tab Breadcrumb <code>DiffViewer</code>, ANSI <code>TerminalPanel</code>, 100k <code>LogViewer</code>, and Status Bar (<code>--scene dev-workbench-dark</code>)</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/devtools-diff-viewer.png">
        <img src="docs/assets/pillars/devtools-diff-viewer.png" alt="Split DiffViewer" width="100%" />
      </a><br />
      <strong>DiffViewer · Syntax &amp; Hunk Staging</strong><br />
      <sub>Split/Unified code diff with syntax highlighting, hatched filler spacers, inline token highlights, and Stage/Revert controls (<code>--scene dev-diff-viewer-dark</code>)</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/devtools-kanban.png">
        <img src="docs/assets/pillars/devtools-kanban.png" alt="KanbanBoard with Card Drawer" width="100%" />
      </a><br />
      <strong>KanbanBoard · DnD &amp; Detail Drawer</strong><br />
      <sub>Cross-column pointer drag-and-drop, WIP limit warnings, filter bar, collapsible lanes, and card edit drawer (<code>--scene dev-kanban-drawer-dark</code>)</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/devtools-log-viewer.png">
        <img src="docs/assets/pillars/devtools-log-viewer.png" alt="100k Virtual LogViewer" width="100%" />
      </a><br />
      <strong>LogViewer · 100k Virtual Rows</strong><br />
      <sub><code>O(visible)</code> 100,000-row virtual scroll (22 DOM rows), 1-byte/row level index pills, regex/case search, and JSON detail drawer (<code>--scene dev-log-viewer-dark</code>)</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/devtools-json-tree.png">
        <img src="docs/assets/pillars/devtools-json-tree.png" alt="JsonTree Object Inspector" width="100%" />
      </a><br />
      <strong>JsonTree · Inline Edit &amp; Raw Toggle</strong><br />
      <sub>Vertical indent guides, depth presets (<code>D1</code>/<code>D2</code>/<code>D3</code>/All), search highlights, inline primitive editing, and Tree &harr; Raw JSON toggle (<code>--scene dev-json-tree-dark</code>)</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/devtools-kv-editor.png">
        <img src="docs/assets/pillars/devtools-kv-editor.png" alt="KeyValueEditor .env Sync" width="100%" />
      </a><br />
      <strong>KeyValueEditor · Table &harr; Bulk <code>.env</code></strong><br />
      <sub>Duplicate-key detection, secret mask toggle, row reorder, presets (Rust/LLM/SCADA), and <code>.env</code>/JSON/cURL export preview (<code>--scene dev-kv-editor-dark</code>)</sub>
    </td>
  </tr>
</table>

### Industrial & SCADA — Physical-Travel Switches & Telemetry (6)

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/industrial-scada.png">
        <img src="docs/assets/pillars/industrial-scada.png" alt="SCADA Dashboard" width="100%" />
      </a><br />
      <strong>SCADA Dashboard · Process Console</strong><br />
      <sub><code>AlarmBanner</code>, <code>SevenSegment</code> readouts, <code>RealtimeTrend</code>, ISA-101 <code>PIDFaceplate</code>, P&amp;ID mimics, <code>TankGauge</code>, and 4× RGSS gauges (<code>--scene ind-scada-dashboard-dark</code>)</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/industrial-switches.png">
        <img src="docs/assets/pillars/industrial-switches.png" alt="Mechanical Switches and Physical Travel" width="100%" />
      </a><br />
      <strong>Mechanical Switches &amp; Physical Travel</strong><br />
      <sub>Continuous-travel <code>SafetySwitch</code> (&ge;65% guard latch), twist-reset <code>EStopButton</code> (&ge;55&deg;), <code>CircuitBreaker</code>, <code>ToggleSwitch</code>, <code>LinearFader</code>, and <code>KeySwitch</code> (<code>--scene ind-mechanical-switches-dark</code>)</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/industrial-pid-faceplate.png">
        <img src="docs/assets/pillars/industrial-pid-faceplate.png" alt="ISA-101 PIDFaceplate" width="100%" />
      </a><br />
      <strong>PIDFaceplate · ISA-101 Control Loops</strong><br />
      <sub>PV/SP/MV bars, AUTO/MAN/CAS mode switching, Kp/Ki/Kd gain tuning, and opt-in step simulation at <code>0 FPS</code> paused (<code>--demo ind-pid-mimics/ind-pid-faceplate-demo</code>)</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/industrial-compass-adi.png">
        <img src="docs/assets/pillars/industrial-compass-adi.png" alt="CompassHeading and AttitudeIndicator" width="100%" />
      </a><br />
      <strong>CompassHeading &amp; AttitudeIndicator</strong><br />
      <sub>360&deg; rotating heading dial with draggable bug marker paired with clipped pitch/roll ADI horizons (<code>--demo ind-compass-power/ind-compass-adi-demo</code>)</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/industrial-sync-multimeter.png">
        <img src="docs/assets/pillars/industrial-sync-multimeter.png" alt="Synchroscope and AnalogMultimeter" width="100%" />
      </a><br />
      <strong>Synchroscope &amp; AnalogMultimeter</strong><br />
      <sub>Generator phase sync indicator (SLOW &larr; 12 o'clock &rarr; FAST) and anti-parallax mirror-scale multimeter with rotary range knob (<code>--demo ind-compass-power/ind-sync-multimeter-demo</code>)</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/industrial-bit-register.png">
        <img src="docs/assets/pillars/industrial-bit-register.png" alt="PLC BitRegister Matrix" width="100%" />
      </a><br />
      <strong>BitRegister · 8 / 16 / 32-bit PLC IO</strong><br />
      <sub>Read-only DI and interactive DO coil bit matrices with live synchronized HEX / DEC / BIN readouts (<code>--demo ind-safety-io/ind-reg-demo</code>)</sub>
    </td>
  </tr>
</table>

### Signal & GPU DSP Suite (8)

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/signal-dsp-lab.png">
        <img src="docs/assets/pillars/signal-dsp-lab.png" alt="Signal and DSP Lab" width="100%" />
      </a><br />
      <strong>Signal &amp; DSP Lab · 4-in-1 Workbench</strong><br />
      <sub>Unified <code>Oscilloscope</code>, Radix-2 FFT <code>SpectrumAnalyzer</code>, 5-colormap STFT <code>Spectrogram</code>, and <code>LogicAnalyzer</code> at 0-FPS idle (<code>--demo signal-dsp-lab/dsp-lab-flagship</code>)</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/signal-logic-analyzer.png">
        <img src="docs/assets/pillars/signal-logic-analyzer.png" alt="Logic Analyzer Protocol Decoder" width="100%" />
      </a><br />
      <strong>LogicAnalyzer · Protocol Decoding</strong><br />
      <sub>8/16-channel stacked digital traces with pure-Rust <code>SPI</code>/<code>I2C</code>/<code>UART</code> bubbles, parallel <code>BUS Hex</code> track, and edge-snapping T1/T2 cursors (<code>--demo signal-logic-analyzer/la-protocol-decoder</code>)</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/signal-oscilloscope.png">
        <img src="docs/assets/pillars/signal-oscilloscope.png" alt="Oscilloscope Dual Channel with Math" width="100%" />
      </a><br />
      <strong>Oscilloscope · Math, Trigger &amp; Auto-Meas</strong><br />
      <sub>Dual-channel traces with <code>CH1+CH2</code> math waveform, C1/C2 slope cursors, edge trigger handle, and Vpp/Vrms/Freq/Duty bar (<code>--demo signal-oscilloscope/osc-dual-channel</code>)</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/signal-spectrum-fft.png">
        <img src="docs/assets/pillars/signal-spectrum-fft.png" alt="SpectrumAnalyzer Radix-2 FFT" width="100%" />
      </a><br />
      <strong>SpectrumAnalyzer · Radix-2 FFT</strong><br />
      <sub>Pure-Rust 256..2048-pt FFT with 5 window functions, dBFS/Log10 scaling, peak-hold, H1..H5 harmonics, and THD/SNR/RBW chips (<code>--demo signal-spectrum-fft/fft-analyzer-main</code>)</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/signal-spectrogram.png">
        <img src="docs/assets/pillars/signal-spectrogram.png" alt="STFT Spectrogram Waterfall" width="100%" />
      </a><br />
      <strong>Spectrogram · 2D STFT Waterfall</strong><br />
      <sub>GPU <code>Pixels</code> time-frequency heatmap across 5 scientific colormaps (Viridis/Magma/Inferno/Plasma/Turbo) with dB colorbar (<code>--demo signal-spectrogram/sg-main-demo</code>)</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/signal-audio-waveform.png">
        <img src="docs/assets/pillars/signal-audio-waveform.png" alt="AudioWaveform Stereo Editor" width="100%" />
      </a><br />
      <strong>AudioWaveform · 1M-Sample Stereo</strong><br />
      <sub>Peak+RMS stereo envelopes, draggable Loop <code>[A, B]</code> handles, named Cue markers, overview minimap scrub bar, and right dB ruler (<code>--demo signal-audio-waveform/daw-audio-editor</code>)</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/signal-bode-plot.png">
        <img src="docs/assets/pillars/signal-bode-plot.png" alt="BodePlot GM and PM Margins" width="100%" />
      </a><br />
      <strong>BodePlot · Linked Magnitude &amp; Phase</strong><br />
      <sub>Log10 frequency response with automatic gain/phase crossover detection and live GM/PM stability pills (<code>--demo signal-bode-rf/bode-gm-pm-demo</code>)</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/signal-rf-eye-constellation.png">
        <img src="docs/assets/pillars/signal-rf-eye-constellation.png" alt="EyeDiagram and ConstellationPlot" width="100%" />
      </a><br />
      <strong>EyeDiagram &amp; ConstellationPlot</strong><br />
      <sub>2-UI SerDes eye diagram with mask/height/width/jitter telemetry paired with QPSK/16-QAM/64-QAM EVM &amp; SNR plot (<code>--demo signal-bode-rf/rf-eye-constellation-demo</code>)</sub>
    </td>
  </tr>
</table>

### AI & Chat Workbench (4)

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/ai-workbench.png">
        <img src="docs/assets/pillars/ai-workbench.png" alt="AI Chat Workbench" width="100%" />
      </a><br />
      <strong>AI Workbench · Integrated Assistant</strong><br />
      <sub><code>SideNav</code>, <code>SearchBar</code>, <code>ModelBadge</code>, <code>TokenTag</code>, <code>ThoughtChain</code>, <code>CodeBlock</code>, embedded <code>Mermaid</code>, <code>ChatComposer</code>, and <code>DraggablePanel</code> (<code>--scene ai-workbench-dark</code>)</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/ai-chat.png">
        <img src="docs/assets/pillars/ai-chat.png" alt="ChatBubble and ChatList" width="100%" />
      </a><br />
      <strong>ChatBubble &amp; ChatList</strong><br />
      <sub>Multi-role Bubble/Docs layouts with attachment chips, vendored vendor logos, syntax-highlighted <code>CodeBlock</code>, and embedded diagrams (<code>--scene ai-chat</code>)</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/ai-thought-chain.png">
        <img src="docs/assets/pillars/ai-thought-chain.png" alt="ThoughtChain and ThinkingPanel" width="100%" />
      </a><br />
      <strong>ThoughtChain &amp; ThinkingPanel</strong><br />
      <sub>Collapsible reasoning timeline with Pending/Running/Success/Error states, tabular durations, expandable I/O boxes, and <code>0 FPS</code> idle settle (<code>--demo ai-thought-chain/ai-thought-demo</code>)</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/pillars/ai-welcome.png">
        <img src="docs/assets/pillars/ai-welcome.png" alt="WelcomeBanner and PromptSuggestions" width="100%" />
      </a><br />
      <strong>WelcomeBanner &amp; PromptSuggestions</strong><br />
      <sub>Empty-state brand header, quick-action buttons, responsive prompt guide cards, and clickable follow-up chips (<code>--demo ai-welcome/ai-welcome-demo</code>)</sub>
    </td>
  </tr>
</table>

---

## 🧩 All 71 Components Showcase

Full coverage across all **7** Ant Design v6 categories and **71** components (click a category below to jump, or click any card image to view full resolution):

| Category | Count | Components |
| --- | :---: | --- |
| [**General**](#general-4) | 4 | `Button`, `FloatButton`, `Icon`, `Typography` |
| [**Layout**](#layout-7) | 7 | `Divider`, `Flex`, `Grid`, `Layout`, `Masonry`, `Space`, `Splitter` |
| [**Navigation**](#navigation-7) | 7 | `Anchor`, `Breadcrumb`, `Dropdown`, `Menu`, `Pagination`, `Steps`, `Tabs` |
| [**Data Entry**](#data-entry-18) | 18 | `AutoComplete`, `Cascader`, `Checkbox`, `ColorPicker`, `DatePicker`, `Form`, `Input`, `InputNumber`, `Mentions`, `Radio`, `Rate`, `Select`, `Slider`, `Switch`, `TimePicker`, `Transfer`, `TreeSelect`, `Upload` |
| [**Data Display**](#data-display-20) | 20 | `Avatar`, `Badge`, `Calendar`, `Card`, `Carousel`, `Collapse`, `Descriptions`, `Empty`, `Image`, `Listy`, `Popover`, `QRCode`, `Segmented`, `Statistic`, `Table`, `Tag`, `Timeline`, `Tooltip`, `Tour`, `Tree` |
| [**Feedback**](#feedback-11) | 11 | `Alert`, `Drawer`, `Message`, `Modal`, `Notification`, `Popconfirm`, `Progress`, `Result`, `Skeleton`, `Spin`, `Watermark` |
| [**Other**](#other-4) | 4 | `Affix`, `App`, `BorderBeam`, `ConfigProvider` |
| [**Desktop Native**](#-desktop-native-suites-16) *(Tier-2)* | 16 | `TitleBar` / `WindowFrame`, `ContextMenu`, `CommandPalette` / `Shortcuts`, `FilePicker` / `DropZone`, `VirtualDataGrid`, `SplitWorkspace` / `DockPanel`, `FloatingBlock`, `ConfettiCannon`, `PropertyGrid`, `CompareSlider` / `PreviewSlider`, `TimeBar`, `Magnifier` / `ScreenshotOverlay`, `Ribbon`, `Mermaid`, `Markdown`, `BlocklyWorkspace` |

<details>
<summary><strong>Click to expand all 71 Tier-1 Component DX12 Snapshots (General · Layout · Navigation · Data Entry · Data Display · Feedback · Other)</strong></summary>

### General (4)

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/button.png">
        <img src="docs/assets/components/button.png" alt="Button" width="100%" />
      </a><br />
      <strong>Button</strong> · <code>ButtonGroup</code><br />
      <sub>Trigger immediate actions with solid, outlined, dashed, filled, text, link, and gradient variants plus wave ripples.</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/float-button.png">
        <img src="docs/assets/components/float-button.png" alt="FloatButton" width="100%" />
      </a><br />
      <strong>FloatButton</strong> · <code>FloatButtonGroup</code><br />
      <sub>Floating global quick-action buttons pinned to the corner of the viewport.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/icon.png">
        <img src="docs/assets/components/icon.png" alt="Icon" width="100%" />
      </a><br />
      <strong>Icon</strong> · <code>AntIcon</code><br />
      <sub>Semantic vector icons synced from official Ant Design SVG paths and rasterized directly on the GPU.</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/typography.png">
        <img src="docs/assets/components/typography.png" alt="Typography" width="100%" />
      </a><br />
      <strong>Typography</strong> · <code>Title · Text · Paragraph · Link</code><br />
      <sub>Basic text writing including headings, paragraphs, code/mark formatting, and copyable text.</sub>
    </td>
  </tr>
</table>

### Layout (7)

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/divider.png">
        <img src="docs/assets/components/divider.png" alt="Divider" width="100%" />
      </a><br />
      <strong>Divider</strong><br />
      <sub>A divider line separating different content sections horizontally or vertically.</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/flex.png">
        <img src="docs/assets/components/flex.png" alt="Flex" width="100%" />
      </a><br />
      <strong>Flex</strong><br />
      <sub>Flexible box layout container for aligning and distributing child elements.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/grid.png">
        <img src="docs/assets/components/grid.png" alt="Grid" width="100%" />
      </a><br />
      <strong>Grid</strong> · <code>Row · Col</code><br />
      <sub>24-column responsive grid system built with Row and Col.</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/layout.png">
        <img src="docs/assets/components/layout.png" alt="Layout" width="100%" />
      </a><br />
      <strong>Layout</strong> · <code>Header · Sider · Content · Footer</code><br />
      <sub>Handling the overall page structure with Header, Sider, Content, and Footer.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/masonry.png">
        <img src="docs/assets/components/masonry.png" alt="Masonry" width="100%" />
      </a><br />
      <strong>Masonry</strong><br />
      <sub>Multi-column masonry layout that balances cards of uneven heights into the shortest column.</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/space.png">
        <img src="docs/assets/components/space.png" alt="Space" width="100%" />
      </a><br />
      <strong>Space</strong> · <code>SpaceCompact</code><br />
      <sub>Set consistent spacing between components, including Space.Compact joined controls.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/splitter.png">
        <img src="docs/assets/components/splitter.png" alt="Splitter" width="100%" />
      </a><br />
      <strong>Splitter</strong><br />
      <sub>Split workspace panes horizontally or vertically with 1:1 zero-drift drag resizing and collapsibles.</sub>
    </td>
    <td width="50%"></td>
  </tr>
</table>

### Navigation (7)

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/anchor.png">
        <img src="docs/assets/components/anchor.png" alt="Anchor" width="100%" />
      </a><br />
      <strong>Anchor</strong><br />
      <sub>Hyperlinks to scroll smoothly to specific page sections with two-way scroll spy synchronization.</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/breadcrumb.png">
        <img src="docs/assets/components/breadcrumb.png" alt="Breadcrumb" width="100%" />
      </a><br />
      <strong>Breadcrumb</strong><br />
      <sub>Displays the current location within a system hierarchy and allows navigating back up.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/dropdown.png">
        <img src="docs/assets/components/dropdown.png" alt="Dropdown" width="100%" />
      </a><br />
      <strong>Dropdown</strong> · <code>DropdownButton</code><br />
      <sub>A popup command list supporting hover and click triggers, submenus, and DropdownButton.</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/menu.png">
        <img src="docs/assets/components/menu.png" alt="Menu" width="100%" />
      </a><br />
      <strong>Menu</strong><br />
      <sub>Versatile inline, vertical, horizontal, and collapsed navigation menu with light/dark themes.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/pagination.png">
        <img src="docs/assets/components/pagination.png" alt="Pagination" width="100%" />
      </a><br />
      <strong>Pagination</strong><br />
      <sub>Split long lists across pages with page size selector and quick jumper support.</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/steps.png">
        <img src="docs/assets/components/steps.png" alt="Steps" width="100%" />
      </a><br />
      <strong>Steps</strong><br />
      <sub>Navigation bar that guides users step by step through a multi-stage workflow.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/tabs.png">
        <img src="docs/assets/components/tabs.png" alt="Tabs" width="100%" />
      </a><br />
      <strong>Tabs</strong><br />
      <sub>Line and card tab views with animated active ink bar and closable/editable tabs.</sub>
    </td>
    <td width="50%"></td>
  </tr>
</table>

### Data Entry (18)

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/auto-complete.png">
        <img src="docs/assets/components/auto-complete.png" alt="AutoComplete" width="100%" />
      </a><br />
      <strong>AutoComplete</strong><br />
      <sub>Autocomplete suggestions dropdown attached directly to text input.</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/cascader.png">
        <img src="docs/assets/components/cascader.png" alt="Cascader" width="100%" />
      </a><br />
      <strong>Cascader</strong><br />
      <sub>Cascade selection box for drilling down multi-level hierarchical datasets.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/checkbox.png">
        <img src="docs/assets/components/checkbox.png" alt="Checkbox" width="100%" />
      </a><br />
      <strong>Checkbox</strong> · <code>CheckboxGroup</code><br />
      <sub>Multi-selection control supporting indeterminate states and CheckboxGroup layouts.</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/color-picker.png">
        <img src="docs/assets/components/color-picker.png" alt="ColorPicker" width="100%" />
      </a><br />
      <strong>ColorPicker</strong><br />
      <sub>HSV saturation/value palette, hue/alpha sliders, preset swatches, and hex input.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/date-picker.png">
        <img src="docs/assets/components/date-picker.png" alt="DatePicker" width="100%" />
      </a><br />
      <strong>DatePicker</strong> · <code>RangePicker</code><br />
      <sub>Select or input single dates and date ranges via anchored calendar popups.</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/form.png">
        <img src="docs/assets/components/form.png" alt="Form" width="100%" />
      </a><br />
      <strong>Form</strong> · <code>FormItem</code><br />
      <sub>High-performance form layout supporting horizontal/vertical/inline modes, required marks, and validation feedback.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/input.png">
        <img src="docs/assets/components/input.png" alt="Input" width="100%" />
      </a><br />
      <strong>Input</strong> · <code>SearchInput · PasswordInput · TextArea · OtpInput</code><br />
      <sub>Fundamental text entry controls including Search, Password toggle, TextArea, allow-clear, and OTP boxes.</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/input-number.png">
        <img src="docs/assets/components/input-number.png" alt="InputNumber" width="100%" />
      </a><br />
      <strong>InputNumber</strong><br />
      <sub>Enter numeric values within bounds using mouse steppers or keyboard input.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/mentions.png">
        <img src="docs/assets/components/mentions.png" alt="Mentions" width="100%" />
      </a><br />
      <strong>Mentions</strong><br />
      <sub>Mention people or tags inline with an @-triggered suggestion popup.</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/radio.png">
        <img src="docs/assets/components/radio.png" alt="Radio" width="100%" />
      </a><br />
      <strong>Radio</strong> · <code>RadioGroup · RadioButton</code><br />
      <sub>Select a single state from multiple options, including Radio.Button groups.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/rate.png">
        <img src="docs/assets/components/rate.png" alt="Rate" width="100%" />
      </a><br />
      <strong>Rate</strong><br />
      <sub>Star rating component with hover preview and full/half-star (<code>allow_half</code>) selection.</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/select.png">
        <img src="docs/assets/components/select.png" alt="Select" width="100%" />
      </a><br />
      <strong>Select</strong><br />
      <sub>Dropdown selector supporting single select, multiple tags, search filtering, and allow-clear.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/slider.png">
        <img src="docs/assets/components/slider.png" alt="Slider" width="100%" />
      </a><br />
      <strong>Slider</strong><br />
      <sub>Drag-based slider input for single values and dual-handle ranges.</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/switch.png">
        <img src="docs/assets/components/switch.png" alt="Switch" width="100%" />
      </a><br />
      <strong>Switch</strong><br />
      <sub>Toggle between two states with smooth handle animation and wave feedback.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/time-picker.png">
        <img src="docs/assets/components/time-picker.png" alt="TimePicker" width="100%" />
      </a><br />
      <strong>TimePicker</strong><br />
      <sub>Three-column hour, minute, and second selector panel for entering time values.</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/transfer.png">
        <img src="docs/assets/components/transfer.png" alt="Transfer" width="100%" />
      </a><br />
      <strong>Transfer</strong><br />
      <sub>Double-column shuttle box for moving items between source and target lists.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/tree-select.png">
        <img src="docs/assets/components/tree-select.png" alt="TreeSelect" width="100%" />
      </a><br />
      <strong>TreeSelect</strong><br />
      <sub>Tree-structured dropdown selection control.</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/upload.png">
        <img src="docs/assets/components/upload.png" alt="Upload" width="100%" />
      </a><br />
      <strong>Upload</strong><br />
      <sub>File selection and drag-and-drop (Dragger) upload interface with file list statuses.</sub>
    </td>
  </tr>
</table>

### Data Display (20)

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/avatar.png">
        <img src="docs/assets/components/avatar.png" alt="Avatar" width="100%" />
      </a><br />
      <strong>Avatar</strong> · <code>AvatarGroup</code><br />
      <sub>Represent users or objects with characters, icons, shapes, and stacked AvatarGroup.</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/badge.png">
        <img src="docs/assets/components/badge.png" alt="Badge" width="100%" />
      </a><br />
      <strong>Badge</strong> · <code>BadgeRibbon</code><br />
      <sub>Small numerical badges, status dots, and corner ribbons (Badge.Ribbon).</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/calendar.png">
        <img src="docs/assets/components/calendar.png" alt="Calendar" width="100%" />
      </a><br />
      <strong>Calendar</strong><br />
      <sub>Container for displaying and selecting dates in a full or card calendar grid.</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/card.png">
        <img src="docs/assets/components/card.png" alt="Card" width="100%" />
      </a><br />
      <strong>Card</strong> · <code>CardMeta</code><br />
      <sub>Flexible content container with header, extras, actions, loading skeleton, and CardMeta.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/carousel.png">
        <img src="docs/assets/components/carousel.png" alt="Carousel" width="100%" />
      </a><br />
      <strong>Carousel</strong><br />
      <sub>Slideshow carousel with smooth horizontal transitions and dot navigation.</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/collapse.png">
        <img src="docs/assets/components/collapse.png" alt="Collapse" width="100%" />
      </a><br />
      <strong>Collapse</strong><br />
      <sub>Expandable and collapsible accordion panels for grouping dense content.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/descriptions.png">
        <img src="docs/assets/components/descriptions.png" alt="Descriptions" width="100%" />
      </a><br />
      <strong>Descriptions</strong><br />
      <sub>Display multiple read-only label-value fields in structured bordered or plain grids.</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/empty.png">
        <img src="docs/assets/components/empty.png" alt="Empty" width="100%" />
      </a><br />
      <strong>Empty</strong><br />
      <sub>Vector empty-state placeholder illustration with customizable descriptions and actions.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/image.png">
        <img src="docs/assets/components/image.png" alt="Image" width="100%" />
      </a><br />
      <strong>Image</strong> · <code>AntImage</code><br />
      <sub>Previewable image frame with lightbox modal, zoom, and rotation controls (AntImage).</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/listy.png">
        <img src="docs/assets/components/listy.png" alt="Listy" width="100%" />
      </a><br />
      <strong>Listy</strong> · <code>v6.6.0</code><br />
      <sub>High-performance list supporting non-virtual/virtual scrolling, sticky groups, horizontal scroll, drag reorder, and imperative <code>scrollTo</code>.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/popover.png">
        <img src="docs/assets/components/popover.png" alt="Popover" width="100%" />
      </a><br />
      <strong>Popover</strong><br />
      <sub>Floating card anchored to a trigger element on click or hover.</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/qrcode.png">
        <img src="docs/assets/components/qrcode.png" alt="QRCode" width="100%" />
      </a><br />
      <strong>QRCode</strong> · <code>QrCode</code><br />
      <sub>Pure Rust ISO/IEC 18004 QR encoder rendered cleanly onto a vector canvas.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/segmented.png">
        <img src="docs/assets/components/segmented.png" alt="Segmented" width="100%" />
      </a><br />
      <strong>Segmented</strong><br />
      <sub>Segmented pill switcher for toggling between mutually exclusive options.</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/statistic.png">
        <img src="docs/assets/components/statistic.png" alt="Statistic" width="100%" />
      </a><br />
      <strong>Statistic</strong> · <code>Countdown</code><br />
      <sub>Display KPI metrics, prefixes/suffixes, and live Countdown timers.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/table.png">
        <img src="docs/assets/components/table.png" alt="Table" width="100%" />
      </a><br />
      <strong>Table</strong><br />
      <sub>Structured data table with sorting, row selection checkboxes, custom cell rendering, and pagination.</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/tag.png">
        <img src="docs/assets/components/tag.png" alt="Tag" width="100%" />
      </a><br />
      <strong>Tag</strong> · <code>CheckableTag</code><br />
      <sub>Compact tags for categorizing and markup, with 13 presets, semantic statuses, and CheckableTag.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/timeline.png">
        <img src="docs/assets/components/timeline.png" alt="Timeline" width="100%" />
      </a><br />
      <strong>Timeline</strong><br />
      <sub>Vertical timeline displaying chronological events, custom dots, and labels.</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/tooltip.png">
        <img src="docs/assets/components/tooltip.png" alt="Tooltip" width="100%" />
      </a><br />
      <strong>Tooltip</strong><br />
      <sub>Lightweight text popup tip anchored dynamically around the target control.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/tour.png">
        <img src="docs/assets/components/tour.png" alt="Tour" width="100%" />
      </a><br />
      <strong>Tour</strong><br />
      <sub>Guided step-by-step product spotlight popup for onboarding users.</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/tree.png">
        <img src="docs/assets/components/tree.png" alt="Tree" width="100%" />
      </a><br />
      <strong>Tree</strong><br />
      <sub>Hierarchical tree view with expand/collapse chevrons and tri-state cascading checkboxes.</sub>
    </td>
  </tr>
</table>

### Feedback (11)

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/alert.png">
        <img src="docs/assets/components/alert.png" alt="Alert" width="100%" />
      </a><br />
      <strong>Alert</strong><br />
      <sub>Alert banners for displaying info, success, warning, and error notices inline.</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/drawer.png">
        <img src="docs/assets/components/drawer.png" alt="Drawer" width="100%" />
      </a><br />
      <strong>Drawer</strong><br />
      <sub>Slide-over overlay panel anchored to screen edges with backdrop scrim.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/message.png">
        <img src="docs/assets/components/message.png" alt="Message" width="100%" />
      </a><br />
      <strong>Message</strong> · <code>MessageState</code><br />
      <sub>Global lightweight toast feedback messages centered at the top of the viewport.</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/modal.png">
        <img src="docs/assets/components/modal.png" alt="Modal" width="100%" />
      </a><br />
      <strong>Modal</strong><br />
      <sub>Modal dialog mounted in <code>OverlayLayer::modals</code> with focus trapping and focus return.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/notification.png">
        <img src="docs/assets/components/notification.png" alt="Notification" width="100%" />
      </a><br />
      <strong>Notification</strong> · <code>NotificationState</code><br />
      <sub>Global notification cards with OS-level topmost desktop overlays, clipped Canvas containers, multi-window routing, Fatal/Ask modes, timestamps, and stack ordering.</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/popconfirm.png">
        <img src="docs/assets/components/popconfirm.png" alt="Popconfirm" width="100%" />
      </a><br />
      <strong>Popconfirm</strong><br />
      <sub>Compact confirmation bubble anchored to the trigger action before destructive changes.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/progress.png">
        <img src="docs/assets/components/progress.png" alt="Progress" width="100%" />
      </a><br />
      <strong>Progress</strong><br />
      <sub>Display operation progress in Line, Circle, Dashboard, and Steps modes.</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/result.png">
        <img src="docs/assets/components/result.png" alt="Result" width="100%" />
      </a><br />
      <strong>Result</strong> · <code>ResultView</code><br />
      <sub>Present outcomes for Success, Info, Warning, Error, 403, 404, and 500 states.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/skeleton.png">
        <img src="docs/assets/components/skeleton.png" alt="Skeleton" width="100%" />
      </a><br />
      <strong>Skeleton</strong><br />
      <sub>Placeholder shimmer skeleton frames while asynchronous content loads.</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/spin.png">
        <img src="docs/assets/components/spin.png" alt="Spin" width="100%" />
      </a><br />
      <strong>Spin</strong><br />
      <sub>Classic 4-dot Ant Design spinner and nested container loading overlay.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/watermark.png">
        <img src="docs/assets/components/watermark.png" alt="Watermark" width="100%" />
      </a><br />
      <strong>Watermark</strong><br />
      <sub>Tiled text/image protection watermark layer over any container.</sub>
    </td>
    <td width="50%"></td>
  </tr>
</table>

### Other (4)

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/affix.png">
        <img src="docs/assets/components/affix.png" alt="Affix" width="100%" />
      </a><br />
      <strong>Affix</strong><br />
      <sub>Pin navigation bars or action toolbars inside the visible viewport on scroll.</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/app.png">
        <img src="docs/assets/components/app.png" alt="App" width="100%" />
      </a><br />
      <strong>App</strong> · <code>AntApp · OverlayLayer · AppFeedback</code><br />
      <sub>Root surface container providing theme background and 4-tier OverlayLayer compositing.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/components/border-beam.png">
        <img src="docs/assets/components/border-beam.png" alt="BorderBeam" width="100%" />
      </a><br />
      <strong>BorderBeam</strong> · <code>v6.4.0</code><br />
      <sub>Decorative GPU-animated border highlight beam supporting hover-only 0-FPS idle, custom gradients, size, line width, and irregular radii.</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/components/config-provider.png">
        <img src="docs/assets/components/config-provider.png" alt="ConfigProvider" width="100%" />
      </a><br />
      <strong>ConfigProvider</strong><br />
      <sub>Uniform global configuration for Seed tokens, algorithms, density, and component theming.</sub>
    </td>
  </tr>
</table>

</details>

---

## 💻 Desktop Native Suites (16)

Tier-2 desktop-first productivity, rich-text, diagram, and GPU effect suites in [`crates/antd-desktop`](crates/antd-desktop/src/lib.rs) (independent of `antd-widgets` and governed under `[tier2-desktop.*]` in `tools/parity/mapping.toml`):

| Suite | Module | Gallery Scene | Core Capabilities |
| --- | --- | --- | --- |
| **TitleBar & WindowFrame** | `window_chrome` | `desktop-window-chrome` | Frameless title bar, sibling drag spacer, Windows/macOS caption styles, focus dimming, and `DesktopHost` actions |
| **ContextMenu** | `context_menu` | `desktop-context-menu` | Pointer-anchored right-click menus, standard edit actions, check/radio groups, cascading submenus, and edge flip |
| **CommandPalette & Shortcuts** | `command_palette`, `shortcuts` | `desktop-command-palette` | Global `Mod+K` launcher with subsequence fuzzy matching, LRU recents, and scoped `ShortcutRegistry` conflict detection |
| **FilePicker & DropZone** | `file_picker` | `desktop-file-picker` | Pure-Rust `DesktopHost` file/directory pickers, `PathInput`, and typed `FileDropZone` with extension/max-count checks |
| **VirtualDataGrid** | `data_grid` | `desktop-data-grid` | O(viewport) 100k-row grid with pinned columns, row grouping/pivot, formulas, undo/redo, sparklines, charts, find, pagination, and CSV/XLSX/PDF/TSV export |
| **SplitWorkspace & DockPanel** | `dock` | `desktop-dock-workspace` | Nested split panes, tabbed dock panels, drag-and-drop tabs, zero-drift sash drags, maximize/restore, and JSON snapshots |
| **FloatingBlock** | `floating_block` | `desktop-floating-block` | Pointer-origin floating feedback badges, `FloatingBlockArea` / `FloatingBlockExt`, diagonal offsets, and `PowerInOut` easing |
| **ConfettiCannon** | `confetti_cannon` | `desktop-confetti-cannon` | 2D ballistic drag, 3D flutter, Square/Circle/Star meshes, fireworks/snow/school-pride emitters, clipped container, and 0-FPS idle settle |
| **PropertyGrid** | `property_grid` | `desktop-property-grid` | Two-column inspector with live search filter, collapsible categories, Escape-rollback column resize, typed/Slot editors, and description pane |
| **Compare & Preview Sliders** | `compare_slider`, `preview_slider` | `desktop-compare-preview-sliders` | Zero-reflow horizontal/vertical `CompareSlider` curtain and hover-isolated `PreviewSlider` with anchored preview popup |
| **TimeBar** | `time_bar` | `desktop-time-bar` | Zoomable/pannable timeline ruler with multi-track APM/NVR/NLE swimlanes, pointer-anchored wheel zoom, clipped semantic hotspots, tabular numerals, and 0-FPS idle |
| **Magnifier & Screenshot** | `magnifier`, `screenshot` | `desktop-magnifier-screenshot` | Pointer-following GPU `Magnifier` loupe with coordinate/HEX HUD and 8-handle modal `ScreenshotOverlay` with clipboard copy |
| **Ribbon Command Bar** | `ribbon` | `desktop-ribbon` | Multi-tab command bar with QAT, large/compact/split/Slot commands, zero-overshoot ink bar, popup collapse, and Alt/F10 KeyTips |
| **Mermaid Diagrams** | `mermaid` | `desktop-mermaid` | 17 pure-Rust `rune-mermaid` diagram types, 16 built-in themes, hover edge highlighting, streaming fence safety, SVG export, and lightbox zoom/pan |
| **Markdown Renderer** | `markdown` | `desktop-markdown` | Rich GFM Markdown with `BlockChrome`, syntax highlighting, tables, alert callouts, LaTeX math, citations, and streaming reveal |
| **BlocklyWorkspace** | `blockly` | `blockly-workspace` | Pure-Rust visual block editor with 9 categories / 45 blocks, shadow auto-replace/restore, Mutator, `Zelos`/`Geras`/`Thrasos` renderers, Blockly v10+ JSON round-trip, 4-language codegen (Python/JS/Rust/Lua), virtual GPIO/PWM/Sensor step interpreter, and focus mode |

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/desktop/window-chrome.png">
        <img src="docs/assets/desktop/window-chrome.png" alt="TitleBar and WindowFrame" width="100%" />
      </a><br />
      <strong>TitleBar &amp; WindowFrame</strong><br />
      <sub>Frameless window chrome with sibling drag spacer, Windows/macOS caption controls, focus dimming, and <code>DesktopHost</code> actions.</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/desktop/context-menu.png">
        <img src="docs/assets/desktop/context-menu.png" alt="ContextMenu" width="100%" />
      </a><br />
      <strong>ContextMenu</strong><br />
      <sub>Pointer-anchored right-click menu with standard edit actions, check/radio groups, cascading submenus, and viewport edge flip.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/desktop/command-palette.png">
        <img src="docs/assets/desktop/command-palette.png" alt="CommandPalette and Shortcuts" width="100%" />
      </a><br />
      <strong>CommandPalette &amp; Shortcuts</strong><br />
      <sub>Global <code>Mod+K</code> fuzzy launcher with LRU recents and hierarchical <code>ShortcutRegistry</code> conflict detection.</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/desktop/file-picker.png">
        <img src="docs/assets/desktop/file-picker.png" alt="FilePicker and DropZone" width="100%" />
      </a><br />
      <strong>FilePicker &amp; DropZone</strong><br />
      <sub>Host-backed file/folder pickers, normalized <code>PathInput</code>, and typed <code>FileDropZone</code> with validation feedback.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/desktop/data-grid.png">
        <img src="docs/assets/desktop/data-grid.png" alt="VirtualDataGrid" width="100%" />
      </a><br />
      <strong>VirtualDataGrid</strong><br />
      <sub>100k-row virtual grid with column pinning, grouping, pivot, formulas, find bar, floating filters, charts, undo/redo, and export.</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/desktop/dock-workspace.png">
        <img src="docs/assets/desktop/dock-workspace.png" alt="SplitWorkspace and DockPanel" width="100%" />
      </a><br />
      <strong>SplitWorkspace &amp; DockPanel</strong><br />
      <sub>Nested split panes and tabbed dock panels with DnD reordering, zero-drift sash drag, maximize/restore, and JSON snapshots.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/desktop/floating-block.png">
        <img src="docs/assets/desktop/floating-block.png" alt="FloatingBlock" width="100%" />
      </a><br />
      <strong>FloatingBlock</strong><br />
      <sub>Pointer-origin floating reaction badges, custom offsets, <code>PowerInOut</code> easing, and <code>FloatingBlockArea</code> wrapper.</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/desktop/confetti-cannon.png">
        <img src="docs/assets/desktop/confetti-cannon.png" alt="ConfettiCannon" width="100%" />
      </a><br />
      <strong>ConfettiCannon</strong><br />
      <sub>Ballistic particle bursts, continuous fireworks/snow/school-pride shows, and clipped <code>ConfettiCannonContainer</code> with 0-FPS settle.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/desktop/property-grid.png">
        <img src="docs/assets/desktop/property-grid.png" alt="PropertyGrid" width="100%" />
      </a><br />
      <strong>PropertyGrid</strong><br />
      <sub>Two-column desktop inspector with live search, collapsible categories, Escape-rollback column resize, and typed/<code>Slot</code> editors.</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/desktop/compare-preview-sliders.png">
        <img src="docs/assets/desktop/compare-preview-sliders.png" alt="Compare and Preview Sliders" width="100%" />
      </a><br />
      <strong>Compare &amp; Preview Sliders</strong><br />
      <sub>Zero-reflow horizontal/vertical <code>CompareSlider</code> curtain and hover-isolated <code>PreviewSlider</code> with live preview popup.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/desktop/time-bar.png">
        <img src="docs/assets/desktop/time-bar.png" alt="TimeBar" width="100%" />
      </a><br />
      <strong>TimeBar</strong><br />
      <sub>Zoomable timeline ruler with multi-track APM/NVR/NLE swimlanes, pointer-anchored wheel zoom, clipped semantic hotspots, tabular timestamps, and pan/scrub controls.</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/desktop/magnifier-screenshot.png">
        <img src="docs/assets/desktop/magnifier-screenshot.png" alt="Magnifier and ScreenshotOverlay" width="100%" />
      </a><br />
      <strong>Magnifier &amp; Screenshot</strong><br />
      <sub>Pointer-following GPU pixel loupe with coordinate/HEX HUD and 8-handle modal region cropper backed by <code>DesktopHost</code> clipboard copy.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/desktop/ribbon.png">
        <img src="docs/assets/desktop/ribbon.png" alt="Ribbon Command Bar" width="100%" />
      </a><br />
      <strong>Ribbon Command Bar</strong><br />
      <sub>Multi-tab command bar with QAT, large/compact/split/<code>Slot</code> controls, sliding ink indicator, popup collapse, and Alt/F10 KeyTips.</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/desktop/mermaid.png">
        <img src="docs/assets/desktop/mermaid.png" alt="Mermaid Diagrams" width="100%" />
      </a><br />
      <strong>Mermaid Diagrams</strong><br />
      <sub>17 pure-Rust <code>rune-mermaid</code> diagram types, 16 built-in themes, hover edge highlighting, streaming fence safety, SVG export, and lightbox preview.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/desktop/markdown.png">
        <img src="docs/assets/desktop/markdown.png" alt="Markdown Renderer" width="100%" />
      </a><br />
      <strong>Markdown Renderer</strong><br />
      <sub>GFM Markdown built on <code>BlockChrome</code> with syntax highlighting, tables, alert callouts, sandboxed LaTeX math, citations, and streaming reveal.</sub>
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/desktop/blockly-workspace.png">
        <img src="docs/assets/desktop/blockly-workspace.png" alt="BlocklyWorkspace" width="100%" />
      </a><br />
      <strong>BlocklyWorkspace</strong><br />
      <sub>Visual block editor with 9 categories / 45 blocks, <code>Zelos</code>/<code>Geras</code>/<code>Thrasos</code> renderers, 4-language codegen, virtual IoT runtime, and focus mode.</sub>
    </td>
  </tr>
</table>

---

## 🎨 Design Tokens and Linear-sRGB Pipeline

1. **Seed Tokens (`SeedToken`)**: `color_primary` (`#1677FF`), `color_success` (`#52C41A`), `color_warning` (`#FAAD14`), `color_error` (`#FF4D4F`), `color_info`, `font_size` (`14.0`), `border_radius` (`6.0`), `control_height` (`32.0`), `size_unit`, and `size_step`.
2. **IEC 61966-2-1 Color & HSV Derivation (`@ant-design/colors`)**: `hex(0xRRGGBB)` and `rgba(r, g, b, a)` convert into WGPU `Rgba8UnormSrgb` linear space via a 256-entry `const fn` LUT; `generate_palette` computes exact 10-step light/dark ramps (`#E6F4FF` .. `#001D66`) in sRGB/HSV space matching CSS output.
3. **Composable Algorithms (`ThemeAlgorithm`)**: freely combine `Default`, `Dark`, and `Compact` via `ConfigProvider`.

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

let ui = UiCtx::new(theme, AntLocale::en_us(), store.clone(), Rc::new(NoopHost));
let body = Button::new("Primary Action")
    .primary()
    .on_press(|st: &mut AppState| st.clicked += 1)
    .build(&ui);

AntApp::new(body).build(&ui)
```

---

## 📦 Workspace Architecture

`antd-rune` is structured as a strictly acyclic 6-crate Cargo workspace DAG (plus 2 desktop example applications) with workspace-enforced `#![forbid(unsafe_code)]`, `unused_must_use = "deny"`, and zero compiler warnings:

```text
antd-tokens       (color math, 3-tier tokens, DensityProfile, CustomToken, AntLocale, CustomLocale)
     │
     ▼
antd-primitives   (UiCtx, OverlayCollector, WidgetStore, DesktopHost, AntApp, core icons, dnd/*, primitives/*, testing/*)
     │
     ├───────────────────┐
     ▼                   ▼
antd-widgets       antd-desktop         (71 standard components + full-icons; 16 desktop + 8 signal/DSP + 8 AI + 10 SCADA + 19 charts + 9 devtools + 1 node-graph)
     │                   │
     └─────────┬─────────┘
               ▼
          antd-pro-kit                  (SchemaForm, ProToolbar, CrudToolbar, ProLocale)
               │
               ▼
           antd-rune                    (modular feature-gated umbrella facade)
```

| Path | Role |
| --- | --- |
| [`crates/antd-tokens`](crates/antd-tokens/src/lib.rs) | Pure-Rust linear-sRGB color pipeline, 3-tier Design Tokens, `DensityProfile`, `CustomToken`, `AntLocale`, and `CustomLocale` |
| [`crates/antd-primitives`](crates/antd-primitives/src/lib.rs) | `UiCtx`, 4-tier `OverlayCollector`, frame-GC `WidgetStore`, pure-Rust `DesktopHost`, `AntApp`, core UI icons, `dnd/*`, `primitives/*` (incl. popup surface/arrow/dismiss & overlay scrollbar), and optional `testing` (`RuneTestHarness`) |
| [`crates/antd-widgets`](crates/antd-widgets/src/lib.rs) | All 71 standard Ant Design v6 components across 7 feature-gated categories + official `1024×1024` SVG icon catalog |
| [`crates/antd-desktop`](crates/antd-desktop/src/lib.rs) | 16 desktop-native suites (incl. `BlocklyWorkspace`) + Signal/Plot, AI Workbench, Industrial SCADA, 19 GPU Charts routes, Dev Workbench (incl. 100k `LogViewer`), `NodeGraph`/`FlowCanvas`, and `DesktopLocale` |
| [`crates/antd-pro-kit`](crates/antd-pro-kit/src/lib.rs) | Enterprise composite builders (`SchemaForm`, `ProToolbar`, `CrudToolbar`) and `ProLocale` |
| [`crates/antd-rune`](crates/antd-rune/src/lib.rs) | Umbrella facade re-exporting enabled workspace layers at crate root and via `antd_rune::prelude::*` |
| [`examples/antd-gallery`](examples/antd-gallery/src/lib.rs) | Interactive gallery &amp; docs site — `Design` (5 spec pages + Token Playground), 142 component pages across 8 groups + 3 framework pages = **145 routes**, and live `CodeBox` + `API` + `Design Token` pages |
| [`examples/antd-pro`](examples/antd-pro/src/lib.rs) | Enterprise console demo — `#001529` dark sider, KPI dashboard, `CrudToolbar` + `SchemaForm` work-orders CRUD, 20k `VirtualDataGrid` + `ProToolbar` + `ContextMenu`, `CommandPalette`, and 3-step release wizard |
| [`docs/PERFORMANCE.md`](docs/PERFORMANCE.md) | Reproducible quantitative performance, memory RSS, `WidgetStore` GC, and `0-FPS` idle report (`examples/antd-gallery/tests/perf_bench.rs`) |
| [`docs/CUSTOM_WIDGET_GUIDE.md`](docs/CUSTOM_WIDGET_GUIDE.md) | Extension authoring guide for building custom widgets on `antd-tokens` + `antd-primitives` with `CustomToken`, `CustomLocale`, and `RuneTestHarness` |
| [`docs/REACT_TO_ANTD_RUNE.md`](docs/REACT_TO_ANTD_RUNE.md) | Migration guide from React `antd` JSX to `antd-rune` Rust builders |
| [`tools/capture_readme_snaps.py`](tools/capture_readme_snaps.py) | Python script to batch-render and optimize the showcase, 71 component, and desktop suite DX12 snapshots |
| [`tools/dev_watch.ps1`](tools/dev_watch.ps1) | Hot-reload watcher across `crates/*/src` and `examples/antd-gallery/src` for side-by-side comparison against official React demos |
| [`tools/parity`](tools/parity/pyproject.toml) | Automated React Web (`Playwright`) vs `antd-rune` pixel and geometry parity gate (see [coverage.md](tools/parity/coverage.md)) |

### Feature Matrix (`antd-rune`)

By default `antd-rune` enables `default = ["widgets-full", "desktop", "ai", "industrial", "charts", "devtools", "node-graph", "signal", "full-icons"]`. `antd-desktop` is linked with `default-features = false`, so lightweight desktop clients can set `default-features = false` on `antd-rune` and compile **only** the suites they opt into (verified with **0 warnings** across every subset):

| Feature | Enables | Notes |
| --- | --- | --- |
| `widgets-full` | `general`, `layout`, `navigation`, `data-entry`, `data-display`, `feedback`, `other` | All 71 standard components from `antd-widgets` |
| `general`, `layout`, `navigation`, `data-entry`, `data-display`, `feedback`, `other`, `tree-transfer` | Granular `antd-widgets` category subsets | Automatically pulls required internal category deps (e.g. `data-entry` enables `general`, `feedback`) |
| `desktop` | `antd-desktop` + `brand-icons` | 16 desktop-native suites (incl. `BlocklyWorkspace`, re-exported at `antd_rune::blockly::*` &amp; `antd_rune::desktop::*`) + `brand-icons` (`382` brand/AI + `37` extended stroke vector icons) + `PlotCanvas`/`AudioWaveform` integration |
| `ai` | `desktop` + `antd-desktop/ai` | Exports `antd_rune::ai::*` (8 gallery pages / 11+ ChatAI &amp; AI Workbench primitives) |
| `industrial` | `desktop` + `antd-desktop/industrial` | Exports `antd_rune::industrial::*` (**10** gallery pages / 20+ SCADA, P&amp;ID mimics, navigation/power meters &amp; continuous physical-travel switch primitives: `RealtimeTrend`, `DialGauge`/`RadialGauge`, `LevelMeter`/`TankGauge`, `BargraphMeter`, `ThermometerGauge`, `PIDFaceplate`, `ValveActuator`/`PumpMotor`/`PipeFlow`, `CompassHeading`/`AttitudeIndicator`/`Synchroscope`/`AnalogMultimeter`, `SafetySwitch`, `EStopButton`, `CircuitBreaker`/`KnifeSwitch`, `ToggleSwitch`, `SelectorSwitch`, `LinearFader`/`ThrottleLever`, `KeySwitch`, `BitRegister`) |
| `charts` | `desktop` + `antd-desktop/charts` | Exports `antd_rune::charts::*` (**19** gallery pages: `LineAreaChart`/`Sparkline`, `BarChart`/`ColumnChart`, `PieDonutChart`, `Heatmap`, `DualAxesChart`, `WaterfallChart`, `BulletChart`, `RadarChart`, `ScatterChart`/`BubbleChart`, `BoxPlot`, `RoseChart`, `FunnelChart`, `LiquidChart`, `RadialBarChart`, `TreemapChart`, `SankeyChart`, `StockChart`/`CandlestickChart`, `ViolinChart`, `HistogramChart`, `BidirectionalBarChart`, `MixChart`, `TinyProgress`, `GaugeChart`, `VennChart`, `WordCloudChart`, `CirclePackingChart`, `SunburstChart`, `ChordChart`, `OrganizationChart`, `MindMap`, `FlowDirectionGraph`, `IndentedTree`, `FishboneGraph`, `DendrogramGraph`, `NetworkGraph`, `ChoroplethMap`/`GeoScatterMap`) |
| `devtools` | `desktop` + `antd-desktop/devtools` | Exports `antd_rune::devtools::*` (**9** gallery pages: 5-zone IDE `Dev Workbench`, `DiffViewer`, 100k `LogViewer`, `JsonTree`/`ObjectInspector`, `KeyValueEditor`, `KanbanBoard`, `FileTree`, `TerminalPanel`/`CommandConsole`, `DiagnosticsPanel`/`ProblemsList`) |
| `node-graph` | `desktop` + `antd-desktop/node-graph` | Exports `antd_rune::node_graph::*` (`NodeGraph`, `FlowCanvas`, `FlowController`, 8 presets, 19 custom `NodeRenderer`s, 11 `GraphLayoutKind` layouts, 5 edge types incl. `Floating`, 120+ virtualization) |
| `signal` | `desktop` + `antd-desktop/signal` | Exports `antd_rune::signal::*` (**8** gallery pages: `Signal &amp; DSP Lab`, `PlotCanvas`, `AudioWaveform`, `Oscilloscope`, `SpectrumAnalyzer`/`FftPlot`, `Spectrogram`/`WaterfallPlot`, `LogicAnalyzer`, `BodePlot`, `EyeDiagram`, `ConstellationPlot`) |
| `pro` | `antd-pro-kit` + `desktop` + core widget domains | `SchemaForm`, `ProToolbar`, `CrudToolbar`, `ProLocale` |
| `full-icons` | Full synced official Ant Design SVG icon catalog (`antd-widgets/full-icons`) | **199** icons (`163` Outlined + `36` Filled/TwoTone); omit to keep only the lightweight built-in core icon statics (`94` in `antd-primitives`) |
| `native-host` | `antd-primitives/native-host` (+ `antd-widgets/native-host` when active) | Opt-in native OS dialog/clipboard adapter flag |
| `testing` | `antd-primitives/testing` (and enabled upper-crate test hooks) | Exposes `RuneTestHarness`, `HeadlessHost`, `run_matrix`, and `ScriptBuilder` |

```toml
# Cargo.toml — pick everything (v1.0.4 default, installed via Git while upstream `rune` is git-pinned)
antd-rune = { git = "https://github.com/GrenAnHao/rune-antd-kit", tag = "v1.0.4" }

# Or opt into a lightweight subset (e.g. Charts + DevTools + NodeGraph)
antd-rune = { git = "https://github.com/GrenAnHao/rune-antd-kit", tag = "v1.0.4", default-features = false, features = ["desktop", "charts", "devtools", "node-graph"] }
```

> **Note on crates.io**: Because the underlying GPU runtime (`rune`) is currently consumed via a pinned Git revision in `Cargo.toml`, add `antd-rune` as a Git dependency (above). crates.io publication will follow once upstream `rune` publishes stable crates.

```rust
use antd_rune::prelude::*;          // Unified access to all enabled suites
use antd_rune::ai::{ChatBubble, ChatComposer, ChatRole, ModelBadge};
use antd_rune::blockly::{BlocklyPreset, BlocklyRendererStyle, BlocklyWorkspace, CodeTarget};
use antd_rune::charts::{CandlestickChart, ChoroplethMap, GaugeChart, LineAreaChart, NetworkGraph, PieDonutChart, RelationGraph, SunburstChart, ViolinChart};
use antd_rune::devtools::{DiagnosticsPanel, DiffViewer, KanbanBoard, LogViewer, TerminalPanel};
use antd_rune::industrial::{DialGauge, EStopButton, PIDFaceplate, SafetySwitch, TankGauge};
use antd_rune::node_graph::{FlowCanvas, FlowController, GraphLayoutKind, NodeGraphPreset};
use antd_rune::signal::{BodePlot, LogicAnalyzer, Oscilloscope, Spectrogram, SpectrumAnalyzer};
```

### Custom Widgets & Headless Testing (`antd-primitives/testing`)

External crates can build fully themed, bilingual (`en-US` / `zh-CN`), keyboard-accessible desktop widgets depending **only** on `antd-tokens` and `antd-primitives` (without pulling in `antd-widgets`, `antd-desktop`, or `antd-rune`), and verify them deterministically with `RuneTestHarness` (`features = ["testing"]`):

- Multi-frame interaction drivers (`press_hold_release`, `drag_and_cancel_with_escape`, `hover_bridge`) and contract assertions (`assert_no_duplicate_keys`, `assert_no_sticky_mouse_focus`, `assert_focus_returned`, `assert_motion_curve_and_zero_fps_idle`, `assert_store_gc_clean`).
- 8-way `run_matrix` (`Light/Dark × Standard/IdeDense × en-US/zh-CN`) and BOM-free `ScriptBuilder` (`--script` / `--strip` DX12 filmstrip debugging).
- See [`docs/CUSTOM_WIDGET_GUIDE.md`](docs/CUSTOM_WIDGET_GUIDE.md) and the black-box contract suite [`crates/antd-primitives/tests/custom_widget_contract.rs`](crates/antd-primitives/tests/custom_widget_contract.rs).

---

## 🚀 Quick Start and Snapshots

```powershell
# 1. Launch the interactive 142-component (145-route) gallery & documentation app
cargo run -p antd-gallery

# 2. Launch the Ant Design Pro enterprise dashboard demo (with ProToolbar, CrudToolbar & SchemaForm)
cargo run -p antd-pro

# 3. Build & preview the Web (WASM / WebGPU) gallery locally
python tools/build_web.py --dev --serve
python tools/build_web.py --release --opt --serve

# 4. Verify modular facade feature subsets (0 warnings) & run workspace tests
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

# 5. Re-render and optimize showcase (8), flagship pillars (56), 71 Tier-1 component, and 16 desktop suite DX12 snapshots
cargo build --profile test-quick -p antd-gallery --features dev-knobs
cargo build --profile test-quick -p antd-pro
uv run --project tools/parity python tools/capture_readme_snaps.py

# 6. Start single-component hot reload side-by-side & run official parity checks
./tools/dev_watch.ps1 -Component menu -OfficialDemo menu/horizontal -Knobs
uv run --project tools/parity parity check
```

---

## 📄 License, Contributing & Acknowledgments

- Released under the [MIT License](LICENSE).
- Contributions, bug reports, and ideas are welcome — see [CONTRIBUTING.md](CONTRIBUTING.md).
- Design language, token system, and component patterns are inspired by [`ant-design`](https://ant.design); native WGPU rendering and interaction runtime are powered by Rune.
- If you find `antd-rune` useful or inspiring, consider giving the repository a **Star** — it helps more Rust, DSP, SCADA, and desktop developers discover the project!
