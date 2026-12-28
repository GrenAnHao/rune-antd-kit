//! AI model/provider badge ([`ModelBadge`]) powered by `brand_icons` and context-window
//! utilization tag ([`TokenTag`]) with warning/danger threshold coloring.

use antd_primitives::context::UiCtx;
use antd_primitives::icons::{AntIcon, BrandIconVariant};
use antd_primitives::primitives::{CircularArc, CircularArcCap, PartModifiers};
use antd_tokens::alpha_over;
use antd_tokens::types::ComponentSize;
use rune::{Color, El, col, el, row, text};

use crate::brand_icons::{find_brand_icon, find_model_icon, find_provider_icon, stroke_extra};
use crate::locale::DesktopLocale;
use crate::markdown::BlockVariant;

/// Semantic sub-parts exposed by [`ModelBadge`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ModelBadgePart {
    Root,
    Icon,
    Label,
    Provider,
}

/// Compact badge pairing a vendored AI vendor/model vector logo (from `brand_icons`) with a
/// model identifier and optional provider label.
pub struct ModelBadge {
    key: String,
    model: String,
    provider: Option<String>,
    label: Option<String>,
    icon_variant: BrandIconVariant,
    variant: BlockVariant,
    size: ComponentSize,
    show_provider: bool,
    compact: bool,
    parts: PartModifiers<ModelBadgePart>,
}

impl ModelBadge {
    pub fn new(key: impl Into<String>, model: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            model: model.into(),
            provider: None,
            label: None,
            icon_variant: BrandIconVariant::Color,
            variant: BlockVariant::Outlined,
            size: ComponentSize::Small,
            show_provider: false,
            compact: false,
            parts: PartModifiers::new(),
        }
    }

    pub fn provider(mut self, provider: impl Into<String>) -> Self {
        let p = provider.into();
        self.provider = (!p.trim().is_empty()).then_some(p);
        self
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn icon_variant(mut self, variant: BrandIconVariant) -> Self {
        self.icon_variant = variant;
        self
    }

    pub fn variant(mut self, variant: BlockVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn size(mut self, size: ComponentSize) -> Self {
        self.size = size;
        self
    }

    pub fn show_provider(mut self, show: bool) -> Self {
        self.show_provider = show;
        self
    }

    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    pub fn parts(mut self, parts: PartModifiers<ModelBadgePart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let meta = find_model_icon(&self.model)
            .or_else(|| self.provider.as_deref().and_then(find_provider_icon))
            .or_else(|| find_brand_icon(&self.model));

        let (h, px, icon_sz, font_sz) = match self.size {
            ComponentSize::Small => (22.0, 7.0, 13.0, 12.0),
            ComponentSize::Middle => (26.0, 9.0, 15.0, 12.5),
            ComponentSize::Large => (30.0, 11.0, 17.0, 13.5),
        };

        let icon_el = if let Some(m) = meta {
            let mut b = AntIcon::brand(m, self.icon_variant).size(icon_sz);
            if !m.has_color() || self.icon_variant == BrandIconVariant::Mono {
                b = b.color(theme.color_text);
            }
            b.build(cx)
        } else {
            AntIcon::new(&stroke_extra::BOT_PROMPT)
                .size(icon_sz)
                .color(theme.primary.text)
                .build(cx)
        };
        let icon_el = self
            .parts
            .apply_part(ModelBadgePart::Icon, icon_el, theme);

        let display_label = self.label.unwrap_or_else(|| self.model.clone());
        let label_el = text(display_label)
            .font(theme.font_tabular(font_sz).lh((font_sz + 4.0).round()))
            .color(theme.color_text)
            .truncate()
            .shrink_by(1.0);
        let label_el = self
            .parts
            .apply_part(ModelBadgePart::Label, label_el, theme);

        let (outer_bg, _, border_c) = crate::markdown::block_chrome_surfaces(theme, self.variant);
        let mut badge = row()
            .key(self.key)
            .h(h)
            .px(if self.compact { px * 0.7 } else { px })
            .gap(5.0)
            .center_y()
            .radius(h * 0.5)
            .shrink_by(0.0)
            .child(icon_el);

        if !self.compact {
            badge = badge.child(label_el);
            if self.show_provider
                && let Some(prov) = self.provider.or_else(|| meta.map(|m| m.title.to_owned()))
            {
                let prov_el = text(prov)
                    .font(theme.font_sm())
                    .color(theme.color_text_tertiary)
                    .shrink_by(0.0);
                badge = badge.child(
                    self.parts
                        .apply_part(ModelBadgePart::Provider, prov_el, theme),
                );
            }
        }

        match self.variant {
            BlockVariant::Filled => badge = badge.fill(outer_bg),
            BlockVariant::Outlined => {
                badge = badge
                    .fill(if theme.dark {
                        theme.color_bg_elevated
                    } else {
                        theme.color_bg_container
                    })
                    .border(1.0, border_c)
                    .border_layout();
            }
            BlockVariant::Borderless => {}
        }

        self.parts.apply_root(badge, theme)
    }
}

/// Readout display mode for [`TokenTag`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TokenTagMode {
    #[default]
    Used,
    Remained,
}

