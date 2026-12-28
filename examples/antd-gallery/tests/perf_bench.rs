#![forbid(unsafe_code)]

//! Sprint 14 (Final Sign-Off) quantitative performance & memory stress benchmark suite.
//!
//! Run explicitly (ignored in default test sweeps):
//! `cargo test --profile test-quick -p antd-gallery --test perf_bench -- --ignored --nocapture --test-threads=1`

use std::borrow::Cow;
use std::process::Command;
use std::rc::Rc;
use std::time::{Duration, Instant};

use antd_gallery::ai_docs::AI_SUITES;
use antd_gallery::build_app;
use antd_gallery::catalog::ALL_COMPONENTS;
use antd_gallery::charts_docs::CHART_SUITES;
use antd_gallery::desktop_docs::DESKTOP_SUITES;
use antd_gallery::devtools_docs::DEVTOOLS_SUITES;
use antd_gallery::industrial_docs::INDUSTRIAL_SUITES;
use antd_gallery::node_graph_docs::NODE_GRAPH_SUITES;
use antd_gallery::signal_docs::SIGNAL_SUITES;
use antd_gallery::state::GalleryState;
use antd_rune::charts::{
    BarSeries, CandlestickChart, ChartReferenceLine, ChoroplethMap, DualAxesChart, GeoFlyLine,
    GeoPointDatum, GeoRegionDatum, GeoRegionScope, GeoScatterMap, Heatmap, HeatmapScale,
    LineAreaChart, LineSeries, OhlcBar, SankeyChart, SankeyLink, SankeyNode, TreemapChart,
    TreemapNode,
};
use antd_rune::desktop::{
    AudioWaveform, AudioWaveformChannelLayout, AudioWaveformMode, ChatBubble, ChatLayout, ChatList,
    ChatListEntry, ChatRole, DialGauge, DialGaugeStyle, GaugeBand, GridColumn, GridPin, GridRows,
    GridVisualCell, RealtimeTrend, RotaryKnob, TrendAlarmBand, TrendChannel, VirtualDataGrid,
};
use antd_rune::devtools::{LogDataSource, LogViewer, generate_demo_log_entry};
use antd_rune::industrial::{
    CircuitBreaker, LinearFader, PIDFaceplate, SafetySwitch, ToggleMode, ToggleSwitch,
};
use antd_rune::node_graph::{
    FlowCanvas, FlowController, GraphSelection, NodeGraphPreset, large_blueprint_120_preset,
};
use antd_rune::plot::{
    AxisConfig, AxisRange, AxisUnit, ChannelLane, CursorOverlayLayer, CurveInterpolation,
    GridLayer, GridStyle, MipmapSeries, MultiChannelRing, PlotBounds, PlotCanvas, PlotController,
    PlotViewport, PlotVisualPreset, SignalRingBuffer, TraceLayer, TraceSource, TriggerConfig,
    TriggerEdge, TriggerMode,
};
use antd_rune::prelude::*;
use antd_rune::signal::{
    BodePlot, LogicAnalyzer, LogicProtocol, ScientificColormap, Spectrogram, WindowFunction,
    compute_bode_margins, compute_fft_spectrum, compute_stft, decode_i2c, decode_spi, decode_uart,
    pid_loop_bode, synthesize_chirp_signal, synthesize_i2c_capture, synthesize_multitone_signal,
    synthesize_spi_capture, synthesize_uart_capture,
};
use antd_rune::store::DEFAULT_GRACE_EPOCHS;
use antd_rune::testing::drivers::{press_key, type_text};
use antd_rune::testing::RuneTestHarness;
use rune::{Color, Env, Key, Mods, PhysicalInput, Runtime, WheelEvent, col, row, text};

const CONTINUOUS_DEMO_PAGES: &[&str] = &[
    "alert",
    "app",
    "badge",
    "border-beam",
    "carousel",
    "descriptions",
    "icon",
    "image",
    "progress",
    "qrcode",
    "select",
    "skeleton",
    "spin",
    "steps",
    "typography",
    "upload",
];

fn all_137_routes() -> Vec<&'static str> {
    let mut routes = Vec::with_capacity(145);
    routes.push("overview");
    routes.push("changelog");
    routes.push("desktop");
    for comp in &ALL_COMPONENTS {
        routes.push(comp.slug);
    }
    for suite in &DESKTOP_SUITES {
        routes.push(suite.slug);
    }
    for suite in &SIGNAL_SUITES {
        routes.push(suite.slug);
    }
    for suite in &AI_SUITES {
        routes.push(suite.slug);
    }
    for suite in &INDUSTRIAL_SUITES {
        routes.push(suite.slug);
    }
    for suite in &CHART_SUITES {
        routes.push(suite.slug);
    }
    for suite in &DEVTOOLS_SUITES {
        routes.push(suite.slug);
    }
    for suite in &NODE_GRAPH_SUITES {
        routes.push(suite.slug);
    }
    assert_eq!(
        routes.len(),
        145,
        "expected 3 framework + (71 + 16 + 8 + 8 + 10 + 19 + 9 + 1) = 145 routes"
    );
    routes
}

#[derive(Clone, Copy, Debug)]
struct Stats {
    p50: f64,
    p95: f64,
    p99: f64,
    max: f64,
    mean: f64,
    max_step_jitter: f64,
}

fn compute_stats(samples_ms: &[f64]) -> Stats {
    assert!(!samples_ms.is_empty());
    let mut sorted = samples_ms.to_vec();
    sorted.sort_by(f64::total_cmp);
    let pick = |p: f64| -> f64 {
        let idx = ((sorted.len() - 1) as f64 * p).round() as usize;
        sorted[idx.min(sorted.len() - 1)]
    };
    let mean = samples_ms.iter().sum::<f64>() / samples_ms.len() as f64;
    let max_step_jitter = samples_ms
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0_f64, f64::max);
    Stats {
        p50: pick(0.50),
        p95: pick(0.95),
        p99: pick(0.99),
        max: sorted[sorted.len() - 1],
        mean,
        max_step_jitter,
    }
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn print_stats(label: &str, stats: Stats) {
    let flag = if stats.p95 > 16.6 { "  [>16.6ms]" } else { "" };
    println!(
        "{label:<36} | P50={:7.3} ms | P95={:7.3} ms | P99={:7.3} ms | Max={:7.3} ms | Jitter={:7.3} ms | Mean={:7.3} ms{flag}",
        stats.p50, stats.p95, stats.p99, stats.max, stats.max_step_jitter, stats.mean
    );
}

/// `#![forbid(unsafe_code)]`-safe Windows process WorkingSet & PrivateMemorySize probe (in MiB).
#[cfg(target_os = "windows")]
fn sample_process_memory_mib() -> (f64, f64) {
    let pid = std::process::id();
    let script = format!(
        "$p=Get-Process -Id {pid}; \"$($p.WorkingSet64),$($p.PrivateMemorySize64)\""
    );
    let out = Command::new("powershell")
        .args(["-NoProfile", "-Command", &script])
        .output();
    if let Ok(output) = out
        && output.status.success()
    {
        let txt = String::from_utf8_lossy(&output.stdout);
        let mut parts = txt.trim().split(',');
        if let (Some(ws), Some(priv_b)) = (parts.next(), parts.next())
            && let (Ok(ws_v), Ok(pr_v)) = (ws.trim().parse::<f64>(), priv_b.trim().parse::<f64>())
        {
            let mib = 1024.0 * 1024.0;
            return (ws_v / mib, pr_v / mib);
        }
    }
    (0.0, 0.0)
}

#[cfg(not(target_os = "windows"))]
fn sample_process_memory_mib() -> (f64, f64) {
    (0.0, 0.0)
}

fn settle_idle_or_note(rt: &mut Runtime<GalleryState>, allow_continuous: bool) -> bool {
    for _ in 0..4 {
        let _ = rt.frame(1.0 / 60.0);
    }
    let mut one_shot_hops = 0u32;
    for _ in 0..240 {
        if !rt.animating() {
            if let Some(w) = rt.next_wake()
                && one_shot_hops < 4
                && w.as_secs_f64() <= 3.5
            {
                one_shot_hops += 1;
                let _ = rt.frame(w.as_secs_f64() + 0.02);
                continue;
            }
            break;
        }
        let _ = rt.frame(1.0 / 60.0);
    }
    if allow_continuous {
        return true;
    }
    if rt.animating() || rt.next_wake().is_some() {
        return false;
    }
    // Verify true 0-FPS idle across 3 non-invalidated frames.
    for _ in 0..3 {
        let _ = rt.frame(1.0 / 60.0);
        if rt.animating() || rt.next_wake().is_some() {
            return false;
        }
    }
    true
}

fn click_action_frame_ms<S: 'static>(h: &mut RuneTestHarness<S>, key: &str) -> f64 {
    let (x, y) = h
        .find(key)
        .unwrap_or_else(|| panic!("missing clickable element `{key}`"));
    h.runtime_mut().pointer_down(x, y);
    h.step(1.0 / 60.0);
    let t0 = Instant::now();
    h.runtime_mut().pointer_up(x, y);
    h.step(1.0 / 60.0);
    ms(t0.elapsed())
}

fn rect_of<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> [f32; 4] {
    h.elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing live element `{key}`"))
        .rect
}

