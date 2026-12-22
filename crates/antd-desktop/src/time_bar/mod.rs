//! Interactive timeline ruler and hotspot scrubber (`TimeBar`) supporting pointer-anchored
//! wheel zooming, `DragSession` panning, clipped multi-segment hotspots, and tabular readouts.

mod math;
mod render;

use std::rc::Rc;

use rune::{Color, El, StateAccess, Tx};

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::theme::AntTheme;

/// Semantic sub-parts exposed by [`TimeBar`] for [`PartModifiers<TimeBarPart>`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TimeBarPart {
    Root,
    Header,
    Track,
    Ruler,
    Hotspot,
    Cursor,
    HoverLine,
    Readout,
}

/// Highlighted event band rendered on a [`TimeBar`] track.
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

pub type TimeChangeFn = Rc<dyn Fn(StateAccess<'_>, i64, &mut Tx)>;
pub type TimeWindowChangeFn = Rc<dyn Fn(StateAccess<'_>, (i64, i64), &mut Tx)>;
pub type TimeHotspotClickFn = Rc<dyn Fn(StateAccess<'_>, TimeHotspot, &mut Tx)>;

/// Interactive horizontal timeline ruler supporting pointer-anchored zooming and hotspot scrubbing.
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
    pub(crate) show_header: bool,
    pub(crate) disabled: bool,
    pub(crate) hotspots: Vec<TimeHotspot>,
    pub(crate) on_time_change: Option<TimeChangeFn>,
    pub(crate) on_window_change: Option<TimeWindowChangeFn>,
    pub(crate) on_hotspot_click: Option<TimeHotspotClickFn>,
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
            show_header: true,
            disabled: false,
            hotspots: Vec::new(),
            on_time_change: None,
            on_window_change: None,
            on_hotspot_click: None,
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

    pub fn show_header(mut self, show: bool) -> Self {
        self.show_header = show;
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
