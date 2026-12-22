//! Full-featured `VirtualDataGrid` scrolling & interactive performance benchmark.
//!
//! Run in release mode with phase profiling:
//!   cargo run --release -p antd-desktop --example data_grid_perf --features frame-profile
//!
//! Also runs without `frame-profile` (reporting wall-clock frame times and FPS only).

use std::rc::Rc;
use std::time::Instant;

use antd_desktop::data_grid::{
    GridAlign, GridCellStyle, GridColumn, GridColumnGroup, GridColumnGroupShow, GridPin,
    GridPinnedRow, GridRows, GridToolbarItem, GridVisualCell, VirtualDataGrid,
};
use antd_primitives::app_root::{AntApp, configure_cx};
use antd_primitives::context::UiCtx;
use antd_primitives::host::HeadlessHost;
use antd_primitives::store::WidgetStore;
use antd_tokens::locale::AntLocale;
use antd_tokens::theme::{AntTheme, ThemeConfig};
use rune::render::{Gpu, OFFSCREEN_FORMAT, Offscreen, Renderer};
use rune::{Color, Cx, El, Env, Runtime, col, row, text};

#[derive(Clone, Debug)]
struct PerfRow {
    id: String,
    index: usize,
    service: &'static str,
    region: &'static str,
    tier: &'static str,
    status: &'static str,
    latency_ms: u32,
    qps: u32,
    retries: u32,
    p99_ms: u32,
    cpu_pct: u32,
    mem_pct: u32,
    errors: u32,
    trend: &'static str,
    disabled: bool,
    delta_tick: i32,
}

const SERVICES: [&str; 6] = [
    "gpu-compositor",
    "rune-text-shaper",
    "layout-solver",
    "dx12-swapchain",
    "shortcut-router",
    "dock-serializer",
];
const REGIONS: [&str; 4] = ["hz-1", "sh-2", "us-west", "eu-central"];
const TIERS: [&str; 3] = ["Standard", "Priority", "Dedicated"];
const STATUSES: [&str; 3] = ["Healthy", "Degraded", "Maintenance"];
const TRENDS: [&str; 4] = [
    "12,18,9,24,22,30,19,28",
    "28,22,25,18,14,19,11,15",
    "6,9,14,12,18,24,21,29",
    "15,15,16,14,18,17,15,16",
];

impl PerfRow {
    fn write_id(index: usize, out: &mut String) {
        out.push_str("svc-");
        let n = index + 1;
        if n <= 999_999 {
            let digits = [
                b'0' + ((n / 100_000) % 10) as u8,
                b'0' + ((n / 10_000) % 10) as u8,
                b'0' + ((n / 1_000) % 10) as u8,
                b'0' + ((n / 100) % 10) as u8,
                b'0' + ((n / 10) % 10) as u8,
                b'0' + (n % 10) as u8,
            ];
            for b in digits {
                out.push(b as char);
            }
        } else {
            use std::fmt::Write;
            let _ = write!(out, "{n:06}");
        }
    }

    fn synth(index: usize) -> Self {
        let mut id = String::with_capacity(10);
        Self::write_id(index, &mut id);
        let latency_ms = ((index * 17 + 12) % 180) as u32 + 4;
        Self {
            id,
            index,
            service: SERVICES[index % SERVICES.len()],
            region: REGIONS[(index / 3) % REGIONS.len()],
            tier: TIERS[(index / 7) % TIERS.len()],
            status: STATUSES[(index / 11) % STATUSES.len()],
            latency_ms,
            qps: ((index * 97 + 420) % 9800) as u32,
            retries: ((index * 3) % 9) as u32,
            p99_ms: latency_ms + 40,
            cpu_pct: ((index * 11 + 20) % 96) as u32,
            mem_pct: ((index * 7 + 31) % 92) as u32,
            errors: ((index * 5) % 41) as u32,
            trend: TRENDS[index % TRENDS.len()],
            disabled: index % 19 == 18,
            delta_tick: 0,
        }
    }
}

struct PerfState {
    store: WidgetStore,
    host: Rc<HeadlessHost>,
    theme: AntTheme,
    locale: AntLocale,
    quick_query: String,
    wide_mode: bool,
    flash_enabled: bool,
    include_sparkline: bool,
    enable_pins: bool,
    grid_w: f32,
    tick: u64,
    live_rows: Rc<Vec<PerfRow>>,
    use_live_vec: bool,
}

