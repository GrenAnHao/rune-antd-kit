//! Instance-isolated [`WidgetStore`] state, [`VideoPlayerController`], chapter/subtitle track
//! synchronization, and 0-FPS-idle poll scheduler for [`VideoPlayer`].

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use rune::{
    DecodePath, Key, KeyEvent, MediaKey, MediaSource, Player, PlayerState, RenderTier,
    RendererKind, SurfaceFit, ThumbnailPrecision, Thumbnails, Tx, Waker,
};

use antd_primitives::store::WidgetStore;

use crate::locale::VideoPlayerLocale;

use super::local_media::{
    diagnose_local_file_failure, is_sharing_violation_error, is_web_headless_probe_error,
    open_local_file_as_stream, prepare_local_media_source, should_defer_web_video_mount,
};
use super::{VideoPlayerBacking, VideoSubtitleFormat, VideoSubtitleTrack};

pub(crate) const VIDEO_REGISTRY_SCOPE: &str = "__antd_video_player__";
pub(crate) const VIDEO_WAKER_KEY: &str = "__waker__";
pub(crate) const VIDEO_REGISTRY_KEY: &str = "__registry__";

/// Chapter marker displayed on the scrub bar and chapter selector menu.
#[derive(Clone, Debug, PartialEq)]
pub struct VideoChapter {
    pub start_secs: f64,
    pub end_secs: Option<f64>,
    pub title: String,
}

impl VideoChapter {
    /// Creates a chapter starting at `start_secs` with display `title`.
    pub fn new(start_secs: f64, title: impl Into<String>) -> Self {
        Self {
            start_secs: if start_secs.is_finite() {
                start_secs.max(0.0)
            } else {
                0.0
            },
            end_secs: None,
            title: title.into(),
        }
    }

    /// Sets an optional chapter end time in seconds.
    pub fn end_secs(mut self, end_secs: f64) -> Self {
        if end_secs.is_finite() && end_secs >= self.start_secs {
            self.end_secs = Some(end_secs);
        }
        self
    }
}

/// Read-only point-in-time snapshot of a [`VideoPlayer`]'s playback and UI state.
#[derive(Clone, Debug, PartialEq)]
pub struct VideoPlaybackSnapshot {
    pub has_source: bool,
    pub state: PlayerState,
    pub playing: bool,
    pub seeking: bool,
    pub buffering: bool,
    pub time: f64,
    pub presented_time: Option<f64>,
    pub duration: Option<f64>,
    pub frame_duration: Option<f64>,
    pub natural_size: Option<(u32, u32)>,
    pub volume: f32,
    pub muted: bool,
    pub rate: f32,
    pub looping: bool,
    pub fit: SurfaceFit,
    pub active_subtitle_id: Option<String>,
    pub active_audio_track_id: Option<u64>,
    pub active_chapter_title: Option<String>,
    pub decode_path: Option<DecodePath>,
    pub is_live: bool,
    pub is_pip: bool,
    pub fullscreen: bool,
}

/// Floating control menu currently open on a [`VideoPlayer`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum VideoPopupKind {
    #[default]
    None,
    Speed,
    Subtitles,
    AudioTracks,
    Chapters,
    Fit,
}

/// Source identity key preventing needless `Player` recreation across frames.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SourceFingerprint {
    None,
    File(PathBuf, bool),
    Url(String, bool),
    Stream(u64, bool),
    External(rune::native_surface::NativeSurfaceId),
}

impl SourceFingerprint {
    pub(crate) fn from_media_source(source: &MediaSource, video_only: bool) -> Self {
        match source {
            MediaSource::File(p) => Self::File(p.clone(), video_only),
            MediaSource::Url(u) => Self::Url(u.clone(), video_only),
            MediaSource::Stream(s) => Self::Stream(s.id(), video_only),
        }
    }
}

/// Registered subtitle track mapping user-level track IDs to Rune `Player` text-track IDs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BoundSubtitleTrack {
    pub(crate) user_id: String,
    pub(crate) rune_track_id: u64,
    pub(crate) label: String,
    pub(crate) language: String,
}

/// Instance-isolated state kept in [`WidgetStore`] per `(scope, key)`.
#[derive(Clone)]
pub(crate) struct VideoPlayerStoreState {
    pub(crate) fingerprint: SourceFingerprint,
    pub(crate) last_builder_fingerprint: SourceFingerprint,
    pub(crate) has_builder_fingerprint: bool,
    pub(crate) player: Option<Player>,
    pub(crate) owned_player: bool,
    pub(crate) local_override_source: Option<MediaSource>,
    pub(crate) local_override_raw_path: Option<PathBuf>,
    pub(crate) local_override_title: Option<String>,
    pub(crate) sharing_fallback_attempted: bool,
    pub(crate) web_probe_recovered: bool,
    pub(crate) failed_diagnostic: Option<(String, String)>,
    pub(crate) initialized_defaults: bool,
    pub(crate) fit: SurfaceFit,
    pub(crate) fullscreen: bool,
    pub(crate) last_non_zero_volume: f32,
    pub(crate) scrub_target: Option<f64>,
    pub(crate) hover_time: Option<f64>,
    pub(crate) hover_norm: f32,
    pub(crate) active_popup: VideoPopupKind,
    pub(crate) filmstrip: Option<Thumbnails>,
    pub(crate) filmstrip_source: Option<SourceFingerprint>,
    pub(crate) filmstrip_count: usize,
    pub(crate) subtitle_sig: u64,
    pub(crate) bound_subtitles: Vec<BoundSubtitleTrack>,
    pub(crate) active_subtitle_id: Option<String>,
    pub(crate) stage_width: f32,
}

