//! Data model, port typing, SubFlows, connection validation, JSON snapshots, and viewport math
//! for [`super::NodeGraph`].

use std::collections::HashSet;
use std::rc::Rc;

use antd_primitives::primitives::Slot;
use antd_tokens::types::hex;
use rune::Color;
use serde::{Deserialize, Serialize};

/// Hex string serialization helper for `rune::Color` inside `GraphNode::accent`.
mod color_hex_serde {
    use antd_tokens::types::{parse_hex, to_hex};
    use rune::Color;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S>(color: &Color, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&to_hex(*color))
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<Color, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        parse_hex(&raw).ok_or_else(|| serde::de::Error::custom(format!("invalid hex color: {raw}")))
    }
}

/// Edge attachment side of a node port `Handle`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HandlePosition {
    #[default]
    Left,
    Right,
    Top,
    Bottom,
}

impl HandlePosition {
    /// Outward unit normal vector of the handle side in world coordinates.
    pub const fn normal(self) -> [f32; 2] {
        match self {
            Self::Left => [-1.0, 0.0],
            Self::Right => [1.0, 0.0],
            Self::Top => [0.0, -1.0],
            Self::Bottom => [0.0, 1.0],
        }
    }

    /// Opposite edge side (used as default target anchor for live connection previews).
    pub const fn opposite(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
            Self::Top => Self::Bottom,
            Self::Bottom => Self::Top,
        }
    }
}

/// Visual/behavioral role of a [`GraphNode`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NodeKind {
    #[default]
    Standard,
    /// SubFlow parent container whose drag moves all descendant child nodes together.
    Group,
}

/// Built-in edge routing geometry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EdgeType {
    #[default]
    Bezier,
    SmoothStep,
    Step,
    Straight,
    /// Dynamic border-to-border anchor edge minimizing S-bends between offset nodes.
    Floating,
}

impl EdgeType {
    pub const fn next_cycle(self) -> Self {
        match self {
            Self::Bezier => Self::SmoothStep,
            Self::SmoothStep => Self::Step,
            Self::Step => Self::Straight,
            Self::Straight => Self::Floating,
            Self::Floating => Self::Bezier,
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::Bezier => "Bezier",
            Self::SmoothStep => "Smooth",
            Self::Step => "Step",
            Self::Straight => "Line",
            Self::Floating => "Float",
        }
    }
}

/// Optional drag-boundary constraint applied to a [`GraphNode`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum NodeExtent {
    #[default]
    Free,
    /// Clamps the node strictly inside its parent SubFlow group's inner padded bounds.
    Parent,
    /// Clamps the node inside an explicit world-space rectangle `[x, y, w, h]`.
    Bounds([f32; 4]),
}

fn default_true() -> bool {
    true
}

/// Arrowhead marker rendered at the target endpoint of a [`GraphEdge`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MarkerType {
    #[default]
    ArrowClosed,
    Arrow,
    None,
}

/// Canvas `<Background />` grid tiling variant.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BackgroundVariant {
    #[default]
    Dots,
    Lines,
    Cross,
}

impl BackgroundVariant {
    pub const fn next_cycle(self) -> Self {
        match self {
            Self::Dots => Self::Lines,
            Self::Lines => Self::Cross,
            Self::Cross => Self::Dots,
        }
    }
}

/// Corner anchor slot for declarative `<Panel />` overlays.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PanelPosition {
    #[default]
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// Declarative overlay panel mounted inside the canvas viewport corner.
#[derive(Clone)]
pub struct GraphPanel {
    pub position: PanelPosition,
    pub content: Slot,
}

/// Layered auto-layout direction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LayoutDirection {
    #[default]
    LeftToRight,
    TopToBottom,
}

/// Semantic data type carried by a node port and its connected edges.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PortDataType {
    #[default]
    Text,
    Vector,
    Json,
    Signal,
    Analog,
    Digital,
    Control,
    Alarm,
}

impl PortDataType {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Text => "TEXT",
            Self::Vector => "VEC",
            Self::Json => "JSON",
            Self::Signal => "SIG",
            Self::Analog => "4-20mA",
            Self::Digital => "BOOL",
            Self::Control => "CTRL",
            Self::Alarm => "ALM",
        }
    }

    pub fn color(self, dark: bool) -> Color {
        match (self, dark) {
            (Self::Text, true) => hex(0x69B1FF),
            (Self::Text, false) => hex(0x1677FF),
            (Self::Vector, true) => hex(0xB37FEB),
            (Self::Vector, false) => hex(0x722ED1),
            (Self::Json, true) => hex(0x5CDBD3),
            (Self::Json, false) => hex(0x13C2C2),
            (Self::Signal, true) => hex(0xFF9C6E),
            (Self::Signal, false) => hex(0xFA541C),
            (Self::Analog, true) => hex(0xFFC069),
            (Self::Analog, false) => hex(0xFA8C16),
            (Self::Digital, true) => hex(0x95DE64),
            (Self::Digital, false) => hex(0x52C41A),
            (Self::Control, true) => hex(0x85A5FF),
            (Self::Control, false) => hex(0x2F54EB),
            (Self::Alarm, true) => hex(0xFF7875),
            (Self::Alarm, false) => hex(0xFF4D4F),
        }
    }

    /// Strict typed port compatibility (`self == other`).
    pub const fn is_compatible_with(self, other: Self) -> bool {
        self as u8 == other as u8
    }
}

/// Direction of a node connection socket.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PortDirection {
    Input,
    Output,
}

