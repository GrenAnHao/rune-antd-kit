//! Headless `RuneTestHarness` E2E integration tests for [`BlocklyWorkspace`]
//! (`antd_rune::blockly`).

#![forbid(unsafe_code)]

use antd_rune::blockly::{
    BlockCategory, BlockWorkspace, BlocklyController, BlocklyPreset, BlocklyRendererStyle,
    BlocklyRuntime, BlocklyValue, BlocklyWorkspace, CodeTarget, InspectorTab, MutatorAction,
    RuntimeStatus, block_catalog, block_label_ink, build_block_outline_polygon, find_nearest_snap,
    generate_code, layout_workspace, load_preset,
};
use antd_rune::testing::{MatrixConfig, MatrixLocale, RuneTestHarness, run_matrix_with};
use antd_rune::types::contrast_ratio;
use rune::{Key, col};

#[derive(Clone, Default)]
struct TestAppState {
    preset: BlocklyPreset,
    renderer: BlocklyRendererStyle,
    focus_toggled: usize,
}

fn has_text_containing<S: 'static>(h: &RuneTestHarness<S>, needle: &str) -> bool {
    h.elements()
        .iter()
        .any(|e| !e.exiting && e.text.as_deref().is_some_and(|t| t.contains(needle)))
}

#[test]
fn blockly_8way_matrix_zero_dup_keys_and_zero_fps_idle() {
    let report = run_matrix_with(
        MatrixConfig {
            viewport: (1280.0, 760.0),
            ..MatrixConfig::default()
        },
        |_| TestAppState::default(),
        |st, cx| {
            col().w_full().padding(12.0).child(
                BlocklyWorkspace::new("blk")
                    .preset(st.preset)
                    .renderer_style(st.renderer)
                    .height(620.0)
                    .build(cx),
            )
        },
        |h, variant| {
            let zh = variant.locale == MatrixLocale::ZhCn;
            assert_eq!(antd_rune::locale::is_zh_cn_tag(h.locale().lang_tag()), zh);
            h.assert_no_duplicate_keys();
            h.assert_no_sticky_mouse_focus();
            assert!(
                h.next_wake().is_none(),
                "BlocklyWorkspace must idle at strict 0 FPS in {}",
                variant.id()
            );
            for cat in BlockCategory::ALL {
                let key = format!("blk-cat-{}", cat.id());
                assert!(
                    h.find(&key).is_some(),
                    "missing toolbox category `{key}` in {}",
                    variant.id()
                );
            }
            for k in [
                "blk-act-run",
                "blk-act-step",
                "blk-act-reset",
                "blk-act-cleanup",
                "blk-act-focus",
                "blk-renderer-zelos",
                "blk-renderer-geras",
                "blk-renderer-thrasos",
                "blk-tab-code",
                "blk-tab-run",
                "blk-tab-json",
                "blk-lang-python",
                "blk-lang-js",
                "blk-lang-rust",
                "blk-lang-lua",
            ] {
                assert!(
                    h.find(k).is_some(),
                    "missing stable interactive key `{k}` in {}",
                    variant.id()
                );
            }
        },
    );
    assert_eq!(report.variants.len(), 8);
}

#[test]
fn blockly_all_5_presets_and_3_renderers_geometry_and_contrast() {
    assert!(
        block_catalog().len() >= 45,
        "expected >= 45 block definitions, got {}",
        block_catalog().len()
    );

    for cat in BlockCategory::ALL {
        let fg = block_label_ink(cat.color());
        let cr = contrast_ratio(fg, cat.color());
        assert!(
            cr >= 4.5,
            "category {:?} label ink contrast {cr:.2} < 4.5",
            cat
        );
    }

    for preset in BlocklyPreset::ALL {
        let ws = load_preset(preset, false);
        for style in BlocklyRendererStyle::ALL {
            for dark in [false, true] {
                let layout = layout_workspace(&ws, style, false, dark);
                if preset == BlocklyPreset::EmptyWorkspace {
                    assert_eq!(ws.block_count(), 0);
                    assert!(layout.blocks.is_empty());
                } else {
                    assert!(ws.block_count() > 0, "preset {preset:?} must be non-empty");
                    assert!(!layout.blocks.is_empty());
                    for m in layout.blocks.values() {
                        assert!(m.x.is_finite() && m.y.is_finite());
                        assert!(m.width.is_finite() && m.width > 0.0);
                        assert!(m.height.is_finite() && m.height > 0.0);
                        let poly = build_block_outline_polygon(m, style);
                        assert!(
                            poly.len() >= 3,
                            "degenerate polygon for {} in {style:?}",
                            m.id
                        );
                        for [px, py] in poly {
                            assert!(px.is_finite() && py.is_finite());
                        }
                        assert!((m.border_color.a - 1.0).abs() < 1e-4, "border must stay opaque");
                    }
                }
            }
        }
    }
}

