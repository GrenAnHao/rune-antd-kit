//! High-performance, extensible desktop [`AudioWaveform`] widget built strictly atop the public
//! [`antd_primitives::plot`] GPU signal plotting foundation.

mod render;
#[cfg(test)]
mod tests;

use std::rc::Rc;

use rune::{Color, El, StateAccess, Tx};

use antd_primitives::context::UiCtx;
use antd_primitives::plot::{
    MipmapSeries, MultiChannelRing, PlotController, PlotLayer, PlotLayerEntry, PlotViewport,
    PlotVisualPreset,
};
use antd_primitives::primitives::PartModifiers;
use antd_tokens::theme::AntTheme;

/// Semantic sub-parts exposed by [`AudioWaveform`] for [`PartModifiers<AudioWaveformPart>`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AudioWaveformPart {
    Root,
    Toolbar,
    Canvas,
    Ruler,
    DbRuler,
    Minimap,
    CueBar,
    Readout,
}

/// Visual rendering mode for [`AudioWaveform`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AudioWaveformMode {
    #[default]
    Mirror,
    Bars,
    Line,
}

/// Multi-channel layout strategy for stereo/multi-track [`AudioWaveform`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AudioWaveformChannelLayout {
    #[default]
    Stacked,
    Overlay,
}

/// Signal backing source for [`AudioWaveform`].
#[derive(Clone)]
pub enum AudioWaveformSource {
    Static(Vec<MipmapSeries>),
    Live {
        ring: MultiChannelRing,
        window_secs: f64,
    },
}

impl Default for AudioWaveformSource {
    fn default() -> Self {
        Self::Static(Vec::new())
    }
}

/// Highlighted region/marker band displayed behind the audio waveform.
#[derive(Clone, Debug, PartialEq)]
pub struct AudioWaveformRegion {
    pub id: String,
    pub start_secs: f64,
    pub end_secs: f64,
    pub color: Color,
    pub label: Option<String>,
}

impl AudioWaveformRegion {
    pub fn new(id: impl Into<String>, start_secs: f64, end_secs: f64, color: Color) -> Self {
        let (lo, hi) = if start_secs <= end_secs {
            (start_secs, end_secs)
        } else {
            (end_secs, start_secs)
        };
        Self {
            id: id.into(),
            start_secs: lo,
            end_secs: hi,
            color,
            label: None,
        }
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }
}

/// Named time marker flag rendered along the [`AudioWaveform`] timeline and minimap.
#[derive(Clone, Debug, PartialEq)]
pub struct AudioCueMarker {
    pub id: String,
    pub time_secs: f64,
    pub label: String,
    pub color: Option<Color>,
}

