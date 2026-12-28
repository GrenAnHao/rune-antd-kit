//! Dedicated **NodeGraph / FlowCanvas** (`双栖节点编排画布`) documentation workbench featuring
//! 8 flagship creative scenarios, custom `NodeRenderer` extensions, and `FlowController`.

pub mod canvas_doc;
pub mod state;

use antd_rune::prelude::*;
use rune::El;

use crate::catalog::ComponentMeta;
use crate::state::GalleryState;

const WHEN_NODE_GRAPH: &[&str] = &[
    "构建 AI Agent / AI 视频生成工作流（Prompt、分镜、扩散步进器、运镜轨迹、波形、胶片预览）时",
    "构建 3D 程序化建模 / PBR 着色器图（等轴测线框、噪点置换、CSG 布尔、着色球体与实时色板）时",
    "构建无限白板（悬浮边、便签、可勾选清单）、游戏逻辑蓝图、工业 SCADA、嵌套 SubFlow 与 120+ 大型拓扑时",
];

/// The flagship **NodeGraph / FlowCanvas** route (Tier-2 native desktop extension suite).
pub const NODE_GRAPH_SUITES: [ComponentMeta; 1] = [ComponentMeta {
    slug: "node-graph-canvas",
    en: "NodeGraph / FlowCanvas",
    zh: "双栖节点编排画布",
    category: "node-graph",
    version_tag: Some("New"),
    summary: "原生 GPU 节点编排引擎：内置 8 大旗舰创意场景（AI Agent、AI 视频生成、3D PBR 着色器、无限白板、游戏逻辑蓝图、120+ 虚拟化大图、工业 SCADA、多层嵌套 SubFlow），19 种纯矢量 Shape 自定义节点渲染器（nodrag/nowheel 隔离、全倍率等比缩放）、Floating 动态悬浮边、平行边偏移、Waypoints、Space/中键平移、Quick-Add、Ctrl+F 搜索跳转、DAG Trace Runner 与 FlowController 编程式控制；默认严格 0 FPS 静止。",
    when_to_use: WHEN_NODE_GRAPH,
    keywords: "node graph flow canvas video storyboard 3d pbr shader whiteboard sticky checklist blueprint scada subflow 120 virtualized floating edge quick add trace runner flow controller custom node renderer",
}];

pub fn is_node_graph_slug(slug: &str) -> bool {
    find_node_graph_meta(slug).is_some()
}

pub fn find_node_graph_meta(slug: &str) -> Option<&'static ComponentMeta> {
    NODE_GRAPH_SUITES.iter().find(|m| m.slug == slug)
}

pub fn render_node_graph_doc(slug: &str, s: &GalleryState, cx: &UiCtx) -> El {
    let meta = find_node_graph_meta(slug).unwrap_or(&NODE_GRAPH_SUITES[0]);
    canvas_doc::render(meta, s, cx)
}
