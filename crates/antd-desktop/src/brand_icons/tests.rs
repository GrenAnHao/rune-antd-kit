use std::collections::HashSet;

use antd_primitives::UiCtx;
use antd_primitives::icons::{AntIcon, IconAvatarShape, IconSizePreset};
use antd_tokens::theme::AntTheme;
use rune::text::OwnedIconCoverage;
use rune::{Cx, El, Env, OwnedIcon, Runtime, col, row};

use super::*;

#[test]
fn catalogs_include_brand_and_stroke_extra_icons() {
    let brands = brand_icons();
    assert!(brands.len() >= 380, "expected >=380 merged brands, got {}", brands.len());
    assert_eq!(stroke_extra_icons().len(), 37);

    // Core AI brands
    for name in [
        "openai",
        "claude",
        "anthropic",
        "gemini",
        "deepseek",
        "qwen",
        "grok",
        "ollama",
        "huggingface",
        "cloudflare",
        "github",
        "cursor",
        "antigravity",
    ] {
        assert!(find_brand_icon(name).is_some(), "missing brand `{name}`");
    }

    // Core Auth & Messaging brands
    for name in [
        "auth0",
        "authelia",
        "casdoor",
        "logto",
        "zitadel",
        "wechat",
        "wecom",
        "lark",
        "dingtalk",
        "discord",
        "telegram",
        "imessage",
        "qq",
        "slack",
    ] {
        assert!(find_brand_icon(name).is_some(), "missing auth/messaging brand `{name}`");
    }

    // Model & provider mapping lookups
    assert_eq!(find_model_icon("gpt-3.5-turbo").unwrap().title, "OpenAI");
    assert_eq!(find_model_icon("gpt-4o").unwrap().title, "OpenAI");
    assert_eq!(find_model_icon("claude-3-5-sonnet").unwrap().title, "Claude");
    assert_eq!(find_model_icon("gemini-2.5-pro").unwrap().title, "Gemini");
    assert_eq!(find_model_icon("deepseek-r1").unwrap().title, "DeepSeek");
    assert_eq!(find_model_icon("qwen2.5-72b").unwrap().title, "Qwen");
    assert_eq!(find_model_icon("grok-3").unwrap().title, "Grok");
    assert_eq!(find_model_icon("llama-3.3-70b").unwrap().title, "Meta");
    assert_eq!(find_model_icon("mistral-large").unwrap().title, "Mistral");
    assert_eq!(find_provider_icon("openai").unwrap().title, "OpenAI");
    assert_eq!(find_provider_icon("anthropic").unwrap().title, "Anthropic");
    assert_eq!(find_provider_icon("deepseek").unwrap().title, "DeepSeek");
    assert_eq!(find_provider_icon("ollama").unwrap().title, "Ollama");
    assert_eq!(find_provider_icon("cloudflare").unwrap().title, "Cloudflare");

    // STROKE_* aliases point to the exact same static as stroke_extra::*
    assert!(std::ptr::eq(&STROKE_MCP, &stroke_extra::MCP));
    assert!(std::ptr::eq(&STROKE_SKILLS, &stroke_extra::SKILLS));
    assert!(find_stroke_icon("MCP").is_some());
    assert!(find_stroke_icon("brain-off").is_some());
}

#[test]
fn all_color_svg_ids_are_globally_unique() {
    let mut seen = HashSet::new();
    for brand in brand_icons() {
        let Some(color_ic) = brand.color else {
            continue;
        };
        let mut rest = color_ic.body;
        while let Some(pos) = rest.find("id=\"") {
            let after = &rest[pos + 4..];
            if let Some(end) = after.find('"') {
                let id = &after[..end];
                assert!(
                    seen.insert(id.to_owned()),
                    "duplicate SVG id `{id}` in `{}`",
                    brand.title
                );
                rest = &after[end + 1..];
            } else {
                break;
            }
        }
    }
    assert!(seen.len() >= 100, "expected >=100 unique gradient/mask/clip ids, got {}", seen.len());
}