impl PerfState {
    fn new(wide_mode: bool, flash_enabled: bool, use_live_vec: bool) -> Self {
        let live_rows = if use_live_vec {
            Rc::new((0..2000).map(PerfRow::synth).collect())
        } else {
            Rc::new(Vec::new())
        };
        Self {
            store: WidgetStore::new(),
            host: Rc::new(HeadlessHost::new()),
            theme: AntTheme::from_config(&ThemeConfig::default()).with_viewport_size(1280.0, 760.0),
            locale: AntLocale::en_us(),
            quick_query: String::new(),
            wide_mode,
            flash_enabled,
            include_sparkline: true,
            enable_pins: true,
            grid_w: 1200.0,
            tick: 0,
            live_rows,
            use_live_vec,
        }
    }

    fn apply_live_tick(&mut self) {
        self.tick = self.tick.wrapping_add(1);
        if !self.use_live_vec || self.live_rows.is_empty() {
            return;
        }
        let rows = Rc::make_mut(&mut self.live_rows);
        let len = rows.len();
        let base = (self.tick as usize * 15) % len;
        for k in 0..15 {
            let idx = (base + k * 7) % len;
            let r = &mut rows[idx];
            r.latency_ms = (r.latency_ms + 3) % 180 + 4;
            r.qps = (r.qps + 137) % 9800 + 200;
            r.delta_tick = if (self.tick + k as u64) % 2 == 0 { 1 } else { -1 };
        }
    }
}

fn status_badge_colors(status: &str) -> (Color, Color) {
    match status {
        "Healthy" => (Color::srgb(0xF6FFED), Color::srgb(0x389E0D)),
        "Degraded" => (Color::srgb(0xFFFBE6), Color::srgb(0xD48806)),
        _ => (Color::srgb(0xFFF2F0), Color::srgb(0xCF1322)),
    }
}

fn build_columns(wide_mode: bool, flash_enabled: bool, include_sparkline: bool) -> Vec<GridColumn<PerfRow>> {
    build_columns_ex(wide_mode, flash_enabled, include_sparkline, true)
}

