//! Programmatic `FlowController` API backed strictly by `WidgetStore`.

use std::collections::HashSet;
use std::rc::Rc;
use std::time::Duration;

use antd_primitives::context::UiCtx;
use antd_primitives::store::WidgetStore;
use rune::Tx;

use super::canvas::{NodeGraphUiState, initial_viewport_for_preset};
use super::chrome::compute_canvas_fit_insets;
use super::layout::{GraphLayoutKind, apply_graph_layout_with_focus};
use super::model::{
    EdgeType, GraphDocument, GraphEdge, GraphNode, GraphSelection, GraphViewport, NodeGraphPreset,
    compute_fit_viewport_with_insets, rects_intersect,
};
use super::presets::load_preset;
use super::trace::{TraceRunnerState, start_trace_state};

/// Programmatic controller handle bound to a single [`super::NodeGraph`] instance via `WidgetStore`.
#[derive(Clone)]
pub struct FlowController {
    store: WidgetStore,
    scope: String,
    key: String,
}

impl FlowController {
    pub fn new(store: WidgetStore, scope: impl Into<String>, key: impl Into<String>) -> Self {
        Self {
            store,
            scope: scope.into(),
            key: key.into(),
        }
    }

    pub fn for_ctx(cx: &UiCtx, key: impl Into<String>) -> Self {
        Self {
            store: cx.store().clone(),
            scope: cx.scope().to_owned(),
            key: key.into(),
        }
    }

    pub fn viewport(&self) -> GraphViewport {
        self.store
            .get::<NodeGraphUiState>(&self.scope, &self.key)
            .map_or_else(GraphViewport::default, |u| u.viewport)
    }

    pub fn document(&self) -> Option<GraphDocument> {
        let u = self.store.get::<NodeGraphUiState>(&self.scope, &self.key)?;
        u.doc.or(u.last_doc).map(|r| (*r).clone())
    }

    pub fn selection(&self) -> GraphSelection {
        self.store
            .get::<NodeGraphUiState>(&self.scope, &self.key)
            .map_or(GraphSelection::None, |u| u.selection)
    }

    /// Fits all visible nodes inside the current canvas viewport while avoiding overlay corners.
    pub fn fit_view(&self) {
        self.store
            .update(&self.scope, &self.key, NodeGraphUiState::default, |u| {
                u.clear_space_pan();
                let Some(doc) = u.doc.as_ref().or(u.last_doc.as_ref()) else {
                    return;
                };
                let insets = compute_canvas_fit_insets(
                    u.canvas_size.0,
                    u.canvas_size.1,
                    u.last_show_controls,
                    u.show_minimap,
                    u.last_has_top_right_panel,
                );
                u.viewport = compute_fit_viewport_with_insets(
                    doc,
                    u.canvas_size.0,
                    u.canvas_size.1,
                    u.viewport,
                    &insets,
                );
            });
    }

    /// Pans the viewport so world coordinate `(world_x, world_y)` sits at canvas center.
    pub fn set_center(&self, world_x: f32, world_y: f32, zoom: Option<f32>) {
        self.store
            .update(&self.scope, &self.key, NodeGraphUiState::default, |u| {
                let z = zoom
                    .map(GraphViewport::clamped_zoom)
                    .unwrap_or(u.viewport.zoom);
                let cw = u.canvas_size.0.max(200.0);
                let ch = u.canvas_size.1.max(200.0);
                u.viewport = GraphViewport {
                    pan_x: cw * 0.5 - world_x * z,
                    pan_y: ch * 0.5 - world_y * z,
                    zoom: z,
                    ..u.viewport
                };
            });
    }

    /// Zooms to `zoom` (clamped `0.25..=2.5`) keeping the canvas center anchored.
    pub fn zoom_to(&self, zoom: f32) {
        self.store
            .update(&self.scope, &self.key, NodeGraphUiState::default, |u| {
                let center = [u.canvas_size.0 * 0.5, u.canvas_size.1 * 0.5];
                u.viewport = u.viewport.zoom_at_screen_point(center, zoom);
            });
    }

