//! Core backward-compatible flagship presets: **AI Agent Workflow**, **Industrial SCADA
//! Process Flow**, and **Nested SubFlow Pipeline**.

use antd_tokens::types::hex;

use super::super::model::{
    EdgeType, GraphDocument, GraphNode, NodeExtent, NodeKind, NodePort, NodeStatus, PortDataType,
};
use super::std_edge;

/// 5-node AI Agent orchestration DAG (`Prompt -> Retriever -> LLM -> Tool -> Guardrail`).
pub fn ai_agent_workflow_preset(is_zh: bool) -> GraphDocument {
    let nodes = vec![
        GraphNode {
            id: "ai-prompt".into(),
            title: if is_zh { "提示词入口" } else { "Prompt" }.into(),
            subtitle: if is_zh { "用户输入模板" } else { "System + User Input" }.into(),
            category: "Input".into(),
            accent: hex(0x1677FF),
            status: NodeStatus::Success,
            x: 20.0,
            y: 120.0,
            inputs: vec![],
            outputs: vec![NodePort::output(
                "query",
                if is_zh { "查询文本" } else { "query" },
                PortDataType::Text,
            )],
            params: vec![
                ("template".into(), "rag_assistant_v3".into()),
                ("max_tokens".into(), "2048".into()),
            ],
            kind: NodeKind::Standard,
            ..GraphNode::default()
        },
        GraphNode {
            id: "ai-retriever".into(),
            title: if is_zh { "向量检索器" } else { "Retriever" }.into(),
            subtitle: "HNSW · top_k=6".into(),
            category: "Knowledge".into(),
            accent: hex(0x722ED1),
            status: NodeStatus::Success,
            x: 260.0,
            y: 40.0,
            inputs: vec![NodePort::input(
                "q_in",
                if is_zh { "查询" } else { "query" },
                PortDataType::Text,
            )],
            outputs: vec![NodePort::output(
                "docs",
                if is_zh { "上下文向量" } else { "chunks" },
                PortDataType::Vector,
            )],
            params: vec![
                ("index".into(), "antd_docs_2026".into()),
                ("top_k".into(), "6".into()),
                ("min_score".into(), "0.72".into()),
            ],
            kind: NodeKind::Standard,
            width: Some(182.0),
            ..GraphNode::default()
        },
        GraphNode {
            id: "ai-llm".into(),
            title: if is_zh { "推理大模型" } else { "LLM" }.into(),
            subtitle: "reasoning · temp=0.2".into(),
            category: "Model".into(),
            accent: hex(0x13C2C2),
            status: NodeStatus::Running,
            x: 500.0,
            y: 120.0,
            inputs: vec![
                NodePort::input(
                    "prompt_in",
                    if is_zh { "提示词" } else { "prompt" },
                    PortDataType::Text,
                ),
                NodePort::input(
                    "ctx_in",
                    if is_zh { "检索片段" } else { "context" },
                    PortDataType::Vector,
                ),
            ],
            outputs: vec![
                NodePort::output(
                    "call",
                    if is_zh { "工具调用" } else { "tool_call" },
                    PortDataType::Json,
                ),
                NodePort::output(
                    "draft",
                    if is_zh { "响应草稿" } else { "draft" },
                    PortDataType::Text,
                ),
            ],
            params: vec![
                ("model".into(), "reasoning-pro".into()),
                ("temperature".into(), "0.2".into()),
                ("streaming".into(), "true".into()),
            ],
            kind: NodeKind::Standard,
            node_type: Some("ai_llm_chip".into()),
            custom_body_height: Some(36.0),
            ..GraphNode::default()
        },
        GraphNode {
            id: "ai-tool".into(),
            title: if is_zh { "工具执行器" } else { "Tool" }.into(),
            subtitle: "MCP · sandboxed".into(),
            category: "Action".into(),
            accent: hex(0xFA8C16),
            status: NodeStatus::Success,
            x: 740.0,
            y: 40.0,
            inputs: vec![NodePort::input(
                "args",
                if is_zh { "JSON 参数" } else { "args" },
                PortDataType::Json,
            )],
            outputs: vec![NodePort::output(
                "result",
                if is_zh { "执行结果" } else { "result" },
                PortDataType::Json,
            )],
            params: vec![
                ("tool".into(), "query_telemetry".into()),
                ("timeout_ms".into(), "3000".into()),
            ],
            kind: NodeKind::Standard,
            ..GraphNode::default()
        },
        GraphNode {
            id: "ai-guardrail".into(),
            title: if is_zh { "安全护栏" } else { "Guardrail" }.into(),
            subtitle: if is_zh { "策略与引用校验" } else { "Policy & PII Filter" }.into(),
            category: "Safety".into(),
            accent: hex(0x52C41A),
            status: NodeStatus::Success,
            x: 740.0,
            y: 220.0,
            inputs: vec![
                NodePort::input(
                    "text_in",
                    if is_zh { "文本" } else { "draft" },
                    PortDataType::Text,
                ),
                NodePort::input(
                    "tool_in",
                    if is_zh { "工具数据" } else { "result" },
                    PortDataType::Json,
                ),
            ],
            outputs: vec![NodePort::output(
                "safe_out",
                if is_zh { "合规输出" } else { "response" },
                PortDataType::Text,
            )],
            params: vec![
                ("pii_redact".into(), "strict".into()),
                ("hallucination_check".into(), "enabled".into()),
            ],
            kind: NodeKind::Standard,
            ..GraphNode::default()
        },
    ];

    let edges = vec![
        std_edge("e-p-r", ("ai-prompt", "query"), ("ai-retriever", "q_in"), "embed", PortDataType::Text, None),
        std_edge("e-p-l", ("ai-prompt", "query"), ("ai-llm", "prompt_in"), "prompt", PortDataType::Text, None),
        std_edge("e-r-l", ("ai-retriever", "docs"), ("ai-llm", "ctx_in"), "top-6", PortDataType::Vector, None),
        std_edge("e-l-t", ("ai-llm", "call"), ("ai-tool", "args"), "rpc", PortDataType::Json, None),
        std_edge("e-l-g", ("ai-llm", "draft"), ("ai-guardrail", "text_in"), "verify", PortDataType::Text, None),
        std_edge("e-t-g", ("ai-tool", "result"), ("ai-guardrail", "tool_in"), "audit", PortDataType::Json, None),
    ];

    GraphDocument {
        name: if is_zh { "AI Agent 工作流" } else { "AI Agent Workflow" }.into(),
        nodes,
        edges,
    }
}

