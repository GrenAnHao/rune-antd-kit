//! Ant Design token-backed styling for [`super::Markdown`].

use antd_tokens::theme::AntTheme;
use rune::{Color, TextStyle};
use rune_kit_core::MarkdownStyle;
use rune_kit_core::syntax::{Syntax, SyntaxTheme};

use super::MarkdownVariant;
use super::block_chrome::{BlockVariant, resolve_block_surfaces};

/// Typography scale multipliers for [`super::Markdown`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MarkdownTypography {
    pub font_size: f32,
    pub line_height: f32,
    pub header_multiple: f32,
    pub margin_multiple: f32,
}

impl Default for MarkdownTypography {
    fn default() -> Self {
        Self::for_variant(MarkdownVariant::Default)
    }
}

impl MarkdownTypography {
    /// Returns the default typography multipliers for `variant`.
    pub const fn for_variant(variant: MarkdownVariant) -> Self {
        match variant {
            MarkdownVariant::Default => Self {
                font_size: 16.0,
                line_height: 1.8,
                header_multiple: 1.0,
                margin_multiple: 2.0,
            },
            MarkdownVariant::Chat => Self {
                font_size: 14.0,
                line_height: 1.6,
                header_multiple: 0.25,
                margin_multiple: 1.0,
            },
        }
    }
}

/// Builds a [`SyntaxTheme`] aligned with Ant Design dark and light palettes.
pub(crate) fn build_syntax_theme(ant: &AntTheme) -> SyntaxTheme {
    let mut s = SyntaxTheme::neutral(ant.dark);
    if ant.dark {
        s = s
            .with(Syntax::Keyword, Color::srgb(0xC678DD))
            .with(Syntax::String, Color::srgb(0x98C379))
            .with(Syntax::Number, Color::srgb(0xD19A66))
            .with(Syntax::Comment, Color::srgb(0x7F848E))
            .with(Syntax::Type, Color::srgb(0xE5C07B))
            .with(Syntax::Function, Color::srgb(0x61AFEF))
            .with(Syntax::Property, Color::srgb(0xE06C75))
            .with(Syntax::Punctuation, ant.color_text_secondary)
            .with(Syntax::Inserted, ant.success.base)
            .with(Syntax::Deleted, ant.error.text)
            .with(Syntax::Parameter, ant.color_text)
            .with(Syntax::Heading, Color::srgb(0xE06C75))
            .with(Syntax::Link, ant.link.base)
            .with(Syntax::Operator, Color::srgb(0x56B6C2))
            .with(Syntax::Regex, Color::srgb(0x56B6C2))
            .with(Syntax::Attribute, Color::srgb(0xD19A66))
            .with(Syntax::Variable, Color::srgb(0xE06C75));
    } else {
        s = s
            .with(Syntax::Keyword, Color::srgb(0x722ED1))
            .with(Syntax::String, Color::srgb(0x389E0D))
            .with(Syntax::Number, Color::srgb(0xD46B08))
            .with(Syntax::Comment, ant.color_text_tertiary)
            .with(Syntax::Type, Color::srgb(0x096DD9))
            .with(Syntax::Function, Color::srgb(0x1677FF))
            .with(Syntax::Property, Color::srgb(0xCF1322))
            .with(Syntax::Punctuation, ant.color_text_secondary)
            .with(Syntax::Inserted, ant.success.base)
            .with(Syntax::Deleted, ant.error.text)
            .with(Syntax::Parameter, ant.color_text)
            .with(Syntax::Heading, Color::srgb(0xCF1322))
            .with(Syntax::Link, ant.link.base)
            .with(Syntax::Operator, Color::srgb(0x08979C))
            .with(Syntax::Regex, Color::srgb(0x08979C))
            .with(Syntax::Attribute, Color::srgb(0xD46B08))
            .with(Syntax::Variable, Color::srgb(0xC41D7F));
    }
    s
}

