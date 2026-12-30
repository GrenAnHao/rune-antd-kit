//! Interactive native GPU `BlocklyWorkspace` widget and `BlocklyController`.
//!
//! Aligned with `RaspberryPiFoundation/blockly`: 9-category toolbox, slide-out flyout drawer
//! with real vector previews & click/drag insertion, zoom/pan GPU canvas with 1:1 drag math,
//! magnetic snapping, shadow-aware detaching, inline field editing, opaque `PopupFrame` pickers
//! & context menu, trashcan restore stack, collapsible 3-tab inspector (`Code`/`Run`/`JSON`),
//! and strict `0 FPS` idle operation backed by instance-isolated `WidgetStore`.

use std::collections::BTreeSet;
use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::core_icons;
use antd_primitives::host::DesktopHost;
use antd_primitives::icons::AntIcon;
use antd_primitives::primitives::{
    MenuRow, MenuRowPalette, OVERLAY_SCROLLBAR_SIZE, OverlayScrollBarInsets, OverlayScrollBarStyle,
    PartModifiers, PopupDismiss, PopupFrame, PopupWidthMode, ScrollBarConfig, ScrollBarVisibility,
    build_overlay_scrollbar_track, get_or_init_overlay_scrollbar_handles, menu_divider,
};
use antd_primitives::store::WidgetStore;
use antd_tokens::locale::is_zh_cn_tag;
use antd_tokens::theme::AntTheme;
use antd_tokens::types::{Placement, contrast_ratio, hex};
use rune::{
    Align, Anim, Color, Cursor, Drag, DragHandler, El, Icon, Key, KeyEvent, KeyHandler,
    OverscrollBehavior, Phase, PointerEvent, PointerHandler, ScrollPos, ScrollSpec, Shadow, Spring,
    StateAccess, TextEdit, TextStyle, Tx, TxHandler, WheelEvent, WheelHandler, canvas_with, col,
    el, row, text, text_input,
};

use super::codegen::generate_code;
use super::model::{
    BlockCategory, BlockDefinition, BlockField, BlockShapeKind, BlockWorkspace, BlocklyPreset,
    BlocklyRendererStyle, CodeTarget, MutatorAction, MutatorState,
};
use super::presets::{catalog_by_category, find_definition, load_preset};
use super::renderer::{
    BlockViewport, FieldBox, HitTarget, MeasuredRow, PaintOverlayState, SnapCandidate,
    SnapTargetKind, WorkspaceLayout, block_label_ink, build_single_block_preview_scene,
    compute_fit_viewport_with_insets, compute_preview_viewport, find_nearest_snap, hit_test,
    layout_workspace, paint_grid_background, paint_workspace, paint_workspace_filtered,
    scaled_field_chevron_font_size, scaled_field_font_size, scaled_field_gap,
    scaled_field_line_height, scaled_field_padding_x, scaled_label_box_width,
    scaled_label_font_size, scaled_label_line_height, scaled_mutator_font_size,
    scaled_mutator_line_height,
};
use super::runtime::{BlocklyRuntime, RuntimeStatus};

const TOOLBOX_W_FULL: f32 = 122.0;
const TOOLBOX_W_COMPACT: f32 = 42.0;
const FLYOUT_W_DEFAULT: f32 = 256.0;
const INSPECTOR_BREAKPOINT: f32 = 820.0;
const TRASH_SIZE: f32 = 44.0;
const TRASH_MARGIN: f32 = 14.0;
const SNAP_THRESHOLD_PX: f32 = 34.0;
const FLYOUT_DRAG_THRESHOLD_PX: f32 = 4.0;
const FLYOUT_SCROLLBAR_LANE_W: f32 = OVERLAY_SCROLLBAR_SIZE + 2.0;

fn scrollbar_style_for_theme(theme: &AntTheme) -> OverlayScrollBarStyle {
    OverlayScrollBarStyle {
        thumb_fill: theme.color_text_tertiary,
        thumb_hover: theme.color_text_secondary,
        thumb_active: theme.color_text,
        track_hover: theme.color_fill_quaternary,
    }
}

#[allow(clippy::too_many_arguments)]
fn wrap_with_overlay_scrollbar(
    env: &BuildEnv<'_>,
    container_key: String,
    scroll_key: String,
    sb_key: &str,
    allow_v: bool,
    allow_h: bool,
    show_v_lane: bool,
    border_c: Color,
    build_viewport: impl FnOnce(Rc<antd_primitives::primitives::OverlayScrollBarHandles>) -> El,
) -> El {
    let sb = get_or_init_overlay_scrollbar_handles(env.store, env.scope, sb_key);
    let sb_style = scrollbar_style_for_theme(env.theme);
    let sb_vis = ScrollBarVisibility::Always;
    sb.configure(ScrollBarConfig {
        visibility: sb_vis,
        allow_v,
        allow_h,
        split_axes: false,
        gutter_h: false,
        insets: OverlayScrollBarInsets::ZERO,
        style: sb_style,
    });
    let sb_hov = Rc::clone(&sb);
    let vp = build_viewport(Rc::clone(&sb));
    let mut wrap = el()
        .key(container_key)
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .clip_x()
        .clip_y()
        .on_hover_change_any(move |hovered, tx| {
            tx.live_only();
            sb_hov.set_area_hovered(hovered);
        });
    if show_v_lane && allow_v {
        let lane_bg = if env.dark {
            Color::WHITE.alpha(0.04)
        } else {
            Color::BLACK.alpha(0.025)
        };
        wrap = wrap.child(
            el().pin(None, Some(0.0), Some(0.0), Some(0.0))
                .w(FLYOUT_SCROLLBAR_LANE_W)
                .fill(lane_bg)
                .border_sides([0.0, 0.0, 0.0, 1.0], border_c.alpha(0.35))
                .inert()
                .a11y_hidden(),
        );
    }
    wrap = wrap.child(vp);
    if allow_v {
        wrap = wrap.child(build_overlay_scrollbar_track(
            Rc::clone(&sb),
            1,
            sb_key,
            scroll_key.clone(),
            sb_vis,
            sb_style,
        ));
    }
    if allow_h {
        wrap = wrap.child(build_overlay_scrollbar_track(
            sb,
            0,
            sb_key,
            scroll_key,
            sb_vis,
            sb_style,
        ));
    }
    wrap
}

fn rects_overlap_padded(a: [f32; 4], b: [f32; 4], pad: f32) -> bool {
    a[0] < b[0] + b[2] + pad
        && a[0] + a[2] + pad > b[0]
        && a[1] < b[1] + b[3] + pad
        && a[1] + a[3] + pad > b[1]
}

/// Computes an unobscured click-spawn world origin `[x, y]` for `kind` such that its rendered
/// screen left edge (`(world_x + local_min_x) * zoom + pan_x`) is mathematically guaranteed
/// `>= fw + 24.0`, preferring open space clear of existing blocks inside the visible canvas.
#[allow(clippy::too_many_arguments)]
fn compute_unobscured_spawn_pos(
    ws: &BlockWorkspace,
    kind: &str,
    vp: BlockViewport,
    renderer: BlocklyRendererStyle,
    is_zh: bool,
    dark: bool,
    canvas_size: (f32, f32),
    fw: f32,
    spawn_seq: usize,
) -> [f32; 2] {
    let mut probe = BlockWorkspace::new();
    let (local_min_x, local_min_y, bw_world, bh_world) = probe
        .create_block(kind, 0.0, 0.0)
        .and_then(|_| layout_workspace(&probe, renderer, is_zh, dark).world_bounds)
        .map(|[bx, by, bw, bh]| (bx, by, bw.max(40.0), bh.max(28.0)))
        .unwrap_or((0.0, 0.0, 140.0, 48.0));

    let z = vp.zoom.max(0.05);
    let screen_w = bw_world * z;
    let screen_h = bh_world * z;
    let cw = canvas_size.0.max(fw + 80.0);
    let ch = canvas_size.1.max(120.0);

    let visible_left = fw + 24.0;
    let visible_right = (cw - 24.0).max(visible_left);
    let visible_top = 24.0;
    let visible_bottom = (ch - 24.0).max(visible_top);
    let max_left = (visible_right - screen_w).max(visible_left);
    let max_top = (visible_bottom - screen_h).max(visible_top);

    let existing_lay = layout_workspace(ws, renderer, is_zh, dark);
    let existing_screen_rects: Vec<[f32; 4]> = existing_lay
        .blocks
        .values()
        .map(|m| {
            let tl = vp.world_to_screen([m.x, m.y]);
            [tl[0], tl[1], m.width * z, m.height * z]
        })
        .collect();

    let mut chosen: Option<[f32; 2]> = None;
    let avail_w = (max_left - visible_left).max(0.0);
    let avail_h = (max_top - visible_top).max(0.0);
    let step_x = 36.0_f32;
    let step_y = 32.0_f32;
    let cols = ((avail_w / step_x).floor() as usize).saturating_add(1).min(24);
    let rows = ((avail_h / step_y).floor() as usize).saturating_add(1).min(24);

    // First scan right-hand open space and upper open bands, clearing existing stacks cleanly.
    'scan: for gy in 0..rows {
        let cy = (visible_top + gy as f32 * step_y).min(max_top);
        for gx in 0..cols {
            let cx = (visible_left + gx as f32 * step_x).min(max_left);
            let cand = [cx, cy, screen_w, screen_h];
            if !existing_screen_rects
                .iter()
                .any(|&er| rects_overlap_padded(cand, er, 12.0))
            {
                chosen = Some([cx, cy]);
                break 'scan;
            }
        }
    }

    let [sx, sy] = chosen.unwrap_or_else(|| {
        let stagger = (spawn_seq as f32 % 5.0) * 20.0;
        let sx = (visible_left + stagger).clamp(visible_left, max_left);
        let sy = (visible_top + 36.0 + stagger).clamp(visible_top, max_top);
        [sx, sy]
    });

    // Guarantee exact screen left edge >= visible_left even under extreme clamping.
    let final_left = sx.max(visible_left);
    let final_top = sy.max(visible_top);
    vp.screen_to_world([final_left - local_min_x * z, final_top - local_min_y * z])
}

fn flyout_width_for_canvas(canvas_w: f32) -> f32 {
    (canvas_w - 24.0).clamp(168.0, FLYOUT_W_DEFAULT)
}

fn active_flyout_inset(
    show_toolbox: bool,
    active_category: Option<BlockCategory>,
    canvas_w: f32,
) -> f32 {
    if show_toolbox && active_category.is_some() {
        flyout_width_for_canvas(canvas_w)
    } else {
        0.0
    }
}

fn compute_inspector_width(eff_width: f32, show_toolbox: bool) -> f32 {
    if eff_width >= 1160.0 {
        348.0
    } else if eff_width >= 960.0 {
        312.0
    } else if eff_width >= INSPECTOR_BREAKPOINT {
        272.0
    } else {
        (eff_width - if show_toolbox { TOOLBOX_W_COMPACT } else { 0.0 } - 16.0).clamp(200.0, 272.0)
    }
}

fn ensure_blocks_clear_flyout(u: &mut BlocklyUiState, layout: &WorkspaceLayout) {
    let Some([bx, by, bw, bh]) = layout.world_bounds else {
        return;
    };
    let cw = u.canvas_size.0;
    let ch = u.canvas_size.1;
    if cw <= 40.0 || ch <= 40.0 {
        return;
    }
    let fw = flyout_width_for_canvas(cw);
    let left_margin = fw + 16.0;
    let screen_left = u.viewport.world_to_screen([bx, by])[0];
    let screen_right = u.viewport.world_to_screen([bx + bw, by + bh])[0];
    if screen_left >= left_margin {
        return;
    }
    let shift = left_margin - screen_left;
    if screen_right + shift <= cw - 16.0 {
        u.viewport.pan_x += shift;
    } else {
        u.viewport = compute_fit_viewport_with_insets(layout, cw, ch, fw, 0.0);
    }
}

const COLOUR_SWATCHES: [&str; 12] = [
    "#FF4D4F", "#FAAD14", "#52C41A", "#1677FF", "#13C2C2", "#722ED1", "#EB2F96", "#FFAB19",
    "#5B80A5", "#5BA55B", "#00A4A6", "#1F2937",
];

type BlocklyActionFn = Rc<dyn Fn(StateAccess<'_>, &mut Tx)>;

/// Styled sub-part handles exposed by [`BlocklyWorkspace`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BlocklyPart {
    Root,
    Toolbox,
    Flyout,
    Canvas,
    Controls,
    Inspector,
    Trashcan,
}

/// Active tab of the collapsible right-hand live inspector.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum InspectorTab {
    #[default]
    Code,
    Run,
    Json,
}

pub type BlocklyWorkspaceChangeFn = Rc<dyn Fn(StateAccess<'_>, &BlockWorkspace, &mut Tx)>;
pub type BlocklyPresetChangeFn = Rc<dyn Fn(StateAccess<'_>, BlocklyPreset, &mut Tx)>;
pub type BlocklyRendererChangeFn = Rc<dyn Fn(StateAccess<'_>, BlocklyRendererStyle, &mut Tx)>;

#[derive(Clone, Debug)]
enum BlockDragState {
    Block {
        block_id: String,
        start_block_pos: [f32; 2],
        pre_drag_ws: BlockWorkspace,
        snap_candidate: Option<SnapCandidate>,
        over_trash: bool,
        moved: bool,
    },
    Pan {
        start_pan: (f32, f32),
    },
    FlyoutSpawn {
        kind: String,
        created_block_id: Option<String>,
        pre_drag_ws: Option<BlockWorkspace>,
        pre_drag_selected_id: Option<String>,
        snap_candidate: Option<SnapCandidate>,
        over_trash: bool,
        over_flyout: bool,
        moved: bool,
    },
}

#[derive(Clone, Debug)]
enum BlocklyPopupState {
    ContextMenu {
        block_id: String,
        canvas_pos: [f32; 2],
    },
    Dropdown {
        block_id: String,
        field_name: String,
        options: Vec<(String, String)>,
        current: String,
        anchor_pos: [f32; 2],
    },
    Colour {
        block_id: String,
        field_name: String,
        current_hex: String,
        anchor_pos: [f32; 2],
    },
    Variable {
        block_id: String,
        field_name: String,
        current_var: String,
        anchor_pos: [f32; 2],
    },
}

#[derive(Clone, Debug)]
struct InlineFieldEdit {
    block_id: String,
    field_name: String,
    is_number: bool,
    draft: TextEdit,
    screen_rect: [f32; 4],
}

#[derive(Clone, Debug)]
struct BlocklyUiState {
    ws: Option<BlockWorkspace>,
    initialized_preset: Option<BlocklyPreset>,
    initialized_is_zh: bool,
    viewport: BlockViewport,
    renderer: BlocklyRendererStyle,
    last_prop_renderer: BlocklyRendererStyle,
    code_target: CodeTarget,
    last_prop_code_target: CodeTarget,
    inspector_tab: InspectorTab,
    inspector_open_override: Option<bool>,
    active_category: Option<BlockCategory>,
    trashcan_open: bool,
    selected_id: Option<String>,
    hovered_id: Option<String>,
    runtime: BlocklyRuntime,
    drag: Option<BlockDragState>,
    popup: Option<BlocklyPopupState>,
    inline_edit: Option<InlineFieldEdit>,
    status_toast: Option<String>,
    canvas_size: (f32, f32),
    canvas_origin: (f32, f32),
    root_width: f32,
    canvas_measured: bool,
    last_prop_focus_mode: bool,
    needs_initial_fit: bool,
    next_var_seq: usize,
    spawn_seq: usize,
    suppress_flyout_press_frame: Option<u64>,
}

impl Default for BlocklyUiState {
    fn default() -> Self {
        Self {
            ws: None,
            initialized_preset: None,
            initialized_is_zh: false,
            viewport: BlockViewport::default(),
            renderer: BlocklyRendererStyle::Zelos,
            last_prop_renderer: BlocklyRendererStyle::Zelos,
            code_target: CodeTarget::Python,
            last_prop_code_target: CodeTarget::Python,
            inspector_tab: InspectorTab::Code,
            inspector_open_override: None,
            active_category: None,
            trashcan_open: false,
            selected_id: None,
            hovered_id: None,
            runtime: BlocklyRuntime::new(),
            drag: None,
            popup: None,
            inline_edit: None,
            status_toast: None,
            canvas_size: (640.0, 480.0),
            canvas_origin: (0.0, 0.0),
            root_width: 0.0,
            canvas_measured: false,
            last_prop_focus_mode: false,
            needs_initial_fit: true,
            next_var_seq: 1,
            spawn_seq: 0,
            suppress_flyout_press_frame: None,
        }
    }
}

impl BlocklyUiState {
    fn has_transient(&self) -> bool {
        self.popup.is_some()
            || self.inline_edit.is_some()
            || self.trashcan_open
            || self.active_category.is_some()
            || self.drag.is_some()
    }

    fn dismiss_one_transient(&mut self) -> bool {
        if let Some(drag) = self.drag.take() {
            match drag {
                BlockDragState::Block { pre_drag_ws, .. } => {
                    self.ws = Some(pre_drag_ws);
                }
                BlockDragState::Pan { start_pan } => {
                    self.viewport.pan_x = start_pan.0;
                    self.viewport.pan_y = start_pan.1;
                }
                BlockDragState::FlyoutSpawn {
                    pre_drag_ws,
                    pre_drag_selected_id,
                    ..
                } => {
                    if let Some(prev) = pre_drag_ws {
                        self.ws = Some(prev);
                    }
                    self.selected_id = pre_drag_selected_id;
                }
            }
            return true;
        }
        if self.inline_edit.take().is_some() {
            return true;
        }
        if self.popup.take().is_some() {
            return true;
        }
        if self.trashcan_open {
            self.trashcan_open = false;
            return true;
        }
        self.active_category.take().is_some()
    }

    fn dismiss_all_popups(&mut self) {
        self.popup = None;
        self.trashcan_open = false;
    }
}

/// Programmatic controller targeting a mounted [`BlocklyWorkspace`] instance in `WidgetStore`.
#[derive(Clone)]
pub struct BlocklyController {
    store: WidgetStore,
    scope: String,
    key: String,
}

impl BlocklyController {
    pub fn new(store: WidgetStore, scope: impl Into<String>, key: impl Into<String>) -> Self {
        Self {
            store,
            scope: scope.into(),
            key: key.into(),
        }
    }

    pub fn for_ctx(cx: &UiCtx, key: impl Into<String>) -> Self {
        Self::new(cx.store().clone(), cx.scope(), key)
    }

    pub fn has_transient_overlay(&self) -> bool {
        self.store
            .get::<BlocklyUiState>(&self.scope, &self.key)
            .is_some_and(|u| u.has_transient())
    }

    pub fn dismiss_transient_overlay(&self) -> bool {
        let mut dismissed = false;
        self.store
            .update(&self.scope, &self.key, BlocklyUiState::default, |u| {
                dismissed = u.dismiss_one_transient();
            });
        dismissed
    }

    /// Returns a cloned snapshot of the live workspace AST if mounted.
    pub fn workspace_snapshot(&self) -> Option<BlockWorkspace> {
        self.store
            .get::<BlocklyUiState>(&self.scope, &self.key)
            .and_then(|u| u.ws)
    }

    /// Returns the current camera viewport (pan/zoom) if mounted.
    pub fn viewport(&self) -> Option<BlockViewport> {
        self.store
            .get::<BlocklyUiState>(&self.scope, &self.key)
            .map(|u| u.viewport)
    }

    /// Returns the currently open toolbox flyout category, if any.
    pub fn active_category(&self) -> Option<BlockCategory> {
        self.store
            .get::<BlocklyUiState>(&self.scope, &self.key)
            .and_then(|u| u.active_category)
    }

    /// Returns the currently active inspector tab.
    pub fn inspector_tab(&self) -> InspectorTab {
        self.store
            .get::<BlocklyUiState>(&self.scope, &self.key)
            .map_or(InspectorTab::Code, |u| u.inspector_tab)
    }

    /// Switches the active inspector tab programmatically.
    pub fn set_inspector_tab(&self, tab: InspectorTab) {
        self.store
            .update(&self.scope, &self.key, BlocklyUiState::default, |u| {
                u.inspector_tab = tab;
                u.inspector_open_override = Some(true);
            });
    }

    /// Switches the active renderer style programmatically.
    pub fn set_renderer(&self, style: BlocklyRendererStyle) {
        self.store
            .update(&self.scope, &self.key, BlocklyUiState::default, |u| {
                u.renderer = style;
                u.needs_initial_fit = false;
            });
    }
}

/// Flagship visual block programming editor aligned with `RaspberryPiFoundation/blockly`.
pub struct BlocklyWorkspace {
    key: String,
    preset: BlocklyPreset,
    renderer: BlocklyRendererStyle,
    code_target: CodeTarget,
    show_toolbox: bool,
    show_inspector: bool,
    show_controls: bool,
    show_trashcan: bool,
    focus_mode: bool,
    height: f32,
    on_change: Option<BlocklyWorkspaceChangeFn>,
    on_preset_change: Option<BlocklyPresetChangeFn>,
    on_renderer_change: Option<BlocklyRendererChangeFn>,
    on_focus_toggle: Option<BlocklyActionFn>,
    on_escape: Option<BlocklyActionFn>,
    parts: PartModifiers<BlocklyPart>,
}

impl BlocklyWorkspace {
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            preset: BlocklyPreset::SmartTempController,
            renderer: BlocklyRendererStyle::Zelos,
            code_target: CodeTarget::Python,
            show_toolbox: true,
            show_inspector: true,
            show_controls: true,
            show_trashcan: true,
            focus_mode: false,
            height: 600.0,
            on_change: None,
            on_preset_change: None,
            on_renderer_change: None,
            on_focus_toggle: None,
            on_escape: None,
            parts: PartModifiers::default(),
        }
    }

    pub fn preset(mut self, preset: BlocklyPreset) -> Self {
        self.preset = preset;
        self
    }

    pub fn renderer_style(mut self, style: BlocklyRendererStyle) -> Self {
        self.renderer = style;
        self
    }

    pub fn code_target(mut self, target: CodeTarget) -> Self {
        self.code_target = target;
        self
    }

    pub fn show_toolbox(mut self, show: bool) -> Self {
        self.show_toolbox = show;
        self
    }

    pub fn show_inspector(mut self, show: bool) -> Self {
        self.show_inspector = show;
        self
    }

    pub fn show_controls(mut self, show: bool) -> Self {
        self.show_controls = show;
        self
    }

    pub fn show_trashcan(mut self, show: bool) -> Self {
        self.show_trashcan = show;
        self
    }

    pub fn focus_mode(mut self, focus: bool) -> Self {
        self.focus_mode = focus;
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(260.0);
        self
    }

    pub fn on_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, &BlockWorkspace, &mut Tx) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(move |sa, ws, tx| {
            f(sa.downcast::<S>(), ws, tx);
        }));
        self
    }

    pub fn on_preset_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, BlocklyPreset, &mut Tx) + 'static,
    ) -> Self {
        self.on_preset_change = Some(Rc::new(move |sa, p, tx| {
            f(sa.downcast::<S>(), p, tx);
        }));
        self
    }

    pub fn on_renderer_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, BlocklyRendererStyle, &mut Tx) + 'static,
    ) -> Self {
        self.on_renderer_change = Some(Rc::new(move |sa, r, tx| {
            f(sa.downcast::<S>(), r, tx);
        }));
        self
    }

    pub fn on_focus_toggle<S: 'static>(
        mut self,
        f: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> Self {
        self.on_focus_toggle = Some(Rc::new(move |sa, tx| {
            f(sa.downcast::<S>(), tx);
        }));
        self
    }

    pub fn on_escape<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.on_escape = Some(Rc::new(move |sa, tx| {
            f(sa.downcast::<S>(), tx);
        }));
        self
    }

    pub fn map_part(
        mut self,
        part: BlocklyPart,
        f: impl Fn(El, &AntTheme) -> El + 'static,
    ) -> Self {
        self.parts.push_part(part, f);
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let dark = theme.dark;
        let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let host = cx.host().clone();
        let key = self.key.clone();

        // Synchronize controlled props into WidgetStore without overwriting user edits.
        let prop_preset = self.preset;
        let prop_renderer = self.renderer;
        let prop_target = self.code_target;
        let prop_focus_mode = self.focus_mode;
        let show_controls = self.show_controls;
        let show_toolbox = self.show_toolbox;
        let show_inspector = self.show_inspector;
        let total_height = self.height;
        let estimate_canvas = |root_w: f32, inspector_override: Option<bool>| -> (f32, f32) {
            let eff_w = if root_w > 120.0 {
                root_w
            } else {
                let outer_pad = if prop_focus_mode { 16.0 } else { 32.0 };
                (theme.viewport_width - outer_pad).max(320.0)
            };
            let tb_w = if show_toolbox {
                if eff_w < 680.0 {
                    TOOLBOX_W_COMPACT
                } else {
                    TOOLBOX_W_FULL
                }
            } else {
                0.0
            };
            let insp_vis = show_inspector
                && inspector_override.unwrap_or(eff_w >= INSPECTOR_BREAKPOINT);
            let insp_w = if !insp_vis {
                0.0
            } else {
                compute_inspector_width(eff_w, show_toolbox)
            };
            let cw = (eff_w - tb_w - insp_w - 2.0).max(200.0);
            let ch = (total_height - if show_controls { 37.0 } else { 0.0 } - 2.0).max(200.0);
            (cw, ch)
        };
        let mut ui = BlocklyUiState::default();
        store.update(&scope, &key, BlocklyUiState::default, |st| {
            if prop_renderer != st.last_prop_renderer {
                st.renderer = prop_renderer;
                st.last_prop_renderer = prop_renderer;
            }
            if prop_target != st.last_prop_code_target {
                st.code_target = prop_target;
                st.last_prop_code_target = prop_target;
            }
            let focus_changed = prop_focus_mode != st.last_prop_focus_mode;
            if focus_changed {
                st.last_prop_focus_mode = prop_focus_mode;
                st.root_width = 0.0;
                st.canvas_measured = false;
                st.needs_initial_fit = true;
            }
            let preset_reloaded = st.ws.is_none() || st.initialized_preset != Some(prop_preset);
            if preset_reloaded {
                let loaded = load_preset(prop_preset, is_zh);
                st.runtime = BlocklyRuntime::new();
                st.ws = Some(loaded);
                st.initialized_preset = Some(prop_preset);
                st.initialized_is_zh = is_zh;
                st.selected_id = None;
                st.hovered_id = None;
                st.drag = None;
                st.popup = None;
                st.inline_edit = None;
                st.trashcan_open = false;
                st.status_toast = None;
                let init_layout = layout_workspace(
                    st.ws.as_ref().unwrap(),
                    st.renderer,
                    is_zh,
                    dark,
                );
                if st.canvas_measured && !focus_changed {
                    let cw = st.canvas_size.0.max(200.0);
                    let ch = st.canvas_size.1.max(200.0);
                    let left_inset = active_flyout_inset(show_toolbox, st.active_category, cw);
                    st.viewport =
                        compute_fit_viewport_with_insets(&init_layout, cw, ch, left_inset, 0.0);
                    st.needs_initial_fit = false;
                } else {
                    let (est_cw, est_ch) =
                        estimate_canvas(st.root_width, st.inspector_open_override);
                    let left_inset = active_flyout_inset(show_toolbox, st.active_category, est_cw);
                    st.viewport = compute_fit_viewport_with_insets(
                        &init_layout,
                        est_cw,
                        est_ch,
                        left_inset,
                        0.0,
                    );
                    st.needs_initial_fit = true;
                }
            } else if focus_changed
                && let Some(ref existing) = st.ws
            {
                let refit_layout = layout_workspace(existing, st.renderer, is_zh, dark);
                let (est_cw, est_ch) =
                    estimate_canvas(st.root_width, st.inspector_open_override);
                let left_inset = active_flyout_inset(show_toolbox, st.active_category, est_cw);
                st.viewport = compute_fit_viewport_with_insets(
                    &refit_layout,
                    est_cw,
                    est_ch,
                    left_inset,
                    0.0,
                );
                st.needs_initial_fit = true;
            }
            ui = st.clone();
        });

        let ws = ui.ws.clone().unwrap_or_default();
        let layout = layout_workspace(&ws, ui.renderer, is_zh, dark);
        let eff_width = if ui.root_width > 120.0 {
            ui.root_width
        } else {
            (theme.viewport_width - 32.0).max(320.0)
        };
        let compact_toolbox = eff_width < 680.0;
        let inspector_visible =
            self.show_inspector && ui.inspector_open_override.unwrap_or(eff_width >= INSPECTOR_BREAKPOINT);
        let inspector_w = compute_inspector_width(eff_width, self.show_toolbox);

        let ctx = BuildEnv {
            cx,
            key: &key,
            scope: &scope,
            store: &store,
            host: &host,
            theme,
            dark,
            is_zh,
            show_toolbox: self.show_toolbox,
            show_trashcan: self.show_trashcan,
            on_change: self.on_change.as_ref(),
            on_renderer_change: self.on_renderer_change.as_ref(),
            on_focus_toggle: self.on_focus_toggle.as_ref(),
            on_escape: self.on_escape.as_ref(),
            parts: &self.parts,
        };

        let chrome_bg = if dark { hex(0x161B22) } else { hex(0xFAFAFA) };
        let shell_bg = if dark { hex(0x0F141B) } else { hex(0xF1F5F9) };
        let border_col = if dark { hex(0x2D3542) } else { hex(0xD9D9D9) };

        let mut root_col = col()
            .key(key.clone())
            .w_full()
            .h(self.height)
            .min_w(0.0)
            .min_h(0.0)
            .fill(shell_bg)
            .border(1.0, border_col)
            .radius(theme.border_radius_lg)
            .clip_rounded(theme.border_radius_lg)
            .instant_changes();

        let (st_rl, sc_rl, k_rl) = (store.clone(), scope.clone(), key.clone());
        root_col = root_col.on_layout_any(move |rect, tx| {
            if rect[2].is_finite() && rect[2] > 60.0 {
                let mut changed = false;
                st_rl.update(&sc_rl, &k_rl, BlocklyUiState::default, |u| {
                    if (u.root_width - rect[2]).abs() > 2.0 {
                        u.root_width = rect[2];
                        changed = true;
                    }
                });
                if changed {
                    tx.instant();
                } else {
                    tx.live_only();
                }
            } else {
                tx.live_only();
            }
        });

        root_col = root_col.on_key_handler(build_root_key_handler(&ctx));

        if self.show_controls {
            let controls_bar = build_controls_bar(
                &ctx,
                cx,
                &ui,
                &ws,
                &layout,
                chrome_bg,
                border_col,
                self.show_inspector,
                inspector_visible,
                self.focus_mode,
            );
            root_col = root_col.child(self.parts.apply_part(
                BlocklyPart::Controls,
                controls_bar,
                theme,
            ));
        }

        let mut body_row = row()
            .key(format!("{key}-body"))
            .w_full()
            .grow(1.0)
            .min_w(0.0)
            .min_h(0.0)
            .clip_rounded(0.0);

        if self.show_toolbox {
            let tb = build_toolbox(
                &ctx,
                cx,
                ui.active_category,
                compact_toolbox,
                chrome_bg,
                border_col,
            );
            body_row = body_row.child(self.parts.apply_part(BlocklyPart::Toolbox, tb, theme));
        }

        let stage = build_canvas_stage(
            &ctx,
            cx,
            &ui,
            &ws,
            &layout,
            self.show_toolbox,
            self.show_trashcan,
            border_col,
        );
        body_row = body_row.child(stage);

        if inspector_visible {
            let insp = build_inspector(&ctx, cx, &ui, &ws, inspector_w, chrome_bg, border_col);
            body_row = body_row.child(self.parts.apply_part(BlocklyPart::Inspector, insp, theme));
        }

        // Push floating popups (ContextMenu, Dropdown, Colour, Variable, Trashcan) to root OverlayLayer.
        push_active_popups(&ctx, cx, &ui, &ws);

        root_col = root_col.child(body_row);
        self.parts.apply_part(BlocklyPart::Root, root_col, theme)
    }
}

