//! AG Grid-inspired HR Management / Org Hierarchy showcase demo (`ddg-hr-org`).
//!
//! Features 4-level Tree Data (`tree_data_path`), left/right pinned columns, custom employee
//! avatar + title cells, department tag pills, country/office badges, RichSelect / Date / Number
//! inline editors, external department filtering with `IncludeAncestors`, and contact actions.
//! Strictly maintains 0-FPS idle (no background timers or wave overlays).

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use antd_rune::desktop::{
    GridAlign, GridCellEditorKind, GridColumn, GridEditorOption, GridFilterOption, GridPin,
    GridRows, GridToolbarItem, GridTreeFilterMode, VirtualDataGrid,
};
use antd_rune::icons::{self, AntIcon};
use antd_rune::prelude::*;
use rune::{Color, Cursor, El, TextEdit, col, el, row, text};

use crate::state::GalleryState;

/// Organizational department for each employee.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HrDepartment {
    Executive,
    Engineering,
    Product,
    Design,
    Legal,
    Support,
}

impl HrDepartment {
    pub const ALL: [Self; 6] = [
        Self::Executive,
        Self::Engineering,
        Self::Product,
        Self::Design,
        Self::Legal,
        Self::Support,
    ];

    pub const fn key(self) -> &'static str {
        match self {
            Self::Executive => "Executive",
            Self::Engineering => "Engineering",
            Self::Product => "Product",
            Self::Design => "Design",
            Self::Legal => "Legal",
            Self::Support => "Support",
        }
    }

    pub const fn label(self, is_zh: bool) -> &'static str {
        match (self, is_zh) {
            (Self::Executive, true) => "高管层",
            (Self::Engineering, true) => "研发工程",
            (Self::Product, true) => "产品管理",
            (Self::Design, true) => "体验设计",
            (Self::Legal, true) => "法务合规",
            (Self::Support, true) => "客户支持",
            (d, false) => d.key(),
        }
    }

    pub fn from_value(v: &str) -> Option<Self> {
        let s = v.trim();
        Self::ALL.into_iter().find(|d| d.key().eq_ignore_ascii_case(s))
    }

    const fn tag_color(self) -> TagColor {
        match self {
            Self::Executive => TagColor::Preset(PresetColor::Purple),
            Self::Engineering => TagColor::Preset(PresetColor::Blue),
            Self::Product => TagColor::Preset(PresetColor::Cyan),
            Self::Design => TagColor::Preset(PresetColor::Magenta),
            Self::Legal => TagColor::Preset(PresetColor::Gold),
            Self::Support => TagColor::Preset(PresetColor::Green),
        }
    }

    const fn accent_hex(self) -> u32 {
        match self {
            Self::Executive => 0x722ED1,
            Self::Engineering => 0x1677FF,
            Self::Product => 0x13C2C2,
            Self::Design => 0xEB2F96,
            Self::Legal => 0xFAAD14,
            Self::Support => 0x52C41A,
        }
    }
}

/// Employment contract classification.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HrEmploymentType {
    Permanent,
    Contract,
}

impl HrEmploymentType {
    pub const fn key(self) -> &'static str {
        match self {
            Self::Permanent => "Permanent",
            Self::Contract => "Contract",
        }
    }

    pub const fn label(self, is_zh: bool) -> &'static str {
        match (self, is_zh) {
            (Self::Permanent, true) => "全职正式",
            (Self::Contract, true) => "合同顾问",
            (t, false) => t.key(),
        }
    }

    pub fn from_value(v: &str) -> Option<Self> {
        match v.trim().to_ascii_lowercase().as_str() {
            "permanent" => Some(Self::Permanent),
            "contract" => Some(Self::Contract),
            _ => None,
        }
    }
}

/// Payroll disbursement method.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HrPaymentMethod {
    BankTransfer,
    Check,
    Cash,
}

impl HrPaymentMethod {
    pub const fn key(self) -> &'static str {
        match self {
            Self::BankTransfer => "Bank Transfer",
            Self::Check => "Check",
            Self::Cash => "Cash",
        }
    }

    pub const fn label(self, is_zh: bool) -> &'static str {
        match (self, is_zh) {
            (Self::BankTransfer, true) => "银行转账",
            (Self::Check, true) => "支票发放",
            (Self::Cash, true) => "现金发放",
            (m, false) => m.key(),
        }
    }

    pub fn from_value(v: &str) -> Option<Self> {
        match v.trim().to_ascii_lowercase().as_str() {
            "bank transfer" => Some(Self::BankTransfer),
            "check" => Some(Self::Check),
            "cash" => Some(Self::Cash),
            _ => None,
        }
    }
}

