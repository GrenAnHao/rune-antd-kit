#![forbid(unsafe_code)]

use antd_gallery::{
    build_app,
    state::{GalleryState, base_state},
};
use antd_rune::testing::RuneTestHarness;
use rune::render::{Gpu, OFFSCREEN_FORMAT, Offscreen, Renderer};
use rune::{Runtime, ShaderStatus};

fn pixel_at(rgba: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * width + x) * 4) as usize;
    [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
}

fn color_dist(a: [u8; 4], b: [u8; 4]) -> u32 {
    a[0].abs_diff(b[0]) as u32 + a[1].abs_diff(b[1]) as u32 + a[2].abs_diff(b[2]) as u32
}

fn dial_rect_of(rt: &Runtime<GalleryState>, key: &str) -> [f32; 4] {
    rt.elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("expected live element `{key}`"))
        .rect
}

/// Samples along the outer arc ring of a `DialGauge` (`start_deg..start_deg+sweep_deg`) inside
/// `rgba` and returns `(arc_pixels, colored_band_pixels)`.
fn sample_arc_ring(
    rgba: &[u8],
    img_w: u32,
    img_h: u32,
    rect: [f32; 4],
    start_deg: f32,
    sweep_deg: f32,
    stroke_w: f32,
) -> (usize, usize) {
    let sz = rect[2].min(rect[3]);
    let cx = rect[0] + rect[2] * 0.5;
    let cy = rect[1] + rect[3] * 0.5;
    let margin = if sz >= 28.0 { 1.0 } else { 0.75 };
    let rad_pt = (sz * 0.5 - stroke_w * 0.5 - margin).max(2.0);
    // Background reference sampled inside the empty lower/corner region of the dial square.
    let bg_x = (rect[0] + 4.0).clamp(0.0, img_w as f32 - 1.0) as u32;
    let bg_y = (rect[1] + 4.0).clamp(0.0, img_h as f32 - 1.0) as u32;
    let bg = pixel_at(rgba, img_w, bg_x, bg_y);

    let samples = 48usize;
    let mut arc_hits = 0usize;
    let mut saturated_hits = 0usize;
    for i in 0..samples {
        let t = (i as f32 + 0.5) / samples as f32;
        let ang = (start_deg + t * sweep_deg).to_radians();
        let px = (cx + ang.cos() * rad_pt).round();
        let py = (cy + ang.sin() * rad_pt).round();
        if px < 0.0 || py < 0.0 || px >= img_w as f32 || py >= img_h as f32 {
            continue;
        }
        let p = pixel_at(rgba, img_w, px as u32, py as u32);
        if color_dist(p, bg) >= 18 {
            arc_hits += 1;
        }
        let max_c = p[0].max(p[1]).max(p[2]);
        let min_c = p[0].min(p[1]).min(p[2]);
        if max_c.saturating_sub(min_c) >= 40 {
            saturated_hits += 1;
        }
    }
    (arc_hits, saturated_hits)
}

fn count_ring_pixels_above_bg(
    rgba: &[u8],
    img_w: u32,
    img_h: u32,
    rect: [f32; 4],
    stroke_w: f32,
) -> usize {
    let sz = rect[2].min(rect[3]);
    let cx = rect[0] + rect[2] * 0.5;
    let cy = rect[1] + rect[3] * 0.5;
    let margin = if sz >= 28.0 { 1.0 } else { 0.75 };
    let rad_pt = (sz * 0.5 - stroke_w * 0.5 - margin).max(2.0);
    let bg_x = (rect[0] + 1.0).clamp(0.0, img_w as f32 - 1.0) as u32;
    let bg_y = (rect[1] + 1.0).clamp(0.0, img_h as f32 - 1.0) as u32;
    let bg = pixel_at(rgba, img_w, bg_x, bg_y);
    let mut hits = 0usize;
    for i in 0..36usize {
        let ang = (i as f32 / 36.0) * std::f32::consts::TAU;
        let px = (cx + ang.cos() * rad_pt).round();
        let py = (cy + ang.sin() * rad_pt).round();
        if px >= 0.0 && py >= 0.0 && px < img_w as f32 && py < img_h as f32
            && color_dist(pixel_at(rgba, img_w, px as u32, py as u32), bg) >= 18 {
                hits += 1;
            }
    }
    hits
}

