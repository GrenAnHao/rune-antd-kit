//! `O(visible)` virtualized [`LogViewer`] supporting 100,000+ rows, ANSI SGR parsing,
//! regex (`.*`) + case-sensitive (`Aa`) search with yellow match highlights, expandable JSON
//! payload / stacktrace row detail drawer, and opt-in burst simulation (paused = strict `0 FPS`).

pub mod filter;
mod render;

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_primitives::store::WidgetStore;
use rune::{El, TextEdit, Tx};

pub use filter::{
    AnsiSpan, LogDataSource, LogEntry, LogLevel, find_match_ranges, generate_demo_log_entry,
    parse_ansi_sgr,
};
pub(crate) use filter::strip_ansi_fast;
use filter::{LogFilterCache, LogLevelIndex, generate_burst_log_entry};

const BURST_REGISTRY_KEY: &str = "devtools:log_viewer:burst_reg";
const MAX_BURST_ROWS: usize = 4_000;

#[derive(Clone)]
pub(crate) struct BurstHandle {
    pub active: Rc<Cell<bool>>,
    pub store: WidgetStore,
    pub scope: String,
    pub key: String,
}

#[derive(Clone, Default)]
pub(crate) struct LogBurstRegistry(pub Rc<std::cell::RefCell<HashMap<String, BurstHandle>>>);

pub(crate) fn register_burst_handle(
    store: &WidgetStore,
    scope: &str,
    key: &str,
    active: bool,
) {
    let reg = store.get_or_insert_with("", BURST_REGISTRY_KEY, LogBurstRegistry::default);
    let full_id = format!("{scope}::{key}");
    let mut map = reg.0.borrow_mut();
    if let Some(h) = map.get(&full_id) {
        h.active.set(active);
    } else {
        map.insert(
            full_id,
            BurstHandle {
                active: Rc::new(Cell::new(active)),
                store: store.clone(),
                scope: scope.to_owned(),
                key: key.to_owned(),
            },
        );
    }
}

#[derive(Clone, Debug)]
pub(crate) struct LogViewerUiState {
    pub level_mask: u8,
    pub query: TextEdit,
    pub regex_mode: bool,
    pub case_sensitive: bool,
    pub show_timestamps: bool,
    pub follow_tail: bool,
    pub scroll_y: f32,
    pub viewport_h: f32,
    pub active_match_pos: usize,
    pub expanded_row: Option<usize>,
    pub cleared: bool,
    pub burst_running: bool,
    pub burst_last_tick: Option<f64>,
    pub burst_entries: Rc<Vec<LogEntry>>,
    pub copied_tag: Option<String>,
    pub level_index: Option<LogLevelIndex>,
    pub cache: Option<LogFilterCache>,
}

impl Default for LogViewerUiState {
    fn default() -> Self {
        Self {
            level_mask: LogLevel::all_mask(),
            query: TextEdit::default(),
            regex_mode: false,
            case_sensitive: false,
            show_timestamps: true,
            follow_tail: false,
            scroll_y: 0.0,
            viewport_h: 340.0,
            active_match_pos: 0,
            expanded_row: None,
            cleared: false,
            burst_running: false,
            burst_last_tick: None,
            burst_entries: Rc::new(Vec::new()),
            copied_tag: None,
            level_index: None,
            cache: None,
        }
    }
}

/// Semantic sub-parts exposed by [`LogViewer`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LogViewerPart {
    Root,
    Toolbar,
    Viewport,
    StatusBar,
}

/// Virtualized high-volume log viewer (`O(visible)` DOM nodes) with strict `0-FPS` idle.
pub struct LogViewer {
    pub(crate) key: String,
    pub(crate) title: Option<String>,
    pub(crate) source: LogDataSource,
    pub(crate) height: f32,
    pub(crate) show_timestamps_default: bool,
    pub(crate) follow_tail_default: bool,
    pub(crate) allow_burst: bool,
    pub(crate) borderless: bool,
    pub(crate) flex_height: bool,
    pub(crate) parts: PartModifiers<LogViewerPart>,
}

impl LogViewer {
    pub fn new(key: impl Into<String>, source: LogDataSource) -> Self {
        Self {
            key: key.into(),
            title: None,
            source,
            height: 360.0,
            show_timestamps_default: true,
            follow_tail_default: false,
            allow_burst: true,
            borderless: false,
            flex_height: false,
            parts: PartModifiers::new(),
        }
    }

    pub fn from_entries(key: impl Into<String>, entries: Vec<LogEntry>) -> Self {
        Self::new(key, LogDataSource::Owned(Rc::new(entries)))
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(140.0);
        self
    }

    pub fn show_timestamps(mut self, show: bool) -> Self {
        self.show_timestamps_default = show;
        self
    }

    pub fn follow_tail(mut self, follow: bool) -> Self {
        self.follow_tail_default = follow;
        self
    }

    pub fn allow_burst(mut self, allow: bool) -> Self {
        self.allow_burst = allow;
        self
    }

    pub fn borderless(mut self, borderless: bool) -> Self {
        self.borderless = borderless;
        self
    }

    pub fn flex_height(mut self, flex: bool) -> Self {
        self.flex_height = flex;
        self
    }

    pub fn parts(mut self, parts: PartModifiers<LogViewerPart>) -> Self {
        self.parts = parts;
        self
    }

    /// Advances active live-burst simulators registered inside `store`. Returns `false` and
    /// schedules zero wakes whenever every mounted `LogViewer` is paused (`0 FPS` idle).
    pub fn tick(store: &WidgetStore, now: f64, tx: &mut Tx) -> bool {
        let Some(reg) = store.get::<LogBurstRegistry>("", BURST_REGISTRY_KEY) else {
            return false;
        };
        let handles: Vec<BurstHandle> = reg.0.borrow().values().cloned().collect();
        let mut any_running = false;
        let mut emitted = false;
        for h in handles {
            if !h.active.get() {
                continue;
            }
            any_running = true;
            h.store
                .update(&h.scope, &h.key, LogViewerUiState::default, |u| {
                    if !u.burst_running {
                        h.active.set(false);
                        return;
                    }
                    let due = u
                        .burst_last_tick
                        .is_none_or(|prev| now - prev >= 0.12);
                    if due {
                        u.burst_last_tick = Some(now);
                        let mut next = (*u.burst_entries).clone();
                        let start_seq = next.len();
                        if start_seq < MAX_BURST_ROWS {
                            for k in 0..4 {
                                next.push(generate_burst_log_entry(start_seq + k, 100_000));
                            }
                            u.burst_entries = Rc::new(next);
                            u.cache = None;
                            emitted = true;
                        } else {
                            u.burst_running = false;
                            h.active.set(false);
                        }
                    }
                });
        }
        if any_running {
            tx.wake_after(Duration::from_millis(120));
        }
        emitted
    }

    /// Immediately pauses all live-burst simulators registered in `store` (e.g., on route change).
    pub fn pause_all(store: &WidgetStore) {
        let Some(reg) = store.get::<LogBurstRegistry>("", BURST_REGISTRY_KEY) else {
            return;
        };
        let handles: Vec<BurstHandle> = reg.0.borrow().values().cloned().collect();
        for h in handles {
            h.active.set(false);
            h.store
                .update(&h.scope, &h.key, LogViewerUiState::default, |u| {
                    u.burst_running = false;
                    u.burst_last_tick = None;
                });
        }
    }

    pub fn build(self, cx: &UiCtx) -> El {
        render::build_log_viewer(self, cx)
    }
}