struct BuildEnv<'a> {
    cx: &'a UiCtx,
    key: &'a str,
    scope: &'a str,
    store: &'a WidgetStore,
    host: &'a Rc<dyn DesktopHost>,
    theme: &'a AntTheme,
    dark: bool,
    is_zh: bool,
    show_toolbox: bool,
    show_trashcan: bool,
    on_change: Option<&'a BlocklyWorkspaceChangeFn>,
    on_renderer_change: Option<&'a BlocklyRendererChangeFn>,
    on_focus_toggle: Option<&'a BlocklyActionFn>,
    on_escape: Option<&'a BlocklyActionFn>,
    parts: &'a PartModifiers<BlocklyPart>,
}

const fn renderer_id(r: BlocklyRendererStyle) -> &'static str {
    match r {
        BlocklyRendererStyle::Zelos => "zelos",
        BlocklyRendererStyle::Geras => "geras",
        BlocklyRendererStyle::Thrasos => "thrasos",
    }
}

const fn code_target_id(t: CodeTarget) -> &'static str {
    match t {
        CodeTarget::Python => "python",
        CodeTarget::JavaScript => "js",
        CodeTarget::Rust => "rust",
        CodeTarget::Lua => "lua",
    }
}

const fn category_icon(cat: BlockCategory) -> &'static Icon {
    match cat {
        BlockCategory::Events => &core_icons::THUNDERBOLT,
        BlockCategory::Logic => &core_icons::BRANCHES,
        BlockCategory::Loops => &core_icons::SYNC,
        BlockCategory::Math => &core_icons::SLIDERS,
        BlockCategory::Text => &core_icons::FILE_TEXT,
        BlockCategory::Lists => &core_icons::TABLE,
        BlockCategory::Variables => &core_icons::EDIT,
        BlockCategory::Functions => &core_icons::API,
        BlockCategory::Hardware => &core_icons::CONTROL,
    }
}

fn popup_surface_bg(dark: bool) -> Color {
    if dark { hex(0x1F242D) } else { hex(0xFFFFFF) }
}

fn popup_surface_border(dark: bool) -> Color {
    if dark { hex(0x363D4A) } else { hex(0xD9D9D9) }
}

fn opaque_capsule_colors(dark: bool) -> (Color, Color, Color) {
    if dark {
        (hex(0x1E2430), hex(0xF1F5F9), hex(0x475569))
    } else {
        (hex(0xFFFFFF), hex(0x141414), hex(0xCBD5E1))
    }
}

fn ensure_aa_ink(preferred: Color, bg: Color) -> Color {
    if contrast_ratio(preferred, bg) >= 4.5 {
        return preferred;
    }
    let dark_ink = hex(0x141414);
    let light_ink = hex(0xFFFFFF);
    if contrast_ratio(dark_ink, bg) >= contrast_ratio(light_ink, bg) {
        dark_ink
    } else {
        light_ink
    }
}

fn trash_rect_for_canvas(canvas_size: (f32, f32)) -> [f32; 4] {
    let x = (canvas_size.0 - TRASH_MARGIN - TRASH_SIZE).max(8.0);
    let y = (canvas_size.1 - TRASH_MARGIN - TRASH_SIZE).max(8.0);
    [x, y, TRASH_SIZE, TRASH_SIZE]
}

fn point_in_rect(pt: [f32; 2], rect: [f32; 4]) -> bool {
    pt[0] >= rect[0] && pt[0] <= rect[0] + rect[2] && pt[1] >= rect[1] && pt[1] <= rect[1] + rect[3]
}

fn apply_snap_connection(ws: &mut BlockWorkspace, snap: &SnapCandidate) -> bool {
    match &snap.target_kind {
        SnapTargetKind::ValueInput { name, .. } => {
            ws.connect_value(&snap.target_block_id, name, &snap.moving_block_id)
        }
        SnapTargetKind::Next => ws.connect_next(&snap.target_block_id, &snap.moving_block_id),
        SnapTargetKind::Previous => ws.connect_next(&snap.moving_block_id, &snap.target_block_id),
        SnapTargetKind::StatementMouth { name } => {
            ws.connect_statement(&snap.target_block_id, name, &snap.moving_block_id)
        }
        SnapTargetKind::Output(_) => false,
    }
}

fn map_mutator_action(action: &str, ws: &BlockWorkspace, block_id: &str) -> Option<MutatorAction> {
    match action {
        "+if" => Some(MutatorAction::AddElseIf),
        "-if" => Some(MutatorAction::RemoveElseIf),
        "else" => Some(MutatorAction::ToggleElse),
        "+item" => Some(MutatorAction::AddItem),
        "-item" => Some(MutatorAction::RemoveItem),
        "+param" => {
            let next_n = ws
                .get(block_id)
                .map(|b| match &b.mutator {
                    MutatorState::ProcedureMutator { params } => params.len() + 1,
                    _ => 1,
                })
                .unwrap_or(1);
            Some(MutatorAction::AddParam(format!("p{next_n}")))
        }
        "-param" => Some(MutatorAction::RemoveParam),
        _ => None,
    }
}

fn find_field_box_rect(layout: &WorkspaceLayout, block_id: &str, field_name: &str) -> Option<[f32; 4]> {
    let m = layout.blocks.get(block_id)?;
    for r in &m.rows {
        if let MeasuredRow::Inline { fields, .. } = r {
            for fb in fields {
                if fb.name.as_deref() == Some(field_name) {
                    return Some([m.x + fb.rect[0], m.y + fb.rect[1], fb.rect[2], fb.rect[3]]);
                }
            }
        }
    }
    None
}

fn is_canvas_rect_visible(rect: [f32; 4], cw: f32, ch: f32, margin: f32) -> bool {
    rect[0] + rect[2] >= -margin
        && rect[0] <= cw + margin
        && rect[1] + rect[3] >= -margin
        && rect[1] <= ch + margin
}

fn status_badge_style(status: RuntimeStatus, dark: bool, is_zh: bool) -> (&'static str, Color, Color) {
    match status {
        RuntimeStatus::Idle => (
            if is_zh { "就绪" } else { "Idle" },
            if dark { hex(0x27303F) } else { hex(0xE2E8F0) },
            if dark { hex(0xE2E8F0) } else { hex(0x1E293B) },
        ),
        RuntimeStatus::Running => (
            if is_zh { "运行中" } else { "Running" },
            if dark { hex(0x112A45) } else { hex(0xDBEAFE) },
            if dark { hex(0x93C5FD) } else { hex(0x1E40AF) },
        ),
        RuntimeStatus::Completed => (
            if is_zh { "已完成" } else { "Completed" },
            if dark { hex(0x143326) } else { hex(0xDCFCE7) },
            if dark { hex(0x86EFAC) } else { hex(0x166534) },
        ),
        RuntimeStatus::StepLimitReached => (
            if is_zh { "步数上限" } else { "Step Limit" },
            if dark { hex(0x3B2A14) } else { hex(0xFEF3C7) },
            if dark { hex(0xFCD34D) } else { hex(0x92400E) },
        ),
        RuntimeStatus::Error => (
            if is_zh { "错误" } else { "Error" },
            if dark { hex(0x3E1B1E) } else { hex(0xFEE2E2) },
            if dark { hex(0xFCA5A5) } else { hex(0x991B1B) },
        ),
    }
}

fn render_icon(ic: &'static Icon, size: f32, color: Color, cx: &UiCtx) -> El {
    AntIcon::new(ic).size(size).color(color).build(cx).shrink_by(0.0)
}

#[allow(clippy::too_many_arguments)]
fn build_ctrl_btn(
    cx: &UiCtx,
    key: String,
    label: impl Into<String>,
    icon: Option<&'static Icon>,
    short_text: Option<&str>,
    active: bool,
    primary: bool,
    disabled: bool,
    on_press: TxHandler,
) -> El {
    let theme = cx.theme();
    let dark = theme.dark;
    let lbl = label.into();
    let (bg, fg, border_c) = if disabled {
        (
            if dark { hex(0x1C212B) } else { hex(0xF1F5F9) },
            if dark { hex(0x64748B) } else { hex(0x94A3B8) },
            if dark { hex(0x2D3542) } else { hex(0xE2E8F0) },
        )
    } else if primary {
        (hex(0x0958D9), hex(0xFFFFFF), hex(0x003EB3))
    } else if active {
        (
            if dark { hex(0x172B4D) } else { hex(0xE6F4FF) },
            if dark { hex(0x91CAFF) } else { hex(0x0958D9) },
            if dark { hex(0x3B82F6) } else { hex(0x91CAFF) },
        )
    } else {
        (
            if dark { hex(0x212834) } else { hex(0xFFFFFF) },
            if dark { hex(0xE2E8F0) } else { hex(0x1F2937) },
            if dark { hex(0x374151) } else { hex(0xD1D5DB) },
        )
    };
    let eff_fg = if disabled { fg } else { ensure_aa_ink(fg, bg) };
    let mut b = row()
        .key(key)
        .role("button")
        .label(lbl)
        .h(26.0)
        .px(if short_text.is_some() { 8.0 } else { 6.0 })
        .gap(4.0)
        .center()
        .radius(theme.border_radius_sm)
        .fill(bg)
        .border(1.0, border_c)
        .shrink_by(0.0)
        .motion(Spring::NONE)
        .hover_motion(Anim::INSTANT, Anim::INSTANT)
        .keyboard_focus_only();
    if disabled {
        b = b.cursor(Cursor::NotAllowed).aria_disabled(true);
    } else {
        let hover_bg = if primary {
            hex(0x003EB3)
        } else if dark {
            hex(0x2B3444)
        } else {
            hex(0xF1F5F9)
        };
        b = b
            .cursor(Cursor::Pointer)
            .focusable(true)
            .press_on_return()
            .hover_fill(hover_bg)
            .on_press(on_press);
    }
    if let Some(ic) = icon {
        b = b.child(render_icon(ic, 13.0, eff_fg, cx));
    }
    if let Some(t) = short_text {
        b = b.child(
            text(t.to_owned())
                .font(TextStyle::new(11.5, if primary || active { 600.0 } else { 500.0 }).lh(14.0))
                .color(eff_fg),
        );
    }
    b
}

#[allow(clippy::too_many_arguments)]
fn build_controls_bar(
    env: &BuildEnv<'_>,
    cx: &UiCtx,
    ui: &BlocklyUiState,
    ws: &BlockWorkspace,
    layout: &WorkspaceLayout,
    bg: Color,
    border_col: Color,
    show_inspector_toggle: bool,
    inspector_visible: bool,
    focus_mode: bool,
) -> El {
    let is_zh = env.is_zh;
    let key = env.key;
    let dark = env.dark;
    let sep_col = if dark { hex(0x334155) } else { hex(0xD1D5DB) };
    let divider = || el().w(1.0).h(16.0).fill(sep_col).shrink_by(0.0);

    // Run / Step / Reset
    let (st_run, sc_run, k_run) = (env.store.clone(), env.scope.to_owned(), key.to_owned());
    let run_btn = build_ctrl_btn(
        cx,
        format!("{key}-act-run"),
        if is_zh { "运行积木程序" } else { "Run workspace program" },
        Some(&core_icons::PLAY_CIRCLE),
        Some(if is_zh { "运行" } else { "Run" }),
        false,
        true,
        false,
        TxHandler::from_erased(move |_, tx| {
            st_run.update(&sc_run, &k_run, BlocklyUiState::default, |u| {
                let w = u.ws.clone().unwrap_or_default();
                let _ = u.runtime.run_all(&w);
                u.inspector_tab = InspectorTab::Run;
                u.inspector_open_override = Some(true);
            });
            tx.instant();
        }),
    );

    let (st_stp, sc_stp, k_stp) = (env.store.clone(), env.scope.to_owned(), key.to_owned());
    let step_btn = build_ctrl_btn(
        cx,
        format!("{key}-act-step"),
        if is_zh { "单步执行" } else { "Step execution" },
        Some(&core_icons::CARET_RIGHT),
        Some(if is_zh { "单步" } else { "Step" }),
        ui.runtime.status == RuntimeStatus::Running,
        false,
        false,
        TxHandler::from_erased(move |_, tx| {
            st_stp.update(&sc_stp, &k_stp, BlocklyUiState::default, |u| {
                let w = u.ws.clone().unwrap_or_default();
                if matches!(
                    u.runtime.status,
                    RuntimeStatus::Idle | RuntimeStatus::Completed | RuntimeStatus::StepLimitReached
                ) {
                    u.runtime.load(&w);
                }
                let _ = u.runtime.step_one(&w);
                u.inspector_tab = InspectorTab::Run;
                u.inspector_open_override = Some(true);
            });
            tx.instant();
        }),
    );

    let (st_rst, sc_rst, k_rst) = (env.store.clone(), env.scope.to_owned(), key.to_owned());
    let reset_btn = build_ctrl_btn(
        cx,
        format!("{key}-act-reset"),
        if is_zh { "重置运行状态" } else { "Reset runtime" },
        Some(&core_icons::RELOAD),
        Some(if is_zh { "重置" } else { "Reset" }),
        false,
        false,
        false,
        TxHandler::from_erased(move |_, tx| {
            st_rst.update(&sc_rst, &k_rst, BlocklyUiState::default, |u| {
                u.runtime.reset();
            });
            tx.instant();
        }),
    );

    // Clean Up / Undo / Redo
    let (st_cl, sc_cl, k_cl, cb_cl) = (
        env.store.clone(),
        env.scope.to_owned(),
        key.to_owned(),
        env.on_change.cloned(),
    );
    let show_toolbox_cl = env.show_toolbox;
    let cleanup_btn = build_ctrl_btn(
        cx,
        format!("{key}-act-cleanup"),
        if is_zh { "整理积木布局" } else { "Clean up blocks" },
        Some(&core_icons::APPSTORE),
        Some(if is_zh { "整理" } else { "Clean Up" }),
        false,
        false,
        false,
        TxHandler::from_erased(move |sa, tx| {
            let mut next_ws = None;
            st_cl.update(&sc_cl, &k_cl, BlocklyUiState::default, |u| {
                if let Some(w) = &mut u.ws {
                    w.push_undo_snapshot();
                    w.clean_up_blocks();
                    let lay = layout_workspace(w, u.renderer, is_zh, dark);
                    let cw = u.canvas_size.0.max(200.0);
                    let ch = u.canvas_size.1.max(200.0);
                    let left_inset = active_flyout_inset(show_toolbox_cl, u.active_category, cw);
                    u.viewport = compute_fit_viewport_with_insets(&lay, cw, ch, left_inset, 0.0);
                    u.needs_initial_fit = !u.canvas_measured;
                    next_ws = Some(w.clone());
                } else {
                    u.needs_initial_fit = true;
                }
            });
            if let (Some(w), Some(cb)) = (next_ws, cb_cl.as_ref()) {
                cb(sa, &w, tx);
            }
            tx.instant();
        }),
    );

    let (st_un, sc_un, k_un, cb_un) = (
        env.store.clone(),
        env.scope.to_owned(),
        key.to_owned(),
        env.on_change.cloned(),
    );
    let undo_btn = build_ctrl_btn(
        cx,
        format!("{key}-undo"),
        if is_zh { "撤销 (Ctrl+Z)" } else { "Undo (Ctrl+Z)" },
        Some(&core_icons::UNDO),
        None,
        false,
        false,
        !ws.can_undo(),
        TxHandler::from_erased(move |sa, tx| {
            let mut next_ws = None;
            st_un.update(&sc_un, &k_un, BlocklyUiState::default, |u| {
                if let Some(w) = &mut u.ws
                    && w.undo()
                {
                    next_ws = Some(w.clone());
                }
            });
            if let (Some(w), Some(cb)) = (next_ws, cb_un.as_ref()) {
                cb(sa, &w, tx);
            }
            tx.instant();
        }),
    );

    let (st_re, sc_re, k_re, cb_re) = (
        env.store.clone(),
        env.scope.to_owned(),
        key.to_owned(),
        env.on_change.cloned(),
    );
    let redo_btn = build_ctrl_btn(
        cx,
        format!("{key}-redo"),
        if is_zh { "重做 (Ctrl+Y)" } else { "Redo (Ctrl+Y)" },
        Some(&core_icons::REDO),
        None,
        false,
        false,
        !ws.can_redo(),
        TxHandler::from_erased(move |sa, tx| {
            let mut next_ws = None;
            st_re.update(&sc_re, &k_re, BlocklyUiState::default, |u| {
                if let Some(w) = &mut u.ws
                    && w.redo()
                {
                    next_ws = Some(w.clone());
                }
            });
            if let (Some(w), Some(cb)) = (next_ws, cb_re.as_ref()) {
                cb(sa, &w, tx);
            }
            tx.instant();
        }),
    );

    // Renderer Style Switchers
    let mut style_group = row().gap(4.0).center_y().shrink_by(0.0);
    for style in BlocklyRendererStyle::ALL {
        let (st_r, sc_r, k_r, cb_r) = (
            env.store.clone(),
            env.scope.to_owned(),
            key.to_owned(),
            env.on_renderer_change.cloned(),
        );
        let active = ui.renderer == style;
        let btn = build_ctrl_btn(
            cx,
            format!("{key}-renderer-{}", renderer_id(style)),
            format!(
                "{} {}",
                if is_zh { "渲染风格" } else { "Renderer style" },
                style.name()
            ),
            None,
            Some(style.name()),
            active,
            false,
            false,
            TxHandler::from_erased(move |sa, tx| {
                st_r.update(&sc_r, &k_r, BlocklyUiState::default, |u| {
                    u.renderer = style;
                });
                if let Some(cb) = cb_r.as_ref() {
                    cb(sa, style, tx);
                }
                tx.instant();
            }),
        );
        style_group = style_group.child(btn);
    }

    // Zoom Controls
    let (st_zo, sc_zo, k_zo) = (env.store.clone(), env.scope.to_owned(), key.to_owned());
    let zoom_out_btn = build_ctrl_btn(
        cx,
        format!("{key}-zoom-out"),
        if is_zh { "缩小画布" } else { "Zoom out" },
        Some(&core_icons::MINUS),
        None,
        false,
        false,
        false,
        TxHandler::from_erased(move |_, tx| {
            st_zo.update(&sc_zo, &k_zo, BlocklyUiState::default, |u| {
                let c = [u.canvas_size.0 * 0.5, u.canvas_size.1 * 0.5];
                u.viewport = u.viewport.zoom_at_screen_point(c, u.viewport.zoom / 1.18);
            });
            tx.instant();
        }),
    );

    let zoom_pct = el()
        .w(36.0)
        .center()
        .shrink_by(0.0)
        .child(
            text(format!("{:.0}%", ui.viewport.zoom * 100.0))
                .font(env.theme.font_tabular(11.0))
                .color(ensure_aa_ink(
                    if dark { hex(0xCBD5E1) } else { hex(0x334155) },
                    bg,
                )),
        );

    let (st_zi, sc_zi, k_zi) = (env.store.clone(), env.scope.to_owned(), key.to_owned());
    let zoom_in_btn = build_ctrl_btn(
        cx,
        format!("{key}-zoom-in"),
        if is_zh { "放大画布" } else { "Zoom in" },
        Some(&core_icons::PLUS),
        None,
        false,
        false,
        false,
        TxHandler::from_erased(move |_, tx| {
            st_zi.update(&sc_zi, &k_zi, BlocklyUiState::default, |u| {
                let c = [u.canvas_size.0 * 0.5, u.canvas_size.1 * 0.5];
                u.viewport = u.viewport.zoom_at_screen_point(c, u.viewport.zoom * 1.18);
            });
            tx.instant();
        }),
    );

    let (st_zf, sc_zf, k_zf) = (env.store.clone(), env.scope.to_owned(), key.to_owned());
    let fit_layout = layout.clone();
    let show_toolbox_zf = env.show_toolbox;
    let zoom_fit_btn = build_ctrl_btn(
        cx,
        format!("{key}-zoom-fit"),
        if is_zh { "适配全部积木" } else { "Fit blocks to viewport" },
        Some(&core_icons::EXPAND),
        Some(if is_zh { "适配" } else { "Fit" }),
        false,
        false,
        false,
        TxHandler::from_erased(move |_, tx| {
            st_zf.update(&sc_zf, &k_zf, BlocklyUiState::default, |u| {
                let cw = u.canvas_size.0.max(200.0);
                let ch = u.canvas_size.1.max(200.0);
                let left_inset = active_flyout_inset(show_toolbox_zf, u.active_category, cw);
                u.viewport =
                    compute_fit_viewport_with_insets(&fit_layout, cw, ch, left_inset, 0.0);
                u.needs_initial_fit = false;
            });
            tx.instant();
        }),
    );

    let mut bar = row()
        .key(format!("{key}-controls"))
        .w_full()
        .min_w(0.0)
        .px(8.0)
        .py(5.0)
        .gap(6.0)
        .flex_wrap()
        .center_y()
        .fill(bg)
        .border_sides([0.0, 0.0, 1.0, 0.0], border_col)
        .shrink_by(0.0)
        .child(run_btn)
        .child(step_btn)
        .child(reset_btn)
        .child(divider())
        .child(cleanup_btn)
        .child(undo_btn)
        .child(redo_btn)
        .child(divider())
        .child(style_group)
        .child(divider())
        .child(zoom_out_btn)
        .child(zoom_pct)
        .child(zoom_in_btn)
        .child(zoom_fit_btn);

    if show_inspector_toggle {
        let (st_it, sc_it, k_it) = (env.store.clone(), env.scope.to_owned(), key.to_owned());
        let insp_btn = build_ctrl_btn(
            cx,
            format!("{key}-inspector-toggle"),
            if is_zh {
                if inspector_visible { "收起检查器" } else { "展开检查器" }
            } else if inspector_visible {
                "Hide inspector"
            } else {
                "Show inspector"
            },
            Some(&core_icons::CODE),
            Some(if is_zh { "面板" } else { "Panel" }),
            inspector_visible,
            false,
            false,
            TxHandler::from_erased(move |_, tx| {
                st_it.update(&sc_it, &k_it, BlocklyUiState::default, |u| {
                    u.inspector_open_override = Some(!inspector_visible);
                });
                tx.instant();
            }),
        );
        bar = bar.child(insp_btn);
    }

    let focus_cb = env.on_focus_toggle.cloned();
    let focus_btn = build_ctrl_btn(
        cx,
        format!("{key}-act-focus"),
        if is_zh {
            if focus_mode { "退出专注 (Esc)" } else { "全屏专注画布" }
        } else if focus_mode {
            "Exit focus mode (Esc)"
        } else {
            "Focus workspace"
        },
        Some(if focus_mode {
            &core_icons::FULLSCREEN_EXIT
        } else {
            &core_icons::FULLSCREEN
        }),
        Some(if is_zh {
            if focus_mode { "退出专注" } else { "专注" }
        } else if focus_mode {
            "Exit"
        } else {
            "Focus"
        }),
        focus_mode,
        false,
        false,
        TxHandler::from_erased(move |sa, tx| {
            if let Some(cb) = focus_cb.as_ref() {
                cb(sa, tx);
            }
        }),
    );
    bar.child(focus_btn)
}

