use rune::{Shape, Tx, TxHandler, col, el, text};

use super::*;
use antd_primitives::testing::RuneTestHarness;
use antd_primitives::testing::assertions::{
    assert_no_duplicate_keys, assert_no_sticky_mouse_focus,
};
use antd_tokens::theme::ConfigProvider;

#[derive(Default)]
struct ConfettiTestState {
    store: Option<WidgetStore>,
}

fn poll_confetti(s: &mut ConfettiTestState, now: f64, tx: &mut Tx) -> bool {
    s.store
        .as_ref()
        .is_some_and(|st| ConfettiCannon::tick(st, now, tx))
}

#[test]
fn defaults_and_seeded_physics_match_handycontrols_spec() {
    let opts = ConfettiOptions::default();
    assert_eq!(opts.particle_count, 50);
    assert_eq!(opts.angle, 90.0);
    assert_eq!(opts.spread, 45.0);
    assert_eq!(opts.start_velocity, 45.0);
    assert_eq!(opts.decay, 0.9);
    assert_eq!(opts.gravity, 1.0);
    assert_eq!(opts.drift, 0.0);
    assert_eq!(opts.ticks, 200);
    assert_eq!(opts.origin, [0.5, 0.5]);
    assert_eq!(opts.shapes, vec![ConfettiShape::Square, ConfettiShape::Circle]);
    assert_eq!(opts.colors.len(), 7);
    assert_eq!(opts.scalar, 1.0);
    assert!(!opts.flat);

    // Seeded vertical shot (`angle = 90, spread = 0, gravity = 0`) moves strictly upward (-Y).
    let up_opts = ConfettiOptions::new()
        .particle_count(1)
        .angle(90.0)
        .spread(0.0)
        .gravity(0.0)
        .drift(0.0)
        .start_velocity(40.0)
        .origin(0.5, 0.5)
        .seed(42);
    let mut rng_a = ConfettiRng::new(42);
    let mut rng_b = ConfettiRng::new(42);
    let mut p_up = ConfettiParticle::spawn(
        &up_opts,
        0,
        [800.0, 600.0],
        &up_opts.colors,
        &up_opts.shapes,
        &mut rng_a,
    );
    let p_up_clone = ConfettiParticle::spawn(
        &up_opts,
        0,
        [800.0, 600.0],
        &up_opts.colors,
        &up_opts.shapes,
        &mut rng_b,
    );
    assert!((p_up.x - p_up_clone.x).abs() < 1e-6);
    assert!((p_up.velocity - p_up_clone.velocity).abs() < 1e-6);

    let y0 = p_up.y;
    let v0 = p_up.velocity;
    p_up.step(1.0 / 60.0, &mut rng_a);
    assert!(p_up.y < y0, "angle=90 must shoot upward: y0={y0}, y1={}", p_up.y);
    assert!((p_up.x - 400.0).abs() < 1e-3, "spread=0 drift=0 keeps x centered");
    assert!((p_up.velocity - v0 * 0.9).abs() < 1e-3);

    // Left cannon (`angle = 60` -> shoots up and right) vs Right cannon (`angle = 120` -> up and left).
    let left_opts = ConfettiOptions::new().angle(60.0).spread(0.0).gravity(0.0).seed(7);
    let mut p_left = ConfettiParticle::spawn(
        &left_opts,
        0,
        [800.0, 600.0],
        &left_opts.colors,
        &left_opts.shapes,
        &mut rng_a,
    );
    let lx0 = p_left.x;
    p_left.step(1.0 / 60.0, &mut rng_a);
    assert!(p_left.x > lx0, "angle=60 must move +x");

    let right_opts = ConfettiOptions::new().angle(120.0).spread(0.0).gravity(0.0).seed(7);
    let mut p_right = ConfettiParticle::spawn(
        &right_opts,
        0,
        [800.0, 600.0],
        &right_opts.colors,
        &right_opts.shapes,
        &mut rng_a,
    );
    let rx0 = p_right.x;
    p_right.step(1.0 / 60.0, &mut rng_a);
    assert!(p_right.x < rx0, "angle=120 must move -x");

    // Flat mode disables wobble/tilt evolution.
    let flat_opts = ConfettiOptions::new().flat(true).seed(9);
    let mut p_flat = ConfettiParticle::spawn(
        &flat_opts,
        0,
        [400.0, 400.0],
        &flat_opts.colors,
        &flat_opts.shapes,
        &mut rng_a,
    );
    p_flat.step(1.0 / 60.0, &mut rng_a);
    assert_eq!(p_flat.wobble, 0.0);
    assert_eq!(p_flat.tilt_sin, 0.0);
    assert_eq!(p_flat.tilt_cos, 0.0);
}

