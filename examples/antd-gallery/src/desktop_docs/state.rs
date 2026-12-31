//! Reactive state owned by the 6 Desktop Suite documentation pages and integrated workbench.

use std::collections::HashMap;
use std::path::PathBuf;

use antd_rune::desktop::{
    BlockVariant, CaptionStyle, CropRect, DockTabState, GridPin, GridSortState, MagnifierSample,
    MagnifierShape, MarkdownVariant, MermaidHover, MermaidTheme, MermaidVariant, PlatformTarget,
    PropertyAlign, PropertyValue, SplitAxis, VideoControlsLayout, WorkspaceNode,
};
use antd_rune::{NotificationPlacement, NotificationShowMode, NotificationTransition};
use rune::{Pixels, SurfaceFit, TextEdit};

/// `Clone` + `Debug` wrapper around `rune::Pixels` for gallery state structs.
#[derive(Clone)]
pub struct DebugPixels(pub Pixels);

impl std::fmt::Debug for DebugPixels {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DebugPixels").finish()
    }
}

fn build_demo_chart_pixels() -> DebugPixels {
    let (w, h) = (360u32, 220u32);
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let checker = ((x / 18) + (y / 18)) % 2 == 0;
            let mut r = if checker { 244 } else { 232 };
            let mut g = if checker { 247 } else { 238 };
            let mut b = if checker { 252 } else { 246 };
            // Smooth horizon spectrum band
            if (20..108).contains(&y) && (20..340).contains(&x) {
                let u = (x - 20) as f32 / 320.0;
                let v = (y - 20) as f32 / 88.0;
                r = (22.0 + 210.0 * u * (1.0 - 0.35 * v)).round() as u8;
                g = (119.0 + 110.0 * (1.0 - u) + 40.0 * v).min(255.0).round() as u8;
                b = (255.0 - 150.0 * u).round() as u8;
            }
            // Crisp Ant Design swatch blocks (#1677FF, #52C41A, #FAAD14, #FF4D4F)
            if (128..198).contains(&y) {
                if (24..96).contains(&x) {
                    (r, g, b) = (0x16, 0x77, 0xFF);
                } else if (108..180).contains(&x) {
                    (r, g, b) = (0x52, 0xC4, 0x1A);
                } else if (192..264).contains(&x) {
                    (r, g, b) = (0xFA, 0xAD, 0x14);
                } else if (276..336).contains(&x) {
                    (r, g, b) = (0xFF, 0x4D, 0x4F);
                }
            }
            // 1px crosshair reticle around (180, 64)
            if (x == 180 && (46..82).contains(&y)) || (y == 64 && (162..198).contains(&x)) {
                (r, g, b) = (255, 255, 255);
            }
            rgba.extend_from_slice(&[r, g, b, 255]);
        }
    }
    DebugPixels(Pixels::from_rgba(w, h, rgba))
}

#[cfg(not(target_arch = "wasm32"))]
const DEMO_VIDEO_MP4: &[u8] = include_bytes!("../../assets/demo_video.mp4");

fn materialize_demo_video_path() -> Option<PathBuf> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::sync::atomic::{AtomicU64, Ordering};

        static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

        let dir = std::env::temp_dir();
        let path = dir.join("antd-rune-gallery-demo-video-v2.mp4");
        let expected_len = DEMO_VIDEO_MP4.len() as u64;
        if std::fs::metadata(&path).is_ok_and(|m| m.len() == expected_len) {
            return Some(path);
        }

        // Write to a unique sibling file then atomically rename so parallel tests and
        // Windows file-sharing checks never collide on the target path.
        let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let tmp = dir.join(format!(
            "antd-rune-gallery-demo-video-v2-{}-{seq}.tmp",
            std::process::id()
        ));
        if std::fs::write(&tmp, DEMO_VIDEO_MP4).is_err() {
            let _ = std::fs::remove_file(&tmp);
            return std::fs::metadata(&path)
                .is_ok_and(|m| m.len() == expected_len)
                .then_some(path);
        }
        if std::fs::rename(&tmp, &path).is_err() {
            let _ = std::fs::remove_file(&tmp);
            if !std::fs::metadata(&path).is_ok_and(|m| m.len() == expected_len) {
                return None;
            }
        }
        Some(path)
    }
    #[cfg(target_arch = "wasm32")]
    {
        None
    }
}