fn build_toolbox(
    env: &BuildEnv<'_>,
    cx: &UiCtx,
    active_category: Option<BlockCategory>,
    compact: bool,
    bg: Color,
    border_col: Color,
) -> El {
    let w = if compact { TOOLBOX_W_COMPACT } else { TOOLBOX_W_FULL };
    let scroll_key = format!("{}-toolbox-scroll", env.key);
    let sb_key = format!("{}-toolbox-sb", env.key);
    let mut items_vec: Vec<El> = Vec::with_capacity(BlockCategory::ALL.len());

    for cat in BlockCategory::ALL {
        let is_active = active_category == Some(cat);
        let cat_lbl = cat.label(env.is_zh);
        let row_bg = if is_active {
            if env.dark { hex(0x1E293B) } else { hex(0xE6F4FF) }
        } else {
            bg
        };
        let hover_bg = if env.dark { hex(0x243044) } else { hex(0xF1F5F9) };
        let fg = ensure_aa_ink(
            if is_active {
                if env.dark { hex(0xF8FAFC) } else { hex(0x0F172A) }
            } else if env.dark {
                hex(0xCBD5E1)
            } else {
                hex(0x1F2937)
            },
            row_bg,
        );
        let (st_c, sc_c, k_c) = (env.store.clone(), env.scope.to_owned(), env.key.to_owned());
        let is_zh_c = env.is_zh;
        let dark_c = env.dark;
        let mut item = row()
            .key(format!("{}-cat-{}", env.key, cat.id()))
            .role("button")
            .label(cat_lbl)
            .w_full()
            .h(34.0)
            .pr(if compact { 4.0 } else { 8.0 })
            .gap(if compact { 0.0 } else { 7.0 })
            .center_y()
            .fill(row_bg)
            .hover_fill(hover_bg)
            .cursor(Cursor::Pointer)
            .focusable(true)
            .keyboard_focus_only()
            .press_on_return()
            .motion(Spring::NONE)
            .hover_motion(Anim::INSTANT, Anim::INSTANT)
            .on_press(TxHandler::from_erased(move |_, tx| {
                st_c.update(&sc_c, &k_c, BlocklyUiState::default, |u| {
                    u.popup = None;
                    u.trashcan_open = false;
                    let opening = u.active_category != Some(cat);
                    u.active_category = if opening { Some(cat) } else { None };
                    if opening
                        && let Some(ref w) = u.ws
                    {
                        let lay = layout_workspace(w, u.renderer, is_zh_c, dark_c);
                        ensure_blocks_clear_flyout(u, &lay);
                    }
                });
                tx.instant();
            }))
            .child(el().w(4.0).h_full().fill(cat.color()).shrink_by(0.0));

        if compact {
            item = item.child(
                el().grow(1.0)
                    .h_full()
                    .center()
                    .child(render_icon(category_icon(cat), 15.0, fg, cx)),
            );
        } else {
            item = item
                .pl(6.0)
                .child(render_icon(category_icon(cat), 14.0, fg, cx))
                .child(
                    text(cat_lbl)
                        .font(TextStyle::new(12.0, if is_active { 600.0 } else { 500.0 }).lh(15.0))
                        .color(fg)
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                );
        }
        items_vec.push(item);
    }

    let scroll_wrap = wrap_with_overlay_scrollbar(
        env,
        format!("{}-toolbox-scroll-wrap", env.key),
        scroll_key.clone(),
        &sb_key,
        true,
        false,
        false,
        border_col,
        move |sb| {
            let mut list = col()
                .key(scroll_key)
                .w_full()
                .h_full()
                .min_h(0.0)
                .py(4.0)
                .gap(2.0)
                .scroll(ScrollSpec::default())
                .overscroll_behavior(OverscrollBehavior::Contain)
                .chain_scroll_offset(move |pos: ScrollPos| sb.sync_v(pos));
            for item in items_vec {
                list = list.child(item);
            }
            list
        },
    );

    col()
        .key(format!("{}-toolbox", env.key))
        .w(w)
        .h_full()
        .min_h(0.0)
        .fill(bg)
        .border_sides([0.0, 1.0, 0.0, 0.0], border_col)
        .shrink_by(0.0)
        .child(scroll_wrap)
}

fn build_flyout_drawer(
    env: &BuildEnv<'_>,
    cx: &UiCtx,
    ui: &BlocklyUiState,
    cat: BlockCategory,
    style: BlocklyRendererStyle,
    canvas_w: f32,
) -> El {
    let dark = env.dark;
    let is_zh = env.is_zh;
    let bg = if dark { hex(0x161B22) } else { hex(0xF8FAFC) };
    let card_bg = if dark { hex(0x1F242D) } else { hex(0xFFFFFF) };
    let border_c = if dark { hex(0x334155) } else { hex(0xCBD5E1) };
    let fw = flyout_width_for_canvas(canvas_w);
    let defs = catalog_by_category(cat);

    // Keep the flyout mounted and NOT `.inert()` while a card drag is active so Rune's
    // drag capture survives all the way to `Phase::Up`. Dim over the flyout cancel zone
    // and visually hide once the pointer crosses onto the open canvas.
    let drawer_opacity = match &ui.drag {
        Some(BlockDragState::FlyoutSpawn {
            moved: true,
            over_flyout: true,
            ..
        }) => 0.35,
        Some(BlockDragState::FlyoutSpawn {
            moved: true,
            over_flyout: false,
            ..
        }) => 0.0,
        _ => 1.0,
    };
    let is_dragging_this = matches!(
        &ui.drag,
        Some(BlockDragState::FlyoutSpawn { moved: true, .. })
    );

    let (st_x, sc_x, k_x) = (env.store.clone(), env.scope.to_owned(), env.key.to_owned());
    let close_btn = el()
        .key(format!("{}-flyout-close", env.key))
        .role("button")
        .label(if is_zh { "关闭积木抽屉" } else { "Close flyout" })
        .size(24.0, 24.0)
        .radius(env.theme.border_radius_sm)
        .fill(bg)
        .hover_fill(if dark { hex(0x2B3444) } else { hex(0xE2E8F0) })
        .center()
        .cursor(Cursor::Pointer)
        .focusable(true)
        .keyboard_focus_only()
        .press_on_return()
        .on_press(TxHandler::from_erased(move |_, tx| {
            st_x.update(&sc_x, &k_x, BlocklyUiState::default, |u| {
                u.active_category = None;
            });
            tx.instant();
        }))
        .child(render_icon(
            &core_icons::CLOSE,
            12.0,
            ensure_aa_ink(if dark { hex(0xE2E8F0) } else { hex(0x1E293B) }, bg),
            cx,
        ));

    let hdr = row()
        .w_full()
        .h(36.0)
        .px(10.0)
        .gap(8.0)
        .center_y()
        .justify_between()
        .fill(bg)
        .border_sides([0.0, 0.0, 1.0, 0.0], border_c)
        .shrink_by(0.0)
        .child(
            row()
                .gap(6.0)
                .center_y()
                .min_w(0.0)
                .child(el().size(8.0, 8.0).radius(4.0).fill(cat.color()).shrink_by(0.0))
                .child(
                    text(cat.label(is_zh))
                        .font(TextStyle::new(12.5, 600.0).lh(16.0))
                        .color(ensure_aa_ink(if dark { hex(0xF8FAFC) } else { hex(0x0F172A) }, bg))
                        .truncate(),
                )
                .child(
                    text(format!("{}", defs.len()))
                        .font(env.theme.font_tabular(11.0))
                        .color(ensure_aa_ink(if dark { hex(0x94A3B8) } else { hex(0x475569) }, bg)),
                ),
        )
        .child(close_btn);

    let scroll_key = format!("{}-flyout-scroll-{}", env.key, cat.id());
    let sb_key = format!("{}-flyout-sb-{}", env.key, cat.id());
    let card_w = (fw - 8.0 - (FLYOUT_SCROLLBAR_LANE_W + 4.0) - 2.0).max(120.0);
    let empty_msg = defs.is_empty().then(|| {
        text(if is_zh { "当前分类暂无积木定义" } else { "No blocks in this category" })
            .font(env.theme.font_sm())
            .color(ensure_aa_ink(if dark { hex(0x94A3B8) } else { hex(0x475569) }, bg))
            .wrap()
    });
    let mut cards: Vec<El> = Vec::with_capacity(defs.len());
    for def in defs {
        cards.push(build_flyout_card(
            env,
            def,
            style,
            card_w,
            card_bg,
            border_c,
            is_dragging_this,
        ));
    }

    let scroll_wrap = wrap_with_overlay_scrollbar(
        env,
        format!("{}-flyout-scroll-wrap", env.key),
        scroll_key.clone(),
        &sb_key,
        true,
        false,
        true,
        border_c,
        move |sb| {
            let mut items_col = col()
                .key(scroll_key)
                .w_full()
                .h_full()
                .min_h(0.0)
                .pl(8.0)
                .pr(FLYOUT_SCROLLBAR_LANE_W + 4.0)
                .py(8.0)
                .gap(8.0)
                .scroll(ScrollSpec::default())
                .overscroll_behavior(OverscrollBehavior::Contain)
                .chain_scroll_offset(move |pos: ScrollPos| sb.sync_v(pos));
            if let Some(msg) = empty_msg {
                items_col = items_col.child(msg);
            } else {
                for card in cards {
                    items_col = items_col.child(card);
                }
            }
            items_col
        },
    );

    let drawer = col()
        .key(format!("{}-flyout", env.key))
        .pin(Some(0.0), Some(0.0), None, Some(0.0))
        .w(fw)
        .min_h(0.0)
        .opacity(drawer_opacity)
        .motion(Spring::NONE)
        .fill(bg)
        .border_sides([0.0, 1.0, 0.0, 0.0], border_c)
        .box_shadow(Shadow {
            x: if dark { 6.0 } else { 4.0 },
            y: 0.0,
            blur: 14.0,
            color: if dark { Color::BLACK.alpha(0.45) } else { Color::BLACK.alpha(0.14) },
            ..Shadow::default()
        })
        .child(hdr)
        .child(scroll_wrap);

    env.parts.apply_part(BlocklyPart::Flyout, drawer, env.theme)
}

fn build_flyout_card(
    env: &BuildEnv<'_>,
    def: &'static BlockDefinition,
    style: BlocklyRendererStyle,
    card_w: f32,
    card_bg: Color,
    border_c: Color,
    is_dragging: bool,
) -> El {
    let dark = env.dark;
    let is_zh = env.is_zh;
    let kind_s = def.kind.clone();
    let label_str = if is_zh && !def.label_zh.is_empty() {
        def.label_zh.clone()
    } else {
        def.label.clone()
    };
    let tooltip_str = if is_zh && !def.tooltip_zh.is_empty() {
        def.tooltip_zh.clone()
    } else {
        def.tooltip.clone()
    };
    let card_w = card_w.max(120.0);
    let preview_w = (card_w - 16.0).max(104.0);
    let preview_scene = build_single_block_preview_scene(&kind_s, style, is_zh, dark);
    let preview_h = if let Some((_, ref lay)) = preview_scene
        && let Some([_, _, bw_w, bh_w]) = lay.world_bounds
    {
        let fit_w_scale = ((preview_w - 16.0) / bw_w.max(1.0)).clamp(0.4, 0.92);
        (bh_w * fit_w_scale + 16.0).clamp(44.0, 118.0)
    } else {
        46.0
    };
    let preview_vp = preview_scene
        .as_ref()
        .map(|(_, lay)| compute_preview_viewport(lay, [preview_w, preview_h]))
        .unwrap_or_default();
    let preview_box = if let Some((p_ws, p_lay)) = preview_scene {
        let ws_draw = p_ws.clone();
        let lay_draw = p_lay.clone();
        let preview_canvas = canvas_with(move |_box_sz, _| {
            paint_workspace(
                &ws_draw,
                &lay_draw,
                preview_vp,
                style,
                dark,
                &PaintOverlayState::default(),
            )
        })
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .clip_rounded(0.0)
        .inert();
        let preview_labels = render_block_text_layer(
            &p_ws,
            &p_lay,
            preview_vp,
            is_zh,
            dark,
            None,
            None,
            format!("{}-flyout-labels-{}", env.key, def.kind),
        );
        el().key(format!("{}-flyout-preview-{}", env.key, def.kind))
            .w(preview_w)
            .h(preview_h)
            .clip_rounded(0.0)
            .inert()
            .a11y_hidden()
            .child(preview_canvas)
            .child(preview_labels)
    } else {
        el().w(preview_w).h(preview_h).inert().a11y_hidden()
    };

    let (st_p, sc_p, k_p, cb_p) = (
        env.store.clone(),
        env.scope.to_owned(),
        env.key.to_owned(),
        env.on_change.cloned(),
    );
    let kind_press = kind_s.clone();
    let show_toolbox_p = env.show_toolbox;

    let (st_d, sc_d, k_d, cb_d) = (
        env.store.clone(),
        env.scope.to_owned(),
        env.key.to_owned(),
        env.on_change.cloned(),
    );
    let kind_drag = kind_s;
    let show_toolbox_d = env.show_toolbox;
    let show_trashcan_d = env.show_trashcan;

    let shape_tag = match def.shape {
        BlockShapeKind::Hat => "Hat",
        BlockShapeKind::Statement => "Stmt",
        BlockShapeKind::Terminal => "End",
        BlockShapeKind::Value => "Val",
        BlockShapeKind::Boolean => "Bool",
    };

    col()
        .key(format!("{}-flyout-{}", env.key, def.kind))
        .role("button")
        .label(format!(
            "{} {label_str}",
            if is_zh { "添加积木" } else { "Add block" }
        ))
        .w(card_w)
        .padding(7.0)
        .gap(4.0)
        .radius(env.theme.border_radius_sm)
        .fill(card_bg)
        .border(1.0, border_c)
        .hover_fill(if dark { hex(0x28303D) } else { hex(0xF1F5F9) })
        .cursor(if is_dragging {
            Cursor::Grabbing
        } else {
            Cursor::Grab
        })
        .focusable(true)
        .keyboard_focus_only()
        .press_on_return()
        .motion(Spring::NONE)
        .hover_motion(Anim::INSTANT, Anim::INSTANT)
        .on_press(TxHandler::from_erased(move |sa, tx| {
            let cur_frame = tx.frame_id();
            let mut next_ws = None;
            st_p.update(&sc_p, &k_p, BlocklyUiState::default, |u| {
                if u.suppress_flyout_press_frame.take() == Some(cur_frame) {
                    return;
                }
                let fw = active_flyout_inset(show_toolbox_p, u.active_category, u.canvas_size.0);
                let spawn_seq = u.spawn_seq;
                u.spawn_seq = u.spawn_seq.wrapping_add(1);
                if let Some(w) = &mut u.ws {
                    let world_pos = compute_unobscured_spawn_pos(
                        w,
                        &kind_press,
                        u.viewport,
                        u.renderer,
                        is_zh,
                        dark,
                        u.canvas_size,
                        fw,
                        spawn_seq,
                    );
                    w.push_undo_snapshot();
                    if let Some(new_id) = w.create_block(&kind_press, world_pos[0], world_pos[1]) {
                        w.bring_to_front(&new_id);
                        u.selected_id = Some(new_id);
                        next_ws = Some(w.clone());
                    }
                }
            });
            if let (Some(w), Some(cb)) = (next_ws, cb_p.as_ref()) {
                cb(sa, &w, tx);
            }
            tx.instant();
        }))
        .on_drag_handler(DragHandler::from_erased(move |sa, d: &mut Drag, tx| {
            let drag_frame = d.frame_id();
            if d.cancelled() {
                st_d.update(&sc_d, &k_d, BlocklyUiState::default, |u| {
                    if let Some(BlockDragState::FlyoutSpawn {
                        pre_drag_ws,
                        pre_drag_selected_id,
                        ..
                    }) = u.drag.take()
                    {
                        if let Some(prev) = pre_drag_ws {
                            u.ws = Some(prev);
                        }
                        u.selected_id = pre_drag_selected_id;
                    }
                    u.suppress_flyout_press_frame = Some(drag_frame);
                });
                tx.instant();
                return;
            }
            match d.phase {
                Phase::Down => {
                    st_d.update(&sc_d, &k_d, BlocklyUiState::default, |u| {
                        u.suppress_flyout_press_frame = None;
                        u.drag = Some(BlockDragState::FlyoutSpawn {
                            kind: kind_drag.clone(),
                            created_block_id: None,
                            pre_drag_ws: None,
                            pre_drag_selected_id: u.selected_id.clone(),
                            snap_candidate: None,
                            over_trash: false,
                            over_flyout: true,
                            moved: false,
                        });
                    });
                }
                Phase::Move => {
                    let wp = d.window_point();
                    let moved_past = d.dx.abs() > FLYOUT_DRAG_THRESHOLD_PX
                        || d.dy.abs() > FLYOUT_DRAG_THRESHOLD_PX;
                    let mut dirty = false;
                    st_d.update(&sc_d, &k_d, BlocklyUiState::default, |u| {
                        let canvas_pt = [wp[0] - u.canvas_origin.0, wp[1] - u.canvas_origin.1];
                        let world_pt = u.viewport.screen_to_world(canvas_pt);
                        let fw =
                            active_flyout_inset(show_toolbox_d, u.active_category, u.canvas_size.0);
                        let over_flyout = canvas_pt[0] < fw;
                        let over_trash = show_trashcan_d
                            && point_in_rect(canvas_pt, trash_rect_for_canvas(u.canvas_size));
                        let Some(BlockDragState::FlyoutSpawn {
                            kind,
                            created_block_id,
                            pre_drag_ws,
                            snap_candidate,
                            over_trash: ot,
                            over_flyout: of,
                            moved,
                            ..
                        }) = &mut u.drag
                        else {
                            return;
                        };
                        if !*moved && !moved_past {
                            return;
                        }
                        dirty = true;
                        *moved = true;
                        *ot = over_trash;
                        *of = over_flyout;
                        if created_block_id.is_none()
                            && let Some(w) = &mut u.ws
                        {
                            *pre_drag_ws = Some(w.clone());
                            w.push_undo_snapshot();
                            if let Some(new_id) = w.create_block(kind, world_pt[0], world_pt[1]) {
                                w.bring_to_front(&new_id);
                                u.selected_id = Some(new_id.clone());
                                *created_block_id = Some(new_id);
                            }
                        } else if let (Some(cid), Some(w)) =
                            (created_block_id.as_ref(), u.ws.as_mut())
                            && let Some(b) = w.get_mut(cid)
                        {
                            b.x = world_pt[0];
                            b.y = world_pt[1];
                        }
                        if let (Some(cid), Some(w)) = (created_block_id.as_ref(), u.ws.as_ref()) {
                            *snap_candidate = if over_trash || over_flyout {
                                None
                            } else {
                                let lay = layout_workspace(w, u.renderer, is_zh, dark);
                                find_nearest_snap(
                                    w,
                                    &lay,
                                    cid,
                                    world_pt,
                                    SNAP_THRESHOLD_PX / u.viewport.zoom.max(0.4),
                                )
                            };
                        } else {
                            *snap_candidate = None;
                        }
                    });
                    if dirty {
                        tx.instant();
                    }
                }
                Phase::Up => {
                    let mut next_ws = None;
                    let wp = d.window_point();
                    st_d.update(&sc_d, &k_d, BlocklyUiState::default, |u| {
                        let fw =
                            active_flyout_inset(show_toolbox_d, u.active_category, u.canvas_size.0);
                        let Some(BlockDragState::FlyoutSpawn {
                            created_block_id,
                            pre_drag_ws,
                            pre_drag_selected_id,
                            snap_candidate,
                            over_trash,
                            moved,
                            ..
                        }) = u.drag.take()
                        else {
                            return;
                        };
                        if !moved {
                            return;
                        }
                        u.suppress_flyout_press_frame = Some(drag_frame);
                        let canvas_pt = [wp[0] - u.canvas_origin.0, wp[1] - u.canvas_origin.1];
                        let over_flyout = canvas_pt[0] < fw;
                        let inside_open_canvas = canvas_pt[0] >= fw
                            && canvas_pt[1] >= 0.0
                            && canvas_pt[0] <= u.canvas_size.0
                            && canvas_pt[1] <= u.canvas_size.1;
                        if over_flyout || over_trash || !inside_open_canvas {
                            if let Some(prev) = pre_drag_ws {
                                u.ws = Some(prev);
                            }
                            u.selected_id = pre_drag_selected_id;
                            if !over_flyout {
                                u.active_category = None;
                            }
                            return;
                        }
                        if let (Some(cid), Some(w)) = (created_block_id, u.ws.as_mut()) {
                            let world_pt = u.viewport.screen_to_world(canvas_pt);
                            if let Some(b) = w.get_mut(&cid) {
                                b.x = world_pt[0];
                                b.y = world_pt[1];
                            }
                            if let Some(sc) = snap_candidate {
                                let _ = apply_snap_connection(w, &sc);
                            }
                            u.selected_id = Some(cid);
                            u.active_category = None;
                            next_ws = Some(w.clone());
                        }
                    });
                    if let (Some(w), Some(cb)) = (next_ws, cb_d.as_ref()) {
                        cb(sa, &w, tx);
                    }
                    tx.instant();
                }
            }
        }))
        .child(preview_box)
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .gap(4.0)
                .child(
                    text(label_str)
                        .font(TextStyle::new(11.5, 600.0).lh(14.0))
                        .color(ensure_aa_ink(
                            if dark { hex(0xF1F5F9) } else { hex(0x0F172A) },
                            card_bg,
                        ))
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                )
                .child(
                    text(shape_tag)
                        .font(TextStyle::new(10.0, 500.0).lh(12.0))
                        .color(ensure_aa_ink(
                            if dark { hex(0x94A3B8) } else { hex(0x475569) },
                            card_bg,
                        ))
                        .shrink_by(0.0),
                ),
        )
        .child(
            text(tooltip_str)
                .font(TextStyle::new(10.5, 400.0).lh(13.0))
                .color(ensure_aa_ink(
                    if dark { hex(0x94A3B8) } else { hex(0x475569) },
                    card_bg,
                ))
                .truncate(),
        )
}

