//! AG Grid-inspired Inventory Management showcase demo (`ddg-inventory`).
//!
//! Features status filter tabs with live counts, quick search across product & variant SKUs,
//! conditional low-stock cell highlighting, live computed Est. Profit, inline numeric/RichSelect
//! editors, row-level Restock / Pause / Delete actions, and expandable Master-Detail rows hosting
//! a nested SKU variants `VirtualDataGrid`. Strictly maintains 0-FPS idle.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use antd_rune::desktop::{
    GridAlign, GridCellEditorKind, GridCellStyle, GridColumn, GridEditorOption, GridRows,
    GridToolbarItem, VirtualDataGrid,
};
use antd_rune::icons::{self, AntIcon};
use antd_rune::prelude::*;
use rune::{Color, Cursor, El, TextEdit, col, el, row, text};

use crate::state::GalleryState;

/// Product stock availability status.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InventoryStatus {
    InStock,
    Paused,
    OutOfStock,
}

impl InventoryStatus {
    pub const fn key(self) -> &'static str {
        match self {
            Self::InStock => "In Stock",
            Self::Paused => "Paused",
            Self::OutOfStock => "Out of Stock",
        }
    }

    pub const fn tab_key(self) -> &'static str {
        match self {
            Self::InStock => "in_stock",
            Self::Paused => "paused",
            Self::OutOfStock => "out_of_stock",
        }
    }

    pub const fn label(self, is_zh: bool) -> &'static str {
        match (self, is_zh) {
            (Self::InStock, true) => "现货充足",
            (Self::Paused, true) => "已暂停",
            (Self::OutOfStock, true) => "已缺货",
            (s, false) => s.key(),
        }
    }

    pub fn from_value(v: &str) -> Option<Self> {
        match v.trim().to_ascii_lowercase().as_str() {
            "in stock" | "in_stock" => Some(Self::InStock),
            "paused" => Some(Self::Paused),
            "out of stock" | "out_of_stock" => Some(Self::OutOfStock),
            _ => None,
        }
    }
}

/// Product category controlling the thumbnail badge code and accent tint.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InventoryCategory {
    Audio,
    Wearables,
    Computing,
    Accessories,
    SmartHome,
}

impl InventoryCategory {
    pub const fn label(self, is_zh: bool) -> &'static str {
        match (self, is_zh) {
            (Self::Audio, true) => "音频设备",
            (Self::Audio, false) => "Audio",
            (Self::Wearables, true) => "智能穿戴",
            (Self::Wearables, false) => "Wearables",
            (Self::Computing, true) => "计算外设",
            (Self::Computing, false) => "Computing",
            (Self::Accessories, true) => "桌面配件",
            (Self::Accessories, false) => "Accessories",
            (Self::SmartHome, true) => "智能家居",
            (Self::SmartHome, false) => "Smart Home",
        }
    }

    const fn badge_code(self) -> &'static str {
        match self {
            Self::Audio => "AU",
            Self::Wearables => "WR",
            Self::Computing => "CP",
            Self::Accessories => "AC",
            Self::SmartHome => "SH",
        }
    }

    const fn accent_hex(self) -> u32 {
        match self {
            Self::Audio => 0x722ED1,
            Self::Wearables => 0x13C2C2,
            Self::Computing => 0x1677FF,
            Self::Accessories => 0xFA8C16,
            Self::SmartHome => 0x52C41A,
        }
    }
}

/// Variant SKU row shown in the expandable Master-Detail sub-grid.
#[derive(Clone, Debug)]
pub struct InventoryVariantRow {
    pub sku: String,
    pub option_label: String,
    pub price: f64,
    pub stock: u32,
}

/// Master product row for the Inventory Management grid.
#[derive(Clone, Debug)]
pub struct InventoryProductRow {
    pub sku: String,
    pub name: String,
    pub category: InventoryCategory,
    pub status: InventoryStatus,
    pub stock: u32,
    pub reorder_level: u32,
    pub incoming: u32,
    pub price: f64,
    pub unit_cost: f64,
    pub sold: u32,
    pub variants: Vec<InventoryVariantRow>,
}

impl InventoryProductRow {
    pub fn est_profit(&self) -> f64 {
        (self.sold as f64) * (self.price - self.unit_cost)
    }

    pub fn margin_pct(&self) -> f64 {
        if self.price <= 1e-6 { 0.0 } else { ((self.price - self.unit_cost) / self.price) * 100.0 }
    }
}

/// Instance-isolated state for the Inventory Management demo.
#[derive(Clone, Debug)]
pub struct InventoryState {
    pub rows: Rc<Vec<InventoryProductRow>>,
    pub version: u64,
    pub status_tab: String,
    pub search: TextEdit,
    pub last_event: String,
}

impl Default for InventoryState {
    fn default() -> Self {
        Self::new()
    }
}

impl InventoryState {
    pub fn new() -> Self {
        Self {
            rows: Rc::new(build_inventory_rows()),
            version: 1,
            status_tab: "all".to_owned(),
            search: TextEdit::new(""),
            last_event: String::new(),
        }
    }

    pub fn reset(&mut self) {
        self.rows = Rc::new(build_inventory_rows());
        self.version = self.version.wrapping_add(1);
        self.status_tab = "all".to_owned();
        self.search = TextEdit::new("");
        self.last_event.clear();
    }

