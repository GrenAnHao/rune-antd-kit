//! Creative flagship presets: **AI Video Pipeline**, **3D Procedural Modeling / PBR Shader**,
//! and **Infinite Whiteboard / Collaborative Ideation Canvas**.

use antd_tokens::types::hex;

use super::super::model::{
    EdgeType, GraphDocument, GraphNode, HandlePosition, NodeKind, NodePort, NodeStatus,
    PortDataType,
};
use super::std_edge;

/// **AI Video Pipeline**: 6 vector-preview custom nodes with typed
/// Text/Image/Motion/Audio/Video wires and interactive parameter steppers.
pub fn ai_video_pipeline_preset(is_zh: bool) -> GraphDocument {
    let nodes = vec![
        GraphNode {
            id: "vid-prompt".into(),
            title: if is_zh { "提示词导演" } else { "Prompt Director" }.into(),
            subtitle: if is_zh { "风格芯片与镜头描述" } else { "Style & Shot Script" }.into(),
            category: "Script".into(),
            accent: hex(0x1677FF),
            status: NodeStatus::Success,
            x: 20.0,
            y: 40.0,
            inputs: vec![],
            outputs: vec![NodePort::output("text", if is_zh { "剧本" } else { "prompt" }, PortDataType::Text)],
            params: vec![
                ("style".into(), "Cinematic".into()),
                (
                    "prompt".into(),
                    if is_zh {
                        "霓虹雨夜街景，缓推轨道镜头，冷暖双色轮廓光。"
                    } else {
                        "Neon rain alley, slow push-in dolly, dramatic rim light."
                    }
                    .into(),
                ),
            ],
            kind: NodeKind::Standard,
            width: Some(220.0),
            node_type: Some("video_prompt".into()),
            custom_body_height: Some(82.0),
            ..GraphNode::default()
        },
        GraphNode {
            id: "vid-storyboard".into(),
            title: if is_zh { "分镜参考" } else { "Storyboard Ref" }.into(),
            subtitle: if is_zh { "三分法构图与画幅" } else { "Rule of Thirds · Aspect" }.into(),
            category: "Frame".into(),
            accent: hex(0x722ED1),
            status: NodeStatus::Success,
            x: 20.0,
            y: 296.0,
            inputs: vec![],
            outputs: vec![NodePort::output("frames", if is_zh { "关键帧" } else { "frames" }, PortDataType::Vector)],
            params: vec![("aspect".into(), "16:9".into())],
            kind: NodeKind::Standard,
            width: Some(220.0),
            node_type: Some("video_storyboard".into()),
            custom_body_height: Some(104.0),
            ..GraphNode::default()
        },
        GraphNode {
            id: "vid-camera".into(),
            title: if is_zh { "运镜轨迹" } else { "Camera Motion" }.into(),
            subtitle: if is_zh { "矢量摄影机路径" } else { "Vector Trajectory" }.into(),
            category: "Motion".into(),
            accent: hex(0x2F54EB),
            status: NodeStatus::Success,
            x: 310.0,
            y: 324.0,
            inputs: vec![NodePort::input("guide_in", if is_zh { "构图" } else { "ref" }, PortDataType::Vector)],
            outputs: vec![NodePort::output("motion", if is_zh { "轨迹" } else { "motion" }, PortDataType::Control)],
            params: vec![("trajectory".into(), "Orbit".into())],
            kind: NodeKind::Standard,
            width: Some(226.0),
            node_type: Some("video_camera".into()),
            custom_body_height: Some(98.0),
            ..GraphNode::default()
        },
        GraphNode {
            id: "vid-diffusion".into(),
            title: if is_zh { "视频扩散引擎" } else { "Video Diffusion" }.into(),
            subtitle: if is_zh { "可调 CFG / Steps / FPS" } else { "Latent Gen · Interactive" }.into(),
            category: "Model".into(),
            accent: hex(0x13C2C2),
            status: NodeStatus::Running,
            x: 310.0,
            y: 20.0,
            inputs: vec![
                NodePort::input("prompt_in", if is_zh { "文本" } else { "prompt" }, PortDataType::Text),
                NodePort::input("ref_in", if is_zh { "分镜" } else { "ref" }, PortDataType::Vector),
                NodePort::input("cam_in", if is_zh { "运镜" } else { "motion" }, PortDataType::Control),
            ],
            outputs: vec![NodePort::output("clips", if is_zh { "潜空间视频" } else { "video" }, PortDataType::Json)],
            params: vec![
                ("cfg".into(), "7.5".into()),
                ("steps".into(), "30".into()),
                ("fps".into(), "24".into()),
                ("duration".into(), "6s".into()),
            ],
            kind: NodeKind::Standard,
            width: Some(226.0),
            node_type: Some("video_diffusion".into()),
            custom_body_height: Some(96.0),
            ..GraphNode::default()
        },
        GraphNode {
            id: "vid-audio".into(),
            title: if is_zh { "拟音与配乐" } else { "Audio & Foley" }.into(),
            subtitle: if is_zh { "波形电平与节拍同步" } else { "Waveform & Beat Sync" }.into(),
            category: "Audio".into(),
            accent: hex(0xFA8C16),
            status: NodeStatus::Success,
            x: 600.0,
            y: 336.0,
            inputs: vec![NodePort::input("cue_in", if is_zh { "提示词" } else { "cue" }, PortDataType::Text)],
            outputs: vec![NodePort::output("mix", if is_zh { "音轨" } else { "audio" }, PortDataType::Analog)],
            params: vec![
                ("sync_mode".into(), "Beat Sync".into()),
                ("gain_db".into(), "+0dB".into()),
            ],
            kind: NodeKind::Standard,
            width: Some(224.0),
            node_type: Some("video_audio".into()),
            custom_body_height: Some(80.0),
            ..GraphNode::default()
        },
        GraphNode {
            id: "vid-upscale".into(),
            title: if is_zh { "4K 超分与渲染" } else { "4K Upscale & Out" }.into(),
            subtitle: if is_zh { "胶片齿孔预览卡" } else { "Filmstrip Preview" }.into(),
            category: "Output".into(),
            accent: hex(0xEB2F96),
            status: NodeStatus::Success,
            x: 888.0,
            y: 156.0,
            inputs: vec![
                NodePort::input("vid_in", if is_zh { "视频流" } else { "video" }, PortDataType::Json),
                NodePort::input("aud_in", if is_zh { "混音" } else { "audio" }, PortDataType::Analog),
            ],
            outputs: vec![NodePort::output("master", if is_zh { "成片" } else { "master" }, PortDataType::Signal)],
            params: vec![
                ("codec".into(), "ProRes 422".into()),
                ("resolution".into(), "3840x2160".into()),
            ],
            kind: NodeKind::Standard,
            width: Some(232.0),
            node_type: Some("video_filmstrip".into()),
            custom_body_height: Some(104.0),
            ..GraphNode::default()
        },
    ];

    let edges = vec![
        std_edge("vid-e1", ("vid-prompt", "text"), ("vid-diffusion", "prompt_in"), "text", PortDataType::Text, None),
        std_edge("vid-e2", ("vid-prompt", "text"), ("vid-audio", "cue_in"), "mood", PortDataType::Text, None),
        std_edge("vid-e3", ("vid-storyboard", "frames"), ("vid-diffusion", "ref_in"), "keyframe", PortDataType::Vector, None),
        std_edge("vid-e4", ("vid-storyboard", "frames"), ("vid-camera", "guide_in"), "layout", PortDataType::Vector, None),
        std_edge("vid-e5", ("vid-camera", "motion"), ("vid-diffusion", "cam_in"), "pose", PortDataType::Control, None),
        std_edge("vid-e6", ("vid-diffusion", "clips"), ("vid-upscale", "vid_in"), "latent", PortDataType::Json, None),
        std_edge("vid-e7", ("vid-audio", "mix"), ("vid-upscale", "aud_in"), "stem", PortDataType::Analog, None),
    ];

    GraphDocument {
        name: if is_zh { "AI 视频生成工作流" } else { "AI Video Pipeline" }.into(),
        nodes,
        edges,
    }
}