fn build_demo_video_poster() -> DebugPixels {
    let (w, h) = (480u32, 270u32);
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        let v = y as f32 / h as f32;
        for x in 0..w {
            let u = x as f32 / w as f32;
            let dx1 = u - 0.68;
            let dy1 = (v - 0.44) * (h as f32 / w as f32);
            let glow1 = (-(dx1 * dx1 + dy1 * dy1) * 6.5).exp();
            let dx2 = u - 0.30;
            let dy2 = (v - 0.60) * (h as f32 / w as f32);
            let glow2 = (-(dx2 * dx2 + dy2 * dy2) * 8.5).exp();

            let mut r = (10.0 + glow1 * 22.0 * 0.55 + glow2 * 56.0 * 0.35).clamp(0.0, 255.0);
            let mut g = (18.0 + glow1 * 119.0 * 0.55 + glow2 * 189.0 * 0.35).clamp(0.0, 255.0);
            let mut b = (38.0 + glow1 * 255.0 * 0.55 + glow2 * 248.0 * 0.35).clamp(0.0, 255.0);

            // Subtle architectural grid lines
            if (x >= 30 && x < w - 24 && (x - 30) % 48 == 0 && y >= 36 && y < h - 54)
                || (y >= 44 && y < h - 54 && (y - 44) % 36 == 0 && x >= 24 && x < w - 24)
            {
                r = (r + 14.0).min(255.0);
                g = (g + 16.0).min(255.0);
                b = (b + 20.0).min(255.0);
            }

            // Dual glowing sine telemetry curves
            if (36..w - 36).contains(&x) {
                let nx = (x - 36) as f32 / (w - 72) as f32;
                let env = (nx * std::f32::consts::PI).sin();
                let y1 = h as f32 * 0.55 + (nx * 10.0).sin() * 32.0 * env + (nx * 18.0).cos() * 10.0 * env;
                let y2 = h as f32 * 0.55 + (nx * 8.0).cos() * 24.0 * env;
                let d1 = (y as f32 - y1).abs();
                let d2 = (y as f32 - y2).abs();
                if d1 < 2.2 {
                    let a = (1.0 - d1 / 2.2).clamp(0.0, 1.0);
                    r = r * (1.0 - a) + 22.0 * a;
                    g = g * (1.0 - a) + 119.0 * a;
                    b = b * (1.0 - a) + 255.0 * a;
                } else if d2 < 1.8 {
                    let a = (1.0 - d2 / 1.8).clamp(0.0, 1.0) * 0.8;
                    r = r * (1.0 - a) + 56.0 * a;
                    g = g * (1.0 - a) + 189.0 * a;
                    b = b * (1.0 - a) + 248.0 * a;
                }
            }

            // Subtle chapter progress bars near bottom-left
            if (h - 74..h - 68).contains(&y) {
                for c_idx in 0..3u32 {
                    let bx0 = 32 + c_idx * 86;
                    let bx1 = bx0 + 76;
                    if x >= bx0 && x < bx1 {
                        if c_idx == 0 {
                            (r, g, b) = (22.0, 119.0, 255.0);
                        } else {
                            r = (r + 42.0).min(255.0);
                            g = (g + 46.0).min(255.0);
                            b = (b + 54.0).min(255.0);
                        }
                    }
                }
            }

            rgba.extend_from_slice(&[r as u8, g as u8, b as u8, 255]);
        }
    }
    DebugPixels(Pixels::from_rgba(w, h, rgba))
}

