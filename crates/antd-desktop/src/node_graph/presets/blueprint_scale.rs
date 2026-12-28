//! Blueprint & scale presets: **Game Logic Blueprint** and
//! **120+ Node Large Topology Blueprint** (virtualization & performance benchmark scene).

use std::rc::Rc;

use antd_tokens::types::hex;

use super::super::custom::MinimapNodeColorFn;
use super::super::model::{
    EdgeType, GraphDocument, GraphNode, NodeKind, NodePort, NodeStatus, PortDataType,
};
use super::std_edge;

/// **Game Logic Blueprint**: Exec (`Control`) + typed data ports
/// (`Float/Analog`, `Vec3/Vector`, `Bool/Digital`, `Actor/Json`), collapsible Macro SubFlow group,
/// and bidirectional parallel state feedback edge pair.
pub fn game_logic_blueprint_preset(is_zh: bool) -> GraphDocument {
    let nodes = vec![
        GraphNode {
            id: "bp-tick".into(),
            title: "Event OnTick".into(),
            subtitle: if is_zh { "主循环触发器" } else { "Frame Event" }.into(),
            category: "Event".into(),
            accent: hex(0xFF4D4F),
            status: NodeStatus::Success,
            x: 20.0,
            y: 136.0,
            outputs: vec![
                NodePort::output("exec", "Exec", PortDataType::Control).exec_pin(true),
                NodePort::output("dt", "DeltaTime", PortDataType::Analog),
            ],
            params: vec![("rate".into(), "60 Hz".into())],
            kind: NodeKind::Standard,
            width: Some(192.0),
            node_type: Some("bp_const_chip".into()),
            custom_body_height: Some(36.0),
            ..GraphNode::default()
        },
        GraphNode {
            id: "bp-raycast".into(),
            title: "LineTrace / RayCast".into(),
            subtitle: if is_zh { "视线碰撞检测" } else { "Visibility Channel" }.into(),
            category: "Physics".into(),
            accent: hex(0x1677FF),
            status: NodeStatus::Running,
            x: 332.0,
            y: 116.0,
            inputs: vec![
                NodePort::input("exec_in", "Exec", PortDataType::Control).exec_pin(true),
                NodePort::input("len", "Dist", PortDataType::Analog),
            ],
            outputs: vec![
                NodePort::output("exec_out", "Exec", PortDataType::Control).exec_pin(true),
                NodePort::output("has_hit", "HasHit", PortDataType::Digital),
                NodePort::output("hits", "HitActors", PortDataType::Json),
                NodePort::output("impact", "Vec3 Pos", PortDataType::Vector),
            ],
            params: vec![("range".into(), "1000".into()), ("channel".into(), "ECC_Pawn".into())],
            kind: NodeKind::Standard,
            width: Some(206.0),
            node_type: Some("bp_const_chip".into()),
            custom_body_height: Some(36.0),
            ..GraphNode::default()
        },
        GraphNode {
            id: "bp-grp-combat".into(),
            title: if is_zh { "Combat Logic Macro 战斗宏" } else { "Combat Logic Macro" }.into(),
            subtitle: if is_zh { "可一键折叠展开的宏分组" } else { "Collapsible Blueprint Macro" }.into(),
            category: "Macro".into(),
            accent: hex(0x722ED1),
            status: NodeStatus::Running,
            x: 610.0,
            y: 20.0,
            params: vec![("macro_type".into(), "Combat".into())],
            kind: NodeKind::Group,
            width: Some(786.0),
            height: Some(572.0),
            ..GraphNode::default()
        },
        GraphNode {
            id: "bp-branch".into(),
            title: "Branch (HasHit)".into(),
            subtitle: if is_zh { "条件分支" } else { "Flow Control" }.into(),
            category: "Flow".into(),
            accent: hex(0x8C8C8C),
            status: NodeStatus::Success,
            x: 646.0,
            y: 72.0,
            inputs: vec![
                NodePort::input("exec_in", "Exec", PortDataType::Control).exec_pin(true),
                NodePort::input("cond", "Bool", PortDataType::Digital),
            ],
            outputs: vec![NodePort::output("true_out", "True", PortDataType::Control).exec_pin(true)],
            params: vec![("branch_hint".into(), "likely".into())],
            kind: NodeKind::Standard,
            parent_id: Some("bp-grp-combat".into()),
            width: Some(186.0),
            ..GraphNode::default()
        },
        GraphNode {
            id: "bp-foreach".into(),
            title: "ForEachLoop".into(),
            subtitle: if is_zh { "遍历命中目标" } else { "Iterate HitActors" }.into(),
            category: "Macro".into(),
            accent: hex(0x13C2C2),
            status: NodeStatus::Running,
            x: 904.0,
            y: 100.0,
            inputs: vec![
                NodePort::input("exec_in", "Exec", PortDataType::Control).exec_pin(true),
                NodePort::input("arr", "Actors", PortDataType::Json),
            ],
            outputs: vec![
                NodePort::output("body", "LoopBody", PortDataType::Control).exec_pin(true),
                NodePort::output("actor", "Actor", PortDataType::Json),
            ],
            params: vec![("max_iter".into(), "16".into())],
            kind: NodeKind::Standard,
            parent_id: Some("bp-grp-combat".into()),
            width: Some(186.0),
            ..GraphNode::default()
        },
        GraphNode {
            id: "bp-vfx".into(),
            title: "Spawn Niagara VFX".into(),
            subtitle: if is_zh { "生成打击粒子" } else { "Particle Emitter" }.into(),
            category: "VFX".into(),
            accent: hex(0xEB2F96),
            status: NodeStatus::Success,
            x: 1162.0,
            y: 132.0,
            inputs: vec![
                NodePort::input("exec_in", "Exec", PortDataType::Control).exec_pin(true),
                NodePort::input("loc", "Vec3 Loc", PortDataType::Vector),
                NodePort::input("crit_in", "CritFlag", PortDataType::Alarm),
            ],
            outputs: vec![
                NodePort::output("exec_out", "Then", PortDataType::Control).exec_pin(true),
                NodePort::output("fx_evt", "OnSpawn", PortDataType::Signal),
            ],
            params: vec![("vfx".into(), "Spark".into())],
            kind: NodeKind::Standard,
            parent_id: Some("bp-grp-combat".into()),
            width: Some(206.0),
            node_type: Some("bp_const_chip".into()),
            custom_body_height: Some(36.0),
            ..GraphNode::default()
        },
        GraphNode {
            id: "bp-damage".into(),
            title: "Apply Damage".into(),
            subtitle: if is_zh { "结算伤害与暴击反馈" } else { "Combat Resolution" }.into(),
            category: "Gameplay".into(),
            accent: hex(0xFA8C16),
            status: NodeStatus::Warning,
            x: 1162.0,
            y: 392.0,
            inputs: vec![
                NodePort::input("exec_in", "Exec", PortDataType::Control).exec_pin(true),
                NodePort::input("target", "Actor", PortDataType::Json),
                NodePort::input("fx_sync", "FxSync", PortDataType::Signal),
            ],
            outputs: vec![NodePort::output("crit_out", "CritFB", PortDataType::Alarm)],
            params: vec![("damage".into(), "35".into()), ("crit_mult".into(), "2.0x".into())],
            kind: NodeKind::Standard,
            parent_id: Some("bp-grp-combat".into()),
            width: Some(206.0),
            node_type: Some("bp_const_chip".into()),
            custom_body_height: Some(36.0),
            ..GraphNode::default()
        },
    ];

    let edges = vec![
        std_edge("bp-e1", ("bp-tick", "exec"), ("bp-raycast", "exec_in"), "Exec", PortDataType::Control, None),
        std_edge("bp-e2", ("bp-tick", "dt"), ("bp-raycast", "len"), "Float", PortDataType::Analog, None),
        std_edge("bp-e3", ("bp-raycast", "exec_out"), ("bp-branch", "exec_in"), "Exec", PortDataType::Control, None),
        std_edge("bp-e4", ("bp-raycast", "has_hit"), ("bp-branch", "cond"), "Bool", PortDataType::Digital, None),
        std_edge("bp-e5", ("bp-raycast", "hits"), ("bp-foreach", "arr"), "Actors", PortDataType::Json, None),
        std_edge("bp-e6", ("bp-raycast", "impact"), ("bp-vfx", "loc"), "Vec3", PortDataType::Vector, None),
        std_edge("bp-e7", ("bp-branch", "true_out"), ("bp-foreach", "exec_in"), "True", PortDataType::Control, None),
        std_edge("bp-e8", ("bp-foreach", "body"), ("bp-vfx", "exec_in"), "Body", PortDataType::Control, None),
        std_edge("bp-e9", ("bp-foreach", "actor"), ("bp-damage", "target"), "Actor", PortDataType::Json, None),
        std_edge("bp-e10", ("bp-vfx", "exec_out"), ("bp-damage", "exec_in"), "Then", PortDataType::Control, None),
        // Bidirectional parallel state-feedback pair between `bp-vfx` and `bp-damage`.
        std_edge("bp-e-vfx-dmg", ("bp-vfx", "fx_evt"), ("bp-damage", "fx_sync"), "fx_sync", PortDataType::Signal, None),
        std_edge("bp-e-dmg-vfx", ("bp-damage", "crit_out"), ("bp-vfx", "crit_in"), "crit_feedback", PortDataType::Alarm, None),
    ];

    GraphDocument {
        name: if is_zh { "游戏逻辑蓝图" } else { "Game Logic Blueprint" }.into(),
        nodes,
        edges,
    }
}