/// **3D Procedural Modeling & PBR Shader Graph** preset.
pub fn procedural_3d_modeling_preset(is_zh: bool) -> GraphDocument {
    let nodes = vec![
        GraphNode {
            id: "m3d-primitive".into(),
            title: if is_zh { "网格基元" } else { "Mesh Primitive" }.into(),
            subtitle: if is_zh { "等轴测线框与细分" } else { "Isometric Wireframe" }.into(),
            category: "Geometry".into(),
            accent: hex(0x1677FF),
            status: NodeStatus::Success,
            x: 20.0,
            y: 40.0,
            outputs: vec![NodePort::output("mesh", if is_zh { "网格" } else { "mesh" }, PortDataType::Vector)],
            params: vec![
                ("shape".into(), "Cube".into()),
                ("subdiv".into(), "Med".into()),
            ],
            kind: NodeKind::Standard,
            width: Some(212.0),
            node_type: Some("mesh_primitive".into()),
            custom_body_height: Some(120.0),
            ..GraphNode::default()
        },
        GraphNode {
            id: "m3d-noise".into(),
            title: if is_zh { "噪点置换" } else { "Noise Displace" }.into(),
            subtitle: if is_zh { "程序化高度场" } else { "Procedural Heightfield" }.into(),
            category: "Modifier".into(),
            accent: hex(0x722ED1),
            status: NodeStatus::Success,
            x: 20.0,
            y: 304.0,
            outputs: vec![NodePort::output("field", if is_zh { "位移场" } else { "field" }, PortDataType::Analog)],
            params: vec![
                ("scale".into(), "4.0".into()),
                ("strength".into(), "0.45".into()),
            ],
            kind: NodeKind::Standard,
            width: Some(212.0),
            node_type: Some("noise_displace".into()),
            custom_body_height: Some(102.0),
            ..GraphNode::default()
        },
        GraphNode {
            id: "m3d-boolean".into(),
            title: if is_zh { "CSG 布尔运算" } else { "CSG Boolean" }.into(),
            subtitle: if is_zh { "并集 / 差集 / 交集" } else { "Union · Diff · Intersect" }.into(),
            category: "Geometry".into(),
            accent: hex(0x13C2C2),
            status: NodeStatus::Success,
            x: 304.0,
            y: 44.0,
            inputs: vec![
                NodePort::input("geo_in", if is_zh { "基础网格" } else { "geo" }, PortDataType::Vector),
                NodePort::input("disp_in", if is_zh { "置换场" } else { "disp" }, PortDataType::Analog),
            ],
            outputs: vec![NodePort::output("solid", if is_zh { "实体网格" } else { "solid" }, PortDataType::Vector)],
            params: vec![("operation".into(), "Diff".into())],
            kind: NodeKind::Standard,
            width: Some(212.0),
            node_type: Some("csg_boolean".into()),
            custom_body_height: Some(90.0),
            ..GraphNode::default()
        },
        GraphNode {
            id: "m3d-bsdf".into(),
            title: if is_zh { "原理化 BSDF" } else { "Principled BSDF" }.into(),
            subtitle: if is_zh { "实时着色球体与色板" } else { "Live PBR Material" }.into(),
            category: "Shader".into(),
            accent: hex(0xFA8C16),
            status: NodeStatus::Running,
            x: 584.0,
            y: 248.0,
            inputs: vec![NodePort::input("normal_in", if is_zh { "法线源" } else { "normal" }, PortDataType::Analog)],
            outputs: vec![NodePort::output("bsdf", if is_zh { "材质" } else { "bsdf" }, PortDataType::Json)],
            params: vec![
                ("base_color".into(), "#1677FF".into()),
                ("metallic".into(), "0.70".into()),
                ("roughness".into(), "0.25".into()),
            ],
            kind: NodeKind::Standard,
            width: Some(220.0),
            node_type: Some("principled_bsdf".into()),
            custom_body_height: Some(142.0),
            ..GraphNode::default()
        },
        GraphNode {
            id: "m3d-output".into(),
            title: if is_zh { "最终渲染输出" } else { "Render Output" }.into(),
            subtitle: if is_zh { "合成预览与采样率" } else { "Composite Preview" }.into(),
            category: "Output".into(),
            accent: hex(0x52C41A),
            status: NodeStatus::Success,
            x: 876.0,
            y: 144.0,
            inputs: vec![
                NodePort::input("geo_final", if is_zh { "几何" } else { "geo" }, PortDataType::Vector),
                NodePort::input("mat_final", if is_zh { "着色器" } else { "shader" }, PortDataType::Json),
            ],
            outputs: vec![],
            params: vec![
                ("samples".into(), "128 spp".into()),
                ("tris".into(), "24.6k tris".into()),
            ],
            kind: NodeKind::Standard,
            width: Some(218.0),
            node_type: Some("render_output".into()),
            custom_body_height: Some(100.0),
            ..GraphNode::default()
        },
    ];

    let edges = vec![
        std_edge("m3d-e1", ("m3d-primitive", "mesh"), ("m3d-boolean", "geo_in"), "mesh", PortDataType::Vector, None),
        std_edge("m3d-e2", ("m3d-noise", "field"), ("m3d-boolean", "disp_in"), "height", PortDataType::Analog, None),
        std_edge("m3d-e3", ("m3d-noise", "field"), ("m3d-bsdf", "normal_in"), "bump", PortDataType::Analog, None),
        std_edge("m3d-e4", ("m3d-boolean", "solid"), ("m3d-output", "geo_final"), "solid", PortDataType::Vector, None),
        std_edge("m3d-e5", ("m3d-bsdf", "bsdf"), ("m3d-output", "mat_final"), "shader", PortDataType::Json, None),
    ];

    GraphDocument {
        name: if is_zh { "3D 程序化建模 / PBR" } else { "3D Procedural / PBR" }.into(),
        nodes,
        edges,
    }
}

