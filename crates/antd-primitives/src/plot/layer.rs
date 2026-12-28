//! Layer protocol, theme palette, cursor pairs, and paint context for [`super::PlotCanvas`].

use std::rc::Rc;

use rune::{Color, ElementShader, ImageFilter, LiveRev, Pixels, Shape};

use antd_tokens::theme::AntTheme;
use antd_tokens::types::hex;

use super::viewport::{AxisRange, AxisScale, PlotTransform, PlotViewport};

/// Built-in visual preset for [`PlotTheme`] derivation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PlotVisualPreset {
    /// Adapts cleanly to the active Ant Design light/dark theme tokens.
    #[default]
    AntStandard,
    /// High-contrast dark instrument console look suited for oscilloscopes and analyzers.
    InstrumentDark,
}

/// Resolved plot palette passed into every [`PlotLayer::paint`] call.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlotTheme {
    pub surface_bg: Color,
    pub grid_major: Color,
    pub grid_minor: Color,
    pub zero_axis: Color,
    pub border: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub crosshair: Color,
    pub playhead: Color,
    pub selection_fill: Color,
    pub selection_border: Color,
    pub cursor_a: Color,
    pub cursor_b: Color,
    pub trigger: Color,
    pub channel_palette: [Color; 6],
}

impl PlotTheme {
    /// Derives a cohesive [`PlotTheme`] from `theme` and `preset`.
    pub fn from_ant(theme: &AntTheme, preset: PlotVisualPreset) -> Self {
        match preset {
            PlotVisualPreset::AntStandard => {
                if theme.dark {
                    Self {
                        surface_bg: theme.color_bg_container,
                        grid_major: Color::WHITE.alpha(0.11),
                        grid_minor: Color::WHITE.alpha(0.045),
                        zero_axis: Color::WHITE.alpha(0.24),
                        border: theme.color_border,
                        text_primary: theme.color_text,
                        text_secondary: theme.color_text_tertiary,
                        crosshair: Color::WHITE.alpha(0.45),
                        playhead: theme.primary.base,
                        selection_fill: theme.primary.base.alpha(0.20),
                        selection_border: theme.primary.base.alpha(0.75),
                        cursor_a: hex(0xFADB14),
                        cursor_b: hex(0x36CFC9),
                        trigger: hex(0xFA8C16),
                        channel_palette: [
                            theme.primary.base,
                            hex(0x52C41A),
                            hex(0xFAAD14),
                            hex(0xEB2F96),
                            hex(0x13C2C2),
                            hex(0x9254DE),
                        ],
                    }
                } else {
                    Self {
                        surface_bg: theme.color_bg_container,
                        grid_major: Color::BLACK.alpha(0.085),
                        grid_minor: Color::BLACK.alpha(0.035),
                        zero_axis: Color::BLACK.alpha(0.22),
                        border: theme.color_border,
                        text_primary: theme.color_text,
                        text_secondary: theme.color_text_tertiary,
                        crosshair: Color::BLACK.alpha(0.35),
                        playhead: theme.primary.base,
                        selection_fill: theme.primary.base.alpha(0.14),
                        selection_border: theme.primary.base.alpha(0.72),
                        cursor_a: hex(0xD48806),
                        cursor_b: hex(0x08979C),
                        trigger: hex(0xFA541C),
                        channel_palette: [
                            theme.primary.base,
                            hex(0x389E0D),
                            hex(0xD48806),
                            hex(0xC41D7F),
                            hex(0x08979C),
                            hex(0x531DAB),
                        ],
                    }
                }
            }
            PlotVisualPreset::InstrumentDark => Self {
                surface_bg: hex(0x0B1016),
                grid_major: hex(0x3A4F63).alpha(0.45),
                grid_minor: hex(0x283847).alpha(0.35),
                zero_axis: hex(0x6E8FA8).alpha(0.55),
                border: hex(0x243445),
                text_primary: hex(0xE6EEF5),
                text_secondary: hex(0x8FA3B5),
                crosshair: hex(0x9FB7CC).alpha(0.55),
                playhead: hex(0x1677FF),
                selection_fill: hex(0x1677FF).alpha(0.20),
                selection_border: hex(0x4096FF).alpha(0.85),
                cursor_a: hex(0xFADB14),
                cursor_b: hex(0x36CFC9),
                trigger: hex(0xFF7A45),
                channel_palette: [
                    hex(0xFADB14), // CH1 yellow (classic scope)
                    hex(0x36CFC9), // CH2 cyan
                    hex(0xFF4D8D), // CH3 magenta
                    hex(0x73D13D), // CH4 lime
                    hex(0x4096FF), // CH5 blue
                    hex(0xFFA940), // CH6 amber
                ],
            },
        }
    }
}