    pub fn apply_cell_edit(&mut self, orig_idx: usize, col_id: &str, val: &str) -> bool {
        let mut next = (*self.rows).clone();
        let Some(row) = next.get_mut(orig_idx) else { return false };
        let changed = match col_id {
            "status" => InventoryStatus::from_value(val).is_some_and(|st| {
                let diff = row.status != st;
                row.status = st;
                diff
            }),
            "stock" => parse_number(val).is_some_and(|n| {
                let clamped = n.clamp(0.0, 10_000.0).round() as u32;
                let diff = row.stock != clamped;
                if diff {
                    if let Some(first) = row.variants.first_mut() {
                        if clamped > row.stock {
                            first.stock = first.stock.saturating_add(clamped - row.stock);
                        } else {
                            let mut rem = row.stock - clamped;
                            for v in &mut row.variants {
                                let take = rem.min(v.stock);
                                v.stock -= take;
                                rem -= take;
                                if rem == 0 {
                                    break;
                                }
                            }
                        }
                    }
                    row.stock = clamped;
                    if row.stock == 0 {
                        row.status = InventoryStatus::OutOfStock;
                    } else if row.status == InventoryStatus::OutOfStock {
                        row.status = InventoryStatus::InStock;
                    }
                }
                diff
            }),
            "incoming" => parse_number(val).is_some_and(|n| {
                let clamped = n.clamp(0.0, 5_000.0).round() as u32;
                let diff = row.incoming != clamped;
                row.incoming = clamped;
                diff
            }),
            "price" => parse_number(val).is_some_and(|n| {
                let clamped = (n.clamp(1.0, 9_999.0) * 100.0).round() / 100.0;
                let diff = (row.price - clamped).abs() >= 0.005;
                if diff {
                    let delta = clamped - row.price;
                    row.price = clamped;
                    for v in &mut row.variants {
                        v.price = ((v.price + delta).max(1.0) * 100.0).round() / 100.0;
                    }
                }
                diff
            }),
            _ => false,
        };
        if changed {
            self.rows = Rc::new(next);
            self.version = self.version.wrapping_add(1);
        }
        changed
    }

    pub fn restock_by_sku(&mut self, sku: &str, is_zh: bool) -> Option<String> {
        let mut next = (*self.rows).clone();
        let row = next.iter_mut().find(|r| r.sku == sku)?;
        let added = if row.incoming > 0 { row.incoming } else { 25 };
        row.incoming = 0;
        let vlen = row.variants.len().max(1) as u32;
        let base = added / vlen;
        let rem = added % vlen;
        for (i, v) in row.variants.iter_mut().enumerate() {
            v.stock = v.stock.saturating_add(base + u32::from((i as u32) < rem));
        }
        row.stock = row.variants.iter().map(|v| v.stock).sum();
        if row.status == InventoryStatus::OutOfStock {
            row.status = InventoryStatus::InStock;
        }
        let msg = if is_zh {
            format!("已补货 {}（+{} 件，当前库存 {}）", row.name, added, row.stock)
        } else {
            format!("Restocked {} (+{} units, now {} in stock)", row.name, added, row.stock)
        };
        self.rows = Rc::new(next);
        self.version = self.version.wrapping_add(1);
        self.last_event = msg.clone();
        Some(msg)
    }

    pub fn toggle_pause_by_sku(&mut self, sku: &str, is_zh: bool) -> Option<String> {
        let mut next = (*self.rows).clone();
        let row = next.iter_mut().find(|r| r.sku == sku)?;
        row.status = match row.status {
            InventoryStatus::Paused => {
                if row.stock == 0 { InventoryStatus::OutOfStock } else { InventoryStatus::InStock }
            }
            InventoryStatus::InStock | InventoryStatus::OutOfStock => InventoryStatus::Paused,
        };
        let msg = if is_zh {
            format!("{} 状态切换为「{}」", row.name, row.status.label(true))
        } else {
            format!("{} set to {}", row.name, row.status.label(false))
        };
        self.rows = Rc::new(next);
        self.version = self.version.wrapping_add(1);
        self.last_event = msg.clone();
        Some(msg)
    }

    pub fn delete_by_sku(&mut self, sku: &str, is_zh: bool) -> Option<String> {
        let mut next = (*self.rows).clone();
        let pos = next.iter().position(|r| r.sku == sku)?;
        let removed = next.remove(pos);
        let msg = if is_zh {
            format!("已移除商品 {}（{}）", removed.name, removed.sku)
        } else {
            format!("Removed {} ({})", removed.name, removed.sku)
        };
        self.rows = Rc::new(next);
        self.version = self.version.wrapping_add(1);
        self.last_event = msg.clone();
        Some(msg)
    }

    pub fn boost_variants_by_sku(&mut self, sku: &str, delta: u32, is_zh: bool) -> Option<String> {
        let mut next = (*self.rows).clone();
        let row = next.iter_mut().find(|r| r.sku == sku)?;
        for v in &mut row.variants {
            v.stock = v.stock.saturating_add(delta);
        }
        row.stock = row.variants.iter().map(|v| v.stock).sum();
        if row.stock > 0 && row.status == InventoryStatus::OutOfStock {
            row.status = InventoryStatus::InStock;
        }
        let added = delta.saturating_mul(row.variants.len() as u32);
        let msg = if is_zh {
            format!("{} 全部 {} 个规格各 +{delta}（共 +{added}，总库存 {}）", row.name, row.variants.len(), row.stock)
        } else {
            format!("Boosted all {} variants of {} by +{delta} (+{added} total, now {})", row.variants.len(), row.name, row.stock)
        };
        self.rows = Rc::new(next);
        self.version = self.version.wrapping_add(1);
        self.last_event = msg.clone();
        Some(msg)
    }
}