#[test]
fn all_three_shapes_build_finite_triangles_and_cull_out_of_bounds_and_expired() {
    let mut rng = ConfettiRng::new(123);
    let colors = default_confetti_colors();
    let mut particles = Vec::new();
    for (i, shape_kind) in [
        ConfettiShape::Square,
        ConfettiShape::Circle,
        ConfettiShape::Star,
    ]
    .into_iter()
    .enumerate()
    {
        let opts = ConfettiOptions::new().shapes([shape_kind]).origin(0.5, 0.5);
        particles.push(ConfettiParticle::spawn(
            &opts,
            i,
            [600.0, 400.0],
            &colors,
            &[shape_kind],
            &mut rng,
        ));
    }

    let shape = build_confetti_shape(&particles, [600.0, 400.0], Shape::new());
    assert!(!shape.is_empty());
    assert_eq!(shape.ops.len(), 1);
    assert!(format!("{:?}", shape.ops[0]).contains("Tris"));

    // Out-of-bounds and expired particles cull to empty shape.
    particles[0].x = -200.0;
    particles[1].x = 900.0;
    particles[2].tick = particles[2].total_ticks;
    let culled = build_confetti_shape(&particles, [600.0, 400.0], shape);
    assert!(culled.is_empty());
}

#[test]
fn container_token_isolation_burst_lifecycle_and_zero_fps_idle() {
    let mut h = RuneTestHarness::new(
        ConfettiTestState::default(),
        |_, ui| {
            let scoped = ConfettiCannonContainer::new(
                "BoxDemo",
                el().key("box-inner").w(400.0).h(240.0).child(text("Canvas")),
            )
            .build(ui);
            let root = col()
                .w_full()
                .h_full()
                .gap(8.0)
                .child(
                    el().key("fire-global")
                        .size(100.0, 32.0)
                        .keyboard_focus_only()
                        .on_press(|s: &mut ConfettiTestState, tx: &mut Tx| {
                            if let Some(st) = &s.store {
                                ConfettiCannon::fire_basic(st, tx);
                            }
                        }),
                )
                .child(
                    el().key("fire-scoped")
                        .size(100.0, 32.0)
                        .keyboard_focus_only()
                        .on_press(|s: &mut ConfettiTestState, tx: &mut Tx| {
                            if let Some(st) = &s.store {
                                ConfettiCannon::fire(
                                    st,
                                    ConfettiOptions::new()
                                        .token("BoxDemo")
                                        .ticks(20)
                                        .particle_count(30)
                                        .origin(0.5, 0.8),
                                    tx,
                                );
                            }
                        }),
                )
                .child(scoped);
            ConfettiCannon::mount_global(ui);
            root
        },
        (600.0, 400.0),
    );
    h.state_mut().store = Some(h.store());
    h.runtime_mut().poll = Some(poll_confetti);
    h.step(0.0);

    // Baseline includes the mounted `ConfettiCanvasSize` entry for `BoxDemo`.
    let baseline = h.store().active_entry_count();
    assert!(h.next_wake().is_none(), "idle confetti must stay at 0 FPS");

    // Fire scoped burst -> only container canvas mounts, NOT global canvas.
    h.click_key("fire-scoped");
    assert_no_sticky_mouse_focus(h.runtime());
    assert_no_duplicate_keys(h.runtime());
    assert!(h.find("confetti-container-BoxDemo/canvas").is_some());
    assert!(h.find("antd-confetti-global/canvas").is_none());
    assert_eq!(ConfettiCannon::active_particle_count(&h.store(), Some("BoxDemo")), 30);

    // Pump past 20 ticks (~0.33s) -> finishes cleanly and settles to 0 FPS idle.
    h.pump_frames(25, 1.0 / 60.0);
    assert_eq!(ConfettiCannon::active_particle_count(&h.store(), Some("BoxDemo")), 0);
    assert!(h.find("confetti-container-BoxDemo/canvas").is_none());
    assert!(h.next_wake().is_none(), "must settle to 0 FPS idle");

    // Fire global burst -> global overlay mounts while container stays clean.
    h.click_key("fire-global");
    assert!(h.find("antd-confetti-global/canvas").is_some());
    assert!(h.find("confetti-container-BoxDemo/canvas").is_none());
    assert_eq!(ConfettiCannon::active_particle_count(&h.store(), None), 100);

    ConfettiCannon::clear(&h.store());
    h.invalidate();
    h.step(0.0);
    assert!(h.find("antd-confetti-global/canvas").is_none());
    h.pump_grace_epochs(1.0 / 60.0);
    h.assert_store_gc_clean(baseline);
}