/// Deterministic **120+ Node Large Topology Blueprint** (6 stages × 20 rows = 120 service nodes
/// + 4 layered/nested SubFlow groups = 124 nodes, 185 directed edges).
pub fn large_blueprint_120_preset(is_zh: bool) -> GraphDocument {
    let stages: [(&str, &str, &str, u32, PortDataType); 6] = [
        ("Ingest", "数据接入", "Edge GW", 0x1677FF, PortDataType::Json),
        ("Parse/Enrich", "解析富化", "ETL", 0x722ED1, PortDataType::Text),
        ("Feature/Vector", "特征向量", "Embedding", 0x13C2C2, PortDataType::Vector),
        ("Inference Pool", "推理集群", "GPU Pool", 0xFA8C16, PortDataType::Json),
        ("Guardrail/Policy", "安全策略", "Policy Gate", 0xEB2F96, PortDataType::Control),
        ("Sink/Telemetry", "存储遥测", "Observability", 0x52C41A, PortDataType::Signal),
    ];
    let col_dx = 380.0_f32;
    let row_dy = 160.0_f32;

    let mut nodes = Vec::with_capacity(124);
    nodes.push(GraphNode {
        id: "lg-grp-data-plane".into(),
        title: if is_zh { "数据平面分组" } else { "Data Plane Group" }.into(),
        subtitle: if is_zh { "接入与解析外层容器" } else { "Ingest & ETL Outer Frame" }.into(),
        category: "SubFlow".into(),
        accent: hex(0x1677FF),
        status: NodeStatus::Success,
        x: 10.0,
        y: 20.0,
        kind: NodeKind::Group,
        width: Some(630.0),
        height: Some(860.0),
        ..GraphNode::default()
    });
    nodes.push(GraphNode {
        id: "lg-grp-enrich-sub".into(),
        title: if is_zh { "富化子分组" } else { "Enrich SubGroup" }.into(),
        subtitle: if is_zh { "嵌套子容器" } else { "Nested Stage 1" }.into(),
        category: "SubFlow".into(),
        accent: hex(0x722ED1),
        status: NodeStatus::Running,
        x: 390.0,
        y: 210.0,
        kind: NodeKind::Group,
        parent_id: Some("lg-grp-data-plane".into()),
        width: Some(220.0),
        height: Some(520.0),
        ..GraphNode::default()
    });
    nodes.push(GraphNode {
        id: "lg-grp-inference".into(),
        title: if is_zh { "推理集群分组" } else { "Inference Pool Group" }.into(),
        subtitle: "GPU Shard 0..4".into(),
        category: "SubFlow".into(),
        accent: hex(0xFA8C16),
        status: NodeStatus::Running,
        x: 1150.0,
        y: 20.0,
        kind: NodeKind::Group,
        width: Some(226.0),
        height: Some(860.0),
        ..GraphNode::default()
    });
    nodes.push(GraphNode {
        id: "lg-grp-governance".into(),
        title: if is_zh { "治理与出口分组" } else { "Governance & Sink" }.into(),
        subtitle: if is_zh { "策略与遥测" } else { "Policy & Telemetry" }.into(),
        category: "SubFlow".into(),
        accent: hex(0x52C41A),
        status: NodeStatus::Success,
        x: 1530.0,
        y: 20.0,
        kind: NodeKind::Group,
        width: Some(620.0),
        height: Some(860.0),
        ..GraphNode::default()
    });

    for (si, &(en_cat, zh_cat, sub, accent_hex, out_dt)) in stages.iter().enumerate() {
        let in_dt = if si == 0 {
            PortDataType::Json
        } else {
            stages[si - 1].4
        };
        for r in 0..20usize {
            let parent_id = match (si, r) {
                (0, 0..=4) => Some("lg-grp-data-plane".into()),
                (1, 1..=3) => Some("lg-grp-enrich-sub".into()),
                (1, 0 | 4) => Some("lg-grp-data-plane".into()),
                (3, 0..=4) => Some("lg-grp-inference".into()),
                (4..=5, 0..=4) => Some("lg-grp-governance".into()),
                _ => None,
            };
            let status = match (si * 7 + r * 3) % 11 {
                0 => NodeStatus::Warning,
                1 | 2 => NodeStatus::Running,
                3 => NodeStatus::Idle,
                _ => NodeStatus::Success,
            };
            let mut inputs = Vec::new();
            if si > 0 {
                inputs.push(NodePort::input("in", "in", in_dt));
            }
            let mut outputs = Vec::new();
            if si < 5 {
                outputs.push(NodePort::output("out", "out", out_dt));
            }
            if si == 0 {
                outputs.push(NodePort::output("skip", "otel", PortDataType::Signal));
            }
            if si == 2 {
                inputs.push(NodePort::input("skip_in", "otel", PortDataType::Signal));
            }
            nodes.push(GraphNode {
                id: format!("s{si}-n{r:02}"),
                title: format!(
                    "{} #{r:02}",
                    if is_zh { zh_cat } else { en_cat }
                ),
                subtitle: format!("{sub} · shard {}", r % 4),
                category: en_cat.into(),
                accent: hex(accent_hex),
                status,
                x: 40.0 + si as f32 * col_dx,
                y: 100.0 + r as f32 * row_dy,
                inputs,
                outputs,
                params: vec![
                    ("stage".into(), en_cat.into()),
                    ("latency_ms".into(), format!("{}", 4 + ((si * 5 + r * 3) % 42))),
                    ("qps".into(), format!("{}", 120 + (r * 37 + si * 91) % 900)),
                ],
                kind: NodeKind::Standard,
                parent_id,
                ..GraphNode::default()
            });
        }
    }

    let mut edges = Vec::with_capacity(185);
    // 100 straight chain links
    for (si, stage) in stages.iter().enumerate().take(5) {
        let dt = stage.4;
        for r in 0..20usize {
            edges.push(std_edge(
                &format!("lg-c-{si}-{r:02}"),
                (&format!("s{si}-n{r:02}"), "out"),
                (&format!("s{}-n{r:02}", si + 1), "in"),
                "",
                dt,
                Some(EdgeType::Straight),
            ));
        }
    }
    // 50 downward fan-out links (10 per stage boundary)
    for (si, stage) in stages.iter().enumerate().take(5) {
        let dt = stage.4;
        for r in (0..19usize).step_by(2) {
            edges.push(std_edge(
                &format!("lg-d-{si}-{r:02}"),
                (&format!("s{si}-n{r:02}"), "out"),
                (&format!("s{}-n{:02}", si + 1, r + 1), "in"),
                "",
                dt,
                Some(EdgeType::Bezier),
            ));
        }
    }
    // 25 upward diagonal links (5 per stage boundary)
    for (si, stage) in stages.iter().enumerate().take(5) {
        let dt = stage.4;
        for r in [3usize, 7, 11, 15, 19] {
            edges.push(std_edge(
                &format!("lg-u-{si}-{r:02}"),
                (&format!("s{si}-n{r:02}"), "out"),
                (&format!("s{}-n{:02}", si + 1, r - 1), "in"),
                "",
                dt,
                Some(EdgeType::Bezier),
            ));
        }
    }
    // 10 telemetry skip links (stage 0 -> stage 2)
    for r in (0..20usize).step_by(2) {
        edges.push(std_edge(
            &format!("lg-s-{r:02}"),
            (&format!("s0-n{r:02}"), "skip"),
            (&format!("s2-n{r:02}"), "skip_in"),
            "",
            PortDataType::Signal,
            Some(EdgeType::SmoothStep),
        ));
    }

    GraphDocument {
        name: if is_zh { "120+ 大型拓扑蓝图" } else { "120+ Scale Blueprint" }.into(),
        nodes,
        edges,
    }
}

/// Stage-colored `<MiniMap />` callback highlighting selected nodes while tinting each stage by
/// its semantic accent color.
pub fn stage_minimap_node_color() -> MinimapNodeColorFn {
    Rc::new(|node, selected| {
        if selected {
            hex(0x4096FF)
        } else {
            node.accent
        }
    })
}
