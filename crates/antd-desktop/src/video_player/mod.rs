//! Native GPU-accelerated [`VideoPlayer`] widget built atop Rune's zero-copy media playback
//! engine (`rune::Player`, `El::video`, `rune::Thumbnails`, WebVTT/ASS text tracks, chapters,
//! and multi-audio tracks) and `antd-primitives` (`PopupFrame`, `PopupDismiss`, `MenuRow`,
//! `ConcentricRing`, `CircularArc`, `PartModifiers`, `DesktopHost`, `WidgetStore`).
//!
//! # Architecture & Invariants
//! - **Zero-copy native video**: renders frames via `El::video(&player, fit)` across Windows
//!   (Media Foundation / DX12), macOS/iOS (AVFoundation / Metal), Linux (GStreamer / Vulkan),
//!   Android (`MediaCodec`), Web (`<video>`), and deterministic headless `--snap` runs.
//! - **Strict 0-FPS idle**: schedules ~30 Hz progress updates in [`VideoPlayer::tick_poll`] only
//!   while a mounted player is actively playing, seeking, or buffering; paused, ended, ready, and
//!   unmounted players schedule zero frames.
//! - **Instance-isolated state**: keeps playback handles, scrub/volume drag state, popup menus,
//!   and filmstrip thumbnails scoped inside [`WidgetStore`] (zero `thread_local!`), auto-pausing
//!   store-owned players when unmounted.
//! - **Zero-drift drag & Escape rollback**: scrubbing the timeline or volume slider stores the
//!   drag-start value on `Phase::Down`, calls `Player::seek_fast` during pointer motion, commits
//!   exact `Player::seek` on release, and restores the saved start value on `Escape`.

mod controls;
mod filmstrip;
mod local_media;
mod popups;
mod render;
mod scrub;
mod state;
#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use rune::{El, KeyEvent, MediaSource, MediaStream, Pixels, Player, PlayerState, StateAccess, SurfaceFit, Tx, Waker};

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_primitives::store::WidgetStore;
use antd_tokens::theme::AntTheme;

pub use state::{
    VideoChapter, VideoPlaybackSnapshot, VideoPlayerController, format_video_time,
};

/// Default playback speed presets offered by [`VideoPlayer`].
pub const DEFAULT_PLAYBACK_RATES: &[f32] = &[0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0];

/// Semantic sub-parts exposed by [`VideoPlayer`] for [`PartModifiers<VideoPlayerPart>`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VideoPlayerPart {
    /// Outer root container wrapping the stage, optional docked control bar, and filmstrip.
    Root,
    /// Video viewport stage holding the media surface and overlays.
    Stage,
    /// Native GPU video surface element (`El::video`).
    Video,
    /// Top HUD bar displaying title, active chapter, status, and secondary actions.
    TopBar,
    /// Active subtitle/caption overlay pill above the control bar.
    SubtitleOverlay,
    /// Centered play/replay button overlaid on the stage when paused or ended.
    CenterPlayButton,
    /// Transport control bar (overlay or docked below the stage).
    ControlBar,
    /// Interactive timeline scrub bar with chapter ticks and hover preview.
    ScrubBar,
    /// Volume mute button and slider group.
    VolumeControl,
    /// Off-UI-thread thumbnail filmstrip timeline below the player.
    Filmstrip,
    /// Floating thumbnail + timestamp hover preview card.
    PreviewCard,
    /// Elevated selector popup card (`PopupFrame`) for speed, subtitles, chapters, audio, or fit.
    PopupMenu,
    /// Loading, buffering, error, or empty-source overlay inside the stage.
    StatusOverlay,
}

/// Visual placement of the transport control bar relative to the video stage.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum VideoControlsLayout {
    /// Floating dark-cinema gradient control bar anchored to the bottom of the video stage.
    #[default]
    Overlay,
    /// Solid Ant Design themed control bar docked cleanly below the video stage.
    Docked,
}

