//! High-frequency live-updating Finance Dashboard demo (`ddg-finance-live`).
//!
//! Strictly preserves 0-FPS idle on initial load, when paused, and after navigating away from
//! `desktop-data-grid`. Ticks are scheduled explicitly via `AppSpec::poll` + `tx.wake_after`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use antd_rune::desktop::{
    GridAggFunc, GridAggregation, GridAlign, GridCellEditorKind, GridColumn, GridFilterOption,
    GridGroupConfig, GridGroupDisplayType, GridRowGroupPanelShow, GridRows, GridTotalRowPosition,
    VirtualDataGrid, data_grid_has_active_projection,
};
use antd_rune::icons;
use antd_rune::prelude::*;
use rune::{Align, Anim, Color, Curve, Easing, El, Live, LiveRev, LiveText, col, el, row, text};

use crate::state::GalleryState;

/// Asset class for each instrument row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FinanceInstrument {
    Bond,
    Etf,
    Crypto,
    Stock,
}

impl FinanceInstrument {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Bond => "Bond",
            Self::Etf => "ETF",
            Self::Crypto => "Crypto",
            Self::Stock => "Stock",
        }
    }

    const fn volatility(self) -> f64 {
        match self {
            Self::Bond => 0.0035,
            Self::Etf => 0.007,
            Self::Stock => 0.014,
            Self::Crypto => 0.024,
        }
    }
}

/// One live-updating portfolio instrument row.
#[derive(Clone, Debug)]
pub struct FinanceRow {
    pub id: String,
    pub ticker: String,
    pub name: String,
    pub badge_code: &'static str,
    pub badge_color: u32,
    pub instrument: FinanceInstrument,
    pub purchase_price: f64,
    pub price: f64,
    pub quantity: f64,
    pub pnl: f64,
    pub total_value: f64,
    pub timeline: [f32; 24],
    pub pnl_delta: Option<f64>,
    pub total_val_delta: Option<f64>,
    pub flash_nonce: u64,
    pub last_tick_seq: u64,
}

/// Per-cell `Live` handles for zero-rebuild numeric/delta/flash updates.
#[derive(Clone, Debug)]
pub struct FinanceChangeLive {
    pub val: LiveText,
    pub delta: LiveText,
    pub delta_fg: Live<Color>,
    pub pill_bg: Live<Color>,
    pub val_fg: Live<Color>,
    pub flash_bg: Live<Color>,
    pub flash_op: Live<f32>,
    pub visible: Rc<Cell<bool>>,
}

/// Holds bright for ~200 ms via slow-start cubic-bezier then fades cleanly to 0 over 0.76 s
/// without entering `Mode::Waiting`, keeping Rune's `try_skip_quiet_loop_build` active on
/// 100% of inter-tick frames.
const FLASH_FADE_CURVE: Curve = Curve::tween(0.76, Easing::cubic(0.55, 0.0, 0.25, 1.0));

/// Per-row `Live` handles paired 1:1 with `FinanceLiveState::rows`.
#[derive(Clone, Debug)]
pub struct FinanceRowLive {
    pub timeline: Rc<RefCell<[f32; 24]>>,
    pub spark_rev: LiveRev,
    pub pnl: FinanceChangeLive,
    pub total: FinanceChangeLive,
    pub qty: LiveText,
}

fn change_palette(up: bool, dark: bool) -> (Color, Color, Color, Color) {
    match (up, dark) {
        (true, true) => (
            Color::srgb(0x22C55E),
            Color::srgb(0xF0FDF4),
            Color::srgb(0x16A34A).alpha(0.38),
            Color::srgb(0x16A34A).alpha(0.55),
        ),
        (true, false) => (
            Color::srgb(0x16A34A),
            Color::srgb(0x14532D),
            Color::srgb(0x22C55E).alpha(0.20),
            Color::srgb(0x22C55E).alpha(0.42),
        ),
        (false, true) => (
            Color::srgb(0xF87171),
            Color::srgb(0xFEF2F2),
            Color::srgb(0xDC2626).alpha(0.34),
            Color::srgb(0xDC2626).alpha(0.52),
        ),
        (false, false) => (
            Color::srgb(0xDC2626),
            Color::srgb(0x7F1D1D),
            Color::srgb(0xEF4444).alpha(0.18),
            Color::srgb(0xEF4444).alpha(0.40),
        ),
    }
}

fn default_plain_colors(dark: bool) -> (Color, Color) {
    if dark {
        (Color::WHITE.alpha(0.85), Color::srgb(0xDC4446))
    } else {
        (Color::BLACK.alpha(0.88), Color::srgb(0xFF4D4F))
    }
}