/// Resolves a [`MarkdownStyle`] from `ant`, `variant`, typography multipliers,
/// `code_variant`, and the available inner text width.
///
/// Always configures `rune-kit-core` with `code_block_border = Color::TRANSPARENT` and
/// `code_block_radius = 0.0` so the outer universal [`super::BlockChrome`] owns the single card
/// border, radius, and rounded clipping (zero double nested borders), while passing an opaque
/// composited RGB `opaque_code_fill` so `diff()` row blending stays accurate in Light & Dark mode.
pub(crate) fn build_markdown_style(
    ant: &AntTheme,
    variant: MarkdownVariant,
    typography: MarkdownTypography,
    code_variant: BlockVariant,
    avail_width: Option<f32>,
    math_scale: f32,
    enable_link_icons: bool,
) -> MarkdownStyle {
    let base = MarkdownStyle::neutral(ant.dark);
    let fs = if typography.font_size.is_finite() {
        typography.font_size.clamp(10.0, 40.0)
    } else {
        MarkdownTypography::for_variant(variant).font_size
    };
    let lh_mult = if typography.line_height.is_finite() {
        typography.line_height.clamp(1.1, 3.0)
    } else {
        MarkdownTypography::for_variant(variant).line_height
    };
    let hm = if typography.header_multiple.is_finite() {
        typography.header_multiple.clamp(0.0, 3.0)
    } else {
        MarkdownTypography::for_variant(variant).header_multiple
    };
    let mm = if typography.margin_multiple.is_finite() {
        typography.margin_multiple.clamp(0.25, 4.0)
    } else {
        MarkdownTypography::for_variant(variant).margin_multiple
    };

    let body_base = base.body_text_style();
    let body_font = TextStyle {
        size: fs,
        weight: 400.0,
        line_height: (fs * lh_mult).round(),
        ..body_base
    };
    let heading_font = |size: f32| TextStyle {
        size,
        weight: 650.0,
        line_height: (size * 1.25).round(),
        ..body_base
    };

    let h1 = fs * (1.0 + 1.5 * hm);
    let h2 = fs * (1.0 + hm);
    let h3 = fs * (1.0 + 0.5 * hm);
    let h4 = fs * (1.0 + 0.25 * hm);
    let h5 = fs;
    let h6 = fs;

    let (_, opaque_code_fill, _) = resolve_block_surfaces(ant, code_variant);
    let code_size = (fs * 0.875).clamp(11.0, 16.0);
    let code_lh = (code_size * 1.58).round();
    let code_font = TextStyle {
        size: code_size,
        weight: 400.0,
        line_height: code_lh,
        family: rune::Family::Mono,
        ..body_base
    };

    let para_mb = (6.0 * mm).clamp(4.0, 18.0);
    let code_my = (10.0 * mm).clamp(10.0, 20.0);

    let mut style = base
        .text(ant.color_text)
        .muted(ant.color_text_secondary)
        .body_font(body_font)
        .heading_color(ant.color_text)
        .heading_font(1, heading_font(h1))
        .heading_font(2, heading_font(h2))
        .heading_font(3, heading_font(h3))
        .heading_font(4, heading_font(h4))
        .heading_font(5, heading_font(h5))
        .heading_font(6, heading_font(h6))
        .heading_margin(1, (14.0 * mm).clamp(8.0, 28.0), (6.0 * mm).clamp(4.0, 14.0))
        .heading_margin(2, (12.0 * mm).clamp(8.0, 24.0), (5.0 * mm).clamp(4.0, 12.0))
        .heading_margin(3, (10.0 * mm).clamp(6.0, 20.0), (4.0 * mm).clamp(3.0, 10.0))
        .heading_margin(4, (8.0 * mm).clamp(6.0, 16.0), (4.0 * mm).clamp(3.0, 8.0))
        .heading_margin(5, (6.0 * mm).clamp(4.0, 12.0), (3.0 * mm).clamp(2.0, 8.0))
        .heading_margin(6, (6.0 * mm).clamp(4.0, 12.0), (3.0 * mm).clamp(2.0, 8.0))
        .heading_rule(1, ant.color_split, 6.0)
        .heading_rule(2, ant.color_split, 4.0)
        .paragraph_margin(0.0, para_mb)
        .code_margin(code_my, code_my)
        .image_margin(code_my, code_my)
        .list(24.0, 4.0)
        .link(ant.link.base)
        .link_hover(ant.link.hover)
        .link_underline(ant.link.base.alpha(0.45))
        .inline_code_bg(ant.color_fill_tertiary)
        .inline_code_text(ant.color_text)
        .inline_code_font(0.9, 450.0)
        .code_block(opaque_code_fill, Color::TRANSPARENT)
        .code_block_text(ant.color_text)
        .code_block_font(code_font)
        .code_block_padding(12.0, 10.0)
        .code_block_radius(0.0)
        .quote_rule(ant.color_border)
        .quote(ant.color_border, 3.0, 12.0, ant.color_text_secondary)
        .rule(ant.color_split)
        .table(ant.color_border_secondary, ant.color_fill_alter)
        .table_rules(ant.color_border_secondary)
        .table_header_text(ant.color_text)
        .table_header_weight(600.0)
        .table_row_hover(Some(ant.color_fill_quaternary))
        .table_cell_padding(12.0, 8.0)
        .table_radius(ant.border_radius)
        .table_full_width(true)
        .diff(ant.success.bg, ant.error.bg)
        .diff_text(ant.color_text, ant.color_text)
        .diff_hunk(ant.color_text_tertiary)
        .selection(ant.primary.bg)
        .highlight_bg(ant.warning.bg)
        .highlight_current_bg(ant.warning.base.alpha(0.35))
        .highlight_current_ring(Some((ant.warning.base, 1.5)))
        .syntax_theme(build_syntax_theme(ant))
        .syntax_highlight(true)
        .math_scale(math_scale)
        .diagram_surface(
            ant.color_bg_container,
            ant.color_border_secondary,
            ant.color_fill_alter,
        )
        .diagram(
            ant.color_bg_container,
            ant.color_border,
            ant.color_text_secondary,
        );

    if enable_link_icons {
        style = style.link_icons(14.0, 4.0);
    }
    if let Some(w) = avail_width.filter(|w| w.is_finite() && *w > 120.0) {
        style = style.text_width(w).diagram_max_width(w);
    }
    style
}