/// Telemetry row used by the `VirtualDataGrid` showcase (100k-row demo & interactive cell demo).
#[derive(Clone, Debug)]
pub struct GridServiceRow {
    pub id: String,
    pub index: usize,
    pub service: &'static str,
    pub region: &'static str,
    pub tier: &'static str,
    pub status: &'static str,
    pub latency_ms: u32,
    pub qps: u32,
    pub disabled: bool,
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

impl GridServiceRow {
    pub fn write_id(index: usize, out: &mut String) {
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

    pub fn synth(index: usize) -> Self {
        let mut id = String::with_capacity(10);
        Self::write_id(index, &mut id);
        Self {
            id,
            index,
            service: SERVICES[index % SERVICES.len()],
            region: REGIONS[(index / 3) % REGIONS.len()],
            tier: TIERS[(index / 7) % TIERS.len()],
            status: STATUSES[(index / 11) % STATUSES.len()],
            latency_ms: ((index * 17 + 12) % 180) as u32 + 4,
            qps: ((index * 97 + 420) % 9800) as u32,
            disabled: index % 19 == 18,
        }
    }
}

/// Default nested split/dock workspace layout shared by the showcase & workbench.
pub fn default_dock_layout() -> WorkspaceNode {
    WorkspaceNode::split(
        "root",
        SplitAxis::Horizontal,
        vec![
            WorkspaceNode::dock(
                "explorer",
                vec![
                    DockTabState::new("files", "Files").closable(false),
                    DockTabState::new("outline", "Outline").closable(true),
                ],
            ),
            WorkspaceNode::split(
                "right-col",
                SplitAxis::Vertical,
                vec![
                    WorkspaceNode::dock(
                        "editor",
                        vec![
                            DockTabState::new("main-rs", "main.rs").closable(true),
                            DockTabState::new("layout-json", "layout.json").closable(true),
                        ],
                    ),
                    WorkspaceNode::dock(
                        "console",
                        vec![
                            DockTabState::new("terminal", "Output").closable(true),
                            DockTabState::new("problems", "Problems").closable(true),
                        ],
                    ),
                ],
            )
            .with_ratios(vec![0.68, 0.32])
            .with_min_sizes(vec![120.0, 96.0])
            .with_collapsible(vec![false, true]),
        ],
    )
    .with_ratios(vec![0.35, 0.65])
    .with_min_sizes(vec![210.0, 280.0])
    .with_collapsible(vec![true, false])
}

/// Interactive state for all 6 Desktop Suite pages and the integrated Desktop Workbench overview.
#[derive(Clone, Debug)]
pub struct DesktopShowcaseState {
    // 1. TitleBar / WindowFrame
    pub caption_style: CaptionStyle,
    pub window_focused: bool,
    pub window_maximized: bool,
    pub mac_window_focused: bool,
    pub active_win_tab: String,
    pub window_action_log: Vec<String>,

    // 2. ContextMenu
    pub cm_show_ruler: bool,
    pub cm_word_wrap: bool,
    pub cm_density_choice: String,
    pub cm_last_action: String,
    pub cm_action_log: Vec<String>,

    // 3. CommandPalette & Shortcuts
    pub palette_open: bool,
    pub palette_last_cmd: String,
    pub palette_platform: PlatformTarget,
    pub shortcut_scope_mode: String,
    pub shortcut_last_trigger: String,
    pub wb_palette_open: bool,

    // 4. FilePicker / DirectoryPicker / PathInput / FileDropZone
    pub picked_files: Vec<PathBuf>,
    pub picked_dir: Option<PathBuf>,
    pub path_edit: TextEdit,
    pub path_error: Option<String>,
    pub dropped_files: Vec<PathBuf>,
    pub drop_error: Option<String>,

    // 5. VirtualDataGrid
    pub grid_row_count: usize,
    pub grid_selected: Vec<usize>,
    pub grid_sort: Option<GridSortState>,
    pub grid_widths: HashMap<String, f32>,
    pub grid_pins: HashMap<String, GridPin>,
    pub grid_filters: HashMap<String, Vec<String>>,
    pub grid_last_tsv: String,
    pub grid_tier_overrides: HashMap<usize, String>,
    pub grid_quick: TextEdit,
    pub grid_edit_cells: HashMap<String, String>,
    pub grid_full_row_edit: bool,
    pub grid_loading: bool,
    pub finance: crate::desktop_docs::data_grid_finance::FinanceLiveState,
    pub hr: crate::desktop_docs::data_grid_hr::HrOrgState,
    pub inventory: crate::desktop_docs::data_grid_inventory::InventoryState,
    pub wb_grid_selected: Vec<usize>,
    pub wb_grid_sort: Option<GridSortState>,

    // 6. SplitWorkspace / DockPanel
    pub dock_layout: WorkspaceNode,
    pub dock_saved_json: String,
    pub dock_panel_active: String,
    pub dock_panel_maximized: bool,
    pub dock_panel_collapsed: bool,
    pub dock_last_event: String,
    pub wb_layout: WorkspaceNode,
    // 7-8. FloatingBlock & ConfettiCannon
    pub fb_like_count: usize,
    pub fb_boost_count: usize,

    // 9. PropertyGrid
    pub pg_values: HashMap<String, PropertyValue>,
    pub pg_active_key: String,
    pub pg_label_width: f32,
    pub pg_dense_mode: bool,