/// Connection socket attached to a [`GraphNode`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodePort {
    pub id: String,
    pub label: String,
    pub direction: PortDirection,
    pub data_type: PortDataType,
    #[serde(default)]
    pub position: Option<HandlePosition>,
    /// Marks this port as an execution-flow pin rendered with a monochrome vector play glyph.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_exec: bool,
}

impl NodePort {
    pub fn input(id: impl Into<String>, label: impl Into<String>, data_type: PortDataType) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            direction: PortDirection::Input,
            data_type,
            position: None,
            is_exec: false,
        }
    }

    pub fn output(id: impl Into<String>, label: impl Into<String>, data_type: PortDataType) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            direction: PortDirection::Output,
            data_type,
            position: None,
            is_exec: false,
        }
    }

    /// Explicitly places this handle on one of the four node edges.
    pub fn at(mut self, position: HandlePosition) -> Self {
        self.position = Some(position);
        self
    }

    /// Marks this port as a Blueprint execution flow pin rendered with a crisp vector play glyph.
    pub fn exec_pin(mut self, is_exec: bool) -> Self {
        self.is_exec = is_exec;
        self
    }

    /// Resolved edge position (`Input -> Left`, `Output -> Right` when omitted).
    pub const fn resolved_position(&self) -> HandlePosition {
        match self.position {
            Some(pos) => pos,
            None => match self.direction {
                PortDirection::Input => HandlePosition::Left,
                PortDirection::Output => HandlePosition::Right,
            },
        }
    }
}

/// Execution / operational badge shown on a [`GraphNode`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NodeStatus {
    #[default]
    Idle,
    Running,
    Success,
    Warning,
    Error,
}

impl NodeStatus {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Idle => "IDLE",
            Self::Running => "RUN",
            Self::Success => "OK",
            Self::Warning => "WARN",
            Self::Error => "ERR",
        }
    }

    pub const fn next_cycle(self) -> Self {
        match self {
            Self::Idle => Self::Running,
            Self::Running => Self::Success,
            Self::Success => Self::Warning,
            Self::Warning => Self::Error,
            Self::Error => Self::Idle,
        }
    }

    pub fn color(self, dark: bool) -> Color {
        match (self, dark) {
            (Self::Idle, true) => hex(0x8C96A0),
            (Self::Idle, false) => hex(0x595959),
            (Self::Running, true) => hex(0x69B1FF),
            (Self::Running, false) => hex(0x1677FF),
            (Self::Success, true) => hex(0x73D13D),
            (Self::Success, false) => hex(0x389E0D),
            (Self::Warning, true) => hex(0xFFC53D),
            (Self::Warning, false) => hex(0xD48806),
            (Self::Error, true) => hex(0xFF7875),
            (Self::Error, false) => hex(0xCF1322),
        }
    }
}

/// Standard node card geometry constants in world coordinates.
pub const NODE_WIDTH: f32 = 166.0;
pub const NODE_ACCENT_BAR_H: f32 = 4.0;
pub const NODE_HEADER_H: f32 = 42.0;
pub const NODE_PORT_ROW_H: f32 = 26.0;
pub const NODE_BODY_PAD_Y: f32 = 8.0;
pub const NODE_BOTTOM_EXTRA_H: f32 = 4.0;
pub const NODE_MIN_WIDTH: f32 = 140.0;
pub const GROUP_MIN_WIDTH: f32 = 220.0;
pub const GROUP_MIN_HEIGHT: f32 = 140.0;
pub const GROUP_HEADER_H: f32 = 30.0;
pub const GROUP_COLLAPSED_WIDTH: f32 = 212.0;
pub const GROUP_COLLAPSED_HEIGHT: f32 = 46.0;

pub(crate) const NODE_HEADER_ROW_H: f32 = NODE_HEADER_H - NODE_ACCENT_BAR_H;
pub(crate) const NODE_HEADER_PAD_X: f32 = 8.0;
pub(crate) const NODE_HEADER_GAP: f32 = 4.0;
pub(crate) const NODE_TITLE_FONT: f32 = 12.0;
pub(crate) const NODE_TITLE_LH: f32 = 14.0;
pub(crate) const NODE_SUBTITLE_FONT: f32 = 9.5;
pub(crate) const NODE_SUBTITLE_LH: f32 = 12.0;
pub(crate) const NODE_STATUS_H: f32 = 16.0;
pub(crate) const NODE_STATUS_PAD_X: f32 = 4.5;
pub(crate) const NODE_STATUS_GAP: f32 = 3.0;
pub(crate) const NODE_STATUS_RADIUS: f32 = 3.0;
pub(crate) const NODE_STATUS_DOT: f32 = 4.5;
pub(crate) const NODE_STATUS_FONT: f32 = 8.5;
pub(crate) const NODE_STATUS_LH: f32 = 10.0;
pub(crate) const NODE_PORT_ROW_PAD_X: f32 = 10.0;
pub(crate) const NODE_PORT_ROW_GAP: f32 = 4.0;
pub(crate) const NODE_PORT_FONT: f32 = 10.5;
pub(crate) const NODE_PORT_LH: f32 = 13.0;
pub(crate) const GROUP_HEADER_PAD_X: f32 = 10.0;
pub(crate) const GROUP_HEADER_GAP: f32 = 6.0;
pub(crate) const GROUP_TITLE_FONT: f32 = 11.5;
pub(crate) const GROUP_TITLE_LH: f32 = 14.0;
pub(crate) const GROUP_BADGE_FONT: f32 = 10.0;
pub(crate) const GROUP_BADGE_LH: f32 = 12.0;
pub(crate) const HANDLE_DOT_SIZE: f32 = 10.0;
pub(crate) const HANDLE_DOT_SNAP_SIZE: f32 = 13.0;
pub(crate) const HANDLE_INNER_SIZE: f32 = 4.0;
pub(crate) const HANDLE_INNER_SNAP_SIZE: f32 = 5.0;
pub(crate) const HANDLE_HIT_WORLD: f32 = 16.0;
pub(crate) const HANDLE_HIT_MIN_PX: f32 = 14.0;
pub(crate) const EDGE_STROKE_WORLD: f32 = 1.9;
pub(crate) const EDGE_STROKE_MIN_PX: f32 = 1.1;
pub(crate) const EDGE_CAPSULE_H: f32 = 18.0;
pub(crate) const EDGE_CAPSULE_PAD_X: f32 = 6.0;
pub(crate) const EDGE_CAPSULE_GAP: f32 = 4.0;
pub(crate) const EDGE_CAPSULE_RADIUS: f32 = 9.0;
pub(crate) const EDGE_CAPSULE_FONT: f32 = 9.5;
pub(crate) const EDGE_CAPSULE_LH: f32 = 12.0;
pub(crate) const EDGE_CAPSULE_BTN_H: f32 = 13.0;