    pub fn zoom_in(&self) {
        let next = self.viewport().zoom * 1.15;
        self.zoom_to(next);
    }

    pub fn zoom_out(&self) {
        let next = self.viewport().zoom / 1.15;
        self.zoom_to(next);
    }

    /// Converts canvas-local screen coordinates into world flow coordinates.
    pub fn screen_to_flow(&self, screen_pt: [f32; 2]) -> [f32; 2] {
        self.viewport().screen_to_world(screen_pt)
    }

    /// Converts world flow coordinates into canvas-local screen coordinates.
    pub fn flow_to_screen(&self, world_pt: [f32; 2]) -> [f32; 2] {
        self.viewport().world_to_screen(world_pt)
    }

    /// Returns all visible nodes whose world-space bounding rect intersects `rect_world`.
    pub fn get_intersecting_nodes(&self, rect_world: [f32; 4]) -> Vec<GraphNode> {
        let Some(doc) = self.document() else {
            return Vec::new();
        };
        doc.nodes
            .iter()
            .filter(|n| !doc.is_node_effectively_hidden(&n.id))
            .filter(|n| rects_intersect(n.rect_world(), rect_world))
            .cloned()
            .collect()
    }

    /// Returns all edges connected (incoming or outgoing) to any node in `node_ids`.
    pub fn get_connected_edges(&self, node_ids: &[&str]) -> Vec<GraphEdge> {
        let Some(doc) = self.document() else {
            return Vec::new();
        };
        let set: HashSet<&str> = node_ids.iter().copied().collect();
        doc.edges
            .into_iter()
            .filter(|e| set.contains(e.from_node.as_str()) || set.contains(e.to_node.as_str()))
            .collect()
    }

    /// Appends a node to the uncontrolled graph document and pushes an Undo snapshot.
    pub fn add_node(&self, node: GraphNode) {
        self.store
            .update(&self.scope, &self.key, NodeGraphUiState::default, |u| {
                let Some(prev) = u.doc.clone().or_else(|| u.last_doc.clone()) else {
                    return;
                };
                let mut next = (*prev).clone();
                let new_id = node.id.clone();
                next.nodes.push(node);
                let next_rc = Rc::new(next);
                let prev_sel = u.selection.clone();
                u.history.push_rc_with_selection(prev, prev_sel);
                u.doc = Some(Rc::clone(&next_rc));
                u.last_doc = Some(next_rc);
                u.selection = GraphSelection::Node(new_id);
            });
    }

    /// Mutates a single node in place on the uncontrolled document and pushes an Undo snapshot.
    pub fn update_node(&self, node_id: &str, f: impl FnOnce(&mut GraphNode)) {
        self.store
            .update(&self.scope, &self.key, NodeGraphUiState::default, |u| {
                let Some(prev) = u.doc.clone().or_else(|| u.last_doc.clone()) else {
                    return;
                };
                let mut next = (*prev).clone();
                if let Some(n) = next.nodes.iter_mut().find(|n| n.id == node_id) {
                    f(n);
                    let next_rc = Rc::new(next);
                    let prev_sel = u.selection.clone();
                    u.history.push_rc_with_selection(prev, prev_sel);
                    u.doc = Some(Rc::clone(&next_rc));
                    u.last_doc = Some(next_rc);
                }
            });
    }

    /// Deletes specified deletable nodes (detaching children + incident edges) and edges.
    pub fn delete_elements(&self, node_ids: &[&str], edge_ids: &[&str]) {
        self.store
            .update(&self.scope, &self.key, NodeGraphUiState::default, |u| {
                let Some(prev) = u.doc.clone().or_else(|| u.last_doc.clone()) else {
                    return;
                };
                let sel = GraphSelection::from_sets(
                    node_ids.iter().map(|s| (*s).to_owned()).collect(),
                    edge_ids.iter().map(|s| (*s).to_owned()).collect(),
                );
                let next = super::interactions::delete_selection_from_doc(&prev, &sel);
                if next != *prev {
                    let prev_sel = u.selection.clone();
                    u.history.push_rc_with_selection(prev, prev_sel);
                    u.selection = u.selection.retain_existing(&next);
                    let next_rc = Rc::new(next);
                    u.doc = Some(Rc::clone(&next_rc));
                    u.last_doc = Some(next_rc);
                }
            });
    }