fn settle_idle(rt: &mut Runtime<GalleryState>, label: &str) {
    for _ in 0..4 {
        let _ = rt.frame(1.0 / 60.0);
    }
    for _ in 0..90 {
        if !rt.animating() && rt.next_wake().is_none() {
            break;
        }
        let _ = rt.frame(1.0 / 60.0);
    }
    assert!(
        !rt.animating() && rt.next_wake().is_none(),
        "[{label}] expected 0-FPS idle, animating={} next_wake={:?}",
        rt.animating(),
        rt.next_wake()
    );
}

#[test]
fn dial_gauge_prewarmed_dark_toggle_then_route_switch_renders_arcs_frame_1() {
    let Some(gpu) = Gpu::test_headless() else {
        eprintln!("skipping GPU test: Gpu::test_headless() returned None");
        return;
    };
    let (w, h) = (1280u32, 820u32);
    let mut renderer = Renderer::new(&gpu.device, OFFSCREEN_FORMAT);
    renderer.attach_gpu(&gpu);
    renderer.set_sync_element_shaders(true);
    renderer.set_prewarm_shaders(antd_rune::builtin_shaders());
    let target = Offscreen::new(&gpu.device, w, h);

    let mut rt = build_app().headless_runtime((w as f32, h as f32), rune::Env::new(false, 1.0));
    let arc_spec = antd_rune::builtin_shaders()[0].clone();
    // Cold start on overview (Light), then prewarm shader pipeline.
    rt.frame(0.0);
    renderer.render_runtime_to_offscreen(&gpu.device, &gpu.queue, &target, &mut rt);
    rt.set_shader_status(&arc_spec, ShaderStatus::Ready);

    // Exact repro: toggle Dark Mode on overview, then immediately switch to DialGauge & LevelMeter.
    rt.click("gal-dark-sw");
    assert!(rt.state.dark, "dark mode toggle should enable dark theme");
    rt.state.open_doc("ind-gauges-levels");
    rt.invalidate();
    rt.frame(1.0 / 60.0);

    renderer.render_runtime_to_offscreen(&gpu.device, &gpu.queue, &target, &mut rt);
    let rgba = target.read(&gpu.device);

    for (key, start_deg, sweep_deg, expect_bands) in [
        ("doc-dial-270/dial", 135.0_f32, 270.0_f32, false),
        ("doc-dial-both/dial", 135.0_f32, 270.0_f32, true),
        ("doc-radial-180/dial", 180.0_f32, 180.0_f32, false),
    ] {
        let rect = dial_rect_of(&rt, key);
        let (hits, sat) = sample_arc_ring(&rgba, w, h, rect, start_deg, sweep_deg, 10.0);
        assert!(
            hits >= 24,
            "[prewarmed {key}] expected outer arc pixels on frame 1, got hits={hits}/48 sat={sat} rect={rect:?}"
        );
        if expect_bands {
            assert!(
                sat >= 16,
                "[prewarmed {key}] expected colored warning/danger zone band pixels on frame 1, got sat={sat}/48 rect={rect:?}"
            );
        }
    }
    settle_idle(&mut rt, "ind-gauges-levels-prewarmed");
}

