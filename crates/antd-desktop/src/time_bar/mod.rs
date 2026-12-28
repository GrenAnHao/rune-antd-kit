//! Interactive timeline ruler and single/multi-track hotspot scrubber (`TimeBar`) supporting
//! pointer-anchored wheel zooming, `DragSession` panning, fixed left track headers, spanning
//! playhead/hover hairlines, clipped multi-segment hotspots, and tabular readouts.

mod math;
mod render;

use std::rc::Rc;

use rune::{Color, El, StateAccess, Tx};

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::{IconSource, PartModifiers, Slot};
use antd_tokens::theme::AntTheme;

/// Semantic sub-parts exposed by [`TimeBar`] for [`PartModifiers<TimeBarPart>`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TimeBarPart {
    Root,
    Header,
    Track,
    TrackSidebar,
    TrackHeader,
    TrackLane,
    Ruler,
    Hotspot,
    Cursor,
    HoverLine,
    Readout,
}

/// Highlighted event band rendered on a [`TimeBar`] track or [`TimeTrack`] row.
#[derive(Clone, Debug, PartialEq)]
pub struct TimeHotspot {
    pub id: String,
    pub start_ms: i64,
    pub end_ms: i64,
    pub color: Color,
    pub label: Option<String>,
}

impl TimeHotspot {
    /// Creates a normalized hotspot interval `[start_ms, end_ms]` with fill `color`.
    pub fn new(id: impl Into<String>, start_ms: i64, end_ms: i64, color: Color) -> Self {
        let (lo, hi) = if start_ms <= end_ms {
            (start_ms, end_ms)
        } else {
            (end_ms, start_ms)
        };
        Self {
            id: id.into(),
            start_ms: lo,
            end_ms: hi,
            color,
            label: None,
        }
    }

    /// Attaches an optional semantic label rendered inside wide segments.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }
}

/// Horizontal lane/row rendered beneath the shared [`TimeBar`] ruler in multi-track mode.
#[derive(Clone)]
pub struct TimeTrack {
    pub id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub icon: Option<IconSource>,
    pub accent: Option<Color>,
    pub badge: Option<Slot>,
    pub height: Option<f32>,
    pub disabled: bool,
    pub hotspots: Vec<TimeHotspot>,
}

impl TimeTrack {
    /// Creates a timeline track row identified by `id` with display `title`.
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            subtitle: None,
            icon: None,
            accent: None,
            badge: None,
            height: None,
            disabled: false,
            hotspots: Vec::new(),
        }
    }

    /// Attaches secondary metadata shown beneath or beside the track title.
    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// Attaches a leading track icon (`&'static rune::Icon`, `OwnedIcon`, or custom renderer).
    pub fn icon(mut self, icon: impl Into<IconSource>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Sets the track's semantic accent color (rendered on the leading indicator dot/bar).
    pub fn accent(mut self, color: Color) -> Self {
        self.accent = Some(color);
        self
    }

    /// Attaches a trailing status badge or custom control [`Slot`] in the track header cell.
    pub fn badge(mut self, badge: impl Into<Slot>) -> Self {
        self.badge = Some(badge.into());
        self
    }

    /// Overrides this track's row height in logical pixels (clamped to `>= 22.0`).
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height.max(22.0));
        self
    }

    /// Dims/mutes this track row and suppresses its row selection and hotspot click triggers.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Replaces the hotspot segments rendered along this track row.
    pub fn hotspots<I>(mut self, hotspots: I) -> Self
    where
        I: IntoIterator<Item = TimeHotspot>,
    {
        self.hotspots = hotspots.into_iter().collect();
        self
    }

    /// Appends a single [`TimeHotspot`] segment to this track row.
    pub fn hotspot(mut self, hotspot: TimeHotspot) -> Self {
        self.hotspots.push(hotspot);
        self
    }
}

/// Event payload emitted when clicking a lane or hotspot in a multi-track [`TimeBar`].
#[derive(Clone, Debug, PartialEq)]
pub struct TimeTrackHit {
    pub track_id: String,
    pub track_index: usize,
    pub timestamp_ms: i64,
    pub hotspot: Option<TimeHotspot>,
}