#[test]
#[ignore = "Sprint 14 benchmark (run with --ignored --nocapture --test-threads=1)"]
fn bench_01_all_137_pages_cold_and_hot() {
    let routes = all_137_routes();
    let mut rt = build_app().headless_runtime((1280.0, 900.0), Env::new(false, 1.0));
    rt.frame(0.0);
    for _ in 0..4 {
        rt.frame(1.0 / 60.0);
    }

    let mut cold: Vec<(&'static str, f64)> = Vec::with_capacity(routes.len());
    for &slug in &routes {
        if slug == "overview" {
            rt.state.open_doc("changelog");
            rt.invalidate();
            rt.frame(1.0 / 60.0);
        }
        rt.state.open_doc(slug);
        rt.invalidate();
        let t0 = Instant::now();
        rt.frame(1.0 / 60.0);
        let dt = ms(t0.elapsed());
        cold.push((slug, dt));
        rt.frame(1.0 / 60.0);
    }

    let mut hot: Vec<(&'static str, f64)> = Vec::with_capacity(routes.len());
    for &slug in &routes {
        let bounce = if slug == "overview" {
            "changelog"
        } else {
            "overview"
        };
        rt.state.open_doc(bounce);
        rt.invalidate();
        rt.frame(1.0 / 60.0);
        rt.state.open_doc(slug);
        rt.invalidate();
        let t0 = Instant::now();
        rt.frame(1.0 / 60.0);
        let dt = ms(t0.elapsed());
        hot.push((slug, dt));
    }

    let cold_vals: Vec<f64> = cold.iter().map(|(_, v)| *v).collect();
    let hot_vals: Vec<f64> = hot.iter().map(|(_, v)| *v).collect();
    println!("\n=== BENCH 01: All 137 Routes Cold vs Hot Frame Time ===");
    print_stats("137-page Cold Mount", compute_stats(&cold_vals));
    print_stats("137-page Hot Switch", compute_stats(&hot_vals));

    let mut cold_sorted = cold;
    cold_sorted.sort_by(|a, b| b.1.total_cmp(&a.1));
    println!("Top-5 Slowest Cold Pages:");
    for (i, (slug, dt)) in cold_sorted.iter().take(5).enumerate() {
        println!("  {}. {slug:<28} {:7.3} ms", i + 1, dt);
    }

    let mut hot_sorted = hot;
    hot_sorted.sort_by(|a, b| b.1.total_cmp(&a.1));
    println!("Top-5 Slowest Hot Pages:");
    for (i, (slug, dt)) in hot_sorted.iter().take(5).enumerate() {
        println!("  {}. {slug:<28} {:7.3} ms", i + 1, dt);
    }
}

#[derive(Clone)]
struct BenchGridRow {
    id: String,
    service: String,
    qps: f64,
    latency: f64,
}

#[test]
#[ignore = "Sprint 5 benchmark (run with --ignored --nocapture --test-threads=1)"]
fn bench_02_virtual_scroll_100k_grid_and_50k_listy() {
    println!("\n=== BENCH 02: Virtual Scrolling (100k Grid & 50k Listy, 120 frames) ===");

    // 1. VirtualDataGrid 100,000 rows
    let rows: Rc<Vec<BenchGridRow>> = Rc::new(
        (0..100_000)
            .map(|i| BenchGridRow {
                id: format!("EVT-{i:06}"),
                service: format!("svc-{}", i % 24),
                qps: ((i * 37) % 1000) as f64,
                latency: ((i * 13) % 180) as f64,
            })
            .collect(),
    );
    let mut h_grid = RuneTestHarness::with_config(
        rows,
        |s, cx| {
            let cols = vec![
                GridColumn::text("id", "ID", |r: &BenchGridRow| r.id.clone())
                    .width(110.0)
                    .fixed(GridPin::Left),
                GridColumn::text("service", "Service", |r: &BenchGridRow| r.service.clone())
                    .width(130.0),
                GridColumn::text("qps", "QPS", |r: &BenchGridRow| format!("{:.0}", r.qps))
                    .numeric(true)
                    .width(120.0)
                    .visual(GridVisualCell::DataBar {
                        max: 1000.0,
                        color: Color::srgb(0x1677FF),
                    }),
                GridColumn::text("latency", "Latency", |r: &BenchGridRow| {
                    format!("{:.0} ms", r.latency)
                })
                .numeric(true)
                .width(128.0)
                .visual(GridVisualCell::HeatColor {
                    min: 0.0,
                    max: 180.0,
                    low: Color::srgb(0xD6E4FF),
                    high: Color::srgb(0xFF7876),
                }),
                GridColumn::text("trend", "Trend", |r: &BenchGridRow| {
                    format!(
                        "{},{},{},{},{}",
                        8 + (r.qps as usize % 9),
                        16,
                        12 + (r.latency as usize % 7),
                        24,
                        19
                    )
                })
                .width(120.0)
                .fixed(GridPin::Right)
                .visual(GridVisualCell::Sparkline {
                    color: Color::srgb(0x722ED1),
                }),
            ];
            VirtualDataGrid::new(
                "perf-grid-100k",
                cols,
                GridRows::from(Rc::clone(s)),
                |r| r.id.clone(),
            )
            .show_checkbox_col(true)
            .show_row_numbers(true)
            .striped(true)
            .width(960.0)
            .height(520.0)
            .row_height(30.0)
            .build(cx)
        },
        (1024.0, 640.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h_grid.pump_frames(4, 1.0 / 60.0);
    h_grid.settle_all();
    let vp_rect = rect_of(&h_grid, "perf-grid-100k-viewport");
    let (gx, gy) = (vp_rect[0] + vp_rect[2] * 0.5, vp_rect[1] + vp_rect[3] * 0.5);
    h_grid.runtime_mut().pointer_move(gx, gy);
    h_grid.step(1.0 / 60.0);
    let first_id_before = h_grid
        .elements()
        .into_iter()
        .find_map(|e| {
            e.text
                .as_deref()
                .filter(|t| t.starts_with("EVT-"))
                .map(str::to_owned)
        })
        .unwrap_or_default();

    let mut grid_times = Vec::with_capacity(120);
    for _ in 0..120 {
        let t0 = Instant::now();
        h_grid.runtime_mut().wheel(gx, gy, -240.0);
        h_grid.step(1.0 / 60.0);
        grid_times.push(ms(t0.elapsed()));
    }
    let first_id_after = h_grid
        .elements()
        .into_iter()
        .find_map(|e| {
            e.text
                .as_deref()
                .filter(|t| t.starts_with("EVT-"))
                .map(str::to_owned)
        })
        .unwrap_or_default();
    assert_ne!(
        first_id_before, first_id_after,
        "VirtualDataGrid 100k scroll must advance visible rows"
    );
    print_stats("VirtualDataGrid 100k (120f scroll)", compute_stats(&grid_times));
    println!("  scroll progressed: {first_id_before} -> {first_id_after}");

    // 2. Listy 50,000 rows
    let items: Rc<[String]> = Rc::from(
        (0..50_000)
            .map(|i| format!("Row #{i:05} — High-throughput telemetry event payload"))
            .collect::<Vec<_>>(),
    );
    let mut h_listy = RuneTestHarness::with_config(
        items,
        |s, cx| {
            Listy::from_items(
                "perf-listy-50k",
                Rc::clone(s),
                |_it, idx| Cow::Owned(format!("li-{idx}")),
                |it, _idx, c| {
                    row()
                        .w_full()
                        .h(44.0)
                        .px(12.0)
                        .center_y()
                        .justify_between()
                        .child(text(it.clone()).font(c.theme().font_base()).color(c.theme().color_text))
                        .child(
                            Tag::new("OK")
                                .preset(PresetColor::Green)
                                .build(c),
                        )
                },
            )
            .virtual_scroll(true)
            .height(520.0)
            .item_height(44.0)
            .bordered(true)
            .build(cx)
        },
        (960.0, 640.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h_listy.pump_frames(4, 1.0 / 60.0);
    h_listy.settle_all();
    let listy_rect = rect_of(&h_listy, "perf-listy-50k");
    let (lx, ly) = (
        listy_rect[0] + listy_rect[2] * 0.5,
        listy_rect[1] + listy_rect[3] * 0.5,
    );
    h_listy.runtime_mut().pointer_move(lx, ly);
    h_listy.step(1.0 / 60.0);
    let listy_before = h_listy
        .elements()
        .into_iter()
        .find_map(|e| {
            e.text
                .as_deref()
                .filter(|t| t.starts_with("Row #"))
                .map(str::to_owned)
        })
        .unwrap_or_default();

    let mut listy_times = Vec::with_capacity(120);
    for _ in 0..120 {
        let t0 = Instant::now();
        h_listy.runtime_mut().wheel(lx, ly, -320.0);
        h_listy.step(1.0 / 60.0);
        listy_times.push(ms(t0.elapsed()));
    }
    let listy_after = h_listy
        .elements()
        .into_iter()
        .find_map(|e| {
            e.text
                .as_deref()
                .filter(|t| t.starts_with("Row #"))
                .map(str::to_owned)
        })
        .unwrap_or_default();
    assert_ne!(
        listy_before, listy_after,
        "Listy 50k scroll must advance visible rows"
    );
    print_stats("Listy 50k (120f scroll)", compute_stats(&listy_times));
    println!("  scroll progressed: {listy_before} -> {listy_after}");
}

#[test]
#[ignore = "Sprint 5 benchmark (run with --ignored --nocapture --test-threads=1)"]
fn bench_03_industrial_signal_60fps_streaming() {
    println!("\n=== BENCH 03: Industrial & Signal 60fps Streaming (budget <= 16.6 ms) ===");

    // 1. RealtimeTrend 3-channel 60fps streaming (180 frames)
    struct TrendSt {
        r0: SignalRingBuffer,
        r1: SignalRingBuffer,
        r2: SignalRingBuffer,
        tick: usize,
    }
    let r0 = SignalRingBuffer::new(600, 60.0);
    let r1 = SignalRingBuffer::new(600, 60.0);
    let r2 = SignalRingBuffer::new(600, 60.0);
    for i in 0..300 {
        let t = i as f32 * 0.05;
        r0.push(110.0 + t.sin() * 14.0);
        r1.push(65.0 + t.cos() * 11.0);
        r2.push(40.0 + (t * 0.7).sin() * 8.0);
    }
    let mut h_tr = RuneTestHarness::with_config(
        TrendSt { r0, r1, r2, tick: 300 },
        |s, cx| {
            RealtimeTrend::new(
                "perf-trend",
                vec![
                    TrendChannel::ring("ch0", "Temp", Color::srgb(0xFA8C16), s.r0.clone())
                        .unit("°C")
                        .interpolation(CurveInterpolation::Smooth),
                    TrendChannel::ring("ch1", "Flow", Color::srgb(0x52C41A), s.r1.clone())
                        .unit("m³/h")
                        .interpolation(CurveInterpolation::Linear),
                    TrendChannel::ring("ch2", "Pres", Color::srgb(0x1677FF), s.r2.clone())
                        .unit("bar")
                        .interpolation(CurveInterpolation::Linear),
                ],
            )
            .y_range(0.0, 160.0)
            .setpoint(120.0)
            .alarm_band(TrendAlarmBand::new(132.0, 160.0, cx.theme().error.base))
            .frozen(false)
            .build(cx)
        },
        (1024.0, 420.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h_tr.pump_frames(3, 1.0 / 60.0);
    let mut tr_times = Vec::with_capacity(180);
    for _ in 0..180 {
        let t0 = Instant::now();
        let st = h_tr.state_mut();
        st.tick += 1;
        let t = st.tick as f32 * 0.05;
        st.r0.push(110.0 + t.sin() * 14.0);
        st.r1.push(65.0 + t.cos() * 11.0);
        st.r2.push(40.0 + (t * 0.7).sin() * 8.0);
        h_tr.step(1.0 / 60.0);
        tr_times.push(ms(t0.elapsed()));
    }
    print_stats("RealtimeTrend 3ch (180f stream)", compute_stats(&tr_times));

    // 2. Oscilloscope dual-channel triggered 60fps streaming (180 frames)
    struct OscSt {
        ring: MultiChannelRing,
        ctrl: PlotController,
        phase: f64,
    }
    let osc_ring = MultiChannelRing::new(2, 16_384, 50_000.0);
    let init_ch0: Vec<f32> = (0..4096).map(|i| (i as f64 * 0.025).sin() as f32 * 2.4).collect();
    let init_ch1: Vec<f32> = (0..4096).map(|i| (i as f64 * 0.0125).cos() as f32 * 1.8).collect();
    osc_ring.push_planar(&[&init_ch0, &init_ch1]);
    let osc_ctrl = PlotController::new(PlotViewport::new(
        AxisRange::new(0.0, 0.02),
        AxisRange::new(-4.0, 4.0),
    ));
    let mut h_osc = RuneTestHarness::with_config(
        OscSt {
            ring: osc_ring,
            ctrl: osc_ctrl,
            phase: 4096.0 * 0.025,
        },
        |s, cx| {
            let trig = TriggerConfig {
                channel: 0,
                edge: TriggerEdge::Rising,
                mode: TriggerMode::Auto,
                level: 0.0,
                hysteresis: 0.08,
                pre_trigger_ratio: 0.25,
                holdoff_samples: 0,
            };
            PlotCanvas::new("perf-osc")
                .controller(s.ctrl.clone())
                .preset(PlotVisualPreset::InstrumentDark)
                .height(280.0)
                .x_axis(AxisConfig::default().unit(AxisUnit::Seconds).visible(true))
                .y_axis(AxisConfig::default().unit(AxisUnit::Voltage).visible(true))
                .layer(GridLayer::new(
                    "g",
                    GridStyle::OscilloscopeGraticule {
                        x_divs: 10,
                        y_divs: 8,
                        sub_divs: 5,
                    },
                ))
                .layer(
                    TraceLayer::new("ch1", TraceSource::MultiRingChannel { ring: s.ring.clone(), channel: 0, window_samples: 1000, trigger: Some(trig) })
                        .y_range(AxisRange::new(-4.0, 4.0))
                        .lane(ChannelLane { top_frac: 0.0, bottom_frac: 0.5 })
                        .color(Color::srgb(0xFADB14))
                        .stroke_width(1.6),
                )
                .layer(
                    TraceLayer::new("ch2", TraceSource::MultiRingChannel { ring: s.ring.clone(), channel: 1, window_samples: 1000, trigger: Some(trig) })
                        .y_range(AxisRange::new(-4.0, 4.0))
                        .lane(ChannelLane { top_frac: 0.5, bottom_frac: 1.0 })
                        .color(Color::srgb(0x36CFC9))
                        .stroke_width(1.6),
                )
                .layer(CursorOverlayLayer::new("c"))
                .build(cx)
        },
        (1024.0, 340.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h_osc.pump_frames(3, 1.0 / 60.0);
    let mut osc_ch0 = [0.0f32; 128];
    let mut osc_ch1 = [0.0f32; 128];
    let mut osc_times = Vec::with_capacity(180);
    for _ in 0..180 {
        let t0 = Instant::now();
        let st = h_osc.state_mut();
        for k in 0..128 {
            st.phase += 0.025;
            osc_ch0[k] = (st.phase.sin() * 2.4) as f32;
            osc_ch1[k] = ((st.phase * 0.5).cos() * 1.8) as f32;
        }
        st.ring.push_planar(&[&osc_ch0, &osc_ch1]);
        h_osc.step(1.0 / 60.0);
        osc_times.push(ms(t0.elapsed()));
    }
    print_stats("Oscilloscope 2ch (180f stream)", compute_stats(&osc_times));

    // 3. AudioWaveform 1M samples continuous zoom & pan (120 frames)
    let sr = 48_000.0;
    let n = 1_000_000usize;
    let left: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / sr as f32;
            (t * 220.0 * std::f32::consts::TAU).sin() * (0.4 + 0.5 * (t * 0.8).sin().abs())
        })
        .collect();
    let right: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / sr as f32;
            (t * 330.0 * std::f32::consts::TAU).cos() * (0.4 + 0.5 * (t * 0.6).cos().abs())
        })
        .collect();
    let dur = n as f64 / sr;
    let aw_ctrl = PlotController::new(PlotViewport::new(
        AxisRange::new(0.0, dur),
        AxisRange::new(-1.0, 1.0),
    ));
    aw_ctrl.set_bounds(
        PlotBounds::default()
            .x_bounds(AxisRange::new(0.0, dur))
            .x_span_limits(0.01, dur)
            .y_bounds(AxisRange::new(-1.0, 1.0)),
    );
    struct AwSt {
        ch: Vec<MipmapSeries>,
        ctrl: PlotController,
    }
    let mut h_aw = RuneTestHarness::with_config(
        AwSt {
            ch: vec![
                MipmapSeries::from_audio(left, sr),
                MipmapSeries::from_audio(right, sr),
            ],
            ctrl: aw_ctrl,
        },
        |s, cx| {
            AudioWaveform::new("perf-aw-1m")
                .controller(s.ctrl.clone())
                .mipmap_channels(s.ch.clone())
                .mode(AudioWaveformMode::Mirror)
                .channel_layout(AudioWaveformChannelLayout::Stacked)
                .height(200.0)
                .build(cx)
        },
        (1024.0, 260.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h_aw.pump_frames(3, 1.0 / 60.0);
    let mut aw_times = Vec::with_capacity(120);
    for i in 0..120usize {
        let t0 = Instant::now();
        let f = i as f64 / 120.0;
        let span = dur * (1.0 - 0.92 * (f * std::f64::consts::PI).sin());
        let start = ((dur - span) * f).max(0.0);
        h_aw.state()
            .ctrl
            .set_viewport(PlotViewport::new(AxisRange::new(start, start + span), AxisRange::new(-1.0, 1.0)));
        h_aw.step(1.0 / 60.0);
        aw_times.push(ms(t0.elapsed()));
    }
    print_stats("AudioWaveform 1M (120f zoom/pan)", compute_stats(&aw_times));

    // 4. DialGauge + RotaryKnob continuous value mutation (120 frames)
    struct GaugeSt {
        v: f64,
    }
    let mut h_g = RuneTestHarness::with_config(
        GaugeSt { v: 20.0 },
        |s, cx| {
            let t = cx.theme();
            row()
                .gap(12.0)
                .child(DialGauge::new("pg1", s.v).size(168.0).sweep_270().unit("kPa").build(cx))
                .child(
                    DialGauge::new("pg2", (s.v * 0.85) % 100.0)
                        .size(168.0)
                        .style(DialGaugeStyle::NeedleAndArc)
                        .bands([
                            GaugeBand::new(0.0, 60.0, t.success.base),
                            GaugeBand::new(60.0, 82.0, t.warning.base),
                            GaugeBand::new(82.0, 100.0, t.error.base),
                        ])
                        .build(cx),
                )
                .child(
                    DialGauge::new("pg3", (100.0 - s.v).max(0.0))
                        .size(168.0)
                        .style(DialGaugeStyle::Arc)
                        .sweep_180()
                        .build(cx),
                )
                .child(RotaryKnob::new("pk1").value(s.v).label("Gain").unit("%").build(cx))
                .child(RotaryKnob::new("pk2").value(100.0 - s.v).label("Trim").unit("dB").build(cx))
        },
        (1024.0, 260.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h_g.pump_frames(3, 1.0 / 60.0);
    let mut g_times = Vec::with_capacity(120);
    for i in 0..120usize {
        let t0 = Instant::now();
        h_g.state_mut().v = 10.0 + (i as f64 * 0.14).sin().abs() * 88.0;
        h_g.runtime_mut().invalidate();
        h_g.step(1.0 / 60.0);
        g_times.push(ms(t0.elapsed()));
    }
    print_stats("DialGauge+RotaryKnob (120f)", compute_stats(&g_times));
}

#[test]
#[ignore = "Sprint 5 benchmark (run with --ignored --nocapture --test-threads=1)"]
fn bench_04_ai_chat_50_turns_streaming() {
    println!("\n=== BENCH 04: AI ChatList 52 Turns + Streaming Markdown/Code/Mermaid (120f) ===");

    struct ChatSt {
        history: Vec<(usize, String)>,
        stream_buf: String,
    }
    let mut history = Vec::with_capacity(52);
    for i in 0..52 {
        let md = if i % 2 == 0 {
            format!("Turn {i}: Explain how frame pacing keeps idle windows at 0 FPS with zero polling timers.")
        } else {
            format!(
                "### Analysis Step {i}\n\n- Keep static subtrees inside `cx.memo`.\n- Emit overlays via `UiCtx`.\n\n```rust\npub fn step_{i}(dirty: bool) -> bool {{ dirty }}\n```\n\n```mermaid\nflowchart LR\n  A{i}[Input] --> B{i}[Layout] --> C{i}[GPU]\n```"
            )
        };
        history.push((i, md));
    }
    let mut h = RuneTestHarness::with_config(
        ChatSt {
            history,
            stream_buf: String::from("### Live Streaming Response\n\n"),
        },
        |s, cx| {
            let mut entries = Vec::with_capacity(s.history.len() + 1);
            for (idx, body) in &s.history {
                let role = if idx % 2 == 0 {
                    ChatRole::User
                } else {
                    ChatRole::Assistant
                };
                entries.push(ChatListEntry::Message(
                    ChatBubble::new(format!("perf-msg-{idx}"), role)
                        .layout(ChatLayout::Docs)
                        .author(if role == ChatRole::User { "User" } else { "Assistant" })
                        .content_markdown(body.clone()),
                ));
            }
            entries.push(ChatListEntry::Message(
                ChatBubble::new("perf-msg-stream", ChatRole::Assistant)
                    .layout(ChatLayout::Docs)
                    .author("Assistant")
                    .streaming(true)
                    .content_markdown(s.stream_buf.clone()),
            ));
            col()
                .w_full()
                .h_full()
                .child(ChatList::new("perf-chat-52", entries).auto_scroll(true).build(cx))
        },
        (1024.0, 760.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h.pump_frames(3, 1.0 / 60.0);

    let chunks = [
        "Token batch confirming zero-drift layout stability. ",
        "\n\n```rust\nfn frame_budget_ok(ms: f64) -> bool { ms <= 16.6 }\n```\n",
        "\n```mermaid\nflowchart LR\n  Prompt --> Parse --> Render\n```\n",
        "- Cache immutable turns cleanly. ",
    ];
    let mut times = Vec::with_capacity(120);
    for i in 0..120usize {
        let t0 = Instant::now();
        h.state_mut().stream_buf.push_str(chunks[i % chunks.len()]);
        h.runtime_mut().invalidate();
        h.step(1.0 / 60.0);
        times.push(ms(t0.elapsed()));
    }
    print_stats("ChatList 52t+stream (120f)", compute_stats(&times));
}

#[test]
#[ignore = "Sprint 14 benchmark (run with --ignored --nocapture --test-threads=1)"]
fn bench_05_memory_leak_and_idle_audit() {
    println!("\n=== BENCH 05: Memory RSS, WidgetStore GC & 0-FPS Idle Audit (137x3 + 20 toggles) ===");
    let slugs = all_137_routes();
    let mut rt = build_app().headless_runtime((1280.0, 900.0), Env::new(false, 1.0));
    rt.state.open_doc("overview");
    rt.invalidate();
    for _ in 0..(DEFAULT_GRACE_EPOCHS + 4) {
        rt.frame(1.0 / 60.0);
    }

    let (base_ws, base_priv) = sample_process_memory_mib();
    let base_store = rt.state.store.active_entry_count();
    println!(
        "Baseline         | WS={base_ws:7.2} MiB | Private={base_priv:7.2} MiB | WidgetStore={base_store}"
    );

    let mut non_idle_unexpected = Vec::new();
    let mut round_ws = Vec::new();
    let mut round_store = Vec::new();

    for round in 1..=3usize {
        let mut peak_store = base_store;
        for &slug in &slugs {
            rt.state.open_doc(slug);
            rt.invalidate();
            rt.frame(1.0 / 60.0);
            peak_store = peak_store.max(rt.state.store.active_entry_count());
            if round == 1 {
                let is_cont = CONTINUOUS_DEMO_PAGES.contains(&slug);
                if !settle_idle_or_note(&mut rt, is_cont) {
                    println!(
                        "  [non-idle] {slug}: animating={} next_wake={:?}",
                        rt.animating(),
                        rt.next_wake()
                    );
                    non_idle_unexpected.push(slug);
                }
            }
        }
        rt.state.open_doc("overview");
        for _ in 0..(DEFAULT_GRACE_EPOCHS + 2) {
            rt.invalidate();
            rt.frame(1.0 / 60.0);
        }
        for _ in 0..3 {
            rt.frame(1.0 / 60.0);
        }
        assert!(
            !rt.animating() && rt.next_wake().is_none(),
            "overview did not reach 0-FPS idle after round {round}"
        );
        let (ws, priv_m) = sample_process_memory_mib();
        let store_cnt = rt.state.store.active_entry_count();
        round_ws.push(ws);
        round_store.push(store_cnt);
        println!(
            "After Round {round}    | WS={ws:7.2} MiB | Private={priv_m:7.2} MiB | WidgetStore={store_cnt} (peak={peak_store})"
        );
    }

    // 20 rapid toggles across Light/Dark x Standard/Compact/IdeDense x zh-CN/en-US
    let densities = [
        DensityProfile::Standard,
        DensityProfile::Compact,
        DensityProfile::IdeDense,
    ];
    for i in 0..20usize {
        rt.state.dark = i % 2 == 1;
        rt.state.density = densities[i % densities.len()];
        rt.state.compact = rt.state.density.is_compact();
        rt.state.locale = if i % 2 == 0 {
            AntLocale::zh_cn()
        } else {
            AntLocale::en_us()
        };
        rt.invalidate();
        rt.frame(1.0 / 60.0);
    }
    rt.state.dark = false;
    rt.state.density = DensityProfile::Standard;
    rt.state.compact = false;
    rt.state.locale = AntLocale::zh_cn();
    rt.state.open_doc("overview");
    for _ in 0..(DEFAULT_GRACE_EPOCHS + 2) {
        rt.invalidate();
        rt.frame(1.0 / 60.0);
    }
    for _ in 0..3 {
        rt.frame(1.0 / 60.0);
    }
    assert!(
        !rt.animating() && rt.next_wake().is_none(),
        "overview did not reach 0-FPS idle after 20 toggles"
    );
    let (tog_ws, tog_priv) = sample_process_memory_mib();
    let tog_store = rt.state.store.active_entry_count();
    println!(
        "After 20 Toggles | WS={tog_ws:7.2} MiB | Private={tog_priv:7.2} MiB | WidgetStore={tog_store}"
    );

    println!(
        "Non-idle static pages ({}): {non_idle_unexpected:?}",
        non_idle_unexpected.len()
    );
    assert!(
        non_idle_unexpected.is_empty(),
        "expected Non-idle static pages == 0, got: {non_idle_unexpected:?}"
    );
    assert!(
        round_store[2] <= round_store[0] + 4,
        "WidgetStore leaked across rounds: {round_store:?}"
    );
    if round_ws[0] > 0.0 {
        let delta_r1_r3 = round_ws[2] - round_ws[0];
        println!("Memory delta R1 -> R3: {delta_r1_r3:+.2} MiB");
        assert!(
            delta_r1_r3 < 40.0,
            "WorkingSet grew monotonically across rounds: {round_ws:?}"
        );
    }
}

#[test]
#[ignore = "Sprint 8 benchmark (run with --ignored --nocapture --test-threads=1)"]
fn bench_06_charts_line_area_and_heatmap() {
    println!("\n=== BENCH 06: Data Charts Interactive Hover & Toggle (budget <= 16.6 ms) ===");

    // 6a. LineAreaChart curve/legend toggles + hover crosshair sweep (120 frames)
    let labels: Vec<String> = (0..24).map(|h| format!("{h:02}:00")).collect();
    let s1: Vec<f64> = (0..24)
        .map(|i| 140.0 + (i as f64 * 0.45).sin() * 65.0)
        .collect();
    let s2: Vec<f64> = (0..24)
        .map(|i| 105.0 + (i as f64 * 0.45).cos() * 48.0)
        .collect();
    let s3: Vec<f64> = (0..24)
        .map(|i| 80.0 + (i as f64 * 0.32).sin() * 32.0)
        .collect();

    let mut h_line = RuneTestHarness::with_config(
        (labels, s1, s2, s3),
        |st, cx| {
            col().w_full().padding(12.0).child(
                LineAreaChart::new(
                    "perf-line",
                    st.0.clone(),
                    vec![
                        LineSeries::new("s1", "Throughput", st.1.clone()).area(true),
                        LineSeries::new("s2", "Cache Hits", st.2.clone()),
                        LineSeries::new("s3", "Baseline", st.3.clone()).dashed(true),
                    ],
                )
                .title("Perf LineArea")
                .reference_line(ChartReferenceLine::new(190.0).label("SLA"))
                .show_curve_toggle(true)
                .height(240.0)
                .build(cx),
            )
        },
        (960.0, 420.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h_line.pump_frames(3, 1.0 / 60.0);
    h_line.settle_all();
    let plot_r = rect_of(&h_line, "perf-line/plot");
    let mut saw_tooltip = false;
    let curve_keys = [
        "perf-line/curve-Linear",
        "perf-line/curve-Step",
        "perf-line/curve-Smooth",
    ];
    let mut line_times = Vec::with_capacity(120);
    for i in 0..120usize {
        let dt = if i > 0 && i % 20 == 0 {
            click_action_frame_ms(&mut h_line, curve_keys[(i / 20 - 1) % curve_keys.len()])
        } else if i > 0 && i % 30 == 0 {
            click_action_frame_ms(&mut h_line, "perf-line/legend-s2")
        } else {
            let frac = (i % 40) as f32 / 39.0;
            let px = plot_r[0] + 12.0 + (plot_r[2] - 24.0).max(16.0) * frac;
            let py = plot_r[1] + plot_r[3] * 0.5;
            let t0 = Instant::now();
            h_line.runtime_mut().pointer_move(px, py);
            h_line.step(1.0 / 60.0);
            let elapsed = ms(t0.elapsed());
            if h_line.find("perf-line/tooltip").is_some() {
                saw_tooltip = true;
            }
            elapsed
        };
        line_times.push(dt);
    }
    assert!(
        saw_tooltip,
        "LineAreaChart hover sweep must show perf-line/tooltip"
    );
    h_line.runtime_mut().pointer_move(2.0, 2.0);
    h_line.pump_frames(2, 1.0 / 60.0);
    assert!(
        h_line.find("perf-line/tooltip").is_none(),
        "LineAreaChart tooltip must clear on pointer leave"
    );
    assert!(h_line.next_wake().is_none(), "LineAreaChart must idle at 0 FPS");
    print_stats("LineAreaChart hover/toggle (120f)", compute_stats(&line_times));

    // 6b. Heatmap 8x12 hover sweep + scale switch (120 frames)
    struct HeatSt {
        scale: HeatmapScale,
        rows: Vec<String>,
        cols: Vec<String>,
        vals: Vec<Vec<f64>>,
    }
    let rows_l: Vec<String> = (0..8).map(|r| format!("R{r}")).collect();
    let cols_l: Vec<String> = (0..12).map(|c| format!("C{c}")).collect();
    let vals: Vec<Vec<f64>> = (0..8)
        .map(|r| {
            (0..12)
                .map(|c| ((r * 17 + c * 29) % 100) as f64)
                .collect()
        })
        .collect();
    let mut h_heat = RuneTestHarness::with_config(
        HeatSt {
            scale: HeatmapScale::SequentialBlue,
            rows: rows_l,
            cols: cols_l,
            vals,
        },
        |st, cx| {
            col().w_full().padding(12.0).child(
                Heatmap::new(
                    "perf-heat",
                    st.rows.clone(),
                    st.cols.clone(),
                    st.vals.clone(),
                )
                .title("Perf Heatmap 8x12")
                .scale(st.scale)
                .cell_height(26.0)
                .build(cx),
            )
        },
        (960.0, 460.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h_heat.pump_frames(3, 1.0 / 60.0);
    h_heat.settle_all();
    let mut cell_centers = Vec::with_capacity(96);
    for r in 0..8usize {
        for c in 0..12usize {
            let key = format!("perf-heat/cell-{r}-{c}");
            cell_centers.push(h_heat.find(&key).unwrap_or_else(|| panic!("missing `{key}`")));
        }
    }
    let readout_text = |h: &RuneTestHarness<HeatSt>| -> String {
        h.elements()
            .into_iter()
            .filter(|e| {
                !e.exiting
                    && (e.path.contains("perf-heat/readout")
                        || e.path.contains("perf-heat%2Freadout"))
            })
            .filter_map(|e| e.text)
            .collect::<Vec<_>>()
            .join(" ")
    };
    let initial_readout = readout_text(&h_heat);
    let mut saw_readout_change = false;
    let scales = [
        HeatmapScale::SequentialBlue,
        HeatmapScale::SequentialGreen,
        HeatmapScale::SequentialHeat,
        HeatmapScale::DivergingBlueRed,
    ];
    let mut heat_times = Vec::with_capacity(120);
    for i in 0..120usize {
        let (cx_p, cy_p) = cell_centers[i % cell_centers.len()];
        let t0 = Instant::now();
        if i > 0 && i % 30 == 0 {
            h_heat.state_mut().scale = scales[(i / 30) % scales.len()];
        }
        h_heat.runtime_mut().pointer_move(cx_p, cy_p);
        h_heat.step(1.0 / 60.0);
        heat_times.push(ms(t0.elapsed()));
        if readout_text(&h_heat) != initial_readout {
            saw_readout_change = true;
        }
    }
    assert!(
        saw_readout_change,
        "Heatmap hover sweep must update perf-heat/readout"
    );
    h_heat.runtime_mut().pointer_move(2.0, 2.0);
    h_heat.pump_frames(2, 1.0 / 60.0);
    assert!(h_heat.next_wake().is_none(), "Heatmap must idle at 0 FPS");
    print_stats("Heatmap 8x12 hover/scale (120f)", compute_stats(&heat_times));
}

#[test]
#[ignore = "Sprint 8 benchmark (run with --ignored --nocapture --test-threads=1)"]
fn bench_07_log_viewer_100k_scroll_and_filter() {
    println!("\n=== BENCH 07: LogViewer 100,000 Rows Virtual Scroll & Filter ===");
    let mut h = RuneTestHarness::with_config(
        (),
        |_, cx| {
            col().w_full().padding(8.0).child(
                LogViewer::new(
                    "perf-log-100k",
                    LogDataSource::Indexed {
                        len: 100_000,
                        version: 1,
                        get: Rc::new(generate_demo_log_entry),
                    },
                )
                .height(420.0)
                .build(cx),
            )
        },
        (960.0, 620.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h.pump_frames(4, 1.0 / 60.0);
    h.settle_all();

    let count_mounted_rows = |h: &RuneTestHarness<()>| -> usize {
        h.elements()
            .iter()
            .filter(|e| !e.exiting && e.key.as_deref().is_some_and(|k| k.starts_with("perf-log-100k/r-")))
            .count()
    };
    let first_row_key = |h: &RuneTestHarness<()>| -> String {
        h.elements()
            .into_iter()
            .filter_map(|e| {
                (!e.exiting)
                    .then_some(e.key)
                    .flatten()
                    .filter(|k| k.starts_with("perf-log-100k/r-"))
            })
            .next()
            .unwrap_or_default()
    };
    let status_has = |h: &RuneTestHarness<()>, needle: &str| -> bool {
        h.elements()
            .iter()
            .any(|e| !e.exiting && e.text.as_deref().is_some_and(|t| t.contains(needle)))
    };

    let init_rows = count_mounted_rows(&h);
    assert!(
        init_rows > 0 && init_rows < 60,
        "100k LogViewer must virtualize strictly O(visible), got {init_rows}"
    );

    // 7a. Virtual scroll (120 frames)
    let vp_rect = rect_of(&h, "perf-log-100k/scroll");
    let (lx, ly) = (vp_rect[0] + vp_rect[2] * 0.5, vp_rect[1] + vp_rect[3] * 0.5);
    h.runtime_mut().pointer_move(lx, ly);
    h.step(1.0 / 60.0);
    let before_key = first_row_key(&h);
    let mut scroll_times = Vec::with_capacity(120);
    for _ in 0..120 {
        let t0 = Instant::now();
        h.runtime_mut().wheel(lx, ly, -260.0);
        h.step(1.0 / 60.0);
        scroll_times.push(ms(t0.elapsed()));
    }
    let after_key = first_row_key(&h);
    let after_rows = count_mounted_rows(&h);
    assert_ne!(before_key, after_key, "LogViewer 100k scroll must advance visible rows");
    assert!(after_rows < 60, "mounted rows after scroll must remain < 60, got {after_rows}");
    print_stats("LogViewer 100k scroll (120f)", compute_stats(&scroll_times));
    println!("  scroll progressed: {before_key} -> {after_key} (DOM rows={after_rows})");

    // 7b. Level filter toggles (20x cycling INFO/DEBUG/TRACE/WARN -> hits ERROR-only 3449 / 100000)
    let pills = [
        "perf-log-100k/lvl-INFO",
        "perf-log-100k/lvl-DEBUG",
        "perf-log-100k/lvl-TRACE",
        "perf-log-100k/lvl-WARN",
    ];
    let mut filter_times = Vec::with_capacity(20);
    let mut saw_error_only = false;
    let mut saw_restored = false;
    for i in 0..20usize {
        let dt = click_action_frame_ms(&mut h, pills[i % pills.len()]);
        filter_times.push(dt);
        if i == 0 {
            assert!(
                !status_has(&h, "100,000 / 100,000"),
                "toggling INFO off must reduce shown count below 100,000"
            );
        }
        if status_has(&h, "3,449 / 100,000") {
            saw_error_only = true;
        }
        if status_has(&h, "100,000 / 100,000") {
            saw_restored = true;
        }
    }
    assert!(saw_error_only, "filter cycle must reach ERROR-only (3,449 / 100,000)");
    assert!(saw_restored, "filter cycle must restore all rows (100,000 / 100,000)");
    h.pump_frames(2, 1.0 / 60.0);
    assert!(h.next_wake().is_none(), "LogViewer must idle at 0 FPS");
    print_stats("LogViewer 100k filter (20x)", compute_stats(&filter_times));
}

#[test]
#[ignore = "Sprint 8 benchmark (run with --ignored --nocapture --test-threads=1)"]
fn bench_08_node_graph_pan_zoom_select_preset() {
    println!("\n=== BENCH 08: NodeGraph / FlowCanvas Multi-Node Interaction (11 nodes) ===");
    let mut h = RuneTestHarness::with_config(
        (),
        |_, cx| {
            col().w_full().padding(12.0).child(
                FlowCanvas::new("perf-ng")
                    .preset(NodeGraphPreset::AiAgentWorkflow)
                    .show_presets(true)
                    .show_inspector(true)
                    .height(460.0)
                    .build(cx),
            )
        },
        (1120.0, 620.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h.pump_frames(4, 1.0 / 60.0);
    h.settle_all();

    // Add 6 custom nodes -> 11 total nodes (5 preset + 6 custom)
    for _ in 0..6 {
        h.click_key("perf-ng/add-node");
    }
    h.pump_frames(2, 1.0 / 60.0);
    assert!(h.find("perf-ng/node-custom-node-6").is_some());

    let mut all_times = Vec::with_capacity(142);

    // 8a. Pan canvas (30f) + drag node (30f)
    let mut pan_drag_times = Vec::with_capacity(60);
    let cv_rect = rect_of(&h, "perf-ng/canvas");
    let (pan_x, pan_y) = (cv_rect[0] + 24.0, cv_rect[1] + cv_rect[3] - 24.0);
    h.runtime_mut().pointer_down(pan_x, pan_y);
    h.step(1.0 / 60.0);
    for i in 0..30usize {
        let t0 = Instant::now();
        h.runtime_mut()
            .pointer_move(pan_x + (i + 1) as f32 * 2.0, pan_y - (i + 1) as f32 * 1.5);
        h.step(1.0 / 60.0);
        let dt = ms(t0.elapsed());
        pan_drag_times.push(dt);
        all_times.push(dt);
    }
    h.runtime_mut().pointer_up(pan_x + 60.0, pan_y - 45.0);
    h.step(1.0 / 60.0);

    let llm_rect = rect_of(&h, "perf-ng/node-ai-llm");
    let (nd_x, nd_y) = (llm_rect[0] + llm_rect[2] * 0.5, llm_rect[1] + 18.0);
    h.runtime_mut().pointer_down(nd_x, nd_y);
    h.step(1.0 / 60.0);
    for i in 0..30usize {
        let t0 = Instant::now();
        h.runtime_mut()
            .pointer_move(nd_x + (i + 1) as f32 * 2.5, nd_y + (i + 1) as f32 * 1.0);
        h.step(1.0 / 60.0);
        let dt = ms(t0.elapsed());
        pan_drag_times.push(dt);
        all_times.push(dt);
    }
    h.runtime_mut().pointer_up(nd_x + 75.0, nd_y + 30.0);
    h.step(1.0 / 60.0);

    // 8b. Zoom toolbar (32f)
    let zoom_keys = [
        "perf-ng/zoom-in",
        "perf-ng/zoom-out",
        "perf-ng/zoom-fit",
        "perf-ng/zoom-reset",
    ];
    let mut zoom_times = Vec::with_capacity(32);
    for i in 0..32usize {
        let key = zoom_keys[i % zoom_keys.len()];
        let dt = click_action_frame_ms(&mut h, key);
        zoom_times.push(dt);
        all_times.push(dt);
        if key == "perf-ng/zoom-reset" {
            let has_100 = h
                .elements()
                .iter()
                .any(|e| !e.exiting && e.text.as_deref() == Some("100%"));
            assert!(has_100, "zoom-reset must restore 100% readout");
        }
    }

    // 8c. Selection & Inspector sync (30f)
    let sel_nodes = [
        ("perf-ng/node-ai-prompt", "ai-prompt"),
        ("perf-ng/node-ai-retriever", "ai-retriever"),
        ("perf-ng/node-ai-llm", "ai-llm"),
        ("perf-ng/node-ai-tool", "ai-tool"),
        ("perf-ng/node-ai-guardrail", "ai-guardrail"),
    ];
    let mut sel_times = Vec::with_capacity(30);
    for i in 0..30usize {
        let (k, expected_id) = sel_nodes[i % sel_nodes.len()];
        let dt = click_action_frame_ms(&mut h, k);
        sel_times.push(dt);
        all_times.push(dt);
        let has_id = h
            .elements()
            .iter()
            .any(|e| !e.exiting && e.text.as_deref() == Some(expected_id));
        assert!(has_id, "Inspector must sync selected node id `{expected_id}`");
    }

    // 8d. Preset switching including SubFlowPipeline (24f) + MiniMap & Shift multi-select (16f)
    let mut preset_times = Vec::with_capacity(24);
    for i in 0..24usize {
        let (key, expected_node) = match i % 3 {
            0 => ("perf-ng/preset-ScadaProcessFlow", "perf-ng/node-sc-plc"),
            1 => ("perf-ng/preset-SubFlowPipeline", "perf-ng/node-sf-grp-ingest"),
            _ => ("perf-ng/preset-AiAgentWorkflow", "perf-ng/node-ai-prompt"),
        };
        let dt = click_action_frame_ms(&mut h, key);
        preset_times.push(dt);
        all_times.push(dt);
        assert!(
            h.find(expected_node).is_some(),
            "preset switch `{key}` must mount `{expected_node}`"
        );
    }

    // Shift multi-select 3 nodes on AiAgentWorkflow (with MiniMap visible)
    let mut multi_times = Vec::with_capacity(16);
    for i in 0..16usize {
        let target = match i % 3 {
            0 => "perf-ng/node-ai-prompt",
            1 => "perf-ng/node-ai-llm",
            _ => "perf-ng/node-ai-guardrail",
        };
        let (px, py) = h.find(target).unwrap_or_else(|| panic!("missing `{target}`"));
        let t0 = Instant::now();
        h.runtime_mut().physical_input(PhysicalInput::Modifiers(Mods::SHIFT));
        h.runtime_mut().pointer_down(px, py);
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_up(px, py);
        h.step(1.0 / 60.0);
        h.runtime_mut().physical_input(PhysicalInput::Modifiers(Mods::NONE));
        let dt = ms(t0.elapsed());
        multi_times.push(dt);
        all_times.push(dt);
    }
    h.pump_frames(2, 1.0 / 60.0);
    assert!(h.next_wake().is_none(), "NodeGraph must idle at 0 FPS");

    print_stats("NodeGraph pan/drag (60f)", compute_stats(&pan_drag_times));
    print_stats("NodeGraph zoom (32f)", compute_stats(&zoom_times));
    print_stats("NodeGraph select/inspector (30f)", compute_stats(&sel_times));
    print_stats("NodeGraph preset+SubFlow (24f)", compute_stats(&preset_times));
    print_stats("NodeGraph Shift multi+MiniMap(16f)", compute_stats(&multi_times));
    print_stats("NodeGraph combined (162f)", compute_stats(&all_times));
}

#[derive(Clone, Debug)]
struct LargeGraphBenchResult {
    virtualize: bool,
    pan: Stats,
    zoom: Stats,
    search: Stats,
    combined: Stats,
    vis_init: usize,
    vis_min: usize,
    vis_max: usize,
    vis_mean: f64,
    el_init: usize,
    el_min: usize,
    el_max: usize,
    el_mean: f64,
    ws_before: f64,
    priv_before: f64,
    ws_after: f64,
    priv_after: f64,
}

fn run_large_blueprint_120_case(virtualize: bool) -> LargeGraphBenchResult {
    let doc = large_blueprint_120_preset(false);
    assert_eq!(doc.nodes.len(), 124, "expected 124 nodes (120 + 4 groups)");
    assert_eq!(
        doc.nodes.iter().filter(|n| n.is_group()).count(),
        4,
        "expected 4 nested groups"
    );
    assert_eq!(doc.edges.len(), 185, "expected 185 edges");

    let key = if virtualize { "perf-lg-virt-on" } else { "perf-lg-virt-off" };
    let (ws_before, priv_before) = sample_process_memory_mib();
    let doc_view = doc.clone();
    let mut h = RuneTestHarness::with_config(
        (),
        move |_, cx| {
            col().w_full().padding(12.0).child(
                FlowCanvas::new(key)
                    .preset(NodeGraphPreset::LargeBlueprint120)
                    .document(doc_view.clone())
                    .only_render_visible_elements(virtualize)
                    .show_presets(false)
                    .show_inspector(true)
                    .show_minimap(true)
                    .show_controls(true)
                    .height(620.0)
                    .build(cx),
            )
        },
        (1360.0, 820.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h.pump_frames(4, 1.0 / 60.0);
    h.settle_all();

    let ctrl = FlowController::new(h.store(), "", key);
    let (vis_init, total) = ctrl.visible_counts();
    assert_eq!(total, 124, "expected 124 total nodes");
    if virtualize {
        assert!(
            vis_init < total,
            "virtualization ON must cull off-screen nodes: {vis_init}/{total}"
        );
        assert!(
            h.find(&format!("{key}/viewport-stats-chip")).is_some(),
            "viewport-stats-chip must render when virtualized"
        );
    } else {
        assert_eq!(
            vis_init, total,
            "virtualization OFF must render all nodes: {vis_init}/{total}"
        );
    }

    let live_el_count = |hr: &RuneTestHarness<()>| -> usize {
        hr.elements().iter().filter(|e| !e.exiting).count()
    };
    let el_init = live_el_count(&h);

    let mut vis_min = vis_init;
    let mut vis_max = vis_init;
    let mut vis_sum = 0usize;
    let mut el_min = el_init;
    let mut el_max = el_init;
    let mut el_sum = 0usize;
    let mut sample_n = 0usize;
    let mut record_counts = |hr: &RuneTestHarness<()>, c: &FlowController| {
        let (v, _) = c.visible_counts();
        let e = live_el_count(hr);
        vis_min = vis_min.min(v);
        vis_max = vis_max.max(v);
        vis_sum += v;
        el_min = el_min.min(e);
        el_max = el_max.max(e);
        el_sum += e;
        sample_n += 1;
    };

    let mut combined_times = Vec::with_capacity(104);

    // 1. Pan across the corridor (60 frames)
    let cv = rect_of(&h, &format!("{key}/canvas"));
    let start_x = cv[0] + 540.0;
    let start_y = cv[1] + 520.0;
    let pan_before = ctrl.viewport().pan_x;
    let mut pan_times = Vec::with_capacity(60);
    h.runtime_mut().pointer_down(start_x, start_y);
    h.step(1.0 / 60.0);
    for i in 1..=60usize {
        let t0 = Instant::now();
        h.runtime_mut().pointer_move(
            start_x - i as f32 * 8.0,
            start_y - i as f32 * 8.0,
        );
        h.step(1.0 / 60.0);
        let dt = ms(t0.elapsed());
        pan_times.push(dt);
        combined_times.push(dt);
        record_counts(&h, &ctrl);
    }
    h.runtime_mut().pointer_up(start_x - 480.0, start_y - 480.0);
    h.step(1.0 / 60.0);
    assert!(
        (ctrl.viewport().pan_x - pan_before).abs() > 50.0,
        "canvas must actually pan in virtualize={virtualize} (before={pan_before}, after={})",
        ctrl.viewport().pan_x
    );

    // 2. Zoom (32 frames: 16 wheel + 16 toolbar zoom-in/zoom-out)
    let mut zoom_times = Vec::with_capacity(32);
    let center_x = cv[0] + cv[2] * 0.5;
    let center_y = cv[1] + cv[3] * 0.5;
    for i in 0..16usize {
        let sign = if (i / 4) % 2 == 0 { 1.0_f32 } else { -1.0_f32 };
        let t0 = Instant::now();
        h.runtime_mut().wheel_event(
            WheelEvent::new(0.0, sign * 120.0)
                .ticks(Some(sign))
                .at(center_x, center_y),
        );
        h.step(1.0 / 60.0);
        let dt = ms(t0.elapsed());
        zoom_times.push(dt);
        combined_times.push(dt);
        record_counts(&h, &ctrl);
    }
    let zoom_in_key = format!("{key}/zoom-in");
    let zoom_out_key = format!("{key}/zoom-out");
    for i in 0..16usize {
        let zk = if (i / 4) % 2 == 0 {
            zoom_in_key.as_str()
        } else {
            zoom_out_key.as_str()
        };
        let dt = click_action_frame_ms(&mut h, zk);
        zoom_times.push(dt);
        combined_times.push(dt);
        record_counts(&h, &ctrl);
    }

    // 3. Ctrl+F search & jump across all 6 stages (12 queries)
    let queries = [
        "s5-n19", "s0-n00", "s3-n12", "s1-n18", "s4-n07", "s2-n15",
        "s5-n02", "s0-n19", "s3-n01", "s4-n16", "s1-n05", "s2-n19",
    ];
    let mut search_times = Vec::with_capacity(queries.len());
    for q in queries {
        h.press_key_with_mods(Key::Command('f'), Mods::CTRL);
        h.step(1.0 / 60.0);
        assert!(
            h.find(&format!("{key}/search-overlay")).is_some(),
            "Ctrl+F must open search overlay for `{q}` (virtualize={virtualize})"
        );
        h.type_text(q);
        h.step(1.0 / 60.0);
        let t0 = Instant::now();
        h.press_key(Key::Enter);
        h.step(1.0 / 60.0);
        let dt = ms(t0.elapsed());
        assert_eq!(
            ctrl.selection(),
            GraphSelection::Node(q.to_owned()),
            "Ctrl+F jump must select `{q}` (virtualize={virtualize})"
        );
        assert!(
            h.find(&format!("{key}/node-{q}")).is_some(),
            "Ctrl+F jump must bring `{q}` into live node tree (virtualize={virtualize})"
        );
        search_times.push(dt);
        combined_times.push(dt);
        record_counts(&h, &ctrl);
    }

    // 4. Verify strict 0-FPS idle after all operations settle
    h.pump_until_idle(1.0 / 60.0, 40);
    for _ in 0..3 {
        h.step(1.0 / 60.0);
        assert!(
            h.next_wake().is_none() && !h.animating(),
            "LargeBlueprint120 (virtualize={virtualize}) must stay at strict 0 FPS idle (next_wake={:?}, animating={})",
            h.next_wake(),
            h.animating()
        );
    }
    h.assert_no_duplicate_keys();
    let (ws_after, priv_after) = sample_process_memory_mib();

    LargeGraphBenchResult {
        virtualize,
        pan: compute_stats(&pan_times),
        zoom: compute_stats(&zoom_times),
        search: compute_stats(&search_times),
        combined: compute_stats(&combined_times),
        vis_init,
        vis_min,
        vis_max,
        vis_mean: vis_sum as f64 / sample_n.max(1) as f64,
        el_init,
        el_min,
        el_max,
        el_mean: el_sum as f64 / sample_n.max(1) as f64,
        ws_before,
        priv_before,
        ws_after,
        priv_after,
    }
}

#[test]
#[ignore = "Sprint 20 benchmark (run with --ignored --nocapture --test-threads=1)"]
fn bench_08_node_graph_large_blueprint_120_virtualization() {
    println!("\n=== BENCH 08b: LargeBlueprint120 (124 nodes / 185 edges / 4 nested groups) ===");
    let off = run_large_blueprint_120_case(false);
    let on = run_large_blueprint_120_case(true);

    for r in [&off, &on] {
        let tag = if r.virtualize { "VIRT=ON " } else { "VIRT=OFF" };
        println!("\n--- {tag} (only_render_visible_elements={}) ---", r.virtualize);
        print_stats(&format!("{tag} pan (60f)"), r.pan);
        print_stats(&format!("{tag} zoom (32f)"), r.zoom);
        print_stats(&format!("{tag} Ctrl+F jump (12x)"), r.search);
        print_stats(&format!("{tag} combined (104f)"), r.combined);
        println!(
            "  Visible nodes / 124 : init={} | min={} | max={} | mean={:.1}",
            r.vis_init, r.vis_min, r.vis_max, r.vis_mean
        );
        println!(
            "  Live Rune elements  : init={} | min={} | max={} | mean={:.1}",
            r.el_init, r.el_min, r.el_max, r.el_mean
        );
        println!(
            "  Memory (MiB)        : WS {:.1}->{:.1} | Private {:.1}->{:.1}",
            r.ws_before, r.ws_after, r.priv_before, r.priv_after
        );
    }
    println!("\n--- Speedup Ratio (VIRT=OFF / VIRT=ON) ---");
    println!(
        "  Pan      : P50 {:.2}x | P95 {:.2}x",
        off.pan.p50 / on.pan.p50.max(1e-6),
        off.pan.p95 / on.pan.p95.max(1e-6)
    );
    println!(
        "  Zoom     : P50 {:.2}x | P95 {:.2}x",
        off.zoom.p50 / on.zoom.p50.max(1e-6),
        off.zoom.p95 / on.zoom.p95.max(1e-6)
    );
    println!(
        "  Ctrl+F   : P50 {:.2}x | P95 {:.2}x",
        off.search.p50 / on.search.p50.max(1e-6),
        off.search.p95 / on.search.p95.max(1e-6)
    );
    println!(
        "  Combined : P50 {:.2}x | P95 {:.2}x | Elements {:.2}x fewer",
        off.combined.p50 / on.combined.p50.max(1e-6),
        off.combined.p95 / on.combined.p95.max(1e-6),
        off.el_mean / on.el_mean.max(1.0)
    );
}

#[test]
#[ignore = "Sprint 14 benchmark (run with --ignored --nocapture --test-threads=1)"]
fn bench_09_charts_antd_suite() {
    println!("\n=== BENCH 09: Ant Design Charts Pillar (DualAxes/Treemap/Sankey/Stock/GeoMap) ===");

    // 9a. DualAxes hover sweep (60f)
    let mut h_da = RuneTestHarness::with_config(
        (),
        |_, cx| {
            col().w_full().padding(12.0).child(
                DualAxesChart::new(
                    "perf-da",
                    (0..8).map(|i| format!("Q{}", i + 1)).collect(),
                    vec![
                        BarSeries::new("rev", "Revenue", vec![120.0, 148.0, 162.0, 194.0, 182.0, 218.0, 236.0, 250.0]),
                        BarSeries::new("cost", "Cost", vec![84.0, 96.0, 108.0, 122.0, 118.0, 134.0, 140.0, 152.0]),
                    ],
                    vec![LineSeries::new("margin", "Margin %", vec![30.0, 35.1, 33.3, 37.1, 35.2, 38.5, 40.7, 39.2])],
                )
                .right_unit("%")
                .height(230.0)
                .build(cx),
            )
        },
        (960.0, 420.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h_da.pump_frames(3, 1.0 / 60.0);
    h_da.settle_all();
    let r = rect_of(&h_da, "perf-da/plot");
    let mut da_times = Vec::with_capacity(60);
    for i in 0..60usize {
        let px = r[0] + 10.0 + (r[2] - 20.0) * (i % 30) as f32 / 29.0;
        let t0 = Instant::now();
        h_da.runtime_mut().pointer_move(px, r[1] + r[3] * 0.5);
        h_da.step(1.0 / 60.0);
        da_times.push(ms(t0.elapsed()));
    }
    h_da.runtime_mut().pointer_move(2.0, 2.0);
    h_da.pump_frames(2, 1.0 / 60.0);
    assert!(h_da.next_wake().is_none(), "DualAxes must idle at 0 FPS");
    print_stats("DualAxes hover (60f)", compute_stats(&da_times));

    // 9b. Treemap hover & drilldown (60f)
    let mut h_tm = RuneTestHarness::with_config(
        (),
        |_, cx| {
            col().w_full().padding(12.0).child(
                TreemapChart::new(
                    "perf-tm",
                    vec![
                        TreemapNode::group(
                            "widgets",
                            "Widgets",
                            vec![
                                TreemapNode::leaf("entry", "Entry", 180.0),
                                TreemapNode::leaf("disp", "Display", 210.0),
                                TreemapNode::leaf("fb", "Feedback", 110.0),
                            ],
                        ),
                        TreemapNode::group(
                            "desktop",
                            "Desktop",
                            vec![
                                TreemapNode::leaf("grid", "Grid", 160.0),
                                TreemapNode::leaf("dock", "Dock", 90.0),
                            ],
                        ),
                        TreemapNode::leaf("charts", "Charts", 140.0),
                    ],
                )
                .height(260.0)
                .build(cx),
            )
        },
        (960.0, 420.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h_tm.pump_frames(3, 1.0 / 60.0);
    h_tm.settle_all();
    let tr = rect_of(&h_tm, "perf-tm/plot");
    let mut tm_times = Vec::with_capacity(60);
    for i in 0..60usize {
        let px = tr[0] + 12.0 + (tr[2] - 24.0) * (i % 20) as f32 / 19.0;
        let py = tr[1] + 12.0 + (tr[3] - 24.0) * ((i / 20) as f32 + 0.5) / 3.0;
        let t0 = Instant::now();
        h_tm.runtime_mut().pointer_move(px, py);
        h_tm.step(1.0 / 60.0);
        tm_times.push(ms(t0.elapsed()));
    }
    h_tm.runtime_mut().pointer_move(2.0, 2.0);
    h_tm.pump_frames(2, 1.0 / 60.0);
    assert!(h_tm.next_wake().is_none(), "Treemap must idle at 0 FPS");
    print_stats("Treemap hover (60f)", compute_stats(&tm_times));

    // 9c. Sankey hover highlight (60f)
    let mut h_sk = RuneTestHarness::with_config(
        (),
        |_, cx| {
            col().w_full().padding(12.0).child(
                SankeyChart::new(
                    "perf-sk",
                    vec![
                        SankeyNode::new("search", "Organic"),
                        SankeyNode::new("direct", "Direct"),
                        SankeyNode::new("home", "Overview"),
                        SankeyNode::new("docs", "Docs"),
                        SankeyNode::new("adopt", "Adopted"),
                    ],
                    vec![
                        SankeyLink::new("search", "home", 48.0),
                        SankeyLink::new("search", "docs", 28.0),
                        SankeyLink::new("direct", "home", 34.0),
                        SankeyLink::new("home", "docs", 54.0),
                        SankeyLink::new("docs", "adopt", 62.0),
                    ],
                )
                .height(260.0)
                .build(cx),
            )
        },
        (960.0, 420.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h_sk.pump_frames(3, 1.0 / 60.0);
    h_sk.settle_all();
    let sr = rect_of(&h_sk, "perf-sk/plot");
    let mut sk_times = Vec::with_capacity(60);
    for i in 0..60usize {
        let px = sr[0] + 10.0 + (sr[2] - 20.0) * (i % 20) as f32 / 19.0;
        let py = sr[1] + sr[3] * (0.2 + 0.6 * ((i / 20) as f32 / 2.0));
        let t0 = Instant::now();
        h_sk.runtime_mut().pointer_move(px, py);
        h_sk.step(1.0 / 60.0);
        sk_times.push(ms(t0.elapsed()));
    }
    h_sk.runtime_mut().pointer_move(2.0, 2.0);
    h_sk.pump_frames(2, 1.0 / 60.0);
    assert!(h_sk.next_wake().is_none(), "Sankey must idle at 0 FPS");
    print_stats("Sankey hover (60f)", compute_stats(&sk_times));

    // 9d. Stock / Candlestick hover sweep (60f)
    let bars: Vec<OhlcBar> = (0..24)
        .map(|i| {
            let base = 100.0 + (i as f64 * 0.4).sin() * 8.0 + i as f64 * 0.8;
            OhlcBar::new(format!("D{i:02}"), base, base + 4.0, base - 3.5, base + if i % 2 == 0 { 2.2 } else { -1.8 }, 1200.0 + i as f64 * 80.0)
        })
        .collect();
    let mut h_stk = RuneTestHarness::with_config(
        bars,
        |bars, cx| {
            col().w_full().padding(12.0).child(
                CandlestickChart::new("perf-stk", bars.clone())
                    .show_ma(true)
                    .show_volume(true)
                    .show_slider(true)
                    .height(210.0)
                    .build(cx),
            )
        },
        (960.0, 480.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h_stk.pump_frames(3, 1.0 / 60.0);
    h_stk.settle_all();
    let kr = rect_of(&h_stk, "perf-stk/plot");
    let mut stk_times = Vec::with_capacity(60);
    for i in 0..60usize {
        let px = kr[0] + 10.0 + (kr[2] - 20.0) * (i % 30) as f32 / 29.0;
        let t0 = Instant::now();
        h_stk.runtime_mut().pointer_move(px, kr[1] + kr[3] * 0.5);
        h_stk.step(1.0 / 60.0);
        stk_times.push(ms(t0.elapsed()));
    }
    h_stk.runtime_mut().pointer_move(2.0, 2.0);
    h_stk.pump_frames(2, 1.0 / 60.0);
    assert!(h_stk.next_wake().is_none(), "Stock must idle at 0 FPS");
    print_stats("Stock/Candlestick hover (60f)", compute_stats(&stk_times));

    // 9e. ChoroplethMap World/China toggle + hover sweep (60f)
    let mut h_geo = RuneTestHarness::with_config(
        (),
        |_, cx| {
            col().w_full().padding(12.0).child(
                ChoroplethMap::new("perf-geo")
                    .default_scope(GeoRegionScope::World)
                    .world_data(vec![
                        GeoRegionDatum::new("CN", 96.0),
                        GeoRegionDatum::new("US", 88.0),
                        GeoRegionDatum::new("DE", 76.0),
                        GeoRegionDatum::new("JP", 68.0),
                        GeoRegionDatum::new("AU", 42.0),
                    ])
                    .china_data(vec![
                        GeoRegionDatum::new("310000", 98.0),
                        GeoRegionDatum::new("110000", 84.0),
                        GeoRegionDatum::new("440000", 80.0),
                        GeoRegionDatum::new("510000", 49.0),
                    ])
                    .height(280.0)
                    .build(cx),
            )
        },
        (960.0, 440.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h_geo.pump_frames(3, 1.0 / 60.0);
    h_geo.settle_all();
    let gr = rect_of(&h_geo, "perf-geo/plot");
    let mut geo_times = Vec::with_capacity(60);
    for i in 0..60usize {
        let dt = if i == 20 {
            click_action_frame_ms(&mut h_geo, "perf-geo/scope-China")
        } else if i == 40 {
            click_action_frame_ms(&mut h_geo, "perf-geo/scope-World")
        } else {
            let px = gr[0] + 12.0 + (gr[2] - 24.0) * (i % 20) as f32 / 19.0;
            let py = gr[1] + gr[3] * (0.25 + 0.5 * ((i % 4) as f32 / 3.0));
            let t0 = Instant::now();
            h_geo.runtime_mut().pointer_move(px, py);
            h_geo.step(1.0 / 60.0);
            ms(t0.elapsed())
        };
        geo_times.push(dt);
    }
    h_geo.runtime_mut().pointer_move(2.0, 2.0);
    h_geo.pump_frames(2, 1.0 / 60.0);
    assert!(h_geo.next_wake().is_none(), "ChoroplethMap must idle at 0 FPS");
    print_stats("ChoroplethMap hover/scope (60f)", compute_stats(&geo_times));
}

#[test]
#[ignore = "Sprint 25 geo benchmark (run with --ignored --nocapture --test-threads=1)"]
fn bench_09b_geo_map_perf() {
    println!("\n=== BENCH 09b: Offline Vector Geo Maps (5 scenarios, 60f/30f) ===");

    let world_data = vec![
        GeoRegionDatum::new("CN", 98.0),
        GeoRegionDatum::new("US", 94.0),
        GeoRegionDatum::new("DE", 82.0),
        GeoRegionDatum::new("GB", 79.0),
        GeoRegionDatum::new("FR", 74.0),
        GeoRegionDatum::new("JP", 86.0),
        GeoRegionDatum::new("KR", 77.0),
        GeoRegionDatum::new("IN", 68.0),
        GeoRegionDatum::new("AU", 62.0),
        GeoRegionDatum::new("CA", 70.0),
        GeoRegionDatum::new("BR", 55.0),
        GeoRegionDatum::new("RU", 58.0),
    ];
    let china_data = vec![
        GeoRegionDatum::new("110000", 92.0),
        GeoRegionDatum::new("310000", 96.0),
        GeoRegionDatum::new("320000", 88.0),
        GeoRegionDatum::new("330000", 86.0),
        GeoRegionDatum::new("440000", 98.0),
        GeoRegionDatum::new("510000", 74.0),
        GeoRegionDatum::new("610000", 57.0),
        GeoRegionDatum::new("710000", 72.0),
    ];

    // 1. ChoroplethMap World (175 countries) hover (cross-region + intra-region)
    let wd1 = world_data.clone();
    let cd1 = china_data.clone();
    let mut h_world = RuneTestHarness::with_config(
        (),
        move |_, cx| {
            col().w_full().padding(12.0).child(
                ChoroplethMap::new("pg-world")
                    .default_scope(GeoRegionScope::World)
                    .world_data(wd1.clone())
                    .china_data(cd1.clone())
                    .height(360.0)
                    .build(cx),
            )
        },
        (960.0, 520.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h_world.pump_frames(3, 1.0 / 60.0);
    h_world.settle_all();
    let wr = rect_of(&h_world, "pg-world/plot");
    let mut w_hover = Vec::with_capacity(60);
    for i in 0..60usize {
        // First 30 frames sweep across countries; last 30 wiggle intra-region over central China/Eurasia.
        let (px, py) = if i < 30 {
            (
                wr[0] + 20.0 + (wr[2] - 40.0) * (i as f32 / 29.0),
                wr[1] + wr[3] * (0.28 + 0.42 * ((i % 4) as f32 / 3.0)),
            )
        } else {
            let j = (i - 30) as f32;
            (
                wr[0] + wr[2] * 0.76 + (j * 0.5).sin() * 6.0,
                wr[1] + wr[3] * 0.42 + (j * 0.4).cos() * 4.0,
            )
        };
        let t0 = Instant::now();
        h_world.runtime_mut().pointer_move(px, py);
        h_world.step(1.0 / 60.0);
        w_hover.push(ms(t0.elapsed()));
    }
    h_world.runtime_mut().pointer_move(2.0, 2.0);
    h_world.pump_frames(2, 1.0 / 60.0);
    assert!(h_world.next_wake().is_none(), "World ChoroplethMap must idle at 0 FPS");
    print_stats("World (175) hover (60f)", compute_stats(&w_hover));

    // 2. ChoroplethMap China (34 provinces + SCS) hover (60f)
    h_world.click_key("pg-world/scope-China");
    h_world.pump_frames(3, 1.0 / 60.0);
    h_world.settle_all();
    let cr = rect_of(&h_world, "pg-world/plot");
    let mut c_hover = Vec::with_capacity(60);
    for i in 0..60usize {
        let px = cr[0] + cr[2] * (0.22 + 0.56 * ((i % 20) as f32 / 19.0));
        let py = cr[1] + cr[3] * (0.22 + 0.52 * ((i / 20) as f32 / 2.0));
        let t0 = Instant::now();
        h_world.runtime_mut().pointer_move(px, py);
        h_world.step(1.0 / 60.0);
        c_hover.push(ms(t0.elapsed()));
    }
    h_world.runtime_mut().pointer_move(2.0, 2.0);
    h_world.pump_frames(2, 1.0 / 60.0);
    assert!(h_world.next_wake().is_none(), "China ChoroplethMap must idle at 0 FPS");
    print_stats("China (34+SCS) hover (60f)", compute_stats(&c_hover));

    // 3. ChoroplethMap World drag pan (60f)
    h_world.click_key("pg-world/scope-World");
    h_world.pump_frames(3, 1.0 / 60.0);
    h_world.settle_all();
    let pr = rect_of(&h_world, "pg-world/plot");
    let (px0, py0) = (pr[0] + pr[2] * 0.5, pr[1] + pr[3] * 0.5);
    h_world.runtime_mut().pointer_down(px0, py0);
    h_world.step(1.0 / 60.0);
    let mut pan_times = Vec::with_capacity(60);
    for i in 0..60usize {
        let dx = (i as f32 * 0.25).sin() * 90.0;
        let dy = (i as f32 * 0.18).cos() * 45.0;
        let t0 = Instant::now();
        h_world.runtime_mut().pointer_move(px0 + dx, py0 + dy);
        h_world.step(1.0 / 60.0);
        pan_times.push(ms(t0.elapsed()));
    }
    h_world.runtime_mut().pointer_up(px0, py0);
    h_world.pump_frames(2, 1.0 / 60.0);
    assert!(h_world.next_wake().is_none(), "World drag pan must idle at 0 FPS");
    print_stats("World (175) drag pan (60f)", compute_stats(&pan_times));

    // 4. ChoroplethMap World wheel zoom (30f in/out)
    let mut zoom_times = Vec::with_capacity(30);
    for i in 0..30usize {
        let ticks = if i < 15 { 1.0 } else { -1.0 };
        let dy = if i < 15 { 120.0 } else { -120.0 };
        let t0 = Instant::now();
        h_world
            .runtime_mut()
            .wheel_event(WheelEvent::new(0.0, dy).ticks(Some(ticks)).at(px0 + 40.0, py0 - 20.0));
        h_world.step(1.0 / 60.0);
        zoom_times.push(ms(t0.elapsed()));
    }
    h_world.pump_frames(2, 1.0 / 60.0);
    assert!(h_world.next_wake().is_none(), "World wheel zoom must idle at 0 FPS");
    print_stats("World (175) wheel zoom (30f)", compute_stats(&zoom_times));

    // 5. GeoScatterMap World hover (30f) + pulse animation (15f) + pulse OFF 0-FPS idle
    let mut h_gs = RuneTestHarness::with_config(
        (),
        |_, cx| {
            col().w_full().padding(12.0).child(
                GeoScatterMap::new(
                    "pg-scatter",
                    vec![
                        GeoPointDatum::new("bj", "Beijing", 116.41, 39.90, 92.0),
                        GeoPointDatum::new("sh", "Shanghai", 121.47, 31.23, 98.0),
                        GeoPointDatum::new("sz", "Shenzhen", 114.06, 22.54, 86.0),
                        GeoPointDatum::new("tyo", "Tokyo", 139.69, 35.69, 88.0),
                        GeoPointDatum::new("lon", "London", -0.13, 51.51, 80.0),
                        GeoPointDatum::new("nyc", "New York", -74.01, 40.71, 90.0),
                        GeoPointDatum::new("sfo", "San Francisco", -122.42, 37.77, 87.0),
                        GeoPointDatum::new("syd", "Sydney", 151.21, -33.87, 62.0),
                    ],
                )
                .default_scope(GeoRegionScope::World)
                .show_animation_toggle(true)
                .fly_lines(vec![
                    GeoFlyLine::new(121.47, 31.23, -122.42, 37.77).label("SH->SFO").value(148.0),
                    GeoFlyLine::new(121.47, 31.23, -0.13, 51.51).label("SH->LON").value(126.0),
                    GeoFlyLine::new(116.41, 39.90, -74.01, 40.71).label("BJ->NYC").value(132.0),
                    GeoFlyLine::new(114.06, 22.54, 151.21, -33.87).label("SZ->SYD").value(91.0),
                ])
                .height(360.0)
                .build(cx),
            )
        },
        (960.0, 520.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h_gs.pump_frames(3, 1.0 / 60.0);
    h_gs.settle_all();
    assert!(h_gs.next_wake().is_none(), "GeoScatterMap must idle at 0 FPS by default");
    let sr = rect_of(&h_gs, "pg-scatter/plot");
    let mut gs_hover = Vec::with_capacity(30);
    for i in 0..30usize {
        let px = sr[0] + 24.0 + (sr[2] - 48.0) * (i as f32 / 29.0);
        let py = sr[1] + sr[3] * (0.28 + 0.36 * ((i % 3) as f32 / 2.0));
        let t0 = Instant::now();
        h_gs.runtime_mut().pointer_move(px, py);
        h_gs.step(1.0 / 60.0);
        gs_hover.push(ms(t0.elapsed()));
    }
    h_gs.click_key("pg-scatter/anim-toggle");
    h_gs.pump_frames(2, 1.0 / 60.0);
    let mut gs_pulse = Vec::with_capacity(15);
    for _ in 0..15 {
        let t0 = Instant::now();
        h_gs.step(1.0 / 60.0);
        gs_pulse.push(ms(t0.elapsed()));
    }
    h_gs.click_key("pg-scatter/anim-toggle");
    h_gs.runtime_mut().pointer_move(2.0, 2.0);
    h_gs.pump_frames(2, 1.0 / 60.0);
    assert!(h_gs.next_wake().is_none(), "GeoScatterMap pulse OFF must return to strict 0 FPS");
    print_stats("GeoScatter hover (30f)", compute_stats(&gs_hover));
    print_stats("GeoScatter pulse (15f)", compute_stats(&gs_pulse));
}

#[test]
#[ignore = "Sprint 14 benchmark (run with --ignored --nocapture --test-threads=1)"]
fn bench_10_dev_workbench_ide() {
    println!("\n=== BENCH 10: Dev Workbench IDE (SplitWorkspace + Terminal + 100k Log Regex) ===");
    let mut rt = build_app().headless_runtime((1280.0, 900.0), Env::new(false, 1.0));
    rt.state.open_doc("dev-workbench");
    rt.invalidate();
    for _ in 0..4 {
        rt.frame(1.0 / 60.0);
    }

    // 10a. SplitWorkspace horizontal sash drag (40f)
    let sash_rect = rt
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some("ws-wb-split/split/wb-horiz/sash/0"))
        .expect("ws-wb-split/split/wb-horiz/sash/0")
        .rect;
    let (sx, sy) = (sash_rect[0] + sash_rect[2] * 0.5, sash_rect[1] + sash_rect[3] * 0.5);
    let mut sash_times = Vec::with_capacity(40);
    rt.pointer_down(sx, sy);
    rt.frame(1.0 / 60.0);
    for i in 0..40usize {
        let dx = (i as f32 * 0.3).sin() * 36.0;
        let t0 = Instant::now();
        rt.pointer_move(sx + dx, sy);
        rt.frame(1.0 / 60.0);
        sash_times.push(ms(t0.elapsed()));
    }
    rt.pointer_up(sx, sy);
    rt.frame(1.0 / 60.0);
    print_stats("DevWB SplitWorkspace sash (40f)", compute_stats(&sash_times));

    // 10b. TerminalPanel command entry & Enter execution (20 commands)
    let term_rect = rt
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some("wb-term/input"))
        .expect("wb-term/input")
        .rect;
    rt.pointer_down(term_rect[0] + 12.0, term_rect[1] + term_rect[3] * 0.5);
    rt.frame(1.0 / 60.0);
    rt.pointer_up(term_rect[0] + 12.0, term_rect[1] + term_rect[3] * 0.5);
    rt.frame(1.0 / 60.0);
    let cmds = ["status", "metrics", "ls", "help"];
    let mut term_times = Vec::with_capacity(20);
    for i in 0..20usize {
        let cmd = cmds[i % cmds.len()];
        let t0 = Instant::now();
        type_text(&mut rt, cmd);
        press_key(&mut rt, Key::Enter);
        rt.frame(1.0 / 60.0);
        term_times.push(ms(t0.elapsed()));
    }
    print_stats("DevWB TerminalPanel cmds (20x)", compute_stats(&term_times));

    assert!(settle_idle_or_note(&mut rt, false), "dev-workbench must idle at 0 FPS");

    // 10c. LogViewer 100k regex filter + scroll
    let mut h_log = RuneTestHarness::with_config(
        (),
        |_, cx| {
            col().w_full().padding(8.0).child(
                LogViewer::new(
                    "perf-log-rx",
                    LogDataSource::Indexed {
                        len: 100_000,
                        version: 1,
                        get: Rc::new(generate_demo_log_entry),
                    },
                )
                .height(420.0)
                .build(cx),
            )
        },
        (960.0, 620.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h_log.pump_frames(4, 1.0 / 60.0);
    h_log.settle_all();
    h_log.click_key("perf-log-rx/regex-btn");
    h_log.pump_frames(2, 1.0 / 60.0);
    let (qx, qy) = h_log.find("perf-log-rx/search").expect("log search input");
    h_log.runtime_mut().pointer_down(qx, qy);
    h_log.step(1.0 / 60.0);
    h_log.runtime_mut().pointer_up(qx, qy);
    h_log.step(1.0 / 60.0);
    let mut rx_times = Vec::with_capacity(10);
    let patterns = ["ERROR|WARN", "timeout.*\\d+", "req-1\\d{2}", "gateway", "pool"];
    for i in 0..10usize {
        if i > 0 {
            h_log.click_key("perf-log-rx/search-clear");
            h_log.step(1.0 / 60.0);
            h_log.runtime_mut().pointer_down(qx, qy);
            h_log.step(1.0 / 60.0);
            h_log.runtime_mut().pointer_up(qx, qy);
            h_log.step(1.0 / 60.0);
        }
        let pat = patterns[i % patterns.len()];
        let t0 = Instant::now();
        h_log.type_text(pat);
        h_log.step(1.0 / 60.0);
        rx_times.push(ms(t0.elapsed()));
    }
    print_stats("LogViewer 100k regex filter (10x)", compute_stats(&rx_times));
    let vp_rect = rect_of(&h_log, "perf-log-rx/scroll");
    let (lx, ly) = (vp_rect[0] + vp_rect[2] * 0.5, vp_rect[1] + vp_rect[3] * 0.5);
    h_log.runtime_mut().pointer_move(lx, ly);
    h_log.step(1.0 / 60.0);
    let mut rxs_times = Vec::with_capacity(60);
    for _ in 0..60 {
        let t0 = Instant::now();
        h_log.runtime_mut().wheel(lx, ly, -180.0);
        h_log.step(1.0 / 60.0);
        rxs_times.push(ms(t0.elapsed()));
    }
    print_stats("LogViewer 100k regex scroll (60f)", compute_stats(&rxs_times));
    assert!(h_log.next_wake().is_none(), "LogViewer regex mode must idle at 0 FPS");
}

#[test]
#[ignore = "Sprint 14 benchmark (run with --ignored --nocapture --test-threads=1)"]
fn bench_11_industrial_switches_pid_scada() {
    println!("\n=== BENCH 11: Industrial Switches + PIDFaceplate + SCADA Dashboard ===");

    // 11a. Physical-travel switches drag + PIDFaceplate updates (60f)
    let mut h_sw = RuneTestHarness::with_config(
        (),
        |_, cx| {
            row()
                .w_full()
                .gap(12.0)
                .items_start()
                .padding(12.0)
                .child(SafetySwitch::new("psw-safe").show_telemetry(true).build(cx))
                .child(CircuitBreaker::new("psw-brk").rated_amps(400).show_telemetry(true).build(cx))
                .child(ToggleSwitch::new("psw-tog").mode(ToggleMode::ThreePosition).show_telemetry(true).build(cx))
                .child(LinearFader::new("psw-fader").value(40.0).build(cx))
                .child(PIDFaceplate::new("psw-pid").unit("°C").build(cx))
        },
        (1240.0, 480.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h_sw.pump_frames(3, 1.0 / 60.0);
    h_sw.settle_all();

    let cov_r = rect_of(&h_sw, "psw-safe/cover");
    let (cx0, cy0) = (cov_r[0] + cov_r[2] * 0.5, cov_r[1] + cov_r[3] * 0.8);
    let mut sw_times = Vec::with_capacity(40);
    h_sw.runtime_mut().pointer_down(cx0, cy0);
    h_sw.step(1.0 / 60.0);
    for i in 0..40usize {
        let t0 = Instant::now();
        h_sw.runtime_mut().pointer_move(cx0, cy0 - (i as f32 * 1.4));
        h_sw.step(1.0 / 60.0);
        sw_times.push(ms(t0.elapsed()));
    }
    h_sw.runtime_mut().pointer_up(cx0, cy0 - 54.0);
    h_sw.step(1.0 / 60.0);
    print_stats("SafetySwitch cover drag (40f)", compute_stats(&sw_times));

    let mut pid_times = Vec::with_capacity(30);
    for i in 0..30usize {
        let key = if i % 3 == 0 {
            "psw-pid/kp-inc"
        } else if i % 3 == 1 {
            "psw-pid/ki-dec"
        } else {
            "psw-pid/sim-step"
        };
        pid_times.push(click_action_frame_ms(&mut h_sw, key));
    }
    print_stats("PIDFaceplate SP/step (30x)", compute_stats(&pid_times));
    assert!(h_sw.next_wake().is_none(), "Industrial switches & paused PID must idle at 0 FPS");

    // 11b. Full SCADA Dashboard frame benchmark (60f theme/reflow updates)
    let mut rt = build_app().headless_runtime((1280.0, 900.0), Env::new(false, 1.0));
    rt.state.open_doc("ind-scada-dashboard");
    rt.invalidate();
    for _ in 0..4 {
        rt.frame(1.0 / 60.0);
    }
    let mut scada_times = Vec::with_capacity(60);
    for _ in 0..60 {
        let t0 = Instant::now();
        rt.invalidate();
        rt.frame(1.0 / 60.0);
        scada_times.push(ms(t0.elapsed()));
    }
    print_stats("SCADA Dashboard full frame (60f)", compute_stats(&scada_times));
    assert!(settle_idle_or_note(&mut rt, false), "ind-scada-dashboard must idle at 0 FPS");
}

#[test]
#[ignore = "Sprint 14 benchmark (run with --ignored --nocapture --test-threads=1)"]
fn bench_12_signal_dsp_suite() {
    println!("\n=== BENCH 12: Signal & DSP Pillar (2048 FFT / STFT / Logic / Bode) ===");

    // 12a. 2048-point Radix-2 FFT (200 iterations)
    let sig_2048 = synthesize_multitone_signal(2048, 16_384.0, 1000.0, 0.095, 0.048, 0.002);
    let mut fft_times = Vec::with_capacity(200);
    for _ in 0..200 {
        let t0 = Instant::now();
        let res = compute_fft_spectrum(&sig_2048, 16_384.0, 2048, WindowFunction::Hann, 4);
        let dt = ms(t0.elapsed());
        assert_eq!(res.mag_dbfs.len(), 1025);
        fft_times.push(dt);
    }
    let fft_stats = compute_stats(&fft_times);
    print_stats("Radix-2 FFT 2048-pt (200x)", fft_stats);
    println!("  FFT 2048 P50={:.1} µs | P95={:.1} µs", fft_stats.p50 * 1000.0, fft_stats.p95 * 1000.0);

    // 12b. STFT Spectrogram computation (50 iterations) + widget colormap switch (30f)
    let chirp = synthesize_chirp_signal(6144, 16_384.0, 250.0, 6200.0);
    let mut stft_times = Vec::with_capacity(50);
    let mut stft_data = None;
    for _ in 0..50 {
        let t0 = Instant::now();
        let d = compute_stft(&chirp, 16_384.0, 256, 64, WindowFunction::Hann, -100.0, 0.0);
        let dt = ms(t0.elapsed());
        stft_times.push(dt);
        stft_data = Some(d);
    }
    print_stats("STFT 6144/256/64 (50x)", compute_stats(&stft_times));

    let stft_v = stft_data.unwrap();
    let mut h_sg = RuneTestHarness::with_config(
        stft_v,
        |data, cx| {
            col().w_full().padding(12.0).child(
                Spectrogram::from_data("perf-sg", data.clone())
                    .colormap(ScientificColormap::Viridis)
                    .height(220.0)
                    .build(cx),
            )
        },
        (960.0, 380.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h_sg.pump_frames(3, 1.0 / 60.0);
    h_sg.settle_all();
    let sgr = rect_of(&h_sg, "perf-sg-surface");
    let mut sg_hover = Vec::with_capacity(60);
    for i in 0..60usize {
        let px = sgr[0] + 8.0 + (sgr[2] - 16.0) * (i % 30) as f32 / 29.0;
        let py = sgr[1] + sgr[3] * (0.2 + 0.6 * ((i / 30) as f32));
        let t0 = Instant::now();
        h_sg.runtime_mut().pointer_move(px, py);
        h_sg.step(1.0 / 60.0);
        sg_hover.push(ms(t0.elapsed()));
    }
    h_sg.runtime_mut().pointer_move(2.0, 2.0);
    h_sg.pump_frames(2, 1.0 / 60.0);
    assert!(h_sg.next_wake().is_none(), "Spectrogram must idle at 0 FPS");
    print_stats("Spectrogram hover (60f)", compute_stats(&sg_hover));

    // 12c. LogicAnalyzer protocol decoders (200x SPI+I2C+UART) + widget switch (24f)
    let (spi_ch, _, _) = synthesize_spi_capture(8);
    let (i2c_ch, _, _) = synthesize_i2c_capture(8);
    let (uart_ch, _, _) = synthesize_uart_capture(8);
    let mut dec_times = Vec::with_capacity(200);
    for _ in 0..200 {
        let t0 = Instant::now();
        let b1 = decode_spi(&spi_ch[0].samples, &spi_ch[1].samples, &spi_ch[2].samples, &spi_ch[3].samples);
        let b2 = decode_i2c(&i2c_ch[0].samples, &i2c_ch[1].samples);
        let b3 = decode_uart(&uart_ch[0].samples, 8, 0);
        let dt = ms(t0.elapsed());
        assert!(!b1.is_empty() && !b2.is_empty() && !b3.is_empty());
        dec_times.push(dt);
    }
    print_stats("Logic decode SPI+I2C+UART (200x)", compute_stats(&dec_times));

    let mut h_la = RuneTestHarness::with_config(
        (),
        |_, cx| {
            col().w_full().padding(12.0).child(
                LogicAnalyzer::new("perf-la")
                    .protocol(LogicProtocol::Spi)
                    .channel_count(8)
                    .height(260.0)
                    .build(cx),
            )
        },
        (960.0, 420.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h_la.pump_frames(3, 1.0 / 60.0);
    h_la.settle_all();
    let protos = ["perf-la-proto-I2C", "perf-la-proto-UART", "perf-la-proto-SPI"];
    let mut la_times = Vec::with_capacity(24);
    for i in 0..24usize {
        la_times.push(click_action_frame_ms(&mut h_la, protos[i % protos.len()]));
    }
    assert!(h_la.next_wake().is_none(), "LogicAnalyzer must idle at 0 FPS");
    print_stats("LogicAnalyzer proto switch (24x)", compute_stats(&la_times));

    // 12d. BodePlot margin solve + linked hover sweep (60f)
    let bode_pts = pid_loop_bode(14.0, 120.0, 950.0, 3200.0, 240);
    let m = compute_bode_margins(&bode_pts);
    assert!(m.gain_margin_db.is_some() && m.phase_margin_deg.is_some());
    let mut h_bd = RuneTestHarness::with_config(
        bode_pts,
        |pts, cx| {
            col().w_full().padding(12.0).child(
                BodePlot::new("perf-bd", pts.clone())
                    .heights(140.0, 130.0)
                    .build(cx),
            )
        },
        (960.0, 460.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h_bd.pump_frames(3, 1.0 / 60.0);
    h_bd.settle_all();
    let br = rect_of(&h_bd, "perf-bd-mag-surf");
    let mut bd_times = Vec::with_capacity(60);
    for i in 0..60usize {
        let px = br[0] + 10.0 + (br[2] - 20.0) * (i % 30) as f32 / 29.0;
        let t0 = Instant::now();
        h_bd.runtime_mut().pointer_move(px, br[1] + br[3] * 0.5);
        h_bd.step(1.0 / 60.0);
        bd_times.push(ms(t0.elapsed()));
    }
    h_bd.runtime_mut().pointer_move(2.0, 2.0);
    h_bd.pump_frames(2, 1.0 / 60.0);
    assert!(h_bd.next_wake().is_none(), "BodePlot must idle at 0 FPS");
    print_stats("BodePlot linked hover (60f)", compute_stats(&bd_times));
}