fn init_change_live(
    col_id: &str,
    value: f64,
    delta: Option<f64>,
    dark: bool,
    plain_text_fg: Color,
    plain_error_fg: Color,
) -> FinanceChangeLive {
    let val = LiveText::new(format_grouped_decimal(value));
    if let Some(d) = delta.filter(|x| x.abs() >= 0.005) {
        let up = d > 0.0;
        let arrow = if up { "↑" } else { "↓" };
        let (delta_fg, pill_fg, pill_soft, pill_peak) = change_palette(up, dark);
        FinanceChangeLive {
            val,
            delta: LiveText::new(format!("{arrow}{}", format_grouped_decimal(d.abs()))),
            delta_fg: Live::new(delta_fg),
            pill_bg: Live::new(pill_soft),
            val_fg: Live::new(pill_fg),
            flash_bg: Live::new(pill_peak),
            flash_op: Live::new(0.0),
            visible: Rc::new(Cell::new(false)),
        }
    } else {
        let fg = if col_id == "pnl" && value < -1e-6 { plain_error_fg } else { plain_text_fg };
        FinanceChangeLive {
            val,
            delta: LiveText::new(""),
            delta_fg: Live::new(plain_text_fg),
            pill_bg: Live::new(Color::TRANSPARENT),
            val_fg: Live::new(fg),
            flash_bg: Live::new(Color::TRANSPARENT),
            flash_op: Live::new(0.0),
            visible: Rc::new(Cell::new(false)),
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn update_change_live(
    lv: &FinanceChangeLive,
    col_id: &str,
    value: f64,
    delta: Option<f64>,
    dark: bool,
    plain_text_fg: Color,
    plain_error_fg: Color,
    pulse_flash: bool,
) {
    lv.val.set_instant(format_grouped_decimal(value));
    if let Some(d) = delta.filter(|x| x.abs() >= 0.005) {
        let up = d > 0.0;
        let arrow = if up { "↑" } else { "↓" };
        lv.delta.set_instant(format!("{arrow}{}", format_grouped_decimal(d.abs())));
        let (delta_fg, pill_fg, pill_soft, pill_peak) = change_palette(up, dark);
        lv.delta_fg.snap(delta_fg);
        lv.pill_bg.snap(pill_soft);
        lv.val_fg.snap(pill_fg);
        lv.flash_bg.snap(pill_peak);
        if pulse_flash && lv.visible.get() {
            lv.flash_op.pulse(0.99, 0.0, Duration::ZERO);
        }
    } else {
        lv.delta.set_instant("");
        lv.pill_bg.snap(Color::TRANSPARENT);
        lv.val_fg.snap(if col_id == "pnl" && value < -1e-6 { plain_error_fg } else { plain_text_fg });
        lv.flash_op.snap(0.0);
    }
}

fn build_row_lives(rows: &[FinanceRow], dark: bool) -> Vec<FinanceRowLive> {
    let (plain_text_fg, plain_error_fg) = default_plain_colors(dark);
    rows.iter()
        .map(|r| FinanceRowLive {
            timeline: Rc::new(RefCell::new(r.timeline)),
            spark_rev: LiveRev::new(),
            pnl: init_change_live("pnl", r.pnl, r.pnl_delta, dark, plain_text_fg, plain_error_fg),
            total: init_change_live("total_value", r.total_value, r.total_val_delta, dark, plain_text_fg, plain_error_fg),
            qty: LiveText::new(format_grouped_int(r.quantity.round().max(0.0) as u64)),
        })
        .collect()
}

/// Instance-isolated state for the live Finance Dashboard demo.
#[derive(Clone, Debug)]
pub struct FinanceLiveState {
    pub rows: Rc<Vec<FinanceRow>>,
    pub live: Rc<Vec<FinanceRowLive>>,
    pub status_live: LiveText,
    pub version: u64,
    pub structure_version: u64,
    pub running: bool,
    pub interval_ms: u64,
    pub batch_size: usize,
    pub tick_count: u64,
    pub total_updates: u64,
    rng_state: u64,
    next_tick_at: Option<f64>,
    last_dark: Cell<bool>,
    last_is_zh: Cell<bool>,
    synced: Cell<bool>,
    plain_text_fg: Cell<Color>,
    plain_error_fg: Cell<Color>,
}

impl Default for FinanceLiveState {
    fn default() -> Self {
        Self::new()
    }
}

impl FinanceLiveState {
    pub fn new() -> Self {
        let rows = build_portfolio_rows();
        let live = build_row_lives(&rows, false);
        let (plain_text_fg, plain_error_fg) = default_plain_colors(false);
        let status_live = LiveText::new(format!("已暂停 · 0 FPS · {} 行", rows.len()));
        Self {
            rows: Rc::new(rows),
            live: Rc::new(live),
            status_live,
            version: 0,
            structure_version: 0,
            running: false,
            interval_ms: 150,
            batch_size: 15,
            tick_count: 0,
            total_updates: 0,
            rng_state: 0x9E37_79B9_7F4A_7C15,
            next_tick_at: None,
            last_dark: Cell::new(false),
            last_is_zh: Cell::new(true),
            synced: Cell::new(false),
            plain_text_fg: Cell::new(plain_text_fg),
            plain_error_fg: Cell::new(plain_error_fg),
        }
    }

    pub fn format_status(&self, is_zh: bool) -> String {
        if self.running {
            if is_zh {
                format!(
                    "LIVE · {}ms · {} 轮 · {} 次更新",
                    self.interval_ms, self.tick_count, self.total_updates
                )
            } else {
                format!(
                    "LIVE · {}ms · {} ticks · {} updates",
                    self.interval_ms, self.tick_count, self.total_updates
                )
            }
        } else if is_zh {
            format!("已暂停 · 0 FPS · {} 行", self.rows.len())
        } else {
            format!("Paused · 0 FPS · {} rows", self.rows.len())
        }
    }

    pub fn sync_visuals_for(&self, theme: &AntTheme, is_zh: bool) {
        let dark = theme.dark;
        let theme_changed = !self.synced.get()
            || self.last_dark.get() != dark
            || self.plain_text_fg.get() != theme.color_text
            || self.plain_error_fg.get() != theme.error.base;
        self.last_dark.set(dark);
        self.last_is_zh.set(is_zh);
        self.plain_text_fg.set(theme.color_text);
        self.plain_error_fg.set(theme.error.base);
        self.synced.set(true);
        if theme_changed {
            for (r, lv) in self.rows.iter().zip(self.live.iter()) {
                update_change_live(&lv.pnl, "pnl", r.pnl, r.pnl_delta, dark, theme.color_text, theme.error.base, false);
                update_change_live(&lv.total, "total_value", r.total_value, r.total_val_delta, dark, theme.color_text, theme.error.base, false);
            }
        }
        self.status_live.set_instant(self.format_status(is_zh));
    }

    pub fn reset(&mut self) {
        self.running = false;
        self.next_tick_at = None;
        let rows = build_portfolio_rows();
        let dark = self.last_dark.get();
        let live = build_row_lives(&rows, dark);
        self.rows = Rc::new(rows);
        self.live = Rc::new(live);
        self.tick_count = 0;
        self.total_updates = 0;
        self.rng_state = 0x9E37_79B9_7F4A_7C15;
        self.version = self.version.wrapping_add(1);
        self.structure_version = self.structure_version.wrapping_add(1);
        self.synced.set(false);
        self.status_live.set_instant(self.format_status(self.last_is_zh.get()));
    }

    pub fn pause(&mut self) {
        self.running = false;
        self.next_tick_at = None;
        self.status_live.set_instant(self.format_status(self.last_is_zh.get()));
    }

    pub fn toggle_running(&mut self) {
        if self.running {
            self.pause();
        } else {
            self.running = true;
            self.next_tick_at = None;
            self.step_tick_with(self.last_dark.get(), self.last_is_zh.get(), false);
            self.structure_version = self.structure_version.wrapping_add(1);
        }
    }

    pub fn set_interval_ms(&mut self, ms: u64) {
        self.interval_ms = ms.max(16);
        self.next_tick_at = None;
        self.structure_version = self.structure_version.wrapping_add(1);
        self.status_live.set_instant(self.format_status(self.last_is_zh.get()));
    }

    pub fn set_batch_size(&mut self, n: usize) {
        self.batch_size = n.max(1);
        self.structure_version = self.structure_version.wrapping_add(1);
    }

    /// Advances the live feed by one deterministic batch tick (always forcing projection refresh).
    pub fn step_tick(&mut self) {
        let _ = self.step_tick_with(self.last_dark.get(), self.last_is_zh.get(), true);
    }

    /// Advances the live feed by one batch tick, pushing changes through `Live` handles directly.
    /// Returns `true` only when active sorting/grouping/filtering requires a view/projection rebuild.
    pub fn step_tick_with(&mut self, dark: bool, is_zh: bool, needs_projection: bool) -> bool {
        self.tick_count = self.tick_count.wrapping_add(1);
        let tick_seq = self.tick_count;
        let len = self.rows.len();
        if len == 0 {
            return false;
        }
        let target = self.batch_size.min(len);
        let mut chosen = Vec::with_capacity(target);
        // Keep the top visible rows lively alongside random rows across all 134 instruments.
        let top_pool = len.min(14);
        let mut attempts = 0usize;
        while chosen.len() < target && attempts < target * 6 {
            attempts += 1;
            let pick_top = (next_u64(&mut self.rng_state) % 100) < 42;
            let idx = if pick_top {
                (next_u64(&mut self.rng_state) as usize) % top_pool
            } else {
                (next_u64(&mut self.rng_state) as usize) % len
            };
            if !chosen.contains(&idx) {
                chosen.push(idx);
            }
        }

        let (plain_text_fg, plain_error_fg) = if self.synced.get() && self.last_dark.get() == dark {
            (self.plain_text_fg.get(), self.plain_error_fg.get())
        } else {
            default_plain_colors(dark)
        };
        let live = Rc::clone(&self.live);
        let rows = Rc::make_mut(&mut self.rows);
        for (idx, row) in rows.iter_mut().enumerate() {
            if row.last_tick_seq > 0 && row.last_tick_seq.saturating_add(6) < tick_seq
                && (row.pnl_delta.is_some() || row.total_val_delta.is_some())
            {
                row.pnl_delta = None;
                row.total_val_delta = None;
                if let Some(lv) = live.get(idx) {
                    update_change_live(&lv.pnl, "pnl", row.pnl, None, dark, plain_text_fg, plain_error_fg, false);
                    update_change_live(&lv.total, "total_value", row.total_value, None, dark, plain_text_fg, plain_error_fg, false);
                }
            }
        }

        let mut updated = 0u64;
        for idx in chosen {
            let r = &mut rows[idx];
            let vol = r.instrument.volatility();
            let mut shock = next_signed_unit(&mut self.rng_state);
            if shock.abs() < 0.18 {
                shock = if shock >= 0.0 { 0.35 } else { -0.35 };
            }
            let old_price = r.price;
            let old_total = r.total_value;
            let old_pnl = r.pnl;
            let new_price = (old_price * (1.0 + shock * vol)).max(0.5);
            let new_total = new_price * r.quantity;
            let new_pnl = (new_price - r.purchase_price) * r.quantity;

            r.timeline.copy_within(1..24, 0);
            r.timeline[23] = new_price as f32;
            r.price = new_price;
            r.total_value = new_total;
            r.pnl = new_pnl;

            let d_pnl = new_pnl - old_pnl;
            let d_total = new_total - old_total;
            r.pnl_delta = (d_pnl.abs() >= 0.005).then_some(d_pnl);
            r.total_val_delta = (d_total.abs() >= 0.005).then_some(d_total);
            r.flash_nonce = r.flash_nonce.wrapping_add(1).max(1);
            r.last_tick_seq = tick_seq;
            if let Some(lv) = live.get(idx) {
                *lv.timeline.borrow_mut() = r.timeline;
                lv.spark_rev.bump();
                update_change_live(&lv.pnl, "pnl", r.pnl, r.pnl_delta, dark, plain_text_fg, plain_error_fg, true);
                update_change_live(&lv.total, "total_value", r.total_value, r.total_val_delta, dark, plain_text_fg, plain_error_fg, true);
            }
            updated += 1;
        }
        self.total_updates = self.total_updates.saturating_add(updated);
        self.version = self.version.wrapping_add(1);
        self.status_live.set_instant(self.format_status(is_zh));
        if needs_projection {
            self.structure_version = self.structure_version.wrapping_add(1);
        }
        needs_projection
    }

    /// Recomputes `total_value` and `pnl` when the user edits a row's `Quantity` cell.
    pub fn update_quantity(&mut self, orig_idx: usize, raw: &str) {
        let cleaned = raw.trim().replace(',', "");
        let Ok(parsed) = cleaned.parse::<f64>() else {
            return;
        };
        if !parsed.is_finite() {
            return;
        }
        let qty = parsed.round().clamp(1.0, 1_000_000.0);
        if orig_idx >= self.rows.len() {
            return;
        }
        self.tick_count = self.tick_count.wrapping_add(1);
        let tick_seq = self.tick_count;
        let dark = self.last_dark.get();
        let (plain_text_fg, plain_error_fg) = if self.synced.get() {
            (self.plain_text_fg.get(), self.plain_error_fg.get())
        } else {
            default_plain_colors(dark)
        };
        let live = Rc::clone(&self.live);
        let rows = Rc::make_mut(&mut self.rows);
        let r = &mut rows[orig_idx];
        let old_total = r.total_value;
        let old_pnl = r.pnl;
        r.quantity = qty;
        r.total_value = r.price * qty;
        r.pnl = (r.price - r.purchase_price) * qty;
        let d_pnl = r.pnl - old_pnl;
        let d_total = r.total_value - old_total;
        r.pnl_delta = (d_pnl.abs() >= 0.005).then_some(d_pnl);
        r.total_val_delta = (d_total.abs() >= 0.005).then_some(d_total);
        r.flash_nonce = r.flash_nonce.wrapping_add(1).max(1);
        r.last_tick_seq = tick_seq;
        if let Some(lv) = live.get(orig_idx) {
            lv.qty.set_instant(format_grouped_int(r.quantity.round().max(0.0) as u64));
            update_change_live(&lv.pnl, "pnl", r.pnl, r.pnl_delta, dark, plain_text_fg, plain_error_fg, true);
            update_change_live(&lv.total, "total_value", r.total_value, r.total_val_delta, dark, plain_text_fg, plain_error_fg, true);
        }
        self.total_updates = self.total_updates.saturating_add(1);
        self.version = self.version.wrapping_add(1);
        self.structure_version = self.structure_version.wrapping_add(1);
        self.status_live.set_instant(self.format_status(self.last_is_zh.get()));
    }

    /// Cooperative `AppSpec::poll` timer hook; never schedules wakes when paused or off-page.
    /// Returns `true` only when active projection requires a full `view()` rebuild.
    pub fn tick_poll(
        &mut self,
        active_on_page: bool,
        dark: bool,
        is_zh: bool,
        needs_projection: bool,
        now: f64,
        tx: &mut rune::Tx,
    ) -> bool {
        if !self.running || !active_on_page {
            self.next_tick_at = None;
            return false;
        }
        let interval_s = (self.interval_ms.max(16) as f64) / 1000.0;
        match self.next_tick_at {
            None => {
                self.next_tick_at = Some(now + interval_s);
                tx.wake_after(Duration::from_secs_f64(interval_s));
                false
            }
            Some(target) if now + 1e-4 >= target => {
                let rebuild = self.step_tick_with(dark, is_zh, needs_projection);
                self.next_tick_at = Some(now + interval_s);
                tx.wake_after(Duration::from_secs_f64(interval_s));
                rebuild
            }
            Some(target) => {
                tx.wake_after(Duration::from_secs_f64((target - now).max(0.001)));
                false
            }
        }
    }
}

fn next_u64(state: &mut u64) -> u64 {
    let mut x = *state;
    if x == 0 {
        x = 0x9E37_79B9_7F4A_7C15;
    }
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    x
}

fn next_signed_unit(state: &mut u64) -> f64 {
    let u = (next_u64(state) >> 11) as f64 / ((1u64 << 53) as f64);
    u * 2.0 - 1.0
}

fn format_grouped_int(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

fn format_grouped_decimal(v: f64) -> String {
    let rounded = (v * 100.0).round() / 100.0;
    let neg = rounded < -1e-9;
    let abs = rounded.abs();
    let scaled = (abs * 100.0).round() as u64;
    let whole = scaled / 100;
    let frac = scaled % 100;
    let prefix = if neg { "-" } else { "" };
    format!("{prefix}{}.{:02}", format_grouped_int(whole), frac)
}

#[derive(Clone, Copy)]
struct SeedInstrument {
    ticker: &'static str,
    name: &'static str,
    badge_code: &'static str,
    badge_color: u32,
    instrument: FinanceInstrument,
    price: f64,
    purchase_price: f64,
    quantity: f64,
    init_pnl_delta: Option<f64>,
    init_total_delta: Option<f64>,
}

const FEATURED_SEED: [SeedInstrument; 8] = [
    SeedInstrument {
        ticker: "TB10Y",
        name: "Treasury 10-Year Bond",
        badge_code: "TB",
        badge_color: 0x1D5FB8,
        instrument: FinanceInstrument::Bond,
        price: 40.976,
        purchase_price: 40.566,
        quantity: 1000.0,
        init_pnl_delta: Some(-35.41),
        init_total_delta: Some(-3540.73),
    },
    SeedInstrument {
        ticker: "NB30Y",
        name: "Northern 30-Year Gov Bond",
        badge_code: "NB",
        badge_color: 0xE57A1A,
        instrument: FinanceInstrument::Bond,
        price: 17.889,
        purchase_price: 17.702,
        quantity: 550.0,
        init_pnl_delta: Some(8.38),
        init_total_delta: Some(804.64),
    },
    SeedInstrument {
        ticker: "MUNI",
        name: "Municipal Bond Index ETF",
        badge_code: "MB",
        badge_color: 0x5CB82A,
        instrument: FinanceInstrument::Etf,
        price: 28.126,
        purchase_price: 27.882,
        quantity: 75.0,
        init_pnl_delta: Some(7.67),
        init_total_delta: Some(881.54),
    },
    SeedInstrument {
        ticker: "AXC-USD",
        name: "Apex Coin",
        badge_code: "A",
        badge_color: 0xF7931A,
        instrument: FinanceInstrument::Crypto,
        price: 12.024,
        purchase_price: 12.0236,
        quantity: 200.0,
        init_pnl_delta: None,
        init_total_delta: None,
    },
    SeedInstrument {
        ticker: "TLCM",
        name: "Meridian Telecom Group",
        badge_code: "MT",
        badge_color: 0x00A8E0,
        instrument: FinanceInstrument::Stock,
        price: 38.3545,
        purchase_price: 36.4368,
        quantity: 100.0,
        init_pnl_delta: Some(23.27),
        init_total_delta: Some(465.42),
    },
    SeedInstrument {
        ticker: "CB2027",
        name: "Continental Bond 2027",
        badge_code: "CB",
        badge_color: 0x2B7DE9,
        instrument: FinanceInstrument::Bond,
        price: 13.1185,
        purchase_price: 12.9899,
        quantity: 400.0,
        init_pnl_delta: Some(-109.40),
        init_total_delta: Some(-11_159.21),
    },
    SeedInstrument {
        ticker: "SLGX",
        name: "Signalix Semi Corp",
        badge_code: "SX",
        badge_color: 0x1F80E0,
        instrument: FinanceInstrument::Stock,
        price: 45.3767,
        purchase_price: 45.0930,
        quantity: 30.0,
        init_pnl_delta: Some(5.84),
        init_total_delta: Some(934.32),
    },
    SeedInstrument {
        ticker: "PFIN",
        name: "Pacific Financial Holdings",
        badge_code: "PF",
        badge_color: 0x1E4FA8,
        instrument: FinanceInstrument::Stock,
        price: 21.9818,
        purchase_price: 21.5590,
        quantity: 80.0,
        init_pnl_delta: None,
        init_total_delta: None,
    },
];

const EXTRA_CATALOG: [(&str, &str, &str, u32, FinanceInstrument, f64, f64); 126] = [
    ("ALDR", "Alder Systems", "AL", 0x1D5FB8, FinanceInstrument::Stock, 18.00, 15.0),
    ("BREL", "Borealis Cloud", "BR", 0x0F766E, FinanceInstrument::Stock, 55.27, 34.0),
    ("CLDR", "Caldera Logic", "CL", 0x2563EB, FinanceInstrument::Stock, 92.54, 53.0),
    ("DORN", "Dorian Robotics", "DO", 0xDC2626, FinanceInstrument::Stock, 129.81, 72.0),
    ("ELVR", "Elvara Optics", "EL", 0xB45309, FinanceInstrument::Stock, 167.08, 91.0),
    ("FARN", "Farpoint Data", "FA", 0x4F46E5, FinanceInstrument::Stock, 204.35, 110.0),
    ("GRNL", "Granite Compute", "GR", 0xBE123C, FinanceInstrument::Stock, 241.62, 129.0),
    ("HLIX", "Helix Silicon", "HL", 0x047857, FinanceInstrument::Stock, 278.89, 148.0),
    ("IRDN", "Iridian Energy", "IR", 0x722ED1, FinanceInstrument::Stock, 316.16, 167.0),
    ("JUNC", "Junction Networks", "JU", 0x1677FF, FinanceInstrument::Stock, 353.43, 186.0),
    ("KSTN", "Keystone Labs", "KS", 0x13C2C2, FinanceInstrument::Stock, 390.70, 205.0),
    ("LUMN", "Lumenis Digital", "LU", 0xFA8C16, FinanceInstrument::Stock, 427.97, 224.0),
    ("MRDN", "Meridian Dynamics", "MR", 0x1D5FB8, FinanceInstrument::Stock, 465.24, 243.0),
    ("NSTR", "Northstar Bio", "NS", 0x0F766E, FinanceInstrument::Stock, 19.00, 262.0),
    ("ORBN", "Orbital Transit", "OR", 0x2563EB, FinanceInstrument::Stock, 56.27, 281.0),
    ("PLAR", "Polaris Freight", "PL", 0xDC2626, FinanceInstrument::Stock, 93.54, 300.0),
    ("QURT", "Quartz Photonics", "QU", 0xB45309, FinanceInstrument::Stock, 130.81, 19.0),
    ("RDGE", "Ridgeway Rail", "RD", 0x4F46E5, FinanceInstrument::Stock, 168.08, 38.0),
    ("SBLT", "Sunbelt Grid", "SB", 0xBE123C, FinanceInstrument::Stock, 205.35, 57.0),
    ("TCHN", "Tachyon Micro", "TC", 0x047857, FinanceInstrument::Stock, 242.62, 76.0),
    ("UMBR", "Umbra Security", "UM", 0x722ED1, FinanceInstrument::Stock, 279.89, 95.0),
    ("VCTR", "Vector Marine", "VC", 0x1677FF, FinanceInstrument::Stock, 317.16, 114.0),
    ("WSTN", "Weston Steel", "WS", 0x13C2C2, FinanceInstrument::Stock, 354.43, 133.0),
    ("XONR", "Xonor Materials", "XO", 0xFA8C16, FinanceInstrument::Stock, 391.70, 152.0),
    ("YRDN", "Yardley Health", "YR", 0x1D5FB8, FinanceInstrument::Stock, 428.97, 171.0),
    ("ZNTH", "Zenith Sensors", "ZN", 0x0F766E, FinanceInstrument::Stock, 466.24, 190.0),
    ("ARCV", "Archive Storage", "AR", 0x2563EB, FinanceInstrument::Stock, 20.00, 209.0),
    ("BRDG", "Bridgeport Bank", "BR", 0xDC2626, FinanceInstrument::Stock, 57.27, 228.0),
    ("CRST", "Crestview Capital", "CR", 0xB45309, FinanceInstrument::Stock, 94.54, 247.0),
    ("DLMN", "Delmont Trust", "DL", 0x4F46E5, FinanceInstrument::Stock, 131.81, 266.0),
    ("ESTN", "Easton Assurance", "ES", 0xBE123C, FinanceInstrument::Stock, 169.08, 285.0),
    ("FLNT", "Flintlock Pay", "FL", 0x047857, FinanceInstrument::Stock, 206.35, 304.0),
    ("GLDN", "Goldleaf Credit", "GL", 0x722ED1, FinanceInstrument::Stock, 243.62, 23.0),
    ("HRBN", "Harborline Re", "HR", 0x1677FF, FinanceInstrument::Stock, 280.89, 42.0),
    ("ISLD", "Island Mutual", "IS", 0x13C2C2, FinanceInstrument::Stock, 318.16, 61.0),
    ("KPRN", "Kepler Finance", "KP", 0xFA8C16, FinanceInstrument::Stock, 355.43, 80.0),
    ("LKTN", "Laketown Bancorp", "LK", 0x1D5FB8, FinanceInstrument::Stock, 392.70, 99.0),
    ("MNTV", "Montview Asset", "MN", 0x0F766E, FinanceInstrument::Stock, 429.97, 118.0),
    ("NVGT", "Navigator Exchange", "NV", 0x2563EB, FinanceInstrument::Stock, 467.24, 137.0),
    ("OAKR", "Oakridge Equity", "OA", 0xDC2626, FinanceInstrument::Stock, 21.00, 156.0),
    ("PRSM", "Prism Clearing", "PR", 0xB45309, FinanceInstrument::Stock, 58.27, 175.0),
    ("QRRY", "Quarry Lending", "QR", 0x4F46E5, FinanceInstrument::Stock, 95.54, 194.0),
    ("RIVR", "Riverbend Savings", "RI", 0xBE123C, FinanceInstrument::Stock, 132.81, 213.0),
    ("SSDE", "Seaside Holdings", "SS", 0x047857, FinanceInstrument::Stock, 170.08, 232.0),
    ("TRBN", "Timberline Insure", "TR", 0x722ED1, FinanceInstrument::Stock, 207.35, 251.0),
    ("VLTG", "Voltage Power", "VL", 0x1677FF, FinanceInstrument::Stock, 244.62, 270.0),
    ("WHST", "Whitestone Solar", "WH", 0x13C2C2, FinanceInstrument::Stock, 281.89, 289.0),
    ("XPRN", "Xperion Wind", "XP", 0xFA8C16, FinanceInstrument::Stock, 319.16, 308.0),
    ("AMBR", "Amber Storage", "AM", 0x1D5FB8, FinanceInstrument::Stock, 356.43, 27.0),
    ("BSLT", "Basalt Mining", "BS", 0x0F766E, FinanceInstrument::Stock, 393.70, 46.0),
    ("CBLT", "Cobalt Metals", "CB", 0x2563EB, FinanceInstrument::Stock, 430.97, 65.0),
    ("DRFT", "Driftwood Paper", "DR", 0xDC2626, FinanceInstrument::Stock, 468.24, 84.0),
    ("EMRL", "Emerald Chemicals", "EM", 0xB45309, FinanceInstrument::Stock, 22.00, 103.0),
    ("FRST", "Frostline Gas", "FR", 0x4F46E5, FinanceInstrument::Stock, 59.27, 122.0),
    ("GRVL", "Gravel Resources", "GR", 0xBE123C, FinanceInstrument::Stock, 96.54, 141.0),
    ("HYDR", "HydroCore Utilities", "HY", 0x047857, FinanceInstrument::Stock, 133.81, 160.0),
    ("IRON", "Ironclad Works", "IR", 0x722ED1, FinanceInstrument::Stock, 171.08, 179.0),
    ("JASP", "Jasper Alloys", "JA", 0x1677FF, FinanceInstrument::Stock, 208.35, 198.0),
    ("KILN", "Kiln Ceramics", "KI", 0x13C2C2, FinanceInstrument::Stock, 245.62, 217.0),
    ("LIME", "Limestone Infra", "LI", 0xFA8C16, FinanceInstrument::Stock, 282.89, 236.0),
    ("MBLT", "Marble Transit", "MB", 0x1D5FB8, FinanceInstrument::Stock, 320.16, 255.0),
    ("NKLN", "Nickelton Foundry", "NK", 0x0F766E, FinanceInstrument::Stock, 357.43, 274.0),
    ("OXID", "Oxide Batteries", "OX", 0x2563EB, FinanceInstrument::Stock, 394.70, 293.0),
    ("PEAK", "Peakview Hydro", "PE", 0xDC2626, FinanceInstrument::Stock, 431.97, 312.0),
    ("QRYX", "Quarryx Aggregates", "QR", 0xB45309, FinanceInstrument::Stock, 469.24, 31.0),
    ("RDLN", "Redline Pipelines", "RD", 0x4F46E5, FinanceInstrument::Stock, 23.00, 50.0),
    ("SLTE", "Slate Construction", "SL", 0xBE123C, FinanceInstrument::Stock, 60.27, 69.0),
    ("TNDR", "Tundra Logistics", "TN", 0x047857, FinanceInstrument::Stock, 97.54, 88.0),
    ("URBN", "Urbanite Retail", "UR", 0x722ED1, FinanceInstrument::Stock, 134.81, 107.0),
    ("VALE", "Valebrook Foods", "VA", 0x1677FF, FinanceInstrument::Stock, 172.08, 126.0),
    ("WNDM", "Windmill Grocers", "WN", 0x13C2C2, FinanceInstrument::Stock, 209.35, 145.0),
    ("CRWN", "Crownline Apparel", "CR", 0xFA8C16, FinanceInstrument::Stock, 246.62, 164.0),
    ("DVON", "Devon Beverages", "DV", 0x1D5FB8, FinanceInstrument::Stock, 283.89, 183.0),
    ("ELMC", "Elmwood Pharma", "EL", 0x0F766E, FinanceInstrument::Stock, 321.16, 202.0),
    ("FRNB", "Fernbrook Medical", "FR", 0x2563EB, FinanceInstrument::Stock, 358.43, 221.0),
    ("GLNV", "Glenview Diagnostics", "GL", 0xDC2626, FinanceInstrument::Stock, 395.70, 240.0),
    ("HLMN", "Hillman Biotech", "HL", 0xB45309, FinanceInstrument::Stock, 432.97, 259.0),
    ("IVRY", "Ivory Dental", "IV", 0x4F46E5, FinanceInstrument::Stock, 470.24, 278.0),
    ("JNPR", "Junipers Health", "JN", 0xBE123C, FinanceInstrument::Stock, 24.00, 297.0),
    ("KLVR", "Klever Nutrition", "KL", 0x047857, FinanceInstrument::Stock, 61.27, 16.0),
    ("LNDM", "Landmark Care", "LN", 0x722ED1, FinanceInstrument::Stock, 98.54, 35.0),
    ("MDOW", "Meadowbrook Labs", "MD", 0x1677FF, FinanceInstrument::Stock, 135.81, 54.0),
    ("NVLR", "Novalore Genomics", "NV", 0x13C2C2, FinanceInstrument::Stock, 173.08, 73.0),
    ("OLVK", "Olivewood Consumer", "OL", 0xFA8C16, FinanceInstrument::Stock, 210.35, 92.0),
    ("PLMP", "Plumtree Goods", "PL", 0x1D5FB8, FinanceInstrument::Stock, 247.62, 111.0),
    ("QSTN", "Questline Travel", "QS", 0x0F766E, FinanceInstrument::Stock, 284.89, 130.0),
    ("RGCR", "Ridgecrest Media", "RG", 0x2563EB, FinanceInstrument::Stock, 322.16, 149.0),
    ("SVRN", "Severn Publishing", "SV", 0xDC2626, FinanceInstrument::Stock, 359.43, 168.0),
    ("TRNT", "Trenton Gaming", "TR", 0xB45309, FinanceInstrument::Stock, 396.70, 187.0),
    ("VLNT", "Valiant Audio", "VL", 0x4F46E5, FinanceInstrument::Stock, 433.97, 206.0),
    ("WVLN", "Waveline Studios", "WV", 0xBE123C, FinanceInstrument::Stock, 471.24, 225.0),
    ("LX500", "Large Cap 500 Index ETF", "LX", 0xDC2626, FinanceInstrument::Etf, 35.00, 40.0),
    ("MC400", "Mid Cap 400 Index ETF", "MC", 0xB45309, FinanceInstrument::Etf, 64.35, 63.0),
    ("SC600", "Small Cap 600 Index ETF", "SC", 0x4F46E5, FinanceInstrument::Etf, 93.70, 86.0),
    ("GLDV", "Global Dividend Index ETF", "GL", 0xBE123C, FinanceInstrument::Etf, 123.05, 109.0),
    ("TLBI", "Long Term Bond Index ETF", "TL", 0x047857, FinanceInstrument::Etf, 152.40, 132.0),
    ("STBI", "Short Term Bond Index ETF", "ST", 0x722ED1, FinanceInstrument::Etf, 181.75, 155.0),
    ("CMDT", "Commodity Basket ETF", "CM", 0x1677FF, FinanceInstrument::Etf, 211.10, 178.0),
    ("SLVRX", "Precious Metals Index ETF", "SL", 0x13C2C2, FinanceInstrument::Etf, 238.00, 201.0),
    ("AGGB", "Aggregate Fixed Income ETF", "AG", 0xFA8C16, FinanceInstrument::Etf, 267.35, 224.0),
    ("IGCB", "Investment Grade Bond ETF", "IG", 0x1D5FB8, FinanceInstrument::Etf, 296.70, 247.0),
    ("HYBI", "High Yield Credit ETF", "HY", 0x0F766E, FinanceInstrument::Etf, 326.05, 270.0),
    ("REIX", "Real Estate Income ETF", "RE", 0x2563EB, FinanceInstrument::Etf, 355.40, 53.0),
    ("EMKX", "Emerging Growth Index ETF", "EM", 0xDC2626, FinanceInstrument::Etf, 384.75, 76.0),
    ("FINX", "Financial Sector Index ETF", "FI", 0xB45309, FinanceInstrument::Etf, 414.10, 99.0),
    ("TCHX", "Tech Sector Index ETF", "TC", 0x4F46E5, FinanceInstrument::Etf, 61.00, 122.0),
    ("ENRX", "Energy Sector Index ETF", "EN", 0xBE123C, FinanceInstrument::Etf, 90.35, 145.0),
    ("TR2Y", "Treasury 2-Year Note", "TR", 0x4F46E5, FinanceInstrument::Bond, 92.00, 150.0),
    ("TR5Y", "Treasury 5-Year Note", "TR", 0xBE123C, FinanceInstrument::Bond, 93.15, 200.0),
    ("TR30Y", "Treasury 30-Year Bond", "TR", 0x047857, FinanceInstrument::Bond, 94.30, 250.0),
    ("EU10Y", "Central Euro 10-Year Bond", "EU", 0x722ED1, FinanceInstrument::Bond, 95.45, 300.0),
    ("CT10Y", "Coastal 10-Year Gov Bond", "CT", 0x1677FF, FinanceInstrument::Bond, 96.60, 350.0),
    ("PC10Y", "Pacific 10-Year Gov Bond", "PC", 0x13C2C2, FinanceInstrument::Bond, 97.75, 400.0),
    ("SP10Y", "Southern 10-Year Gov Bond", "SP", 0xFA8C16, FinanceInstrument::Bond, 98.90, 150.0),
    ("AL10Y", "Alpine 10-Year Gov Bond", "AL", 0x1D5FB8, FinanceInstrument::Bond, 100.05, 200.0),
    ("CR28B", "Corporate Note 2028 4.1%", "CR", 0x0F766E, FinanceInstrument::Bond, 101.20, 250.0),
    ("CR30B", "Corporate Note 2030 3.5%", "CR", 0x2563EB, FinanceInstrument::Bond, 102.35, 300.0),
    ("SN29B", "Senior Debt 2029 4.8%", "SN", 0xDC2626, FinanceInstrument::Bond, 103.50, 350.0),
    ("NVC-USD", "NovaChain Token", "NV", 0x047857, FinanceInstrument::Crypto, 1.22, 20.0),
    ("STR-USD", "Stratos Coin", "ST", 0x722ED1, FinanceInstrument::Crypto, 174.22, 131.0),
    ("VLT-USD", "Volt Ledger", "VL", 0x1677FF, FinanceInstrument::Crypto, 347.22, 242.0),
    ("CRY-USD", "Crysta Coin", "CR", 0x13C2C2, FinanceInstrument::Crypto, 520.22, 353.0),
    ("FLW-USD", "FluxNet Token", "FL", 0xFA8C16, FinanceInstrument::Crypto, 693.22, 464.0),
    ("KRN-USD", "Kronos Unit", "KR", 0x1D5FB8, FinanceInstrument::Crypto, 866.22, 575.0),
    ("PLX-USD", "Pulsar Coin", "PL", 0x0F766E, FinanceInstrument::Crypto, 139.22, 686.0),
    ("AEX-USD", "Aetheris Token", "AE", 0x2563EB, FinanceInstrument::Crypto, 312.22, 797.0),
];

fn build_initial_timeline(price: f64, instrument: FinanceInstrument, rng: &mut u64) -> [f32; 24] {
    let mut series = [price as f32; 24];
    let vol = instrument.volatility() * 1.45;
    let mut cur = price * (1.0 - next_signed_unit(rng) * vol * 2.5);
    for slot in &mut series[..23] {
        cur = (cur * (1.0 + next_signed_unit(rng) * vol)).max(0.5);
        *slot = cur as f32;
    }
    series[23] = price as f32;
    series
}

fn build_portfolio_rows() -> Vec<FinanceRow> {
    let mut rng = 0x517C_C1B7_2722_0A95u64;
    let mut out = Vec::with_capacity(FEATURED_SEED.len() + EXTRA_CATALOG.len());

    for seed in FEATURED_SEED {
        let timeline = build_initial_timeline(seed.price, seed.instrument, &mut rng);
        out.push(FinanceRow {
            id: seed.ticker.to_owned(),
            ticker: seed.ticker.to_owned(),
            name: seed.name.to_owned(),
            badge_code: seed.badge_code,
            badge_color: seed.badge_color,
            instrument: seed.instrument,
            purchase_price: seed.purchase_price,
            price: seed.price,
            quantity: seed.quantity,
            pnl: (seed.price - seed.purchase_price) * seed.quantity,
            total_value: seed.price * seed.quantity,
            timeline,
            pnl_delta: seed.init_pnl_delta,
            total_val_delta: seed.init_total_delta,
            flash_nonce: 0,
            last_tick_seq: 0,
        });
    }

    for (idx, &(ticker, name, badge_code, badge_color, instrument, price, qty)) in
        EXTRA_CATALOG.iter().enumerate()
    {
        let purchase_price = (price * (1.0 - next_signed_unit(&mut rng) * 0.06)).max(0.4);
        let timeline = build_initial_timeline(price, instrument, &mut rng);
        let has_delta = idx % 3 != 0;
        let shock = next_signed_unit(&mut rng) * instrument.volatility();
        let (pnl_delta, total_val_delta) = if has_delta {
            let d = price * qty * shock;
            let pd = d * 0.12;
            (
                (pd.abs() >= 0.01).then_some(pd),
                (d.abs() >= 0.01).then_some(d),
            )
        } else {
            (None, None)
        };
        out.push(FinanceRow {
            id: ticker.to_owned(),
            ticker: ticker.to_owned(),
            name: name.to_owned(),
            badge_code,
            badge_color,
            instrument,
            purchase_price,
            price,
            quantity: qty,
            pnl: (price - purchase_price) * qty,
            total_value: price * qty,
            timeline,
            pnl_delta,
            total_val_delta,
            flash_nonce: 0,
            last_tick_seq: 0,
        });
    }
    out
}

fn render_ticker_cell(r: &FinanceRow, cell_cx: &UiCtx) -> El {
    let theme = cell_cx.theme();
    let mut badge_font = theme.font_sm();
    badge_font.weight = 700.0;
    badge_font.size = if r.badge_code.len() >= 3 { 7.5 } else { 8.5 };
    let badge = el()
        .size(22.0, 22.0)
        .radius(11.0)
        .fill(Color::srgb(r.badge_color))
        .center()
        .shrink_by(0.0)
        .child(text(r.badge_code).font(badge_font).color(Color::WHITE));
    let mut ticker_font = theme.font_base();
    ticker_font.weight = 600.0;
    row()
        .w_full()
        .min_w(0.0)
        .gap(8.0)
        .center_y()
        .child(badge)
        .child(
            text(r.ticker.clone())
                .font(ticker_font)
                .color(theme.color_text)
                .shrink_by(0.0),
        )
        .child(
            text(r.name.clone())
                .font(theme.font_sm())
                .color(theme.color_text_secondary)
                .truncate()
                .grow(1.0)
                .min_w(0.0),
        )
}

fn render_timeline_sparkline(r: &FinanceRow, live: Option<&FinanceRowLive>, cell_cx: &UiCtx) -> El {
    let theme = cell_cx.theme();
    let bar_color = if theme.dark {
        Color::srgb(0x4B8BF5)
    } else {
        Color::srgb(0x2F7BF6)
    };
    if let Some(lv) = live {
        antd_rune::desktop::build_sparkline_bars_live(
            Rc::clone(&lv.timeline),
            &lv.spark_rev,
            bar_color,
            26.0,
            2.0,
            3.0,
            1.0,
        )
    } else {
        antd_rune::desktop::build_sparkline_bars_shader(&r.timeline, bar_color, 26.0, 2.0, 3.0, 1.0)
    }
}

fn render_change_cell(
    cell_cx: &UiCtx,
    row_id: &str,
    col_id: &str,
    value: f64,
    delta: Option<f64>,
    live: Option<&FinanceChangeLive>,
) -> El {
    let theme = cell_cx.theme();
    let pill_w = if col_id == "pnl" { 80.0 } else { 94.0 };
    let val_str = format_grouped_decimal(value);
    let has_delta = delta.filter(|x| x.abs() >= 0.005);
    let (delta_str, delta_fg, pill_fg, pill_soft, pill_peak) = if let Some(d) = has_delta {
        let up = d > 0.0;
        let arrow = if up { "↑" } else { "↓" };
        let (dfg, pfg, psoft, ppeak) = change_palette(up, theme.dark);
        (format!("{arrow}{}", format_grouped_decimal(d.abs())), dfg, pfg, psoft, ppeak)
    } else {
        let fg = if col_id == "pnl" && value < -1e-6 { theme.error.base } else { theme.color_text };
        (String::new(), theme.color_text, fg, Color::TRANSPARENT, Color::TRANSPARENT)
    };

    let mut delta_txt = text(delta_str)
        .font(theme.font_tabular(theme.font_size_sm))
        .color(delta_fg)
        .align(Align::End)
        .truncate()
        .grow(1.0)
        .min_w(0.0);
    let mut flash_el = el()
        .key(format!("fin-fl-{col_id}-{row_id}"))
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .radius(4.0)
        .fill(pill_peak)
        .inert();
    let mut pill = row()
        .w(pill_w)
        .h(24.0)
        .px(7.0)
        .radius(4.0)
        .justify_end()
        .center_y()
        .shrink_by(0.0)
        .fill(pill_soft);
    let mut val_txt = text(val_str)
        .w_full()
        .font(theme.font_tabular(theme.font_size))
        .color(pill_fg)
        .align(Align::End)
        .truncate();

    if let Some(c) = live {
        delta_txt = delta_txt.live_text(&c.delta).live_text_color(&c.delta_fg);
        let vis_flag = Rc::clone(&c.visible);
        let fl_op = c.flash_op.clone();
        pill = pill.live_fill(&c.pill_bg).on_visible_any(move |vis: bool, tx: &mut rune::Tx| {
            vis_flag.set(vis);
            if !vis {
                fl_op.snap(0.0);
            }
            tx.live_only();
        });
        flash_el = flash_el
            .live_fill(&c.flash_bg)
            .live_opacity(
                c.flash_op
                    .smooth_with(Anim::INSTANT)
                    .rest_with(FLASH_FADE_CURVE),
            );
        val_txt = val_txt.live_text(&c.val).live_text_color(&c.val_fg);
    } else {
        flash_el = flash_el.opacity(0.0);
    }

    pill = pill.child(flash_el).child(val_txt);
    row()
        .w_full()
        .min_w(0.0)
        .justify_end()
        .center_y()
        .gap(6.0)
        .child(delta_txt)
        .child(pill)
}

/// Builds the interactive live-updating Finance Dashboard demo (`ddg-finance-live`).
pub fn build_finance_live_demo(s: &GalleryState, cx: &UiCtx, is_zh: bool) -> El {
    let theme = cx.theme();
    let fin = &s.desktop.finance;
    fin.sync_visuals_for(theme, is_zh);
    let live_tl = Rc::clone(&fin.live);
    let live_pnl = Rc::clone(&fin.live);
    let live_tot = Rc::clone(&fin.live);
    let live_qty = Rc::clone(&fin.live);

    let columns = vec![
        GridColumn::new("ticker", if is_zh { "标的" } else { "Ticker" })
            .width(268.0)
            .min_width(196.0)
            .flex(1.6)
            .sortable(true)
            .sorter(|a: &FinanceRow, b: &FinanceRow| a.ticker.cmp(&b.ticker))
            .enable_cell_change_flash(false)
            .cell_text(|r: &FinanceRow, _| format!("{} {}", r.ticker, r.name))
            .render(move |r: &FinanceRow, _, cell_cx| render_ticker_cell(r, cell_cx)),
        GridColumn::new("timeline", if is_zh { "走势" } else { "Timeline" })
            .width(184.0)
            .min_width(126.0)
            .flex(1.1)
            .enable_cell_change_flash(false)
            .cell_text(|r: &FinanceRow, _| format!("{:.2}", r.price))
            .render(move |r: &FinanceRow, orig_idx, cell_cx| {
                render_timeline_sparkline(r, live_tl.get(orig_idx), cell_cx)
            }),
        GridColumn::text(
            "instrument",
            if is_zh { "类别" } else { "Instrument" },
            |r: &FinanceRow| r.instrument.label().to_owned(),
        )
        .width(138.0)
        .min_width(116.0)
        .align(GridAlign::Center)
        .sortable(true)
        .enable_row_group(true)
        .filters([
            GridFilterOption::new("Bond", "Bond"),
            GridFilterOption::new("ETF", "ETF"),
            GridFilterOption::new("Crypto", "Crypto"),
            GridFilterOption::new("Stock", "Stock"),
        ])
        .on_filter(|r: &FinanceRow, v| r.instrument.label() == v)
        .enable_cell_change_flash(false),
        GridColumn::new("pnl", "P&L")
            .width(164.0)
            .min_width(142.0)
            .numeric(true)
            .align(GridAlign::Right)
            .sortable(true)
            .agg_func(GridAggFunc::Sum)
            .enable_cell_change_flash(false)
            .cell_text(|r: &FinanceRow, _| format_grouped_decimal(r.pnl))
            .numeric_value(|r: &FinanceRow, _| Some(r.pnl))
            .sorter(|a: &FinanceRow, b: &FinanceRow| a.pnl.total_cmp(&b.pnl))
            .render(move |r: &FinanceRow, orig_idx, cell_cx| {
                render_change_cell(cell_cx, &r.id, "pnl", r.pnl, r.pnl_delta, live_pnl.get(orig_idx).map(|lv| &lv.pnl))
            }),
        GridColumn::new("total_value", if is_zh { "总市值" } else { "Total Value" })
            .width(186.0)
            .min_width(160.0)
            .numeric(true)
            .align(GridAlign::Right)
            .sortable(true)
            .agg_func(GridAggFunc::Sum)
            .enable_cell_change_flash(false)
            .cell_text(|r: &FinanceRow, _| format_grouped_decimal(r.total_value))
            .numeric_value(|r: &FinanceRow, _| Some(r.total_value))
            .sorter(|a: &FinanceRow, b: &FinanceRow| a.total_value.total_cmp(&b.total_value))
            .render(move |r: &FinanceRow, orig_idx, cell_cx| {
                render_change_cell(
                    cell_cx,
                    &r.id,
                    "total_value",
                    r.total_value,
                    r.total_val_delta,
                    live_tot.get(orig_idx).map(|lv| &lv.total),
                )
            }),
        GridColumn::new("quantity", if is_zh { "持仓量" } else { "Quantity" })
            .width(118.0)
            .min_width(104.0)
            .numeric(true)
            .align(GridAlign::Right)
            .sortable(true)
            .agg_func(GridAggFunc::Sum)
            .editor(GridCellEditorKind::Number)
            .number_editor(Some(1.0), Some(1_000_000.0), 10.0, Some(0))
            .enable_cell_change_flash(false)
            .cell_text(|r: &FinanceRow, _| format!("{}", r.quantity.round() as u64))
            .numeric_value(|r: &FinanceRow, _| Some(r.quantity))
            .sorter(|a: &FinanceRow, b: &FinanceRow| a.quantity.total_cmp(&b.quantity))
            .render(move |r: &FinanceRow, orig_idx, cell_cx| {
                let t = cell_cx.theme();
                let mut qty_txt = text(format_grouped_int(r.quantity.round().max(0.0) as u64))
                    .font(t.font_tabular(t.font_size))
                    .color(t.color_text)
                    .align(Align::End);
                if let Some(lv) = live_qty.get(orig_idx) {
                    qty_txt = qty_txt.live_text(&lv.qty);
                }
                row().w_full().justify_end().center_y().child(qty_txt)
            }),
    ];

    let group_cfg = GridGroupConfig::new([] as [&str; 0])
        .display_type(GridGroupDisplayType::AlignedColumns)
        .group_total_row(GridTotalRowPosition::Bottom)
        .aggregations([
            GridAggregation::new("pnl", GridAggFunc::Sum),
            GridAggregation::new("total_value", GridAggFunc::Sum),
            GridAggregation::new("quantity", GridAggFunc::Sum),
        ])
        .group_row_height(34.0);

    let grid = super::data_grid_doc::wire_gallery_export(
        VirtualDataGrid::new(
            "ddg-finance-grid",
            columns,
            GridRows::from(Rc::clone(&fin.rows)),
            |r: &FinanceRow| r.id.clone(),
        ),
        "ddg-finance-grid",
        is_zh,
    )
    .rows_version(fin.structure_version)
    .row_group_panel(GridRowGroupPanelShow::Always)
    .group_by(group_cfg)
    .draggable_columns(true)
    .cell_selection(true)
    .copy_enabled(true)
    .show_footer(true)
    .height(456.0)
    .row_height(40.0)
    .header_height(38.0)
    .striped(false)
    .on_cell_change::<GalleryState>(|st, orig_idx, col_id, val, _| {
        if col_id == "quantity" {
            st.desktop.finance.update_quantity(orig_idx, val);
        }
    })
    .build(cx);

    let status_label = fin.format_status(is_zh);
    let (status_fg, status_bg, status_bd) = if fin.running {
        (theme.success.base, theme.success.bg, theme.success.border)
    } else {
        (theme.color_text, theme.color_fill_quaternary, theme.color_border_secondary)
    };
    let status_pill = row()
        .key("ddg-fin-status-tag")
        .h(22.0)
        .px(8.0)
        .radius(theme.border_radius_xs)
        .fill(status_bg)
        .border(1.0, status_bd)
        .center_y()
        .child(
            text(status_label)
                .w(212.0)
                .font(theme.font_sm())
                .color(status_fg)
                .truncate()
                .live_text(&fin.status_live),
        );

    let rate_val = match fin.interval_ms {
        0..=80 => "60",
        81..=250 => "150",
        _ => "500",
    };
    let batch_val = match fin.batch_size {
        0..=8 => "5",
        9..=24 => "15",
        _ => "35",
    };

    let controls = row()
        .w_full()
        .flex_wrap()
        .gap(8.0)
        .center_y()
        .child(
            row()
                .w(if is_zh { 108.0 } else { 126.0 })
                .shrink_by(0.0)
                .child(
                    Button::new(if fin.running {
                        if is_zh { "暂停高频推送" } else { "Pause Live Feed" }
                    } else if is_zh {
                        "开启高频推送"
                    } else {
                        "Start Live Feed"
                    })
                    .key("ddg-fin-toggle-btn")
                    // Avoid lingering ShadowSequence wave node blocking quiet-loop skips during live streaming.
                    .wave(false)
                    .size(ComponentSize::Small)
                    .block(true)
                    .button_type(if fin.running {
                        ButtonType::Default
                    } else {
                        ButtonType::Primary
                    })
                    .danger(fin.running)
                    .on_press(|st: &mut GalleryState| {
                        st.desktop.finance.toggle_running();
                    })
                    .build(cx),
                ),
        )
        .child(
            Button::new(if is_zh { "单次脉冲" } else { "Step Tick" })
                .key("ddg-fin-tick-btn")
                // Avoid lingering ShadowSequence wave node blocking quiet-loop skips during live streaming.
                .wave(false)
                .size(ComponentSize::Small)
                .on_press_tx(|st: &mut GalleryState, tx: &mut rune::Tx| {
                    let is_zh = antd_rune::locale::is_zh_cn_tag(st.locale.lang_tag());
                    let projected = data_grid_has_active_projection(
                        &st.store,
                        "doc/desktop-data-grid/demo/ddg-finance-live",
                        "ddg-finance-grid",
                    );
                    if !st.desktop.finance.step_tick_with(st.dark, is_zh, projected) {
                        tx.live_only();
                    }
                })
                .build(cx),
        )
        .child(
            Segmented::new(
                "ddg-fin-rate-seg",
                vec![
                    SegmentedOption::new("60", "60ms"),
                    SegmentedOption::new("150", "150ms"),
                    SegmentedOption::new("500", "500ms"),
                ],
                rate_val,
            )
            .size(ComponentSize::Small)
            .on_change(|st: &mut GalleryState, val, _| {
                let ms = match val {
                    "60" => 60,
                    "500" => 500,
                    _ => 150,
                };
                st.desktop.finance.set_interval_ms(ms);
            })
            .build(cx),
        )
        .child(
            Segmented::new(
                "ddg-fin-batch-seg",
                vec![
                    SegmentedOption::new("5", if is_zh { "5行/帧" } else { "5/tick" }),
                    SegmentedOption::new("15", if is_zh { "15行/帧" } else { "15/tick" }),
                    SegmentedOption::new("35", if is_zh { "35行/帧" } else { "35/tick" }),
                ],
                batch_val,
            )
            .size(ComponentSize::Small)
            .on_change(|st: &mut GalleryState, val, _| {
                let n = match val {
                    "5" => 5,
                    "35" => 35,
                    _ => 15,
                };
                st.desktop.finance.set_batch_size(n);
            })
            .build(cx),
        )
        .child(
            Button::new(if is_zh { "重置行情" } else { "Reset" })
                .key("ddg-fin-reset-btn")
                .size(ComponentSize::Small)
                .icon(&icons::RELOAD)
                .on_press(|st: &mut GalleryState| {
                    st.desktop.finance.reset();
                })
                .build(cx),
        )
        .child(status_pill);

    col()
        .w_full()
        .min_w(0.0)
        .gap(10.0)
        .child(controls)
        .child(grid)
        .child(
            text(if is_zh {
                "默认处于暂停态以保持 0 FPS 静止能耗；点击「开启高频推送」或「单次脉冲」驱动实时行情、24 根柱状走势图与涨跌闪烁胶囊。双击持仓量（Quantity）修改数值可即时重算总市值与盈亏；点击顶部分组栏「+ 类别」可按资产类别实时聚合。"
            } else {
                "Starts paused to preserve 0 FPS idle. Click Start Live Feed or Step Tick to drive live prices, 24-bar sparklines, and directional flash pills. Double-click Quantity to recalculate Total Value and P&L live, or click the Instrument chip in the row-group panel for live Sum aggregations."
            })
            .font(theme.font_sm())
            .color(theme.color_text_secondary)
            .wrap(),
        )
}