    // 10. CompareSlider & PreviewSlider
    pub cmp_ratio: f32,
    pub cmp_vertical_ratio: f32,
    pub preview_val: f64,
    pub preview_hover: Option<f64>,

    // 11. TimeBar
    pub tb_window: (i64, i64),
    pub tb_selected_ms: i64,
    pub tb_last_hotspot: String,
    pub tb_apm_window: (i64, i64),
    pub tb_apm_selected_ms: i64,
    pub tb_apm_track: String,
    pub tb_apm_last_event: String,
    pub tb_apm_show_sidebar: bool,
    pub tb_nvr_window: (i64, i64),
    pub tb_nvr_selected_ms: i64,
    pub tb_nvr_track: String,
    pub tb_nvr_last_event: String,
    pub tb_nvr_ch4_offline: bool,
    pub tb_media_window: (i64, i64),
    pub tb_media_selected_ms: i64,
    pub tb_media_track: String,
    pub tb_media_last_clip: String,
    pub tb_media_mute_bgm: bool,

    // 12. Magnifier & ScreenshotOverlay
    pub magnifier_pixels: DebugPixels,
    pub mag_scale: f32,
    pub mag_shape: MagnifierShape,
    pub mag_sample: Option<MagnifierSample>,
    pub ss_open: bool,
    pub ss_rect: Option<CropRect>,
    pub ss_status: String,

    // 13. Ribbon
    pub rb_active_tab: String,
    pub rb_collapsed: bool,
    pub rb_bold: bool,
    pub rb_grid_snap: bool,
    pub rb_last_command: String,

    // 14. Desktop Notifications & Targets
    pub notice_transition: NotificationTransition,
    pub notice_show_mode: NotificationShowMode,
    pub notice_stack_enabled: bool,
    pub notice_show_datetime: bool,
    pub notice_close_on_hover: bool,
    pub notice_desktop_placement: NotificationPlacement,
    pub notice_secondary_open: bool,
    pub notice_ask_veto_cancel: bool,
    pub notice_event_log: Vec<String>,

    // 15. Mermaid
    pub mermaid_diagram: String,
    pub mermaid_theme: MermaidTheme,
    pub mermaid_variant: MermaidVariant,
    pub mermaid_shadow: bool,
    pub mermaid_hover: MermaidHover,
    pub mermaid_expanded: bool,
    pub mermaid_last_action: String,
    pub mermaid_svg_bytes: usize,
    pub mermaid_stream_active: bool,
    pub mermaid_stream_len: usize,
    pub mermaid_stream_last_tick: f64,

    // 16. Markdown
    pub markdown_variant: MarkdownVariant,
    pub markdown_code_variant: BlockVariant,
    pub markdown_full_featured: bool,
    pub markdown_wrap_code: bool,
    pub markdown_enable_latex: bool,
    pub markdown_enable_mermaid: bool,
    pub markdown_last_event: String,
    pub markdown_cite_event: String,
    pub markdown_stream_active: bool,
    pub markdown_stream_len: usize,
    pub markdown_stream_last_tick: f64,

    // 17. BlocklyWorkspace
    pub blockly_preset: antd_rune::desktop::BlocklyPreset,
    pub blockly_renderer: antd_rune::desktop::BlocklyRendererStyle,
    pub blockly_code_target: antd_rune::desktop::CodeTarget,
    pub blockly_focus_mode: bool,
    pub blockly_demo2_renderer: antd_rune::desktop::BlocklyRendererStyle,