fn build_columns_ex(
    wide_mode: bool,
    flash_enabled: bool,
    include_sparkline: bool,
    enable_pins: bool,
) -> Vec<GridColumn<PerfRow>> {
    let left_pin = if enable_pins { GridPin::Left } else { GridPin::None };
    let right_pin = if enable_pins { GridPin::Right } else { GridPin::None };
    let mut cols = vec![
        GridColumn::text("id", "Node ID", |r: &PerfRow| r.id.clone())
            .width(104.0)
            .min_width(88.0)
            .fixed(left_pin)
            .enable_cell_change_flash(flash_enabled)
            .sorter(|a, b| a.index.cmp(&b.index)),
        GridColumn::text("service", "Service", |r: &PerfRow| r.service.to_owned())
            .width(156.0)
            .min_width(120.0)
            .sortable(true)
            .filterable(true)
            .enable_cell_change_flash(flash_enabled)
            .show_overflow_tooltip(true),
        GridColumn::text("region", "Region", |r: &PerfRow| r.region.to_owned())
            .width(96.0)
            .filterable(true)
            .enable_cell_change_flash(flash_enabled),
        GridColumn::text("latency", "Latency", |r: &PerfRow| format!("{} ms", r.latency_ms))
            .width(114.0)
            .numeric(true)
            .align(GridAlign::Right)
            .sortable(true)
            .numeric_value(|r, _| Some(r.latency_ms as f64))
            .column_group_show(GridColumnGroupShow::Always)
            .enable_cell_change_flash(flash_enabled)
            .visual(GridVisualCell::DataBar {
                max: 200.0,
                color: Color::srgb(0x1677FF),
            }),
        GridColumn::text("qps", "QPS", |r: &PerfRow| r.qps.to_string())
            .width(106.0)
            .numeric(true)
            .align(GridAlign::Right)
            .sortable(true)
            .numeric_value(|r, _| Some(r.qps as f64))
            .enable_cell_change_flash(flash_enabled)
            .visual(GridVisualCell::Progress {
                max: 10_000.0,
                color: Color::srgb(0x52C41A),
            }),
        GridColumn::text("heat", "CPU %", |r: &PerfRow| format!("{}%", r.cpu_pct))
            .width(86.0)
            .numeric(true)
            .align(GridAlign::Right)
            .numeric_value(|r, _| Some(r.cpu_pct as f64))
            .enable_cell_change_flash(flash_enabled)
            .visual(GridVisualCell::HeatColor {
                min: 0.0,
                max: 100.0,
                low: Color::srgb(0xE6F4FF),
                high: Color::srgb(0xFF7875),
            }),
        GridColumn::text("trend", "Trend", |r: &PerfRow| r.trend.to_owned())
            .width(126.0)
            .enable_cell_change_flash(flash_enabled),
        GridColumn::text("mem", "Mem %", |r: &PerfRow| format!("{}%", r.mem_pct))
            .width(84.0)
            .numeric(true)
            .align(GridAlign::Right)
            .enable_cell_change_flash(flash_enabled),
        GridColumn::text("retries", "Retries", |r: &PerfRow| r.retries.to_string())
            .width(78.0)
            .numeric(true)
            .align(GridAlign::Right)
            .enable_cell_change_flash(flash_enabled),
        GridColumn::text("p99", "P99", |r: &PerfRow| format!("{} ms", r.p99_ms))
            .width(92.0)
            .numeric(true)
            .align(GridAlign::Right)
            .enable_cell_change_flash(flash_enabled),
        GridColumn::text("errors", "Errors", |r: &PerfRow| r.errors.to_string())
            .width(78.0)
            .numeric(true)
            .align(GridAlign::Right)
            .enable_cell_change_flash(flash_enabled),
        GridColumn::text("tier", "Tier", |r: &PerfRow| r.tier.to_owned())
            .width(98.0)
            .enable_cell_change_flash(flash_enabled),
        GridColumn::text("owner", "Owner", |r: &PerfRow| format!("team-{}", r.index % 5))
            .width(106.0)
            .sortable(true)
            .enable_cell_change_flash(flash_enabled),
    ];
    if include_sparkline {
        cols[6] = cols[6].clone().visual(GridVisualCell::Sparkline {
            color: Color::srgb(0x1677FF),
        });
    }

    if wide_mode {
        for i in 0..10 {
            let id = format!("metric_{i}");
            let title = format!("Metric {i}");
            cols.push(
                GridColumn::text(id, title, move |r: &PerfRow| {
                    format!("{}", ((r.index * (i + 3) * 19) % 9999))
                })
                .width(116.0)
                .numeric(true)
                .align(GridAlign::Right)
                .enable_cell_change_flash(flash_enabled),
            );
        }
    }

    cols.push(
        GridColumn::new("status", "Health")
            .width(110.0)
            .fixed(right_pin)
            .enable_cell_change_flash(flash_enabled)
            .cell_text(|r: &PerfRow, _| r.status.to_owned())
            .render(|r: &PerfRow, _, cell_cx| {
                let (bg, fg) = status_badge_colors(r.status);
                row()
                    .px(7.0)
                    .py(2.0)
                    .radius(4.0)
                    .fill(bg)
                    .center_y()
                    .child(text(r.status).font(cell_cx.theme().font_sm()).color(fg))
            }),
    );
    cols
}

fn view(s: &PerfState, cx: &mut Cx<PerfState>) -> El {
    let theme = &s.theme;
    configure_cx(cx, theme);
    let host: Rc<dyn antd_primitives::host::DesktopHost> = s.host.clone();
    let ui = UiCtx::new(theme.clone(), s.locale.clone(), s.store.clone(), host);
    let warning = theme.warning.base;
    let error = theme.error.base;
    let disabled_bg = theme.color_bg_container_disabled;

    let rows = if s.use_live_vec {
        GridRows::from(Rc::clone(&s.live_rows))
    } else {
        GridRows::lazy(100_000, PerfRow::synth).with_key_fn(PerfRow::write_id)
    };
    let cols = build_columns(s.wide_mode, s.flash_enabled, s.include_sparkline);
    let groups = vec![
        GridColumnGroup::new("node", "Node").columns(["id"]),
        GridColumnGroup::new("core", "Service & Region").columns(["service", "region"]),
        GridColumnGroup::new("perf", "Performance").columns(["latency", "qps", "heat", "trend"]),
        GridColumnGroup::new("detail", "Telemetry").columns(["mem", "retries", "p99", "errors"]),
        GridColumnGroup::new("meta", "Metadata").columns(["tier", "owner"]),
        GridColumnGroup::new("health", "Health").columns(["status"]),
    ];
    let pinned_bottom = vec![
        GridPinnedRow::new()
            .cell("id", "TOTAL 100k")
            .cell("service", "Live aggregate")
            .cell("qps", "4.8M"),
    ];

    let mut grid = VirtualDataGrid::new("perf-grid", cols, rows, |r| r.id.clone())
        .column_groups(groups)
        .floating_filters(true)
        .quick_filter(s.quick_query.clone())
        .show_checkbox_col(true)
        .show_row_numbers(true)
        .cell_selection(true)
        .draggable_columns(true)
        .virtual_columns(true)
        .striped(true)
        .is_row_disabled(|r, _| r.disabled)
        .row_style(move |r, _| r.disabled.then_some(GridCellStyle::bg(disabled_bg)))
        .cell_style(move |r, _, col| {
            if col == "latency" && r.latency_ms > 140 {
                Some(GridCellStyle::fg(warning))
            } else if r.status == "Degraded" && col == "status" {
                Some(GridCellStyle::fg(error))
            } else {
                None
            }
        })
        .pinned_bottom_rows(pinned_bottom)
        .toolbar([
            GridToolbarItem::columns(),
            GridToolbarItem::filters(),
            GridToolbarItem::quick_filter(),
            GridToolbarItem::chart(),
        ])
        .show_side_bar(true)
        .show_find_bar(true)
        .width(1200.0)
        .height(600.0)
        .row_height(28.0);
    if s.use_live_vec {
        grid = grid.rows_version(s.tick);
    }
    let body = col()
        .w_full()
        .h_full()
        .px(24.0)
        .py(24.0)
        .fill(theme.color_bg_layout)
        .child(grid.build(&ui));
    AntApp::new(body).build(&ui)
}

