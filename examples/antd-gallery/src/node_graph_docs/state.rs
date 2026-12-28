//! State container for the **NodeGraph / FlowCanvas** flagship workbench.

use antd_rune::node_graph::NodeGraphPreset;

#[derive(Clone, Debug)]
pub struct NodeGraphShowcaseState {
    pub active_preset: NodeGraphPreset,
    pub show_inspector: bool,
    pub focus_mode: bool,
    pub floating_edges: bool,
}

impl Default for NodeGraphShowcaseState {
    fn default() -> Self {
        Self {
            active_preset: NodeGraphPreset::AiAgentWorkflow,
            show_inspector: true,
            focus_mode: false,
            floating_edges: false,
        }
    }
}