#[test]
fn blockly_interactive_toolbox_flyout_renderer_cleanup_undo_and_tabs() {
    let mut h = RuneTestHarness::new(
        TestAppState::default(),
        |st, cx| {
            col().w_full().padding(12.0).child(
                BlocklyWorkspace::new("blk")
                    .preset(st.preset)
                    .renderer_style(st.renderer)
                    .on_renderer_change::<TestAppState>(|s, r, _| s.renderer = r)
                    .on_focus_toggle::<TestAppState>(|s, _| s.focus_toggled += 1)
                    .height(640.0)
                    .build(cx),
            )
        },
        (1320.0, 760.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    let ctrl = BlocklyController::new(h.store(), "", "blk");
    let before_count = ctrl.workspace_snapshot().expect("workspace snapshot").block_count();

    // Open Hardware category flyout and spawn a block
    h.click_key("blk-cat-hardware");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(ctrl.active_category(), Some(BlockCategory::Hardware));
    assert!(h.find("blk-flyout-hw_set_led").is_some());

    h.click_key("blk-flyout-hw_set_led");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let after_add = ctrl.workspace_snapshot().expect("ws").block_count();
    assert!(after_add > before_count, "clicking flyout item must insert a block");

    // Undo / Redo
    h.click_key("blk-undo");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(ctrl.workspace_snapshot().expect("ws").block_count(), before_count);

    h.click_key("blk-redo");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(ctrl.workspace_snapshot().expect("ws").block_count(), after_add);

    // Switch renderers (Zelos -> Geras -> Thrasos)
    h.click_key("blk-renderer-geras");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().renderer, BlocklyRendererStyle::Geras);
    h.click_key("blk-renderer-thrasos");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().renderer, BlocklyRendererStyle::Thrasos);
    h.click_key("blk-renderer-zelos");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().renderer, BlocklyRendererStyle::Zelos);

    // Clean up & focus toggle
    h.click_key("blk-act-cleanup");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    h.click_key("blk-act-focus");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().focus_toggled, 1);

    // Switch through all 4 codegen languages on Code tab
    h.click_key("blk-lang-js");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(has_text_containing(&h, "hw.gpioWrite"));
    h.click_key("blk-lang-rust");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(has_text_containing(&h, "hw::gpio_write"));
    h.click_key("blk-lang-lua");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(has_text_containing(&h, "hw.gpio_write"));
    h.click_key("blk-lang-python");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(has_text_containing(&h, "gpio.write"));

    // Run tab: Run, Step, Reset
    h.click_key("blk-act-run");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(ctrl.inspector_tab(), InspectorTab::Run);
    assert!(has_text_containing(&h, "GPIO27"));
    h.click_key("blk-act-reset");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    h.click_key("blk-act-step");
    h.pump_rendered_frames(2, 1.0 / 60.0);

    // JSON tab
    h.click_key("blk-tab-json");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(ctrl.inspector_tab(), InspectorTab::Json);
    assert!(has_text_containing(&h, "language_version"));

    // Escape closes active flyout cleanly
    h.press_key(Key::Escape);
    h.pump_rendered_frames(2, 1.0 / 60.0);

    h.assert_no_duplicate_keys();
    h.assert_no_sticky_mouse_focus();
    assert!(h.next_wake().is_none(), "BlocklyWorkspace must stay at 0 FPS idle");
}

#[test]
fn blockly_shadow_replace_restore_mutators_snap_and_json_roundtrip() {
    let mut ws = BlockWorkspace::new();
    let if_id = ws.create_block("controls_if", 40.0, 40.0).expect("controls_if");

    // Mutate controls_if: add else-if and toggle else
    assert!(ws.mutate_block(&if_id, MutatorAction::AddElseIf));
    assert!(ws.mutate_block(&if_id, MutatorAction::ToggleElse));
    assert_eq!(ws.effective_rows(ws.get(&if_id).unwrap()).len(), 5);

    // Shadow block spawns on math_arithmetic input A, gets displaced by real math_number, then restored
    let arith_id = ws.create_block("math_arithmetic", 320.0, 40.0).expect("math_arithmetic");
    let orig_shadow_id = ws
        .shadow_of_input(&arith_id, "A")
        .expect("default shadow on A")
        .id
        .clone();
    let num_id = ws.create_block("math_number", 400.0, 120.0).expect("math_number");
    assert!(ws.connect_value(&arith_id, "A", &num_id));
    assert!(ws.is_connected_real_value(&arith_id, "A"));
    assert_eq!(ws.get(&arith_id).unwrap().value_inputs.get("A").map(String::as_str), Some(num_id.as_str()));

    assert!(ws.detach_block(&num_id));
    assert!(!ws.is_connected_real_value(&arith_id, "A"));
    assert_eq!(
        ws.get(&arith_id).unwrap().value_inputs.get("A").map(String::as_str),
        Some(orig_shadow_id.as_str()),
        "original shadow must be restored when real block detaches"
    );

    // Snap lookup connects compatible statement block below controls_if
    let print_id = ws.create_block("text_print", 40.0, 260.0).expect("text_print");
    let layout = layout_workspace(&ws, BlocklyRendererStyle::Zelos, false, false);
    let if_m = layout.blocks.get(&if_id).unwrap();
    let snap = find_nearest_snap(&ws, &layout, &print_id, [if_m.x, if_m.y + if_m.height + 6.0], 48.0);
    assert!(snap.is_some(), "expected magnetic snap candidate below controls_if");

    // Lossless Blockly v10+ JSON round-trip for every preset
    for preset in BlocklyPreset::ALL {
        let pws = load_preset(preset, false);
        let json = pws.to_json_string().expect("serialize JSON");
        let parsed = BlockWorkspace::from_json_string(&json).expect("deserialize JSON");
        assert_eq!(pws.block_count(), parsed.block_count(), "preset {preset:?} block count mismatch");
        assert_eq!(pws.variables, parsed.variables, "preset {preset:?} variables mismatch");
    }
}