    pub fn set_selection(&self, selection: GraphSelection) {
        self.store
            .update(&self.scope, &self.key, NodeGraphUiState::default, |u| {
                u.selection = selection;
            });
    }

    /// Returns `(visible_node_count, total_node_count)` from the latest rendered frame.
    pub fn visible_counts(&self) -> (usize, usize) {
        self.store
            .get::<NodeGraphUiState>(&self.scope, &self.key)
            .map_or((0, 0), |u| (u.visible_node_count, u.total_node_count))
    }

    pub fn open_search(&self) {
        self.store
            .update(&self.scope, &self.key, NodeGraphUiState::default, |u| {
                u.clear_space_pan();
                u.search_open = true;
                u.search_active_idx = 0;
            });
    }

    /// Returns whether any inline editor, search bar, Quick-Add menu, drag, or Space-pan state
    /// is currently active on this canvas.
    pub fn has_active_transient_overlay(&self) -> bool {
        self.store
            .get::<NodeGraphUiState>(&self.scope, &self.key)
            .is_some_and(|u| {
                u.inline_edit.is_some()
                    || u.search_open
                    || u.inspector_input_focused
                    || u.quick_add_menu.is_some()
                    || u.layout_menu_open
                    || u.connection_drag.is_some()
                    || u.drag_start_doc.is_some()
                    || u.resize_start_doc.is_some()
                    || u.waypoint_start_doc.is_some()
                    || u.space_pan_held
                    || u.node_space_panning
            })
    }

    /// Opens the `Ctrl+F` search overlay and immediately focuses its text input.
    pub fn open_search_and_focus(&self, tx: &mut Tx) {
        self.open_search();
        tx.focus(format!("{}/search-input", self.key), false);
    }

    pub fn close_search(&self) {
        self.store
            .update(&self.scope, &self.key, NodeGraphUiState::default, |u| {
                u.search_open = false;
            });
    }

    /// Returns whether the DAG Trace Runner is currently stepping through execution waves.
    pub fn is_trace_running(&self) -> bool {
        self.store
            .get::<NodeGraphUiState>(&self.scope, &self.key)
            .is_some_and(|u| u.trace.running)
    }

    /// Toggles the DAG Trace Runner on/off, returning `true` if now running.
    pub fn toggle_trace(&self, tx: &mut Tx) -> bool {
        if self.is_trace_running() {
            self.stop_trace();
            false
        } else {
            self.start_trace(tx);
            self.is_trace_running()
        }
    }

    /// Returns the active default edge routing style of this canvas.
    pub fn edge_type(&self) -> EdgeType {
        self.store
            .get::<NodeGraphUiState>(&self.scope, &self.key)
            .map_or(EdgeType::Bezier, |u| u.edge_type)
    }

    /// Returns the active default edge routing style if this canvas has mounted.
    pub fn edge_type_opt(&self) -> Option<EdgeType> {
        self.store
            .get::<NodeGraphUiState>(&self.scope, &self.key)
            .map(|u| u.edge_type)
    }

    /// Overrides the default edge routing style of this canvas.
    pub fn set_edge_type(&self, edge_type: EdgeType) {
        self.store
            .update(&self.scope, &self.key, NodeGraphUiState::default, |u| {
                u.edge_type = edge_type;
                u.last_prop_edge_type = edge_type;
            });
    }

    /// Returns the last applied automatic layout algorithm.
    pub fn layout_kind(&self) -> GraphLayoutKind {
        self.store
            .get::<NodeGraphUiState>(&self.scope, &self.key)
            .map_or(GraphLayoutKind::LayeredLR, |u| u.layout_kind)
    }