/// Scales a world-space font size by `zoom` with a safe shaping floor (`2.5px`) for extreme zoom-out.
pub fn scale_font(base: f32, zoom: f32) -> f32 {
    (base * zoom).max(2.5)
}

/// Scales a world-space line height by `zoom` with a safe floor (`3.0px`) for extreme zoom-out.
pub fn scale_lh(base_lh: f32, zoom: f32) -> f32 {
    (base_lh * zoom).max(3.0)
}

/// Applies theme box shadows scaled proportionally by `zoom` in world space.
pub(crate) fn apply_scaled_shadow(
    mut el: rune::El,
    shadows: &[rune::Shadow],
    zoom: f32,
) -> rune::El {
    let z = zoom.clamp(0.25, 2.5);
    for s in shadows {
        el = el.box_shadow(rune::Shadow {
            x: s.x * z,
            y: s.y * z,
            blur: s.blur * z,
            spread: s.spread * z,
            color: s.color,
            inset: s.inset,
        });
    }
    el
}

/// Single draggable/resizable node or SubFlow group container inside a [`GraphDocument`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GraphNode {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub category: String,
    #[serde(with = "color_hex_serde")]
    pub accent: Color,
    pub status: NodeStatus,
    pub x: f32,
    pub y: f32,
    pub inputs: Vec<NodePort>,
    pub outputs: Vec<NodePort>,
    pub params: Vec<(String, String)>,
    #[serde(default)]
    pub kind: NodeKind,
    #[serde(default)]
    pub parent_id: Option<String>,
    #[serde(default)]
    pub width: Option<f32>,
    #[serde(default)]
    pub height: Option<f32>,
    /// Optional custom renderer key matched against `NodeGraph::with_node_renderer`.
    #[serde(default)]
    pub node_type: Option<String>,
    /// Optional world-space height reserved below standard port rows for custom node body UI.
    #[serde(default)]
    pub custom_body_height: Option<f32>,
    #[serde(default = "default_true")]
    pub draggable: bool,
    #[serde(default = "default_true")]
    pub selectable: bool,
    #[serde(default = "default_true")]
    pub connectable: bool,
    #[serde(default = "default_true")]
    pub deletable: bool,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub z_index_override: Option<i32>,
    #[serde(default)]
    pub extent: NodeExtent,
    /// Anchor origin fraction inside `[0.0, 1.0]` (`[0.0, 0.0]` = top-left, `[0.5, 0.5]` = center).
    #[serde(default)]
    pub node_origin: [f32; 2],
    /// When `true` on a `NodeKind::Group`, collapses children into a compact summary card.
    #[serde(default)]
    pub collapsed: bool,
}

impl Default for GraphNode {
    fn default() -> Self {
        Self {
            id: String::new(),
            title: String::new(),
            subtitle: String::new(),
            category: String::new(),
            accent: hex(0x1677FF),
            status: NodeStatus::Idle,
            x: 0.0,
            y: 0.0,
            inputs: Vec::new(),
            outputs: Vec::new(),
            params: Vec::new(),
            kind: NodeKind::Standard,
            parent_id: None,
            width: None,
            height: None,
            node_type: None,
            custom_body_height: None,
            draggable: true,
            selectable: true,
            connectable: true,
            deletable: true,
            hidden: false,
            z_index_override: None,
            extent: NodeExtent::Free,
            node_origin: [0.0, 0.0],
            collapsed: false,
        }
    }
}

impl GraphNode {
    pub fn is_group(&self) -> bool {
        self.kind == NodeKind::Group
    }

    pub fn is_collapsed_group(&self) -> bool {
        self.is_group() && self.collapsed
    }

    pub fn min_width(&self) -> f32 {
        if self.is_collapsed_group() {
            GROUP_COLLAPSED_WIDTH
        } else if self.is_group() {
            GROUP_MIN_WIDTH
        } else {
            NODE_MIN_WIDTH
        }
    }

    /// World-space height occupied by the Left/Right port row section below the node header.
    pub fn ports_section_height(&self) -> f32 {
        if self.is_group() {
            return 0.0;
        }
        let left_count = self
            .inputs
            .iter()
            .chain(&self.outputs)
            .filter(|p| p.resolved_position() == HandlePosition::Left)
            .count();
        let right_count = self
            .inputs
            .iter()
            .chain(&self.outputs)
            .filter(|p| p.resolved_position() == HandlePosition::Right)
            .count();
        if self.custom_body_height.is_some() && left_count == 0 && right_count == 0 {
            0.0
        } else {
            let port_rows = left_count.max(right_count).max(1);
            NODE_BODY_PAD_Y * 2.0 + port_rows as f32 * NODE_PORT_ROW_H
        }
    }