struct Draw {
    gpu: Gpu,
    renderer: Renderer,
    out: Offscreen,
}

impl Draw {
    fn new(w: u32, h: u32) -> Option<Self> {
        let gpu = Gpu::headless();
        let renderer = Renderer::new(&gpu.device, OFFSCREEN_FORMAT);
        let out = Offscreen::new(&gpu.device, w, h);
        Some(Self { gpu, renderer, out })
    }

    fn draw(&mut self, rt: &mut Runtime<PerfState>) -> f64 {
        let t0 = Instant::now();
        self.renderer
            .upload_images(&self.gpu.device, &self.gpu.queue, &mut rt.images);
        self.renderer.prepare(
            &self.gpu.device,
            &self.gpu.queue,
            &mut rt.text.atlas,
            &rt.instances,
            (self.out.width, self.out.height),
        );
        let mut encoder = self.gpu.device.create_command_encoder(&Default::default());
        self.renderer
            .draw(&mut encoder, &self.out.view, rt.clear_color());
        self.renderer.submit(&self.gpu.queue, encoder);
        let encode_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let _ = self
            .gpu
            .device
            .poll(rune::wgpu::PollType::wait_indefinitely());
        encode_ms
    }
}

#[derive(Default)]
struct FrameSample {
    wall_ms: f64,
    encode_ms: f64,
    view_ms: f64,
    commit_ms: f64,
    layout_ms: f64,
    text_ms: f64,
    paint_ms: f64,
    apply_ms: f64,
}

