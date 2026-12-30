# Contributing to Ant Design Rune (`antd-rune`)

Thank you for your interest in contributing to **Ant Design Rune**! Whether you are fixing a subtle layout bug, improving WebGPU/WASM behavior, adding a chart or desktop widget, refining translations (`en-US` / `zh-CN`), or reporting an issue, your help is very welcome.

## Development Setup

### Prerequisites
- **Rust** (stable toolchain, Rust 2024 edition)
- For Web (WASM / WebGPU) builds:
  ```bash
  rustup target add wasm32-unknown-unknown
  # Match the wasm-bindgen version in Cargo.lock
  cargo install wasm-bindgen-cli --version 0.2.130 --locked
  ```

### Running the Demos Locally

```bash
# 145-route interactive gallery & docs site
cargo run -p antd-gallery

# Ant Design Pro enterprise dashboard demo
cargo run -p antd-pro

# Web (WASM / WebGPU) gallery local preview
python3 tools/build_web.py --dev --serve
```

## Workspace Architecture & Engineering Rules

`antd-rune` follows a strictly acyclic 6-crate DAG:

```text
antd-tokens -> antd-primitives -> {antd-widgets, antd-desktop} -> antd-pro-kit -> antd-rune
```

Before opening a pull request, please ensure your changes follow these invariants:

1. **100% Safe Rust & Zero Warnings**: `#![forbid(unsafe_code)]`, `unused_must_use = "deny"`, and zero compiler warnings across all targets and feature flags.
2. **No Global Mutable / `thread_local!` Caches**: Persist internal widget state through `UiCtx::store()` (`WidgetStore`) so multiple independent app instances stay isolated.
3. **Strict `0 FPS` Idle**: Static widgets and resting animations must never continuously wake the render loop.
4. **Reuse Primitives**: Prefer `FieldChrome`, `FieldClearButton`, `PopupFrame`, `PopupDismiss`, `MenuRow`, `CheckIndicator`, and `CircularArc` from `crates/antd-primitives/src/primitives/` instead of duplicating chrome or popup logic.
5. **Lazy Bilingual Copy**: Store user-customizable labels as `Option<String>` and resolve defaults lazily from `cx.locale()` inside `.build(cx)`.
6. **Interactive Demos Only**: Every gallery demo should remain genuinely interactive (with uncontrolled fallback state when optional callbacks are omitted).

## Verification Checklist

```bash
# Check default & modular feature subsets (must compile with 0 warnings)
cargo check --workspace --all-targets
cargo check -p antd-rune --no-default-features
cargo check -p antd-rune --all-features
cargo check -p antd-rune --no-default-features --features desktop,charts
cargo check -p antd-rune --no-default-features --features desktop,devtools
cargo check -p antd-rune --no-default-features --features desktop,industrial
cargo check -p antd-rune --no-default-features --features desktop,signal
cargo check -p antd-rune --no-default-features --features desktop,ai
cargo check -p antd-rune --no-default-features --features desktop,node-graph

# Run headless test suite (RuneTestHarness)
cargo test --workspace
```

For building custom external widgets on top of `antd-tokens` + `antd-primitives`, see [`docs/CUSTOM_WIDGET_GUIDE.md`](docs/CUSTOM_WIDGET_GUIDE.md).

## Opening Issues & Pull Requests

- **Bug reports**: Please include your OS, GPU backend (DX12 / Metal / Vulkan / WebGPU / Web CPU fallback), reproduction steps, and screenshots if visual.
- **Feature requests**: Check existing [Issues](https://github.com/GrenAnHao/rune-antd-kit/issues) first and describe the real-world use case.
- **Pull requests**: Keep PRs focused, include headless `RuneTestHarness` tests for interaction changes, and attach before/after screenshots for visual changes.