#[allow(clippy::too_many_arguments)]
fn build_canvas_stage(
    env: &BuildEnv<'_>,
    cx: &UiCtx,
    ui: &BlocklyUiState,
    ws: &BlockWorkspace,
    layout: &WorkspaceLayout,
    show_toolbox: bool,
    show_trashcan: bool,
    border_col: Color,
) -> El {
    let vp = ui.viewport;
    let dark = env.dark;
    let is_zh = env.is_zh;
    let style = ui.renderer;
    let key = env.key;

    // Layer 1: Zoom-synced opaque-stroke grid background
    let grid_layer = canvas_with(move |box_sz, _| paint_grid_background(box_sz, vp, dark))
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .clip_rounded(0.0)
        .inert();

    // Layer 2: Authentic Blockly vector shapes (shadows, snap ghost, active exec halo)
    let ws_draw = ws.clone();
    let lay_draw = layout.clone();
    let flyout_drag_ids: Vec<String> = match &ui.drag {
        Some(BlockDragState::FlyoutSpawn {
            created_block_id: Some(cid),
            ..
        }) => ws.collect_subtree_ids(cid),
        _ => Vec::new(),
    };
    let dragging_ids: Vec<String> = match &ui.drag {
        Some(BlockDragState::Block { block_id, .. }) => ws.collect_subtree_ids(block_id),
        Some(BlockDragState::FlyoutSpawn {
            created_block_id: Some(_),
            ..
        }) => flyout_drag_ids.clone(),
        _ => Vec::new(),
    };
    let snap_candidate = match &ui.drag {
        Some(BlockDragState::Block { snap_candidate, .. }) => snap_candidate.clone(),
        Some(BlockDragState::FlyoutSpawn { snap_candidate, .. }) => snap_candidate.clone(),
        _ => None,
    };
    let overlay_state = PaintOverlayState {
        selected_id: ui.selected_id.clone(),
        hovered_id: ui.hovered_id.clone(),
        dragging_ids: dragging_ids.clone(),
        snap_candidate,
        active_exec_id: ui.runtime.active_block_id.clone(),
    };
    let flyout_exc_for_canvas = flyout_drag_ids.clone();
    let blocks_layer = canvas_with(move |_box_sz, _| {
        let exc: BTreeSet<&str> = flyout_exc_for_canvas.iter().map(String::as_str).collect();
        let exc_opt = (!exc.is_empty()).then_some(&exc);
        paint_workspace_filtered(
            &ws_draw,
            &lay_draw,
            vp,
            style,
            dark,
            &overlay_state,
            None,
            exc_opt,
        )
    })
    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
    .clip_rounded(0.0)
    .inert();

    // Layer 3: Crisp positioned block labels, opaque editable field capsules, mutator pills
    let flyout_exc_set: BTreeSet<&str> = flyout_drag_ids.iter().map(String::as_str).collect();
    let label_layer = build_block_text_overlay(
        env,
        ui,
        ws,
        layout,
        (!flyout_exc_set.is_empty()).then_some(&flyout_exc_set),
    );

    // Event container wrapping Layers 1..3 (sibling of flyout so flyout wheel never zooms canvas!)
    let (st_l, sc_l, k_l) = (env.store.clone(), env.scope.to_owned(), key.to_owned());
    let lay_fit = layout.clone();
    let canvas_wheel = build_canvas_wheel(env);
    let canvas_move = build_canvas_pointer_move(env, layout);
    let canvas_drag = build_canvas_drag(env, ws, layout);
    let canvas_ctx = build_canvas_context_menu(env, layout);
    let (st_hv, sc_hv, k_hv) = (env.store.clone(), env.scope.to_owned(), key.to_owned());

    let mut canvas_surface = el()
        .key(format!("{key}-canvas-surface"))
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(if dark { hex(0x111827) } else { hex(0xF8FAFC) })
        .clip_rounded(0.0)
        .cursor(if matches!(ui.drag, Some(BlockDragState::Pan { .. })) {
            Cursor::Grabbing
        } else {
            Cursor::Grab
        })
        .instant_changes()
        .on_wheel_handler(canvas_wheel)
        .on_pointer_move_local_handler(canvas_move)
        .on_hover_change_any(move |hovered, tx| {
            if !hovered {
                let had = st_hv
                    .get::<BlocklyUiState>(&sc_hv, &k_hv)
                    .is_some_and(|u| u.hovered_id.is_some());
                if had {
                    st_hv.update(&sc_hv, &k_hv, BlocklyUiState::default, |u| {
                        u.hovered_id = None;
                    });
                    tx.instant();
                }
            }
        })
        .on_drag_handler(canvas_drag)
        .chain_on_secondary_press_local_handler(canvas_ctx)
        .child(grid_layer)
        .child(blocks_layer)
        .child(label_layer);

    // Inline Text/Number editor overlay (interactive, sits directly over the active field)
    if let Some(ie) = &ui.inline_edit {
        canvas_surface = canvas_surface.child(build_inline_field_editor(env, ie));
    }

    // Zero-size anchor probe for ContextMenu / Dropdown / Colour / Variable popups
    if let Some(pos) = match &ui.popup {
        Some(BlocklyPopupState::ContextMenu { canvas_pos, .. }) => Some(*canvas_pos),
        Some(BlocklyPopupState::Dropdown { anchor_pos, .. })
        | Some(BlocklyPopupState::Colour { anchor_pos, .. })
        | Some(BlocklyPopupState::Variable { anchor_pos, .. }) => Some(*anchor_pos),
        None => None,
    } {
        let ax = pos[0].clamp(4.0, (ui.canvas_size.0 - 8.0).max(8.0));
        let ay = pos[1].clamp(4.0, (ui.canvas_size.1 - 8.0).max(8.0));
        canvas_surface = canvas_surface.child(
            el().key(format!("{key}-popup-anchor"))
                .pin(Some(ax), Some(ay), None, None)
                .size(1.0, 1.0)
                .inert()
                .a11y_hidden(),
        );
    }

    // Subtle status pill (Copy / JSON import / error) — static, 0 FPS idle
    if let Some(toast) = &ui.status_toast {
        let t_bg = popup_surface_bg(dark);
        let t_fg = ensure_aa_ink(if dark { hex(0xF1F5F9) } else { hex(0x0F172A) }, t_bg);
        canvas_surface = canvas_surface.child(
            el().key(format!("{key}-toast"))
                .pin(Some(14.0), None, None, Some(14.0))
                .px(10.0)
                .h(26.0)
                .radius(13.0)
                .fill(t_bg)
                .border(1.0, border_col)
                .center()
                .inert()
                .child(text(toast.clone()).font(TextStyle::new(11.0, 500.0).lh(14.0)).color(t_fg)),
        );
    }

    // Empty workspace hint (when no visible blocks)
    if ws.block_count() == 0 {
        let h_bg = popup_surface_bg(dark);
        let h_fg = ensure_aa_ink(if dark { hex(0xCBD5E1) } else { hex(0x334155) }, h_bg);
        canvas_surface = canvas_surface.child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .center()
                .inert()
                .child(
                    col()
                        .padding(18.0)
                        .gap(6.0)
                        .center()
                        .radius(env.theme.border_radius_lg)
                        .fill(h_bg)
                        .border(1.0, border_col)
                        .child(render_icon(&core_icons::APPSTORE, 22.0, h_fg, cx))
                        .child(
                            text(if is_zh {
                                "空白画布：点击左侧分类添加积木"
                            } else {
                                "Empty workspace: pick a category to add blocks"
                            })
                            .font(env.theme.font_strong())
                            .color(h_fg),
                        ),
                ),
        );
    }

    // Bottom-right Trashcan
    if show_trashcan {
        let over_trash = matches!(
            &ui.drag,
            Some(BlockDragState::Block { over_trash: true, .. })
                | Some(BlockDragState::FlyoutSpawn { over_trash: true, .. })
        );
        canvas_surface = canvas_surface.child(build_trashcan_button(
            env,
            cx,
            ui.canvas_size,
            ws.trash.len(),
            over_trash,
            ui.trashcan_open,
        ));
    }

    let mut stage = el()
        .key(format!("{key}-canvas"))
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .h_full()
        .fill(if dark { hex(0x111827) } else { hex(0xF8FAFC) })
        .clip_rounded(0.0)
        .instant_changes()
        .on_layout_any(move |rect, tx| {
            if rect[2].is_finite() && rect[2] > 60.0 && rect[3].is_finite() && rect[3] > 60.0 {
                let mut changed = false;
                st_l.update(&sc_l, &k_l, BlocklyUiState::default, |u| {
                    if (u.canvas_origin.0 - rect[0]).abs() > 0.5
                        || (u.canvas_origin.1 - rect[1]).abs() > 0.5
                    {
                        u.canvas_origin = (rect[0], rect[1]);
                    }
                    if (u.canvas_size.0 - rect[2]).abs() > 2.0
                        || (u.canvas_size.1 - rect[3]).abs() > 2.0
                    {
                        u.canvas_size = (rect[2], rect[3]);
                        changed = true;
                    }
                    u.canvas_measured = true;
                    if u.needs_initial_fit {
                        let left_inset =
                            active_flyout_inset(show_toolbox, u.active_category, rect[2]);
                        u.viewport = compute_fit_viewport_with_insets(
                            &lay_fit,
                            rect[2],
                            rect[3],
                            left_inset,
                            0.0,
                        );
                        u.needs_initial_fit = false;
                        changed = true;
                    }
                });
                if changed {
                    tx.instant();
                } else {
                    tx.live_only();
                }
            } else {
                tx.live_only();
            }
        })
        .child(canvas_surface);

    // Slide-out Flyout Drawer (sibling of canvas_surface so wheel never bubbles to canvas zoom!)
    if show_toolbox
        && let Some(cat) = ui.active_category
    {
        stage = stage.child(build_flyout_drawer(env, cx, ui, cat, ui.renderer, ui.canvas_size.0));
    }

    // Topmost `.inert()` flyout drag-out overlay rendered ABOVE both canvas and flyout.
    let mut drag_overlay = el()
        .key(format!("{key}-flyout-drag-overlay"))
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .clip_rounded(0.0)
        .motion(Spring::NONE)
        .inert()
        .a11y_hidden();
    if !flyout_drag_ids.is_empty() {
        let ws_drag = ws.clone();
        let lay_drag = layout.clone();
        let inc_vec = flyout_drag_ids.clone();
        let drag_state = PaintOverlayState {
            selected_id: ui.selected_id.clone(),
            hovered_id: None,
            dragging_ids: flyout_drag_ids.clone(),
            snap_candidate: None,
            active_exec_id: None,
        };
        let drag_canvas = canvas_with(move |_box_sz, _| {
            let inc: BTreeSet<&str> = inc_vec.iter().map(String::as_str).collect();
            paint_workspace_filtered(
                &ws_drag,
                &lay_drag,
                vp,
                style,
                dark,
                &drag_state,
                Some(&inc),
                None,
            )
        })
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .clip_rounded(0.0)
        .inert();
        let inc_set: BTreeSet<&str> = flyout_drag_ids.iter().map(String::as_str).collect();
        let drag_labels = render_block_text_layer_filtered(
            ws,
            layout,
            vp,
            is_zh,
            dark,
            Some((ui.canvas_size.0.max(200.0), ui.canvas_size.1.max(200.0))),
            None,
            format!("{key}-flyout-drag-labels"),
            Some(&inc_set),
            None,
        );
        drag_overlay = drag_overlay.child(drag_canvas).child(drag_labels);
    }
    stage = stage.child(drag_overlay);

    env.parts.apply_part(BlocklyPart::Canvas, stage, env.theme)
}

fn build_block_text_overlay(
    env: &BuildEnv<'_>,
    ui: &BlocklyUiState,
    ws: &BlockWorkspace,
    layout: &WorkspaceLayout,
    exclude_ids: Option<&BTreeSet<&str>>,
) -> El {
    let cw = ui.canvas_size.0.max(200.0);
    let ch = ui.canvas_size.1.max(200.0);
    render_block_text_layer_filtered(
        ws,
        layout,
        ui.viewport,
        env.is_zh,
        env.dark,
        Some((cw, ch)),
        ui.inline_edit.as_ref(),
        format!("{}-labels", env.key),
        None,
        exclude_ids,
    )
}

#[allow(clippy::too_many_arguments)]
fn render_block_text_layer(
    ws: &BlockWorkspace,
    layout: &WorkspaceLayout,
    vp: BlockViewport,
    is_zh: bool,
    dark: bool,
    clip_size: Option<(f32, f32)>,
    inline_edit: Option<&InlineFieldEdit>,
    key: String,
) -> El {
    render_block_text_layer_filtered(ws, layout, vp, is_zh, dark, clip_size, inline_edit, key, None, None)
}

#[allow(clippy::too_many_arguments)]
fn render_block_text_layer_filtered(
    ws: &BlockWorkspace,
    layout: &WorkspaceLayout,
    vp: BlockViewport,
    is_zh: bool,
    dark: bool,
    clip_size: Option<(f32, f32)>,
    inline_edit: Option<&InlineFieldEdit>,
    key: String,
    include_ids: Option<&BTreeSet<&str>>,
    exclude_ids: Option<&BTreeSet<&str>>,
) -> El {
    let z = vp.zoom;
    let (cap_bg, cap_fg, cap_border) = opaque_capsule_colors(dark);
    let mut layer = el()
        .key(key)
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .clip_rounded(0.0)
        .inert()
        .a11y_hidden();

    for bid in &layout.paint_order {
        if let Some(inc) = include_ids
            && !inc.contains(bid.as_str())
        {
            continue;
        }
        if let Some(exc) = exclude_ids
            && exc.contains(bid.as_str())
        {
            continue;
        }
        let Some(m) = layout.blocks.get(bid) else {
            continue;
        };
        let Some(inst) = ws.get(bid) else {
            continue;
        };
        let p0 = vp.world_to_screen([m.x, m.y]);
        let bw = m.width * z;
        let bh = m.height * z;
        if let Some((cw, ch)) = clip_size
            && !is_canvas_rect_visible([p0[0], p0[1], bw, bh], cw, ch, 80.0)
        {
            continue;
        }
        let body_ink = ensure_aa_ink(block_label_ink(m.body_fill), m.body_fill);
        let font_sz = scaled_label_font_size(z);
        let lh = scaled_label_line_height(z);

        if m.collapsed {
            let def_label = find_definition(&inst.kind)
                .map(|d| if is_zh && !d.label_zh.is_empty() { d.label_zh.as_str() } else { d.label.as_str() })
                .unwrap_or(&inst.kind);
            layer = layer.child(
                el().pin(Some(p0[0] + 10.0 * z), Some(p0[1] + 4.0 * z), None, None)
                    .w((bw - 14.0 * z).max(20.0))
                    .h((bh - 8.0 * z).max(12.0))
                    .px((4.0 * z).max(1.5))
                    .fill(m.body_fill)
                    .center_y()
                    .child(
                        text(format!("{def_label} ..."))
                            .font(TextStyle::new(font_sz, 600.0).lh(lh))
                            .color(body_ink)
                            .truncate(),
                    ),
            );
            continue;
        }

        for r in &m.rows {
            match r {
                MeasuredRow::Inline { fields, slots, .. } => {
                    for fb in fields {
                        let fp = vp.world_to_screen([m.x + fb.rect[0], m.y + fb.rect[1]]);
                        let fh = (fb.rect[3] * z).max(1.0);
                        if fh < 4.0 {
                            continue;
                        }
                        if !fb.is_editable {
                            let next_world_x = fields
                                .iter()
                                .map(|f| f.rect[0])
                                .chain(slots.iter().map(|s| s.rect[0]))
                                .filter(|&x| x > fb.rect[0] + 0.5)
                                .fold(m.width - 3.0, f32::min);
                            let max_fw = ((next_world_x - fb.rect[0]) * z - 1.0)
                                .max(fb.rect[2] * z);
                            let fw = scaled_label_box_width(&fb.text, fb.rect[2], z)
                                .min(max_fw)
                                .max(1.0);
                            if fw < 4.0 {
                                continue;
                            }
                            layer = layer.child(
                                el().pin(Some(fp[0]), Some(fp[1]), None, None)
                                    .w(fw)
                                    .h(fh)
                                    .fill(m.body_fill)
                                    .center_y()
                                    .child(
                                        text(fb.text.clone())
                                            .font(TextStyle::new(font_sz, 600.0).lh(lh))
                                            .color(body_ink)
                                            .truncate(),
                                    ),
                            );
                        } else {
                            let fw = (fb.rect[2] * z).max(1.0);
                            if fw < 4.0 {
                                continue;
                            }
                            let editing_this = inline_edit.is_some_and(|ie| {
                                ie.block_id == *bid
                                    && fb.name.as_deref() == Some(ie.field_name.as_str())
                            });
                            if editing_this {
                                continue;
                            }
                            let field_ref = inst.fields.get(fb.field_index);
                            layer = layer.child(build_field_capsule(
                                fb, field_ref, fp, fw, fh, z, cap_bg, cap_fg, cap_border,
                            ));
                        }
                    }
                }
                MeasuredRow::StatementMouth { label, label_rect, .. } => {
                    let lp = vp.world_to_screen([m.x + label_rect[0], m.y + label_rect[1]]);
                    let max_lw = ((m.width - label_rect[0] - 3.0) * z).max(label_rect[2] * z);
                    let lw = scaled_label_box_width(label, label_rect[2], z)
                        .min(max_lw)
                        .max(1.0);
                    let lh_box = (label_rect[3] * z).max(1.0);
                    if lw >= 4.0 && lh_box >= 4.0 {
                        layer = layer.child(
                            el().pin(Some(lp[0]), Some(lp[1]), None, None)
                                .w(lw)
                                .h(lh_box)
                                .fill(m.body_fill)
                                .center_y()
                                .child(
                                    text(label.clone())
                                        .font(TextStyle::new(font_sz, 600.0).lh(lh))
                                        .color(body_ink)
                                        .truncate(),
                                ),
                        );
                    }
                }
            }
        }

        for mb in &m.mutator_buttons {
            let mp = vp.world_to_screen([m.x + mb.rect[0], m.y + mb.rect[1]]);
            let mw = (mb.rect[2] * z).max(8.0);
            let mh = (mb.rect[3] * z).max(8.0);
            let mut_bg = if dark { hex(0x0F172A) } else { hex(0x1E293B) };
            let mut_fg = hex(0xFFFFFF);
            let mut_border = if dark { hex(0x64748B) } else { hex(0x475569) };
            layer = layer.child(
                el().pin(Some(mp[0]), Some(mp[1]), None, None)
                    .w(mw)
                    .h(mh)
                    .radius((mh * 0.35).min(6.0))
                    .fill(mut_bg)
                    .border((1.0 * z).clamp(0.75, 1.5), mut_border)
                    .center()
                    .child(
                        text(mb.label)
                            .font(
                                TextStyle::new(scaled_mutator_font_size(z), 700.0)
                                    .lh(scaled_mutator_line_height(z)),
                            )
                            .color(mut_fg),
                    ),
            );
        }
    }
    layer
}

#[allow(clippy::too_many_arguments)]
fn build_field_capsule(
    fb: &FieldBox,
    field: Option<&BlockField>,
    pos: [f32; 2],
    w: f32,
    h: f32,
    z: f32,
    cap_bg: Color,
    cap_fg: Color,
    cap_border: Color,
) -> El {
    let font_sz = scaled_field_font_size(z);
    let lh = scaled_field_line_height(z);
    let pad_x = scaled_field_padding_x(z);
    let gap = scaled_field_gap(z);
    let border_w = (1.0 * z).clamp(0.75, 1.5);
    let r = (h * 0.4).clamp(2.5, 14.0);
    let mut pill = row()
        .pin(Some(pos[0]), Some(pos[1]), None, None)
        .w(w)
        .h(h)
        .px(pad_x)
        .gap(gap)
        .center()
        .radius(r)
        .fill(cap_bg)
        .border(border_w, cap_border)
        .clip_x();

    match field {
        Some(BlockField::Colour { hex: hstr, .. }) => {
            let swatch = parse_hex_color(hstr).unwrap_or_else(|| hex(0xFF4D4F));
            let dot_sz = (h * 0.56).clamp(6.0, 18.0);
            pill = pill
                .child(
                    el().size(dot_sz, dot_sz)
                        .radius(dot_sz * 0.5)
                        .fill(swatch)
                        .border(border_w, cap_border)
                        .shrink_by(0.0),
                )
                .child(
                    text(fb.text.clone())
                        .font(TextStyle::new(font_sz, 500.0).mono().lh(lh))
                        .color(cap_fg)
                        .truncate(),
                );
        }
        Some(BlockField::Checkbox { checked, .. }) => {
            let ck_color = if *checked { hex(0x0D9488) } else { cap_fg };
            pill = pill.child(
                text(if *checked { "✓" } else { "☐" })
                    .font(TextStyle::new(font_sz + 0.5, 700.0).lh(lh))
                    .color(ensure_aa_ink(ck_color, cap_bg)),
            );
        }
        Some(BlockField::Dropdown { .. } | BlockField::Variable { .. }) => {
            pill = pill
                .child(
                    text(fb.text.clone())
                        .font(TextStyle::new(font_sz, 500.0).lh(lh))
                        .color(cap_fg)
                        .min_w(0.0)
                        .truncate(),
                )
                .child(
                    text("▾")
                        .font(TextStyle::new(scaled_field_chevron_font_size(z), 600.0).lh(lh))
                        .color(cap_fg)
                        .shrink_by(0.0),
                );
        }
        _ => {
            pill = pill.child(
                text(fb.text.clone())
                    .font(TextStyle::new(font_sz, 500.0).lh(lh))
                    .color(cap_fg)
                    .truncate(),
            );
        }
    }
    pill
}

fn parse_hex_color(raw: &str) -> Option<Color> {
    let s = raw.trim().trim_start_matches('#');
    if s.len() != 6 {
        return None;
    }
    u32::from_str_radix(s, 16).ok().map(hex)
}

fn build_inline_field_editor(env: &BuildEnv<'_>, ie: &InlineFieldEdit) -> El {
    let (cap_bg, cap_fg, _) = opaque_capsule_colors(env.dark);
    let w = ie.screen_rect[2].max(96.0);
    let h = ie.screen_rect[3].max(26.0);
    let input_key = format!("{}-inline-edit-input", env.key);

    let commit_edit = {
        let (st_c, sc_c, k_c, cb_c) = (
            env.store.clone(),
            env.scope.to_owned(),
            env.key.to_owned(),
            env.on_change.cloned(),
        );
        Rc::new(move |sa: StateAccess<'_>, tx: &mut Tx| {
            let mut next_ws = None;
            st_c.update(&sc_c, &k_c, BlocklyUiState::default, |u| {
                let Some(edit) = u.inline_edit.take() else {
                    return;
                };
                let raw = edit.draft.text.trim().to_owned();
                if let Some(w) = &mut u.ws {
                    let changed = if edit.is_number {
                        if let Ok(n) = raw.parse::<f64>() {
                            w.push_undo_snapshot();
                            w.set_field_number(&edit.block_id, &edit.field_name, n)
                        } else {
                            false
                        }
                    } else {
                        w.push_undo_snapshot();
                        w.set_field_text(&edit.block_id, &edit.field_name, raw)
                    };
                    if changed {
                        next_ws = Some(w.clone());
                    }
                }
            });
            if let (Some(w), Some(cb)) = (next_ws, cb_c.as_ref()) {
                cb(sa, &w, tx);
            }
            tx.blur();
            tx.instant();
        })
    };

    let commit_k = Rc::clone(&commit_edit);
    let (st_k, sc_k, k_k) = (env.store.clone(), env.scope.to_owned(), env.key.to_owned());
    let ie_init = env.cx.resolve_pooled_text_edit(&input_key, &ie.draft);
    let pool_lens = env.cx.pooled_text_edit_lens(&input_key, ie_init.clone());
    let has_pool = pool_lens.is_some();
    let seed = ie_init.clone();
    let key_h = KeyHandler::from_erased(move |sa, ev: &KeyEvent, tx| match ev.key {
        Key::Enter => {
            commit_k(sa, tx);
            true
        }
        Key::Escape => {
            st_k.update(&sc_k, &k_k, BlocklyUiState::default, |u| {
                u.inline_edit = None;
            });
            tx.blur();
            tx.instant();
            true
        }
        _ => {
            if has_pool {
                return false;
            }
            let mut next = st_k
                .get::<BlocklyUiState>(&sc_k, &k_k)
                .and_then(|u| u.inline_edit.map(|x| x.draft))
                .unwrap_or_else(|| seed.clone());
            next.set_return_inserts_newline(false);
            let prev = next.text.clone();
            let (pa, pf) = (next.anchor, next.focus);
            let _ = next.key(ev, None);
            if next.text != prev || next.anchor != pa || next.focus != pf {
                st_k.update(&sc_k, &k_k, BlocklyUiState::default, |u| {
                    if let Some(x) = &mut u.inline_edit {
                        x.draft = next;
                    }
                });
                tx.instant();
                true
            } else {
                false
            }
        }
    });

    let commit_blur = Rc::clone(&commit_edit);
    let mut field = text_input(&ie_init, TextStyle::new(12.0, 500.0).lh(15.0))
        .key(input_key)
        .label(format!("Edit {}", ie.field_name))
        .single_line()
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .align_y(Align::Center)
        .color(cap_fg)
        .caret(cap_fg, hex(0x1677FF).alpha(0.25))
        .focusable(true)
        .on_input_key_handler(key_h)
        .on_focus_lost_handler(TxHandler::from_erased(move |sa, tx| {
            commit_blur(sa, tx);
        }));
    if let Some(lens) = pool_lens {
        let lc = lens.clone();
        let (st_c, sc_c, k_c) = (env.store.clone(), env.scope.to_owned(), env.key.to_owned());
        field = field
            .on_edit_handler(lens)
            .on_input_change_handler(TxHandler::from_erased(move |mut sa, tx| {
                if let Some(ed) = lc.try_call(sa.reborrow()) {
                    let snap = ed.clone();
                    st_c.update(&sc_c, &k_c, BlocklyUiState::default, |u| {
                        if let Some(ref mut ie_st) = u.inline_edit {
                            ie_st.draft = snap;
                        }
                    });
                    tx.instant();
                }
            }));
    }

    el().pin(Some(ie.screen_rect[0]), Some(ie.screen_rect[1]), None, None)
        .w(w)
        .h(h)
        .px(6.0)
        .radius(6.0)
        .fill(cap_bg)
        .border(1.5, hex(0x1677FF))
        .chain_on_drag_handler(DragHandler::any(|_, tx| {
            tx.live_only();
        }))
        .child(field)
}

fn build_canvas_wheel(env: &BuildEnv<'_>) -> WheelHandler {
    let (st, sc, k) = (env.store.clone(), env.scope.to_owned(), env.key.to_owned());
    WheelHandler::from_erased(move |_, ev: WheelEvent, tx| {
        if ev.dy.is_finite() && ev.dy.abs() > 1e-4 {
            let steps = ev
                .ticks
                .filter(|t| t.is_finite() && t.abs() > 1e-4)
                .unwrap_or_else(|| {
                    if ev.dy.abs() >= 40.0 {
                        ev.dy / 120.0
                    } else {
                        ev.dy / 60.0
                    }
                })
                .clamp(-3.0, 3.0);
            let factor = 1.15_f32.powf(steps);
            st.update(&sc, &k, BlocklyUiState::default, |u| {
                u.viewport = u
                    .viewport
                    .zoom_at_screen_point([ev.x, ev.y], u.viewport.zoom * factor);
            });
            tx.instant();
            return true;
        }
        false
    })
}

fn build_canvas_pointer_move(env: &BuildEnv<'_>, layout: &WorkspaceLayout) -> PointerHandler {
    let (st, sc, k) = (env.store.clone(), env.scope.to_owned(), env.key.to_owned());
    let lay = layout.clone();
    PointerHandler::from_erased(move |_, ev: PointerEvent, tx| {
        let Some(cur) = st.get::<BlocklyUiState>(&sc, &k) else {
            return;
        };
        if cur.drag.is_some() {
            return;
        }
        let world = cur.viewport.screen_to_world([ev.x, ev.y]);
        let next_hover = hit_test(&lay, world).map(|h| match h {
            HitTarget::MutatorButton { block_id, .. }
            | HitTarget::Field { block_id, .. }
            | HitTarget::BlockBody { block_id } => block_id,
        });
        if next_hover != cur.hovered_id {
            st.update(&sc, &k, BlocklyUiState::default, |u| {
                u.hovered_id = next_hover;
            });
            tx.instant();
        } else {
            tx.live_only();
        }
    })
}