fn pct(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

fn mean(xs: &[f64]) -> f64 {
    if xs.is_empty() {
        0.0
    } else {
        xs.iter().sum::<f64>() / xs.len() as f64
    }
}

fn report(
    name: &str,
    samples: &[FrameSample],
    rebuilds: u64,
    commits: u64,
    shaped: u64,
    layout_nodes: u64,
) {
    let mut walls: Vec<f64> = samples.iter().map(|s| s.wall_ms).collect();
    walls.sort_by(f64::total_cmp);
    let mut encodes: Vec<f64> = samples.iter().map(|s| s.encode_ms).collect();
    encodes.sort_by(f64::total_cmp);
    let w_mean = mean(&walls);
    let w_p50 = pct(&walls, 0.50);
    let w_p95 = pct(&walls, 0.95);
    let w_p99 = pct(&walls, 0.99);
    let w_max = walls.last().copied().unwrap_or(0.0);
    let over_8 = walls.iter().filter(|&&w| w > 8.33).count();
    let over_16 = walls.iter().filter(|&&w| w > 16.67).count();
    let fps_mean = if w_mean > 0.0 { 1000.0 / w_mean } else { 0.0 };
    let fps_p95 = if w_p95 > 0.0 { 1000.0 / w_p95 } else { 0.0 };
    let fps_p99 = if w_p99 > 0.0 { 1000.0 / w_p99 } else { 0.0 };
    let n = samples.len().max(1) as f64;
    let total_mean = mean(&samples.iter().map(|s| s.wall_ms + s.encode_ms).collect::<Vec<_>>());
    println!("\n=== {name} (n={}) ===", samples.len());
    println!(
        "  CPU wall: mean={w_mean:.3}ms p50={w_p50:.3}ms p95={w_p95:.3}ms p99={w_p99:.3}ms max={w_max:.3}ms"
    );
    println!(
        "  CPU FPS:  sustained={fps_mean:.1}  p95={fps_p95:.1}  p99={fps_p99:.1}  (>8.33ms={over_8}, >16.67ms={over_16})"
    );
    println!(
        "  GPU enc:  mean={:.3}ms p50={:.3}ms p95={:.3}ms  | CPU+GPU mean={total_mean:.3}ms ({:.1} FPS)",
        mean(&encodes),
        pct(&encodes, 0.50),
        pct(&encodes, 0.95),
        if total_mean > 0.0 { 1000.0 / total_mean } else { 0.0 },
    );
    println!(
        "  Stats:    rebuilds={rebuilds} commits={commits} shaped/frame={:.1} layout_nodes/frame={:.1}",
        shaped as f64 / n,
        layout_nodes as f64 / n
    );
    if cfg!(feature = "frame-profile") {
        println!(
            "  Phases:   view={:.3}ms commit={:.3}ms layout={:.3}ms text={:.3}ms paint={:.3}ms apply={:.3}ms",
            mean(&samples.iter().map(|s| s.view_ms).collect::<Vec<_>>()),
            mean(&samples.iter().map(|s| s.commit_ms).collect::<Vec<_>>()),
            mean(&samples.iter().map(|s| s.layout_ms).collect::<Vec<_>>()),
            mean(&samples.iter().map(|s| s.text_ms).collect::<Vec<_>>()),
            mean(&samples.iter().map(|s| s.paint_ms).collect::<Vec<_>>()),
            mean(&samples.iter().map(|s| s.apply_ms).collect::<Vec<_>>()),
        );
    }
}

fn take_phases() -> [f64; 6] {
    #[cfg(feature = "frame-profile")]
    {
        let arr = rune::take_frame_phases();
        let p = rune::PHASES;
        [
            arr[p],
            arr[p + 1],
            arr[p + 2],
            arr[p + 3],
            arr[p + 4],
            arr[p + 5],
        ]
    }
    #[cfg(not(feature = "frame-profile"))]
    {
        [0.0; 6]
    }
}

fn step_measured(
    rt: &mut Runtime<PerfState>,
    draw: &mut Option<Draw>,
    do_gpu: bool,
) -> FrameSample {
    let _ = take_phases();
    let t0 = Instant::now();
    let _ = rt.frame(1.0 / 120.0);
    let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let ph = take_phases();
    let encode_ms = if do_gpu {
        draw.as_mut().map_or(0.0, |d| d.draw(rt))
    } else {
        0.0
    };
    FrameSample {
        wall_ms,
        encode_ms,
        view_ms: ph[0],
        commit_ms: ph[1],
        layout_ms: ph[2],
        text_ms: ph[3],
        paint_ms: ph[4],
        apply_ms: ph[5],
    }
}

fn make_rt(wide_mode: bool, flash_enabled: bool, use_live_vec: bool) -> Runtime<PerfState> {
    let mut rt = Runtime::new(
        PerfState::new(wide_mode, flash_enabled, use_live_vec),
        view,
        (1280.0, 760.0),
        Env::new(true, 1.0),
    );
    for _ in 0..8 {
        rt.frame(1.0 / 60.0);
    }
    rt
}

fn vp_center(rt: &Runtime<PerfState>) -> (f32, f32) {
    let r = rt
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some("perf-grid-viewport"))
        .expect("perf-grid-viewport")
        .rect;
    (r[0] + r[2] * 0.5, r[1] + r[3] * 0.5)
}

fn run_wheel_workload_dy(name: &str, flash: bool, dy_mag: f32, draw: &mut Option<Draw>) {
    let mut rt = make_rt(false, flash, false);
    let (cx, cy) = vp_center(&rt);
    rt.pointer_move(cx, cy);
    rt.frame(1.0 / 120.0);
    // Warm up a few wheel steps.
    for _ in 0..10 {
        rt.wheel(cx, cy, -dy_mag.min(360.0));
        rt.frame(1.0 / 120.0);
    }
    let r0 = rt.stats.rebuilds;
    let c0 = rt.stats.commits;
    let s0 = rt.stats.shaped;
    let l0 = rt.stats.layout_nodes;
    let el_count = rt.elements().len();
    let inst_count = rt.instances.len();
    let frames = 120usize;
    let mut samples = Vec::with_capacity(frames);
    for i in 0..frames {
        let dy = if i < frames / 2 { -dy_mag } else { dy_mag };
        rt.wheel(cx, cy, dy);
        // Measure GPU encode every 4th frame to keep bench fast while getting accurate GPU numbers.
        samples.push(step_measured(&mut rt, draw, i % 4 == 0));
    }
    report(
        &format!("{name} [els={el_count} inst={inst_count}]"),
        &samples,
        rt.stats.rebuilds.saturating_sub(r0),
        rt.stats.commits.saturating_sub(c0),
        u64::from(rt.stats.shaped.saturating_sub(s0)),
        rt.stats.layout_nodes.saturating_sub(l0) as u64,
    );
}