/// Payroll cycle status.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HrPaymentStatus {
    Paid,
    Pending,
}

impl HrPaymentStatus {
    pub const fn key(self) -> &'static str {
        match self {
            Self::Paid => "Paid",
            Self::Pending => "Pending",
        }
    }

    pub const fn label(self, is_zh: bool) -> &'static str {
        match (self, is_zh) {
            (Self::Paid, true) => "已发薪",
            (Self::Pending, true) => "待发放",
            (s, false) => s.key(),
        }
    }

    pub fn from_value(v: &str) -> Option<Self> {
        match v.trim().to_ascii_lowercase().as_str() {
            "paid" => Some(Self::Paid),
            "pending" => Some(Self::Pending),
            _ => None,
        }
    }
}

/// Single employee record in the org hierarchy.
#[derive(Clone, Debug)]
pub struct HrEmployeeRow {
    pub id: String,
    pub org_hierarchy: Vec<String>,
    pub name: String,
    pub initials: &'static str,
    pub job_title: String,
    pub department: HrDepartment,
    pub employment_type: HrEmploymentType,
    pub country_code: &'static str,
    pub location: String,
    pub join_date: String,
    pub monthly_salary: f64,
    pub payment_method: HrPaymentMethod,
    pub payment_status: HrPaymentStatus,
    pub email: String,
}

/// Instance-isolated state for the HR Org Hierarchy demo.
#[derive(Clone, Debug)]
pub struct HrOrgState {
    pub rows: Rc<Vec<HrEmployeeRow>>,
    pub version: u64,
    pub dept_filter: String,
    pub search: TextEdit,
    pub last_contact: String,
}

impl Default for HrOrgState {
    fn default() -> Self {
        Self::new()
    }
}

impl HrOrgState {
    pub fn new() -> Self {
        Self {
            rows: Rc::new(build_org_rows()),
            version: 1,
            dept_filter: "all".to_owned(),
            search: TextEdit::new(""),
            last_contact: String::new(),
        }
    }

    pub fn reset(&mut self) {
        self.rows = Rc::new(build_org_rows());
        self.version = self.version.wrapping_add(1);
        self.dept_filter = "all".to_owned();
        self.search = TextEdit::new("");
        self.last_contact.clear();
    }