fn parse_number(raw: &str) -> Option<f64> {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
        .collect();
    cleaned.parse::<f64>().ok().filter(|v| v.is_finite())
}

fn format_grouped_int(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

fn format_usd(amount: f64, show_plus: bool, decimals: bool) -> String {
    let sign = if amount < -1e-6 {
        "-"
    } else if show_plus && amount > 1e-6 {
        "+"
    } else {
        ""
    };
    let abs = amount.abs();
    if decimals {
        let cents = (abs * 100.0).round() as u64;
        format!("{sign}${}.{:02}", format_grouped_int(cents / 100), cents % 100)
    } else {
        format!("{sign}${}", format_grouped_int(abs.round() as u64))
    }
}

fn hash_proj_version(version: u64, tab: &str, search: &str) -> u64 {
    let mut h = DefaultHasher::new();
    version.hash(&mut h);
    tab.hash(&mut h);
    search.hash(&mut h);
    h.finish()
}

fn build_inventory_rows() -> Vec<InventoryProductRow> {
    #[allow(clippy::too_many_arguments)]
    fn prod(
        sku: &str,
        name: &str,
        category: InventoryCategory,
        status: InventoryStatus,
        reorder_level: u32,
        incoming: u32,
        price: f64,
        unit_cost: f64,
        sold: u32,
        variants: &[(&str, &str, f64, u32)],
    ) -> InventoryProductRow {
        let vlist: Vec<InventoryVariantRow> = variants
            .iter()
            .map(|(vsku, opt, vp, vst)| InventoryVariantRow {
                sku: (*vsku).to_owned(),
                option_label: (*opt).to_owned(),
                price: *vp,
                stock: *vst,
            })
            .collect();
        let stock = vlist.iter().map(|v| v.stock).sum();
        InventoryProductRow {
            sku: sku.to_owned(),
            name: name.to_owned(),
            category,
            status,
            stock,
            reorder_level,
            incoming,
            price,
            unit_cost,
            sold,
            variants: vlist,
        }
    }

    use InventoryCategory::{Accessories, Audio, Computing, SmartHome, Wearables};
    use InventoryStatus::{InStock, OutOfStock, Paused};

    vec![
        prod("AUD-101", "AcousticPro Studio Headphones", Audio, InStock, 25, 40, 299.00, 142.00, 412, &[
            ("AUD-101-BLK", "Matte Black / Standard", 299.00, 48),
            ("AUD-101-SLV", "Brushed Silver / Standard", 299.00, 34),
            ("AUD-101-WHT", "Studio White / Balanced Cable", 329.00, 18),
        ]),
        prod("WRB-204", "Chronos Pulse Watch 5", Wearables, InStock, 30, 0, 349.00, 188.00, 289, &[
            ("WRB-204-41G", "41mm Graphite / Fluoroelastomer", 349.00, 22),
            ("WRB-204-45T", "45mm Titanium / Alpine Loop", 399.00, 14),
            ("WRB-204-41S", "41mm Starlight / Woven Nylon", 349.00, 19),
            ("WRB-204-45O", "45mm Obsidian / Milanese", 429.00, 7),
        ]),
        prod("CMP-312", "Apex Mechanical Keyboard 75%", Computing, OutOfStock, 20, 60, 189.00, 84.00, 634, &[
            ("CMP-312-BRN", "Anodized Slate / Tactile Brown", 189.00, 0),
            ("CMP-312-RED", "Anodized Slate / Linear Red", 189.00, 0),
            ("CMP-312-SIL", "Frost White / Silent Linear", 199.00, 0),
        ]),
        prod("ACC-405", "MagDock 3-in-1 Charger", Accessories, InStock, 40, 20, 129.00, 46.00, 520, &[
            ("ACC-405-BLK", "Charcoal Fabric / USB-C 65W", 129.00, 12),
            ("ACC-405-SND", "Warm Sand / USB-C 65W", 129.00, 9),
            ("ACC-405-GRY", "Space Gray / Travel Case", 149.00, 6),
        ]),
        prod("SHM-509", "Lumen Ambient Light Bar", SmartHome, Paused, 20, 0, 119.00, 52.00, 194, &[
            ("SHM-509-60", "60cm Desk Bar / Matter", 119.00, 26),
            ("SHM-509-90", "90cm Ultrawide / Matter", 149.00, 14),
            ("SHM-509-DL", "Dual Monitor Kit", 219.00, 9),
        ]),
        prod("CMP-318", "Precision Wireless Mouse Pro", Computing, InStock, 35, 30, 99.00, 34.00, 815, &[
            ("CMP-318-BLK", "Obsidian / 8K Receiver", 99.00, 64),
            ("CMP-318-WHT", "Glacier White / 8K Receiver", 99.00, 48),
            ("CMP-318-LTG", "Lightning Red / Carbon Shell", 119.00, 22),
        ]),
        prod("AUD-114", "PulseBuds ANC Gen 3", Audio, OutOfStock, 30, 120, 219.00, 96.00, 740, &[
            ("AUD-114-MID", "Midnight / Wireless Case", 219.00, 0),
            ("AUD-114-PRL", "Pearl / Wireless Case", 219.00, 0),
            ("AUD-114-OLV", "Moss Olive / Sport Tips", 229.00, 0),
        ]),
        prod("ACC-419", "Aero Aluminium Laptop Stand", Accessories, InStock, 25, 0, 79.00, 26.00, 468, &[
            ("ACC-419-SLV", "Silver / Up to 16\"", 79.00, 52),
            ("ACC-419-SPC", "Space Gray / Up to 16\"", 79.00, 41),
            ("ACC-419-BLK", "Matte Black / Swivel Base", 94.00, 17),
        ]),
        prod("SHM-522", "Breeze Air Quality Monitor", SmartHome, InStock, 15, 10, 169.00, 78.00, 231, &[
            ("SHM-522-STD", "CO2 + PM2.5 / Wi-Fi", 169.00, 8),
            ("SHM-522-PRO", "CO2 + VOC + Radon / Thread", 219.00, 4),
            ("SHM-522-HUB", "Bundle w/ Mini Hub", 249.00, 2),
        ]),
        prod("WRB-211", "Stride Titanium Smart Ring", Wearables, OutOfStock, 20, 80, 279.00, 129.00, 308, &[
            ("WRB-211-S8", "Size 8 / Stealth Black", 279.00, 0),
            ("WRB-211-S9", "Size 9 / Stealth Black", 279.00, 0),
            ("WRB-211-S10", "Size 10 / Brushed Titanium", 279.00, 0),
            ("WRB-211-S11", "Size 11 / Warm Gold", 299.00, 0),
        ]),
        prod("CMP-329", "ThunderDock 16-Port Hub", Computing, InStock, 18, 25, 259.00, 124.00, 276, &[
            ("CMP-329-TB4", "Thunderbolt 4 / 96W Host", 259.00, 24),
            ("CMP-329-TB5", "Thunderbolt 5 / 140W Host", 349.00, 11),
            ("CMP-329-PRO", "TB4 + 2TB NVMe Slot", 319.00, 9),
        ]),
        prod("AUD-128", "StageMini Bluetooth Speaker", Audio, Paused, 25, 0, 149.00, 62.00, 355, &[
            ("AUD-128-CHR", "Charcoal / IP67", 149.00, 31),
            ("AUD-128-CBL", "Cobalt Blue / IP67", 149.00, 19),
            ("AUD-128-TER", "Terracotta / IP67", 149.00, 12),
        ]),
        prod("ACC-433", "Braided USB-C 240W Cable 2m", Accessories, InStock, 60, 100, 29.00, 7.50, 1480, &[
            ("ACC-433-BLK", "Graphite / 2m", 29.00, 140),
            ("ACC-433-WHT", "Chalk / 2m", 29.00, 115),
            ("ACC-433-NVY", "Navy / 3m", 39.00, 68),
        ]),
        prod("SHM-537", "EchoLock Smart Deadbolt", SmartHome, Paused, 15, 0, 229.00, 112.00, 142, &[
            ("SHM-537-NKL", "Satin Nickel / Keypad", 229.00, 16),
            ("SHM-537-BLK", "Matte Black / Fingerprint", 259.00, 11),
            ("SHM-537-BRZ", "Oil-Rubbed Bronze / Matter", 269.00, 7),
        ]),
        prod("WRB-225", "FlexBand Alpine Strap Pack", Wearables, InStock, 40, 0, 59.00, 16.00, 610, &[
            ("WRB-225-TRL", "Trail Loop / M-L", 59.00, 55),
            ("WRB-225-OCN", "Ocean Band / One Size", 59.00, 42),
            ("WRB-225-ALP", "Alpine Orange / M", 69.00, 28),
        ]),
        prod("CMP-341", "StudioView 4K Webcam", Computing, InStock, 20, 15, 199.00, 88.00, 392, &[
            ("CMP-341-STD", "4K 30fps / Privacy Shutter", 199.00, 29),
            ("CMP-341-PRO", "4K 60fps / Gimbal Mount", 249.00, 18),
            ("CMP-341-KIT", "Creator Kit w/ Ring Light", 279.00, 11),
        ]),
    ]
}

fn render_product_cell(r: &InventoryProductRow, is_zh: bool, cx: &UiCtx) -> El {
    let t = cx.theme();
    let accent = Color::srgb(r.category.accent_hex());
    let mut name_style = t.font_base();
    name_style.weight = 600.0;
    let mut badge_style = t.font_sm();
    badge_style.size = 11.0;
    badge_style.weight = 600.0;
    let badge = el()
        .size(34.0, 34.0)
        .radius(t.border_radius_sm)
        .shrink_by(0.0)
        .fill(accent.alpha(if t.dark { 0.28 } else { 0.12 }))
        .border(1.0, accent.alpha(if t.dark { 0.58 } else { 0.34 }))
        .center()
        .child(
            text(r.category.badge_code())
                .font(badge_style)
                .color(if t.dark { Color::WHITE.alpha(0.92) } else { accent }),
        );
    let sub = if is_zh {
        format!("{} · {} · {} 规格", r.category.label(true), r.sku, r.variants.len())
    } else {
        format!("{} · {} · {} vars", r.category.label(false), r.sku, r.variants.len())
    };
    row()
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .center_y()
        .gap(9.0)
        .child(badge)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(1.0)
                .child(text(r.name.clone()).font(name_style).color(t.color_text).truncate())
                .child(text(sub).font(t.font_sm()).color(t.color_text_secondary).truncate()),
        )
}