#[test]
fn stars_delayed_waves_and_continuous_emitters_stop_and_idle_cleanly() {
    let mut h2 = RuneTestHarness::new(
        ConfettiTestState::default(),
        |_, ui| {
            let st_a = ui.store().clone();
            let st_b = ui.store().clone();
            let root = col()
                .w_full()
                .h_full()
                .child(
                    el().key("btn-stars")
                        .size(80.0, 30.0)
                        .on_press(TxHandler::any(move |tx| {
                            ConfettiCannon::fire_stars(&st_a, tx);
                        })),
                )
                .child(
                    el().key("btn-fw")
                        .size(80.0, 30.0)
                        .on_press(TxHandler::any(move |tx| {
                            ConfettiCannon::start_emitter(
                                &st_b,
                                "fw",
                                ConfettiEmitterSpec::fireworks().with_duration(0.6),
                                tx,
                            );
                        })),
                );
            ConfettiCannon::mount_global(ui);
            root
        },
        (500.0, 400.0),
    );
    let s2 = h2.store();
    h2.state_mut().store = Some(s2.clone());
    h2.runtime_mut().poll = Some(poll_confetti);
    h2.step(0.0);

    // Stars fires wave 0 immediately, wave 1 at 0.1s, wave 2 at 0.2s.
    h2.click_key("btn-stars");
    assert_eq!(ConfettiCannon::active_particle_count(&s2, None), 50);
    h2.pump_frames(7, 1.0 / 60.0); // ~0.116s -> wave 1 fired
    assert!(ConfettiCannon::active_particle_count(&s2, None) >= 90);
    h2.pump_frames(80, 1.0 / 60.0); // > 1.3s -> all 50-tick waves complete
    assert!(!ConfettiCannon::has_active_effects(&s2));
    assert!(h2.next_wake().is_none());

    // Fireworks emitter spawns and then stops cleanly after duration + particle TTL.
    h2.click_key("btn-fw");
    h2.pump_frames(20, 1.0 / 60.0);
    assert!(ConfettiCannon::has_active_effects(&s2));
    ConfettiCannon::stop_emitter(&s2, "fw");
    h2.pump_frames(70, 1.0 / 60.0);
    assert!(!ConfettiCannon::has_active_effects(&s2));
    assert!(h2.next_wake().is_none());

    // Reduced motion prevents global mount and keeps 0 FPS idle.
    h2.set_theme(ConfigProvider::new().motion(false).resolve());
    h2.click_key("btn-stars");
    assert!(h2.find("antd-confetti-global/canvas").is_none());
    assert!(h2.next_wake().is_none());
}
