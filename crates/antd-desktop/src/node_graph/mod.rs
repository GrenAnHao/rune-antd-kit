//! Native GPU visual node orchestration canvas (`antd_desktop::node_graph`).
//!
//! Includes border-mounted `Handle` sockets with interactive `ConnectionLine` creation and edge
//! reconnection, 4 built-in edge types (`Bezier`, `SmoothStep`, `Step`, `Straight`), arrow markers,
//! optional animated flowing dashes (`0-FPS` idle by default), Shift/Ctrl multi-select & marquee
//! `SelectionBox`, group drag with 20px grid snap & magnetic alignment helper lines, Undo/Redo,
//! `<MiniMap />`, `<Controls />`, `<Background />`, `<Panel />` slots, zoom-to-cursor,
//! `<NodeResizer />`, `<NodeToolbar />`, SubFlow parent-child containers, layered `LR`/`TB`
//! auto-layout, Inspector with JSON snapshot export/import, 19 reusable custom node renderers,
//! and 8 built-in flagship presets.

pub mod canvas;
pub mod chrome;
pub(crate) mod clipboard;
pub mod controller;
pub mod custom;
pub mod custom_nodes;
pub mod edges;
pub mod history;
pub(crate) mod inspector;
pub(crate) mod interactions;
pub mod layout;
pub mod model;
pub(crate) mod nodes;
pub mod presets;
pub mod quick_add;
pub(crate) mod search;
pub mod trace;