    // 18. VideoPlayer
    pub vp_demo_path: Option<PathBuf>,
    pub vp_poster: DebugPixels,
    pub vp_layout: VideoControlsLayout,
    pub vp_show_frame_controls: bool,
    pub vp_show_filmstrip: bool,
    pub vp_compact_fit: SurfaceFit,
    pub vp_compact_muted: bool,
    pub vp_compact_loop: bool,
    pub vp_empty_loaded: bool,
    pub vp_playing: bool,
    pub vp_active_rate: f32,
    pub vp_active_subtitle: Option<String>,
    pub vp_last_event: String,
}

impl Default for DesktopShowcaseState {
    fn default() -> Self {
        let layout = default_dock_layout();
        let saved = layout.to_json().unwrap_or_default();
        let mut pins = HashMap::new();
        pins.insert("id".to_owned(), GridPin::Left);
        pins.insert("status".to_owned(), GridPin::Right);

        let mut pg_values = HashMap::new();
        pg_values.insert("app.title".into(), PropertyValue::Text("Ant Design Rune Studio".into()));
        pg_values.insert("app.snap_grid".into(), PropertyValue::Bool(true));
        pg_values.insert("app.density".into(), PropertyValue::Enum("ide_dense".into()));
        pg_values.insert("app.gap".into(), PropertyValue::Number(12.0));
        pg_values.insert("theme.accent".into(), PropertyValue::Color(rune::Color::srgb(0x1677FF)));
        pg_values.insert("layout.align".into(), PropertyValue::Align(PropertyAlign::Center));
        pg_values.insert("export.target".into(), PropertyValue::Path(PathBuf::from("build/release/bundle.exe")));
        pg_values.insert("schedule.window".into(), PropertyValue::DateTime("2026-12-17 10:30:00".into()));

        Self {
            caption_style: CaptionStyle::Auto,
            window_focused: true,
            window_maximized: false,
            mac_window_focused: false,
            active_win_tab: "workspace".to_owned(),
            window_action_log: vec!["Init".to_owned()],

            cm_show_ruler: true,
            cm_word_wrap: false,
            cm_density_choice: "standard".to_owned(),
            cm_last_action: "none".to_owned(),
            cm_action_log: Vec::new(),

            palette_open: false,
            palette_last_cmd: "none".to_owned(),
            palette_platform: PlatformTarget::Windows,
            shortcut_scope_mode: "editor".to_owned(),
            shortcut_last_trigger: "ready".to_owned(),
            wb_palette_open: false,

            picked_files: vec![PathBuf::from("C:/workspace/antd-rune/Cargo.toml")],
            picked_dir: Some(PathBuf::from("C:/workspace/antd-rune")),
            path_edit: TextEdit::new("C:/workspace/antd-rune/theme.json"),
            path_error: None,
            dropped_files: vec![PathBuf::from("assets/logo.svg")],
            drop_error: None,

            grid_row_count: 100_000,
            grid_selected: vec![0, 2],
            grid_sort: None,
            grid_widths: HashMap::new(),
            grid_pins: pins,
            grid_filters: HashMap::new(),
            grid_last_tsv: String::new(),
            grid_tier_overrides: HashMap::new(),
            grid_quick: TextEdit::new(""),
            grid_edit_cells: HashMap::new(),
            grid_full_row_edit: false,
            grid_loading: false,
            finance: crate::desktop_docs::data_grid_finance::FinanceLiveState::new(),
            hr: crate::desktop_docs::data_grid_hr::HrOrgState::new(),
            inventory: crate::desktop_docs::data_grid_inventory::InventoryState::new(),
            wb_grid_selected: vec![0],
            wb_grid_sort: None,

            dock_layout: layout.clone(),
            dock_saved_json: saved,
            dock_panel_active: "logs".to_owned(),
            dock_panel_maximized: false,
            dock_panel_collapsed: false,
            dock_last_event: "ready".to_owned(),
            wb_layout: layout,
            fb_like_count: 0,
            fb_boost_count: 0,

            pg_values,
            pg_active_key: "theme.accent".into(),
            pg_label_width: 142.0,
            pg_dense_mode: false,

            cmp_ratio: 0.5,
            cmp_vertical_ratio: 0.42,
            preview_val: 35.0,
            preview_hover: None,

            tb_window: (10 * 3_600_000, 4 * 3_600_000),
            tb_selected_ms: 11 * 3_600_000 + 1_800_000,
            tb_last_hotspot: "alert-cpu".into(),
            tb_apm_window: (10 * 3_600_000, 4 * 3_600_000),
            tb_apm_selected_ms: 11 * 3_600_000 + 22 * 60_000,
            tb_apm_track: "order-svc".into(),
            tb_apm_last_event: "order-svc / pool-exhausted".into(),
            tb_apm_show_sidebar: true,
            tb_nvr_window: (0, 24 * 3_600_000),
            tb_nvr_selected_ms: 14 * 3_600_000 + 15 * 60_000,
            tb_nvr_track: "cam-02".into(),
            tb_nvr_last_event: "cam-02 / alarm-door".into(),
            tb_nvr_ch4_offline: false,
            tb_media_window: (0, 3 * 60_000),
            tb_media_selected_ms: 68_000,
            tb_media_track: "v1-main".into(),
            tb_media_last_clip: "v1-main / clip-hero".into(),
            tb_media_mute_bgm: false,

            magnifier_pixels: build_demo_chart_pixels(),
            mag_scale: 4.0,
            mag_shape: MagnifierShape::Circle,
            mag_sample: None,
            ss_open: false,
            ss_rect: Some(CropRect::new(340.0, 126.0, 368.0, 224.0)),
            ss_status: "Ready".into(),

            rb_active_tab: "home".into(),
            rb_collapsed: false,
            rb_bold: true,
            rb_grid_snap: true,
            rb_last_command: "Ready".into(),

            notice_transition: NotificationTransition::Auto,
            notice_show_mode: NotificationShowMode::Prepend,
            notice_stack_enabled: true,
            notice_show_datetime: true,
            notice_close_on_hover: false,
            notice_desktop_placement: NotificationPlacement::TopRight,
            notice_secondary_open: false,
            notice_ask_veto_cancel: false,
            notice_event_log: Vec::new(),

            mermaid_diagram: "flowchart".into(),
            mermaid_theme: MermaidTheme::Default,
            mermaid_variant: MermaidVariant::Filled,
            mermaid_shadow: false,
            mermaid_hover: MermaidHover::Edges,
            mermaid_expanded: true,
            mermaid_last_action: "Ready".into(),
            mermaid_svg_bytes: 0,
            mermaid_stream_active: false,
            mermaid_stream_len: crate::desktop_docs::mermaid_doc::MERMAID_STREAM_FLOW.len(),
            mermaid_stream_last_tick: 0.0,

            markdown_variant: MarkdownVariant::Default,
            markdown_code_variant: BlockVariant::Filled,
            markdown_full_featured: true,
            markdown_wrap_code: false,
            markdown_enable_latex: true,
            markdown_enable_mermaid: true,
            markdown_last_event: "Ready".into(),
            markdown_cite_event: "Ready".into(),
            markdown_stream_active: false,
            markdown_stream_len: crate::desktop_docs::markdown_doc::MARKDOWN_STREAM_SAMPLE.len(),
            markdown_stream_last_tick: 0.0,

            blockly_preset: antd_rune::desktop::BlocklyPreset::SmartTempController,
            blockly_renderer: antd_rune::desktop::BlocklyRendererStyle::Zelos,
            blockly_code_target: antd_rune::desktop::CodeTarget::Python,
            blockly_focus_mode: false,
            blockly_demo2_renderer: antd_rune::desktop::BlocklyRendererStyle::Geras,

            vp_demo_path: materialize_demo_video_path(),
            vp_poster: build_demo_video_poster(),
            vp_layout: VideoControlsLayout::Overlay,
            vp_show_frame_controls: true,
            vp_show_filmstrip: false,
            vp_compact_fit: SurfaceFit::Fit,
            vp_compact_muted: false,
            vp_compact_loop: true,
            vp_empty_loaded: false,
            vp_playing: false,
            vp_active_rate: 1.0,
            vp_active_subtitle: Some("zh".into()),
            vp_last_event: "ready".into(),
        }
    }
}

impl DesktopShowcaseState {
    /// Returns the built-in showcase demo video source: a materialized local MP4 file on native
    /// desktop, or the staged relative `"demo_video.mp4"` URL asset on `wasm32`.
    pub fn demo_video_source(&self) -> Option<rune::MediaSource> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.vp_demo_path
                .as_ref()
                .cloned()
                .map(rune::MediaSource::File)
        }
        #[cfg(target_arch = "wasm32")]
        {
            Some(rune::MediaSource::Url("demo_video.mp4".to_owned()))
        }
    }

