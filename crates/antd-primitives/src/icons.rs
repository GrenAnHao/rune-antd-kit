//! Core Ant Design icon component (`AntIcon`), two-tone SVG helper, and core icon statics.

pub use crate::core_icons::*;

use antd_tokens::types::{hex, relative_luminance};
use rune::{AnimPlayback, Color, El, Icon, LoopSpec, el};

use crate::context::UiCtx;
use crate::primitives::IconSource;

/// Baseline stroke width (in SVG viewBox units) for `stroke_width` scaling on `24×24` stroke icons.
pub const DEFAULT_STROKE_WIDTH: f32 = 2.0;

/// Named icon size presets for [`AntIcon`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IconSizePreset {
    /// `14px`
    Small,
    /// `20px`
    Middle,
    /// `24px`
    Large,
}

impl IconSizePreset {
    /// Logical pixel size for this preset.
    #[inline]
    pub const fn px(self) -> f32 {
        match self {
            Self::Small => 14.0,
            Self::Middle => 20.0,
            Self::Large => 24.0,
        }
    }
}

/// Shape of an [`AntIcon`] avatar badge (`Circle` default, `Square` rounded-square).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum IconAvatarShape {
    #[default]
    Circle,
    Square,
}

/// Visual variant of a brand icon descriptor ([`BrandIconMeta`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BrandIconVariant {
    /// Single-color silhouette tinted by the active theme or [`AntIcon::color`].
    Mono,
    /// Multi-color or gradient brand SVG (falls back to `Mono` when unavailable).
    Color,
    /// Inner foreground glyph used by avatar badges (falls back to `Mono` when unavailable).
    Inner,
}

/// Category grouping for vendored brand / service icons.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BrandIconCategory {
    /// AI models, LLM labs, inference providers, and developer tools.
    Ai,
    /// Authentication, SSO, and identity providers.
    Auth,
    /// Team chat, social, and messaging platforms.
    Messaging,
}

/// Metadata descriptor for a vendored brand icon set and its default avatar badge.
#[derive(Clone, Copy, Debug)]
pub struct BrandIconMeta {
    pub id: &'static str,
    pub title: &'static str,
    pub category: BrandIconCategory,
    /// Brand primary background RGB hex (`COLOR_PRIMARY` from `style.ts`).
    pub color_primary: u32,
    pub mono: &'static Icon,
    pub color: Option<&'static Icon>,
    pub inner: Option<&'static Icon>,
    /// Variant used by the official `Avatar.tsx` (`Mono`, `Color`, or `Inner`).
    pub avatar_variant: BrandIconVariant,
    /// Foreground tint RGB hex used for monochrome/inner avatar glyphs (`None` preserves color).
    pub avatar_fg: Option<u32>,
    /// Inner icon-to-avatar size ratio (`iconMultiple`, default `0.75`).
    pub avatar_icon_scale: f32,
}

impl BrandIconMeta {
    /// Resolves the requested variant icon and whether native SVG colors should be preserved.
    pub const fn resolve_icon(&self, variant: BrandIconVariant) -> (&'static Icon, bool) {
        match variant {
            BrandIconVariant::Mono => (self.mono, false),
            BrandIconVariant::Color => match self.color {
                Some(ic) => (ic, true),
                None => (self.mono, false),
            },
            BrandIconVariant::Inner => match self.inner {
                Some(ic) => (ic, false),
                None => (self.mono, false),
            },
        }
    }

    /// Returns `true` when this brand ships an independent multi-color SVG variant.
    pub const fn has_color(&self) -> bool {
        self.color.is_some()
    }

    /// Returns `true` when this brand ships a dedicated inner avatar glyph.
    pub const fn has_inner(&self) -> bool {
        self.inner.is_some()
    }

    /// Primary brand color as linear-sRGB [`Color`].
    #[inline]
    pub fn primary_color(&self) -> Color {
        hex(self.color_primary)
    }
}

fn is_auto_spin_icon(source: &IconSource) -> bool {
    matches!(source.name(), Some("antd-outlined-loading" | "loading"))
}

fn is_color_svg(source: &IconSource) -> bool {
    source.body().is_some_and(|b| {
        b.contains("fill=\"#")
            || b.contains("stroke=\"#")
            || b.contains("stop-color=\"#")
            || b.contains("fill=\"url(")
    })
}