fn build_canvas_context_menu(env: &BuildEnv<'_>, layout: &WorkspaceLayout) -> PointerHandler {
    let (st, sc, k) = (env.store.clone(), env.scope.to_owned(), env.key.to_owned());
    let lay = layout.clone();
    PointerHandler::from_erased(move |_, ev: PointerEvent, tx| {
        let Some(cur) = st.get::<BlocklyUiState>(&sc, &k) else {
            return;
        };
        let world = cur.viewport.screen_to_world([ev.x, ev.y]);
        let hit = hit_test(&lay, world);
        if let Some(ht) = hit {
            let mut bid = match ht {
                HitTarget::MutatorButton { block_id, .. }
                | HitTarget::Field { block_id, .. }
                | HitTarget::BlockBody { block_id } => block_id,
            };
            if let Some(w) = &cur.ws
                && let Some(b) = w.get(&bid)
                && b.is_shadow
                && let Some(p) = &b.parent
            {
                bid = p.clone();
            }
            st.update(&sc, &k, BlocklyUiState::default, |u| {
                u.selected_id = Some(bid.clone());
                u.trashcan_open = false;
                u.inline_edit = None;
                u.popup = Some(BlocklyPopupState::ContextMenu {
                    block_id: bid,
                    canvas_pos: [ev.x, ev.y],
                });
            });
            tx.instant();
        } else {
            st.update(&sc, &k, BlocklyUiState::default, |u| {
                u.dismiss_all_popups();
            });
            tx.instant();
        }
    })
}

fn build_canvas_drag(
    env: &BuildEnv<'_>,
    _ws: &BlockWorkspace,
    layout: &WorkspaceLayout,
) -> DragHandler {
    let (st, sc, k, cb) = (
        env.store.clone(),
        env.scope.to_owned(),
        env.key.to_owned(),
        env.on_change.cloned(),
    );
    let lay_init = layout.clone();
    let is_zh = env.is_zh;
    let dark = env.dark;
    let focus_input_key = format!("{}-inline-edit-input", env.key);

    DragHandler::from_erased(move |sa, d: &mut Drag, tx| {
        if d.cancelled() {
            st.update(&sc, &k, BlocklyUiState::default, |u| {
                let _ = u.dismiss_one_transient();
            });
            tx.instant();
            return;
        }
        match d.phase {
            Phase::Down => {
                let mut immediate_ws = None;
                let mut focus_inline = false;
                st.update(&sc, &k, BlocklyUiState::default, |u| {
                    u.dismiss_all_popups();
                    u.inline_edit = None;
                    let world = u.viewport.screen_to_world([d.start_x, d.start_y]);
                    let hit = hit_test(&lay_init, world);
                    match hit {
                        Some(HitTarget::MutatorButton { block_id, action }) => {
                            if let Some(w) = &mut u.ws
                                && let Some(act) = map_mutator_action(&action, w, &block_id)
                            {
                                w.push_undo_snapshot();
                                if w.mutate_block(&block_id, act) {
                                    u.selected_id = Some(block_id);
                                    immediate_ws = Some(w.clone());
                                }
                            }
                        }
                        Some(HitTarget::Field {
                            block_id,
                            field_index,
                            name,
                        }) => {
                            let field_opt = u
                                .ws
                                .as_ref()
                                .and_then(|w| w.get(&block_id))
                                .and_then(|b| b.fields.get(field_index))
                                .cloned();
                            match field_opt {
                                Some(BlockField::Checkbox { checked, .. }) => {
                                    if let Some(w) = &mut u.ws {
                                        w.push_undo_snapshot();
                                        if w.set_field_checkbox(&block_id, &name, !checked) {
                                            u.selected_id = Some(block_id);
                                            immediate_ws = Some(w.clone());
                                        }
                                    }
                                }
                                Some(BlockField::Dropdown { value, options, .. }) => {
                                    let f_rect = find_field_box_rect(&lay_init, &block_id, &name)
                                        .unwrap_or([world[0], world[1], 80.0, 22.0]);
                                    let sp = u.viewport.world_to_screen([f_rect[0], f_rect[1] + f_rect[3]]);
                                    u.selected_id = Some(block_id.clone());
                                    u.popup = Some(BlocklyPopupState::Dropdown {
                                        block_id,
                                        field_name: name,
                                        options,
                                        current: value,
                                        anchor_pos: sp,
                                    });
                                }
                                Some(BlockField::Colour { hex: hval, .. }) => {
                                    let f_rect = find_field_box_rect(&lay_init, &block_id, &name)
                                        .unwrap_or([world[0], world[1], 80.0, 22.0]);
                                    let sp = u.viewport.world_to_screen([f_rect[0], f_rect[1] + f_rect[3]]);
                                    u.selected_id = Some(block_id.clone());
                                    u.popup = Some(BlocklyPopupState::Colour {
                                        block_id,
                                        field_name: name,
                                        current_hex: hval,
                                        anchor_pos: sp,
                                    });
                                }
                                Some(BlockField::Variable { var_name, .. }) => {
                                    let f_rect = find_field_box_rect(&lay_init, &block_id, &name)
                                        .unwrap_or([world[0], world[1], 80.0, 22.0]);
                                    let sp = u.viewport.world_to_screen([f_rect[0], f_rect[1] + f_rect[3]]);
                                    u.selected_id = Some(block_id.clone());
                                    u.popup = Some(BlocklyPopupState::Variable {
                                        block_id,
                                        field_name: name,
                                        current_var: var_name,
                                        anchor_pos: sp,
                                    });
                                }
                                Some(BlockField::NumberInput { value, .. }) => {
                                    let f_rect = find_field_box_rect(&lay_init, &block_id, &name)
                                        .unwrap_or([world[0], world[1], 68.0, 22.0]);
                                    let tl = u.viewport.world_to_screen([f_rect[0], f_rect[1]]);
                                    let seed = if (value - value.round()).abs() < 1e-9 && value.abs() < 1e12 {
                                        format!("{}", value.round() as i64)
                                    } else {
                                        format!("{value}")
                                    };
                                    u.selected_id = Some(block_id.clone());
                                    u.inline_edit = Some(InlineFieldEdit {
                                        block_id,
                                        field_name: name,
                                        is_number: true,
                                        draft: TextEdit::new(seed),
                                        screen_rect: [
                                            tl[0],
                                            tl[1],
                                            (f_rect[2] * u.viewport.zoom).max(90.0),
                                            (f_rect[3] * u.viewport.zoom).max(26.0),
                                        ],
                                    });
                                    focus_inline = true;
                                }
                                Some(BlockField::TextInput { value, .. }) => {
                                    let f_rect = find_field_box_rect(&lay_init, &block_id, &name)
                                        .unwrap_or([world[0], world[1], 86.0, 22.0]);
                                    let tl = u.viewport.world_to_screen([f_rect[0], f_rect[1]]);
                                    u.selected_id = Some(block_id.clone());
                                    u.inline_edit = Some(InlineFieldEdit {
                                        block_id,
                                        field_name: name,
                                        is_number: false,
                                        draft: TextEdit::new(value),
                                        screen_rect: [
                                            tl[0],
                                            tl[1],
                                            (f_rect[2] * u.viewport.zoom).max(116.0),
                                            (f_rect[3] * u.viewport.zoom).max(26.0),
                                        ],
                                    });
                                    focus_inline = true;
                                }
                                _ => {
                                    // Label or missing: start panning fallback
                                    u.drag = Some(BlockDragState::Pan {
                                        start_pan: (u.viewport.pan_x, u.viewport.pan_y),
                                    });
                                }
                            }
                        }
                        Some(HitTarget::BlockBody { mut block_id }) => {
                            if let Some(w) = &mut u.ws {
                                if let Some(b) = w.get(&block_id)
                                    && b.is_shadow
                                    && let Some(p) = &b.parent
                                {
                                    block_id = p.clone();
                                }
                                let start_pos = lay_init
                                    .blocks
                                    .get(&block_id)
                                    .map(|m| [m.x, m.y])
                                    .or_else(|| w.get(&block_id).map(|b| [b.x, b.y]))
                                    .unwrap_or([0.0, 0.0]);
                                let pre_drag_ws = w.clone();
                                w.push_undo_snapshot();
                                let _ = w.detach_block(&block_id);
                                if let Some(b) = w.get_mut(&block_id) {
                                    b.x = start_pos[0];
                                    b.y = start_pos[1];
                                }
                                w.bring_to_front(&block_id);
                                u.selected_id = Some(block_id.clone());
                                d.set_data_xy(start_pos);
                                u.drag = Some(BlockDragState::Block {
                                    block_id,
                                    start_block_pos: start_pos,
                                    pre_drag_ws,
                                    snap_candidate: None,
                                    over_trash: false,
                                    moved: false,
                                });
                            }
                        }
                        None => {
                            u.selected_id = None;
                            let start_pan = (u.viewport.pan_x, u.viewport.pan_y);
                            d.set_data_xy([start_pan.0, start_pan.1]);
                            u.drag = Some(BlockDragState::Pan { start_pan });
                        }
                    }
                });
                if focus_inline {
                    tx.focus(focus_input_key.clone(), false);
                }
                if let (Some(w), Some(f)) = (immediate_ws, cb.as_ref()) {
                    f(sa, &w, tx);
                }
                tx.instant();
            }
            Phase::Move => {
                st.update(&sc, &k, BlocklyUiState::default, |u| {
                    let zoom = u.viewport.zoom.max(0.4);
                    let over_trash = point_in_rect([d.x, d.y], trash_rect_for_canvas(u.canvas_size));
                    match &mut u.drag {
                        Some(BlockDragState::Block {
                            block_id,
                            start_block_pos,
                            snap_candidate,
                            over_trash: ot,
                            moved,
                            ..
                        }) => {
                            if d.dx.abs() > 2.0 || d.dy.abs() > 2.0 {
                                *moved = true;
                            }
                            let target = [
                                start_block_pos[0] + d.dx / zoom,
                                start_block_pos[1] + d.dy / zoom,
                            ];
                            *ot = over_trash;
                            if let Some(w) = &mut u.ws {
                                if let Some(b) = w.get_mut(block_id) {
                                    b.x = target[0];
                                    b.y = target[1];
                                }
                                let lay = layout_workspace(w, u.renderer, is_zh, dark);
                                *snap_candidate = if over_trash {
                                    None
                                } else {
                                    find_nearest_snap(
                                        w,
                                        &lay,
                                        block_id,
                                        target,
                                        SNAP_THRESHOLD_PX / zoom,
                                    )
                                };
                            }
                        }
                        Some(BlockDragState::Pan { start_pan }) => {
                            u.viewport.pan_x = start_pan.0 + d.dx;
                            u.viewport.pan_y = start_pan.1 + d.dy;
                        }
                        _ => {}
                    }
                });
                tx.instant();
            }
            Phase::Up => {
                let mut changed_ws = None;
                st.update(&sc, &k, BlocklyUiState::default, |u| {
                    match u.drag.take() {
                        Some(BlockDragState::Block {
                            block_id,
                            pre_drag_ws,
                            snap_candidate,
                            over_trash,
                            moved,
                            ..
                        }) => {
                            if !moved {
                                // Pure click: keep original parent connection & undo stack untouched.
                                u.ws = Some(pre_drag_ws);
                                u.selected_id = Some(block_id);
                                return;
                            }
                            if let Some(w) = &mut u.ws {
                                if over_trash {
                                    let _ = w.delete_subtree(&block_id);
                                    if u.selected_id.as_deref() == Some(block_id.as_str()) {
                                        u.selected_id = None;
                                    }
                                    u.status_toast = Some(if is_zh {
                                        "已移入回收站".to_owned()
                                    } else {
                                        "Moved to trash".to_owned()
                                    });
                                } else if let Some(snap) = snap_candidate {
                                    let _ = apply_snap_connection(w, &snap);
                                }
                                changed_ws = Some(w.clone());
                            }
                        }
                        Some(BlockDragState::Pan { .. }) => {}
                        _ => {}
                    }
                });
                if let (Some(w), Some(f)) = (changed_ws, cb.as_ref()) {
                    f(sa, &w, tx);
                }
                tx.instant();
            }
        }
    })
}

fn build_trashcan_button(
    env: &BuildEnv<'_>,
    cx: &UiCtx,
    canvas_size: (f32, f32),
    trash_count: usize,
    over_trash: bool,
    open: bool,
) -> El {
    let dark = env.dark;
    let is_zh = env.is_zh;
    let [_tx, _ty, tw, th] = trash_rect_for_canvas(canvas_size);
    let bg = if over_trash {
        hex(0xDC2626)
    } else if open {
        if dark { hex(0x1E3A5F) } else { hex(0xE6F4FF) }
    } else {
        popup_surface_bg(dark)
    };
    let border = if over_trash {
        hex(0xEF4444)
    } else if open {
        hex(0x1677FF)
    } else {
        popup_surface_border(dark)
    };
    let fg = if over_trash {
        hex(0xFFFFFF)
    } else {
        ensure_aa_ink(if dark { hex(0xE2E8F0) } else { hex(0x334155) }, bg)
    };

    let (st_t, sc_t, k_t) = (env.store.clone(), env.scope.to_owned(), env.key.to_owned());
    let mut btn = el()
        .key(format!("{}-trashcan", env.key))
        .role("button")
        .label(if is_zh {
            format!("回收站 ({trash_count} 项)")
        } else {
            format!("Trashcan ({trash_count} items)")
        })
        .pin(None, None, Some(TRASH_MARGIN), Some(TRASH_MARGIN))
        .size(tw, th)
        .radius(tw * 0.5)
        .fill(bg)
        .border(if over_trash { 2.0 } else { 1.0 }, border)
        .box_shadow(Shadow {
            y: 3.0,
            blur: 10.0,
            color: Color::BLACK.alpha(if dark { 0.4 } else { 0.14 }),
            ..Shadow::default()
        })
        .center()
        .cursor(Cursor::Pointer)
        .focusable(true)
        .keyboard_focus_only()
        .press_on_return()
        .motion(Spring::NONE)
        .hover_motion(Anim::INSTANT, Anim::INSTANT)
        .on_press(TxHandler::from_erased(move |_, tx| {
            st_t.update(&sc_t, &k_t, BlocklyUiState::default, |u| {
                u.popup = None;
                u.trashcan_open = !u.trashcan_open;
            });
            tx.instant();
        }))
        .child(render_icon(&core_icons::DELETE, 19.0, fg, cx));

    if trash_count > 0 {
        btn = btn.child(
            el().pin(None, Some(-4.0), Some(-2.0), None)
                .min_w(18.0)
                .h(18.0)
                .px(4.0)
                .radius(9.0)
                .fill(hex(0xDC2626))
                .center()
                .child(
                    text(format!("{trash_count}"))
                        .font(env.theme.font_tabular(10.0))
                        .color(hex(0xFFFFFF)),
                ),
        );
    }
    env.parts.apply_part(BlocklyPart::Trashcan, btn, env.theme)
}

fn build_inspector(
    env: &BuildEnv<'_>,
    cx: &UiCtx,
    ui: &BlocklyUiState,
    ws: &BlockWorkspace,
    width: f32,
    bg: Color,
    border_col: Color,
) -> El {
    let dark = env.dark;
    let is_zh = env.is_zh;
    let key = env.key;

    let tabs = [
        (InspectorTab::Code, "code", if is_zh { "代码" } else { "Code" }, &core_icons::CODE),
        (InspectorTab::Run, "run", if is_zh { "运行" } else { "Run" }, &core_icons::PLAY_CIRCLE),
        (InspectorTab::Json, "json", "JSON", &core_icons::FILE_TEXT),
    ];

    let mut tab_bar = row()
        .w_full()
        .h(36.0)
        .px(6.0)
        .gap(4.0)
        .center_y()
        .fill(bg)
        .border_sides([0.0, 0.0, 1.0, 0.0], border_col)
        .shrink_by(0.0);

    for (tab, slug, lbl, ic) in tabs {
        let active = ui.inspector_tab == tab;
        let t_bg = if active {
            if dark { hex(0x1E293B) } else { hex(0xE6F4FF) }
        } else {
            bg
        };
        let t_fg = ensure_aa_ink(
            if active {
                if dark { hex(0x91CAFF) } else { hex(0x0958D9) }
            } else if dark {
                hex(0xCBD5E1)
            } else {
                hex(0x334155)
            },
            t_bg,
        );
        let (st_tb, sc_tb, k_tb) = (env.store.clone(), env.scope.to_owned(), key.to_owned());
        tab_bar = tab_bar.child(
            row()
                .key(format!("{key}-tab-{slug}"))
                .role("tab")
                .label(lbl)
                .a11y_selected(active)
                .grow(1.0)
                .min_w(0.0)
                .h(26.0)
                .px(6.0)
                .gap(4.0)
                .center()
                .radius(env.theme.border_radius_sm)
                .fill(t_bg)
                .border(
                    1.0,
                    if active {
                        if dark { hex(0x3B82F6) } else { hex(0x91CAFF) }
                    } else {
                        Color::TRANSPARENT
                    },
                )
                .hover_fill(if dark { hex(0x283244) } else { hex(0xF1F5F9) })
                .cursor(Cursor::Pointer)
                .focusable(true)
                .keyboard_focus_only()
                .press_on_return()
                .motion(Spring::NONE)
                .hover_motion(Anim::INSTANT, Anim::INSTANT)
                .on_press(TxHandler::from_erased(move |_, tx| {
                    st_tb.update(&sc_tb, &k_tb, BlocklyUiState::default, |u| {
                        u.inspector_tab = tab;
                    });
                    tx.instant();
                }))
                .child(render_icon(ic, 12.0, t_fg, cx))
                .child(
                    text(lbl)
                        .font(TextStyle::new(11.5, if active { 600.0 } else { 500.0 }).lh(14.0))
                        .color(t_fg)
                        .truncate(),
                ),
        );
    }

    let content = match ui.inspector_tab {
        InspectorTab::Code => build_code_tab(env, cx, ui, ws),
        InspectorTab::Run => build_run_tab(env, cx, ui),
        InspectorTab::Json => build_json_tab(env, cx, ws),
    };

    col()
        .key(format!("{key}-inspector"))
        .w(width)
        .h_full()
        .min_w(0.0)
        .min_h(0.0)
        .fill(bg)
        .border_sides([0.0, 0.0, 0.0, 1.0], border_col)
        .clip_rounded(0.0)
        .shrink_by(0.0)
        .child(tab_bar)
        .child(content)
}

fn build_code_tab(env: &BuildEnv<'_>, cx: &UiCtx, ui: &BlocklyUiState, ws: &BlockWorkspace) -> El {
    let dark = env.dark;
    let is_zh = env.is_zh;
    let key = env.key;
    let code = generate_code(ws, ui.code_target);
    let code_bg = if dark { hex(0x0D1117) } else { hex(0xF8FAFC) };
    let code_fg = ensure_aa_ink(if dark { hex(0xE2E8F0) } else { hex(0x1E293B) }, code_bg);
    let border_c = if dark { hex(0x2D3542) } else { hex(0xCBD5E1) };

    let mut lang_row = row().w_full().min_w(0.0).flex_wrap().gap(4.0).center_y();
    for target in CodeTarget::ALL {
        let active = ui.code_target == target;
        let (st_l, sc_l, k_l) = (env.store.clone(), env.scope.to_owned(), key.to_owned());
        lang_row = lang_row.child(build_ctrl_btn(
            cx,
            format!("{key}-lang-{}", code_target_id(target)),
            format!("{} {}", if is_zh { "代码语言" } else { "Code target" }, target.name()),
            None,
            Some(target.name()),
            active,
            false,
            false,
            TxHandler::from_erased(move |_, tx| {
                st_l.update(&sc_l, &k_l, BlocklyUiState::default, |u| {
                    u.code_target = target;
                });
                tx.instant();
            }),
        ));
    }

    let code_copy = code.clone();
    let host_cp = env.host.clone();
    let (st_cp, sc_cp, k_cp) = (env.store.clone(), env.scope.to_owned(), key.to_owned());
    let copy_btn = build_ctrl_btn(
        cx,
        format!("{key}-code-copy"),
        if is_zh { "复制代码" } else { "Copy generated code" },
        Some(&core_icons::COPY),
        Some(if is_zh { "复制" } else { "Copy" }),
        false,
        false,
        false,
        TxHandler::from_erased(move |_, tx| {
            let _ = host_cp.write_clipboard_text(&code_copy);
            st_cp.update(&sc_cp, &k_cp, BlocklyUiState::default, |u| {
                u.status_toast = Some(if is_zh {
                    "已复制代码".to_owned()
                } else {
                    "Code copied".to_owned()
                });
            });
            tx.instant();
        }),
    );

    col()
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .padding(8.0)
        .gap(8.0)
        .child(lang_row)
        .child(
            row()
                .key(format!("{key}-code-header"))
                .w_full()
                .min_w(0.0)
                .gap(8.0)
                .justify_between()
                .center_y()
                .child(
                    text(format!("main.{}", ui.code_target.ext()))
                        .font(env.theme.font_tabular(11.0))
                        .color(ensure_aa_ink(
                            if dark { hex(0x94A3B8) } else { hex(0x475569) },
                            if dark { hex(0x161B22) } else { hex(0xFAFAFA) },
                        ))
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                )
                .child(copy_btn),
        )
        .child({
            let scroll_key = format!("{key}-code-scroll-x");
            let sb_key = format!("{key}-code-sb");
            let code_wrap = wrap_with_overlay_scrollbar(
                env,
                format!("{key}-code-scroll"),
                scroll_key.clone(),
                &sb_key,
                true,
                true,
                false,
                border_c,
                move |sb| {
                    col()
                        .key(scroll_key)
                        .w_full()
                        .h_full()
                        .min_w(0.0)
                        .min_h(0.0)
                        .pl(10.0)
                        .pt(10.0)
                        .pr(14.0)
                        .pb(14.0)
                        .scroll(ScrollSpec::default())
                        .scroll_xy()
                        .overscroll_behavior(OverscrollBehavior::Contain)
                        .chain_scroll_offset(move |pos: ScrollPos| sb.sync(pos))
                        .child(
                            text(code)
                                .font(TextStyle::new(11.5, 400.0).mono().lh(17.0))
                                .color(code_fg)
                                .selectable(true)
                                .shrink_by(0.0),
                        )
                },
            );
            code_wrap
                .radius(env.theme.border_radius_sm)
                .fill(code_bg)
                .border(1.0, border_c)
        })
}