pub use canvas::{
    FlowCanvas, GraphDocumentChangeFn, GraphEdgeTypeChangeFn, GraphPresetChangeFn, NodeGraph,
    NodeGraphPart,
};
pub use controller::FlowController;
pub use custom::{
    EdgeRenderContext, EdgeRendererFn, MinimapNodeColorFn, NodeMutateFn, NodeParamUpdateFn,
    NodeRenderContext, NodeRendererFn, flow_nodrag, flow_nopan, flow_nowheel,
};
pub use custom_nodes::default_custom_node_renderers;
pub use edges::{
    COINCIDENT_ENDPOINT_EPS_WORLD, EdgePathGeometry, FloatingEdgeParams, HandleSide,
    ParallelEdgeAnchor, compute_document_edge_paths, compute_floating_edge_params,
    compute_floating_endpoints, compute_parallel_edge_offsets, distance_to_polyline,
    insert_waypoint_index, paint_edge_into_shape_ex, point_to_segment_dist_sq, sample_cubic_bezier,
    sample_edge_path, sample_edge_path_with_options, sample_polyline_midpoint,
};
pub use history::GraphHistory;
pub use layout::{
    AlignmentGuide, GraphLayoutCategory, GraphLayoutKind, apply_graph_layout,
    apply_graph_layout_with_focus, auto_layout_document, auto_layout_lr, auto_layout_tb,
    compute_alignment_guides, expand_ancestor_groups_for_nodes, find_non_overlapping_pos,
    push_apart_siblings_from_group, refit_group_containers,
};
pub use model::{
    BackgroundVariant, ConnectionCandidate, ConnectionValidatorFn, EdgeType, FitViewportInsets,
    GROUP_COLLAPSED_HEIGHT, GROUP_COLLAPSED_WIDTH, GROUP_MIN_HEIGHT, GROUP_MIN_WIDTH,
    GraphDocument, GraphEdge, GraphNode, GraphPanel, GraphSelection, GraphViewport,
    HandlePosition, LayoutDirection, MarkerType, NODE_MIN_WIDTH, NODE_WIDTH, NodeExtent,
    NodeGraphPreset, NodeKind, NodePort, NodeStatus, PanelPosition, PortDataType, PortDirection,
    clamp_viewport_pan, compute_fit_viewport, compute_fit_viewport_with_insets,
    graph_visible_ratio, scale_font, scale_lh, snap_to_grid,
};
pub use presets::{
    ai_agent_workflow_preset, ai_video_pipeline_preset, game_logic_blueprint_preset,
    infinite_whiteboard_preset, large_blueprint_120_preset, procedural_3d_modeling_preset,
    scada_process_flow_preset, stage_minimap_node_color, subflow_pipeline_preset,
};
pub use quick_add::{ConnectEndEvent, ConnectEndFn, QuickAddItem, default_quick_add_items};
pub use trace::compute_dag_waves;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_and_geometry_helpers_are_consistent() {
        let ai = ai_agent_workflow_preset(false);
        assert_eq!(ai.nodes.len(), 5);
        assert_eq!(ai.edges.len(), 6);

        let scada = scada_process_flow_preset(true);
        assert_eq!(scada.nodes.len(), 5);
        assert_eq!(scada.edges.len(), 5);

        let sf = subflow_pipeline_preset(false);
        assert_eq!(sf.nodes.iter().filter(|n| n.is_group()).count(), 4);
        assert_eq!(sf.edges.len(), 10);
        assert!(sf.descendant_node_ids(&["sf-grp-ingest".into()]).contains(&"sf-parser".into()));
        assert!(sf.descendant_node_ids(&["sf-grp-ingest".into()]).contains(&"sf-enrich".into()));
        assert!(sf.descendant_node_ids(&["sf-grp-monitor".into()]).contains(&"sf-grp-telemetry".into()));
        assert!(sf.descendant_node_ids(&["sf-grp-monitor".into()]).contains(&"sf-telemetry".into()));
        let telem = sf.nodes.iter().find(|n| n.id == "sf-telemetry").unwrap();
        assert_eq!(telem.extent, NodeExtent::Parent);

        // Verify all 8 flagship presets construct cleanly with unique IDs.
        assert_eq!(NodeGraphPreset::all().len(), 8);
        assert_eq!(ai_video_pipeline_preset(false).nodes.len(), 6);
        assert_eq!(procedural_3d_modeling_preset(false).nodes.len(), 5);
        assert_eq!(infinite_whiteboard_preset(false).nodes.len(), 8);
        assert_eq!(game_logic_blueprint_preset(false).nodes.len(), 7);
        let lg = large_blueprint_120_preset(false);
        assert_eq!(lg.nodes.len(), 124);
        assert_eq!(lg.nodes.iter().filter(|n| !n.is_group()).count(), 120);
        assert_eq!(lg.edges.len(), 185);
        assert_eq!(default_custom_node_renderers().len(), 19);

        assert_eq!(snap_to_grid(27.0, true, 20.0), 20.0);
        assert_eq!(snap_to_grid(33.0, true, 20.0), 40.0);
        assert_eq!(snap_to_grid(33.0, false, 20.0), 33.0);

        let pts = sample_cubic_bezier([0.0, 0.0], [200.0, 100.0], 12);
        assert_eq!(pts.len(), 13);
        assert_eq!(pts[0], [0.0, 0.0]);
        assert_eq!(pts[12], [200.0, 100.0]);

        let fit = compute_fit_viewport(&ai, 800.0, 440.0, GraphViewport::default());
        assert!(fit.zoom >= 0.25 && fit.zoom <= 2.5);
    }

    #[test]
    fn all_four_edge_paths_handle_lr_and_tb_endpoints() {
        for kind in [
            EdgeType::Bezier,
            EdgeType::SmoothStep,
            EdgeType::Step,
            EdgeType::Straight,
            EdgeType::Floating,
        ] {
            let lr = sample_edge_path(kind, [10.0, 20.0], HandlePosition::Right, [220.0, 120.0], HandlePosition::Left, 1.0);
            assert!(lr.points.len() >= 2);
            assert_eq!(lr.points[0], [10.0, 20.0]);
            assert_eq!(*lr.points.last().unwrap(), [220.0, 120.0]);
            assert!(lr.label_pos[0] > 10.0 && lr.label_pos[0] < 220.0);

            let tb = sample_edge_path(kind, [100.0, 10.0], HandlePosition::Bottom, [180.0, 210.0], HandlePosition::Top, 1.0);
            assert!(tb.points.len() >= 2);
            assert_eq!(tb.points[0], [100.0, 10.0]);
            assert_eq!(*tb.points.last().unwrap(), [180.0, 210.0]);
        }
    }

    #[test]
    fn auto_layout_lr_and_tb_refit_groups_and_handle_cycles() {
        let mut doc = subflow_pipeline_preset(false);
        auto_layout_document(&mut doc, LayoutDirection::TopToBottom);
        let webhook = doc.nodes.iter().find(|n| n.id == "sf-webhook").unwrap();
        let sink = doc.nodes.iter().find(|n| n.id == "sf-sink").unwrap();
        assert!(sink.y > webhook.y, "TB layout must place sink below webhook");
        assert_eq!(sink.inputs[0].resolved_position(), HandlePosition::Top);

        let grp = doc.nodes.iter().find(|n| n.id == "sf-grp-ingest").unwrap();
        let parser = doc.nodes.iter().find(|n| n.id == "sf-parser").unwrap();
        assert!(parser.x >= grp.x && parser.x + parser.width() <= grp.x + grp.width());
        assert!(parser.y >= grp.y && parser.y + parser.height() <= grp.y + grp.height());

        auto_layout_document(&mut doc, LayoutDirection::LeftToRight);
        let webhook = doc.nodes.iter().find(|n| n.id == "sf-webhook").unwrap();
        let sink = doc.nodes.iter().find(|n| n.id == "sf-sink").unwrap();
        assert!(sink.x > webhook.x, "LR layout must place sink right of webhook");
        assert_eq!(sink.inputs[0].resolved_position(), HandlePosition::Left);

        // Cycle resilience
        doc.edges.push(GraphEdge {
            id: "cycle-back".into(),
            from_node: "sf-sink".into(),
            from_port: "final_in".into(),
            to_node: "sf-webhook".into(),
            to_port: "payload".into(),
            label: "loop".into(),
            data_type: PortDataType::Text,
            edge_type: None,
            marker_end: MarkerType::ArrowClosed,
            animated: false,
            ..GraphEdge::default()
        });
        auto_layout_document(&mut doc, LayoutDirection::LeftToRight);
    }

    #[test]
    fn history_json_roundtrip_zoom_anchor_guides_and_validation() {
        let mut h = GraphHistory::new(4);
        let base = ai_agent_workflow_preset(false);
        let mut v1 = base.clone();
        v1.name = "v1".into();
        let mut v2 = base.clone();
        v2.name = "v2".into();
        h.push(base.clone());
        h.push(base.clone()); // dedup
        h.push(v1.clone());
        assert!(h.can_undo() && !h.can_redo());
        let undone = h.undo(v2.clone()).unwrap();
        assert_eq!(undone.name, "v1");
        assert!(h.can_redo());
        let redone = h.redo(undone).unwrap();
        assert_eq!(redone.name, "v2");

        let mut sf = subflow_pipeline_preset(false);
        sf.edges[0].animated = true;
        sf.edges[0].marker_end = MarkerType::Arrow;
        let json = sf.to_json_pretty().expect("serialize");
        let parsed = GraphDocument::from_json(&json).expect("deserialize");
        assert_eq!(parsed, sf);

        let vp = GraphViewport::default();
        let anchor_screen = [340.0, 210.0];
        let world_before = vp.screen_to_world(anchor_screen);
        let zoomed = vp.zoom_at_screen_point(anchor_screen, 1.85);
        let world_after = zoomed.screen_to_world(anchor_screen);
        assert!((world_before[0] - world_after[0]).abs() < 1e-3);
        assert!((world_before[1] - world_after[1]).abs() < 1e-3);
        assert_eq!(GraphViewport::clamped_zoom(0.05), 0.25);
        assert_eq!(GraphViewport::clamped_zoom(9.0), 2.5);

        let ret = base.nodes.iter().find(|n| n.id == "ai-retriever").unwrap();
        let (ax, ay, guides) = compute_alignment_guides(
            &base,
            &["ai-llm".into()],
            [ret.x + 3.0, ret.y + 2.0, NODE_WIDTH, 96.0],
            6.0,
        );
        assert!((ax + 3.0).abs() < 1e-3 && (ay + 2.0).abs() < 1e-3);
        assert_eq!(guides.len(), 2);

        // Connection validation
        let ok_cand = ConnectionCandidate {
            from_node: "ai-prompt".into(),
            from_port: "query".into(),
            from_type: PortDataType::Text,
            to_node: "ai-guardrail".into(),
            to_port: "text_in".into(),
            to_type: PortDataType::Text,
        };
        assert!(base.validate_connection(&ok_cand, None, None));

        let dup_cand = ConnectionCandidate {
            from_node: "ai-prompt".into(),
            from_port: "query".into(),
            from_type: PortDataType::Text,
            to_node: "ai-llm".into(),
            to_port: "prompt_in".into(),
            to_type: PortDataType::Text,
        };
        assert!(!base.validate_connection(&dup_cand, None, None));
        assert!(base.validate_connection(&dup_cand, Some("e-p-l"), None));

        let bad_type = ConnectionCandidate {
            from_node: "ai-prompt".into(),
            from_port: "query".into(),
            from_type: PortDataType::Text,
            to_node: "ai-tool".into(),
            to_port: "args".into(),
            to_type: PortDataType::Json,
        };
        assert!(!base.validate_connection(&bad_type, None, None));

        let self_loop = ConnectionCandidate {
            from_node: "ai-llm".into(),
            from_port: "draft".into(),
            from_type: PortDataType::Text,
            to_node: "ai-llm".into(),
            to_port: "prompt_in".into(),
            to_type: PortDataType::Text,
        };
        assert!(!base.validate_connection(&self_loop, None, None));
    }

    #[test]
    fn sprint18_serde_backward_compat_for_legacy_snapshots() {
        let legacy_json = r##"{
            "name": "Legacy",
            "nodes": [
                {
                    "id": "n1",
                    "title": "Old",
                    "subtitle": "Sub",
                    "category": "Cat",
                    "accent": "#1677FF",
                    "status": "Idle",
                    "x": 10.0,
                    "y": 20.0,
                    "inputs": [],
                    "outputs": [],
                    "params": []
                }
            ],
            "edges": [
                {
                    "id": "e1",
                    "from_node": "n1",
                    "from_port": "out",
                    "to_node": "n1",
                    "to_port": "in",
                    "label": "x",
                    "data_type": "Text"
                }
            ]
        }"##;
        let doc = GraphDocument::from_json(legacy_json).expect("legacy JSON must parse");
        let n = &doc.nodes[0];
        assert!(n.draggable && n.selectable && n.connectable && n.deletable);
        assert!(!n.hidden && !n.collapsed);
        assert_eq!(n.extent, NodeExtent::Free);
        assert_eq!(n.node_origin, [0.0, 0.0]);
        assert!(doc.edges[0].waypoints.is_empty());
        assert!(doc.edges[0].edge_renderer_type.is_none());
    }

    fn strict_overlap(a: [f32; 4], b: [f32; 4]) -> bool {
        a[0] < b[0] + b[2] - 0.5
            && a[0] + a[2] > b[0] + 0.5
            && a[1] < b[1] + b[3] - 0.5
            && a[1] + a[3] > b[1] + 0.5
    }

    fn point_inside_strict(pt: [f32; 2], r: [f32; 4]) -> bool {
        pt[0] > r[0] + 0.5 && pt[0] < r[0] + r[2] - 0.5 && pt[1] > r[1] + 0.5 && pt[1] < r[1] + r[3] - 0.5
    }

    #[test]
    fn sprint22_floating_edge_8_octants_overlap_bidir_and_obstacle_avoidance() {
        let src_rect = [400.0_f32, 300.0, 166.0, 96.0];
        let offsets: [(&str, f32, f32); 10] = [
            ("N", 0.0, -240.0),
            ("NE", 260.0, -200.0),
            ("E", 280.0, 0.0),
            ("SE", 260.0, 220.0),
            ("S", 0.0, 240.0),
            ("SW", -260.0, 220.0),
            ("W", -280.0, 0.0),
            ("NW", -260.0, -200.0),
            ("video_br", -240.0, 340.0), // retriever (260,460) -> llm (500,120)
            ("video_b", -417.0, 400.0),  // retriever (83,520) -> llm (500,120)
        ];
        for (name, ox, oy) in offsets {
            let dst_rect = [src_rect[0] + ox, src_rect[1] + oy, 182.0, 84.0];
            let p = compute_floating_edge_params(src_rect, dst_rect);
            let geom = sample_edge_path(
                EdgeType::Floating,
                [p.sx, p.sy],
                p.source_side,
                [p.tx, p.ty],
                p.target_side,
                1.0,
            );
            assert!(geom.points.iter().all(|pt| pt[0].is_finite() && pt[1].is_finite()), "{name}: non-finite");
            let n_in = p.target_side.normal().map(|v| -v);
            let dot = geom.end_tangent[0] * n_in[0] + geom.end_tangent[1] * n_in[1];
            assert!(
                dot > 0.0,
                "{name}: end_tangent {:?} must point inward {:?} (dot={dot})",
                geom.end_tangent,
                n_in
            );
            for pt in &geom.points[1..geom.points.len() - 1] {
                assert!(!point_inside_strict(*pt, src_rect), "{name}: curve re-entered source at {pt:?}");
                assert!(!point_inside_strict(*pt, dst_rect), "{name}: curve re-entered target at {pt:?}");
            }
        }

        // Mixed adjacent face (Right -> Top) sanity check.
        let wide_src = [100.0, 100.0, 260.0, 60.0];
        let tall_dst = [420.0, 180.0, 100.0, 260.0];
        let fp = compute_floating_edge_params(wide_src, tall_dst);
        let g = sample_edge_path(
            EdgeType::Floating,
            [fp.sx, fp.sy],
            fp.source_side,
            [fp.tx, fp.ty],
            fp.target_side,
            1.0,
        );
        let n_in = fp.target_side.normal().map(|v| -v);
        assert!(g.end_tangent[0] * n_in[0] + g.end_tangent[1] * n_in[1] > 0.0);

        // Coincident and partial overlap produce finite, non-NaN results with inward tangent.
        for (a, b) in [
            ([100.0, 100.0, 166.0, 96.0], [100.0, 100.0, 166.0, 96.0]),
            ([100.0, 100.0, 166.0, 96.0], [140.0, 130.0, 166.0, 96.0]),
            ([f32::NAN, 10.0, -5.0, 0.0], [100.0, 100.0, 166.0, 96.0]),
        ] {
            let fp = compute_floating_edge_params(a, b);
            assert!(fp.sx.is_finite() && fp.sy.is_finite() && fp.tx.is_finite() && fp.ty.is_finite());
            let g = sample_edge_path(
                EdgeType::Floating,
                [fp.sx, fp.sy],
                fp.source_side,
                [fp.tx, fp.ty],
                fp.target_side,
                1.0,
            );
            let n_in = fp.target_side.normal().map(|v| -v);
            assert!(g.end_tangent[0] * n_in[0] + g.end_tangent[1] * n_in[1] > 0.0);
        }

        // Bidirectional Floating separation on InfiniteWhiteboard.
        let wb = infinite_whiteboard_preset(false);
        let vp1 = GraphViewport { pan_x: 0.0, pan_y: 0.0, zoom: 1.0, ..GraphViewport::default() };
        let wb_paths = compute_document_edge_paths(&wb, vp1, EdgeType::Floating);
        let e1 = &wb_paths.iter().find(|(id, _)| id == "wb-e-bidir-1").unwrap().1;
        let e2 = &wb_paths.iter().find(|(id, _)| id == "wb-e-bidir-2").unwrap().1;
        let end_sep = (e1.points[0][0] - e2.points.last().unwrap()[0])
            .hypot(e1.points[0][1] - e2.points.last().unwrap()[1]);
        let mid_sep = (e1.label_pos[0] - e2.label_pos[0]).hypot(e1.label_pos[1] - e2.label_pos[1]);
        assert!(end_sep >= 8.0, "bidirectional anchors must separate, got {end_sep:.2}");
        assert!(mid_sep >= 18.0, "bidirectional midpoints must separate, got {mid_sep:.2}");

        // Collinear skip-edge obstacle avoidance & arrow de-stacking in AiAgentWorkflow (LR & TB).
        for kind in [GraphLayoutKind::LayeredLR, GraphLayoutKind::LayeredTB] {
            let mut doc = ai_agent_workflow_preset(false);
            apply_graph_layout(&mut doc, kind);
            if kind == GraphLayoutKind::LayeredTB {
                let cxs: Vec<f32> = doc
                    .nodes
                    .iter()
                    .map(|n| {
                        let r = n.rect_world();
                        r[0] + r[2] * 0.5
                    })
                    .collect();
                for &cx in &cxs[1..] {
                    assert!(
                        (cx - cxs[0]).abs() <= 1.0,
                        "LayeredTB single-column nodes must share centerline: {cxs:?}"
                    );
                }
            }
            let paths = compute_document_edge_paths(&doc, vp1, EdgeType::Floating);
            let get = |id: &str| &paths.iter().find(|(eid, _)| eid == id).unwrap().1;
            let ret_r = doc.nodes.iter().find(|n| n.id == "ai-retriever").unwrap().rect_world();
            let tool_r = doc.nodes.iter().find(|n| n.id == "ai-tool").unwrap().rect_world();
            let p_l = get("e-p-l");
            let r_l = get("e-r-l");
            let l_g = get("e-l-g");
            let t_g = get("e-t-g");

            assert!(!point_inside_strict(p_l.label_pos, ret_r), "{kind:?}: prompt label hit retriever");
            assert!(!point_inside_strict(l_g.label_pos, tool_r), "{kind:?}: verify label hit tool");
            for pt in &p_l.points[1..p_l.points.len() - 1] {
                assert!(!point_inside_strict(*pt, ret_r), "{kind:?}: prompt curve hit retriever at {pt:?}");
            }
            for pt in &l_g.points[1..l_g.points.len() - 1] {
                assert!(!point_inside_strict(*pt, tool_r), "{kind:?}: verify curve hit tool at {pt:?}");
            }
            let llm_sep = (p_l.points.last().unwrap()[0] - r_l.points.last().unwrap()[0])
                .hypot(p_l.points.last().unwrap()[1] - r_l.points.last().unwrap()[1]);
            let guard_sep = (l_g.points.last().unwrap()[0] - t_g.points.last().unwrap()[0])
                .hypot(l_g.points.last().unwrap()[1] - t_g.points.last().unwrap()[1]);
            assert!(llm_sep >= 10.0, "{kind:?}: arrows stacked on ai-llm ({llm_sep:.2})");
            assert!(guard_sep >= 10.0, "{kind:?}: arrows stacked on ai-guardrail ({guard_sep:.2})");
        }
    }

    #[test]
    fn sprint22_all_11_layouts_deterministic_zero_overlap_compound_safe_and_ports() {
        assert_eq!(GraphLayoutKind::all().len(), 11);
        type PresetBuilder = fn(bool) -> GraphDocument;
        let presets: [(&str, PresetBuilder); 4] = [
            ("AiAgent", ai_agent_workflow_preset),
            ("Whiteboard", infinite_whiteboard_preset),
            ("SubFlow", subflow_pipeline_preset),
            ("Large120", large_blueprint_120_preset),
        ];

        for kind in GraphLayoutKind::all() {
            for (pname, builder) in presets {
                let mut d1 = builder(false);
                let mut d2 = builder(false);
                let t0 = std::time::Instant::now();
                apply_graph_layout(&mut d1, kind);
                let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
                apply_graph_layout(&mut d2, kind);

                // Determinism & finiteness
                for (a, b) in d1.nodes.iter().zip(&d2.nodes) {
                    assert!(a.x.is_finite() && a.y.is_finite(), "{kind:?}/{pname}/{}: NaN/Inf", a.id);
                    assert!(
                        (a.x - b.x).abs() <= 1e-4 && (a.y - b.y).abs() <= 1e-4,
                        "{kind:?}/{pname}/{}: non-deterministic ({},{}) vs ({},{})",
                        a.id, a.x, a.y, b.x, b.y
                    );
                }

                // Compound containment: every child sits strictly inside parent group with header pad.
                for ch in &d1.nodes {
                    if let Some(pid) = &ch.parent_id {
                        let p = d1.nodes.iter().find(|n| &n.id == pid).unwrap();
                        let cr = ch.rect_world();
                        let pr = p.rect_world();
                        assert!(
                            cr[0] >= pr[0] - 0.1
                                && cr[0] + cr[2] <= pr[0] + pr[2] + 0.1
                                && cr[1] >= pr[1] + model::GROUP_HEADER_H - 0.1
                                && cr[1] + cr[3] <= pr[1] + pr[3] + 0.1,
                            "{kind:?}/{pname}: child {} ({cr:?}) escapes parent {} ({pr:?})",
                            ch.id, p.id
                        );
                    }
                }

                // Zero sibling AABB overlaps (including top-level parent_id == None).
                for i in 0..d1.nodes.len() {
                    for j in (i + 1)..d1.nodes.len() {
                        if d1.nodes[i].parent_id == d1.nodes[j].parent_id {
                            assert!(
                                !strict_overlap(d1.nodes[i].rect_world(), d1.nodes[j].rect_world()),
                                "{kind:?}/{pname}: sibling overlap {} ({:?}) vs {} ({:?})",
                                d1.nodes[i].id,
                                d1.nodes[i].rect_world(),
                                d1.nodes[j].id,
                                d1.nodes[j].rect_world()
                            );
                        }
                    }
                }

                if pname == "Large120" && kind == GraphLayoutKind::Force {
                    assert!(
                        elapsed_ms < 500.0,
                        "Force on LargeBlueprint120 took too long: {elapsed_ms:.2} ms"
                    );
                }
            }
        }

        // Port direction synchronization on RL / BT / LR / TB / TreeLR / TreeTB.
        let mut d = ai_agent_workflow_preset(false);
        let expect_ports = [
            (GraphLayoutKind::LayeredRL, HandlePosition::Right, HandlePosition::Left),
            (GraphLayoutKind::LayeredBT, HandlePosition::Bottom, HandlePosition::Top),
            (GraphLayoutKind::LayeredLR, HandlePosition::Left, HandlePosition::Right),
            (GraphLayoutKind::LayeredTB, HandlePosition::Top, HandlePosition::Bottom),
            (GraphLayoutKind::TreeLR, HandlePosition::Left, HandlePosition::Right),
            (GraphLayoutKind::TreeTB, HandlePosition::Top, HandlePosition::Bottom),
        ];
        for (kind, exp_in, exp_out) in expect_ports {
            apply_graph_layout(&mut d, kind);
            let llm = d.nodes.iter().find(|n| n.id == "ai-llm").unwrap();
            assert_eq!(llm.inputs[0].resolved_position(), exp_in, "{kind:?} input port");
            assert_eq!(llm.outputs[0].resolved_position(), exp_out, "{kind:?} output port");
        }
        // Orientation sanity for RL & BT.
        apply_graph_layout(&mut d, GraphLayoutKind::LayeredRL);
        let p_rl = d.nodes.iter().find(|n| n.id == "ai-prompt").unwrap();
        let g_rl = d.nodes.iter().find(|n| n.id == "ai-guardrail").unwrap();
        assert!(p_rl.x > g_rl.x, "LayeredRL must place prompt right of guardrail");

        apply_graph_layout(&mut d, GraphLayoutKind::LayeredBT);
        let p_bt = d.nodes.iter().find(|n| n.id == "ai-prompt").unwrap();
        let g_bt = d.nodes.iter().find(|n| n.id == "ai-guardrail").unwrap();
        assert!(p_bt.y > g_bt.y, "LayeredBT must place prompt below guardrail");
    }

    #[test]
    fn sprint22b_radial_force_whiteboard_and_fixed_bezier_rl_avoidance() {
        // 1. Radial on InfiniteWhiteboard: balanced aspect ratio, 2D spread inside ideation,
        //    and horizontal side-by-side layout for 2-node delivery group and 2 top-level groups.
        for is_zh in [true, false] {
            let mut wb = infinite_whiteboard_preset(is_zh);
            apply_graph_layout(&mut wb, GraphLayoutKind::Radial);
            let [_, _, bw, bh] = wb.world_bounds().expect("world bounds");
            assert!(
                bw > bh * 0.55,
                "Radial whiteboard bounds must not collapse vertically: {bw:.1}x{bh:.1} (is_zh={is_zh})"
            );

            let ideation_children: Vec<_> = wb
                .nodes
                .iter()
                .filter(|n| n.parent_id.as_deref() == Some("wb-sec-ideation"))
                .collect();
            let mut min_x = f32::INFINITY;
            let mut max_x = f32::NEG_INFINITY;
            let mut min_y = f32::INFINITY;
            let mut max_y = f32::NEG_INFINITY;
            for ch in &ideation_children {
                let r = ch.rect_world();
                let cx = r[0] + r[2] * 0.5;
                let cy = r[1] + r[3] * 0.5;
                min_x = min_x.min(cx);
                max_x = max_x.max(cx);
                min_y = min_y.min(cy);
                max_y = max_y.max(cy);
            }
            let span_x = max_x - min_x;
            let span_y = max_y - min_y;
            assert!(
                span_x > 120.0 && span_y > 60.0,
                "wb-sec-ideation children must spread in 2D: span=({span_x:.1}, {span_y:.1}) (is_zh={is_zh})"
            );

            let delivery_children: Vec<_> = wb
                .nodes
                .iter()
                .filter(|n| n.parent_id.as_deref() == Some("wb-sec-delivery"))
                .collect();
            assert_eq!(delivery_children.len(), 2);
            let d0 = delivery_children[0].rect_world();
            let d1 = delivery_children[1].rect_world();
            let d0c = [d0[0] + d0[2] * 0.5, d0[1] + d0[3] * 0.5];
            let d1c = [d1[0] + d1[2] * 0.5, d1[1] + d1[3] * 0.5];
            assert!(
                (d0c[1] - d1c[1]).abs() < 20.0 && (d0c[0] - d1c[0]).abs() > 150.0,
                "wb-sec-delivery 2 nodes must sit side-by-side horizontally: {d0c:?} vs {d1c:?} (is_zh={is_zh})"
            );

            let g_idea = wb.nodes.iter().find(|n| n.id == "wb-sec-ideation").unwrap().rect_world();
            let g_del = wb.nodes.iter().find(|n| n.id == "wb-sec-delivery").unwrap().rect_world();
            let gi_c = [g_idea[0] + g_idea[2] * 0.5, g_idea[1] + g_idea[3] * 0.5];
            let gd_c = [g_del[0] + g_del[2] * 0.5, g_del[1] + g_del[3] * 0.5];
            assert!(
                (gi_c[1] - gd_c[1]).abs() < 40.0 && (gi_c[0] - gd_c[0]).abs() > 300.0,
                "top-level 2 groups must sit side-by-side horizontally: {gi_c:?} vs {gd_c:?} (is_zh={is_zh})"
            );

            for i in 0..wb.nodes.len() {
                for j in (i + 1)..wb.nodes.len() {
                    if wb.nodes[i].parent_id == wb.nodes[j].parent_id {
                        assert!(
                            !strict_overlap(wb.nodes[i].rect_world(), wb.nodes[j].rect_world()),
                            "Radial sibling overlap: {} vs {}",
                            wb.nodes[i].id,
                            wb.nodes[j].id
                        );
                    }
                }
            }
        }

        // 2. Force on InfiniteWhiteboard, AiAgentWorkflow & LargeBlueprint120 (< 15 ms).
        for is_zh in [true, false] {
            let mut wb = infinite_whiteboard_preset(is_zh);
            apply_graph_layout(&mut wb, GraphLayoutKind::Force);
            let del = wb.nodes.iter().find(|n| n.id == "wb-sec-delivery").unwrap();
            assert!(
                del.width() < 950.0 && del.height() < 650.0,
                "Force wb-sec-delivery exploded: {}x{} (is_zh={is_zh})",
                del.width(),
                del.height()
            );
            let [_, _, bw, bh] = wb.world_bounds().expect("world bounds");
            assert!(
                bw < 1800.0 && bh < 900.0,
                "Force whiteboard overall bounds too large: {bw:.1}x{bh:.1} (is_zh={is_zh})"
            );
            for i in 0..wb.nodes.len() {
                for j in (i + 1)..wb.nodes.len() {
                    if wb.nodes[i].parent_id == wb.nodes[j].parent_id {
                        assert!(
                            !strict_overlap(wb.nodes[i].rect_world(), wb.nodes[j].rect_world()),
                            "Force sibling overlap: {} vs {}",
                            wb.nodes[i].id,
                            wb.nodes[j].id
                        );
                    }
                }
            }
        }

        let mut ai_force = ai_agent_workflow_preset(false);
        apply_graph_layout(&mut ai_force, GraphLayoutKind::Force);
        for i in 0..ai_force.nodes.len() {
            for j in (i + 1)..ai_force.nodes.len() {
                assert!(
                    !strict_overlap(ai_force.nodes[i].rect_world(), ai_force.nodes[j].rect_world()),
                    "Force AiAgent overlap: {} vs {}",
                    ai_force.nodes[i].id,
                    ai_force.nodes[j].id
                );
            }
        }

        let mut lg = large_blueprint_120_preset(false);
        let t0 = std::time::Instant::now();
        apply_graph_layout(&mut lg, GraphLayoutKind::Force);
        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
        assert!(
            elapsed_ms < 15.0,
            "LargeBlueprint120 Force layout must stay < 15 ms, got {elapsed_ms:.2} ms"
        );
        for i in 0..lg.nodes.len() {
            for j in (i + 1)..lg.nodes.len() {
                if lg.nodes[i].parent_id == lg.nodes[j].parent_id {
                    assert!(
                        !strict_overlap(lg.nodes[i].rect_world(), lg.nodes[j].rect_world()),
                        "Force Large120 sibling overlap: {} vs {}",
                        lg.nodes[i].id,
                        lg.nodes[j].id
                    );
                }
            }
        }

        // 3. Fixed-port Bezier obstacle avoidance on AiAgentWorkflow (LayeredRL, LR, TB)
        //    while leaving unobstructed GameLogicBlueprint & Procedural3DModeling untouched.
        let vp1 = GraphViewport {
            pan_x: 0.0,
            pan_y: 0.0,
            zoom: 1.0,
            ..GraphViewport::default()
        };
        for kind in [
            GraphLayoutKind::LayeredRL,
            GraphLayoutKind::LayeredLR,
            GraphLayoutKind::LayeredTB,
        ] {
            for is_zh in [true, false] {
                let mut doc = ai_agent_workflow_preset(is_zh);
                apply_graph_layout(&mut doc, kind);
                let paths = compute_document_edge_paths(&doc, vp1, EdgeType::Bezier);
                let ret_r = doc.nodes.iter().find(|n| n.id == "ai-retriever").unwrap().rect_world();
                let tool_r = doc.nodes.iter().find(|n| n.id == "ai-tool").unwrap().rect_world();
                for (eid, obs_name, obs_r) in [
                    ("e-p-l", "ai-retriever", ret_r),
                    ("e-l-g", "ai-tool", tool_r),
                ] {
                    let g = &paths.iter().find(|(id, _)| id == eid).unwrap().1;
                    let cap_r = [g.label_pos[0] - 28.0, g.label_pos[1] - 9.0, 56.0, 18.0];
                    assert!(
                        !point_inside_strict(g.label_pos, obs_r),
                        "{kind:?} (is_zh={is_zh}): {eid} label_pos {:?} inside {obs_name} {obs_r:?}",
                        g.label_pos
                    );
                    assert!(
                        !strict_overlap(cap_r, obs_r),
                        "{kind:?} (is_zh={is_zh}): {eid} capsule {cap_r:?} overlaps {obs_name} {obs_r:?}"
                    );
                    for &pt in &g.points[1..g.points.len() - 1] {
                        assert!(
                            !point_inside_strict(pt, obs_r),
                            "{kind:?} (is_zh={is_zh}): {eid} interior point {pt:?} inside {obs_name} {obs_r:?}"
                        );
                    }
                }
            }
        }

        // Unobstructed preset edges stay identical to direct `sample_edge_path`.
        let bp = game_logic_blueprint_preset(false);
        let bp_paths = compute_document_edge_paths(&bp, vp1, EdgeType::Bezier);
        for eid in ["bp-e1", "bp-e2", "bp-e3", "bp-e4", "bp-e5", "bp-e6", "bp-e7", "bp-e8", "bp-e9", "bp-e10"] {
            let e = bp.edges.iter().find(|e| e.id == eid).unwrap();
            let fn_n = bp.nodes.iter().find(|n| n.id == e.from_node).unwrap();
            let tn_n = bp.nodes.iter().find(|n| n.id == e.to_node).unwrap();
            let (p0, s0, _, _) = fn_n.port_world_pos_with_side(&e.from_port).unwrap();
            let (p1, s1, _, _) = tn_n.port_world_pos_with_side(&e.to_port).unwrap();
            let direct = sample_edge_path(EdgeType::Bezier, p0, s0, p1, s1, 1.0);
            let actual = &bp_paths.iter().find(|(id, _)| id == eid).unwrap().1;
            assert_eq!(actual, &direct, "GameLogicBlueprint edge `{eid}` must remain untouched");
        }

        let m3d = procedural_3d_modeling_preset(false);
        let m3d_paths = compute_document_edge_paths(&m3d, vp1, EdgeType::Bezier);
        for eid in ["m3d-e1", "m3d-e2", "m3d-e3", "m3d-e4", "m3d-e5"] {
            let e = m3d.edges.iter().find(|e| e.id == eid).unwrap();
            let fn_n = m3d.nodes.iter().find(|n| n.id == e.from_node).unwrap();
            let tn_n = m3d.nodes.iter().find(|n| n.id == e.to_node).unwrap();
            let (p0, s0, _, _) = fn_n.port_world_pos_with_side(&e.from_port).unwrap();
            let (p1, s1, _, _) = tn_n.port_world_pos_with_side(&e.to_port).unwrap();
            let direct = sample_edge_path(EdgeType::Bezier, p0, s0, p1, s1, 1.0);
            let actual = &m3d_paths.iter().find(|(id, _)| id == eid).unwrap().1;
            assert_eq!(actual, &direct, "Procedural3DModeling edge `{eid}` must remain untouched");
        }
    }
}