    pub fn apply_cell_edit(&mut self, orig_idx: usize, col_id: &str, val: &str) -> bool {
        let mut next = (*self.rows).clone();
        let Some(row) = next.get_mut(orig_idx) else { return false };
        let changed = match col_id {
            "department" => HrDepartment::from_value(val).is_some_and(|d| {
                let diff = row.department != d;
                row.department = d;
                diff
            }),
            "employment_type" => HrEmploymentType::from_value(val).is_some_and(|t| {
                let diff = row.employment_type != t;
                row.employment_type = t;
                diff
            }),
            "location" => {
                let trimmed = val.trim();
                if trimmed.is_empty() || row.location == trimmed {
                    false
                } else {
                    if let Some(code) = office_country_code(trimmed) {
                        row.country_code = code;
                    }
                    row.location = trimmed.to_owned();
                    true
                }
            }
            "join_date" => {
                let trimmed = val.trim();
                if trimmed.is_empty() || row.join_date == trimmed {
                    false
                } else {
                    row.join_date = trimmed.to_owned();
                    true
                }
            }
            "salary" => parse_currency(val).is_some_and(|n| {
                let clamped = n.clamp(2_000.0, 50_000.0).round();
                let diff = (row.monthly_salary - clamped).abs() >= 0.5;
                row.monthly_salary = clamped;
                diff
            }),
            "payment_method" => HrPaymentMethod::from_value(val).is_some_and(|m| {
                let diff = row.payment_method != m;
                row.payment_method = m;
                diff
            }),
            "payment_status" => HrPaymentStatus::from_value(val).is_some_and(|s| {
                let diff = row.payment_status != s;
                row.payment_status = s;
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

    pub fn record_contact(&mut self, emp_id: &str, channel: &str, is_zh: bool) -> String {
        let emp = self.rows.iter().find(|r| r.id == emp_id);
        let msg = match (emp, is_zh) {
            (Some(r), true) if channel == "mail" => format!("已准备发送邮件给 {}（{}）", r.name, r.email),
            (Some(r), false) if channel == "mail" => format!("Drafted email to {} ({})", r.name, r.email),
            (Some(r), true) => format!("已打开与 {}（{}）的即时消息", r.name, r.id),
            (Some(r), false) => format!("Opened direct message with {} ({})", r.name, r.id),
            (None, true) => format!("未找到员工 {emp_id}"),
            (None, false) => format!("Employee {emp_id} not found"),
        };
        self.last_contact = msg.clone();
        msg
    }
}

const OFFICES: [(&str, &str); 8] = [
    ("GB", "London, UK"),
    ("US", "San Francisco, US"),
    ("SE", "Stockholm, SE"),
    ("JP", "Tokyo, JP"),
    ("DE", "Berlin, DE"),
    ("FR", "Paris, FR"),
    ("SG", "Singapore, SG"),
    ("AU", "Sydney, AU"),
];

fn office_country_code(location: &str) -> Option<&'static str> {
    let lower = location.to_ascii_lowercase();
    OFFICES
        .iter()
        .find(|(_, label)| label.eq_ignore_ascii_case(location) || lower.contains(&label[..label.find(',').unwrap_or(label.len())].to_ascii_lowercase()))
        .map(|(code, _)| *code)
}

fn country_badge_color(code: &str) -> u32 {
    match code {
        "GB" => 0x1D4ED8,
        "US" => 0x0F766E,
        "SE" => 0x2563EB,
        "JP" => 0xDC2626,
        "DE" => 0xB45309,
        "FR" => 0x4F46E5,
        "SG" => 0xBE123C,
        "AU" => 0x047857,
        _ => 0x475569,
    }
}

fn parse_currency(raw: &str) -> Option<f64> {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
        .collect();
    cleaned.parse::<f64>().ok().filter(|v| v.is_finite())
}

fn format_usd_int(amount: f64) -> String {
    let neg = amount < 0.0;
    let n = amount.abs().round() as u64;
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3 + 2);
    if neg {
        out.push('-');
    }
    out.push('$');
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

fn dept_options() -> Vec<GridEditorOption> {
    HrDepartment::ALL.into_iter().map(|d| GridEditorOption::new(d.key(), d.key())).collect()
}

fn dept_filters() -> Vec<GridFilterOption> {
    HrDepartment::ALL.into_iter().map(|d| GridFilterOption::new(d.key(), d.key())).collect()
}

fn hash_proj_version(version: u64, dept: &str, search: &str) -> u64 {
    let mut h = DefaultHasher::new();
    version.hash(&mut h);
    dept.hash(&mut h);
    search.hash(&mut h);
    h.finish()
}

/// Builds the 24-employee 4-level organizational hierarchy (`CEO -> VP -> Manager -> IC`).
fn build_org_rows() -> Vec<HrEmployeeRow> {
    #[allow(clippy::too_many_arguments)]
    fn emp(
        id: &str,
        path: &[&str],
        name: &str,
        initials: &'static str,
        job_title: &str,
        department: HrDepartment,
        employment_type: HrEmploymentType,
        country_code: &'static str,
        location: &str,
        join_date: &str,
        monthly_salary: f64,
        payment_method: HrPaymentMethod,
        payment_status: HrPaymentStatus,
        email_user: &str,
    ) -> HrEmployeeRow {
        HrEmployeeRow {
            id: id.to_owned(),
            org_hierarchy: path.iter().map(|s| (*s).to_owned()).collect(),
            name: name.to_owned(),
            initials,
            job_title: job_title.to_owned(),
            department,
            employment_type,
            country_code,
            location: location.to_owned(),
            join_date: join_date.to_owned(),
            monthly_salary,
            payment_method,
            payment_status,
            email: format!("{email_user}@acmecorp.io"),
        }
    }

    use HrDepartment::{Design, Engineering, Executive, Legal, Product, Support};
    use HrEmploymentType::{Contract, Permanent};
    use HrPaymentMethod::{BankTransfer, Cash, Check};
    use HrPaymentStatus::{Paid, Pending};

    vec![
        // Level 0 — CEO
        emp("EMP-001", &["Eleanor Vance"], "Eleanor Vance", "EV", "Chief Executive Officer", Executive, Permanent, "GB", "London, UK", "2018-02-12", 28500.0, BankTransfer, Paid, "e.vance"),
        // Level 1 — 4 VPs
        emp("EMP-002", &["Eleanor Vance", "Marcus Chen"], "Marcus Chen", "MC", "VP of Engineering", Engineering, Permanent, "US", "San Francisco, US", "2019-04-01", 21800.0, BankTransfer, Paid, "m.chen"),
        emp("EMP-003", &["Eleanor Vance", "Sofia Lindqvist"], "Sofia Lindqvist", "SL", "VP of Product", Product, Permanent, "SE", "Stockholm, SE", "2019-09-16", 19600.0, BankTransfer, Paid, "s.lindqvist"),
        emp("EMP-004", &["Eleanor Vance", "Clara Moreau"], "Clara Moreau", "CM", "VP of Design", Design, Permanent, "FR", "Paris, FR", "2020-01-20", 18400.0, BankTransfer, Paid, "c.moreau"),
        emp("EMP-005", &["Eleanor Vance", "David Takahashi"], "David Takahashi", "DT", "General Counsel & Support", Legal, Permanent, "JP", "Tokyo, JP", "2019-06-10", 20200.0, BankTransfer, Paid, "d.takahashi"),
        // Level 2 — 8 Directors / Managers
        emp("EMP-006", &["Eleanor Vance", "Marcus Chen", "Priya Patel"], "Priya Patel", "PP", "Engineering Manager, Core", Engineering, Permanent, "GB", "London, UK", "2020-05-11", 15400.0, BankTransfer, Paid, "p.patel"),
        emp("EMP-007", &["Eleanor Vance", "Marcus Chen", "Lucas Weber"], "Lucas Weber", "LW", "Engineering Manager, GPU", Engineering, Permanent, "DE", "Berlin, DE", "2021-03-08", 16200.0, BankTransfer, Pending, "l.weber"),
        emp("EMP-008", &["Eleanor Vance", "Sofia Lindqvist", "Hannah Brooks"], "Hannah Brooks", "HB", "Director of Product", Product, Permanent, "US", "San Francisco, US", "2020-11-02", 16800.0, BankTransfer, Paid, "h.brooks"),
        emp("EMP-009", &["Eleanor Vance", "Sofia Lindqvist", "Mateo Alvarez"], "Mateo Alvarez", "MA", "Product Analytics Lead", Product, Permanent, "SG", "Singapore, SG", "2022-01-17", 13600.0, BankTransfer, Paid, "m.alvarez"),
        emp("EMP-010", &["Eleanor Vance", "Clara Moreau", "Mei-Ling Zhou"], "Mei-Ling Zhou", "MZ", "Design Systems Lead", Design, Permanent, "SG", "Singapore, SG", "2021-07-05", 14200.0, BankTransfer, Paid, "m.zhou"),
        emp("EMP-011", &["Eleanor Vance", "Clara Moreau", "Jonas Berg"], "Jonas Berg", "JB", "Brand & Motion Lead", Design, Contract, "SE", "Stockholm, SE", "2022-08-22", 12100.0, Check, Pending, "j.berg"),
        emp("EMP-012", &["Eleanor Vance", "David Takahashi", "Rachel Kim"], "Rachel Kim", "RK", "Senior Corporate Counsel", Legal, Permanent, "US", "San Francisco, US", "2020-08-14", 15900.0, BankTransfer, Paid, "r.kim"),
        emp("EMP-013", &["Eleanor Vance", "David Takahashi", "Oliver Wright"], "Oliver Wright", "OW", "Customer Support Manager", Support, Permanent, "AU", "Sydney, AU", "2021-02-01", 11800.0, BankTransfer, Paid, "o.wright"),
        // Level 3 — 11 Individual Contributors
        emp("EMP-014", &["Eleanor Vance", "Marcus Chen", "Priya Patel", "Noah Anderson"], "Noah Anderson", "NA", "Staff Rust Engineer", Engineering, Permanent, "GB", "London, UK", "2022-04-18", 13900.0, BankTransfer, Paid, "n.anderson"),
        emp("EMP-015", &["Eleanor Vance", "Marcus Chen", "Priya Patel", "Amina Hassan"], "Amina Hassan", "AH", "Senior Systems Engineer", Engineering, Permanent, "DE", "Berlin, DE", "2023-01-09", 11400.0, BankTransfer, Paid, "a.hassan"),
        emp("EMP-016", &["Eleanor Vance", "Marcus Chen", "Lucas Weber", "Kenji Sato"], "Kenji Sato", "KS", "Graphics Shader Engineer", Engineering, Permanent, "JP", "Tokyo, JP", "2022-10-03", 12900.0, BankTransfer, Paid, "k.sato"),
        emp("EMP-017", &["Eleanor Vance", "Marcus Chen", "Lucas Weber", "Elena Rossi"], "Elena Rossi", "ER", "Performance Engineer", Engineering, Contract, "FR", "Paris, FR", "2024-02-19", 10600.0, Check, Pending, "e.rossi"),
        emp("EMP-018", &["Eleanor Vance", "Sofia Lindqvist", "Hannah Brooks", "Liam O'Connor"], "Liam O'Connor", "LO", "Senior Product Manager", Product, Permanent, "GB", "London, UK", "2022-06-27", 12400.0, BankTransfer, Paid, "l.oconnor"),
        emp("EMP-019", &["Eleanor Vance", "Sofia Lindqvist", "Mateo Alvarez", "Zoe Zhang"], "Zoe Zhang", "ZZ", "Staff Data Analyst", Product, Permanent, "SG", "Singapore, SG", "2023-05-15", 10200.0, BankTransfer, Pending, "z.zhang"),
        emp("EMP-020", &["Eleanor Vance", "Clara Moreau", "Mei-Ling Zhou", "Chloe Martin"], "Chloe Martin", "CM", "Principal UI Designer", Design, Permanent, "FR", "Paris, FR", "2022-03-14", 11900.0, BankTransfer, Paid, "c.martin"),
        emp("EMP-021", &["Eleanor Vance", "Clara Moreau", "Mei-Ling Zhou", "Ethan Park"], "Ethan Park", "EP", "Interaction Prototyper", Design, Contract, "US", "San Francisco, US", "2024-06-03", 9800.0, Cash, Pending, "e.park"),
        emp("EMP-022", &["Eleanor Vance", "Clara Moreau", "Jonas Berg", "Freja Holm"], "Freja Holm", "FH", "Motion Designer", Design, Permanent, "SE", "Stockholm, SE", "2023-09-11", 9400.0, BankTransfer, Paid, "f.holm"),
        emp("EMP-023", &["Eleanor Vance", "David Takahashi", "Rachel Kim", "Samuel Grant"], "Samuel Grant", "SG", "Privacy & Compliance Counsel", Legal, Permanent, "GB", "London, UK", "2023-02-20", 12700.0, BankTransfer, Paid, "s.grant"),
        emp("EMP-024", &["Eleanor Vance", "David Takahashi", "Oliver Wright", "Mia Bennett"], "Mia Bennett", "MB", "Enterprise Support Lead", Support, Permanent, "AU", "Sydney, AU", "2023-11-06", 8600.0, BankTransfer, Paid, "m.bennett"),
    ]
}

fn render_employee_cell(r: &HrEmployeeRow, cx: &UiCtx) -> El {
    let t = cx.theme();
    let depth = r.org_hierarchy.len().saturating_sub(1);
    let accent = Color::srgb(r.department.accent_hex());
    let mut name_style = t.font_base();
    name_style.weight = 600.0;
    let mut initials_style = t.font_sm();
    initials_style.size = 11.0;
    initials_style.weight = 600.0;
    let avatar = el()
        .size(30.0, 30.0)
        .radius(15.0)
        .shrink_by(0.0)
        .fill(accent.alpha(if t.dark { 0.28 } else { 0.14 }))
        .border(1.0, accent.alpha(if t.dark { 0.60 } else { 0.36 }))
        .center()
        .child(
            text(r.initials)
                .font(initials_style)
                .color(if t.dark { Color::WHITE.alpha(0.92) } else { accent }),
        );
    let mut cell = row().grow(1.0).min_w(0.0).h_full().center_y().gap(8.0);
    if depth > 0 {
        cell = cell.child(
            el()
                .w(2.0)
                .h(22.0)
                .radius(1.0)
                .shrink_by(0.0)
                .fill(accent.alpha(if t.dark { 0.42 } else { 0.28 })),
        );
    }
    cell.child(avatar).child(
        col()
            .grow(1.0)
            .min_w(0.0)
            .gap(1.0)
            .child(text(r.name.clone()).font(name_style).color(t.color_text).truncate())
            .child(text(r.job_title.clone()).font(t.font_sm()).color(t.color_text_secondary).truncate()),
    )
}

fn render_location_cell(r: &HrEmployeeRow, cx: &UiCtx) -> El {
    let t = cx.theme();
    let badge_color = Color::srgb(country_badge_color(r.country_code));
    let mut code_style = t.font_sm();
    code_style.size = 10.0;
    code_style.weight = 600.0;
    let badge = el()
        .h(18.0)
        .px(5.0)
        .radius(4.0)
        .shrink_by(0.0)
        .fill(badge_color.alpha(if t.dark { 0.30 } else { 0.12 }))
        .border(1.0, badge_color.alpha(if t.dark { 0.62 } else { 0.35 }))
        .center()
        .child(
            text(r.country_code)
                .font(code_style)
                .color(if t.dark { Color::WHITE.alpha(0.92) } else { badge_color }),
        );
    row()
        .w_full()
        .min_w(0.0)
        .gap(7.0)
        .center_y()
        .child(badge)
        .child(text(r.location.clone()).font(t.font_base()).color(t.color_text).truncate())
}

fn render_status_cell(status: HrPaymentStatus, is_zh: bool, cx: &UiCtx) -> El {
    let t = cx.theme();
    let (dot_color, tag_color) = match status {
        HrPaymentStatus::Paid => (t.success.base, TagColor::Success),
        HrPaymentStatus::Pending => (t.warning.base, TagColor::Warning),
    };
    row()
        .center_y()
        .gap(5.0)
        .child(el().size(6.0, 6.0).radius(3.0).fill(dot_color).shrink_by(0.0))
        .child(Tag::new(status.label(is_zh)).color(tag_color).build(cx))
}

/// Builds the full AG Grid-parity HR Management showcase demo.
pub fn build_hr_org_demo(s: &GalleryState, cx: &UiCtx, is_zh: bool) -> El {
    let theme = cx.theme();
    let hr = &s.desktop.hr;
    let total_headcount = hr.rows.len();
    let total_payroll: f64 = hr.rows.iter().map(|r| r.monthly_salary).sum();
    let paid_count = hr.rows.iter().filter(|r| r.payment_status == HrPaymentStatus::Paid).count();
    let dept_filter = hr.dept_filter.clone();
    let dept_active = dept_filter != "all";
    let proj_version = hash_proj_version(hr.version, &hr.dept_filter, &hr.search.text);

    let columns = vec![
        GridColumn::new("employee", if is_zh { "员工与汇报层级" } else { "Employee" })
            .fixed(GridPin::Left)
            .lock_position(GridPin::Left)
            .suppress_movable(true)
            .width(286.0)
            .min_width(240.0)
            .sortable(true)
            .sorter(|a: &HrEmployeeRow, b: &HrEmployeeRow| a.name.cmp(&b.name))
            .editable(false)
            .enable_cell_change_flash(false)
            .cell_text(|r: &HrEmployeeRow, _| format!("{} — {}", r.name, r.job_title))
            .render(|r: &HrEmployeeRow, _, cell_cx| render_employee_cell(r, cell_cx)),
        GridColumn::text("employee_id", "ID", |r: &HrEmployeeRow| r.id.clone())
            .width(92.0)
            .sortable(true)
            .editable(false)
            .enable_cell_change_flash(false),
        GridColumn::new("department", if is_zh { "部门" } else { "Department" })
            .width(136.0)
            .sortable(true)
            .filters(dept_filters())
            .on_filter(|r: &HrEmployeeRow, v| r.department.key() == v)
            .rich_select(dept_options())
            .enable_cell_change_flash(false)
            .cell_text(|r: &HrEmployeeRow, _| r.department.key().to_owned())
            .render(move |r: &HrEmployeeRow, _, cell_cx| {
                Tag::new(r.department.label(is_zh)).color(r.department.tag_color()).build(cell_cx)
            }),
        GridColumn::new("employment_type", if is_zh { "用工类型" } else { "Employment Type" })
            .width(126.0)
            .sortable(true)
            .filters([
                GridFilterOption::new("Permanent", "Permanent"),
                GridFilterOption::new("Contract", "Contract"),
            ])
            .on_filter(|r: &HrEmployeeRow, v| r.employment_type.key() == v)
            .rich_select([
                GridEditorOption::new("Permanent", "Permanent"),
                GridEditorOption::new("Contract", "Contract"),
            ])
            .enable_cell_change_flash(false)
            .cell_text(|r: &HrEmployeeRow, _| r.employment_type.key().to_owned())
            .render(move |r: &HrEmployeeRow, _, cell_cx| {
                let color = match r.employment_type {
                    HrEmploymentType::Permanent => TagColor::Default,
                    HrEmploymentType::Contract => TagColor::Preset(PresetColor::Orange),
                };
                Tag::new(r.employment_type.label(is_zh)).color(color).build(cell_cx)
            }),
        GridColumn::new("location", if is_zh { "办公地点" } else { "Location" })
            .width(164.0)
            .sortable(true)
            .rich_select(OFFICES.iter().map(|(_, loc)| GridEditorOption::new(*loc, *loc)))
            .enable_cell_change_flash(false)
            .cell_text(|r: &HrEmployeeRow, _| r.location.clone())
            .render(|r: &HrEmployeeRow, _, cell_cx| render_location_cell(r, cell_cx)),
        GridColumn::text("join_date", if is_zh { "入职日期" } else { "Join Date" }, |r: &HrEmployeeRow| r.join_date.clone())
            .width(116.0)
            .sortable(true)
            .date_editor(Some("2015-01-01".into()), Some("2030-12-31".into()))
            .enable_cell_change_flash(false),
        GridColumn::new("salary", if is_zh { "月薪" } else { "Salary" })
            .width(114.0)
            .numeric(true)
            .align(GridAlign::Right)
            .sortable(true)
            .editor(GridCellEditorKind::Number)
            .number_editor(Some(2_000.0), Some(50_000.0), 500.0, Some(0))
            .numeric_value(|r: &HrEmployeeRow, _| Some(r.monthly_salary))
            .sorter(|a: &HrEmployeeRow, b: &HrEmployeeRow| a.monthly_salary.total_cmp(&b.monthly_salary))
            .cell_text(|r: &HrEmployeeRow, _| format_usd_int(r.monthly_salary))
            .enable_cell_change_flash(false),
        GridColumn::text(
            "payment_method",
            if is_zh { "发薪方式" } else { "Payment Method" },
            move |r: &HrEmployeeRow| r.payment_method.label(is_zh).to_owned(),
        )
        .width(128.0)
        .sortable(true)
        .filters([
            GridFilterOption::new("Bank Transfer", "Bank Transfer"),
            GridFilterOption::new("Check", "Check"),
            GridFilterOption::new("Cash", "Cash"),
        ])
        .on_filter(|r: &HrEmployeeRow, v| r.payment_method.key() == v)
        .rich_select([
            GridEditorOption::new("Bank Transfer", "Bank Transfer"),
            GridEditorOption::new("Check", "Check"),
            GridEditorOption::new("Cash", "Cash"),
        ])
        .enable_cell_change_flash(false),
        GridColumn::new("payment_status", if is_zh { "发薪状态" } else { "Status" })
            .width(120.0)
            .sortable(true)
            .filters([
                GridFilterOption::new("Paid", "Paid"),
                GridFilterOption::new("Pending", "Pending"),
            ])
            .on_filter(|r: &HrEmployeeRow, v| r.payment_status.key() == v)
            .rich_select([
                GridEditorOption::new("Paid", "Paid"),
                GridEditorOption::new("Pending", "Pending"),
            ])
            .enable_cell_change_flash(false)
            .cell_text(|r: &HrEmployeeRow, _| r.payment_status.key().to_owned())
            .render(move |r: &HrEmployeeRow, _, cell_cx| render_status_cell(r.payment_status, is_zh, cell_cx)),
        GridColumn::new("contact", if is_zh { "联系" } else { "Contact" })
            .fixed(GridPin::Right)
            .lock_position(GridPin::Right)
            .suppress_movable(true)
            .width(94.0)
            .align(GridAlign::Center)
            .sortable(false)
            .editable(false)
            .enable_cell_change_flash(false)
            .cell_text(|r: &HrEmployeeRow, _| r.email.clone())
            .render(move |r: &HrEmployeeRow, _, cell_cx| {
                let t = cell_cx.theme();
                let id_mail = r.id.clone();
                let id_msg = r.id.clone();
                let mail_btn = el()
                    .key(format!("ddg-hr-mail-{}", r.id))
                    .role("button")
                    .label(format!("Email {}", r.name))
                    .size(28.0, 28.0)
                    .radius(t.border_radius_sm)
                    .center()
                    .hover_fill(t.color_bg_text_hover)
                    .cursor(Cursor::Pointer)
                    .on_press(move |st: &mut GalleryState| {
                        let msg = st.desktop.hr.record_contact(&id_mail, "mail", is_zh);
                        st.feedback.message.info(msg);
                    })
                    .child(AntIcon::new(&icons::MAIL).size(14.0).color(t.color_text_secondary).build(cell_cx));
                let msg_btn = el()
                    .key(format!("ddg-hr-msg-{}", r.id))
                    .role("button")
                    .label(format!("Message {}", r.name))
                    .size(28.0, 28.0)
                    .radius(t.border_radius_sm)
                    .center()
                    .hover_fill(t.color_bg_text_hover)
                    .cursor(Cursor::Pointer)
                    .on_press(move |st: &mut GalleryState| {
                        let msg = st.desktop.hr.record_contact(&id_msg, "msg", is_zh);
                        st.feedback.message.info(msg);
                    })
                    .child(AntIcon::new(&icons::MESSAGE).size(14.0).color(t.color_text_secondary).build(cell_cx));
                row().w_full().justify_center().center_y().gap(6.0).child(mail_btn).child(msg_btn)
            }),
    ];

    let grid = super::data_grid_doc::wire_gallery_export(
        VirtualDataGrid::new(
            "ddg-hr-org-grid",
            columns,
            GridRows::from(Rc::clone(&hr.rows)),
            |r: &HrEmployeeRow| r.id.clone(),
        ),
        "ddg-hr-org-grid",
        is_zh,
    )
    .rows_version(proj_version)
    .tree_data_path(|r: &HrEmployeeRow, _| r.org_hierarchy.clone())
    .default_expanded_depth(2)
    .tree_filter_mode(GridTreeFilterMode::IncludeAncestors)
    .quick_filter(hr.search.text.clone())
    .is_external_filter_present(move || dept_active)
    .does_external_filter_pass(move |r: &HrEmployeeRow, _| !dept_active || r.department.key() == dept_filter)
    .height(500.0)
    .row_height(48.0)
    .header_height(38.0)
    .striped(true)
    .cell_selection(true)
    .undo_redo_cell_editing(true)
    .show_side_bar(true)
    .toolbar([
        GridToolbarItem::columns(),
        GridToolbarItem::filters(),
        GridToolbarItem::separator(),
        GridToolbarItem::undo(),
        GridToolbarItem::redo(),
    ])
    .on_cell_change::<GalleryState>(|st, orig_idx, col_id, val, _| {
        st.desktop.hr.apply_cell_edit(orig_idx, col_id, val);
    })
    .build(cx);

    let dept_seg = Segmented::new(
        "ddg-hr-dept-seg",
        vec![
            SegmentedOption::new("all", if is_zh { "全部" } else { "All" }),
            SegmentedOption::new("Engineering", if is_zh { "工程" } else { "Engineering" }),
            SegmentedOption::new("Product", if is_zh { "产品" } else { "Product" }),
            SegmentedOption::new("Design", if is_zh { "设计" } else { "Design" }),
            SegmentedOption::new("Legal", if is_zh { "法务" } else { "Legal" }),
            SegmentedOption::new("Support", if is_zh { "支持" } else { "Support" }),
        ],
        hr.dept_filter.as_str(),
    )
    .size(ComponentSize::Small)
    .on_change(|st: &mut GalleryState, val, tx| {
        st.desktop.hr.dept_filter = val.to_owned();
        tx.scroll_to_instant_f64("ddg-hr-org-grid-viewport", 0.0, 0.0);
    })
    .build(cx);

    let search_input = Input::new("ddg-hr-search", &hr.search)
        .width(180.0)
        .size(ComponentSize::Small)
        .placeholder(if is_zh { "搜索姓名/职位/城市…" } else { "Search name, title, city…" })
        .prefix_icon(&icons::SEARCH)
        .allow_clear(true)
        .on_edit(|st: &mut GalleryState| &mut st.desktop.hr.search)
        .build(cx);

    let kpi_pill = |label: String, color: TagColor| {
        Tag::new(label).color(color).build(cx)
    };

    let controls = row()
        .w_full()
        .flex_wrap()
        .gap(8.0)
        .center_y()
        .child(dept_seg)
        .child(search_input)
        .child(kpi_pill(
            if is_zh { format!("人数 {total_headcount}") } else { format!("Headcount {total_headcount}") },
            TagColor::Preset(PresetColor::Blue),
        ))
        .child(kpi_pill(
            if is_zh { format!("月薪合计 {}", format_usd_int(total_payroll)) } else { format!("Payroll {}", format_usd_int(total_payroll)) },
            TagColor::Preset(PresetColor::Purple),
        ))
        .child(kpi_pill(
            if is_zh { format!("已发薪 {paid_count}/{total_headcount}") } else { format!("Paid {paid_count}/{total_headcount}") },
            if paid_count == total_headcount { TagColor::Success } else { TagColor::Warning },
        ))
        .child(
            Button::new(if is_zh { "重置" } else { "Reset" })
                .key("ddg-hr-reset-btn")
                .wave(false)
                .size(ComponentSize::Small)
                .icon(&icons::RELOAD)
                .on_press_tx(|st: &mut GalleryState, tx| {
                    st.desktop.hr.reset();
                    tx.scroll_to_instant_f64("ddg-hr-org-grid-viewport", 0.0, 0.0);
                })
                .build(cx),
        );

    let footer = if !hr.last_contact.is_empty() {
        hr.last_contact.clone()
    } else if is_zh {
        "默认展开至第 2 层（CEO → VP → 经理）；点击经理行左侧箭头展开下属 IC。部门筛选自动保留汇报链祖先（IncludeAncestors）；双击部门/用工类型/办公地点/入职日期/月薪/发薪方式/状态可直接行内编辑。".to_owned()
    } else {
        "Expanded to depth 2 (CEO → VP → Manager) by default; toggle manager carets to reveal ICs. Department filters preserve reporting ancestors (IncludeAncestors); double-click Department, Employment Type, Location, Join Date, Salary, Payment Method, or Status to edit inline.".to_owned()
    };

    col()
        .w_full()
        .min_w(0.0)
        .gap(10.0)
        .child(controls)
        .child(grid)
        .child(
            text(footer)
                .key("ddg-hr-footer-hint")
                .font(theme.font_sm())
                .color(theme.color_text_secondary)
                .wrap(),
        )
}