    /// Pushes an Undo snapshot, applies `kind` (using the currently selected node as the Radial
    /// center when present), closes the layout popup, and fits the viewport cleanly.
    pub fn apply_layout(&self, kind: GraphLayoutKind) {
        self.store
            .update(&self.scope, &self.key, NodeGraphUiState::default, |u| {
                let Some(prev) = u.doc.clone().or_else(|| u.last_doc.clone()) else {
                    return;
                };
                let focus_node = u
                    .selection
                    .single_node()
                    .map(str::to_owned)
                    .or_else(|| u.selection.selected_nodes().into_iter().next());
                let mut next = (*prev).clone();
                apply_graph_layout_with_focus(&mut next, kind, focus_node.as_deref());
                let next_rc = Rc::new(next);
                let prev_sel = u.selection.clone();
                u.history.push_rc_with_selection(prev, prev_sel);
                u.layout_kind = kind;
                if let Some(dir) = kind.as_legacy_direction() {
                    u.layout_dir = dir;
                }
                u.layout_menu_open = false;
                u.clear_space_pan();
                u.doc = Some(Rc::clone(&next_rc));
                u.last_doc = Some(Rc::clone(&next_rc));
                let insets = compute_canvas_fit_insets(
                    u.canvas_size.0,
                    u.canvas_size.1,
                    u.last_show_controls,
                    u.show_minimap,
                    u.last_has_top_right_panel,
                );
                u.viewport = compute_fit_viewport_with_insets(
                    &next_rc,
                    u.canvas_size.0,
                    u.canvas_size.1,
                    u.viewport,
                    &insets,
                );
            });
    }

    /// Switches the uncontrolled canvas to `preset` using its recommended edge style and viewport.
    pub fn switch_preset(&self, preset: NodeGraphPreset, is_zh: bool) {
        let next_doc = Rc::new(load_preset(preset, is_zh));
        self.store
            .update(&self.scope, &self.key, NodeGraphUiState::default, |u| {
                let prev_sel = u.selection.clone();
                if let Some(prev) = u.doc.clone().or_else(|| u.last_doc.clone()) {
                    u.history.push_rc_with_selection(prev, prev_sel);
                }
                let next_vp = initial_viewport_for_preset(
                    preset,
                    &next_doc,
                    u.canvas_size.0.max(320.0),
                    u.canvas_size.1.max(280.0),
                    u.last_show_controls,
                    u.show_minimap,
                    u.last_has_top_right_panel,
                    u.viewport,
                );
                u.preset = preset;
                u.last_prop_preset = preset;
                if let Some(et) = preset.recommended_edge_type() {
                    u.edge_type = et;
                }
                u.doc = Some(Rc::clone(&next_doc));
                u.last_doc = Some(next_doc);
                u.viewport = next_vp;
                u.selection = GraphSelection::None;
                u.trace = TraceRunnerState::default();
                u.quick_add_menu = None;
                u.layout_menu_open = false;
                u.inline_edit = None;
                u.hovered_edge_id = None;
                u.clear_transient_interaction();
            });
    }

    /// Starts the topological DAG execution pulse runner (`IDLE -> RUN -> OK`).
    pub fn start_trace(&self, tx: &mut Tx) {
        let mut started = false;
        self.store
            .update(&self.scope, &self.key, NodeGraphUiState::default, |u| {
                if let Some(doc) = u.doc.as_ref().or(u.last_doc.as_ref()) {
                    let tr = start_trace_state(doc);
                    started = tr.running;
                    u.trace = tr;
                }
            });
        if started {
            tx.wake_after(Duration::from_millis(16));
        }
    }

    /// Immediately stops the DAG execution pulse runner and returns to `0 FPS` idle.
    pub fn stop_trace(&self) {
        self.store
            .update(&self.scope, &self.key, NodeGraphUiState::default, |u| {
                u.trace.running = false;
                u.trace.active_edge_nodes.clear();
                u.trace.last_step_time = None;
            });
    }
}
