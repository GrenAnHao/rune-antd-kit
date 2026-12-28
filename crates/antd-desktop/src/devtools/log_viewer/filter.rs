//! Filtering, ANSI SGR parsing, regex/case-sensitive search matching, and 1-byte/row
//! level-index caching for [`LogViewer`].

use std::ops::Range;
use std::rc::Rc;

use rune::Color;
use antd_tokens::types::hex;

use crate::data_grid::SafeRegex;

/// Severity level for a [`LogEntry`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LogLevel {
    Trace = 0,
    Debug = 1,
    Info = 2,
    Warn = 3,
    Error = 4,
}

impl LogLevel {
    pub const ALL: [Self; 5] = [
        Self::Trace,
        Self::Debug,
        Self::Info,
        Self::Warn,
        Self::Error,
    ];

    pub const fn bit(self) -> u8 {
        1u8 << (self as u8)
    }

    pub const fn all_mask() -> u8 {
        0b11111
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Trace => "TRACE",
            Self::Debug => "DEBUG",
            Self::Info => "INFO",
            Self::Warn => "WARN",
            Self::Error => "ERROR",
        }
    }

    pub fn color(self, dark: bool) -> Color {
        match (self, dark) {
            (Self::Trace, true) => hex(0x8B949E),
            (Self::Trace, false) => hex(0x57606A),
            (Self::Debug, true) => hex(0x79C0FF),
            (Self::Debug, false) => hex(0x0550AE),
            (Self::Info, true) => hex(0x56D364),
            (Self::Info, false) => hex(0x1A7F37),
            (Self::Warn, true) => hex(0xE3B341),
            (Self::Warn, false) => hex(0x9A6700),
            (Self::Error, true) => hex(0xFF7B72),
            (Self::Error, false) => hex(0xCF222E),
        }
    }
}

/// One structured log line rendered by [`LogViewer`](super::LogViewer).
#[derive(Clone, Debug)]
pub struct LogEntry {
    pub id: usize,
    pub timestamp: String,
    pub level: LogLevel,
    pub target: String,
    pub message: String,
    pub payload: Option<String>,
    pub stacktrace: Option<String>,
}

impl LogEntry {
    pub fn new(
        id: usize,
        timestamp: impl Into<String>,
        level: LogLevel,
        target: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            id,
            timestamp: timestamp.into(),
            level,
            target: target.into(),
            message: message.into(),
            payload: None,
            stacktrace: None,
        }
    }

    pub fn payload(mut self, json_payload: impl Into<String>) -> Self {
        self.payload = Some(json_payload.into());
        self
    }

    pub fn stacktrace(mut self, trace: impl Into<String>) -> Self {
        self.stacktrace = Some(trace.into());
        self
    }
}

/// Backing dataset for [`LogViewer`](super::LogViewer) (owned slices or `O(1)` lazy generators).
#[derive(Clone)]
pub enum LogDataSource {
    Owned(Rc<Vec<LogEntry>>),
    Indexed {
        len: usize,
        version: u64,
        get: Rc<dyn Fn(usize) -> LogEntry>,
    },
}

