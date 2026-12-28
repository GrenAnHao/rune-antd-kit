//! Headless `RuneTestHarness` E2E integration tests for the **NodeGraph /
//! FlowCanvas** (`antd_rune::node_graph`).

#![forbid(unsafe_code)]

use std::cell::RefCell;
use std::rc::Rc;

use antd_rune::node_graph::{
    BackgroundVariant, EdgeType, FitViewportInsets, FlowCanvas, FlowController, GraphDocument,
    GraphEdge, GraphLayoutKind, GraphNode, GraphSelection, GraphViewport, HandlePosition,
    LayoutDirection, MarkerType, NodeExtent, NodeGraph, NodeGraphPreset, NodeKind, NodePort,
    NodeStatus, PanelPosition, PortDataType, ai_video_pipeline_preset, auto_layout_document,
    clamp_viewport_pan, compute_dag_waves, compute_document_edge_paths,
    compute_fit_viewport_with_insets, compute_floating_edge_params, compute_floating_endpoints,
    distance_to_polyline, game_logic_blueprint_preset, graph_visible_ratio,
    infinite_whiteboard_preset, point_to_segment_dist_sq, procedural_3d_modeling_preset,
    sample_edge_path, sample_edge_path_with_options, subflow_pipeline_preset,
};
use antd_rune::testing::{MatrixConfig, MatrixLocale, RuneTestHarness, run_matrix_with};
use rune::{Key, Mods, PhysicalInput, PointerButton, TextStyle, WheelEvent, col, el, row, text};

fn el_rect<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> [f32; 4] {
    h.elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing element `{key}`"))
        .rect
}

fn has_text<S: 'static>(h: &RuneTestHarness<S>, needle: &str) -> bool {
    h.elements()
        .iter()
        .any(|e| !e.exiting && e.text.as_deref() == Some(needle))
}

fn drag_between<S: 'static>(h: &mut RuneTestHarness<S>, from: (f32, f32), to: (f32, f32), steps: usize) {
    let steps = steps.max(1);
    h.runtime_mut().pointer_move(from.0, from.1);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_down(from.0, from.1);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        h.runtime_mut().pointer_move(
            from.0 + (to.0 - from.0) * t,
            from.1 + (to.1 - from.1) * t,
        );
        h.pump_rendered_frames(1, 1.0 / 60.0);
    }
    h.runtime_mut().pointer_up(to.0, to.1);
    h.pump_rendered_frames(2, 1.0 / 60.0);
}

#[test]
fn node_graph_8way_matrix_zero_dup_keys_and_zero_fps_idle() {
    let report = run_matrix_with(
        MatrixConfig {
            viewport: (1260.0, 680.0),
            ..MatrixConfig::default()
        },
        |_| (),
        |_, cx| {
            col().w_full().padding(12.0).child(
                FlowCanvas::new("e2e-ng")
                    .preset(NodeGraphPreset::AiAgentWorkflow)
                    .show_presets(true)
                    .show_inspector(true)
                    .show_minimap(true)
                    .show_controls(true)
                    .panel(PanelPosition::TopRight, el().child(text("Panel")))
                    .height(460.0)
                    .build(cx),
            )
        },
        |h, variant| {
            let zh = variant.locale == MatrixLocale::ZhCn;
            assert_eq!(antd_rune::locale::is_zh_cn_tag(h.locale().lang_tag()), zh);
            h.assert_no_duplicate_keys();
            h.assert_no_sticky_mouse_focus();
            assert!(
                h.next_wake().is_none(),
                "NodeGraph must idle at strict 0 FPS in {}",
                variant.id()
            );
        },
    );
    assert_eq!(report.variants.len(), 8);
}

#[test]
fn node_graph_preset_switch_selection_add_delete_drag_and_zoom() {
    let mut h = RuneTestHarness::new(
        (),
        |_, cx| {
            col().w(1180.0).padding(12.0).child(
                FlowCanvas::new("ng")
                    .preset(NodeGraphPreset::AiAgentWorkflow)
                    .show_presets(true)
                    .show_inspector(true)
                    .height(480.0)
                    .build(cx),
            )
        },
        (1220.0, 620.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.find("ng/node-ai-prompt").is_some());
    assert!(h.find("ng/node-ai-llm").is_some());

    // Select node -> inspector shows its ID
    h.click_key("ng/node-ai-llm");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(has_text(&h, "ai-llm"), "Inspector should display selected node id 'ai-llm'");

    // Drag node and cancel with Escape -> rolls back position
    let orig_rect = el_rect(&h, "ng/node-ai-llm");
    let cx_p = orig_rect[0] + orig_rect[2] * 0.5;
    let cy_p = orig_rect[1] + 20.0;
    h.runtime_mut().pointer_down(cx_p, cy_p);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_move(cx_p + 60.0, cy_p + 40.0);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.press_key(Key::Escape);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let after_esc = el_rect(&h, "ng/node-ai-llm");
    assert!((after_esc[0] - orig_rect[0]).abs() < 1.5, "Escape should roll back node X");

    // Add node -> count increases & custom node selected
    h.click_key("ng/add-node");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.find("ng/node-custom-node-1").is_some());

    // Delete selected custom node
    h.click_key("ng/delete-selected");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.find("ng/node-custom-node-1").is_none());

    // Switch to Industrial SCADA Process Flow preset
    h.click_key("ng/preset-ScadaProcessFlow");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.find("ng/node-sc-plc").is_some());
    assert!(h.find("ng/node-sc-reactor").is_some());
    assert!(h.find("ng/node-ai-prompt").is_none());

    // Zoom +, -, Fit, Reset
    h.click_key("ng/zoom-in");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.click_key("ng/zoom-fit");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.click_key("ng/zoom-reset");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(has_text(&h, "100%"), "Reset should restore zoom readout to 100%");

    h.assert_no_duplicate_keys();
    h.assert_no_sticky_mouse_focus();
    assert!(h.next_wake().is_none(), "NodeGraph must idle at strict 0 FPS");
}