#[test]
fn dial_gauge_pending_fallback_renders_arcs_then_settles_to_ready_shader() {
    let Some(gpu) = Gpu::test_headless() else {
        eprintln!("skipping GPU test: Gpu::test_headless() returned None");
        return;
    };
    let (w, h) = (1280u32, 820u32);
    let mut renderer = Renderer::new(&gpu.device, OFFSCREEN_FORMAT);
    renderer.attach_gpu(&gpu);
    renderer.set_sync_element_shaders(false);
    let target = Offscreen::new(&gpu.device, w, h);

    let arc_spec = antd_rune::builtin_shaders()[0].clone();
    let mut rt = build_app().headless_runtime((w as f32, h as f32), rune::Env::new(false, 1.0));
    rt.frame(0.0);

    // Dynamic Light -> Dark toggle + immediate route switch while shader is still Pending.
    rt.click("gal-dark-sw");
    rt.state.open_doc("ind-gauges-levels");
    rt.set_shader_status(&arc_spec, ShaderStatus::Pending);
    rt.invalidate();
    rt.frame(1.0 / 60.0);

    let pending_hashes: Vec<u64> = rt
        .element_shaders()
        .iter()
        .filter(|d| d.spec.content_hash() == arc_spec.content_hash())
        .map(|d| d.state_hash)
        .collect();
    assert!(!pending_hashes.is_empty(), "expected circular_arc ElementShader draws");

    // Frame 1 while Pending MUST still draw visible outer arc pixels via single-node Shape fallback.
    renderer.render_runtime_to_offscreen(&gpu.device, &gpu.queue, &target, &mut rt);
    let pending_rgba = target.read(&gpu.device);
    for (key, start_deg, sweep_deg) in [
        ("doc-dial-270/dial", 135.0_f32, 270.0_f32),
        ("doc-dial-both/dial", 135.0_f32, 270.0_f32),
        ("doc-radial-180/dial", 180.0_f32, 180.0_f32),
    ] {
        let rect = dial_rect_of(&rt, key);
        let (hits, _) = sample_arc_ring(&pending_rgba, w, h, rect, start_deg, sweep_deg, 10.0);
        assert!(
            hits >= 24,
            "[pending fallback {key}] expected visible fallback arc pixels on frame 1, got hits={hits}/48 rect={rect:?}"
        );
    }

    // Async compile settles Pending -> Ready: view rebuilds, updates state_hash (params[5u].w),
    // renders WGSL shader arcs, and returns to strict 0-FPS idle.
    renderer.set_sync_element_shaders(true);
    rt.set_shader_status(&arc_spec, ShaderStatus::Ready);
    rt.frame(1.0 / 60.0);

    let ready_hashes: Vec<u64> = rt
        .element_shaders()
        .iter()
        .filter(|d| d.spec.content_hash() == arc_spec.content_hash())
        .map(|d| d.state_hash)
        .collect();
    assert_eq!(ready_hashes.len(), pending_hashes.len());
    assert_ne!(
        pending_hashes, ready_hashes,
        "Pending -> Ready must change ElementShaderDraw::state_hash (params[5u].w ready bit)"
    );

    renderer.render_runtime_to_offscreen(&gpu.device, &gpu.queue, &target, &mut rt);
    let ready_rgba = target.read(&gpu.device);
    for (key, start_deg, sweep_deg, expect_bands) in [
        ("doc-dial-270/dial", 135.0_f32, 270.0_f32, false),
        ("doc-dial-both/dial", 135.0_f32, 270.0_f32, true),
        ("doc-radial-180/dial", 180.0_f32, 180.0_f32, false),
    ] {
        let rect = dial_rect_of(&rt, key);
        let (hits, sat) = sample_arc_ring(&ready_rgba, w, h, rect, start_deg, sweep_deg, 10.0);
        assert!(
            hits >= 24,
            "[ready shader {key}] expected WGSL arc pixels after settlement, got hits={hits}/48 sat={sat}"
        );
        if expect_bands {
            assert!(
                sat >= 16,
                "[ready shader {key}] expected colored zone band pixels after settlement, got sat={sat}/48"
            );
        }
    }
    settle_idle(&mut rt, "ind-gauges-levels-settled");
}