impl Default for VideoPlayerStoreState {
    fn default() -> Self {
        Self {
            fingerprint: SourceFingerprint::None,
            last_builder_fingerprint: SourceFingerprint::None,
            has_builder_fingerprint: false,
            player: None,
            owned_player: false,
            local_override_source: None,
            local_override_raw_path: None,
            local_override_title: None,
            sharing_fallback_attempted: false,
            web_probe_recovered: false,
            failed_diagnostic: None,
            initialized_defaults: false,
            fit: SurfaceFit::Fit,
            fullscreen: false,
            last_non_zero_volume: 1.0,
            scrub_target: None,
            hover_time: None,
            hover_norm: 0.0,
            active_popup: VideoPopupKind::None,
            filmstrip: None,
            filmstrip_source: None,
            filmstrip_count: 0,
            subtitle_sig: 0,
            bound_subtitles: Vec::new(),
            active_subtitle_id: None,
            stage_width: 640.0,
        }
    }
}

#[derive(Clone)]
struct SharedVideoWaker(Waker);

#[derive(Clone)]
struct RegisteredVideoEntry {
    player: Player,
    owned_player: bool,
    filmstrip: Option<Thumbnails>,
    last_seen_epoch: u64,
    last_time: f64,
    last_presented: Option<f64>,
    last_duration: Option<f64>,
    last_state_tag: u8,
    last_seeking: bool,
    last_buffering: bool,
    last_cue_hash: u64,
    last_thumbs_done: usize,
    last_audio_tracks: usize,
    last_chapters: usize,
}

#[derive(Clone, Default)]
struct VideoPlayerRegistry {
    entries: HashMap<(String, String), RegisteredVideoEntry>,
}

pub(crate) fn state_store_key(key: &str) -> String {
    format!("{key}::video_player_state")
}

fn state_tag(s: &PlayerState) -> u8 {
    match s {
        PlayerState::Loading => 0,
        PlayerState::Ready => 1,
        PlayerState::Playing => 2,
        PlayerState::Ended => 3,
        PlayerState::Failed(_) => 4,
        _ => 5,
    }
}