fn may_be_smil_animated(source: &IconSource) -> bool {
    source.body().is_some_and(|b| b.contains("<animate"))
}

/// Renders an official Ant Design SVG icon, runtime [`OwnedIcon`]/`Arc<Icon>`, or custom
/// [`IconSource`] with theme-aware tinting, hover-group tinting, optional GPU-driven spin
/// animation (`LoopSpec::rotation(1.0)`), and monochrome SMIL playback controls.
///
/// Matches `@ant-design/icons`: `LoadingOutlined` (`antd-outlined-loading` / `loading`) spins
/// automatically unless `.spin(false)` is passed, and spinning respects `cx.theme().motion`.
pub struct AntIcon {
    source: IconSource,
    size: f32,
    color: Option<Color>,
    group_color: Option<Color>,
    preserve_colors: bool,
    spin: Option<bool>,
    rotate_deg: Option<f32>,
    stroke_scale: Option<f32>,
    playback: Option<AnimPlayback>,
    anim_fps: Option<f32>,
    avatar_bg: Option<Color>,
    avatar_shape: IconAvatarShape,
    avatar_icon_scale: f32,
    avatar_bordered: Option<bool>,
    label: Option<String>,
}

impl AntIcon {
    pub fn new(source: impl Into<IconSource>) -> Self {
        Self {
            source: source.into(),
            size: 16.0,
            color: None,
            group_color: None,
            preserve_colors: false,
            spin: None,
            rotate_deg: None,
            stroke_scale: None,
            playback: None,
            anim_fps: None,
            avatar_bg: None,
            avatar_shape: IconAvatarShape::Circle,
            avatar_icon_scale: 0.65,
            avatar_bordered: None,
            label: None,
        }
    }

    /// Creates a multi-color / two-tone icon builder that preserves explicit SVG fill colors
    /// instead of overriding them with monochrome `.color(...)`.
    pub fn two_tone(source: impl Into<IconSource>) -> Self {
        Self {
            preserve_colors: true,
            ..Self::new(source)
        }
    }

    /// Semantic alias for [`Self::two_tone`] when rendering multi-color or gradient brand SVGs.
    pub fn multicolor(source: impl Into<IconSource>) -> Self {
        Self::two_tone(source)
    }

    /// Creates an icon for a vendored [`BrandIconMeta`] in the requested [`BrandIconVariant`].
    ///
    /// Preserves native SVG colors only when `variant == Color` and a color SVG exists; otherwise
    /// falls back cleanly to tintable monochrome `Mono`.
    pub fn brand(meta: &BrandIconMeta, variant: BrandIconVariant) -> Self {
        let (icon, preserve) = meta.resolve_icon(variant);
        Self {
            preserve_colors: preserve,
            label: Some(meta.title.to_owned()),
            ..Self::new(icon)
        }
    }

    /// Creates a `32px` circular avatar badge matching a vendored brand's official `Avatar.tsx`.
    pub fn brand_avatar(meta: &BrandIconMeta) -> Self {
        let (icon, preserve) = meta.resolve_icon(meta.avatar_variant);
        Self {
            size: 32.0,
            color: if preserve {
                None
            } else {
                meta.avatar_fg.map(hex)
            },
            preserve_colors: preserve,
            avatar_bg: Some(meta.primary_color()),
            avatar_shape: IconAvatarShape::Circle,
            avatar_icon_scale: meta.avatar_icon_scale,
            avatar_bordered: None,
            label: Some(meta.title.to_owned()),
            ..Self::new(icon)
        }
    }