#[test]
fn node_graph_handle_connection_validation_reconnect_and_delete() {
    let last_doc: Rc<RefCell<Option<GraphDocument>>> = Rc::new(RefCell::new(None));
    let last_doc_c = last_doc.clone();
    let mut h = RuneTestHarness::new(
        (),
        move |_, cx| {
            let doc_cb = last_doc_c.clone();
            col().w(1220.0).padding(12.0).child(
                FlowCanvas::new("conn")
                    .preset(NodeGraphPreset::AiAgentWorkflow)
                    .is_valid_connection(|_doc, cand| cand.to_node != "blocked")
                    .on_change::<()>(move |_, doc, _| {
                        *doc_cb.borrow_mut() = Some(doc);
                    })
                    .height(500.0)
                    .build(cx),
            )
        },
        (1260.0, 660.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    // 1. Valid Text -> Text connection: ai-prompt.query -> ai-guardrail.text_in
    let src = h.find("conn/handle-ai-prompt-query").expect("prompt query handle");
    let dst_ok = h.find("conn/handle-ai-guardrail-text_in").expect("guardrail text handle");
    drag_between(&mut h, src, dst_ok, 6);
    let edges_after_add = last_doc.borrow().as_ref().unwrap().edges.len();
    assert_eq!(edges_after_add, 7, "compatible handle drag must create new edge");

    // 2. Incompatible Text -> Json connection rejected: ai-prompt.query -> ai-tool.args
    let src = h.find("conn/handle-ai-prompt-query").unwrap();
    let dst_bad = h.find("conn/handle-ai-tool-args").unwrap();
    drag_between(&mut h, src, dst_bad, 6);
    assert_eq!(
        last_doc.borrow().as_ref().unwrap().edges.len(),
        7,
        "incompatible port types must be rejected"
    );

    // 3. Self-loop rejected: ai-llm.draft -> ai-llm.prompt_in
    let self_out = h.find("conn/handle-ai-llm-draft").unwrap();
    let self_in = h.find("conn/handle-ai-llm-prompt_in").unwrap();
    drag_between(&mut h, self_out, self_in, 5);
    assert_eq!(
        last_doc.borrow().as_ref().unwrap().edges.len(),
        7,
        "self-loop must be rejected"
    );

    // 4. Real Edge Reconnection: delete `e-p-r`, select newly created `edge-1`, drag its
    //    `edge-end-{new_eid}` handle to `ai-retriever.q_in`, and verify reconnection succeeded.
    let new_eid = last_doc
        .borrow()
        .as_ref()
        .unwrap()
        .edges
        .last()
        .unwrap()
        .id
        .clone();
    assert!(
        h.find(&format!("conn/edge-end-{new_eid}")).is_some(),
        "selected edge exposes reconnect end handle"
    );
    h.click_key("conn/edge-e-p-r");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.click_key("conn/edge-del-e-p-r");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(last_doc.borrow().as_ref().unwrap().edges.len(), 6);

    h.click_key(&format!("conn/edge-{new_eid}"));
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let end_h = h.find(&format!("conn/edge-end-{new_eid}")).expect("reconnect end handle");
    let ret_in = h.find("conn/handle-ai-retriever-q_in").expect("retriever input handle");
    drag_between(&mut h, end_h, ret_in, 6);
    {
        let doc = last_doc.borrow();
        let reconnected = doc.as_ref().unwrap().edges.iter().find(|e| e.id == new_eid).unwrap();
        assert_eq!(reconnected.to_node, "ai-retriever", "reconnected edge must target ai-retriever");
        assert_eq!(reconnected.to_port, "q_in", "reconnected edge must target q_in");
    }

    // Quick-delete button on EdgeLabelRenderer removes the reconnected edge.
    h.click_key(&format!("conn/edge-{new_eid}"));
    h.pump_rendered_frames(1, 1.0 / 60.0);
    let del_btn = format!("conn/edge-del-{new_eid}");
    assert!(h.find(&del_btn).is_some(), "selected edge capsule shows quick delete button");
    h.click_key(&del_btn);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(
        last_doc.borrow().as_ref().unwrap().edges.len(),
        5,
        "EdgeLabelRenderer × button must delete selected edge"
    );

    // 5. Select edge and press keyboard Delete (without sticky mouse focus!)
    h.click_key("conn/edge-e-t-g");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    h.assert_no_sticky_mouse_focus();
    h.press_key(Key::Delete);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(
        last_doc.borrow().as_ref().unwrap().edges.len(),
        4,
        "keyboard Delete must delete selected edge while keeping focus clear"
    );

    h.assert_no_duplicate_keys();
    h.assert_no_sticky_mouse_focus();
    assert!(h.next_wake().is_none());
}

#[test]
fn node_graph_edge_types_and_animated_strict_zero_fps_idle() {
    let mut h = RuneTestHarness::new(
        (),
        |_, cx| {
            col().w(1220.0).padding(12.0).child(
                FlowCanvas::new("anim")
                    .preset(NodeGraphPreset::AiAgentWorkflow)
                    .edge_type(EdgeType::Bezier)
                    .marker_type(MarkerType::ArrowClosed)
                    .animated_edges(false)
                    .height(480.0)
                    .build(cx),
            )
        },
        (1260.0, 640.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    // Default strict 0 FPS idle
    assert!(h.next_wake().is_none() && !h.animating());
    assert!(has_text(&h, "0 FPS IDLE"));

    // Cycle all 5 built-in edge types: Bezier -> SmoothStep -> Step -> Straight -> Floating -> Bezier
    for expected in ["SmoothStep", "Step", "Straight", "Floating", "Bezier"] {
        h.click_key("anim/edge-type");
        h.pump_rendered_frames(2, 1.0 / 60.0);
        assert!(has_text(&h, expected), "expected edge style label `{expected}`");
        assert!(h.next_wake().is_none(), "switching static edge types must remain 0 FPS");
    }

    // Enable animated edges -> wakes and ticks advance smoothly
    h.click_key("anim/animated-toggle");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(has_text(&h, "FLOWING"));
    assert!(h.next_wake().is_some() || h.animating(), "animated edges must actively tick");
    let store = h.store();
    let ticked = h.update_state(|_, tx| NodeGraph::tick(&store, 0.25, tx));
    assert!(ticked, "NodeGraph::tick must return true while animated");

    // Disable animated edges -> returns immediately to strict 0 FPS idle
    h.click_key("anim/animated-toggle");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    h.settle_all();
    h.step(0.0);
    assert!(has_text(&h, "0 FPS IDLE"));
    assert!(
        h.next_wake().is_none() && !h.animating(),
        "disabling animation must return to 0 FPS (next_wake={:?}, animating={})",
        h.next_wake(),
        h.animating()
    );
    let ticked_off = h.update_state(|_, tx| NodeGraph::tick(&store, 0.5, tx));
    assert!(!ticked_off, "NodeGraph::tick must return false when idle");
}

#[test]
fn node_graph_multiselect_selection_box_group_drag_and_shortcuts() {
    let last_doc: Rc<RefCell<Option<GraphDocument>>> = Rc::new(RefCell::new(None));
    let last_doc_c = last_doc.clone();
    let mut h = RuneTestHarness::new(
        (),
        move |_, cx| {
            let doc_cb = last_doc_c.clone();
            col().w(1220.0).padding(12.0).child(
                FlowCanvas::new("ms")
                    .preset(NodeGraphPreset::AiAgentWorkflow)
                    .on_change::<()>(move |_, doc, _| *doc_cb.borrow_mut() = Some(doc))
                    .height(500.0)
                    .build(cx),
            )
        },
        (1260.0, 660.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    // Shift+Click multi-selects two nodes
    h.click_key("ms/node-ai-prompt");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().physical_input(PhysicalInput::Modifiers(Mods::SHIFT));
    h.click_key("ms/node-ai-retriever");
    h.runtime_mut().physical_input(PhysicalInput::Modifiers(Mods::NONE));
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(has_text(&h, "Multi-Selection"));

    // Group drag moves BOTH selected nodes by identical delta
    let p_before = el_rect(&h, "ms/node-ai-prompt");
    let r_before = el_rect(&h, "ms/node-ai-retriever");
    drag_between(
        &mut h,
        (p_before[0] + p_before[2] * 0.5, p_before[1] + 20.0),
        (p_before[0] + p_before[2] * 0.5 + 40.0, p_before[1] + 60.0),
        4,
    );
    let p_after = el_rect(&h, "ms/node-ai-prompt");
    let r_after = el_rect(&h, "ms/node-ai-retriever");
    let pdx = p_after[0] - p_before[0];
    let rdx = r_after[0] - r_before[0];
    assert!(pdx > 10.0, "group drag should translate prompt node");
    assert!((pdx - rdx).abs() < 2.0, "group drag must move all selected nodes by same delta: {pdx} vs {rdx}");

    // Shift+Drag in Pan mode also performs SelectionBox marquee selection
    let cv = el_rect(&h, "ms/canvas");
    h.runtime_mut().physical_input(PhysicalInput::Modifiers(Mods::SHIFT));
    drag_between(&mut h, (cv[0] + 6.0, cv[1] + 6.0), (cv[0] + cv[2] - 6.0, cv[1] + cv[3] - 6.0), 5);
    h.runtime_mut().physical_input(PhysicalInput::Modifiers(Mods::NONE));
    assert!(has_text(&h, "Multi-Selection"), "Shift+Drag marquee must multi-select nodes");

    // Box select mode marquee selects multiple nodes cleanly
    h.click_key("ms/select-mode");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    drag_between(&mut h, (cv[0] + 6.0, cv[1] + 6.0), (cv[0] + cv[2] - 6.0, cv[1] + cv[3] - 6.0), 5);
    assert!(has_text(&h, "Multi-Selection"));

    // Ctrl+D duplicates selection
    let active_texts: Vec<String> = h
        .elements()
        .into_iter()
        .filter(|e| !e.exiting && e.path.contains("inspector"))
        .filter_map(|e| e.text)
        .collect();
    h.press_key_with_mods(Key::Command('d'), Mods::CTRL);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let doc_nodes_len = last_doc.borrow().as_ref().unwrap().nodes.len();
    assert!(
        doc_nodes_len > 5,
        "Ctrl+D must duplicate selected nodes (len={doc_nodes_len}, insp={active_texts:?}, has_copy1={}, has_toolbar={})",
        h.find("ms/node-copy-1").is_some(),
        h.find("ms/node-toolbar-duplicate").is_some(),
    );

    // Ctrl+A selects all nodes
    h.press_key_with_mods(Key::Command('a'), Mods::CTRL);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(has_text(&h, "Multi-Selection"));
    h.assert_no_duplicate_keys();
    h.assert_no_sticky_mouse_focus();
}

#[test]
fn node_graph_resizer_subflow_group_drag_and_node_toolbar() {
    let last_doc: Rc<RefCell<Option<GraphDocument>>> = Rc::new(RefCell::new(None));
    let last_doc_c = last_doc.clone();
    let mut h = RuneTestHarness::new(
        (),
        move |_, cx| {
            let doc_cb = last_doc_c.clone();
            col().w(1220.0).padding(12.0).child(
                FlowCanvas::new("sf")
                    .preset(NodeGraphPreset::SubFlowPipeline)
                    .on_change::<()>(move |_, doc, _| *doc_cb.borrow_mut() = Some(doc))
                    .height(520.0)
                    .build(cx),
            )
        },
        (1260.0, 680.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    // Select a node -> NodeResizer corner handle appears and resizes cleanly
    h.click_key("sf/node-sf-webhook");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let w_before = el_rect(&h, "sf/node-sf-webhook")[2];
    let se = h.find("sf/resizer-sf-webhook-se").expect("se resizer handle");
    drag_between(&mut h, se, (se.0 + 60.0, se.1 + 40.0), 4);
    let w_after = el_rect(&h, "sf/node-sf-webhook")[2];
    assert!(w_after > w_before + 20.0, "dragging SE resizer should widen node: {w_before} -> {w_after}");

    // Escape mid-resize rolls back
    let se2 = h.find("sf/resizer-sf-webhook-se").unwrap();
    h.runtime_mut().pointer_down(se2.0, se2.1);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_move(se2.0 + 80.0, se2.1 + 40.0);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.press_key(Key::Escape);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let w_esc = el_rect(&h, "sf/node-sf-webhook")[2];
    assert!((w_esc - w_after).abs() < 2.0, "Escape must roll back resize");

    // Min-size clamp: dragging SE resizer far inward never shrinks below min width
    let se_min = h.find("sf/resizer-sf-webhook-se").unwrap();
    drag_between(&mut h, se_min, (se_min.0 - 300.0, se_min.1 - 300.0), 4);
    let w_min = el_rect(&h, "sf/node-sf-webhook")[2];
    assert!(w_min >= 100.0, "min-size clamp must prevent node collapse: {w_min}");

    // Drag SubFlow parent container `sf-grp-ingest` -> moves children `sf-parser` and `sf-enrich`
    let g_before = el_rect(&h, "sf/node-sf-grp-ingest");
    let c1_before = el_rect(&h, "sf/node-sf-parser");
    let c2_before = el_rect(&h, "sf/node-sf-enrich");
    drag_between(
        &mut h,
        (g_before[0] + 60.0, g_before[1] + 12.0),
        (g_before[0] + 100.0, g_before[1] + 52.0),
        4,
    );
    let g_after = el_rect(&h, "sf/node-sf-grp-ingest");
    let c1_after = el_rect(&h, "sf/node-sf-parser");
    let c2_after = el_rect(&h, "sf/node-sf-enrich");
    let gdx = g_after[0] - g_before[0];
    assert!(gdx > 10.0, "group container should move");
    assert!((c1_after[0] - c1_before[0] - gdx).abs() < 2.0, "child parser must move with group");
    assert!((c2_after[0] - c2_before[0] - gdx).abs() < 2.0, "child enrich must move with group");

    // NodeToolbar: Duplicate, Status cycle, Group/Ungroup, Delete
    h.click_key("sf/node-sf-webhook");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    let count_before = last_doc.borrow().as_ref().unwrap().nodes.len();
    h.click_key("sf/node-toolbar-duplicate");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(last_doc.borrow().as_ref().unwrap().nodes.len(), count_before + 1);
    h.click_key("sf/node-toolbar-status");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.click_key("sf/node-toolbar-delete");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(last_doc.borrow().as_ref().unwrap().nodes.len(), count_before);

    // Group & Ungroup cycle via NodeToolbar
    h.click_key("sf/node-sf-webhook");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.click_key("sf/node-toolbar-group");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(last_doc.borrow().as_ref().unwrap().nodes.len(), count_before + 1, "Group must insert a parent Group node");
    h.click_key("sf/node-toolbar-group");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(last_doc.borrow().as_ref().unwrap().nodes.len(), count_before, "Ungroup must remove parent Group node");

    h.assert_no_duplicate_keys();
    h.assert_no_sticky_mouse_focus();
    assert!(h.next_wake().is_none());
}

#[test]
fn node_graph_undo_redo_json_layout_minimap_controls_and_zoom_to_cursor() {
    let last_doc: Rc<RefCell<Option<GraphDocument>>> = Rc::new(RefCell::new(None));
    let last_doc_c = last_doc.clone();
    let mut h = RuneTestHarness::new(
        (),
        move |_, cx| {
            let doc_cb = last_doc_c.clone();
            col().w(1220.0).padding(12.0).child(
                FlowCanvas::new("all")
                    .preset(NodeGraphPreset::AiAgentWorkflow)
                    .background(BackgroundVariant::Dots)
                    .show_minimap(true)
                    .show_controls(true)
                    .on_change::<()>(move |_, doc, _| *doc_cb.borrow_mut() = Some(doc))
                    .height(500.0)
                    .build(cx),
            )
        },
        (1260.0, 660.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    // Save JSON snapshot, add node, undo, redo, restore JSON
    h.click_key("all/json-snapshot");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.click_key("all/add-node");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(last_doc.borrow().as_ref().unwrap().nodes.len(), 6);

    h.press_key_with_mods(Key::Command('z'), Mods::CTRL);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(last_doc.borrow().as_ref().unwrap().nodes.len(), 5, "Ctrl+Z must undo add-node");

    h.press_key_with_mods(Key::Command('y'), Mods::CTRL);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(last_doc.borrow().as_ref().unwrap().nodes.len(), 6, "Ctrl+Y must redo add-node");

    h.click_key("all/json-restore");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(last_doc.borrow().as_ref().unwrap().nodes.len(), 5, "JSON Restore must revert document");

    // Cycle background variant: Dots -> Lines -> Cross -> Dots
    for expected in ["Lines", "Cross", "Dots"] {
        h.click_key("all/bg-variant");
        h.pump_rendered_frames(1, 1.0 / 60.0);
        assert!(has_text(&h, expected), "expected background label `{expected}`");
    }

    // Auto-Layout TB & LR via dropdown selector
    h.click_key("ng-act-layout");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.click_key("ng-layout-tb");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let p_tb = el_rect(&h, "all/node-ai-prompt");
    let g_tb = el_rect(&h, "all/node-ai-guardrail");
    assert!(g_tb[1] > p_tb[1], "TB auto-layout must stack downstream nodes downward");

    h.click_key("ng-act-layout");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.click_key("ng-layout-lr");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let p_lr = el_rect(&h, "all/node-ai-prompt");
    let g_lr = el_rect(&h, "all/node-ai-guardrail");
    assert!(g_lr[0] > p_lr[0], "LR auto-layout must arrange downstream nodes rightward");

    // MiniMap click pans viewport
    let before_pan = el_rect(&h, "all/node-ai-prompt");
    let mm = el_rect(&h, "all/minimap");
    h.click_at(mm[0] + mm[2] * 0.85, mm[1] + mm[3] * 0.25);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let after_pan = el_rect(&h, "all/node-ai-prompt");
    assert!(
        (after_pan[0] - before_pan[0]).abs() > 2.0 || (after_pan[1] - before_pan[1]).abs() > 2.0,
        "clicking MiniMap must pan canvas viewport"
    );

    // Wheel Zoom-to-Cursor increases zoom while keeping cursor anchored on world point
    let cv = el_rect(&h, "all/canvas");
    let n_before = el_rect(&h, "all/node-ai-llm");
    let anchor_x = n_before[0];
    let anchor_y = n_before[1];
    h.runtime_mut().wheel_event(WheelEvent::new(0.0, 120.0).at(anchor_x, anchor_y));
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let n_after = el_rect(&h, "all/node-ai-llm");
    assert!(n_after[2] > n_before[2] * 1.08, "upward wheel zoom must enlarge node card width");
    assert!(
        (n_after[0] - anchor_x).abs() < 2.5 && (n_after[1] - anchor_y).abs() < 2.5,
        "zoom-to-cursor must keep world anchor stationary: before=({anchor_x},{anchor_y}) after=({},{}) cv={cv:?}",
        n_after[0],
        n_after[1]
    );

    // Controls Lock blocks add/drag while staying 0 FPS
    h.click_key("all/controls-lock");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let locked_before = el_rect(&h, "all/node-ai-llm");
    drag_between(
        &mut h,
        (locked_before[0] + 40.0, locked_before[1] + 20.0),
        (locked_before[0] + 120.0, locked_before[1] + 60.0),
        3,
    );
    let locked_after = el_rect(&h, "all/node-ai-llm");
    assert!((locked_after[0] - locked_before[0]).abs() < 1.0, "locked canvas must prevent node drag");

    h.assert_no_duplicate_keys();
    h.assert_no_sticky_mouse_focus();
    assert!(h.next_wake().is_none(), "NodeGraph must idle at strict 0 FPS");
}

// ── Sprint 15: 12 Bug Fixes & 4 E2E Interaction Closures ──────────────────────────────────────────

fn rects_overlap_strict(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] < b[0] + b[2] - 0.5
        && a[0] + a[2] > b[0] + 0.5
        && a[1] < b[1] + b[3] - 0.5
        && a[1] + a[3] > b[1] + 0.5
}

#[test]
fn sprint15_subflow_tb_and_lr_group_aware_layout_zero_overlap_and_ports() {
    // TB mode
    let mut tb = subflow_pipeline_preset(true);
    auto_layout_document(&mut tb, LayoutDirection::TopToBottom);
    for gid in ["sf-grp-ingest", "sf-grp-agent"] {
        let g = tb.nodes.iter().find(|n| n.id == gid).unwrap();
        let children: Vec<_> = tb
            .nodes
            .iter()
            .filter(|n| n.parent_id.as_deref() == Some(gid))
            .collect();
        for ch in &children {
            assert!(
                ch.y - g.y >= 55.5,
                "TB group {gid} top pad too small for {}: {} - {} = {}",
                ch.id,
                ch.y,
                g.y,
                ch.y - g.y
            );
            assert!(ch.x - g.x >= 27.5, "TB group {gid} left pad too small");
            assert!(
                (g.x + g.width()) - (ch.x + ch.width()) >= 27.5,
                "TB group {gid} right pad too small"
            );
            assert!(
                (g.y + g.height()) - (ch.y + ch.height()) >= 23.5,
                "TB group {gid} bottom pad too small"
            );
        }
        for i in 0..children.len() {
            for j in (i + 1)..children.len() {
                assert!(
                    !rects_overlap_strict(children[i].rect_world(), children[j].rect_world()),
                    "TB children overlap inside {gid}: {} vs {}",
                    children[i].id,
                    children[j].id
                );
            }
        }
    }
    let webhook = tb.nodes.iter().find(|n| n.id == "sf-webhook").unwrap();
    let g_ing = tb.nodes.iter().find(|n| n.id == "sf-grp-ingest").unwrap();
    let g_ag = tb.nodes.iter().find(|n| n.id == "sf-grp-agent").unwrap();
    let sink = tb.nodes.iter().find(|n| n.id == "sf-sink").unwrap();
    assert!(g_ing.y > webhook.y + webhook.height());
    assert!(g_ag.y > g_ing.y + g_ing.height());
    assert!(sink.y > g_ag.y + g_ag.height());
    assert_eq!(sink.inputs[0].resolved_position(), HandlePosition::Top);
    let exec_tb = tb.nodes.iter().find(|n| n.id == "sf-executor").unwrap();
    let crit_tb = tb.nodes.iter().find(|n| n.id == "sf-critic").unwrap();
    assert_eq!(exec_tb.outputs[0].resolved_position(), HandlePosition::Right);
    let crit_ev = crit_tb.inputs.iter().find(|p| p.id == "evidence").unwrap();
    assert_eq!(crit_ev.resolved_position(), HandlePosition::Left);

    let insets = FitViewportInsets {
        top: 24.0,
        right: 24.0,
        bottom: 24.0,
        left: 24.0,
        avoid_rects: vec![[922.0, 414.0, 178.0, 126.0], [0.0, 372.0, 54.0, 168.0]],
    };
    let fit_tb = compute_fit_viewport_with_insets(&tb, 1100.0, 540.0, GraphViewport::default(), &insets);
    assert!(fit_tb.zoom >= 0.55, "TB SubFlow FitView zoom should stay readable, got {}", fit_tb.zoom);

    // LR mode
    let mut lr = subflow_pipeline_preset(true);
    auto_layout_document(&mut lr, LayoutDirection::LeftToRight);
    let g_ag_lr = lr.nodes.iter().find(|n| n.id == "sf-grp-agent").unwrap();
    assert!(g_ag_lr.width() <= 560.0 && g_ag_lr.height() >= 280.0, "LR agent group should stay compact/unflattened: {}x{}", g_ag_lr.width(), g_ag_lr.height());
    let exec_lr = lr.nodes.iter().find(|n| n.id == "sf-executor").unwrap();
    let crit_lr = lr.nodes.iter().find(|n| n.id == "sf-critic").unwrap();
    assert_eq!(exec_lr.outputs[0].resolved_position(), HandlePosition::Bottom);
    let crit_ev_lr = crit_lr.inputs.iter().find(|p| p.id == "evidence").unwrap();
    assert_eq!(crit_ev_lr.resolved_position(), HandlePosition::Top);
    let g_ing_lr = lr.nodes.iter().find(|n| n.id == "sf-grp-ingest").unwrap();
    let sink_lr = lr.nodes.iter().find(|n| n.id == "sf-sink").unwrap();
    assert!(!rects_overlap_strict(g_ing_lr.rect_world(), g_ag_lr.rect_world()));
    assert!(sink_lr.x > g_ag_lr.x + g_ag_lr.width());
}

#[test]
fn sprint15_node_resizer_keeps_header_compact_and_elevates_selected_z_order() {
    let mut h = RuneTestHarness::new(
        (),
        |_, cx| {
            col().w(1220.0).padding(12.0).child(
                FlowCanvas::new("zord")
                    .preset(NodeGraphPreset::AiAgentWorkflow)
                    .height(520.0)
                    .build(cx),
            )
        },
        (1260.0, 680.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    h.click_key("zord/node-ai-llm");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let se = h.find("zord/resizer-ai-llm-se").expect("se resizer");
    drag_between(&mut h, se, (se.0 + 100.0, se.1 + 56.0), 4);

    let els = h.elements();
    let pos_of = |key: &str| {
        els.iter()
            .position(|e| !e.exiting && e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing element {key}"))
    };
    let i_bg_edges = pos_of("zord/edges-bg-layer");
    let i_prompt_node = pos_of("zord/node-ai-prompt");
    let i_prompt_handle = pos_of("zord/handle-ai-prompt-query");
    let i_sel_llm = pos_of("zord/node-ai-llm");
    assert!(i_sel_llm > i_bg_edges, "selected node must render above background edges");
    assert!(i_sel_llm > i_prompt_node, "selected node must render above unselected sibling nodes");
    assert!(
        i_sel_llm > i_prompt_handle,
        "selected/resized node must render above unselected sibling port handles"
    );
}

#[test]
fn sprint15_group_action_pushes_unselected_siblings_outside_and_undo_restores() {
    let last_doc: Rc<RefCell<Option<GraphDocument>>> = Rc::new(RefCell::new(None));
    let last_doc_c = last_doc.clone();
    let mut h = RuneTestHarness::new(
        (),
        move |_, cx| {
            let doc_cb = last_doc_c.clone();
            col().w(1260.0).padding(12.0).child(
                FlowCanvas::new("grp")
                    .preset(NodeGraphPreset::AiAgentWorkflow)
                    .on_change::<()>(move |_, doc, _| *doc_cb.borrow_mut() = Some(doc))
                    .height(540.0)
                    .build(cx),
            )
        },
        (1300.0, 700.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    // Select 3 nodes: ai-prompt, ai-retriever, ai-llm
    h.click_key("grp/node-ai-prompt");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().physical_input(PhysicalInput::Modifiers(Mods::SHIFT));
    h.click_key("grp/node-ai-retriever");
    h.click_key("grp/node-ai-llm");
    h.runtime_mut().physical_input(PhysicalInput::Modifiers(Mods::NONE));
    h.pump_rendered_frames(2, 1.0 / 60.0);

    let orig_tool = el_rect(&h, "grp/node-ai-tool");
    h.click_key("grp/node-toolbar-group");
    h.pump_rendered_frames(2, 1.0 / 60.0);

    let doc = last_doc.borrow().clone().expect("doc after group");
    let group = doc.nodes.iter().find(|n| n.is_group()).expect("new group node");
    let tool = doc.nodes.iter().find(|n| n.id == "ai-tool").unwrap();
    let guardrail = doc.nodes.iter().find(|n| n.id == "ai-guardrail").unwrap();
    let g_rect = [group.x - 20.0, group.y - 20.0, group.width() + 40.0, group.height() + 40.0];
    assert!(!rects_overlap_strict(g_rect, tool.rect_world()), "unselected ai-tool must be pushed outside new group");
    assert!(!rects_overlap_strict(g_rect, guardrail.rect_world()), "unselected ai-guardrail must not overlap new group");

    // Undo restores node count, parent_id = None, and original selection (Multi 3 nodes)
    h.press_key_with_mods(Key::Command('z'), Mods::CTRL);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let undone = last_doc.borrow().clone().unwrap();
    assert!(!undone.nodes.iter().any(|n| n.is_group()), "Undo must remove created group");
    assert!(undone.nodes.iter().all(|n| n.parent_id.is_none()), "Undo must clear parent_id");
    assert!(has_text(&h, "Multi-Selection"), "Undo must restore 3-node multi-selection");
    let restored_tool = el_rect(&h, "grp/node-ai-tool");
    assert!((restored_tool[0] - orig_tool[0]).abs() < 2.0, "Undo must restore pushed sibling position");
}

#[test]
fn sprint15_minimap_drag_stays_clamped_and_preserves_visible_graph() {
    let mut h = RuneTestHarness::new(
        (),
        |_, cx| {
            col().w(1220.0).padding(12.0).child(
                FlowCanvas::new("mm")
                    .preset(NodeGraphPreset::AiAgentWorkflow)
                    .show_minimap(true)
                    .height(500.0)
                    .build(cx),
            )
        },
        (1260.0, 660.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    let cv = el_rect(&h, "mm/canvas");
    let mm = el_rect(&h, "mm/minimap");
    let prompt_before = el_rect(&h, "mm/node-ai-prompt");
    // Drag right inside MiniMap (+60, +20)
    drag_between(&mut h, (mm[0] + 78.0, mm[1] + 52.0), (mm[0] + 138.0, mm[1] + 72.0), 6);
    let prompt_after = el_rect(&h, "mm/node-ai-prompt");
    assert!(
        prompt_after[0] < prompt_before[0],
        "dragging MiniMap viewport box right should pan graph left"
    );
    let any_visible = ["ai-prompt", "ai-retriever", "ai-llm", "ai-tool", "ai-guardrail"]
        .iter()
        .any(|id| rects_overlap_strict(el_rect(&h, &format!("mm/node-{id}")), cv));
    assert!(any_visible, "graph must remain visible after MiniMap drag");

    // Aggressive drag far out must stay clamped
    drag_between(&mut h, (mm[0] + 20.0, mm[1] + 20.0), (mm[0] + 320.0, mm[1] + 260.0), 8);
    let any_visible_2 = ["ai-prompt", "ai-retriever", "ai-llm", "ai-tool", "ai-guardrail"]
        .iter()
        .any(|id| rects_overlap_strict(el_rect(&h, &format!("mm/node-{id}")), cv));
    assert!(any_visible_2, "clamped MiniMap drag must never fling whole graph off-screen");

    // Direct helper check
    let doc = subflow_pipeline_preset(false);
    let wild_vp = GraphViewport {
        pan_x: 99_999.0,
        pan_y: -99_999.0,
        zoom: 1.0,
        ..GraphViewport::default()
    };
    let clamped = clamp_viewport_pan(&doc, 900.0, 540.0, wild_vp);
    assert!(graph_visible_ratio(&doc, 900.0, 540.0, clamped) > 0.0);
}

#[test]
fn sprint15_wheel_zoom_to_cursor() {
    let mut h = RuneTestHarness::new(
        (),
        |_, cx| {
            col().w(1220.0).padding(12.0).child(
                FlowCanvas::new("wh")
                    .preset(NodeGraphPreset::AiAgentWorkflow)
                    .height(500.0)
                    .build(cx),
            )
        },
        (1260.0, 660.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    let cv = el_rect(&h, "wh/canvas");
    let before_w = el_rect(&h, "wh/node-ai-llm")[2];
    h.runtime_mut().wheel_event(
        WheelEvent::new(0.0, 120.0)
            .ticks(Some(1.0))
            .at(cv[0] + cv[2] * 0.5, cv[1] + cv[3] * 0.5),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let after_w = el_rect(&h, "wh/node-ai-llm")[2];
    assert!(
        after_w > before_w * 1.1 && after_w < before_w * 1.25,
        "wheel ticks=+1 must zoom in once (~1.15x, no double-zoom): before={before_w}, after={after_w}"
    );

    h.runtime_mut().wheel_event(
        WheelEvent::new(0.0, -120.0)
            .ticks(Some(-1.0))
            .at(cv[0] + cv[2] * 0.5, cv[1] + cv[3] * 0.5),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let back_w = el_rect(&h, "wh/node-ai-llm")[2];
    assert!(
        (back_w - before_w).abs() < 2.0,
        "wheel ticks=-1 must zoom back out cleanly: before={before_w}, back={back_w}"
    );
}

#[test]
fn sprint15_edge_curve_direct_click_and_reconnect_valid_invalid_escape() {
    let last_doc: Rc<RefCell<Option<GraphDocument>>> = Rc::new(RefCell::new(None));
    let last_doc_c = last_doc.clone();
    let mut h = RuneTestHarness::new(
        (),
        move |_, cx| {
            let doc_cb = last_doc_c.clone();
            col().w(1260.0).padding(12.0).child(
                FlowCanvas::new("ec")
                    .preset(NodeGraphPreset::AiAgentWorkflow)
                    .edge_type(EdgeType::Bezier)
                    .on_change::<()>(move |_, doc, _| *doc_cb.borrow_mut() = Some(doc))
                    .height(540.0)
                    .build(cx),
            )
        },
        (1300.0, 700.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    // Geometry helper check
    assert!((point_to_segment_dist_sq([5.0, 3.0], [0.0, 0.0], [10.0, 0.0]) - 9.0).abs() < 1e-3);
    assert!((distance_to_polyline([5.0, 4.0], &[[0.0, 0.0], [10.0, 0.0]]) - 4.0).abs() < 1e-3);

    // Direct curve click away from pill midpoint on `e-p-r` (ai-prompt.query -> ai-retriever.q_in)
    let p0 = h.find("ec/handle-ai-prompt-query").expect("prompt query");
    let p1 = h.find("ec/handle-ai-retriever-q_in").expect("retriever q_in");
    let geom = sample_edge_path(
        EdgeType::Bezier,
        [p0.0, p0.1],
        HandlePosition::Right,
        [p1.0, p1.1],
        HandlePosition::Left,
        1.0,
    );
    let curve_pt = geom.points[geom.points.len() / 5];
    h.click_at(curve_pt[0], curve_pt[1]);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(
        has_text(&h, "e-p-r"),
        "clicking directly on curve body (t=0.2) must select edge e-p-r"
    );

    // Reconnect edge-end: invalid target rejected (Json port `ai-tool.args`)
    let end_h = h.find("ec/edge-end-e-p-r").expect("reconnect end handle");
    let bad_dst = h.find("ec/handle-ai-tool-args").expect("incompatible json port");
    drag_between(&mut h, end_h, bad_dst, 5);
    assert!(last_doc.borrow().is_none(), "invalid reconnect must not emit change");

    // Reconnect edge-end: Escape cancels rollback
    let end_h2 = h.find("ec/edge-end-e-p-r").unwrap();
    let ok_dst = h.find("ec/handle-ai-guardrail-text_in").unwrap();
    h.runtime_mut().pointer_down(end_h2.0, end_h2.1);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_move(ok_dst.0, ok_dst.1);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.press_key(Key::Escape);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(last_doc.borrow().is_none(), "Escape reconnect must roll back cleanly");

    // Reconnect edge-end: valid target commits
    let end_h3 = h.find("ec/edge-end-e-p-r").unwrap();
    drag_between(&mut h, end_h3, ok_dst, 6);
    let after_end = last_doc.borrow().clone().expect("valid end reconnect committed");
    let epr = after_end.edges.iter().find(|e| e.id == "e-p-r").unwrap();
    assert_eq!(epr.to_node, "ai-guardrail");
    assert_eq!(epr.to_port, "text_in");

    // Remove existing `e-l-g` so `ai-llm.draft -> ai-guardrail.text_in` is non-duplicate, then
    // reconnect edge-start of `e-p-r` to `ai-llm.draft`.
    h.click_key("ec/edge-e-l-g");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.click_key("ec/edge-del-e-l-g");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.click_key("ec/edge-e-p-r");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    let start_h = h.find("ec/edge-start-e-p-r").expect("reconnect start handle");
    let llm_draft = h.find("ec/handle-ai-llm-draft").expect("llm draft output");
    drag_between(&mut h, start_h, llm_draft, 6);
    let after_start = last_doc.borrow().clone().unwrap();
    let epr2 = after_start.edges.iter().find(|e| e.id == "e-p-r").unwrap();
    assert_eq!(epr2.from_node, "ai-llm");
    assert_eq!(epr2.from_port, "draft");
}

#[test]
fn sprint15_node_toolbar_flips_below_when_near_top() {
    let mut h = RuneTestHarness::new(
        (),
        |_, cx| {
            col().w(1220.0).padding(12.0).child(
                FlowCanvas::new("ntb")
                    .preset(NodeGraphPreset::AiAgentWorkflow)
                    .height(500.0)
                    .build(cx),
            )
        },
        (1260.0, 660.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    let cv = el_rect(&h, "ntb/canvas");
    let ret = el_rect(&h, "ntb/node-ai-retriever");
    // Drag retriever straight up to near canvas top edge
    drag_between(
        &mut h,
        (ret[0] + ret[2] * 0.5, ret[1] + 20.0),
        (ret[0] + ret[2] * 0.5, cv[1] + 18.0),
        6,
    );
    let ret_top = el_rect(&h, "ntb/node-ai-retriever");
    let tb = el_rect(&h, "ntb/node-toolbar");
    assert!(
        tb[1] >= ret_top[1] + ret_top[3] + 4.0,
        "NodeToolbar must flip below node near top edge: tb={tb:?} node={ret_top:?}"
    );
}

#[test]
fn sprint15_toolbar_zero_y_jump_across_mode_and_selection_switches() {
    for (win_w, graph_w, label) in [(1300.0_f32, 1260.0_f32, "2-row"), (1560.0_f32, 1520.0_f32, "1-row")] {
        let mut h = RuneTestHarness::new(
            (),
            move |_, cx| {
                col().w(graph_w).padding(12.0).child(
                    FlowCanvas::new("tbj")
                        .preset(NodeGraphPreset::AiAgentWorkflow)
                        .height(500.0)
                        .build(cx),
                )
            },
            (win_w, 660.0),
        );
        h.pump_rendered_frames(3, 1.0 / 60.0);

        let tb = el_rect(&h, "tbj/toolbar");
        let rst = el_rect(&h, "tbj/zoom-reset");
        assert!(
            rst[0] + rst[2] <= tb[0] + tb[2] + 0.5,
            "zoom-reset clips past toolbar right edge in {label} ({win_w}px): rst={rst:?} tb={tb:?}"
        );
        let base_y = el_rect(&h, "tbj/canvas")[1];
        for key in [
            "tbj/edge-type",
            "tbj/edge-type",
            "tbj/edge-type",
            "tbj/edge-type",
            "tbj/animated-toggle",
            "tbj/animated-toggle",
            "tbj/select-mode",
            "tbj/select-mode",
            "tbj/add-node",
            "tbj/undo",
            "tbj/redo",
        ] {
            h.click_key(key);
            h.pump_rendered_frames(2, 1.0 / 60.0);
            let cur_y = el_rect(&h, "tbj/canvas")[1];
            assert!(
                (cur_y - base_y).abs() < 0.5,
                "canvas Y jumped in {label} ({win_w}px) after clicking {key}: base={base_y} cur={cur_y}"
            );
        }
        h.assert_no_duplicate_keys();
    }
}

#[test]
fn sprint15_fit_view_avoids_minimap_controls_and_top_right_panel() {
    let mut h = RuneTestHarness::new(
        (),
        |_, cx| {
            col().w(1220.0).padding(12.0).child(
                FlowCanvas::new("fit")
                    .preset(NodeGraphPreset::AiAgentWorkflow)
                    .show_minimap(true)
                    .show_controls(true)
                    .panel(PanelPosition::TopRight, el().w(160.0).h(26.0).child(text("Flow Canvas Panel")))
                    .height(540.0)
                    .build(cx),
            )
        },
        (1260.0, 700.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    for (preset_btn, node_ids) in [
        ("fit/preset-AiAgentWorkflow", vec!["ai-prompt", "ai-retriever", "ai-llm", "ai-tool", "ai-guardrail"]),
        ("fit/preset-ScadaProcessFlow", vec!["sc-plc", "sc-pid", "sc-valve", "sc-reactor", "sc-alarm"]),
        ("fit/preset-SubFlowPipeline", vec!["sf-webhook", "sf-parser", "sf-enrich", "sf-planner", "sf-executor", "sf-critic", "sf-sink"]),
    ] {
        h.click_key(preset_btn);
        h.pump_rendered_frames(2, 1.0 / 60.0);
        h.click_key("fit/controls-fit");
        h.pump_rendered_frames(2, 1.0 / 60.0);
        let mm = el_rect(&h, "fit/minimap");
        let ctrl = el_rect(&h, "fit/controls");
        let panel = el_rect(&h, "fit/panel-0");
        for nid in node_ids {
            let nr = el_rect(&h, &format!("fit/node-{nid}"));
            assert!(!rects_overlap_strict(nr, mm), "{nid} overlaps MiniMap after FitView");
            assert!(!rects_overlap_strict(nr, ctrl), "{nid} overlaps Controls after FitView");
            assert!(!rects_overlap_strict(nr, panel), "{nid} overlaps TopRight Panel after FitView");
        }
    }
}

#[test]
fn sprint15_marquee_three_nodes_group_drag_and_undo_selection() {
    let mut h = RuneTestHarness::new(
        (),
        |_, cx| {
            col().w(1260.0).padding(12.0).child(
                FlowCanvas::new("m3")
                    .preset(NodeGraphPreset::AiAgentWorkflow)
                    .height(540.0)
                    .build(cx),
            )
        },
        (1300.0, 700.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    let r_p = el_rect(&h, "m3/node-ai-prompt");
    let r_r = el_rect(&h, "m3/node-ai-retriever");
    let r_l = el_rect(&h, "m3/node-ai-llm");
    let r_t = el_rect(&h, "m3/node-ai-tool");
    let r_g = el_rect(&h, "m3/node-ai-guardrail");

    // Marquee box covering prompt, retriever, llm (excluding tool & guardrail)
    h.click_key("m3/select-mode");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    let x0 = r_p[0] - 12.0;
    let y0 = r_r[1] - 12.0;
    let x1 = r_l[0] + r_l[2] + 10.0;
    let y1 = r_l[1] + r_l[3] + 12.0;
    drag_between(&mut h, (x0, y0), (x1, y1), 6);
    assert!(has_text(&h, "Multi-Selection"));
    assert!(has_text(&h, "3"), "expected 3 selected nodes in inspector");

    // Group drag moves all 3 by identical delta while tool/guardrail stay stationary
    drag_between(
        &mut h,
        (r_p[0] + r_p[2] * 0.5, r_p[1] + 20.0),
        (r_p[0] + r_p[2] * 0.5 + 40.0, r_p[1] + 60.0),
        5,
    );
    let r_p2 = el_rect(&h, "m3/node-ai-prompt");
    let r_r2 = el_rect(&h, "m3/node-ai-retriever");
    let r_l2 = el_rect(&h, "m3/node-ai-llm");
    let r_t2 = el_rect(&h, "m3/node-ai-tool");
    let r_g2 = el_rect(&h, "m3/node-ai-guardrail");
    let dx = r_p2[0] - r_p[0];
    let dy = r_p2[1] - r_p[1];
    assert!(dx > 15.0 && dy > 15.0);
    assert!(((r_r2[0] - r_r[0]) - dx).abs() < 2.0 && ((r_r2[1] - r_r[1]) - dy).abs() < 2.0);
    assert!(((r_l2[0] - r_l[0]) - dx).abs() < 2.0 && ((r_l2[1] - r_l[1]) - dy).abs() < 2.0);
    assert!((r_t2[0] - r_t[0]).abs() < 1.0 && (r_g2[0] - r_g[0]).abs() < 1.0);
}

#[test]
fn sprint15_undo_preserves_selection_and_add_node_avoids_overlap() {
    let last_doc: Rc<RefCell<Option<GraphDocument>>> = Rc::new(RefCell::new(None));
    let last_doc_c = last_doc.clone();
    let mut h = RuneTestHarness::new(
        (),
        move |_, cx| {
            let doc_cb = last_doc_c.clone();
            col().w(1260.0).padding(12.0).child(
                FlowCanvas::new("uo")
                    .preset(NodeGraphPreset::ScadaProcessFlow)
                    .on_change::<()>(move |_, doc, _| *doc_cb.borrow_mut() = Some(doc))
                    .height(540.0)
                    .build(cx),
            )
        },
        (1300.0, 700.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    // Drag sc-pid then undo -> sc-pid stays selected
    h.click_key("uo/node-sc-pid");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    let orig_pid = el_rect(&h, "uo/node-sc-pid");
    drag_between(
        &mut h,
        (orig_pid[0] + 40.0, orig_pid[1] + 20.0),
        (orig_pid[0] + 100.0, orig_pid[1] + 60.0),
        4,
    );
    h.press_key_with_mods(Key::Command('z'), Mods::CTRL);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(has_text(&h, "sc-pid"), "Undo must keep sc-pid selected");
    assert!((el_rect(&h, "uo/node-sc-pid")[0] - orig_pid[0]).abs() < 2.0);

    // Add 3 nodes on SCADA preset -> zero overlap with any existing non-group node
    for _ in 0..3 {
        h.click_key("uo/add-node");
        h.pump_rendered_frames(2, 1.0 / 60.0);
    }
    let doc = last_doc.borrow().clone().unwrap();
    let custom_nodes: Vec<_> = doc.nodes.iter().filter(|n| n.id.starts_with("custom-node-")).collect();
    assert_eq!(custom_nodes.len(), 3);
    for cn in &custom_nodes {
        for other in &doc.nodes {
            if other.id == cn.id || other.is_group() {
                continue;
            }
            assert!(
                !rects_overlap_strict(cn.rect_world(), other.rect_world()),
                "added node {} overlaps {}",
                cn.id,
                other.id
            );
        }
    }
}

#[test]
fn sprint15_subflow_parent_drag_and_child_auto_expand_with_escape_rollback() {
    let mut h = RuneTestHarness::new(
        (),
        |_, cx| {
            col().w(1260.0).padding(12.0).child(
                FlowCanvas::new("sfe")
                    .preset(NodeGraphPreset::SubFlowPipeline)
                    .height(540.0)
                    .build(cx),
            )
        },
        (1300.0, 700.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    // Closure #1: Dragging parent group header moves group + children identically
    let g0 = el_rect(&h, "sfe/node-sf-grp-ingest");
    let p0 = el_rect(&h, "sfe/node-sf-parser");
    let e0 = el_rect(&h, "sfe/node-sf-enrich");
    drag_between(&mut h, (g0[0] + 60.0, g0[1] + 10.0), (g0[0] + 120.0, g0[1] + 50.0), 5);
    let g1 = el_rect(&h, "sfe/node-sf-grp-ingest");
    let p1 = el_rect(&h, "sfe/node-sf-parser");
    let e1 = el_rect(&h, "sfe/node-sf-enrich");
    let gdx = g1[0] - g0[0];
    let gdy = g1[1] - g0[1];
    assert!(gdx > 15.0 && gdy > 10.0);
    assert!(((p1[0] - p0[0]) - gdx).abs() < 2.0 && ((p1[1] - p0[1]) - gdy).abs() < 2.0);
    assert!(((e1[0] - e0[0]) - gdx).abs() < 2.0 && ((e1[1] - e0[1]) - gdy).abs() < 2.0);

    // Closure #2: Dragging child node past parent bounds auto-expands parent group
    let grp_w_before = g1[2];
    let p_cur = el_rect(&h, "sfe/node-sf-parser");
    drag_between(
        &mut h,
        (p_cur[0] + p_cur[2] * 0.5, p_cur[1] + 20.0),
        (p_cur[0] + p_cur[2] * 0.5 + 140.0, p_cur[1] + 20.0),
        5,
    );
    let g2 = el_rect(&h, "sfe/node-sf-grp-ingest");
    let p2 = el_rect(&h, "sfe/node-sf-parser");
    assert!(
        g2[2] > grp_w_before + 40.0,
        "dragging child past group bounds must auto-expand parent: {grp_w_before} -> {}",
        g2[2]
    );
    assert!(
        p2[0] + p2[2] <= g2[0] + g2[2] - 8.0,
        "expanded group must still enclose child node"
    );

    // Escape mid-drag rolls back both child AND expanded group
    let p_esc_start = el_rect(&h, "sfe/node-sf-parser");
    let g_esc_start = el_rect(&h, "sfe/node-sf-grp-ingest");
    h.runtime_mut()
        .pointer_down(p_esc_start[0] + p_esc_start[2] * 0.5, p_esc_start[1] + 20.0);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut()
        .pointer_move(p_esc_start[0] + p_esc_start[2] * 0.5 + 160.0, p_esc_start[1] + 20.0);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.press_key(Key::Escape);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let g_esc_end = el_rect(&h, "sfe/node-sf-grp-ingest");
    let p_esc_end = el_rect(&h, "sfe/node-sf-parser");
    assert!((g_esc_end[2] - g_esc_start[2]).abs() < 1.5, "Escape must roll back group expansion");
    assert!((p_esc_end[0] - p_esc_start[0]).abs() < 1.5, "Escape must roll back child position");

    assert!(h.next_wake().is_none(), "SubFlow must idle at strict 0 FPS");
}

// ── Sprint 15b: Z-Order Layering & Marquee Edge Curve Click Regressions ──────────────────────────

fn point_in_rect(pt: [f32; 2], rect: [f32; 4]) -> bool {
    pt[0] >= rect[0] && pt[0] <= rect[0] + rect[2] && pt[1] >= rect[1] && pt[1] <= rect[1] + rect[3]
}

#[test]
fn sprint15b_marquee_mode_short_click_selects_edge_curve_and_respects_modifiers() {
    let mut h = RuneTestHarness::new(
        (),
        |_, cx| {
            col().w(1260.0).padding(12.0).child(
                FlowCanvas::new("mqe")
                    .preset(NodeGraphPreset::AiAgentWorkflow)
                    .edge_type(EdgeType::Bezier)
                    .height(540.0)
                    .build(cx),
            )
        },
        (1300.0, 700.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    // Switch to marquee (框选) mode.
    h.click_key("mqe/select-mode");
    h.pump_rendered_frames(2, 1.0 / 60.0);

    // Curve point on `e-p-r` (ai-prompt.query -> ai-retriever.q_in) away from its label capsule.
    let p0 = h.find("mqe/handle-ai-prompt-query").expect("prompt query handle");
    let p1 = h.find("mqe/handle-ai-retriever-q_in").expect("retriever q_in handle");
    let geom_epr = sample_edge_path(
        EdgeType::Bezier,
        [p0.0, p0.1],
        HandlePosition::Right,
        [p1.0, p1.1],
        HandlePosition::Left,
        1.0,
    );
    let epr_pt = geom_epr.points[geom_epr.points.len() / 5];
    let epr_pill = el_rect(&h, "mqe/edge-e-p-r");
    assert!(
        !point_in_rect(epr_pt, epr_pill),
        "test curve point {epr_pt:?} must lie outside capsule {epr_pill:?}"
    );
    h.click_at(epr_pt[0], epr_pt[1]);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(has_text(&h, "e-p-r"), "marquee short click must select edge e-p-r");
    assert!(
        h.find("mqe/edge-end-e-p-r").is_some(),
        "selected edge must show reconnect end handle"
    );

    // Shift + short click on `e-p-l` curve body adds it to multi-selection.
    let l1 = h.find("mqe/handle-ai-llm-prompt_in").expect("llm prompt_in handle");
    let geom_epl = sample_edge_path(
        EdgeType::Bezier,
        [p0.0, p0.1],
        HandlePosition::Right,
        [l1.0, l1.1],
        HandlePosition::Left,
        1.0,
    );
    let epl_pt = geom_epl.points[geom_epl.points.len() / 4];
    let epl_pill = el_rect(&h, "mqe/edge-e-p-l");
    assert!(
        !point_in_rect(epl_pt, epl_pill),
        "test curve point {epl_pt:?} must lie outside capsule {epl_pill:?}"
    );
    h.runtime_mut().physical_input(PhysicalInput::Modifiers(Mods::SHIFT));
    h.click_at(epl_pt[0], epl_pt[1]);
    h.runtime_mut().physical_input(PhysicalInput::Modifiers(Mods::NONE));
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(
        has_text(&h, "Multi-Selection"),
        "Shift+click on second edge curve in marquee mode must enter Multi-Selection"
    );

    // Ctrl + short click on `e-p-l` toggles it back off, leaving single `e-p-r`.
    h.runtime_mut().physical_input(PhysicalInput::Modifiers(Mods::CTRL));
    h.click_at(epl_pt[0], epl_pt[1]);
    h.runtime_mut().physical_input(PhysicalInput::Modifiers(Mods::NONE));
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(has_text(&h, "e-p-r"), "Ctrl+click toggle must leave e-p-r selected");
    assert!(
        !has_text(&h, "Multi-Selection"),
        "Ctrl+click toggle must exit Multi-Selection"
    );

    h.assert_no_duplicate_keys();
    h.assert_no_sticky_mouse_focus();
    assert!(h.next_wake().is_none(), "FlowCanvas must idle at strict 0 FPS");
}

#[test]
fn sprint15b_selected_group_renders_below_edges_and_capsules_with_resizer_and_click_intact() {
    let mut h = RuneTestHarness::new(
        (),
        |_, cx| {
            col().w(1260.0).padding(12.0).child(
                FlowCanvas::new("gz")
                    .preset(NodeGraphPreset::SubFlowPipeline)
                    .height(540.0)
                    .build(cx),
            )
        },
        (1300.0, 700.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    // Select `sf-grp-ingest` via its header bar.
    let g_ing = el_rect(&h, "gz/node-sf-grp-ingest");
    h.click_at(g_ing[0] + 60.0, g_ing[1] + 12.0);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(has_text(&h, "sf-grp-ingest"), "expected sf-grp-ingest selected in inspector");

    {
        let els = h.elements();
        let pos_of = |key: &str| {
            els.iter()
                .position(|e| !e.exiting && e.key.as_deref() == Some(key))
                .unwrap_or_else(|| panic!("missing element {key}"))
        };
        let i_grp = pos_of("gz/node-sf-grp-ingest");
        let i_bg_edges = pos_of("gz/edges-bg-layer");
        assert!(
            i_bg_edges > i_grp,
            "edges-bg-layer must render above selected Group sf-grp-ingest"
        );
        for cap in ["gz/edge-sf-e1", "gz/edge-sf-e2", "gz/edge-sf-e3", "gz/edge-sf-e4"] {
            let i_cap = pos_of(cap);
            assert!(
                i_cap > i_bg_edges && i_bg_edges > i_grp,
                "capsule {cap} ({i_cap}) > edges-bg ({i_bg_edges}) > selected Group ({i_grp})"
            );
        }
        let i_e3 = pos_of("gz/edge-sf-e3");
        let i_resizer = pos_of("gz/resizer-sf-grp-ingest-se");
        let i_toolbar = pos_of("gz/node-toolbar");
        let i_overlay = pos_of("gz/overlay-layer");
        assert!(i_resizer > i_e3, "Group resizer handle must render above edge capsules");
        assert!(i_toolbar > i_e3, "NodeToolbar must render above edge capsules");
        assert!(i_overlay > i_toolbar, "overlay-layer must render above NodeToolbar");
    }

    // Select `sf-grp-agent` and confirm its internal edges/capsules also sit above it.
    let g_ag = el_rect(&h, "gz/node-sf-grp-agent");
    h.click_at(g_ag[0] + 60.0, g_ag[1] + 12.0);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(has_text(&h, "sf-grp-agent"), "expected sf-grp-agent selected in inspector");
    {
        let els = h.elements();
        let pos_of = |key: &str| {
            els.iter()
                .position(|e| !e.exiting && e.key.as_deref() == Some(key))
                .unwrap_or_else(|| panic!("missing element {key}"))
        };
        let i_ag = pos_of("gz/node-sf-grp-agent");
        let i_bg_edges = pos_of("gz/edges-bg-layer");
        assert!(i_bg_edges > i_ag, "edges-bg-layer must render above selected sf-grp-agent");
        for cap in ["gz/edge-sf-e5", "gz/edge-sf-e6", "gz/edge-sf-e7"] {
            assert!(
                pos_of(cap) > i_bg_edges && i_bg_edges > i_ag,
                "internal capsule {cap} must render above selected sf-grp-agent"
            );
        }
    }

    // Re-select `sf-grp-ingest` and verify its SE resizer corner still drags properly.
    let g_ing2 = el_rect(&h, "gz/node-sf-grp-ingest");
    h.click_at(g_ing2[0] + 60.0, g_ing2[1] + 12.0);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let w_before = el_rect(&h, "gz/node-sf-grp-ingest")[2];
    let se = h.find("gz/resizer-sf-grp-ingest-se").expect("group se resizer handle");
    drag_between(&mut h, se, (se.0 + 30.0, se.1 + 20.0), 4);
    let w_after = el_rect(&h, "gz/node-sf-grp-ingest")[2];
    assert!(
        w_after > w_before + 10.0,
        "Group SE resizer must remain interactive: {w_before} -> {w_after}"
    );

    // Unselected edge capsule in empty space remains directly clickable.
    h.click_key("gz/edge-sf-e3");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(has_text(&h, "sf-e3"), "clicking unselected capsule sf-e3 must select it");

    h.assert_no_duplicate_keys();
    h.assert_no_sticky_mouse_focus();
    assert!(h.next_wake().is_none(), "SubFlow must idle at strict 0 FPS");
}

#[test]
fn sprint15b_unselected_standard_node_renders_above_unselected_edge_capsule() {
    let mut h = RuneTestHarness::new(
        (),
        |_, cx| {
            col().w(1260.0).padding(12.0).child(
                FlowCanvas::new("nc")
                    .preset(NodeGraphPreset::AiAgentWorkflow)
                    .height(540.0)
                    .build(cx),
            )
        },
        (1300.0, 700.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    // Select an unrelated node so both `ai-prompt` and `e-p-l` are unselected.
    h.click_key("nc/node-ai-guardrail");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    {
        let els = h.elements();
        let pos_of = |key: &str| {
            els.iter()
                .position(|e| !e.exiting && e.key.as_deref() == Some(key))
                .unwrap_or_else(|| panic!("missing element {key}"))
        };
        let i_bg = pos_of("nc/edges-bg-layer");
        let i_pill = pos_of("nc/edge-e-p-l");
        let i_prompt = pos_of("nc/node-ai-prompt");
        let i_handle = pos_of("nc/handle-ai-prompt-query");
        let i_fg = pos_of("nc/edges-fg-layer");
        let i_sel = pos_of("nc/node-ai-guardrail");
        assert!(i_pill > i_bg, "unselected capsule must render above unselected edges");
        assert!(
            i_prompt > i_pill,
            "unselected standard node ({i_prompt}) must render above unselected capsule ({i_pill})"
        );
        assert!(i_handle > i_pill, "unselected handle must render above unselected capsule");
        assert!(
            i_sel > i_fg && i_fg > i_prompt,
            "selected node > edges-fg > unselected standard node"
        );
    }

    // Selecting the capsule elevates it above unselected standard nodes.
    h.click_key("nc/edge-e-p-l");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(has_text(&h, "e-p-l"), "clicking capsule e-p-l must select it");
    {
        let els = h.elements();
        let pos_of = |key: &str| {
            els.iter()
                .position(|e| !e.exiting && e.key.as_deref() == Some(key))
                .unwrap_or_else(|| panic!("missing element {key}"))
        };
        assert!(
            pos_of("nc/edge-e-p-l") > pos_of("nc/node-ai-prompt"),
            "selected capsule must elevate above unselected standard nodes"
        );
    }

    h.assert_no_duplicate_keys();
    h.assert_no_sticky_mouse_focus();
    assert!(h.next_wake().is_none(), "FlowCanvas must idle at strict 0 FPS");
}

// ── Sprint 17: Proportional Viewport Scaling ─────────────────────────────────────────────────────

fn zoom_to_exact<S: 'static>(
    h: &mut RuneTestHarness<S>,
    prefix: &str,
    target_zoom: f32,
    anchor: (f32, f32),
) {
    h.click_key(&format!("{prefix}/zoom-reset"));
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let mut rem = target_zoom.clamp(0.25, 2.5).ln() / 1.15_f32.ln();
    while rem.abs() > 1e-4 {
        let step = rem.clamp(-2.5, 2.5);
        let dy = if step > 0.0 { 120.0 } else { -120.0 };
        h.runtime_mut().wheel_event(
            WheelEvent::new(0.0, dy)
                .ticks(Some(step))
                .at(anchor.0, anchor.1),
        );
        h.pump_rendered_frames(1, 1.0 / 60.0);
        rem -= step;
    }
    h.pump_rendered_frames(2, 1.0 / 60.0);
}

fn assert_ratio(label: &str, actual: f32, base: f32, zoom: f32, rel_tol: f32, abs_tol: f32) {
    let expected = base * zoom;
    let err = (actual - expected).abs();
    let max_err = abs_tol.max(expected * rel_tol);
    assert!(
        err <= max_err,
        "{label} at {zoom:.2}x did not scale proportionally: actual={actual:.2}, base={base:.2}, expected={expected:.2}, err={err:.2}, max={max_err:.2}"
    );
}

#[test]
fn sprint17_proportional_world_scaling_and_screen_chrome_invariance() {
    let mut h = RuneTestHarness::new(
        (),
        |_, cx| {
            col().w(1360.0).padding(12.0).child(
                FlowCanvas::new("s17")
                    .preset(NodeGraphPreset::AiAgentWorkflow)
                    .show_controls(true)
                    .show_minimap(true)
                    .height(600.0)
                    .build(cx),
            )
        },
        (1400.0, 760.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    // Select `ai-llm` so NodeToolbar is mounted across all zoom levels.
    // Settle the selection fill/border color transition before zooming so the
    // immediate 0-FPS assertions below isolate zoom itself.
    h.click_key("s17/node-ai-llm");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    h.settle_all();
    let llm_1x = el_rect(&h, "s17/node-ai-llm");
    let anchor = (llm_1x[0] + llm_1x[2] * 0.5, llm_1x[1] + llm_1x[3] * 0.5);

    // Baseline 1.0x measurements.
    zoom_to_exact(&mut h, "s17", 1.0, anchor);
    let node_1 = el_rect(&h, "s17/node-ai-llm");
    let hdr_1 = el_rect(&h, "s17/node-ai-llm-header");
    let title_1 = el_rect(&h, "s17/node-ai-llm-title");
    let sub_1 = el_rect(&h, "s17/node-ai-llm-subtitle");
    let status_1 = el_rect(&h, "s17/node-ai-llm-status");
    let prow_1 = el_rect(&h, "s17/node-ai-llm-port-row-0");
    let plbl_1 = el_rect(&h, "s17/node-ai-llm-port-lbl-prompt_in");
    let hdot_1 = el_rect(&h, "s17/handle-dot-ai-llm-prompt_in");
    let cap_1 = el_rect(&h, "s17/edge-e-p-l");
    let cap_lbl_1 = el_rect(&h, "s17/edge-lbl-e-p-l");
    let ctrl_1 = el_rect(&h, "s17/controls");
    let mm_1 = el_rect(&h, "s17/minimap");
    let ntb_1 = el_rect(&h, "s17/node-toolbar");

    for zoom in [0.5_f32, 2.0_f32] {
        let cur_llm = el_rect(&h, "s17/node-ai-llm");
        let cur_anchor = (cur_llm[0] + cur_llm[2] * 0.5, cur_llm[1] + cur_llm[3] * 0.5);
        zoom_to_exact(&mut h, "s17", zoom, cur_anchor);

        let node = el_rect(&h, "s17/node-ai-llm");
        let hdr = el_rect(&h, "s17/node-ai-llm-header");
        let title = el_rect(&h, "s17/node-ai-llm-title");
        let sub = el_rect(&h, "s17/node-ai-llm-subtitle");
        let status = el_rect(&h, "s17/node-ai-llm-status");
        let prow = el_rect(&h, "s17/node-ai-llm-port-row-0");
        let plbl = el_rect(&h, "s17/node-ai-llm-port-lbl-prompt_in");
        let hdot = el_rect(&h, "s17/handle-dot-ai-llm-prompt_in");
        let hhit = el_rect(&h, "s17/handle-ai-llm-prompt_in");
        let cap = el_rect(&h, "s17/edge-e-p-l");
        let cap_lbl = el_rect(&h, "s17/edge-lbl-e-p-l");
        let ctrl = el_rect(&h, "s17/controls");
        let mm = el_rect(&h, "s17/minimap");
        let ntb = el_rect(&h, "s17/node-toolbar");

        assert_ratio("node.w", node[2], node_1[2], zoom, 0.04, 1.0);
        assert_ratio("node.h", node[3], node_1[3], zoom, 0.04, 1.0);
        assert_ratio("header.h", hdr[3], hdr_1[3], zoom, 0.05, 1.0);
        assert_ratio("title.h", title[3], title_1[3], zoom, 0.06, 1.0);
        assert_ratio("subtitle.h", sub[3], sub_1[3], zoom, 0.06, 1.0);
        assert_ratio("status.h", status[3], status_1[3], zoom, 0.06, 1.0);
        assert_ratio("status.w", status[2], status_1[2], zoom, 0.14, 1.5);
        assert_ratio("port_row.h", prow[3], prow_1[3], zoom, 0.05, 1.0);
        assert_ratio("port_lbl.h", plbl[3], plbl_1[3], zoom, 0.06, 1.0);
        assert_ratio("handle_dot.w", hdot[2], hdot_1[2], zoom, 0.05, 0.5);
        assert_ratio("handle_dot.h", hdot[3], hdot_1[3], zoom, 0.05, 0.5);
        assert_ratio("edge_capsule.h", cap[3], cap_1[3], zoom, 0.05, 1.0);
        assert_ratio("edge_lbl.h", cap_lbl[3], cap_lbl_1[3], zoom, 0.06, 1.0);

        if zoom < 1.0 {
            assert!(
                hhit[2] >= 14.0 && hhit[3] >= 14.0,
                "handle hit target must keep >=14px ergonomic floor at {zoom}x: {hhit:?}"
            );
        }

        // Screen-space chrome strictly remains 1.0x.
        assert!(
            (ctrl[2] - ctrl_1[2]).abs() < 1.0 && (ctrl[3] - ctrl_1[3]).abs() < 1.0,
            "Controls must stay 1.0x at {zoom}x: {ctrl:?} vs {ctrl_1:?}"
        );
        assert!(
            (mm[2] - mm_1[2]).abs() < 1.0 && (mm[3] - mm_1[3]).abs() < 1.0,
            "MiniMap must stay 1.0x at {zoom}x: {mm:?} vs {mm_1:?}"
        );
        assert!(
            (ntb[2] - ntb_1[2]).abs() < 1.0 && (ntb[3] - ntb_1[3]).abs() < 1.0,
            "NodeToolbar must stay 1.0x at {zoom}x: {ntb:?} vs {ntb_1:?}"
        );
        let gap_above = node[1] - (ntb[1] + ntb[3]);
        let gap_below = ntb[1] - (node[1] + node[3]);
        assert!(
            (gap_above - 8.0).abs() < 1.5 || (gap_below - 8.0).abs() < 1.5,
            "NodeToolbar must sit 8px outside scaled node at {zoom}x: node={node:?}, ntb={ntb:?}"
        );

        h.assert_no_duplicate_keys();
        h.assert_no_sticky_mouse_focus();
        assert!(
            h.next_wake().is_none() && !h.animating(),
            "FlowCanvas must idle at strict 0 FPS immediately after zoom {zoom}x (next_wake={:?}, animating={}, reasons={:?})",
            h.next_wake(),
            h.animating(),
            h.runtime().animating_reasons(),
        );
    }

    // Extreme zoom-out safety smoke check (0.25x — safe font/lh floors, no panic, >=14px hit box).
    let llm_now = el_rect(&h, "s17/node-ai-llm");
    zoom_to_exact(
        &mut h,
        "s17",
        0.25,
        (llm_now[0] + llm_now[2] * 0.5, llm_now[1] + llm_now[3] * 0.5),
    );
    let hhit_min = el_rect(&h, "s17/handle-ai-llm-prompt_in");
    assert!(hhit_min[2] >= 14.0 && hhit_min[3] >= 14.0);
    assert!(h.next_wake().is_none() && !h.animating());

    // SubFlow Group container header & title scale proportionally across 0.6x / 1.0x / 2.0x.
    h.click_key("s17/preset-SubFlowPipeline");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    h.settle_all();
    let g_now = el_rect(&h, "s17/node-sf-grp-ingest");
    zoom_to_exact(
        &mut h,
        "s17",
        1.0,
        (g_now[0] + g_now[2] * 0.5, g_now[1] + 20.0),
    );
    let gh_1 = el_rect(&h, "s17/node-sf-grp-ingest-header");
    let gt_1 = el_rect(&h, "s17/node-sf-grp-ingest-title");
    for zoom in [0.6_f32, 2.0_f32] {
        let g_cur = el_rect(&h, "s17/node-sf-grp-ingest");
        zoom_to_exact(
            &mut h,
            "s17",
            zoom,
            (g_cur[0] + g_cur[2] * 0.5, g_cur[1] + 20.0),
        );
        let gh = el_rect(&h, "s17/node-sf-grp-ingest-header");
        let gt = el_rect(&h, "s17/node-sf-grp-ingest-title");
        assert_ratio("group.header.h", gh[3], gh_1[3], zoom, 0.05, 1.0);
        assert_ratio("group.title.h", gt[3], gt_1[3], zoom, 0.06, 1.0);
        assert!(h.next_wake().is_none() && !h.animating());
    }
}

#[test]
fn sprint17_handle_vertical_alignment_across_zooms() {
    let mut h = RuneTestHarness::new(
        (),
        |_, cx| {
            col().w(1460.0).padding(12.0).child(
                FlowCanvas::new("aln")
                    .preset(NodeGraphPreset::AiAgentWorkflow)
                    .height(620.0)
                    .build(cx),
            )
        },
        (1500.0, 780.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    let checks: &[(&str, &str, usize, bool)] = &[
        ("ai-prompt", "query", 0, true),
        ("ai-llm", "prompt_in", 0, false),
        ("ai-llm", "ctx_in", 1, false),
        ("ai-llm", "call", 0, true),
        ("ai-llm", "draft", 1, true),
        ("ai-guardrail", "text_in", 0, false),
        ("ai-guardrail", "tool_in", 1, false),
        ("ai-guardrail", "safe_out", 0, true),
    ];

    for zoom in [0.6_f32, 1.0_f32, 1.5_f32, 2.0_f32] {
        let llm = el_rect(&h, "aln/node-ai-llm");
        zoom_to_exact(
            &mut h,
            "aln",
            zoom,
            (llm[0] + llm[2] * 0.5, llm[1] + llm[3] * 0.5),
        );
        for &(nid, pid, row_idx, is_right) in checks {
            let nrect = el_rect(&h, &format!("aln/node-{nid}"));
            let hrect = el_rect(&h, &format!("aln/handle-{nid}-{pid}"));
            let rrect = el_rect(&h, &format!("aln/node-{nid}-port-row-{row_idx}"));
            let lrect = el_rect(&h, &format!("aln/node-{nid}-port-lbl-{pid}"));
            let hcx = hrect[0] + hrect[2] * 0.5;
            let hcy = hrect[1] + hrect[3] * 0.5;
            let rcy = rrect[1] + rrect[3] * 0.5;
            let lcy = lrect[1] + lrect[3] * 0.5;
            let expected_cx = if is_right {
                nrect[0] + nrect[2]
            } else {
                nrect[0]
            };
            assert!(
                (hcx - expected_cx).abs() <= 1.2,
                "{nid}.{pid} handle X misaligned at {zoom}x: hcx={hcx:.2}, edge={expected_cx:.2}"
            );
            assert!(
                (hcy - rcy).abs() <= 1.2,
                "{nid}.{pid} handle Y misaligned with row at {zoom}x: hcy={hcy:.2}, rcy={rcy:.2}"
            );
            assert!(
                (hcy - lcy).abs() <= 1.8,
                "{nid}.{pid} handle Y misaligned with label at {zoom}x: hcy={hcy:.2}, lcy={lcy:.2}"
            );
        }
        assert!(h.next_wake().is_none() && !h.animating());
    }
}

#[test]
fn sprint17_zoomed_2x_interactions_drag_curve_click_handle_connect_and_resizer() {
    let last_doc: Rc<RefCell<Option<GraphDocument>>> = Rc::new(RefCell::new(None));
    let last_doc_c = last_doc.clone();
    let mut h = RuneTestHarness::new(
        (),
        move |_, cx| {
            let doc_cb = last_doc_c.clone();
            col().w(1880.0).padding(12.0).child(
                FlowCanvas::new("z2")
                    .preset(NodeGraphPreset::AiAgentWorkflow)
                    .edge_type(EdgeType::Bezier)
                    .on_change::<()>(move |_, doc, _| *doc_cb.borrow_mut() = Some(doc))
                    .height(760.0)
                    .build(cx),
            )
        },
        (1920.0, 960.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    // Zoom to 2.0x anchored at the canvas center so prompt, llm, guardrail & e-p-l stay visible.
    let cv = el_rect(&h, "z2/canvas");
    zoom_to_exact(&mut h, "z2", 2.0, (cv[0] + cv[2] * 0.5, cv[1] + cv[3] * 0.5));
    let prompt_2x = el_rect(&h, "z2/node-ai-prompt");
    assert!(
        (prompt_2x[2] / 166.0 - 2.0).abs() < 0.08,
        "expected ~2.0x zoom width, got {}",
        prompt_2x[2]
    );

    // Pan from a verified empty canvas point (outside all nodes) so `ai-prompt`, `ai-llm`, and
    // `ai-guardrail` sit comfortably inside the canvas.
    let pr0 = el_rect(&h, "z2/node-ai-prompt");
    let gr0 = el_rect(&h, "z2/node-ai-guardrail");
    let graph_cx = (pr0[0] + gr0[0] + gr0[2]) * 0.5;
    let graph_cy = (pr0[1] + gr0[1] + gr0[3]) * 0.5;
    let want_dx = cv[0] + cv[2] * 0.5 - graph_cx;
    let want_dy = cv[1] + cv[3] * 0.5 - graph_cy;
    if want_dx.abs() > 10.0 || want_dy.abs() > 10.0 {
        let pan_start = (cv[0] + 12.0, cv[1] + 12.0);
        for nid in ["ai-prompt", "ai-retriever", "ai-llm", "ai-tool", "ai-guardrail"] {
            let nr = el_rect(&h, &format!("z2/node-{nid}"));
            assert!(
                !point_in_rect([pan_start.0, pan_start.1], nr),
                "pan start {pan_start:?} must lie outside node {nid} ({nr:?})"
            );
        }
        drag_between(
            &mut h,
            pan_start,
            (
                pan_start.0 + want_dx.clamp(-600.0, 600.0),
                pan_start.1 + want_dy.clamp(-300.0, 300.0),
            ),
            6,
        );
    }

    // 1. Node drag at 2.0x: screen (+40, -40) => world (+20, -20) -> (520, 100), staying clear of
    //    `ai-guardrail` at x=740.
    let llm_before = el_rect(&h, "z2/node-ai-llm");
    drag_between(
        &mut h,
        (llm_before[0] + llm_before[2] * 0.5, llm_before[1] + 24.0),
        (llm_before[0] + llm_before[2] * 0.5 + 40.0, llm_before[1] - 16.0),
        6,
    );
    let llm_after = el_rect(&h, "z2/node-ai-llm");
    assert!(
        (llm_after[0] - llm_before[0] - 40.0).abs() <= 2.5
            && (llm_after[1] - llm_before[1] + 40.0).abs() <= 2.5,
        "2x node drag screen delta mismatch: before={llm_before:?}, after={llm_after:?}"
    );
    {
        let doc = last_doc.borrow();
        let llm_doc = doc.as_ref().unwrap().nodes.iter().find(|n| n.id == "ai-llm").unwrap();
        assert!(
            (llm_doc.x - 520.0).abs() <= 0.5 && (llm_doc.y - 100.0).abs() <= 0.5,
            "2x node drag world delta mismatch: ({}, {}) expected (520, 100)",
            llm_doc.x,
            llm_doc.y
        );
    }

    // 2. Manual NodeResizer at 2.0x enlarges card width WITHOUT altering header/title font height
    //    (+40, +40 screen => +20, +20 world -> right edge 706 < ai-guardrail.x 740).
    let hdr_before = el_rect(&h, "z2/node-ai-llm-header");
    let title_before = el_rect(&h, "z2/node-ai-llm-title");
    let se = h.find("z2/resizer-ai-llm-se").expect("2x se resizer");
    drag_between(&mut h, se, (se.0 + 40.0, se.1 + 40.0), 5);
    let llm_resized = el_rect(&h, "z2/node-ai-llm");
    let hdr_after = el_rect(&h, "z2/node-ai-llm-header");
    let title_after = el_rect(&h, "z2/node-ai-llm-title");
    assert!(
        llm_resized[2] >= llm_after[2] + 27.0,
        "2x resizer should widen card (snapped 166->180 world => 332->360 screen): {} -> {}",
        llm_after[2],
        llm_resized[2]
    );
    assert!(
        (hdr_after[3] - hdr_before[3]).abs() < 0.5,
        "manual resize must not change header height: {} -> {}",
        hdr_before[3],
        hdr_after[3]
    );
    assert!(
        (title_after[3] - title_before[3]).abs() < 0.5,
        "manual resize must not change title font height: {} -> {}",
        title_before[3],
        title_after[3]
    );

    // 3. Direct edge curve click at 2.0x on `e-p-l` (outside capsule).
    let p0 = h.find("z2/handle-ai-prompt-query").expect("prompt query handle");
    let p1 = h.find("z2/handle-ai-llm-prompt_in").expect("llm prompt_in handle");
    let geom_epl = sample_edge_path(
        EdgeType::Bezier,
        [p0.0, p0.1],
        HandlePosition::Right,
        [p1.0, p1.1],
        HandlePosition::Left,
        2.0,
    );
    let curve_pt = geom_epl.points[geom_epl.points.len() / 5];
    let pill = el_rect(&h, "z2/edge-e-p-l");
    assert!(
        !point_in_rect(curve_pt, pill),
        "test curve point {curve_pt:?} must lie outside capsule {pill:?}"
    );
    h.click_at(curve_pt[0], curve_pt[1]);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(
        has_text(&h, "e-p-l"),
        "direct curve click at 2.0x must select edge e-p-l"
    );

    // Deselect `e-p-l` so its layer-9 reconnect handle does not intercept the
    // source port handle during the connection drag below.
    h.press_key(Key::Escape);
    h.pump_rendered_frames(2, 1.0 / 60.0);

    // 4. Handle connection drag at 2.0x: ai-prompt.query -> ai-guardrail.text_in.
    let src = h.find("z2/handle-ai-prompt-query").expect("src handle");
    let dst = h.find("z2/handle-ai-guardrail-text_in").expect("dst handle");
    let mm = el_rect(&h, "z2/minimap");
    assert!(
        point_in_rect([src.0, src.1], cv) && !point_in_rect([src.0, src.1], mm),
        "src handle {src:?} must be visible inside canvas {cv:?} and outside minimap {mm:?}"
    );
    assert!(
        point_in_rect([dst.0, dst.1], cv) && !point_in_rect([dst.0, dst.1], mm),
        "dst handle {dst:?} must be visible inside canvas {cv:?} and outside minimap {mm:?}"
    );
    let edge_count_before = last_doc.borrow().as_ref().unwrap().edges.len();
    drag_between(&mut h, src, dst, 8);
    {
        let doc = last_doc.borrow();
        let edges = &doc.as_ref().unwrap().edges;
        assert_eq!(
            edges.len(),
            edge_count_before + 1,
            "2x handle drag must create new edge"
        );
        assert!(
            edges.iter().any(|e| e.from_node == "ai-prompt"
                && e.from_port == "query"
                && e.to_node == "ai-guardrail"
                && e.to_port == "text_in"),
            "new edge must link ai-prompt.query -> ai-guardrail.text_in"
        );
    }

    h.assert_no_duplicate_keys();
    h.assert_no_sticky_mouse_focus();
    // Wait for any post-drag hover/color transition (e.g. handle/edge release fade) to finish naturally.
    let settled_frames = h.pump_until_idle(1.0 / 60.0, 60);
    assert!(
        h.next_wake().is_none() && !h.animating(),
        "FlowCanvas must idle at strict 0 FPS after 2x interactions (settled_frames={settled_frames}, next_wake={:?}, animating={}, reasons={:?})",
        h.next_wake(),
        h.animating(),
        h.runtime().animating_reasons(),
    );
}

// ── Sprint 18: Hovered Capsule Bug Fix + Flow Engine & Extensibility ────────────────────────────

#[test]
fn sprint18_hovered_edge_capsule_elevates_above_edges_fg_layer() {
    let mut h = RuneTestHarness::new(
        (),
        |_, cx| {
            col().w(1260.0).padding(12.0).child(
                FlowCanvas::new("hov")
                    .preset(NodeGraphPreset::AiAgentWorkflow)
                    .edge_type(EdgeType::Bezier)
                    .height(540.0)
                    .build(cx),
            )
        },
        (1300.0, 700.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    // Select an unrelated node so `e-p-r` starts unselected; settle its selection transition first.
    h.click_key("hov/node-ai-guardrail");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    h.settle_all();

    let pos_of = |h: &RuneTestHarness<()>, key: &str| {
        h.elements()
            .into_iter()
            .position(|e| !e.exiting && e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing element {key}"))
    };
    assert!(
        pos_of(&h, "hov/edge-e-p-r") < pos_of(&h, "hov/edges-fg-layer"),
        "resting unselected edge capsule starts below edges-fg-layer"
    );

    // Hover directly over `e-p-r` curve point (outside its capsule and nodes).
    let p0 = h.find("hov/handle-ai-prompt-query").expect("prompt query handle");
    let p1 = h.find("hov/handle-ai-retriever-q_in").expect("retriever q_in handle");
    let geom = sample_edge_path(
        EdgeType::Bezier,
        [p0.0, p0.1],
        HandlePosition::Right,
        [p1.0, p1.1],
        HandlePosition::Left,
        1.0,
    );
    let curve_pt = geom.points[geom.points.len() / 5];
    h.runtime_mut().pointer_move(curve_pt[0], curve_pt[1]);
    h.pump_rendered_frames(2, 1.0 / 60.0);

    assert!(
        pos_of(&h, "hov/edge-e-p-r") > pos_of(&h, "hov/edges-fg-layer"),
        "P0 regression: hovered edge capsule must render ABOVE edges-fg-layer"
    );
    assert!(
        h.find("hov/edge-del-e-p-r").is_none(),
        "hovered-only capsule must remain compact (no expanded delete button)"
    );
    assert!(
        h.next_wake().is_none() && !h.animating(),
        "hovering an edge must remain strict 0 FPS idle"
    );

    // Move pointer to empty corner -> capsule drops back below `edges-fg-layer`.
    let cv = el_rect(&h, "hov/canvas");
    h.runtime_mut().pointer_move(cv[0] + 10.0, cv[1] + 10.0);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(
        pos_of(&h, "hov/edge-e-p-r") < pos_of(&h, "hov/edges-fg-layer"),
        "leaving hovered edge must return capsule below edges-fg-layer"
    );
    h.assert_no_duplicate_keys();
    assert!(h.next_wake().is_none() && !h.animating());
}

#[test]
fn sprint18_custom_node_renderer_nodrag_nowheel_and_port_alignment() {
    let last_doc: Rc<RefCell<Option<GraphDocument>>> = Rc::new(RefCell::new(None));
    let last_doc_c = last_doc.clone();
    let base_doc = GraphDocument {
        name: "Custom Node Test".into(),
        nodes: vec![
            GraphNode {
                id: "cust-1".into(),
                title: "Shader Node".into(),
                subtitle: "Custom UI".into(),
                category: "Custom".into(),
                accent: antd_rune::types::hex(0x722ED1),
                status: NodeStatus::Idle,
                x: 120.0,
                y: 120.0,
                inputs: vec![NodePort::input("in_a", "in", PortDataType::Text)],
                outputs: vec![NodePort::output("out_a", "out", PortDataType::Text)],
                params: vec![("gain".into(), "1".into())],
                node_type: Some("slider_card".into()),
                custom_body_height: Some(54.0),
                ..GraphNode::default()
            },
            GraphNode {
                id: "std-2".into(),
                title: "Target".into(),
                subtitle: "Sink".into(),
                category: "Out".into(),
                accent: antd_rune::types::hex(0x1677FF),
                status: NodeStatus::Success,
                x: 420.0,
                y: 140.0,
                inputs: vec![NodePort::input("t_in", "in", PortDataType::Text)],
                outputs: vec![],
                ..GraphNode::default()
            },
        ],
        edges: vec![GraphEdge {
            id: "ce-1".into(),
            from_node: "cust-1".into(),
            from_port: "out_a".into(),
            to_node: "std-2".into(),
            to_port: "t_in".into(),
            label: "wire".into(),
            data_type: PortDataType::Text,
            ..GraphEdge::default()
        }],
    };
    let doc_seed = base_doc.clone();

    let mut h = RuneTestHarness::new(
        (),
        move |_, cx| {
            let cb = last_doc_c.clone();
            let renderer = Rc::new(|rctx: &antd_rune::node_graph::NodeRenderContext<'_>| {
                let gain = rctx.param("gain").unwrap_or("1").to_owned();
                let btn = rctx.nopan(
                    el().key(format!("{}/cust-bump-{}", rctx.graph_key, rctx.node.id))
                        .role("button")
                        .label("Bump gain")
                        .h(rctx.scale_px(24.0))
                        .px(rctx.scale_px(8.0))
                        .radius(rctx.scale_px(4.0))
                        .fill(rctx.theme.primary.bg)
                        .center()
                        .on_press(rctx.update_param_handler("gain", "2"))
                        .child(
                            text(format!("gain={gain}"))
                                .font(TextStyle::new(rctx.scale_font(10.0), 600.0).lh(rctx.scale_lh(12.0)))
                                .color(rctx.theme.primary.text),
                        ),
                );
                row()
                    .w_full()
                    .h_full()
                    .px(rctx.scale_px(8.0))
                    .center_y()
                    .child(btn)
            });
            col().w(1220.0).padding(12.0).child(
                FlowCanvas::new("cn")
                    .document(doc_seed.clone())
                    .with_node_renderer("slider_card", renderer)
                    .on_change::<()>(move |_, doc, _| *cb.borrow_mut() = Some(doc))
                    .height(520.0)
                    .build(cx),
            )
        },
        (1260.0, 680.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    // Clicking & dragging on `flow_nopan` widget updates param without dragging node!
    let node_before = el_rect(&h, "cn/node-cust-1");
    let btn_pt = h.find("cn/cust-bump-cust-1").expect("custom node button");
    drag_between(&mut h, btn_pt, (btn_pt.0 + 30.0, btn_pt.1 + 10.0), 4);
    let node_after_drag = el_rect(&h, "cn/node-cust-1");
    assert!(
        (node_after_drag[0] - node_before[0]).abs() < 1.0,
        "dragging inside flow_nodrag widget must NOT move enclosing node"
    );
    h.click_key("cn/cust-bump-cust-1");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let doc_updated = last_doc.borrow().clone().expect("param update emitted");
    assert_eq!(
        doc_updated.nodes[0].params[0],
        ("gain".into(), "2".into()),
        "custom widget button must update node params"
    );

    // Wheel over `flow_nowheel` button must NOT zoom the canvas.
    let w_before = el_rect(&h, "cn/node-cust-1")[2];
    h.runtime_mut()
        .wheel_event(WheelEvent::new(0.0, 120.0).ticks(Some(2.0)).at(btn_pt.0, btn_pt.1));
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let w_after_wheel = el_rect(&h, "cn/node-cust-1")[2];
    assert!(
        (w_after_wheel - w_before).abs() < 1.0,
        "wheel over flow_nowheel widget must NOT zoom canvas"
    );

    // Handle remains aligned with port label row across 0.6x / 1.0x / 1.8x zooms despite custom body.
    let cv = el_rect(&h, "cn/canvas");
    for z in [0.6_f32, 1.0_f32, 1.8_f32] {
        zoom_to_exact(&mut h, "cn", z, (cv[0] + cv[2] * 0.5, cv[1] + cv[3] * 0.5));
        let hrect = el_rect(&h, "cn/handle-cust-1-in_a");
        let lrect = el_rect(&h, "cn/node-cust-1-port-lbl-in_a");
        let hcy = hrect[1] + hrect[3] * 0.5;
        let lcy = lrect[1] + lrect[3] * 0.5;
        assert!(
            (hcy - lcy).abs() <= 1.8,
            "custom node handle misaligned at {z}x: hcy={hcy:.2} vs lcy={lcy:.2}"
        );
    }
    h.assert_no_duplicate_keys();
    assert!(h.next_wake().is_none() && !h.animating());
}

#[test]
fn sprint18_floating_edge_parallel_offset_and_editable_waypoints() {
    // 1. Floating anchors choose Bottom/Top for vertically stacked nodes.
    let (p0, s0, p1, s1) = compute_floating_endpoints([100.0, 0.0, 160.0, 80.0], [100.0, 240.0, 160.0, 80.0]);
    assert_eq!(s0, HandlePosition::Bottom);
    assert_eq!(s1, HandlePosition::Top);
    assert!((p0[1] - 80.0).abs() < 0.5 && (p1[1] - 240.0).abs() < 0.5);

    // 2. Parallel offset separates label midpoints for multi-edges between same node pair.
    let g_a = sample_edge_path_with_options(
        EdgeType::Bezier, [0.0, 0.0], HandlePosition::Right, [220.0, 0.0], HandlePosition::Left, 1.0, -14.0, [0.0, 1.0], &[],
    );
    let g_b = sample_edge_path_with_options(
        EdgeType::Bezier, [0.0, 0.0], HandlePosition::Right, [220.0, 0.0], HandlePosition::Left, 1.0, 14.0, [0.0, 1.0], &[],
    );
    assert!(
        (g_a.label_pos[1] - g_b.label_pos[1]).abs() > 10.0,
        "parallel edges must separate curves/labels: {:?} vs {:?}",
        g_a.label_pos,
        g_b.label_pos
    );

    // 3. Interactive waypoints: bend-handle drag creates waypoint -> double-click removes -> Undo restores.
    let last_doc: Rc<RefCell<Option<GraphDocument>>> = Rc::new(RefCell::new(None));
    let last_doc_c = last_doc.clone();
    let mut h = RuneTestHarness::new(
        (),
        move |_, cx| {
            let cb = last_doc_c.clone();
            col().w(1220.0).padding(12.0).child(
                FlowCanvas::new("wp")
                    .preset(NodeGraphPreset::AiAgentWorkflow)
                    .on_change::<()>(move |_, doc, _| *cb.borrow_mut() = Some(doc))
                    .height(520.0)
                    .build(cx),
            )
        },
        (1260.0, 680.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    h.click_key("wp/edge-e-p-l");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let bend = h.find("wp/edge-bend-e-p-l").expect("bend waypoint creator handle");
    drag_between(&mut h, bend, (bend.0, bend.1 + 60.0), 4);
    {
        let doc = last_doc.borrow().clone().expect("doc after bend drag");
        let e = doc.edges.iter().find(|x| x.id == "e-p-l").unwrap();
        assert_eq!(e.waypoints.len(), 1, "dragging bend handle must insert a waypoint");
    }
    assert!(h.find("wp/edge-wp-e-p-l-0").is_some(), "created waypoint handle must mount");

    // Double-click waypoint handle removes it.
    let wp_pt = h.find("wp/edge-wp-e-p-l-0").unwrap();
    h.click_at(wp_pt.0, wp_pt.1);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.click_at(wp_pt.0, wp_pt.1);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(
        last_doc.borrow().as_ref().unwrap().edges.iter().find(|x| x.id == "e-p-l").unwrap().waypoints.is_empty(),
        "double-clicking waypoint handle must remove it"
    );

    // Ctrl+Z Undo restores the waypoint!
    h.press_key_with_mods(Key::Command('z'), Mods::CTRL);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(
        last_doc.borrow().as_ref().unwrap().edges.iter().find(|x| x.id == "e-p-l").unwrap().waypoints.len(),
        1,
        "Undo must restore removed waypoint"
    );
    h.pump_until_idle(1.0 / 60.0, 40);
    assert!(h.next_wake().is_none() && !h.animating());
}

#[test]
fn sprint18_space_drag_and_middle_mouse_pan_in_selection_mode() {
    let mut h = RuneTestHarness::new(
        (),
        |_, cx| {
            col().w(1220.0).padding(12.0).child(
                FlowCanvas::new("panm")
                    .preset(NodeGraphPreset::AiAgentWorkflow)
                    .height(500.0)
                    .build(cx),
            )
        },
        (1260.0, 660.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    // Enter Select Box mode
    h.click_key("panm/select-mode");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let cv = el_rect(&h, "panm/canvas");
    let before = el_rect(&h, "panm/node-ai-prompt");

    // Hold Space + primary drag pans viewport without box-selecting
    h.runtime_mut().key(rune::KeyEvent::from(Key::Text(" ".into())));
    h.pump_rendered_frames(1, 1.0 / 60.0);
    drag_between(&mut h, (cv[0] + 18.0, cv[1] + 18.0), (cv[0] + 98.0, cv[1] + 48.0), 4);
    let after_space = el_rect(&h, "panm/node-ai-prompt");
    assert!(
        after_space[0] > before[0] + 40.0,
        "Space+drag must pan viewport even in Select Box mode: {before:?} -> {after_space:?}"
    );
    h.runtime_mut().key_up(rune::KeyEvent::from(Key::Text(" ".into())));
    h.pump_rendered_frames(1, 1.0 / 60.0);

    // Middle-mouse drag over a node pans viewport too
    let n_pt = (after_space[0] + 40.0, after_space[1] + 20.0);
    h.runtime_mut().pointer_move(n_pt.0, n_pt.1);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().button_down(n_pt.0, n_pt.1, PointerButton::Middle);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_move(n_pt.0 - 60.0, n_pt.1 - 20.0);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().button_up(n_pt.0 - 60.0, n_pt.1 - 20.0, PointerButton::Middle);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let after_mid = el_rect(&h, "panm/node-ai-prompt");
    assert!(
        after_mid[0] < after_space[0] - 30.0,
        "middle-mouse drag must pan viewport: {after_space:?} -> {after_mid:?}"
    );
    h.pump_until_idle(1.0 / 60.0, 40);
    assert!(h.next_wake().is_none() && !h.animating());
}

#[test]
fn sprint18_auto_pan_on_drag_and_strict_zero_fps_on_release() {
    let mut h = RuneTestHarness::new(
        (),
        |_, cx| {
            col().w(1220.0).padding(12.0).child(
                FlowCanvas::new("ap")
                    .preset(NodeGraphPreset::AiAgentWorkflow)
                    .auto_pan_on_node_drag(true)
                    .height(500.0)
                    .build(cx),
            )
        },
        (1260.0, 660.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    let cv = el_rect(&h, "ap/canvas");
    let ctrl = FlowController::new(h.store(), "", "ap");
    let pan_before = ctrl.viewport().pan_x;
    let node = el_rect(&h, "ap/node-ai-tool");
    let start = (node[0] + node[2] * 0.5, node[1] + 20.0);
    let edge_pt = (cv[0] + cv[2] - 8.0, start.1);

    h.runtime_mut().pointer_down(start.0, start.1);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_move(edge_pt.0, edge_pt.1);
    h.pump_rendered_frames(6, 0.02);
    let pan_during = ctrl.viewport().pan_x;
    assert!(
        pan_during < pan_before - 10.0,
        "holding dragged node near right edge must auto-pan canvas left: {pan_before} -> {pan_during}"
    );

    h.runtime_mut().pointer_up(edge_pt.0, edge_pt.1);
    let settled = h.pump_until_idle(1.0 / 60.0, 30);
    assert!(
        h.next_wake().is_none() && !h.animating(),
        "releasing auto-pan drag must immediately return to 0 FPS (settled={settled})"
    );
}

#[test]
fn sprint18_proximity_connect_and_wire_drop_quick_add() {
    // 1. Proximity Connect
    let prox_doc = GraphDocument {
        name: "Prox".into(),
        nodes: vec![
            GraphNode {
                id: "p1".into(),
                title: "Src".into(),
                subtitle: "Out".into(),
                category: "In".into(),
                accent: antd_rune::types::hex(0x1677FF),
                status: NodeStatus::Idle,
                x: 40.0,
                y: 120.0,
                inputs: vec![],
                outputs: vec![NodePort::output("out", "out", PortDataType::Text)],
                ..GraphNode::default()
            },
            GraphNode {
                id: "p2".into(),
                title: "Dst".into(),
                subtitle: "In".into(),
                category: "Out".into(),
                accent: antd_rune::types::hex(0x52C41A),
                status: NodeStatus::Idle,
                x: 480.0,
                y: 120.0,
                inputs: vec![NodePort::input("in", "in", PortDataType::Text)],
                outputs: vec![],
                ..GraphNode::default()
            },
        ],
        edges: vec![],
    };
    let last_prox: Rc<RefCell<Option<GraphDocument>>> = Rc::new(RefCell::new(None));
    let last_prox_c = last_prox.clone();
    let mut h_prox = RuneTestHarness::new(
        (),
        move |_, cx| {
            let cb = last_prox_c.clone();
            col().w(1220.0).padding(12.0).child(
                FlowCanvas::new("px")
                    .document(prox_doc.clone())
                    .proximity_connect(true)
                    .proximity_threshold(120.0)
                    .on_change::<()>(move |_, doc, _| *cb.borrow_mut() = Some(doc))
                    .height(500.0)
                    .build(cx),
            )
        },
        (1260.0, 660.0),
    );
    h_prox.pump_rendered_frames(2, 1.0 / 60.0);
    let r1 = el_rect(&h_prox, "px/node-p1");
    let r2 = el_rect(&h_prox, "px/node-p2");
    drag_between(
        &mut h_prox,
        (r1[0] + r1[2] * 0.5, r1[1] + 20.0),
        (r2[0] - r1[2] * 0.5 - 30.0, r2[1] + 20.0),
        5,
    );
    assert_eq!(
        last_prox.borrow().as_ref().unwrap().edges.len(),
        1,
        "dropping compatible node within proximity_threshold must auto-connect"
    );

    // 2. Wire-drop Quick-Add menu
    let dropped_flag = Rc::new(RefCell::new(false));
    let dropped_c = dropped_flag.clone();
    let last_qa: Rc<RefCell<Option<GraphDocument>>> = Rc::new(RefCell::new(None));
    let last_qa_c = last_qa.clone();
    let mut h_qa = RuneTestHarness::new(
        (),
        move |_, cx| {
            let df = dropped_c.clone();
            let cb = last_qa_c.clone();
            col().w(1220.0).padding(12.0).child(
                FlowCanvas::new("qa")
                    .preset(NodeGraphPreset::AiAgentWorkflow)
                    .quick_add_on_wire_drop(true)
                    .on_connect_end(Rc::new(move |_, _, _| {
                        *df.borrow_mut() = true;
                    }))
                    .on_change::<()>(move |_, doc, _| *cb.borrow_mut() = Some(doc))
                    .height(500.0)
                    .build(cx),
            )
        },
        (1260.0, 660.0),
    );
    h_qa.pump_rendered_frames(2, 1.0 / 60.0);

    let src = h_qa.find("qa/handle-ai-guardrail-safe_out").expect("safe_out handle");
    let cv = el_rect(&h_qa, "qa/canvas");
    let drop_pt = (src.0 + 110.0, (src.1 + 80.0).min(cv[1] + cv[3] - 40.0));
    drag_between(&mut h_qa, src, drop_pt, 5);
    assert!(*dropped_flag.borrow(), "on_connect_end callback must fire on empty drop");
    assert!(h_qa.find("qa/quick-add-menu").is_some(), "wire drop on empty canvas opens Quick-Add menu");

    // Pick compatible LLM item (`qa-llm` accepts Text)
    h_qa.click_key("qa/quick-add-item-qa-llm");
    h_qa.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h_qa.find("qa/quick-add-menu").is_none(), "picking item closes Quick-Add menu");
    let qa_doc = last_qa.borrow().clone().expect("Quick-Add emitted document");
    assert_eq!(qa_doc.nodes.len(), 6, "Quick-Add creates connected node");
    assert_eq!(qa_doc.edges.len(), 7, "Quick-Add creates connecting edge");
    h_qa.pump_until_idle(1.0 / 60.0, 40);
    assert!(h_qa.next_wake().is_none() && !h_qa.animating());
}

#[test]
fn sprint18_double_click_inline_rename_and_bidirectional_inspector_edit() {
    let last_doc: Rc<RefCell<Option<GraphDocument>>> = Rc::new(RefCell::new(None));
    let last_doc_c = last_doc.clone();
    let mut h = RuneTestHarness::new(
        (),
        move |_, cx| {
            let cb = last_doc_c.clone();
            col().w(1220.0).padding(12.0).child(
                FlowCanvas::new("ren")
                    .preset(NodeGraphPreset::AiAgentWorkflow)
                    .on_change::<()>(move |_, doc, _| *cb.borrow_mut() = Some(doc))
                    .height(680.0)
                    .build(cx),
            )
        },
        (1260.0, 820.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    // 1. F2 inline rename on selected node + Enter commits + Undo reverts
    h.click_key("ren/node-ai-prompt");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.press_key(Key::Function(2));
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.find("ren/inline-edit-input").is_some(), "F2 must open inline rename input");
    h.type_text(" X");
    h.press_key(Key::Enter);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(
        last_doc.borrow().as_ref().unwrap().nodes.iter().find(|n| n.id == "ai-prompt").unwrap().title.ends_with(" X"),
        "Enter must commit renamed node title"
    );
    h.press_key_with_mods(Key::Command('z'), Mods::CTRL);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(
        last_doc.borrow().as_ref().unwrap().nodes.iter().find(|n| n.id == "ai-prompt").unwrap().title,
        "Prompt",
        "Undo must revert node rename"
    );

    // 2. Bidirectional Inspector edit: status chip, add param, add/remove typed port
    h.click_key("ren/node-ai-llm");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    h.click_key("ren/insp-status-Warning");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert_eq!(
        last_doc.borrow().as_ref().unwrap().nodes.iter().find(|n| n.id == "ai-llm").unwrap().status,
        NodeStatus::Warning
    );
    h.click_key("ren/insp-param-add");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert_eq!(
        last_doc.borrow().as_ref().unwrap().nodes.iter().find(|n| n.id == "ai-llm").unwrap().params.len(),
        4
    );
    let out_before = last_doc.borrow().as_ref().unwrap().nodes.iter().find(|n| n.id == "ai-llm").unwrap().outputs.len();
    h.click_key("ren/insp-port-add-out");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert_eq!(
        last_doc.borrow().as_ref().unwrap().nodes.iter().find(|n| n.id == "ai-llm").unwrap().outputs.len(),
        out_before + 1,
        "Inspector + Output button must add a typed output port"
    );

    // 3. Double-click edge capsule (after selecting so its action row stays mounted) renames label
    h.click_key("ren/edge-e-p-l");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let ep = h.find("ren/edge-lbl-e-p-l").expect("e-p-l label");
    h.click_at(ep.0, ep.1);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.click_at(ep.0, ep.1);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.find("ren/inline-edit-input").is_some(), "double-clicking edge capsule opens inline rename");
    h.type_text("2");
    h.press_key(Key::Enter);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(
        last_doc.borrow().as_ref().unwrap().edges.iter().find(|e| e.id == "e-p-l").unwrap().label.ends_with('2'),
        "Enter must commit renamed edge label"
    );
    h.pump_until_idle(1.0 / 60.0, 40);
    assert!(h.next_wake().is_none() && !h.animating());
}

#[test]
fn sprint18_keyboard_nudge_clipboard_tab_cycle_and_zoom_shortcuts() {
    let last_doc: Rc<RefCell<Option<GraphDocument>>> = Rc::new(RefCell::new(None));
    let last_doc_c = last_doc.clone();
    let mut h = RuneTestHarness::new(
        (),
        move |_, cx| {
            let cb = last_doc_c.clone();
            col().w(1220.0).padding(12.0).child(
                FlowCanvas::new("kbd")
                    .preset(NodeGraphPreset::AiAgentWorkflow)
                    .on_change::<()>(move |_, doc, _| *cb.borrow_mut() = Some(doc))
                    .height(500.0)
                    .build(cx),
            )
        },
        (1260.0, 660.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    // Arrow nudge (+grid_size = +20), Shift+Arrow fine nudge (+1)
    h.click_key("kbd/node-ai-prompt");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.press_key(Key::Right);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    let x1 = last_doc.borrow().as_ref().unwrap().nodes.iter().find(|n| n.id == "ai-prompt").unwrap().x;
    assert!((x1 - 40.0).abs() < 0.5, "Arrow Right nudges by grid_size (20 -> 40), got {x1}");

    h.press_key_with_mods(Key::Right, Mods::SHIFT);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    let x2 = last_doc.borrow().as_ref().unwrap().nodes.iter().find(|n| n.id == "ai-prompt").unwrap().x;
    assert!((x2 - 41.0).abs() < 0.5, "Shift+Arrow Right nudges by 1px (40 -> 41), got {x2}");

    // Ctrl+C / Ctrl+V clipboard copy-paste of 2 nodes + internal edge
    h.runtime_mut().physical_input(PhysicalInput::Modifiers(Mods::SHIFT));
    h.click_key("kbd/node-ai-retriever");
    h.runtime_mut().physical_input(PhysicalInput::Modifiers(Mods::NONE));
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.press_key_with_mods(Key::Command('c'), Mods::CTRL);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.press_key_with_mods(Key::Command('v'), Mods::CTRL);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let pasted = last_doc.borrow().clone().unwrap();
    assert_eq!(pasted.nodes.len(), 7, "Ctrl+V must paste 2 copied nodes");
    assert_eq!(pasted.edges.len(), 7, "Ctrl+V must copy internal edge between copied nodes");

    // Tab cycles selection forward
    let ctrl = FlowController::new(h.store(), "", "kbd");
    h.press_key(Key::Tab);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    let sel1 = ctrl.selection();
    h.press_key(Key::Tab);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    let sel2 = ctrl.selection();
    assert_ne!(sel1, sel2, "Tab must cycle selection");

    // +/-/0 zoom shortcuts
    let z0 = ctrl.viewport().zoom;
    h.press_key(Key::Text("+".into()));
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(ctrl.viewport().zoom > z0, "`+` must zoom in");
    h.press_key(Key::Text("-".into()));
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.press_key(Key::Text("0".into()));
    h.pump_until_idle(1.0 / 60.0, 40);
    assert!(h.next_wake().is_none() && !h.animating());
}

#[test]
fn sprint18_subflow_reparenting_parent_extent_nested_and_collapse() {
    let doc = GraphDocument {
        name: "SubFlow Adv".into(),
        nodes: vec![
            GraphNode {
                id: "outer".into(),
                title: "Outer Group".into(),
                subtitle: "".into(),
                category: "Group".into(),
                accent: antd_rune::types::hex(0x722ED1),
                kind: NodeKind::Group,
                x: 220.0,
                y: 40.0,
                width: Some(460.0),
                height: Some(320.0),
                ..GraphNode::default()
            },
            GraphNode {
                id: "inner".into(),
                title: "Inner Group".into(),
                subtitle: "".into(),
                category: "Group".into(),
                accent: antd_rune::types::hex(0x13C2C2),
                kind: NodeKind::Group,
                parent_id: Some("outer".into()),
                x: 260.0,
                y: 100.0,
                width: Some(260.0),
                height: Some(190.0),
                ..GraphNode::default()
            },
            GraphNode {
                id: "locked_child".into(),
                title: "Clamped Child".into(),
                subtitle: "Parent Extent".into(),
                category: "Step".into(),
                accent: antd_rune::types::hex(0x1677FF),
                parent_id: Some("inner".into()),
                extent: NodeExtent::Parent,
                x: 290.0,
                y: 150.0,
                outputs: vec![NodePort::output("o", "o", PortDataType::Text)],
                ..GraphNode::default()
            },
            GraphNode {
                id: "free_node".into(),
                title: "Free".into(),
                subtitle: "Drag In".into(),
                category: "Step".into(),
                accent: antd_rune::types::hex(0xFA8C16),
                x: 20.0,
                y: 160.0,
                inputs: vec![NodePort::input("i", "i", PortDataType::Text)],
                outputs: vec![NodePort::output("o", "o", PortDataType::Text)],
                ..GraphNode::default()
            },
            GraphNode {
                id: "immovable".into(),
                title: "Fixed".into(),
                subtitle: "No drag/sel".into(),
                category: "Step".into(),
                accent: antd_rune::types::hex(0x52C41A),
                x: 720.0,
                y: 160.0,
                draggable: false,
                selectable: false,
                connectable: false,
                deletable: false,
                ..GraphNode::default()
            },
        ],
        edges: vec![GraphEdge {
            id: "cross".into(),
            from_node: "locked_child".into(),
            from_port: "o".into(),
            to_node: "free_node".into(),
            to_port: "i".into(),
            label: "cross".into(),
            data_type: PortDataType::Text,
            ..GraphEdge::default()
        }],
    };
    let last_doc: Rc<RefCell<Option<GraphDocument>>> = Rc::new(RefCell::new(None));
    let last_doc_c = last_doc.clone();
    let mut h = RuneTestHarness::new(
        doc,
        move |st, cx| {
            let cb = last_doc_c.clone();
            col().w(1220.0).padding(12.0).child(
                FlowCanvas::new("sfa")
                    .document(st.clone())
                    .on_change::<GraphDocument>(move |s, d, _| {
                        *s = d.clone();
                        *cb.borrow_mut() = Some(d);
                    })
                    .height(540.0)
                    .build(cx),
            )
        },
        (1260.0, 700.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    // 1. Non-draggable / non-selectable node ignores drag & select
    let imm_before = el_rect(&h, "sfa/node-immovable");
    drag_between(
        &mut h,
        (imm_before[0] + 40.0, imm_before[1] + 20.0),
        (imm_before[0] + 140.0, imm_before[1] + 80.0),
        4,
    );
    assert!((el_rect(&h, "sfa/node-immovable")[0] - imm_before[0]).abs() < 1.0);

    // 2. Child with NodeExtent::Parent cannot escape inner group bounds
    let lc = el_rect(&h, "sfa/node-locked_child");
    let inn = el_rect(&h, "sfa/node-inner");
    drag_between(&mut h, (lc[0] + 40.0, lc[1] + 20.0), (lc[0] + 400.0, lc[1] + 250.0), 5);
    let lc_after = el_rect(&h, "sfa/node-locked_child");
    assert!(
        lc_after[0] + lc_after[2] <= inn[0] + inn[2] + 1.0,
        "NodeExtent::Parent must clamp child inside inner group"
    );

    // 3. Drag free_node into outer group -> reparents parent_id = Some("outer")
    let fr = el_rect(&h, "sfa/node-free_node");
    let out_r = el_rect(&h, "sfa/node-outer");
    drag_between(
        &mut h,
        (fr[0] + fr[2] * 0.5, fr[1] + 20.0),
        (out_r[0] + out_r[2] - 80.0, out_r[1] + 120.0),
        5,
    );
    assert_eq!(
        last_doc.borrow().as_ref().unwrap().nodes.iter().find(|n| n.id == "free_node").unwrap().parent_id.as_deref(),
        Some("outer"),
        "dropping free node into outer group must reparent it"
    );

    // 4. Drag free_node completely outside outer group -> detaches parent_id = None
    let fr2 = el_rect(&h, "sfa/node-free_node");
    let cv = el_rect(&h, "sfa/canvas");
    drag_between(
        &mut h,
        (fr2[0] + fr2[2] * 0.5, fr2[1] + 20.0),
        (cv[0] + 80.0, cv[1] + 400.0),
        5,
    );
    assert!(
        last_doc.borrow().as_ref().unwrap().nodes.iter().find(|n| n.id == "free_node").unwrap().parent_id.is_none(),
        "dragging free node outside outer group must detach parent_id"
    );

    // 5. Collapse outer group hides inner group & child while keeping external `cross` edge alive
    h.click_key("sfa/node-outer-collapse");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.find("sfa/node-inner").is_none(), "collapsing outer must hide inner group");
    assert!(h.find("sfa/node-locked_child").is_none(), "collapsing outer must hide descendants");
    assert!(h.find("sfa/edge-cross").is_some(), "external edge must redirect to collapsed group border");

    // Expand outer group restores children
    h.click_key("sfa/node-outer-collapse");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.find("sfa/node-inner").is_some());
    assert!(h.find("sfa/node-locked_child").is_some());
    h.pump_until_idle(1.0 / 60.0, 40);
    assert!(h.next_wake().is_none() && !h.animating());
}

#[test]
fn sprint18_virtualization_flow_controller_minimap_zoom_search_and_dag_trace() {
    let mut nodes = Vec::new();
    let mut edges = Vec::new();
    for i in 0..42 {
        nodes.push(GraphNode {
            id: format!("n-{i}"),
            title: format!("Stage {i}"),
            subtitle: format!("Wave {}", i % 4),
            category: "Bulk".into(),
            accent: antd_rune::types::hex(0x1677FF),
            x: (i % 7) as f32 * 380.0,
            y: (i / 7) as f32 * 320.0,
            inputs: vec![NodePort::input("in", "in", PortDataType::Text)],
            outputs: vec![NodePort::output("out", "out", PortDataType::Text)],
            ..GraphNode::default()
        });
        if i > 0 && i % 7 != 0 {
            edges.push(GraphEdge {
                id: format!("e-{i}"),
                from_node: format!("n-{}", i - 1),
                from_port: "out".into(),
                to_node: format!("n-{i}"),
                to_port: "in".into(),
                label: "".into(),
                data_type: PortDataType::Text,
                ..GraphEdge::default()
            });
        }
    }
    let big_doc = GraphDocument {
        name: "Big".into(),
        nodes,
        edges,
    };
    let waves = compute_dag_waves(&big_doc);
    assert_eq!(waves.len(), 7);

    let mut h = RuneTestHarness::new(
        (),
        move |_, cx| {
            col().w(1220.0).padding(12.0).child(
                FlowCanvas::new("big")
                    .document(big_doc.clone())
                    .only_render_visible_elements(true)
                    .minimap_zoomable(true)
                    .height(500.0)
                    .build(cx),
            )
        },
        (1260.0, 660.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    // 1. FlowController API + virtualization culling
    let ctrl = FlowController::new(h.store(), "", "big");
    ctrl.set_center(80.0, 60.0, Some(1.0));
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let (vis, total) = ctrl.visible_counts();
    assert_eq!(total, 42);
    assert!(vis < total, "virtualization must cull off-screen nodes: {vis}/{total}");
    assert!(h.find("big/minimap").is_some(), "MiniMap must stay mounted during virtualization");

    let wpt = ctrl.screen_to_flow([200.0, 150.0]);
    let back = ctrl.flow_to_screen(wpt);
    assert!((back[0] - 200.0).abs() < 0.5 && (back[1] - 150.0).abs() < 0.5);
    assert!(!ctrl.get_intersecting_nodes([0.0, 0.0, 200.0, 200.0]).is_empty());
    assert!(!ctrl.get_connected_edges(&["n-1"]).is_empty());

    // 2. MiniMap wheel zoom
    let z_before = ctrl.viewport().zoom;
    let mm = el_rect(&h, "big/minimap");
    h.runtime_mut().wheel_event(
        WheelEvent::new(0.0, 120.0)
            .ticks(Some(1.0))
            .at(mm[0] + mm[2] * 0.5, mm[1] + mm[3] * 0.5),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(ctrl.viewport().zoom > z_before, "wheel over zoomable MiniMap must zoom canvas");

    // 3. Ctrl+F search overlay -> jump to far node `n-41`
    h.press_key_with_mods(Key::Command('f'), Mods::CTRL);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.find("big/search-overlay").is_some(), "Ctrl+F opens search overlay");
    h.type_text("n-41");
    h.press_key(Key::Enter);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.find("big/search-overlay").is_none(), "Enter closes search overlay");
    assert_eq!(ctrl.selection(), GraphSelection::Node("n-41".into()));
    assert!(h.find("big/node-n-41").is_some(), "jumping to n-41 must bring it into visible culling window");

    // 4. DAG Trace Runner runs through all waves and returns to strict 0 FPS on completion
    h.click_key("big/trace-toggle");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(has_text(&h, "TRACING"));
    let store = h.store();
    let mut now = 0.0;
    let mut still = true;
    for _ in 0..20 {
        now += 0.5;
        still = h.update_state(|_, tx| NodeGraph::tick(&store, now, tx));
        if !still {
            break;
        }
    }
    assert!(!still, "DAG Trace Runner must stop after final wave");
    h.pump_until_idle(1.0 / 60.0, 40);
    assert!(
        h.next_wake().is_none() && !h.animating(),
        "DAG Trace Runner must return to strict 0 FPS after completion"
    );
}

// ── Sprint 19: 8 Flagship Creative Demos, Interactive Custom Nodes & 120+ Virtualization ─────────

#[test]
fn sprint19_all_8_presets_zero_dup_keys_and_strict_zero_fps_idle() {
    use antd_rune::locale::AntLocale;
    use antd_rune::theme::{ThemeAlgorithm, ThemeConfig};

    for preset in NodeGraphPreset::all() {
        for (dark, zh) in [(false, false), (true, true)] {
            let theme_cfg = if dark {
                ThemeConfig {
                    algorithms: vec![ThemeAlgorithm::Dark],
                    ..ThemeConfig::default()
                }
            } else {
                ThemeConfig::default()
            };
            let locale = if zh {
                AntLocale::zh_cn()
            } else {
                AntLocale::en_us()
            };
            let mut h = RuneTestHarness::with_config(
                (),
                move |_, cx| {
                    col().w(1320.0).padding(12.0).child(
                        FlowCanvas::new("p8")
                            .preset(preset)
                            .show_presets(true)
                            .show_inspector(true)
                            .show_minimap(true)
                            .show_controls(true)
                            .height(620.0)
                            .build(cx),
                    )
                },
                (1360.0, 820.0),
                theme_cfg,
                locale,
            );
            h.pump_rendered_frames(2, 1.0 / 60.0);
            h.settle_all();
            h.assert_no_duplicate_keys();
            h.assert_no_sticky_mouse_focus();
            assert!(
                h.next_wake().is_none() && !h.animating(),
                "preset {preset:?} (dark={dark}, zh={zh}) must idle at strict 0 FPS (next_wake={:?}, animating={})",
                h.next_wake(),
                h.animating(),
            );
        }
    }
}

#[test]
fn sprint19_ai_video_pipeline_nodrag_steppers_update_params_without_moving_node() {
    let last_doc: Rc<RefCell<Option<GraphDocument>>> = Rc::new(RefCell::new(None));
    let last_doc_c = last_doc.clone();
    let mut h = RuneTestHarness::new(
        (),
        move |_, cx| {
            let cb = last_doc_c.clone();
            col().w(1320.0).padding(12.0).child(
                FlowCanvas::new("vid")
                    .preset(NodeGraphPreset::AiVideoPipeline)
                    .on_change::<()>(move |_, doc, _| *cb.borrow_mut() = Some(doc))
                    .height(620.0)
                    .build(cx),
            )
        },
        (1360.0, 820.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    let before = el_rect(&h, "vid/node-vid-diffusion");
    let cfg_inc = h.find("vid/vd-vid-diffusion-cfg-inc").expect("cfg inc button");
    // Dragging inside the `nopan` stepper must NOT drag the node!
    drag_between(&mut h, cfg_inc, (cfg_inc.0 + 36.0, cfg_inc.1 + 14.0), 4);
    let after_drag = el_rect(&h, "vid/node-vid-diffusion");
    assert!(
        (after_drag[0] - before[0]).abs() < 1.0 && (after_drag[1] - before[1]).abs() < 1.0,
        "dragging video diffusion stepper must NOT move node: {before:?} -> {after_drag:?}"
    );

    for k in [
        "vid/vd-vid-diffusion-cfg-inc",
        "vid/vd-vid-diffusion-steps-inc",
        "vid/vd-vid-diffusion-fps-inc",
        "vid/vd-vid-diffusion-duration-inc",
    ] {
        h.click_key(k);
        h.pump_rendered_frames(1, 1.0 / 60.0);
    }
    let doc = last_doc.borrow().clone().expect("video doc updated");
    let diff = doc.nodes.iter().find(|n| n.id == "vid-diffusion").unwrap();
    let param = |k: &str| diff.params.iter().find(|(pk, _)| pk == k).map(|(_, v)| v.as_str());
    assert_eq!(param("cfg"), Some("8.0"));
    assert_eq!(param("steps"), Some("35"));
    assert_eq!(param("fps"), Some("30"));
    assert_eq!(param("duration"), Some("8s"));
    let after_clicks = el_rect(&h, "vid/node-vid-diffusion");
    assert!((after_clicks[0] - before[0]).abs() < 1.0 && (after_clicks[1] - before[1]).abs() < 1.0);
    h.pump_until_idle(1.0 / 60.0, 40);
    assert!(h.next_wake().is_none() && !h.animating());
}

#[test]
fn sprint19_procedural_3d_bsdf_swatch_updates_base_color_without_moving_node() {
    let last_doc: Rc<RefCell<Option<GraphDocument>>> = Rc::new(RefCell::new(None));
    let last_doc_c = last_doc.clone();
    let mut h = RuneTestHarness::new(
        (),
        move |_, cx| {
            let cb = last_doc_c.clone();
            col().w(1320.0).padding(12.0).child(
                FlowCanvas::new("m3d")
                    .preset(NodeGraphPreset::Procedural3DModeling)
                    .on_change::<()>(move |_, doc, _| *cb.borrow_mut() = Some(doc))
                    .height(620.0)
                    .build(cx),
            )
        },
        (1360.0, 820.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    let before = el_rect(&h, "m3d/node-m3d-bsdf");
    let sw1 = h.find("m3d/bsdf-m3d-bsdf-swatch-1").expect("bsdf swatch 1");
    drag_between(&mut h, sw1, (sw1.0 + 30.0, sw1.1 + 12.0), 4);
    let after_drag = el_rect(&h, "m3d/node-m3d-bsdf");
    assert!(
        (after_drag[0] - before[0]).abs() < 1.0 && (after_drag[1] - before[1]).abs() < 1.0,
        "dragging BSDF color swatch must NOT move node"
    );

    h.click_key("m3d/bsdf-m3d-bsdf-swatch-1");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    let c1 = last_doc
        .borrow()
        .as_ref()
        .unwrap()
        .nodes
        .iter()
        .find(|n| n.id == "m3d-bsdf")
        .unwrap()
        .params
        .iter()
        .find(|(k, _)| k == "base_color")
        .unwrap()
        .1
        .clone();
    assert_eq!(c1, "#FF4D4F");

    h.click_key("m3d/bsdf-m3d-bsdf-swatch-2");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    let c2 = last_doc
        .borrow()
        .as_ref()
        .unwrap()
        .nodes
        .iter()
        .find(|n| n.id == "m3d-bsdf")
        .unwrap()
        .params
        .iter()
        .find(|(k, _)| k == "base_color")
        .unwrap()
        .1
        .clone();
    assert_eq!(c2, "#52C41A");
    h.pump_until_idle(1.0 / 60.0, 40);
    assert!(h.next_wake().is_none() && !h.animating());
}

#[test]
fn sprint19_infinite_whiteboard_checklist_toggles_and_floating_edges() {
    let last_doc: Rc<RefCell<Option<GraphDocument>>> = Rc::new(RefCell::new(None));
    let last_doc_c = last_doc.clone();
    let mut h = RuneTestHarness::new(
        (),
        move |_, cx| {
            let cb = last_doc_c.clone();
            col().w(1320.0).padding(12.0).child(
                FlowCanvas::new("wb")
                    .preset(NodeGraphPreset::InfiniteWhiteboard)
                    .on_change::<()>(move |_, doc, _| *cb.borrow_mut() = Some(doc))
                    .height(620.0)
                    .build(cx),
            )
        },
        (1360.0, 820.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    assert!(has_text(&h, "2/4"), "checklist should start at 2/4");
    let before = el_rect(&h, "wb/node-wb-checklist");
    let item2 = h.find("wb/wb-check-wb-checklist-2").expect("checklist item 2");
    drag_between(&mut h, item2, (item2.0 + 32.0, item2.1 + 10.0), 4);
    let after_drag = el_rect(&h, "wb/node-wb-checklist");
    assert!(
        (after_drag[0] - before[0]).abs() < 1.0 && (after_drag[1] - before[1]).abs() < 1.0,
        "dragging checklist item must NOT move card"
    );

    h.click_key("wb/wb-check-wb-checklist-2");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(has_text(&h, "3/4"), "checking item_2 must update progress to 3/4");
    let item_val = last_doc
        .borrow()
        .as_ref()
        .unwrap()
        .nodes
        .iter()
        .find(|n| n.id == "wb-checklist")
        .unwrap()
        .params
        .iter()
        .find(|(k, _)| k == "item_2")
        .unwrap()
        .1
        .clone();
    assert!(item_val.starts_with("1|"), "item_2 must become checked: {item_val}");

    // Toggle back to unchecked
    h.click_key("wb/wb-check-wb-checklist-2");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(has_text(&h, "2/4"));
    h.pump_until_idle(1.0 / 60.0, 40);
    assert!(h.next_wake().is_none() && !h.animating());
}

#[test]
fn sprint19_large_blueprint_120_virtualization_stats_and_ctrl_f_jump() {
    let mut h = RuneTestHarness::new(
        (),
        |_, cx| {
            col().w(1320.0).padding(12.0).child(
                FlowCanvas::new("lg120")
                    .preset(NodeGraphPreset::LargeBlueprint120)
                    .minimap_zoomable(true)
                    .height(620.0)
                    .build(cx),
            )
        },
        (1360.0, 820.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    let ctrl = FlowController::new(h.store(), "", "lg120");
    let (vis0, total) = ctrl.visible_counts();
    assert!(total >= 120, "expected >= 120 nodes, got {total}");
    assert_eq!(total, 124);
    assert!(vis0 < total, "virtualization must cull off-screen nodes: {vis0}/{total}");
    assert!(h.find("lg120/viewport-stats-chip").is_some(), "stats chip must render when virtualized");

    // Pan/zoom to far corner changes visible node count dynamically while staying culled.
    ctrl.set_center(1200.0, 1600.0, Some(1.15));
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let (vis1, _) = ctrl.visible_counts();
    assert!(vis1 < total, "zoomed pan must remain culled: {vis1}/{total}");
    assert_ne!(vis1, vis0, "visible node count must respond dynamically to pan/zoom ({vis0} -> {vis1})");

    // Ctrl+F locates and jumps directly to `s5-n19`.
    h.press_key_with_mods(Key::Command('f'), Mods::CTRL);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.find("lg120/search-overlay").is_some());
    h.type_text("s5-n19");
    h.press_key(Key::Enter);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(ctrl.selection(), GraphSelection::Node("s5-n19".into()));
    assert!(h.find("lg120/node-s5-n19").is_some(), "jumping to s5-n19 must bring it into culling window");
    h.pump_until_idle(1.0 / 60.0, 40);
    assert!(h.next_wake().is_none() && !h.animating());
}

#[test]
fn sprint19_game_blueprint_trace_scada_valve_and_nested_subflow_extent() {
    // 1. GameLogicBlueprint DAG Trace runs through waves and returns to strict 0 FPS idle.
    let mut h_bp = RuneTestHarness::new(
        (),
        |_, cx| {
            col().w(1320.0).padding(12.0).child(
                FlowCanvas::new("gbp")
                    .preset(NodeGraphPreset::GameLogicBlueprint)
                    .height(620.0)
                    .build(cx),
            )
        },
        (1360.0, 820.0),
    );
    h_bp.pump_rendered_frames(2, 1.0 / 60.0);
    h_bp.click_key("gbp/trace-toggle");
    h_bp.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(has_text(&h_bp, "TRACING"));
    let st = h_bp.store();
    let mut now = 0.0;
    let mut still = true;
    for _ in 0..20 {
        now += 0.5;
        still = h_bp.update_state(|_, tx| NodeGraph::tick(&st, now, tx));
        if !still {
            break;
        }
    }
    assert!(!still, "GameLogicBlueprint trace must finish");
    h_bp.pump_until_idle(1.0 / 60.0, 40);
    assert!(h_bp.next_wake().is_none() && !h_bp.animating());

    // 2. ScadaProcessFlow valve adjuster updates `opening` param without dragging node.
    let sc_doc: Rc<RefCell<Option<GraphDocument>>> = Rc::new(RefCell::new(None));
    let sc_doc_c = sc_doc.clone();
    let mut h_sc = RuneTestHarness::new(
        (),
        move |_, cx| {
            let cb = sc_doc_c.clone();
            col().w(1320.0).padding(12.0).child(
                FlowCanvas::new("sc")
                    .preset(NodeGraphPreset::ScadaProcessFlow)
                    .on_change::<()>(move |_, doc, _| *cb.borrow_mut() = Some(doc))
                    .height(620.0)
                    .build(cx),
            )
        },
        (1360.0, 820.0),
    );
    h_sc.pump_rendered_frames(2, 1.0 / 60.0);
    let v_before = el_rect(&h_sc, "sc/node-sc-valve");
    h_sc.click_key("sc/sc-valve-sc-valve-inc");
    h_sc.pump_rendered_frames(1, 1.0 / 60.0);
    let opening = sc_doc
        .borrow()
        .as_ref()
        .unwrap()
        .nodes
        .iter()
        .find(|n| n.id == "sc-valve")
        .unwrap()
        .params
        .iter()
        .find(|(k, _)| k == "opening")
        .unwrap()
        .1
        .clone();
    assert_eq!(opening, "73%");
    assert!((el_rect(&h_sc, "sc/node-sc-valve")[0] - v_before[0]).abs() < 1.0);

    // 3. SubFlowPipeline nested group collapse + NodeExtent::Parent clamping on `sf-telemetry`.
    let mut h_sf = RuneTestHarness::new(
        (),
        |_, cx| {
            col().w(1320.0).padding(12.0).child(
                FlowCanvas::new("sfn")
                    .preset(NodeGraphPreset::SubFlowPipeline)
                    .height(660.0)
                    .build(cx),
            )
        },
        (1360.0, 860.0),
    );
    h_sf.pump_rendered_frames(2, 1.0 / 60.0);
    let t_rect = el_rect(&h_sf, "sfn/node-sf-telemetry");
    let inn_rect = el_rect(&h_sf, "sfn/node-sf-grp-telemetry");
    drag_between(
        &mut h_sf,
        (t_rect[0] + 40.0, t_rect[1] + 20.0),
        (t_rect[0] + 320.0, t_rect[1] + 180.0),
        5,
    );
    let t_after = el_rect(&h_sf, "sfn/node-sf-telemetry");
    assert!(
        t_after[0] + t_after[2] <= inn_rect[0] + inn_rect[2] + 1.0,
        "sf-telemetry with NodeExtent::Parent must clamp inside sf-grp-telemetry"
    );
    h_sf.click_key("sfn/node-sf-grp-monitor-collapse");
    h_sf.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h_sf.find("sfn/node-sf-grp-telemetry").is_none());
    assert!(h_sf.find("sfn/node-sf-telemetry").is_none());
    h_sf.click_key("sfn/node-sf-grp-monitor-collapse");
    h_sf.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h_sf.find("sfn/node-sf-telemetry").is_some());
    h_sf.pump_until_idle(1.0 / 60.0, 40);
    assert!(h_sf.next_wake().is_none() && !h_sf.animating());
}

// ── Sprint 20b: Live-QA Bug Fixes (stuck Space-pan, port vs resizer, SCADA m3/h route) ───────────

#[test]
fn sprint20b_space_pan_clears_on_blur_preset_switch_escape_and_restores_node_drag() {
    let last_doc: Rc<RefCell<Option<GraphDocument>>> = Rc::new(RefCell::new(None));
    let last_doc_c = last_doc.clone();
    let mut h = RuneTestHarness::new(
        (),
        move |_, cx| {
            let cb = last_doc_c.clone();
            col().w(1220.0).padding(12.0).child(
                FlowCanvas::new("sp20")
                    .preset(NodeGraphPreset::AiAgentWorkflow)
                    .on_change::<()>(move |_, doc, _| *cb.borrow_mut() = Some(doc))
                    .height(500.0)
                    .build(cx),
            )
        },
        (1260.0, 660.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let ctrl = FlowController::new(h.store(), "", "sp20");

    // Enter Select Box mode, hold Space, drag empty canvas -> must still pan while held.
    h.click_key("sp20/select-mode");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    let cv = el_rect(&h, "sp20/canvas");
    let pan0 = ctrl.viewport().pan_x;
    h.runtime_mut().key(rune::KeyEvent::from(Key::Text(" ".into())));
    h.pump_rendered_frames(1, 1.0 / 60.0);
    drag_between(&mut h, (cv[0] + 18.0, cv[1] + 18.0), (cv[0] + 98.0, cv[1] + 48.0), 4);
    assert!(
        ctrl.viewport().pan_x > pan0 + 30.0,
        "Space+drag must still pan in select-mode while held"
    );

    // 1. Lose window focus WITHOUT Space key_up -> Space-pan clears and node drag works.
    h.runtime_mut().window_focus(false);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    h.runtime_mut().window_focus(true);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let pan_before = ctrl.viewport().pan_x;
    let p_before = el_rect(&h, "sp20/node-ai-prompt");
    drag_between(
        &mut h,
        (p_before[0] + 40.0, p_before[1] + 20.0),
        (p_before[0] + 100.0, p_before[1] + 20.0),
        4,
    );
    let p_after = el_rect(&h, "sp20/node-ai-prompt");
    assert!(
        p_after[0] > p_before[0] + 30.0,
        "node must drag (not pan) after window blur cleared stuck Space: {p_before:?} -> {p_after:?}"
    );
    assert!(
        (ctrl.viewport().pan_x - pan_before).abs() < 1.0,
        "viewport pan_x must stay unchanged when dragging node after blur"
    );

    // 2. Hold Space, switch preset WITHOUT Space key_up -> Space-pan clears.
    h.runtime_mut().key(rune::KeyEvent::from(Key::Text(" ".into())));
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.click_key("sp20/preset-ScadaProcessFlow");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let pan_before = ctrl.viewport().pan_x;
    let pid_before = el_rect(&h, "sp20/node-sc-pid");
    drag_between(
        &mut h,
        (pid_before[0] + 40.0, pid_before[1] + 20.0),
        (pid_before[0] + 100.0, pid_before[1] + 20.0),
        4,
    );
    let pid_after = el_rect(&h, "sp20/node-sc-pid");
    assert!(
        pid_after[0] > pid_before[0] + 30.0,
        "sc-pid must drag (not pan) after preset switch cleared stuck Space"
    );
    assert!((ctrl.viewport().pan_x - pan_before).abs() < 1.0);

    // 3. Hold Space, press Escape WITHOUT Space key_up -> Space-pan clears.
    h.runtime_mut().key(rune::KeyEvent::from(Key::Text(" ".into())));
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.press_key(Key::Escape);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    let pan_before = ctrl.viewport().pan_x;
    let pid_before = el_rect(&h, "sp20/node-sc-pid");
    drag_between(
        &mut h,
        (pid_before[0] + 40.0, pid_before[1] + 20.0),
        (pid_before[0] + 100.0, pid_before[1] + 20.0),
        4,
    );
    assert!(el_rect(&h, "sp20/node-sc-pid")[0] > pid_before[0] + 30.0);
    assert!((ctrl.viewport().pan_x - pan_before).abs() < 1.0);

    // 4. Hold Space, click zoom-reset WITHOUT Space key_up -> Space-pan clears.
    h.runtime_mut().key(rune::KeyEvent::from(Key::Text(" ".into())));
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.click_key("sp20/zoom-reset");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let pan_before = ctrl.viewport().pan_x;
    let pid_before = el_rect(&h, "sp20/node-sc-pid");
    drag_between(
        &mut h,
        (pid_before[0] + 40.0, pid_before[1] + 20.0),
        (pid_before[0] + 100.0, pid_before[1] + 20.0),
        4,
    );
    assert!(el_rect(&h, "sp20/node-sc-pid")[0] > pid_before[0] + 30.0);
    assert!((ctrl.viewport().pan_x - pan_before).abs() < 1.0);

    h.assert_no_duplicate_keys();
    h.assert_no_sticky_mouse_focus();
    let settled_frames = h.pump_until_idle(1.0 / 60.0, 120);
    assert!(
        h.next_wake().is_none() && !h.animating(),
        "settled_frames={settled_frames} next_wake={:?} animating={} reasons={:?}",
        h.next_wake(),
        h.animating(),
        h.runtime_mut().animating_reasons()
    );
}

#[test]
fn sprint20b_selected_node_port_drag_beats_resizer_and_opens_quick_add() {
    let dropped_flag = Rc::new(RefCell::new(false));
    let dropped_c = dropped_flag.clone();
    let last_doc: Rc<RefCell<Option<GraphDocument>>> = Rc::new(RefCell::new(None));
    let last_doc_c = last_doc.clone();
    let mut h = RuneTestHarness::new(
        (),
        move |_, cx| {
            let df = dropped_c.clone();
            let cb = last_doc_c.clone();
            // Match realistic gallery canvas width (~920px incl. inspector => fit zoom ~0.65).
            col().w(920.0).padding(12.0).child(
                FlowCanvas::new("prbug")
                    .preset(NodeGraphPreset::AiAgentWorkflow)
                    .quick_add_on_wire_drop(true)
                    .on_connect_end(Rc::new(move |_, _, _| {
                        *df.borrow_mut() = true;
                    }))
                    .on_change::<()>(move |_, doc, _| *cb.borrow_mut() = Some(doc))
                    .height(620.0)
                    .build(cx),
            )
        },
        (960.0, 720.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    // Sprint 21: initial mount has NO auto-selection; select `ai-prompt` explicitly first.
    assert!(
        h.find("prbug/resizer-ai-prompt-se").is_none(),
        "initial mount must NOT auto-select ai-prompt or show NodeResizer"
    );
    h.click_key("prbug/node-ai-prompt");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.find("prbug/resizer-ai-prompt-se").is_some());
    let els = h.elements();
    let pos_of = |key: &str| {
        els.iter()
            .position(|e| !e.exiting && e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing element `{key}`"))
    };
    assert!(
        pos_of("prbug/handle-ai-prompt-query") > pos_of("prbug/resizer-ai-prompt-se"),
        "elevated port handle must sit strictly ABOVE NodeResizer in Z-order"
    );

    let ctrl = FlowController::new(h.store(), "", "prbug");
    let prompt_before = ctrl
        .document()
        .unwrap()
        .nodes
        .into_iter()
        .find(|n| n.id == "ai-prompt")
        .unwrap();
    let (w0, h0) = (prompt_before.width(), prompt_before.height());

    // Drag straight from the center of `ai-prompt`'s `query` output port onto blank canvas.
    let src = h.find("prbug/handle-ai-prompt-query").expect("query output port");
    let drop_pt = (src.0 + 110.0, src.1 + 70.0);
    drag_between(&mut h, src, drop_pt, 6);

    let prompt_after = ctrl
        .document()
        .unwrap()
        .nodes
        .into_iter()
        .find(|n| n.id == "ai-prompt")
        .unwrap();
    assert!(
        (prompt_after.width() - w0).abs() < 0.1 && (prompt_after.height() - h0).abs() < 0.1,
        "dragging selected node port must NOT resize ai-prompt: {w0}x{h0} -> {}x{}",
        prompt_after.width(),
        prompt_after.height()
    );
    assert!(*dropped_flag.borrow(), "on_connect_end must fire on blank-canvas wire drop");
    assert!(h.find("prbug/quick-add-menu").is_some(), "Quick-Add popup must open");

    // Pick compatible LLM step -> creates connected node + edge from `ai-prompt.query`.
    h.click_key("prbug/quick-add-item-qa-llm");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.find("prbug/quick-add-menu").is_none());
    let doc = last_doc.borrow().clone().expect("Quick-Add emitted document");
    assert_eq!(doc.nodes.len(), 6);
    assert_eq!(doc.edges.len(), 7);
    assert!(
        doc.edges
            .iter()
            .any(|e| e.from_node == "ai-prompt" && e.from_port == "query" && e.to_node.starts_with("qa-node-")),
        "new Quick-Add edge must originate at ai-prompt.query"
    );

    // Re-select `ai-prompt` and verify dragging the SE resizer corner itself still resizes cleanly.
    h.click_key("prbug/node-ai-prompt");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let se = h.find("prbug/resizer-ai-prompt-se").expect("se resizer");
    drag_between(&mut h, se, (se.0 + 60.0, se.1 + 40.0), 4);
    let prompt_resized = ctrl
        .document()
        .unwrap()
        .nodes
        .into_iter()
        .find(|n| n.id == "ai-prompt")
        .unwrap();
    assert!(
        prompt_resized.width() > w0 + 20.0 && prompt_resized.height() > h0 + 10.0,
        "SE resizer corner must still resize node: {w0}x{h0} -> {}x{}",
        prompt_resized.width(),
        prompt_resized.height()
    );

    h.assert_no_duplicate_keys();
    h.assert_no_sticky_mouse_focus();
    let settled_frames = h.pump_until_idle(1.0 / 60.0, 120);
    assert!(
        h.next_wake().is_none() && !h.animating(),
        "settled_frames={settled_frames} next_wake={:?} animating={} reasons={:?}",
        h.next_wake(),
        h.animating(),
        h.runtime_mut().animating_reasons()
    );
}

#[test]
fn sprint20b_scada_flow_edge_clears_valve_card_and_stepper() {
    for is_zh in [true, false] {
        let doc = antd_rune::node_graph::scada_process_flow_preset(is_zh);
        let valve = doc.nodes.iter().find(|n| n.id == "sc-valve").unwrap();
        let reactor = doc.nodes.iter().find(|n| n.id == "sc-reactor").unwrap();
        let edge = doc.edges.iter().find(|e| e.id == "e-v-rx").unwrap();
        let (p0, s0, _, _) = valve.port_world_pos_with_side(&edge.from_port).unwrap();
        let (p1, s1, _, _) = reactor.port_world_pos_with_side(&edge.to_port).unwrap();
        for z in [1.0_f32, 0.65_f32] {
            let geom = sample_edge_path(
                EdgeType::Bezier,
                [p0[0] * z, p0[1] * z],
                s0,
                [p1[0] * z, p1[1] * z],
                s1,
                z,
            );
            let vr = [
                valve.x * z,
                valve.y * z,
                valve.width() * z,
                valve.height() * z,
            ];
            let rr = [
                reactor.x * z,
                reactor.y * z,
                reactor.width() * z,
                reactor.height() * z,
            ];
            for &pt in &geom.points[1..geom.points.len() - 1] {
                let in_valve =
                    pt[0] > vr[0] && pt[0] < vr[0] + vr[2] && pt[1] > vr[1] && pt[1] < vr[1] + vr[3];
                let in_reactor =
                    pt[0] > rr[0] && pt[0] < rr[0] + rr[2] && pt[1] > rr[1] && pt[1] < rr[1] + rr[3];
                assert!(
                    !in_valve && !in_reactor,
                    "m3/h edge point {pt:?} crosses valve {vr:?} or reactor {rr:?} (is_zh={is_zh}, z={z})"
                );
            }
        }
    }

    let sc_doc: Rc<RefCell<Option<GraphDocument>>> = Rc::new(RefCell::new(None));
    let sc_doc_c = sc_doc.clone();
    let mut h = RuneTestHarness::new(
        (),
        move |_, cx| {
            let cb = sc_doc_c.clone();
            col().w(1220.0).padding(12.0).child(
                FlowCanvas::new("sc")
                    .preset(NodeGraphPreset::ScadaProcessFlow)
                    .on_change::<()>(move |_, doc, _| *cb.borrow_mut() = Some(doc))
                    .height(620.0)
                    .build(cx),
            )
        },
        (1260.0, 740.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);

    h.click_key("sc/edge-e-v-rx");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let valve_r = el_rect(&h, "sc/node-sc-valve");
    let reactor_r = el_rect(&h, "sc/node-sc-reactor");
    let bend_r = el_rect(&h, "sc/edge-bend-e-v-rx");
    assert!(
        !rects_overlap_strict(bend_r, valve_r),
        "m3/h bend handle {bend_r:?} must not overlap sc-valve {valve_r:?}"
    );
    for eid in ["e-plc-pid", "e-pid-v", "e-v-rx", "e-pid-rx", "e-rx-alm"] {
        let pr = el_rect(&h, &format!("sc/edge-{eid}"));
        assert!(
            !rects_overlap_strict(pr, valve_r),
            "edge pill `{eid}` {pr:?} must not overlap sc-valve {valve_r:?}"
        );
        assert!(
            !rects_overlap_strict(pr, reactor_r),
            "edge pill `{eid}` {pr:?} must not overlap sc-reactor {reactor_r:?}"
        );
    }

    // Incrementing valve opening works cleanly even while `e-v-rx` is selected.
    h.click_key("sc/sc-valve-sc-valve-inc");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    let opening = sc_doc
        .borrow()
        .as_ref()
        .unwrap()
        .nodes
        .iter()
        .find(|n| n.id == "sc-valve")
        .unwrap()
        .params
        .iter()
        .find(|(k, _)| k == "opening")
        .unwrap()
        .1
        .clone();
    assert_eq!(opening, "73%");
    h.assert_no_duplicate_keys();
    h.pump_until_idle(1.0 / 60.0, 40);
    assert!(h.next_wake().is_none() && !h.animating());
}

// ── Sprint 21: Parallel Edge Separation, No Initial Auto-Selection & Monochrome SVG Icons ────────

fn segments_properly_cross(a: [f32; 2], b: [f32; 2], c: [f32; 2], d: [f32; 2]) -> bool {
    let cross = |o: [f32; 2], p: [f32; 2], q: [f32; 2]| -> f32 {
        (p[0] - o[0]) * (q[1] - o[1]) - (p[1] - o[1]) * (q[0] - o[0])
    };
    let d1 = cross(a, b, c);
    let d2 = cross(a, b, d);
    let d3 = cross(c, d, a);
    let d4 = cross(c, d, b);
    ((d1 > 1e-3 && d2 < -1e-3) || (d1 < -1e-3 && d2 > 1e-3))
        && ((d3 > 1e-3 && d4 < -1e-3) || (d3 < -1e-3 && d4 > 1e-3))
}

fn min_y_at_x(points: &[[f32; 2]], x: f32) -> Option<f32> {
    let mut best: Option<f32> = None;
    for w in points.windows(2) {
        let [x0, y0] = w[0];
        let [x1, y1] = w[1];
        let lo = x0.min(x1) - 1e-3;
        let hi = x0.max(x1) + 1e-3;
        if x < lo || x > hi {
            continue;
        }
        let y = if (x1 - x0).abs() < 1e-4 {
            y0.min(y1)
        } else {
            let t = ((x - x0) / (x1 - x0)).clamp(0.0, 1.0);
            y0 + (y1 - y0) * t
        };
        best = Some(best.map_or(y, |b| b.min(y)));
    }
    best
}

fn has_forbidden_flow_glyph<S: 'static>(h: &RuneTestHarness<S>) -> Option<String> {
    const FORBIDDEN: &[char] = &[
        '▶', '■', '🔒', '🔓', '⊡', '⇅', '⇄', '↶', '↷', '⌘', '▸', '▾', '✓',
    ];
    for e in h.elements() {
        if e.exiting {
            continue;
        }
        if let Some(txt) = e.text
            && txt.chars().any(|c| FORBIDDEN.contains(&c))
        {
            return Some(format!("key={:?} text={txt:?}", e.key));
        }
    }
    None
}

#[test]
fn sprint21_parallel_edges_distinct_ports_no_crossing_and_coincident_edges_separate() {
    // 1. GameLogicBlueprint: distinct-port edge pairs must NEVER bow into each other or cross.
    for is_zh in [false, true] {
        let doc = game_logic_blueprint_preset(is_zh);
        for z in [1.0_f32, 0.65_f32] {
            let vp = GraphViewport {
                pan_x: 0.0,
                pan_y: 0.0,
                zoom: z,
                ..GraphViewport::default()
            };
            let paths = compute_document_edge_paths(&doc, vp, EdgeType::Bezier);
            let get_path = |id: &str| {
                paths
                    .iter()
                    .find(|(eid, _)| eid == id)
                    .map(|(_, g)| g)
                    .unwrap_or_else(|| panic!("missing edge path `{id}`"))
            };
            for (upper_id, lower_id) in [("bp-e1", "bp-e2"), ("bp-e3", "bp-e4")] {
                let upper = get_path(upper_id);
                let lower = get_path(lower_id);
                for wu in upper.points.windows(2) {
                    for wl in lower.points.windows(2) {
                        assert!(
                            !segments_properly_cross(wu[0], wu[1], wl[0], wl[1]),
                            "{upper_id} crosses {lower_id} (is_zh={is_zh}, z={z}): {wu:?} vs {wl:?}"
                        );
                    }
                }
                for &pt in &upper.points {
                    if let Some(y_lower) = min_y_at_x(&lower.points, pt[0]) {
                        assert!(
                            pt[1] < y_lower - 6.0 * z,
                            "{upper_id} point {pt:?} must stay >= {}px above {lower_id} (y={y_lower:.2}) (is_zh={is_zh}, z={z})",
                            6.0 * z
                        );
                    }
                }
            }
        }
    }

    // Verify rendered capsules on GameLogicBlueprint & zero OS emoji/symbol glyphs.
    let mut h_bp = RuneTestHarness::new(
        (),
        |_, cx| {
            col().w(1320.0).padding(12.0).child(
                FlowCanvas::new("s21bp")
                    .preset(NodeGraphPreset::GameLogicBlueprint)
                    .height(620.0)
                    .build(cx),
            )
        },
        (1360.0, 820.0),
    );
    h_bp.pump_rendered_frames(2, 1.0 / 60.0);
    let e1_r = el_rect(&h_bp, "s21bp/edge-bp-e1");
    let e2_r = el_rect(&h_bp, "s21bp/edge-bp-e2");
    assert!(
        !rects_overlap_strict(e1_r, e2_r),
        "Exec capsule {e1_r:?} must not overlap Float capsule {e2_r:?}"
    );
    assert!(
        e1_r[1] + e1_r[3] <= e2_r[1] + 0.5,
        "Exec capsule {e1_r:?} must sit vertically above Float capsule {e2_r:?}"
    );
    assert_eq!(
        has_forbidden_flow_glyph(&h_bp),
        None,
        "GameLogicBlueprint must not render OS emoji or blurry Unicode control glyphs"
    );

    // 2. InfiniteWhiteboard: coincident bidirectional Floating edges MUST still fan apart cleanly.
    let wb_doc = infinite_whiteboard_preset(false);
    for z in [1.0_f32, 0.7_f32] {
        let vp = GraphViewport {
            pan_x: 0.0,
            pan_y: 0.0,
            zoom: z,
            ..GraphViewport::default()
        };
        let paths = compute_document_edge_paths(&wb_doc, vp, EdgeType::Floating);
        let spec = &paths.iter().find(|(id, _)| id == "wb-e-bidir-1").unwrap().1;
        let fb = &paths.iter().find(|(id, _)| id == "wb-e-bidir-2").unwrap().1;
        let mid_sep = (spec.label_pos[0] - fb.label_pos[0]).hypot(spec.label_pos[1] - fb.label_pos[1]);
        assert!(
            mid_sep >= 18.0 * z,
            "coincident bidirectional Floating edges must stay separated (>= {}px), got {mid_sep:.2} at z={z}",
            18.0 * z
        );
    }

    let mut h_wb = RuneTestHarness::new(
        (),
        |_, cx| {
            col().w(1320.0).padding(12.0).child(
                FlowCanvas::new("s21wb")
                    .preset(NodeGraphPreset::InfiniteWhiteboard)
                    .height(620.0)
                    .build(cx),
            )
        },
        (1360.0, 820.0),
    );
    h_wb.pump_rendered_frames(2, 1.0 / 60.0);
    let spec_r = el_rect(&h_wb, "s21wb/edge-wb-e-bidir-1");
    let fb_r = el_rect(&h_wb, "s21wb/edge-wb-e-bidir-2");
    assert!(
        !rects_overlap_strict(spec_r, fb_r),
        "bidirectional Floating capsules must not overlap: spec={spec_r:?} vs feedback={fb_r:?}"
    );
    assert_eq!(
        has_forbidden_flow_glyph(&h_wb),
        None,
        "InfiniteWhiteboard must not render OS emoji or blurry Unicode control glyphs"
    );
    h_wb.pump_until_idle(1.0 / 60.0, 40);
    assert!(h_wb.next_wake().is_none() && !h_wb.animating());
}

#[test]
fn sprint21_no_initial_auto_selection_on_mount_or_preset_switch_and_svg_controls() {
    let assert_unselected = |h: &RuneTestHarness<NodeGraphPreset>, ctrl: &FlowController, ctx: &str| {
        assert_eq!(ctrl.selection(), GraphSelection::None, "{ctx}: expected GraphSelection::None");
        assert!(ctrl.selection().selected_nodes().is_empty(), "{ctx}: expected 0 selected nodes");
        assert!(ctrl.selection().selected_edges().is_empty(), "{ctx}: expected 0 selected edges");
        assert!(h.find("s21sel/node-toolbar").is_none(), "{ctx}: NodeToolbar must be hidden");
        assert!(
            h.elements().iter().all(|e| e.exiting
                || !e.key.as_deref().is_some_and(|k| k.contains("resizer-"))),
            "{ctx}: NodeResizer handles must not mount when unselected"
        );
        assert!(
            h.find("s21sel/insp-mode-none").is_some(),
            "{ctx}: Inspector must show graph overview (`insp-mode-none`)"
        );
        assert!(h.find("s21sel/insp-empty-txt").is_some(), "{ctx}: Inspector empty hint must render");
    };

    let mut h = RuneTestHarness::new(
        NodeGraphPreset::AiAgentWorkflow,
        |preset, cx| {
            col().w(1320.0).padding(12.0).child(
                FlowCanvas::new("s21sel")
                    .preset(*preset)
                    .show_presets(true)
                    .show_inspector(true)
                    .show_controls(true)
                    .height(620.0)
                    .build(cx),
            )
        },
        (1360.0, 820.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let ctrl = FlowController::new(h.store(), "", "s21sel");
    assert_unselected(&h, &ctrl, "initial mount");

    // Verify all 5 <Controls /> buttons are equal 28x28 squares with pure vector SVG icons.
    for sub in ["zoom-in", "zoom-out", "fit", "lock", "layout"] {
        let r = el_rect(&h, &format!("s21sel/controls-{sub}"));
        assert!(
            (r[2] - 28.0).abs() < 0.5 && (r[3] - 28.0).abs() < 0.5,
            "controls-{sub} must be a 28x28 square, got {r:?}"
        );
    }
    assert_eq!(has_forbidden_flow_glyph(&h), None);
    h.click_key("s21sel/controls-lock");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.click_key("s21sel/controls-lock");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.click_key("s21sel/controls-layout");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(has_forbidden_flow_glyph(&h), None);

    // Toolbar preset switches across all 8 presets stay unselected (ending on SubFlowPipeline).
    for preset in NodeGraphPreset::all() {
        h.click_key(&format!("s21sel/preset-{preset:?}"));
        h.pump_rendered_frames(2, 1.0 / 60.0);
        assert_unselected(&h, &ctrl, &format!("toolbar switch -> {preset:?}"));
    }

    // Clicking a node activates selection, resizer, toolbar, and node inspector.
    h.click_key("s21sel/node-sf-webhook");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(ctrl.selection(), GraphSelection::Node("sf-webhook".into()));
    assert!(h.find("s21sel/node-toolbar").is_some());
    assert!(h.find("s21sel/resizer-sf-webhook-se").is_some());
    assert!(h.find("s21sel/insp-mode-node").is_some());

    // Prop-driven preset change also resets selection back to empty.
    h.update_state(|st, _| *st = NodeGraphPreset::GameLogicBlueprint);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_unselected(&h, &ctrl, "prop preset switch -> GameLogicBlueprint");

    // Re-select a node, then verify FlowController::switch_preset clears selection on all 8 presets.
    h.click_key("s21sel/node-bp-tick");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(ctrl.selection(), GraphSelection::Node("bp-tick".into()));
    for preset in NodeGraphPreset::all() {
        ctrl.switch_preset(preset, false);
        assert_eq!(
            ctrl.selection(),
            GraphSelection::None,
            "controller switch -> {preset:?}: expected empty selection"
        );
    }

    h.assert_no_duplicate_keys();
    h.assert_no_sticky_mouse_focus();
    let settled_frames = h.pump_until_idle(1.0 / 60.0, 120);
    assert!(
        h.next_wake().is_none() && !h.animating(),
        "settled_frames={settled_frames} next_wake={:?} animating={} reasons={:?}",
        h.next_wake(),
        h.animating(),
        h.runtime_mut().animating_reasons()
    );
}

// ── Sprint 21b: Smooth Bezier Defaults & Capsule Breathing Room ──────────────────────────────────

fn point_inside_rect_strict(pt: [f32; 2], r: [f32; 4]) -> bool {
    pt[0] > r[0] + 0.5 && pt[0] < r[0] + r[2] - 0.5 && pt[1] > r[1] + 0.5 && pt[1] < r[1] + r[3] - 0.5
}

#[test]
fn sprint21b_smooth_bezier_presets_and_capsule_breathing_room() {
    // 1. GameLogicBlueprint: all 12 edges use default Bezier (None), no vertical SmoothStep jogs,
    //    and skip edges clear intermediate card interiors.
    for is_zh in [false, true] {
        let bp = game_logic_blueprint_preset(is_zh);
        assert_eq!(bp.edges.len(), 12);
        for edge in &bp.edges {
            assert_eq!(
                edge.edge_type, None,
                "GameLogicBlueprint edge `{}` must use default Bezier (None) (is_zh={is_zh})",
                edge.id
            );
        }
        let branch_r = bp.nodes.iter().find(|n| n.id == "bp-branch").unwrap().rect_world();
        let foreach_r = bp.nodes.iter().find(|n| n.id == "bp-foreach").unwrap().rect_world();
        let vp1 = GraphViewport::default();
        let paths = compute_document_edge_paths(&bp, vp1, EdgeType::Bezier);
        let get_path = |id: &str| {
            &paths
                .iter()
                .find(|(eid, _)| eid == id)
                .unwrap_or_else(|| panic!("missing edge `{id}`"))
                .1
        };

        for eid in ["bp-e1", "bp-e2", "bp-e3", "bp-e4"] {
            let geom = get_path(eid);
            for w in geom.points.windows(2) {
                assert!(
                    w[1][0] - w[0][0] > 0.0,
                    "edge `{eid}` must flow smoothly forward without vertical jogs: {w:?} (is_zh={is_zh})"
                );
            }
        }
        let e5 = get_path("bp-e5");
        for &pt in &e5.points[1..e5.points.len() - 1] {
            assert!(
                !point_inside_rect_strict(pt, branch_r),
                "bp-e5 (Actors) point {pt:?} must clear bp-branch {branch_r:?} (is_zh={is_zh})"
            );
        }
        let e6 = get_path("bp-e6");
        for &pt in &e6.points[1..e6.points.len() - 1] {
            assert!(
                !point_inside_rect_strict(pt, branch_r) && !point_inside_rect_strict(pt, foreach_r),
                "bp-e6 (Vec3) point {pt:?} must clear bp-branch {branch_r:?} and bp-foreach {foreach_r:?} (is_zh={is_zh})"
            );
        }
    }

    // 2. AiVideoPipeline & Procedural3DModeling: SmoothStep overrides removed; 3D curves clear cards.
    for is_zh in [false, true] {
        let vid = ai_video_pipeline_preset(is_zh);
        for eid in ["vid-e2", "vid-e4", "vid-e5"] {
            let edge = vid.edges.iter().find(|e| e.id == eid).unwrap();
            assert_eq!(edge.edge_type, None, "{eid} must use default Bezier (None)");
        }

        let m3d = procedural_3d_modeling_preset(is_zh);
        assert_eq!(
            m3d.edges.iter().find(|e| e.id == "m3d-e3").unwrap().edge_type,
            None,
            "m3d-e3 (bump) must use default Bezier (None)"
        );
        let paths = compute_document_edge_paths(&m3d, GraphViewport::default(), EdgeType::Bezier);
        for edge in &m3d.edges {
            let geom = &paths.iter().find(|(id, _)| id == &edge.id).unwrap().1;
            for node in m3d.nodes.iter().filter(|n| !n.is_group()) {
                if node.id == edge.from_node || node.id == edge.to_node {
                    continue;
                }
                let nr = node.rect_world();
                for &pt in &geom.points[1..geom.points.len() - 1] {
                    assert!(
                        !point_inside_rect_strict(pt, nr),
                        "3D edge `{}` point {pt:?} intersects node `{}` {nr:?} (is_zh={is_zh})",
                        edge.id,
                        node.id
                    );
                }
            }
        }
    }

    // 3. InfiniteWhiteboard preserves all Floating edges; SubFlowPipeline keeps sf-e9 SmoothStep.
    let wb = infinite_whiteboard_preset(false);
    assert!(
        wb.edges.iter().all(|e| e.edge_type == Some(EdgeType::Floating)),
        "InfiniteWhiteboard must preserve all Floating edges"
    );
    let sf = subflow_pipeline_preset(false);
    assert_eq!(
        sf.edges.iter().find(|e| e.id == "sf-e9").unwrap().edge_type,
        Some(EdgeType::SmoothStep),
        "SubFlowPipeline sf-e9 (otel) must preserve SmoothStep"
    );
    for eid in ["sf-e1", "sf-e3", "sf-e5"] {
        assert_eq!(
            sf.edges.iter().find(|e| e.id == eid).unwrap().edge_type,
            None,
            "SubFlowPipeline `{eid}` must use default Bezier (None)"
        );
    }

    // 4. Live harness checks: Exec/Float & Exec/Bool capsule breathing room + zero capsule overlap
    //    across GameLogicBlueprint, AiVideoPipeline, and Procedural3DModeling.
    for (prefix, preset, edge_ids, check_pairs) in [
        (
            "s21bbp",
            NodeGraphPreset::GameLogicBlueprint,
            vec![
                "bp-e1",
                "bp-e2",
                "bp-e3",
                "bp-e4",
                "bp-e5",
                "bp-e6",
                "bp-e7",
                "bp-e8",
                "bp-e9",
                "bp-e10",
                "bp-e-vfx-dmg",
                "bp-e-dmg-vfx",
            ],
            vec![("bp-e1", "bp-e2"), ("bp-e3", "bp-e4")],
        ),
        (
            "s21bvid",
            NodeGraphPreset::AiVideoPipeline,
            vec!["vid-e1", "vid-e2", "vid-e3", "vid-e4", "vid-e5", "vid-e6", "vid-e7"],
            vec![],
        ),
        (
            "s21bm3d",
            NodeGraphPreset::Procedural3DModeling,
            vec!["m3d-e1", "m3d-e2", "m3d-e3", "m3d-e4", "m3d-e5"],
            vec![],
        ),
    ] {
        let mut h = RuneTestHarness::new(
            (),
            move |_, cx| {
                col().w(1320.0).padding(12.0).child(
                    FlowCanvas::new(prefix)
                        .preset(preset)
                        .height(620.0)
                        .build(cx),
                )
            },
            (1360.0, 820.0),
        );
        h.pump_rendered_frames(2, 1.0 / 60.0);

        let rects: Vec<(&str, [f32; 4])> = edge_ids
            .iter()
            .map(|&eid| (eid, el_rect(&h, &format!("{prefix}/edge-{eid}"))))
            .collect();
        for (upper_id, lower_id) in check_pairs {
            let ur = rects.iter().find(|(id, _)| *id == upper_id).unwrap().1;
            let lr = rects.iter().find(|(id, _)| *id == lower_id).unwrap().1;
            let gap = lr[1] - (ur[1] + ur[3]);
            assert!(
                gap >= 3.5,
                "{preset:?} `{upper_id}` ({ur:?}) and `{lower_id}` ({lr:?}) need >= 3.5px vertical gap, got {gap:.2}"
            );
        }
        for i in 0..rects.len() {
            for j in (i + 1)..rects.len() {
                assert!(
                    !rects_overlap_strict(rects[i].1, rects[j].1),
                    "{preset:?} capsules `{}` ({:?}) and `{}` ({:?}) overlap",
                    rects[i].0,
                    rects[i].1,
                    rects[j].0,
                    rects[j].1
                );
            }
        }
        h.assert_no_duplicate_keys();
        h.assert_no_sticky_mouse_focus();
        h.pump_until_idle(1.0 / 60.0, 40);
        assert!(h.next_wake().is_none() && !h.animating(), "{preset:?} must idle at 0 FPS");
    }
}

// ── Sprint 22: Floating Edge Geometry & Obstacle Avoidance + 11-Algorithm Layout Dropdown ───────

#[test]
fn sprint22_floating_edge_dimmed_handles_drag_below_and_tb_capsule_clearance() {
    let mut h = RuneTestHarness::new(
        (),
        |_, cx| {
            col().w(1320.0).padding(12.0).child(
                FlowCanvas::new("s22fe")
                    .preset(NodeGraphPreset::AiAgentWorkflow)
                    .edge_type(EdgeType::Floating)
                    .height(620.0)
                    .build(cx),
            )
        },
        (1360.0, 820.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let ctrl = FlowController::new(h.store(), "", "s22fe");

    // Fixed port dots must be visually dimmed while in Floating mode.
    let dot = h
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some("s22fe/handle-dot-ai-prompt-query"))
        .expect("handle dot must exist");
    assert!(
        dot.opacity < 0.5,
        "Floating mode must dim fixed port dots (got opacity={})",
        dot.opacity
    );

    // Drag `ai-retriever` below `ai-llm` (dy < 0 source->target).
    let ret_r = el_rect(&h, "s22fe/node-ai-retriever");
    let llm_r = el_rect(&h, "s22fe/node-ai-llm");
    drag_between(
        &mut h,
        (ret_r[0] + ret_r[2] * 0.5, ret_r[1] + 20.0),
        (llm_r[0] - 40.0, llm_r[1] + llm_r[3] + 120.0),
        6,
    );
    let doc_after_drag = ctrl.document().expect("doc after drag");
    let vp1 = GraphViewport { pan_x: 0.0, pan_y: 0.0, zoom: 1.0, ..GraphViewport::default() };
    let paths = compute_document_edge_paths(&doc_after_drag, vp1, EdgeType::Floating);
    for (eid, g) in &paths {
        assert!(
            g.points.iter().all(|pt| pt[0].is_finite() && pt[1].is_finite()),
            "edge `{eid}` produced non-finite points after drag"
        );
    }
    let ret_n = doc_after_drag.nodes.iter().find(|n| n.id == "ai-retriever").unwrap();
    let llm_n = doc_after_drag.nodes.iter().find(|n| n.id == "ai-llm").unwrap();
    let fp = compute_floating_edge_params(ret_n.rect_world(), llm_n.rect_world());
    let g_rl = &paths.iter().find(|(id, _)| id == "e-r-l").unwrap().1;
    let n_in = fp.target_side.normal().map(|v| -v);
    assert!(
        g_rl.end_tangent[0] * n_in[0] + g_rl.end_tangent[1] * n_in[1] > 0.0,
        "dragged retriever->llm arrow must point inward into target border"
    );

    // Apply LayeredTB and verify skip-edge capsules (`prompt`, `verify`) clear intermediate cards.
    ctrl.apply_layout(GraphLayoutKind::LayeredTB);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let ret_tb = el_rect(&h, "s22fe/node-ai-retriever");
    let tool_tb = el_rect(&h, "s22fe/node-ai-tool");
    let prompt_cap = el_rect(&h, "s22fe/edge-e-p-l");
    let verify_cap = el_rect(&h, "s22fe/edge-e-l-g");
    assert!(
        !rects_overlap_strict(prompt_cap, ret_tb),
        "LayeredTB Floating prompt capsule {prompt_cap:?} must clear retriever card {ret_tb:?}"
    );
    assert!(
        !rects_overlap_strict(verify_cap, tool_tb),
        "LayeredTB Floating verify capsule {verify_cap:?} must clear tool card {tool_tb:?}"
    );

    h.assert_no_duplicate_keys();
    h.assert_no_sticky_mouse_focus();
    let settled_frames = h.pump_until_idle(1.0 / 60.0, 120);
    assert!(
        h.next_wake().is_none() && !h.animating(),
        "settled_frames={settled_frames} next_wake={:?} animating={} reasons={:?}",
        h.next_wake(),
        h.animating(),
        h.runtime_mut().animating_reasons()
    );
}

#[test]
fn sprint22_layout_dropdown_popup_all_11_items_esc_outside_undo_and_controller() {
    let mut h = RuneTestHarness::new(
        (),
        |_, cx| {
            col().w(1320.0).padding(12.0).child(
                FlowCanvas::new("s22lay")
                    .preset(NodeGraphPreset::AiAgentWorkflow)
                    .show_presets(true)
                    .show_inspector(true)
                    .height(580.0)
                    .build(cx),
            )
        },
        (1360.0, 820.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let ctrl = FlowController::new(h.store(), "", "s22lay");

    // 1. Open dropdown -> all 11 ng-layout-* items render with pure SVG icons (no forbidden glyphs).
    h.click_key("ng-act-layout");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.find("s22lay/layout-menu").is_some(), "layout popup must mount");
    for kind in GraphLayoutKind::all() {
        assert!(
            h.find(kind.item_id()).is_some(),
            "missing layout menu item `{}`",
            kind.item_id()
        );
    }
    assert_eq!(
        has_forbidden_flow_glyph(&h),
        None,
        "layout trigger/popup must not use forbidden Unicode glyphs"
    );

    // 2. Escape dismisses popup cleanly back to 0 FPS idle.
    h.press_key(Key::Escape);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.find("s22lay/layout-menu").is_none(), "Esc must close layout menu");
    assert!(h.next_wake().is_none() && !h.animating());

    // 3. Re-open and click outside -> dismisses cleanly back to 0 FPS idle.
    h.click_key("ng-act-layout");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(h.find("s22lay/layout-menu").is_some());
    let cv = el_rect(&h, "s22lay/canvas");
    h.click_at(cv[0] + 32.0, cv[1] + 32.0);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.find("s22lay/layout-menu").is_none(), "outside click must close layout menu");
    assert!(h.next_wake().is_none() && !h.animating());

    // 4. Select LayeredRL from popup -> applies layout, flips direction, closes popup, supports Undo.
    let doc_before = ctrl.document().unwrap();
    let prompt_before = doc_before.nodes.iter().find(|n| n.id == "ai-prompt").unwrap().x;
    h.click_key("ng-act-layout");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.click_key("ng-layout-rl");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.find("s22lay/layout-menu").is_none(), "picking layout must close popup");
    assert_eq!(ctrl.layout_kind(), GraphLayoutKind::LayeredRL);
    let doc_rl = ctrl.document().unwrap();
    let p_rl = doc_rl.nodes.iter().find(|n| n.id == "ai-prompt").unwrap().x;
    let g_rl = doc_rl.nodes.iter().find(|n| n.id == "ai-guardrail").unwrap().x;
    assert!(p_rl > g_rl, "LayeredRL must place prompt right of guardrail");

    // Ctrl+Z restores pre-layout position.
    h.press_key_with_mods(Key::Command('z'), Mods::CTRL);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let doc_undo = ctrl.document().unwrap();
    let p_undo = doc_undo.nodes.iter().find(|n| n.id == "ai-prompt").unwrap().x;
    assert!(
        (p_undo - prompt_before).abs() < 1e-3,
        "Ctrl+Z must restore pre-layout prompt x: {prompt_before} vs {p_undo}"
    );

    // 5. FlowController::apply_layout cycles cleanly across all 11 layouts at 0 FPS idle.
    for kind in GraphLayoutKind::all() {
        ctrl.apply_layout(kind);
        h.pump_rendered_frames(2, 1.0 / 60.0);
        let settled_frames = h.pump_until_idle(1.0 / 60.0, 120);
        assert_eq!(ctrl.layout_kind(), kind);
        h.assert_no_duplicate_keys();
        assert!(
            h.next_wake().is_none() && !h.animating(),
            "layout {kind:?} must remain 0 FPS idle (settled={settled_frames}, next_wake={:?}, animating={}, reasons={:?})",
            h.next_wake(),
            h.animating(),
            h.runtime_mut().animating_reasons()
        );
    }
    h.assert_no_sticky_mouse_focus();
}

#[test]
fn sprint22b_whiteboard_radial_force_and_layered_rl_bezier_clearance() {
    // 1. InfiniteWhiteboard under Radial & Force layouts.
    let mut h_wb = RuneTestHarness::new(
        (),
        |_, cx| {
            col().w(1320.0).padding(12.0).child(
                FlowCanvas::new("s22bwb")
                    .preset(NodeGraphPreset::InfiniteWhiteboard)
                    .edge_type(EdgeType::Floating)
                    .height(620.0)
                    .build(cx),
            )
        },
        (1360.0, 820.0),
    );
    h_wb.pump_rendered_frames(2, 1.0 / 60.0);
    let wb_ctrl = FlowController::new(h_wb.store(), "", "s22bwb");

    wb_ctrl.apply_layout(GraphLayoutKind::Radial);
    h_wb.pump_rendered_frames(2, 1.0 / 60.0);
    let wb_radial = wb_ctrl.document().expect("whiteboard radial doc");
    let [_, _, bw, bh] = wb_radial.world_bounds().expect("radial world bounds");
    assert!(
        bw > bh * 0.55,
        "InfiniteWhiteboard Radial bounds must satisfy width > height * 0.55, got {bw:.1}x{bh:.1}"
    );
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for ch in wb_radial
        .nodes
        .iter()
        .filter(|n| n.parent_id.as_deref() == Some("wb-sec-ideation"))
    {
        let r = ch.rect_world();
        min_x = min_x.min(r[0] + r[2] * 0.5);
        max_x = max_x.max(r[0] + r[2] * 0.5);
        min_y = min_y.min(r[1] + r[3] * 0.5);
        max_y = max_y.max(r[1] + r[3] * 0.5);
    }
    let span_x = max_x - min_x;
    let span_y = max_y - min_y;
    assert!(
        span_x > 120.0 && span_y > 60.0,
        "wb-sec-ideation children must spread in 2D: span_x={span_x:.1}, span_y={span_y:.1}"
    );
    h_wb.assert_no_duplicate_keys();
    h_wb.assert_no_sticky_mouse_focus();
    h_wb.pump_until_idle(1.0 / 60.0, 120);
    assert!(h_wb.next_wake().is_none() && !h_wb.animating());

    wb_ctrl.apply_layout(GraphLayoutKind::Force);
    h_wb.pump_rendered_frames(2, 1.0 / 60.0);
    let wb_force = wb_ctrl.document().expect("whiteboard force doc");
    let del_grp = wb_force
        .nodes
        .iter()
        .find(|n| n.id == "wb-sec-delivery")
        .expect("wb-sec-delivery");
    assert!(
        del_grp.width() < 950.0 && del_grp.height() < 650.0,
        "Force wb-sec-delivery must stay compact, got {}x{}",
        del_grp.width(),
        del_grp.height()
    );
    for i in 0..wb_force.nodes.len() {
        for j in (i + 1)..wb_force.nodes.len() {
            if wb_force.nodes[i].parent_id == wb_force.nodes[j].parent_id {
                assert!(
                    !rects_overlap_strict(
                        wb_force.nodes[i].rect_world(),
                        wb_force.nodes[j].rect_world()
                    ),
                    "Force sibling overlap: {} vs {}",
                    wb_force.nodes[i].id,
                    wb_force.nodes[j].id
                );
            }
        }
    }
    h_wb.assert_no_duplicate_keys();
    h_wb.assert_no_sticky_mouse_focus();
    h_wb.pump_until_idle(1.0 / 60.0, 120);
    assert!(h_wb.next_wake().is_none() && !h_wb.animating());

    // 2. AiAgentWorkflow + LayeredRL + default fixed-port Bezier:
    //    `prompt` and `verify` capsules must not overlap `ai-retriever` or `ai-tool`.
    let mut h_rl = RuneTestHarness::new(
        (),
        |_, cx| {
            col().w(1320.0).padding(12.0).child(
                FlowCanvas::new("s22brl")
                    .preset(NodeGraphPreset::AiAgentWorkflow)
                    .edge_type(EdgeType::Bezier)
                    .show_presets(true)
                    .show_inspector(true)
                    .height(620.0)
                    .build(cx),
            )
        },
        (1360.0, 820.0),
    );
    h_rl.pump_rendered_frames(2, 1.0 / 60.0);
    h_rl.click_key("ng-act-layout");
    h_rl.pump_rendered_frames(1, 1.0 / 60.0);
    h_rl.click_key("ng-layout-rl");
    h_rl.pump_rendered_frames(2, 1.0 / 60.0);

    let ret_r = el_rect(&h_rl, "s22brl/node-ai-retriever");
    let tool_r = el_rect(&h_rl, "s22brl/node-ai-tool");
    let prompt_cap = el_rect(&h_rl, "s22brl/edge-e-p-l");
    let verify_cap = el_rect(&h_rl, "s22brl/edge-e-l-g");
    assert!(
        !rects_overlap_strict(prompt_cap, ret_r),
        "LayeredRL Bezier prompt capsule {prompt_cap:?} overlaps retriever {ret_r:?}"
    );
    assert!(
        !rects_overlap_strict(prompt_cap, tool_r),
        "LayeredRL Bezier prompt capsule {prompt_cap:?} overlaps tool {tool_r:?}"
    );
    assert!(
        !rects_overlap_strict(verify_cap, tool_r),
        "LayeredRL Bezier verify capsule {verify_cap:?} overlaps tool {tool_r:?}"
    );
    assert!(
        !rects_overlap_strict(verify_cap, ret_r),
        "LayeredRL Bezier verify capsule {verify_cap:?} overlaps retriever {ret_r:?}"
    );
    h_rl.assert_no_duplicate_keys();
    h_rl.assert_no_sticky_mouse_focus();
    h_rl.pump_until_idle(1.0 / 60.0, 120);
    assert!(h_rl.next_wake().is_none() && !h_rl.animating());
}