/// 5-node Industrial SCADA process flow with embedded analog PID bargraph, valve opening
/// adjuster, and alarm interlock LED strip.
pub fn scada_process_flow_preset(is_zh: bool) -> GraphDocument {
    let nodes = vec![
        GraphNode {
            id: "sc-plc".into(),
            title: "PLC AI".into(),
            subtitle: if is_zh { "模拟量采集 TIC-101" } else { "Analog Input TIC-101" }.into(),
            category: "Sensor".into(),
            accent: hex(0xFA8C16),
            status: NodeStatus::Success,
            x: 20.0,
            y: 120.0,
            inputs: vec![],
            outputs: vec![NodePort::output(
                "pv",
                if is_zh { "过程值 PV" } else { "PV (°C)" },
                PortDataType::Analog,
            )],
            params: vec![
                ("channel".into(), "AI_CH04".into()),
                ("range".into(), "0..200 °C".into()),
                ("sample_hz".into(), "20 Hz".into()),
            ],
            kind: NodeKind::Standard,
            ..GraphNode::default()
        },
        GraphNode {
            id: "sc-pid".into(),
            title: "PID".into(),
            subtitle: "Kp=2.4 Ki=0.35 Kd=0.1".into(),
            category: "Controller".into(),
            accent: hex(0x2F54EB),
            status: NodeStatus::Running,
            x: 270.0,
            y: 120.0,
            inputs: vec![NodePort::input("pv_in", "PV", PortDataType::Analog)],
            outputs: vec![NodePort::output(
                "mv",
                if is_zh { "控制量 MV" } else { "MV (%)" },
                PortDataType::Control,
            )],
            params: vec![
                ("setpoint".into(), "120.0 °C".into()),
                ("kp".into(), "2.4".into()),
                ("ki".into(), "0.35".into()),
                ("kd".into(), "0.10".into()),
            ],
            kind: NodeKind::Standard,
            node_type: Some("scada_pid_bar".into()),
            custom_body_height: Some(46.0),
            ..GraphNode::default()
        },
        GraphNode {
            id: "sc-valve".into(),
            title: if is_zh { "调节阀 Valve" } else { "Valve" }.into(),
            subtitle: "FV-102 · 0..100%".into(),
            category: "Actuator".into(),
            accent: hex(0x13C2C2),
            status: NodeStatus::Success,
            x: 520.0,
            y: 24.0,
            inputs: vec![NodePort::input(
                "cmd",
                if is_zh { "开度指令" } else { "cmd (%)" },
                PortDataType::Control,
            )],
            outputs: vec![NodePort::output(
                "flow",
                if is_zh { "流量反馈" } else { "flow" },
                PortDataType::Signal,
            )],
            params: vec![
                ("opening".into(), "68%".into()),
                ("fail_safe".into(), "closed".into()),
            ],
            kind: NodeKind::Standard,
            node_type: Some("scada_valve_ctrl".into()),
            custom_body_height: Some(48.0),
            ..GraphNode::default()
        },
        GraphNode {
            id: "sc-reactor".into(),
            title: if is_zh { "反应釜 Reactor" } else { "Reactor" }.into(),
            subtitle: "RX-A · 4.35 bar".into(),
            category: "Process".into(),
            accent: hex(0x52C41A),
            status: NodeStatus::Warning,
            x: 770.0,
            y: 196.0,
            inputs: vec![
                NodePort::input(
                    "feed",
                    if is_zh { "进料" } else { "feed" },
                    PortDataType::Signal,
                ),
                NodePort::input(
                    "heat",
                    if is_zh { "热控" } else { "ctrl" },
                    PortDataType::Control,
                ),
            ],
            outputs: vec![NodePort::output(
                "hi_trip",
                if is_zh { "超温告警" } else { "HI-HI" },
                PortDataType::Alarm,
            )],
            params: vec![
                ("temp".into(), "126.4 °C".into()),
                ("pressure".into(), "4.35 bar".into()),
                ("level".into(), "72.5%".into()),
            ],
            kind: NodeKind::Standard,
            ..GraphNode::default()
        },
        GraphNode {
            id: "sc-alarm".into(),
            title: if is_zh { "告警中心 Alarm" } else { "Alarm" }.into(),
            subtitle: "SIS-001 · Interlock".into(),
            category: "Safety".into(),
            accent: hex(0xFF4D4F),
            status: NodeStatus::Warning,
            x: 1020.0,
            y: 120.0,
            inputs: vec![NodePort::input(
                "trip",
                if is_zh { "联锁信号" } else { "trip" },
                PortDataType::Alarm,
            )],
            outputs: vec![NodePort::output(
                "do_lock",
                if is_zh { "急停闭锁" } else { "DO_LOCK" },
                PortDataType::Digital,
            )],
            params: vec![
                ("hi_limit".into(), "130.0 °C".into()),
                ("hh_limit".into(), "140.0 °C".into()),
                ("mode".into(), "Armed".into()),
            ],
            kind: NodeKind::Standard,
            node_type: Some("scada_alarm_bar".into()),
            custom_body_height: Some(40.0),
            ..GraphNode::default()
        },
    ];

    let edges = vec![
        std_edge("e-plc-pid", ("sc-plc", "pv"), ("sc-pid", "pv_in"), "4-20mA", PortDataType::Analog, None),
        std_edge("e-pid-v", ("sc-pid", "mv"), ("sc-valve", "cmd"), "68%", PortDataType::Control, None),
        std_edge("e-v-rx", ("sc-valve", "flow"), ("sc-reactor", "feed"), "m3/h", PortDataType::Signal, None),
        std_edge("e-pid-rx", ("sc-pid", "mv"), ("sc-reactor", "heat"), "loop", PortDataType::Control, None),
        std_edge("e-rx-alm", ("sc-reactor", "hi_trip"), ("sc-alarm", "trip"), "HI", PortDataType::Alarm, None),
    ];

    GraphDocument {
        name: if is_zh { "SCADA 工艺流程" } else { "SCADA Process Flow" }.into(),
        nodes,
        edges,
    }
}