fn render_status_pill(status: InventoryStatus, is_zh: bool, cx: &UiCtx) -> El {
    let t = cx.theme();
    let (dot_color, tag_color) = match status {
        InventoryStatus::InStock => (t.success.base, TagColor::Success),
        InventoryStatus::Paused => (t.warning.base, TagColor::Warning),
        InventoryStatus::OutOfStock => (t.error.base, TagColor::Error),
    };
    row()
        .center_y()
        .gap(5.0)
        .child(el().size(6.0, 6.0).radius(3.0).fill(dot_color).shrink_by(0.0))
        .child(Tag::new(status.label(is_zh)).color(tag_color).build(cx))
}

fn render_detail_panel(r: &InventoryProductRow, is_zh: bool, base_cx: &UiCtx) -> El {
    let det_cx = base_cx.with_scope(&format!("ddg-inv-det-{}", r.sku));
    let t = det_cx.theme();
    let accent = Color::srgb(r.category.accent_hex());
    let sku_boost = r.sku.clone();
    let low_color = t.error.base;
    let warn_color = t.warning.base;
    let ok_color = t.success.base;

    let variant_cols = vec![
        GridColumn::text("vsku", if is_zh { "规格 SKU" } else { "Variant SKU" }, |v: &InventoryVariantRow| v.sku.clone())
            .width(144.0)
            .editable(false)
            .enable_cell_change_flash(false),
        GridColumn::text("opt", if is_zh { "规格 / 配色" } else { "Spec / Option" }, |v: &InventoryVariantRow| v.option_label.clone())
            .width(240.0)
            .flex(1.0)
            .editable(false)
            .enable_cell_change_flash(false),
        GridColumn::new("price", if is_zh { "单价" } else { "Price" })
            .width(112.0)
            .numeric(true)
            .align(GridAlign::Right)
            .editable(false)
            .numeric_value(|v: &InventoryVariantRow, _| Some(v.price))
            .cell_text(|v: &InventoryVariantRow, _| format_usd(v.price, false, true))
            .enable_cell_change_flash(false),
        GridColumn::new("stock", if is_zh { "可用库存" } else { "Stock" })
            .width(120.0)
            .numeric(true)
            .align(GridAlign::Right)
            .editable(false)
            .numeric_value(|v: &InventoryVariantRow, _| Some(v.stock as f64))
            .cell_text(|v: &InventoryVariantRow, _| v.stock.to_string())
            .enable_cell_change_flash(false),
        GridColumn::new("status", if is_zh { "状态" } else { "Status" })
            .width(124.0)
            .editable(false)
            .enable_cell_change_flash(false)
            .cell_text(|v: &InventoryVariantRow, _| {
                if v.stock == 0 { "Out of Stock".to_owned() } else if v.stock <= 10 { "Low Stock".to_owned() } else { "In Stock".to_owned() }
            })
            .render(move |v: &InventoryVariantRow, _, ccx| {
                let (label, color) = if v.stock == 0 {
                    (if is_zh { "缺货" } else { "Out of Stock" }, TagColor::Error)
                } else if v.stock <= 10 {
                    (if is_zh { "低库存" } else { "Low Stock" }, TagColor::Warning)
                } else {
                    (if is_zh { "现货" } else { "In Stock" }, TagColor::Success)
                };
                Tag::new(label).color(color).build(ccx)
            }),
    ];

    let sub_h = 32.0 + (r.variants.len() as f32) * 30.0;
    let sub_grid = VirtualDataGrid::new(
        format!("ddg-inv-det-grid-{}", r.sku),
        variant_cols,
        GridRows::from(r.variants.clone()),
        |v: &InventoryVariantRow| v.sku.clone(),
    )
    .height(sub_h)
    .row_height(30.0)
    .header_height(30.0)
    .show_footer(false)
    .show_scroll_bar(false)
    .selectable(false)
    .striped(true)
    .bordered(true)
    .cell_style(move |v: &InventoryVariantRow, _, col| {
        if col != "stock" {
            return None;
        }
        if v.stock == 0 {
            Some(GridCellStyle::fg(low_color).bold(true))
        } else if v.stock <= 10 {
            Some(GridCellStyle::fg(warn_color).bold(true))
        } else {
            Some(GridCellStyle::fg(ok_color))
        }
    })
    .build(&det_cx);

    let header = row()
        .w_full()
        .h(26.0)
        .center_y()
        .justify_between()
        .gap(8.0)
        .child(
            row()
                .center_y()
                .gap(8.0)
                .min_w(0.0)
                .child(
                    text(if is_zh {
                        format!("{} — {} 个 SKU 规格", r.name, r.variants.len())
                    } else {
                        format!("{} — {} SKU Variants", r.name, r.variants.len())
                    })
                    .font(t.font_strong())
                    .color(t.color_text)
                    .truncate(),
                )
                .child(
                    Tag::new(if is_zh {
                        format!("毛利率 {:.1}%", r.margin_pct())
                    } else {
                        format!("Margin {:.1}%", r.margin_pct())
                    })
                    .color(TagColor::Preset(PresetColor::Blue))
                    .build(&det_cx),
                ),
        )
        .child(
            Button::new(if is_zh { "全部规格 +10" } else { "+10 All Variants" })
                .key(format!("ddg-inv-det-boost-{}", r.sku))
                .wave(false)
                .size(ComponentSize::Small)
                .on_press(move |st: &mut GalleryState| {
                    if let Some(msg) = st.desktop.inventory.boost_variants_by_sku(&sku_boost, 10, is_zh) {
                        st.feedback.message.success(msg);
                    }
                })
                .build(&det_cx),
        );

    row()
        .key(format!("ddg-inv-det-panel-{}", r.sku))
        .w_full()
        .h_full()
        .fill(t.color_fill_tertiary)
        .child(el().w(3.0).h_full().fill(accent).shrink_by(0.0))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .px(16.0)
                .py(10.0)
                .gap(8.0)
                .child(header)
                .child(sub_grid),
        )
}

