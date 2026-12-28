//! Pure-Rust digital [`LogicAnalyzer`] with:
//! - `8` or `16` stacked digital square-wave channels + collapsible Hex parallel bus
//! - Built-in protocol decoders rendering colored bubbles directly above tracks:
//!   - **`SPI`** (`CS`, `SCLK`, `MOSI`, `MISO` byte frames)
//!   - **`I2C`** (`SCL`, `SDA`: `START` / `ADDR` / `ACK` / `DATA` / `STOP`)
//!   - **`UART`** (`TX`/`RX` 8N1 byte frames)
//! - Edge-snapping timing cursors **`T1` / `T2`** with exact `Δt` and `f = 1/Δt` readout
//! - Wheel zoom, drag pan, `Escape` rollback, and strict **`0 FPS` idle**.

use std::rc::Rc;

use rune::{
    Color, Cursor, Drag, DragHandler, El, LineCap, LiveRev, LiveText, Shape, StateAccess,
    Transition, Tx, WheelEvent, WheelHandler, canvas_with_live, col, el, row, text,
};

use antd_primitives::context::UiCtx;
use antd_primitives::plot::PlotVisualPreset;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::types::hex;

use crate::locale::DesktopLocale;

use super::{
    ensure_signal_aa_contrast, format_freq_compact, format_time_compact, instrument_border_color,
    instrument_panel_bg, instrument_text_muted, signal_chip_btn,
};

/// Semantic sub-parts exposed by [`LogicAnalyzer`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LogicAnalyzerPart {
    Root,
    Controls,
    Tracks,
    Readout,
}

/// Supported built-in digital protocol decoders.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LogicProtocol {
    #[default]
    Spi,
    I2c,
    Uart,
}

impl LogicProtocol {
    pub const ALL: [Self; 3] = [Self::Spi, Self::I2c, Self::Uart];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Spi => "SPI",
            Self::I2c => "I2C",
            Self::Uart => "UART",
        }
    }
}

/// Semantic category for a decoded protocol bubble.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BubbleKind {
    Start,
    Stop,
    Address,
    Data,
    Ack,
    Nack,
}

/// One decoded protocol frame bubble spanning `[start_idx, end_idx]` sample indices.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecodedBubble {
    pub track_idx: usize,
    pub start_idx: usize,
    pub end_idx: usize,
    pub kind: BubbleKind,
    pub label: String,
    pub byte_value: Option<u8>,
}

/// One digital logic channel (`0 = LOW`, `1 = HIGH`).
#[derive(Clone, Debug)]
pub struct LogicChannel {
    pub name: String,
    pub color: Color,
    pub samples: Vec<u8>,
}

/// Parallel bus group rendered as a collapsible Hex value track.
#[derive(Clone, Debug)]
pub struct LogicBusGroup {
    pub name: String,
    pub channel_indices: Vec<usize>,
}

/// Pure-Rust SPI decoder (Mode 0: sample on rising `SCLK` while `CS` is LOW, MSB first).
pub fn decode_spi(cs: &[u8], sclk: &[u8], mosi: &[u8], miso: &[u8]) -> Vec<DecodedBubble> {
    let n = cs.len().min(sclk.len()).min(mosi.len()).min(miso.len());
    let mut out = Vec::new();
    let mut mosi_byte = 0u8;
    let mut miso_byte = 0u8;
    let mut bit_cnt = 0usize;
    let mut byte_start = 0usize;

    for i in 1..n {
        if cs[i] != 0 {
            bit_cnt = 0;
            mosi_byte = 0;
            miso_byte = 0;
            continue;
        }
        // Rising edge of SCLK
        if sclk[i - 1] == 0 && sclk[i] != 0 {
            if bit_cnt == 0 {
                byte_start = i;
            }
            mosi_byte = (mosi_byte << 1) | (mosi[i] & 1);
            miso_byte = (miso_byte << 1) | (miso[i] & 1);
            bit_cnt += 1;
            if bit_cnt == 8 {
                out.push(DecodedBubble {
                    track_idx: 2,
                    start_idx: byte_start,
                    end_idx: i + 1,
                    kind: BubbleKind::Data,
                    label: format!("0x{mosi_byte:02X}"),
                    byte_value: Some(mosi_byte),
                });
                out.push(DecodedBubble {
                    track_idx: 3,
                    start_idx: byte_start,
                    end_idx: i + 1,
                    kind: BubbleKind::Data,
                    label: format!("0x{miso_byte:02X}"),
                    byte_value: Some(miso_byte),
                });
                bit_cnt = 0;
                mosi_byte = 0;
                miso_byte = 0;
            }
        }
    }
    out
}