/// Multi-branch SubFlow showcase with nested parent-child Group containers, a `NodeExtent::Parent`
/// clamped child, collapsible groups, and mixed `Bezier` / `SmoothStep` edges.
pub fn subflow_pipeline_preset(is_zh: bool) -> GraphDocument {
    let nodes = vec![
        GraphNode {
            id: "sf-grp-ingest".into(),
            title: if is_zh { "数据接入分组" } else { "Ingest SubFlow" }.into(),
            subtitle: if is_zh { "解析 · 富化" } else { "Parse · Enrich" }.into(),
            category: "SubFlow".into(),
            accent: hex(0x722ED1),
            status: NodeStatus::Success,
            x: 240.0,
            y: 20.0,
            params: vec![("isolation".into(), "tenant".into())],
            kind: NodeKind::Group,
            width: Some(280.0),
            height: Some(360.0),
            ..GraphNode::default()
        },
        GraphNode {
            id: "sf-grp-agent".into(),
            title: if is_zh { "智能执行分组" } else { "Agent SubFlow" }.into(),
            subtitle: if is_zh { "规划 · 工具 · 审校" } else { "Plan · Run · Audit" }.into(),
            category: "SubFlow".into(),
            accent: hex(0x13C2C2),
            status: NodeStatus::Running,
            x: 560.0,
            y: 20.0,
            params: vec![("retries".into(), "2".into())],
            kind: NodeKind::Group,
            width: Some(500.0),
            height: Some(390.0),
            ..GraphNode::default()
        },
        GraphNode {
            id: "sf-grp-monitor".into(),
            title: if is_zh { "可观测性外层分组" } else { "Observability SubFlow" }.into(),
            subtitle: if is_zh { "嵌套子容器 · 可折叠" } else { "Nested · Collapsible" }.into(),
            category: "SubFlow".into(),
            accent: hex(0xEB2F96),
            status: NodeStatus::Success,
            x: 560.0,
            y: 440.0,
            params: vec![("tier".into(), "outer".into())],
            kind: NodeKind::Group,
            width: Some(500.0),
            height: Some(220.0),
            ..GraphNode::default()
        },
        GraphNode {
            id: "sf-grp-telemetry".into(),
            title: if is_zh { "遥测子分组" } else { "Telemetry Sandbox" }.into(),
            subtitle: if is_zh { "父边界受限容器" } else { "Nested Parent Sandbox" }.into(),
            category: "SubFlow".into(),
            accent: hex(0x722ED1),
            status: NodeStatus::Success,
            x: 600.0,
            y: 492.0,
            params: vec![("tier".into(), "inner".into())],
            kind: NodeKind::Group,
            parent_id: Some("sf-grp-monitor".into()),
            width: Some(280.0),
            height: Some(148.0),
            ..GraphNode::default()
        },
        GraphNode {
            id: "sf-webhook".into(),
            title: if is_zh { "Webhook 触发" } else { "Webhook" }.into(),
            subtitle: "POST /events".into(),
            category: "Trigger".into(),
            accent: hex(0x1677FF),
            status: NodeStatus::Success,
            x: 20.0,
            y: 150.0,
            outputs: vec![
                NodePort::output("payload", "payload", PortDataType::Json),
                NodePort::output("trace", "text", PortDataType::Text),
            ],
            params: vec![("auth".into(), "hmac-sha256".into())],
            kind: NodeKind::Standard,
            width: Some(196.0),
            ..GraphNode::default()
        },
        GraphNode {
            id: "sf-parser".into(),
            title: if is_zh { "Schema 解析" } else { "Parser" }.into(),
            subtitle: "JSON Schema v7".into(),
            category: "Transform".into(),
            accent: hex(0x722ED1),
            status: NodeStatus::Success,
            x: 280.0,
            y: 80.0,
            inputs: vec![NodePort::input("in_json", "raw", PortDataType::Json)],
            outputs: vec![NodePort::output("clean", "clean", PortDataType::Json)],
            params: vec![("strict".into(), "true".into())],
            kind: NodeKind::Standard,
            parent_id: Some("sf-grp-ingest".into()),
            width: Some(200.0),
            ..GraphNode::default()
        },
        GraphNode {
            id: "sf-enrich".into(),
            title: if is_zh { "上下文富化" } else { "Enricher" }.into(),
            subtitle: "KV + Vector".into(),
            category: "Knowledge".into(),
            accent: hex(0x9254DE),
            status: NodeStatus::Success,
            x: 280.0,
            y: 230.0,
            inputs: vec![NodePort::input("in_txt", "query", PortDataType::Text)],
            outputs: vec![NodePort::output("vec", "embed", PortDataType::Vector)],
            params: vec![("dim".into(), "1024".into())],
            kind: NodeKind::Standard,
            parent_id: Some("sf-grp-ingest".into()),
            width: Some(200.0),
            ..GraphNode::default()
        },
        GraphNode {
            id: "sf-planner".into(),
            title: if is_zh { "任务规划" } else { "Planner" }.into(),
            subtitle: "DAG Decomposer".into(),
            category: "Model".into(),
            accent: hex(0x13C2C2),
            status: NodeStatus::Running,
            x: 600.0,
            y: 120.0,
            inputs: vec![
                NodePort::input("event", "event", PortDataType::Json),
                NodePort::input("ctx", "ctx", PortDataType::Vector),
            ],
            outputs: vec![
                NodePort::output("plan", "plan", PortDataType::Json),
                NodePort::output("note", "note", PortDataType::Text),
            ],
            params: vec![("strategy".into(), "parallel".into())],
            kind: NodeKind::Standard,
            parent_id: Some("sf-grp-agent".into()),
            width: Some(184.0),
            ..GraphNode::default()
        },
        GraphNode {
            id: "sf-executor".into(),
            title: if is_zh { "工具执行" } else { "Executor" }.into(),
            subtitle: "MCP Worker".into(),
            category: "Action".into(),
            accent: hex(0xFA8C16),
            status: NodeStatus::Success,
            x: 840.0,
            y: 78.0,
            inputs: vec![NodePort::input("step", "step", PortDataType::Json)],
            outputs: vec![NodePort::output("res", "result", PortDataType::Json)],
            params: vec![("timeout".into(), "5s".into())],
            kind: NodeKind::Standard,
            parent_id: Some("sf-grp-agent".into()),
            width: Some(180.0),
            ..GraphNode::default()
        },
        GraphNode {
            id: "sf-critic".into(),
            title: if is_zh { "安全审校" } else { "Critic" }.into(),
            subtitle: "Policy Gate".into(),
            category: "Safety".into(),
            accent: hex(0x52C41A),
            status: NodeStatus::Success,
            x: 840.0,
            y: 260.0,
            inputs: vec![
                NodePort::input("draft", "note", PortDataType::Text),
                NodePort::input("evidence", "res", PortDataType::Json),
            ],
            outputs: vec![NodePort::output("approved", "ok", PortDataType::Text)],
            params: vec![("pii_guard".into(), "strict".into())],
            kind: NodeKind::Standard,
            parent_id: Some("sf-grp-agent".into()),
            width: Some(180.0),
            ..GraphNode::default()
        },
        GraphNode {
            id: "sf-telemetry".into(),
            title: if is_zh { "指标采集器 (受限)" } else { "Metrics Collector" }.into(),
            subtitle: if is_zh { "extent: Parent" } else { "Parent Extent Clamped" }.into(),
            category: "Telemetry".into(),
            accent: hex(0xEB2F96),
            status: NodeStatus::Success,
            x: 632.0,
            y: 536.0,
            inputs: vec![NodePort::input("in_evt", "evt", PortDataType::Json)],
            outputs: vec![NodePort::output("out_metrics", "metrics", PortDataType::Json)],
            params: vec![("flush_ms".into(), "500".into()), ("extent".into(), "Parent".into())],
            kind: NodeKind::Standard,
            parent_id: Some("sf-grp-telemetry".into()),
            extent: NodeExtent::Parent,
            width: Some(210.0),
            ..GraphNode::default()
        },
        GraphNode {
            id: "sf-sink".into(),
            title: if is_zh { "审计与发布" } else { "Publish" }.into(),
            subtitle: "Webhook + Log".into(),
            category: "Output".into(),
            accent: hex(0x1677FF),
            status: NodeStatus::Idle,
            x: 1120.0,
            y: 260.0,
            inputs: vec![
                NodePort::input("final_in", "body", PortDataType::Text),
                NodePort::input("telemetry_in", "metrics", PortDataType::Json),
            ],
            outputs: vec![],
            params: vec![("dest".into(), "audit-stream".into())],
            kind: NodeKind::Standard,
            width: Some(180.0),
            ..GraphNode::default()
        },
    ];

    let edges = vec![
        std_edge("sf-e1", ("sf-webhook", "payload"), ("sf-parser", "in_json"), "json", PortDataType::Json, None),
        std_edge("sf-e2", ("sf-webhook", "trace"), ("sf-enrich", "in_txt"), "text", PortDataType::Text, None),
        std_edge("sf-e3", ("sf-parser", "clean"), ("sf-planner", "event"), "schema", PortDataType::Json, None),
        std_edge("sf-e4", ("sf-enrich", "vec"), ("sf-planner", "ctx"), "vec", PortDataType::Vector, None),
        std_edge("sf-e5", ("sf-planner", "plan"), ("sf-executor", "step"), "rpc", PortDataType::Json, None),
        std_edge("sf-e6", ("sf-planner", "note"), ("sf-critic", "draft"), "note", PortDataType::Text, None),
        std_edge("sf-e7", ("sf-executor", "res"), ("sf-critic", "evidence"), "audit", PortDataType::Json, Some(EdgeType::SmoothStep)),
        std_edge("sf-e8", ("sf-critic", "approved"), ("sf-sink", "final_in"), "publish", PortDataType::Text, None),
        std_edge("sf-e9", ("sf-parser", "clean"), ("sf-telemetry", "in_evt"), "otel", PortDataType::Json, Some(EdgeType::SmoothStep)),
        std_edge("sf-e10", ("sf-telemetry", "out_metrics"), ("sf-sink", "telemetry_in"), "metrics", PortDataType::Json, None),
    ];

    GraphDocument {
        name: if is_zh { "SubFlow 嵌套分组编排" } else { "SubFlow Nested Pipeline" }.into(),
        nodes,
        edges,
    }
}
