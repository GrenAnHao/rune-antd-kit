//! Custom node renderers for **Infinite Whiteboard**, **AI Agent**, **Game Logic Blueprint**,
//! and **Industrial SCADA** presets.

use antd_primitives::core_icons;
use antd_primitives::icons::AntIcon;
use antd_tokens::alpha_over;
use antd_tokens::types::hex;
use rune::{
    Anim, Color, Cursor, El, LineCap, Shape, TextStyle, Transition, canvas_with, col, el, row,
    text,
};

use super::super::chrome::ensure_aa;
use super::super::custom::NodeRenderContext;
use super::{
    chip_btn, mini_step_btn, node_surface_bg, parse_f32_param, parse_i32_param, recessed_bg,
    stepper_row,
};

fn sticky_palette(color: &str, dark: bool) -> (Color, Color) {
    match (color, dark) {
        ("blue", false) => (hex(0xE6F4FF), hex(0x1677FF)),
        ("blue", true) => (hex(0x122338), hex(0x69B1FF)),
        ("pink", false) => (hex(0xFFF0F6), hex(0xEB2F96)),
        ("pink", true) => (hex(0x331726), hex(0xFF85C0)),
        ("green", false) => (hex(0xF6FFED), hex(0x52C41A)),
        ("green", true) => (hex(0x162B1A), hex(0x73D13D)),
        (_, false) => (hex(0xFFF7CC), hex(0xD48806)),
        (_, true) => (hex(0x332B14), hex(0xFFC53D)),
    }
}

/// **Whiteboard StickyNote** (`wb_sticky`): adaptive pastel/dark memo card + color dots.
pub fn render_wb_sticky(rctx: &NodeRenderContext<'_>) -> El {
    let color_key = rctx.param("color").unwrap_or("yellow");
    let body = rctx
        .param("body")
        .unwrap_or("Double-click card header to rename or drag into a section frame.");
    let (bg, stripe) = sticky_palette(color_key, rctx.dark);
    let fg = ensure_aa(rctx.theme.color_text, bg, rctx.dark);
    let enabled = !rctx.locked;
    let gk = rctx.graph_key;
    let nid = &rctx.node.id;

    let mut dots = row().gap(rctx.scale_px(5.0)).center_y();
    for ck in ["yellow", "blue", "pink", "green"] {
        let (_, dot_c) = sticky_palette(ck, rctx.dark);
        let active = color_key == ck;
        let outer = rctx.scale_px(13.0);
        let inner = rctx.scale_px(9.0);
        let mut btn = el()
            .key(format!("{gk}/wb-col-{nid}-{ck}"))
            .transition(Transition::none())
            .frame_motion(Anim::INSTANT)
            .role("button")
            .label(format!("Sticky color {ck}"))
            .size(outer, outer)
            .radius(outer * 0.5)
            .fill(if active { dot_c } else { Color::TRANSPARENT })
            .cursor(if enabled {
                Cursor::Pointer
            } else {
                Cursor::NotAllowed
            })
            .focusable(enabled)
            .keyboard_focus_only()
            .press_on_return()
            .center()
            .child(
                el().size(inner, inner)
                    .radius(inner * 0.5)
                    .fill(dot_c),
            );
        btn = if enabled {
            btn.on_press(rctx.update_param_handler("color", ck))
        } else {
            btn.aria_disabled(true).opacity(0.62)
        };
        dots = dots.child(rctx.nopan(btn));
    }

    col()
        .transition(Transition::none())
        .frame_motion(Anim::INSTANT)
        .w_full()
        .h_full()
        .fill(bg)
        .border_sides([0.0, 0.0, 0.0, rctx.scale_px(3.0).max(1.5)], stripe)
        .px(rctx.scale_px(8.0))
        .py(rctx.scale_px(6.0))
        .justify_between()
        .child(
            text(body.to_owned())
                .transition(Transition::none())
                .frame_motion(Anim::INSTANT)
                .font(TextStyle::new(rctx.scale_font(9.8), 400.0).lh(rctx.scale_lh(13.5)))
                .color(fg)
                .wrap(),
        )
        .child(row().w_full().justify_between().center_y().child(dots))
}

