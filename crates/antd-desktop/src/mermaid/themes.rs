//! Lobe UI-parity Mermaid color themes (`lobe-theme` plus 15 named palettes).
//!
//! All color mixes are performed in sRGB via [`antd_tokens::types::mix`] to match CSS
//! `color-mix(in srgb, fg p%, bg)` 1:1, and [`ResolvedMermaidTheme::style`]'s `surface` color is
//! always guaranteed opaque (`a == 1.0`) because `rune-mermaid` computes dark/light polarity,
//! connector halos, and `ink::flatten` fills against `paint.surface`.

use antd_tokens::alpha_over;
use antd_tokens::theme::AntTheme;
use antd_tokens::types::{hex, mix};
use rune::{Color, TextStyle};
use rune_mermaid::{DiagramStyle, FlowchartGeometry};

use super::MermaidVariant;

/// Theme preset for [`super::Mermaid`] and [`super::SyntaxMermaid`].
///
/// Mirrors `@lobehub/ui`'s `MermaidThemeName` (`lobe-theme` plus all 15 built-in palettes).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MermaidTheme {
    /// Adapts dynamically to the active [`AntTheme`] (Light / Dark / primary seed).
    #[default]
    LobeTheme,
    ZincLight,
    ZincDark,
    TokyoNight,
    TokyoNightStorm,
    TokyoNightLight,
    CatppuccinMocha,
    CatppuccinLatte,
    Nord,
    NordLight,
    Dracula,
    GithubLight,
    GithubDark,
    SolarizedLight,
    SolarizedDark,
    OneDark,
}

/// Public metadata for one [`MermaidTheme`] option (mirrors `mermaidThemes` in Lobe UI).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MermaidThemeMeta {
    pub theme: MermaidTheme,
    pub id: &'static str,
    pub display_name: &'static str,
    /// Fixed background swatch color for preset palettes (`None` for dynamic `LobeTheme`).
    pub background: Option<Color>,
}

#[derive(Clone, Copy)]
struct PresetPalette {
    bg: u32,
    fg: u32,
    accent: Option<u32>,
    line: Option<u32>,
    muted: Option<u32>,
}

const fn palette_of(theme: MermaidTheme) -> Option<PresetPalette> {
    match theme {
        MermaidTheme::LobeTheme => None,
        MermaidTheme::ZincLight => Some(PresetPalette {
            bg: 0xFFFFFF,
            fg: 0x27272A,
            accent: None,
            line: None,
            muted: None,
        }),
        MermaidTheme::ZincDark => Some(PresetPalette {
            bg: 0x18181B,
            fg: 0xFAFAFA,
            accent: None,
            line: None,
            muted: None,
        }),
        MermaidTheme::TokyoNight => Some(PresetPalette {
            bg: 0x1A1B26,
            fg: 0xA9B1D6,
            accent: Some(0x7AA2F7),
            line: Some(0x3D59A1),
            muted: Some(0x565F89),
        }),
        MermaidTheme::TokyoNightStorm => Some(PresetPalette {
            bg: 0x24283B,
            fg: 0xA9B1D6,
            accent: Some(0x7AA2F7),
            line: Some(0x3D59A1),
            muted: Some(0x565F89),
        }),
        MermaidTheme::TokyoNightLight => Some(PresetPalette {
            bg: 0xD5D6DB,
            fg: 0x343B58,
            accent: Some(0x34548A),
            line: Some(0x34548A),
            muted: Some(0x9699A3),
        }),
        MermaidTheme::CatppuccinMocha => Some(PresetPalette {
            bg: 0x1E1E2E,
            fg: 0xCDD6F4,
            accent: Some(0xCBA6F7),
            line: Some(0x585B70),
            muted: Some(0x6C7086),
        }),
        MermaidTheme::CatppuccinLatte => Some(PresetPalette {
            bg: 0xEFF1F5,
            fg: 0x4C4F69,
            accent: Some(0x8839EF),
            line: Some(0x9CA0B0),
            muted: Some(0x9CA0B0),
        }),
        MermaidTheme::Nord => Some(PresetPalette {
            bg: 0x2E3440,
            fg: 0xD8DEE9,
            accent: Some(0x88C0D0),
            line: Some(0x4C566A),
            muted: Some(0x616E88),
        }),
        MermaidTheme::NordLight => Some(PresetPalette {
            bg: 0xECEFF4,
            fg: 0x2E3440,
            accent: Some(0x5E81AC),
            line: Some(0xAAB1C0),
            muted: Some(0x7B88A1),
        }),
        MermaidTheme::Dracula => Some(PresetPalette {
            bg: 0x282A36,
            fg: 0xF8F8F2,
            accent: Some(0xBD93F9),
            line: Some(0x6272A4),
            muted: Some(0x6272A4),
        }),
        MermaidTheme::GithubLight => Some(PresetPalette {
            bg: 0xFFFFFF,
            fg: 0x1F2328,
            accent: Some(0x0969DA),
            line: Some(0xD1D9E0),
            muted: Some(0x59636E),
        }),
        MermaidTheme::GithubDark => Some(PresetPalette {
            bg: 0x0D1117,
            fg: 0xE6EDF3,
            accent: Some(0x4493F8),
            line: Some(0x3D444D),
            muted: Some(0x9198A1),
        }),
        MermaidTheme::SolarizedLight => Some(PresetPalette {
            bg: 0xFDF6E3,
            fg: 0x657B83,
            accent: Some(0x268BD2),
            line: Some(0x93A1A1),
            muted: Some(0x93A1A1),
        }),
        MermaidTheme::SolarizedDark => Some(PresetPalette {
            bg: 0x002B36,
            fg: 0x839496,
            accent: Some(0x268BD2),
            line: Some(0x586E75),
            muted: Some(0x586E75),
        }),
        MermaidTheme::OneDark => Some(PresetPalette {
            bg: 0x282C34,
            fg: 0xABB2BF,
            accent: Some(0xC678DD),
            line: Some(0x4B5263),
            muted: Some(0x5C6370),
        }),
    }
}

