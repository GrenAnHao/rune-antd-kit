//! General-purpose, extensible, high-refresh-rate GPU signal plotting foundation (`plot`).
//!
//! Designed for audio waveforms, multi-channel industrial oscilloscopes, spectrum analyzers,
//! telemetry traces, and custom GPU visualizers. Runs completely free of `thread_local!` caches
//! and decouples layer invalidation into independent `Background`, `Data`, and `Overlay`
//! [`LiveRev`](rune::LiveRev) channels so live streaming and hover crosshairs render with zero
//! `view()` rebuilds and return strictly to `0` FPS idle when paused.

pub mod canvas;
pub mod controller;
pub mod curve;
pub mod data;
pub mod layer;
pub mod layers;
pub mod ticks;
pub mod viewport;

pub use canvas::{
    AxisConfig, CursorsChangeFn, HoverChangeFn, PlayheadChangeFn, PlotCanvas, PlotDragMode,
    PlotInteraction, PlotPart, SelectionChangeFn, TriggerChangeFn, ViewportChangeFn,
};
pub use controller::PlotController;
pub use curve::CurveInterpolation;
pub use data::{
    MipmapSeries, MultiChannelRing, SampleBin, SignalRingBuffer, TriggerConfig, TriggerEdge,
    TriggerMode, TriggerResult, decimate_lttb, decimate_minmax_slice,
};
pub use layer::{
    LayerChannel, PlotCursorPair, PlotLayer, PlotLayerEntry, PlotPaintCtx, PlotTheme,
    PlotVisualPreset,
};
pub use layers::{
    CursorOverlayLayer, GridLayer, GridStyle, PlotRegion, RegionLayer, TraceLayer, TraceSource,
    WaveformEnvelopeLayer, WaveformSource, WaveformStyle,
};
pub use ticks::{
    AxisTick, AxisUnit, format_axis_value, format_timecode, generate_division_ticks,
    generate_linear_ticks, generate_log10_ticks, nice_step,
};
pub use viewport::{
    AxisRange, AxisScale, ChannelLane, PlotBounds, PlotTransform, PlotViewport, YAxisSide,
};
