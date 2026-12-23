//! AG Grid-inspired high-frequency live-updating Finance Dashboard demo (`ddg-finance-live`).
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
        if i > 0 && (digits.len() - i) % 3 == 0 {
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
        ticker: "US10Y",
        name: "U.S. Treasury 10-Year Bond",
        badge_code: "US",
        badge_color: 0x1D5FB8,
        instrument: FinanceInstrument::Bond,
        price: 40.976,
        purchase_price: 40.566,
        quantity: 1000.0,
        init_pnl_delta: Some(-35.41),
        init_total_delta: Some(-3540.73),
    },
    SeedInstrument {
        ticker: "CAD30Y",
        name: "Canada 30-Year Government Bond",
        badge_code: "CA",
        badge_color: 0xE57A1A,
        instrument: FinanceInstrument::Bond,
        price: 17.889,
        purchase_price: 17.702,
        quantity: 550.0,
        init_pnl_delta: Some(8.38),
        init_total_delta: Some(804.64),
    },
    SeedInstrument {
        ticker: "MUB",
        name: "iShares National Muni Bond ETF",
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
        ticker: "BTC-USD",
        name: "Bitcoin",
        badge_code: "B",
        badge_color: 0xF7931A,
        instrument: FinanceInstrument::Crypto,
        price: 12.024,
        purchase_price: 12.0236,
        quantity: 200.0,
        init_pnl_delta: None,
        init_total_delta: None,
    },
    SeedInstrument {
        ticker: "T",
        name: "AT&T Inc.",
        badge_code: "T",
        badge_color: 0x00A8E0,
        instrument: FinanceInstrument::Stock,
        price: 38.3545,
        purchase_price: 36.4368,
        quantity: 100.0,
        init_pnl_delta: Some(23.27),
        init_total_delta: Some(465.42),
    },
    SeedInstrument {
        ticker: "FRN2027",
        name: "France Government Bond 2027",
        badge_code: "FR",
        badge_color: 0x2B7DE9,
        instrument: FinanceInstrument::Bond,
        price: 13.1185,
        purchase_price: 12.9899,
        quantity: 400.0,
        init_pnl_delta: Some(-109.40),
        init_total_delta: Some(-11_159.21),
    },
    SeedInstrument {
        ticker: "ADI",
        name: "Analog Devices, Inc.",
        badge_code: "AD",
        badge_color: 0x1F80E0,
        instrument: FinanceInstrument::Stock,
        price: 45.3767,
        purchase_price: 45.0930,
        quantity: 30.0,
        init_pnl_delta: Some(5.84),
        init_total_delta: Some(934.32),
    },
    SeedInstrument {
        ticker: "AIG",
        name: "American International Group",
        badge_code: "AI",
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
    ("AAPL", "Apple Inc.", "AA", 0x3A3A3C, FinanceInstrument::Stock, 224.80, 120.0),
    ("MSFT", "Microsoft Corporation", "MS", 0x00A4EF, FinanceInstrument::Stock, 418.25, 60.0),
    ("NVDA", "NVIDIA Corporation", "NV", 0x76B900, FinanceInstrument::Stock, 136.42, 180.0),
    ("GOOGL", "Alphabet Inc.", "GO", 0x4285F4, FinanceInstrument::Stock, 178.15, 95.0),
    ("AMZN", "Amazon.com, Inc.", "AZ", 0xFF9900, FinanceInstrument::Stock, 206.90, 85.0),
    ("META", "Meta Platforms, Inc.", "MT", 0x0668E1, FinanceInstrument::Stock, 568.40, 40.0),
    ("TSLA", "Tesla, Inc.", "TS", 0xCC0000, FinanceInstrument::Stock, 248.60, 75.0),
    ("ETH-USD", "Ethereum", "ET", 0x627EEA, FinanceInstrument::Crypto, 3380.50, 12.0),
    ("SOL-USD", "Solana", "SO", 0x9945FF, FinanceInstrument::Crypto, 184.20, 110.0),
    ("AVAX", "Avalanche", "AV", 0xE84142, FinanceInstrument::Crypto, 41.65, 240.0),
    ("ADA-USD", "Cardano", "CD", 0x0033AD, FinanceInstrument::Crypto, 0.89, 12000.0),
    ("DOT-USD", "Polkadot", "DT", 0xE6007A, FinanceInstrument::Crypto, 7.42, 800.0),
    ("LINK", "Chainlink", "LK", 0x2A5ADA, FinanceInstrument::Crypto, 19.35, 350.0),
    ("SPY", "SPDR S&P 500 ETF Trust", "SP", 0x2E7D32, FinanceInstrument::Etf, 582.10, 45.0),
    ("QQQ", "Invesco QQQ Trust", "QQ", 0x1565C0, FinanceInstrument::Etf, 496.75, 55.0),
    ("IWM", "iShares Russell 2000 ETF", "IW", 0x00838F, FinanceInstrument::Etf, 224.30, 90.0),
    ("VTI", "Vanguard Total Stock ETF", "VT", 0x8E24AA, FinanceInstrument::Etf, 286.45, 70.0),
    ("TLT", "iShares 20+ Year Treasury ETF", "TL", 0x3949AB, FinanceInstrument::Etf, 91.64, 210.0),
    ("GLD", "SPDR Gold Shares", "GL", 0xD4AF37, FinanceInstrument::Etf, 242.80, 65.0),
    ("SLV", "iShares Silver Trust", "SL", 0x607D8B, FinanceInstrument::Etf, 28.95, 420.0),
    ("AGG", "iShares Core U.S. Aggregate", "AG", 0x0277BD, FinanceInstrument::Etf, 98.40, 180.0),
    ("LQD", "iShares IG Corporate Bond", "LQ", 0x283593, FinanceInstrument::Etf, 108.15, 160.0),
    ("HYG", "iShares High Yield Bond ETF", "HY", 0xC62828, FinanceInstrument::Etf, 78.60, 220.0),
    ("VNQ", "Vanguard Real Estate ETF", "VN", 0x43A047, FinanceInstrument::Etf, 93.20, 140.0),
    ("EEM", "iShares MSCI Emerging Markets", "EE", 0x00695C, FinanceInstrument::Etf, 44.18, 300.0),
    ("XLF", "Financial Select Sector SPDR", "XF", 0x1B5E20, FinanceInstrument::Etf, 47.92, 260.0),
    ("XLK", "Technology Select Sector SPDR", "XK", 0x0D47A1, FinanceInstrument::Etf, 232.15, 65.0),
    ("XLE", "Energy Select Sector SPDR", "XE", 0xE65100, FinanceInstrument::Etf, 92.54, 150.0),
    ("XLV", "Health Care Select Sector", "XV", 0x00897B, FinanceInstrument::Etf, 146.70, 95.0),
    ("US2Y", "U.S. Treasury 2-Year Note", "US", 0x1D5FB8, FinanceInstrument::Bond, 99.42, 300.0),
    ("US5Y", "U.S. Treasury 5-Year Note", "US", 0x246AC9, FinanceInstrument::Bond, 98.15, 250.0),
    ("US30Y", "U.S. Treasury 30-Year Bond", "US", 0x154A91, FinanceInstrument::Bond, 92.30, 180.0),
    ("DE10Y", "Germany Bund 10-Year", "DE", 0xD99B00, FinanceInstrument::Bond, 101.24, 220.0),
    ("UK10Y", "UK Gilt 10-Year Bond", "UK", 0x2E5090, FinanceInstrument::Bond, 96.78, 240.0),
    ("JP10Y", "Japan JGB 10-Year Bond", "JP", 0xBC002D, FinanceInstrument::Bond, 99.85, 500.0),
    ("AU10Y", "Australia 10-Year Gov Bond", "AU", 0x00843D, FinanceInstrument::Bond, 95.40, 260.0),
    ("CH10Y", "Swiss Confederation 10Y", "CH", 0xDA291C, FinanceInstrument::Bond, 103.60, 150.0),
    ("IT10Y", "Italy BTP 10-Year Bond", "IT", 0x009246, FinanceInstrument::Bond, 97.12, 280.0),
    ("ES10Y", "Spain Bono 10-Year Bond", "ES", 0xC60B1E, FinanceInstrument::Bond, 98.84, 240.0),
    ("NL10Y", "Netherlands DSL 10-Year", "NL", 0x21468B, FinanceInstrument::Bond, 100.45, 190.0),
    ("CN10Y", "China Treasury 10-Year Bond", "CN", 0xDE2910, FinanceInstrument::Bond, 102.30, 320.0),
    ("SG10Y", "Singapore SGS 10-Year Bond", "SG", 0xEF3340, FinanceInstrument::Bond, 99.18, 210.0),
    ("NO10Y", "Norway Gov 10-Year Bond", "NO", 0xBA0C2F, FinanceInstrument::Bond, 97.62, 200.0),
    ("SE10Y", "Sweden Gov 10-Year Bond", "SE", 0x006AA7, FinanceInstrument::Bond, 99.94, 220.0),
    ("CORP28", "Apple Corp 2028 4.1%", "AA", 0x546E7A, FinanceInstrument::Bond, 98.70, 180.0),
    ("MSFT30", "Microsoft Corp 2030 3.5%", "MS", 0x0078D4, FinanceInstrument::Bond, 95.88, 175.0),
    ("JPM29", "JPMorgan Senior 2029 4.8%", "JP", 0x37474F, FinanceInstrument::Bond, 101.05, 190.0),
    ("BRK27", "Berkshire Note 2027 3.9%", "BK", 0x4E342E, FinanceInstrument::Bond, 99.12, 160.0),
    ("JPM", "JPMorgan Chase & Co.", "JP", 0x0F4C81, FinanceInstrument::Stock, 228.40, 65.0),
    ("BAC", "Bank of America Corp", "BA", 0xE31837, FinanceInstrument::Stock, 42.15, 320.0),
    ("GS", "Goldman Sachs Group", "GS", 0x6298C8, FinanceInstrument::Stock, 542.60, 25.0),
    ("MS", "Morgan Stanley", "MS", 0x00539B, FinanceInstrument::Stock, 121.30, 110.0),
    ("WFC", "Wells Fargo & Company", "WF", 0xD71E28, FinanceInstrument::Stock, 64.80, 200.0),
    ("C", "Citigroup Inc.", "C", 0x003B70, FinanceInstrument::Stock, 66.45, 185.0),
    ("V", "Visa Inc.", "V", 0x1A1F71, FinanceInstrument::Stock, 294.15, 50.0),
    ("MA", "Mastercard Incorporated", "MA", 0xEB001B, FinanceInstrument::Stock, 508.30, 30.0),
    ("PYPL", "PayPal Holdings, Inc.", "PP", 0x003087, FinanceInstrument::Stock, 84.20, 150.0),
    ("SQ", "Block, Inc.", "SQ", 0x263238, FinanceInstrument::Stock, 76.90, 140.0),
    ("COIN", "Coinbase Global, Inc.", "CB", 0x0052FF, FinanceInstrument::Stock, 218.75, 55.0),
    ("AMD", "Advanced Micro Devices", "AM", 0x212121, FinanceInstrument::Stock, 144.80, 120.0),
    ("INTC", "Intel Corporation", "IN", 0x0071C5, FinanceInstrument::Stock, 24.62, 480.0),
    ("QCOM", "Qualcomm Incorporated", "QC", 0x3253DC, FinanceInstrument::Stock, 168.40, 80.0),
    ("AVGO", "Broadcom Inc.", "AV", 0xCC092F, FinanceInstrument::Stock, 174.90, 95.0),
    ("TXN", "Texas Instruments", "TX", 0xB71C1C, FinanceInstrument::Stock, 202.35, 70.0),
    ("MU", "Micron Technology", "MU", 0x0077B5, FinanceInstrument::Stock, 108.50, 130.0),
    ("ARM", "Arm Holdings plc", "AR", 0x0091BD, FinanceInstrument::Stock, 141.20, 90.0),
    ("ASML", "ASML Holding N.V.", "AS", 0x0F238C, FinanceInstrument::Stock, 728.40, 18.0),
    ("TSM", "Taiwan Semiconductor", "TS", 0xC8102E, FinanceInstrument::Stock, 192.65, 85.0),
    ("ORCL", "Oracle Corporation", "OR", 0xC74634, FinanceInstrument::Stock, 176.30, 80.0),
    ("CRM", "Salesforce, Inc.", "CR", 0x00A1E0, FinanceInstrument::Stock, 296.40, 45.0),
    ("ADBE", "Adobe Inc.", "AD", 0xFF0000, FinanceInstrument::Stock, 492.15, 28.0),
    ("NOW", "ServiceNow, Inc.", "NW", 0x293E40, FinanceInstrument::Stock, 932.80, 15.0),
    ("SNOW", "Snowflake Inc.", "SN", 0x29B5E8, FinanceInstrument::Stock, 128.40, 100.0),
    ("PLTR", "Palantir Technologies", "PL", 0x37474F, FinanceInstrument::Stock, 62.18, 220.0),
    ("PANW", "Palo Alto Networks", "PA", 0xFA582D, FinanceInstrument::Stock, 368.50, 35.0),
    ("CRWD", "CrowdStrike Holdings", "CW", 0xFC0000, FinanceInstrument::Stock, 318.90, 40.0),
    ("NET", "Cloudflare, Inc.", "CF", 0xF38020, FinanceInstrument::Stock, 96.45, 130.0),
    ("DDOG", "Datadog, Inc.", "DD", 0x632CA6, FinanceInstrument::Stock, 128.70, 95.0),
    ("SHOP", "Shopify Inc.", "SH", 0x95BF47, FinanceInstrument::Stock, 89.25, 140.0),
    ("UBER", "Uber Technologies", "UB", 0x212121, FinanceInstrument::Stock, 74.60, 180.0),
    ("ABNB", "Airbnb, Inc.", "AB", 0xFF5A5F, FinanceInstrument::Stock, 136.85, 85.0),
    ("NFLX", "Netflix, Inc.", "NF", 0xE50914, FinanceInstrument::Stock, 782.40, 18.0),
    ("DIS", "Walt Disney Company", "DI", 0x113CCF, FinanceInstrument::Stock, 96.30, 120.0),
    ("SONY", "Sony Group Corp", "SY", 0x263238, FinanceInstrument::Stock, 19.45, 420.0),
    ("CSCO", "Cisco Systems, Inc.", "CS", 0x049FD9, FinanceInstrument::Stock, 56.82, 230.0),
    ("IBM", "IBM Corporation", "IB", 0x054ADA, FinanceInstrument::Stock, 214.60, 65.0),
    ("VZ", "Verizon Communications", "VZ", 0xCD040B, FinanceInstrument::Stock, 41.25, 290.0),
    ("TMUS", "T-Mobile US, Inc.", "TM", 0xE20074, FinanceInstrument::Stock, 224.80, 55.0),
    ("XOM", "Exxon Mobil Corp", "XM", 0xED1B24, FinanceInstrument::Stock, 118.40, 110.0),
    ("CVX", "Chevron Corporation", "CV", 0x0066B2, FinanceInstrument::Stock, 152.75, 85.0),
    ("COP", "ConocoPhillips", "CP", 0xC62828, FinanceInstrument::Stock, 112.90, 95.0),
    ("SLB", "Schlumberger Limited", "SL", 0x001489, FinanceInstrument::Stock, 43.20, 260.0),
    ("JNJ", "Johnson & Johnson", "JJ", 0xD51900, FinanceInstrument::Stock, 158.45, 85.0),
    ("PFE", "Pfizer Inc.", "PF", 0x0093D0, FinanceInstrument::Stock, 26.80, 440.0),
    ("MRK", "Merck & Co., Inc.", "MK", 0x009A8E, FinanceInstrument::Stock, 102.30, 120.0),
    ("LLY", "Eli Lilly and Company", "LL", 0xD52B1E, FinanceInstrument::Stock, 842.15, 16.0),
    ("UNH", "UnitedHealth Group", "UN", 0x002677, FinanceInstrument::Stock, 586.40, 22.0),
    ("ABBV", "AbbVie Inc.", "AB", 0x071D49, FinanceInstrument::Stock, 184.60, 75.0),
    ("KO", "Coca-Cola Company", "KO", 0xF40009, FinanceInstrument::Stock, 66.20, 210.0),
    ("PEP", "PepsiCo, Inc.", "PE", 0x004B93, FinanceInstrument::Stock, 168.40, 75.0),
    ("PG", "Procter & Gamble", "PG", 0x003DA5, FinanceInstrument::Stock, 171.85, 70.0),
    ("WMT", "Walmart Inc.", "WM", 0x0071CE, FinanceInstrument::Stock, 84.90, 160.0),
    ("COST", "Costco Wholesale", "CO", 0xE31837, FinanceInstrument::Stock, 912.30, 14.0),
    ("HD", "Home Depot, Inc.", "HD", 0xF96302, FinanceInstrument::Stock, 408.75, 32.0),
    ("LOW", "Lowe's Companies", "LW", 0x004990, FinanceInstrument::Stock, 268.20, 45.0),
    ("MCD", "McDonald's Corp", "MC", 0xFFC72C, FinanceInstrument::Stock, 294.60, 42.0),
    ("SBUX", "Starbucks Corp", "SB", 0x00704A, FinanceInstrument::Stock, 98.40, 125.0),
    ("NKE", "NIKE, Inc.", "NK", 0x262626, FinanceInstrument::Stock, 79.15, 145.0),
    ("BA", "Boeing Company", "BA", 0x0039A6, FinanceInstrument::Stock, 148.60, 80.0),
    ("CAT", "Caterpillar Inc.", "CT", 0xD4A017, FinanceInstrument::Stock, 392.40, 32.0),
    ("DE", "Deere & Company", "DE", 0x367C2B, FinanceInstrument::Stock, 412.80, 30.0),
    ("HON", "Honeywell Intl", "HN", 0xEE3124, FinanceInstrument::Stock, 224.30, 58.0),
    ("GE", "GE Aerospace", "GE", 0x005EB8, FinanceInstrument::Stock, 176.50, 72.0),
    ("LMT", "Lockheed Martin", "LM", 0x005DAA, FinanceInstrument::Stock, 542.90, 22.0),
    ("RTX", "RTX Corporation", "RT", 0x0033A0, FinanceInstrument::Stock, 122.40, 105.0),
    ("UPS", "United Parcel Service", "UP", 0x644117, FinanceInstrument::Stock, 134.20, 90.0),
    ("FDX", "FedEx Corporation", "FX", 0x4D148C, FinanceInstrument::Stock, 278.40, 46.0),
    ("GM", "General Motors", "GM", 0x0170CE, FinanceInstrument::Stock, 54.60, 210.0),
    ("F", "Ford Motor Company", "F", 0x003478, FinanceInstrument::Stock, 11.15, 950.0),
    ("XRP-USD", "XRP", "XR", 0x23292F, FinanceInstrument::Crypto, 1.18, 9500.0),
    ("DOGE", "Dogecoin", "DG", 0xC2A633, FinanceInstrument::Crypto, 0.36, 28000.0),
    ("LTC-USD", "Litecoin", "LT", 0x345D9D, FinanceInstrument::Crypto, 92.40, 140.0),
    ("UNI-USD", "Uniswap", "UN", 0xFF007A, FinanceInstrument::Crypto, 11.25, 650.0),
    ("ATOM", "Cosmos Hub", "AT", 0x2E3148, FinanceInstrument::Crypto, 6.84, 820.0),
    ("NEAR", "NEAR Protocol", "NR", 0x00C08B, FinanceInstrument::Crypto, 5.42, 1100.0),
    ("ARKK", "ARK Innovation ETF", "AK", 0x6A1B9A, FinanceInstrument::Etf, 54.80, 210.0),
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

/// Builds the interactive AG Grid-style live-updating Finance Dashboard demo (`ddg-finance-live`).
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