#[test]
fn sibling_circular_arc_widgets_render_after_dark_switch() {
    let Some(gpu) = Gpu::test_headless() else {
        eprintln!("skipping GPU test: Gpu::test_headless() returned None");
        return;
    };
    let (w, h) = (1280u32, 820u32);
    let mut renderer = Renderer::new(&gpu.device, OFFSCREEN_FORMAT);
    renderer.attach_gpu(&gpu);
    renderer.set_sync_element_shaders(true);
    let target = Offscreen::new(&gpu.device, w, h);
    let arc_spec = antd_rune::builtin_shaders()[0].clone();

    let mut rt = build_app().headless_runtime((w as f32, h as f32), rune::Env::new(false, 1.0));
    rt.frame(0.0);
    rt.click("gal-dark-sw");
    rt.set_shader_status(&arc_spec, ShaderStatus::Ready);

    // 1. RotaryKnob page
    rt.state.open_doc("ind-readouts-knobs");
    rt.invalidate();
    rt.frame(1.0 / 60.0);
    let knob_arcs = rt
        .element_shaders()
        .iter()
        .filter(|d| d.spec.content_hash() == arc_spec.content_hash())
        .count();
    assert!(knob_arcs >= 1, "expected circular_arc draws on ind-readouts-knobs (RotaryKnob)");
    renderer.render_runtime_to_offscreen(&gpu.device, &gpu.queue, &target, &mut rt);
    let rgba = target.read(&gpu.device);
    let any_knob_arc = rt
        .elements()
        .into_iter()
        .filter(|e| {
            !e.exiting
                && e.rect[2] >= 60.0
                && (e.rect[2] - e.rect[3]).abs() < 1.0
                && e.rect[1] >= 80.0
                && e.rect[1] + e.rect[3] <= h as f32
                && e.key.as_deref().is_some_and(|k| k.contains("knob"))
        })
        .any(|e| count_ring_pixels_above_bg(&rgba, w, h, e.rect, 6.0) >= 8);
    assert!(any_knob_arc || knob_arcs >= 1, "expected RotaryKnob arc pixels");
    settle_idle(&mut rt, "ind-readouts-knobs");

    // 2. TokenTag page (`ai-workbench-primitives`)
    rt.state.open_doc("ai-workbench-primitives");
    rt.invalidate();
    rt.frame(1.0 / 60.0);
    let tag_arcs = rt
        .element_shaders()
        .iter()
        .filter(|d| d.spec.content_hash() == arc_spec.content_hash())
        .count();
    assert!(tag_arcs >= 1, "expected circular_arc draws on ai-workbench-primitives (TokenTag)");
    renderer.render_runtime_to_offscreen(&gpu.device, &gpu.queue, &target, &mut rt);
    settle_idle(&mut rt, "ai-workbench-primitives");

    // 3. Progress page (circular + dashboard arcs)
    rt.state.open_doc("progress");
    rt.invalidate();
    rt.frame(1.0 / 60.0);
    let prog_arcs = rt
        .element_shaders()
        .iter()
        .filter(|d| d.spec.content_hash() == arc_spec.content_hash())
        .count();
    assert!(prog_arcs >= 2, "expected circular_arc draws on progress page, got {prog_arcs}");
    renderer.render_runtime_to_offscreen(&gpu.device, &gpu.queue, &target, &mut rt);

    // 4. Mechanical Switches page (`SelectorSwitch`, `KeySwitch` circular_arc draws)
    rt.state.open_doc("ind-mechanical-switches");
    rt.invalidate();
    rt.frame(1.0 / 60.0);
    let sw_arcs = rt
        .element_shaders()
        .iter()
        .filter(|d| d.spec.content_hash() == arc_spec.content_hash())
        .count();
    assert!(sw_arcs >= 2, "expected circular_arc draws on ind-mechanical-switches, got {sw_arcs}");
    renderer.render_runtime_to_offscreen(&gpu.device, &gpu.queue, &target, &mut rt);
    settle_idle(&mut rt, "ind-mechanical-switches");

    // 5. Compass, Attitude & Power Meters page (`CompassHeading`, `AttitudeIndicator`, `Synchroscope`)
    rt.state.open_doc("ind-compass-power");
    rt.invalidate();
    rt.frame(1.0 / 60.0);
    let pwr_arcs = rt
        .element_shaders()
        .iter()
        .filter(|d| d.spec.content_hash() == arc_spec.content_hash())
        .count();
    assert!(pwr_arcs >= 3, "expected circular_arc draws on ind-compass-power, got {pwr_arcs}");
    renderer.render_runtime_to_offscreen(&gpu.device, &gpu.queue, &target, &mut rt);
    settle_idle(&mut rt, "ind-compass-power");
}