pub type TimeChangeFn = Rc<dyn Fn(StateAccess<'_>, i64, &mut Tx)>;
pub type TimeWindowChangeFn = Rc<dyn Fn(StateAccess<'_>, (i64, i64), &mut Tx)>;
pub type TimeHotspotClickFn = Rc<dyn Fn(StateAccess<'_>, TimeHotspot, &mut Tx)>;
pub type TimeTrackClickFn = Rc<dyn Fn(StateAccess<'_>, TimeTrackHit, &mut Tx)>;
pub type TimeTrackSelectFn = Rc<dyn Fn(StateAccess<'_>, String, &mut Tx)>;

/// Interactive horizontal timeline ruler supporting pointer-anchored zooming, single-track or
/// multi-track lanes, fixed track headers, and hotspot scrubbing.
#[derive(Clone)]
pub struct TimeBar {
    pub(crate) key: String,
    pub(crate) bounds_ms: Option<(i64, i64)>,
    pub(crate) window_ms: Option<(i64, i64)>,
    pub(crate) default_window_ms: (i64, i64),
    pub(crate) selected_ms: Option<i64>,
    pub(crate) default_selected_ms: i64,
    pub(crate) min_span_ms: i64,
    pub(crate) max_span_ms: i64,
    pub(crate) utc_offset_minutes: i32,
    pub(crate) width: Option<f32>,
    pub(crate) track_height: f32,
    pub(crate) row_height: Option<f32>,
    pub(crate) show_header: bool,
    pub(crate) show_track_headers: bool,
    pub(crate) track_header_width: f32,
    pub(crate) track_column_title: Option<String>,
    pub(crate) selected_track: Option<String>,
    pub(crate) default_selected_track: Option<String>,
    pub(crate) disabled: bool,
    pub(crate) hotspots: Vec<TimeHotspot>,
    pub(crate) tracks: Vec<TimeTrack>,
    pub(crate) on_time_change: Option<TimeChangeFn>,
    pub(crate) on_window_change: Option<TimeWindowChangeFn>,
    pub(crate) on_hotspot_click: Option<TimeHotspotClickFn>,
    pub(crate) on_track_click: Option<TimeTrackClickFn>,
    pub(crate) on_track_select: Option<TimeTrackSelectFn>,
    pub(crate) parts: PartModifiers<TimeBarPart>,
}

impl TimeBar {
    /// Creates a [`TimeBar`] defaulting to a 4-hour `11:00..15:00` window with cursor at `13:00:00`.
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            bounds_ms: None,
            window_ms: None,
            default_window_ms: (11 * 3_600_000, 4 * 3_600_000),
            selected_ms: None,
            default_selected_ms: 13 * 3_600_000,
            min_span_ms: 10_000,
            max_span_ms: 30 * 86_400_000,
            utc_offset_minutes: 0,
            width: None,
            track_height: 56.0,
            row_height: None,
            show_header: true,
            show_track_headers: true,
            track_header_width: 168.0,
            track_column_title: None,
            selected_track: None,
            default_selected_track: None,
            disabled: false,
            hotspots: Vec::new(),
            tracks: Vec::new(),
            on_time_change: None,
            on_window_change: None,
            on_hotspot_click: None,
            on_track_click: None,
            on_track_select: None,
            parts: PartModifiers::default(),
        }
    }

    pub fn bounds_ms(mut self, min_ms: i64, max_ms: i64) -> Self {
        self.bounds_ms = Some(if min_ms <= max_ms {
            (min_ms, max_ms)
        } else {
            (max_ms, min_ms)
        });
        self
    }

    pub fn window_ms(mut self, start_ms: i64, span_ms: i64) -> Self {
        self.window_ms = Some((start_ms, span_ms.max(1_000)));
        self
    }

    pub fn default_window_ms(mut self, start_ms: i64, span_ms: i64) -> Self {
        self.default_window_ms = (start_ms, span_ms.max(1_000));
        self
    }

    pub fn selected_ms(mut self, ts_ms: i64) -> Self {
        self.selected_ms = Some(ts_ms);
        self
    }

    pub fn default_selected_ms(mut self, ts_ms: i64) -> Self {
        self.default_selected_ms = ts_ms;
        self
    }

    pub fn span_limits(mut self, min_span_ms: i64, max_span_ms: i64) -> Self {
        self.min_span_ms = min_span_ms.max(1_000);
        self.max_span_ms = max_span_ms.max(self.min_span_ms);
        self
    }

    pub fn utc_offset_minutes(mut self, minutes: i32) -> Self {
        self.utc_offset_minutes = minutes;
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width.max(120.0));
        self
    }

    pub fn track_height(mut self, height: f32) -> Self {
        self.track_height = height.max(36.0);
        self
    }

    /// Sets the default per-row height in multi-track mode (individual [`TimeTrack::height`]
    /// overrides take precedence; defaults to `theme.control_height + 4.0`).
    pub fn row_height(mut self, height: f32) -> Self {
        self.row_height = Some(height.max(22.0));
        self
    }

    pub fn show_header(mut self, show: bool) -> Self {
        self.show_header = show;
        self
    }

    /// Shows or hides the fixed left track header sidebar when [`Self::tracks`] is non-empty.
    pub fn show_track_headers(mut self, show: bool) -> Self {
        self.show_track_headers = show;
        self
    }

    /// Sets the fixed width of the left track header sidebar in multi-track mode.
    pub fn track_header_width(mut self, width: f32) -> Self {
        self.track_header_width = width.clamp(84.0, 360.0);
        self
    }

    /// Overrides the corner header title above the left track sidebar (resolves lazily from
    /// [`crate::locale::TimeBarLocale::tracks_column_label`] when omitted).
    pub fn track_column_title(mut self, title: impl Into<String>) -> Self {
        self.track_column_title = Some(title.into());
        self
    }

    /// Controlled active track ID highlighted in multi-track mode.
    pub fn selected_track(mut self, track_id: impl Into<String>) -> Self {
        self.selected_track = Some(track_id.into());
        self
    }

    /// Uncontrolled initial active track ID stored in [`antd_primitives::store::WidgetStore`].
    pub fn default_selected_track(mut self, track_id: impl Into<String>) -> Self {
        self.default_selected_track = Some(track_id.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn hotspots<I>(mut self, hotspots: I) -> Self
    where
        I: IntoIterator<Item = TimeHotspot>,
    {
        self.hotspots = hotspots.into_iter().collect();
        self
    }

    /// Configures multiple horizontal [`TimeTrack`] rows sharing the top timeline ruler, wheel
    /// zoom, pan window, hover hairline, and spanning playhead cursor.
    pub fn tracks<I>(mut self, tracks: I) -> Self
    where
        I: IntoIterator<Item = TimeTrack>,
    {
        self.tracks = tracks.into_iter().collect();
        self
    }

    /// Appends a single [`TimeTrack`] row to this timeline.
    pub fn track(mut self, track: TimeTrack) -> Self {
        self.tracks.push(track);
        self
    }

    pub fn on_time_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, i64, &mut Tx) + 'static,
    ) -> Self {
        let cb = Rc::new(f);
        self.on_time_change = Some(Rc::new(move |sa: StateAccess<'_>, ts, tx| {
            if let Some(s) = sa.cast::<S>() {
                cb(s, ts, tx);
            }
        }));
        self
    }

    pub fn on_window_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, (i64, i64), &mut Tx) + 'static,
    ) -> Self {
        let cb = Rc::new(f);
        self.on_window_change = Some(Rc::new(move |sa: StateAccess<'_>, win, tx| {
            if let Some(s) = sa.cast::<S>() {
                cb(s, win, tx);
            }
        }));
        self
    }

    pub fn on_hotspot_click<S: 'static>(
        mut self,
        f: impl Fn(&mut S, TimeHotspot, &mut Tx) + 'static,
    ) -> Self {
        let cb = Rc::new(f);
        self.on_hotspot_click = Some(Rc::new(move |sa: StateAccess<'_>, hs, tx| {
            if let Some(s) = sa.cast::<S>() {
                cb(s, hs, tx);
            }
        }));
        self
    }

    /// Invoked when the user clicks a lane or hotspot segment in multi-track mode.
    pub fn on_track_click<S: 'static>(
        mut self,
        f: impl Fn(&mut S, TimeTrackHit, &mut Tx) + 'static,
    ) -> Self {
        let cb = Rc::new(f);
        self.on_track_click = Some(Rc::new(move |sa: StateAccess<'_>, hit, tx| {
            if let Some(s) = sa.cast::<S>() {
                cb(s, hit, tx);
            }
        }));
        self
    }

    /// Invoked when the active track changes via sidebar click, lane click, or `Up`/`Down` keys.
    pub fn on_track_select<S: 'static>(
        mut self,
        f: impl Fn(&mut S, String, &mut Tx) + 'static,
    ) -> Self {
        let cb = Rc::new(f);
        self.on_track_select = Some(Rc::new(move |sa: StateAccess<'_>, id, tx| {
            if let Some(s) = sa.cast::<S>() {
                cb(s, id, tx);
            }
        }));
        self
    }

    pub fn map_root<F>(mut self, f: F) -> Self
    where
        F: Fn(El, &AntTheme) -> El + 'static,
    {
        self.parts.push_root(f);
        self
    }

    pub fn map_part<F>(mut self, part: TimeBarPart, f: F) -> Self
    where
        F: Fn(El, &AntTheme) -> El + 'static,
    {
        self.parts.push_part(part, f);
        self
    }

    pub fn parts(mut self, parts: PartModifiers<TimeBarPart>) -> Self {
        self.parts.extend_from(parts);
        self
    }

    /// Renders the timeline control into a Rune [`El`].
    pub fn build(self, cx: &UiCtx) -> El {
        render::build_time_bar(self, cx)
    }
}

#[cfg(test)]
mod tests;