/// Pure-Rust I2C decoder (`START`, 7-bit `ADDR`, `R/W`, `ACK/NACK`, `DATA`, `STOP`).
pub fn decode_i2c(scl: &[u8], sda: &[u8]) -> Vec<DecodedBubble> {
    let n = scl.len().min(sda.len());
    let mut out = Vec::new();
    let mut active = false;
    let mut expecting_addr = false;
    let mut bit_cnt = 0usize;
    let mut cur_byte = 0u8;
    let mut byte_start = 0usize;

    for i in 1..n {
        let scl_hi = scl[i - 1] != 0 && scl[i] != 0;
        // START: SDA falling while SCL high
        if scl_hi && sda[i - 1] != 0 && sda[i] == 0 {
            active = true;
            expecting_addr = true;
            bit_cnt = 0;
            cur_byte = 0;
            out.push(DecodedBubble {
                track_idx: 1,
                start_idx: i.saturating_sub(1),
                end_idx: i + 2,
                kind: BubbleKind::Start,
                label: "S".into(),
                byte_value: None,
            });
            continue;
        }
        // STOP: SDA rising while SCL high
        if scl_hi && sda[i - 1] == 0 && sda[i] != 0 {
            active = false;
            bit_cnt = 0;
            out.push(DecodedBubble {
                track_idx: 1,
                start_idx: i.saturating_sub(1),
                end_idx: i + 2,
                kind: BubbleKind::Stop,
                label: "P".into(),
                byte_value: None,
            });
            continue;
        }
        // Rising edge of SCL samples SDA
        if active && scl[i - 1] == 0 && scl[i] != 0 {
            if bit_cnt < 8 {
                if bit_cnt == 0 {
                    byte_start = i;
                }
                cur_byte = (cur_byte << 1) | (sda[i] & 1);
                bit_cnt += 1;
                if bit_cnt == 8 {
                    if expecting_addr {
                        let addr = cur_byte >> 1;
                        let rw = if cur_byte & 1 != 0 { "R" } else { "W" };
                        out.push(DecodedBubble {
                            track_idx: 1,
                            start_idx: byte_start,
                            end_idx: i + 1,
                            kind: BubbleKind::Address,
                            label: format!("0x{addr:02X} {rw}"),
                            byte_value: Some(addr),
                        });
                        expecting_addr = false;
                    } else {
                        out.push(DecodedBubble {
                            track_idx: 1,
                            start_idx: byte_start,
                            end_idx: i + 1,
                            kind: BubbleKind::Data,
                            label: format!("0x{cur_byte:02X}"),
                            byte_value: Some(cur_byte),
                        });
                    }
                }
            } else {
                let is_ack = sda[i] == 0;
                out.push(DecodedBubble {
                    track_idx: 1,
                    start_idx: i,
                    end_idx: i + 3,
                    kind: if is_ack { BubbleKind::Ack } else { BubbleKind::Nack },
                    label: if is_ack { "A".into() } else { "N".into() },
                    byte_value: None,
                });
                bit_cnt = 0;
                cur_byte = 0;
            }
        }
    }
    out
}

/// Pure-Rust UART 8N1 decoder (LSB first, idle high).
pub fn decode_uart(line: &[u8], samples_per_bit: usize, track_idx: usize) -> Vec<DecodedBubble> {
    let spb = samples_per_bit.max(2);
    let mut out = Vec::new();
    let mut i = 1usize;
    while i + spb * 10 <= line.len() {
        if line[i - 1] != 0 && line[i] == 0 {
            let start = i;
            let mut byte = 0u8;
            for bit in 0..8 {
                let sample_idx = start + spb * (bit + 1) + spb / 2;
                if sample_idx < line.len() && line[sample_idx] != 0 {
                    byte |= 1 << bit;
                }
            }
            let end = (start + spb * 10).min(line.len());
            let ch = if (0x20..=0x7E).contains(&byte) {
                format!("'{}' (0x{byte:02X})", byte as char)
            } else {
                format!("0x{byte:02X}")
            };
            out.push(DecodedBubble {
                track_idx,
                start_idx: start,
                end_idx: end,
                kind: BubbleKind::Data,
                label: ch,
                byte_value: Some(byte),
            });
            i = end;
        } else {
            i += 1;
        }
    }
    out
}

/// Snaps `target_idx` to the nearest logic edge across `channels` within `max_radius` samples.
pub fn snap_to_nearest_edge(
    channels: &[LogicChannel],
    target_idx: f64,
    max_radius: usize,
) -> f64 {
    let base = target_idx.round().max(0.0) as isize;
    let rad = max_radius.max(1) as isize;
    let mut best_dist = f64::INFINITY;
    let mut best_idx = target_idx;
    for ch in channels {
        let lo = (base - rad).max(1) as usize;
        let hi = (base + rad).max(1) as usize;
        let end = hi.min(ch.samples.len().saturating_sub(1));
        for i in lo..=end {
            if ch.samples[i] != ch.samples[i - 1] {
                let d = (i as f64 - target_idx).abs();
                if d < best_dist {
                    best_dist = d;
                    best_idx = i as f64;
                }
            }
        }
    }
    best_idx
}

/// Synthesizes a deterministic 8- or 16-channel SPI capture (`MOSI = [0x9F, 0xA5, 0x3C]`,
/// `MISO = [0xEF, 0x40, 0x16]`).
pub fn synthesize_spi_capture(channel_count: usize) -> (Vec<LogicChannel>, f64, Vec<DecodedBubble>) {
    let sample_rate = 10_000_000.0; // 10 MHz
    let mosi_bytes = [0x9F_u8, 0xA5, 0x3C];
    let miso_bytes = [0xEF_u8, 0x40, 0x16];
    let half_clk = 4usize;

    let mut cs = vec![1u8; 10];
    let mut sclk = vec![0u8; 10];
    let mut mosi = vec![0u8; 10];
    let mut miso = vec![0u8; 10];

    for (&tx, &rx) in mosi_bytes.iter().zip(&miso_bytes) {
        for bit in (0..8).rev() {
            let b_tx = (tx >> bit) & 1;
            let b_rx = (rx >> bit) & 1;
            for _ in 0..half_clk {
                cs.push(0);
                sclk.push(0);
                mosi.push(b_tx);
                miso.push(b_rx);
            }
            for _ in 0..half_clk {
                cs.push(0);
                sclk.push(1);
                mosi.push(b_tx);
                miso.push(b_rx);
            }
        }
        // Inter-byte gap
        for _ in 0..8 {
            cs.push(0);
            sclk.push(0);
            mosi.push(0);
            miso.push(0);
        }
    }
    for _ in 0..14 {
        cs.push(1);
        sclk.push(0);
        mosi.push(0);
        miso.push(0);
    }

    let len = cs.len();
    let bubbles = decode_spi(&cs, &sclk, &mosi, &miso);
    let palette = [
        hex(0xFF7A45),
        hex(0xFADB14),
        hex(0x36CFC9),
        hex(0x73D13D),
        hex(0x4096FF),
        hex(0xFF4D8D),
        hex(0x9254DE),
        hex(0xFFA940),
    ];
    let names = ["CS#", "SCLK", "MOSI", "MISO", "D0", "D1", "D2", "D3", "D4", "D5", "D6", "D7", "INT#", "RDY", "RST#", "SYNC"];
    let mut channels = vec![
        LogicChannel { name: "CS#".into(), color: palette[0], samples: cs },
        LogicChannel { name: "SCLK".into(), color: palette[1], samples: sclk },
        LogicChannel { name: "MOSI".into(), color: palette[2], samples: mosi },
        LogicChannel { name: "MISO".into(), color: palette[3], samples: miso },
    ];
    let target_ch = if channel_count >= 16 { 16 } else { 8 };
    for ch_i in 4..target_ch {
        let bit_idx = ch_i - 4;
        let samples = (0..len)
            .map(|i| {
                let word = (i / 18) as u32;
                let v = word.wrapping_mul(37).wrapping_add(0x2A);
                ((v >> (bit_idx % 8)) & 1) as u8
            })
            .collect();
        channels.push(LogicChannel {
            name: names.get(ch_i).copied().unwrap_or("AUX").into(),
            color: palette[ch_i % palette.len()],
            samples,
        });
    }
    (channels, sample_rate, bubbles)
}