/// Text-track payload format for [`VideoSubtitleTrack`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum VideoSubtitleFormat {
    /// W3C WebVTT (`WEBVTT`) subtitle track.
    #[default]
    WebVtt,
    /// Advanced SubStation Alpha (`ASS` / `SSA`) styled subtitle track.
    Ass,
}

/// In-memory subtitle/caption track attached to a [`VideoPlayer`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VideoSubtitleTrack {
    pub id: String,
    pub language: String,
    pub label: String,
    pub format: VideoSubtitleFormat,
    pub content: String,
    pub default: bool,
}

impl VideoSubtitleTrack {
    /// Creates an in-memory WebVTT subtitle track.
    pub fn webvtt(
        id: impl Into<String>,
        language: impl Into<String>,
        label: impl Into<String>,
        vtt: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            language: language.into(),
            label: label.into(),
            format: VideoSubtitleFormat::WebVtt,
            content: vtt.into(),
            default: false,
        }
    }

    /// Creates an in-memory ASS/SSA styled subtitle track.
    pub fn ass(
        id: impl Into<String>,
        language: impl Into<String>,
        label: impl Into<String>,
        ass: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            language: language.into(),
            label: label.into(),
            format: VideoSubtitleFormat::Ass,
            content: ass.into(),
            default: false,
        }
    }

    /// Marks this subtitle track as selected by default when the clip opens.
    pub fn default_selected(mut self, enabled: bool) -> Self {
        self.default = enabled;
        self
    }
}

/// Source specification passed to [`VideoPlayer`].
#[derive(Clone)]
pub(crate) enum VideoPlayerBacking {
    None,
    Source {
        source: MediaSource,
        video_only: bool,
    },
    External(Player),
}