/// Ordered catalog of all 16 built-in [`MermaidTheme`] entries.
pub fn mermaid_themes() -> &'static [MermaidThemeMeta] {
    use std::sync::OnceLock;
    static THEMES: OnceLock<[MermaidThemeMeta; 16]> = OnceLock::new();
    THEMES.get_or_init(|| {
        [
            MermaidTheme::LobeTheme,
            MermaidTheme::ZincLight,
            MermaidTheme::ZincDark,
            MermaidTheme::TokyoNight,
            MermaidTheme::TokyoNightStorm,
            MermaidTheme::TokyoNightLight,
            MermaidTheme::CatppuccinMocha,
            MermaidTheme::CatppuccinLatte,
            MermaidTheme::Nord,
            MermaidTheme::NordLight,
            MermaidTheme::Dracula,
            MermaidTheme::GithubLight,
            MermaidTheme::GithubDark,
            MermaidTheme::SolarizedLight,
            MermaidTheme::SolarizedDark,
            MermaidTheme::OneDark,
        ]
        .map(|theme| MermaidThemeMeta {
            theme,
            id: theme.id(),
            display_name: theme.display_name(),
            background: theme.background(),
        })
    })
}

impl MermaidTheme {
    /// Canonical string identifier matching Lobe UI's `mermaidThemes[].id`.
    pub const fn id(self) -> &'static str {
        match self {
            Self::LobeTheme => "lobe-theme",
            Self::ZincLight => "zinc-light",
            Self::ZincDark => "zinc-dark",
            Self::TokyoNight => "tokyo-night",
            Self::TokyoNightStorm => "tokyo-night-storm",
            Self::TokyoNightLight => "tokyo-night-light",
            Self::CatppuccinMocha => "catppuccin-mocha",
            Self::CatppuccinLatte => "catppuccin-latte",
            Self::Nord => "nord",
            Self::NordLight => "nord-light",
            Self::Dracula => "dracula",
            Self::GithubLight => "github-light",
            Self::GithubDark => "github-dark",
            Self::SolarizedLight => "solarized-light",
            Self::SolarizedDark => "solarized-dark",
            Self::OneDark => "one-dark",
        }
    }

    /// Human-readable display label matching Lobe UI's `mermaidThemes[].displayName`.
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::LobeTheme => "Lobe Theme",
            Self::ZincLight => "Zinc Light",
            Self::ZincDark => "Zinc Dark",
            Self::TokyoNight => "Tokyo Night",
            Self::TokyoNightStorm => "Tokyo Night Storm",
            Self::TokyoNightLight => "Tokyo Night Light",
            Self::CatppuccinMocha => "Catppuccin Mocha",
            Self::CatppuccinLatte => "Catppuccin Latte",
            Self::Nord => "Nord",
            Self::NordLight => "Nord Light",
            Self::Dracula => "Dracula",
            Self::GithubLight => "Github Light",
            Self::GithubDark => "Github Dark",
            Self::SolarizedLight => "Solarized Light",
            Self::SolarizedDark => "Solarized Dark",
            Self::OneDark => "One Dark",
        }
    }

    /// Fixed background swatch color for preset palettes (`None` for dynamic `LobeTheme`).
    pub fn background(self) -> Option<Color> {
        palette_of(self).map(|p| hex(p.bg))
    }

    /// Parses a Lobe UI theme identifier string into a [`MermaidTheme`].
    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "lobe-theme" => Some(Self::LobeTheme),
            "zinc-light" => Some(Self::ZincLight),
            "zinc-dark" => Some(Self::ZincDark),
            "tokyo-night" => Some(Self::TokyoNight),
            "tokyo-night-storm" => Some(Self::TokyoNightStorm),
            "tokyo-night-light" => Some(Self::TokyoNightLight),
            "catppuccin-mocha" => Some(Self::CatppuccinMocha),
            "catppuccin-latte" => Some(Self::CatppuccinLatte),
            "nord" => Some(Self::Nord),
            "nord-light" => Some(Self::NordLight),
            "dracula" => Some(Self::Dracula),
            "github-light" => Some(Self::GithubLight),
            "github-dark" => Some(Self::GithubDark),
            "solarized-light" => Some(Self::SolarizedLight),
            "solarized-dark" => Some(Self::SolarizedDark),
            "one-dark" => Some(Self::OneDark),
            _ => None,
        }
    }
}