fn run_wheel_workload(name: &str, flash: bool, draw: &mut Option<Draw>) {
    run_wheel_workload_dy(name, flash, 520.0, draw);
}

fn run_scrub_workload_live(name: &str, flash: bool, live_only: bool, draw: &mut Option<Draw>) {
    let mut rt = make_rt(false, flash, false);
    let max_y = 100_000.0 * 28.0 - 500.0;
    let r0 = rt.stats.rebuilds;
    let c0 = rt.stats.commits;
    let s0 = rt.stats.shaped;
    let l0 = rt.stats.layout_nodes;
    let frames = 120usize;
    let mut samples = Vec::with_capacity(frames);
    for i in 0..frames {
        let frac = if i < frames / 2 {
            i as f64 / (frames / 2) as f64
        } else {
            (frames - 1 - i) as f64 / (frames / 2) as f64
        };
        let y = (frac * max_y).clamp(0.0, max_y);
        rt.update(|_, tx| {
            if live_only {
                tx.live_only();
            }
            tx.scroll_to_instant_f64("perf-grid-viewport", 0.0, y);
        });
        samples.push(step_measured(&mut rt, draw, i % 4 == 0));
    }
    report(
        name,
        &samples,
        rt.stats.rebuilds.saturating_sub(r0),
        rt.stats.commits.saturating_sub(c0),
        u64::from(rt.stats.shaped.saturating_sub(s0)),
        rt.stats.layout_nodes.saturating_sub(l0) as u64,
    );
}

fn run_scrub_workload(name: &str, flash: bool, draw: &mut Option<Draw>) {
    run_scrub_workload_live(name, flash, false, draw);
}

fn run_hscroll_workload_live(name: &str, live_only: bool, draw: &mut Option<Draw>) {
    let mut rt = make_rt(true, true, false);
    let r0 = rt.stats.rebuilds;
    let c0 = rt.stats.commits;
    let s0 = rt.stats.shaped;
    let l0 = rt.stats.layout_nodes;
    let frames = 120usize;
    let max_x = 1800.0_f64;
    let mut samples = Vec::with_capacity(frames);
    for i in 0..frames {
        let frac = if i < frames / 2 {
            i as f64 / (frames / 2) as f64
        } else {
            (frames - 1 - i) as f64 / (frames / 2) as f64
        };
        rt.update(|_, tx| {
            if live_only {
                tx.live_only();
            }
            tx.scroll_to_instant_f64("perf-grid-viewport", frac * max_x, 0.0);
        });
        samples.push(step_measured(&mut rt, draw, i % 4 == 0));
    }
    report(
        name,
        &samples,
        rt.stats.rebuilds.saturating_sub(r0),
        rt.stats.commits.saturating_sub(c0),
        u64::from(rt.stats.shaped.saturating_sub(s0)),
        rt.stats.layout_nodes.saturating_sub(l0) as u64,
    );
}

fn run_hscroll_workload(name: &str, draw: &mut Option<Draw>) {
    run_hscroll_workload_live(name, false, draw);
}

fn run_combined_live_workload(name: &str, draw: &mut Option<Draw>) {
    let mut rt = make_rt(false, true, true);
    let (cx, cy) = vp_center(&rt);
    rt.pointer_move(cx, cy);
    rt.frame(1.0 / 120.0);
    let r0 = rt.stats.rebuilds;
    let c0 = rt.stats.commits;
    let s0 = rt.stats.shaped;
    let l0 = rt.stats.layout_nodes;
    let frames = 120usize;
    let mut samples = Vec::with_capacity(frames);
    for i in 0..frames {
        let dy = if i < frames / 2 { -420.0 } else { 420.0 };
        rt.wheel(cx, cy, dy);
        if i % 2 == 0 {
            rt.update(|st, _| st.apply_live_tick());
        }
        samples.push(step_measured(&mut rt, draw, i % 4 == 0));
    }
    report(
        name,
        &samples,
        rt.stats.rebuilds.saturating_sub(r0),
        rt.stats.commits.saturating_sub(c0),
        u64::from(rt.stats.shaped.saturating_sub(s0)),
        rt.stats.layout_nodes.saturating_sub(l0) as u64,
    );
}