impl AudioCueMarker {
    pub fn new(id: impl Into<String>, time_secs: f64, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            time_secs: time_secs.max(0.0),
            label: label.into(),
            color: None,
        }
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

pub type AudioSeekFn = Rc<dyn Fn(StateAccess<'_>, f64, &mut Tx)>;
pub type AudioSelectionFn = Rc<dyn Fn(StateAccess<'_>, Option<(f64, f64)>, &mut Tx)>;
pub type AudioViewportFn = Rc<dyn Fn(StateAccess<'_>, PlotViewport, &mut Tx)>;
pub type AudioPlayToggleFn = Rc<dyn Fn(StateAccess<'_>, bool, &mut Tx)>;
pub type AudioLoopToggleFn = Rc<dyn Fn(StateAccess<'_>, bool, &mut Tx)>;
pub type AudioCueAddFn = Rc<dyn Fn(StateAccess<'_>, AudioCueMarker, &mut Tx)>;
pub type AudioCueSelectFn = Rc<dyn Fn(StateAccess<'_>, AudioCueMarker, &mut Tx)>;

/// Desktop audio waveform editor and real-time streaming monitor built on
/// [`antd_primitives::plot::PlotCanvas`].
pub struct AudioWaveform {
    pub(crate) key: String,
    pub(crate) source: AudioWaveformSource,
    pub(crate) mode: AudioWaveformMode,
    pub(crate) channel_layout: AudioWaveformChannelLayout,
    pub(crate) width: Option<f32>,
    pub(crate) height: f32,
    pub(crate) playhead_secs: Option<f64>,
    pub(crate) default_playhead_secs: Option<f64>,
    pub(crate) playing: Option<bool>,
    pub(crate) selection_secs: Option<Option<(f64, f64)>>,
    pub(crate) default_selection_secs: Option<(f64, f64)>,
    pub(crate) loop_enabled: Option<bool>,
    pub(crate) default_loop_enabled: bool,
    pub(crate) cue_markers: Option<Vec<AudioCueMarker>>,
    pub(crate) regions: Vec<AudioWaveformRegion>,
    pub(crate) show_rms: bool,
    pub(crate) show_toolbar: bool,
    pub(crate) show_ruler: bool,
    pub(crate) show_db_ruler: bool,
    pub(crate) show_minimap: Option<bool>,
    pub(crate) show_cue_bar: Option<bool>,
    pub(crate) show_grid: bool,
    pub(crate) wave_color: Option<Color>,
    pub(crate) progress_color: Option<Color>,
    pub(crate) rms_color: Option<Color>,
    pub(crate) bar_width: f32,
    pub(crate) bar_gap: f32,
    pub(crate) bar_radius: f32,
    pub(crate) preset: PlotVisualPreset,
    pub(crate) controller: Option<PlotController>,
    pub(crate) extra_layers: Vec<PlotLayerEntry>,
    pub(crate) disabled: bool,
    pub(crate) on_seek: Option<AudioSeekFn>,
    pub(crate) on_selection_change: Option<AudioSelectionFn>,
    pub(crate) on_viewport_change: Option<AudioViewportFn>,
    pub(crate) on_play_toggle: Option<AudioPlayToggleFn>,
    pub(crate) on_loop_toggle: Option<AudioLoopToggleFn>,
    pub(crate) on_cue_add: Option<AudioCueAddFn>,
    pub(crate) on_cue_select: Option<AudioCueSelectFn>,
    pub(crate) parts: PartModifiers<AudioWaveformPart>,
}

impl AudioWaveform {
    /// Creates an empty [`AudioWaveform`] identified by `key`.
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            source: AudioWaveformSource::default(),
            mode: AudioWaveformMode::Mirror,
            channel_layout: AudioWaveformChannelLayout::Stacked,
            width: None,
            height: 168.0,
            playhead_secs: None,
            default_playhead_secs: None,
            playing: None,
            selection_secs: None,
            default_selection_secs: None,
            loop_enabled: None,
            default_loop_enabled: true,
            cue_markers: None,
            regions: Vec::new(),
            show_rms: true,
            show_toolbar: true,
            show_ruler: true,
            show_db_ruler: true,
            show_minimap: None,
            show_cue_bar: None,
            show_grid: true,
            wave_color: None,
            progress_color: None,
            rms_color: None,
            bar_width: 3.0,
            bar_gap: 2.0,
            bar_radius: 1.5,
            preset: PlotVisualPreset::AntStandard,
            controller: None,
            extra_layers: Vec::new(),
            disabled: false,
            on_seek: None,
            on_selection_change: None,
            on_viewport_change: None,
            on_play_toggle: None,
            on_loop_toggle: None,
            on_cue_add: None,
            on_cue_select: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn samples(mut self, samples: impl Into<std::sync::Arc<[f32]>>, sample_rate: f64) -> Self {
        self.source = AudioWaveformSource::Static(vec![MipmapSeries::from_audio(samples, sample_rate)]);
        self
    }

    pub fn stereo_samples(
        mut self,
        left: impl Into<std::sync::Arc<[f32]>>,
        right: impl Into<std::sync::Arc<[f32]>>,
        sample_rate: f64,
    ) -> Self {
        self.source = AudioWaveformSource::Static(vec![
            MipmapSeries::from_audio(left, sample_rate),
            MipmapSeries::from_audio(right, sample_rate),
        ]);
        self
    }

    pub fn mipmap_channels(mut self, channels: Vec<MipmapSeries>) -> Self {
        self.source = AudioWaveformSource::Static(channels);
        self
    }

    pub fn live_ring(mut self, ring: MultiChannelRing, window_secs: f64) -> Self {
        self.source = AudioWaveformSource::Live {
            ring,
            window_secs: window_secs.max(0.05),
        };
        self
    }

    pub fn mode(mut self, mode: AudioWaveformMode) -> Self {
        self.mode = mode;
        self
    }

    pub fn channel_layout(mut self, layout: AudioWaveformChannelLayout) -> Self {
        self.channel_layout = layout;
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width.max(160.0));
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(64.0);
        self
    }

    pub fn playhead_secs(mut self, secs: f64) -> Self {
        self.playhead_secs = Some(secs.max(0.0));
        self
    }

    pub fn default_playhead_secs(mut self, secs: f64) -> Self {
        self.default_playhead_secs = Some(secs.max(0.0));
        self
    }

    pub fn playing(mut self, playing: bool) -> Self {
        self.playing = Some(playing);
        self
    }

    pub fn selection_secs(mut self, range: Option<(f64, f64)>) -> Self {
        self.selection_secs = Some(range);
        self
    }

    pub fn default_selection_secs(mut self, range: Option<(f64, f64)>) -> Self {
        self.default_selection_secs = range;
        self
    }

    pub fn regions(mut self, regions: impl Into<Vec<AudioWaveformRegion>>) -> Self {
        self.regions = regions.into();
        self
    }

    pub fn loop_enabled(mut self, enabled: bool) -> Self {
        self.loop_enabled = Some(enabled);
        self
    }

    pub fn default_loop_enabled(mut self, enabled: bool) -> Self {
        self.default_loop_enabled = enabled;
        self
    }

    pub fn cue_markers(mut self, markers: impl Into<Vec<AudioCueMarker>>) -> Self {
        self.cue_markers = Some(markers.into());
        self
    }

    pub fn show_db_ruler(mut self, show: bool) -> Self {
        self.show_db_ruler = show;
        self
    }

    pub fn show_minimap(mut self, show: bool) -> Self {
        self.show_minimap = Some(show);
        self
    }

    pub fn show_cue_bar(mut self, show: bool) -> Self {
        self.show_cue_bar = Some(show);
        self
    }

    pub fn show_rms(mut self, show: bool) -> Self {
        self.show_rms = show;
        self
    }

    pub fn show_toolbar(mut self, show: bool) -> Self {
        self.show_toolbar = show;
        self
    }

    pub fn show_ruler(mut self, show: bool) -> Self {
        self.show_ruler = show;
        self
    }

    pub fn show_grid(mut self, show: bool) -> Self {
        self.show_grid = show;
        self
    }

    pub fn wave_color(mut self, color: Color) -> Self {
        self.wave_color = Some(color);
        self
    }

    pub fn progress_color(mut self, color: Color) -> Self {
        self.progress_color = Some(color);
        self
    }

    pub fn rms_color(mut self, color: Color) -> Self {
        self.rms_color = Some(color);
        self
    }

    pub fn bar_width(mut self, width: f32) -> Self {
        self.bar_width = width.max(1.5);
        self
    }

    pub fn bar_gap(mut self, gap: f32) -> Self {
        self.bar_gap = gap.max(0.5);
        self
    }

    pub fn bar_radius(mut self, radius: f32) -> Self {
        self.bar_radius = radius.max(0.0);
        self
    }

    pub fn preset(mut self, preset: PlotVisualPreset) -> Self {
        self.preset = preset;
        self
    }

    pub fn controller(mut self, ctrl: PlotController) -> Self {
        self.controller = Some(ctrl);
        self
    }

    pub fn extra_layer(mut self, layer: impl PlotLayer) -> Self {
        self.extra_layers.push(PlotLayerEntry::vector(layer));
        self
    }

    pub fn extra_layer_entry(mut self, entry: PlotLayerEntry) -> Self {
        self.extra_layers.push(entry);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_seek<S: 'static>(
        mut self,
        f: impl Fn(&mut S, f64, &mut Tx) + 'static,
    ) -> Self {
        self.on_seek = Some(Rc::new(move |sa, secs, tx| {
            if let Some(s) = sa.cast::<S>() {
                f(s, secs, tx);
            }
        }));
        self
    }

    pub fn on_selection_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, Option<(f64, f64)>, &mut Tx) + 'static,
    ) -> Self {
        self.on_selection_change = Some(Rc::new(move |sa, sel, tx| {
            if let Some(s) = sa.cast::<S>() {
                f(s, sel, tx);
            }
        }));
        self
    }

    pub fn on_viewport_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, PlotViewport, &mut Tx) + 'static,
    ) -> Self {
        self.on_viewport_change = Some(Rc::new(move |sa, vp, tx| {
            if let Some(s) = sa.cast::<S>() {
                f(s, vp, tx);
            }
        }));
        self
    }

    pub fn on_play_toggle<S: 'static>(
        mut self,
        f: impl Fn(&mut S, bool, &mut Tx) + 'static,
    ) -> Self {
        self.on_play_toggle = Some(Rc::new(move |sa, playing, tx| {
            if let Some(s) = sa.cast::<S>() {
                f(s, playing, tx);
            }
        }));
        self
    }

    pub fn on_loop_toggle<S: 'static>(
        mut self,
        f: impl Fn(&mut S, bool, &mut Tx) + 'static,
    ) -> Self {
        self.on_loop_toggle = Some(Rc::new(move |sa, looping, tx| {
            if let Some(s) = sa.cast::<S>() {
                f(s, looping, tx);
            }
        }));
        self
    }

    pub fn on_cue_add<S: 'static>(
        mut self,
        f: impl Fn(&mut S, AudioCueMarker, &mut Tx) + 'static,
    ) -> Self {
        self.on_cue_add = Some(Rc::new(move |sa, marker, tx| {
            if let Some(s) = sa.cast::<S>() {
                f(s, marker, tx);
            }
        }));
        self
    }

    pub fn on_cue_select<S: 'static>(
        mut self,
        f: impl Fn(&mut S, AudioCueMarker, &mut Tx) + 'static,
    ) -> Self {
        self.on_cue_select = Some(Rc::new(move |sa, marker, tx| {
            if let Some(s) = sa.cast::<S>() {
                f(s, marker, tx);
            }
        }));
        self
    }

    pub fn map_root(mut self, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self {
        self.parts.push_root(f);
        self
    }

    pub fn map_part(
        mut self,
        part: AudioWaveformPart,
        f: impl Fn(El, &AntTheme) -> El + 'static,
    ) -> Self {
        self.parts.push_part(part, f);
        self
    }

    pub fn parts(mut self, parts: PartModifiers<AudioWaveformPart>) -> Self {
        self.parts.extend_from(parts);
        self
    }

    /// Builds the interactive [`AudioWaveform`] subtree using the active [`UiCtx`].
    pub fn build(self, cx: &UiCtx) -> El {
        render::build_audio_waveform(self, cx)
    }
}