/// **Whiteboard Checklist** (`wb_checklist`): interactive checkable items + live `X/4` progress bar.
pub fn render_wb_checklist(rctx: &NodeRenderContext<'_>) -> El {
    let surf = node_surface_bg(rctx);
    let track = recessed_bg(rctx);
    let accent = rctx.node.accent;
    let dark = rctx.dark;
    let enabled = !rctx.locked;
    let gk = rctx.graph_key;
    let nid = &rctx.node.id;

    let mut items: Vec<(usize, bool, String)> = Vec::with_capacity(4);
    for i in 0..4usize {
        let pkey = format!("item_{i}");
        if let Some(raw) = rctx.param(&pkey) {
            let (done, lbl) = if let Some(rest) = raw.strip_prefix("1|") {
                (true, rest.to_owned())
            } else if let Some(rest) = raw.strip_prefix("0|") {
                (false, rest.to_owned())
            } else {
                (false, raw.to_owned())
            };
            items.push((i, done, lbl));
        }
    }
    let total = items.len().max(1);
    let done_cnt = items.iter().filter(|(_, d, _)| *d).count();
    let ratio = done_cnt as f32 / total as f32;
    let bar_w = rctx.scale_px(rctx.body_width_world - 54.0).max(20.0);
    let bar_h = rctx.scale_px(4.5).max(1.8);

    let mut list_col = col()
        .transition(Transition::none())
        .frame_motion(Anim::INSTANT)
        .w_full()
        .h_full()
        .px(rctx.scale_px(8.0))
        .py(rctx.scale_px(6.0))
        .gap(rctx.scale_px(4.0))
        .child(
            row()
                .w_full()
                .center_y()
                .gap(rctx.scale_px(6.0))
                .child(
                    text(format!("{done_cnt}/{total}"))
                        .transition(Transition::none())
                        .frame_motion(Anim::INSTANT)
                        .font(
                            rctx.theme
                                .font_tabular(rctx.scale_font(9.2))
                                .lh(rctx.scale_lh(11.0)),
                        )
                        .color(ensure_aa(accent, surf, dark))
                        .shrink_by(0.0),
                )
                .child(
                    el().grow(1.0)
                        .min_w(0.0)
                        .h(bar_h)
                        .radius(bar_h * 0.5)
                        .fill(track)
                        .clip_rounded(bar_h * 0.5)
                        .child(
                            el().transition(Transition::none())
                                .frame_motion(Anim::INSTANT)
                                .w((bar_w * ratio).max(0.0))
                                .h(bar_h)
                                .radius(bar_h * 0.5)
                                .fill(if done_cnt == total {
                                    rctx.theme.success.base
                                } else {
                                    accent
                                }),
                        ),
                ),
        );

    for (idx, done, lbl) in items {
        let pkey = format!("item_{idx}");
        let next_val = if done {
            format!("0|{lbl}")
        } else {
            format!("1|{lbl}")
        };
        let box_sz = rctx.scale_px(12.5);
        let row_fg = ensure_aa(
            if done {
                rctx.theme.color_text_tertiary
            } else {
                rctx.theme.color_text
            },
            surf,
            dark,
        );
        let mut r = row()
            .key(format!("{gk}/wb-check-{nid}-{idx}"))
            .transition(Transition::none())
            .frame_motion(Anim::INSTANT)
            .role("button")
            .label(format!("Toggle {lbl}"))
            .w_full()
            .h(rctx.scale_px(18.0))
            .gap(rctx.scale_px(5.0))
            .px(rctx.scale_px(2.0))
            .radius(rctx.scale_px(3.0))
            .center_y()
            .cursor(if enabled {
                Cursor::Pointer
            } else {
                Cursor::NotAllowed
            })
            .focusable(enabled)
            .keyboard_focus_only()
            .press_on_return()
            .child(
                el().size(box_sz, box_sz)
                    .radius(rctx.scale_px(2.5))
                    .fill(if done { accent } else { surf })
                    .border(
                        rctx.scale_px(1.0).max(0.6),
                        if done { accent } else { rctx.theme.color_border },
                    )
                    .shrink_by(0.0)
                    .center()
                    .child(if done {
                        AntIcon::new(&core_icons::CHECK)
                            .size((8.8 * rctx.zoom).max(4.5))
                            .color(Color::WHITE)
                            .build(rctx.cx)
                    } else {
                        el().size(1.0, 1.0)
                    }),
            )
            .child(
                text(lbl)
                    .transition(Transition::none())
                    .frame_motion(Anim::INSTANT)
                    .font(TextStyle::new(rctx.scale_font(9.2), 400.0).lh(rctx.scale_lh(11.5)))
                    .color(row_fg)
                    .grow(1.0)
                    .min_w(0.0)
                    .truncate(),
            );
        r = if enabled {
            r.on_press(rctx.update_param_handler(pkey, next_val))
        } else {
            r.aria_disabled(true).opacity(0.62)
        };
        list_col = list_col.child(rctx.nopan(r));
    }

    list_col
}