#[test]
fn blockly_4lang_codegen_and_deterministic_runtime_on_all_presets() {
    // 1. All 4 non-empty presets generate non-empty code across Python/JS/Rust/Lua
    for preset in [
        BlocklyPreset::SmartTempController,
        BlocklyPreset::FibonacciAlgorithm,
        BlocklyPreset::FunctionPipeline,
        BlocklyPreset::InteractivePlayground,
    ] {
        let ws = load_preset(preset, false);
        for target in CodeTarget::ALL {
            let code = generate_code(&ws, target);
            assert!(
                code.lines().count() >= 3,
                "preset {preset:?} target {target:?} produced too little code:\n{code}"
            );
        }
    }

    // 2. FibonacciAlgorithm computes [0, 1, 1, 2, 3, 5, 8, 13]
    let fib_ws = load_preset(BlocklyPreset::FibonacciAlgorithm, false);
    let mut rt = BlocklyRuntime::new();
    let res = rt.run_all(&fib_ws);
    assert_eq!(res.status, RuntimeStatus::Completed);
    let expected_seq = BlocklyValue::List(
        [0, 1, 1, 2, 3, 5, 8, 13]
            .into_iter()
            .map(|n| BlocklyValue::Number(n as f64))
            .collect(),
    );
    assert_eq!(rt.variables.get("seq"), Some(&expected_seq));

    // 3. SmartTempController drives GPIO/PWM/LED & telemetry across all 3 branches
    let temp_ws = load_preset(BlocklyPreset::SmartTempController, false);
    rt.set_sensor("TEMP_C", 31.5);
    let res_hi = rt.run_all(&temp_ws);
    assert_eq!(res_hi.status, RuntimeStatus::Completed);
    assert_eq!(rt.hardware.gpio.get("GPIO27"), Some(&true));
    assert_eq!(rt.hardware.pwm.get("GPIO18"), Some(&90.0));
    assert_eq!(
        rt.hardware.leds.get("STATUS_LED"),
        Some(&(true, "#FF4D4F".to_owned()))
    );
    assert!(!rt.hardware.telemetry.is_empty());

    rt.set_sensor("TEMP_C", 25.0);
    assert_eq!(rt.run_all(&temp_ws).status, RuntimeStatus::Completed);
    assert_eq!(rt.hardware.pwm.get("GPIO18"), Some(&45.0));

    rt.set_sensor("TEMP_C", 18.0);
    assert_eq!(rt.run_all(&temp_ws).status, RuntimeStatus::Completed);
    assert_eq!(rt.hardware.gpio.get("GPIO27"), Some(&false));
    assert_eq!(rt.hardware.pwm.get("GPIO18"), Some(&0.0));

    // 4. FunctionPipeline returns clamp_scale(18) == 41
    let fn_ws = load_preset(BlocklyPreset::FunctionPipeline, false);
    assert_eq!(rt.run_all(&fn_ws).status, RuntimeStatus::Completed);
    assert_eq!(rt.variables.get("result"), Some(&BlocklyValue::Number(41.0)));

    // 5. step_one yields active block IDs sequentially
    rt.load(&temp_ws);
    let step1 = rt.step_one(&temp_ws);
    assert!(step1.active_block_id.is_some());
    assert_eq!(step1.steps_executed, 1);

    // 6. Infinite loop stops safely at max_steps = 500
    let mut inf_ws = BlockWorkspace::new();
    let start = inf_ws.create_block("event_when_start", 0.0, 0.0).unwrap();
    let loop_blk = inf_ws.create_block("controls_whileUntil", 0.0, 60.0).unwrap();
    let cond = inf_ws.create_block("logic_boolean", 100.0, 60.0).unwrap();
    let _ = inf_ws.set_field_dropdown(&cond, "BOOL", "TRUE");
    assert!(inf_ws.connect_value(&loop_blk, "BOOL", &cond));
    assert!(inf_ws.connect_next(&start, &loop_blk));
    let mut guard_rt = BlocklyRuntime::new();
    let guard_res = guard_rt.run_all(&inf_ws);
    assert_eq!(guard_res.status, RuntimeStatus::StepLimitReached);
    assert_eq!(guard_res.steps_executed, BlocklyRuntime::DEFAULT_MAX_STEPS);
}