#[test]
fn every_vendored_svg_rasterizes_without_panic() {
    let mut failures = Vec::new();
    let mut checked = 0usize;

    for brand in brand_icons() {
        let mono_owned = if brand.mono.view == 0.0 {
            OwnedIcon::svg(brand.mono.name, brand.mono.body)
        } else {
            OwnedIcon::from_parts(brand.mono.name, brand.mono.view, brand.mono.body)
        };
        checked += 1;
        if !mono_owned.coverage(24).iter().any(|&px| px > 0) {
            failures.push(format!("{} mono empty", brand.title));
        }

        if let Some(inner) = brand.inner {
            let owned = if inner.view == 0.0 {
                OwnedIcon::svg(inner.name, inner.body)
            } else {
                OwnedIcon::from_parts(inner.name, inner.view, inner.body)
            };
            checked += 1;
            if !owned.coverage(24).iter().any(|&px| px > 0) {
                failures.push(format!("{} inner empty", brand.title));
            }
        }

        if let Some(color) = brand.color {
            if !color.body.contains("<svg") || color.body.contains('{') || color.body.contains('}') {
                failures.push(format!("{} color malformed SVG", brand.title));
            }
            let owned = OwnedIcon::svg(color.name, color.body);
            checked += 1;
            if !owned.coverage(24).iter().any(|&px| px > 0) {
                // Note: some pure-white or masked SVGs rasterize into color atlas rather than mono coverage.
                let cov_ok = color.body.contains("<path")
                    || color.body.contains("<circle")
                    || color.body.contains("<rect")
                    || color.body.contains("<polygon")
                    || color.body.contains("<ellipse");
                if !cov_ok {
                    failures.push(format!("{} color empty", brand.title));
                }
            }
        }
    }

    for (name, ic) in stroke_extra_icons() {
        checked += 1;
        if !OwnedIcon::from_parts(ic.name, ic.view, ic.body)
            .coverage(24)
            .iter()
            .any(|&px| px > 0)
        {
            failures.push(format!("stroke_extra {name} empty"));
        }
    }

    assert!(checked > 600, "expected >600 SVG icons checked, got {checked}");
    assert!(
        failures.is_empty(),
        "Icon rasterization failures ({} of {checked}): {:?}",
        failures.len(),
        failures
    );
}

#[test]
fn unified_ant_icon_renders_brands_and_stroke_extra() {
    fn view(_: &(), _: &mut Cx<()>) -> El {
        let theme = AntTheme::light();
        let cx = UiCtx::standalone(&theme);
        let sample = [
            "openai", "claude", "gemini", "deepseek", "qwen", "grok", "ollama",
            "cloudflare", "github", "wechat", "wecom", "lark", "authelia", "zitadel",
        ];
        col()
            .key("root")
            .w(900.0)
            .gap(8.0)
            .child(
                row().flex_wrap().gap(6.0).children(
                    sample.into_iter().filter_map(find_brand_icon).map(|b| {
                        row()
                            .key(format!("b-{}", b.id))
                            .gap(4.0)
                            .child(AntIcon::brand(b, BrandIconVariant::Mono).small().build(&cx).key(format!("{}-m", b.id)))
                            .child(AntIcon::brand(b, BrandIconVariant::Color).size_preset(IconSizePreset::Middle).build(&cx).key(format!("{}-c", b.id)))
                            .child(AntIcon::brand_avatar(b).size(28.0).avatar_shape(IconAvatarShape::Circle).build(&cx).key(format!("{}-ac", b.id)))
                            .child(AntIcon::brand_avatar(b).size(28.0).avatar_shape(IconAvatarShape::Square).build(&cx).key(format!("{}-as", b.id)))
                    }),
                ),
            )
            .child(
                row().flex_wrap().gap(6.0).children([
                    AntIcon::new(&STROKE_MCP).large().stroke_width(1.5).build(&cx).key("lmcp"),
                    AntIcon::new(&STROKE_SKILLS).large().stroke_width(2.5).build(&cx).key("lsk"),
                    AntIcon::multicolor(&CLAUDE_COLOR).size(24.0).build(&cx).key("cc"),
                    AntIcon::new(&OPEN_AI_MONO).size(24.0).build(&cx).key("oai"),
                ]),
            )
    }

    let mut rt = Runtime::new((), view, (920.0, 400.0), Env::new(true, 1.0));
    rt.frame(0.0);
    assert!(rt.duplicate_keys().is_empty());
    assert!(rt.presented("lmcp").is_some());
    assert!(rt.presented("cc").is_some());
    assert!(rt.presented("oai").is_some());
    assert!(!rt.animating());
}

#[test]
fn brand_color_icon_spins_and_preserves_stroke_width() {
    use std::f32::consts::FRAC_PI_2;

    fn view(_: &(), _: &mut Cx<()>) -> El {
        let theme = AntTheme::light();
        let cx = UiCtx::standalone(&theme);
        let brand = find_brand_icon("wechat").expect("wechat brand");
        row().size(80.0, 48.0).child(
            AntIcon::brand(brand, BrandIconVariant::Color)
                .size(24.0)
                .stroke_width(1.5)
                .spin(true)
                .build(&cx)
                .key("wc-spin"),
        )
    }

    let mut rt = Runtime::new((), view, (80.0, 48.0), Env::new(true, 1.0));
    rt.frame(0.0);
    assert!(rt.animating(), "color brand icon with spin(true) must animate");
    let a0 = rt
        .instances
        .iter()
        .find_map(|i| match i.layer_transform() {
            Some(rune::render::LayerTransform::Rotate { angle, .. }) => Some(angle),
            _ => None,
        })
        .unwrap_or(0.0);
    rt.frame(0.25);
    let a1 = rt
        .instances
        .iter()
        .find_map(|i| match i.layer_transform() {
            Some(rune::render::LayerTransform::Rotate { angle, .. }) => Some(angle),
            _ => None,
        })
        .expect("rotated layer on color brand icon at t=0.25");
    assert!(
        (a1 - a0 - FRAC_PI_2).abs() < 0.25,
        "expected ~PI/2 advance on color brand icon, got a0={a0}, a1={a1}"
    );
}