/// **Whiteboard DocCard** (`wb_doc_card`): structured Markdown-style memo card + stage cycle chip.
pub fn render_wb_doc_card(rctx: &NodeRenderContext<'_>) -> El {
    let heading = rctx.param("heading").unwrap_or("Architecture Notes");
    let bullets = rctx.param("bullets").unwrap_or("Item A;Item B;Item C");
    let tags = rctx.param("tags").unwrap_or("rust,gpu");
    let stage = rctx.param("stage").unwrap_or("Review").to_owned();
    let surf = node_surface_bg(rctx);
    let rec = recessed_bg(rctx);
    let accent = rctx.node.accent;
    let dark = rctx.dark;
    let next_stage = match stage.as_str() {
        "Draft" => "Review",
        "Review" => "Approved",
        _ => "Draft",
    };
    let stage_col = match stage.as_str() {
        "Approved" => rctx.theme.success.base,
        "Review" => accent,
        _ => hex(0xFAAD14),
    };

    let mut content = col()
        .transition(Transition::none())
        .frame_motion(Anim::INSTANT)
        .w_full()
        .h_full()
        .px(rctx.scale_px(8.0))
        .py(rctx.scale_px(6.0))
        .gap(rctx.scale_px(3.5))
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .gap(rctx.scale_px(4.0))
                .child(
                    text(heading.to_owned())
                        .transition(Transition::none())
                        .frame_motion(Anim::INSTANT)
                        .font(TextStyle::new(rctx.scale_font(9.8), 600.0).lh(rctx.scale_lh(12.0)))
                        .color(ensure_aa(rctx.theme.color_text, surf, dark))
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                )
                .child(chip_btn(
                    rctx,
                    format!("{}/wb-doc-stage-{}", rctx.graph_key, rctx.node.id),
                    "Cycle document stage".into(),
                    stage,
                    true,
                    stage_col,
                    rctx.update_param_handler("stage", next_stage),
                )),
        );

    for line in bullets.split(';').take(3) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        content = content.child(
            row()
                .w_full()
                .gap(rctx.scale_px(4.0))
                .center_y()
                .child(
                    el().size(rctx.scale_px(3.5), rctx.scale_px(3.5))
                        .radius(rctx.scale_px(1.75))
                        .fill(accent)
                        .shrink_by(0.0),
                )
                .child(
                    text(trimmed.to_owned())
                        .transition(Transition::none())
                        .frame_motion(Anim::INSTANT)
                        .font(TextStyle::new(rctx.scale_font(8.9), 400.0).lh(rctx.scale_lh(11.5)))
                        .color(ensure_aa(rctx.theme.color_text_secondary, surf, dark))
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                ),
        );
    }

    let mut tag_row = row().w_full().gap(rctx.scale_px(3.5)).center_y();
    for tg in tags.split(',').take(3) {
        let tt = tg.trim();
        if tt.is_empty() {
            continue;
        }
        tag_row = tag_row.child(
            el().px(rctx.scale_px(4.5))
                .h(rctx.scale_px(14.5))
                .radius(rctx.scale_px(3.0))
                .fill(rec)
                .center()
                .shrink_by(0.0)
                .child(
                    text(format!("#{tt}"))
                        .transition(Transition::none())
                        .frame_motion(Anim::INSTANT)
                        .font(
                            TextStyle::new(rctx.scale_font(8.0), 500.0)
                                .mono()
                                .lh(rctx.scale_lh(10.0)),
                        )
                        .color(ensure_aa(rctx.theme.color_text_secondary, rec, dark)),
                ),
        );
    }
    content.child(tag_row)
}

