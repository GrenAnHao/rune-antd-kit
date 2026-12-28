//! Native GPU node orchestration canvas ([`NodeGraph`] / [`FlowCanvas`]).

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

use antd_primitives::context::UiCtx;
use antd_primitives::core_icons;
use antd_primitives::icons::AntIcon;
use antd_primitives::primitives::{
    MenuRow, MenuRowPalette, PartModifiers, PopupDismiss, PopupFrame, PopupWidthMode, Slot,
    menu_divider, menu_group_header,
};
use antd_primitives::store::WidgetStore;
use antd_tokens::alpha_over;
use antd_tokens::locale::is_zh_cn_tag;
use antd_tokens::types::{Placement, hex};
use rune::{
    Anim, AnyPressHandler, Color, Cursor, Drag, DragHandler, El, HasPopup, LineCap, LiveRev,
    LoopSpec, MagnifyEvent, MagnifyHandler, Phase, PointerButton, PointerEvent, PointerHandler,
    Shape, StateAccess, StrokeStyle, TextEdit, TextStyle, Transition, Tx, TxHandler, WheelEvent,
    WheelHandler, canvas_with, canvas_with_live, col, el, row, text,
};

use super::chrome::{
    build_controls, build_minimap, build_node_resizer_handles, build_node_toolbar,
    compute_canvas_fit_insets, ensure_aa, paint_background, selected_nodes_screen_bbox,
};
use super::custom::{EdgeRendererFn, MinimapNodeColorFn, NodeRendererFn};
use super::custom_nodes::default_custom_node_renderers;
use super::edges::{
    EdgePathGeometry, hit_test_edges_points, insert_waypoint_index, paint_connection_line,
    paint_edge_into_shape_ex, resolve_document_edges,
};
use super::history::GraphHistory;
use super::inspector::build_inspector;
use super::interactions::{
    build_edge_label_capsules, build_edge_reconnect_handles, build_edge_waypoint_handles,
    build_handle_sockets, build_key_layer_handler, build_key_layer_up_handler,
    compute_edge_capsule_rects, delete_selection_from_doc,
};
use super::layout::{
    AlignmentGuide, GraphLayoutKind, apply_graph_layout_with_focus, find_non_overlapping_pos,
};
use super::model::{
    BackgroundVariant, ConnectionCandidate, ConnectionValidatorFn, EDGE_STROKE_WORLD, EdgeType,
    GraphDocument, GraphEdge, GraphNode, GraphPanel, GraphSelection, GraphViewport,
    HandlePosition, LayoutDirection, MarkerType, NodeGraphPreset, NodeKind, NodePort, NodeStatus,
    PanelPosition, PortDataType, PortDirection, clamp_viewport_pan,
    compute_fit_viewport_with_insets, graph_visible_ratio, rects_intersect, snap_to_grid,
};
use super::nodes::{NodeBuildOpts, build_node_card};
use super::presets::load_preset;
use super::quick_add::{
    ConnectEndFn, QuickAddItem, QuickAddMenuState, build_quick_add_menu, default_quick_add_items,
};
use super::search::build_search_overlay;
use super::trace::{TraceRunnerState, advance_trace_state, start_trace_state};
use crate::locale::DesktopLocale;

const ANIM_REGISTRY_KEY: &str = "__antd_node_graph_anim_registry";
pub(crate) const ACTIVE_GRAPH_KEY: &str = "__antd_node_graph_active";

/// Active drag state for creating or reconnecting an edge from a Handle or edge endpoint.
#[derive(Clone, Debug)]
pub(crate) struct ConnectionDragState {
    pub(crate) anchor_node: String,
    pub(crate) anchor_port: String,
    pub(crate) anchor_side: HandlePosition,
    pub(crate) anchor_dir: PortDirection,
    pub(crate) anchor_type: PortDataType,
    pub(crate) start_screen: [f32; 2],
    pub(crate) cursor_screen: [f32; 2],
    pub(crate) snapped_target: Option<(String, String, HandlePosition, [f32; 2], bool)>,
    pub(crate) reconnect_edge_id: Option<String>,
}

/// Preview candidate emitted when dragging a node close to a compatible port (`proximity_connect`).
#[derive(Clone, Debug)]
pub(crate) struct ProximityCandidate {
    pub(crate) from_node: String,
    pub(crate) from_port: String,
    pub(crate) to_node: String,
    pub(crate) to_port: String,
    pub(crate) data_type: PortDataType,
}

/// Inline rename editor target (`NodeTitle` or `EdgeLabel`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum InlineEditTarget {
    NodeTitle(String),
    EdgeLabel(String),
}

#[derive(Clone, Debug)]
pub(crate) struct InlineEditState {
    pub(crate) target: InlineEditTarget,
    pub(crate) draft: TextEdit,
}

/// Frozen transform captured at `<MiniMap />` drag start to prevent feedback amplification.
#[derive(Clone, Copy, Debug)]
pub(crate) struct MinimapDragState {
    pub(crate) orig_pan: (f32, f32),
    pub(crate) start_pan: (f32, f32),
    pub(crate) start_scale: f32,
    pub(crate) zoom: f32,
}

/// Active marquee box-selection rectangle in canvas-local screen coordinates.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SelectionBoxState {
    pub(crate) x0: f32,
    pub(crate) y0: f32,
    pub(crate) x1: f32,
    pub(crate) y1: f32,
    pub(crate) additive: bool,
}

impl SelectionBoxState {
    fn rect(self) -> [f32; 4] {
        let x = self.x0.min(self.x1);
        let y = self.y0.min(self.y1);
        [x, y, (self.x1 - self.x0).abs(), (self.y1 - self.y0).abs()]
    }
}

/// Precomputed screen-space geometry for a single rendered edge.
#[derive(Clone, Debug)]
pub(crate) struct EdgeGeomEntry {
    pub(crate) edge: GraphEdge,
    pub(crate) geom: EdgePathGeometry,
    pub(crate) color: Color,
    pub(crate) is_selected: bool,
    pub(crate) is_animated: bool,
    pub(crate) is_floating: bool,
    pub(crate) marker: MarkerType,
    pub(crate) p0: [f32; 2],
    pub(crate) p1: [f32; 2],
}

/// Per-instance UI state stored in `WidgetStore` (zero `thread_local!`).
#[derive(Clone, Debug)]
pub(crate) struct NodeGraphUiState {
    pub(crate) doc: Option<Rc<GraphDocument>>,
    pub(crate) last_doc: Option<Rc<GraphDocument>>,
    pub(crate) preset: NodeGraphPreset,
    pub(crate) last_prop_preset: NodeGraphPreset,
    pub(crate) last_prop_edge_type: EdgeType,
    pub(crate) last_is_zh: bool,
    pub(crate) viewport: GraphViewport,
    pub(crate) selection: GraphSelection,
    pub(crate) hovered_edge_id: Option<String>,
    pub(crate) edge_type: EdgeType,
    pub(crate) bg_variant: BackgroundVariant,
    pub(crate) animated_edges: bool,
    pub(crate) show_minimap: bool,
    pub(crate) locked: bool,
    pub(crate) selection_mode: bool,
    pub(crate) layout_dir: LayoutDirection,
    pub(crate) layout_kind: GraphLayoutKind,
    pub(crate) layout_menu_open: bool,
    pub(crate) history: GraphHistory,
    pub(crate) drag_start_doc: Option<Rc<GraphDocument>>,
    pub(crate) drag_start_positions: Vec<(String, f32, f32)>,
    pub(crate) drag_start_pan: Option<(f32, f32)>,
    pub(crate) active_guides: Vec<AlignmentGuide>,
    pub(crate) drop_target_group: Option<String>,
    pub(crate) proximity_candidate: Option<ProximityCandidate>,
    pub(crate) pan_start: Option<(f32, f32)>,
    pub(crate) space_pan_held: bool,
    pub(crate) node_space_panning: bool,
    pub(crate) middle_panning: bool,
    pub(crate) minimap_drag: Option<MinimapDragState>,
    pub(crate) selection_box: Option<SelectionBoxState>,
    pub(crate) connection_drag: Option<ConnectionDragState>,
    pub(crate) resize_start_doc: Option<Rc<GraphDocument>>,
    pub(crate) resize_start_rect: Option<[f32; 4]>,
    pub(crate) waypoint_start_doc: Option<Rc<GraphDocument>>,
    pub(crate) dragging_bend: bool,
    pub(crate) quick_add_menu: Option<QuickAddMenuState>,
    pub(crate) inline_edit: Option<InlineEditState>,
    pub(crate) search_open: bool,
    pub(crate) search_draft: TextEdit,
    pub(crate) search_active_idx: usize,
    pub(crate) inspector_input_focused: bool,
    pub(crate) insp_edit_session_key: Option<String>,
    pub(crate) insp_new_port_type: PortDataType,
    pub(crate) trace: TraceRunnerState,
    pub(crate) canvas_origin: (f32, f32),
    pub(crate) canvas_size: (f32, f32),
    pub(crate) root_width: f32,
    pub(crate) last_show_controls: bool,
    pub(crate) last_has_top_right_panel: bool,
    pub(crate) visible_node_count: usize,
    pub(crate) total_node_count: usize,
    pub(crate) next_node_seq: usize,
    pub(crate) saved_json_snapshot: Option<String>,
    pub(crate) json_status_toast: Option<String>,
}

impl NodeGraphUiState {
    pub(crate) fn clear_space_pan(&mut self) -> bool {
        let was_held = self.space_pan_held || self.node_space_panning;
        self.space_pan_held = false;
        self.node_space_panning = false;
        was_held
    }

    pub(crate) fn clear_transient_interaction(&mut self) {
        self.clear_space_pan();
        self.middle_panning = false;
        self.pan_start = None;
        self.minimap_drag = None;
        self.selection_box = None;
        self.connection_drag = None;
        self.layout_menu_open = false;
        self.drag_start_doc = None;
        self.drag_start_positions.clear();
        self.drag_start_pan = None;
        self.active_guides.clear();
        self.drop_target_group = None;
        self.proximity_candidate = None;
        self.resize_start_doc = None;
        self.resize_start_rect = None;
        self.waypoint_start_doc = None;
        self.dragging_bend = false;
    }
}

impl Default for NodeGraphUiState {
    fn default() -> Self {
        Self {
            doc: None,
            last_doc: None,
            preset: NodeGraphPreset::AiAgentWorkflow,
            last_prop_preset: NodeGraphPreset::AiAgentWorkflow,
            last_prop_edge_type: EdgeType::Bezier,
            last_is_zh: false,
            viewport: GraphViewport::default(),
            selection: GraphSelection::None,
            hovered_edge_id: None,
            edge_type: EdgeType::Bezier,
            bg_variant: BackgroundVariant::Dots,
            animated_edges: false,
            show_minimap: true,
            locked: false,
            selection_mode: false,
            layout_dir: LayoutDirection::LeftToRight,
            layout_kind: GraphLayoutKind::LayeredLR,
            layout_menu_open: false,
            history: GraphHistory::default(),
            drag_start_doc: None,
            drag_start_positions: Vec::new(),
            drag_start_pan: None,
            active_guides: Vec::new(),
            drop_target_group: None,
            proximity_candidate: None,
            pan_start: None,
            space_pan_held: false,
            node_space_panning: false,
            middle_panning: false,
            minimap_drag: None,
            selection_box: None,
            connection_drag: None,
            resize_start_doc: None,
            resize_start_rect: None,
            waypoint_start_doc: None,
            dragging_bend: false,
            quick_add_menu: None,
            inline_edit: None,
            search_open: false,
            search_draft: TextEdit::new(""),
            search_active_idx: 0,
            inspector_input_focused: false,
            insp_edit_session_key: None,
            insp_new_port_type: PortDataType::Json,
            trace: TraceRunnerState::default(),
            canvas_origin: (0.0, 0.0),
            canvas_size: (720.0, 460.0),
            root_width: 960.0,
            last_show_controls: true,
            last_has_top_right_panel: false,
            visible_node_count: 0,
            total_node_count: 0,
            next_node_seq: 1,
            saved_json_snapshot: None,
            json_status_toast: None,
        }
    }
}

#[derive(Clone)]
struct AnimHandle {
    scope: String,
    key: String,
    rev: LiveRev,
    dash_phase: Rc<Cell<f32>>,
    pulse_t: Rc<Cell<f32>>,
    active: Rc<Cell<bool>>,
    hovered_edge_id: Rc<RefCell<Option<String>>>,
}

#[derive(Clone, Default)]
struct AnimRegistry(Rc<RefCell<HashMap<String, AnimHandle>>>);

fn get_or_register_anim(store: &WidgetStore, scope: &str, key: &str) -> AnimHandle {
    let reg = store.get_or_insert_with("", ANIM_REGISTRY_KEY, AnimRegistry::default);
    let full_key = format!("{scope}::{key}");
    let mut map = reg.0.borrow_mut();
    map.entry(full_key)
        .or_insert_with(|| AnimHandle {
            scope: scope.to_owned(),
            key: key.to_owned(),
            rev: LiveRev::new(),
            dash_phase: Rc::new(Cell::new(0.0)),
            pulse_t: Rc::new(Cell::new(-1.0)),
            active: Rc::new(Cell::new(false)),
            hovered_edge_id: Rc::new(RefCell::new(None)),
        })
        .clone()
}

/// Active graph identifier for keyboard shortcut routing without stealing window focus.
#[derive(Clone, Debug, Default)]
pub(crate) struct ActiveGraphRef {
    pub(crate) scope: String,
    pub(crate) key: String,
}

