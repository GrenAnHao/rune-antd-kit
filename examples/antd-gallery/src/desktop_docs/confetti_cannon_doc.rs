//! Interactive Desktop Showcase for `ConfettiCannon` & `ConfettiCannonContainer`
//! (`desktop-confetti-cannon`), demonstrating 8 burst, emitter, and container scenarios.

use antd_rune::desktop::{ConfettiCannon, ConfettiCannonContainer, ConfettiEmitterSpec, ConfettiOptions};
use antd_rune::icons;
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use antd_rune::types::hex;
use rune::{El, col, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::state::GalleryState;

pub fn doc_confetti_cannon(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let store = cx.store();

    // 1. Burst Cannons (`dcc-cannons`): Basic Cannon, Random Direction, Realistic Look, Stars
    let st1 = store.clone();
    let b_basic = Button::new(if is_zh { "Basic Cannon (基础礼炮)" } else { "Basic Cannon" })
        .key("dcc-btn-basic")
        .primary()
        .on_press_tx(move |_: &mut GalleryState, tx| ConfettiCannon::fire_basic(&st1, tx))
        .build(cx);

    let st2 = store.clone();
    let b_rand = Button::new(if is_zh { "Random Direction (随机角度)" } else { "Random Direction" })
        .key("dcc-btn-random")
        .on_press_tx(move |_: &mut GalleryState, tx| ConfettiCannon::fire_random_direction(&st2, tx))
        .build(cx);

    let st3 = store.clone();
    let b_real = Button::new(if is_zh { "Realistic Look (五层拟真)" } else { "Realistic Look" })
        .key("dcc-btn-realistic")
        .on_press_tx(move |_: &mut GalleryState, tx| ConfettiCannon::fire_realistic(&st3, tx))
        .build(cx);

    let st4 = store.clone();
    let b_stars = Button::new(if is_zh { "Stars (金色星雨)" } else { "Stars" })
        .key("dcc-btn-stars")
        .icon(&icons::STAR)
        .on_press_tx(move |_: &mut GalleryState, tx| ConfettiCannon::fire_stars(&st4, tx))
        .build(cx);

    let d_cannons = col()
        .w_full()
        .min_w(0.0)
        .gap(10.0)
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(10.0)
                .child(b_basic)
                .child(b_rand)
                .child(b_real)
                .child(b_stars),
        )
        .child(
            text(if is_zh {
                "The 4 triggers launch single-shot, multi-layer, and delayed star bursts rendered over the global inert window canvas."
            } else {
                "Single-shot, multi-layer, and delayed star bursts rendered over the global inert window canvas."
            })
            .font(theme.font_sm())
            .color(theme.color_text_secondary)
            .wrap(),
        );

    // 2. Continuous Shows (`dcc-shows`): Fireworks, Snow, School Pride, Stop / Clear
    let st5 = store.clone();
    let b_fw = Button::new(if is_zh { "Fireworks (15s 烟花)" } else { "Fireworks" })
        .key("dcc-btn-fireworks")
        .icon(&icons::FIRE)
        .on_press_tx(move |_: &mut GalleryState, tx| {
            ConfettiCannon::start_emitter(
                &st5,
                "gallery-fireworks",
                ConfettiEmitterSpec::fireworks(),
                tx,
            );
        })
        .build(cx);

    let st6 = store.clone();
    let snow_colors = if theme.dark {
        vec![hex(0xffffff), hex(0xdbeafe)]
    } else {
        vec![hex(0x91caff), hex(0x69b1ff), hex(0xe6f4ff)]
    };
    let b_snow = Button::new(if is_zh { "Snow (15s 飘雪)" } else { "Snow" })
        .key("dcc-btn-snow")
        .on_press_tx(move |_: &mut GalleryState, tx| {
            ConfettiCannon::start_emitter(
                &st6,
                "gallery-snow",
                ConfettiEmitterSpec::Snow {
                    token: None,
                    duration_secs: 15.0,
                    colors: snow_colors.clone(),
                },
                tx,
            );
        })
        .build(cx);

    let st7 = store.clone();
    let pride_colors = if theme.dark {
        vec![hex(0xbb0000), hex(0xffffff)]
    } else {
        vec![hex(0xbb0000), hex(0x1677ff)]
    };
    let b_pride = Button::new(if is_zh { "School Pride (双侧礼花)" } else { "School Pride" })
        .key("dcc-btn-pride")
        .on_press_tx(move |_: &mut GalleryState, tx| {
            ConfettiCannon::start_emitter(
                &st7,
                "gallery-pride",
                ConfettiEmitterSpec::SchoolPride {
                    token: None,
                    duration_secs: 15.0,
                    colors: pride_colors.clone(),
                },
                tx,
            );
        })
        .build(cx);

    let st_stop = store.clone();
    let b_stop = Button::new(if is_zh { "停止并清空" } else { "Stop & Clear" })
        .key("dcc-btn-clear")
        .danger(true)
        .on_press_tx(move |_: &mut GalleryState, _tx| {
            ConfettiCannon::clear(&st_stop);
        })
        .build(cx);

    let active_particles = ConfettiCannon::active_particle_count(store, None)
        + ConfettiCannon::active_particle_count(store, Some("ConfettiCannonDemo"));

    let d_shows = col()
        .w_full()
        .min_w(0.0)
        .gap(10.0)
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(10.0)
                .child(b_fw)
                .child(b_snow)
                .child(b_pride)
                .child(b_stop),
        )
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(8.0)
                .center_y()
                .child(
                    Tag::new(format!(
                        "{}: {}",
                        if is_zh { "当前粒子" } else { "Active Particles" },
                        active_particles
                    ))
                    .key("dcc-particle-tag")
                    .color(if active_particles > 0 {
                        TagColor::Success
                    } else {
                        TagColor::Default
                    })
                    .build(cx),
                )
                .child(
                    text(if is_zh {
                        "持续演出结束或切换页面后自动停止并回归 0 FPS 闲置。"
                    } else {
                        "Continuous shows automatically settle back to 0 FPS idle once finished or cleared."
                    })
                    .font(theme.font_sm())
                    .color(theme.color_text_secondary)
                    .grow(1.0)
                    .min_w(0.0)
                    .wrap(),
                ),
        );

    // 3. Scoped Container (`dcc-custom-canvas`): clipped `ConfettiCannonContainer`
    let st8 = store.clone();
    let b_custom = Button::new(if is_zh { "Custom Canvas (容器内发射)" } else { "Custom Canvas" })
        .key("dcc-btn-custom")
        .primary()
        .on_press_tx(move |_: &mut GalleryState, tx| {
            ConfettiCannon::fire(
                &st8,
                ConfettiOptions::new()
                    .spread(70.0)
                    .origin(0.5, 1.2)
                    .token("ConfettiCannonDemo"),
                tx,
            );
        })
        .build(cx);

    let container_box = ConfettiCannonContainer::new(
        "ConfettiCannonDemo",
        col()
            .key("dcc-container-inner")
            .w_full()
            .h(300.0)
            .padding(20.0)
            .center()
            .gap(6.0)
            .radius(theme.border_radius_lg)
            .fill(theme.color_fill_alter)
            .border(1.0, theme.color_border)
            .child(
                text("ConfettiCannonContainer (Token = \"ConfettiCannonDemo\")")
                    .font(theme.font_strong())
                    .color(theme.color_text)
                    .wrap(),
            )
            .child(
                text(if is_zh {
                    "粒子从底部外侧 origin=(0.5, 1.2) 向上喷发，严格裁剪在容器边界内。"
                } else {
                    "Particles launch upward from origin=(0.5, 1.2) and stay clipped inside this container."
                })
                .font(theme.font_sm())
                .color(theme.color_text_secondary)
                .wrap(),
            ),
    )
    .key("dcc-custom-container")
    .map_root(|e, t| e.w_full().max_w(560.0).radius(t.border_radius_lg))
    .build(cx);

    let d_custom = col()
        .w_full()
        .min_w(0.0)
        .gap(12.0)
        .child(row().w_full().child(b_custom))
        .child(container_box);

    let demos = vec![
        CodeBoxSpec::new(
            "dcc-cannons",
            if is_zh { "基础与多层礼炮发射 (Basic / Random / Realistic / Stars)" } else { "Single & Multi-Wave Cannons" },
            if is_zh {
                "Configures velocity decay, gravity, 3D wobble/tilt flutter, and Square/Circle/Star GPU triangle meshes."
            } else {
                "Configures velocity decay, gravity, 3D wobble/tilt flutter, and Square/Circle/Star GPU triangle meshes."
            },
            r#"ConfettiCannon::fire_basic(cx.store(), tx);
ConfettiCannon::fire_realistic(cx.store(), tx);
ConfettiCannon::fire_stars(cx.store(), tx);"#,
            d_cannons,
        ),
        CodeBoxSpec::new(
            "dcc-shows",
            if is_zh { "持续演出模式 (Fireworks / Snow / School Pride)" } else { "Continuous Emitter Shows" },
            if is_zh {
                "支持定时烟花、单粒子飘雪与双侧 60°/120° 校庆礼炮演出，并通过 LiveRev 零重建刷新。"
            } else {
                "Timed fireworks, drifting snow, and dual 60°/120° school pride emitters updated via LiveRev with zero view rebuilds."
            },
            r#"ConfettiCannon::start_emitter(
    cx.store(),
    "fireworks",
    ConfettiEmitterSpec::fireworks(),
    tx,
);"#,
            d_shows,
        ),
        CodeBoxSpec::new(
            "dcc-custom-canvas",
            if is_zh { "局部裁剪容器 (ConfettiCannonContainer)" } else { "Scoped ConfettiCannonContainer" },
            if is_zh {
                "通过 token 绑定局部 ConfettiCannonContainer，所有礼花与裁剪严格限定在目标容器矩形内部。"
            } else {
                "Binds a matching token to ConfettiCannonContainer so particle bursts stay strictly clipped inside the container."
            },
            r#"ConfettiCannon::fire(store, ConfettiOptions::new().spread(70.0).origin(0.5, 1.2).token("Demo"), tx);
ConfettiCannonContainer::new("Demo", child).build(cx);"#,
            d_custom,
        ),
    ];

    let api_rows = vec![
        ApiRow::new("ConfettiCannon::fire", if is_zh { "按配置发射礼花" } else { "Fire burst with options" }, "ConfettiOptions", "-"),
        ApiRow::new("particle_count / angle / spread", if is_zh { "粒子数、发射角度与扩散角" } else { "Count, angle & spread" }, "usize / f32 / f32", "50 / 90 / 45"),
        ApiRow::new("start_velocity / decay / gravity", if is_zh { "初速度、阻力衰减与重力" } else { "Velocity, decay & gravity" }, "f32", "45 / 0.9 / 1.0"),
        ApiRow::new("origin / shapes / colors / scalar / flat", if is_zh { "归一化起点、形状、调色板、缩放与平面模式" } else { "Origin, shapes, colors, scalar, flat" }, "-", "[0.5,0.5] / [Sq,Cir]"),
        ApiRow::new("ConfettiCannonContainer", if is_zh { "按 token 隔离裁剪的局部发射容器" } else { "Token-scoped clipped container" }, "El", "-"),
    ];

    let token_rows = vec![
        TokenRow::new("motion", if is_zh { "减弱动效开关（禁用粒子与挂载）" } else { "Reduced-motion flag" }, "bool", "true"),
        TokenRow::new("border_radius_lg", if is_zh { "自定义画布圆角与边框令牌" } else { "Container corner radius" }, "f32", "8.0"),
    ];

    render_doc_page(meta, s, cx, false, demos, api_rows, token_rows)
}