/// **AI Agent LLM inline chip** (`ai_llm_chip`): compact model cycle + temperature stepper.
pub fn render_ai_llm_chip(rctx: &NodeRenderContext<'_>) -> El {
    let model = rctx.param("model").unwrap_or("reasoning-pro").to_owned();
    let temp = parse_f32_param(rctx, "temperature", 0.2).clamp(0.0, 1.2);
    let next_model = match model.as_str() {
        "reasoning-pro" => "flash-fast",
        "flash-fast" => "coder-v2",
        _ => "reasoning-pro",
    };
    let short_model = match model.as_str() {
        "reasoning-pro" => "r-pro",
        "flash-fast" => "flash",
        "coder-v2" => "coder",
        other => other,
    };
    let surf = node_surface_bg(rctx);
    let gk = rctx.graph_key;
    let nid = &rctx.node.id;

    row()
        .transition(Transition::none())
        .frame_motion(Anim::INSTANT)
        .w_full()
        .h_full()
        .px(rctx.scale_px(7.0))
        .justify_between()
        .center_y()
        .gap(rctx.scale_px(4.0))
        .child(chip_btn(
            rctx,
            format!("{gk}/ai-llm-model-{nid}"),
            "Switch LLM model".into(),
            short_model,
            true,
            rctx.node.accent,
            rctx.update_param_handler("model", next_model),
        ))
        .child(
            row()
                .gap(rctx.scale_px(2.5))
                .center_y()
                .shrink_by(0.0)
                .child(mini_step_btn(
                    rctx,
                    format!("{gk}/ai-llm-temp-dec-{nid}"),
                    "Decrease temperature".into(),
                    "−",
                    rctx.update_param_handler("temperature", format!("{:.1}", (temp - 0.2).clamp(0.0, 1.2))),
                ))
                .child(
                    text(format!("t={temp:.1}"))
                        .transition(Transition::none())
                        .frame_motion(Anim::INSTANT)
                        .font(
                            rctx.theme
                                .font_tabular(rctx.scale_font(8.4))
                                .lh(rctx.scale_lh(10.0)),
                        )
                        .color(ensure_aa(rctx.theme.color_text, surf, rctx.dark)),
                )
                .child(mini_step_btn(
                    rctx,
                    format!("{gk}/ai-llm-temp-inc-{nid}"),
                    "Increase temperature".into(),
                    "+",
                    rctx.update_param_handler("temperature", format!("{:.1}", (temp + 0.2).clamp(0.0, 1.2))),
                )),
        )
}

/// **Game Logic Blueprint inline constant/preset chip** (`bp_const_chip`).
pub fn render_bp_const_chip(rctx: &NodeRenderContext<'_>) -> El {
    let accent = rctx.node.accent;
    let gk = rctx.graph_key;
    let nid = &rctx.node.id;
    let wrap = |inner: El| {
        el().transition(Transition::none())
            .frame_motion(Anim::INSTANT)
            .w_full()
            .h_full()
            .px(rctx.scale_px(7.0))
            .fill(if rctx.dark {
                hex(0x0F1520)
            } else {
                hex(0xF0F4FA)
            })
            .center_y()
            .child(inner)
    };

    if rctx.param("range").is_some() {
        let range = parse_i32_param(rctx, "range", 1000).clamp(400, 1600);
        return wrap(stepper_row(
            rctx,
            format!("{gk}/bp-{nid}-range-dec"),
            format!("{gk}/bp-{nid}-range-inc"),
            "Rng",
            format!("{range}u"),
            (range - 400) as f32 / 1200.0,
            accent,
            rctx.update_param_handler("range", (range - 200).clamp(400, 1600).to_string()),
            rctx.update_param_handler("range", (range + 200).clamp(400, 1600).to_string()),
        ));
    }
    if rctx.param("damage").is_some() {
        let dmg = parse_i32_param(rctx, "damage", 35).clamp(10, 100);
        return wrap(stepper_row(
            rctx,
            format!("{gk}/bp-{nid}-damage-dec"),
            format!("{gk}/bp-{nid}-damage-inc"),
            "Dmg",
            dmg.to_string(),
            (dmg - 10) as f32 / 90.0,
            accent,
            rctx.update_param_handler("damage", (dmg - 5).clamp(10, 100).to_string()),
            rctx.update_param_handler("damage", (dmg + 5).clamp(10, 100).to_string()),
        ));
    }
    if let Some(vfx) = rctx.param("vfx") {
        let mut r = row().w_full().gap(rctx.scale_px(3.0)).center_y();
        for (i, preset) in ["Spark", "Plasma", "Shockwave"].iter().enumerate() {
            let short = if *preset == "Shockwave" { "Shock" } else { *preset };
            r = r.child(
                chip_btn(
                    rctx,
                    format!("{gk}/bp-{nid}-vfx-{i}"),
                    format!("VFX preset {preset}"),
                    short,
                    vfx == *preset,
                    accent,
                    rctx.update_param_handler("vfx", *preset),
                )
                .grow(1.0)
                .min_w(0.0),
            );
        }
        return wrap(r);
    }
    let rate = rctx.param("rate").unwrap_or("60 Hz").to_owned();
    let next_rate = match rate.as_str() {
        "60 Hz" => "120 Hz",
        "120 Hz" => "30 Hz",
        _ => "60 Hz",
    };
    let bg = if rctx.dark {
        hex(0x0F1520)
    } else {
        hex(0xF0F4FA)
    };
    wrap(
        row()
            .w_full()
            .justify_between()
            .center_y()
            .child(
                text("Tick Rate")
                    .transition(Transition::none())
                    .frame_motion(Anim::INSTANT)
                    .font(TextStyle::new(rctx.scale_font(8.8), 500.0).lh(rctx.scale_lh(10.5)))
                    .color(ensure_aa(rctx.theme.color_text_secondary, bg, rctx.dark)),
            )
            .child(chip_btn(
                rctx,
                format!("{gk}/bp-{nid}-rate"),
                "Cycle blueprint tick rate".into(),
                rate,
                true,
                accent,
                rctx.update_param_handler("rate", next_rate),
            )),
    )
}