fn build_run_tab(env: &BuildEnv<'_>, cx: &UiCtx, ui: &BlocklyUiState) -> El {
    let dark = env.dark;
    let is_zh = env.is_zh;
    let key = env.key;
    let rt = &ui.runtime;
    let panel_bg = if dark { hex(0x111827) } else { hex(0xFFFFFF) };
    let border_c = if dark { hex(0x2D3542) } else { hex(0xCBD5E1) };
    let ink = ensure_aa_ink(if dark { hex(0xE2E8F0) } else { hex(0x1E293B) }, panel_bg);
    let muted = ensure_aa_ink(if dark { hex(0x94A3B8) } else { hex(0x475569) }, panel_bg);

    let (st_r, sc_r, k_r) = (env.store.clone(), env.scope.to_owned(), key.to_owned());
    let (st_s, sc_s, k_s) = (env.store.clone(), env.scope.to_owned(), key.to_owned());
    let (st_x, sc_x, k_x) = (env.store.clone(), env.scope.to_owned(), key.to_owned());

    let btn_row = row()
        .w_full()
        .flex_wrap()
        .gap(5.0)
        .child(build_ctrl_btn(
            cx,
            format!("{key}-run-exec"),
            if is_zh { "全部运行" } else { "Run program" },
            Some(&core_icons::PLAY_CIRCLE),
            Some(if is_zh { "运行" } else { "Run" }),
            false,
            true,
            false,
            TxHandler::from_erased(move |_, tx| {
                st_r.update(&sc_r, &k_r, BlocklyUiState::default, |u| {
                    let w = u.ws.clone().unwrap_or_default();
                    let _ = u.runtime.run_all(&w);
                });
                tx.instant();
            }),
        ))
        .child(build_ctrl_btn(
            cx,
            format!("{key}-run-step"),
            if is_zh { "单步执行" } else { "Step one block" },
            Some(&core_icons::CARET_RIGHT),
            Some(if is_zh { "单步" } else { "Step" }),
            false,
            false,
            false,
            TxHandler::from_erased(move |_, tx| {
                st_s.update(&sc_s, &k_s, BlocklyUiState::default, |u| {
                    let w = u.ws.clone().unwrap_or_default();
                    if matches!(
                        u.runtime.status,
                        RuntimeStatus::Idle
                            | RuntimeStatus::Completed
                            | RuntimeStatus::StepLimitReached
                    ) {
                        u.runtime.load(&w);
                    }
                    let _ = u.runtime.step_one(&w);
                });
                tx.instant();
            }),
        ))
        .child(build_ctrl_btn(
            cx,
            format!("{key}-run-reset"),
            if is_zh { "重置解释器" } else { "Reset interpreter" },
            Some(&core_icons::RELOAD),
            Some(if is_zh { "重置" } else { "Reset" }),
            false,
            false,
            false,
            TxHandler::from_erased(move |_, tx| {
                st_x.update(&sc_x, &k_x, BlocklyUiState::default, |u| {
                    u.runtime.reset();
                });
                tx.instant();
            }),
        ));

    let (st_lbl, st_bg, st_fg) = status_badge_style(rt.status, dark, is_zh);
    let status_row = row()
        .w_full()
        .justify_between()
        .center_y()
        .gap(6.0)
        .child(
            el().h(22.0)
                .px(8.0)
                .radius(11.0)
                .fill(st_bg)
                .center()
                .child(text(st_lbl).font(TextStyle::new(11.0, 600.0).lh(13.0)).color(st_fg)),
        )
        .child(
            text(format!("{}/{} steps", rt.steps_executed, rt.max_steps))
                .font(env.theme.font_tabular(11.0))
                .color(muted),
        );

    let mut body_items: Vec<El> = vec![btn_row, status_row];

    // Sensor TEMP_C quick chips (18°C / 25°C / 32°C)
    let cur_temp = rt.hardware.sensors.get("TEMP_C").copied().unwrap_or(31.5);
    let mut temp_chips = row().w_full().flex_wrap().gap(4.0).center_y();
    for val in [18.0_f64, 25.0, 32.0] {
        let active = (cur_temp - val).abs() < 0.8;
        let (st_t, sc_t, k_t) = (env.store.clone(), env.scope.to_owned(), key.to_owned());
        temp_chips = temp_chips.child(build_ctrl_btn(
            cx,
            format!("{key}-sensor-{}", val as i32),
            format!("Set TEMP_C sensor to {val:.0}°C and run"),
            None,
            Some(match val as i32 {
                18 => "18°C",
                25 => "25°C",
                _ => "32°C",
            }),
            active,
            false,
            false,
            TxHandler::from_erased(move |_, tx| {
                st_t.update(&sc_t, &k_t, BlocklyUiState::default, |u| {
                    u.runtime.set_sensor("TEMP_C", val);
                    let w = u.ws.clone().unwrap_or_default();
                    let _ = u.runtime.run_all(&w);
                });
                tx.instant();
            }),
        ));
    }

    // Virtual Hardware Panel
    let mut hw_card = col()
        .w_full()
        .padding(8.0)
        .gap(6.0)
        .radius(env.theme.border_radius_sm)
        .fill(panel_bg)
        .border(1.0, border_c)
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .child(
                    text(if is_zh { "虚拟硬件状态" } else { "Virtual Hardware" })
                        .font(TextStyle::new(11.5, 600.0).lh(14.0))
                        .color(ink),
                )
                .child(
                    text(format!("TEMP_C {cur_temp:.1}°C"))
                        .font(env.theme.font_tabular(11.0))
                        .color(muted),
                ),
        )
        .child(temp_chips);

    // GPIO Pins
    if !rt.hardware.gpio.is_empty() {
        let mut gpio_row = row().w_full().flex_wrap().gap(4.0);
        for (pin, high) in &rt.hardware.gpio {
            let (p_bg, p_fg) = if *high {
                (
                    if dark { hex(0x143326) } else { hex(0xDCFCE7) },
                    if dark { hex(0x86EFAC) } else { hex(0x166534) },
                )
            } else {
                (
                    if dark { hex(0x1E293B) } else { hex(0xE2E8F0) },
                    if dark { hex(0xCBD5E1) } else { hex(0x334155) },
                )
            };
            gpio_row = gpio_row.child(
                el().px(6.0)
                    .h(20.0)
                    .radius(4.0)
                    .fill(p_bg)
                    .center()
                    .child(
                        text(format!("{pin}: {}", if *high { "HIGH" } else { "LOW" }))
                            .font(env.theme.font_tabular(10.5))
                            .color(p_fg),
                    ),
            );
        }
        hw_card = hw_card.child(gpio_row);
    }

    // PWM Bars
    for (pin, duty) in &rt.hardware.pwm {
        let pct = duty.clamp(0.0, 100.0) as f32;
        hw_card = hw_card.child(
            col()
                .w_full()
                .gap(2.0)
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .child(text(format!("PWM {pin}")).font(env.theme.font_tabular(10.5)).color(muted))
                        .child(text(format!("{pct:.0}%")).font(env.theme.font_tabular(10.5)).color(ink)),
                )
                .child(
                    row()
                        .w_full()
                        .h(6.0)
                        .radius(3.0)
                        .fill(if dark { hex(0x27303F) } else { hex(0xE2E8F0) })
                        .clip_x()
                        .child(
                            el().h_full()
                                .grow(pct.max(0.001))
                                .fill(if pct >= 80.0 {
                                    hex(0xEF4444)
                                } else if pct >= 35.0 {
                                    hex(0xF59E0B)
                                } else {
                                    hex(0x10B981)
                                }),
                        )
                        .child(el().h_full().grow((100.0 - pct).max(0.001))),
                ),
        );
    }

    // LED Indicator Dots
    for (led_name, (on, color_hex)) in &rt.hardware.leds {
        let dot_col = if *on {
            parse_hex_color(color_hex).unwrap_or_else(|| hex(0x52C41A))
        } else if dark {
            hex(0x334155)
        } else {
            hex(0xCBD5E1)
        };
        hw_card = hw_card.child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(
                            el().size(10.0, 10.0)
                                .radius(5.0)
                                .fill(dot_col)
                                .border(1.0, border_c)
                                .shrink_by(0.0),
                        )
                        .child(text(led_name.clone()).font(env.theme.font_tabular(10.5)).color(ink)),
                )
                .child(
                    text(if *on { "ON" } else { "OFF" })
                        .font(TextStyle::new(10.5, 600.0).lh(13.0))
                        .color(muted),
                ),
        );
    }

    body_items.push(hw_card);

    // Variable Watch Table
    let mut vars_card = col()
        .w_full()
        .padding(8.0)
        .gap(4.0)
        .radius(env.theme.border_radius_sm)
        .fill(panel_bg)
        .border(1.0, border_c)
        .child(
            text(if is_zh { "变量监视" } else { "Variables" })
                .font(TextStyle::new(11.5, 600.0).lh(14.0))
                .color(ink),
        );
    if rt.variables.is_empty() {
        vars_card = vars_card.child(
            text(if is_zh { "暂无运行时变量" } else { "No variables yet" })
                .font(TextStyle::new(11.0, 400.0).lh(14.0))
                .color(muted),
        );
    } else {
        for (name, val) in &rt.variables {
            vars_card = vars_card.child(
                row()
                    .w_full()
                    .justify_between()
                    .gap(6.0)
                    .child(text(name.clone()).font(TextStyle::new(11.0, 600.0).mono().lh(14.0)).color(ink))
                    .child(
                        text(val.display_string())
                            .font(env.theme.font_tabular(11.0))
                            .color(muted)
                            .truncate(),
                    ),
            );
        }
    }
    body_items.push(vars_card);

    // Console Log
    let mut con_card = col()
        .w_full()
        .padding(8.0)
        .gap(4.0)
        .radius(env.theme.border_radius_sm)
        .fill(if dark { hex(0x0D1117) } else { hex(0xF8FAFC) })
        .border(1.0, border_c)
        .child(
            text(if is_zh { "控制台输出" } else { "Console" })
                .font(TextStyle::new(11.5, 600.0).lh(14.0))
                .color(ink),
        );
    if rt.console.is_empty() {
        con_card = con_card.child(
            text(if is_zh { "点击「运行」或「单步」查看输出" } else { "Click Run or Step to see output" })
                .font(TextStyle::new(11.0, 400.0).lh(14.0))
                .color(muted)
                .wrap(),
        );
    } else {
        for line in &rt.console {
            con_card = con_card.child(
                text(line.clone())
                    .font(TextStyle::new(11.0, 400.0).mono().lh(15.0))
                    .color(ink)
                    .selectable(true)
                    .wrap(),
            );
        }
    }
    body_items.push(con_card);
    let scroll_key = format!("{key}-run-scroll");
    let sb_key = format!("{key}-run-sb");
    wrap_with_overlay_scrollbar(
        env,
        format!("{key}-run-scroll-wrap"),
        scroll_key.clone(),
        &sb_key,
        true,
        false,
        false,
        border_c,
        move |sb| {
            let mut body = col()
                .key(scroll_key)
                .w_full()
                .h_full()
                .min_h(0.0)
                .pl(8.0)
                .pr(12.0)
                .py(8.0)
                .gap(8.0)
                .scroll(ScrollSpec::default())
                .overscroll_behavior(OverscrollBehavior::Contain)
                .chain_scroll_offset(move |pos: ScrollPos| sb.sync_v(pos));
            for item in body_items {
                body = body.child(item);
            }
            body
        },
    )
}

fn build_json_tab(env: &BuildEnv<'_>, cx: &UiCtx, ws: &BlockWorkspace) -> El {
    let dark = env.dark;
    let is_zh = env.is_zh;
    let key = env.key;
    let json_text = ws.to_json_string().unwrap_or_else(|e| format!("{{\"error\": \"{e}\"}}"));
    let code_bg = if dark { hex(0x0D1117) } else { hex(0xF8FAFC) };
    let code_fg = ensure_aa_ink(if dark { hex(0xE2E8F0) } else { hex(0x1E293B) }, code_bg);
    let border_c = if dark { hex(0x2D3542) } else { hex(0xCBD5E1) };

    let json_cp = json_text.clone();
    let host_cp = env.host.clone();
    let (st_cp, sc_cp, k_cp) = (env.store.clone(), env.scope.to_owned(), key.to_owned());
    let copy_btn = build_ctrl_btn(
        cx,
        format!("{key}-json-copy"),
        if is_zh { "复制 JSON" } else { "Copy JSON" },
        Some(&core_icons::COPY),
        Some(if is_zh { "复制" } else { "Copy" }),
        false,
        false,
        false,
        TxHandler::from_erased(move |_, tx| {
            let _ = host_cp.write_clipboard_text(&json_cp);
            st_cp.update(&sc_cp, &k_cp, BlocklyUiState::default, |u| {
                u.status_toast = Some(if is_zh {
                    "已复制 JSON".to_owned()
                } else {
                    "JSON copied".to_owned()
                });
            });
            tx.instant();
        }),
    );

    let json_re = json_text.clone();
    let show_toolbox_re = env.show_toolbox;
    let (st_re, sc_re, k_re, cb_re) = (
        env.store.clone(),
        env.scope.to_owned(),
        key.to_owned(),
        env.on_change.cloned(),
    );
    let reimport_btn = build_ctrl_btn(
        cx,
        format!("{key}-json-reimport"),
        if is_zh { "重新导入校验 JSON" } else { "Re-import JSON snapshot" },
        Some(&core_icons::RELOAD),
        Some(if is_zh { "重导" } else { "Re-import" }),
        false,
        false,
        false,
        TxHandler::from_erased(move |sa, tx| {
            let mut next_ws = None;
            st_re.update(&sc_re, &k_re, BlocklyUiState::default, |u| {
                match BlockWorkspace::from_json_string(&json_re) {
                    Ok(parsed) => {
                        let lay = layout_workspace(&parsed, u.renderer, is_zh, dark);
                        let cw = u.canvas_size.0.max(200.0);
                        let ch = u.canvas_size.1.max(200.0);
                        let left_inset =
                            active_flyout_inset(show_toolbox_re, u.active_category, cw);
                        u.viewport =
                            compute_fit_viewport_with_insets(&lay, cw, ch, left_inset, 0.0);
                        u.needs_initial_fit = !u.canvas_measured;
                        u.ws = Some(parsed.clone());
                        u.status_toast = Some(if is_zh {
                            "JSON 往返校验成功".to_owned()
                        } else {
                            "JSON re-imported".to_owned()
                        });
                        next_ws = Some(parsed);
                    }
                    Err(err) => {
                        u.status_toast = Some(format!("JSON err: {err}"));
                    }
                }
            });
            if let (Some(w), Some(cb)) = (next_ws, cb_re.as_ref()) {
                cb(sa, &w, tx);
            }
            tx.instant();
        }),
    );

    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(8.0)
        .gap(8.0)
        .child(
            row()
                .w_full()
                .min_w(0.0)
                .justify_between()
                .center_y()
                .flex_wrap()
                .gap(4.0)
                .child(
                    text(format!("{} blk · {} var", ws.block_count(), ws.variables.len()))
                        .font(env.theme.font_tabular(11.0))
                        .color(ensure_aa_ink(
                            if dark { hex(0x94A3B8) } else { hex(0x475569) },
                            if dark { hex(0x161B22) } else { hex(0xFAFAFA) },
                        ))
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                )
                .child(row().gap(4.0).shrink_by(0.0).child(copy_btn).child(reimport_btn)),
        )
        .child({
            let scroll_key = format!("{key}-json-scroll");
            let sb_key = format!("{key}-json-sb");
            wrap_with_overlay_scrollbar(
                env,
                format!("{key}-json-scroll-wrap"),
                scroll_key.clone(),
                &sb_key,
                true,
                false,
                false,
                border_c,
                move |sb| {
                    col()
                        .key(scroll_key)
                        .w_full()
                        .h_full()
                        .min_h(0.0)
                        .pl(10.0)
                        .pt(10.0)
                        .pr(14.0)
                        .pb(10.0)
                        .scroll(ScrollSpec::default())
                        .overscroll_behavior(OverscrollBehavior::Contain)
                        .chain_scroll_offset(move |pos: ScrollPos| sb.sync_v(pos))
                        .child(
                            text(json_text)
                                .font(TextStyle::new(10.5, 400.0).mono().lh(15.0))
                                .color(code_fg)
                                .selectable(true)
                                .wrap(),
                        )
                },
            )
            .radius(env.theme.border_radius_sm)
            .fill(code_bg)
            .border(1.0, border_c)
        })
}

fn push_active_popups(env: &BuildEnv<'_>, cx: &UiCtx, ui: &BlocklyUiState, ws: &BlockWorkspace) {
    let dark = env.dark;
    let is_zh = env.is_zh;
    let key = env.key;
    let bg = popup_surface_bg(dark);
    let border = popup_surface_border(dark);
    let anchor_key = format!("{key}-popup-anchor");

    // 1. Trashcan Popup
    if ui.trashcan_open {
        let popup_key = format!("{key}-trashcan-popup");
        let scrim_key = format!("{key}-trashcan-scrim");
        let (st_cl, sc_cl, k_cl) = (env.store.clone(), env.scope.to_owned(), key.to_owned());
        let close_h = TxHandler::from_erased(move |_, tx| {
            st_cl.update(&sc_cl, &k_cl, BlocklyUiState::default, |u| {
                u.trashcan_open = false;
            });
            tx.instant();
        });
        PopupDismiss::new(scrim_key, close_h.clone())
            .protect_popup(popup_key.clone())
            .protect_trigger(format!("{key}-trashcan"))
            .push(cx);

        let mut frame = PopupFrame::new(popup_key, format!("{key}-trashcan"))
            .placement(Placement::TopRight)
            .width_mode(PopupWidthMode::Fixed(236.0))
            .max_height(260.0)
            .padding(4.0)
            .child_gap(2.0)
            .bg(bg)
            .border(1.0, border)
            .role("menu")
            .label(if is_zh { "回收站恢复列表" } else { "Deleted blocks" })
            .swallow_press(true)
            .motion(false)
            .on_close(close_h);

        if ws.trash.is_empty() {
            frame = frame.child(
                el().px(10.0)
                    .py(8.0)
                    .child(
                        text(if is_zh { "回收站为空" } else { "Trashcan is empty" })
                            .font(env.theme.font_sm())
                            .color(ensure_aa_ink(if dark { hex(0x94A3B8) } else { hex(0x475569) }, bg)),
                    ),
            );
        } else {
            for (idx, item) in ws.trash.iter().enumerate().rev() {
                let pal = MenuRowPalette::dropdown(env.theme, false, false, false);
                let title = find_definition(&item.root_kind)
                    .map(|d| if is_zh && !d.label_zh.is_empty() { d.label_zh.as_str() } else { d.label.as_str() })
                    .unwrap_or(&item.root_kind);
                let (st_rs, sc_rs, k_rs, cb_rs) = (
                    env.store.clone(),
                    env.scope.to_owned(),
                    key.to_owned(),
                    env.on_change.cloned(),
                );
                let row_el = MenuRow::new(format!("{key}-trash-restore-{idx}"), pal)
                    .role("menuitem")
                    .label(format!("{} {title}", if is_zh { "恢复" } else { "Restore" }))
                    .height(28.0)
                    .px(8.0)
                    .gap(8.0)
                    .focusable(true)
                    .press_on_return(true)
                    .child(el().size(8.0, 8.0).radius(4.0).fill(item.root_category.color()).shrink_by(0.0))
                    .child(
                        text(format!("{} ({})", title, item.blocks.len()))
                            .font(env.theme.font_sm())
                            .color(ensure_aa_ink(pal.fg, bg))
                            .grow(1.0)
                            .truncate(),
                    )
                    .build(env.theme)
                    .on_press(TxHandler::from_erased(move |sa, tx| {
                        let mut next_ws = None;
                        st_rs.update(&sc_rs, &k_rs, BlocklyUiState::default, |u| {
                            if let Some(w) = &mut u.ws {
                                w.push_undo_snapshot();
                                if let Some(rid) = w.restore_from_trash(idx) {
                                    u.selected_id = Some(rid);
                                    next_ws = Some(w.clone());
                                }
                            }
                            u.trashcan_open = false;
                        });
                        if let (Some(w), Some(cb)) = (next_ws, cb_rs.as_ref()) {
                            cb(sa, &w, tx);
                        }
                        tx.instant();
                    }));
                frame = frame.child(row_el);
            }
        }
        frame.push(cx);
        return;
    }

    // 2. Context Menu / Dropdown / Colour / Variable popups
    let Some(popup) = &ui.popup else {
        return;
    };
    let popup_key = format!("{key}-field-popup");
    let scrim_key = format!("{key}-field-scrim");
    let (st_cl, sc_cl, k_cl) = (env.store.clone(), env.scope.to_owned(), key.to_owned());
    let close_h = TxHandler::from_erased(move |_, tx| {
        st_cl.update(&sc_cl, &k_cl, BlocklyUiState::default, |u| {
            u.popup = None;
        });
        tx.instant();
    });
    let protected_popup_key = if matches!(popup, BlocklyPopupState::ContextMenu { .. }) {
        format!("{key}-ctx-menu")
    } else {
        popup_key.clone()
    };
    PopupDismiss::new(scrim_key, close_h.clone())
        .protect_popup(protected_popup_key)
        .push(cx);

    match popup {
        BlocklyPopupState::ContextMenu { block_id, .. } => {
            let inst = ws.get(block_id);
            let collapsed = inst.is_some_and(|b| b.collapsed);
            let disabled = inst.is_some_and(|b| b.disabled);
            let ctx_key = format!("{key}-ctx-menu");
            let mut frame = PopupFrame::new(ctx_key, anchor_key)
                .placement(Placement::BottomLeft)
                .width_mode(PopupWidthMode::Fixed(186.0))
                .padding(4.0)
                .child_gap(1.0)
                .bg(bg)
                .border(1.0, border)
                .role("menu")
                .label(if is_zh { "积木操作菜单" } else { "Block context menu" })
                .swallow_press(true)
                .motion(false)
                .on_close(close_h);

            let entries: [(&str, &str, &Icon, bool, usize); 4] = [
                ("ctx-dup", if is_zh { "复制积木" } else { "Duplicate" }, &core_icons::COPY, false, 0),
                (
                    "ctx-collapse",
                    if collapsed {
                        if is_zh { "展开积木" } else { "Expand Block" }
                    } else if is_zh {
                        "折叠积木"
                    } else {
                        "Collapse Block"
                    },
                    if collapsed { &core_icons::EXPAND } else { &core_icons::COMPRESS },
                    false,
                    1,
                ),
                (
                    "ctx-disable",
                    if disabled {
                        if is_zh { "启用积木" } else { "Enable Block" }
                    } else if is_zh {
                        "禁用积木"
                    } else {
                        "Disable Block"
                    },
                    if disabled { &core_icons::EYE } else { &core_icons::EYE_INVISIBLE },
                    false,
                    2,
                ),
                ("ctx-delete", if is_zh { "删除积木" } else { "Delete" }, &core_icons::DELETE, true, 3),
            ];
            for (slug, lbl, ic, danger, op) in entries {
                if op == 3 {
                    frame = frame.child(menu_divider(format!("{key}-ctx-div"), dark, 3.0, env.theme));
                }
                let pal = MenuRowPalette::context_menu(env.theme, danger, false);
                let (st_a, sc_a, k_a, cb_a) = (
                    env.store.clone(),
                    env.scope.to_owned(),
                    key.to_owned(),
                    env.on_change.cloned(),
                );
                let bid = block_id.clone();
                let r = MenuRow::new(format!("{key}-{slug}"), pal)
                    .role("menuitem")
                    .label(lbl)
                    .height(28.0)
                    .px(8.0)
                    .gap(8.0)
                    .focusable(true)
                    .press_on_return(true)
                    .child(render_icon(ic, 13.0, ensure_aa_ink(pal.fg, bg), cx))
                    .child(text(lbl).font(env.theme.font_sm()).color(ensure_aa_ink(pal.fg, bg)))
                    .build(env.theme)
                    .on_press(TxHandler::from_erased(move |sa, tx| {
                        let mut next_ws = None;
                        st_a.update(&sc_a, &k_a, BlocklyUiState::default, |u| {
                            if let Some(w) = &mut u.ws {
                                w.push_undo_snapshot();
                                match op {
                                    0 => {
                                        if let Some(nid) = w.duplicate_subtree(&bid) {
                                            u.selected_id = Some(nid);
                                            next_ws = Some(w.clone());
                                        }
                                    }
                                    1 => {
                                        if w.toggle_collapsed(&bid) {
                                            next_ws = Some(w.clone());
                                        }
                                    }
                                    2 => {
                                        if w.toggle_disabled(&bid) {
                                            next_ws = Some(w.clone());
                                        }
                                    }
                                    _ => {
                                        if w.delete_subtree(&bid) {
                                            u.selected_id = None;
                                            next_ws = Some(w.clone());
                                        }
                                    }
                                }
                            }
                            u.popup = None;
                        });
                        if let (Some(w), Some(cb)) = (next_ws, cb_a.as_ref()) {
                            cb(sa, &w, tx);
                        }
                        tx.instant();
                    }));
                frame = frame.child(r);
            }
            frame.push(cx);
        }
        BlocklyPopupState::Dropdown {
            block_id,
            field_name,
            options,
            current,
            ..
        } => {
            let mut frame = PopupFrame::new(popup_key, anchor_key)
                .placement(Placement::BottomLeft)
                .width_mode(PopupWidthMode::Fixed(180.0))
                .max_height(240.0)
                .padding(4.0)
                .child_gap(1.0)
                .bg(bg)
                .border(1.0, border)
                .role("listbox")
                .label(format!("Options for {field_name}"))
                .swallow_press(true)
                .motion(false)
                .on_close(close_h);

            for (idx, (val_id, disp)) in options.iter().enumerate() {
                let selected = val_id == current;
                let pal = MenuRowPalette::option(env.theme, selected, false);
                let (st_o, sc_o, k_o, cb_o) = (
                    env.store.clone(),
                    env.scope.to_owned(),
                    key.to_owned(),
                    env.on_change.cloned(),
                );
                let bid = block_id.clone();
                let fname = field_name.clone();
                let vid = val_id.clone();
                let r = MenuRow::new(format!("{key}-field-opt-{idx}"), pal)
                    .role("option")
                    .label(disp.clone())
                    .a11y_selected(selected)
                    .height(26.0)
                    .px(8.0)
                    .justify_between(true)
                    .focusable(true)
                    .press_on_return(true)
                    .child(text(disp.clone()).font(env.theme.font_sm()).color(ensure_aa_ink(pal.fg, bg)).truncate())
                    .child(if selected {
                        render_icon(&core_icons::CHECK, 12.0, ensure_aa_ink(pal.fg, bg), cx)
                    } else {
                        el().w(12.0)
                    })
                    .build(env.theme)
                    .on_press(TxHandler::from_erased(move |sa, tx| {
                        let mut next_ws = None;
                        st_o.update(&sc_o, &k_o, BlocklyUiState::default, |u| {
                            if let Some(w) = &mut u.ws {
                                w.push_undo_snapshot();
                                if w.set_field_dropdown(&bid, &fname, vid.clone()) {
                                    next_ws = Some(w.clone());
                                }
                            }
                            u.popup = None;
                        });
                        if let (Some(w), Some(cb)) = (next_ws, cb_o.as_ref()) {
                            cb(sa, &w, tx);
                        }
                        tx.instant();
                    }));
                frame = frame.child(r);
            }
            frame.push(cx);
        }
        BlocklyPopupState::Colour {
            block_id,
            field_name,
            current_hex,
            ..
        } => {
            let mut grid = col().w_full().gap(6.0).padding(4.0);
            for chunk in COLOUR_SWATCHES.chunks(4) {
                let mut r_sw = row().gap(6.0);
                for (ci, hex_str) in chunk.iter().enumerate() {
                    let swatch_col = parse_hex_color(hex_str).unwrap_or_else(|| hex(0xFF4D4F));
                    let sel = current_hex.eq_ignore_ascii_case(hex_str);
                    let (st_c, sc_c, k_c, cb_c) = (
                        env.store.clone(),
                        env.scope.to_owned(),
                        key.to_owned(),
                        env.on_change.cloned(),
                    );
                    let bid = block_id.clone();
                    let fname = field_name.clone();
                    let h_val = (*hex_str).to_owned();
                    r_sw = r_sw.child(
                        el().key(format!("{key}-field-opt-{ci}-{hex_str}"))
                            .role("button")
                            .label(format!("Color {hex_str}"))
                            .size(28.0, 28.0)
                            .radius(6.0)
                            .fill(swatch_col)
                            .border(if sel { 2.5 } else { 1.0 }, if sel { hex(0x1677FF) } else { border })
                            .cursor(Cursor::Pointer)
                            .focusable(true)
                            .keyboard_focus_only()
                            .press_on_return()
                            .on_press(TxHandler::from_erased(move |sa, tx| {
                                let mut next_ws = None;
                                st_c.update(&sc_c, &k_c, BlocklyUiState::default, |u| {
                                    if let Some(w) = &mut u.ws {
                                        w.push_undo_snapshot();
                                        if w.set_field_colour(&bid, &fname, h_val.clone()) {
                                            next_ws = Some(w.clone());
                                        }
                                    }
                                    u.popup = None;
                                });
                                if let (Some(w), Some(cb)) = (next_ws, cb_c.as_ref()) {
                                    cb(sa, &w, tx);
                                }
                                tx.instant();
                            })),
                    );
                }
                grid = grid.child(r_sw);
            }
            PopupFrame::new(popup_key, anchor_key)
                .placement(Placement::BottomLeft)
                .width_mode(PopupWidthMode::Fixed(146.0))
                .padding(4.0)
                .bg(bg)
                .border(1.0, border)
                .role("dialog")
                .label(format!("Pick colour for {field_name}"))
                .swallow_press(true)
                .motion(false)
                .on_close(close_h)
                .child(grid)
                .push(cx);
        }
        BlocklyPopupState::Variable {
            block_id,
            field_name,
            current_var,
            ..
        } => {
            let mut frame = PopupFrame::new(popup_key, anchor_key)
                .placement(Placement::BottomLeft)
                .width_mode(PopupWidthMode::Fixed(180.0))
                .max_height(240.0)
                .padding(4.0)
                .child_gap(1.0)
                .bg(bg)
                .border(1.0, border)
                .role("listbox")
                .label(format!("Select variable for {field_name}"))
                .swallow_press(true)
                .motion(false)
                .on_close(close_h);

            let mut vars = ws.variables.clone();
            if !vars.contains(current_var) && !current_var.is_empty() {
                vars.push(current_var.clone());
            }
            for (idx, vname) in vars.iter().enumerate() {
                let selected = vname == current_var;
                let pal = MenuRowPalette::option(env.theme, selected, false);
                let (st_v, sc_v, k_v, cb_v) = (
                    env.store.clone(),
                    env.scope.to_owned(),
                    key.to_owned(),
                    env.on_change.cloned(),
                );
                let bid = block_id.clone();
                let fname = field_name.clone();
                let vn = vname.clone();
                let r = MenuRow::new(format!("{key}-field-opt-{idx}"), pal)
                    .role("option")
                    .label(vname.clone())
                    .a11y_selected(selected)
                    .height(26.0)
                    .px(8.0)
                    .justify_between(true)
                    .focusable(true)
                    .press_on_return(true)
                    .child(text(vname.clone()).font(env.theme.font_sm()).color(ensure_aa_ink(pal.fg, bg)))
                    .child(if selected {
                        render_icon(&core_icons::CHECK, 12.0, ensure_aa_ink(pal.fg, bg), cx)
                    } else {
                        el().w(12.0)
                    })
                    .build(env.theme)
                    .on_press(TxHandler::from_erased(move |sa, tx| {
                        let mut next_ws = None;
                        st_v.update(&sc_v, &k_v, BlocklyUiState::default, |u| {
                            if let Some(w) = &mut u.ws {
                                w.push_undo_snapshot();
                                if w.set_field_variable(&bid, &fname, vn.clone()) {
                                    next_ws = Some(w.clone());
                                }
                            }
                            u.popup = None;
                        });
                        if let (Some(w), Some(cb)) = (next_ws, cb_v.as_ref()) {
                            cb(sa, &w, tx);
                        }
                        tx.instant();
                    }));
                frame = frame.child(r);
            }

            frame = frame.child(menu_divider(format!("{key}-var-div"), dark, 3.0, env.theme));
            let pal_new = MenuRowPalette::dropdown(env.theme, false, false, false);
            let (st_nv, sc_nv, k_nv, cb_nv) = (
                env.store.clone(),
                env.scope.to_owned(),
                key.to_owned(),
                env.on_change.cloned(),
            );
            let bid = block_id.clone();
            let fname = field_name.clone();
            let new_lbl = if is_zh { "+ 新建变量" } else { "+ New variable" };
            let r_new = MenuRow::new(format!("{key}-field-opt-new-var"), pal_new)
                .role("menuitem")
                .label(new_lbl)
                .height(26.0)
                .px(8.0)
                .focusable(true)
                .press_on_return(true)
                .child(text(new_lbl).font(env.theme.font_sm()).color(ensure_aa_ink(pal_new.fg, bg)))
                .build(env.theme)
                .on_press(TxHandler::from_erased(move |sa, tx| {
                    let mut next_ws = None;
                    st_nv.update(&sc_nv, &k_nv, BlocklyUiState::default, |u| {
                        let vname = format!("var_{}", u.next_var_seq);
                        u.next_var_seq += 1;
                        if let Some(w) = &mut u.ws {
                            w.push_undo_snapshot();
                            if w.set_field_variable(&bid, &fname, vname) {
                                next_ws = Some(w.clone());
                            }
                        }
                        u.popup = None;
                    });
                    if let (Some(w), Some(cb)) = (next_ws, cb_nv.as_ref()) {
                        cb(sa, &w, tx);
                    }
                    tx.instant();
                }));
            frame.child(r_new).push(cx);
        }
    }
}