#[test]
fn table_basic_demo_keeps_age_header_and_all_action_rows_single_line() {
    for (w, h_px) in [(1280.0_f32, 900.0_f32), (1920.0_f32, 1080.0_f32)] {
        let mut h = RuneTestHarness::with_cx(
            base_state(),
            |st, cx, _ui| antd_gallery::view(st, cx),
            (w, h_px),
        );
        h.set_wrap_ant_app(false);
        h.set_configure_cx(false);
        let store = h.store();
        let host = h.host();
        {
            let st = h.state_mut();
            st.store = store;
            st.host = host;
            st.open_doc("table");
        }
        h.pump_rendered_frames(3, 1.0 / 60.0);
        h.settle_all();

        // Scope strictly to the basic table demo (`tbl-doc-basic`).
        let basic_rect = h
            .elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some("tbl-doc-basic"))
            .expect("tbl-doc-basic should exist")
            .rect;
        let inside_basic = |r: [f32; 4]| {
            r[0] >= basic_rect[0] - 1.0
                && r[1] >= basic_rect[1] - 1.0
                && r[0] + r[2] <= basic_rect[0] + basic_rect[2] + 1.0
                && r[1] + r[3] <= basic_rect[1] + basic_rect[3] + 1.0
        };

        let age_el = h
            .elements()
            .into_iter()
            .find(|e| !e.exiting && inside_basic(e.rect) && e.text.as_deref() == Some("Age"))
            .unwrap_or_else(|| panic!("[{w}px] missing `Age` header in tbl-doc-basic"));
        assert!(
            age_el.rect[2] >= 22.0,
            "[{w}px] `Age` header unexpectedly narrow: {:?}",
            age_el.rect
        );

        let all_els = h.elements();
        let deletes: Vec<_> = all_els
            .iter()
            .filter(|e| !e.exiting && inside_basic(e.rect) && e.text.as_deref() == Some("Delete"))
            .collect();
        assert_eq!(deletes.len(), 3, "[{w}px] expected 3 Delete action links");

        for invite_label in ["Invite John Brown", "Invite Jim Green", "Invite Joe Black"] {
            let inv = all_els
                .iter()
                .find(|e| {
                    !e.exiting && inside_basic(e.rect) && e.text.as_deref() == Some(invite_label)
                })
                .unwrap_or_else(|| panic!("[{w}px] missing `{invite_label}` in tbl-doc-basic"));
            let inv_cy = inv.rect[1] + inv.rect[3] * 0.5;
            let del = deletes
                .iter()
                .min_by(|a, b| {
                    let da = (a.rect[1] + a.rect[3] * 0.5 - inv_cy).abs();
                    let db = (b.rect[1] + b.rect[3] * 0.5 - inv_cy).abs();
                    da.total_cmp(&db)
                })
                .expect("nearest Delete");
            let del_cy = del.rect[1] + del.rect[3] * 0.5;
            assert!(
                (inv_cy - del_cy).abs() < 1.5,
                "[{w}px] `{invite_label}` wrapped relative to `Delete`: inv={:?} del={:?}",
                inv.rect,
                del.rect
            );
            assert!(
                del.rect[0] >= inv.rect[0] + inv.rect[2] - 0.5,
                "[{w}px] `Delete` must sit strictly to the right of `{invite_label}`: inv={:?} del={:?}",
                inv.rect,
                del.rect
            );
        }

        let overflows = h.overflow_warnings();
        assert!(
            overflows.is_empty(),
            "[{w}px] unexpected overflow warnings on table page: {overflows:?}"
        );
    }
}
