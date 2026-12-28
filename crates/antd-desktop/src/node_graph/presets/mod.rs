//! Built-in flagship node-graph presets (8 complete interactive scenarios).
//!
//! Keeps the 3 original preset constructors ([`ai_agent_workflow_preset`],
//! [`scada_process_flow_preset`], [`subflow_pipeline_preset`]) 100% API-compatible while adding
//! 5 new creative flagship demos: AI Video Pipeline, 3D Procedural Modeling / PBR Shader Graph,
//! Infinite Whiteboard, Game Logic Blueprint, and a 120+ Node Virtualized Topology Blueprint.

pub mod blueprint_scale;
pub mod core_flows;
pub mod creative_flows;

pub use blueprint_scale::{
    game_logic_blueprint_preset, large_blueprint_120_preset, stage_minimap_node_color,
};
pub use core_flows::{
    ai_agent_workflow_preset, scada_process_flow_preset, subflow_pipeline_preset,
};
pub use creative_flows::{
    ai_video_pipeline_preset, infinite_whiteboard_preset, procedural_3d_modeling_preset,
};

use super::model::{EdgeType, GraphDocument, GraphEdge, MarkerType, NodeGraphPreset, PortDataType};

/// Shared edge builder for all built-in presets (`animated: false` by default for 0 FPS idle).
pub(crate) fn std_edge(
    id: &str,
    from: (&str, &str),
    to: (&str, &str),
    label: &str,
    data_type: PortDataType,
    edge_type: Option<EdgeType>,
) -> GraphEdge {
    GraphEdge {
        id: id.into(),
        from_node: from.0.into(),
        from_port: from.1.into(),
        to_node: to.0.into(),
        to_port: to.1.into(),
        label: label.into(),
        data_type,
        edge_type,
        marker_end: MarkerType::ArrowClosed,
        animated: false,
        ..GraphEdge::default()
    }
}

/// Loads the built-in [`GraphDocument`] for `preset` in either `zh-CN` or `en-US`.
pub(crate) fn load_preset(preset: NodeGraphPreset, is_zh: bool) -> GraphDocument {
    match preset {
        NodeGraphPreset::AiAgentWorkflow => ai_agent_workflow_preset(is_zh),
        NodeGraphPreset::AiVideoPipeline => ai_video_pipeline_preset(is_zh),
        NodeGraphPreset::Procedural3DModeling => procedural_3d_modeling_preset(is_zh),
        NodeGraphPreset::InfiniteWhiteboard => infinite_whiteboard_preset(is_zh),
        NodeGraphPreset::GameLogicBlueprint => game_logic_blueprint_preset(is_zh),
        NodeGraphPreset::LargeBlueprint120 => large_blueprint_120_preset(is_zh),
        NodeGraphPreset::ScadaProcessFlow => scada_process_flow_preset(is_zh),
        NodeGraphPreset::SubFlowPipeline => subflow_pipeline_preset(is_zh),
    }
}