    pub fn default_height(&self) -> f32 {
        if self.is_collapsed_group() {
            GROUP_COLLAPSED_HEIGHT
        } else if self.is_group() {
            GROUP_MIN_HEIGHT
        } else {
            let base_ports_h = self.ports_section_height();
            let custom_h = self.custom_body_height.unwrap_or(0.0).max(0.0);
            // Exact match with `nodes.rs`: `4px` accent + `38px` header + ports + optional custom body + `4px`.
            NODE_HEADER_H + base_ports_h + custom_h + NODE_BOTTOM_EXTRA_H
        }
    }

    pub fn min_height(&self) -> f32 {
        self.default_height()
    }

    pub fn width(&self) -> f32 {
        if self.is_collapsed_group() {
            return GROUP_COLLAPSED_WIDTH;
        }
        let base = if self.is_group() {
            GROUP_MIN_WIDTH
        } else {
            NODE_WIDTH
        };
        self.width.unwrap_or(base).max(self.min_width())
    }

    pub fn height(&self) -> f32 {
        if self.is_collapsed_group() {
            return GROUP_COLLAPSED_HEIGHT;
        }
        self.height
            .unwrap_or_else(|| self.default_height())
            .max(self.min_height())
    }

    /// World-space top-left corner after applying `node_origin`.
    pub fn top_left_world(&self) -> [f32; 2] {
        [
            self.x - self.node_origin[0] * self.width(),
            self.y - self.node_origin[1] * self.height(),
        ]
    }

    pub fn rect_world(&self) -> [f32; 4] {
        let [tlx, tly] = self.top_left_world();
        [tlx, tly, self.width(), self.height()]
    }

    pub fn all_ports(&self) -> impl Iterator<Item = &NodePort> {
        self.inputs.iter().chain(self.outputs.iter())
    }

    /// Returns `(world_xy, side, direction, data_type)` for the given port ID, accurately matching
    /// border-mounted `Handle` sockets on Left/Right/Top/Bottom edges.
    pub fn port_world_pos_with_side(
        &self,
        port_id: &str,
    ) -> Option<([f32; 2], HandlePosition, PortDirection, PortDataType)> {
        let target = self.all_ports().find(|p| p.id == port_id)?;
        let side = target.resolved_position();
        let mut side_idx = 0usize;
        let mut side_count = 0usize;
        for p in self.all_ports() {
            if p.resolved_position() == side {
                if p.id == port_id {
                    side_idx = side_count;
                }
                side_count += 1;
            }
        }
        let [tlx, tly] = self.top_left_world();
        let w = self.width();
        let h = self.height();
        let pos = match side {
            HandlePosition::Left => {
                let py = tly + NODE_HEADER_H + NODE_BODY_PAD_Y + (side_idx as f32 + 0.5) * NODE_PORT_ROW_H;
                [tlx, py.min(tly + h - 8.0)]
            }
            HandlePosition::Right => {
                let py = tly + NODE_HEADER_H + NODE_BODY_PAD_Y + (side_idx as f32 + 0.5) * NODE_PORT_ROW_H;
                [tlx + w, py.min(tly + h - 8.0)]
            }
            HandlePosition::Top => {
                let frac = (side_idx as f32 + 1.0) / (side_count as f32 + 1.0);
                [tlx + w * frac, tly]
            }
            HandlePosition::Bottom => {
                let frac = (side_idx as f32 + 1.0) / (side_count as f32 + 1.0);
                [tlx + w * frac, tly + h]
            }
        };
        Some((pos, side, target.direction, target.data_type))
    }

    pub fn port_screen_pos_with_side(
        &self,
        port_id: &str,
        vp: GraphViewport,
    ) -> Option<([f32; 2], HandlePosition, PortDirection, PortDataType)> {
        self.port_world_pos_with_side(port_id)
            .map(|(pt, side, dir, ty)| (vp.world_to_screen(pt), side, dir, ty))
    }

    pub fn port_world_pos(&self, port_id: &str) -> Option<([f32; 2], PortDirection, PortDataType)> {
        self.port_world_pos_with_side(port_id)
            .map(|(pt, _, dir, ty)| (pt, dir, ty))
    }
}

/// Directed edge linking an output port to an input port.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GraphEdge {
    pub id: String,
    pub from_node: String,
    pub from_port: String,
    pub to_node: String,
    pub to_port: String,
    pub label: String,
    pub data_type: PortDataType,
    #[serde(default)]
    pub edge_type: Option<EdgeType>,
    #[serde(default)]
    pub marker_end: MarkerType,
    #[serde(default)]
    pub animated: bool,
    /// Optional user-defined world-space control points inserted along the edge curve.
    #[serde(default)]
    pub waypoints: Vec<[f32; 2]>,
    /// Optional custom edge renderer key matched against `NodeGraph::with_edge_renderer`.
    #[serde(default)]
    pub edge_renderer_type: Option<String>,
}

impl Default for GraphEdge {
    fn default() -> Self {
        Self {
            id: String::new(),
            from_node: String::new(),
            from_port: String::new(),
            to_node: String::new(),
            to_port: String::new(),
            label: String::new(),
            data_type: PortDataType::Text,
            edge_type: None,
            marker_end: MarkerType::ArrowClosed,
            animated: false,
            waypoints: Vec::new(),
            edge_renderer_type: None,
        }
    }
}

/// Candidate edge passed to [`ConnectionValidatorFn`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConnectionCandidate {
    pub from_node: String,
    pub from_port: String,
    pub from_type: PortDataType,
    pub to_node: String,
    pub to_port: String,
    pub to_type: PortDataType,
}