/// Visual layout style for [`TokenTag`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TokenTagStyle {
    /// Horizontal pill displaying compact `used / max` text and a utilization bar.
    #[default]
    Bar,
    /// Circular anti-aliased [`CircularArc`] indicator paired with tabular readout.
    Ring,
    /// Minimal circular ring indicator with percentage/tooltip.
    Compact,
}

/// Utilization status computed from [`TokenTag`]'s warning/danger thresholds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TokenStatus {
    Normal,
    Warning,
    Danger,
}

/// Semantic sub-parts exposed by [`TokenTag`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TokenTagPart {
    Root,
    Meter,
    Label,
}

/// Displays context-window / token usage with tabular numerals, progress bar or anti-aliased
/// [`CircularArc`] ring, and warning (`>= 70%`) / danger (`>= 90%`) threshold coloring.
pub struct TokenTag {
    key: String,
    used: u64,
    max: u64,
    mode: TokenTagMode,
    style: TokenTagStyle,
    warning_threshold: f32,
    danger_threshold: f32,
    bar_width: f32,
    ring_size: f32,
    parts: PartModifiers<TokenTagPart>,
}

impl TokenTag {
    pub fn new(key: impl Into<String>, used: u64, max: u64) -> Self {
        Self {
            key: key.into(),
            used,
            max: max.max(1),
            mode: TokenTagMode::Used,
            style: TokenTagStyle::Bar,
            warning_threshold: 0.70,
            danger_threshold: 0.90,
            bar_width: 52.0,
            ring_size: 16.0,
            parts: PartModifiers::new(),
        }
    }

    pub fn mode(mut self, mode: TokenTagMode) -> Self {
        self.mode = mode;
        self
    }

    pub fn style(mut self, style: TokenTagStyle) -> Self {
        self.style = style;
        self
    }

    pub fn thresholds(mut self, warning: f32, danger: f32) -> Self {
        let w = warning.clamp(0.0, 1.0);
        let d = danger.clamp(w, 1.0);
        self.warning_threshold = w;
        self.danger_threshold = d;
        self
    }

    pub fn bar_width(mut self, width: f32) -> Self {
        self.bar_width = width.clamp(24.0, 200.0);
        self
    }

    pub fn ring_size(mut self, size: f32) -> Self {
        self.ring_size = size.clamp(12.0, 48.0);
        self
    }

    pub fn parts(mut self, parts: PartModifiers<TokenTagPart>) -> Self {
        self.parts = parts;
        self
    }