pub type VideoPlayToggleFn = Rc<dyn Fn(StateAccess<'_>, bool, &mut Tx)>;
pub type VideoSeekFn = Rc<dyn Fn(StateAccess<'_>, f64, &mut Tx)>;
pub type VideoVolumeChangeFn = Rc<dyn Fn(StateAccess<'_>, f32, &mut Tx)>;
pub type VideoMuteChangeFn = Rc<dyn Fn(StateAccess<'_>, bool, &mut Tx)>;
pub type VideoRateChangeFn = Rc<dyn Fn(StateAccess<'_>, f32, &mut Tx)>;
pub type VideoLoopChangeFn = Rc<dyn Fn(StateAccess<'_>, bool, &mut Tx)>;
pub type VideoFitChangeFn = Rc<dyn Fn(StateAccess<'_>, SurfaceFit, &mut Tx)>;
pub type VideoFullscreenChangeFn = Rc<dyn Fn(StateAccess<'_>, bool, &mut Tx)>;
pub type VideoSubtitleChangeFn = Rc<dyn Fn(StateAccess<'_>, Option<String>, &mut Tx)>;
pub type VideoAudioTrackChangeFn = Rc<dyn Fn(StateAccess<'_>, u64, &mut Tx)>;
pub type VideoChapterSelectFn = Rc<dyn Fn(StateAccess<'_>, VideoChapter, &mut Tx)>;
pub type VideoSourceOpenFn = Rc<dyn Fn(StateAccess<'_>, PathBuf, &mut Tx)>;

/// Native GPU-accelerated desktop video player widget with Ant Design chrome, zero-drift timeline
/// scrubbing, chapter markers, WebVTT/ASS subtitles, multi-audio track switching, frame stepping,
/// filmstrip thumbnails, keyboard shortcuts, and strict 0-FPS idle behavior.
pub struct VideoPlayer {
    pub(crate) key: String,
    pub(crate) backing: VideoPlayerBacking,
    pub(crate) title: Option<String>,
    pub(crate) subtitle: Option<String>,
    pub(crate) poster: Option<Pixels>,
    pub(crate) width: Option<f32>,
    pub(crate) height: Option<f32>,
    pub(crate) aspect_ratio: Option<f32>,
    pub(crate) fit: Option<SurfaceFit>,
    pub(crate) default_fit: SurfaceFit,
    pub(crate) controls_layout: VideoControlsLayout,
    pub(crate) radius: Option<f32>,
    pub(crate) bordered: bool,
    pub(crate) autoplay: bool,
    pub(crate) muted: Option<bool>,
    pub(crate) default_muted: bool,
    pub(crate) volume: Option<f32>,
    pub(crate) default_volume: f32,
    pub(crate) looping: Option<bool>,
    pub(crate) default_looping: bool,
    pub(crate) playback_rate: Option<f32>,
    pub(crate) default_playback_rate: f32,
    pub(crate) rates: Vec<f32>,
    pub(crate) fullscreen: Option<bool>,
    pub(crate) default_fullscreen: bool,
    pub(crate) subtitle_tracks: Vec<VideoSubtitleTrack>,
    pub(crate) chapters: Vec<VideoChapter>,
    pub(crate) show_top_bar: bool,
    pub(crate) show_controls: bool,
    pub(crate) show_center_play: bool,
    pub(crate) show_frame_controls: bool,
    pub(crate) show_filmstrip: bool,
    pub(crate) filmstrip_count: usize,
    pub(crate) show_file_open: bool,
    pub(crate) show_pip: bool,
    pub(crate) show_fit_toggle: bool,
    pub(crate) show_fullscreen: bool,
    pub(crate) show_stats_badge: bool,
    pub(crate) disabled: bool,
    pub(crate) on_play_toggle: Option<VideoPlayToggleFn>,
    pub(crate) on_seek: Option<VideoSeekFn>,
    pub(crate) on_volume_change: Option<VideoVolumeChangeFn>,
    pub(crate) on_mute_change: Option<VideoMuteChangeFn>,
    pub(crate) on_rate_change: Option<VideoRateChangeFn>,
    pub(crate) on_loop_change: Option<VideoLoopChangeFn>,
    pub(crate) on_fit_change: Option<VideoFitChangeFn>,
    pub(crate) on_fullscreen_change: Option<VideoFullscreenChangeFn>,
    pub(crate) on_subtitle_change: Option<VideoSubtitleChangeFn>,
    pub(crate) on_audio_track_change: Option<VideoAudioTrackChangeFn>,
    pub(crate) on_chapter_select: Option<VideoChapterSelectFn>,
    pub(crate) on_source_open: Option<VideoSourceOpenFn>,
    pub(crate) parts: PartModifiers<VideoPlayerPart>,
}

impl VideoPlayer {
    /// Creates an empty [`VideoPlayer`] scoped by `key`.
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            backing: VideoPlayerBacking::None,
            title: None,
            subtitle: None,
            poster: None,
            width: None,
            height: None,
            aspect_ratio: None,
            fit: None,
            default_fit: SurfaceFit::Fit,
            controls_layout: VideoControlsLayout::Overlay,
            radius: None,
            bordered: true,
            autoplay: false,
            muted: None,
            default_muted: true,
            volume: None,
            default_volume: 1.0,
            looping: None,
            default_looping: false,
            playback_rate: None,
            default_playback_rate: 1.0,
            rates: DEFAULT_PLAYBACK_RATES.to_vec(),
            fullscreen: None,
            default_fullscreen: false,
            subtitle_tracks: Vec::new(),
            chapters: Vec::new(),
            show_top_bar: true,
            show_controls: true,
            show_center_play: true,
            show_frame_controls: false,
            show_filmstrip: false,
            filmstrip_count: 8,
            show_file_open: false,
            show_pip: true,
            show_fit_toggle: true,
            show_fullscreen: true,
            show_stats_badge: true,
            disabled: false,
            on_play_toggle: None,
            on_seek: None,
            on_volume_change: None,
            on_mute_change: None,
            on_rate_change: None,
            on_loop_change: None,
            on_fit_change: None,
            on_fullscreen_change: None,
            on_subtitle_change: None,
            on_audio_track_change: None,
            on_chapter_select: None,
            on_source_open: None,
            parts: PartModifiers::new(),
        }
    }

    /// Attaches a window [`Waker`] to the [`WidgetStore`] so mounted [`VideoPlayer`] instances
    /// wake the app immediately when media loads, finishes, fails, changes subtitle cues, or
    /// completes off-thread filmstrip thumbnails.
    pub fn attach_waker(store: &WidgetStore, waker: Waker) {
        state::attach_video_waker(store, waker);
    }

    /// Polls mounted [`VideoPlayer`] instances inside `store`.
    ///
    /// Schedules ~30 Hz wakeups (`33ms`) only while at least one mounted player is actively
    /// playing, seeking, or buffering; pauses unmounted store-owned players and schedules zero
    /// wakes when all players are idle (strict 0-FPS idle).
    pub fn tick_poll(store: &WidgetStore, tx: &mut Tx) -> bool {
        state::tick_video_players(store, tx)
    }

    /// Returns a cloneable [`VideoPlayerController`] handle for driving this player from external
    /// buttons, menus, or keyboard shortcuts in the same `UiCtx` scope.
    pub fn controller(store: WidgetStore, scope: impl Into<String>, key: impl Into<String>) -> VideoPlayerController {
        VideoPlayerController::new(store, scope, key)
    }

    /// Returns a [`VideoPlayerController`] bound to this builder's key and `cx`'s current scope.
    pub fn controller_in(&self, cx: &UiCtx) -> VideoPlayerController {
        VideoPlayerController::new(cx.store().clone(), cx.scope(), self.key.clone())
    }

    /// Forwards a keyboard or hardware [`rune::MediaKey`] event to a specific player controller.
    pub fn handle_key_event(
        store: &WidgetStore,
        scope: &str,
        key: &str,
        ev: &KeyEvent,
        tx: &mut Tx,
    ) -> bool {
        VideoPlayerController::new(store.clone(), scope, key).handle_key(ev, tx)
    }

    /// Sets the video [`MediaSource`] (managed inside `WidgetStore`).
    pub fn source(mut self, source: impl Into<MediaSource>) -> Self {
        self.backing = VideoPlayerBacking::Source {
            source: source.into(),
            video_only: false,
        };
        self
    }

    /// Loads a local video file path (managed inside `WidgetStore`).
    pub fn file(mut self, path: impl Into<PathBuf>) -> Self {
        self.backing = VideoPlayerBacking::Source {
            source: MediaSource::File(path.into()),
            video_only: false,
        };
        self
    }

    /// Loads a remote `http(s)://` or `file://` video URL (managed inside `WidgetStore`).
    pub fn url(mut self, url: impl Into<String>) -> Self {
        self.backing = VideoPlayerBacking::Source {
            source: MediaSource::Url(url.into()),
            video_only: false,
        };
        self
    }

    /// Loads an in-memory container byte slice (e.g., embedded MP4 bytes) with zero temp files.
    pub fn bytes(
        mut self,
        bytes: impl Into<Arc<[u8]>>,
        mime: impl Into<String>,
        ext: impl Into<String>,
    ) -> Self {
        self.backing = VideoPlayerBacking::Source {
            source: MediaSource::Stream(MediaStream::from_bytes(bytes.into(), mime, ext)),
            video_only: false,
        };
        self
    }

    /// Loads a [`MediaStream`] (in-memory bytes, custom `ByteStream`, or live byte stream).
    pub fn stream(mut self, stream: impl Into<MediaStream>) -> Self {
        self.backing = VideoPlayerBacking::Source {
            source: MediaSource::Stream(stream.into()),
            video_only: false,
        };
        self
    }

    /// Marks a source-backed player as video-only (never probes/opens a system audio output).
    pub fn video_only(mut self, video_only: bool) -> Self {
        if let VideoPlayerBacking::Source {
            video_only: ref mut vo,
            ..
        } = self.backing
        {
            *vo = video_only;
        }
        self
    }

    /// Binds an application-owned [`rune::Player`] handle directly.
    pub fn player(mut self, player: Player) -> Self {
        self.backing = VideoPlayerBacking::External(player);
        self
    }

    /// Optional title shown in the top HUD bar.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Optional secondary subtitle/metadata shown alongside the title.
    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// Optional still poster image shown before playback starts or when no source is bound.
    pub fn poster(mut self, poster: Pixels) -> Self {
        self.poster = Some(poster);
        self
    }

    /// Explicit player width in logical points (defaults to fluid `w_full()`).
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width.max(220.0));
        self
    }

    /// Explicit video stage height in logical points (overrides aspect-ratio calculation).
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height.max(120.0));
        self
    }

    /// Preferred stage aspect ratio (`width / height`, e.g. `16.0 / 9.0`).
    pub fn aspect_ratio(mut self, ratio: f32) -> Self {
        if ratio.is_finite() && ratio > 0.2 {
            self.aspect_ratio = Some(ratio.clamp(0.4, 4.0));
        }
        self
    }

    /// Controlled surface fit mode (`Fit`, `Fill`, `Stretch`).
    pub fn fit(mut self, fit: SurfaceFit) -> Self {
        self.fit = Some(fit);
        self
    }

    /// Uncontrolled initial surface fit mode (default `SurfaceFit::Fit`).
    pub fn default_fit(mut self, fit: SurfaceFit) -> Self {
        self.default_fit = fit;
        self
    }

    /// Chooses whether transport controls float over the bottom of the stage (`Overlay`) or sit
    /// cleanly below it (`Docked`).
    pub fn controls_layout(mut self, layout: VideoControlsLayout) -> Self {
        self.controls_layout = layout;
        self
    }

    /// Overrides the outer corner radius (defaults to `theme.border_radius_lg`).
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = Some(radius.max(0.0));
        self
    }

    /// Enables or disables the 1px themed container border (default `true`).
    pub fn bordered(mut self, bordered: bool) -> Self {
        self.bordered = bordered;
        self
    }

    /// Starts playback automatically when a new source mounts (default `false` for 0-FPS idle).
    pub fn autoplay(mut self, autoplay: bool) -> Self {
        self.autoplay = autoplay;
        self
    }

    /// Controlled mute state.
    pub fn muted(mut self, muted: bool) -> Self {
        self.muted = Some(muted);
        self
    }

    /// Uncontrolled initial mute state (default `true`, matching Rune's `Player::new`).
    pub fn default_muted(mut self, muted: bool) -> Self {
        self.default_muted = muted;
        self
    }

    /// Controlled audio gain in `0.0..=1.0`.
    pub fn volume(mut self, volume: f32) -> Self {
        if volume.is_finite() {
            self.volume = Some(volume.clamp(0.0, 1.0));
        }
        self
    }

    /// Uncontrolled initial audio gain in `0.0..=1.0` (default `1.0`).
    pub fn default_volume(mut self, volume: f32) -> Self {
        if volume.is_finite() {
            self.default_volume = volume.clamp(0.0, 1.0);
        }
        self
    }

    /// Controlled loop state.
    pub fn looping(mut self, looping: bool) -> Self {
        self.looping = Some(looping);
        self
    }

    /// Uncontrolled initial loop state (default `false`).
    pub fn default_looping(mut self, looping: bool) -> Self {
        self.default_looping = looping;
        self
    }

    /// Controlled playback speed multiplier (e.g., `1.0`, `1.5`, `2.0`).
    pub fn playback_rate(mut self, rate: f32) -> Self {
        if rate.is_finite() && rate > 0.0 {
            self.playback_rate = Some(rate.clamp(0.1, 16.0));
        }
        self
    }

    /// Uncontrolled initial playback speed multiplier (default `1.0`).
    pub fn default_playback_rate(mut self, rate: f32) -> Self {
        if rate.is_finite() && rate > 0.0 {
            self.default_playback_rate = rate.clamp(0.1, 16.0);
        }
        self
    }

    /// Custom speed menu presets (defaults to `0.25x..=2.0x`).
    pub fn rates(mut self, rates: impl Into<Vec<f32>>) -> Self {
        let filtered: Vec<f32> = rates
            .into()
            .into_iter()
            .filter(|r| r.is_finite() && *r > 0.0)
            .map(|r| r.clamp(0.1, 16.0))
            .collect();
        if !filtered.is_empty() {
            self.rates = filtered;
        }
        self
    }

    /// Controlled expanded/fullscreen toggle state.
    pub fn fullscreen(mut self, fullscreen: bool) -> Self {
        self.fullscreen = Some(fullscreen);
        self
    }

    /// Uncontrolled initial expanded/fullscreen state (default `false`).
    pub fn default_fullscreen(mut self, fullscreen: bool) -> Self {
        self.default_fullscreen = fullscreen;
        self
    }

    /// Attaches one or more WebVTT or ASS/SSA subtitle tracks.
    pub fn subtitle_tracks(mut self, tracks: impl Into<Vec<VideoSubtitleTrack>>) -> Self {
        self.subtitle_tracks = tracks.into();
        self
    }

    /// Appends a single subtitle track.
    pub fn subtitle_track(mut self, track: VideoSubtitleTrack) -> Self {
        self.subtitle_tracks.push(track);
        self
    }

    /// Supplies explicit chapter markers (merged with any embedded container chapters from
    /// `Player::chapters()`).
    pub fn chapters(mut self, chapters: impl Into<Vec<VideoChapter>>) -> Self {
        self.chapters = chapters.into();
        self
    }

    pub fn show_top_bar(mut self, show: bool) -> Self { self.show_top_bar = show; self }
    pub fn show_controls(mut self, show: bool) -> Self { self.show_controls = show; self }
    pub fn show_center_play(mut self, show: bool) -> Self { self.show_center_play = show; self }
    pub fn show_frame_controls(mut self, show: bool) -> Self { self.show_frame_controls = show; self }
    pub fn show_filmstrip(mut self, show: bool) -> Self { self.show_filmstrip = show; self }
    pub fn filmstrip_count(mut self, count: usize) -> Self {
        self.filmstrip_count = count.clamp(2, 24);
        self
    }
    pub fn show_file_open(mut self, show: bool) -> Self { self.show_file_open = show; self }
    pub fn show_pip(mut self, show: bool) -> Self { self.show_pip = show; self }
    pub fn show_fit_toggle(mut self, show: bool) -> Self { self.show_fit_toggle = show; self }
    pub fn show_fullscreen(mut self, show: bool) -> Self { self.show_fullscreen = show; self }
    pub fn show_stats_badge(mut self, show: bool) -> Self { self.show_stats_badge = show; self }
    pub fn disabled(mut self, disabled: bool) -> Self { self.disabled = disabled; self }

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

    pub fn on_play_toggle_any(mut self, f: VideoPlayToggleFn) -> Self {
        self.on_play_toggle = Some(f);
        self
    }

    pub fn on_seek<S: 'static>(mut self, f: impl Fn(&mut S, f64, &mut Tx) + 'static) -> Self {
        self.on_seek = Some(Rc::new(move |sa, secs, tx| {
            if let Some(s) = sa.cast::<S>() {
                f(s, secs, tx);
            }
        }));
        self
    }

    pub fn on_seek_any(mut self, f: VideoSeekFn) -> Self {
        self.on_seek = Some(f);
        self
    }

    pub fn on_volume_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, f32, &mut Tx) + 'static,
    ) -> Self {
        self.on_volume_change = Some(Rc::new(move |sa, vol, tx| {
            if let Some(s) = sa.cast::<S>() {
                f(s, vol, tx);
            }
        }));
        self
    }

    pub fn on_mute_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, bool, &mut Tx) + 'static,
    ) -> Self {
        self.on_mute_change = Some(Rc::new(move |sa, muted, tx| {
            if let Some(s) = sa.cast::<S>() {
                f(s, muted, tx);
            }
        }));
        self
    }

    pub fn on_rate_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, f32, &mut Tx) + 'static,
    ) -> Self {
        self.on_rate_change = Some(Rc::new(move |sa, rate, tx| {
            if let Some(s) = sa.cast::<S>() {
                f(s, rate, tx);
            }
        }));
        self
    }

    pub fn on_loop_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, bool, &mut Tx) + 'static,
    ) -> Self {
        self.on_loop_change = Some(Rc::new(move |sa, looping, tx| {
            if let Some(s) = sa.cast::<S>() {
                f(s, looping, tx);
            }
        }));
        self
    }

    pub fn on_fit_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, SurfaceFit, &mut Tx) + 'static,
    ) -> Self {
        self.on_fit_change = Some(Rc::new(move |sa, fit, tx| {
            if let Some(s) = sa.cast::<S>() {
                f(s, fit, tx);
            }
        }));
        self
    }

    pub fn on_fullscreen_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, bool, &mut Tx) + 'static,
    ) -> Self {
        self.on_fullscreen_change = Some(Rc::new(move |sa, fs, tx| {
            if let Some(s) = sa.cast::<S>() {
                f(s, fs, tx);
            }
        }));
        self
    }

    pub fn on_subtitle_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, Option<String>, &mut Tx) + 'static,
    ) -> Self {
        self.on_subtitle_change = Some(Rc::new(move |sa, sub_id, tx| {
            if let Some(s) = sa.cast::<S>() {
                f(s, sub_id, tx);
            }
        }));
        self
    }

    pub fn on_audio_track_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, u64, &mut Tx) + 'static,
    ) -> Self {
        self.on_audio_track_change = Some(Rc::new(move |sa, track_id, tx| {
            if let Some(s) = sa.cast::<S>() {
                f(s, track_id, tx);
            }
        }));
        self
    }

    pub fn on_chapter_select<S: 'static>(
        mut self,
        f: impl Fn(&mut S, VideoChapter, &mut Tx) + 'static,
    ) -> Self {
        self.on_chapter_select = Some(Rc::new(move |sa, ch, tx| {
            if let Some(s) = sa.cast::<S>() {
                f(s, ch, tx);
            }
        }));
        self
    }

    pub fn on_source_open<S: 'static>(
        mut self,
        f: impl Fn(&mut S, PathBuf, &mut Tx) + 'static,
    ) -> Self {
        self.on_source_open = Some(Rc::new(move |sa, path, tx| {
            if let Some(s) = sa.cast::<S>() {
                f(s, path, tx);
            }
        }));
        self
    }

    /// Attaches a semantic part modifier to one [`VideoPlayerPart`].
    pub fn part(
        mut self,
        part: VideoPlayerPart,
        modifier: impl Fn(El, &AntTheme) -> El + 'static,
    ) -> Self {
        self.parts = self.parts.map_part(part, modifier);
        self
    }

    /// Replaces the full [`PartModifiers<VideoPlayerPart>`] set.
    pub fn parts(mut self, parts: PartModifiers<VideoPlayerPart>) -> Self {
        self.parts = parts;
        self
    }

    /// Builds the interactive [`VideoPlayer`] subtree using the active [`UiCtx`].
    pub fn build(self, cx: &UiCtx) -> El {
        render::build_video_player(self, cx)
    }
}

/// Convenience helper returning whether a [`PlayerState`] indicates active loading.
#[inline]
pub(crate) fn is_loading_state(state: &PlayerState) -> bool {
    matches!(state, PlayerState::Loading)
}