fn run_sort_filter_timing() {
    let mut rt = make_rt(false, false, false);
    let t_sort = Instant::now();
    rt.click("perf-grid-hdr-content-qps");
    rt.frame(1.0 / 60.0);
    let sort_ms = t_sort.elapsed().as_secs_f64() * 1000.0;

    let t_cold = Instant::now();
    rt.update(|st, _| st.quick_query = "eu-central".into());
    rt.frame(1.0 / 60.0);
    let filter_cold_ms = t_cold.elapsed().as_secs_f64() * 1000.0;

    let t_warm = Instant::now();
    rt.update(|st, _| st.quick_query = "us-west".into());
    rt.frame(1.0 / 60.0);
    let filter_warm_ms = t_warm.elapsed().as_secs_f64() * 1000.0;

    println!("\n=== 100k Sort & Quick Filter ===");
    println!("  sort_by_qps={sort_ms:.2}ms  quick_filter_cold={filter_cold_ms:.2}ms  quick_filter_warm={filter_warm_ms:.2}ms");
}

fn diag_view(s: &PerfState, cx: &mut Cx<PerfState>) -> El {
    let theme = &s.theme;
    configure_cx(cx, theme);
    let host: Rc<dyn antd_primitives::host::DesktopHost> = s.host.clone();
    let ui = UiCtx::new(theme.clone(), s.locale.clone(), s.store.clone(), host);
    let rows = GridRows::lazy(100_000, PerfRow::synth).with_key_fn(PerfRow::write_id);
    let cols = build_columns_ex(s.wide_mode, s.flash_enabled, s.include_sparkline, s.enable_pins);
    let grid = VirtualDataGrid::new("perf-grid", cols, rows, |r| r.id.clone())
        .floating_filters(true)
        .show_checkbox_col(true)
        .show_row_numbers(true)
        .cell_selection(true)
        .virtual_columns(true)
        .striped(true)
        .is_row_disabled(|r, _| r.disabled)
        .pinned_bottom_rows(vec![GridPinnedRow::new().cell("id", "TOTAL")])
        .width(s.grid_w)
        .height(600.0)
        .row_height(28.0);
    AntApp::new(col().w_full().h_full().child(grid.build(&ui))).build(&ui)
}