/// Builds the full AG Grid-parity Inventory Management showcase demo.
pub fn build_inventory_demo(s: &GalleryState, cx: &UiCtx, is_zh: bool) -> El {
    let theme = cx.theme();
    let inv = &s.desktop.inventory;
    let tab = inv.status_tab.clone();
    let tab_active = tab != "all";
    let proj_version = hash_proj_version(inv.version, &inv.status_tab, &inv.search.text);

    let total_count = inv.rows.len();
    let in_stock_count = inv.rows.iter().filter(|r| r.status == InventoryStatus::InStock).count();
    let paused_count = inv.rows.iter().filter(|r| r.status == InventoryStatus::Paused).count();
    let oos_count = inv.rows.iter().filter(|r| r.status == InventoryStatus::OutOfStock).count();
    let low_stock_alerts = inv.rows.iter().filter(|r| r.stock <= r.reorder_level).count();
    let total_stock_value: f64 = inv.rows.iter().map(|r| (r.stock as f64) * r.price).sum();
    let total_est_profit: f64 = inv.rows.iter().map(InventoryProductRow::est_profit).sum();

    let dark = theme.dark;
    let err_bg = theme.error.bg.alpha(if dark { 0.45 } else { 0.85 });
    let err_fg = theme.error.base;
    let warn_bg = theme.warning.bg.alpha(if dark { 0.42 } else { 0.85 });
    let warn_fg = theme.warning.base;
    let incoming_fg = theme.primary.base;
    let profit_pos_fg = if dark { Color::srgb(0x4ADE80) } else { Color::srgb(0x16A34A) };

    let columns = vec![
        GridColumn::new("product", if is_zh { "商品 / 类别 / SKU" } else { "Product" })
            .width(300.0)
            .min_width(240.0)
            .max_width(420.0)
            .flex(1.4)
            .sortable(true)
            .sorter(|a: &InventoryProductRow, b: &InventoryProductRow| a.name.cmp(&b.name))
            .editable(false)
            .enable_cell_change_flash(false)
            .cell_text(|r: &InventoryProductRow, _| format!("{} {}", r.name, r.sku))
            .render(move |r: &InventoryProductRow, _, cell_cx| render_product_cell(r, is_zh, cell_cx)),
        GridColumn::new("status", if is_zh { "状态" } else { "Status" })
            .width(124.0)
            .sortable(true)
            .rich_select([
                GridEditorOption::new("In Stock", "In Stock"),
                GridEditorOption::new("Paused", "Paused"),
                GridEditorOption::new("Out of Stock", "Out of Stock"),
            ])
            .enable_cell_change_flash(false)
            .cell_text(|r: &InventoryProductRow, _| r.status.key().to_owned())
            .render(move |r: &InventoryProductRow, _, cell_cx| render_status_pill(r.status, is_zh, cell_cx)),
        GridColumn::new("stock", if is_zh { "库存" } else { "Stock" })
            .width(104.0)
            .numeric(true)
            .align(GridAlign::Right)
            .sortable(true)
            .editor(GridCellEditorKind::Number)
            .number_editor(Some(0.0), Some(10_000.0), 5.0, Some(0))
            .numeric_value(|r: &InventoryProductRow, _| Some(r.stock as f64))
            .sorter(|a: &InventoryProductRow, b: &InventoryProductRow| a.stock.cmp(&b.stock))
            .cell_text(|r: &InventoryProductRow, _| format_grouped_int(r.stock as u64))
            .enable_cell_change_flash(false),
        GridColumn::new("incoming", if is_zh { "在途" } else { "Incoming" })
            .width(110.0)
            .numeric(true)
            .align(GridAlign::Right)
            .sortable(true)
            .editor(GridCellEditorKind::Number)
            .number_editor(Some(0.0), Some(5_000.0), 10.0, Some(0))
            .numeric_value(|r: &InventoryProductRow, _| Some(r.incoming as f64))
            .sorter(|a: &InventoryProductRow, b: &InventoryProductRow| a.incoming.cmp(&b.incoming))
            .cell_text(|r: &InventoryProductRow, _| {
                if r.incoming > 0 { format!("+{}", r.incoming) } else { "—".to_owned() }
            })
            .enable_cell_change_flash(false),
        GridColumn::new("price", if is_zh { "售价" } else { "Price" })
            .width(108.0)
            .numeric(true)
            .align(GridAlign::Right)
            .sortable(true)
            .editor(GridCellEditorKind::Number)
            .number_editor(Some(1.0), Some(9_999.0), 5.0, Some(2))
            .numeric_value(|r: &InventoryProductRow, _| Some(r.price))
            .sorter(|a: &InventoryProductRow, b: &InventoryProductRow| a.price.total_cmp(&b.price))
            .cell_text(|r: &InventoryProductRow, _| format_usd(r.price, false, true))
            .enable_cell_change_flash(false),
        GridColumn::new("sold", if is_zh { "已售" } else { "Sold" })
            .width(104.0)
            .numeric(true)
            .align(GridAlign::Right)
            .sortable(true)
            .editable(false)
            .numeric_value(|r: &InventoryProductRow, _| Some(r.sold as f64))
            .sorter(|a: &InventoryProductRow, b: &InventoryProductRow| a.sold.cmp(&b.sold))
            .cell_text(|r: &InventoryProductRow, _| format_grouped_int(r.sold as u64))
            .enable_cell_change_flash(false),
        GridColumn::new("profit", if is_zh { "预估利润" } else { "Est. Profit" })
            .width(128.0)
            .numeric(true)
            .align(GridAlign::Right)
            .sortable(true)
            .editable(false)
            .numeric_value(|r: &InventoryProductRow, _| Some(r.est_profit()))
            .sorter(|a: &InventoryProductRow, b: &InventoryProductRow| a.est_profit().total_cmp(&b.est_profit()))
            .cell_text(|r: &InventoryProductRow, _| format_usd(r.est_profit(), true, false))
            .enable_cell_change_flash(false),
        GridColumn::new("actions", if is_zh { "操作" } else { "Actions" })
            .width(168.0)
            .align(GridAlign::Center)
            .sortable(false)
            .editable(false)
            .enable_cell_change_flash(false)
            .cell_text(|r: &InventoryProductRow, _| r.sku.clone())
            .render(move |r: &InventoryProductRow, _, cell_cx| {
                let t = cell_cx.theme();
                let sku_re = r.sku.clone();
                let sku_tg = r.sku.clone();
                let sku_dl = r.sku.clone();
                let needs_restock = r.stock <= r.reorder_level || r.incoming > 0;
                let restock_btn = Button::new(if is_zh { "补货" } else { "Restock" })
                    .key(format!("ddg-inv-restock-{}", r.sku))
                    .wave(false)
                    .size(ComponentSize::Small)
                    .button_type(if needs_restock { ButtonType::Primary } else { ButtonType::Default })
                    .on_press(move |st: &mut GalleryState| {
                        if let Some(msg) = st.desktop.inventory.restock_by_sku(&sku_re, is_zh) {
                            st.feedback.message.success(msg);
                        }
                    })
                    .build(cell_cx);
                let toggle_icon = if r.status == InventoryStatus::Paused {
                    &icons::PLAY_CIRCLE
                } else {
                    &icons::PAUSE_CIRCLE
                };
                let toggle_btn = el()
                    .key(format!("ddg-inv-toggle-{}", r.sku))
                    .role("button")
                    .label(format!("Toggle {}", r.sku))
                    .size(26.0, 26.0)
                    .radius(t.border_radius_sm)
                    .center()
                    .hover_fill(t.color_bg_text_hover)
                    .cursor(Cursor::Pointer)
                    .on_press(move |st: &mut GalleryState| {
                        if let Some(msg) = st.desktop.inventory.toggle_pause_by_sku(&sku_tg, is_zh) {
                            st.feedback.message.info(msg);
                        }
                    })
                    .child(AntIcon::new(toggle_icon).size(14.0).color(t.color_text_secondary).build(cell_cx));
                let del_btn = el()
                    .key(format!("ddg-inv-del-{}", r.sku))
                    .role("button")
                    .label(format!("Delete {}", r.sku))
                    .size(26.0, 26.0)
                    .radius(t.border_radius_sm)
                    .center()
                    .hover_fill(t.error.bg)
                    .cursor(Cursor::Pointer)
                    .on_press(move |st: &mut GalleryState| {
                        if let Some(msg) = st.desktop.inventory.delete_by_sku(&sku_dl, is_zh) {
                            st.feedback.message.warning(msg);
                        }
                    })
                    .child(AntIcon::new(&icons::DELETE).size(14.0).color(t.error.base).build(cell_cx));
                row()
                    .w_full()
                    .justify_center()
                    .center_y()
                    .gap(4.0)
                    .child(restock_btn)
                    .child(toggle_btn)
                    .child(del_btn)
            }),
    ];

    let grid = super::data_grid_doc::wire_gallery_export(
        VirtualDataGrid::new(
            "ddg-inv-grid",
            columns,
            GridRows::from(Rc::clone(&inv.rows)),
            |r: &InventoryProductRow| r.sku.clone(),
        ),
        "ddg-inv-grid",
        is_zh,
    )
    .rows_version(proj_version)
    .quick_filter(inv.search.text.clone())
    .get_quick_filter_text(|r: &InventoryProductRow, _| {
        let mut s = format!("{} {} {} {}", r.name, r.sku, r.category.label(false), r.status.key());
        for v in &r.variants {
            s.push(' ');
            s.push_str(&v.sku);
            s.push(' ');
            s.push_str(&v.option_label);
        }
        s
    })
    .is_external_filter_present(move || tab_active)
    .does_external_filter_pass(move |r: &InventoryProductRow, _| !tab_active || r.status.tab_key() == tab)
    .is_row_master(|r: &InventoryProductRow, _| !r.variants.is_empty())
    .get_detail_row_height(|r: &InventoryProductRow, _| 90.0 + (r.variants.len() as f32) * 30.0)
    .detail_render(move |r: &InventoryProductRow, _, base_cx| render_detail_panel(r, is_zh, base_cx))
    .cell_style(move |r: &InventoryProductRow, _, col| match col {
        "stock" if r.stock == 0 => Some(GridCellStyle { bg: Some(err_bg), fg: Some(err_fg), bold: Some(true) }),
        "stock" if r.stock <= r.reorder_level => Some(GridCellStyle { bg: Some(warn_bg), fg: Some(warn_fg), bold: Some(true) }),
        "incoming" if r.incoming > 0 => Some(GridCellStyle::fg(incoming_fg).bold(true)),
        "profit" => Some(GridCellStyle::fg(if r.est_profit() >= 0.0 { profit_pos_fg } else { err_fg }).bold(true)),
        _ => None,
    })
    .height(520.0)
    .row_height(50.0)
    .header_height(38.0)
    .striped(true)
    .cell_selection(true)
    .undo_redo_cell_editing(true)
    .toolbar([
        GridToolbarItem::columns(),
        GridToolbarItem::filters(),
        GridToolbarItem::separator(),
        GridToolbarItem::undo(),
        GridToolbarItem::redo(),
    ])
    .on_cell_change::<GalleryState>(|st, orig_idx, col_id, val, _| {
        st.desktop.inventory.apply_cell_edit(orig_idx, col_id, val);
    })
    .build(cx);

    let tabs = Segmented::new(
        "ddg-inv-status-seg",
        vec![
            SegmentedOption::new("all", if is_zh { format!("全部 ({total_count})") } else { format!("All ({total_count})") }),
            SegmentedOption::new("in_stock", if is_zh { format!("现货 ({in_stock_count})") } else { format!("In Stock ({in_stock_count})") }),
            SegmentedOption::new("paused", if is_zh { format!("已暂停 ({paused_count})") } else { format!("Paused ({paused_count})") }),
            SegmentedOption::new("out_of_stock", if is_zh { format!("缺货 ({oos_count})") } else { format!("Out of Stock ({oos_count})") }),
        ],
        inv.status_tab.as_str(),
    )
    .size(ComponentSize::Small)
    .on_change(|st: &mut GalleryState, val, tx| {
        st.desktop.inventory.status_tab = val.to_owned();
        tx.scroll_to_instant_f64("ddg-inv-grid-viewport", 0.0, 0.0);
    })
    .build(cx);

    let search_input = Input::new("ddg-inv-search", &inv.search)
        .width(196.0)
        .size(ComponentSize::Small)
        .placeholder(if is_zh { "搜索商品名 / SKU / 规格…" } else { "Search product, SKU, variant…" })
        .prefix_icon(&icons::SEARCH)
        .allow_clear(true)
        .on_edit(|st: &mut GalleryState| &mut st.desktop.inventory.search)
        .build(cx);

    let controls = row()
        .w_full()
        .flex_wrap()
        .gap(8.0)
        .center_y()
        .child(tabs)
        .child(search_input)
        .child(
            Tag::new(if is_zh {
                format!("库存货值 {}", format_usd(total_stock_value, false, false))
            } else {
                format!("Value {}", format_usd(total_stock_value, false, false))
            })
            .color(TagColor::Preset(PresetColor::Blue))
            .build(cx),
        )
        .child(
            Tag::new(if is_zh {
                format!("低库存预警 {low_stock_alerts}")
            } else {
                format!("Low Stock {low_stock_alerts}")
            })
            .color(if low_stock_alerts > 0 { TagColor::Error } else { TagColor::Success })
            .build(cx),
        )
        .child(
            Tag::new(if is_zh {
                format!("总利润 {}", format_usd(total_est_profit, true, false))
            } else {
                format!("Profit {}", format_usd(total_est_profit, true, false))
            })
            .color(TagColor::Success)
            .build(cx),
        )
        .child(
            Button::new(if is_zh { "重置" } else { "Reset" })
                .key("ddg-inv-reset-btn")
                .wave(false)
                .size(ComponentSize::Small)
                .icon(&icons::RELOAD)
                .on_press_tx(|st: &mut GalleryState, tx| {
                    st.desktop.inventory.reset();
                    tx.scroll_to_instant_f64("ddg-inv-grid-viewport", 0.0, 0.0);
                })
                .build(cx),
        );

    let footer = if !inv.last_event.is_empty() {
        inv.last_event.clone()
    } else if is_zh {
        "点击任意商品行左侧「+」展开嵌套 SKU 规格子表（Master-Detail）；双击库存/在途/售价/状态即可行内编辑，实时更新低库存预警高亮与预估利润；点击「补货」可将入库在途数量一键转入现货。".to_owned()
    } else {
        "Click '+' on any product row to expand the nested SKU variants sub-grid (Master-Detail). Double-click Stock, Incoming, Price, or Status to edit inline with live low-stock highlighting and Est. Profit recalculation; click Restock to receive incoming units.".to_owned()
    };

    col()
        .w_full()
        .min_w(0.0)
        .gap(10.0)
        .child(controls)
        .child(grid)
        .child(
            text(footer)
                .key("ddg-inv-footer-hint")
                .font(theme.font_sm())
                .color(theme.color_text_secondary)
                .wrap(),
        )
}