/// Synthesizes a deterministic I2C transaction (`START -> ADDR 0x50 W -> ACK -> 0xA5 -> ACK -> 0x3C -> ACK -> STOP`).
pub fn synthesize_i2c_capture(channel_count: usize) -> (Vec<LogicChannel>, f64, Vec<DecodedBubble>) {
    let sample_rate = 4_000_000.0; // 4 MHz
    let mut scl = vec![1u8; 10];
    let mut sda = vec![1u8; 10];

    let push_pair = |scl_v: u8, sda_v: u8, n: usize, scl: &mut Vec<u8>, sda: &mut Vec<u8>| {
        for _ in 0..n {
            scl.push(scl_v);
            sda.push(sda_v);
        }
    };
    // START
    push_pair(1, 0, 6, &mut scl, &mut sda);
    push_pair(0, 0, 4, &mut scl, &mut sda);

    let frames: [u8; 3] = [(0x50 << 1), 0xA5, 0x3C];
    for b in frames {
        for bit in (0..8).rev() {
            let v = (b >> bit) & 1;
            push_pair(0, v, 3, &mut scl, &mut sda);
            push_pair(1, v, 4, &mut scl, &mut sda);
            push_pair(0, v, 2, &mut scl, &mut sda);
        }
        // ACK (SDA pulled low)
        push_pair(0, 0, 3, &mut scl, &mut sda);
        push_pair(1, 0, 4, &mut scl, &mut sda);
        push_pair(0, 0, 2, &mut scl, &mut sda);
    }
    // STOP
    push_pair(1, 0, 4, &mut scl, &mut sda);
    push_pair(1, 1, 12, &mut scl, &mut sda);

    let len = scl.len();
    let bubbles = decode_i2c(&scl, &sda);
    let palette = [hex(0xFADB14), hex(0x36CFC9), hex(0x73D13D), hex(0x4096FF), hex(0xFF7A45), hex(0xFF4D8D)];
    let mut channels = vec![
        LogicChannel { name: "SCL".into(), color: palette[0], samples: scl },
        LogicChannel { name: "SDA".into(), color: palette[1], samples: sda },
    ];
    let target_ch = if channel_count >= 16 { 16 } else { 8 };
    for ch_i in 2..target_ch {
        let samples = (0..len)
            .map(|i| (((i / (6 + ch_i)) + ch_i) % 2) as u8)
            .collect();
        channels.push(LogicChannel {
            name: format!("D{}", ch_i - 2),
            color: palette[ch_i % palette.len()],
            samples,
        });
    }
    (channels, sample_rate, bubbles)
}

/// Synthesizes a deterministic UART 8N1 capture transmitting ASCII `"OK!"` (`[0x4F, 0x4B, 0x21]`).
pub fn synthesize_uart_capture(channel_count: usize) -> (Vec<LogicChannel>, f64, Vec<DecodedBubble>) {
    let spb = 8usize;
    let sample_rate = 921_600.0; // 115200 baud * 8x oversample
    let mut tx = vec![1u8; 14];
    for &b in b"OK!" {
        // Start bit
        tx.extend(std::iter::repeat_n(0u8, spb));
        for bit in 0..8 {
            tx.extend(std::iter::repeat_n((b >> bit) & 1, spb));
        }
        // Stop bit
        tx.extend(std::iter::repeat_n(1u8, spb * 2));
    }
    tx.extend(std::iter::repeat_n(1u8, 18));
    let len = tx.len();
    let bubbles = decode_uart(&tx, spb, 0);
    let palette = [hex(0x36CFC9), hex(0x73D13D), hex(0xFADB14), hex(0x4096FF), hex(0xFF4D8D), hex(0xFFA940)];
    let mut channels = vec![
        LogicChannel { name: "UART TX".into(), color: palette[0], samples: tx.clone() },
        LogicChannel { name: "UART RX".into(), color: palette[1], samples: vec![1u8; len] },
    ];
    let target_ch = if channel_count >= 16 { 16 } else { 8 };
    for ch_i in 2..target_ch {
        let samples = (0..len)
            .map(|i| (((i / 12) ^ ch_i) & 1) as u8)
            .collect();
        channels.push(LogicChannel {
            name: format!("GPIO{}", ch_i - 2),
            color: palette[ch_i % palette.len()],
            samples,
        });
    }
    (channels, sample_rate, bubbles)
}