/// Semantic sub-parts exposed by [`NodeGraph`] / [`FlowCanvas`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NodeGraphPart {
    Root,
    Toolbar,
    Canvas,
    Node,
    Inspector,
    Controls,
    MiniMap,
    NodeToolbar,
}

pub type GraphDocumentChangeFn = Rc<dyn Fn(StateAccess<'_>, GraphDocument, &mut Tx)>;
pub type GraphPresetChangeFn = Rc<dyn Fn(StateAccess<'_>, NodeGraphPreset, &mut Tx)>;
pub type GraphEdgeTypeChangeFn = Rc<dyn Fn(StateAccess<'_>, EdgeType, &mut Tx)>;
pub type GraphEscapeFn = Rc<dyn Fn(StateAccess<'_>, &mut Tx)>;

/// Alias for [`NodeGraph`] (`FlowCanvas::new`).
pub struct FlowCanvas;

impl FlowCanvas {
    #[allow(clippy::new_ret_no_self)]
    pub fn new(key: impl Into<String>) -> NodeGraph {
        NodeGraph::new(key)
    }
}

/// Visual node orchestration canvas strictly idling at `0 FPS` by default.
pub struct NodeGraph {
    key: String,
    document: Option<GraphDocument>,
    preset: NodeGraphPreset,
    edge_type: EdgeType,
    marker_type: MarkerType,
    background: BackgroundVariant,
    animated_edges: bool,
    show_presets: bool,
    show_inspector: bool,
    show_minimap: bool,
    show_controls: bool,
    show_trace_runner: bool,
    minimap_zoomable: bool,
    minimap_node_color: Option<MinimapNodeColorFn>,
    auto_pan_on_node_drag: bool,
    auto_pan_on_connect: bool,
    proximity_connect: bool,
    proximity_threshold: f32,
    quick_add_on_wire_drop: bool,
    quick_add_items: Option<Vec<QuickAddItem>>,
    only_render_visible_elements: bool,
    locked: bool,
    height: f32,
    node_renderers: HashMap<String, NodeRendererFn>,
    edge_renderers: HashMap<String, EdgeRendererFn>,
    is_valid_connection: Option<ConnectionValidatorFn>,
    on_connect_end: Option<ConnectEndFn>,
    panels: Vec<GraphPanel>,
    on_change: Option<GraphDocumentChangeFn>,
    on_preset_change: Option<GraphPresetChangeFn>,
    on_edge_type_change: Option<GraphEdgeTypeChangeFn>,
    on_escape: Option<GraphEscapeFn>,
    parts: PartModifiers<NodeGraphPart>,
}

impl NodeGraph {
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            document: None,
            preset: NodeGraphPreset::AiAgentWorkflow,
            edge_type: EdgeType::Bezier,
            marker_type: MarkerType::ArrowClosed,
            background: BackgroundVariant::Dots,
            animated_edges: false,
            show_presets: true,
            show_inspector: true,
            show_minimap: true,
            show_controls: true,
            show_trace_runner: true,
            minimap_zoomable: true,
            minimap_node_color: None,
            auto_pan_on_node_drag: true,
            auto_pan_on_connect: true,
            proximity_connect: false,
            proximity_threshold: 120.0,
            quick_add_on_wire_drop: true,
            quick_add_items: None,
            only_render_visible_elements: false,
            locked: false,
            height: 460.0,
            node_renderers: default_custom_node_renderers(),
            edge_renderers: HashMap::new(),
            is_valid_connection: None,
            on_connect_end: None,
            panels: Vec::new(),
            on_change: None,
            on_preset_change: None,
            on_edge_type_change: None,
            on_escape: None,
            parts: PartModifiers::new(),
        }
    }

    /// Clears transient held-key pan flags (`space_pan_held` / `node_space_panning`) across all
    /// mounted [`NodeGraph`] instances in `store` (e.g. on native `WindowEvent::Focused(false)`).
    pub fn clear_transient_input(store: &WidgetStore) {
        let Some(reg) = store.get::<AnimRegistry>("", ANIM_REGISTRY_KEY) else {
            return;
        };
        let handles: Vec<AnimHandle> = reg.0.borrow().values().cloned().collect();
        for handle in handles {
            let needs_clear = store
                .get::<NodeGraphUiState>(&handle.scope, &handle.key)
                .is_some_and(|u| u.space_pan_held || u.node_space_panning);
            if needs_clear {
                store.update(&handle.scope, &handle.key, NodeGraphUiState::default, |u| {
                    u.clear_space_pan();
                });
            }
        }
    }

    /// Drives animated dashed edge flow and active DAG trace waves for all mounted [`NodeGraph`]
    /// instances. Returns `false` and schedules zero wakes when idle (`0 FPS`).
    pub fn tick(store: &WidgetStore, now: f64, tx: &mut Tx) -> bool {
        let Some(reg) = store.get::<AnimRegistry>("", ANIM_REGISTRY_KEY) else {
            return false;
        };
        let handles: Vec<AnimHandle> = reg.0.borrow().values().cloned().collect();
        let mut any_active = false;
        let mut any_rebuild = false;
        for handle in handles {
            let mut trace_running = false;
            let mut wave_changed = false;
            if store
                .get::<NodeGraphUiState>(&handle.scope, &handle.key)
                .is_some_and(|u| u.trace.running)
            {
                store.update(&handle.scope, &handle.key, NodeGraphUiState::default, |u| {
                    let (changed, still) = advance_trace_state(&mut u.trace, now);
                    wave_changed = changed;
                    trace_running = still;
                });
            }
            if handle.active.get() || trace_running {
                any_active = true;
                let phase = ((now * 28.0).rem_euclid(11.0)) as f32;
                handle.dash_phase.set(phase);
                handle.pulse_t.set(((now * 0.65).rem_euclid(1.0)) as f32);
                handle.rev.bump();
            } else {
                handle.pulse_t.set(-1.0);
            }
            if wave_changed {
                any_rebuild = true;
                handle.rev.bump();
            }
        }
        if any_active {
            if !any_rebuild {
                tx.live_only();
            }
            tx.wake_after(Duration::from_millis(16));
        }
        any_active
    }

    pub fn document(mut self, doc: GraphDocument) -> Self {
        self.document = Some(doc);
        self
    }

    pub fn preset(mut self, preset: NodeGraphPreset) -> Self {
        self.preset = preset;
        self
    }

    pub fn edge_type(mut self, edge_type: EdgeType) -> Self {
        self.edge_type = edge_type;
        self
    }

    pub fn marker_type(mut self, marker_type: MarkerType) -> Self {
        self.marker_type = marker_type;
        self
    }

    pub fn background(mut self, background: BackgroundVariant) -> Self {
        self.background = background;
        self
    }

    pub fn animated_edges(mut self, animated: bool) -> Self {
        self.animated_edges = animated;
        self
    }

    pub fn show_presets(mut self, show: bool) -> Self {
        self.show_presets = show;
        self
    }

    pub fn show_inspector(mut self, show: bool) -> Self {
        self.show_inspector = show;
        self
    }

    pub fn show_minimap(mut self, show: bool) -> Self {
        self.show_minimap = show;
        self
    }

    pub fn show_controls(mut self, show: bool) -> Self {
        self.show_controls = show;
        self
    }

    pub fn show_trace_runner(mut self, show: bool) -> Self {
        self.show_trace_runner = show;
        self
    }

    pub fn minimap_zoomable(mut self, zoomable: bool) -> Self {
        self.minimap_zoomable = zoomable;
        self
    }

    pub fn minimap_node_color(
        mut self,
        f: impl Fn(&GraphNode, bool) -> Color + 'static,
    ) -> Self {
        self.minimap_node_color = Some(Rc::new(f));
        self
    }

    pub fn auto_pan_on_node_drag(mut self, enabled: bool) -> Self {
        self.auto_pan_on_node_drag = enabled;
        self
    }

    pub fn auto_pan_on_connect(mut self, enabled: bool) -> Self {
        self.auto_pan_on_connect = enabled;
        self
    }

    pub fn proximity_connect(mut self, enabled: bool) -> Self {
        self.proximity_connect = enabled;
        self
    }

    pub fn proximity_threshold(mut self, world_distance: f32) -> Self {
        self.proximity_threshold = world_distance.max(20.0);
        self
    }

    pub fn quick_add_on_wire_drop(mut self, enabled: bool) -> Self {
        self.quick_add_on_wire_drop = enabled;
        self
    }

    pub fn quick_add_items(mut self, items: Vec<QuickAddItem>) -> Self {
        self.quick_add_items = Some(items);
        self
    }

    pub fn only_render_visible_elements(mut self, enabled: bool) -> Self {
        self.only_render_visible_elements = enabled;
        self
    }

    pub fn locked(mut self, locked: bool) -> Self {
        self.locked = locked;
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(280.0);
        self
    }

    /// Registers a custom node body renderer matched by `GraphNode::node_type` (`nodeTypes`).
    pub fn with_node_renderer(
        mut self,
        node_type: impl Into<String>,
        renderer: NodeRendererFn,
    ) -> Self {
        self.node_renderers.insert(node_type.into(), renderer);
        self
    }

    /// Registers multiple custom node renderers at once.
    pub fn with_node_renderers(
        mut self,
        renderers: impl IntoIterator<Item = (String, NodeRendererFn)>,
    ) -> Self {
        self.node_renderers.extend(renderers);
        self
    }

    /// Registers a custom edge capsule/overlay renderer matched by `GraphEdge::edge_renderer_type`
    /// (`edgeTypes`).
    pub fn with_edge_renderer(
        mut self,
        edge_type_name: impl Into<String>,
        renderer: EdgeRendererFn,
    ) -> Self {
        self.edge_renderers.insert(edge_type_name.into(), renderer);
        self
    }

    pub fn is_valid_connection(
        mut self,
        validator: impl Fn(&GraphDocument, &ConnectionCandidate) -> bool + 'static,
    ) -> Self {
        self.is_valid_connection = Some(Rc::new(validator));
        self
    }

    pub fn on_connect_end(mut self, f: ConnectEndFn) -> Self {
        self.on_connect_end = Some(f);
        self
    }

    pub fn panel(mut self, position: PanelPosition, content: impl Into<Slot>) -> Self {
        self.panels.push(GraphPanel {
            position,
            content: content.into(),
        });
        self
    }

    pub fn on_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, GraphDocument, &mut Tx) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(move |sa, doc, tx| {
            f(sa.downcast::<S>(), doc, tx);
        }));
        self
    }

    pub fn on_preset_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, NodeGraphPreset, &mut Tx) + 'static,
    ) -> Self {
        self.on_preset_change = Some(Rc::new(move |sa, p, tx| {
            f(sa.downcast::<S>(), p, tx);
        }));
        self
    }

    /// Invoked whenever the canvas toolbar cycles `edge_type` or a preset switch changes it.
    pub fn on_edge_type_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, EdgeType, &mut Tx) + 'static,
    ) -> Self {
        self.on_edge_type_change = Some(Rc::new(move |sa, et, tx| {
            f(sa.downcast::<S>(), et, tx);
        }));
        self
    }

    /// Optional Escape callback invoked after dismissing transient editors, menus, drags, and
    /// Space-pan (used by immersive Focus Mode hosts).
    pub fn on_escape<S: 'static>(
        mut self,
        f: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> Self {
        self.on_escape = Some(Rc::new(move |sa, tx| {
            f(sa.downcast::<S>(), tx);
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<NodeGraphPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(mut self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
        let loc = &cx.locale_ext::<DesktopLocale>().node_graph;
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let is_ctrl = self.document.is_some();

        let _ = store.get_or_insert_with("", ACTIVE_GRAPH_KEY, || ActiveGraphRef {
            scope: scope.clone(),
            key: self.key.clone(),
        });

        let (default_preset, init_et, init_bg, init_anim, init_mm, init_locked, ch) = (
            self.preset,
            self.edge_type,
            self.background,
            self.animated_edges,
            self.show_minimap,
            self.locked,
            self.height,
        );
        let has_top_left_panel = self
            .panels
            .iter()
            .any(|p| p.position == PanelPosition::TopLeft);
        let has_top_right_panel = self
            .panels
            .iter()
            .any(|p| p.position == PanelPosition::TopRight);
        let show_controls = self.show_controls;

        let mut ui = store.get_or_insert_with(&scope, &self.key, || {
            let doc = Rc::new(load_preset(default_preset, is_zh));
            let eff_et = default_preset.recommended_edge_type().unwrap_or(init_et);
            let init_vp = initial_viewport_for_preset(
                default_preset,
                &doc,
                720.0,
                ch,
                show_controls,
                init_mm,
                has_top_right_panel,
                GraphViewport::default(),
            );
            NodeGraphUiState {
                doc: (!is_ctrl).then(|| Rc::clone(&doc)),
                last_doc: Some(doc),
                preset: default_preset,
                last_prop_preset: default_preset,
                last_prop_edge_type: init_et,
                last_is_zh: is_zh,
                viewport: init_vp,
                selection: GraphSelection::None,
                edge_type: eff_et,
                bg_variant: init_bg,
                animated_edges: init_anim,
                show_minimap: init_mm,
                locked: init_locked,
                canvas_size: (720.0, ch),
                last_show_controls: show_controls,
                last_has_top_right_panel: has_top_right_panel,
                ..NodeGraphUiState::default()
            }
        });

        let mut ui_dirty = false;
        if self.edge_type != ui.last_prop_edge_type {
            ui.edge_type = self.edge_type;
            ui.last_prop_edge_type = self.edge_type;
            ui_dirty = true;
        }
        if !is_ctrl && self.preset != ui.last_prop_preset {
            let next_doc = Rc::new(load_preset(self.preset, is_zh));
            let eff_et = self.preset.recommended_edge_type().unwrap_or(self.edge_type);
            let next_vp = initial_viewport_for_preset(
                self.preset,
                &next_doc,
                ui.canvas_size.0.max(320.0),
                ch,
                show_controls,
                ui.show_minimap,
                has_top_right_panel,
                ui.viewport,
            );
            ui.preset = self.preset;
            ui.last_prop_preset = self.preset;
            ui.last_is_zh = is_zh;
            ui.edge_type = eff_et;
            ui.doc = Some(Rc::clone(&next_doc));
            ui.last_doc = Some(next_doc);
            ui.viewport = next_vp;
            ui.selection = GraphSelection::None;
            ui.trace = TraceRunnerState::default();
            ui.quick_add_menu = None;
            ui.inline_edit = None;
            ui.hovered_edge_id = None;
            ui.clear_transient_interaction();
            ui_dirty = true;
        } else if !is_ctrl && ui.last_is_zh != is_zh && !ui.history.can_undo() {
            let next_doc = Rc::new(load_preset(ui.preset, is_zh));
            ui.selection = ui.selection.retain_existing(&next_doc);
            ui.doc = Some(Rc::clone(&next_doc));
            ui.last_doc = Some(next_doc);
            ui.last_is_zh = is_zh;
            ui_dirty = true;
        }
        if cx.window_chrome().is_some_and(|wc| !wc.focused)
            && (ui.space_pan_held || ui.node_space_panning)
        {
            ui.clear_space_pan();
            ui_dirty = true;
        }
        if ui_dirty {
            let snapshot = ui.clone();
            store.set(&scope, &self.key, snapshot);
        }

        let doc: Rc<GraphDocument> = self
            .document
            .take()
            .map(Rc::new)
            .unwrap_or_else(|| {
                ui.doc
                    .clone()
                    .unwrap_or_else(|| Rc::new(load_preset(ui.preset, is_zh)))
            });
        if is_ctrl
            && ui.last_doc.as_ref().is_some_and(|prev| prev.name != doc.name)
        {
            ui.clear_space_pan();
            ui.layout_menu_open = false;
            ui.selection = GraphSelection::None;
            let snapshot = ui.clone();
            store.set(&scope, &self.key, snapshot);
        }
        let vp = ui.viewport;
        let selection = ui.selection.clone();
        let locked = ui.locked;
        let default_edge_type = ui.edge_type;
        let bg_variant = ui.bg_variant;
        let trace_running = ui.trace.running;
        let anim_edges_on =
            (ui.animated_edges || doc.edges.iter().any(|e| e.animated)) && theme.motion;
        let anim_active = (anim_edges_on || trace_running) && theme.motion;
        let effective_virtualize =
            self.only_render_visible_elements || (!is_ctrl && ui.preset.auto_virtualize());

        let anim_handle = get_or_register_anim(&store, &scope, &self.key);
        // Keep `handle.active` strictly tracking continuous edge animation (NOT trace runner), so
        // `NodeGraph::tick` stops on the exact frame the final trace wave completes.
        anim_handle.active.set(anim_edges_on);
        let hovered_edge_id = ui
            .hovered_edge_id
            .clone()
            .or_else(|| anim_handle.hovered_edge_id.borrow().clone());

        let cw = ui.canvas_size.0.max(320.0);
        let vis_screen = [-160.0, -160.0, cw + 320.0, ch + 320.0];
        let node_map: HashMap<&str, &GraphNode> = doc
            .nodes
            .iter()
            .map(|n| (n.id.as_str(), n))
            .collect();
        let mut collapsed_ancestor: HashMap<&str, &str> = HashMap::new();
        let mut hidden_nodes: HashSet<&str> = HashSet::new();
        for n in &doc.nodes {
            if n.hidden {
                hidden_nodes.insert(n.id.as_str());
            }
            let mut cur = n.parent_id.as_deref();
            let mut top_collapsed: Option<&str> = None;
            let mut steps = 0usize;
            while let Some(pid) = cur {
                if steps >= doc.nodes.len() {
                    break;
                }
                steps += 1;
                let Some(parent) = node_map.get(pid).copied() else {
                    break;
                };
                if parent.hidden {
                    hidden_nodes.insert(n.id.as_str());
                }
                if parent.collapsed {
                    hidden_nodes.insert(n.id.as_str());
                    top_collapsed = Some(parent.id.as_str());
                }
                cur = parent.parent_id.as_deref();
            }
            if let Some(cid) = top_collapsed {
                collapsed_ancestor.insert(n.id.as_str(), cid);
            }
        }

        let mut total_node_count = 0usize;
        let mut visible_node_count = 0usize;
        let mut visible_node_ids: HashSet<String> = HashSet::new();
        for n in &doc.nodes {
            if hidden_nodes.contains(n.id.as_str()) {
                continue;
            }
            total_node_count += 1;
            let [nx, ny, nw, nh] = n.rect_world();
            let p0 = vp.world_to_screen([nx, ny]);
            let p1 = vp.world_to_screen([nx + nw, ny + nh]);
            let srect = [p0[0], p0[1], p1[0] - p0[0], p1[1] - p0[1]];
            let is_vis = !effective_virtualize
                || selection.contains_node(&n.id)
                || ui.drag_start_positions.iter().any(|(id, _, _)| id == &n.id)
                || rects_intersect(srect, vis_screen);
            if is_vis {
                visible_node_count += 1;
                visible_node_ids.insert(n.id.clone());
            }
        }

        store.update(&scope, &self.key, NodeGraphUiState::default, |u| {
            u.last_doc = Some(Rc::clone(&doc));
            u.last_show_controls = show_controls;
            u.last_has_top_right_panel = has_top_right_panel;
            u.visible_node_count = visible_node_count;
            u.total_node_count = total_node_count;
        });

        let panel_bg = Color {
            a: 1.0,
            ..alpha_over(
                if theme.dark {
                    theme.color_bg_elevated
                } else {
                    theme.color_bg_container
                },
                if theme.dark { hex(0x141414) } else { Color::WHITE },
            )
        };
        let canvas_bg = if theme.dark {
            hex(0x0E1319)
        } else {
            hex(0xF5F7FA)
        };
        let rec = Color {
            a: 1.0,
            ..alpha_over(theme.color_fill_tertiary, panel_bg)
        };

        let mark_active = {
            let (st, sc, k) = (store.clone(), scope.clone(), self.key.clone());
            move || {
                st.set(
                    "",
                    ACTIVE_GRAPH_KEY,
                    ActiveGraphRef {
                        scope: sc.clone(),
                        key: k.clone(),
                    },
                );
            }
        };

        let toolbar = self.build_toolbar(
            cx,
            loc,
            is_zh,
            rec,
            &ui,
            &doc,
            &selection,
            anim_active,
            trace_running,
            &anim_handle,
            has_top_right_panel,
            is_ctrl,
            &store,
            &scope,
            &mark_active,
        );

        let dark = theme.dark;
        let bg_layer = canvas_with(move |box_sz, _| paint_background(bg_variant, box_sz, vp, dark))
            .key(format!("{}/bg-layer", self.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert();

        let edge_geoms: Rc<Vec<EdgeGeomEntry>> = Rc::new(self.collect_edge_geoms(
            &doc,
            vp,
            &selection,
            default_edge_type,
            ui.animated_edges,
            &ui.trace,
            effective_virtualize,
            vis_screen,
            theme,
        ));
        let capsule_rects =
            compute_edge_capsule_rects(cw, ch, &doc, vp, &edge_geoms, locked);
        let edge_hit_pts: Rc<Vec<(String, Vec<[f32; 2]>)>> = Rc::new(
            edge_geoms
                .iter()
                .map(|e| (e.edge.id.clone(), e.geom.points.clone()))
                .collect(),
        );
        let sel_nodes = selection.selected_nodes();
        let mut elevated_ids: HashSet<String> = doc
            .descendant_node_ids(&sel_nodes)
            .into_iter()
            .collect();
        for (did, _, _) in &ui.drag_start_positions {
            elevated_ids.insert(did.clone());
        }
        let snap_target_node: Option<String> = ui
            .connection_drag
            .as_ref()
            .and_then(|cd| cd.snapped_target.as_ref().map(|t| t.0.clone()));
        let reconnect_edge_id: Option<String> = ui
            .connection_drag
            .as_ref()
            .and_then(|cd| cd.reconnect_edge_id.clone());

        let edges_bg_layer = self.build_edges_layer(
            &doc,
            &edge_geoms,
            false,
            reconnect_edge_id.as_deref(),
            &ui,
            &anim_handle,
            vp,
            effective_virtualize,
            vis_screen,
            theme,
        );
        let edges_fg_layer = self.build_edges_layer(
            &doc,
            &edge_geoms,
            true,
            reconnect_edge_id.as_deref(),
            &ui,
            &anim_handle,
            vp,
            effective_virtualize,
            vis_screen,
            theme,
        );
        let overlay_layer = self.build_overlay_layer(&doc, &ui, vp, theme);
        let canvas_drag = self.build_canvas_drag(
            &doc,
            Rc::clone(&edge_geoms),
            edge_hit_pts.clone(),
            locked,
            is_ctrl,
            &store,
            &scope,
            &mark_active,
        );

        let (st_wh, sc_wh, k_wh, doc_wh) = (
            store.clone(),
            scope.clone(),
            self.key.clone(),
            Rc::clone(&doc),
        );
        let canvas_wheel = WheelHandler::from_erased(move |_, ev: WheelEvent, tx| {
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
                st_wh.update(&sc_wh, &k_wh, NodeGraphUiState::default, |u| {
                    let zoomed = u
                        .viewport
                        .zoom_at_screen_point([ev.x, ev.y], u.viewport.zoom * factor);
                    u.viewport = clamp_viewport_pan(&doc_wh, u.canvas_size.0, u.canvas_size.1, zoomed);
                });
                tx.instant();
                return true;
            }
            if ev.dx.is_finite() && ev.dx.abs() > 1e-4 {
                st_wh.update(&sc_wh, &k_wh, NodeGraphUiState::default, |u| {
                    let panned = GraphViewport {
                        pan_x: u.viewport.pan_x + ev.dx,
                        ..u.viewport
                    };
                    u.viewport = clamp_viewport_pan(&doc_wh, u.canvas_size.0, u.canvas_size.1, panned);
                });
                tx.instant();
                return true;
            }
            false
        });

        let (st_mg, sc_mg, k_mg, doc_mg) = (
            store.clone(),
            scope.clone(),
            self.key.clone(),
            Rc::clone(&doc),
        );
        let canvas_magnify = MagnifyHandler::from_erased(move |_, ev: MagnifyEvent, tx| {
            if !ev.delta.is_finite() || ev.delta.abs() < 1e-4 {
                return false;
            }
            let factor = (1.0 + ev.delta).clamp(0.5, 2.0);
            st_mg.update(&sc_mg, &k_mg, NodeGraphUiState::default, |u| {
                let zoomed = u
                    .viewport
                    .zoom_at_screen_point([ev.x, ev.y], u.viewport.zoom * factor);
                u.viewport = clamp_viewport_pan(&doc_mg, u.canvas_size.0, u.canvas_size.1, zoomed);
            });
            tx.instant();
            true
        });

        // P0 hover-capsule sync: update both AnimHandle and NodeGraphUiState so hovering an edge
        // lifts its capsule into Layer 8 above `edges_fg_layer` in 1 instant 0-FPS frame.
        let hover_cell_move = anim_handle.hovered_edge_id.clone();
        let hover_rev_move = anim_handle.rev.clone();
        let hit_pts_move = edge_hit_pts;
        let hit_pills_move: Vec<(String, [f32; 4])> = edge_geoms
            .iter()
            .zip(&capsule_rects)
            .map(|(e, &r)| (e.edge.id.clone(), r))
            .collect();
        let (st_hm, sc_hm, k_hm) = (store.clone(), scope.clone(), self.key.clone());
        let std_node_rects: Vec<[f32; 4]> = doc
            .nodes
            .iter()
            .filter(|n| !n.is_group() && visible_node_ids.contains(&n.id))
            .map(|n| {
                let [nx, ny, nw, nh] = n.rect_world();
                let p0 = vp.world_to_screen([nx, ny]);
                let p1 = vp.world_to_screen([nx + nw, ny + nh]);
                [p0[0], p0[1], p1[0] - p0[0], p1[1] - p0[1]]
            })
            .collect();
        let canvas_pointer_move = PointerHandler::from_erased(move |_, ev: PointerEvent, tx| {
            let over_std_node = std_node_rects.iter().any(|r| {
                ev.x >= r[0] && ev.x <= r[0] + r[2] && ev.y >= r[1] && ev.y <= r[1] + r[3]
            });
            let hit = if over_std_node {
                None
            } else {
                hit_pills_move
                    .iter()
                    .find(|(_, r)| {
                        ev.x >= r[0]
                            && ev.x <= r[0] + r[2]
                            && ev.y >= r[1]
                            && ev.y <= r[1] + r[3]
                    })
                    .map(|(id, _)| id.clone())
                    .or_else(|| {
                        let refs: Vec<(&str, &[[f32; 2]])> = hit_pts_move
                            .iter()
                            .map(|(id, pts)| (id.as_str(), pts.as_slice()))
                            .collect();
                        hit_test_edges_points([ev.x, ev.y], &refs, (10.0 * vp.zoom).clamp(8.0, 20.0))
                    })
            };
            let mut changed = false;
            {
                let mut cur = hover_cell_move.borrow_mut();
                if *cur != hit {
                    *cur = hit.clone();
                    changed = true;
                }
            }
            if changed {
                st_hm.update(&sc_hm, &k_hm, NodeGraphUiState::default, |u| {
                    u.hovered_edge_id = hit;
                });
                hover_rev_move.bump();
                tx.instant();
            } else {
                tx.live_only();
            }
        });

        let hover_cell_leave = anim_handle.hovered_edge_id.clone();
        let hover_rev_leave = anim_handle.rev.clone();
        let (st_hl, sc_hl, k_hl) = (store.clone(), scope.clone(), self.key.clone());

        let (st_lay, sc_lay, k_lay, doc_lay) = (
            store.clone(),
            scope.clone(),
            self.key.clone(),
            Rc::clone(&doc),
        );
        let init_mm_lay = ui.show_minimap;
        let mut canvas = el()
            .key(format!("{}/canvas", self.key))
            .grow(1.0)
            .min_w(280.0)
            .h(ch)
            .fill(canvas_bg)
            .clip_soft(0.0)
            .instant_changes()
            .cursor(if ui.space_pan_held {
                Cursor::Grab
            } else if ui.selection_mode {
                Cursor::Crosshair
            } else {
                Cursor::Grab
            })
            .pointer_buttons([PointerButton::Middle])
            .on_layout_any(move |rect, tx| {
                if rect[2] > 60.0 {
                    let mut size_changed = false;
                    st_lay.update(&sc_lay, &k_lay, NodeGraphUiState::default, |u| {
                        u.canvas_origin = (rect[0], rect[1]);
                        let first =
                            (u.canvas_size.0 - 720.0).abs() < 0.5 && (rect[2] - 720.0).abs() > 8.0;
                        if (u.canvas_size.0 - rect[2]).abs() > 2.0
                            || (u.canvas_size.1 - rect[3]).abs() > 2.0
                        {
                            size_changed = true;
                            u.canvas_size = (rect[2], rect[3]);
                            if first {
                                u.viewport = initial_viewport_for_preset(
                                    u.preset,
                                    &doc_lay,
                                    rect[2],
                                    rect[3],
                                    show_controls,
                                    init_mm_lay,
                                    has_top_right_panel,
                                    u.viewport,
                                );
                            }
                        }
                    });
                    if size_changed {
                        tx.instant();
                    } else {
                        tx.live_only();
                    }
                }
            })
            .on_wheel_handler(canvas_wheel)
            .on_magnify_handler(canvas_magnify)
            .on_pointer_move_local_handler(canvas_pointer_move)
            .on_hover_change_any(move |hovered: bool, tx| {
                if !hovered {
                    let cleared = hover_cell_leave.borrow_mut().take().is_some();
                    if cleared {
                        st_hl.update(&sc_hl, &k_hl, NodeGraphUiState::default, |u| {
                            u.hovered_edge_id = None;
                        });
                        hover_rev_leave.bump();
                        tx.instant();
                    }
                }
            })
            .on_drag_handler(canvas_drag)
            .child(bg_layer);
        if ui.space_pan_held {
            let (st_sp, sc_sp, k_sp) = (store.clone(), scope.clone(), self.key.clone());
            canvas = canvas.on_any_press_handler(AnyPressHandler::from_erased(move |_, _btn, ev, tx| {
                let in_canvas = ev.x >= 0.0 && ev.y >= 0.0 && ev.x <= ev.w && ev.y <= ev.h;
                if !in_canvas {
                    let mut cleared = false;
                    st_sp.update(&sc_sp, &k_sp, NodeGraphUiState::default, |u| {
                        cleared = u.clear_space_pan();
                    });
                    if !cleared {
                        tx.live_only();
                    }
                } else {
                    tx.live_only();
                }
            }));
        }

        let node_opts = NodeBuildOpts {
            graph_key: &self.key,
            cx,
            panel_bg,
            canvas_bg,
            doc: &doc,
            vp,
            selection: &selection,
            locked,
            is_ctrl,
            auto_pan_on_node_drag: self.auto_pan_on_node_drag,
            proximity_connect: self.proximity_connect,
            proximity_threshold: self.proximity_threshold,
            drop_target_group: ui.drop_target_group.as_deref(),
            space_pan_held: ui.space_pan_held,
            inline_edit: ui.inline_edit.as_ref(),
            trace_status_overrides: &ui.trace.status_overrides,
            node_renderers: &self.node_renderers,
            is_valid_connection: self.is_valid_connection.as_ref(),
            on_change: self.on_change.clone(),
            store: &store,
            scope: &scope,
            parts: &self.parts,
            collapsed_badge_label: &loc.collapsed_badge,
        };

        let group_depth = |n: &GraphNode| -> usize {
            let mut d = 0usize;
            let mut cur = n.parent_id.as_deref();
            let mut seen = HashSet::new();
            while let Some(pid) = cur {
                if !seen.insert(pid) {
                    break;
                }
                d += 1;
                cur = node_map.get(pid).and_then(|x| x.parent_id.as_deref());
            }
            d
        };

        // Z-order stack (Sprint 15b + Sprint 18 P0 hovered capsule elevation):
        // 1. bg_layer (background grid + canvas pan/marquee base)
        // 2. Group containers sorted by (nesting_depth ASC, elevated ASC, z_index_override ASC)
        let mut group_nodes: Vec<&GraphNode> = doc
            .nodes
            .iter()
            .filter(|n| n.is_group() && visible_node_ids.contains(&n.id))
            .collect();
        group_nodes.sort_by_key(|n| {
            (
                group_depth(n),
                elevated_ids.contains(&n.id),
                n.z_index_override.unwrap_or(0),
            )
        });
        for node in group_nodes {
            canvas = canvas.child(build_node_card(&node_opts, node, &mark_active));
        }

        // 3. Unselected, non-hovered edges
        canvas = canvas.child(edges_bg_layer);
        // 4. Unselected, non-hovered edge label capsules (`!is_selected && !is_hovered`)
        for cap in build_edge_label_capsules(
            &self.key, cx, rec, &doc, vp, &edge_geoms, &capsule_rects,
            hovered_edge_id.as_deref(), default_edge_type, locked, is_ctrl,
            ui.inline_edit.as_ref(), &self.edge_renderers, effective_virtualize,
            vis_screen, self.on_change.as_ref(), &store, &scope, &mark_active, false,
        ) {
            canvas = canvas.child(cap);
        }

        // 5. Unselected non-group nodes (sorted by z_index_override) + unselected handles
        let mut bg_std_nodes: Vec<&GraphNode> = doc
            .nodes
            .iter()
            .filter(|n| !n.is_group() && visible_node_ids.contains(&n.id) && !elevated_ids.contains(&n.id))
            .collect();
        bg_std_nodes.sort_by_key(|n| n.z_index_override.unwrap_or(0));
        for node in bg_std_nodes {
            canvas = canvas.child(build_node_card(&node_opts, node, &mark_active));
        }
        for h_el in build_handle_sockets(
            &self.key, theme, panel_bg, &doc, vp, ui.connection_drag.as_ref(), locked, is_ctrl,
            self.auto_pan_on_connect, self.quick_add_on_wire_drop,
            default_edge_type == EdgeType::Floating,
            self.is_valid_connection.as_ref(), self.on_change.as_ref(),
            self.on_connect_end.as_ref(), &store, &scope, &mark_active,
            |nid| {
                visible_node_ids.contains(nid)
                    && !elevated_ids.contains(nid)
                    && snap_target_node.as_deref() != Some(nid)
            },
        ) {
            canvas = canvas.child(h_el);
        }

        // 6. Selected / hovered edges + multi-select dashed `.nodesselection-rect`
        canvas = canvas.child(edges_fg_layer);

        // 7a. Elevated non-group nodes (selected / dragged / child of selected Group)
        let mut fg_std_nodes: Vec<&GraphNode> = doc
            .nodes
            .iter()
            .filter(|n| !n.is_group() && visible_node_ids.contains(&n.id) && elevated_ids.contains(&n.id))
            .collect();
        fg_std_nodes.sort_by_key(|n| n.z_index_override.unwrap_or(0));
        for node in fg_std_nodes {
            canvas = canvas.child(build_node_card(&node_opts, node, &mark_active));
        }
        // 7b. NodeResizer corner handles (strictly BELOW elevated port Handles so ports always win!)
        if !locked
            && let Some(nid) = selection.single_node()
            && !hidden_nodes.contains(nid)
        {
            for h_el in build_node_resizer_handles(
                &self.key, theme, &doc, nid, vp, is_ctrl, self.on_change.clone(), store.clone(), scope.clone(),
            ) {
                canvas = canvas.child(h_el);
            }
        }
        // 7c. Elevated / snap-target port Handles (strictly ABOVE NodeResizer in paint & hit-test)
        for h_el in build_handle_sockets(
            &self.key, theme, panel_bg, &doc, vp, ui.connection_drag.as_ref(), locked, is_ctrl,
            self.auto_pan_on_connect, self.quick_add_on_wire_drop,
            default_edge_type == EdgeType::Floating,
            self.is_valid_connection.as_ref(), self.on_change.as_ref(),
            self.on_connect_end.as_ref(), &store, &scope, &mark_active,
            |nid| {
                visible_node_ids.contains(nid)
                    && (elevated_ids.contains(nid) || snap_target_node.as_deref() == Some(nid))
            },
        ) {
            canvas = canvas.child(h_el);
        }

        // 8. Selected OR hovered edge label capsules (above `edges_fg_layer`!)
        for cap in build_edge_label_capsules(
            &self.key, cx, rec, &doc, vp, &edge_geoms, &capsule_rects,
            hovered_edge_id.as_deref(), default_edge_type, locked, is_ctrl,
            ui.inline_edit.as_ref(), &self.edge_renderers, effective_virtualize,
            vis_screen, self.on_change.as_ref(), &store, &scope, &mark_active, true,
        ) {
            canvas = canvas.child(cap);
        }

        // 9. Edge reconnect handles, waypoint handles, NodeToolbar
        for r_el in build_edge_reconnect_handles(
            &self.key, &doc, &edge_geoms, &selection, vp, locked, is_ctrl,
            self.is_valid_connection.as_ref(), self.on_change.as_ref(), &store, &scope,
        ) {
            canvas = canvas.child(r_el);
        }
        for wp_el in build_edge_waypoint_handles(
            &self.key, &doc, &edge_geoms, &selection, vp, locked, is_ctrl,
            ui.dragging_bend, self.on_change.as_ref(), &store, &scope,
        ) {
            canvas = canvas.child(wp_el);
        }
        if !locked
            && !sel_nodes.is_empty()
            && ui.drag_start_doc.is_none()
            && let Some(bbox) = selected_nodes_screen_bbox(&doc, &sel_nodes, vp)
            && bbox[0] + bbox[2] > 0.0
            && bbox[0] < cw
            && bbox[1] + bbox[3] > 0.0
            && bbox[1] < ch
        {
            canvas = canvas.child(build_node_toolbar(
                &self.key, theme, loc, panel_bg, &doc, &sel_nodes, bbox, vp, cw, ch, is_ctrl,
                self.on_change.clone(), store.clone(), scope.clone(), &self.parts,
            ));
        }

        // 10. ConnectionLine, alignment guides, proximity preview, SelectionBox
        canvas = canvas.child(overlay_layer);
        if self.show_controls {
            canvas = canvas.child(build_controls(
                &self.key, cx, loc, panel_bg, &doc, ch, locked, ui.layout_dir, ui.show_minimap,
                has_top_right_panel, is_ctrl, self.on_change.clone(), store.clone(), scope.clone(),
                &self.parts,
            ));
        }
        if ui.show_minimap {
            canvas = canvas.child(build_minimap(
                &self.key, theme, panel_bg, &doc, vp, &selection, ui.canvas_size,
                self.minimap_zoomable, self.minimap_node_color.as_ref(),
                store.clone(), scope.clone(), &self.parts,
            ));
        }
        for (pi, panel) in self.panels.iter().enumerate() {
            let (l, t, r, b) = match panel.position {
                PanelPosition::TopLeft => (Some(12.0), Some(12.0), None, None),
                PanelPosition::TopRight => (None, Some(12.0), Some(12.0), None),
                PanelPosition::BottomLeft => (Some(if self.show_controls { 52.0 } else { 12.0 }), None, None, Some(12.0)),
                PanelPosition::BottomRight => (None, None, Some(if ui.show_minimap { 178.0 } else { 12.0 }), Some(12.0)),
            };
            canvas = canvas.child(el().key(format!("{}/panel-{pi}", self.key)).pin(l, t, r, b).child(
                panel.content.render_styled(cx, theme.font_sm(), ensure_aa(theme.color_text, panel_bg, dark)),
            ));
        }

        if effective_virtualize {
            let stats_bg = Color {
                a: 1.0,
                ..alpha_over(panel_bg.alpha(0.92), canvas_bg)
            };
            let stats_fg = ensure_aa(theme.color_text, stats_bg, dark);
            let top_off = if has_top_left_panel { 44.0 } else { 12.0 };
            canvas = canvas.child(
                row()
                    .key(format!("{}/viewport-stats-chip", self.key))
                    .transition(Transition::none())
                    .frame_motion(Anim::INSTANT)
                    .pin(Some(12.0), Some(top_off), None, None)
                    .h(22.0)
                    .px(8.0)
                    .gap(5.0)
                    .radius(11.0)
                    .fill(stats_bg)
                    .border(1.0, theme.color_border)
                    .center_y()
                    .inert()
                    .child(
                        el().size(6.0, 6.0)
                            .radius(3.0)
                            .fill(theme.primary.base)
                            .shrink_by(0.0),
                    )
                    .child(
                        text(format!(
                            "{} {} / {}",
                            loc.viewport_rendered_label, visible_node_count, total_node_count
                        ))
                        .transition(Transition::none())
                        .frame_motion(Anim::INSTANT)
                        .font(theme.font_tabular(10.5).lh(12.0))
                        .color(stats_fg),
                    ),
            );
        }

        let show_center_chip = if effective_virtualize {
            visible_node_count == 0 && total_node_count > 0
        } else {
            graph_visible_ratio(&doc, cw, ch, vp) < 0.25
        };
        if show_center_chip {
            let (st_cv, sc_cv, k_cv, doc_cv) = (
                store.clone(),
                scope.clone(),
                self.key.clone(),
                Rc::clone(&doc),
            );
            let show_mm_cv = ui.show_minimap;
            let cv_lbl = loc.center_view.clone();
            canvas = canvas.child(
                el().key(format!("{}/center-view-chip", self.key))
                    .role("button")
                    .label(cv_lbl.clone())
                    .pin(Some((cw * 0.5 - 64.0).max(12.0)), None, None, Some(16.0))
                    .h(28.0)
                    .px(12.0)
                    .radius(14.0)
                    .fill(theme.primary.base)
                    .cursor(Cursor::Pointer)
                    .focusable(true)
                    .keyboard_focus_only()
                    .press_on_return()
                    .center()
                    .on_press(TxHandler::from_erased(move |_, tx| {
                        st_cv.update(&sc_cv, &k_cv, NodeGraphUiState::default, |u| {
                            let insets = compute_canvas_fit_insets(
                                u.canvas_size.0,
                                ch,
                                show_controls,
                                show_mm_cv,
                                has_top_right_panel,
                            );
                            u.viewport = compute_fit_viewport_with_insets(
                                &doc_cv,
                                u.canvas_size.0,
                                ch,
                                u.viewport,
                                &insets,
                            );
                        });
                        tx.instant();
                    }))
                    .child(
                        text(cv_lbl)
                            .font(TextStyle::new(11.5, 600.0).lh(14.0))
                            .color(Color::WHITE),
                    ),
            );
        }

        // Wire-drop Quick-Add menu (1.0x)
        if let Some(menu) = &ui.quick_add_menu {
            let items = self
                .quick_add_items
                .clone()
                .unwrap_or_else(|| default_quick_add_items(is_zh));
            canvas = canvas.child(build_quick_add_menu(
                &self.key, theme, loc, panel_bg, cw, ch, &doc, vp, menu, &items, is_ctrl,
                self.on_change.as_ref(), &store, &scope,
            ));
        }

        // Ctrl+F Search Overlay (1.0x)
        if ui.search_open {
            canvas = canvas.child(build_search_overlay(
                &self.key, cx, loc, panel_bg, cw, &doc, &ui.search_draft, ui.search_active_idx,
                &store, &scope,
            ));
        }

        let canvas = self.parts.apply_part(NodeGraphPart::Canvas, canvas, theme);
        let mut body_row = row().w_full().min_w(0.0).child(canvas);
        if self.show_inspector {
            body_row = body_row.child(build_inspector(
                &self.key, cx, loc, panel_bg, rec, ch, &doc, &selection, default_edge_type,
                locked, effective_virtualize, visible_node_count, total_node_count,
                ui.insp_new_port_type, ui.saved_json_snapshot.as_deref(),
                ui.json_status_toast.as_deref(), is_ctrl, self.on_change.clone(),
                store.clone(), scope.clone(), &self.parts,
            ));
        }

        let (st_rw, sc_rw, k_rw) = (store.clone(), scope.clone(), self.key.clone());
        let (st_wf, sc_wf, k_wf) = (store.clone(), scope.clone(), self.key.clone());
        let (st_fw, sc_fw, k_fw) = (store.clone(), scope.clone(), self.key.clone());
        cx.register_window_focus_handler(move |_, focused, _| {
            if focused {
                return false;
            }
            let mut cleared = false;
            st_wf.update(&sc_wf, &k_wf, NodeGraphUiState::default, |u| {
                cleared = u.clear_space_pan();
            });
            cleared
        });
        let key_layer = build_key_layer_handler(
            store.clone(),
            scope.clone(),
            self.key.clone(),
            doc,
            is_ctrl,
            self.on_change,
            self.on_escape,
        );
        let key_layer_up = build_key_layer_up_handler(store, scope, self.key.clone());
        let root = col()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .radius(theme.border_radius_lg)
            .fill(panel_bg)
            .border(1.0, theme.color_border_secondary)
            .clip_rounded(theme.border_radius_lg)
            .on_layout_any(move |rect, tx| {
                if rect[2] > 60.0 {
                    let mut crossed_bp = false;
                    st_rw.update(&sc_rw, &k_rw, NodeGraphUiState::default, |u| {
                        let was_wide = u.root_width >= 1160.0;
                        let now_wide = rect[2] >= 1160.0;
                        if was_wide != now_wide {
                            crossed_bp = true;
                        }
                        u.root_width = rect[2];
                    });
                    if !crossed_bp {
                        tx.live_only();
                    }
                }
            })
            .on_focus_within_change_any(move |focused, tx| {
                if !focused {
                    let mut cleared = false;
                    st_fw.update(&sc_fw, &k_fw, NodeGraphUiState::default, |u| {
                        cleared = u.clear_space_pan();
                    });
                    if !cleared {
                        tx.live_only();
                    }
                } else {
                    tx.live_only();
                }
            })
            .on_key_up_handler(key_layer_up.clone())
            .key_layer_handler(key_layer)
            .key_layer_up_handler(key_layer_up)
            .child(toolbar)
            .child(body_row);

        self.parts.apply_root(root, theme)
    }

    #[allow(clippy::too_many_arguments)]
    fn build_toolbar(
        &self,
        cx: &UiCtx,
        loc: &crate::locale::NodeGraphLocale,
        is_zh: bool,
        rec: Color,
        ui: &NodeGraphUiState,
        doc: &Rc<GraphDocument>,
        selection: &GraphSelection,
        anim_active: bool,
        trace_running: bool,
        anim_handle: &AnimHandle,
        has_top_right_panel: bool,
        is_ctrl: bool,
        store: &WidgetStore,
        scope: &str,
        mark_active: &(impl Fn() + Clone + 'static),
    ) -> El {
        let theme = cx.theme();
        let vp = ui.viewport;
        let locked = ui.locked;
        let ch = self.height;
        let show_controls = self.show_controls;
        let show_mm = ui.show_minimap;
        #[derive(Clone, Copy)]
        enum ToolbarGlyph {
            Icon(&'static rune::Icon, f32),
            StopSquare,
        }
        let make_btn_core = |key: String,
                             a11y_label: String,
                             glyph: Option<ToolbarGlyph>,
                             text_lbl: Option<String>,
                             active: bool,
                             enabled: bool,
                             fixed_w: Option<f32>,
                             handler: TxHandler| {
            let fill = if active { theme.primary.bg } else { rec };
            let fg_raw = if !enabled {
                theme.color_text_secondary
            } else if active {
                theme.primary.text
            } else {
                theme.color_text
            };
            let fg = ensure_aa(fg_raw, fill, theme.dark);
            let icon_only = text_lbl.is_none();
            let mut b = row()
                .key(key)
                .role("button")
                .label(a11y_label)
                .px(if icon_only || fixed_w.is_some() { 4.0 } else { 7.0 })
                .gap(if glyph.is_some() && text_lbl.is_some() { 4.0 } else { 0.0 })
                .h(24.0)
                .radius(theme.border_radius_sm)
                .fill(fill)
                .border(1.0, if active { theme.primary.border } else { theme.color_border_secondary })
                .cursor(if enabled { Cursor::Pointer } else { Cursor::NotAllowed })
                .focusable(enabled)
                .keyboard_focus_only()
                .press_on_return()
                .shrink_by(0.0)
                .center()
                .center_y();
            if let Some(w) = fixed_w {
                b = b.w(w);
            }
            b = if enabled { b.on_press(handler) } else { b.aria_disabled(true).opacity(0.62) };
            if let Some(g) = glyph {
                b = b.child(match g {
                    ToolbarGlyph::Icon(ic, sz) => AntIcon::new(ic).size(sz).color(fg).build(cx).shrink_by(0.0),
                    ToolbarGlyph::StopSquare => el().size(7.5, 7.5).radius(1.5).fill(fg).shrink_by(0.0),
                });
            }
            if let Some(lbl) = text_lbl {
                b = b.child(text(lbl).font(TextStyle::new(11.0, 500.0).lh(14.0)).color(fg));
            }
            b
        };
        let make_btn_w = |key: String, label: String, active: bool, enabled: bool, fixed_w: Option<f32>, handler: TxHandler| {
            make_btn_core(key, label.clone(), None, Some(label), active, enabled, fixed_w, handler)
        };
        let make_btn = |key: String, label: String, active: bool, enabled: bool, handler: TxHandler| {
            make_btn_w(key, label, active, enabled, None, handler)
        };
        let make_glyph_btn = |key: String, glyph: ToolbarGlyph, label: String, active: bool, enabled: bool, handler: TxHandler| {
            make_btn_core(key, label.clone(), Some(glyph), Some(label), active, enabled, None, handler)
        };
        let make_icon_only_btn = |key: String, icon: &'static rune::Icon, label: String, handler: TxHandler| {
            make_btn_core(key, label, Some(ToolbarGlyph::Icon(icon, 12.0)), None, false, true, Some(24.0), handler)
        };

        let preset_row = if self.show_presets {
            let mut pr = row().w_full().h(26.0).gap(4.0).center_y().clip_x();
            for preset_kind in NodeGraphPreset::all() {
                let lbl = match preset_kind {
                    NodeGraphPreset::AiAgentWorkflow => loc.preset_ai.clone(),
                    NodeGraphPreset::AiVideoPipeline => loc.preset_video.clone(),
                    NodeGraphPreset::Procedural3DModeling => loc.preset_3d.clone(),
                    NodeGraphPreset::InfiniteWhiteboard => loc.preset_whiteboard.clone(),
                    NodeGraphPreset::GameLogicBlueprint => loc.preset_game_bp.clone(),
                    NodeGraphPreset::LargeBlueprint120 => loc.preset_large120.clone(),
                    NodeGraphPreset::ScadaProcessFlow => loc.preset_scada.clone(),
                    NodeGraphPreset::SubFlowPipeline => loc.preset_subflow.clone(),
                };
                let (st_p, sc_p, k_p) = (store.clone(), scope.to_owned(), self.key.clone());
                let (doc_prev, cb_doc, cb_pre, cb_et, cw, ma, base_et) = (
                    Rc::clone(doc),
                    self.on_change.clone(),
                    self.on_preset_change.clone(),
                    self.on_edge_type_change.clone(),
                    ui.canvas_size.0,
                    mark_active.clone(),
                    self.edge_type,
                );
                pr = pr.child(make_btn(
                    format!("{}/preset-{preset_kind:?}", self.key),
                    lbl,
                    ui.preset == preset_kind,
                    true,
                    TxHandler::from_erased(move |mut sa, tx| {
                        ma();
                        let next_doc = load_preset(preset_kind, is_zh);
                        let fit = initial_viewport_for_preset(
                            preset_kind,
                            &next_doc,
                            cw,
                            ch,
                            show_controls,
                            show_mm,
                            has_top_right_panel,
                            vp,
                        );
                        let eff_et = preset_kind.recommended_edge_type().unwrap_or(base_et);
                        let next_rc = Rc::new(next_doc.clone());
                        st_p.update(&sc_p, &k_p, NodeGraphUiState::default, |u| {
                            let prev_sel = u.selection.clone();
                            u.history.push_rc_with_selection(Rc::clone(&doc_prev), prev_sel);
                            u.preset = preset_kind;
                            u.edge_type = eff_et;
                            if !is_ctrl {
                                u.doc = Some(next_rc);
                            }
                            u.viewport = fit;
                            u.selection = GraphSelection::None;
                            u.trace = TraceRunnerState::default();
                            u.quick_add_menu = None;
                            u.layout_menu_open = false;
                            u.inline_edit = None;
                            u.hovered_edge_id = None;
                            u.clear_transient_interaction();
                        });
                        if let Some(f) = &cb_pre {
                            f(sa.reborrow(), preset_kind, tx);
                        }
                        if preset_kind.recommended_edge_type().is_some()
                            && let Some(f) = &cb_et
                        {
                            f(sa.reborrow(), eff_et, tx);
                        }
                        if let Some(f) = &cb_doc {
                            f(sa, next_doc, tx);
                        }
                    }),
                ));
            }
            Some(pr)
        } else {
            None
        };

        let mut tb_left = row().gap(5.0).center_y().shrink_by(0.0);

        let (st_add, sc_add, k_add, doc_add, cb_add, new_title, ma_add) = (
            store.clone(), scope.to_owned(), self.key.clone(), Rc::clone(doc),
            self.on_change.clone(), loc.new_node_title.clone(), mark_active.clone(),
        );
        let cw_add = ui.canvas_size.0;
        tb_left = tb_left.child(make_glyph_btn(
            format!("{}/add-node", self.key),
            ToolbarGlyph::Icon(&core_icons::PLUS, 11.0),
            loc.add_node.clone(),
            false,
            !locked,
            TxHandler::from_erased(move |sa, tx| {
                ma_add();
                let mut seq = 1usize;
                st_add.update(&sc_add, &k_add, NodeGraphUiState::default, |u| {
                    seq = u.next_node_seq;
                    u.next_node_seq += 1;
                });
                let new_id = format!("custom-node-{seq}");
                let pos = find_non_overlapping_pos(&doc_add, vp, [cw_add, ch], 166.0, 84.0, None);
                let mut next = (*doc_add).clone();
                next.nodes.push(GraphNode {
                    id: new_id.clone(),
                    title: format!("{new_title} {seq}"),
                    subtitle: "Custom Step".into(),
                    category: "Custom".into(),
                    accent: hex(0x1677FF),
                    status: NodeStatus::Idle,
                    x: pos[0],
                    y: pos[1],
                    inputs: vec![NodePort::input("in", "in", PortDataType::Json)],
                    outputs: vec![NodePort::output("out", "out", PortDataType::Json)],
                    params: vec![("mode".into(), "auto".into())],
                    kind: NodeKind::Standard,
                    ..GraphNode::default()
                });
                let next_rc = Rc::new(next.clone());
                st_add.update(&sc_add, &k_add, NodeGraphUiState::default, |u| {
                    u.clear_space_pan();
                    let prev_sel = u.selection.clone();
                    u.history.push_rc_with_selection(Rc::clone(&doc_add), prev_sel);
                    if !is_ctrl { u.doc = Some(next_rc); }
                    u.selection = GraphSelection::Node(new_id);
                });
                if let Some(f) = &cb_add { f(sa, next, tx); }
            }),
        ));

        let (st_del, sc_del, k_del, doc_del, sel_del, cb_del) = (
            store.clone(), scope.to_owned(), self.key.clone(), Rc::clone(doc),
            selection.clone(), self.on_change.clone(),
        );
        tb_left = tb_left.child(make_btn(
            format!("{}/delete-selected", self.key),
            loc.delete_selected.clone(),
            false,
            !selection.is_empty() && !locked,
            TxHandler::from_erased(move |sa, tx| {
                let next = delete_selection_from_doc(&doc_del, &sel_del);
                let next_rc = Rc::new(next.clone());
                st_del.update(&sc_del, &k_del, NodeGraphUiState::default, |u| {
                    u.clear_space_pan();
                    let prev_sel = u.selection.clone();
                    u.history.push_rc_with_selection(Rc::clone(&doc_del), prev_sel);
                    if !is_ctrl { u.doc = Some(next_rc); }
                    u.selection = u.selection.retain_existing(&next);
                });
                if let Some(f) = &cb_del { f(sa, next, tx); }
            }),
        ));

        let (st_u, sc_u, k_u, doc_u, cb_u) = (store.clone(), scope.to_owned(), self.key.clone(), Rc::clone(doc), self.on_change.clone());
        let (st_r, sc_r, k_r, doc_r, cb_r) = (store.clone(), scope.to_owned(), self.key.clone(), Rc::clone(doc), self.on_change.clone());
        tb_left = tb_left
            .child(make_glyph_btn(format!("{}/undo", self.key), ToolbarGlyph::Icon(&core_icons::UNDO, 11.5), loc.undo.clone(), false, ui.history.can_undo() && !locked, TxHandler::from_erased(move |sa, tx| {
                let mut restored = None;
                st_u.update(&sc_u, &k_u, NodeGraphUiState::default, |u| {
                    u.clear_space_pan();
                    let cur_sel = u.selection.clone();
                    if let Some((prev, sel)) = u.history.undo_rc_with_selection(Rc::clone(&doc_u), cur_sel) {
                        if !is_ctrl { u.doc = Some(Rc::clone(&prev)); }
                        u.selection = sel;
                        restored = Some(prev);
                    }
                });
                if let (Some(next), Some(f)) = (restored, &cb_u) { f(sa, (*next).clone(), tx); }
            })))
            .child(make_glyph_btn(format!("{}/redo", self.key), ToolbarGlyph::Icon(&core_icons::REDO, 11.5), loc.redo.clone(), false, ui.history.can_redo() && !locked, TxHandler::from_erased(move |sa, tx| {
                let mut restored = None;
                st_r.update(&sc_r, &k_r, NodeGraphUiState::default, |u| {
                    u.clear_space_pan();
                    let cur_sel = u.selection.clone();
                    if let Some((next, sel)) = u.history.redo_rc_with_selection(Rc::clone(&doc_r), cur_sel) {
                        if !is_ctrl { u.doc = Some(Rc::clone(&next)); }
                        u.selection = sel;
                        restored = Some(next);
                    }
                });
                if let (Some(next), Some(f)) = (restored, &cb_r) { f(sa, (*next).clone(), tx); }
            })));

        if self.show_trace_runner {
            let (st_tr, sc_tr, k_tr, doc_tr) = (
                store.clone(), scope.to_owned(), self.key.clone(), Rc::clone(doc),
            );
            tb_left = tb_left.child(make_glyph_btn(
                format!("{}/trace-toggle", self.key),
                if trace_running {
                    ToolbarGlyph::StopSquare
                } else {
                    ToolbarGlyph::Icon(&core_icons::CARET_RIGHT, 10.5)
                },
                if trace_running {
                    loc.trace_stop.clone()
                } else {
                    loc.trace_run.clone()
                },
                trace_running,
                true,
                TxHandler::from_erased(move |_, tx| {
                    let mut started = false;
                    st_tr.update(&sc_tr, &k_tr, NodeGraphUiState::default, |u| {
                        u.clear_space_pan();
                        if u.trace.running {
                            u.trace.running = false;
                            u.trace.active_edge_nodes.clear();
                            u.trace.last_step_time = None;
                        } else {
                            u.trace = start_trace_state(&doc_tr);
                            started = u.trace.running;
                        }
                    });
                    if started {
                        tx.wake_after(Duration::from_millis(16));
                    }
                }),
            ));
        }

        let edge_label = match ui.edge_type {
            EdgeType::Bezier => &loc.edge_bezier,
            EdgeType::SmoothStep => &loc.edge_smoothstep,
            EdgeType::Step => &loc.edge_step,
            EdgeType::Straight => &loc.edge_straight,
            EdgeType::Floating => &loc.edge_floating,
        };
        let bg_label = match ui.bg_variant {
            BackgroundVariant::Dots => &loc.bg_dots,
            BackgroundVariant::Lines => &loc.bg_lines,
            BackgroundVariant::Cross => &loc.bg_cross,
        };
        let (st_et, sc_et, k_et, cb_et_btn) = (
            store.clone(),
            scope.to_owned(),
            self.key.clone(),
            self.on_edge_type_change.clone(),
        );
        let (st_bg, sc_bg, k_bg) = (store.clone(), scope.to_owned(), self.key.clone());
        let (st_an, sc_an, k_an, anim_h_btn) = (store.clone(), scope.to_owned(), self.key.clone(), anim_handle.clone());
        let (st_sm, sc_sm, k_sm) = (store.clone(), scope.to_owned(), self.key.clone());
        let (st_lm, sc_lm, k_lm, ma_lm) = (
            store.clone(),
            scope.to_owned(),
            self.key.clone(),
            mark_active.clone(),
        );
        let (st_mm, sc_mm, k_mm) = (store.clone(), scope.to_owned(), self.key.clone());
        let (st_sn, sc_sn, k_sn) = (store.clone(), scope.to_owned(), self.key.clone());
        let (st_zo, sc_zo, k_zo, doc_zo) = (store.clone(), scope.to_owned(), self.key.clone(), Rc::clone(doc));
        let (st_zi, sc_zi, k_zi, doc_zi) = (store.clone(), scope.to_owned(), self.key.clone(), Rc::clone(doc));
        let (st_fit, sc_fit, k_fit, doc_fit) = (store.clone(), scope.to_owned(), self.key.clone(), Rc::clone(doc));
        let (st_rst, sc_rst, k_rst) = (store.clone(), scope.to_owned(), self.key.clone());

        let mut badge = row().w(78.0).shrink_by(0.0).h(20.0).radius(10.0).gap(4.0).fill(rec).center().center_y();
        if anim_active {
            badge = badge.child(
                el().key(format!("{}/flow-dot", self.key)).size(6.0, 6.0).radius(3.0)
                    .fill(theme.primary.base).transition(Transition::none())
                    .looping(LoopSpec::opacity(0.95, 0.0, 0.4, 1.0)),
            );
        }
        badge = badge.child(
            text(if trace_running {
                loc.trace_running_badge.clone()
            } else if anim_active {
                loc.flowing_badge.clone()
            } else {
                loc.idle_badge.clone()
            })
            .font(theme.font_tabular(9.5).lh(12.0))
            .color(ensure_aa(if anim_active { theme.primary.text } else { theme.color_text_secondary }, rec, theme.dark)),
        );

        let et_w = if is_zh { 64.0 } else { 78.0 };
        let bg_w = if is_zh { 50.0 } else { 48.0 };
        let sm_w = if is_zh { 44.0 } else { 72.0 };
        let layout_btn_w = if is_zh { 104.0 } else { 92.0 };
        let layout_lbl = format!(
            "{}: {}",
            loc.layout_btn_prefix,
            ui.layout_kind.short_label(is_zh)
        );
        let layout_fill = if ui.layout_menu_open {
            theme.primary.bg
        } else {
            rec
        };
        let layout_fg = ensure_aa(
            if locked {
                theme.color_text_secondary
            } else if ui.layout_menu_open {
                theme.primary.text
            } else {
                theme.color_text
            },
            layout_fill,
            theme.dark,
        );
        let mut layout_trigger = row()
            .key("ng-act-layout")
            .role("button")
            .label(layout_lbl.clone())
            .has_popup(HasPopup::Menu)
            .expanded(ui.layout_menu_open)
            .w(layout_btn_w)
            .px(7.0)
            .gap(4.0)
            .h(24.0)
            .radius(theme.border_radius_sm)
            .fill(layout_fill)
            .border(
                1.0,
                if ui.layout_menu_open {
                    theme.primary.border
                } else {
                    theme.color_border_secondary
                },
            )
            .cursor(if locked {
                Cursor::NotAllowed
            } else {
                Cursor::Pointer
            })
            .focusable(!locked)
            .keyboard_focus_only()
            .press_on_return()
            .shrink_by(0.0)
            .justify_between()
            .center_y()
            .child(
                text(layout_lbl)
                    .font(TextStyle::new(11.0, 500.0).lh(14.0))
                    .color(layout_fg)
                    .grow(1.0)
                    .min_w(0.0)
                    .truncate(),
            )
            .child(
                AntIcon::new(&core_icons::DOWN)
                    .size(9.5)
                    .color(layout_fg)
                    .build(cx)
                    .shrink_by(0.0),
            );
        if locked {
            layout_trigger = layout_trigger.aria_disabled(true).opacity(0.62);
        } else {
            layout_trigger = layout_trigger.on_press(TxHandler::from_erased(move |_, tx| {
                ma_lm();
                st_lm.update(&sc_lm, &k_lm, NodeGraphUiState::default, |u| {
                    u.clear_space_pan();
                    u.quick_add_menu = None;
                    u.layout_menu_open = !u.layout_menu_open;
                });
                tx.instant();
            }));
        }

        if ui.layout_menu_open && !locked {
            let popup_key = format!("{}/layout-menu", self.key);
            let scrim_key = format!("{}/layout-scrim", self.key);
            let (st_cl, sc_cl, k_cl) = (store.clone(), scope.to_owned(), self.key.clone());
            let close_h = TxHandler::from_erased(move |_, tx| {
                st_cl.update(&sc_cl, &k_cl, NodeGraphUiState::default, |u| {
                    u.layout_menu_open = false;
                });
                tx.instant();
            });
            PopupDismiss::new(scrim_key, close_h.clone())
                .protect_popup(popup_key.clone())
                .protect_trigger("ng-act-layout")
                .push(cx);

            type LayoutMenuItem = (GraphLayoutKind, &'static rune::Icon, f32);
            let sections: &[(&str, &[LayoutMenuItem])] = &[
                (
                    &loc.layout_cat_layered,
                    &[
                        (GraphLayoutKind::LayeredLR, &core_icons::ARROW_DOWN, -90.0),
                        (GraphLayoutKind::LayeredTB, &core_icons::ARROW_DOWN, 0.0),
                        (GraphLayoutKind::LayeredRL, &core_icons::ARROW_DOWN, 90.0),
                        (GraphLayoutKind::LayeredBT, &core_icons::ARROW_UP, 0.0),
                    ],
                ),
                (
                    &loc.layout_cat_tree,
                    &[
                        (GraphLayoutKind::TreeLR, &core_icons::BRANCHES, 90.0),
                        (GraphLayoutKind::TreeTB, &core_icons::BRANCHES, 0.0),
                    ],
                ),
                (
                    &loc.layout_cat_relational,
                    &[
                        (GraphLayoutKind::Radial, &core_icons::COMPASS, 0.0),
                        (GraphLayoutKind::Force, &core_icons::API, 0.0),
                        (GraphLayoutKind::Circular, &core_icons::GLOBAL, 0.0),
                    ],
                ),
                (
                    &loc.layout_cat_structured,
                    &[
                        (GraphLayoutKind::Grid, &core_icons::APPSTORE, 0.0),
                        (GraphLayoutKind::Swimlane, &core_icons::PROJECT, 0.0),
                    ],
                ),
            ];

            let mut frame = PopupFrame::new(popup_key, "ng-act-layout")
                .placement(Placement::BottomRight)
                .width_mode(PopupWidthMode::Fixed(224.0))
                .padding(4.0)
                .child_gap(1.0)
                .role("menu")
                .label(loc.layout_menu_title.clone())
                .swallow_press(true)
                .focus_return("ng-act-layout")
                .motion(false)
                .on_close(close_h);

            for (sec_idx, &(sec_title, items)) in sections.iter().enumerate() {
                if sec_idx > 0 {
                    frame = frame.child(menu_divider(
                        format!("{}/layout-div-{sec_idx}", self.key),
                        theme.dark,
                        3.0,
                        theme,
                    ));
                }
                frame = frame.child(menu_group_header(
                    format!("{}/layout-hdr-{sec_idx}", self.key),
                    text(sec_title.to_owned())
                        .font(TextStyle::new(10.5, 600.0).lh(14.0))
                        .color(theme.color_text_tertiary),
                    8.0,
                    3.0,
                ));
                for &(kind, ic, rot) in items {
                    let selected = ui.layout_kind == kind;
                    let pal = MenuRowPalette::dropdown(theme, selected, false, false);
                    let mut icon_b = AntIcon::new(ic).size(13.0).color(pal.fg);
                    if rot.abs() > 0.1 {
                        icon_b = icon_b.rotate(rot);
                    }
                    let label = kind.menu_label(is_zh);
                    let mut row_b = MenuRow::new(kind.item_id(), pal)
                        .role("menuitem")
                        .label(label)
                        .height(26.0)
                        .px(8.0)
                        .gap(8.0)
                        .justify_between(true)
                        .radius(theme.border_radius_xs)
                        .focusable(true)
                        .press_on_return(true)
                        .focus_ring_width(0.0)
                        .child(
                            row()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(8.0)
                                .center_y()
                                .child(icon_b.build(cx).shrink_by(0.0))
                                .child(
                                    text(label)
                                        .font(theme.font_sm())
                                        .color(pal.fg)
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .truncate(),
                                ),
                        );
                    if selected {
                        row_b = row_b.child(
                            AntIcon::new(&core_icons::CHECK)
                                .size(11.0)
                                .color(theme.primary.base)
                                .build(cx)
                                .shrink_by(0.0),
                        );
                    }
                    let (st_it, sc_it, k_it, doc_it, cb_it, ma_it) = (
                        store.clone(),
                        scope.to_owned(),
                        self.key.clone(),
                        Rc::clone(doc),
                        self.on_change.clone(),
                        mark_active.clone(),
                    );
                    let focus_node = selection
                        .single_node()
                        .map(str::to_owned)
                        .or_else(|| selection.selected_nodes().into_iter().next());
                    frame = frame.child(row_b.build(theme).on_press(TxHandler::from_erased(
                        move |sa, tx| {
                            ma_it();
                            let mut next = (*doc_it).clone();
                            apply_graph_layout_with_focus(&mut next, kind, focus_node.as_deref());
                            let next_rc = Rc::new(next.clone());
                            st_it.update(&sc_it, &k_it, NodeGraphUiState::default, |u| {
                                u.clear_space_pan();
                                let prev_sel = u.selection.clone();
                                u.history
                                    .push_rc_with_selection(Rc::clone(&doc_it), prev_sel);
                                u.layout_kind = kind;
                                if let Some(d) = kind.as_legacy_direction() {
                                    u.layout_dir = d;
                                }
                                u.layout_menu_open = false;
                                if !is_ctrl {
                                    u.doc = Some(Rc::clone(&next_rc));
                                }
                                u.last_doc = Some(Rc::clone(&next_rc));
                                let insets = compute_canvas_fit_insets(
                                    u.canvas_size.0,
                                    ch,
                                    show_controls,
                                    show_mm,
                                    has_top_right_panel,
                                );
                                u.viewport = compute_fit_viewport_with_insets(
                                    &next,
                                    u.canvas_size.0,
                                    ch,
                                    u.viewport,
                                    &insets,
                                );
                            });
                            if let Some(f) = &cb_it {
                                f(sa, next, tx);
                            }
                            tx.instant();
                        },
                    )));
                }
            }
            frame.push(cx);
        }

        let tb_right = row()
            .gap(4.0)
            .center_y()
            .shrink_by(0.0)
            .child(make_btn_w(format!("{}/edge-type", self.key), edge_label.clone(), false, true, Some(et_w), TxHandler::from_erased(move |sa, tx| {
                let mut next_et = EdgeType::Bezier;
                st_et.update(&sc_et, &k_et, NodeGraphUiState::default, |u| {
                    next_et = u.edge_type.next_cycle();
                    u.edge_type = next_et;
                });
                if let Some(f) = &cb_et_btn {
                    f(sa, next_et, tx);
                }
            })))
            .child(make_btn_w(format!("{}/bg-variant", self.key), bg_label.clone(), false, true, Some(bg_w), TxHandler::from_erased(move |_, _| {
                st_bg.update(&sc_bg, &k_bg, NodeGraphUiState::default, |u| u.bg_variant = u.bg_variant.next_cycle());
            })))
            .child(make_btn(format!("{}/animated-toggle", self.key), loc.animated_edges.clone(), ui.animated_edges, true, TxHandler::from_erased(move |_, tx| {
                let mut now_on = false;
                st_an.update(&sc_an, &k_an, NodeGraphUiState::default, |u| { u.animated_edges = !u.animated_edges; now_on = u.animated_edges; });
                anim_h_btn.active.set(now_on);
                if now_on { tx.wake_after(Duration::from_millis(16)); }
            })))
            .child(make_btn_w(format!("{}/select-mode", self.key), if ui.selection_mode { loc.select_mode_box.clone() } else { loc.select_mode_pan.clone() }, ui.selection_mode, true, Some(sm_w), TxHandler::from_erased(move |_, _| {
                st_sm.update(&sc_sm, &k_sm, NodeGraphUiState::default, |u| {
                    u.clear_space_pan();
                    u.selection_mode = !u.selection_mode;
                });
            })))
            .child(layout_trigger)
            .child(make_btn(format!("{}/minimap-toggle", self.key), loc.toggle_minimap.clone(), ui.show_minimap, true, TxHandler::from_erased(move |_, _| {
                st_mm.update(&sc_mm, &k_mm, NodeGraphUiState::default, |u| u.show_minimap = !u.show_minimap);
            })))
            .child(make_btn(format!("{}/snap-toggle", self.key), format!("{} {}px", loc.snap_grid, vp.grid_size as u32), vp.snap_grid, true, TxHandler::from_erased(move |_, _| {
                st_sn.update(&sc_sn, &k_sn, NodeGraphUiState::default, |u| u.viewport.snap_grid = !u.viewport.snap_grid);
            })))
            .child(make_icon_only_btn(format!("{}/zoom-out", self.key), &core_icons::MINUS, loc.zoom_out.clone(), TxHandler::from_erased(move |_, tx| {
                st_zo.update(&sc_zo, &k_zo, NodeGraphUiState::default, |u| {
                    let z = u.viewport.zoom_at_screen_point([u.canvas_size.0 * 0.5, ch * 0.5], u.viewport.zoom - 0.15);
                    u.viewport = clamp_viewport_pan(&doc_zo, u.canvas_size.0, ch, z);
                });
                tx.instant();
            })))
            .child(
                el().key(format!("{}/zoom-readout", self.key)).w(44.0).shrink_by(0.0).h(24.0).radius(theme.border_radius_sm).fill(rec).center()
                    .child(text(format!("{}%", (vp.zoom * 100.0).round() as i32)).font(theme.font_tabular(11.0).lh(14.0)).color(ensure_aa(theme.color_text_secondary, rec, theme.dark))),
            )
            .child(make_icon_only_btn(format!("{}/zoom-in", self.key), &core_icons::PLUS, loc.zoom_in.clone(), TxHandler::from_erased(move |_, tx| {
                st_zi.update(&sc_zi, &k_zi, NodeGraphUiState::default, |u| {
                    let z = u.viewport.zoom_at_screen_point([u.canvas_size.0 * 0.5, ch * 0.5], u.viewport.zoom + 0.15);
                    u.viewport = clamp_viewport_pan(&doc_zi, u.canvas_size.0, ch, z);
                });
                tx.instant();
            })))
            .child(make_btn(format!("{}/zoom-fit", self.key), loc.zoom_fit.clone(), false, true, TxHandler::from_erased(move |_, tx| {
                st_fit.update(&sc_fit, &k_fit, NodeGraphUiState::default, |u| {
                    u.clear_space_pan();
                    let insets = compute_canvas_fit_insets(u.canvas_size.0, ch, show_controls, show_mm, has_top_right_panel);
                    u.viewport = compute_fit_viewport_with_insets(&doc_fit, u.canvas_size.0, ch, u.viewport, &insets);
                });
                tx.instant();
            })))
            .child(make_btn(format!("{}/zoom-reset", self.key), loc.zoom_reset.clone(), false, true, TxHandler::from_erased(move |_, tx| {
                st_rst.update(&sc_rst, &k_rst, NodeGraphUiState::default, |u| {
                    u.clear_space_pan();
                    u.viewport = GraphViewport { snap_grid: u.viewport.snap_grid, ..GraphViewport::default() };
                });
                tx.instant();
            })))
            .child(badge);

        // Deterministic non-jumping toolbar: dedicated fixed 26px preset strip when `show_presets`,
        // plus fixed single action row at >= 1160px (2 action rows below 1160px).
        let mut toolbar = col()
            .key(format!("{}/toolbar", self.key))
            .w_full()
            .min_w(0.0)
            .px(10.0)
            .py(6.0)
            .gap(5.0)
            .clip_x()
            .border_sides([0.0, 0.0, 1.0, 0.0], theme.color_split);
        if let Some(pr) = preset_row {
            toolbar = toolbar.child(pr);
        }
        if ui.root_width >= 1160.0 {
            toolbar = toolbar.child(
                row()
                    .w_full()
                    .h(26.0)
                    .gap(6.0)
                    .justify_between()
                    .center_y()
                    .clip_x()
                    .child(tb_left)
                    .child(tb_right),
            );
        } else {
            toolbar = toolbar
                .child(row().w_full().h(26.0).center_y().clip_x().child(tb_left))
                .child(row().w_full().h(26.0).center_y().clip_x().child(tb_right));
        }
        self.parts.apply_part(NodeGraphPart::Toolbar, toolbar, theme)
    }

    #[allow(clippy::too_many_arguments)]
    fn collect_edge_geoms(
        &self,
        doc: &GraphDocument,
        vp: GraphViewport,
        selection: &GraphSelection,
        default_edge_type: EdgeType,
        global_animated: bool,
        trace: &TraceRunnerState,
        virtualize: bool,
        vis_screen: [f32; 4],
        theme: &antd_tokens::theme::AntTheme,
    ) -> Vec<EdgeGeomEntry> {
        let resolved = resolve_document_edges(doc, vp, default_edge_type);
        let mut out = Vec::with_capacity(resolved.len());
        for r in resolved {
            let edge = &doc.edges[r.edge_idx];
            let is_selected = selection.contains_edge(&edge.id);
            if virtualize
                && !is_selected
                && edge.waypoints.is_empty()
                && r.geom
                    .aabb(8.0)
                    .is_some_and(|box_r| !rects_intersect(box_r, vis_screen))
            {
                continue;
            }
            let trace_pulse = trace.running && trace.active_edge_nodes.contains(&edge.from_node);
            out.push(EdgeGeomEntry {
                edge: edge.clone(),
                geom: r.geom,
                color: edge.data_type.color(theme.dark),
                is_selected,
                is_animated: (global_animated || edge.animated || trace_pulse) && theme.motion,
                is_floating: r.is_floating,
                marker: if edge.marker_end == MarkerType::ArrowClosed {
                    self.marker_type
                } else {
                    edge.marker_end
                },
                p0: r.p0,
                p1: r.p1,
            });
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn build_edges_layer(
        &self,
        doc: &GraphDocument,
        edge_geoms: &[EdgeGeomEntry],
        fg_pass: bool,
        reconnect_edge_id: Option<&str>,
        ui: &NodeGraphUiState,
        anim_handle: &AnimHandle,
        vp: GraphViewport,
        virtualize: bool,
        vis_screen: [f32; 4],
        theme: &antd_tokens::theme::AntTheme,
    ) -> El {
        struct DrawEdgeEntry {
            eid: String,
            geom: EdgePathGeometry,
            color: Color,
            is_sel: bool,
            is_anim: bool,
            is_floating: bool,
            marker: MarkerType,
            is_dimmed: bool,
        }
        let draw_edges: Vec<DrawEdgeEntry> = edge_geoms
            .iter()
            .filter(|e| fg_pass || !e.is_selected)
            .filter(|e| {
                !virtualize
                    || e.is_selected
                    || e.geom
                        .aabb(8.0)
                        .is_some_and(|box_r| rects_intersect(box_r, vis_screen))
            })
            .map(|e| DrawEdgeEntry {
                eid: e.edge.id.clone(),
                geom: e.geom.clone(),
                color: e.color,
                is_sel: e.is_selected,
                is_anim: e.is_animated,
                is_floating: e.is_floating,
                marker: e.marker,
                is_dimmed: reconnect_edge_id == Some(e.edge.id.as_str()),
            })
            .collect();
        let dash_phase_cell = anim_handle.dash_phase.clone();
        let pulse_t_cell = anim_handle.pulse_t.clone();
        let hovered_cell = anim_handle.hovered_edge_id.clone();
        let primary_col = if theme.dark {
            hex(0x4096FF)
        } else {
            theme.primary.base
        };
        let multi_rect = if fg_pass && ui.selection.selected_nodes().len() >= 2 {
            selected_nodes_screen_bbox(doc, &ui.selection.selected_nodes(), vp)
        } else {
            None
        };
        let layer_key = if fg_pass {
            format!("{}/edges-fg-layer", self.key)
        } else {
            format!("{}/edges-bg-layer", self.key)
        };

        canvas_with_live(&anim_handle.rev, move |_box_sz, _scale, mut shape| {
            let phase = dash_phase_cell.get();
            let pulse_t = pulse_t_cell.get();
            let hovered = hovered_cell.borrow();
            for entry in &draw_edges {
                let is_hov = hovered.as_deref() == Some(entry.eid.as_str());
                if fg_pass {
                    if !entry.is_sel && !is_hov {
                        continue;
                    }
                } else if is_hov {
                    continue;
                }
                shape = paint_edge_into_shape_ex(
                    shape,
                    &entry.geom,
                    entry.color,
                    EDGE_STROKE_WORLD,
                    entry.is_sel,
                    is_hov,
                    entry.is_dimmed,
                    entry.marker,
                    entry.is_anim,
                    phase,
                    vp.zoom,
                    entry.is_floating,
                    if entry.is_anim { pulse_t } else { -1.0 },
                );
            }
            if let Some([bx, by, bw, bh]) = multi_rect {
                let z = vp.zoom.clamp(0.25, 2.5);
                let pad = 8.0_f32 * z;
                let rx = bx - pad;
                let ry = by - pad;
                let rw = bw + pad * 2.0;
                let rh = bh + pad * 2.0;
                let dash = StrokeStyle::new()
                    .with_cap(LineCap::Butt)
                    .with_dash_array([(5.0 * z).max(2.0), (4.0 * z).max(1.8)]);
                shape = shape.rounded_rect([rx, ry, rw, rh], 6.0 * z, primary_col.alpha(0.05));
                shape = shape.stroke_styled(
                    [[rx, ry], [rx + rw, ry], [rx + rw, ry + rh], [rx, ry + rh]],
                    true,
                    (1.2 * z).max(0.8),
                    dash,
                    primary_col.alpha(0.75),
                );
            }
            shape
        })
        .key(layer_key)
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert()
    }

    fn build_overlay_layer(
        &self,
        doc: &GraphDocument,
        ui: &NodeGraphUiState,
        vp: GraphViewport,
        theme: &antd_tokens::theme::AntTheme,
    ) -> El {
        let active_guides = ui.active_guides.clone();
        let conn_drag_draw = ui.connection_drag.clone();
        let sel_box_draw = ui.selection_box;
        let prox_draw = ui.proximity_candidate.as_ref().and_then(|pc| {
            let fn_n = doc.nodes.iter().find(|n| n.id == pc.from_node)?;
            let tn_n = doc.nodes.iter().find(|n| n.id == pc.to_node)?;
            let (p0, s0, _, _) = fn_n.port_screen_pos_with_side(&pc.from_port, vp)?;
            let (p1, s1, _, _) = tn_n.port_screen_pos_with_side(&pc.to_port, vp)?;
            Some((p0, s0, p1, s1, pc.data_type.color(theme.dark)))
        });
        let (primary_col, err_col, ok_col, dark) = (
            if theme.dark {
                hex(0x4096FF)
            } else {
                theme.primary.base
            },
            theme.error.base,
            theme.success.base,
            theme.dark,
        );
        canvas_with(move |_box_sz, _scale| {
            let mut shape = Shape::with_capacity(16);
            if !active_guides.is_empty() {
                let dash = StrokeStyle::new()
                    .with_cap(LineCap::Butt)
                    .with_dash_array([4.0, 4.0]);
                for g in &active_guides {
                    match *g {
                        AlignmentGuide::Vertical { x, y0, y1 } => {
                            shape = shape.stroke_styled(
                                [vp.world_to_screen([x, y0]), vp.world_to_screen([x, y1])],
                                false,
                                1.2,
                                dash.clone(),
                                primary_col,
                            );
                        }
                        AlignmentGuide::Horizontal { y, x0, x1 } => {
                            shape = shape.stroke_styled(
                                [vp.world_to_screen([x0, y]), vp.world_to_screen([x1, y])],
                                false,
                                1.2,
                                dash.clone(),
                                primary_col,
                            );
                        }
                    }
                }
            }
            if let Some((p0, s0, p1, s1, col)) = prox_draw {
                shape = paint_connection_line(shape, p0, p1, s0, s1, col, vp.zoom);
            }
            if let Some(cd) = &conn_drag_draw {
                let (end_pt, end_side, col) = match &cd.snapped_target {
                    Some((_, _, side, pt, valid)) => {
                        (*pt, *side, if *valid { ok_col } else { err_col })
                    }
                    None => (
                        cd.cursor_screen,
                        cd.anchor_side.opposite(),
                        cd.anchor_type.color(dark),
                    ),
                };
                shape = paint_connection_line(
                    shape,
                    cd.start_screen,
                    end_pt,
                    cd.anchor_side,
                    end_side,
                    col,
                    vp.zoom,
                );
            }
            if let Some(sb) = sel_box_draw {
                let [sx, sy, sw, sh] = sb.rect();
                if sw > 2.0 && sh > 2.0 {
                    shape = shape.rect([sx, sy, sw, sh], primary_col.alpha(0.14));
                    shape = shape.stroke_with(
                        [[sx, sy], [sx + sw, sy], [sx + sw, sy + sh], [sx, sy + sh]],
                        true,
                        1.4,
                        LineCap::Butt,
                        primary_col,
                    );
                }
            }
            shape
        })
        .key(format!("{}/overlay-layer", self.key))
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert()
    }

    #[allow(clippy::too_many_arguments)]
    fn build_canvas_drag(
        &self,
        doc: &Rc<GraphDocument>,
        edge_geoms: Rc<Vec<EdgeGeomEntry>>,
        edge_hit_pts: Rc<Vec<(String, Vec<[f32; 2]>)>>,
        locked: bool,
        is_ctrl: bool,
        store: &WidgetStore,
        scope: &str,
        mark_active: &(impl Fn() + Clone + 'static),
    ) -> DragHandler {
        let (st_pan, sc_pan, k_pan, doc_pan, ma_pan, cb_pan) = (
            store.clone(),
            scope.to_owned(),
            self.key.clone(),
            Rc::clone(doc),
            mark_active.clone(),
            self.on_change.clone(),
        );
        DragHandler::from_erased(move |sa, d: &mut Drag, tx| {
            let is_middle = tx.button() == PointerButton::Middle;
            if d.cancelled() {
                st_pan.update(&sc_pan, &k_pan, NodeGraphUiState::default, |u| {
                    if let Some((sx, sy)) = u.pan_start.take() {
                        u.viewport.pan_x = sx;
                        u.viewport.pan_y = sy;
                    }
                    u.clear_space_pan();
                    u.middle_panning = false;
                    u.selection_box = None;
                });
                return;
            }
            match d.phase {
                Phase::Down => {
                    ma_pan();
                    st_pan.update(&sc_pan, &k_pan, NodeGraphUiState::default, |u| {
                        u.quick_add_menu = None;
                        if is_middle || u.space_pan_held {
                            u.pan_start = Some((u.viewport.pan_x, u.viewport.pan_y));
                            u.middle_panning = is_middle;
                            u.selection_box = None;
                        } else if u.selection_mode || d.press_mods.shift {
                            u.selection_box = Some(SelectionBoxState {
                                x0: d.start_x, y0: d.start_y, x1: d.start_x, y1: d.start_y,
                                additive: d.press_mods.shift || d.press_mods.ctrl || d.press_mods.cmd,
                            });
                            u.pan_start = None;
                        } else {
                            u.pan_start = Some((u.viewport.pan_x, u.viewport.pan_y));
                            u.selection_box = None;
                        }
                    });
                }
                Phase::Move => {
                    st_pan.update(&sc_pan, &k_pan, NodeGraphUiState::default, |u| {
                        if let Some(sb) = &mut u.selection_box {
                            sb.x1 = d.x;
                            sb.y1 = d.y;
                        } else if let Some((sx, sy)) = u.pan_start {
                            let cw = u.canvas_size.0.max(200.0);
                            let ch = u.canvas_size.1.max(200.0);
                            let panned = GraphViewport {
                                pan_x: sx + d.dx,
                                pan_y: sy + d.dy,
                                ..u.viewport
                            };
                            u.viewport = clamp_viewport_pan(&doc_pan, cw, ch, panned);
                        }
                    });
                }
                Phase::Up => {
                    let mut waypoint_committed: Option<GraphDocument> = None;
                    st_pan.update(&sc_pan, &k_pan, NodeGraphUiState::default, |u| {
                        let was_middle = u.middle_panning;
                        u.middle_panning = false;
                        let marquee_committed = if let Some(sb) = u.selection_box.take() {
                            let srect = sb.rect();
                            if srect[2] > 4.0 && srect[3] > 4.0 {
                                let w0 = u.viewport.screen_to_world([srect[0], srect[1]]);
                                let w1 = u.viewport.screen_to_world([srect[0] + srect[2], srect[1] + srect[3]]);
                                let wbox = [w0[0], w0[1], w1[0] - w0[0], w1[1] - w0[1]];
                                let mut hit_nodes = if sb.additive { u.selection.selected_nodes() } else { Vec::new() };
                                for n in &doc_pan.nodes {
                                    if n.selectable
                                        && !doc_pan.is_node_effectively_hidden(&n.id)
                                        && rects_intersect(n.rect_world(), wbox)
                                    {
                                        hit_nodes.push(n.id.clone());
                                    }
                                }
                                let hit_edges = if sb.additive { u.selection.selected_edges() } else { Vec::new() };
                                u.selection = GraphSelection::from_sets(hit_nodes, hit_edges);
                                true
                            } else {
                                false
                            }
                        } else {
                            false
                        };
                        if !was_middle && !marquee_committed && d.dx.abs() < 4.0 && d.dy.abs() < 4.0 {
                            let refs: Vec<(&str, &[[f32; 2]])> = edge_hit_pts
                                .iter()
                                .map(|(id, pts)| (id.as_str(), pts.as_slice()))
                                .collect();
                            let additive = d.press_mods.shift || d.press_mods.ctrl || d.press_mods.cmd;
                            let hit_r = (10.0 * u.viewport.zoom).clamp(8.0, 20.0);
                            if let Some(eid) = hit_test_edges_points([d.x, d.y], &refs, hit_r) {
                                // Double-click (without modifiers) on a selected edge curve adds a waypoint!
                                if !additive
                                    && d.clicks >= 2
                                    && !locked
                                    && u.selection.contains_edge(&eid)
                                    && let Some(eg) = edge_geoms.iter().find(|x| x.edge.id == eid)
                                {
                                    let wp_sc: Vec<[f32; 2]> = eg
                                        .edge
                                        .waypoints
                                        .iter()
                                        .map(|&p| u.viewport.world_to_screen(p))
                                        .collect();
                                    let idx = insert_waypoint_index(&wp_sc, eg.p0, eg.p1, [d.x, d.y]);
                                    let world = u.viewport.screen_to_world([d.x, d.y]);
                                    let new_wp = [
                                        snap_to_grid(world[0], u.viewport.snap_grid, u.viewport.grid_size),
                                        snap_to_grid(world[1], u.viewport.snap_grid, u.viewport.grid_size),
                                    ];
                                    let mut next = (*doc_pan).clone();
                                    if let Some(ed) = next.edges.iter_mut().find(|e| e.id == eid) {
                                        ed.waypoints.insert(idx.min(ed.waypoints.len()), new_wp);
                                    }
                                    let prev_sel = u.selection.clone();
                                    u.history.push_rc_with_selection(Rc::clone(&doc_pan), prev_sel);
                                    if !is_ctrl {
                                        u.doc = Some(Rc::new(next.clone()));
                                    }
                                    waypoint_committed = Some(next);
                                } else if additive {
                                    u.selection.toggle_edge(&eid);
                                } else {
                                    u.selection = GraphSelection::Edge(eid);
                                }
                            } else if !additive {
                                u.selection = GraphSelection::None;
                            }
                        }
                        u.pan_start = None;
                    });
                    if let (Some(next), Some(f)) = (waypoint_committed, &cb_pan) {
                        f(sa, next, tx);
                    }
                }
            }
        })
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn initial_viewport_for_preset(
    preset: NodeGraphPreset,
    doc: &GraphDocument,
    canvas_w: f32,
    canvas_h: f32,
    show_controls: bool,
    show_minimap: bool,
    has_top_right_panel: bool,
    base_vp: GraphViewport,
) -> GraphViewport {
    if preset == NodeGraphPreset::LargeBlueprint120 {
        // Start focused on the top-left Data Plane at a crisp readable scale so viewport
        // virtualization (`visible < total`) is immediately active and demonstrable.
        GraphViewport {
            pan_x: 32.0,
            pan_y: 28.0,
            zoom: 0.72,
            ..base_vp
        }
    } else {
        let insets = compute_canvas_fit_insets(
            canvas_w,
            canvas_h,
            show_controls,
            show_minimap,
            has_top_right_panel,
        );
        compute_fit_viewport_with_insets(doc, canvas_w, canvas_h, base_vp, &insets)
    }
}