/// **SCADA PID analog bargraph** (`scada_pid_bar`): PV vs SP marker bar + setpoint stepper.
pub fn render_scada_pid_bar(rctx: &NodeRenderContext<'_>) -> El {
    let sp = parse_f32_param(rctx, "setpoint", 120.0).clamp(80.0, 160.0);
    let pv = 126.4_f32;
    let dark = rctx.dark;
    let accent = rctx.node.accent;

    let gauge = canvas_with(move |sz, _| {
        let w = sz[0].max(1.0);
        let h = sz[1].max(1.0);
        let mut shape = Shape::with_capacity(14);
        shape = shape.rounded_rect(
            [0.0, 0.0, w, h],
            2.5,
            if dark { hex(0x0E131B) } else { hex(0xEDF1F7) },
        );
        // Scale ticks 0..200°C
        let tick_col = if dark {
            Color::WHITE.alpha(0.22)
        } else {
            Color::BLACK.alpha(0.22)
        };
        for i in 0..=4 {
            let tx = 4.0 + (w - 8.0) * (i as f32 / 4.0);
            shape = shape.segment([tx, h - 4.0], [tx, h - 1.0], 0.8, LineCap::Butt, tick_col);
        }
        // PV amber fill bar
        let pv_frac = (pv / 200.0).clamp(0.0, 1.0);
        shape = shape.rounded_rect([4.0, 4.0, ((w - 8.0) * pv_frac).max(2.0), (h - 10.0).max(3.0)], 2.0, hex(0xFA8C16));
        // SP target vertical marker line
        let sp_x = 4.0 + (w - 8.0) * (sp / 200.0).clamp(0.0, 1.0);
        shape = shape.segment([sp_x, 1.5], [sp_x, h - 2.5], 2.0, LineCap::Round, accent);
        shape
    })
    .transition(Transition::none())
    .frame_motion(Anim::INSTANT)
    .w_full()
    .h(rctx.scale_px(16.0))
    .inert();

    let gk = rctx.graph_key;
    let nid = &rctx.node.id;
    col()
        .transition(Transition::none())
        .frame_motion(Anim::INSTANT)
        .w_full()
        .h_full()
        .px(rctx.scale_px(7.0))
        .py(rctx.scale_px(4.0))
        .gap(rctx.scale_px(3.5))
        .justify_center()
        .child(gauge)
        .child(stepper_row(
            rctx,
            format!("{gk}/sc-pid-{nid}-sp-dec"),
            format!("{gk}/sc-pid-{nid}-sp-inc"),
            "SP",
            format!("{sp:.0}°C"),
            (sp - 80.0) / 80.0,
            accent,
            rctx.update_param_handler("setpoint", format!("{:.1} °C", (sp - 5.0).clamp(80.0, 160.0))),
            rctx.update_param_handler("setpoint", format!("{:.1} °C", (sp + 5.0).clamp(80.0, 160.0))),
        ))
}