    /// Computes normalized utilization ratio `[0.0, 1.0]` and threshold [`TokenStatus`].
    pub fn status(&self) -> (f32, TokenStatus) {
        let ratio = (self.used as f32 / self.max.max(1) as f32).clamp(0.0, 1.0);
        let st = if ratio >= self.danger_threshold {
            TokenStatus::Danger
        } else if ratio >= self.warning_threshold {
            TokenStatus::Warning
        } else {
            TokenStatus::Normal
        };
        (ratio, st)
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().ai;
        let (ratio, status) = self.status();

        let surf_base = if theme.dark {
            theme.color_bg_elevated
        } else {
            theme.color_bg_container
        };
        let (bar_fill, raw_fg, pill_bg, border_c) = match status {
            TokenStatus::Normal => (
                theme.primary.base,
                theme.color_text_secondary,
                alpha_over(theme.color_fill_quaternary, surf_base),
                theme.color_border_secondary,
            ),
            TokenStatus::Warning => (
                theme.warning.base,
                theme.warning.text,
                alpha_over(theme.warning.bg, surf_base),
                theme.warning.border,
            ),
            TokenStatus::Danger => (
                theme.error.base,
                theme.error.text,
                alpha_over(theme.error.bg, surf_base),
                theme.error.border,
            ),
        };
        let fg = super::ensure_aa_contrast(raw_fg, pill_bg, theme.dark);

        let remained = self.max.saturating_sub(self.used);
        let readout = match self.mode {
            TokenTagMode::Used => format!(
                "{} / {}",
                format_compact_tokens(self.used),
                format_compact_tokens(self.max)
            ),
            TokenTagMode::Remained => {
                if remained == 0 {
                    loc.tokens_overload.clone()
                } else {
                    format!("{} {}", loc.tokens_remained, format_compact_tokens(remained))
                }
            }
        };
        let help_text = format!(
            "{}: {} / {} ({:.0}%)",
            loc.tokens_used,
            self.used,
            self.max,
            ratio * 100.0
        );

        let track_color = alpha_over(theme.color_fill_secondary, pill_bg);
        let label_el = text(readout)
            .font(theme.font_tabular(11.5).lh(16.0))
            .color(fg)
            .shrink_by(0.0);
        let label_el = self
            .parts
            .apply_part(TokenTagPart::Label, label_el, theme);

        let mut pill = row()
            .key(self.key.clone())
            .h(24.0)
            .px(8.0)
            .gap(6.0)
            .center_y()
            .radius(12.0)
            .fill(pill_bg)
            .border(1.0, border_c)
            .border_layout()
            .help(help_text)
            .shrink_by(0.0);

        match self.style {
            TokenTagStyle::Bar => {
                let fill_w = (self.bar_width * ratio).max(if ratio > 0.0 { 3.0 } else { 0.0 });
                let meter = col()
                    .key(format!("{}/bar", self.key))
                    .w(self.bar_width)
                    .h(5.0)
                    .radius(2.5)
                    .fill(track_color)
                    .clip_rounded(2.5)
                    .shrink_by(0.0)
                    .child(el().w(fill_w).h(5.0).radius(2.5).fill(bar_fill));
                pill = pill
                    .child(self.parts.apply_part(TokenTagPart::Meter, meter, theme))
                    .child(label_el);
            }
            TokenTagStyle::Ring => {
                let arc = CircularArc::new(self.ring_size, ratio)
                    .stroke_width(2.2)
                    .trail_color(track_color)
                    .active_color(bar_fill)
                    .cap(CircularArcCap::Round)
                    .build_ctx(cx);
                pill = pill
                    .child(self.parts.apply_part(TokenTagPart::Meter, arc, theme))
                    .child(label_el);
            }
            TokenTagStyle::Compact => {
                let arc = CircularArc::new(self.ring_size, ratio)
                    .stroke_width(2.2)
                    .trail_color(track_color)
                    .active_color(bar_fill)
                    .cap(CircularArcCap::Round)
                    .build_ctx(cx);
                let pct = text(format!("{:.0}%", ratio * 100.0))
                    .font(theme.font_tabular(11.0).lh(14.0))
                    .color(fg)
                    .shrink_by(0.0);
                pill = pill
                    .px(6.0)
                    .gap(4.0)
                    .child(self.parts.apply_part(TokenTagPart::Meter, arc, theme))
                    .child(self.parts.apply_part(TokenTagPart::Label, pct, theme));
            }
        }

        self.parts.apply_root(pill, theme)
    }
}

/// Formats token counts compactly (`850`, `12.4K`, `128K`, `1.2M`).
pub fn format_compact_tokens(n: u64) -> String {
    if n >= 1_000_000 {
        let m = n as f64 / 1_000_000.0;
        if (m.round() - m).abs() < 0.05 {
            format!("{m:.0}M")
        } else {
            format!("{m:.1}M")
        }
    } else if n >= 1_000 {
        let k = n as f64 / 1_000.0;
        if k >= 100.0 || (k.round() - k).abs() < 0.05 {
            format!("{k:.0}K")
        } else {
            format!("{k:.1}K")
        }
    } else {
        n.to_string()
    }
}

#[allow(dead_code)]
fn _keep_color(_: Color) {}
