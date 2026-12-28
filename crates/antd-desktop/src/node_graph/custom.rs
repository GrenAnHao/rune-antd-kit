//! Custom node / edge renderer registries (`nodeTypes` / `edgeTypes`), MiniMap color hooks,
//! and `nodrag` / `nowheel` / `nopan` event isolation helpers.

use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::store::WidgetStore;
use antd_tokens::theme::AntTheme;
use rune::{Color, DragHandler, El, StateAccess, Tx, TxHandler, WheelHandler};

use super::model::{GraphEdge, GraphNode, scale_font, scale_lh};

/// Marks an element inside a custom node so dragging it never drags the enclosing node or pans
/// the canvas (`nodrag` isolation).
pub fn flow_nodrag(el: El) -> El {
    el.chain_on_drag_handler(DragHandler::any(|_, tx| {
        tx.live_only();
    }))
}

/// Marks an element inside a custom node or overlay so scrolling over it never zooms the canvas
/// (`nowheel` isolation).
pub fn flow_nowheel(el: El) -> El {
    el.chain_on_wheel_handler(WheelHandler::any(|_, tx| {
        tx.live_only();
        true
    }))
}

/// Marks an element as isolating both drag and wheel events from the canvas (`nodrag + nowheel`).
pub fn flow_nopan(el: El) -> El {
    flow_nowheel(flow_nodrag(el))
}

/// Type-erased callback allowing custom nodes to update a single `(key, value)` entry in `params`.
pub type NodeParamUpdateFn = Rc<dyn Fn(StateAccess<'_>, String, String, &mut Tx)>;

/// Type-erased callback allowing custom nodes to mutate their owning [`GraphNode`] in place.
pub type NodeMutateFn = Rc<dyn Fn(StateAccess<'_>, Box<dyn FnOnce(&mut GraphNode)>, &mut Tx)>;

/// Rendering context supplied to registered custom node body renderers (`nodeTypes`).
pub struct NodeRenderContext<'a> {
    pub graph_key: &'a str,
    pub node: &'a GraphNode,
    pub zoom: f32,
    pub selected: bool,
    pub locked: bool,
    pub dark: bool,
    pub theme: &'a AntTheme,
    pub cx: &'a UiCtx,
    pub store: &'a WidgetStore,
    pub scope: &'a str,
    pub body_width_world: f32,
    pub body_height_world: f32,
    pub on_update_param: NodeParamUpdateFn,
    pub on_update_node: NodeMutateFn,
}

impl<'a> NodeRenderContext<'a> {
    /// Scales a world-space length by the current canvas zoom (`0.25..=2.5`).
    pub fn scale_px(&self, world_px: f32) -> f32 {
        world_px * self.zoom.clamp(0.25, 2.5)
    }

    /// Scales a world-space font size with safe shaping floor (`2.5px`).
    pub fn scale_font(&self, base: f32) -> f32 {
        scale_font(base, self.zoom.clamp(0.25, 2.5))
    }

    /// Scales a world-space line height with safe shaping floor (`3.0px`).
    pub fn scale_lh(&self, base_lh: f32) -> f32 {
        scale_lh(base_lh, self.zoom.clamp(0.25, 2.5))
    }

    /// Looks up a parameter value by key on the current node.
    pub fn param(&self, key: &str) -> Option<&str> {
        self.node
            .params
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    /// Builds a [`TxHandler`] that updates `param_key = value` on this node (recorded in Undo).
    pub fn update_param_handler(
        &self,
        param_key: impl Into<String>,
        value: impl Into<String>,
    ) -> TxHandler {
        let cb = self.on_update_param.clone();
        let pk = param_key.into();
        let val = value.into();
        TxHandler::from_erased(move |sa, tx| cb(sa, pk.clone(), val.clone(), tx))
    }

    /// Wraps a child control so dragging it will not drag the node (`nodrag`).
    pub fn nodrag(&self, el: El) -> El {
        flow_nodrag(el)
    }

    /// Wraps a child control so scrolling over it will not zoom the canvas (`nowheel`).
    pub fn nowheel(&self, el: El) -> El {
        flow_nowheel(el)
    }

    /// Wraps a child control to isolate both drag and wheel gestures (`nopan`).
    pub fn nopan(&self, el: El) -> El {
        flow_nopan(el)
    }
}

/// Custom node renderer factory (`nodeTypes` equivalent).
pub type NodeRendererFn = Rc<dyn Fn(&NodeRenderContext<'_>) -> El>;

/// Rendering context supplied to registered custom edge overlay renderers (`edgeTypes`).
pub struct EdgeRenderContext<'a> {
    pub graph_key: &'a str,
    pub edge: &'a GraphEdge,
    pub color: Color,
    pub zoom: f32,
    pub selected: bool,
    pub hovered: bool,
    pub locked: bool,
    pub dark: bool,
    pub theme: &'a AntTheme,
    pub cx: &'a UiCtx,
    pub store: &'a WidgetStore,
    pub scope: &'a str,
}

impl<'a> EdgeRenderContext<'a> {
    /// Scales a world-space length by the current canvas zoom (`0.25..=2.5`).
    pub fn scale_px(&self, world_px: f32) -> f32 {
        world_px * self.zoom.clamp(0.25, 2.5)
    }

    /// Scales a world-space font size with safe shaping floor (`2.5px`).
    pub fn scale_font(&self, base: f32) -> f32 {
        scale_font(base, self.zoom.clamp(0.25, 2.5))
    }

    /// Scales a world-space line height with safe shaping floor (`3.0px`).
    pub fn scale_lh(&self, base_lh: f32) -> f32 {
        scale_lh(base_lh, self.zoom.clamp(0.25, 2.5))
    }
}

/// Custom edge overlay/label renderer factory (`edgeTypes` equivalent).
pub type EdgeRendererFn = Rc<dyn Fn(&EdgeRenderContext<'_>) -> El>;

/// Optional callback computing the color of each node rectangle drawn inside `<MiniMap />`.
pub type MinimapNodeColorFn = Rc<dyn Fn(&GraphNode, bool) -> Color>;
