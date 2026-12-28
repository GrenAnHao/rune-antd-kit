# Agent Note: UiCtx 统一渲染上下文、4 层 OverlayCollector 与 cx.memo 浮层重放

Status: implemented

## Problem

全库 71 个标准组件与桌面组件在构建期间均需访问主题、语言包、实例状态、宿主能力与层级作用域，同时大量弹出组件（`Select`、`Dropdown`、`Tooltip`、`Popover`、`Modal`、`Drawer`、`Notification`、`Message`）在深层子树内发射脱离文档流的浮层。若不同组件各自接收异构参数签名，或直接使用裸 `rune::memo` 缓存含有浮层的子树，会导致调用协议分裂、浮层 z-order 错乱、以及 memo 缓存命中跳过闭包时静默丢失浮层或在 `MemoVerifyMode::STRICT` 下重复发射。

## Decision

1. **统一 `&UiCtx` 构建协议**（`crates/antd-primitives/src/context.rs`）：所有组件统一实现 `pub fn build(self, cx: &UiCtx) -> El`。`UiCtx` 为轻量可克隆单线程句柄，聚合 `Rc<AntTheme>`、`Rc<AntLocale>`、`Rc<RefCell<OverlayCollector>>`、`WidgetStore`、`Rc<dyn DesktopHost>`、`scope: Rc<str>`、`window_key`、`Option<WindowChromeState>` 与 `FieldScope`（继承校验 `status`、单调 `disabled` 与 `size`）。所有派生方法（`with_theme`、`with_locale`、`with_host`、`with_scope`、`with_field_context`、`with_window_chrome`、`with_rune_window`、`without_window_chrome`）共享同一个根 `OverlayCollector`、`WidgetStore` 与 `DesktopHost`，使嵌套控件发射的浮层自动携带最内层主题与语言上下文。
2. **四层浮层收集与排空**（`crates/antd-primitives/src/overlay.rs`、`crates/antd-primitives/src/app_root.rs`）：组件通过 `cx.push_popup`、`cx.push_modal`、`cx.push_notification`、`cx.push_message` 按 `OverlayTier` 发射浮层；`AntApp::new(body).build(&cx)` 按固定升序 z-order（`popups -> modals -> notifications -> messages`）统一排空挂载，主体内容默认施加 `.instant_changes()`，挂载根级粘贴监听器并调用 `cx.finish_frame()` 推进帧纪元 GC。
3. **`cx.memo` 浮层捕获与重放**（`UiCtx::memo`）：包装 `rune::memo`，在闭包执行（未命中或调试严格校验）期间压入 `CaptureGuard`（`OverlayCollector::capture_stack`）并开启 `store.suppress_rev_bumps()`，将当前子树及嵌套 `cx.memo` 发射的 `OverlaySlice` 与 `nested_keys` 静默存入 `WidgetStore`（`MemoOverlayCache`）后向父层发射一次；后续帧缓存命中跳过闭包时，从 `WidgetStore` 重放 `OverlaySlice` 并执行 `touch_nested_memo_entries` 刷新子缓存存活纪元，防止浮层消失或被 GC 误回收。

相关机制：[WidgetStore 实例隔离存储](../../implemented/architecture/2026-12-15-scoped-widget-store-zero-thread-local.md)、[纯 Rust DesktopHost](../../implemented/architecture/2026-12-15-pure-rust-desktop-host-and-native-host-feature.md)、[无边框窗口 WindowChromeState](../../implemented/architecture/2026-12-16-frameless-window-chrome-and-top-inset.md)。

## Alternatives considered

- **使用可变借用 `build(self, cx: &mut UiCtx)` 消除 `RefCell`** — 最强论据是借用关系完全在编译期静态检查，无运行期借用状态开销。否决原因：在 `Card::new().extra(Dropdown::new(...).build(cx)).child(Select::new(...).build(cx)).build(cx)` 等链式表达式及 `Rc<dyn Fn(..., &UiCtx) -> El>` 渲染回调中会产生大量重借用冲突与样板代码。
- **使用线程局部隐式上下文栈（类似 React Context 全局栈）** — 最强论据是组件调用点无需显式传递 `cx` 参数。否决原因：隐式全局栈在并发单元测试与嵌套渲染时脆弱，且违背显式数据流与纯函数视图可追踪原则。
- **允许业务直接使用裸 `rune::memo`，要求调用方手动将浮层提升至 memo 之外** — 最强论据是无需维护 `CaptureFrame` 栈与 `MemoOverlayCache`。否决原因：调用方难以预知深层业务或库组件内部是否发射 Tooltip/Dropdown/Modal，极易静默丢失浮层。

## Consequences

- **收益**：全库保持单一 `.build(cx)` 协议；局部主题、语言与表单状态覆盖可无缝透传至对应浮层；`cx.memo` 在缓存命中与严格校验模式下均保持浮层完整且只发射一次。
- **代价与已知上限**：`UiCtx` 依赖 `Rc<RefCell<...>>`，限定在 UI 单线程使用；若调用方绕过 `cx.memo` 直接使用裸 `rune::memo` 包裹会发射浮层的子树，命中缓存帧仍会丢失浮层；持有 `overlays` 或 `paste_handlers` 的 `RefCell` 借用不可跨越用户闭包，必须在调用子构建器前释放。

## Verification

- 单元测试与契约测试：`cargo test --profile test-quick -p antd-primitives --features testing,native-host` — 实测 lib 单测 `104 passed; 0 failed`（含 `context`、`overlay`、`app_root` 测试）、`tests/custom_widget_contract.rs` `7 passed; 0 failed`、doc-tests `8 passed; 0 failed`。