/// **SCADA Valve analog bar + opening adjuster** (`scada_valve_ctrl`).
pub fn render_scada_valve_ctrl(rctx: &NodeRenderContext<'_>) -> El {
    let opening = parse_i32_param(rctx, "opening", 68).clamp(0, 100);
    let accent = rctx.node.accent;
    let dark = rctx.dark;

    let bars = canvas_with(move |sz, _| {
        let w = sz[0].max(1.0);
        let h = sz[1].max(1.0);
        let segs = 12usize;
        let gap = 2.0;
        let sw = ((w - gap * (segs + 1) as f32) / segs as f32).max(2.0);
        let mut shape = Shape::with_capacity(segs + 2);
        shape = shape.rounded_rect(
            [0.0, 0.0, w, h],
            2.5,
            if dark { hex(0x0E141B) } else { hex(0xEEF3F7) },
        );
        let lit = ((opening as f32 / 100.0) * segs as f32).round() as usize;
        for i in 0..segs {
            let col = if i < lit {
                if i >= 10 { hex(0xFAAD14) } else { accent }
            } else if dark {
                Color::WHITE.alpha(0.10)
            } else {
                Color::BLACK.alpha(0.08)
            };
            let x = gap + i as f32 * (sw + gap);
            shape = shape.rounded_rect([x, 3.0, sw, (h - 6.0).max(2.0)], 1.2, col);
        }
        shape
    })
    .transition(Transition::none())
    .frame_motion(Anim::INSTANT)
    .w_full()
    .h(rctx.scale_px(16.0))
    .inert();

    let gk = rctx.graph_key;
    let nid = &rctx.node.id;
    col()
        .transition(Transition::none())
        .frame_motion(Anim::INSTANT)
        .w_full()
        .h_full()
        .px(rctx.scale_px(7.0))
        .py(rctx.scale_px(4.0))
        .gap(rctx.scale_px(3.5))
        .justify_center()
        .child(bars)
        .child(stepper_row(
            rctx,
            format!("{gk}/sc-valve-{nid}-dec"),
            format!("{gk}/sc-valve-{nid}-inc"),
            "Open",
            format!("{opening}%"),
            opening as f32 / 100.0,
            accent,
            rctx.update_param_handler("opening", format!("{}%", (opening - 5).clamp(0, 100))),
            rctx.update_param_handler("opening", format!("{}%", (opening + 5).clamp(0, 100))),
        ))
}

/// **SCADA Alarm interlock LED strip** (`scada_alarm_bar`).
pub fn render_scada_alarm_bar(rctx: &NodeRenderContext<'_>) -> El {
    let mode = rctx.param("mode").unwrap_or("Armed").to_owned();
    let next_mode = match mode.as_str() {
        "Armed" => "Acked",
        "Acked" => "Bypass",
        _ => "Armed",
    };
    let mode_col = match mode.as_str() {
        "Armed" => hex(0xFF4D4F),
        "Acked" => hex(0xFAAD14),
        _ => hex(0x8C96A0),
    };
    let surf = node_surface_bg(rctx);
    let lamp = |lbl: &'static str, c: Color, on: bool| {
        let bg = Color {
            a: 1.0,
            ..alpha_over(c.alpha(if on { 0.24 } else { 0.08 }), surf)
        };
        let fg = ensure_aa(if on { c } else { rctx.theme.color_text_tertiary }, bg, rctx.dark);
        let d = rctx.scale_px(5.0).max(2.0);
        row()
            .h(rctx.scale_px(17.0))
            .px(rctx.scale_px(4.0))
            .gap(rctx.scale_px(2.5))
            .radius(rctx.scale_px(3.0))
            .fill(bg)
            .center_y()
            .shrink_by(0.0)
            .child(el().size(d, d).radius(d * 0.5).fill(if on { c } else { c.alpha(0.3) }))
            .child(
                text(lbl)
                    .transition(Transition::none())
                    .frame_motion(Anim::INSTANT)
                    .font(TextStyle::new(rctx.scale_font(7.6), 700.0).lh(rctx.scale_lh(9.0)))
                    .color(fg),
            )
    };

    row()
        .transition(Transition::none())
        .frame_motion(Anim::INSTANT)
        .w_full()
        .h_full()
        .px(rctx.scale_px(6.0))
        .justify_between()
        .center_y()
        .gap(rctx.scale_px(3.0))
        .child(
            row()
                .gap(rctx.scale_px(2.5))
                .center_y()
                .shrink_by(0.0)
                .child(lamp("OK", hex(0x52C41A), mode == "Bypass"))
                .child(lamp("HI", hex(0xFAAD14), mode != "Bypass"))
                .child(lamp("HH", hex(0xFF4D4F), mode == "Armed")),
        )
        .child(chip_btn(
            rctx,
            format!("{}/sc-alm-{}-mode", rctx.graph_key, rctx.node.id),
            "Cycle alarm interlock mode".into(),
            mode,
            true,
            mode_col,
            rctx.update_param_handler("mode", next_mode),
        ))
}