fn run_diag_ablations(draw: &mut Option<Draw>) {
    let sweep_mode = std::env::args().any(|a| a == "--sweep");
    println!("\n=== SINGLE-PROCESS ABLATION DIAGNOSTIC (W1a dy=520 & W1c dy=120) ===");
    // (label, wide, flash, spark, pins, grid_w, ptr_in_vp)
    let configs: &[(&str, bool, bool, bool, bool, f32, bool)] = if sweep_mode {
        &[
            ("full ptr=out", false, true, true, true, 1200.0, false),
            ("full ptr=in", false, true, true, true, 1200.0, true),
        ]
    } else {
        &[
            ("full (allow_h=true, spark=ON, flash=ON, pins=ON, ptr=out)", false, true, true, true, 1200.0, false),
            ("full (allow_h=true, spark=ON, flash=ON, pins=ON, ptr=in)", false, true, true, true, 1200.0, true),
            ("no-flash (allow_h=true, spark=ON, flash=OFF, pins=ON, ptr=out)", false, false, true, true, 1200.0, false),
            ("no-spark (allow_h=true, spark=OFF, flash=OFF, pins=ON, ptr=out)", false, false, false, true, 1200.0, false),
            ("no-pins (allow_h=true, spark=ON, flash=OFF, pins=OFF, ptr=out)", false, false, true, false, 1200.0, false),
            ("no-hscroll (allow_h=false, spark=ON, flash=OFF, pins=ON, ptr=out)", false, false, true, true, 1600.0, false),
            ("no-hscroll+flash (allow_h=false, spark=ON, flash=ON, pins=ON, ptr=out)", false, true, true, true, 1600.0, false),
        ]
    };
    for &(label, wide, flash, spark, pins, grid_w, ptr_in_vp) in configs {
        for &dy in &[120.0_f32, 520.0_f32] {
            let mut st = PerfState::new(wide, flash, false);
            st.include_sparkline = spark;
            st.enable_pins = pins;
            st.grid_w = grid_w;
            st.theme = st.theme.clone().with_viewport_size(grid_w + 80.0, 760.0);
            let mut rt = Runtime::new(
                st,
                diag_view,
                (grid_w + 80.0, 760.0),
                Env::new(true, 1.0),
            );
            for _ in 0..8 {
                rt.frame(1.0 / 60.0);
            }
            let (cx, cy) = vp_center(&rt);
            if ptr_in_vp {
                rt.pointer_move(cx, cy);
            } else {
                rt.pointer_leave();
            }
            rt.frame(1.0 / 120.0);
            for _ in 0..10 {
                rt.wheel(cx, cy, -dy.min(360.0));
                rt.frame(1.0 / 120.0);
            }
            if !ptr_in_vp {
                rt.pointer_leave();
                rt.frame(1.0 / 120.0);
            }
            let r0 = rt.stats.rebuilds;
            let c0 = rt.stats.commits;
            let s0 = rt.stats.shaped;
            let l0 = rt.stats.layout_nodes;
            let els = rt.elements().len();
            let inst = rt.instances.len();
            let mut samples = Vec::with_capacity(60);
            let mut commit_paint = Vec::new();
            let mut nocommit_paint = Vec::new();
            let mut anim_frames = 0u32;
            for i in 0..60 {
                let c_prev = rt.stats.commits;
                rt.wheel(cx, cy, if i < 30 { -dy } else { dy });
                let s = step_measured(&mut rt, draw, false);
                if rt.stats.commits > c_prev {
                    commit_paint.push(s.paint_ms);
                } else {
                    nocommit_paint.push(s.paint_ms);
                }
                if rt.animating() {
                    anim_frames += 1;
                }
                samples.push(s);
            }
            let sp_len = rt.spatial_nodes().len();
            nocommit_paint.sort_by(f64::total_cmp);
            let nc_p50 = pct(&nocommit_paint, 0.50);
            let nc_max = nocommit_paint.last().copied().unwrap_or(0.0);
            let avg = |v: &[f64]| if v.is_empty() { 0.0 } else { v.iter().sum::<f64>() / v.len() as f64 };
            report(
                &format!("{label} dy={dy:.0} [els={els} inst={inst} sp={sp_len}]"),
                &samples,
                rt.stats.rebuilds.saturating_sub(r0),
                rt.stats.commits.saturating_sub(c0),
                u64::from(rt.stats.shaped.saturating_sub(s0)),
                rt.stats.layout_nodes.saturating_sub(l0) as u64,
            );
            println!(
                "  split: commit_n={} paint={:.3}ms | nocommit_n={} paint={:.3}ms (p50={nc_p50:.3} max={nc_max:.3}) | anim={}/60",
                commit_paint.len(), avg(&commit_paint), nocommit_paint.len(), avg(&nocommit_paint),
                anim_frames,
            );
        }
    }
}

fn main() {
    let skip_gpu = std::env::args().any(|a| a == "--no-gpu");
    let diag_only = std::env::args().any(|a| a == "--diag" || a == "--sweep");
    let mut draw = if skip_gpu || diag_only {
        None
    } else {
        Draw::new(1280, 760)
    };
    if diag_only {
        run_diag_ablations(&mut draw);
        return;
    }
    println!(
        "VirtualDataGrid Full-Featured Perf Benchmark (frame-profile={}, gpu={})",
        cfg!(feature = "frame-profile"),
        draw.is_some()
    );
    let t_mount = Instant::now();
    let _rt0 = make_rt(false, true, false);
    println!("  mount+8frames (100k, 14 cols, flash=on) = {:.2}ms", t_mount.elapsed().as_secs_f64() * 1000.0);
    drop(_rt0);

    run_wheel_workload("W1a: Heavy wheel scroll (100k, 14 cols, flash=ON)", true, &mut draw);
    run_wheel_workload("W1b: Heavy wheel scroll (100k, 14 cols, flash=OFF)", false, &mut draw);
    run_wheel_workload_dy("W1c: Normal wheel scroll dy=120 (100k, 14 cols, flash=ON)", true, 120.0, &mut draw);
    run_scrub_workload("W2a: Extreme scrollbar scrub 0->100k->0 (flash=ON)", true, &mut draw);
    run_scrub_workload("W2b: Extreme scrollbar scrub 0->100k->0 (flash=OFF)", false, &mut draw);
    run_scrub_workload_live("W2c: Realistic scrollbar scrub live_only (flash=ON)", true, true, &mut draw);
    run_hscroll_workload("W3: Wide 24-col horizontal scroll (virtual_columns=ON)", &mut draw);
    run_hscroll_workload_live("W3b: Realistic wide hscroll live_only (virtual_columns=ON)", true, &mut draw);
    run_combined_live_workload("W4: 2k live-ticking (15 rows/2f) + heavy wheel scroll", &mut draw);
    run_sort_filter_timing();
}
