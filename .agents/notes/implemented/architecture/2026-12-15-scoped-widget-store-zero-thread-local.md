# Agent Note: 实例隔离 WidgetStore（零 thread_local!）与宽限期帧纪元 GC

Status: implemented

## Problem

组件库需要承接大量非受控交互状态（未提供受控属性或回调时的下拉展开态、树节点折叠态、分页/排序态、触发器测宽等）。若将这类状态存放在进程或线程全局的 `thread_local!` 或 `OnceLock<Mutex<...>>` 静态表中，会导致多窗口实例与并发无头测试相互污染，且已卸载控件对应的条目会永久滞留造成内存泄漏。

## Decision

在 `crates/antd-primitives/src/store.rs` 实现窗口实例隔离的 `WidgetStore`（`Rc<RefCell<WidgetStoreInner>>` 轻量单线程句柄），由应用状态 `S` 持有并注入 `UiCtx`；全部工作区 crate 生产源码（`crates/{antd-tokens,antd-primitives,antd-widgets,antd-desktop,antd-pro-kit,antd-rune}/src/`）严禁引入 `thread_local!` 或全局静态组件状态映射表。

- **三维键控与受控权威语义**：内部按 `(Rc<str> scope, String key, TypeId)` 索引存储 `StoreEntry { last_seen_epoch, value: Box<dyn Any> }`，并通过 `scope_intern` 驻留作用域字符串。统一入口 `resolve_state(scope, key, controlled, default_fn)` 在 `controlled` 为 `Some(value)` 时严格以调用方状态为准、不求值 `default_fn` 并静默同步回 store，阻止陈旧非受控状态覆盖受控属性。`get_or_insert_with` 与更新接口在释放 `RefCell` 借用后再执行 `init` 闭包，防止重入读取触发 panic。
- **类型擦除事件写回与静默写入区分**：事件处理器通过克隆 `WidgetStore` 句柄捕获进 `TxHandler::from_erased`，无需感知应用状态泛型 `S` 即可写回当前窗口状态。常规 `set` / `update` / `update_in_place` 会递增 `scope_revs`（供 `scope_revision(prefix)` 驱动 `cx.memo` 缓存失效）；派生读穿缓存与瞬态悬停态使用 `set_silent` / `update_silent` / `update_in_place_silent`，不触发虚假的 memo 重建。
- **宽限期帧纪元 GC 与显式保活**：每次 `AntApp::build` 或 `cx.finish_frame()` 递增 `current_epoch`，清扫所有未保活且 `epoch - last_seen_epoch > grace_epochs`（`DEFAULT_GRACE_EPOCHS = 4`）的条目并修剪 `scope_revs` 与 `scope_intern`。跨帧隐藏但须保活的子树（如 keep-alive 页签、Markdown 的 `__markdown_math` 后台客户端）显式调用 `preserve_scope(prefix)` / `release_scope(prefix)`（前缀匹配 `scope_matches_prefix` 遵守 `/`、`::`、`:`、`.` 等分隔符边界）。

相关机制：[UiCtx 与 cx.memo 重放](../../implemented/architecture/2026-12-15-uictx-overlay-collector-and-memo-replay.md)、[Markdown 后台 LaTeX 客户端保活](../../implemented/architecture/2026-12-26-markdown-segmented-pipeline-and-extensibility.md)。

## Alternatives considered

- **要求所有非受控状态显式声明在业务应用结构体 `S` 中** — 最强论据是状态完全透明集中，无任何内部可变存储。否决原因：包含数十个折叠块、下拉框与树控件的页面（如 `antd-gallery`）会产生大量样板字段，并违背省略可选回调时组件仍需真实可交互的开箱体验。
- **保留 `thread_local!` 静态表并为每个键拼接 `window_id` 前缀** — 最强论据是无需在 `UiCtx` 中携带 `WidgetStore` 句柄。否决原因：静态表难以自动感知窗口销毁，且分散在几十个模块中的全局表无法统一执行帧纪元 GC 与测试间彻底隔离。

## Consequences

- **收益**：多窗口与并发测试完全隔离；受控属性始终覆盖陈旧内部态；卸载组件在 `DEFAULT_GRACE_EPOCHS`（4 帧）后自动回收；静默写入避免热路径缓存或悬停态造成虚假 memo 失效。
- **代价与已知上限**：`WidgetStore` 为单线程 `Rc<RefCell>` 句柄，不可跨线程共享；调用 `preserve_scope` 的子系统须在销毁阶段调用 `release_scope`，否则对应条目会常驻内存；超过 4 帧未挂载且未声明保活的子树会被回收，重新挂载时回到初始默认态。

## Verification

- 单元测试与契约测试：`cargo test --profile test-quick -p antd-primitives --features testing,native-host` — 实测 lib 单测 `104 passed; 0 failed`（含 `store::tests` 的双实例隔离、作用域/类型隔离、受控覆盖与 `thousand_key_unmount_gc_reclamation`）、`tests/custom_widget_contract.rs` `7 passed; 0 failed`（含 `unmounted_widget_store_gc_and_preserve_scope`）、`tests/dnd_kit_contract.rs` `5 passed; 0 failed`（含 `modifiers_and_store_gc_clean_on_unmount`）。