    pub fn push_window_log(&mut self, entry: impl Into<String>) {
        self.window_action_log.insert(0, entry.into());
        self.window_action_log.truncate(6);
    }

    pub fn push_cm_log(&mut self, entry: impl Into<String>) {
        let s = entry.into();
        self.cm_last_action = s.clone();
        self.cm_action_log.insert(0, s);
        self.cm_action_log.truncate(6);
    }

    pub fn push_notice_log(&mut self, entry: impl Into<String>) {
        self.notice_event_log.insert(0, entry.into());
        self.notice_event_log.truncate(8);
    }

    pub fn start_mermaid_stream(&mut self) {
        self.mermaid_stream_active = true;
        self.mermaid_stream_len = 0;
        self.mermaid_stream_last_tick = 0.0;
    }

    pub fn pause_mermaid_stream(&mut self) {
        self.mermaid_stream_active = false;
    }

    pub fn resume_mermaid_stream(&mut self) {
        if self.mermaid_stream_len < crate::desktop_docs::mermaid_doc::MERMAID_STREAM_FLOW.len() {
            self.mermaid_stream_active = true;
            self.mermaid_stream_last_tick = 0.0;
        }
    }

    pub fn finish_mermaid_stream(&mut self) {
        self.mermaid_stream_active = false;
        self.mermaid_stream_len = crate::desktop_docs::mermaid_doc::MERMAID_STREAM_FLOW.len();
    }