    /// Explicitly toggles preserving native multi-color / gradient SVG fills.
    pub fn preserve_colors(mut self, preserve: bool) -> Self {
        self.preserve_colors = preserve;
        self
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    /// Sets icon size from a named [`IconSizePreset`] (`Small` 14px / `Middle` 20px / `Large` 24px).
    pub fn size_preset(mut self, preset: IconSizePreset) -> Self {
        self.size = preset.px();
        self
    }

    /// Convenience shortcut for [`IconSizePreset::Small`] (`14px`).
    pub fn small(self) -> Self {
        self.size_preset(IconSizePreset::Small)
    }

    /// Convenience shortcut for [`IconSizePreset::Middle`] (`20px`).
    pub fn middle(self) -> Self {
        self.size_preset(IconSizePreset::Middle)
    }

    /// Convenience shortcut for [`IconSizePreset::Large`] (`24px`).
    pub fn large(self) -> Self {
        self.size_preset(IconSizePreset::Large)
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Icon foreground color while its nearest ancestor `.hover_group_pointer()` is hovered.
    pub fn group_color(mut self, color: Color) -> Self {
        self.group_color = Some(color);
        self
    }

    /// Controls smooth `1.0s` continuous GPU rotation (matching Ant Design `<Icon spin />`).
    ///
    /// When omitted, `LoadingOutlined` (`antd-outlined-loading` / `loading`) spins automatically
    /// matching `@ant-design/icons`; pass `.spin(false)` to disable auto-spin. Respects
    /// `cx.theme().motion`.
    pub fn spin(mut self, spin: bool) -> Self {
        self.spin = Some(spin);
        self
    }

    /// Static clockwise rotation in degrees (matching Ant Design `<Icon rotate={deg} />`).
    pub fn rotate(mut self, degrees: f32) -> Self {
        self.rotate_deg = Some(degrees);
        self
    }

    /// Sets stroke width relative to the `2.0` default baseline (`stroke_scale(sw / 2.0)`).
    /// Non-finite or non-positive values are ignored.
    pub fn stroke_width(mut self, stroke_width: f32) -> Self {
        if stroke_width.is_finite() && stroke_width > 0.0 {
            self.stroke_scale = Some(stroke_width / DEFAULT_STROKE_WIDTH);
        }
        self
    }

    /// Multiplies SVG `stroke-width` on the inner vector icon leaf (`El::icon_stroke_scale`).
    /// Non-finite or non-positive values are ignored.
    pub fn stroke_scale(mut self, scale: f32) -> Self {
        self.stroke_scale = Some(scale);
        self
    }

    /// Configures playback (`play`, `paused`, `progress`, `seconds`, etc.) for monochrome SMIL
    /// animated SVG icons (`El::icon_playback`).
    pub fn playback(mut self, playback: AnimPlayback) -> Self {
        self.playback = Some(playback);
        self
    }

    /// Sets the sampling rate in Hz for monochrome SMIL animated SVG icons (`El::icon_anim_fps`).
    pub fn anim_fps(mut self, fps: f32) -> Self {
        self.anim_fps = Some(fps);
        self
    }

    /// Wraps this icon in an avatar badge container filled with `background`.
    pub fn avatar(mut self, background: Color) -> Self {
        self.avatar_bg = Some(background);
        self
    }

    /// Selects `Circle` (default) or rounded `Square` shape for avatar badge mode.
    pub fn avatar_shape(mut self, shape: IconAvatarShape) -> Self {
        self.avatar_shape = shape;
        self
    }

    /// Sets the inner glyph size ratio inside avatar badge mode (clamped to `0.25..=1.0`).
    pub fn avatar_icon_scale(mut self, scale: f32) -> Self {
        self.avatar_icon_scale = scale.clamp(0.25, 1.0);
        self
    }

    /// Explicitly shows or hides the perimeter ring/border in avatar badge mode.
    ///
    /// When omitted, a subtle `color_border_secondary` ring is added automatically whenever the
    /// avatar background luminance is within `0.08` of `color_bg_container`.
    pub fn avatar_bordered(mut self, bordered: bool) -> Self {
        self.avatar_bordered = Some(bordered);
        self
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let motion_on = theme.motion;
        let wants_spin = self.spin.unwrap_or_else(|| is_auto_spin_icon(&self.source));
        let effective_spin = motion_on && wants_spin;
        let is_custom = self.source.is_custom();
        let is_color = !is_custom && is_color_svg(&self.source);
        let is_smil = !is_custom && !is_color && may_be_smil_animated(&self.source);

        let glyph_size = if self.avatar_bg.is_some() {
            (self.size * self.avatar_icon_scale).max(8.0)
        } else {
            self.size
        };

        let mut glyph = if self.preserve_colors && self.color.is_none() {
            match &self.source {
                IconSource::Static(ic) => rune::icon(*ic, glyph_size),
                IconSource::Dynamic(ow) => rune::icon(ow.clone(), glyph_size),
                IconSource::Custom(_) => self.source.render(cx, glyph_size, theme.color_text),
            }
        } else {
            let color = self.color.unwrap_or(theme.color_text);
            self.source
                .render_with_group_color(cx, glyph_size, color, self.group_color)
        };

        if !is_custom {
            if let Some(scale) = self.stroke_scale
                && scale.is_finite()
                && scale > 0.0
            {
                glyph = glyph.icon_stroke_scale(scale);
            }
            if let Some(fps) = self.anim_fps {
                glyph = glyph.icon_anim_fps(fps);
            }
            if let Some(pb) = self.playback {
                glyph = glyph.icon_playback(pb);
            } else if !motion_on && is_smil {
                glyph = glyph.icon_playback(AnimPlayback::progress(0.0));
            }
        }

        if (is_custom || is_color)
            && (self.spin.is_some() || self.rotate_deg.is_some() || wants_spin)
        {
            let mut wrap = el().size(glyph_size, glyph_size).center().child(glyph);
            if let Some(deg) = self.rotate_deg {
                wrap = wrap.rotate(deg.to_radians());
            }
            if effective_spin {
                wrap = wrap.looping(LoopSpec::rotation(1.0));
            }
            glyph = wrap;
        } else if !is_custom {
            if let Some(deg) = self.rotate_deg {
                glyph = glyph.icon_rotation(deg.to_radians());
            }
            if effective_spin {
                glyph = glyph.looping(LoopSpec::rotation(1.0));
            }
        }

        let mut out = if let Some(bg) = self.avatar_bg {
            let box_sz = self.size.max(12.0);
            let radius = match self.avatar_shape {
                IconAvatarShape::Circle => box_sz * 0.5,
                IconAvatarShape::Square => (box_sz * 0.25).round().max(4.0),
            };
            let needs_ring = self.avatar_bordered.unwrap_or_else(|| {
                (relative_luminance(bg) - relative_luminance(theme.color_bg_container)).abs() < 0.08
            });
            match (self.avatar_shape, needs_ring) {
                // Circular bordered avatar: concentric borderless disks avoid SDF circle aliasing.
                (IconAvatarShape::Circle, true) => {
                    let inner_sz = (box_sz - 2.0).max(4.0);
                    el().size(box_sz, box_sz)
                        .radius(radius)
                        .fill(theme.color_border_secondary)
                        .center()
                        .child(
                            el().size(inner_sz, inner_sz)
                                .radius(inner_sz * 0.5)
                                .fill(bg)
                                .center()
                                .child(glyph),
                        )
                }
                (IconAvatarShape::Square, true) => el()
                    .size(box_sz, box_sz)
                    .radius(radius)
                    .fill(bg)
                    .border(1.0, theme.color_border_secondary)
                    .center()
                    .child(glyph),
                (_, false) => el()
                    .size(box_sz, box_sz)
                    .radius(radius)
                    .fill(bg)
                    .center()
                    .child(glyph),
            }
        } else {
            glyph
        };

        if let Some(label) = self.label {
            out = out.role("img").label(label);
        }
        out
    }
}

/// Builds a recolored two-tone [`IconSource`] from an official two-tone `Icon` asset (`icon/demo/two-tone.tsx`).
pub fn recolor_two_tone(
    name: &'static str,
    icon: &'static Icon,
    primary_hex: &str,
    secondary_hex: &str,
) -> IconSource {
    let mut svg = icon.body.to_owned();
    for pat in ["#1677FF", "#EB2F96", "#52C41A", "#333"] {
        svg = svg.replace(pat, primary_hex);
    }
    for pat in ["#E6F4FF", "#FFF0F6", "#F6FFED", "#E6E6E6"] {
        svg = svg.replace(pat, secondary_hex);
    }
    IconSource::svg(name, svg)
}


#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use rune::{Cx, Env, Runtime, row};

    use super::*;
    use antd_tokens::theme::AntTheme;

    #[test]
    fn ant_icon_renders_static_dynamic_and_custom_icon_sources() {
        struct IconViewState {
            cx: UiCtx,
            dyn_src: IconSource,
            custom_src: IconSource,
        }
        fn view(st: &IconViewState, _: &mut Cx<IconViewState>) -> El {
            row()
                .key("icons-row")
                .size(120.0, 40.0)
                .child(
                    AntIcon::new(&CLOSE)
                        .size(18.0)
                        .color(st.cx.theme().primary.base)
                        .group_color(st.cx.theme().primary.hover)
                        .rotate(90.0)
                        .label("Close icon")
                        .build(&st.cx)
                        .key("ic-static"),
                )
                .child(
                    AntIcon::new(st.dyn_src.clone())
                        .size(18.0)
                        .spin(true)
                        .build(&st.cx)
                        .key("ic-dynamic"),
                )
                .child(
                    AntIcon::new(st.custom_src.clone())
                        .size(20.0)
                        .build(&st.cx),
                )
        }

        let theme = AntTheme::light();
        let cx = UiCtx::standalone(&theme);
        let dyn_src: IconSource = Arc::new(Icon {
            name: "runtime-badge",
            view: 16.0,
            body: r#"<circle cx="8" cy="8" r="6" fill="currentColor"/>"#,
        })
        .into();
        let custom_src = IconSource::custom(|ctx, sz, _| {
            rune::el()
                .key("ic-custom")
                .size(sz, sz)
                .fill(ctx.theme().success.base)
        });

        let mut rt = Runtime::new(
            IconViewState {
                cx,
                dyn_src,
                custom_src,
            },
            view,
            (160.0, 60.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        assert!(rt.duplicate_keys().is_empty());
        let els = rt.elements();
        let static_el = els.iter().find(|e| e.key.as_deref() == Some("ic-static")).unwrap();
        let dyn_el = els.iter().find(|e| e.key.as_deref() == Some("ic-dynamic")).unwrap();
        let custom_el = els.iter().find(|e| e.key.as_deref() == Some("ic-custom")).unwrap();
        assert_eq!((static_el.rect[2], static_el.rect[3]), (18.0, 18.0));
        assert_eq!((dyn_el.rect[2], dyn_el.rect[3]), (18.0, 18.0));
        assert_eq!((custom_el.rect[2], custom_el.rect[3]), (20.0, 20.0));
    }

    static LOADING_TEST_ICON: Icon = Icon {
        name: "antd-outlined-loading",
        view: 16.0,
        body: r#"<path d="M8 2a6 6 0 0 1 6 6" stroke="currentColor" stroke-width="2" fill="none"/>"#,
    };
    static SHORT_LOADING_TEST_ICON: Icon = Icon {
        name: "loading",
        view: 16.0,
        body: r#"<path d="M8 2a6 6 0 0 1 6 6" stroke="currentColor" stroke-width="2" fill="none"/>"#,
    };
    static LOADING_3Q_TEST_ICON: Icon = Icon {
        name: "antd-outlined-loading-3-quarters",
        view: 16.0,
        body: r#"<path d="M8 2a6 6 0 1 1-6 6" stroke="currentColor" stroke-width="2" fill="none"/>"#,
    };

    fn first_glyph_angle<S: 'static>(rt: &Runtime<S>) -> Option<f32> {
        rt.instances
            .iter()
            .find(|i| i.kind() == Some(rune::render::Kind::Glyph))
            .map(|i| i.params[0])
    }

    fn first_layer_rotate_angle<S: 'static>(rt: &Runtime<S>) -> Option<f32> {
        rt.instances.iter().find_map(|i| match i.layer_transform() {
            Some(rune::render::LayerTransform::Rotate { angle, .. }) => Some(angle),
            _ => None,
        })
    }

    #[test]
    fn loading_icon_auto_spins_and_respects_override_and_theme_motion() {
        use std::f32::consts::FRAC_PI_2;

        #[derive(Clone)]
        struct St {
            icon: &'static Icon,
            spin_override: Option<bool>,
            motion: bool,
        }
        fn view(st: &St, _: &mut Cx<St>) -> El {
            let mut theme = AntTheme::light();
            theme.motion = st.motion;
            let cx = UiCtx::standalone(&theme);
            let mut builder = AntIcon::new(st.icon).size(18.0);
            if let Some(sp) = st.spin_override {
                builder = builder.spin(sp);
            }
            row().size(64.0, 40.0).child(builder.build(&cx).key("ic"))
        }

        // 1. Both "antd-outlined-loading" and "loading" auto-spin with advancing glyph angle.
        for ic in [&LOADING_TEST_ICON, &SHORT_LOADING_TEST_ICON] {
            let mut rt = Runtime::new(
                St {
                    icon: ic,
                    spin_override: None,
                    motion: true,
                },
                view,
                (64.0, 40.0),
                Env::new(true, 1.0),
            );
            rt.frame(0.0);
            let a0 = first_glyph_angle(&rt).expect("glyph at t=0");
            assert!(rt.animating(), "expected {} to auto-spin", ic.name);
            rt.frame(0.25);
            let a1 = first_glyph_angle(&rt).expect("glyph at t=0.25");
            assert!(
                (a1 - a0 - FRAC_PI_2).abs() < 0.2,
                "expected ~PI/2 advance for {}, got a0={a0}, a1={a1}",
                ic.name
            );
        }

        // 2. Explicit .spin(false) disables auto-spin and reaches 0-FPS idle.
        let mut rt_off = Runtime::new(
            St {
                icon: &LOADING_TEST_ICON,
                spin_override: Some(false),
                motion: true,
            },
            view,
            (64.0, 40.0),
            Env::new(true, 1.0),
        );
        rt_off.frame(0.0);
        assert!(!rt_off.animating());
        assert!(rt_off.next_wake().is_none());

        // 3. theme.motion = false disables auto-spin and reaches 0-FPS idle.
        let mut rt_reduced = Runtime::new(
            St {
                icon: &LOADING_TEST_ICON,
                spin_override: None,
                motion: false,
            },
            view,
            (64.0, 40.0),
            Env::new(true, 1.0),
        );
        rt_reduced.frame(0.0);
        assert!(!rt_reduced.animating());
        assert!(rt_reduced.next_wake().is_none());

        // 4. antd-outlined-loading-3-quarters must NOT auto-spin unless .spin(true).
        let mut rt_3q = Runtime::new(
            St {
                icon: &LOADING_3Q_TEST_ICON,
                spin_override: None,
                motion: true,
            },
            view,
            (64.0, 40.0),
            Env::new(true, 1.0),
        );
        rt_3q.frame(0.0);
        assert!(!rt_3q.animating());
        assert!(rt_3q.next_wake().is_none());

        let mut rt_3q_spin = Runtime::new(
            St {
                icon: &LOADING_3Q_TEST_ICON,
                spin_override: Some(true),
                motion: true,
            },
            view,
            (64.0, 40.0),
            Env::new(true, 1.0),
        );
        rt_3q_spin.frame(0.0);
        assert!(rt_3q_spin.animating());
    }

    #[test]
    fn two_tone_color_and_custom_icons_support_rotate_and_spin() {
        use std::f32::consts::FRAC_PI_2;

        #[derive(Clone, Copy)]
        enum Mode {
            StaticColor,
            RotateColor,
            SpinColor,
            RotateCustom,
            SpinCustom,
        }
        fn view(mode: &Mode, _: &mut Cx<Mode>) -> El {
            let theme = AntTheme::light();
            let cx = UiCtx::standalone(&theme);
            let color_src = IconSource::svg(
                "color-badge",
                r##"<svg viewBox="0 0 16 16"><circle cx="8" cy="8" r="6" fill="#1677FF"/><rect x="6" y="2" width="4" height="6" fill="#E6F4FF"/></svg>"##,
            );
            let custom_src = IconSource::custom(|ctx, sz, _| {
                rune::el()
                    .key("custom-inner")
                    .size(sz, sz)
                    .fill(ctx.theme().success.base)
                    .child(
                        rune::el()
                            .size(sz * 0.4, sz * 0.25)
                            .fill(ctx.theme().primary.base),
                    )
            });
            let child = match mode {
                Mode::StaticColor => AntIcon::two_tone(color_src).size(20.0).build(&cx),
                Mode::RotateColor => AntIcon::two_tone(color_src).size(20.0).rotate(90.0).build(&cx),
                Mode::SpinColor => AntIcon::two_tone(color_src).size(20.0).spin(true).build(&cx),
                Mode::RotateCustom => AntIcon::new(custom_src).size(20.0).rotate(90.0).build(&cx),
                Mode::SpinCustom => AntIcon::new(custom_src).size(20.0).spin(true).build(&cx),
            };
            row().size(64.0, 40.0).child(child.key("ic"))
        }

        // Static color icon keeps 1-node fast path and 0-FPS idle.
        let mut rt_static = Runtime::new(Mode::StaticColor, view, (64.0, 40.0), Env::new(true, 1.0));
        rt_static.frame(0.0);
        assert!(!rt_static.animating());
        assert!(rt_static.next_wake().is_none());
        let st_el = rt_static.presented("ic").expect("static color icon");
        assert_eq!((st_el.0[2], st_el.0[3]), (20.0, 20.0));
        assert!(first_layer_rotate_angle(&rt_static).is_none());

        // Rotated color icon uses rotated layer at ~PI/2 and stays idle.
        let mut rt_rot = Runtime::new(Mode::RotateColor, view, (64.0, 40.0), Env::new(true, 1.0));
        rt_rot.frame(0.0);
        assert!(!rt_rot.animating());
        assert!(rt_rot.next_wake().is_none());
        let rot = first_layer_rotate_angle(&rt_rot).expect("rotated color layer");
        assert!((rot - FRAC_PI_2).abs() < 0.01, "expected PI/2, got {rot}");

        // Spinning color icon animates and advances rotation angle.
        let mut rt_spin = Runtime::new(Mode::SpinColor, view, (64.0, 40.0), Env::new(true, 1.0));
        rt_spin.frame(0.0);
        assert!(rt_spin.animating());
        let a0 = first_layer_rotate_angle(&rt_spin).unwrap_or(0.0);
        rt_spin.frame(0.25);
        let a1 = first_layer_rotate_angle(&rt_spin).expect("spinning color layer at t=0.25");
        assert!(
            (a1 - a0 - FRAC_PI_2).abs() < 0.25,
            "expected ~PI/2 spin advance on color icon, got a0={a0}, a1={a1}"
        );

        // Custom icon rotate & spin.
        let mut rt_crot = Runtime::new(Mode::RotateCustom, view, (64.0, 40.0), Env::new(true, 1.0));
        rt_crot.frame(0.0);
        assert!(!rt_crot.animating());
        let crot = first_layer_rotate_angle(&rt_crot).expect("rotated custom layer");
        assert!((crot - FRAC_PI_2).abs() < 0.01, "expected PI/2, got {crot}");

        let mut rt_cspin = Runtime::new(Mode::SpinCustom, view, (64.0, 40.0), Env::new(true, 1.0));
        rt_cspin.frame(0.0);
        assert!(rt_cspin.animating());
        let ca0 = first_layer_rotate_angle(&rt_cspin).unwrap_or(0.0);
        rt_cspin.frame(0.25);
        let ca1 = first_layer_rotate_angle(&rt_cspin).expect("spinning custom layer at t=0.25");
        assert!(
            (ca1 - ca0 - FRAC_PI_2).abs() < 0.25,
            "expected ~PI/2 spin advance on custom icon, got ca0={ca0}, ca1={ca1}"
        );
    }

    #[test]
    fn smil_animated_svg_icon_plays_and_respects_playback_and_reduced_motion() {
        #[derive(Clone, Copy)]
        struct St {
            motion: bool,
            playback: Option<AnimPlayback>,
        }
        fn view(st: &St, _: &mut Cx<St>) -> El {
            let mut theme = AntTheme::light();
            theme.motion = st.motion;
            let cx = UiCtx::standalone(&theme);
            let smil_src = IconSource::svg(
                "smil-pulse",
                r#"<svg viewBox="0 0 16 16"><circle cx="8" cy="8" r="4" fill="currentColor"><animate attributeName="r" values="3;6;3" dur="1s" repeatCount="indefinite"/></circle></svg>"#,
            );
            let mut builder = AntIcon::new(smil_src).size(20.0).anim_fps(30.0);
            if let Some(pb) = st.playback {
                builder = builder.playback(pb);
            }
            row().size(64.0, 40.0).child(builder.build(&cx).key("ic-smil"))
        }

        // Auto plays across frames.
        let mut rt_auto = Runtime::new(
            St {
                motion: true,
                playback: None,
            },
            view,
            (64.0, 40.0),
            Env::new(true, 1.0),
        );
        rt_auto.frame(0.0);
        assert!(
            rt_auto.animating() || rt_auto.next_wake().is_some(),
            "expected SMIL icon to animate or schedule wake"
        );

        // Explicit progress holds 0-FPS idle.
        let mut rt_hold = Runtime::new(
            St {
                motion: true,
                playback: Some(AnimPlayback::progress(0.5)),
            },
            view,
            (64.0, 40.0),
            Env::new(true, 1.0),
        );
        rt_hold.frame(0.0);
        assert!(!rt_hold.animating());
        assert!(rt_hold.next_wake().is_none());

        // theme.motion = false holds SMIL icon at t=0 with 0-FPS idle.
        let mut rt_reduced = Runtime::new(
            St {
                motion: false,
                playback: None,
            },
            view,
            (64.0, 40.0),
            Env::new(true, 1.0),
        );
        rt_reduced.frame(0.0);
        assert!(!rt_reduced.animating());
        assert!(rt_reduced.next_wake().is_none());
    }

    #[test]
    fn unified_ant_icon_supports_presets_stroke_width_brand_and_avatar() {
        static BRAND_MONO: Icon = Icon {
            name: "test-brand-mono",
            view: 24.0,
            body: r#"<circle cx="12" cy="12" r="8" fill="currentColor"/>"#,
        };
        static BRAND_COLOR: Icon = Icon::svg(
            "test-brand-color",
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><circle cx="12" cy="12" r="8" fill="#1677FF"/></svg>"##,
        );
        static STROKE_ICON: Icon = Icon {
            name: "test-stroke",
            view: 24.0,
            body: r#"<path d="M4 12H20" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>"#,
        };
        const META_COLOR: BrandIconMeta = BrandIconMeta {
            id: "test-brand",
            title: "TestBrand",
            category: BrandIconCategory::Ai,
            color_primary: 0xFFFFFF,
            mono: &BRAND_MONO,
            color: Some(&BRAND_COLOR),
            inner: None,
            avatar_variant: BrandIconVariant::Color,
            avatar_fg: None,
            avatar_icon_scale: 0.70,
        };
        const META_MONO_ONLY: BrandIconMeta = BrandIconMeta {
            id: "mono-only",
            title: "MonoOnly",
            category: BrandIconCategory::Auth,
            color_primary: 0x000000,
            mono: &BRAND_MONO,
            color: None,
            inner: None,
            avatar_variant: BrandIconVariant::Mono,
            avatar_fg: Some(0xFFFFFF),
            avatar_icon_scale: 0.75,
        };

        assert!(!META_MONO_ONLY.has_color());
        let (fallback, preserve) = META_MONO_ONLY.resolve_icon(BrandIconVariant::Color);
        assert!(std::ptr::eq(fallback, &BRAND_MONO));
        assert!(!preserve);

        fn view(_: &(), _: &mut Cx<()>) -> El {
            let theme = AntTheme::light();
            let cx = UiCtx::standalone(&theme);
            row()
                .size(280.0, 60.0)
                .gap(8.0)
                .child(AntIcon::new(&STROKE_ICON).small().stroke_width(1.5).build(&cx).key("sz-sm"))
                .child(AntIcon::new(&STROKE_ICON).middle().stroke_width(2.0).build(&cx).key("sz-md"))
                .child(AntIcon::new(&STROKE_ICON).large().stroke_width(2.5).build(&cx).key("sz-lg"))
                .child(AntIcon::multicolor(&BRAND_COLOR).size_preset(IconSizePreset::Large).build(&cx).key("mc"))
                .child(AntIcon::brand(&META_COLOR, BrandIconVariant::Color).size(24.0).build(&cx).key("b-col"))
                .child(AntIcon::brand_avatar(&META_COLOR).size(36.0).build(&cx).key("av-circle"))
                .child(
                    AntIcon::brand_avatar(&META_MONO_ONLY)
                        .size(36.0)
                        .avatar_shape(IconAvatarShape::Square)
                        .avatar_bordered(true)
                        .build(&cx)
                        .key("av-sq"),
                )
                .child(
                    AntIcon::new(&STROKE_ICON)
                        .size(32.0)
                        .avatar(theme.primary.base)
                        .avatar_icon_scale(0.6)
                        .color(hex(0xFFFFFF))
                        .label("Custom Avatar")
                        .build(&cx)
                        .key("av-custom"),
                )
        }

        let mut rt = Runtime::new((), view, (320.0, 80.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(rt.duplicate_keys().is_empty());
        assert_eq!(rt.presented("sz-sm").unwrap().0[2], 14.0);
        assert_eq!(rt.presented("sz-md").unwrap().0[2], 20.0);
        assert_eq!(rt.presented("sz-lg").unwrap().0[2], 24.0);
        assert_eq!(rt.presented("av-circle").unwrap().0[2], 36.0);
        assert_eq!(rt.presented("av-sq").unwrap().0[2], 36.0);
        assert_eq!(rt.presented("av-custom").unwrap().0[2], 32.0);
        assert!(!rt.animating());
    }
}