/// Optional user-supplied predicate controlling which edges may be created or reconnected.
pub type ConnectionValidatorFn = Rc<dyn Fn(&GraphDocument, &ConnectionCandidate) -> bool>;

/// Active single- or multi-selection synchronized with `<NodeToolbar />` and Inspector.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum GraphSelection {
    #[default]
    None,
    Node(String),
    Edge(String),
    Multi {
        nodes: Vec<String>,
        edges: Vec<String>,
    },
}

impl GraphSelection {
    pub fn is_empty(&self) -> bool {
        match self {
            Self::None => true,
            Self::Node(_) | Self::Edge(_) => false,
            Self::Multi { nodes, edges } => nodes.is_empty() && edges.is_empty(),
        }
    }

    pub fn from_sets(mut nodes: Vec<String>, mut edges: Vec<String>) -> Self {
        nodes.sort();
        nodes.dedup();
        edges.sort();
        edges.dedup();
        match (nodes.len(), edges.len()) {
            (0, 0) => Self::None,
            (1, 0) => Self::Node(nodes.pop().unwrap()),
            (0, 1) => Self::Edge(edges.pop().unwrap()),
            _ => Self::Multi { nodes, edges },
        }
    }

    pub fn contains_node(&self, id: &str) -> bool {
        match self {
            Self::Node(nid) => nid == id,
            Self::Multi { nodes, .. } => nodes.iter().any(|n| n == id),
            _ => false,
        }
    }

    pub fn contains_edge(&self, id: &str) -> bool {
        match self {
            Self::Edge(eid) => eid == id,
            Self::Multi { edges, .. } => edges.iter().any(|e| e == id),
            _ => false,
        }
    }

    pub fn single_node(&self) -> Option<&str> {
        match self {
            Self::Node(id) => Some(id.as_str()),
            _ => None,
        }
    }

    pub fn single_edge(&self) -> Option<&str> {
        match self {
            Self::Edge(id) => Some(id.as_str()),
            _ => None,
        }
    }

    pub fn selected_nodes(&self) -> Vec<String> {
        match self {
            Self::Node(id) => vec![id.clone()],
            Self::Multi { nodes, .. } => nodes.clone(),
            _ => Vec::new(),
        }
    }

    pub fn selected_edges(&self) -> Vec<String> {
        match self {
            Self::Edge(id) => vec![id.clone()],
            Self::Multi { edges, .. } => edges.clone(),
            _ => Vec::new(),
        }
    }

    pub fn toggle_node(&mut self, id: &str) {
        let mut nodes = self.selected_nodes();
        let edges = self.selected_edges();
        if let Some(pos) = nodes.iter().position(|n| n == id) {
            nodes.remove(pos);
        } else {
            nodes.push(id.to_owned());
        }
        *self = Self::from_sets(nodes, edges);
    }

    pub fn toggle_edge(&mut self, id: &str) {
        let nodes = self.selected_nodes();
        let mut edges = self.selected_edges();
        if let Some(pos) = edges.iter().position(|e| e == id) {
            edges.remove(pos);
        } else {
            edges.push(id.to_owned());
        }
        *self = Self::from_sets(nodes, edges);
    }

    /// Returns a selection retaining only node/edge IDs that still exist in `doc`.
    pub fn retain_existing(&self, doc: &GraphDocument) -> Self {
        let nodes: Vec<String> = self
            .selected_nodes()
            .into_iter()
            .filter(|id| doc.nodes.iter().any(|n| n.id == *id))
            .collect();
        let edges: Vec<String> = self
            .selected_edges()
            .into_iter()
            .filter(|id| doc.edges.iter().any(|e| e.id == *id))
            .collect();
        Self::from_sets(nodes, edges)
    }
}

/// Pan / zoom / snap-grid viewport state for [`super::NodeGraph`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct GraphViewport {
    pub pan_x: f32,
    pub pan_y: f32,
    pub zoom: f32,
    pub snap_grid: bool,
    pub grid_size: f32,
}

impl Default for GraphViewport {
    fn default() -> Self {
        Self {
            pan_x: 24.0,
            pan_y: 44.0,
            zoom: 1.0,
            snap_grid: true,
            grid_size: 20.0,
        }
    }
}

impl GraphViewport {
    pub fn world_to_screen(self, pt: [f32; 2]) -> [f32; 2] {
        [pt[0] * self.zoom + self.pan_x, pt[1] * self.zoom + self.pan_y]
    }

    pub fn screen_to_world(self, pt: [f32; 2]) -> [f32; 2] {
        let z = self.zoom.max(0.25);
        [(pt[0] - self.pan_x) / z, (pt[1] - self.pan_y) / z]
    }

    pub fn clamped_zoom(z: f32) -> f32 {
        z.clamp(0.25, 2.5)
    }

    /// Zooms to `target_zoom` keeping the world point under `screen_pt` stationary on screen.
    pub fn zoom_at_screen_point(self, screen_pt: [f32; 2], target_zoom: f32) -> Self {
        let next_zoom = Self::clamped_zoom(target_zoom);
        let world = self.screen_to_world(screen_pt);
        Self {
            pan_x: screen_pt[0] - world[0] * next_zoom,
            pan_y: screen_pt[1] - world[1] * next_zoom,
            zoom: next_zoom,
            ..self
        }
    }
}

/// Complete editable node-graph document with JSON snapshot serialization.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GraphDocument {
    pub name: String,
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
}

impl GraphDocument {
    /// Serializes the document to formatted JSON.
    pub fn to_json_pretty(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }

    /// Deserializes a document from JSON.
    pub fn from_json(json: &str) -> Result<Self, String> {
        serde_json::from_str(json).map_err(|e| e.to_string())
    }

    /// Returns the world-space bounding rectangle `[x, y, w, h]` enclosing all visible nodes.
    pub fn world_bounds(&self) -> Option<[f32; 4]> {
        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        let mut any = false;
        for n in &self.nodes {
            if self.is_node_effectively_hidden(&n.id) {
                continue;
            }
            any = true;
            let [x, y, w, h] = n.rect_world();
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x + w);
            max_y = max_y.max(y + h);
        }
        any.then_some([min_x, min_y, (max_x - min_x).max(1.0), (max_y - min_y).max(1.0)])
    }

    /// Returns the topmost (shallowest) collapsed ancestor group containing `node_id`, if any.
    pub fn collapsed_ancestor_of(&self, node_id: &str) -> Option<String> {
        let mut seen = HashSet::new();
        let mut cur = self.nodes.iter().find(|n| n.id == node_id)?.parent_id.as_deref();
        let mut topmost_collapsed: Option<String> = None;
        while let Some(pid) = cur {
            if !seen.insert(pid) {
                break;
            }
            let Some(parent) = self.nodes.iter().find(|n| n.id == pid) else {
                break;
            };
            if parent.is_collapsed_group() {
                topmost_collapsed = Some(parent.id.clone());
            }
            cur = parent.parent_id.as_deref();
        }
        topmost_collapsed
    }

    /// Returns `true` when `node_id` is explicitly hidden or nested inside a collapsed group.
    pub fn is_node_effectively_hidden(&self, node_id: &str) -> bool {
        let Some(node) = self.nodes.iter().find(|n| n.id == node_id) else {
            return true;
        };
        node.hidden || self.collapsed_ancestor_of(node_id).is_some()
    }

    /// Counts non-group, non-explicitly-hidden descendants belonging to `group_id`.
    pub fn collapsed_descendant_count(&self, group_id: &str) -> usize {
        self.descendant_node_ids(&[group_id.to_owned()])
            .into_iter()
            .filter(|id| id != group_id)
            .filter(|id| {
                self.nodes
                    .iter()
                    .find(|n| &n.id == id)
                    .is_some_and(|n| !n.is_group() && !n.hidden)
            })
            .count()
    }

    /// Clamps `node`'s world position to respect `node.extent` (`Parent` or explicit `Bounds`).
    pub fn clamp_node_to_extent(&self, node: &mut GraphNode) {
        let w = node.width();
        let h = node.height();
        let [mut tlx, mut tly] = node.top_left_world();
        match node.extent {
            NodeExtent::Free => return,
            NodeExtent::Parent => {
                let Some(pid) = node.parent_id.as_deref() else {
                    return;
                };
                let Some(parent) = self.nodes.iter().find(|n| n.id == pid) else {
                    return;
                };
                let [px, py, pw, ph] = parent.rect_world();
                let min_x = px + 10.0;
                let max_x = (px + pw - 10.0 - w).max(min_x);
                let min_y = py + GROUP_HEADER_H + 8.0;
                let max_y = (py + ph - 10.0 - h).max(min_y);
                tlx = tlx.clamp(min_x, max_x);
                tly = tly.clamp(min_y, max_y);
            }
            NodeExtent::Bounds([bx, by, bw, bh]) => {
                let min_x = bx;
                let max_x = (bx + bw - w).max(min_x);
                let min_y = by;
                let max_y = (by + bh - h).max(min_y);
                tlx = tlx.clamp(min_x, max_x);
                tly = tly.clamp(min_y, max_y);
            }
        }
        node.x = tlx + node.node_origin[0] * w;
        node.y = tly + node.node_origin[1] * h;
    }

    /// Collects `roots` plus every descendant node reachable via `parent_id`, avoiding cycles.
    pub fn descendant_node_ids(&self, roots: &[String]) -> Vec<String> {
        let mut set: HashSet<String> = roots.iter().cloned().collect();
        let mut changed = true;
        while changed {
            changed = false;
            for n in &self.nodes {
                if let Some(pid) = &n.parent_id
                    && set.contains(pid)
                    && set.insert(n.id.clone())
                {
                    changed = true;
                }
            }
        }
        let mut out: Vec<String> = set.into_iter().collect();
        out.sort();
        out
    }

    /// Validates whether `cand` is allowed under built-in rules (no self-loop, output->input,
    /// no duplicate edge ignoring `ignore_edge_id`, matching [`PortDataType`]) and an optional
    /// user predicate.
    pub fn validate_connection(
        &self,
        cand: &ConnectionCandidate,
        ignore_edge_id: Option<&str>,
        custom: Option<&ConnectionValidatorFn>,
    ) -> bool {
        if cand.from_node == cand.to_node {
            return false;
        }
        let Some(from_n) = self.nodes.iter().find(|n| n.id == cand.from_node) else {
            return false;
        };
        let Some(to_n) = self.nodes.iter().find(|n| n.id == cand.to_node) else {
            return false;
        };
        if !from_n.connectable
            || !to_n.connectable
            || self.is_node_effectively_hidden(&from_n.id)
            || self.is_node_effectively_hidden(&to_n.id)
        {
            return false;
        }
        let Some(from_p) = from_n.all_ports().find(|p| p.id == cand.from_port) else {
            return false;
        };
        let Some(to_p) = to_n.all_ports().find(|p| p.id == cand.to_port) else {
            return false;
        };
        if from_p.direction != PortDirection::Output || to_p.direction != PortDirection::Input {
            return false;
        }
        if !from_p.data_type.is_compatible_with(to_p.data_type) {
            return false;
        }
        let dup = self.edges.iter().any(|e| {
            Some(e.id.as_str()) != ignore_edge_id
                && e.from_node == cand.from_node
                && e.from_port == cand.from_port
                && e.to_node == cand.to_node
                && e.to_port == cand.to_port
        });
        if dup {
            return false;
        }
        if let Some(pred) = custom {
            return pred(self, cand);
        }
        true
    }
}