fn hash_bytes(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

pub(crate) fn subtitle_tracks_signature(tracks: &[VideoSubtitleTrack]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for t in tracks {
        for part in [
            t.id.as_bytes(),
            b"|",
            t.language.as_bytes(),
            b"|",
            t.label.as_bytes(),
            b"|",
            t.content.as_bytes(),
            &[t.format as u8, u8::from(t.default)],
        ] {
            for &b in part {
                h ^= u64::from(b);
                h = h.wrapping_mul(0x100000001b3);
            }
        }
    }
    h
}

fn current_waker(store: &WidgetStore) -> Option<Waker> {
    store
        .get::<SharedVideoWaker>(VIDEO_REGISTRY_SCOPE, VIDEO_WAKER_KEY)
        .map(|w| w.0)
}

/// Attaches a window [`Waker`] to all existing and future [`VideoPlayer`] instances in `store`.
pub(crate) fn attach_video_waker(store: &WidgetStore, waker: Waker) {
    store.preserve_scope(VIDEO_REGISTRY_SCOPE);
    store.set_silent(
        VIDEO_REGISTRY_SCOPE,
        VIDEO_WAKER_KEY,
        SharedVideoWaker(waker.clone()),
    );
    store.update_in_place_silent::<VideoPlayerRegistry>(
        VIDEO_REGISTRY_SCOPE,
        VIDEO_REGISTRY_KEY,
        VideoPlayerRegistry::default,
        |reg| {
            for entry in reg.entries.values() {
                entry.player.set_waker(waker.clone());
                if let Some(strip) = &entry.filmstrip {
                    strip.set_waker(waker.clone());
                }
            }
        },
    );
}

/// Registers (or refreshes) a mounted player in the per-`WidgetStore` poll registry.
pub(crate) fn register_mounted_player(
    store: &WidgetStore,
    scope: &str,
    key: &str,
    player: &Player,
    owned_player: bool,
    filmstrip: Option<&Thumbnails>,
) {
    store.preserve_scope(VIDEO_REGISTRY_SCOPE);
    let epoch = store.current_epoch();
    let reg_key = (scope.to_owned(), key.to_owned());
    store.update_in_place_silent::<VideoPlayerRegistry>(
        VIDEO_REGISTRY_SCOPE,
        VIDEO_REGISTRY_KEY,
        VideoPlayerRegistry::default,
        |reg| {
            let cue_hash = player
                .active_text_cue()
                .map_or(0, |c| hash_bytes(c.as_bytes()));
            let thumbs_done = filmstrip.map_or(0, Thumbnails::completed);
            let entry = reg.entries.entry(reg_key).or_insert_with(|| RegisteredVideoEntry {
                player: player.clone(),
                owned_player,
                filmstrip: filmstrip.cloned(),
                last_seen_epoch: epoch,
                last_time: player.time(),
                last_presented: player.presented_time(),
                last_duration: player.duration(),
                last_state_tag: state_tag(&player.state()),
                last_seeking: player.is_seeking(),
                last_buffering: player.is_buffering(),
                last_cue_hash: cue_hash,
                last_thumbs_done: thumbs_done,
                last_audio_tracks: player.audio_tracks().len(),
                last_chapters: player.chapters().len(),
            });
            entry.player = player.clone();
            entry.owned_player = owned_player;
            entry.filmstrip = filmstrip.cloned();
            entry.last_seen_epoch = epoch;
        },
    );
}

/// Polls mounted video players and auto-pauses store-owned players once unmounted.
pub(crate) fn tick_video_players(store: &WidgetStore, tx: &mut Tx) -> bool {
    let cur_epoch = store.current_epoch();
    let mut any_changed = false;
    let mut any_active = false;

    store.update_in_place_silent::<VideoPlayerRegistry>(
        VIDEO_REGISTRY_SCOPE,
        VIDEO_REGISTRY_KEY,
        VideoPlayerRegistry::default,
        |reg| {
            reg.entries.retain(|_, entry| {
                // Keep mounted entries (seen in current or immediately preceding frame epoch).
                let mounted = cur_epoch <= entry.last_seen_epoch.saturating_add(1);
                if !mounted {
                    if entry.owned_player
                        && entry.player.is_playing()
                        && !entry.player.is_picture_in_picture()
                    {
                        entry.player.pause();
                    }
                    return false;
                }
                true
            });

            for entry in reg.entries.values_mut() {
                let p = &entry.player;
                let playing = p.is_playing();
                let seeking = p.is_seeking();
                let buffering = p.is_buffering();
                let decoding_thumbs = entry.filmstrip.as_ref().is_some_and(|s| !s.is_done());
                if playing || seeking || buffering || decoding_thumbs {
                    any_active = true;
                }

                let time = p.time();
                let presented = p.presented_time();
                let duration = p.duration();
                let st_tag = state_tag(&p.state());
                let cue_hash = p
                    .active_text_cue()
                    .map_or(0, |c| hash_bytes(c.as_bytes()));
                let thumbs_done = entry.filmstrip.as_ref().map_or(0, Thumbnails::completed);
                let audio_tracks = p.audio_tracks().len();
                let chapters = p.chapters().len();

                let changed = (time - entry.last_time).abs() > 1e-3
                    || presented != entry.last_presented
                    || duration != entry.last_duration
                    || st_tag != entry.last_state_tag
                    || seeking != entry.last_seeking
                    || buffering != entry.last_buffering
                    || cue_hash != entry.last_cue_hash
                    || thumbs_done != entry.last_thumbs_done
                    || audio_tracks != entry.last_audio_tracks
                    || chapters != entry.last_chapters;

                if changed {
                    entry.last_time = time;
                    entry.last_presented = presented;
                    entry.last_duration = duration;
                    entry.last_state_tag = st_tag;
                    entry.last_seeking = seeking;
                    entry.last_buffering = buffering;
                    entry.last_cue_hash = cue_hash;
                    entry.last_thumbs_done = thumbs_done;
                    entry.last_audio_tracks = audio_tracks;
                    entry.last_chapters = chapters;
                    any_changed = true;
                }
            }
        },
    );

    if any_active {
        tx.wake_after(Duration::from_millis(33));
    }
    any_changed
}

fn create_owned_player(
    src: MediaSource,
    video_only: bool,
    muted: bool,
    volume: f32,
    looping: bool,
    rate: f32,
    waker: Option<Waker>,
    autoplay: bool,
) -> Player {
    let resolved = match src {
        MediaSource::File(path) => prepare_local_media_source(&path),
        other => other,
    };
    let p = if video_only {
        Player::video_only(resolved)
    } else {
        Player::new(resolved)
    };
    p.set_muted(muted);
    p.set_volume(volume);
    p.set_looping(looping);
    p.set_rate(rate);
    if let Some(w) = waker {
        p.set_waker(w);
    }
    if autoplay {
        p.play();
    }
    p
}

/// Reconciles the store-cached [`Player`], defaults, controlled props, subtitle tracks, and
/// filmstrip thumbnail batch for a single [`VideoPlayer`] render pass.
#[allow(clippy::too_many_arguments)]
pub(crate) fn sync_player_state(
    store: &WidgetStore,
    scope: &str,
    key: &str,
    backing: &VideoPlayerBacking,
    autoplay: bool,
    controlled_muted: Option<bool>,
    default_muted: bool,
    controlled_volume: Option<f32>,
    default_volume: f32,
    controlled_looping: Option<bool>,
    default_looping: bool,
    controlled_rate: Option<f32>,
    default_rate: f32,
    controlled_fit: Option<SurfaceFit>,
    default_fit: SurfaceFit,
    controlled_fullscreen: Option<bool>,
    default_fullscreen: bool,
    subtitle_tracks: &[VideoSubtitleTrack],
    show_filmstrip: bool,
    filmstrip_count: usize,
    renderer_kind: RendererKind,
    render_tier: Option<RenderTier>,
    loc: &VideoPlayerLocale,
    lang_tag: &str,
) -> VideoPlayerStoreState {
    let waker = current_waker(store);
    let skey = state_store_key(key);

    store.update_in_place_silent::<VideoPlayerStoreState>(
        scope,
        &skey,
        VideoPlayerStoreState::default,
        |st| {
            if !st.initialized_defaults {
                st.fit = default_fit;
                st.fullscreen = default_fullscreen;
                st.last_non_zero_volume = if default_volume > 0.01 { default_volume } else { 1.0 };
                st.initialized_defaults = true;
            }
            if let Some(f) = controlled_fit {
                st.fit = f;
            }
            if let Some(fs) = controlled_fullscreen {
                st.fullscreen = fs;
            }

            let builder_fp = match backing {
                VideoPlayerBacking::None => SourceFingerprint::None,
                VideoPlayerBacking::Source { source, video_only } => {
                    SourceFingerprint::from_media_source(source, *video_only)
                }
                VideoPlayerBacking::External(p) => SourceFingerprint::External(p.surface().id()),
            };
            // Clear any prior local-picker override whenever the caller updates the builder backing.
            if st.has_builder_fingerprint && st.last_builder_fingerprint != builder_fp {
                st.local_override_source = None;
                st.local_override_raw_path = None;
                st.local_override_title = None;
            }
            st.last_builder_fingerprint = builder_fp.clone();
            st.has_builder_fingerprint = true;

            // Local file picker override takes precedence over builder source until replaced.
            let desired = if let Some(ref src) = st.local_override_source {
                (
                    SourceFingerprint::from_media_source(src, false),
                    Some((src.clone(), false)),
                    None,
                )
            } else {
                match backing {
                    VideoPlayerBacking::None => (builder_fp, None, None),
                    VideoPlayerBacking::Source { source, video_only } => {
                        (builder_fp, Some((source.clone(), *video_only)), None)
                    }
                    VideoPlayerBacking::External(p) => (builder_fp, None, Some(p.clone())),
                }
            };

            let active_local_path: Option<PathBuf> = if st.local_override_source.is_some() {
                st.local_override_raw_path.clone().or_else(|| match &st.local_override_source {
                    Some(MediaSource::File(p)) => Some(p.clone()),
                    _ => None,
                })
            } else {
                match backing {
                    VideoPlayerBacking::Source {
                        source: MediaSource::File(p),
                        ..
                    } => Some(p.clone()),
                    _ => None,
                }
            };

            let (desired_fp, source_spec, ext_player) = desired;
            let mut source_changed = st.fingerprint != desired_fp;
            if source_changed {
                if st.owned_player
                    && let Some(old) = st.player.take()
                {
                    old.pause();
                }
                if let Some(old_strip) = st.filmstrip.take() {
                    old_strip.cancel();
                }
                st.filmstrip_source = None;
                st.scrub_target = None;
                st.hover_time = None;
                st.active_popup = VideoPopupKind::None;
                st.bound_subtitles.clear();
                st.subtitle_sig = 0;
                st.active_subtitle_id = None;
                st.sharing_fallback_attempted = false;
                st.web_probe_recovered = false;
                st.failed_diagnostic = None;
                st.fingerprint = desired_fp.clone();

                if let Some(p) = ext_player {
                    if let Some(w) = waker.clone() {
                        p.set_waker(w);
                    }
                    st.player = Some(p);
                    st.owned_player = false;
                } else if let Some((ref src, video_only)) = source_spec {
                    let p = create_owned_player(
                        src.clone(),
                        video_only,
                        controlled_muted.unwrap_or(default_muted),
                        controlled_volume.unwrap_or(default_volume),
                        controlled_looping.unwrap_or(default_looping),
                        controlled_rate.unwrap_or(default_rate),
                        waker.clone(),
                        autoplay,
                    );
                    st.player = Some(p);
                    st.owned_player = true;
                } else {
                    st.player = None;
                    st.owned_player = false;
                }
            }

            // Bounded one-shot recoveries & cached local-file failure diagnostics on store-owned players.
            if st.owned_player
                && let Some(PlayerState::Failed(raw_err)) = st.player.as_ref().map(Player::state)
            {
                let mut recreated = false;
                if cfg!(target_arch = "wasm32")
                    && !st.web_probe_recovered
                    && !should_defer_web_video_mount(true, renderer_kind, render_tier)
                    && is_web_headless_probe_error(&raw_err)
                    && let Some((ref src, video_only)) = source_spec
                {
                    if let Some(old) = st.player.take() {
                        old.pause();
                    }
                    st.web_probe_recovered = true;
                    st.failed_diagnostic = None;
                    st.player = Some(create_owned_player(
                        src.clone(),
                        video_only,
                        controlled_muted.unwrap_or(default_muted),
                        controlled_volume.unwrap_or(default_volume),
                        controlled_looping.unwrap_or(default_looping),
                        controlled_rate.unwrap_or(default_rate),
                        waker.clone(),
                        autoplay,
                    ));
                    source_changed = true;
                    recreated = true;
                } else if !st.sharing_fallback_attempted
                    && is_sharing_violation_error(&raw_err)
                    && let Some(ref raw_path) = active_local_path
                {
                    st.sharing_fallback_attempted = true;
                    if let Some(stream_src) = open_local_file_as_stream(raw_path) {
                        let video_only = source_spec.as_ref().is_some_and(|(_, vo)| *vo);
                        if let Some(old) = st.player.take() {
                            old.pause();
                        }
                        st.failed_diagnostic = None;
                        st.player = Some(create_owned_player(
                            stream_src,
                            video_only,
                            controlled_muted.unwrap_or(default_muted),
                            controlled_volume.unwrap_or(default_volume),
                            controlled_looping.unwrap_or(default_looping),
                            controlled_rate.unwrap_or(default_rate),
                            waker.clone(),
                            autoplay,
                        ));
                        source_changed = true;
                        recreated = true;
                    }
                }

                if !recreated {
                    let diag_key = format!("{lang_tag}|{raw_err}");
                    if st
                        .failed_diagnostic
                        .as_ref()
                        .map(|(k, _)| k.as_str())
                        != Some(diag_key.as_str())
                    {
                        let friendly = active_local_path
                            .as_deref()
                            .and_then(|p| diagnose_local_file_failure(p, &raw_err, loc))
                            .unwrap_or(raw_err);
                        st.failed_diagnostic = Some((diag_key, friendly));
                    }
                }
            } else if !matches!(
                st.player.as_ref().map(Player::state),
                Some(PlayerState::Failed(_))
            ) {
                st.failed_diagnostic = None;
            }

            // Reconcile controlled playback props on every frame.
            if let Some(ref p) = st.player {
                if let Some(m) = controlled_muted
                    && p.muted() != m
                {
                    p.set_muted(m);
                }
                if let Some(v) = controlled_volume
                    && (p.volume() - v).abs() > 1e-3
                {
                    p.set_volume(v);
                }
                if let Some(l) = controlled_looping
                    && p.looping() != l
                {
                    p.set_looping(l);
                }
                if let Some(r) = controlled_rate
                    && (p.rate() - r).abs() > 1e-3
                {
                    p.set_rate(r);
                }
                if p.volume() > 0.01 {
                    st.last_non_zero_volume = p.volume();
                }

                // Sync subtitle tracks whenever track list changes or source changed, without
                // wiping pre-attached text tracks on external `Player` handles when no builder
                // subtitle tracks are managed.
                let sig = subtitle_tracks_signature(subtitle_tracks);
                if (source_changed || st.subtitle_sig != sig)
                    && (!subtitle_tracks.is_empty() || !st.bound_subtitles.is_empty())
                {
                    let prev_active = st.active_subtitle_id.clone();
                    p.clear_text_tracks();
                    st.bound_subtitles.clear();
                    let mut default_user_id: Option<String> = None;
                    for track in subtitle_tracks {
                        let registered = match track.format {
                            VideoSubtitleFormat::WebVtt => p.add_text_track_webvtt(
                                &track.content,
                                &track.language,
                                Some(&track.label),
                            ),
                            VideoSubtitleFormat::Ass => p.add_text_track_ass(
                                &track.content,
                                &track.language,
                                Some(&track.label),
                            ),
                        };
                        if let Some(rune_id) = registered {
                            if track.default && default_user_id.is_none() {
                                default_user_id = Some(track.id.clone());
                            }
                            st.bound_subtitles.push(BoundSubtitleTrack {
                                user_id: track.id.clone(),
                                rune_track_id: rune_id,
                                label: track.label.clone(),
                                language: track.language.clone(),
                            });
                        }
                    }
                    let target_user_id = prev_active
                        .filter(|id| st.bound_subtitles.iter().any(|b| b.user_id == *id))
                        .or(default_user_id);
                    if let Some(ref uid) = target_user_id
                        && let Some(b) = st.bound_subtitles.iter().find(|b| b.user_id == *uid)
                    {
                        p.select_text_track(Some(b.rune_track_id));
                        st.active_subtitle_id = Some(uid.clone());
                    } else {
                        p.select_text_track(None);
                        st.active_subtitle_id = None;
                    }
                    st.subtitle_sig = sig;
                } else if source_changed && subtitle_tracks.is_empty() {
                    st.subtitle_sig = sig;
                }

                // Start off-UI-thread filmstrip thumbnails once duration is known.
                if show_filmstrip && !p.is_audio() {
                    let needs_strip = st.filmstrip.is_none()
                        || st.filmstrip_source.as_ref() != Some(&st.fingerprint)
                        || st.filmstrip_count != filmstrip_count;
                    if needs_strip
                        && let Some(dur) = p.duration().filter(|d| d.is_finite() && *d > 0.0)
                    {
                        if let Some(old) = st.filmstrip.take() {
                            old.cancel();
                        }
                        let count = filmstrip_count.clamp(2, 24);
                        let times = (0..count).map(|i| (i as f64 + 0.5) * dur / count as f64);
                        let mut req = Thumbnails::request(p.source().clone())
                            .times(times)
                            .max_size(120)
                            .precision(ThumbnailPrecision::NearestKeyframe);
                        if let Some(w) = waker.clone() {
                            req = req.waker(w);
                        }
                        st.filmstrip = Some(req.start());
                        st.filmstrip_source = Some(st.fingerprint.clone());
                        st.filmstrip_count = count;
                    }
                } else if !show_filmstrip
                    && let Some(old) = st.filmstrip.take()
                {
                    old.cancel();
                    st.filmstrip_source = None;
                    st.filmstrip_count = 0;
                }
            }
        },
    );

    let snapshot_state = store
        .get::<VideoPlayerStoreState>(scope, &skey)
        .unwrap_or_default();
    if let Some(ref player) = snapshot_state.player {
        register_mounted_player(
            store,
            scope,
            key,
            player,
            snapshot_state.owned_player,
            snapshot_state.filmstrip.as_ref(),
        );
    }
    snapshot_state
}

/// Imperative controller handle for driving a mounted [`VideoPlayer`] from external toolbars,
/// menus, or global keyboard shortcuts.
#[derive(Clone)]
pub struct VideoPlayerController {
    store: WidgetStore,
    scope: String,
    key: String,
}

impl VideoPlayerController {
    /// Creates a controller targeting `(scope, key)` inside `store`.
    pub fn new(store: WidgetStore, scope: impl Into<String>, key: impl Into<String>) -> Self {
        Self {
            store,
            scope: scope.into(),
            key: key.into(),
        }
    }

    fn skey(&self) -> String {
        state_store_key(&self.key)
    }

    /// Returns the underlying [`rune::Player`] handle if currently bound.
    pub fn player(&self) -> Option<Player> {
        self.store
            .get::<VideoPlayerStoreState>(&self.scope, &self.skey())
            .and_then(|s| s.player)
    }

    /// Starts or resumes playback.
    pub fn play(&self) -> bool {
        let Some(p) = self.player() else { return false };
        p.play();
        true
    }

    /// Pauses playback.
    pub fn pause(&self) -> bool {
        let Some(p) = self.player() else { return false };
        p.pause();
        true
    }

    /// Toggles between playing and paused, replaying from `0.0` when ended, and returning the
    /// new playing state.
    pub fn toggle_play(&self) -> Option<bool> {
        let p = self.player()?;
        if p.is_playing() {
            p.pause();
            Some(false)
        } else {
            if matches!(p.state(), PlayerState::Ended) {
                p.seek(0.0);
            }
            p.play();
            Some(true)
        }
    }

    /// Performs an exact seek to `seconds` (clamped to clip duration when known).
    pub fn seek(&self, seconds: f64) -> bool {
        let Some(p) = self.player() else { return false };
        let target = clamp_seek_time(seconds, p.duration());
        p.seek(target);
        true
    }

    /// Performs a fast keyframe seek to `seconds` (suitable during interactive scrubbing).
    pub fn seek_fast(&self, seconds: f64) -> bool {
        let Some(p) = self.player() else { return false };
        let target = clamp_seek_time(seconds, p.duration());
        p.seek_fast(target);
        true
    }

    /// Pauses and steps by `frames` video frames (`-1` previous frame, `+1` next frame).
    pub fn step(&self, frames: i32) -> bool {
        let Some(p) = self.player() else { return false };
        p.step(frames);
        true
    }

    /// Updates playback speed multiplier (`0.1..=16.0`).
    pub fn set_rate(&self, rate: f32) -> bool {
        let Some(p) = self.player() else { return false };
        if rate.is_finite() && rate > 0.0 {
            p.set_rate(rate.clamp(0.1, 16.0));
            return true;
        }
        false
    }

    /// Updates audio gain (`0.0..=1.0`) and unmutes automatically when raising above zero.
    pub fn set_volume(&self, volume: f32) -> bool {
        let Some(p) = self.player() else { return false };
        if !volume.is_finite() {
            return false;
        }
        let v = volume.clamp(0.0, 1.0);
        p.set_volume(v);
        if v <= 0.001 {
            p.set_muted(true);
        } else {
            p.set_muted(false);
            self.store.update_in_place::<VideoPlayerStoreState>(
                &self.scope,
                &self.skey(),
                VideoPlayerStoreState::default,
                |st| st.last_non_zero_volume = v,
            );
        }
        true
    }

    /// Sets mute state directly.
    pub fn set_muted(&self, muted: bool) -> bool {
        let Some(p) = self.player() else { return false };
        p.set_muted(muted);
        if !muted && p.volume() <= 0.001 {
            let restore = self
                .store
                .get::<VideoPlayerStoreState>(&self.scope, &self.skey())
                .map_or(1.0, |s| s.last_non_zero_volume.max(0.2));
            p.set_volume(restore);
        }
        true
    }

    /// Toggles mute state, restoring the previous non-zero volume when unmuting.
    pub fn toggle_mute(&self) -> Option<bool> {
        let p = self.player()?;
        let next = !p.muted();
        self.set_muted(next);
        Some(next)
    }

    /// Sets loop playback.
    pub fn set_looping(&self, looping: bool) -> bool {
        let Some(p) = self.player() else { return false };
        p.set_looping(looping);
        true
    }

    /// Sets surface fit mode (`Fit`, `Fill`, `Stretch`) in uncontrolled state.
    pub fn set_fit(&self, fit: SurfaceFit) {
        self.store.update_in_place::<VideoPlayerStoreState>(
            &self.scope,
            &self.skey(),
            VideoPlayerStoreState::default,
            |st| st.fit = fit,
        );
    }

    /// Sets expanded/fullscreen state in uncontrolled state.
    pub fn set_fullscreen(&self, fullscreen: bool) {
        self.store.update_in_place::<VideoPlayerStoreState>(
            &self.scope,
            &self.skey(),
            VideoPlayerStoreState::default,
            |st| st.fullscreen = fullscreen,
        );
    }

    /// Selects a subtitle track by its user-defined `VideoSubtitleTrack::id`, or disables
    /// subtitles with `None`.
    pub fn select_subtitle(&self, id: Option<&str>) -> bool {
        let mut ok = false;
        self.store.update_in_place::<VideoPlayerStoreState>(
            &self.scope,
            &self.skey(),
            VideoPlayerStoreState::default,
            |st| {
                let Some(ref p) = st.player else { return };
                match id {
                    None => {
                        p.select_text_track(None);
                        st.active_subtitle_id = None;
                        ok = true;
                    }
                    Some(target) => {
                        if let Some(b) = st.bound_subtitles.iter().find(|b| b.user_id == target) {
                            p.select_text_track(Some(b.rune_track_id));
                            st.active_subtitle_id = Some(b.user_id.clone());
                            ok = true;
                        }
                    }
                }
            },
        );
        ok
    }

    /// Switches to container audio track `id` (from `Player::audio_tracks()`).
    pub fn select_audio_track(&self, id: u64) -> bool {
        let Some(p) = self.player() else { return false };
        p.select_audio_track(id)
    }

    /// Loads a new media source into this player (overriding the builder's initial source).
    pub fn load_source(&self, source: impl Into<MediaSource>, title: Option<String>) {
        let src = source.into();
        let raw_path = match &src {
            MediaSource::File(p) => Some(p.clone()),
            _ => None,
        };
        self.store.update_in_place::<VideoPlayerStoreState>(
            &self.scope,
            &self.skey(),
            VideoPlayerStoreState::default,
            |st| {
                st.local_override_source = Some(src);
                st.local_override_raw_path = raw_path;
                st.local_override_title = title;
                st.fingerprint = SourceFingerprint::None;
                st.active_popup = VideoPopupKind::None;
                st.failed_diagnostic = None;
                st.sharing_fallback_attempted = false;
                st.web_probe_recovered = false;
            },
        );
    }

    /// Forces reloading the current source (for error recovery).
    pub fn retry(&self) {
        self.store.update_in_place::<VideoPlayerStoreState>(
            &self.scope,
            &self.skey(),
            VideoPlayerStoreState::default,
            |st| {
                st.fingerprint = SourceFingerprint::None;
                st.failed_diagnostic = None;
                st.sharing_fallback_attempted = false;
                st.web_probe_recovered = false;
            },
        );
    }

    /// Closes any open floating selector popup on this player.
    pub fn close_popup(&self) {
        self.store.update_in_place::<VideoPlayerStoreState>(
            &self.scope,
            &self.skey(),
            VideoPlayerStoreState::default,
            |st| st.active_popup = VideoPopupKind::None,
        );
    }

    /// Captures a read-only [`VideoPlaybackSnapshot`] of the player's current state.
    pub fn snapshot(&self) -> Option<VideoPlaybackSnapshot> {
        let st = self
            .store
            .get::<VideoPlayerStoreState>(&self.scope, &self.skey())?;
        let Some(p) = st.player.as_ref() else {
            return Some(VideoPlaybackSnapshot {
                has_source: false,
                state: PlayerState::Ready,
                playing: false,
                seeking: false,
                buffering: false,
                time: 0.0,
                presented_time: None,
                duration: None,
                frame_duration: None,
                natural_size: None,
                volume: st.last_non_zero_volume,
                muted: false,
                rate: 1.0,
                looping: false,
                fit: st.fit,
                active_subtitle_id: st.active_subtitle_id.clone(),
                active_audio_track_id: None,
                active_chapter_title: None,
                decode_path: None,
                is_live: false,
                is_pip: false,
                fullscreen: st.fullscreen,
            });
        };
        let time = st.scrub_target.unwrap_or_else(|| p.time());
        let chapters = merge_chapters(&p.chapters(), &[]);
        let active_chapter_title = find_active_chapter(&chapters, time).map(|c| c.title.clone());
        let is_live = p.duration().is_none() && matches!(p.state(), PlayerState::Playing | PlayerState::Ready);
        Some(VideoPlaybackSnapshot {
            has_source: true,
            state: p.state(),
            playing: p.is_playing(),
            seeking: p.is_seeking(),
            buffering: p.is_buffering(),
            time,
            presented_time: p.presented_time(),
            duration: p.duration(),
            frame_duration: p.frame_duration(),
            natural_size: p.natural_size(),
            volume: p.volume(),
            muted: p.muted(),
            rate: p.rate(),
            looping: p.looping(),
            fit: st.fit,
            active_subtitle_id: st.active_subtitle_id.clone(),
            active_audio_track_id: p.active_audio_track(),
            active_chapter_title,
            decode_path: p.decode_path(),
            is_live,
            is_pip: p.is_picture_in_picture(),
            fullscreen: st.fullscreen,
        })
    }

    /// Processes standard video player keyboard & hardware media-key shortcuts.
    pub fn handle_key(&self, ev: &KeyEvent, _tx: &mut Tx) -> bool {
        if ev.mods.ctrl || ev.mods.cmd || ev.mods.alt || ev.mods.logo {
            return false;
        }
        match &ev.key {
            Key::Escape => {
                let mut handled = false;
                self.store.update_in_place::<VideoPlayerStoreState>(
                    &self.scope,
                    &self.skey(),
                    VideoPlayerStoreState::default,
                    |st| {
                        if st.active_popup != VideoPopupKind::None {
                            st.active_popup = VideoPopupKind::None;
                            handled = true;
                        } else if st.fullscreen {
                            st.fullscreen = false;
                            handled = true;
                        }
                    },
                );
                return handled;
            }
            Key::Text(t) if t.eq_ignore_ascii_case("f") => {
                let next = !self
                    .store
                    .get::<VideoPlayerStoreState>(&self.scope, &self.skey())
                    .is_some_and(|s| s.fullscreen);
                self.set_fullscreen(next);
                return true;
            }
            _ => {}
        }
        let Some(p) = self.player() else { return false };
        match &ev.key {
            Key::Text(t) if t == " " || t.eq_ignore_ascii_case("k") => {
                let _ = self.toggle_play();
                true
            }
            Key::Media(MediaKey::PlayPause) => {
                let _ = self.toggle_play();
                true
            }
            Key::Media(MediaKey::Play) => {
                p.play();
                true
            }
            Key::Media(MediaKey::Pause) => {
                p.pause();
                true
            }
            Key::Media(MediaKey::Stop) => {
                p.pause();
                p.seek(0.0);
                true
            }
            Key::Media(MediaKey::Next | MediaKey::FastForward) => {
                let _ = self.seek(p.time() + 5.0);
                true
            }
            Key::Media(MediaKey::Previous | MediaKey::Rewind) => {
                let _ = self.seek((p.time() - 5.0).max(0.0));
                true
            }
            Key::Text(t) if t.eq_ignore_ascii_case("j") => {
                let _ = self.seek((p.time() - 10.0).max(0.0));
                true
            }
            Key::Text(t) if t.eq_ignore_ascii_case("l") => {
                let _ = self.seek(p.time() + 10.0);
                true
            }
            Key::Text(t) if t == "," => {
                p.step(-1);
                true
            }
            Key::Text(t) if t == "." => {
                p.step(1);
                true
            }
            Key::Left => {
                if !p.is_playing() && p.frame_duration().is_some() {
                    p.step(-1);
                } else {
                    let _ = self.seek((p.time() - 5.0).max(0.0));
                }
                true
            }
            Key::Right => {
                if !p.is_playing() && p.frame_duration().is_some() {
                    p.step(1);
                } else {
                    let _ = self.seek(p.time() + 5.0);
                }
                true
            }
            Key::Up => {
                if p.has_sound() == Some(false) {
                    return false;
                }
                let cur = if p.muted() { 0.0 } else { p.volume() };
                let _ = self.set_volume((cur + 0.05).min(1.0));
                true
            }
            Key::Down => {
                if p.has_sound() == Some(false) {
                    return false;
                }
                let cur = if p.muted() { 0.0 } else { p.volume() };
                let next = (cur - 0.05).max(0.0);
                if next <= 0.001 {
                    p.set_muted(true);
                } else {
                    let _ = self.set_volume(next);
                }
                true
            }
            Key::Text(t) if t.eq_ignore_ascii_case("m") => {
                let _ = self.toggle_mute();
                true
            }
            Key::Text(t) if t.eq_ignore_ascii_case("r") => {
                p.set_looping(!p.looping());
                true
            }
            Key::Text(t) if t.eq_ignore_ascii_case("c") => {
                let next_sub = self
                    .store
                    .get::<VideoPlayerStoreState>(&self.scope, &self.skey())
                    .and_then(|st| {
                        if st.bound_subtitles.is_empty() {
                            return None;
                        }
                        match st.active_subtitle_id {
                            None => Some(Some(st.bound_subtitles[0].user_id.clone())),
                            Some(ref cur) => {
                                let idx = st.bound_subtitles.iter().position(|b| b.user_id == *cur);
                                match idx {
                                    Some(i) if i + 1 < st.bound_subtitles.len() => {
                                        Some(Some(st.bound_subtitles[i + 1].user_id.clone()))
                                    }
                                    _ => Some(None),
                                }
                            }
                        }
                    });
                if let Some(target) = next_sub {
                    let _ = self.select_subtitle(target.as_deref());
                    true
                } else {
                    false
                }
            }
            Key::Text(t) if t.len() == 1 && t.as_bytes()[0].is_ascii_digit() => {
                let digit = (t.as_bytes()[0] - b'0') as f64;
                if let Some(dur) = p.duration().filter(|d| d.is_finite() && *d > 0.0) {
                    p.seek(dur * (digit / 10.0));
                    true
                } else {
                    false
                }
            }
            Key::Home => {
                p.seek(0.0);
                true
            }
            Key::End => {
                if let Some(dur) = p.duration().filter(|d| d.is_finite() && *d > 0.0) {
                    p.seek(dur);
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    }
}

/// Formats playback seconds as `MM:SS` or `H:MM:SS` (clean tabular-friendly clock string).
pub fn format_video_time(seconds: f64) -> String {
    let clamped = if seconds.is_finite() {
        seconds.max(0.0)
    } else {
        0.0
    };
    let total = clamped.floor() as u64;
    let hrs = total / 3600;
    let mins = (total % 3600) / 60;
    let secs = total % 60;
    if hrs > 0 {
        format!("{hrs}:{mins:02}:{secs:02}")
    } else {
        format!("{mins:02}:{secs:02}")
    }
}

/// Formats a playback speed multiplier cleanly (`1x`, `1.25x`, `0.5x`, `1.5x`).
pub(crate) fn format_rate_label(rate: f32) -> String {
    if (rate - rate.round()).abs() < 0.005 {
        format!("{}x", rate.round() as i32)
    } else {
        let s = format!("{rate:.2}");
        let trimmed = s.trim_end_matches('0').trim_end_matches('.');
        format!("{trimmed}x")
    }
}

/// Clamps a target seek timestamp against optional clip duration.
#[inline]
pub(crate) fn clamp_seek_time(seconds: f64, duration: Option<f64>) -> f64 {
    let s = if seconds.is_finite() {
        seconds.max(0.0)
    } else {
        0.0
    };
    match duration.filter(|d| d.is_finite() && *d > 0.0) {
        Some(dur) => s.min(dur),
        None => s,
    }
}

/// Merges container-embedded `rune::Chapter`s with builder-provided [`VideoChapter`]s,
/// keeping builder chapters authoritative when present and sorting cleanly by start time.
pub(crate) fn merge_chapters(
    embedded: &[rune::Chapter],
    custom: &[VideoChapter],
) -> Vec<VideoChapter> {
    let mut out: Vec<VideoChapter> = if !custom.is_empty() {
        custom.to_vec()
    } else {
        embedded
            .iter()
            .map(|c| VideoChapter {
                start_secs: c.start.max(0.0),
                end_secs: c.end,
                title: c.title.clone(),
            })
            .collect()
    };
    out.sort_by(|a, b| a.start_secs.total_cmp(&b.start_secs));
    out
}

/// Returns the active chapter covering `time_secs`, if any.
pub(crate) fn find_active_chapter(chapters: &[VideoChapter], time_secs: f64) -> Option<&VideoChapter> {
    if chapters.is_empty() || !time_secs.is_finite() {
        return None;
    }
    let t = time_secs.max(0.0);
    let mut active: Option<&VideoChapter> = None;
    for ch in chapters {
        if ch.start_secs <= t + 1e-6 {
            active = Some(ch);
        } else {
            break;
        }
    }
    active.filter(|ch| ch.end_secs.is_none_or(|end| t <= end + 1e-6))
}

/// Computes stage height from explicit height, aspect ratio, or natural video dimensions.
pub(crate) fn resolve_stage_height(
    explicit_height: Option<f32>,
    explicit_aspect: Option<f32>,
    natural_size: Option<(u32, u32)>,
    stage_width: f32,
    fullscreen: bool,
) -> f32 {
    if let Some(h) = explicit_height {
        return if fullscreen { (h * 1.35).min(680.0) } else { h };
    }
    let ratio = explicit_aspect
        .or_else(|| {
            natural_size
                .filter(|(w, h)| *w > 0 && *h > 0)
                .map(|(w, h)| (w as f32 / h as f32).clamp(0.5, 3.0))
        })
        .unwrap_or(16.0 / 9.0);
    let base = (stage_width / ratio).clamp(180.0, 560.0);
    if fullscreen {
        (base * 1.32).clamp(320.0, 680.0)
    } else {
        base
    }
}