/// **Infinite Whiteboard / Collaborative Canvas**: collapsible section frames, pastel/dark
/// adaptive StickyNotes, interactive Checklist (`2/4`), DocCard, and bidirectional `Floating` edges.
pub fn infinite_whiteboard_preset(is_zh: bool) -> GraphDocument {
    let tb_ports = || {
        (
            vec![NodePort::input("in", "in", PortDataType::Text).at(HandlePosition::Top)],
            vec![NodePort::output("out", "out", PortDataType::Text).at(HandlePosition::Bottom)],
        )
    };
    let (i1, o1) = tb_ports();
    let (i2, o2) = tb_ports();
    let (i3, o3) = tb_ports();
    let (i4, o4) = tb_ports();
    let (i5, o5) = tb_ports();
    let (i6, o6) = tb_ports();

    let nodes = vec![
        GraphNode {
            id: "wb-sec-ideation".into(),
            title: if is_zh { "创意发散区" } else { "Ideation Frame" }.into(),
            subtitle: if is_zh { "拖入或拖出便签重归属" } else { "Drag Sticky Notes In/Out" }.into(),
            category: "Section".into(),
            accent: hex(0xFAAD14),
            status: NodeStatus::Idle,
            x: 20.0,
            y: 20.0,
            kind: NodeKind::Group,
            width: Some(560.0),
            height: Some(420.0),
            ..GraphNode::default()
        },
        GraphNode {
            id: "wb-sec-delivery".into(),
            title: if is_zh { "方案与清单区" } else { "Delivery Frame" }.into(),
            subtitle: if is_zh { "悬浮边自动贴最近边缘" } else { "Floating Edges + Checklist" }.into(),
            category: "Section".into(),
            accent: hex(0x1677FF),
            status: NodeStatus::Running,
            x: 636.0,
            y: 20.0,
            kind: NodeKind::Group,
            width: Some(524.0),
            height: Some(420.0),
            ..GraphNode::default()
        },
        GraphNode {
            id: "wb-sticky-idea".into(),
            title: if is_zh { "核心灵感" } else { "Core Idea" }.into(),
            subtitle: if is_zh { "双击可改名" } else { "Double-click to rename" }.into(),
            category: "Sticky".into(),
            accent: hex(0xD48806),
            status: NodeStatus::Idle,
            x: 48.0,
            y: 74.0,
            inputs: i1,
            outputs: o1,
            params: vec![
                ("color".into(), "yellow".into()),
                (
                    "body".into(),
                    if is_zh {
                        "统一用纯矢量 Shape 绘制创意节点预览，保证 0.25×~2.5× 任意缩放锐利不糊。"
                    } else {
                        "Render all creative node previews with pure vector Shapes for razor-sharp zooming."
                    }
                    .into(),
                ),
            ],
            kind: NodeKind::Standard,
            parent_id: Some("wb-sec-ideation".into()),
            width: Some(212.0),
            node_type: Some("wb_sticky".into()),
            custom_body_height: Some(98.0),
            ..GraphNode::default()
        },
        GraphNode {
            id: "wb-sticky-ux".into(),
            title: if is_zh { "交互体验" } else { "UX Notes" }.into(),
            subtitle: if is_zh { "防误拖隔离" } else { "nodrag / nowheel" }.into(),
            category: "Sticky".into(),
            accent: hex(0xEB2F96),
            status: NodeStatus::Idle,
            x: 340.0,
            y: 74.0,
            inputs: i2,
            outputs: o2,
            params: vec![
                ("color".into(), "pink".into()),
                (
                    "body".into(),
                    if is_zh {
                        "按住 Space 或中键随时平移画布，便签内部色点与勾选框绝不误拖卡片。"
                    } else {
                        "Hold Space or middle mouse to pan anytime; embedded dots & checkboxes stay isolated."
                    }
                    .into(),
                ),
            ],
            kind: NodeKind::Standard,
            parent_id: Some("wb-sec-ideation".into()),
            width: Some(212.0),
            node_type: Some("wb_sticky".into()),
            custom_body_height: Some(98.0),
            ..GraphNode::default()
        },
        GraphNode {
            id: "wb-sticky-qa".into(),
            title: if is_zh { "性能红线" } else { "Perf Budget" }.into(),
            subtitle: if is_zh { "0 FPS 待机" } else { "Strict 0 FPS" }.into(),
            category: "Sticky".into(),
            accent: hex(0x52C41A),
            status: NodeStatus::Success,
            x: 48.0,
            y: 274.0,
            inputs: i3,
            outputs: o3,
            params: vec![
                ("color".into(), "green".into()),
                (
                    "body".into(),
                    if is_zh {
                        "默认静止严格 0 FPS，仅在主动开启脉冲或流动虚线时按需唤醒渲染。"
                    } else {
                        "Strict 0 FPS at rest; wake GPU frames only while Trace Runner or flow dashes run."
                    }
                    .into(),
                ),
            ],
            kind: NodeKind::Standard,
            parent_id: Some("wb-sec-ideation".into()),
            width: Some(212.0),
            node_type: Some("wb_sticky".into()),
            custom_body_height: Some(94.0),
            ..GraphNode::default()
        },
        GraphNode {
            id: "wb-sticky-goal".into(),
            title: if is_zh { "冲刺目标" } else { "Sprint Goal" }.into(),
            subtitle: if is_zh { "双向悬浮边" } else { "Bidirectional Float" }.into(),
            category: "Sticky".into(),
            accent: hex(0x1677FF),
            status: NodeStatus::Running,
            x: 340.0,
            y: 274.0,
            inputs: i4,
            outputs: o4,
            params: vec![
                ("color".into(), "blue".into()),
                (
                    "body".into(),
                    if is_zh {
                        "落地 8 个旗舰 Demo 与全屏专注画布，保持既有 35 项测试全绿。"
                    } else {
                        "Ship 8 flagship demos & focus canvas while keeping all 35 baseline E2E tests green."
                    }
                    .into(),
                ),
            ],
            kind: NodeKind::Standard,
            parent_id: Some("wb-sec-ideation".into()),
            width: Some(212.0),
            node_type: Some("wb_sticky".into()),
            custom_body_height: Some(94.0),
            ..GraphNode::default()
        },
        GraphNode {
            id: "wb-checklist".into(),
            title: if is_zh { "发布检查清单" } else { "Launch Checklist" }.into(),
            subtitle: if is_zh { "点击勾选实时统计" } else { "Click To Toggle Items" }.into(),
            category: "Checklist".into(),
            accent: hex(0x52C41A),
            status: NodeStatus::Running,
            x: 666.0,
            y: 82.0,
            inputs: i5,
            outputs: o5,
            params: vec![
                (
                    "item_0".into(),
                    if is_zh { "1|完成 8 大旗舰预设" } else { "1|Ship 8 flagship presets" }.into(),
                ),
                (
                    "item_1".into(),
                    if is_zh { "1|验证双向悬浮边偏移" } else { "1|Verify floating parallel edges" }.into(),
                ),
                (
                    "item_2".into(),
                    if is_zh { "0|120 节点 DX12 压测" } else { "0|Run 120-node DX12 bench" }.into(),
                ),
                (
                    "item_3".into(),
                    if is_zh { "0|全量暗亮色视觉巡检" } else { "0|Light/Dark visual sweep" }.into(),
                ),
            ],
            kind: NodeKind::Standard,
            parent_id: Some("wb-sec-delivery".into()),
            width: Some(220.0),
            node_type: Some("wb_checklist".into()),
            custom_body_height: Some(112.0),
            ..GraphNode::default()
        },
        GraphNode {
            id: "wb-doc-arch".into(),
            title: if is_zh { "架构备忘卡" } else { "Architecture Memo" }.into(),
            subtitle: if is_zh { "Markdown 风格卡片" } else { "Structured DocCard" }.into(),
            category: "Doc".into(),
            accent: hex(0x722ED1),
            status: NodeStatus::Success,
            x: 912.0,
            y: 224.0,
            inputs: i6,
            outputs: o6,
            params: vec![
                ("stage".into(), "Review".into()),
                (
                    "heading".into(),
                    if is_zh { "扩展契约清单" } else { "Extension Contract" }.into(),
                ),
                (
                    "bullets".into(),
                    if is_zh {
                        "NodeRenderContext 等比缩放;WidgetStore 零 thread_local;纯 Shape 矢量渲染"
                    } else {
                        "Zoom-scaled NodeRenderContext;Zero thread_local WidgetStore;Pure Shape vector previews"
                    }
                    .into(),
                ),
                ("tags".into(), "rust,gpu,flow".into()),
            ],
            kind: NodeKind::Standard,
            parent_id: Some("wb-sec-delivery".into()),
            width: Some(218.0),
            node_type: Some("wb_doc_card".into()),
            custom_body_height: Some(114.0),
            ..GraphNode::default()
        },
    ];

    let edges = vec![
        std_edge("wb-e1", ("wb-sticky-idea", "out"), ("wb-sticky-ux", "in"), "refine", PortDataType::Text, Some(EdgeType::Floating)),
        std_edge("wb-e2", ("wb-sticky-idea", "out"), ("wb-sticky-qa", "in"), "guard", PortDataType::Text, Some(EdgeType::Floating)),
        std_edge("wb-e3", ("wb-sticky-ux", "out"), ("wb-checklist", "in"), "track", PortDataType::Text, Some(EdgeType::Floating)),
        std_edge("wb-e4", ("wb-sticky-qa", "out"), ("wb-sticky-goal", "in"), "align", PortDataType::Text, Some(EdgeType::Floating)),
        // Bidirectional parallel floating edge pair demonstrating automatic normal offset separation.
        std_edge("wb-e-bidir-1", ("wb-sticky-goal", "out"), ("wb-doc-arch", "in"), "spec", PortDataType::Text, Some(EdgeType::Floating)),
        std_edge("wb-e-bidir-2", ("wb-doc-arch", "out"), ("wb-sticky-goal", "in"), "feedback", PortDataType::Text, Some(EdgeType::Floating)),
    ];

    GraphDocument {
        name: if is_zh { "无限白板 / 创意画布" } else { "Infinite Whiteboard" }.into(),
        nodes,
        edges,
    }
}