impl LogDataSource {
    pub fn len(&self) -> usize {
        match self {
            Self::Owned(v) => v.len(),
            Self::Indexed { len, .. } => *len,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn version(&self) -> u64 {
        match self {
            Self::Owned(v) => Rc::as_ptr(v) as usize as u64 ^ (v.len() as u64),
            Self::Indexed { version, len, .. } => *version ^ ((*len as u64) << 16),
        }
    }

    pub fn get(&self, idx: usize) -> Option<LogEntry> {
        match self {
            Self::Owned(v) => v.get(idx).cloned(),
            Self::Indexed { len, get, .. } => (idx < *len).then(|| get(idx)),
        }
    }
}

/// One styled run decoded from ANSI SGR escape sequences (`\x1b[...m`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnsiSpan {
    pub text: String,
    pub fg: Option<u8>,
    pub bold: bool,
    pub dim: bool,
}

/// Parses basic ANSI SGR escape codes (reset `0`, bold `1`, dim `2`, standard 30–37 & bright
/// 90–97 foreground colors) into plain styled runs.
pub fn parse_ansi_sgr(input: &str) -> Vec<AnsiSpan> {
    let mut out = Vec::new();
    let mut cur_fg: Option<u8> = None;
    let mut bold = false;
    let mut dim = false;
    let mut rest = input;
    while let Some(esc_pos) = rest.find("\x1b[") {
        if esc_pos > 0 {
            out.push(AnsiSpan {
                text: rest[..esc_pos].to_owned(),
                fg: cur_fg,
                bold,
                dim,
            });
        }
        let after = &rest[(esc_pos + 2)..];
        if let Some(m_pos) = after.find('m') {
            let codes = &after[..m_pos];
            if codes.is_empty() {
                cur_fg = None;
                bold = false;
                dim = false;
            } else {
                for part in codes.split(';') {
                    match part.parse::<u16>().unwrap_or(0) {
                        0 => {
                            cur_fg = None;
                            bold = false;
                            dim = false;
                        }
                        1 => bold = true,
                        2 => dim = true,
                        22 => {
                            bold = false;
                            dim = false;
                        }
                        30..=37 => cur_fg = Some(part.parse::<u8>().unwrap_or(37)),
                        90..=97 => cur_fg = Some(part.parse::<u8>().unwrap_or(97)),
                        39 => cur_fg = None,
                        _ => {}
                    }
                }
            }
            rest = &after[(m_pos + 1)..];
        } else {
            out.push(AnsiSpan {
                text: rest.to_owned(),
                fg: cur_fg,
                bold,
                dim,
            });
            return out;
        }
    }
    if !rest.is_empty() {
        out.push(AnsiSpan {
            text: rest.to_owned(),
            fg: cur_fg,
            bold,
            dim,
        });
    }
    out
}

pub(crate) fn strip_ansi_fast(input: &str) -> String {
    if !input.contains("\x1b[") {
        return input.to_owned();
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(pos) = rest.find("\x1b[") {
        out.push_str(&rest[..pos]);
        let after = &rest[(pos + 2)..];
        if let Some(m) = after.find('m') {
            rest = &after[(m + 1)..];
        } else {
            return out;
        }
    }
    out.push_str(rest);
    out
}

/// Deterministic 100,000-row virtual log entry generator for zero-allocation showcases and tests.
/// Structured JSON payloads and stacktraces are generated lazily only when `get(idx)` is called.
pub fn generate_demo_log_entry(idx: usize) -> LogEntry {
    const TARGETS: [&str; 6] = [
        "gpu::dx12",
        "rune::layout",
        "http::gateway",
        "db::replica",
        "auth::oauth",
        "worker::sync",
    ];
    let secs = (idx / 12) % 86_400;
    let hh = secs / 3600;
    let mm = (secs % 3600) / 60;
    let ss = secs % 60;
    let ms = (idx * 83) % 1000;
    let level = match idx % 29 {
        0 => LogLevel::Error,
        1 | 9 | 17 => LogLevel::Warn,
        2 | 6 | 14 | 22 => LogLevel::Debug,
        3 | 19 => LogLevel::Trace,
        _ => LogLevel::Info,
    };
    let target = TARGETS[idx % TARGETS.len()];
    let shard = idx % 8;
    let latency_ms = 180 + (idx % 340);
    let message = match level {
        LogLevel::Error => format!(
            "\x1b[1;31mretry exhausted\x1b[0m shard={shard} req_id=rx-{idx:06} latency=\x1b[33m{latency_ms}ms\x1b[0m"
        ),
        LogLevel::Warn => format!(
            "\x1b[33mbackpressure\x1b[0m queue_depth={} worker={} threshold=80%",
            62 + (idx % 35),
            idx % 12
        ),
        LogLevel::Info => format!(
            "\x1b[32mcommitted\x1b[0m batch={} rows={} dur=\x1b[36m{}.{}ms\x1b[0m",
            idx / 4,
            128 + (idx % 512),
            1 + (idx % 9),
            idx % 10
        ),
        LogLevel::Debug => format!(
            "cache \x1b[34mlookup\x1b[0m key=v2:{:x} hit={} frame={idx}",
            idx.wrapping_mul(2654435761) & 0xFFFF,
            !idx.is_multiple_of(3)
        ),
        LogLevel::Trace => format!(
            "\x1b[90mtrace span\x1b[0m enter=node_{} alloc_bytes={}",
            idx % 16,
            256 + (idx % 1024)
        ),
    };
    let payload = format!(
        "{{\n  \"req_id\": \"rx-{idx:06}\",\n  \"level\": \"{}\",\n  \"module\": \"{target}\",\n  \"shard\": {shard},\n  \"latency_ms\": {latency_ms},\n  \"region\": \"{}\"\n}}",
        level.as_str(),
        ["cn-hangzhou", "cn-shanghai", "us-west-2"][idx % 3],
    );
    let stacktrace = matches!(level, LogLevel::Error | LogLevel::Warn).then(|| {
        format!(
            "0: {target}::dispatch_batch\n    at crates/antd-desktop/src/devtools/log_viewer.rs:{}\n1: tokio::runtime::task::Core::poll\n    at registry/tokio-1.41/src/runtime/task/core.rs:328\n2: worker::sync::drain_shard (shard={shard}, req_id=rx-{idx:06})",
            142 + (idx % 60),
        )
    });
    LogEntry {
        id: idx,
        timestamp: format!("{hh:02}:{mm:02}:{ss:02}.{ms:03}"),
        level,
        target: target.to_owned(),
        message,
        payload: Some(payload),
        stacktrace,
    }
}

/// Generates a deterministic live burst entry appended while burst streaming is active.
pub(crate) fn generate_burst_log_entry(seq: usize, base_id: usize) -> LogEntry {
    let id = base_id + seq;
    let level = match seq % 11 {
        0 => LogLevel::Error,
        3 | 7 => LogLevel::Warn,
        2 | 6 => LogLevel::Debug,
        _ => LogLevel::Info,
    };
    let target = ["stream::ws", "gpu::dx12", "http::gateway", "db::wal"][seq % 4];
    let secs = (seq / 8) % 60;
    let mins = (seq / 480) % 60;
    let ms = (seq * 123) % 1000;
    let message = match level {
        LogLevel::Error => format!(
            "\x1b[1;31mburst timeout\x1b[0m seq={seq} peer=edge-{} retry=3",
            seq % 5
        ),
        LogLevel::Warn => format!(
            "\x1b[33mqueue spike\x1b[0m depth={} seq={seq} target=80",
            82 + (seq % 19)
        ),
        LogLevel::Debug => format!("frame commit seq={seq} gpu_us={}", 410 + (seq % 280)),
        _ => format!("\x1b[32mlive event\x1b[0m ingested seq={seq} batch={}", seq / 4),
    };
    LogEntry {
        id,
        timestamp: format!("14:{mins:02}:{secs:02}.{ms:03}"),
        level,
        target: target.to_owned(),
        message,
        payload: Some(format!(
            "{{\n  \"live\": true,\n  \"seq\": {seq},\n  \"level\": \"{}\",\n  \"module\": \"{target}\"\n}}",
            level.as_str()
        )),
        stacktrace: (level == LogLevel::Error)
            .then(|| format!("0: {target}::on_burst_tick (seq={seq})")),
    }
}

/// Finds all byte match ranges in `haystack` for literal or regex search queries.
pub fn find_match_ranges(
    haystack: &str,
    query: &str,
    regex_mode: bool,
    case_sensitive: bool,
    compiled: Option<&SafeRegex>,
) -> Vec<Range<usize>> {
    if query.is_empty() || haystack.is_empty() {
        return Vec::new();
    }
    if regex_mode {
        let Some(re) = compiled else {
            return Vec::new();
        };
        return re
            .find_all(haystack)
            .into_iter()
            .filter(|&(s, e)| s < e && haystack.is_char_boundary(s) && haystack.is_char_boundary(e))
            .map(|(s, e)| s..e)
            .collect();
    }

    let mut out = Vec::new();
    if case_sensitive {
        let mut start = 0usize;
        while let Some(pos) = haystack[start..].find(query) {
            let s = start + pos;
            let e = s + query.len();
            if s < e {
                out.push(s..e);
            }
            start = e.max(s + 1);
            if start >= haystack.len() {
                break;
            }
        }
    } else {
        let h_low = haystack.to_ascii_lowercase();
        let q_low = query.to_ascii_lowercase();
        let mut start = 0usize;
        while let Some(pos) = h_low[start..].find(&q_low) {
            let s = start + pos;
            let e = s + q_low.len();
            if s < e && haystack.is_char_boundary(s) && haystack.is_char_boundary(e) {
                out.push(s..e);
            }
            start = e.max(s + 1);
            if start >= h_low.len() {
                break;
            }
        }
    }
    out
}

#[derive(Clone, Debug)]
pub(crate) struct LogLevelIndex {
    pub sig: (u64, usize, usize, bool),
    pub level_bits: Rc<Vec<u8>>,
    pub counts: [usize; 5],
}

#[derive(Clone, Debug)]
pub(crate) struct LogFilterCache {
    pub sig: (u64, usize, usize, bool, u8, String, bool, bool),
    pub indices: Rc<Vec<usize>>,
    pub counts: [usize; 5],
    pub regex_error: Option<String>,
}