/// Built-in flagship presets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NodeGraphPreset {
    #[default]
    AiAgentWorkflow,
    AiVideoPipeline,
    Procedural3DModeling,
    InfiniteWhiteboard,
    GameLogicBlueprint,
    LargeBlueprint120,
    ScadaProcessFlow,
    SubFlowPipeline,
}

impl NodeGraphPreset {
    /// Returns all 8 built-in flagship presets in showcase display order.
    pub const fn all() -> [Self; 8] {
        [
            Self::AiAgentWorkflow,
            Self::AiVideoPipeline,
            Self::Procedural3DModeling,
            Self::InfiniteWhiteboard,
            Self::GameLogicBlueprint,
            Self::LargeBlueprint120,
            Self::ScadaProcessFlow,
            Self::SubFlowPipeline,
        ]
    }

    /// Returns a preset's recommended default edge routing style, if specialized.
    pub const fn recommended_edge_type(self) -> Option<EdgeType> {
        match self {
            Self::InfiniteWhiteboard => Some(EdgeType::Floating),
            _ => None,
        }
    }

    /// Returns `true` when this preset automatically enables viewport culling virtualization.
    pub const fn auto_virtualize(self) -> bool {
        matches!(self, Self::LargeBlueprint120)
    }
}

/// Snaps a world coordinate value to the nearest grid increment when enabled.
pub fn snap_to_grid(value: f32, enabled: bool, grid_size: f32) -> f32 {
    if !enabled || grid_size <= 1.0 {
        value
    } else {
        (value / grid_size).round() * grid_size
    }
}

/// Safe canvas-local padding and overlay keep-out rectangles used by
/// [`compute_fit_viewport_with_insets`].
#[derive(Clone, Debug, PartialEq)]
pub struct FitViewportInsets {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
    /// Canvas-local rectangles `[x, y, w, h]` occupied by floating overlays
    /// (`<MiniMap />`, `<Controls />`, corner `<Panel />` chips).
    pub avoid_rects: Vec<[f32; 4]>,
}

impl Default for FitViewportInsets {
    fn default() -> Self {
        Self {
            top: 28.0,
            right: 28.0,
            bottom: 32.0,
            left: 28.0,
            avoid_rects: Vec::new(),
        }
    }
}

/// Computes a centered pan & zoom viewport framing all nodes inside `(canvas_w, canvas_h)`.
pub fn compute_fit_viewport(
    doc: &GraphDocument,
    canvas_w: f32,
    canvas_h: f32,
    current: GraphViewport,
) -> GraphViewport {
    compute_fit_viewport_with_insets(doc, canvas_w, canvas_h, current, &FitViewportInsets::default())
}

fn fit_in_box(
    bounds: [f32; 4],
    box_rect: [f32; 4],
    current: GraphViewport,
) -> GraphViewport {
    let [min_x, min_y, bw, bh] = bounds;
    let [bx, by, box_w, box_h] = box_rect;
    let usable_w = box_w.max(80.0);
    let usable_h = box_h.max(80.0);
    let zoom = GraphViewport::clamped_zoom((usable_w / bw).min(usable_h / bh).min(1.0));
    let pan_x = bx + (usable_w - bw * zoom) * 0.5 - min_x * zoom;
    let pan_y = by + (usable_h - bh * zoom) * 0.5 - min_y * zoom;
    GraphViewport {
        pan_x,
        pan_y,
        zoom,
        ..current
    }
}

fn rect_overlap_area(a: [f32; 4], b: [f32; 4]) -> f32 {
    let x0 = a[0].max(b[0]);
    let y0 = a[1].max(b[1]);
    let x1 = (a[0] + a[2]).min(b[0] + b[2]);
    let y1 = (a[1] + a[3]).min(b[1] + b[3]);
    (x1 - x0).max(0.0) * (y1 - y0).max(0.0)
}

fn nodes_avoid_overlap_area(doc: &GraphDocument, vp: GraphViewport, avoid_rects: &[[f32; 4]]) -> f32 {
    let mut area = 0.0_f32;
    for n in &doc.nodes {
        if doc.is_node_effectively_hidden(&n.id) {
            continue;
        }
        let [nx, ny, nw, nh] = n.rect_world();
        let nr = [
            nx * vp.zoom + vp.pan_x,
            ny * vp.zoom + vp.pan_y,
            nw * vp.zoom,
            nh * vp.zoom,
        ];
        for &ar in avoid_rects {
            area += rect_overlap_area(nr, ar);
        }
    }
    area
}