    pub fn tick_mermaid_stream(&mut self, active_on_page: bool, now: f64, tx: &mut rune::Tx) -> bool {
        if !self.mermaid_stream_active {
            return false;
        }
        if !active_on_page {
            self.mermaid_stream_active = false;
            return false;
        }
        let total = crate::desktop_docs::mermaid_doc::MERMAID_STREAM_FLOW.len();
        if self.mermaid_stream_len >= total {
            self.mermaid_stream_active = false;
            return false;
        }
        let steps = if self.mermaid_stream_last_tick == 0.0 {
            1
        } else {
            ((now - self.mermaid_stream_last_tick) / 0.04).floor() as usize
        };
        if steps >= 1 {
            let src = crate::desktop_docs::mermaid_doc::MERMAID_STREAM_FLOW;
            let mut next = self
                .mermaid_stream_len
                .saturating_add(steps.saturating_mul(3))
                .min(total);
            while next < total && !src.is_char_boundary(next) {
                next += 1;
            }
            self.mermaid_stream_len = next;
            self.mermaid_stream_last_tick = now;
            if self.mermaid_stream_len >= total {
                self.mermaid_stream_active = false;
            } else {
                tx.wake_at(self.mermaid_stream_last_tick + 0.04);
            }
            tx.animated();
            return true;
        }
        tx.wake_at(self.mermaid_stream_last_tick + 0.04);
        false
    }

    pub fn start_markdown_stream(&mut self) {
        self.markdown_stream_active = true;
        self.markdown_stream_len = 0;
        self.markdown_stream_last_tick = 0.0;
    }

    pub fn pause_markdown_stream(&mut self) {
        self.markdown_stream_active = false;
    }

    pub fn resume_markdown_stream(&mut self) {
        if self.markdown_stream_len < crate::desktop_docs::markdown_doc::MARKDOWN_STREAM_SAMPLE.len()
        {
            self.markdown_stream_active = true;
            self.markdown_stream_last_tick = 0.0;
        }
    }

    pub fn finish_markdown_stream(&mut self) {
        self.markdown_stream_active = false;
        self.markdown_stream_len = crate::desktop_docs::markdown_doc::MARKDOWN_STREAM_SAMPLE.len();
    }

    pub fn tick_markdown_stream(
        &mut self,
        active_on_page: bool,
        now: f64,
        tx: &mut rune::Tx,
    ) -> bool {
        if !self.markdown_stream_active {
            return false;
        }
        if !active_on_page {
            self.markdown_stream_active = false;
            return false;
        }
        let total = crate::desktop_docs::markdown_doc::MARKDOWN_STREAM_SAMPLE.len();
        if self.markdown_stream_len >= total {
            self.markdown_stream_active = false;
            return false;
        }
        let steps = if self.markdown_stream_last_tick == 0.0 {
            1
        } else {
            ((now - self.markdown_stream_last_tick) / 0.035).floor() as usize
        };
        if steps >= 1 {
            let src = crate::desktop_docs::markdown_doc::MARKDOWN_STREAM_SAMPLE;
            let mut next = self
                .markdown_stream_len
                .saturating_add(steps.saturating_mul(5))
                .min(total);
            while next < total && !src.is_char_boundary(next) {
                next += 1;
            }
            self.markdown_stream_len = next;
            self.markdown_stream_last_tick = now;
            if self.markdown_stream_len >= total {
                self.markdown_stream_active = false;
            } else {
                tx.wake_at(self.markdown_stream_last_tick + 0.035);
            }
            tx.animated();
            return true;
        }
        tx.wake_at(self.markdown_stream_last_tick + 0.035);
        false
    }
}