#[derive(Clone, Debug)]
struct LogicUiState {
    protocol: LogicProtocol,
    channel_count: usize,
    show_bus_hex: bool,
    edge_snap: bool,
    view_start: f64,
    view_span: f64,
    cursor_t1: f64,
    cursor_t2: f64,
    render_sig: (LogicProtocol, usize, bool, bool),
    rev: LiveRev,
    delta_text: LiveText,
}

impl Default for LogicUiState {
    fn default() -> Self {
        Self {
            protocol: LogicProtocol::Spi,
            channel_count: 8,
            show_bus_hex: true,
            edge_snap: true,
            view_start: 0.0,
            view_span: 260.0,
            cursor_t1: 18.0,
            cursor_t2: 82.0,
            render_sig: (LogicProtocol::Spi, 8, true, true),
            rev: LiveRev::new(),
            delta_text: LiveText::new(""),
        }
    }
}

pub type LogicProtocolFn = Rc<dyn Fn(StateAccess<'_>, LogicProtocol, &mut Tx)>;

/// Interactive multi-channel digital [`LogicAnalyzer`] with protocol decoder bubbles and
/// edge-snapping `T1`/`T2` cursors.
pub struct LogicAnalyzer {
    key: String,
    channels: Option<Vec<LogicChannel>>,
    bubbles: Option<Vec<DecodedBubble>>,
    sample_rate: f64,
    protocol: Option<LogicProtocol>,
    channel_count: Option<usize>,
    show_bus_hex: Option<bool>,
    edge_snap: Option<bool>,
    height: f32,
    preset: PlotVisualPreset,
    on_protocol_change: Option<LogicProtocolFn>,
    parts: PartModifiers<LogicAnalyzerPart>,
}

impl LogicAnalyzer {
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            channels: None,
            bubbles: None,
            sample_rate: 10_000_000.0,
            protocol: None,
            channel_count: None,
            show_bus_hex: None,
            edge_snap: None,
            height: 290.0,
            preset: PlotVisualPreset::InstrumentDark,
            on_protocol_change: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn capture(
        mut self,
        channels: Vec<LogicChannel>,
        sample_rate: f64,
        bubbles: Vec<DecodedBubble>,
    ) -> Self {
        self.channels = Some(channels);
        self.sample_rate = sample_rate.max(1.0);
        self.bubbles = Some(bubbles);
        self
    }

    pub fn protocol(mut self, protocol: LogicProtocol) -> Self {
        self.protocol = Some(protocol);
        self
    }

    pub fn channel_count(mut self, count: usize) -> Self {
        self.channel_count = Some(if count >= 16 { 16 } else { 8 });
        self
    }

    pub fn show_bus_hex(mut self, show: bool) -> Self {
        self.show_bus_hex = Some(show);
        self
    }

    pub fn edge_snap(mut self, enabled: bool) -> Self {
        self.edge_snap = Some(enabled);
        self
    }

    pub fn height(mut self, h: f32) -> Self {
        self.height = h.max(180.0);
        self
    }

    pub fn preset(mut self, preset: PlotVisualPreset) -> Self {
        self.preset = preset;
        self
    }

    pub fn on_protocol_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, LogicProtocol, &mut Tx) + 'static,
    ) -> Self {
        self.on_protocol_change = Some(Rc::new(move |sa, p, tx| {
            if let Some(s) = sa.cast::<S>() {
                f(s, p, tx);
            }
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<LogicAnalyzerPart>) -> Self {
        self.parts.extend_from(parts);
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().signal;
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let st_key = format!("{}::la_ui", self.key);
        let mut ui = store.get_or_insert_with(&scope, &st_key, LogicUiState::default);

        let protocol = self.protocol.unwrap_or(ui.protocol);
        let ch_count = self.channel_count.unwrap_or(ui.channel_count);
        let show_bus = self.show_bus_hex.unwrap_or(ui.show_bus_hex);
        let edge_snap = self.edge_snap.unwrap_or(ui.edge_snap);

        let (channels, sr, bubbles) = if let Some(chs) = self.channels {
            (chs, self.sample_rate, self.bubbles.unwrap_or_default())
        } else {
            match protocol {
                LogicProtocol::Spi => synthesize_spi_capture(ch_count),
                LogicProtocol::I2c => synthesize_i2c_capture(ch_count),
                LogicProtocol::Uart => synthesize_uart_capture(ch_count),
            }
        };

        let total_samples = channels.iter().map(|c| c.samples.len()).max().unwrap_or(100).max(16) as f64;
        let next_sig = (protocol, channels.len(), show_bus, edge_snap);
        let mut need_save = false;
        if ui.view_span > total_samples || ui.view_span < 8.0 {
            ui.view_start = 0.0;
            ui.view_span = total_samples;
            ui.cursor_t1 = (total_samples * 0.14).round();
            ui.cursor_t2 = (total_samples * 0.42).round();
            need_save = true;
        }
        if ui.render_sig != next_sig {
            ui.render_sig = next_sig;
            need_save = true;
        }
        if need_save {
            ui.rev.bump();
            store.set(&scope, &st_key, ui.clone());
        }
        let update_delta_text = |u: &LogicUiState| {
            let dt = (u.cursor_t2 - u.cursor_t1).abs() / sr;
            let f_str = if dt > 1e-12 {
                format_freq_compact(1.0 / dt)
            } else {
                "—".into()
            };
            u.delta_text.set(format!(
                "T1 {}  ·  T2 {}  ·  Δt {}  ·  f {f_str}",
                format_time_compact(u.cursor_t1 / sr),
                format_time_compact(u.cursor_t2 / sr),
                format_time_compact(dt),
            ));
        };
        update_delta_text(&ui);

        let panel_bg = instrument_panel_bg(theme, self.preset);
        let panel_bdr = instrument_border_color(theme, self.preset);
        let fg_mut = instrument_text_muted(theme, self.preset);

        // Controls row
        let mut proto_row = row()
            .flex_wrap()
            .gap(4.0)
            .items_center()
            .child(text(&loc.protocol_label).font(theme.font_tabular(10.0)).color(fg_mut));
        for p in LogicProtocol::ALL {
            let (st_p, sc_p, k_p, cb_p) = (
                store.clone(),
                scope.clone(),
                st_key.clone(),
                self.on_protocol_change.clone(),
            );
            proto_row = proto_row.child(signal_chip_btn(
                format!("{}-proto-{}", self.key, p.label()),
                p.label(),
                protocol == p,
                self.preset,
                theme,
                move |sa, tx| {
                    st_p.update(&sc_p, &k_p, LogicUiState::default, |u| {
                        u.protocol = p;
                        u.view_start = 0.0;
                        u.view_span = 10_000.0; // triggers re-fit to new capture length
                    });
                    if let Some(cb) = &cb_p {
                        cb(sa, p, tx);
                    }
                },
            ));
        }

        let (st_8, sc_8, k_8) = (store.clone(), scope.clone(), st_key.clone());
        let (st_16, sc_16, k_16) = (store.clone(), scope.clone(), st_key.clone());
        let (st_bus, sc_bus, k_bus) = (store.clone(), scope.clone(), st_key.clone());
        let (st_sn, sc_sn, k_sn) = (store.clone(), scope.clone(), st_key.clone());
        let (st_rs, sc_rs, k_rs) = (store.clone(), scope.clone(), st_key.clone());

        let right_ctrl = row()
            .flex_wrap()
            .gap(4.0)
            .items_center()
            .child(signal_chip_btn(
                format!("{}-ch8", self.key),
                &loc.ch_8,
                channels.len() <= 8,
                self.preset,
                theme,
                move |_, _| {
                    st_8.update(&sc_8, &k_8, LogicUiState::default, |u| u.channel_count = 8);
                },
            ))
            .child(signal_chip_btn(
                format!("{}-ch16", self.key),
                &loc.ch_16,
                channels.len() >= 16,
                self.preset,
                theme,
                move |_, _| {
                    st_16.update(&sc_16, &k_16, LogicUiState::default, |u| u.channel_count = 16);
                },
            ))
            .child(signal_chip_btn(
                format!("{}-bus", self.key),
                if show_bus { &loc.bus_hex_hide } else { &loc.bus_hex_show },
                show_bus,
                self.preset,
                theme,
                move |_, _| {
                    st_bus.update(&sc_bus, &k_bus, LogicUiState::default, |u| u.show_bus_hex = !u.show_bus_hex);
                },
            ))
            .child(signal_chip_btn(
                format!("{}-snap", self.key),
                if edge_snap { &loc.edge_snap_on } else { &loc.edge_snap_off },
                edge_snap,
                self.preset,
                theme,
                move |_, _| {
                    st_sn.update(&sc_sn, &k_sn, LogicUiState::default, |u| u.edge_snap = !u.edge_snap);
                },
            ))
            .child(signal_chip_btn(
                format!("{}-reset", self.key),
                &loc.reset_view,
                false,
                self.preset,
                theme,
                move |_, tx| {
                    st_rs.update(&sc_rs, &k_rs, LogicUiState::default, |u| {
                        u.view_start = 0.0;
                        u.view_span = total_samples;
                        u.rev.bump();
                    });
                    tx.live_only();
                },
            ));

        let controls = self.parts.apply_part(
            LogicAnalyzerPart::Controls,
            row()
                .w_full()
                .min_w(0.0)
                .flex_wrap()
                .gap(8.0)
                .items_center()
                .justify_between()
                .child(proto_row)
                .child(right_ctrl),
            theme,
        );

        let readout_bg = if self.preset == PlotVisualPreset::InstrumentDark {
            hex(0x162230)
        } else {
            theme.color_fill_tertiary
        };
        let readout_fg = ensure_signal_aa_contrast(
            if self.preset == PlotVisualPreset::InstrumentDark {
                hex(0xE6EEF5)
            } else {
                theme.color_text
            },
            readout_bg,
            4.5,
        );
        let readout_bar = self.parts.apply_part(
            LogicAnalyzerPart::Readout,
            row()
                .w_full()
                .min_w(0.0)
                .px(8.0)
                .h(22.0)
                .gap(8.0)
                .center_y()
                .justify_between()
                .radius(4.0)
                .fill(readout_bg)
                .border(1.0, panel_bdr)
                .child(
                    text("")
                        .key(format!("{}-delta", self.key))
                        .min_w(0.0)
                        .grow(1.0)
                        .font(theme.font_tabular(10.0))
                        .color(readout_fg)
                        .truncate()
                        .live_text(&ui.delta_text),
                )
                .child(
                    text(format!("{} · {:.2} MHz", bubbles.len(), sr / 1_000_000.0))
                        .font(theme.font_tabular(9.5))
                        .color(ensure_signal_aa_contrast(fg_mut, readout_bg, 4.5))
                        .shrink_by(0.0),
                ),
            theme,
        );

        // Build left gutter + scrollable/zoomable canvas tracks
        let bus_extra = usize::from(show_bus && channels.len() >= 8);
        let total_rows = channels.len() + bus_extra;
        let row_h = (self.height / total_rows.max(1) as f32).clamp(20.0, 36.0);
        let total_h = row_h * total_rows as f32;

        let gutter = col()
            .w(74.0)
            .h(total_h)
            .shrink_by(0.0)
            .children(channels.iter().enumerate().map(|(i, ch)| {
                let c_bg = panel_bg;
                let lbl_c = ensure_signal_aa_contrast(
                    if self.preset == PlotVisualPreset::InstrumentDark {
                        hex(0xD8E4F0)
                    } else {
                        theme.color_text
                    },
                    c_bg,
                    4.5,
                );
                row()
                    .w_full()
                    .h(row_h)
                    .px(6.0)
                    .gap(5.0)
                    .center_y()
                    .border_sides([0.0, 1.0, 1.0, 0.0], panel_bdr)
                    .child(el().w(6.0).h(6.0).radius(3.0).fill(ch.color).shrink_by(0.0))
                    .child(
                        text(format!("{} {}", i, ch.name))
                            .font(theme.font_tabular(9.5))
                            .color(lbl_c)
                            .truncate(),
                    )
            }))
            .children((bus_extra > 0).then(|| {
                row()
                    .w_full()
                    .h(row_h)
                    .px(6.0)
                    .gap(5.0)
                    .center_y()
                    .border_sides([0.0, 1.0, 0.0, 0.0], panel_bdr)
                    .child(el().w(6.0).h(6.0).radius(1.0).fill(hex(0x9254DE)).shrink_by(0.0))
                    .child(
                        text("BUS Hex")
                            .font(theme.font_tabular(9.5))
                            .color(ensure_signal_aa_contrast(
                                if self.preset == PlotVisualPreset::InstrumentDark {
                                    hex(0xD8E4F0)
                                } else {
                                    theme.color_text
                                },
                                panel_bg,
                                4.5,
                            )),
                    )
            }));

        let chs_draw = channels.clone();
        let bubbles_draw = bubbles.clone();
        let (st_cv, sc_cv, k_cv) = (store.clone(), scope.clone(), st_key.clone());
        let surf_bg = if self.preset == PlotVisualPreset::InstrumentDark {
            hex(0x0B1016)
        } else {
            theme.color_bg_container
        };
        let sep_col = if self.preset == PlotVisualPreset::InstrumentDark {
            hex(0x1E2C3B)
        } else {
            theme.color_split
        };
        let mut has_bubbles = vec![false; channels.len()];
        for b in &bubbles {
            if let Some(slot) = has_bubbles.get_mut(b.track_idx) {
                *slot = true;
            }
        }
        let has_bubbles_draw = has_bubbles.clone();
        let canvas = canvas_with_live(&ui.rev, move |box_sz, _scale, mut shape| {
            let [w, h] = box_sz;
            shape = shape.view_box(w.max(1.0), h.max(1.0));
            let cur = st_cv.get::<LogicUiState>(&sc_cv, &k_cv).unwrap_or_default();
            let v_start = cur.view_start;
            let v_span = cur.view_span.max(8.0);
            let x_of = |idx: f64| -> f32 { ((idx - v_start) / v_span * f64::from(w)) as f32 };
            let channels_h = (chs_draw.len() as f32 * row_h).min(h);
            let bubble_h = (row_h * 0.44).clamp(11.0, 15.0);

            // Layer 1: Row lanes + digital square waves
            for (r, ch) in chs_draw.iter().enumerate() {
                let y_top = r as f32 * row_h;
                let y_bot = y_top + row_h;
                let (y_hi, y_lo) = if has_bubbles_draw.get(r).copied().unwrap_or(false) && row_h >= 24.0 {
                    let by = y_top + 3.0;
                    (by + bubble_h + 2.5, y_bot - 2.5)
                } else {
                    (y_top + row_h * 0.24, y_bot - row_h * 0.16)
                };
                shape = shape.segment([0.0, y_bot], [w, y_bot], 1.0, LineCap::Butt, sep_col);

                let i0 = (v_start.floor() as isize).max(0) as usize;
                let i1 = ((v_start + v_span).ceil() as usize + 1).min(ch.samples.len());
                if i1 > i0 + 1 {
                    let mut pts = Vec::with_capacity((i1 - i0) * 2);
                    let mut prev = ch.samples[i0] != 0;
                    pts.push([x_of(i0 as f64).clamp(-4.0, w + 4.0), if prev { y_hi } else { y_lo }]);
                    for (i, &sample) in ch.samples.iter().enumerate().take(i1).skip(i0 + 1) {
                        let bit = sample != 0;
                        let px = x_of(i as f64).clamp(-4.0, w + 4.0);
                        if bit != prev {
                            pts.push([px, if prev { y_hi } else { y_lo }]);
                            pts.push([px, if bit { y_hi } else { y_lo }]);
                            prev = bit;
                        }
                    }
                    pts.push([x_of(i1 as f64).clamp(-4.0, w + 4.0), if prev { y_hi } else { y_lo }]);
                    shape = shape.stroke(pts, 1.45, ch.color);
                }
            }

            // Layer 2: T1 / T2 edge-snapping cursor vertical lines stop cleanly above BUS Hex.
            let draw_cur_line = |mut sh: Shape, idx: f64, c: Color| -> Shape {
                let x = x_of(idx);
                if x >= -1.0 && x <= w + 1.0 {
                    sh = sh.segment([x, 0.0], [x, channels_h], 1.5, LineCap::Butt, c);
                }
                sh
            };
            shape = draw_cur_line(shape, cur.cursor_t1, hex(0xFADB14));
            shape = draw_cur_line(shape, cur.cursor_t2, hex(0x36CFC9));

            // Layer 3: Opaque protocol decoder bubbles above waveforms & cursor lines.
            for b in &bubbles_draw {
                if b.track_idx >= chs_draw.len() {
                    continue;
                }
                let bx0 = x_of(b.start_idx as f64).max(0.0);
                let bx1 = x_of(b.end_idx as f64).min(w);
                if bx1 - bx0 < 5.0 {
                    continue;
                }
                let by = b.track_idx as f32 * row_h + 3.0;
                let bc = match b.kind {
                    BubbleKind::Start => hex(0x52C41A),
                    BubbleKind::Stop => hex(0xFF4D4F),
                    BubbleKind::Address => hex(0xFAAD14),
                    BubbleKind::Data => hex(0x1677FF),
                    BubbleKind::Ack => hex(0x13C2C2),
                    BubbleKind::Nack => hex(0xFF7A45),
                };
                let opaque_bc = Color {
                    a: 1.0,
                    ..antd_tokens::alpha_over(bc.alpha(0.92), surf_bg)
                };
                shape = shape.rounded_rect(
                    [bx0 + 0.5, by, (bx1 - bx0 - 1.0).max(4.0), bubble_h],
                    3.0,
                    opaque_bc,
                );
            }

            // Top T1/T2 cursor triangle caps
            let draw_cur_cap = |mut sh: Shape, idx: f64, c: Color| -> Shape {
                let x = x_of(idx);
                if x >= -1.0 && x <= w + 1.0 {
                    sh = sh.fill(vec![[x - 5.0, 0.0], [x + 5.0, 0.0], [x, 7.0]], c);
                }
                sh
            };
            shape = draw_cur_cap(shape, cur.cursor_t1, hex(0xFADB14));
            shape = draw_cur_cap(shape, cur.cursor_t2, hex(0x36CFC9));

            // Layer 4: Opaque parallel Hex bus track (unobstructed by cursor lines)
            if show_bus && chs_draw.len() >= 8 {
                let y_top = channels_h + 3.0;
                let bh = (row_h - 6.0).max(12.0);
                let step = 18usize;
                let len = chs_draw[0].samples.len();
                let bus_fill = Color {
                    a: 1.0,
                    ..antd_tokens::alpha_over(hex(0x9254DE).alpha(0.28), surf_bg)
                };
                let mut pos = 0usize;
                while pos < len {
                    let end = (pos + step).min(len);
                    let x0 = x_of(pos as f64);
                    let x1 = x_of(end as f64);
                    if x1 >= 0.0 && x0 <= w && x1 - x0 >= 4.0 {
                        let lx = x0.max(0.0) + 1.0;
                        let rw = (x1.min(w) - lx - 1.0).max(2.0);
                        shape = shape
                            .rounded_rect([lx, y_top, rw, bh], 3.0, bus_fill)
                            .segment([lx, y_top], [lx + rw, y_top], 1.0, LineCap::Butt, hex(0xB37FEB))
                            .segment([lx, y_top + bh], [lx + rw, y_top + bh], 1.0, LineCap::Butt, hex(0xB37FEB));
                    }
                    pos = end;
                }
            }
            shape
        })
        .key(format!("{}-canvas", self.key))
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert()
        .transition(Transition::none());

        // Crisp positioned text badges inside wide protocol bubbles (separate inert overlay)
        let v_start_lbl = ui.view_start;
        let v_span_lbl = ui.view_span.max(8.0);
        let bubble_h_lbl = (row_h * 0.44).clamp(11.0, 15.0);
        let mut bubble_labels: Vec<El> = bubbles
            .iter()
            .filter(|b| b.track_idx < channels.len())
            .filter_map(|b| {
                let u0 = ((b.start_idx as f64 - v_start_lbl) / v_span_lbl).clamp(0.0, 1.0);
                let u1 = ((b.end_idx as f64 - v_start_lbl) / v_span_lbl).clamp(0.0, 1.0);
                if u1 - u0 < 0.045 {
                    return None;
                }
                let bc = match b.kind {
                    BubbleKind::Start => hex(0x52C41A),
                    BubbleKind::Stop => hex(0xFF4D4F),
                    BubbleKind::Address => hex(0xFAAD14),
                    BubbleKind::Data => hex(0x1677FF),
                    BubbleKind::Ack => hex(0x13C2C2),
                    BubbleKind::Nack => hex(0xFF7A45),
                };
                let opaque_bc = Color {
                    a: 1.0,
                    ..antd_tokens::alpha_over(bc.alpha(0.92), surf_bg)
                };
                let lbl_fg = ensure_signal_aa_contrast(Color::WHITE, opaque_bc, 4.5);
                let y = b.track_idx as f32 * row_h + 3.0;
                Some(
                    row()
                        .pin(Some(0.0), Some(y), Some(0.0), None)
                        .h(bubble_h_lbl)
                        .inert()
                        .child(el().grow(u0 as f32).flex_basis(0.0))
                        .child(
                            el().grow((u1 - u0) as f32)
                                .flex_basis(0.0)
                                .min_w(0.0)
                                .center()
                                .child(
                                    text(b.label.clone())
                                        .font(theme.font_tabular(9.0))
                                        .color(lbl_fg)
                                        .truncate(),
                                ),
                        )
                        .child(el().grow((1.0 - u1).max(0.0) as f32).flex_basis(0.0)),
                )
            })
            .collect();

        if show_bus && channels.len() >= 8 {
            let bus_y = channels.len() as f32 * row_h + 3.0;
            let bus_h = (row_h - 6.0).max(12.0);
            let step = 18usize;
            let len = channels[0].samples.len();
            let bus_fill = Color {
                a: 1.0,
                ..antd_tokens::alpha_over(hex(0x9254DE).alpha(0.28), surf_bg)
            };
            let bus_fg = ensure_signal_aa_contrast(
                if self.preset == PlotVisualPreset::InstrumentDark {
                    hex(0xEFDBFF)
                } else {
                    theme.color_text
                },
                bus_fill,
                4.5,
            );
            let mut pos = 0usize;
            while pos < len {
                let end = (pos + step).min(len);
                let u0 = ((pos as f64 - v_start_lbl) / v_span_lbl).clamp(0.0, 1.0);
                let u1 = ((end as f64 - v_start_lbl) / v_span_lbl).clamp(0.0, 1.0);
                if u1 - u0 >= 0.055 {
                    let mid = ((pos + end) / 2).min(len.saturating_sub(1));
                    let mut byte = 0u8;
                    for bit in 0..8 {
                        let ch_idx = 4 + bit;
                        if let Some(ch) = channels.get(ch_idx)
                            && ch.samples.get(mid).copied().unwrap_or(0) != 0
                        {
                            byte |= 1 << bit;
                        }
                    }
                    bubble_labels.push(
                        row()
                            .pin(Some(0.0), Some(bus_y), Some(0.0), None)
                            .h(bus_h)
                            .inert()
                            .child(el().grow(u0 as f32).flex_basis(0.0))
                            .child(
                                el().grow((u1 - u0) as f32)
                                    .flex_basis(0.0)
                                    .min_w(0.0)
                                    .center()
                                    .child(
                                        text(format!("0x{byte:02X}"))
                                            .font(theme.font_tabular(9.0))
                                            .color(bus_fg)
                                            .truncate(),
                                    ),
                            )
                            .child(el().grow((1.0 - u1).max(0.0) as f32).flex_basis(0.0)),
                    );
                }
                pos = end;
            }
        }

        let (st_d, sc_d, k_d, chs_d) = (store.clone(), scope.clone(), st_key.clone(), channels.clone());
        let (st_w, sc_w, k_w) = (store, scope, st_key);
        let tracks_area = el()
            .key(format!("{}-tracks", self.key))
            .role("region")
            .label("Logic analyzer waveforms".to_owned())
            .grow(1.0)
            .min_w(0.0)
            .h(total_h)
            .fill(surf_bg)
            .clip_x()
            .clip_y()
            .cursor(Cursor::Crosshair)
            .child(canvas)
            .children(bubble_labels)
            .on_drag_handler(DragHandler::from_erased(move |_, d: &mut Drag, tx| {
                let w = d.w.max(1.0);
                let cur = st_d.get::<LogicUiState>(&sc_d, &k_d).unwrap_or_default();
                match d.phase {
                    rune::Phase::Down => {
                        let x_of = |idx: f64| ((idx - cur.view_start) / cur.view_span.max(8.0) * f64::from(w)) as f32;
                        let (kind, start_val) = if (d.start_x - x_of(cur.cursor_t1)).abs() <= 9.0 {
                            (0.0_f32, cur.cursor_t1 as f32)
                        } else if (d.start_x - x_of(cur.cursor_t2)).abs() <= 9.0 {
                            (1.0_f32, cur.cursor_t2 as f32)
                        } else {
                            (2.0_f32, cur.view_start as f32)
                        };
                        d.set_data_rect([kind, start_val, 0.0, 0.0]);
                    }
                    rune::Phase::Move => {
                        let [kind, s0, _, _] = d.data_rect();
                        let raw_idx = cur.view_start + (f64::from(d.x) / f64::from(w)) * cur.view_span;
                        let snapped = if edge_snap {
                            snap_to_nearest_edge(&chs_d, raw_idx, 6)
                        } else {
                            raw_idx.clamp(0.0, total_samples)
                        };
                        st_d.update(&sc_d, &k_d, LogicUiState::default, |u| {
                            if kind < 0.5 {
                                u.cursor_t1 = snapped;
                            } else if kind < 1.5 {
                                u.cursor_t2 = snapped;
                            } else {
                                let shift = -(f64::from(d.dx) / f64::from(w)) * u.view_span;
                                u.view_start = (f64::from(s0) + shift).clamp(0.0, (total_samples - u.view_span).max(0.0));
                            }
                        });
                        if let Some(u) = st_d.get::<LogicUiState>(&sc_d, &k_d) {
                            let dt = (u.cursor_t2 - u.cursor_t1).abs() / sr;
                            let fs = if dt > 1e-12 { format_freq_compact(1.0 / dt) } else { "—".into() };
                            u.delta_text.set(format!(
                                "T1 {}  ·  T2 {}  ·  Δt {}  ·  f {fs}",
                                format_time_compact(u.cursor_t1 / sr),
                                format_time_compact(u.cursor_t2 / sr),
                                format_time_compact(dt),
                            ));
                            u.rev.bump();
                        }
                    }
                    rune::Phase::Up => {
                        if d.cancelled() {
                            let [kind, orig, _, _] = d.data_rect();
                            st_d.update(&sc_d, &k_d, LogicUiState::default, |u| {
                                if kind < 0.5 {
                                    u.cursor_t1 = f64::from(orig);
                                } else if kind < 1.5 {
                                    u.cursor_t2 = f64::from(orig);
                                } else {
                                    u.view_start = f64::from(orig);
                                }
                                u.rev.bump();
                            });
                        }
                    }
                }
                tx.live_only();
            }))
            .on_wheel_handler(WheelHandler::from_erased(move |_, ev: WheelEvent, tx| {
                let factor = if ev.dy > 0.0 { 1.25 } else { 0.8 };
                st_w.update(&sc_w, &k_w, LogicUiState::default, |u| {
                    let old_span = u.view_span.max(8.0);
                    let new_span = (old_span / factor).clamp(16.0, total_samples);
                    let mid = u.view_start + old_span * 0.5;
                    u.view_span = new_span;
                    u.view_start = (mid - new_span * 0.5).clamp(0.0, (total_samples - new_span).max(0.0));
                    u.rev.bump();
                });
                tx.live_only();
                true
            }));

        let track_frame = self.parts.apply_part(
            LogicAnalyzerPart::Tracks,
            row()
                .w_full()
                .min_w(0.0)
                .radius(theme.border_radius_sm)
                .border(1.0, panel_bdr)
                .clip_rounded(theme.border_radius_sm)
                .child(gutter)
                .child(tracks_area),
            theme,
        );

        let root = col()
            .key(self.key)
            .w_full()
            .min_w(0.0)
            .padding(12.0)
            .gap(8.0)
            .radius(theme.border_radius_lg)
            .fill(panel_bg)
            .border(1.0, panel_bdr)
            .child(controls)
            .child(readout_bar)
            .child(track_frame);
        let root = self.parts.apply_part(LogicAnalyzerPart::Root, root, theme);
        self.parts.apply_root(root, theme)
    }
}