/// Fully resolved colors and [`DiagramStyle`] for rendering a Mermaid diagram and its chrome.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ResolvedMermaidTheme {
    pub(crate) style: DiagramStyle,
    pub(crate) container_bg: Color,
    pub(crate) border: Color,
    pub(crate) text: Color,
    pub(crate) muted: Color,
    pub(crate) accent: Color,
    pub(crate) is_dark: bool,
}

fn ensure_opaque(color: Color, fallback: Color) -> Color {
    if color.a >= 0.999 {
        color
    } else {
        let comp = alpha_over(color, fallback);
        Color { a: 1.0, ..comp }
    }
}

/// Resolves `theme` against the active [`AntTheme`], `variant`, and layout bounds.
pub(crate) fn resolve_mermaid_theme(
    theme: MermaidTheme,
    ant: &AntTheme,
    variant: MermaidVariant,
    max_width: f32,
    min_scale: f32,
    max_items: usize,
    borderless_card: bool,
) -> ResolvedMermaidTheme {
    let base_sz = (ant.font_size - 1.0).clamp(11.0, 16.0);
    let font = TextStyle::new(base_sz, 400.0).lh((base_sz + 5.0).round());
    let base_container = ensure_opaque(ant.color_bg_container, if ant.dark { hex(0x141414) } else { Color::WHITE });
    let clamped_w = if max_width.is_finite() {
        max_width.clamp(240.0, 2400.0)
    } else {
        680.0
    };
    let flowchart = FlowchartGeometry::default().rect_radius(ant.border_radius.clamp(2.0, 8.0));

    let (surface, container_bg, node_fill, node_border, border, line, text, muted, cluster_fill, note_fill, note_border, accent) =
        if let Some(p) = palette_of(theme) {
            let bg = hex(p.bg);
            let fg = hex(p.fg);
            let accent = p.accent.map(hex).unwrap_or(fg);
            let border = mix(fg, bg, 0.20);
            let line = p.line.map(hex).unwrap_or_else(|| mix(fg, bg, 0.50));
            let muted = p.muted.map(hex).unwrap_or_else(|| mix(fg, bg, 0.60));
            let node_fill = mix(fg, bg, 0.04);
            let cluster_fill = fg.alpha(0.05);
            let note_fill = mix(accent, bg, 0.12);
            let note_border = mix(accent, bg, 0.35);
            let outer_bg = match variant {
                MermaidVariant::Filled => bg,
                MermaidVariant::Outlined => bg,
                MermaidVariant::Borderless => Color::TRANSPARENT,
            };
            (
                bg,
                outer_bg,
                node_fill,
                border,
                border,
                line,
                fg,
                muted,
                cluster_fill,
                note_fill,
                note_border,
                accent,
            )
        } else {
            let opaque_filled = ensure_opaque(ant.color_fill_quaternary, base_container);
            let surface = match variant {
                MermaidVariant::Filled => opaque_filled,
                MermaidVariant::Outlined | MermaidVariant::Borderless => base_container,
            };
            let outer_bg = match variant {
                MermaidVariant::Filled => opaque_filled,
                MermaidVariant::Outlined => base_container,
                MermaidVariant::Borderless => Color::TRANSPARENT,
            };
            let node_fill = match variant {
                MermaidVariant::Filled => base_container,
                MermaidVariant::Outlined | MermaidVariant::Borderless => {
                    ensure_opaque(ant.color_fill_tertiary, base_container)
                }
            };
            let node_border = ensure_opaque(ant.color_border, base_container);
            let border = ant.color_border;
            let line = ant.color_text_secondary;
            let text = ant.color_text;
            let muted = ant.color_text_tertiary;
            let cluster_fill = ant.color_text.alpha(if ant.dark { 0.04 } else { 0.03 });
            let note_fill = ensure_opaque(ant.warning.bg, surface);
            let note_border = ensure_opaque(ant.warning.border, surface);
            let accent = ant.primary.base;
            (
                surface,
                outer_bg,
                node_fill,
                node_border,
                border,
                line,
                text,
                muted,
                cluster_fill,
                note_fill,
                note_border,
                accent,
            )
        };

    let surface_border = if borderless_card {
        Color::TRANSPARENT
    } else {
        border
    };
    let is_dark = surface.to_oklab()[0] < 0.5;
    let mut style = DiagramStyle::neutral(is_dark);
    style.text = text;
    style.muted = muted;
    style.surface = surface;
    style.surface_border = surface_border;
    style.node_fill = node_fill;
    style.node_border = node_border;
    style.line = line;
    style.cluster_fill = cluster_fill;
    style.note_fill = note_fill;
    style.note_border = note_border;
    style.font = font;
    style.max_width = clamped_w;
    let style = style
        .min_scale(min_scale)
        .max_items(max_items)
        .flowchart_geometry(flowchart);

    ResolvedMermaidTheme {
        style,
        container_bg,
        border,
        text,
        muted,
        accent,
        is_dark,
    }
}