/// Computes a centered pan & zoom viewport respecting `insets` and avoiding floating overlay
/// corner rectangles while maximizing readable zoom.
pub fn compute_fit_viewport_with_insets(
    doc: &GraphDocument,
    canvas_w: f32,
    canvas_h: f32,
    current: GraphViewport,
    insets: &FitViewportInsets,
) -> GraphViewport {
    let Some(bounds) = doc.world_bounds() else {
        return GraphViewport {
            pan_x: 24.0,
            pan_y: 44.0,
            zoom: 1.0,
            ..current
        };
    };
    if canvas_w <= 40.0 || canvas_h <= 40.0 {
        return GraphViewport {
            pan_x: 24.0,
            pan_y: 44.0,
            zoom: 1.0,
            ..current
        };
    }

    let base_x0 = insets.left.max(8.0);
    let base_y0 = insets.top.max(8.0);
    let base_x1 = (canvas_w - insets.right.max(8.0)).max(base_x0 + 80.0);
    let base_y1 = (canvas_h - insets.bottom.max(8.0)).max(base_y0 + 80.0);
    let base_vp = fit_in_box(bounds, [base_x0, base_y0, base_x1 - base_x0, base_y1 - base_y0], current);

    if insets.avoid_rects.is_empty()
        || nodes_avoid_overlap_area(doc, base_vp, &insets.avoid_rects) <= 0.5
    {
        return base_vp;
    }

    // Explore trimming one axis per overlapping corner overlay to keep the highest readable zoom
    // with zero node-vs-overlay overlap.
    let mut best_clean: Option<GraphViewport> = None;
    let mut best_fallback = (nodes_avoid_overlap_area(doc, base_vp, &insets.avoid_rects), base_vp);
    let count = insets.avoid_rects.len().min(6);
    let total_masks = 1usize << count;
    let pad_gap = 10.0_f32;
    let cx = canvas_w * 0.5;
    let cy = canvas_h * 0.5;

    for mask in 0..total_masks {
        let mut x0 = base_x0;
        let mut y0 = base_y0;
        let mut x1 = base_x1;
        let mut y1 = base_y1;
        let mut valid_box = true;

        for (i, ar) in insets.avoid_rects.iter().take(count).enumerate() {
            let trim_vertical = ((mask >> i) & 1) == 1;
            let ar_cx = ar[0] + ar[2] * 0.5;
            let ar_cy = ar[1] + ar[3] * 0.5;
            if trim_vertical {
                if ar_cy < cy {
                    y0 = y0.max(ar[1] + ar[3] + pad_gap);
                } else {
                    y1 = y1.min(ar[1] - pad_gap);
                }
            } else if ar_cx < cx {
                x0 = x0.max(ar[0] + ar[2] + pad_gap);
            } else {
                x1 = x1.min(ar[0] - pad_gap);
            }
            if x1 - x0 < 120.0 || y1 - y0 < 120.0 {
                valid_box = false;
                break;
            }
        }
        if !valid_box {
            continue;
        }
        let cand = fit_in_box(bounds, [x0, y0, x1 - x0, y1 - y0], current);
        let ov = nodes_avoid_overlap_area(doc, cand, &insets.avoid_rects);
        if ov <= 0.5 {
            if best_clean.is_none_or(|b| cand.zoom > b.zoom + 1e-4) {
                best_clean = Some(cand);
            }
        } else if ov + 1.0 < best_fallback.0
            || ((ov - best_fallback.0).abs() <= 1.0 && cand.zoom > best_fallback.1.zoom)
        {
            best_fallback = (ov, cand);
        }
    }

    best_clean.unwrap_or(best_fallback.1)
}

/// Clamps viewport panning so at least an edge margin of the graph remains reachable inside the
/// canvas viewport (`MiniMap` drag, pan, and wheel zoom guard).
pub fn clamp_viewport_pan(
    doc: &GraphDocument,
    canvas_w: f32,
    canvas_h: f32,
    vp: GraphViewport,
) -> GraphViewport {
    let Some([min_x, min_y, bw, bh]) = doc.world_bounds() else {
        return vp;
    };
    if canvas_w <= 40.0 || canvas_h <= 40.0 {
        return vp;
    }
    let edge_x = 88.0_f32.min(canvas_w * 0.35);
    let edge_y = 68.0_f32.min(canvas_h * 0.35);
    let max_x = min_x + bw;
    let max_y = min_y + bh;
    let pan_x_min = edge_x - max_x * vp.zoom;
    let pan_x_max = canvas_w - edge_x - min_x * vp.zoom;
    let pan_y_min = edge_y - max_y * vp.zoom;
    let pan_y_max = canvas_h - edge_y - min_y * vp.zoom;
    GraphViewport {
        pan_x: vp.pan_x.clamp(pan_x_min.min(pan_x_max), pan_x_min.max(pan_x_max)),
        pan_y: vp.pan_y.clamp(pan_y_min.min(pan_y_max), pan_y_min.max(pan_y_max)),
        ..vp
    }
}

/// Fraction (`0.0..=1.0`) of the graph's screen-space bounding box currently visible inside
/// `[0, 0, canvas_w, canvas_h]`.
pub fn graph_visible_ratio(
    doc: &GraphDocument,
    canvas_w: f32,
    canvas_h: f32,
    vp: GraphViewport,
) -> f32 {
    let Some([min_x, min_y, bw, bh]) = doc.world_bounds() else {
        return 1.0;
    };
    if canvas_w <= 1.0 || canvas_h <= 1.0 {
        return 1.0;
    }
    let sx0 = min_x * vp.zoom + vp.pan_x;
    let sy0 = min_y * vp.zoom + vp.pan_y;
    let sw = (bw * vp.zoom).max(1.0);
    let sh = (bh * vp.zoom).max(1.0);
    let inter = rect_overlap_area([sx0, sy0, sw, sh], [0.0, 0.0, canvas_w, canvas_h]);
    (inter / (sw * sh)).clamp(0.0, 1.0)
}

/// Axis-aligned rectangle overlap test (`[x, y, w, h]`).
pub fn rects_intersect(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] <= b[0] + b[2] && a[0] + a[2] >= b[0] && a[1] <= b[1] + b[3] && a[1] + a[3] >= b[1]
}