fn build_root_key_handler(env: &BuildEnv<'_>) -> KeyHandler {
    let (st, sc, k, cb, esc_cb) = (
        env.store.clone(),
        env.scope.to_owned(),
        env.key.to_owned(),
        env.on_change.cloned(),
        env.on_escape.cloned(),
    );
    KeyHandler::from_erased(move |sa, ev: &KeyEvent, tx| {
        let Some(cur) = st.get::<BlocklyUiState>(&sc, &k) else {
            return false;
        };
        if cur.inline_edit.is_some() && ev.key != Key::Escape {
            return false;
        }
        let is_mod = ev.mods.ctrl || ev.mods.cmd;
        let matches_char = |c: char| {
            ev.is_command(c)
                || matches!(&ev.key, Key::Command(ch) if ch.to_ascii_lowercase() == c)
                || matches!(&ev.key, Key::Text(s) if is_mod && s.eq_ignore_ascii_case(&c.to_string()))
        };

        if ev.key == Key::Escape {
            let mut dismissed = false;
            st.update(&sc, &k, BlocklyUiState::default, |u| {
                dismissed = u.dismiss_one_transient();
            });
            if dismissed {
                tx.instant();
                return true;
            }
            if let Some(f) = esc_cb.as_ref() {
                f(sa, tx);
                return true;
            }
            return false;
        }

        if is_mod && matches_char('z') && !ev.mods.shift {
            let mut next_ws = None;
            st.update(&sc, &k, BlocklyUiState::default, |u| {
                if let Some(w) = &mut u.ws
                    && w.undo()
                {
                    next_ws = Some(w.clone());
                }
            });
            if let Some(w) = next_ws {
                if let Some(f) = cb.as_ref() {
                    f(sa, &w, tx);
                }
                tx.instant();
                return true;
            }
            return false;
        }

        if (is_mod && matches_char('y')) || (is_mod && ev.mods.shift && matches_char('z')) {
            let mut next_ws = None;
            st.update(&sc, &k, BlocklyUiState::default, |u| {
                if let Some(w) = &mut u.ws
                    && w.redo()
                {
                    next_ws = Some(w.clone());
                }
            });
            if let Some(w) = next_ws {
                if let Some(f) = cb.as_ref() {
                    f(sa, &w, tx);
                }
                tx.instant();
                return true;
            }
            return false;
        }

        if matches!(ev.key, Key::Delete | Key::Backspace)
            && let Some(sel) = cur.selected_id
        {
            let mut next_ws = None;
            st.update(&sc, &k, BlocklyUiState::default, |u| {
                if let Some(w) = &mut u.ws {
                    w.push_undo_snapshot();
                    if w.delete_subtree(&sel) {
                        u.selected_id = None;
                        next_ws = Some(w.clone());
                    }
                }
            });
            if let Some(w) = next_ws {
                if let Some(f) = cb.as_ref() {
                    f(sa, &w, tx);
                }
                tx.instant();
                return true;
            }
        }
        false
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canvas_viewport_clips_strictly_on_extreme_pan_and_drag() {
        use antd_primitives::testing::RuneTestHarness;
        use rune::render::NO_CLIP;

        let mut h = RuneTestHarness::new(
            (),
            |_, cx| {
                col().w_full().padding(40.0).child(
                    BlocklyWorkspace::new("blk")
                        .preset(BlocklyPreset::FibonacciAlgorithm)
                        .height(600.0)
                        .build(cx),
                )
            },
            (1280.0, 760.0),
        );
        h.pump_rendered_frames(3, 1.0 / 60.0);

        for k in ["blk", "blk-body", "blk-canvas", "blk-labels"] {
            let info = h
                .elements()
                .into_iter()
                .find(|e| !e.exiting && e.key.as_deref() == Some(k))
                .unwrap_or_else(|| panic!("missing element `{k}`"));
            assert!(info.clips, "`{k}` must enforce clipping");
        }

        let stage_el = h
            .elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some("blk-canvas"))
            .expect("blk-canvas");
        let root_el = h
            .elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some("blk"))
            .expect("blk root");
        let [sx, sy, sw, sh] = stage_el.rect;
        let [rx, _, rw, _] = root_el.rect;
        let stage_left = sx;
        let stage_top = sy;
        let stage_right = sx + sw;
        let stage_bottom = sy + sh;
        let root_left = rx;
        let root_right = rx + rw;

        let all_els = h.elements();
        let shell_rects: Vec<[f32; 4]> = all_els
            .iter()
            .filter(|e| {
                !e.exiting
                    && (matches!(
                        e.key.as_deref(),
                        Some("blk") | Some("blk-body") | Some("blk-controls") | Some("antd-app-root")
                    ) || (e.rect[0].abs() < 0.5 && e.rect[1].abs() < 0.5 && e.rect[2] >= 1279.0)
                        || (e.rect[2] >= rw - 1.0 && (e.rect[0] - rx).abs() < 1.0))
            })
            .map(|e| e.rect)
            .collect();
        let is_shell_rect = |r: [f32; 4]| {
            shell_rects.iter().any(|s| {
                (r[0] - s[0]).abs() < 1.5
                    && (r[1] - s[1]).abs() < 1.5
                    && (r[2] - s[2]).abs() < 1.5
                    && (r[3] - s[3]).abs() < 1.5
            })
        };

        let store = h.store();
        let mut saw_clipped_cross_instance = false;
        for zoom in [0.4_f32, 1.0, 2.0] {
            for pan_x in [-400.0_f32, sw - 80.0, sw + 200.0] {
                store.update("", "blk", BlocklyUiState::default, |u| {
                    u.viewport = BlockViewport {
                        pan_x,
                        pan_y: 24.0,
                        zoom,
                    };
                });
                h.runtime_mut().invalidate();
                h.pump_rendered_frames(2, 1.0 / 60.0);

                // Every painted non-shell instance crossing/outside the stage horizontal edges must
                // carry a finite 2D clip strictly bounded by the stage rect (never `NO_CLIP` on X).
                for inst in &h.runtime_mut().instances {
                    let [ix, iy, iw, ih] = inst.rect;
                    if iw <= 0.0 || ih <= 0.0 || is_shell_rect(inst.rect) {
                        continue;
                    }
                    let ir = ix + iw;
                    let crosses_stage = (ix < stage_left && ir > stage_left)
                        || (ix < stage_right && ir > stage_right);
                    let inside_vertical_band = iy < stage_bottom && (iy + ih) > stage_top;
                    let outside_root = ix < root_left - 0.5 || ir > root_right + 0.5;
                    if inside_vertical_band && (crosses_stage || outside_root) {
                        saw_clipped_cross_instance = true;
                        assert_ne!(
                            inst.clip[0], NO_CLIP[0],
                            "instance at rect={:?} lacks left clip (zoom={zoom}, pan_x={pan_x})",
                            inst.rect
                        );
                        assert_ne!(
                            inst.clip[2], NO_CLIP[2],
                            "instance at rect={:?} lacks right clip (zoom={zoom}, pan_x={pan_x})",
                            inst.rect
                        );
                        assert!(
                            inst.clip[0] >= stage_left - 0.5
                                && inst.clip[1] >= stage_top - 0.5
                                && inst.clip[2] <= stage_right + 0.5
                                && inst.clip[3] <= stage_bottom + 0.5,
                            "instance rect={:?} clip={:?} escapes stage [{stage_left}, {stage_top}, {stage_right}, {stage_bottom}] (zoom={zoom}, pan_x={pan_x})",
                            inst.rect,
                            inst.clip
                        );
                    }
                }
            }
        }
        assert!(
            saw_clipped_cross_instance,
            "expected at least one painted canvas/block instance crossing stage edges during extreme pan"
        );

        // Completely off-canvas pan must leave zero visible `blk-labels` text children.
        for pan_x in [-1200.0_f32, sw + 1200.0] {
            store.update("", "blk", BlocklyUiState::default, |u| {
                u.viewport = BlockViewport {
                    pan_x,
                    pan_y: 24.0,
                    zoom: 1.0,
                };
            });
            h.runtime_mut().invalidate();
            h.pump_rendered_frames(2, 1.0 / 60.0);

            let visible_labels: Vec<_> = h
                .elements()
                .into_iter()
                .filter(|e| {
                    !e.exiting
                        && e.visible[2] > 0.0
                        && e.visible[3] > 0.0
                        && e.text.is_some()
                        && e.path.contains("/blk-labels/")
                })
                .collect();
            assert!(
                visible_labels.is_empty(),
                "expected 0 visible blk-labels when panned to pan_x={pan_x}, found {visible_labels:?}"
            );
        }
    }

    #[test]
    fn preset_switch_and_focus_mode_trigger_real_fit_viewport() {
        use antd_primitives::testing::RuneTestHarness;

        #[derive(Clone)]
        struct FitState {
            preset: BlocklyPreset,
            focus: bool,
            height: f32,
        }

        let mut h = RuneTestHarness::new(
            FitState {
                preset: BlocklyPreset::SmartTempController,
                focus: false,
                height: 600.0,
            },
            |st, cx| {
                col().w_full().padding(16.0).child(
                    BlocklyWorkspace::new("blk")
                        .preset(st.preset)
                        .focus_mode(st.focus)
                        .height(st.height)
                        .build(cx),
                )
            },
            (1280.0, 820.0),
        );
        h.pump_rendered_frames(3, 1.0 / 60.0);

        let ctrl = BlocklyController::new(h.store(), "", "blk");
        let temp_vp = ctrl.viewport().expect("SmartTemp viewport");
        assert!(
            (0.65..=1.05).contains(&temp_vp.zoom),
            "SmartTemp initial zoom {} out of [0.65, 1.05]",
            temp_vp.zoom
        );

        // Switching preset on the exact same canvas rect must immediately refit.
        h.state_mut().preset = BlocklyPreset::FibonacciAlgorithm;
        h.runtime_mut().invalidate();
        h.pump_rendered_frames(3, 1.0 / 60.0);

        let fib_vp = ctrl.viewport().expect("Fibonacci viewport");
        assert!(
            (0.90..=1.05).contains(&fib_vp.zoom),
            "Fibonacci zoom {} should refit into [0.90, 1.05] (was SmartTemp {})",
            fib_vp.zoom,
            temp_vp.zoom
        );

        // Focus Mode enter & exit must refit for the resized viewport and settle at 0 FPS idle.
        h.state_mut().preset = BlocklyPreset::SmartTempController;
        h.state_mut().focus = true;
        h.state_mut().height = 760.0;
        h.runtime_mut().invalidate();
        h.pump_rendered_frames(4, 1.0 / 60.0);

        let focus_vp = ctrl.viewport().expect("focus viewport");
        assert!(
            (0.65..=1.05).contains(&focus_vp.zoom),
            "focus enter zoom {} out of [0.65, 1.05]",
            focus_vp.zoom
        );
        assert!(h.next_wake().is_none(), "BlocklyWorkspace must idle at 0 FPS after focus enter");

        h.state_mut().focus = false;
        h.state_mut().height = 540.0;
        h.runtime_mut().invalidate();
        h.pump_rendered_frames(4, 1.0 / 60.0);

        let exit_vp = ctrl.viewport().expect("exit focus viewport");
        assert!(
            (0.65..=1.05).contains(&exit_vp.zoom),
            "focus exit zoom {} out of [0.65, 1.05]",
            exit_vp.zoom
        );
        assert!(h.next_wake().is_none(), "BlocklyWorkspace must idle at 0 FPS after focus exit");
    }

    #[test]
    fn flyout_previews_render_full_labels_and_fields_across_all_categories_and_styles() {
        use antd_primitives::testing::RuneTestHarness;
        use antd_tokens::locale::AntLocale;
        use antd_tokens::theme::AntTheme;

        for style in BlocklyRendererStyle::ALL {
            for dark in [false, true] {
                let mut h = RuneTestHarness::new(
                    (),
                    move |_, cx| {
                        let base_theme = if dark {
                            AntTheme::dark()
                        } else {
                            AntTheme::light()
                        };
                        let theme = base_theme.with_viewport(1280.0);
                        let sub = cx.with_theme(theme);
                        let loc = AntLocale::zh_cn();
                        let zh_cx = sub.with_locale(loc);
                        col().w_full().padding(16.0).child(
                            BlocklyWorkspace::new("blk")
                                .preset(BlocklyPreset::SmartTempController)
                                .renderer_style(style)
                                .height(620.0)
                                .build(&zh_cx),
                        )
                    },
                    (1280.0, 760.0),
                );
                h.pump_rendered_frames(3, 1.0 / 60.0);

                for cat in BlockCategory::ALL {
                    let cat_key = format!("blk-cat-{}", cat.id());
                    h.click_key(&cat_key);
                    h.pump_rendered_frames(2, 1.0 / 60.0);

                    let els = h.elements();
                    let defs = catalog_by_category(cat);
                    assert!(!defs.is_empty(), "category {cat:?} should have definitions");

                    for def in defs {
                        let card_key = format!("blk-flyout-{}", def.kind);
                        let preview_key = format!("blk-flyout-preview-{}", def.kind);
                        let labels_key = format!("blk-flyout-labels-{}", def.kind);

                        let card_el = els
                            .iter()
                            .find(|e| !e.exiting && e.key.as_deref() == Some(card_key.as_str()))
                            .unwrap_or_else(|| {
                                panic!("missing card `{card_key}` ({cat:?}, {style:?}, dark={dark})")
                            });
                        let preview_el = els
                            .iter()
                            .find(|e| !e.exiting && e.key.as_deref() == Some(preview_key.as_str()))
                            .unwrap_or_else(|| {
                                panic!(
                                    "missing preview `{preview_key}` ({cat:?}, {style:?}, dark={dark})"
                                )
                            });
                        let _labels_el = els
                            .iter()
                            .find(|e| !e.exiting && e.key.as_deref() == Some(labels_key.as_str()))
                            .unwrap_or_else(|| {
                                panic!(
                                    "missing labels layer `{labels_key}` ({cat:?}, {style:?}, dark={dark})"
                                )
                            });

                        assert!(
                            preview_el.rect[0] >= card_el.rect[0] - 0.5
                                && preview_el.rect[0] + preview_el.rect[2]
                                    <= card_el.rect[0] + card_el.rect[2] + 0.5,
                            "preview `{preview_key}` rect={:?} escapes card rect={:?}",
                            preview_el.rect,
                            card_el.rect
                        );

                        let label_prefix = format!("/{labels_key}/");
                        let texts: Vec<String> = els
                            .iter()
                            .filter(|e| !e.exiting && e.path.contains(&label_prefix))
                            .filter_map(|e| e.text.clone())
                            .filter(|t| !t.trim().is_empty())
                            .collect();
                        if def.kind == "text_literal" {
                            let has_capsule = els.iter().any(|e| {
                                !e.exiting
                                    && e.path.contains(&label_prefix)
                                    && e.rect[2] > 12.0
                                    && e.rect[3] > 8.0
                            });
                            assert!(
                                has_capsule,
                                "text_literal preview missing empty-string field capsule ({style:?}, dark={dark})"
                            );
                        } else {
                            assert!(
                                !texts.is_empty(),
                                "blank flyout silhouette detected for `{}` ({cat:?}, {style:?}, dark={dark})",
                                def.kind
                            );
                        }

                        match def.kind.as_str() {
                            "procedures_defnoreturn" => {
                                assert!(
                                    texts.iter().any(|t| t.contains("定义"))
                                        && texts.iter().any(|t| t.contains("do_something"))
                                        && texts.iter().any(|t| t.contains("执行")),
                                    "incomplete procedures_defnoreturn texts: {texts:?}"
                                );
                            }
                            "procedures_defreturn" => {
                                assert!(
                                    texts.iter().any(|t| t.contains("定义"))
                                        && texts.iter().any(|t| t.contains("compute"))
                                        && texts.iter().any(|t| t.contains("返回")),
                                    "incomplete procedures_defreturn texts: {texts:?}"
                                );
                            }
                            "procedures_callnoreturn" => {
                                assert!(
                                    texts.iter().any(|t| t.contains("调用"))
                                        && texts.iter().any(|t| t.contains("do_something")),
                                    "incomplete procedures_callnoreturn texts: {texts:?}"
                                );
                            }
                            "procedures_callreturn" => {
                                assert!(
                                    texts.iter().any(|t| t.contains("调用"))
                                        && texts.iter().any(|t| t.contains("compute")),
                                    "incomplete procedures_callreturn texts: {texts:?}"
                                );
                            }
                            "math_number" => {
                                assert!(
                                    texts.iter().any(|t| t.trim() == "0"),
                                    "math_number preview missing default 0: {texts:?}"
                                );
                            }
                            "math_arithmetic" => {
                                assert!(
                                    texts.iter().any(|t| t.trim() == "1")
                                        && texts.iter().any(|t| t.contains('+')),
                                    "math_arithmetic preview missing shadow 1 or '+': {texts:?}"
                                );
                            }
                            "math_single" => {
                                assert!(
                                    texts.iter().any(|t| t.trim() == "9"),
                                    "math_single preview missing shadow 9: {texts:?}"
                                );
                            }
                            _ => {}
                        }
                    }

                    assert!(
                        h.next_wake().is_none(),
                        "flyout ({cat:?}, {style:?}, dark={dark}) must settle at 0 FPS idle"
                    );
                }

                // Verify clicking a flyout preview inserts the real block onto the canvas.
                let ctrl = BlocklyController::new(h.store(), "", "blk");
                let before_count = ctrl.workspace_snapshot().expect("ws").block_count();
                h.click_key("blk-cat-functions");
                h.pump_rendered_frames(2, 1.0 / 60.0);
                h.click_key("blk-flyout-procedures_defnoreturn");
                h.pump_rendered_frames(2, 1.0 / 60.0);
                let after_ws = ctrl.workspace_snapshot().expect("ws after insert");
                assert!(
                    after_ws.block_count() > before_count,
                    "clicking flyout block should insert it onto workspace"
                );
                assert!(
                    after_ws.blocks.values().any(|b| b.kind == "procedures_defnoreturn"),
                    "inserted workspace must contain procedures_defnoreturn"
                );
            }
        }
    }

    #[test]
    fn code_panel_copy_button_unclipped_and_code_scrolls_x() {
        use antd_primitives::testing::RuneTestHarness;
        use antd_tokens::locale::AntLocale;
        use antd_tokens::theme::AntTheme;

        for win_w in [1280.0_f32, 1440.0] {
            let mut h = RuneTestHarness::new(
                (),
                move |_, cx| {
                    let theme = AntTheme::light().with_viewport(win_w);
                    let sub = cx.with_theme(theme);
                    let loc = AntLocale::zh_cn();
                    let zh_cx = sub.with_locale(loc);
                    col().w_full().padding(16.0).child(
                        BlocklyWorkspace::new("blk")
                            .preset(BlocklyPreset::SmartTempController)
                            .height(600.0)
                            .build(&zh_cx),
                    )
                },
                (win_w, 820.0),
            );
            h.pump_rendered_frames(3, 1.0 / 60.0);

            for target in CodeTarget::ALL {
                h.click_key(&format!("blk-lang-{}", code_target_id(target)));
                h.pump_rendered_frames(2, 1.0 / 60.0);

                let els = h.elements();
                let insp = els
                    .iter()
                    .find(|e| !e.exiting && e.key.as_deref() == Some("blk-inspector"))
                    .expect("blk-inspector");
                let copy_btn = els
                    .iter()
                    .find(|e| !e.exiting && e.key.as_deref() == Some("blk-code-copy"))
                    .expect("blk-code-copy");
                assert!(
                    copy_btn.rect[0] >= insp.rect[0] - 0.5
                        && copy_btn.rect[0] + copy_btn.rect[2]
                            <= insp.rect[0] + insp.rect[2] + 0.5,
                    "copy button {:?} overflows inspector {:?} (win_w={win_w}, target={target:?})",
                    copy_btn.rect,
                    insp.rect
                );
                assert!(
                    (copy_btn.visible[2] - copy_btn.rect[2]).abs() <= 0.5
                        && (copy_btn.visible[3] - copy_btn.rect[3]).abs() <= 0.5,
                    "copy button clipped: rect={:?} visible={:?} (win_w={win_w}, target={target:?})",
                    copy_btn.rect,
                    copy_btn.visible
                );
                assert!(
                    els.iter()
                        .any(|e| !e.exiting && e.key.as_deref() == Some("blk-code-scroll-x")),
                    "code tab must provide horizontal scrolling container"
                );
            }
        }
    }

    #[test]
    fn flyout_clearance_on_open_and_fit_to_view_both_demos() {
        use antd_primitives::testing::RuneTestHarness;

        // 1. Main workbench (`SmartTempController`, inspector shown).
        {
            let mut h = RuneTestHarness::new(
                (),
                |_, cx| {
                    col().w_full().padding(16.0).child(
                        BlocklyWorkspace::new("blk")
                            .preset(BlocklyPreset::SmartTempController)
                            .height(600.0)
                            .build(cx),
                    )
                },
                (1280.0, 820.0),
            );
            h.pump_rendered_frames(3, 1.0 / 60.0);

            h.click_key("blk-cat-functions");
            h.pump_rendered_frames(2, 1.0 / 60.0);

            let ctrl = BlocklyController::new(h.store(), "", "blk");
            let ws = ctrl.workspace_snapshot().expect("ws");
            let lay = layout_workspace(&ws, BlocklyRendererStyle::Zelos, false, false);
            let bounds = lay.world_bounds.expect("bounds");
            let flyout_el = h
                .elements()
                .into_iter()
                .find(|e| !e.exiting && e.key.as_deref() == Some("blk-flyout"))
                .expect("blk-flyout");
            let canvas_el = h
                .elements()
                .into_iter()
                .find(|e| !e.exiting && e.key.as_deref() == Some("blk-canvas"))
                .expect("blk-canvas");
            let flyout_right_local = (flyout_el.rect[0] + flyout_el.rect[2]) - canvas_el.rect[0];

            let vp_open = ctrl.viewport().expect("vp open");
            let screen_left_open = vp_open.world_to_screen([bounds[0], bounds[1]])[0];
            assert!(
                screen_left_open >= flyout_right_local - 0.5,
                "workbench blocks start at {screen_left_open:.1}, buried under flyout right {flyout_right_local:.1}"
            );

            h.click_key("blk-zoom-fit");
            h.pump_rendered_frames(2, 1.0 / 60.0);
            let vp_fit = ctrl.viewport().expect("vp fit");
            let screen_left_fit = vp_fit.world_to_screen([bounds[0], bounds[1]])[0];
            assert!(
                screen_left_fit >= flyout_right_local - 0.5,
                "workbench fit_to_view blocks start at {screen_left_fit:.1}, buried under flyout right {flyout_right_local:.1}"
            );

            // Closing the flyout must NOT jump the viewport unexpectedly.
            h.click_key("blk-flyout-close");
            h.pump_rendered_frames(2, 1.0 / 60.0);
            let vp_closed = ctrl.viewport().expect("vp closed");
            assert!(
                (vp_closed.pan_x - vp_fit.pan_x).abs() < 0.01
                    && (vp_closed.zoom - vp_fit.zoom).abs() < 0.001,
                "closing flyout unexpectedly jumped viewport: fit={vp_fit:?} closed={vp_closed:?}"
            );
        }

        // 2. Renderer comparison demo (`InteractivePlayground`, no inspector, Geras/Thrasos).
        for style in [BlocklyRendererStyle::Geras, BlocklyRendererStyle::Thrasos] {
            let mut h = RuneTestHarness::new(
                (),
                move |_, cx| {
                    col().w_full().padding(16.0).child(
                        BlocklyWorkspace::new("blk-style")
                            .preset(BlocklyPreset::InteractivePlayground)
                            .renderer_style(style)
                            .show_inspector(false)
                            .height(420.0)
                            .build(cx),
                    )
                },
                (1280.0, 760.0),
            );
            h.pump_rendered_frames(3, 1.0 / 60.0);

            h.click_key("blk-style-cat-math");
            h.pump_rendered_frames(2, 1.0 / 60.0);

            let ctrl = BlocklyController::new(h.store(), "", "blk-style");
            let ws = ctrl.workspace_snapshot().expect("ws");
            let lay = layout_workspace(&ws, style, false, false);
            let bounds = lay.world_bounds.expect("bounds");
            let flyout_el = h
                .elements()
                .into_iter()
                .find(|e| !e.exiting && e.key.as_deref() == Some("blk-style-flyout"))
                .expect("blk-style-flyout");
            let canvas_el = h
                .elements()
                .into_iter()
                .find(|e| !e.exiting && e.key.as_deref() == Some("blk-style-canvas"))
                .expect("blk-style-canvas");
            let flyout_right_local = (flyout_el.rect[0] + flyout_el.rect[2]) - canvas_el.rect[0];

            let vp_open = ctrl.viewport().expect("vp open");
            let screen_left_open = vp_open.world_to_screen([bounds[0], bounds[1]])[0];
            assert!(
                screen_left_open >= flyout_right_local - 0.5,
                "style demo ({style:?}) blocks start at {screen_left_open:.1}, buried under flyout right {flyout_right_local:.1}"
            );

            h.click_key("blk-style-zoom-fit");
            h.pump_rendered_frames(2, 1.0 / 60.0);
            let vp_fit = ctrl.viewport().expect("vp fit");
            let screen_left_fit = vp_fit.world_to_screen([bounds[0], bounds[1]])[0];
            assert!(
                screen_left_fit >= flyout_right_local - 0.5,
                "style demo ({style:?}) fit_to_view blocks start at {screen_left_fit:.1}, buried under flyout right {flyout_right_local:.1}"
            );

            // Narrow-canvas inset check: left edge stays strictly >= left_inset + pad_x even when clamped.
            let narrow_vp = compute_fit_viewport_with_insets(&lay, 520.0, 400.0, 256.0, 0.0);
            let narrow_left = narrow_vp.world_to_screen([bounds[0], bounds[1]])[0];
            assert!(
                narrow_left >= 256.0 + 15.0,
                "narrow inset fit placed block left at {narrow_left:.1} behind 256px flyout"
            );
        }
    }

    #[test]
    fn flyout_real_drag_out_tracks_drops_at_exact_world_coords_and_undoes() {
        use antd_primitives::testing::RuneTestHarness;
        use antd_tokens::locale::AntLocale;
        use antd_tokens::theme::AntTheme;

        let mut h = RuneTestHarness::new(
            (),
            |_, cx| {
                let theme = AntTheme::light().with_viewport(1280.0);
                let sub = cx.with_theme(theme);
                let zh_cx = sub.with_locale(AntLocale::zh_cn());
                col().w_full().padding(16.0).child(
                    BlocklyWorkspace::new("blk")
                        .preset(BlocklyPreset::SmartTempController)
                        .height(600.0)
                        .build(&zh_cx),
                )
            },
            (1280.0, 820.0),
        );
        h.pump_rendered_frames(3, 1.0 / 60.0);

        let ctrl = BlocklyController::new(h.store(), "", "blk");
        let before_ws = ctrl.workspace_snapshot().expect("initial ws");
        let before_count = before_ws.block_count();
        let before_code = generate_code(&before_ws, CodeTarget::Python);
        assert!(!before_code.contains("def compute():"));

        h.click_key("blk-cat-functions");
        h.pump_rendered_frames(2, 1.0 / 60.0);
        assert_eq!(ctrl.active_category(), Some(BlockCategory::Functions));

        let els = h.elements();
        let card = els
            .iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some("blk-flyout-procedures_defreturn"))
            .expect("defreturn card");
        let canvas_el = els
            .iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some("blk-canvas"))
            .expect("canvas");

        let sx = card.rect[0] + card.rect[2] * 0.5;
        let sy = card.rect[1] + card.rect[3] * 0.5;
        let drop_wx = canvas_el.rect[0] + canvas_el.rect[2] - 180.0;
        let drop_wy = canvas_el.rect[1] + 240.0;

        // Multi-step pointer drag from flyout card across to right side of canvas.
        h.runtime_mut().pointer_move(sx, sy);
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_down(sx, sy);
        h.pump_frames(2, 1.0 / 60.0);
        let steps = 10;
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            let px = sx + (drop_wx - sx) * t;
            let py = sy + (drop_wy - sy) * t;
            h.runtime_mut().pointer_move(px, py);
            h.pump_frames(1, 1.0 / 60.0);
        }

        // Mid-drag assertions: flyout remains mounted (keeping drag capture alive),
        // topmost drag overlay renders the dragged block labels above the flyout,
        // and the block tracks the cursor 1:1 in world space.
        let mid_els = h.elements();
        assert!(
            mid_els
                .iter()
                .any(|e| !e.exiting && e.key.as_deref() == Some("blk-flyout")),
            "flyout must stay mounted during drag so Rune drag capture survives"
        );
        let drag_texts: Vec<String> = mid_els
            .iter()
            .filter(|e| !e.exiting && e.path.contains("/blk-flyout-drag-labels/"))
            .filter_map(|e| e.text.clone())
            .collect();
        assert!(
            drag_texts.iter().any(|t| t.contains("定义"))
                && drag_texts.iter().any(|t| t.contains("compute")),
            "topmost drag overlay must show dragged block labels mid-drag, got {drag_texts:?}"
        );
        let ui_mid = h
            .store()
            .get::<BlocklyUiState>("", "blk")
            .expect("ui mid drag");
        assert!(
            matches!(
                ui_mid.drag,
                Some(BlockDragState::FlyoutSpawn {
                    moved: true,
                    over_flyout: false,
                    ..
                })
            ),
            "expected active FlyoutSpawn over open canvas, got {:?}",
            ui_mid.drag
        );
        let vp = ui_mid.viewport;
        let expected_mid_world = vp.screen_to_world([
            drop_wx - ui_mid.canvas_origin.0,
            drop_wy - ui_mid.canvas_origin.1,
        ]);
        let mid_blk = ui_mid
            .ws
            .as_ref()
            .and_then(|w| w.blocks.values().find(|b| b.kind == "procedures_defreturn"))
            .expect("spawned block mid drag");
        assert!(
            (mid_blk.x - expected_mid_world[0]).abs() < 1.0
                && (mid_blk.y - expected_mid_world[1]).abs() < 1.0,
            "mid-drag block ({}, {}) must track cursor world {:?}",
            mid_blk.x,
            mid_blk.y,
            expected_mid_world
        );

        // Release on open canvas -> drops at exact cursor world coordinates & closes flyout.
        h.runtime_mut().pointer_up(drop_wx, drop_wy);
        h.pump_rendered_frames(2, 1.0 / 60.0);

        assert_eq!(
            ctrl.active_category(),
            None,
            "flyout must close cleanly after drop onto open canvas"
        );
        let after_ws = ctrl.workspace_snapshot().expect("ws after drop");
        assert!(after_ws.block_count() > before_count);
        let dropped = after_ws
            .blocks
            .values()
            .find(|b| b.kind == "procedures_defreturn")
            .expect("dropped defreturn block");
        assert!(
            (dropped.x - expected_mid_world[0]).abs() < 1.0
                && (dropped.y - expected_mid_world[1]).abs() < 1.0,
            "dropped block ({}, {}) must land at exact release world {:?}",
            dropped.x,
            dropped.y,
            expected_mid_world
        );
        let after_code = generate_code(&after_ws, CodeTarget::Python);
        assert!(
            after_code.contains("def compute():"),
            "main.py must contain def compute(): after drop, got:\n{after_code}"
        );

        // Exactly ONE Undo step cleanly removes the dropped block.
        h.click_key("blk-undo");
        h.pump_rendered_frames(2, 1.0 / 60.0);
        let undone_ws = ctrl.workspace_snapshot().expect("ws after undo");
        assert_eq!(
            undone_ws.block_count(),
            before_count,
            "single Undo must cleanly remove the dropped block"
        );
        assert!(
            !generate_code(&undone_ws, CodeTarget::Python).contains("def compute():"),
            "main.py must no longer contain def compute(): after Undo"
        );

        // Follow-up pure click on a flyout card must NOT be swallowed by drag suppression.
        h.click_key("blk-cat-functions");
        h.pump_rendered_frames(2, 1.0 / 60.0);
        h.click_key("blk-flyout-procedures_defnoreturn");
        h.pump_rendered_frames(2, 1.0 / 60.0);
        let click_ws = ctrl.workspace_snapshot().expect("ws after follow-up click");
        assert!(
            click_ws
                .blocks
                .values()
                .any(|b| b.kind == "procedures_defnoreturn"),
            "pure click after a drag must still spawn block (suppress flag must not stick)"
        );
    }

    #[test]
    fn flyout_drag_cancel_over_flyout_and_trashcan_leaves_zero_stray_state() {
        use antd_primitives::testing::RuneTestHarness;
        use antd_tokens::locale::AntLocale;
        use antd_tokens::theme::AntTheme;

        let mut h = RuneTestHarness::new(
            (),
            |_, cx| {
                let theme = AntTheme::light().with_viewport(1280.0);
                let sub = cx.with_theme(theme);
                let zh_cx = sub.with_locale(AntLocale::zh_cn());
                col().w_full().padding(16.0).child(
                    BlocklyWorkspace::new("blk")
                        .preset(BlocklyPreset::SmartTempController)
                        .height(600.0)
                        .build(&zh_cx),
                )
            },
            (1280.0, 820.0),
        );
        h.pump_rendered_frames(3, 1.0 / 60.0);

        let ctrl = BlocklyController::new(h.store(), "", "blk");
        let base_ws = ctrl.workspace_snapshot().expect("base ws");
        let base_count = base_ws.block_count();
        let base_code = generate_code(&base_ws, CodeTarget::Python);
        let base_undo = base_ws.can_undo();

        // Case A: drag onto canvas then back over flyout -> cancel, zero undo pollution.
        h.click_key("blk-cat-functions");
        h.pump_rendered_frames(2, 1.0 / 60.0);
        let card = h
            .elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some("blk-flyout-procedures_defreturn"))
            .expect("card");
        let canvas = h
            .elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some("blk-canvas"))
            .expect("canvas");
        let sx = card.rect[0] + card.rect[2] * 0.5;
        let sy = card.rect[1] + card.rect[3] * 0.5;
        h.runtime_mut().pointer_move(sx, sy);
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_down(sx, sy);
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_move(canvas.rect[0] + 450.0, sy);
        h.pump_frames(2, 1.0 / 60.0);
        h.runtime_mut().pointer_move(sx, sy);
        h.pump_frames(2, 1.0 / 60.0);
        h.runtime_mut().pointer_up(sx, sy);
        h.pump_rendered_frames(2, 1.0 / 60.0);
        let ws_a = ctrl.workspace_snapshot().expect("ws A");
        assert_eq!(ws_a.block_count(), base_count, "flyout cancel must not add blocks");
        assert_eq!(generate_code(&ws_a, CodeTarget::Python), base_code);
        assert_eq!(ws_a.can_undo(), base_undo, "flyout cancel must not pollute undo stack");
        assert_eq!(
            ctrl.active_category(),
            Some(BlockCategory::Functions),
            "returning block back into flyout leaves flyout open"
        );

        // Case B: micro-drag (8px jitter) released inside flyout -> cancel, never buried!
        h.runtime_mut().pointer_down(sx, sy);
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_move(sx + 8.0, sy);
        h.pump_frames(2, 1.0 / 60.0);
        h.runtime_mut().pointer_up(sx + 8.0, sy);
        h.pump_rendered_frames(2, 1.0 / 60.0);
        let ws_b = ctrl.workspace_snapshot().expect("ws B");
        assert_eq!(ws_b.block_count(), base_count, "micro-drag inside flyout must cancel cleanly");
        assert_eq!(ws_b.can_undo(), base_undo);

        // Case C: drag onto Trashcan -> live over_trash highlight, release cancels cleanly.
        let trash = h
            .elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some("blk-trashcan"))
            .expect("trashcan");
        let tx_pt = trash.rect[0] + trash.rect[2] * 0.5;
        let ty_pt = trash.rect[1] + trash.rect[3] * 0.5;
        h.runtime_mut().pointer_move(sx, sy);
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_down(sx, sy);
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_move(canvas.rect[0] + 450.0, ty_pt);
        h.pump_frames(1, 1.0 / 60.0);
        h.runtime_mut().pointer_move(tx_pt, ty_pt);
        h.pump_frames(2, 1.0 / 60.0);
        let mid_ui = h
            .store()
            .get::<BlocklyUiState>("", "blk")
            .expect("mid trash ui");
        assert!(
            matches!(
                mid_ui.drag,
                Some(BlockDragState::FlyoutSpawn {
                    over_trash: true,
                    ..
                })
            ),
            "dragging over trashcan must activate live over_trash highlight, got {:?}",
            mid_ui.drag
        );
        h.runtime_mut().pointer_up(tx_pt, ty_pt);
        h.pump_rendered_frames(2, 1.0 / 60.0);
        let ws_c = ctrl.workspace_snapshot().expect("ws C");
        assert_eq!(ws_c.block_count(), base_count, "trashcan drop must cancel spawn");
        assert_eq!(generate_code(&ws_c, CodeTarget::Python), base_code);
        assert_eq!(ws_c.can_undo(), base_undo, "trashcan cancel must not pollute undo stack");
        assert_eq!(ctrl.active_category(), None);

        // Case D: drag out and cancel with Escape.
        h.click_key("blk-cat-functions");
        h.pump_rendered_frames(2, 1.0 / 60.0);
        let card2 = h
            .elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some("blk-flyout-procedures_defnoreturn"))
            .expect("card2");
        let sx2 = card2.rect[0] + card2.rect[2] * 0.5;
        let sy2 = card2.rect[1] + card2.rect[3] * 0.5;
        h.runtime_mut().pointer_move(sx2, sy2);
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_down(sx2, sy2);
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_move(canvas.rect[0] + 460.0, sy2);
        h.pump_frames(2, 1.0 / 60.0);
        h.press_key(Key::Escape);
        h.pump_frames(1, 1.0 / 60.0);
        h.runtime_mut().pointer_up(canvas.rect[0] + 460.0, sy2);
        h.pump_rendered_frames(2, 1.0 / 60.0);
        let ws_d = ctrl.workspace_snapshot().expect("ws D");
        assert_eq!(ws_d.block_count(), base_count, "Escape cancel must remove temp block");
        assert_eq!(ws_d.can_undo(), base_undo);
    }

    #[test]
    fn flyout_drag_and_snap_onto_compatible_canvas_connection() {
        use antd_primitives::testing::RuneTestHarness;
        use antd_tokens::locale::AntLocale;
        use antd_tokens::theme::AntTheme;

        let mut h = RuneTestHarness::new(
            (),
            |_, cx| {
                let theme = AntTheme::light().with_viewport(1280.0);
                let sub = cx.with_theme(theme);
                let zh_cx = sub.with_locale(AntLocale::zh_cn());
                col().w_full().padding(16.0).child(
                    BlocklyWorkspace::new("blk")
                        .preset(BlocklyPreset::SmartTempController)
                        .height(600.0)
                        .build(&zh_cx),
                )
            },
            (1280.0, 820.0),
        );
        h.pump_rendered_frames(3, 1.0 / 60.0);

        let ctrl = BlocklyController::new(h.store(), "", "blk");
        h.click_key("blk-cat-functions");
        h.pump_rendered_frames(2, 1.0 / 60.0);

        // Locate the last statement block in the SmartTemp stack and aim right at its bottom `next` anchor.
        let ui = h.store().get::<BlocklyUiState>("", "blk").expect("ui");
        let ws = ui.ws.as_ref().expect("ws");
        let lay = layout_workspace(ws, ui.renderer, true, false);
        let target_anchor = lay
            .blocks
            .values()
            .find_map(|m| {
                let b = ws.get(&m.id)?;
                if b.shape == BlockShapeKind::Statement && b.next.is_none() && !b.is_shadow {
                    Some((m.id.clone(), [m.x, m.y + m.height]))
                } else {
                    None
                }
            })
            .expect("statement block with open next connection");
        let target_screen = ui.viewport.world_to_screen(target_anchor.1);
        let drop_win_x = ui.canvas_origin.0 + target_screen[0];
        let drop_win_y = ui.canvas_origin.1 + target_screen[1];

        let card = h
            .elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some("blk-flyout-procedures_callnoreturn"))
            .expect("callnoreturn card");
        let sx = card.rect[0] + card.rect[2] * 0.5;
        let sy = card.rect[1] + card.rect[3] * 0.5;

        h.runtime_mut().pointer_move(sx, sy);
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_down(sx, sy);
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_move(drop_win_x - 60.0, drop_win_y);
        h.pump_frames(1, 1.0 / 60.0);
        h.runtime_mut().pointer_move(drop_win_x + 4.0, drop_win_y + 4.0);
        h.pump_frames(2, 1.0 / 60.0);

        let mid_ui = h.store().get::<BlocklyUiState>("", "blk").expect("mid ui");
        assert!(
            matches!(
                &mid_ui.drag,
                Some(BlockDragState::FlyoutSpawn {
                    snap_candidate: Some(_),
                    ..
                })
            ),
            "expected live snap_candidate mid-drag over open next connection, got {:?}",
            mid_ui.drag
        );

        h.runtime_mut().pointer_up(drop_win_x + 4.0, drop_win_y + 4.0);
        h.pump_rendered_frames(2, 1.0 / 60.0);

        let after_ws = ctrl.workspace_snapshot().expect("after snap ws");
        let snapped = after_ws
            .blocks
            .values()
            .find(|b| b.kind == "procedures_callnoreturn")
            .expect("snapped call block");
        assert!(
            snapped.parent.is_some(),
            "dropped statement block must snap into parent connection, got parent=None"
        );
        assert_eq!(ctrl.active_category(), None);
    }

    #[test]
    fn flyout_click_to_insert_never_buried_both_demos_and_styles() {
        use antd_primitives::testing::RuneTestHarness;
        use antd_tokens::locale::AntLocale;
        use antd_tokens::theme::AntTheme;

        let configs = [
            ("blk", BlocklyPreset::SmartTempController, BlocklyRendererStyle::Zelos, true, 600.0_f32),
            ("blk-style", BlocklyPreset::InteractivePlayground, BlocklyRendererStyle::Geras, false, 420.0),
            ("blk-style", BlocklyPreset::InteractivePlayground, BlocklyRendererStyle::Thrasos, false, 420.0),
        ];

        for (key, preset, style, show_insp, height) in configs {
            for dark in [false, true] {
                let mut h = RuneTestHarness::new(
                    (),
                    move |_, cx| {
                        let base = if dark {
                            AntTheme::dark()
                        } else {
                            AntTheme::light()
                        };
                        let theme = base.with_viewport(1280.0);
                        let sub = cx.with_theme(theme);
                        let zh_cx = sub.with_locale(AntLocale::zh_cn());
                        col().w_full().padding(16.0).child(
                            BlocklyWorkspace::new(key)
                                .preset(preset)
                                .renderer_style(style)
                                .show_inspector(show_insp)
                                .height(height)
                                .build(&zh_cx),
                        )
                    },
                    (1280.0, 820.0),
                );
                h.pump_rendered_frames(3, 1.0 / 60.0);

                h.click_key(&format!("{key}-cat-functions"));
                h.pump_rendered_frames(2, 1.0 / 60.0);
                h.click_key(&format!("{key}-flyout-procedures_defnoreturn"));
                h.pump_rendered_frames(2, 1.0 / 60.0);
                h.click_key(&format!("{key}-flyout-procedures_defreturn"));
                h.pump_rendered_frames(2, 1.0 / 60.0);

                let els = h.elements();
                let flyout_el = els
                    .iter()
                    .find(|e| !e.exiting && e.key.as_deref() == Some(&format!("{key}-flyout")))
                    .expect("flyout");
                let canvas_el = els
                    .iter()
                    .find(|e| !e.exiting && e.key.as_deref() == Some(&format!("{key}-canvas")))
                    .expect("canvas");
                let flyout_right_local =
                    (flyout_el.rect[0] + flyout_el.rect[2]) - canvas_el.rect[0];

                let ui = h.store().get::<BlocklyUiState>("", key).expect("ui");
                let ws = ui.ws.as_ref().expect("ws");
                let lay = layout_workspace(ws, style, true, dark);

                for kind in ["procedures_defnoreturn", "procedures_defreturn"] {
                    let b = ws
                        .blocks
                        .values()
                        .find(|b| b.kind == kind)
                        .unwrap_or_else(|| panic!("missing clicked block `{kind}`"));
                    let m = lay.blocks.get(&b.id).expect("metrics");
                    let screen_left = ui.viewport.world_to_screen([m.x, m.y])[0];
                    assert!(
                        screen_left >= flyout_right_local + 20.0 - 0.5,
                        "{key} ({style:?}, dark={dark}) clicked `{kind}` left edge {screen_left:.1} buried behind flyout right {flyout_right_local:.1}"
                    );
                }
            }
        }
    }

    #[test]
    fn flyout_hardware_scrollbar_overflows_scrolls_without_zooming_canvas() {
        use antd_primitives::testing::RuneTestHarness;
        use antd_tokens::locale::AntLocale;
        use antd_tokens::theme::AntTheme;

        let mut h = RuneTestHarness::new(
            (),
            |_, cx| {
                let theme = AntTheme::light().with_viewport(1280.0);
                let sub = cx.with_theme(theme);
                let zh_cx = sub.with_locale(AntLocale::zh_cn());
                col().w_full().padding(16.0).child(
                    BlocklyWorkspace::new("blk")
                        .preset(BlocklyPreset::SmartTempController)
                        .height(600.0)
                        .build(&zh_cx),
                )
            },
            (1280.0, 820.0),
        );
        h.pump_rendered_frames(3, 1.0 / 60.0);

        let ctrl = BlocklyController::new(h.store(), "", "blk");
        h.click_key("blk-cat-hardware");
        h.pump_rendered_frames(3, 1.0 / 60.0);

        let zoom_before = ctrl.viewport().expect("vp before").zoom;
        let els = h.elements();
        let track = els
            .iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some("blk-flyout-sb-hardware/v-scrollbar"))
            .expect("hardware flyout v-scrollbar track must exist");
        let thumb = els
            .iter()
            .find(|e| {
                !e.exiting && e.key.as_deref() == Some("blk-flyout-sb-hardware/v-scrollbar-thumb")
            })
            .expect("hardware flyout v-scrollbar thumb must exist");
        assert!(track.rect[3] > 100.0, "track height invalid: {:?}", track.rect);
        assert!(
            thumb.rect[3] >= 20.0 && thumb.rect[3] < track.rect[3],
            "thumb height {:?} must indicate overflow within track {:?}",
            thumb.rect,
            track.rect
        );
        let sb = get_or_init_overlay_scrollbar_handles(&h.store(), "", "blk-flyout-sb-hardware");
        let pos0 = sb.scroll_pos(1);
        assert!(pos0.max[1] > 50.0, "hardware flyout must overflow vertically: {pos0:?}");
        let thumb_y0 = thumb.rect[1];

        // Wheel over the flyout card list scrolls flyout and MUST NOT alter canvas zoom.
        let flyout_vp = els
            .iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some("blk-flyout-scroll-hardware"))
            .expect("hardware flyout scroll viewport");
        let wx = flyout_vp.rect[0] + flyout_vp.rect[2] * 0.4;
        let wy = flyout_vp.rect[1] + flyout_vp.rect[3] * 0.5;
        for _ in 0..8 {
            h.runtime_mut().wheel(wx, wy, -120.0);
            h.pump_frames(2, 1.0 / 60.0);
        }
        let pos_after_wheel = sb.scroll_pos(1);
        assert!(
            pos_after_wheel.offset[1] > 100.0,
            "wheel over flyout must scroll content down, got {pos_after_wheel:?}"
        );
        assert!(
            (ctrl.viewport().expect("vp after wheel").zoom - zoom_before).abs() < 1e-4,
            "wheel over flyout must NOT zoom the canvas"
        );

        // Wheel over scrollbar track also scrolls flyout down to the bottom cards without zooming.
        let trx = track.rect[0] + track.rect[2] * 0.5;
        let try_pt = track.rect[1] + track.rect[3] * 0.5;
        for _ in 0..10 {
            h.runtime_mut().wheel(trx, try_pt, -120.0);
            h.pump_frames(2, 1.0 / 60.0);
        }
        h.pump_rendered_frames(2, 1.0 / 60.0);
        let pos_bot = sb.scroll_pos(1);
        assert!(
            (pos_bot.offset[1] - pos_bot.max[1]).abs() < 2.0,
            "wheel must reach bottom of hardware flyout: {pos_bot:?}"
        );
        assert!(
            (ctrl.viewport().expect("vp bottom").zoom - zoom_before).abs() < 1e-4,
            "wheel over scrollbar track must NOT zoom the canvas"
        );

        let els_bot = h.elements();
        let thumb_bot = els_bot
            .iter()
            .find(|e| {
                !e.exiting && e.key.as_deref() == Some("blk-flyout-sb-hardware/v-scrollbar-thumb")
            })
            .expect("thumb at bottom");
        assert!(
            thumb_bot.rect[1] > thumb_y0 + 40.0,
            "thumb must move downward when scrolled: start={thumb_y0:.1} end={:.1}",
            thumb_bot.rect[1]
        );
        for kind in ["hw_set_led", "hw_sleep_ms", "hw_send_telemetry"] {
            let card = els_bot
                .iter()
                .find(|e| !e.exiting && e.key.as_deref() == Some(&format!("blk-flyout-{kind}")))
                .unwrap_or_else(|| panic!("missing bottom hardware card `{kind}`"));
            assert!(
                card.visible[3] > 20.0,
                "bottom card `{kind}` must be visibly exposed at scroll bottom: rect={:?} vis={:?}",
                card.rect,
                card.visible
            );
        }
        assert!(
            h.next_wake().is_none(),
            "flyout scrollbar must settle at 0 FPS idle"
        );
    }
}