/// Invalidation & painter z-order channel for a [`PlotLayer`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LayerChannel {
    Background,
    #[default]
    Data,
    Overlay,
}

/// Dual A/B measurement cursor positions in data coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlotCursorPair {
    pub x_a: Option<f64>,
    pub x_b: Option<f64>,
    pub y_a: Option<f64>,
    pub y_b: Option<f64>,
}

impl PlotCursorPair {
    /// Absolute horizontal delta `|x_b - x_a|`.
    pub fn delta_x(&self) -> Option<f64> {
        Some((self.x_b? - self.x_a?).abs())
    }

    /// Signed horizontal delta `x_b - x_a`.
    pub fn signed_delta_x(&self) -> Option<f64> {
        Some(self.x_b? - self.x_a?)
    }

    /// Equivalent frequency `1 / |ΔX|` in Hz when `|ΔX| > 1e-12`.
    pub fn freq_hz(&self) -> Option<f64> {
        let dx = self.delta_x()?;
        (dx > 1e-12).then_some(1.0 / dx)
    }

    /// Absolute vertical delta `|y_b - y_a|`.
    pub fn delta_y(&self) -> Option<f64> {
        Some((self.y_b? - self.y_a?).abs())
    }

    /// Signed vertical delta `y_b - y_a`.
    pub fn signed_delta_y(&self) -> Option<f64> {
        Some(self.y_b? - self.y_a?)
    }

    /// Slope `(y_b - y_a) / (x_b - x_a)` when both cursor pairs are set and `|ΔX| > 1e-12`.
    pub fn slope(&self) -> Option<f64> {
        let dx = self.signed_delta_x()?;
        let dy = self.signed_delta_y()?;
        (dx.abs() > 1e-12).then_some(dy / dx)
    }

    pub fn has_any(&self) -> bool {
        self.x_a.is_some() || self.x_b.is_some() || self.y_a.is_some() || self.y_b.is_some()
    }
}

/// Per-paint context passed to [`PlotLayer::paint`].
#[derive(Clone, Copy, Debug)]
pub struct PlotPaintCtx<'a> {
    pub size: [f32; 2],
    pub scale: f32,
    pub viewport: PlotViewport,
    pub transform: PlotTransform,
    pub y_right: Option<AxisRange>,
    pub y_right_scale: AxisScale,
    pub zoom_box_px: Option<[f32; 4]>,
    pub hover_px: Option<[f32; 2]>,
    pub hover_data: Option<[f64; 2]>,
    pub playhead_x: Option<f64>,
    pub selection_x: Option<(f64, f64)>,
    pub cursors: PlotCursorPair,
    pub trigger_level: Option<f32>,
    pub theme: &'a PlotTheme,
}

/// Extensible vector drawing layer executed inside a capacity-recycled Rune `canvas_with_live`.
pub trait PlotLayer: 'static {
    fn id(&self) -> &str;
    fn channel(&self) -> LayerChannel;
    /// Optional external [`LiveRev`] (e.g. from a streaming ring buffer) that wakes this layer
    /// directly without rebuilding `view()`.
    fn external_rev(&self) -> Option<LiveRev> {
        None
    }
    fn paint(&self, ctx: &PlotPaintCtx<'_>, shape: Shape) -> Shape;
}

/// Heterogeneous layer entry accepted by [`super::PlotCanvas`] (vector, CPU/GPU pixel buffer, or
/// custom WGSL fragment shader).
pub enum PlotLayerEntry {
    Vector(Rc<dyn PlotLayer>),
    Pixels {
        id: String,
        pixels: Pixels,
        filter: ImageFilter,
        opacity: f32,
    },
    Shader {
        id: String,
        shader: Box<ElementShader>,
    },
}

impl PlotLayerEntry {
    pub fn vector(layer: impl PlotLayer) -> Self {
        Self::Vector(Rc::new(layer))
    }

    pub fn pixels(id: impl Into<String>, pixels: Pixels) -> Self {
        Self::Pixels {
            id: id.into(),
            pixels,
            filter: ImageFilter::Linear,
            opacity: 1.0,
        }
    }

    pub fn pixels_with(
        id: impl Into<String>,
        pixels: Pixels,
        filter: ImageFilter,
        opacity: f32,
    ) -> Self {
        Self::Pixels {
            id: id.into(),
            pixels,
            filter,
            opacity: opacity.clamp(0.0, 1.0),
        }
    }

    pub fn shader(id: impl Into<String>, shader: ElementShader) -> Self {
        Self::Shader {
            id: id.into(),
            shader: Box::new(shader),
        }
    }
}
